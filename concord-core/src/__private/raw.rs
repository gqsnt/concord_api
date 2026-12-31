//! The body of a raw response, under the clocks of its call.

use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::task::{Context, Poll};

use super::Run;
use crate::answer::{BodyClock, BodyTimeout};
use crate::error::{Clock, Error};
use bytes::Bytes;
use hyper::body::{Body, Frame, SizeHint};

type Cause = Box<dyn std::error::Error + Send + Sync>;
type Wait = Pin<Box<dyn Future<Output = BodyTimeout> + Send>>;

/// The same response, whose body ends with a timeout when the call's clocks do: the whole
/// call's, which already runs, and the idle clock, which runs while a read waits.
pub(super) fn clocked(response: reqwest::Response, run: Run, n: u32) -> reqwest::Response {
    let url = response.url().clone();
    let status = response.status();
    crate::transport::rebuilt(response, url, move |body| {
        reqwest::Body::wrap(Clocked {
            body: Some(body),
            run,
            n,
            status,
            waiting: Mutex::new(None),
        })
    })
}

struct Clocked {
    // None once a clock ended it.
    body: Option<reqwest::Body>,
    run: Run,
    n: u32,
    status: http::StatusCode,
    // A body must be `Sync`; the lock is never taken, only `get_mut`.
    waiting: Mutex<Option<Wait>>,
}

impl Body for Clocked {
    type Data = Bytes;
    type Error = Cause;

    fn poll_frame(
        self: Pin<&mut Self>,
        cx: &mut Context<'_>,
    ) -> Poll<Option<Result<Frame<Bytes>, Cause>>> {
        let this = self.get_mut();
        let Some(body) = this.body.as_mut() else {
            return Poll::Ready(None);
        };
        let waiting = this
            .waiting
            .get_mut()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let timer = waiting.get_or_insert_with(|| this.run.wait());
        // Work first, as everywhere: a clock ends a wait, never a frame that is ready.
        if let Poll::Ready(frame) = Pin::new(body).poll_frame(cx) {
            *waiting = None;
            return Poll::Ready(frame.map(|frame| frame.map_err(Cause::from)));
        }
        let Poll::Ready(timeout) = timer.as_mut().poll(cx) else {
            return Poll::Pending;
        };
        *waiting = None;
        this.body = None;
        let (clock, length) = match timeout {
            BodyTimeout::Idle(length) => (Clock::Idle, length),
            BodyTimeout::IdleFromDescription(length) => (Clock::DescriptionIdle, length),
            BodyTimeout::Total(length) => (Clock::Total, length),
        };
        let error = Error::<()>::clock(this.run.endpoint(), this.n, clock, length)
            .with_response(this.status, crate::Headers::default());
        // The kind makes `reqwest::Error::is_timeout` true, and Concord's class a timeout.
        Poll::Ready(Some(Err(Box::new(std::io::Error::new(
            std::io::ErrorKind::TimedOut,
            error,
        )))))
    }

    fn is_end_stream(&self) -> bool {
        self.body.as_ref().is_none_or(Body::is_end_stream)
    }

    fn size_hint(&self) -> SizeHint {
        self.body.as_ref().map(Body::size_hint).unwrap_or_default()
    }
}
