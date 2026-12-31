//! The body of a raw response, under the clocks of its call.

use std::future::Future;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::pin::Pin;
use std::task::{Context, Poll};
use tokio::runtime::{Handle, RuntimeFlavor};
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
    let home = Handle::try_current().ok();
    crate::transport::rebuilt(response, url, move |body| {
        reqwest::Body::wrap(Clocked {
            body: Some(body),
            run,
            n,
            status,
            home,
            timers: Vec::new(),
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
    // The runtime of the call.
    home: Option<Handle>,
    // Kept for the wake-ups that they hold, while a read waits.
    timers: Vec<Pin<Box<Sleep>>>,
    // When the read that waits must end, and by which clock.
    waiting: Option<(Instant, BodyTimeout)>,
}

/// A timer of this runtime, polled once, and whether it is due; `None` if that runtime cannot
/// have one.
fn timer_in(
    runtime: &Handle,
    end: Instant,
    cx: &mut Context<'_>,
) -> Option<(Pin<Box<Sleep>>, bool)> {
    catch_unwind(AssertUnwindSafe(|| {
        let _inside = runtime.enter();
        let mut timer = Box::pin(tokio::time::sleep_until(end));
        let due = timer.as_mut().poll(cx).is_ready();
        (timer, due)
    }))
    .ok()
}

impl Clocked {
    /// Whether a timer reached this instant; it wakes the task when it does.
    ///
    /// The body may be read in another runtime than that of its call, or in none, and a timer
    /// works only while something drives its own runtime. So each poll that waits makes one in the
    /// reader's, and in the call's too unless the reader's has threads of its own. Tokio panics
    /// when a runtime has no timers or is gone, and offers no way to ask first: that of the call is
    /// then not asked again. Without any, the clock is looked at whenever the read is polled.
    fn is_due(&mut self, end: Instant, cx: &mut Context<'_>) -> bool {
        self.timers.clear();
        if let Ok(reader) = Handle::try_current() {
            match timer_in(&reader, end, cx) {
                Some((_, true)) => return true,
                Some((timer, false)) => {
                    self.timers.push(timer);
                    if reader.runtime_flavor() != RuntimeFlavor::CurrentThread {
                        return false;
                    }
                }
                None => {}
            }
        }
        match self.home.as_ref().map(|home| timer_in(home, end, cx)) {
            Some(Some((_, true))) => return true,
            Some(Some((timer, false))) => self.timers.push(timer),
            Some(None) => self.home = None,
            None => {}
        }
        false
    }

    fn ended(&mut self, timeout: BodyTimeout) -> Cause {
        self.body = None;
        self.timers.clear();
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
            this.timers.clear();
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
        if Instant::now() < end && !this.is_due(end, cx) {
            return Poll::Pending;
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
