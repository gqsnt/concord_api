//! The future that finishes the renewals of a [`Renewed`](super::Renewed) without its calls.

use super::{FlightFuture, Inner};
use futures_util::future::Shared;
use futures_util::FutureExt;
use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Weak};
use std::task::{Context, Poll, Waker};

/// The drivers of one credential, by identity, each with the waker of its last poll. A waker is
/// the author's code, also when it is cloned or dropped: only the `Arc` is touched under the
/// lock of the state.
#[derive(Default)]
pub(super) struct Drivers(Vec<(Arc<()>, Option<Arc<Waker>>)>);

/// Wakes these drivers when it is dropped, after the unlock.
#[derive(Default)]
pub(super) struct Wakers(Vec<Arc<Waker>>);

impl Drop for Wakers {
    fn drop(&mut self) {
        for waker in &self.0 {
            waker.wake_by_ref();
        }
    }
}

impl Drivers {
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The wakers of every driver: a renewal began, or the credential is gone.
    pub(super) fn wakers(&self) -> Wakers {
        Wakers(
            self.0
                .iter()
                .filter_map(|(_, waker)| waker.clone())
                .collect(),
        )
    }
}

/// The future that [`Renewed::driver`](super::Renewed::driver) returns: it finishes the
/// renewals that calls start. It must be polled, by a task of yours or beside your own work,
/// and ends with the last clone of the credential.
#[must_use = "a driver does nothing unless it is polled: spawn it"]
pub struct RenewalDriver {
    inner: Weak<Inner>,
    id: Arc<()>,
    // The renewal polled last. Dropping it would take this driver's waker out of it.
    work: Option<Shared<FlightFuture>>,
}

impl RenewalDriver {
    pub(super) fn new(inner: &Arc<Inner>) -> Self {
        let id = Arc::new(());
        let mut state = inner.lock();
        state.drivers.0.push((id.clone(), None));
        // A renewal that calls are waiting for already: keep it from now on.
        if state.held.is_none() {
            state.held = state.flight.as_ref().and_then(|flight| flight.upgrade());
        }
        drop(state);
        Self {
            inner: Arc::downgrade(inner),
            id,
            work: None,
        }
    }
}

impl fmt::Debug for RenewalDriver {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RenewalDriver(..)")
    }
}

impl Future for RenewalDriver {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        loop {
            let Some(inner) = self.inner.upgrade() else {
                self.work = None;
                return Poll::Ready(());
            };
            let waker = Arc::new(cx.waker().clone());
            // Register before looking: a renewal that starts after this wakes the driver.
            let (work, retired) = {
                let mut state = inner.lock();
                let retired = state
                    .drivers
                    .0
                    .iter_mut()
                    .find(|(id, _)| Arc::ptr_eq(id, &self.id))
                    .and_then(|(_, place)| place.replace(waker));
                (state.held.clone(), retired)
            };
            let previous = std::mem::replace(&mut self.work, work);
            drop((retired, previous));
            // Its result is that of the calls that wait for it, or of none.
            let work = self.work.as_mut();
            let finished = work.is_some_and(|work| work.poll_unpin(cx).is_ready());
            // The last clone may have been dropped meanwhile: this one is then the last.
            drop(inner);
            if !finished {
                return match self.inner.strong_count() {
                    0 => Poll::Ready(()),
                    _ => Poll::Pending,
                };
            }
        }
    }
}

impl Drop for RenewalDriver {
    fn drop(&mut self) {
        let Some(inner) = self.inner.upgrade() else {
            return;
        };
        let retired = {
            let mut state = inner.lock();
            let place = state
                .drivers
                .0
                .iter()
                .position(|(id, _)| Arc::ptr_eq(id, &self.id));
            let own = place.map(|place| state.drivers.0.swap_remove(place));
            // Without a driver, a renewal that calls wait for lives as long as they do.
            let waited_for = state.started.as_ref().is_some_and(|started| !started.early);
            let held = if state.drivers.is_empty() && waited_for {
                state.held.take()
            } else {
                None
            };
            (own, held)
        };
        drop(retired);
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        let wakers = self.lock().drivers.wakers();
        drop(wakers);
    }
}
