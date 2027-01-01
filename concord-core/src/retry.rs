//! Whether and how a failed request is retried.

use crate::__private::Idempotent;
use crate::answer::Headers;
use crate::error::{Class, Kind};
use std::sync::Arc;
use std::time::Duration;
use std::time::SystemTime;

type When<P> = Arc<dyn Fn(&Tried<'_, P>) -> Option<Duration> + Send + Sync>;
type Unless<P> = Arc<dyn Fn(&Tried<'_, P>) -> bool + Send + Sync>;

/// A retry policy. Retrying is off until a client or a call is given a policy:
/// `with_retry(Retry::standard())`.
///
/// A request is retried when three conditions hold: it can be sent again (its body is not a
/// one-shot stream); it may be repeated (its method, its `idempotent` mark, or a listed
/// `not_applied_on` status permits it); and this policy considers the failure worth another
/// attempt. A call’s `with_retry` replaces the whole client policy, including its number of
/// attempts and its rules; to keep the author’s policy, extend it explicitly. An unmarked `POST`
/// is not retried after a failed connection.
///
/// **The author's policy.** A description holds no policy, and `<client>::Retry` is only this
/// type with the client's problem type. An author who knows the API's own retry rule ships it
/// as a function next to the macro (`pub fn retry() -> shop::Retry`); the client uses it only
/// when a caller passes it to `with_retry`.
///
/// **How long a wait is.** Before attempt `n + 1`, the wait is the longest of: the wait that a
/// [`when`](Retry::when) rule returned, the `Retry-After` of the response, and a random part up
/// to 2<sup>n-1</sup> seconds (1 s, 2 s, 4 s, … at most 60 s), drawn anew for each wait,
/// after [`none`](Retry::none) as after [`standard`](Retry::standard). So a rule's wait is
/// exact when it is at least 2<sup>n-1</sup> seconds and no longer `Retry-After` arrived.
/// [`backoff`](Retry::backoff) changes that schedule, for example for a service nearby that
/// answers in milliseconds, and the wait of a [`when_exactly`](Retry::when_exactly) rule has no
/// random part at all. A
/// `Retry-After` or a rule's wait over [`max_retry_after`](Retry::max_retry_after), 60 seconds
/// by default, or a wait that would end after the call's `timeout`, means no further attempt.
///
/// A clone is independent: it copies the number of attempts, the table and the
/// `not_applied_on` statuses, and shares only the `when` and `unless` rules, which cannot
/// change, so configuring a clone never changes another.
pub struct Retry<P = ()> {
    tries: u32,
    standard: bool,
    not_applied: Vec<u16>,
    when: Vec<Rule<P>>,
    unless: Vec<Unless<P>>,
    max_retry_after: Duration,
    backoff: Backoff,
}

/// A rule that allows a retry, and whether its wait is lengthened by the random part.
struct Rule<P> {
    ask: When<P>,
    exact: bool,
}

impl<P> Clone for Rule<P> {
    fn clone(&self) -> Rule<P> {
        Rule {
            ask: self.ask.clone(),
            exact: self.exact,
        }
    }
}

/// How much of a [`Retry::backoff`] wait is random.
///
/// Many clients that failed together also come back together when their waits are equal:
/// keep [`Full`](Jitter::Full) unless a wait must have a lower bound.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Jitter {
    /// All of it: each wait is drawn between zero and the length of the schedule.
    Full,
    /// Half of it: each wait is drawn between half of the length and the length.
    Half,
    /// None of it: each wait is the length of the schedule.
    None,
}

/// The schedule of the waits that nothing asked for.
#[derive(Clone, Copy)]
struct Backoff {
    base: Duration,
    cap: Duration,
    jitter: Jitter,
}

impl Backoff {
    const STANDARD: Backoff = Backoff {
        base: Duration::from_secs(1),
        cap: Duration::from_secs(60),
        jitter: Jitter::Full,
    };

    /// The wait after attempt `n`, for a uniform fraction in 0..=1.
    fn wait(self, n: u32, random: f64) -> Duration {
        let mut length = self.base.min(self.cap);
        for _ in 1..n {
            // A base of zero never grows.
            if length >= self.cap || length.is_zero() {
                break;
            }
            length = length.saturating_mul(2).min(self.cap);
        }
        let random = if random.is_finite() {
            random.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let part = match self.jitter {
            Jitter::Full => random,
            Jitter::Half => 0.5 + random / 2.0,
            Jitter::None => return length,
        };
        // The product of the longest Duration and 1.0 rounds up in f64, past the range.
        Duration::try_from_secs_f64(length.as_secs_f64() * part)
            .unwrap_or(length)
            .min(length)
    }
}

impl<P> std::fmt::Debug for Retry<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Retry")
            .field("tries", &self.tries)
            .finish_non_exhaustive()
    }
}

impl<P> Clone for Retry<P> {
    fn clone(&self) -> Retry<P> {
        Retry {
            tries: self.tries,
            standard: self.standard,
            not_applied: self.not_applied.clone(),
            when: self.when.clone(),
            unless: self.unless.clone(),
            max_retry_after: self.max_retry_after,
            backoff: self.backoff,
        }
    }
}

impl<P> Retry<P> {
    /// One attempt and no table: never retry. A policy built from it retries only when
    /// [`tries`](Retry::tries) allows more than one attempt and a [`when`](Retry::when) rule
    /// returns a wait: `Retry::none().tries(5).when(…)` means "only what my rule says".
    pub fn none() -> Retry<P> {
        Retry {
            tries: 1,
            standard: false,
            not_applied: Vec::new(),
            when: Vec::new(),
            unless: Vec::new(),
            max_retry_after: Duration::from_secs(60),
            backoff: Backoff::STANDARD,
        }
    }

    /// At most 3 attempts, using this table:
    ///
    /// | Failure | Worth another attempt |
    /// | --- | --- |
    /// | A failed connection (`Connect`) | Yes |
    /// | No response (`Timeout`) | Yes |
    /// | A response that broke off (`Body`) | Yes |
    /// | Status 408, 429, 502, 503, 504 | Yes |
    ///
    /// The wait is random up to 1 second, then 2, then 4, capped at 60 seconds,
    /// and never shorter than `Retry-After`. The repeatability and body checks still apply.
    ///
    /// A `Retry-After` over 60 seconds is not waited for, unless
    /// [`max_retry_after`](Retry::max_retry_after) allows more. Neither is a wait that would end after
    /// the call's `timeout`: it is not started, and the call returns the last outcome at once (a
    /// `429` is then the error, with its [`retry_after`](crate::Error::retry_after)), rather than
    /// a timeout.
    pub fn standard() -> Retry<P> {
        Retry {
            tries: 3,
            standard: true,
            ..Self::none()
        }
    }

    /// Permits retrying a request that was rejected with this status, because the API did not
    /// apply it. A body failure or a timeout after a head with this status does not count.
    /// This does not permit retrying the request after a lost connection, and all other
    /// retry checks and rules still apply, even with `idempotent false`.
    /// A number outside the status-code range is kept and matches nothing.
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// # use concord_core as concord_api;
    /// let retry = concord_api::Retry::<()>::none();
    /// retry.not_applied_on(503);
    /// ```
    #[must_use]
    pub fn not_applied_on(mut self, status: u16) -> Retry<P> {
        self.not_applied.push(status);
        self
    }

    /// Sets the total number of attempts, the first one included. A value of 0 counts as 1.
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// # use concord_core as concord_api;
    /// let retry = concord_api::Retry::<()>::none();
    /// retry.tries(5);
    /// ```
    #[must_use]
    pub fn tries(mut self, tries: u32) -> Retry<P> {
        self.tries = tries.max(1);
        self
    }

    /// Sets the longest wait that a response or a rule may ask for: 60 seconds by default.
    ///
    /// A `Retry-After`, or a wait that a [`when`](Retry::when) rule returned, longer than
    /// this means no further attempt: the call returns the last outcome at once, and its
    /// [`retry_after`](crate::Error::retry_after) still says how long the server asked to
    /// wait. One that is not longer is waited for. The random part of each wait keeps its
    /// own schedule and its own cap, at most 60 seconds, whatever this setting is; a wait
    /// that would end after the call's `timeout` still means no further attempt, and so does a
    /// wait that the timer cannot keep, whatever this setting is: a wait longer than the
    /// longest sleep of Tokio's timer, 68,719,476,734 milliseconds (about 2.2 years), or a
    /// sleep that wakes before its deadline, returns the last outcome at once. Zero allows no
    /// positive requested wait: a requested wait of zero is no wait, and that attempt comes after
    /// the random part alone, as when nothing asked for a wait.
    ///
    /// Raising it lets a call last much longer. With no `timeout` on the call, each retry can
    /// sleep as long as this setting, so three tries can sleep twice that long; and a
    /// middleware that waits, such as `concord_api::limit::Limit`, waits again on every try, up to
    /// its own `max_hold` each time. For an API that asks for long waits, raise it together
    /// with that `max_hold`, and set a `timeout` on the calls that must end sooner:
    ///
    /// ```
    /// # use concord_core as concord_api;
    /// use std::time::Duration;
    /// let retry = concord_api::Retry::<()>::standard().max_retry_after(Duration::from_secs(600));
    /// ```
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// # use concord_core as concord_api;
    /// let retry = concord_api::Retry::<()>::none();
    /// retry.max_retry_after(std::time::Duration::from_secs(600));
    /// ```
    #[must_use]
    pub fn max_retry_after(mut self, longest: Duration) -> Retry<P> {
        self.max_retry_after = longest;
        self
    }

    /// Sets the schedule of the waits: `base` after the first attempt, doubled after each one
    /// that follows, never over `cap`, with this [`Jitter`]. The default is
    /// `backoff(1 s, 60 s, Jitter::Full)`.
    ///
    /// Shorten it for a service that answers in milliseconds, when waiting up to a second
    /// before the second attempt costs more than the attempt:
    ///
    /// ```
    /// # use concord_core as concord_api;
    /// use concord_api::{Jitter, Retry};
    /// use std::time::Duration;
    /// let retry = Retry::<()>::standard()
    ///     .backoff(Duration::from_millis(20), Duration::from_millis(200), Jitter::Full);
    /// ```
    ///
    /// The schedule never shortens what was asked for: the wait is still the longest of it, a
    /// `Retry-After` and the wait of a [`when`](Retry::when) rule. A `base` over `cap` counts
    /// as `cap`. A `base` or a `cap` of zero makes the next attempt start at once, unless a wait
    /// was asked for: with many attempts, that can overload a server that is already failing.
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// # use concord_core as concord_api;
    /// let retry = concord_api::Retry::<()>::none();
    /// let second = std::time::Duration::from_secs(1);
    /// retry.backoff(second, second, concord_api::Jitter::None);
    /// ```
    #[must_use]
    pub fn backoff(mut self, base: Duration, cap: Duration, jitter: Jitter) -> Retry<P> {
        self.backoff = Backoff { base, cap, jitter };
        self
    }

    /// Adds a rule of your own that allows a retry, consulted when another attempt is possible.
    /// `Some(wait)`: retry, after at least this long (the longest of it, a `Retry-After` and the
    /// random part: see [`Retry`]). `None`: consult the next rule. When no rule returns a wait,
    /// the standard table decides on a policy built from [`standard`](Retry::standard), and a
    /// policy built from [`none`](Retry::none) makes no further attempt.
    /// A rule answers only "is this failure worth another attempt?": a request that may not be
    /// repeated is still not retried.
    /// To stop an attempt that the policy would make, see [`unless`](Retry::unless).
    /// Rules accumulate in insertion order; the first `when` that returns a wait wins.
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// # use concord_core as concord_api;
    /// let retry = concord_api::Retry::<()>::none();
    /// retry.when(|_| None);
    /// ```
    #[must_use]
    pub fn when(
        mut self,
        rule: impl Fn(&Tried<'_, P>) -> Option<Duration> + Send + Sync + 'static,
    ) -> Retry<P> {
        self.when.push(Rule {
            ask: Arc::new(rule),
            exact: false,
        });
        self
    }

    /// Adds a rule like [`when`](Retry::when), whose wait is kept as it is: the random part of
    /// the schedule does not lengthen it. `Some(Duration::ZERO)` starts the next attempt at
    /// once.
    ///
    /// Use it when the cause of the failure is already gone, so that waiting gains nothing: a
    /// token that was refused and is replaced before the next attempt, for example. A longer
    /// `Retry-After` is still waited for, and every other check still applies. The rule takes
    /// its place among the `when` rules, in insertion order.
    ///
    /// ```
    /// # use concord_core as concord_api;
    /// use std::time::Duration;
    /// // One replay, at once, for the first 401 of the call.
    /// let retry = concord_api::Retry::<()>::standard().when_exactly(|tried| {
    ///     (tried.status().is_some_and(|s| s == 401) && tried.earlier(401) == 0)
    ///         .then_some(Duration::ZERO)
    /// });
    /// ```
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// # use concord_core as concord_api;
    /// let retry = concord_api::Retry::<()>::none();
    /// retry.when_exactly(|_| None);
    /// ```
    #[must_use]
    pub fn when_exactly(
        mut self,
        rule: impl Fn(&Tried<'_, P>) -> Option<Duration> + Send + Sync + 'static,
    ) -> Retry<P> {
        self.when.push(Rule {
            ask: Arc::new(rule),
            exact: true,
        });
        self
    }

    /// Adds a rule of your own that vetoes a retry, consulted first when another attempt is
    /// possible. `true`: no further attempt, whatever the policy and [`when`](Retry::when) say.
    /// Rules accumulate: every `unless` is consulted before any `when`, in insertion order.
    /// Any `true` prevents another attempt.
    ///
    /// ```
    /// # use concord_core as concord_api;
    /// use concord_api::Retry;
    /// struct Problem { code: String }
    /// let retry = Retry::<Problem>::standard()
    ///     .unless(|tried| tried.problem().is_some_and(|p| p.code == "maintenance"));
    /// ```
    ///
    /// ```compile_fail
    /// #![deny(unused_must_use)]
    /// # use concord_core as concord_api;
    /// let retry = concord_api::Retry::<()>::none();
    /// retry.unless(|_| false);
    /// ```
    #[must_use]
    pub fn unless(
        mut self,
        rule: impl Fn(&Tried<'_, P>) -> bool + Send + Sync + 'static,
    ) -> Retry<P> {
        self.unless.push(Arc::new(rule));
        self
    }
}

/// A failed attempt, as a [`Retry::when`] or [`Retry::unless`] rule sees it.
pub struct Tried<'a, P> {
    number: u32,
    status: Option<http::StatusCode>,
    class: Option<Class>,
    problem: Option<&'a P>,
    headers: Option<&'a Headers>,
    earlier: &'a [http::StatusCode],
}

impl<P> std::fmt::Debug for Tried<'_, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Tried")
            .field("number", &self.number)
            .field("status", &self.status)
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

impl<'a, P> Tried<'a, P> {
    /// Returns the number of this attempt: 1 for the first.
    pub fn number(&self) -> u32 {
        self.number
    }

    /// Returns the status, if a response arrived.
    pub fn status(&self) -> Option<http::StatusCode> {
        self.status
    }

    /// Returns how many attempts of this call, before this one, ended with this status.
    ///
    /// It bounds a rule by what already happened rather than by the number of the attempt: a
    /// rule for the first `401` of the call holds after a `503` too.
    pub fn earlier(&self, status: u16) -> u32 {
        let count = self.earlier.iter().filter(|s| s.as_u16() == status).count();
        u32::try_from(count).unwrap_or(u32::MAX)
    }

    /// Returns the headers, if a response arrived.
    pub fn headers(&self) -> Option<&'a Headers> {
        self.headers
    }

    /// Returns the API's own typed problem, if the API rejected the request with a problem body.
    pub fn problem(&self) -> Option<&'a P> {
        self.problem
    }

    /// Returns the kind of network failure, if no response arrived.
    pub fn class(&self) -> Option<Class> {
        self.class
    }
}

/// The evidence needed by the pure retry decision, before any middleware edits.
#[doc(hidden)]
pub struct Outcome<'a, P> {
    /// Error kind.
    pub kind: Kind,
    /// Response status, if any.
    pub status: Option<http::StatusCode>,
    /// Transport failure class.
    pub class: Option<Class>,
    /// Response headers, if any.
    pub headers: Option<&'a Headers>,
    /// Decoded API problem, if any.
    pub problem: Option<&'a P>,
}
impl<P> std::fmt::Debug for Outcome<'_, P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Outcome")
            .field("kind", &self.kind)
            .field("status", &self.status)
            .field("class", &self.class)
            .finish_non_exhaustive()
    }
}

/// One retry verdict and the waits observed while making it. No rule needs re-evaluation.
#[doc(hidden)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Decision {
    /// Start another attempt after this wait, or stop.
    pub wait: Option<Duration>,
    /// The valid delay from Retry-After, even if no further try is possible.
    pub header_wait: Option<Duration>,
    /// The first when rule that supplied a wait; absent if none was asked or supplied one.
    pub rule_wait: Option<Duration>,
}
impl Decision {
    /// The longer of the header delay and the evaluated rule's requested delay.
    pub fn retry_after(&self) -> Option<Duration> {
        self.header_wait.max(self.rule_wait)
    }
}

/// Decide whether to start another chain attempt, without I/O or clock reads.
/// `random` is a supplied uniform fraction in 0..=1; `time_left` is None without a deadline.
#[doc(hidden)]
#[allow(clippy::too_many_arguments)]
pub fn again<P>(
    policy: &Retry<P>,
    outcome: Outcome<'_, P>,
    n: u32,
    method: &http::Method,
    mark: Idempotent,
    can_copy: bool,
    time_left: Option<Duration>,
    now: SystemTime,
    random: f64,
) -> Decision {
    again_after(
        policy,
        outcome,
        &[],
        n,
        method,
        mark,
        can_copy,
        time_left,
        now,
        random,
    )
}

/// [`again`], with the statuses of the attempts before this one, in order.
#[allow(clippy::too_many_arguments)]
pub(crate) fn again_after<P>(
    policy: &Retry<P>,
    outcome: Outcome<'_, P>,
    earlier: &[http::StatusCode],
    n: u32,
    method: &http::Method,
    mark: Idempotent,
    can_copy: bool,
    time_left: Option<Duration>,
    now: SystemTime,
    random: f64,
) -> Decision {
    let header_wait = outcome
        .headers
        .and_then(|headers| headers.retry_after_at(now));
    let mut decision = Decision {
        header_wait,
        ..Decision::default()
    };
    // 1. These outcomes never retry, even under a custom rule.
    if matches!(outcome.kind, Kind::Build | Kind::Mismatch) || outcome.class == Some(Class::Blocked)
    {
        return decision;
    }
    // 2 and 3. Check the attempt budget and replayability before asking rules.
    if n >= policy.tries || !can_copy {
        return decision;
    }
    // 4. A listed not-applied status permits a POST, without permitting connection retries.
    let may_repeat = mark == Idempotent::Yes
        || mark == Idempotent::ByMethod
            && matches!(
                *method,
                http::Method::GET
                    | http::Method::HEAD
                    | http::Method::OPTIONS
                    | http::Method::PUT
                    | http::Method::DELETE
            )
        || outcome.kind == Kind::Refused
            && outcome
                .status
                .is_some_and(|s| policy.not_applied.contains(&s.as_u16()));
    if !may_repeat {
        return decision;
    }
    let tried = Tried {
        number: n,
        status: outcome.status,
        class: outcome.class,
        problem: outcome.problem,
        headers: outcome.headers,
        earlier,
    };
    // 5. Ask every unless, in order, even when one vetoes.
    // Every user rule must run; any() would short-circuit.
    #[allow(clippy::unnecessary_fold)] // Every rule must run; `any` would short-circuit.
    let veto = policy
        .unless
        .iter()
        .fold(false, |veto, rule| rule(&tried) || veto);
    if veto {
        return decision;
    }
    // 6. First custom wait wins; otherwise consult the standard table.
    let asked = policy
        .when
        .iter()
        .find_map(|rule| (rule.ask)(&tried).map(|wait| (wait, rule.exact)));
    let exact = asked.is_some_and(|(_, exact)| exact);
    let asked = asked.map(|(wait, _)| wait);
    decision.rule_wait = asked;
    if asked.is_none()
        && !(policy.standard
            && (matches!(
                outcome.class,
                Some(Class::Connect | Class::Timeout | Class::Body)
            ) || outcome
                .status
                .is_some_and(|s| matches!(s.as_u16(), 408 | 429 | 502 | 503 | 504))))
    {
        return decision;
    }
    // 7. Keep both requested waits, even when the verdict is to stop.
    let after = decision.header_wait.unwrap_or_default();
    let asked = decision.rule_wait.unwrap_or_default();
    let cap = policy.max_retry_after;
    if asked > cap || after > cap {
        return decision;
    }
    let wait = asked.max(after);
    let wait = if exact {
        wait
    } else {
        wait.max(policy.backoff.wait(n, random))
    };
    if time_left.is_some_and(|left| wait >= left) {
        return decision;
    }
    // 8.
    decision.wait = Some(wait);
    decision
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn not_applied_on_keeps_invalid_numbers_without_panicking() {
        let policy = Retry::<()>::standard()
            .not_applied_on(0)
            .not_applied_on(99)
            .not_applied_on(1000)
            .not_applied_on(u16::MAX);
        assert_eq!(policy.not_applied, [0, 99, 1000, u16::MAX]);
        assert_eq!(
            again(
                &policy,
                status(429),
                1,
                &http::Method::POST,
                Idempotent::ByMethod,
                true,
                None,
                SystemTime::UNIX_EPOCH,
                0.5
            )
            .wait,
            None
        );
        assert!(again(
            &policy.not_applied_on(429),
            status(429),
            1,
            &http::Method::POST,
            Idempotent::ByMethod,
            true,
            None,
            SystemTime::UNIX_EPOCH,
            0.5
        )
        .wait
        .is_some());
    }

    #[test]
    fn rules_accumulate_in_order_and_clones_keep_them() {
        use std::sync::Mutex;
        let events = Arc::new(Mutex::new(Vec::new()));
        let mut retry = Retry::<()>::standard();
        for number in [1, 2, 3] {
            let when_events = events.clone();
            let unless_events = events.clone();
            retry = retry
                .when(move |_| {
                    when_events.lock().unwrap().push(number);
                    (number > 1).then_some(Duration::from_secs(number))
                })
                .unless(move |_| {
                    unless_events.lock().unwrap().push(number + 10);
                    number == 2
                });
        }
        let retry = retry.clone();
        assert_eq!((retry.when.len(), retry.unless.len()), (3, 3));
        assert_eq!(decide(&retry, status(503)), None);
        assert_eq!(*events.lock().unwrap(), [11, 12, 13]);
        // No when rule may run after a veto.
    }

    #[test]
    fn tried_debug_shows_only_number_status_and_class() {
        struct PrivateProblem;
        let problem = PrivateProblem;
        let tried = Tried {
            number: 2,
            status: Some(http::StatusCode::TOO_MANY_REQUESTS),
            class: None,
            problem: Some(&problem),
            headers: None,
            earlier: &[],
        };
        assert_eq!(
            format!("{tried:?}"),
            "Tried { number: 2, status: Some(429), class: None, .. }"
        );
        let problem = String::from("private-problem");
        let failed = Tried::<String> {
            number: 3,
            status: None,
            class: Some(Class::Timeout),
            problem: Some(&problem),
            headers: None,
            earlier: &[],
        };
        assert_eq!(
            format!("{failed:?}"),
            "Tried { number: 3, status: None, class: Some(Timeout), .. }"
        );
        assert!(!format!("{failed:#?}").contains("private-problem"));
    }
    fn status(code: u16) -> Outcome<'static, ()> {
        Outcome {
            kind: Kind::Refused,
            status: Some(http::StatusCode::from_u16(code).unwrap()),
            class: None,
            headers: None,
            problem: None,
        }
    }
    fn decide(policy: &Retry<()>, outcome: Outcome<'_, ()>) -> Option<Duration> {
        again(
            policy,
            outcome,
            1,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            None,
            SystemTime::UNIX_EPOCH,
            0.5,
        )
        .wait
    }
    #[test]
    fn step_one_never_retries_build_mismatch_or_blocked() {
        let policy = Retry::standard().when(|_| panic!("rules must not run"));
        for kind in [Kind::Build, Kind::Mismatch] {
            let mut o = status(503);
            o.kind = kind;
            assert_eq!(decide(&policy, o), None);
        }
        let mut o = status(503);
        o.class = Some(Class::Blocked);
        assert_eq!(decide(&policy, o), None);
    }
    #[test]
    fn step_two_tries_one_stops_before_rules() {
        assert_eq!(
            decide(&Retry::standard().tries(1).when(|_| panic!()), status(503)),
            None
        );
        assert_eq!(decide(&Retry::standard().tries(0), status(503)), None);
    }
    #[test]
    fn step_three_a_one_shot_body_stops_before_rules() {
        assert_eq!(
            again(
                &Retry::standard().when(|_| panic!()),
                status(503),
                1,
                &http::Method::GET,
                Idempotent::Yes,
                false,
                None,
                SystemTime::UNIX_EPOCH,
                0.5
            )
            .wait,
            None
        );
    }
    #[test]
    fn step_four_post_after_503_and_429() {
        let check = |policy: &Retry<()>, code, mark| {
            again(
                policy,
                status(code),
                1,
                &http::Method::POST,
                mark,
                true,
                None,
                SystemTime::UNIX_EPOCH,
                0.5,
            )
            .wait
        };
        assert_eq!(check(&Retry::standard(), 503, Idempotent::ByMethod), None);
        assert_eq!(
            check(&Retry::standard(), 503, Idempotent::Yes),
            Some(Duration::from_millis(500))
        );
        let retry = Retry::standard().not_applied_on(429);
        assert_eq!(
            check(&retry, 429, Idempotent::ByMethod),
            Some(Duration::from_millis(500))
        );
        assert_eq!(
            check(&retry, 429, Idempotent::No),
            Some(Duration::from_millis(500))
        );
        let o = Outcome {
            kind: Kind::Transport,
            status: None,
            class: Some(Class::Connect),
            headers: None,
            problem: None,
        };
        assert_eq!(
            again(
                &retry,
                o,
                1,
                &http::Method::POST,
                Idempotent::ByMethod,
                true,
                None,
                SystemTime::UNIX_EPOCH,
                0.5
            )
            .wait,
            None
        );
    }
    #[test]
    fn step_six_two_when_rules_run_until_the_first_wait() {
        use std::sync::Mutex;
        let events = Arc::new(Mutex::new(Vec::new()));
        let first = events.clone();
        let second = events.clone();
        let policy = Retry::standard()
            .when(move |_| {
                first.lock().unwrap().push(1);
                None
            })
            .when(move |_| {
                second.lock().unwrap().push(2);
                Some(Duration::from_secs(2))
            })
            .when(|_| panic!("first wait wins"));
        assert_eq!(decide(&policy, status(400)), Some(Duration::from_secs(2)));
        assert_eq!(*events.lock().unwrap(), [1, 2]);
        events.lock().unwrap().clear();
        let first = events.clone();
        let second = events.clone();
        let policy = Retry::standard()
            .when(move |_| {
                first.lock().unwrap().push(1);
                Some(Duration::from_secs(3))
            })
            .when(move |_| {
                second.lock().unwrap().push(2);
                Some(Duration::from_secs(1))
            })
            .clone();
        assert_eq!(decide(&policy, status(503)), Some(Duration::from_secs(3)));
        assert_eq!(*events.lock().unwrap(), [1]);
    }

    #[test]
    fn step_four_method_and_mark_checks_happen_before_any_rules() {
        let policy = Retry::standard().when(|_| panic!("a forbidden repeat must not ask a rule"));
        for method in [http::Method::POST, http::Method::PATCH] {
            assert_eq!(
                again(
                    &policy,
                    status(503),
                    1,
                    &method,
                    Idempotent::ByMethod,
                    true,
                    None,
                    SystemTime::UNIX_EPOCH,
                    0.5
                )
                .wait,
                None
            );
        }
        assert_eq!(
            again(
                &policy,
                status(503),
                1,
                &http::Method::GET,
                Idempotent::No,
                true,
                None,
                SystemTime::UNIX_EPOCH,
                0.5
            )
            .wait,
            None
        );
        for method in [
            http::Method::GET,
            http::Method::HEAD,
            http::Method::OPTIONS,
            http::Method::PUT,
            http::Method::DELETE,
        ] {
            assert_eq!(
                again(
                    &Retry::standard(),
                    status(503),
                    1,
                    &method,
                    Idempotent::ByMethod,
                    true,
                    None,
                    SystemTime::UNIX_EPOCH,
                    0.5
                )
                .wait,
                Some(Duration::from_millis(500))
            );
        }
    }

    #[test]
    fn rules_receive_the_status_headers_problem_class_and_attempt() {
        let mut h = http::HeaderMap::new();
        h.insert("x-limit", "quota".parse().unwrap());
        let headers = Headers::from(h);
        let problem = String::from("maintenance");
        let policy = Retry::<String>::standard().unless(|tried| {
            assert_eq!(tried.number(), 1);
            assert_eq!(tried.status(), Some(http::StatusCode::SERVICE_UNAVAILABLE));
            assert_eq!(tried.headers().unwrap().as_map()["x-limit"], "quota");
            assert_eq!(tried.problem().unwrap(), "maintenance");
            assert_eq!(tried.class(), None);
            true
        });
        let outcome = Outcome {
            kind: Kind::Refused,
            status: Some(http::StatusCode::SERVICE_UNAVAILABLE),
            class: None,
            headers: Some(&headers),
            problem: Some(&problem),
        };
        assert_eq!(
            again(
                &policy,
                outcome,
                1,
                &http::Method::GET,
                Idempotent::ByMethod,
                true,
                None,
                SystemTime::UNIX_EPOCH,
                0.5
            )
            .wait,
            None
        );
    }
    #[test]
    fn step_six_standard_table_and_no_other_failure() {
        for code in [408, 429, 502, 503, 504] {
            assert!(decide(&Retry::standard(), status(code)).is_some());
        }
        for class in [Class::Connect, Class::Timeout, Class::Body, Class::Other] {
            let o = Outcome {
                kind: Kind::Transport,
                status: None,
                class: Some(class),
                headers: None,
                problem: None,
            };
            assert_eq!(
                decide(&Retry::standard(), o).is_some(),
                class != Class::Other
            );
        }
        assert_eq!(decide(&Retry::standard(), status(500)), None);
        assert_eq!(decide(&Retry::none().tries(3), status(503)), None);
    }
    #[test]
    fn step_seven_retry_after_90_and_rule_over_60_stop() {
        let mut h = http::HeaderMap::new();
        h.insert("retry-after", "90".parse().unwrap());
        let headers = Headers::from(h);
        let mut o = status(503);
        o.headers = Some(&headers);
        assert_eq!(decide(&Retry::standard(), o), None);
        assert_eq!(
            decide(
                &Retry::standard().when(|_| Some(Duration::from_secs(61))),
                status(503)
            ),
            None
        );
    }
    #[test]
    fn step_seven_retry_after_date_seconds_and_invalid_text() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_700_000_000);
        for value in [
            "12".to_owned(),
            "Tue, 14 Nov 2023 22:13:32 GMT".to_owned(),
            "invalid".to_owned(),
        ] {
            let mut h = http::HeaderMap::new();
            h.insert("retry-after", value.parse().unwrap());
            let headers = Headers::from(h);
            let mut o = status(503);
            o.headers = Some(&headers);
            assert_eq!(
                again(
                    &Retry::standard(),
                    o,
                    1,
                    &http::Method::GET,
                    Idempotent::ByMethod,
                    true,
                    None,
                    now,
                    0.5
                )
                .wait,
                Some(if value == "invalid" {
                    Duration::from_millis(500)
                } else {
                    Duration::from_secs(12)
                })
            );
        }
    }

    /// The decision for a `429` with this `Retry-After`, after try `n`.
    fn ceiling(
        policy: Retry<()>,
        after: Option<&str>,
        n: u32,
        time_left: Option<Duration>,
        random: f64,
    ) -> Decision {
        let mut headers = http::HeaderMap::new();
        if let Some(after) = after {
            headers.insert("retry-after", after.parse().unwrap());
        }
        let headers = Headers::from(headers);
        let mut outcome = status(429);
        outcome.headers = Some(&headers);
        again(
            &policy.tries(100),
            outcome,
            n,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            time_left,
            SystemTime::UNIX_EPOCH,
            random,
        )
    }

    #[test]
    fn by_default_a_server_that_asks_120_seconds_ends_the_retries() {
        let decision = ceiling(Retry::standard(), Some("120"), 1, None, 0.5);
        assert_eq!(decision.wait, None);
        assert_eq!(decision.retry_after(), Some(Duration::from_secs(120)));
        // Sixty is still waited for: the ceiling is inclusive.
        let decision = ceiling(Retry::standard(), Some("60"), 1, None, 0.5);
        assert_eq!(decision.wait, Some(Duration::from_secs(60)));
    }

    #[test]
    fn a_raised_ceiling_waits_for_the_asked_wait_and_retries() {
        let policy = || Retry::standard().max_retry_after(Duration::from_secs(600));
        let decision = ceiling(policy(), Some("120"), 1, None, 0.5);
        assert_eq!(decision.wait, Some(Duration::from_secs(120)));
        assert_eq!(
            ceiling(policy(), Some("600"), 1, None, 0.5).wait,
            Some(Duration::from_secs(600))
        );
        // A rule's wait is bounded the same way.
        let ruled = policy().when(|_| Some(Duration::from_secs(300)));
        assert_eq!(
            ceiling(ruled, None, 1, None, 0.0).wait,
            Some(Duration::from_secs(300))
        );
    }

    #[test]
    fn a_wait_above_the_ceiling_ends_the_retries_and_keeps_what_was_asked() {
        let policy = || Retry::standard().max_retry_after(Duration::from_secs(100));
        let decision = ceiling(policy(), Some("101"), 1, None, 0.5);
        assert_eq!(decision.wait, None);
        assert_eq!(decision.header_wait, Some(Duration::from_secs(101)));
        let ruled = policy().when(|_| Some(Duration::from_millis(100_001)));
        let decision = ceiling(ruled, None, 1, None, 0.5);
        assert_eq!(decision.wait, None);
        assert_eq!(decision.rule_wait, Some(Duration::from_millis(100_001)));
        assert_eq!(
            ceiling(policy(), Some("100"), 1, None, 0.5).wait,
            Some(Duration::from_secs(100))
        );
    }

    #[test]
    fn a_zero_ceiling_allows_no_asked_wait() {
        let policy = || Retry::standard().max_retry_after(Duration::ZERO);
        assert_eq!(ceiling(policy(), Some("1"), 1, None, 0.5).wait, None);
        let ruled = policy().when(|_| Some(Duration::from_millis(1)));
        assert_eq!(ceiling(ruled, None, 1, None, 0.5).wait, None);
        // Nothing asked, or a Retry-After of zero: the random part alone.
        assert_eq!(
            ceiling(policy(), None, 1, None, 0.5).wait,
            Some(Duration::from_millis(500))
        );
        assert_eq!(
            ceiling(policy(), Some("0"), 1, None, 0.5).wait,
            Some(Duration::from_millis(500))
        );
    }

    #[test]
    fn the_random_part_keeps_its_schedule_whatever_the_ceiling() {
        for longest in [
            Duration::ZERO,
            Duration::from_secs(1),
            Duration::from_secs(600),
        ] {
            for (n, seconds) in [(1, 1), (2, 2), (3, 4), (7, 60), (10, 60), (99, 60)] {
                let policy = Retry::standard().max_retry_after(longest);
                assert_eq!(
                    ceiling(policy, None, n, None, 1.0).wait,
                    Some(Duration::from_secs(seconds)),
                    "{longest:?} {n}"
                );
            }
        }
    }

    #[test]
    fn a_raised_ceiling_still_yields_to_the_call_timeout() {
        let policy = || Retry::standard().max_retry_after(Duration::from_secs(600));
        let left = Some(Duration::from_secs(120));
        let decision = ceiling(policy(), Some("120"), 1, left, 0.5);
        assert_eq!(decision.wait, None);
        assert_eq!(decision.retry_after(), Some(Duration::from_secs(120)));
        assert_eq!(
            ceiling(policy(), Some("119"), 1, left, 0.5).wait,
            Some(Duration::from_secs(119))
        );
    }

    #[test]
    fn a_clone_keeps_the_ceiling() {
        let policy = Retry::<()>::standard().max_retry_after(Duration::from_secs(600));
        assert_eq!(
            ceiling(policy.clone(), Some("120"), 1, None, 0.5).wait,
            Some(Duration::from_secs(120))
        );
    }

    fn with_retry_after(value: &str, now: SystemTime) -> Option<Duration> {
        let mut headers = http::HeaderMap::new();
        headers.insert("retry-after", value.parse().unwrap());
        let headers = Headers::from(headers);
        let mut outcome = status(503);
        outcome.headers = Some(&headers);
        again(
            &Retry::standard(),
            outcome,
            1,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            None,
            now,
            0.5,
        )
        .wait
    }

    #[test]
    fn retry_accepts_rfc_leap_seconds_in_each_form() {
        // 2016-12-31 23:59:00 UTC, just before the leap second.
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_483_228_740);
        for text in [
            "Sat, 31 Dec 2016 23:59:60 GMT",
            "Saturday, 31-Dec-16 23:59:60 GMT",
            "Sat Dec 31 23:59:60 2016",
        ] {
            let mut headers = http::HeaderMap::new();
            headers.insert("retry-after", text.parse().unwrap());
            let headers = Headers::from(headers);
            let mut outcome = status(503);
            outcome.headers = Some(&headers);
            let decision = again(
                &Retry::standard(),
                outcome,
                1,
                &http::Method::GET,
                Idempotent::ByMethod,
                true,
                None,
                now,
                0.5,
            );
            assert_eq!(
                decision.header_wait,
                Some(Duration::from_secs(60)),
                "{text}"
            );
            assert_eq!(decision.wait, decision.header_wait, "{text}");
        }
    }

    #[test]
    fn retry_after_reads_all_three_http_date_forms() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(784111777);
        for date in [
            "Sun, 06 Nov 1994 08:49:49 GMT",
            "Sunday, 06-Nov-94 08:49:49 GMT",
            "Sun Nov  6 08:49:49 1994",
        ] {
            assert_eq!(
                with_retry_after(date, now),
                Some(Duration::from_secs(12)),
                "{date}"
            );
        }
    }

    // Two dates that check the rolling-century interpretation of a two-digit year.
    #[test]
    fn retry_after_rfc850_uses_the_supplied_clocks_century() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(3_155_760_000);
        assert_eq!(
            with_retry_after("Wednesday, 01-Jan-70 00:00:12 GMT", now),
            Some(Duration::from_secs(12))
        );
    }

    #[test]
    fn retry_after_rfc850_future_date_over_sixty_seconds_stops_today() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_794_441_600);
        assert_eq!(
            with_retry_after("Tuesday, 01-Jan-75 00:00:00 GMT", now),
            None
        );
        assert_eq!(with_retry_after("Tue, 01 Jan 2075 00:00:00 GMT", now), None);
        assert_eq!(with_retry_after("Tue Jan  1 00:00:00 2075", now), None);
    }

    #[test]
    fn retry_after_past_dates_and_invalid_text_keep_the_fixed_wait() {
        let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_794_441_600);
        for date in [
            "Sun, 06 Nov 1994 08:49:37 GMT",
            "Sunday, 06-Nov-94 08:49:37 GMT",
            "Sun Nov  6 08:49:37 1994",
            "Wed, 31 Dec 1969 00:00:00 GMT",
            "not a date",
        ] {
            assert_eq!(
                with_retry_after(date, now),
                Some(Duration::from_millis(500)),
                "{date}"
            );
        }
    }
    #[test]
    fn steps_seven_and_eight_backoff_deadline_and_jitter() {
        let policy = Retry::standard().tries(100);
        for (n, seconds) in [(1, 1), (2, 2), (3, 4), (7, 60), (99, 60)] {
            let wait = Duration::from_secs(seconds);
            assert_eq!(
                again(
                    &policy,
                    status(503),
                    n,
                    &http::Method::GET,
                    Idempotent::ByMethod,
                    true,
                    None,
                    SystemTime::UNIX_EPOCH,
                    1.0
                )
                .wait,
                Some(wait)
            );
            assert_eq!(
                again(
                    &policy,
                    status(503),
                    n,
                    &http::Method::GET,
                    Idempotent::ByMethod,
                    true,
                    Some(wait),
                    SystemTime::UNIX_EPOCH,
                    1.0
                )
                .wait,
                None
            );
        }
    }

    #[test]
    fn a_very_short_backoff_still_reaches_its_ceiling() {
        let schedule = Backoff {
            base: Duration::from_nanos(1),
            cap: Duration::from_secs(60),
            jitter: Jitter::None,
        };
        assert_eq!(schedule.wait(1, 0.0), Duration::from_nanos(1));
        assert_eq!(schedule.wait(34, 0.0), Duration::from_nanos(1 << 33));
        assert_eq!(schedule.wait(37, 0.0), Duration::from_secs(60));
        assert_eq!(schedule.wait(u32::MAX, 0.0), Duration::from_secs(60));
        let none = Backoff {
            base: Duration::ZERO,
            ..schedule
        };
        assert_eq!(none.wait(u32::MAX, 1.0), Duration::ZERO);
    }

    fn wait_after(policy: &Retry<()>, n: u32, random: f64) -> Option<Duration> {
        again(
            policy,
            status(503),
            n,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            None,
            SystemTime::UNIX_EPOCH,
            random,
        )
        .wait
    }

    #[test]
    fn backoff_sets_the_base_the_cap_and_the_random_share() {
        let ms = Duration::from_millis;
        let policy = |jitter| {
            Retry::standard()
                .tries(100)
                .backoff(ms(20), ms(100), jitter)
        };
        for (n, length) in [(1, 20), (2, 40), (3, 80), (4, 100), (99, 100)] {
            for (jitter, low, high) in [
                (Jitter::Full, 0, length),
                (Jitter::Half, length / 2, length),
                (Jitter::None, length, length),
            ] {
                let policy = policy(jitter);
                assert_eq!(wait_after(&policy, n, 0.0), Some(ms(low)), "{jitter:?} {n}");
                assert_eq!(
                    wait_after(&policy, n, 1.0),
                    Some(ms(high)),
                    "{jitter:?} {n}"
                );
            }
        }
        // A fraction that is not one counts as zero.
        assert_eq!(
            wait_after(&policy(Jitter::Full), 1, f64::NAN),
            Some(Duration::ZERO)
        );
    }

    #[test]
    fn backoff_takes_any_duration_without_overflow() {
        for (base, cap) in [
            (Duration::MAX, Duration::MAX),
            (Duration::from_nanos(1), Duration::MAX),
            (Duration::ZERO, Duration::ZERO),
            (Duration::MAX, Duration::ZERO),
        ] {
            for jitter in [Jitter::Full, Jitter::Half, Jitter::None] {
                let policy = Retry::standard().tries(u32::MAX).backoff(base, cap, jitter);
                for n in [1, 2, 64, u32::MAX - 1] {
                    for random in [0.0, 0.5, 1.0] {
                        assert!(wait_after(&policy, n, random).unwrap() <= cap);
                    }
                }
            }
        }
    }

    #[test]
    fn backoff_never_shortens_a_requested_wait() {
        let policy = Retry::standard()
            .backoff(Duration::ZERO, Duration::ZERO, Jitter::None)
            .when(|_| Some(Duration::from_secs(5)));
        assert_eq!(wait_after(&policy, 1, 1.0), Some(Duration::from_secs(5)));
    }

    #[test]
    fn an_exact_rule_has_no_random_part_and_still_yields_to_retry_after() {
        let policy = Retry::standard().when_exactly(|_| Some(Duration::ZERO));
        assert_eq!(wait_after(&policy, 1, 1.0), Some(Duration::ZERO));
        // The first rule that returns a wait decides, exact or not.
        let policy = Retry::standard()
            .when(|_| Some(Duration::ZERO))
            .when_exactly(|_| Some(Duration::ZERO));
        assert_eq!(wait_after(&policy, 1, 1.0), Some(Duration::from_secs(1)));
        let mut map = http::HeaderMap::new();
        map.insert("retry-after", "7".parse().unwrap());
        let headers = Headers::from(map);
        let mut outcome = status(503);
        outcome.headers = Some(&headers);
        let policy = Retry::standard().when_exactly(|_| Some(Duration::ZERO));
        assert_eq!(decide(&policy, outcome), Some(Duration::from_secs(7)));
    }

    #[test]
    fn tried_counts_the_earlier_statuses() {
        let earlier = [503, 401, 503].map(|code| http::StatusCode::from_u16(code).unwrap());
        let seen = Arc::new(std::sync::Mutex::new(Vec::new()));
        let record = seen.clone();
        let policy = Retry::<()>::standard().tries(9).when(move |tried| {
            let mut record = record.lock().unwrap();
            record.extend([503, 401, 200].map(|status| tried.earlier(status)));
            None
        });
        again_after(
            &policy,
            status(503),
            &earlier,
            4,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            None,
            SystemTime::UNIX_EPOCH,
            0.5,
        );
        assert_eq!(*seen.lock().unwrap(), [2, 1, 0]);
    }

    #[test]
    fn oversized_rule_wait_is_retained_and_the_rule_is_called_once() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        let count = Arc::new(AtomicUsize::new(0));
        let seen = count.clone();
        let retry = Retry::standard().when(move |_| {
            seen.fetch_add(1, Ordering::SeqCst);
            Some(Duration::from_secs(90))
        });
        let decision = again(
            &retry,
            status(429),
            1,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            None,
            SystemTime::UNIX_EPOCH,
            0.0,
        );
        assert_eq!(decision.wait, None);
        assert_eq!(decision.header_wait, None);
        assert_eq!(decision.rule_wait, Some(Duration::from_secs(90)));
        assert_eq!(decision.retry_after(), Some(Duration::from_secs(90)));
        assert_eq!(decision.retry_after(), Some(Duration::from_secs(90)));
        assert_eq!(count.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn decision_keeps_header_and_first_rule_wait_and_reports_the_longer_one() {
        let mut h = http::HeaderMap::new();
        h.insert("retry-after", "30".parse().unwrap());
        let headers = Headers::from(h);
        let mut outcome = status(503);
        outcome.headers = Some(&headers);
        let policy = Retry::standard()
            .when(|_| None)
            .when(|_| Some(Duration::from_secs(45)))
            .when(|_| panic!("the first rule giving a wait wins"));
        let decision = again(
            &policy,
            outcome,
            1,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            None,
            SystemTime::UNIX_EPOCH,
            0.0,
        );
        assert_eq!(decision.header_wait, Some(Duration::from_secs(30)));
        assert_eq!(decision.rule_wait, Some(Duration::from_secs(45)));
        assert_eq!(decision.retry_after(), Some(Duration::from_secs(45)));
        assert_eq!(decision.wait, Some(Duration::from_secs(45)));
        assert_eq!(
            Decision {
                header_wait: Some(Duration::from_secs(50)),
                ..decision
            }
            .retry_after(),
            Some(Duration::from_secs(50))
        );
    }

    #[test]
    fn a_stopped_decision_keeps_the_header_without_asking_a_rule() {
        let mut h = http::HeaderMap::new();
        h.insert("retry-after", "30".parse().unwrap());
        let headers = Headers::from(h);
        let mut outcome = status(503);
        outcome.headers = Some(&headers);
        let decision = again(
            &Retry::standard()
                .tries(1)
                .when(|_| panic!("budget exhausted")),
            outcome,
            1,
            &http::Method::GET,
            Idempotent::ByMethod,
            true,
            None,
            SystemTime::UNIX_EPOCH,
            0.0,
        );
        assert_eq!(decision.wait, None);
        assert_eq!(decision.rule_wait, None);
        assert_eq!(decision.retry_after(), Some(Duration::from_secs(30)));
    }
    #[test]
    fn only_a_refusal_with_a_listed_status_opens_the_post_gate() {
        let policy = Retry::<()>::standard().not_applied_on(429);
        for (kind, class, status, retries) in [
            (Kind::Transport, Some(Class::Body), 429, false),
            (Kind::Transport, Some(Class::Timeout), 429, false),
            (Kind::Transport, Some(Class::Body), 200, false),
            (Kind::Refused, None, 429, true),
        ] {
            let decision = again(
                &policy,
                Outcome {
                    kind,
                    class,
                    status: Some(http::StatusCode::from_u16(status).unwrap()),
                    headers: None,
                    problem: None,
                },
                1,
                &http::Method::POST,
                Idempotent::ByMethod,
                true,
                None,
                SystemTime::UNIX_EPOCH,
                0.5,
            );
            assert_eq!(decision.wait.is_some(), retries);
        }
    }
}
