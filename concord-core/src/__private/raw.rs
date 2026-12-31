//! The body of a raw response, under the clocks of its call.

use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::time::{Instant, Sleep};

use super::Run;
use crate::answer::BodyTimeout;
use crate::error::{Clock, Error};
use bytes::Bytes;
use hyper::body::{Body, Frame, SizeHint};

type Cause = Box<dyn std::error::Error + Send + Sync>;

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
            timer: Box::pin(None),
            waiting: None,
        })
    })
}

struct Clocked {
    // None once a clock ended it.
    body: Option<reqwest::Body>,
    run: Run,
    n: u32,
    status: http::StatusCode,
    timer: Pin<Box<Option<Sleep>>>,
    // When the read that waits must end, and by which clock.
    waiting: Option<(Instant, BodyTimeout)>,
}

impl Clocked {
    fn ended(&mut self, timeout: BodyTimeout) -> Cause {
        self.body = None;
        let (clock, length) = match timeout {
            BodyTimeout::Idle(length) => (Clock::Idle, length),
            BodyTimeout::IdleFromDescription(length) => (Clock::DescriptionIdle, length),
            BodyTimeout::Attempt(length) => (Clock::Attempt, length),
            BodyTimeout::Total(length) => (Clock::Total, length),
        };
        let error = Error::<()>::clock(self.run.endpoint(), self.n, clock, length)
            .with_response(self.status, crate::Headers::default());
        // The kind makes `reqwest::Error::is_timeout` true, and Concord's class a timeout.
        Box::new(std::io::Error::new(std::io::ErrorKind::TimedOut, error))
    }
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
        // Work first, as in `ByteStream`: a clock ends a wait, never a frame that is ready. The
        // refusal that a retry policy kept is whole, however late it is read.
        if let Poll::Ready(frame) = Pin::new(body).poll_frame(cx) {
            this.waiting = None;
            return Poll::Ready(frame.map(|frame| frame.map_err(Cause::from)));
        }
        let (end, timeout) = match this.waiting {
            Some(waiting) => waiting,
            None => {
                let (end, timeout) = this.run.next_end();
                let Some(end) = end else {
                    return Poll::Pending;
                };
                *this.waiting.insert((end, timeout))
            }
        };
        if Instant::now() < end {
            // The body may be read in another runtime than its call, which may be gone, or in
            // none. A timer belongs to one, and panics without it: make it anew each time, where
            // there is one. Elsewhere, the clock is looked at whenever the read is polled.
            if tokio::runtime::Handle::try_current().is_err() {
                return Poll::Pending;
            }
            this.timer.set(Some(tokio::time::sleep_until(end)));
            let timer = this.timer.as_mut().as_pin_mut();
            if timer.is_some_and(|timer| timer.poll(cx).is_pending()) {
                return Poll::Pending;
            }
        }
        Poll::Ready(Some(Err(this.ended(timeout))))
    }

    fn is_end_stream(&self) -> bool {
        self.body.as_ref().is_none_or(Body::is_end_stream)
    }

    fn size_hint(&self) -> SizeHint {
        self.body.as_ref().map(Body::size_hint).unwrap_or_default()
    }
}
