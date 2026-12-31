//! The single error type of a client.

use crate::answer::Headers;
use crate::read::Place;
use crate::transport::{RequestFailure, TransportError};
use std::borrow::Cow;
use std::fmt;
use std::time::Duration;

/// A cause retained by the call; custom sources must themselves be safe to inspect.
pub(crate) type Source = Box<dyn std::error::Error + Send + Sync>;

#[derive(Clone, Copy)]
/// Where a description places an input whose serialized shape is unsuitable.
pub(crate) enum ValuePlace {
    Host,
    Path,
    Query,
    Header,
    Body,
}

/// Fixed build failures; string arguments are names from the description.
#[derive(Clone)]
pub(crate) enum BuildFailure {
    Http,
    UrlLength,
    Base,
    ReplacementBase,
    NextUrl,
    UserInformation,
    TransferUrl,
    Host(&'static str),
    Path(&'static str),
    Shape {
        input: &'static str,
        slot: ValuePlace,
    },
    Nonfinite(&'static str),
    Header(&'static str),
    Description(&'static str),
    TooManyHeaders,
    Body,
    BodyDepth(String),
    Entry(&'static str),
    InspectStream,
    SpentStream,
    Origin,
    ContentLength,
    RepeatableEdit,
}

#[derive(Clone)]
/// Fixed answer failures; a decoder location contains schema names and indexes only.
pub(crate) enum MismatchFailure {
    ContentType,
    BodyLimit,
    Decode {
        place: Place,
        unexpected_label: bool,
    },
    Empty {
        unexpected_label: bool,
    },
    NoArm,
    NextPage,
    // The pager asked for a request that an earlier page, not the last one, already made.
    PageCycle,
    TooManyPages(u32),
    Arm,
    // What an arm or a pager decoded itself (`Fail::from_read`): said of the decoder's input,
    // never of the body, which Concord does not verify the input to be.
    InputContentType,
    InputLimit,
    InputDecode {
        place: Place,
    },
    InputEmpty,
    // What a reader of records found after the head, with the record that the body counted.
    Record {
        record: usize,
        fault: RecordFaultKind,
    },
    // The body ended cleanly before the record that ends the stream.
    EndedEarly,
}

/// What is wrong with one record, as `RecordFault` says it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum RecordFaultKind {
    TooLarge,
    NotUtf8,
    NotDecoded,
    DoesNotFit,
}

#[derive(Clone, Copy)]
/// Which clock owned by Concord ended the exchange.
pub(crate) enum Clock {
    Idle,
    DescriptionIdle,
    Attempt,
    Total,
    Pages,
}

#[derive(Clone, Copy)]
enum Connection {
    Refused,
    Reset,
    Dns,
    Lost,
    Other,
}

enum Note {
    Build(BuildFailure),
    Transport(Class, Connection),
    Request(RequestFailure),
    Clock(Clock, Duration),
    ConnectTimeout(Option<Duration>),
    Refused,
    Mismatch(MismatchFailure),
}

impl Note {
    // The single vocabulary for every line, including structured reader causes.
    fn fmt(&self, f: &mut fmt::Formatter<'_>, status: Option<http::StatusCode>) -> fmt::Result {
        match self {
            Self::Build(failure) => match failure {
                BuildFailure::Http => f.write_str("the HTTP client could not be built"),
                BuildFailure::UrlLength => f.write_str("the URL is too long to be sent"),
                BuildFailure::NextUrl => {
                    f.write_str("the URL passed to at_url could not be parsed")
                }
                BuildFailure::UserInformation => {
                    f.write_str("the URL passed to at_url holds a user name or a password")
                }
                BuildFailure::TransferUrl => f.write_str("the transfer URL could not be used"),
                BuildFailure::Base => f.write_str("the base is not a usable URL"),
                BuildFailure::ReplacementBase => {
                    f.write_str("the base is not a usable URL (with_base)")
                }
                BuildFailure::Host(input) => {
                    write!(f, "input {input} cannot be used in this host label")
                }
                BuildFailure::Path(input) => {
                    write!(f, "input {input} is empty or produces a dot path segment")
                }
                BuildFailure::Shape { input, slot } => {
                    let slot = match slot {
                        ValuePlace::Host => "a host or port",
                        ValuePlace::Path => "a path",
                        ValuePlace::Query => "a query",
                        ValuePlace::Header => "a header",
                        ValuePlace::Body => "a body",
                    };
                    write!(f, "input {input} cannot be serialized into {slot}")
                }
                BuildFailure::Nonfinite(input) => write!(f, "input {input} is not a finite number"),
                BuildFailure::Header(name) => {
                    write!(f, "the value of header {name} is invalid")
                }
                BuildFailure::Description(what) => {
                    write!(f, "the description is not valid ({what})")
                }
                BuildFailure::TooManyHeaders => f.write_str("the request has too many headers"),
                BuildFailure::BodyDepth(input) => {
                    write!(f, "input {input} cannot be serialized into a body")
                }
                BuildFailure::Body => f.write_str("the body could not be constructed"),
                BuildFailure::Entry(input) => write!(f, "input {input} could not be evaluated"),
                BuildFailure::InspectStream => {
                    f.write_str("request() cannot take a one-shot body stream (use into_request)")
                }
                BuildFailure::SpentStream => {
                    f.write_str("the one-shot body stream cannot be used in this request")
                }
                BuildFailure::Origin => f.write_str("the URL leaves the origin of the call"),
                BuildFailure::ContentLength => {
                    f.write_str("the content-length does not match the body length")
                }
                BuildFailure::RepeatableEdit => {
                    f.write_str("an edit replaced or removed a repeatable body")
                }
            },
            Self::Transport(Class::Connect, connection) => f.write_str(match connection {
                Connection::Refused => "connection refused",
                Connection::Reset => "connection failed",
                Connection::Dns => "the host name could not be resolved",
                Connection::Lost => "connection lost before a response",
                Connection::Other => "no connection",
            }),
            Self::Transport(Class::Timeout, _) => {
                f.write_str("the transport reported a timeout")?;
                if let Some(status) = status {
                    write!(f, " after status {}", status.as_u16())?;
                }
                Ok(())
            }
            Self::Transport(Class::Body, _) => {
                if let Some(status) = status {
                    write!(
                        f,
                        "the response body could not be read after status {}",
                        status.as_u16()
                    )?;
                } else {
                    f.write_str("the body could not be read")?;
                }
                Ok(())
            }
            Self::Transport(Class::Blocked, _) => {
                f.write_str("the request was blocked before it was sent")
            }
            Self::Transport(Class::Other, _) => f.write_str("the transport failed"),
            Self::Request(RequestFailure::Head) => {
                f.write_str("the response status line or headers could not be parsed")
            }
            Self::Request(RequestFailure::Body) => f.write_str("the body of the request failed"),
            Self::ConnectTimeout(duration) => {
                f.write_str("no connection")?;
                if let Some(duration) = duration {
                    f.write_str(" after ")?;
                    seconds(f, *duration)?;
                    f.write_str(" s")?;
                }
                f.write_str(" (the connect timeout of the HTTP client)")
            }
            Self::Clock(clock, duration) => {
                match clock {
                    Clock::Idle | Clock::DescriptionIdle if status.is_some() => {
                        f.write_str("no body data for ")?;
                    }
                    Clock::Idle | Clock::DescriptionIdle => f.write_str("no response for ")?,
                    Clock::Attempt => f.write_str("the attempt took longer than ")?,
                    Clock::Total => f.write_str("the call took longer than ")?,
                    Clock::Pages => f.write_str("the pages took longer than ")?,
                }
                seconds(f, *duration)?;
                f.write_str(" s")?;
                if matches!(clock, Clock::Idle | Clock::DescriptionIdle) {
                    if let Some(status) = status {
                        write!(f, " after status {}", status.as_u16())?;
                    }
                }
                f.write_str(match clock {
                    Clock::Idle => " (with_idle_timeout changes it)",
                    Clock::DescriptionIdle => " (with_idle_timeout on the call changes it)",
                    Clock::Attempt => " (with_attempt_timeout)",
                    Clock::Total => " (with_timeout)",
                    Clock::Pages => " (with_total_timeout)",
                })
            }
            Self::Refused => Ok(()),
            Self::Mismatch(failure) => match failure {
                MismatchFailure::ContentType => {
                    f.write_str("the content type is not the one the reader expects")
                }
                MismatchFailure::BodyLimit => {
                    f.write_str("the body exceeds the reader's size limit")
                }
                MismatchFailure::Empty { unexpected_label } => {
                    f.write_str("the body is empty")?;
                    if *unexpected_label {
                        f.write_str(" (unexpected content type)")?;
                    }
                    Ok(())
                }
                MismatchFailure::Decode {
                    place,
                    unexpected_label,
                } => {
                    let root = place.to_string().is_empty();
                    if root {
                        f.write_str("the body")?;
                    } else {
                        write!(f, "{place}")?;
                    }
                    f.write_str(" could not be decoded")?;
                    if *unexpected_label {
                        f.write_str(" (unexpected content type)")?;
                    }
                    Ok(())
                }
                MismatchFailure::NoArm => f.write_str("no arm matches this status"),
                MismatchFailure::NextPage => f.write_str("the next page cannot be requested"),
                MismatchFailure::PageCycle => {
                    f.write_str("the next page is one that was already requested")
                }
                MismatchFailure::TooManyPages(max) => {
                    write!(f, "the list goes on after {max} pages (with_max_pages)")
                }
                MismatchFailure::Arm => f.write_str("the status arm rejected the response"),
                MismatchFailure::InputContentType => {
                    f.write_str("the decoder rejected the content type of its input")
                }
                MismatchFailure::InputLimit => {
                    f.write_str("the decoder's input exceeds the decoder's size limit")
                }
                MismatchFailure::InputDecode { place } => {
                    if place.to_string().is_empty() {
                        f.write_str("the decoder's input could not be decoded")
                    } else {
                        write!(f, "{place} could not be decoded")
                    }
                }
                MismatchFailure::InputEmpty => f.write_str("the decoder's input is empty"),
                MismatchFailure::Record { record, fault } => {
                    write!(f, "record {record} ")?;
                    f.write_str(match fault {
                        RecordFaultKind::TooLarge => "exceeds the reader's size limit",
                        RecordFaultKind::NotUtf8 => "is not UTF-8",
                        RecordFaultKind::NotDecoded => "could not be decoded",
                        RecordFaultKind::DoesNotFit => "does not fit the stream",
                    })
                }
                MismatchFailure::EndedEarly => f.write_str("the body ended before its last record"),
            },
        }
    }
}

fn seconds(f: &mut fmt::Formatter<'_>, duration: Duration) -> fmt::Result {
    write!(f, "{}", duration.as_secs())?;
    if duration.subsec_nanos() != 0 {
        let fraction = format!("{:09}", duration.subsec_nanos());
        write!(f, ".{}", fraction.trim_end_matches('0'))?;
    }
    Ok(())
}

struct ReaderCause(Note);

impl fmt::Display for ReaderCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f, None)
    }
}
impl fmt::Debug for ReaderCause {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}
impl std::error::Error for ReaderCause {}

fn connection(source: Option<&(dyn std::error::Error + 'static)>) -> Connection {
    let mut source = source;
    let mut dns = false;
    while let Some(cause) = source {
        if let Some(error) = cause.downcast_ref::<reqwest::Error>() {
            dns |= error.is_dns();
        }
        if let Some(error) = cause.downcast_ref::<std::io::Error>() {
            use std::io::ErrorKind::*;
            match error.kind() {
                ConnectionRefused => return Connection::Refused,
                ConnectionReset | ConnectionAborted | BrokenPipe | NotConnected | UnexpectedEof => {
                    return Connection::Reset
                }
                _ => {}
            }
        }
        source = cause.source();
    }
    if dns {
        Connection::Dns
    } else {
        Connection::Other
    }
}

/// The error that a call returns when it cannot return its value.
///
/// `E` is the API's own problem type, chosen by the client's author.
/// Printing an error (`{e}`) shows names only: its kind, the status, the endpoint, and a
/// cause in fixed wording, but never a URL, a header value, a body or a secret.
/// [`details`](Error::details) prints the values when you ask for them.
pub struct Error<E = ()> {
    inner: Box<Inner<E>>,
}

struct Inner<E> {
    kind: Kind,
    endpoint: &'static str,
    problem: Option<E>,
    status: Option<http::StatusCode>,
    headers: Option<Headers>,
    body: Option<Box<[u8]>>,
    kept: Option<Kept>,
    retry_after: Option<Duration>,
    tries: u32,
    note: Note,
    source: Option<Source>,
    reason: Option<Cow<'static, str>>,
    reader_details: Option<String>,
    from_byte_stream: bool,
    // The kept bytes are a decoder's input, not verified to be this response's body.
    decoder_input: bool,
    // No byte of the call's request was written: see `request_not_sent`.
    not_sent: bool,
    // The status of the last earlier attempt that had one, when this one has none.
    previous_status: Option<http::StatusCode>,
    // Why the body of a refusal is not the API's own problem.
    problem_error: Option<Source>,
}

/// The kind of an error: what went wrong, in four cases.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kind {
    /// The request could not be built.
    Build,
    /// No response, or a response that broke off before the end of a body that the call needed.
    Transport,
    /// The API rejected the request: a status that the endpoint assigns no meaning to, or the API's own problem.
    Refused,
    /// The response is not what the client promised: it does not decode, it is too large, or the client's status handling rejected it.
    Mismatch,
}

/// The kind of network failure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Class {
    /// A connection failed on any hop.
    Connect,
    /// A timeout expired: `idle_timeout`, `timeout`, or one that the transport reports.
    Timeout,
    /// The body broke off, or ended before its announced size.
    Body,
    /// A middleware layer or the transport stopped the request before it was sent.
    Blocked,
    /// Anything else.
    Other,
}

/// The state of the body that an error keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Kept {
    /// The whole body.
    Complete,
    /// The first 64 KiB of a longer body.
    Cut,
    /// What had arrived when the body broke off.
    Interrupted,
}

// The names that these constructors take are names of the program, never values.
impl<E> Error<E> {
    fn new(kind: Kind, endpoint: &'static str, tries: u32, note: Note) -> Self {
        Self {
            inner: Box::new(Inner {
                kind,
                endpoint,
                tries,
                note,
                problem: None,
                status: None,
                headers: None,
                body: None,
                kept: None,
                retry_after: None,
                source: None,
                reason: None,
                reader_details: None,
                from_byte_stream: false,
                decoder_input: false,
                not_sent: false,
                previous_status: None,
                problem_error: None,
            }),
        }
    }

    /// A build failure with names from the description only; no attempt was entered.
    pub(crate) fn build(endpoint: &'static str, failure: BuildFailure) -> Self {
        Self::new(Kind::Build, endpoint, 0, Note::Build(failure))
    }

    /// The shared default HTTP client could not be constructed.
    pub(crate) fn http(endpoint: &'static str, source: Source) -> Self {
        let mut error = Self::build(endpoint, BuildFailure::Http);
        error.inner.source = Some(source);
        error
    }

    /// A returned URL was refused before the call was built or sent.
    pub(crate) fn transfer_url(endpoint: &'static str, source: Source) -> Self {
        let mut error = Self::build(endpoint, BuildFailure::TransferUrl);
        error.inner.source = Some(source);
        error
    }

    /// A body expression failed. Its free text is confined to the source.
    pub(crate) fn build_source(endpoint: &'static str, mut source: Source) -> Self {
        let mut cause: Option<&(dyn std::error::Error + 'static)> = Some(&*source);
        let mut failure = BuildFailure::Body;
        for _ in 0..128 {
            let Some(current) = cause else {
                break;
            };
            if let Some(input) = current
                .downcast_ref::<crate::body::WriteError>()
                .and_then(crate::body::WriteError::depth_input)
            {
                failure = BuildFailure::BodyDepth(input.to_owned());
                break;
            }
            cause = current.source();
        }
        let source = loop {
            match source.downcast::<crate::body::WriteError>() {
                Ok(writer) => source = writer.into_source(),
                Err(format) => break format,
            }
        };
        let mut error = Self::build(endpoint, failure);
        error.inner.source = Some(source);
        error
    }

    /// An entry expression failed; its program name is printed and its cause retained.
    pub(crate) fn entry_source(
        endpoint: &'static str,
        input: &'static str,
        source: Source,
    ) -> Self {
        let mut error = Self::build(endpoint, BuildFailure::Entry(input));
        error.inner.source = Some(source);
        error
    }

    /// A failure reported by a middleware or transport, with its original safe source.
    pub(crate) fn transport(endpoint: &'static str, tries: u32, failure: TransportError) -> Self {
        if let Some(timeout) = failure.clock_timeout() {
            let (clock, duration) = match timeout {
                crate::answer::BodyTimeout::Idle(duration) => (Clock::Idle, duration),
                crate::answer::BodyTimeout::IdleFromDescription(duration) => {
                    (Clock::DescriptionIdle, duration)
                }
                crate::answer::BodyTimeout::Attempt(duration) => (Clock::Attempt, duration),
                crate::answer::BodyTimeout::Total(duration) => (Clock::Total, duration),
            };
            return Self::clock(endpoint, tries, clock, duration);
        }
        let connect_timeout = failure.connect_timeout();
        let connection_kind = failure.connection_kind();
        let request_failure = failure.request_failure();
        let not_sent = failure.states_not_sent();
        let lost = failure.lost();
        let (class, source) = failure.into_parts();
        let connection = match connection_kind {
            Some(std::io::ErrorKind::ConnectionRefused) => Connection::Refused,
            Some(_) => Connection::Reset,
            None => match connection(source.as_deref().map(|source| source as _)) {
                Connection::Other if lost => Connection::Lost,
                connection => connection,
            },
        };
        let mut error = Self::new(
            Kind::Transport,
            endpoint,
            tries,
            match connect_timeout {
                Some(duration) => Note::ConnectTimeout(duration),
                None => match request_failure {
                    Some(failure) => Note::Request(failure),
                    None => Note::Transport(class, connection),
                },
            },
        );
        error.inner.source = source;
        error.inner.not_sent = not_sent;
        error
    }

    /// Something of the call may have been written after all: an earlier attempt, an
    /// earlier page, or another send within the attempt.
    pub(crate) fn sent_before(mut self) -> Self {
        self.inner.not_sent = false;
        self
    }

    /// A failure while reading a wanted body, retaining the answer's head.
    /// the known head makes this Body regardless of the source's I/O kind, except a timeout
    /// that the transport reports. Concord's own body clocks use `clock` instead.
    pub(crate) fn transport_after_head(
        endpoint: &'static str,
        tries: u32,
        status: http::StatusCode,
        headers: Headers,
        failure: TransportError,
    ) -> Self {
        let (class, source) = failure.into_parts();
        let class = match class {
            Class::Timeout => Class::Timeout,
            _ => Class::Body,
        };
        let mut error = Self::new(
            Kind::Transport,
            endpoint,
            tries,
            Note::Transport(class, Connection::Other),
        )
        .with_response(status, headers);
        error.inner.source = source;
        error
    }

    /// Keep the status of an earlier attempt, for an error that has none of its own.
    pub(crate) fn with_previous_status(mut self, status: Option<http::StatusCode>) -> Self {
        if self.inner.status.is_none() {
            self.inner.previous_status = status;
        }
        self
    }

    /// Why the problem reader rejected the body of this refusal: a value-free cause, and the
    /// decoder's own message for `details`.
    pub(crate) fn with_problem_error(
        mut self,
        failure: MismatchFailure,
        details: Option<String>,
    ) -> Self {
        self.inner.problem_error = Some(Box::new(ReaderCause(Note::Mismatch(failure))));
        match details {
            Some(details) => self.with_reader_details(details),
            None => self,
        }
    }

    /// One of Concord's own clocks expired, rather than a transport-reported timeout.
    pub(crate) fn clock(
        endpoint: &'static str,
        tries: u32,
        clock: Clock,
        duration: Duration,
    ) -> Self {
        Self::new(
            Kind::Transport,
            endpoint,
            tries,
            Note::Clock(clock, duration),
        )
    }

    /// A refused answer, optionally decoded as the API's own problem.
    pub(crate) fn refused(
        endpoint: &'static str,
        tries: u32,
        status: http::StatusCode,
        headers: Headers,
        problem: Option<E>,
    ) -> Self {
        let mut error =
            Self::new(Kind::Refused, endpoint, tries, Note::Refused).with_response(status, headers);
        error.inner.problem = problem;
        error
    }

    /// A mismatch, described only by structured program names and fixed failure kinds.
    pub(crate) fn mismatch(
        endpoint: &'static str,
        tries: u32,
        status: http::StatusCode,
        headers: Headers,
        failure: MismatchFailure,
    ) -> Self {
        let source = match &failure {
            MismatchFailure::ContentType
            | MismatchFailure::BodyLimit
            | MismatchFailure::Empty { .. }
            | MismatchFailure::Decode { .. }
            | MismatchFailure::InputContentType
            | MismatchFailure::InputLimit
            | MismatchFailure::InputDecode { .. }
            | MismatchFailure::InputEmpty
            | MismatchFailure::Record { .. }
            | MismatchFailure::EndedEarly => {
                Some(Box::new(ReaderCause(Note::Mismatch(failure.clone()))) as Source)
            }
            _ => None,
        };
        let mut error = Self::new(Kind::Mismatch, endpoint, tries, Note::Mismatch(failure))
            .with_response(status, headers);
        error.inner.source = source;
        error
    }

    /// Retain a head, including for a broken body or a clock that expired after the head.
    pub(crate) fn with_response(mut self, status: http::StatusCode, headers: Headers) -> Self {
        self.inner.status = Some(status);
        self.inner.headers = Some(headers);
        self
    }

    /// Copy bounded evidence into its own allocation. An interrupted body stays interrupted.
    pub(crate) fn with_body(mut self, body: &[u8], kept: Kept) -> Self {
        let prefix = body
            // These constant byte limits fit usize on supported 32/64-bit targets.
            .get(..body.len().min(64 * crate::KIB))
            .unwrap_or_default();
        self.inner.body = Some(prefix.into());
        // These constant byte limits fit usize on supported 32/64-bit targets.
        self.inner.kept = Some(if body.len() > 64 * crate::KIB && kept == Kept::Complete {
            Kept::Cut
        } else {
            kept
        });
        self
    }

    /// Record the already-evaluated waits. No header or retry rule is asked here.
    pub(crate) fn with_retry_after(
        mut self,
        header: Option<Duration>,
        rule: Option<Duration>,
    ) -> Self {
        self.inner.retry_after = header.max(rule);
        self
    }

    /// Reader free text is copied into a bounded allocation and is only printed by details.
    pub(crate) fn with_reader_details(mut self, details: String) -> Self {
        self.inner.reader_details = Some(crate::__private::cut_details(details));
        self
    }

    /// The fixed reason of a mapping that rejected a record: `reason()` and `details()` only.
    pub(crate) fn with_fixed_reason(mut self, reason: &'static str) -> Self {
        self.inner.reason = Some(Cow::Borrowed(reason));
        self
    }
}

impl<E> Error<E> {
    /// Returns the kind of the error.
    pub fn kind(&self) -> Kind {
        self.inner.kind
    }

    /// Returns the name of the endpoint: `riot.matches.get`.
    pub fn endpoint(&self) -> &'static str {
        self.inner.endpoint
    }

    /// Returns the status of the response, if one arrived.
    pub fn status(&self) -> Option<http::StatusCode> {
        self.inner.status
    }

    /// Returns the status of the last earlier attempt that received a response, when the
    /// attempt that ended the call received none: a `503`, then a timeout.
    ///
    /// `None` when [`status`](Error::status) is present, and when no attempt had a response.
    pub fn previous_status(&self) -> Option<http::StatusCode> {
        self.inner.previous_status
    }

    /// Returns whether the response had this status: `e.is_status(404)`.
    pub fn is_status(&self, status: u16) -> bool {
        self.status().is_some_and(|s| s == status)
    }

    /// Returns the headers of the response, if one arrived.
    pub fn headers(&self) -> Option<&Headers> {
        self.inner.headers.as_ref()
    }

    /// Returns the wait that Concord recorded when it decided about another attempt: the longer
    /// of the response’s `Retry-After` and the wait requested by the first `when` rule that
    /// returned one, for the attempt that was not made.
    ///
    /// Both waits are recorded when the retry decision is made: this method neither reads the
    /// header again nor calls any rule, and a `Retry-After` date was measured against the
    /// system clock at that decision. The `when` rules are asked only when an attempt is left,
    /// the request can be sent again and may be repeated, the failure is one that a policy may
    /// retry, and no `unless` rule stopped it; otherwise this is the `Retry-After` alone. A
    /// recorded wait does not mean that an attempt followed: a wait over 60 seconds, or one
    /// that would not end before the call's `timeout`, ends the retries.
    ///
    /// An error for which no retry decision was made, such as a Build error before the first
    /// attempt or the error of a pager, returns `None`.
    ///
    /// For the header alone, use [`Headers::retry_after`] on [`headers`](Error::headers): it
    /// reads `Retry-After` when it is called, and knows no rule.
    pub fn retry_after(&self) -> Option<std::time::Duration> {
        self.inner.retry_after
    }

    /// Returns the start of the body, if one was kept: at most 64 KiB, in a buffer of its own.
    ///
    /// After an arm or a pager that returned [`Fail::from_read`], it is the decoder's input
    /// instead, which [`details`](Error::details) names `decoder input`.
    pub fn body(&self) -> Option<&[u8]> {
        self.inner.body.as_deref()
    }

    /// Returns the state of [`body`](Error::body), if one was kept.
    ///
    /// After an arm or a pager that returned [`Fail::from_read`], it is the state of the
    /// decoder's input instead: `Cut` there means that a reader's limit cut that input, at the
    /// length that `body()` returns.
    pub fn kept(&self) -> Option<Kept> {
        self.inner.kept
    }

    /// Returns the API's own typed problem, if the API rejected the request with a problem body.
    pub fn problem(&self) -> Option<&E> {
        self.inner.problem.as_ref()
    }

    /// Returns why [`problem`](Error::problem) is absent, when the whole body of a refusal
    /// arrived and the client's problem reader rejected it: the page of a proxy instead of the
    /// API's own problem, for example, or a problem type that does not fit the API.
    ///
    /// Its text names a place in your type at most, never a value of the body. The decoder's
    /// own message is in [`details`](Error::details).
    pub fn problem_error(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.inner.problem_error.as_deref().map(|error| error as _)
    }

    /// Takes the API's own problem out of the error, or returns the error unchanged if it holds none.
    pub fn into_problem(mut self) -> Result<E, Error<E>> {
        match self.inner.problem.take() {
            Some(problem) => Ok(problem),
            None => Err(self),
        }
    }

    /// Maps the problem with a function, keeping the rest of the error.
    pub fn map_problem<F>(self, map: impl FnOnce(E) -> F) -> Error<F> {
        self.map_optional_problem(|problem| problem.map(map))
    }

    /// Change a problem-free stream error's type without changing its note or cause.
    pub(crate) fn without_problem<F>(self) -> Error<F> {
        self.map_optional_problem(|_| None)
    }

    fn map_optional_problem<F>(self, map: impl FnOnce(Option<E>) -> Option<F>) -> Error<F> {
        let Inner {
            kind,
            endpoint,
            problem,
            status,
            headers,
            body,
            kept,
            retry_after,
            tries,
            note,
            source,
            reason,
            reader_details,
            from_byte_stream,
            decoder_input,
            not_sent,
            previous_status,
            problem_error,
        } = *self.inner;
        Error {
            inner: Box::new(Inner {
                kind,
                endpoint,
                problem: map(problem),
                status,
                headers,
                body,
                kept,
                retry_after,
                tries,
                note,
                source,
                reason,
                reader_details,
                from_byte_stream,
                decoder_input,
                not_sent,
                previous_status,
                problem_error,
            }),
        }
    }

    pub(crate) fn mark_byte_stream(mut self) -> Self {
        self.inner.from_byte_stream = true;
        self
    }

    pub(crate) fn is_from_byte_stream(&self) -> bool {
        self.inner.from_byte_stream
    }

    /// Marks the kept bytes as the input of a decoder that an arm or a pager ran.
    pub(crate) fn mark_decoder_input(mut self) -> Self {
        self.inner.decoder_input = self.inner.body.is_some();
        self
    }

    /// Returns how many attempts entered the middleware chain. A middleware layer may send
    /// more than once within one attempt. A response read separately reports zero.
    pub fn tries(&self) -> u32 {
        self.inner.tries
    }

    /// Returns the kind of network failure, for a Transport error.
    pub fn class(&self) -> Option<Class> {
        match self.inner.note {
            Note::Transport(class, _) => Some(class),
            Note::Request(_) => Some(Class::Other),
            Note::Clock(_, _) => Some(Class::Timeout),
            Note::ConnectTimeout(_) => Some(Class::Timeout),
            _ => None,
        }
    }

    /// Returns `true` if a timeout expired (the class is [`Class::Timeout`]).
    pub fn is_timeout(&self) -> bool {
        self.class() == Some(Class::Timeout)
    }

    /// Returns `true` when Concord states that no byte of this call's request was written to
    /// the network, on any attempt and any page. `false` means that it may have been, or that
    /// Concord cannot tell: it does not mean that the request arrived.
    ///
    /// It reads what a transport or a middleware stated with
    /// [`TransportError::not_sent`](crate::transport::TransportError::not_sent), under the conditions below.
    ///
    /// It is stated for a Transport error only, when the failure that ends the call states
    /// it, every send that Concord saw during that attempt ended with a failure that states
    /// it (a middleware layer may also state it itself and send nothing), no copy of the
    /// attempt's `TryInfo` is still held when the attempt ends, and no earlier attempt or
    /// page may have written anything. A failure states it when:
    ///
    /// - the request was [`Blocked`](Class::Blocked) before it was sent;
    /// - [`Http`](crate::Http), the default transport, could not make a connection for it: the
    ///   host name did not resolve, the connection was refused, the TLS handshake failed or the
    ///   connect timeout expired;
    /// - your own transport or middleware stated it with
    ///   [`TransportError::not_sent`](crate::transport::TransportError::not_sent).
    ///
    /// Every other error of [`Http`](crate::Http), and every error of a `reqwest::Client`,
    /// leaves delivery unknown.
    /// A timeout of the call or response, a send dropped before it returned, and a second
    /// send through the same chain after a response also make this `false`, whatever
    /// `TryInfo` a middleware passed with that send. So does a `TryInfo` that is still held
    /// when the attempt ends,
    /// for example by a task that a middleware started: a send made with it could still
    /// write. A send that a middleware makes entirely outside the chain, with a transport of
    /// its own and without the attempt's `TryInfo`, is not seen: that is its author's
    /// responsibility.
    ///
    /// A caller may rely on it to reuse what the request carried: `RenewalError::from_call`
    /// does, so that `Rotating` sends the same refresh token again. A false `true` makes that
    /// token be used twice, and a server that sees it may revoke every session of the
    /// account.
    ///
    /// The retry policy does not read it.
    pub fn request_not_sent(&self) -> bool {
        self.inner.kind == Kind::Transport && self.inner.not_sent
    }

    /// Returns a reason supplied by the author, for example through `mismatch`.
    /// A failed body read returns `None`; decoder messages are in `details()`.
    pub fn reason(&self) -> Option<&str> {
        self.inner.reason.as_deref()
    }

    /// Returns everything the error holds, values included, as one string that you print when
    /// you choose: the line of `{e}`, the reason, the headers, the problem or the start of the
    /// body, and at most 1 KiB of a reader’s decoder message, followed by a truncation marker if
    /// needed.
    ///
    /// The values of headers that carry credentials are hidden: `Set-Cookie`, `Cookie`,
    /// `Authorization`, `Proxy-Authorization`, a value marked sensitive, and names that end in
    /// words such as `-token`, `-secret`, `-signature` or `api-key`. So is the query of a
    /// `Location`, where a signed URL keeps its signature. Read one on purpose with
    /// [`headers`](Error::headers). The body is shown as it arrived: keep this text out of logs
    /// when an API returns secrets in a body.
    pub fn details(&self) -> Details<'_, E>
    where
        E: fmt::Debug,
    {
        Details { error: self }
    }
}

impl<E> fmt::Display for Error<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.kind() {
            Kind::Build => "build error: ",
            Kind::Transport => "transport error: ",
            Kind::Refused => "refused: ",
            Kind::Mismatch => "mismatch: ",
        })?;
        if matches!(self.kind(), Kind::Refused | Kind::Mismatch) {
            if let Some(status) = self.status() {
                write!(f, "status {}", status.as_u16())?;
                if self.kind() == Kind::Mismatch {
                    f.write_str(", ")?;
                }
            }
        }
        self.inner.note.fmt(f, self.status())?;
        write!(f, ", in {}", self.endpoint())?;
        if self.tries() > 1 {
            write!(f, ", after {} attempts", self.tries())?;
        }
        if let Some(status) = self.previous_status() {
            write!(f, " (an earlier one got status {})", status.as_u16())?;
        }
        Ok(())
    }
}

impl<E> fmt::Debug for Error<E> {
    /// Shows the same names as `Display`, as a struct. It prints no value, so it requires nothing of `E`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Error")
            .field("kind", &self.inner.kind)
            .field("status", &self.status().map(|status| status.as_u16()))
            .field("class", &self.class())
            .field("message", &format_args!("{self}"))
            .finish_non_exhaustive()
    }
}

impl<E> std::error::Error for Error<E> {
    /// For a network failure: the error of the HTTP library, with its URL removed,
    /// or the source that your own transport returned. For a body that could not be
    /// serialized: the writer's error. For a reader's Mismatch: a small, value-free cause
    /// that the core constructs from the structured location and failure kind, never
    /// supplied by the reader. Decoder messages that may quote the response belong
    /// in `details()`, bounded to 1 KiB.
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        self.inner
            .source
            .as_deref()
            .map(crate::body::repeatable::original_source)
    }
}

/// The value that [`Error::details`] returns. Displaying it prints values.
pub struct Details<'a, E> {
    error: &'a Error<E>,
}

impl<E> fmt::Debug for Details<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Details").finish_non_exhaustive()
    }
}

/// Whether the value of a header with this name is a credential, by its name alone.
fn carries_a_credential(name: &http::HeaderName) -> bool {
    use http::header::{AUTHORIZATION, COOKIE, PROXY_AUTHORIZATION, SET_COOKIE};
    // Header names are lowercase.
    [AUTHORIZATION, PROXY_AUTHORIZATION, COOKIE, SET_COOKIE].contains(name)
        || matches!(
            name.as_str(),
            "set-cookie2" | "cookie2" | "token" | "secret"
        )
        || [
            "-authorization",
            "-token",
            "-secret",
            "-password",
            "-signature",
            "-credential",
            "api-key",
            "apikey",
            "-access-key",
            "-session-id",
        ]
        .iter()
        .any(|end| name.as_str().ends_with(end))
}

/// The part of a `Location` before its query, when it has one: the query of a signed URL is a
/// credential.
fn without_query<'a>(
    name: &http::HeaderName,
    value: &'a http::HeaderValue,
) -> Option<std::borrow::Cow<'a, str>> {
    use http::header::{CONTENT_LOCATION, LOCATION};
    if ![LOCATION, CONTENT_LOCATION].contains(name) {
        return None;
    }
    let bytes = value.as_bytes();
    let query = bytes.iter().position(|byte| *byte == b'?')?;
    bytes.get(..query).map(String::from_utf8_lossy)
}

impl<E: fmt::Debug> fmt::Display for Details<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let error = self.error;
        write!(f, "{error}")?;
        if let Some(reason) = error.reason() {
            write!(f, "\nreason: {reason}")?;
        }
        if let Some(headers) = error.headers() {
            f.write_str("\nheaders:")?;
            for (name, value) in headers.as_map() {
                if value.is_sensitive() || carries_a_credential(name) {
                    write!(f, "\n  {name}: (hidden)")?;
                } else if let Some(url) = without_query(name, value) {
                    write!(f, "\n  {name}: {url}?(hidden)")?;
                } else {
                    write!(
                        f,
                        "\n  {name}: {}",
                        String::from_utf8_lossy(value.as_bytes())
                    )?;
                }
            }
        }
        if let Some(cause) = error.problem_error() {
            write!(f, "\nproblem: not read ({cause})")?;
        }
        if let Some(problem) = error.problem() {
            write!(f, "\nproblem: {problem:?}")?;
        } else if let Some(body) = error.body() {
            f.write_str(if error.inner.decoder_input {
                "\ndecoder input ("
            } else {
                "\nbody ("
            })?;
            match error.kept() {
                Some(Kept::Complete) => write!(f, "complete, {} bytes", body.len())?,
                // The input of a decoder can be cut shorter, by a reader's limit.
                Some(Kept::Cut) if error.inner.decoder_input => {
                    write!(f, "cut, {} bytes", body.len())?
                }
                Some(Kept::Cut) => f.write_str("cut at 64 KiB")?,
                Some(Kept::Interrupted) => write!(f, "interrupted, {} bytes", body.len())?,
                None => write!(f, "{} bytes", body.len())?,
            }
            write!(f, "): {}", String::from_utf8_lossy(body))?;
        }
        if let Some(details) = &error.inner.reader_details {
            write!(f, "\nreader: {details}")?;
        }
        let mut source = std::error::Error::source(error);
        while let Some(cause) = source {
            write!(f, "\ncaused by: {cause}")?;
            source = cause.source();
        }
        Ok(())
    }
}

impl<E: Send + Sync + 'static> From<Error<E>> for std::io::Error {
    /// Lets a [`ByteStream`](crate::ByteStream) feed a reader that expects `io::Error`.
    fn from(error: Error<E>) -> std::io::Error {
        std::io::Error::other(error)
    }
}

/// The failure of an arm or a pager.
///
/// `?` on a `Result<_, P>` creates one from the API's own problem: the call ends as Refused.
/// [`mismatch`] creates one that says "this response is not what was promised".
/// [`Fail::from_read`] creates one from a decoder's [`ReadError`](crate::read::ReadError), for
/// an arm that decodes a body itself: the call ends with the error that a reader would have
/// given, with the location of the fault.
///
/// `Fail::from(problem)` in a pager becomes a Refused error with that problem;
/// `concord_api::mismatch(…)` becomes a Mismatch. Both are returned by the `try_next()`
/// after the page that arrived.
pub struct Fail<P> {
    cause: Cause<P>,
}

enum Cause<P> {
    Problem(P),
    Mismatch(Cow<'static, str>),
    // Boxed, so that a `Result<_, Fail<P>>` is no larger than before.
    Read(Box<crate::read::Evidence>),
}

impl<P> From<P> for Fail<P> {
    fn from(problem: P) -> Fail<P> {
        Fail {
            cause: Cause::Problem(problem),
        }
    }
}

/// Creates a failure that says "this response is not what was promised". The text becomes the
/// `reason()` of the error.
pub fn mismatch<P>(reason: impl Into<std::borrow::Cow<'static, str>>) -> Fail<P> {
    Fail {
        cause: Cause::Mismatch(reason.into()),
    }
}

impl<P> fmt::Debug for Fail<P> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.cause {
            Cause::Problem(_) => f.write_str("Fail(problem)"),
            Cause::Mismatch(_) => f.write_str("Fail(mismatch)"),
            Cause::Read(_) => f.write_str("Fail(read)"),
        }
    }
}

impl<P> Fail<P> {
    /// Creates a failure from a decoder's error, for an arm or a pager that decodes a body
    /// itself.
    ///
    /// It is for bytes that a decoder was given, such as the body or a part of it, and not
    /// for a header. A header that is present and does not parse is a
    /// [`mismatch`] with a fixed reason,
    /// `concord_api::mismatch("an x-amz-delete-marker header that is not true or false")`: the
    /// error then prints `the status arm rejected the response` (in a pager, `the next page
    /// cannot be requested`) and `reason()` returns that text. Given a `ReadError` made from
    /// empty bytes, this function prints `the decoder's input is empty` instead, and
    /// `reason()` is `None`; made from the header's value, it keeps that value as the
    /// decoder's input.
    ///
    /// It keeps only what a decoder's failure is: the location of the fault, the decoder's
    /// message (at most 1 KiB), and at most 64 KiB of the bytes, as
    /// [`ReadError::not_the_type`](crate::read::ReadError::not_the_type) kept them. The status,
    /// the headers, the endpoint and the attempt always come from the response that the arm
    /// or the pager is running on.
    ///
    /// For a `ReadError` that says the bytes do not fit (`not_the_type`, then `at` and
    /// `with_details`, as `Json::decode` returns it), the call ends with the error that a
    /// reader would have given for this response: on a 2xx, a Mismatch whose message and
    /// `source()` name the location of the fault, with the decoder's message in `details()`; on
    /// another status, a Refused error with no problem. `reason()` is `None`, as for a body
    /// that a reader could not decode. Nothing of the response reaches the message or the
    /// cause: the location is made of the program's names and of indexes.
    ///
    /// **Concord does not verify where the bytes came from.** By the time the arm returns, it
    /// holds the body, and the decoder may have been given that body, a part of it (a cursor
    /// that a pager decodes) or bytes kept from another call. So everything this error says
    /// is said of the decoder's input, never of the body:
    ///
    /// - a fault at a location prints as under a reader (`items[3].kind could not be
    ///   decoded`); at the root, `the decoder's input could not be decoded`; an empty input,
    ///   `the decoder's input is empty`; `wrong_content_type()`, `the decoder rejected the
    ///   content type of its input`; a reader's limit, `the decoder's input exceeds the
    ///   decoder's size limit`. `source()` holds the same words;
    /// - `body()` and `kept()` return the decoder's input, as the `ReadError` kept it (at most
    ///   64 KiB), and its state, and `details()` names it `decoder input (complete, 31 bytes)`,
    ///   or `decoder input (cut, 3 bytes)` with the length that was kept, never `body (…)`;
    /// - the error never says that a content type was unexpected: that is a fact about the
    ///   response that a reader read, and `Json::decode` does not look at one.
    ///
    /// Any other `ReadError` is a failure of a body that broke while it was read, or of a stream
    /// whose error a reader forwarded with `?`. It belongs to the response that it came from,
    /// so none of it is kept: the call ends, on any status, with the Mismatch of an arm that
    /// rejected the response (`the status arm rejected the response`; in a pager, `the next page
    /// cannot be requested`), with no reason, no bytes and no source.
    ///
    /// `?` cannot make this conversion, because `?` already turns any `P` into a `Fail<P>`:
    /// write `.map_err(Fail::from_read)`.
    ///
    /// ```
    /// # use concord_core as concord_api;
    /// use concord_api::read::{Place, ReadError};
    /// use concord_api::Fail;
    ///
    /// fn check(body: concord_api::bytes::Bytes) -> Result<u32, Fail<()>> {
    ///     // a decoder of your own, which knows where the fault is
    ///     Err(ReadError::not_the_type(body).at(Place::root().field("count")))
    ///         .map_err(Fail::from_read)
    /// }
    /// # assert!(check(concord_api::bytes::Bytes::from_static(b"{}")).is_err());
    /// ```
    pub fn from_read(error: crate::read::ReadError) -> Fail<P> {
        Fail {
            cause: Cause::Read(Box::new(error.into_evidence())),
        }
    }
}

// Called by the arm and pager halves of the engine.
impl<P> Fail<P> {
    /// Preserve typed problems and keep custom mismatch reasons out of printed names.
    pub(crate) fn into_error(
        self,
        endpoint: &'static str,
        tries: u32,
        status: http::StatusCode,
        headers: Headers,
        next_page: bool,
    ) -> Error<P> {
        match self.cause {
            Cause::Problem(problem) => {
                Error::refused(endpoint, tries, status, headers, Some(problem))
            }
            Cause::Mismatch(reason) => {
                let failure = if next_page {
                    MismatchFailure::NextPage
                } else {
                    MismatchFailure::Arm
                };
                let mut error = Error::mismatch(endpoint, tries, status, headers, failure);
                error.inner.reason = Some(reason);
                error
            }
            Cause::Read(evidence) => evidence.into_error(
                status,
                headers,
                &crate::transport::TryInfo::new(endpoint, tries),
                next_page,
            ),
        }
    }
}

/// A type whose value fails with the error of one client, and so names that client's problem
/// type.
///
/// The generated code checks the declared type of every endpoint: when it implements this
/// trait, its `Problem` must be the problem type of the client that declares the endpoint, or
/// the description does not compile. `concord_api::read::RecordStream<T, concord_api::Error<P>>`
/// implements it with `P`. A stream type of your own whose items fail with the client's error
/// implements it too, and takes part in the same check.
///
/// The check does not depend on how a type is spelled: an alias is seen through, and the
/// wrappers that a return type can have carry the problem of what they wrap (`Option<S>`,
/// `Result<S, E>` and `Box<S>`, where `S` implements this trait). A newtype or a tuple struct of
/// your own, and a type of your own that dereferences to a stream, are checked when you
/// implement this trait for it, and not otherwise; a tuple such as `(Stream, u32)` cannot be
/// marked, because the orphan rule forbids implementing this trait for it, so wrap it in a
/// tuple struct of your own. An arm that consumes a stream and returns something else exposes no
/// stream error, and has nothing to check. An implementation that names another problem than
/// the one its value's error holds misleads only its author: it hides a foreign error from the
/// check, or refuses a correct endpoint.
///
/// ```
/// # use concord_core as concord_api;
/// use concord_api::error::CarriesProblem;
///
/// /// A stream of the author's own, whose items fail with `concord_api::Error<P>`.
/// pub struct Changes<P> {
///     error: Option<concord_api::Error<P>>,
/// }
///
/// impl<P> CarriesProblem for Changes<P> {
///     type Problem = P;
/// }
/// ```
pub trait CarriesProblem {
    /// The problem type that the value's error names.
    type Problem;
}

impl<S: CarriesProblem> CarriesProblem for Option<S> {
    type Problem = S::Problem;
}

impl<S: CarriesProblem, E> CarriesProblem for Result<S, E> {
    type Problem = S::Problem;
}

impl<S: CarriesProblem + ?Sized> CarriesProblem for Box<S> {
    type Problem = S::Problem;
}

#[cfg(test)]
mod tests {
    use super::*;
    use http::StatusCode;
    use std::error::Error as _;

    fn build(failure: BuildFailure) -> Error {
        Error::build("tasks.get", failure)
    }

    fn mismatch_at(endpoint: &'static str, failure: MismatchFailure) -> Error {
        Error::mismatch(endpoint, 1, StatusCode::OK, Headers::default(), failure)
    }

    fn header_values() -> Headers {
        let mut headers = http::HeaderMap::new();
        let mut value = http::HeaderValue::from_static("PRIVATE_SENTINEL");
        value.set_sensitive(true);
        headers.insert("x-request-id", value);
        headers.into()
    }

    #[test]
    fn text_01_invalid_base() {
        assert_eq!(
            build(BuildFailure::Base).to_string(),
            "build error: the base is not a usable URL, in tasks.get"
        );
    }

    #[test]
    fn text_02_host_input() {
        assert_eq!(
            build(BuildFailure::Host("region")).to_string(),
            "build error: input region cannot be used in this host label, in tasks.get"
        );
    }

    #[test]
    fn text_03_path_input() {
        assert_eq!(
            build(BuildFailure::Path("id")).to_string(),
            "build error: input id is empty or produces a dot path segment, in tasks.get"
        );
    }

    #[test]
    fn text_04_query_shape() {
        assert_eq!(
            build(BuildFailure::Shape {
                input: "filter",
                slot: ValuePlace::Query
            })
            .to_string(),
            "build error: input filter cannot be serialized into a query, in tasks.get"
        );
    }

    #[test]
    fn text_05_nonfinite() {
        assert_eq!(
            build(BuildFailure::Nonfinite("ratio")).to_string(),
            "build error: input ratio is not a finite number, in tasks.get"
        );
    }

    #[test]
    fn text_06_header_value() {
        assert_eq!(
            build(BuildFailure::Header("x-note")).to_string(),
            "build error: the value of header x-note is invalid, in tasks.get"
        );
    }

    #[test]
    fn text_07_body_write() {
        let error: Error = Error::build("tasks.create", BuildFailure::Body);
        assert_eq!(
            error.to_string(),
            "build error: the body could not be constructed, in tasks.create"
        );
    }

    #[test]
    fn text_08_inspect_stream() {
        let error: Error = Error::build("files.upload", BuildFailure::InspectStream);
        assert_eq!(
            error.to_string(),
            "build error: request() cannot take a one-shot body stream (use into_request), in files.upload"
        );
    }

    #[test]
    fn text_09_spent_stream() {
        let error: Error = Error::build("files.upload", BuildFailure::SpentStream);
        assert_eq!(
            error.to_string(),
            "build error: the one-shot body stream cannot be used in this request, in files.upload"
        );
    }

    #[test]
    fn text_10_blocked() {
        let error: Error = Error::transport("vault.balance", 1, TransportError::blocked());
        assert_eq!(
            error.to_string(),
            "transport error: the request was blocked before it was sent, in vault.balance"
        );
    }

    #[test]
    fn text_11_refused() {
        let error: Error = Error::refused(
            "tasks.get",
            1,
            StatusCode::NOT_FOUND,
            Headers::default(),
            None,
        );
        assert_eq!(error.to_string(), "refused: status 404, in tasks.get");
    }

    #[test]
    fn text_12_refused_after_tries() {
        let error: Error = Error::refused(
            "riot.matches.ids",
            3,
            StatusCode::TOO_MANY_REQUESTS,
            Headers::default(),
            None,
        );
        assert_eq!(
            error.to_string(),
            "refused: status 429, in riot.matches.ids, after 3 attempts"
        );
    }

    #[test]
    fn text_13_content_type() {
        assert_eq!(mismatch_at("tasks.get", MismatchFailure::ContentType).to_string(), "mismatch: status 200, the content type is not the one the reader expects, in tasks.get");
    }

    #[test]
    fn text_14_body_limit() {
        assert_eq!(
            mismatch_at("tasks.get", MismatchFailure::BodyLimit).to_string(),
            "mismatch: status 200, the body exceeds the reader's size limit, in tasks.get"
        );
    }

    #[test]
    fn text_15_decode_place() {
        let error = mismatch_at(
            "tasks.list",
            MismatchFailure::Decode {
                place: Place::root().field("items").index(3).field("kind"),
                unexpected_label: false,
            },
        );
        assert_eq!(
            error.to_string(),
            "mismatch: status 200, items[3].kind could not be decoded, in tasks.list"
        );
    }

    #[test]
    fn root_decode_with_label_uses_the_decided_text() {
        let error = mismatch_at(
            "tasks.list",
            MismatchFailure::Decode {
                place: Place::root(),
                unexpected_label: true,
            },
        );
        assert_eq!(
            error.to_string(),
            "mismatch: status 200, the body could not be decoded (unexpected content type), in tasks.list"
        );
    }

    #[test]
    fn text_17_head_no_arm() {
        let error: Error = Error::mismatch(
            "tasks.exists",
            1,
            StatusCode::NO_CONTENT,
            Headers::default(),
            MismatchFailure::NoArm,
        );
        assert_eq!(
            error.to_string(),
            "mismatch: status 204, no arm matches this status, in tasks.exists"
        );
    }

    #[test]
    fn text_18_broken_body() {
        let error: Error = Error::transport_after_head(
            "files.download",
            1,
            StatusCode::OK,
            Headers::default(),
            TransportError::new(Class::Body),
        );
        assert_eq!(
            error.to_string(),
            "transport error: the response body could not be read after status 200, in files.download"
        );
    }

    #[test]
    fn text_19_next_page() {
        let error: Error = super::mismatch("PRIVATE_SENTINEL").into_error(
            "tasks.list",
            1,
            StatusCode::OK,
            Headers::default(),
            true,
        );
        assert_eq!(
            error.to_string(),
            "mismatch: status 200, the next page cannot be requested, in tasks.list"
        );
    }

    #[test]
    fn text_20_pager_problem() {
        let error = Fail::from("PRIVATE_SENTINEL").into_error(
            "tasks.list",
            1,
            StatusCode::OK,
            Headers::default(),
            true,
        );
        assert_eq!(error.to_string(), "refused: status 200, in tasks.list");
    }

    #[test]
    fn text_21_origin() {
        let error: Error = Error::build("tasks.list", BuildFailure::Origin);
        assert_eq!(
            error.to_string(),
            "build error: the URL leaves the origin of the call, in tasks.list"
        );
    }

    #[test]
    fn text_22_connection_refused() {
        let error: Error = Error::transport(
            "tasks.get",
            1,
            TransportError::connect()
                .with_source(std::io::Error::from(std::io::ErrorKind::ConnectionRefused)),
        );
        assert_eq!(
            error.to_string(),
            "transport error: connection refused, in tasks.get"
        );
    }

    #[test]
    fn text_23_idle_clock() {
        let error: Error = Error::clock("tasks.get", 1, Clock::Idle, Duration::from_secs(30));
        assert_eq!(
            error.to_string(),
            "transport error: no response for 30 s (with_idle_timeout changes it), in tasks.get"
        );
    }

    #[test]
    fn text_24_total_clock() {
        let error: Error = Error::clock("tasks.get", 1, Clock::Total, Duration::from_secs(60));
        assert_eq!(
            error.to_string(),
            "transport error: the call took longer than 60 s (with_timeout), in tasks.get"
        );
    }

    #[test]
    fn text_25_content_length() {
        let error: Error = Error::build("files.upload", BuildFailure::ContentLength);
        assert_eq!(
            error.to_string(),
            "build error: the content-length does not match the body length, in files.upload"
        );
    }

    #[test]
    fn absent_accessors_and_zero_build_tries() {
        let error = build(BuildFailure::Base);
        assert_eq!(error.kind(), Kind::Build);
        assert_eq!(error.endpoint(), "tasks.get");
        assert_eq!(error.tries(), 0);
        assert_eq!(error.status(), None);
        assert!(!error.is_status(404));
        assert!(!error.is_status(0));
        assert!(error.headers().is_none());
        assert_eq!(error.body(), None);
        assert_eq!(error.kept(), None);
        assert_eq!(error.problem(), None);
        assert_eq!(error.class(), None);
        assert!(!error.is_timeout());
        assert_eq!(error.retry_after(), None);
        assert_eq!(error.reason(), None);
        assert!(error.source().is_none());
    }

    #[test]
    fn response_accessors_and_taking_problem() {
        let error = Error::refused(
            "tasks.get",
            4,
            StatusCode::NOT_FOUND,
            header_values(),
            Some("problem"),
        )
        .with_body(b"body", Kept::Complete);
        assert_eq!(error.kind(), Kind::Refused);
        assert_eq!(error.endpoint(), "tasks.get");
        assert_eq!(error.tries(), 4);
        assert_eq!(error.status(), Some(StatusCode::NOT_FOUND));
        assert!(error.is_status(404));
        assert!(!error.is_status(200));
        assert_eq!(
            error.headers().unwrap().get("x-request-id"),
            Some("PRIVATE_SENTINEL")
        );
        assert_eq!(error.body(), Some(b"body".as_slice()));
        assert_eq!(error.kept(), Some(Kept::Complete));
        assert_eq!(error.problem(), Some(&"problem"));
        assert_eq!(error.class(), None);
        assert_eq!(error.into_problem().unwrap(), "problem");

        let error = build(BuildFailure::Body).with_body(b"retained", Kept::Interrupted);
        let pointer = &*error.inner as *const _;
        let error = error.into_problem().unwrap_err();
        assert_eq!(&*error.inner as *const _, pointer);
        assert_eq!(error.body(), Some(b"retained".as_slice()));
        assert_eq!(error.kept(), Some(Kept::Interrupted));
    }

    #[test]
    fn problem_mapping_preserves_all_evidence() {
        let mut invoked = 0;
        let error = Error::refused(
            "tasks.list",
            3,
            StatusCode::BAD_REQUEST,
            header_values(),
            Some(String::from("problem")),
        )
        .with_body(b"body", Kept::Cut)
        .with_retry_after(Some(Duration::from_secs(12)), None)
        .with_reader_details("decoder".into());
        let before = error.to_string();
        let error = error.map_problem(|p| {
            invoked += 1;
            p.len()
        });
        assert_eq!(invoked, 1);
        assert_eq!(error.problem(), Some(&7));
        assert_eq!(error.to_string(), before);
        assert_eq!(error.status(), Some(StatusCode::BAD_REQUEST));
        assert_eq!(
            error.headers().unwrap().get("x-request-id"),
            Some("PRIVATE_SENTINEL")
        );
        assert_eq!(error.body(), Some(b"body".as_slice()));
        assert_eq!(error.kept(), Some(Kept::Cut));
        assert_eq!(error.retry_after(), Some(Duration::from_secs(12)));
        assert!(error.details().to_string().contains("decoder"));

        let error = build(BuildFailure::Base).map_problem(|_| {
            invoked += 1;
            2
        });
        assert_eq!(invoked, 1);
        assert_eq!(error.problem(), None);
        assert_eq!(error.kind(), Kind::Build);

        let error: Error = Error::transport(
            "tasks.get",
            2,
            TransportError::connect().with_source(std::io::Error::other("safe cause")),
        );
        let source = error.source().unwrap() as *const _;
        let error = error.map_problem(|_| 9);
        assert_eq!(error.class(), Some(Class::Connect));
        assert!(std::ptr::eq(error.source().unwrap(), source));
        assert_eq!(error.tries(), 2);

        let error: Error = super::mismatch("reason").into_error(
            "tasks.get",
            1,
            StatusCode::OK,
            Headers::default(),
            false,
        );
        assert_eq!(error.map_problem(|_| 0).reason(), Some("reason"));
    }

    #[test]
    fn retry_after_is_the_longer_recorded_wait() {
        let duration = Duration::from_secs;
        for (header, rule, expected) in [
            (None, None, None),
            (Some(duration(0)), None, Some(duration(0))),
            (Some(duration(9)), None, Some(duration(9))),
            (None, Some(duration(10)), Some(duration(10))),
            (Some(duration(9)), Some(duration(10)), Some(duration(10))),
            (Some(duration(10)), Some(duration(9)), Some(duration(10))),
            (Some(duration(9)), Some(duration(9)), Some(duration(9))),
        ] {
            let error = build(BuildFailure::Body).with_retry_after(header, rule);
            assert_eq!(error.retry_after(), expected);
        }
    }

    #[test]
    fn classes_and_timeout_accessors() {
        for class in [
            Class::Connect,
            Class::Timeout,
            Class::Body,
            Class::Blocked,
            Class::Other,
        ] {
            let error: Error = Error::transport("tasks.get", 1, TransportError::new(class));
            assert_eq!(error.kind(), Kind::Transport);
            assert_eq!(error.class(), Some(class));
            assert_eq!(error.is_timeout(), class == Class::Timeout);
            assert!(error.source().is_none());
        }
        for clock in [Clock::Idle, Clock::Total] {
            let error: Error = Error::clock("tasks.get", 0, clock, Duration::from_millis(125));
            assert_eq!(error.class(), Some(Class::Timeout));
            assert!(error.is_timeout());
            assert!(error.source().is_none());
            assert!(error.to_string().contains("0.125 s"));
        }
    }

    #[test]
    fn reason_is_explicit_and_reader_causes_are_structured() {
        for failure in [
            MismatchFailure::ContentType,
            MismatchFailure::BodyLimit,
            MismatchFailure::Decode {
                place: Place::root().field("data").key().variant().index(0),
                unexpected_label: true,
            },
        ] {
            let error = mismatch_at("tasks.list", failure)
                .with_body(b"PRIVATE_SENTINEL", Kept::Complete)
                .with_reader_details("PRIVATE_SENTINEL".into());
            assert_eq!(error.kind(), Kind::Mismatch);
            assert_eq!(error.reason(), None);
            let source = error.source().unwrap();
            assert!(!format!("{source} {source:?} {source:#?}").contains("PRIVATE_SENTINEL"));
            assert!(source.source().is_none());
        }
        for failure in [
            MismatchFailure::NoArm,
            MismatchFailure::NextPage,
            MismatchFailure::Arm,
        ] {
            assert!(mismatch_at("tasks.list", failure).source().is_none());
        }
        for next_page in [false, true] {
            let error: Error = super::mismatch(String::from("PRIVATE_SENTINEL")).into_error(
                "tasks.list",
                2,
                StatusCode::OK,
                Headers::default(),
                next_page,
            );
            assert_eq!(error.reason(), Some("PRIVATE_SENTINEL"));
            assert!(!error.to_string().contains("PRIVATE_SENTINEL"));
            assert!(error.details().to_string().contains("PRIVATE_SENTINEL"));
            assert!(error.source().is_none());
        }
    }

    #[test]
    fn each_kind_redacts_values_in_display_debug_and_sources() {
        // Deliberately lacks Debug: neither Error formatting implementation requires it.
        struct NoDebug;
        let build = Error::<NoDebug>::build_source(
            "tasks.get",
            Box::new(std::io::Error::other("safe writer cause")),
        );
        let http = crate::reply(404, "PRIVATE_SENTINEL").error_for_status().unwrap_err()
            .with_url("https://user:PRIVATE_SENTINEL@example.invalid/PRIVATE_SENTINEL?token=PRIVATE_SENTINEL".parse().unwrap());
        let transport = Error::transport("tasks.get", 2, TransportError::from(http));
        let refused = Error::refused(
            "tasks.get",
            2,
            StatusCode::NOT_FOUND,
            header_values(),
            Some(NoDebug),
        );
        let mismatch = Error::mismatch(
            "tasks.list",
            2,
            StatusCode::OK,
            header_values(),
            MismatchFailure::Decode {
                place: Place::root()
                    .field("items")
                    .key()
                    .variant()
                    .index(3)
                    .field("kind"),
                unexpected_label: true,
            },
        );
        for error in [build, transport, refused, mismatch] {
            let error = error
                .with_body(b"PRIVATE_SENTINEL", Kept::Complete)
                .with_reader_details("PRIVATE_SENTINEL".into());
            let display = error.to_string();
            let debug = format!("{error:?}");
            assert!(debug.contains(&display));
            assert!(!format!("{display} {debug} {error:#?}").contains("PRIVATE_SENTINEL"));
            let mut source = error.source();
            while let Some(cause) = source {
                assert!(!format!("{cause} {cause:?} {cause:#?}").contains("PRIVATE_SENTINEL"));
                source = cause.source();
            }
        }
        let error = Error::refused(
            "tasks.get",
            1,
            StatusCode::BAD_REQUEST,
            Headers::default(),
            Some("PRIVATE_SENTINEL"),
        );
        assert!(!format!("{error} {error:?} {error:#?}").contains("PRIVATE_SENTINEL"));
        assert!(error.source().is_none());
    }

    #[test]
    fn sources_of_author_code_are_preserved_without_printing_them() {
        let error: Error = Error::build_source(
            "tasks.create",
            Box::new(std::io::Error::other("PRIVATE_SENTINEL")),
        );
        assert_eq!(error.source().unwrap().to_string(), "PRIVATE_SENTINEL");
        assert!(!format!("{error} {error:?}").contains("PRIVATE_SENTINEL"));
        assert!(error.details().to_string().contains("PRIVATE_SENTINEL"));
        let error: Error = Error::transport(
            "tasks.get",
            1,
            TransportError::connect().with_source(std::io::Error::other("safe transport cause")),
        );
        assert_eq!(error.source().unwrap().to_string(), "safe transport cause");
        let io = std::io::Error::from(error);
        let original = io.get_ref().unwrap().downcast_ref::<Error>().unwrap();
        assert_eq!(original.endpoint(), "tasks.get");
        assert_eq!(original.class(), Some(Class::Connect));
    }

    #[test]
    fn connection_words_use_structured_kinds_only() {
        for (source, expected) in [
            (std::io::ErrorKind::ConnectionRefused, "connection refused"),
            (std::io::ErrorKind::ConnectionReset, "connection failed"),
            (std::io::ErrorKind::Other, "no connection"),
        ] {
            let error: Error = Error::transport(
                "tasks.get",
                1,
                TransportError::connect().with_source(std::io::Error::new(
                    source,
                    "PRIVATE_SENTINEL: connection refused, name not found",
                )),
            );
            assert_eq!(
                error.to_string(),
                format!("transport error: {expected}, in tasks.get")
            );
        }
        let error: Error = Error::transport("tasks.get", 1, TransportError::connect());
        assert_eq!(
            error.to_string(),
            "transport error: no connection, in tasks.get"
        );
        let error: Error = Error::transport("tasks.get", 1, TransportError::timeout());
        assert_eq!(
            error.to_string(),
            "transport error: the transport reported a timeout, in tasks.get"
        );
        let error: Error = Error::transport("tasks.get", 1, TransportError::new(Class::Other));
        assert_eq!(
            error.to_string(),
            "transport error: the transport failed, in tasks.get"
        );
    }

    #[test]
    fn kept_body_has_a_bounded_independent_allocation() {
        for (length, state, expected) in [
            (0, Kept::Complete, Kept::Complete),
            (64 * crate::KIB, Kept::Complete, Kept::Complete),
            (64 * crate::KIB + 1, Kept::Complete, Kept::Cut),
            (64 * crate::KIB + 1, Kept::Interrupted, Kept::Interrupted),
            (8, Kept::Cut, Kept::Cut),
        ] {
            let mut body = Vec::with_capacity(1_000_000);
            body.resize(length, b'x');
            let error = build(BuildFailure::Body).with_body(&body, state);
            assert_eq!(error.body().unwrap().len(), length.min(64 * crate::KIB));
            assert_eq!(error.kept(), Some(expected));
            if length != 0 {
                assert_ne!(error.body().unwrap().as_ptr(), body.as_ptr());
                body[0] = b'y';
                assert_eq!(error.body().unwrap()[0], b'x');
            }
        }
    }

    #[test]
    fn details_hide_the_values_of_credential_headers() {
        let mut map = http::HeaderMap::new();
        for name in [
            "set-cookie",
            "cookie",
            "authorization",
            "proxy-authorization",
            "x-amz-security-token",
            "x-api-key",
            "x-webhook-secret",
            "x-hub-signature",
        ] {
            map.append(name, "PRIVATE_SENTINEL".parse().unwrap());
        }
        map.append("set-cookie", "PRIVATE_SENTINEL".parse().unwrap());
        for name in [
            "content-type",
            "anthropic-ratelimit-tokens-remaining",
            "www-authenticate",
            "location",
        ] {
            map.insert(name, "shown".parse().unwrap());
        }
        let error: Error =
            Error::refused("tasks.get", 1, StatusCode::UNAUTHORIZED, map.into(), None);
        let details = error.details().to_string();
        assert!(!details.contains("PRIVATE_SENTINEL"), "{details}");
        assert_eq!(details.matches(": (hidden)").count(), 9, "{details}");
        assert_eq!(details.matches(": shown").count(), 4, "{details}");
        // The accessor still gives the value, on purpose.
        assert_eq!(
            error.headers().unwrap().get("cookie"),
            Some("PRIVATE_SENTINEL")
        );
    }

    #[test]
    fn details_are_opt_in_and_include_values_and_source_chain() {
        // This header is not a credential. `header_values` marks its value sensitive: hidden.
        let mut plain = http::HeaderMap::new();
        plain.insert("x-request-id", "PRIVATE_SENTINEL".parse().unwrap());
        let hidden: Error = super::mismatch("PRIVATE_REASON").into_error(
            "tasks.list",
            1,
            StatusCode::OK,
            header_values(),
            true,
        );
        assert!(!hidden.details().to_string().contains("PRIVATE_SENTINEL"));
        let error: Error = super::mismatch("PRIVATE_REASON")
            .into_error("tasks.list", 1, StatusCode::OK, plain.into(), true)
            .with_body(b"PRIVATE_BODY\xff", Kept::Interrupted)
            .with_reader_details("PRIVATE_DECODER".into());
        assert_eq!(format!("{:?}", error.details()), "Details { .. }");
        let details = error.details().to_string();
        assert!(details.starts_with(&error.to_string()));
        for value in [
            "PRIVATE_REASON",
            "PRIVATE_SENTINEL",
            "PRIVATE_BODY�",
            "body (interrupted, 13 bytes)",
            "PRIVATE_DECODER",
        ] {
            assert!(details.contains(value), "missing {value}: {details}");
        }
        let error = Error::refused(
            "tasks.get",
            1,
            StatusCode::NOT_FOUND,
            Headers::default(),
            Some("PRIVATE_PROBLEM"),
        )
        .with_body(b"PRIVATE_BODY", Kept::Complete);
        let details = error.details().to_string();
        assert!(details.contains("PRIVATE_PROBLEM"));
        assert!(!details.contains("PRIVATE_BODY"));
        let error: Error = Error::build_source(
            "tasks.create",
            Box::new(std::io::Error::other(std::io::Error::other(
                "PRIVATE_INNER",
            ))),
        );
        assert!(error.details().to_string().contains("PRIVATE_INNER"));
    }

    #[test]
    fn reader_details_are_bounded_even_for_small_text_in_large_storage() {
        let mut message = String::with_capacity(7_000_000);
        message.push_str("small");
        let error = build(BuildFailure::Body).with_reader_details(message);
        assert_eq!(error.inner.reader_details.as_deref(), Some("small"));
        assert!(error.inner.reader_details.unwrap().capacity() < 2048);
        let error =
            build(BuildFailure::Body).with_reader_details("a".repeat(1023) + "🦀" + "large");
        let kept = error.inner.reader_details.unwrap();
        assert!(kept.len() <= 1024);
        assert!(kept.capacity() < 2048);
        let error = build(BuildFailure::Body).with_reader_details("a".repeat(1024));
        assert_eq!(error.inner.reader_details.unwrap(), "a".repeat(1024));
    }

    #[test]
    fn error_is_one_pointer_wide() {
        assert_eq!(
            std::mem::size_of::<Error<[u8; 4096]>>(),
            std::mem::size_of::<usize>()
        );
    }
    #[test]
    fn shape_messages_for_path_host_and_header_are_whole_lines() {
        for (slot, expected) in [
            (
                ValuePlace::Path,
                "build error: input filter cannot be serialized into a path, in tasks.get",
            ),
            (
                ValuePlace::Host,
                "build error: input filter cannot be serialized into a host or port, in tasks.get",
            ),
            (
                ValuePlace::Header,
                "build error: input filter cannot be serialized into a header, in tasks.get",
            ),
        ] {
            assert_eq!(
                build(BuildFailure::Shape {
                    input: "filter",
                    slot
                })
                .to_string(),
                expected
            );
        }
    }
    #[test]
    fn entry_expression_failure_has_its_name_and_original_source() {
        let error: Error = Error::entry_source(
            "tasks.get",
            "limit",
            Box::new(std::io::Error::other("PRIVATE_SENTINEL")),
        );
        assert_eq!(
            error.to_string(),
            "build error: input limit could not be evaluated, in tasks.get"
        );
        assert_eq!(error.kind(), Kind::Build);
        assert_eq!(error.tries(), 0);
        assert_eq!(error.source().unwrap().to_string(), "PRIVATE_SENTINEL");
        assert!(!format!("{error:?}").contains("PRIVATE_SENTINEL"));
    }
    #[test]
    fn a_fail_keeps_its_auto_traits_whatever_it_holds() {
        use std::panic::{RefUnwindSafe, UnwindSafe};
        fn all_four<T: UnwindSafe + RefUnwindSafe + Send + Sync>() {}
        fn send_sync<T: Send + Sync>() {}
        all_four::<Fail<()>>();
        all_four::<Fail<String>>();
        // The call's error holds the cause of a transport, which is not unwind-safe.
        send_sync::<Error<()>>();
        send_sync::<Error<String>>();
        let held: Fail<()> = Fail::from_read(crate::read::ReadError::not_the_type(
            bytes::Bytes::from_static(b"{}"),
        ));
        assert!(std::panic::catch_unwind(move || format!("{held:?}")).is_ok());
    }

    #[test]
    fn a_fail_from_a_read_error_holds_at_most_64_kib_of_its_own() {
        let large = bytes::Bytes::from(vec![b'x'; 1 << 20]);
        let start = large.as_ptr() as usize;
        let failure =
            crate::read::ReadError::not_the_type(large.clone()).with_details("y".repeat(10_000));
        let fail: Fail<()> = Fail::from_read(failure);
        let Cause::Read(evidence) = &fail.cause else {
            panic!("a read failure")
        };
        let crate::read::Evidence::Read { body, details, .. } = &**evidence else {
            panic!("the evidence of a decode")
        };
        assert_eq!(body.len(), 64 * crate::KIB);
        // Its own allocation, not a view that keeps the whole body alive.
        assert!(!(start..start + large.len()).contains(&(body.as_ptr() as usize)));
        assert!(details.as_deref().is_some_and(|text| text.len() <= 1024));
    }

    #[test]
    fn a_pager_that_fails_with_a_decoder_error_names_its_location() {
        let failure =
            crate::read::ReadError::not_the_type(bytes::Bytes::from_static(b"PRIVATE_SENTINEL"))
                .at(Place::root().field("cursor"))
                .with_details("PRIVATE_SENTINEL");
        let error: Error = Fail::from_read(failure).into_error(
            "tasks.list",
            1,
            StatusCode::OK,
            Headers::default(),
            true,
        );
        assert_eq!(
            error.to_string(),
            "mismatch: status 200, cursor could not be decoded, in tasks.list"
        );
        assert_eq!(error.reason(), None);
        assert_eq!(error.body(), Some(b"PRIVATE_SENTINEL".as_slice()));
        assert_eq!(
            error.source().map(ToString::to_string).as_deref(),
            Some("cursor could not be decoded")
        );
        assert!(error
            .details()
            .to_string()
            .contains("reader: PRIVATE_SENTINEL"));
        assert_eq!(
            format!(
                "{:?}",
                Fail::<()>::from_read(crate::read::ReadError::wrong_content_type())
            ),
            "Fail(read)"
        );
    }

    #[test]
    fn arm_and_pager_mismatch_use_distinct_whole_lines() {
        let arm: Error = super::mismatch("PRIVATE_SENTINEL").into_error(
            "tasks.list",
            1,
            StatusCode::OK,
            Headers::default(),
            false,
        );
        let page: Error = super::mismatch("PRIVATE_SENTINEL").into_error(
            "tasks.list",
            1,
            StatusCode::OK,
            Headers::default(),
            true,
        );
        assert_eq!(
            arm.to_string(),
            "mismatch: status 200, the status arm rejected the response, in tasks.list"
        );
        assert_eq!(
            page.to_string(),
            "mismatch: status 200, the next page cannot be requested, in tasks.list"
        );
    }
    #[test]
    fn decode_place_and_label_and_root_without_label_use_whole_lines() {
        let error = mismatch_at(
            "tasks.list",
            MismatchFailure::Decode {
                place: Place::root().field("items").index(3).field("kind"),
                unexpected_label: true,
            },
        );
        assert_eq!(error.to_string(),"mismatch: status 200, items[3].kind could not be decoded (unexpected content type), in tasks.list");
        let error = mismatch_at(
            "tasks.list",
            MismatchFailure::Decode {
                place: Place::root(),
                unexpected_label: false,
            },
        );
        assert_eq!(
            error.to_string(),
            "mismatch: status 200, the body could not be decoded, in tasks.list"
        );
    }
    #[test]
    fn broken_body_without_a_head_uses_a_whole_line() {
        let error: Error = Error::transport("files.download", 1, TransportError::new(Class::Body));
        assert_eq!(
            error.to_string(),
            "transport error: the body could not be read, in files.download"
        );
    }
    #[derive(Debug)]
    struct Chain(&'static str, Option<Source>);
    impl fmt::Display for Chain {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str(self.0)
        }
    }
    impl std::error::Error for Chain {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            self.1.as_deref().map(|e| e as _)
        }
    }
    #[test]
    fn details_walk_the_chain_beyond_a_source_whose_display_omits_its_cause() {
        let error: Error = Error::build_source(
            "tasks.create",
            Box::new(Chain(
                "OUTER_ONLY",
                Some(Box::new(Chain("INNER_ONLY", None))),
            )),
        );
        assert_eq!(error.details().to_string(),"build error: the body could not be constructed, in tasks.create\ncaused by: OUTER_ONLY\ncaused by: INNER_ONLY");
    }
    #[test]
    fn connection_words_walk_four_wrappers_and_cover_all_io_kinds() {
        use std::io::ErrorKind::*;
        for (kind, word) in [
            (ConnectionRefused, "connection refused"),
            (ConnectionReset, "connection failed"),
            (ConnectionAborted, "connection failed"),
            (BrokenPipe, "connection failed"),
            (NotConnected, "connection failed"),
            (UnexpectedEof, "connection failed"),
            (Other, "no connection"),
        ] {
            let mut cause: Source = Box::new(std::io::Error::from(kind));
            for _ in 0..4 {
                cause = Box::new(Chain("wrapper", Some(cause)));
            }
            let error: Error =
                Error::transport("tasks.get", 1, TransportError::connect().with_source(cause));
            assert_eq!(
                error.to_string(),
                format!("transport error: {word}, in tasks.get")
            );
        }
    }
    #[test]
    fn is_status_compares_the_argument_for_every_retained_status() {
        for status in [200, 204, 404, 503, 599, 999] {
            let error: Error = Error::refused(
                "tasks.get",
                1,
                StatusCode::from_u16(status).unwrap(),
                Headers::default(),
                None,
            );
            for queried in [0, 200, 204, 404, 503, 599, 999, u16::MAX] {
                assert_eq!(error.is_status(queried), status == queried);
            }
        }
    }

    #[test]
    fn clock_lengths_print_exact_seconds_without_trailing_zeros() {
        for (duration, seconds) in [
            (Duration::ZERO, "0"),
            (Duration::from_secs(30), "30"),
            (Duration::from_millis(1500), "1.5"),
            (Duration::from_millis(125), "0.125"),
            (Duration::from_nanos(1), "0.000000001"),
            (Duration::from_nanos(999_999_999), "0.999999999"),
            (
                Duration::new(u64::MAX, 999_999_999),
                "18446744073709551615.999999999",
            ),
        ] {
            for (clock, lead, tail) in [
                (
                    Clock::Idle,
                    "no response for",
                    "with_idle_timeout changes it",
                ),
                (Clock::Total, "the call took longer than", "with_timeout"),
            ] {
                let error: Error = Error::clock("tasks.get", 1, clock, duration);
                assert_eq!(
                    error.to_string(),
                    format!("transport error: {lead} {seconds} s ({tail}), in tasks.get")
                );
            }
        }
    }

    #[test]
    fn the_tries_suffix_is_present_only_after_more_than_one_try() {
        for tries in [0, 1, 2, 3, u32::MAX] {
            let suffix = if tries > 1 {
                format!(", after {tries} attempts")
            } else {
                String::new()
            };
            for (error, lead) in [
                (
                    Error::<()>::transport("tasks.get", tries, TransportError::new(Class::Other)),
                    "transport error: the transport failed",
                ),
                (
                    Error::refused(
                        "tasks.get",
                        tries,
                        StatusCode::BAD_REQUEST,
                        Headers::default(),
                        None,
                    ),
                    "refused: status 400",
                ),
                (
                    Error::mismatch(
                        "tasks.get",
                        tries,
                        StatusCode::OK,
                        Headers::default(),
                        MismatchFailure::Arm,
                    ),
                    "mismatch: status 200, the status arm rejected the response",
                ),
            ] {
                assert_eq!(error.to_string(), format!("{lead}, in tasks.get{suffix}"));
            }
        }
    }
}
