//! Check and use a URL that the API returned with [`is_valid_url`], [`at`] and [`at_call`].
//!
//! Describe the upload host separately, with its own base and without the API's
//! credentials or middleware. [`at`] checks the URL text as it was returned, then calls
//! the public [`Call::at_url`]. The engine checks the origin against the base of the
//! upload call when it builds the request, before the transport sends anything. This
//! helper adds no call type, reader, retry loop or engine state.
//!
//! Only an absolute HTTP(S) URL whose spelling stays the same once parsed as a URL and
//! as an HTTP URI is accepted. Fragments are refused, because `at_url` discards them.
//! User information is refused too: `at_url` can keep it, and the engine's comparison of
//! origins ignores it. Every spelling of the query (a lone `?` and a query made only of `&`
//! separators included), the case of escapes, the order and repeated keys are kept for a
//! call without credentials. This function cannot inspect the secret query
//! entries, middleware, custom transport or later edits of an opaque call; use a
//! separate description, as below, and limit your edits to the headers the API returned.
//!
//! Give the second description a [`Body`](concord_core::Body) input and write
//! `body bytes;`, as below. Inputs are borrowed inside a description: construct
//! a `Body` from your bytes before passing it to the call, rather than passing a
//! `Bytes` input to `Body::new` inside the description.
//!
//! This upload uses a ticket from the API, an upload base chosen separately, and the
//! header names and values returned at run time. Reading the ticket needs the feature
//! `json`; this module itself needs no feature.
//!
//! ```no_run
//! use concord_api::{Base, Body, Json, Secret};
//! use concord_api::http::{HeaderMap, HeaderName, HeaderValue};
//! use serde::Deserialize;
//!
//! #[derive(Deserialize)]
//! struct ReturnedHeader { name: String, value: String }
//! #[derive(Deserialize)]
//! struct UploadTicket { url: String, headers: Vec<ReturnedHeader> }
//! concord_api::api! {
//!     client Files(token: Secret) {
//!         base "https://files.example.test";
//!         headers { "authorization" = token; }
//!         POST ticket() -> UploadTicket { path "uploads"; read Json; }
//!     }
//! }
//! concord_api::api! {
//!     client Uploads(origin: Base) {
//!         base origin;
//!         POST send(bytes: Body) { body bytes; }
//!     }
//! }
//! async fn upload(token: Secret, bytes: Body) -> Result<(), Box<dyn std::error::Error>> {
//!     let ticket = Files::new(token).ticket().await?;
//!     let origin: Base = "https://uploads.example.test".parse()?;
//!     let uploads = Uploads::new(origin);
//!     let mut returned = HeaderMap::new();
//!     for header in ticket.headers {
//!         returned.append(HeaderName::from_bytes(header.name.as_bytes())?,
//!             HeaderValue::from_str(&header.value)?);
//!     }
//!     concord_api::transfer::at(uploads.send(bytes), &ticket.url)?
//!         .edit_request(move |request| request.headers_mut().extend(returned.clone()))
//!         .await?;
//!     Ok(())
//! }
//! ```
//!
//! Concord's default HTTP client follows no redirects. The generated upload call keeps
//! the usual rules for timeouts, retries, readers and bodies that can be sent only
//! once. The returned headers must be trusted and must match the actual body; a raw
//! `edit_request` is the author's responsibility and runs after the core's checks. This
//! module implements no upload-session protocol, no reconnection and no resumption of
//! downloads.

use concord_core::page::{Call, NamedCall};
use concord_core::Error;
use std::error::Error as StdError;
use std::fmt;
use std::sync::Arc;

/// Why [`at`] refused a URL; the error holds no URL and no other value of the request.
///
/// Parser errors keep their original cause, which holds no value, in `source()`; the
/// other variants have no lower-level cause. `Display` and `Debug` omit causes. Errors
/// from `at` are returned at once, before there is a call error; an origin that does
/// not match arrives instead as the engine's `concord_api::Error`, when the call is sent.
///
/// [`at`] returns this error directly. [`at_call`] keeps it as the source of the generated
/// client's Build error, so one function can use `?` for URL checks and call failures.
///
/// Checks run in this order: the byte bound; the literal authority form; written
/// user information and fragments; URL parsing; the scheme and parsed authority;
/// parsed user information; URL and absolute-join spelling; HTTP URI parsing and
/// spelling. The first failed check determines the variant, even
/// when later checks would also refuse the input.
///
/// ```no_run
/// use concord_api::transfer::{at, TransferError};
/// fn checked<C: concord_api::page::Call>(call: C, url: &str) -> Result<C, TransferError> {
///     at(call, url) // Validation errors are returned here, not by the later await.
/// }
/// ```
#[non_exhaustive]
#[derive(Clone)]
pub enum TransferError {
    /// URL parsing failed after the length, literal-authority and written-part checks.
    ///
    /// This includes malformed hosts or ports, such as `https://[invalid]/p` or
    /// `https://storage.test:70000/p`, a literal host space
    /// (`https://sto rage.test/p`), or U+0001 in a host. Whitespace or controls
    /// that parse successfully but change spelling instead produce
    /// [`ChangedUrl`](Self::ChangedUrl).
    /// The original parser cause contains no input text.
    InvalidUrl(Arc<dyn StdError + Send + Sync>),
    /// The canonical URL passed the earlier checks but the HTTP URI parser refused it.
    ///
    /// For example, ``https://sto`rage.test/p`` retains its spelling as a URL,
    /// but its host's backtick is invalid in an HTTP URI. The original,
    /// value-free URI parser cause is retained. A successful URI conversion that
    /// changes spelling instead produces [`ChangedUrl`](Self::ChangedUrl).
    InvalidUri(Arc<dyn StdError + Send + Sync>),
    /// The text lacks a literal `://` followed by a nonempty authority, or the
    /// parsed HTTP(S) URL lacks a host or cannot serve as a base.
    ///
    /// A `://` that comes after a `/`, `?`, `#` or backslash does not follow the scheme,
    /// so it starts no authority (`//host`): `/x://example`, a relative reference, and
    /// `urn:example:x?q=https://u.test/p`, which has no authority, are refused alike.
    /// This covers empty and relative input, `mailto:user@example.test`, missing
    /// slashes (`https:storage.test/p`, `https:/storage.test/p`), extra slashes
    /// before the host (`https:///storage.test/p`), and a backslash in place of
    /// an authority slash (`https:\\storage.test/p`). The written authority ends
    /// at the first `/`, `?`, `#` or backslash; an empty one fails before parsing.
    NotAbsolute,
    /// The parsed scheme is neither `http` nor `https`, for example
    /// `ftp://storage.test/p` or `data://storage.test/p`.
    ///
    /// Input without the literal authority form, such as `mailto:user@example.test`,
    /// produces [`NotAbsolute`](Self::NotAbsolute) first. Written user information
    /// or a fragment produces [`ForbiddenUrlPart`](Self::ForbiddenUrlPart) first.
    UnsupportedScheme,
    /// The written authority contains `@`, the text contains a literal `#`, or
    /// parsed user information is present.
    ///
    /// An explicit empty user (`https://@storage.test/p`) and an empty trailing
    /// fragment (`https://storage.test/p#`) are refused too. Encoded `%23` in a
    /// path or query is ordinary data. The length and literal-authority checks
    /// take precedence, so a fragment-only reference is [`NotAbsolute`](Self::NotAbsolute).
    ForbiddenUrlPart,
    /// URL parsing, resolving the absolute URL, or successful HTTP URI conversion
    /// would change spelling after the earlier checks passed.
    ///
    /// This covers uppercase scheme/host, noncanonical host/port spelling, an
    /// inserted root path, removed dot segments, leading/trailing ASCII spaces
    /// or controls, removed tabs/LF/CR, and encoded spaces, controls (such as
    /// U+0001) or non-ASCII path/query characters.
    /// A path backslash (`https://storage.test/a\b`) also changes
    /// spelling; missing authority slashes instead produce [`NotAbsolute`](Self::NotAbsolute).
    /// Whitespace or controls that make parsing fail produce [`InvalidUrl`](Self::InvalidUrl).
    ChangedUrl,
    /// The original text exceeds 65,534 bytes, regardless of its syntax.
    ///
    /// This check runs first; even relative input of 65,535 bytes produces this
    /// variant. The bound counts UTF-8 bytes, not characters.
    UrlTooLong,
}

impl fmt::Debug for TransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = match self {
            Self::InvalidUrl(_) => "InvalidUrl",
            Self::InvalidUri(_) => "InvalidUri",
            Self::NotAbsolute => "NotAbsolute",
            Self::UnsupportedScheme => "UnsupportedScheme",
            Self::ForbiddenUrlPart => "ForbiddenUrlPart",
            Self::ChangedUrl => "ChangedUrl",
            Self::UrlTooLong => "UrlTooLong",
        };
        f.debug_tuple(name).finish()
    }
}

impl fmt::Display for TransferError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::InvalidUrl(_) => "transfer URL could not be parsed",
            Self::InvalidUri(_) => "transfer URL is not an HTTP URI",
            Self::NotAbsolute => "transfer URL must have an absolute authority",
            Self::UnsupportedScheme => "transfer URL must use HTTP or HTTPS",
            Self::ForbiddenUrlPart => "transfer URL must omit user information and fragments",
            Self::ChangedUrl => "transfer URL spelling would change",
            Self::UrlTooLong => "transfer URL exceeds 65,534 bytes",
        })
    }
}

impl StdError for TransferError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::InvalidUrl(source) | Self::InvalidUri(source) => Some(source.as_ref()),
            _ => None,
        }
    }
}

/// Returns whether a returned URL passes the URL text checks used by [`at`] and [`at_call`].
///
/// This checks for an absolute HTTP(S) URL with no user information or fragment and
/// requires its spelling to survive URL and HTTP URI parsing. Origin checks still
/// run when the engine builds the request.
#[must_use]
pub fn is_valid_url(url: &str) -> bool {
    validate_url(url).is_ok()
}

/// Checks the URL text, then returns `call.at_url(url)`, through the public `Call` trait.
///
/// No request is built or sent here. The helper cannot inspect the call's base or
/// remove its secrets; the engine rejects another origin before sending. Use a separate
/// description without credentials, and do not change its target later.
///
/// The accepted URL's path and query reach the transport byte for byte for a
/// description with no [`Secret`](concord_core::Secret) query entry. The engine
/// reattaches every such entry when applying `at_url`, replacing returned pairs
/// whose decoded key matches, even when the URL had no matching key. This helper
/// cannot detect those entries in an opaque call. Raw edits, middleware and custom
/// transports that change the target also remain the author's responsibility.
///
/// # Errors
///
/// `at(call, url)?.await?` involves two error types: [`TransferError`] from `at`, then
/// `concord_api::Error` from sending, including a Build error for another origin. For a
/// typed error of your application, use the two-line form below to handle each step.
/// Give the upload description a [`Body`](concord_core::Body) input, and build that
/// body before passing it to the call, because the inputs of a description are borrowed.
///
/// ```no_run
/// use concord_api::{Body, transfer::TransferError};
/// concord_api::api! {
///     client Uploads {
///         base "https://uploads.example.test";
///         POST send(bytes: Body) { body bytes; }
///     }
/// }
/// #[derive(Debug)]
/// enum UploadError { Url(TransferError), Call(concord_api::Error) }
/// async fn upload() -> Result<(), UploadError> {
///     let uploads = Uploads::new();
///     let bytes = concord_api::bytes::Bytes::from_static(b"payload");
///     let body = Body::new(bytes, "application/octet-stream");
///     let url = "https://uploads.example.test/file?sig=%2f+&key=1&key=2";
///     let call = concord_api::transfer::at(uploads.send(body), url).map_err(UploadError::Url)?;
///     call.await.map_err(UploadError::Call)?;
///     Ok(())
/// }
/// ```
#[must_use = "send the validated call to perform the transfer"]
pub fn at<C: Call>(call: C, url: &str) -> Result<C, TransferError> {
    validate_url(url)?;
    Ok(call.at_url(url))
}

fn validate_url(url: &str) -> Result<(), TransferError> {
    if url.len() > 65_534 {
        return Err(TransferError::UrlTooLong);
    }
    let (scheme, rest) = url.split_once("://").ok_or(TransferError::NotAbsolute)?;
    // A `://` after a `/`, `?`, `#` or backslash does not follow the scheme: it starts no authority.
    if scheme.contains(['/', '?', '#', '\\']) {
        return Err(TransferError::NotAbsolute);
    }
    let authority = rest.split(['/', '?', '#', '\\']).next().unwrap_or_default();
    if authority.is_empty() {
        return Err(TransferError::NotAbsolute);
    }
    // Check the written authority too: parsing erases an explicitly empty user.
    if authority.contains('@') || url.contains('#') {
        return Err(TransferError::ForbiddenUrlPart);
    }
    let parsed = concord_core::reqwest::Url::parse(url)
        .map_err(|source| TransferError::InvalidUrl(Arc::new(source)))?;
    if !matches!(parsed.scheme(), "http" | "https") {
        return Err(TransferError::UnsupportedScheme);
    }
    if !parsed.has_host() || parsed.cannot_be_a_base() {
        return Err(TransferError::NotAbsolute);
    }
    if !parsed.username().is_empty() || parsed.password().is_some() {
        return Err(TransferError::ForbiddenUrlPart);
    }
    if parsed.as_str() != url {
        return Err(TransferError::ChangedUrl);
    }
    // at_url resolves through Url::join, even for an absolute URL. Check that
    // spelling as well; the literal authority makes it independent of the base.
    let joined = parsed
        .join(url)
        .map_err(|source| TransferError::InvalidUrl(Arc::new(source)))?;
    if joined.as_str() != url {
        return Err(TransferError::ChangedUrl);
    }
    let uri: concord_core::http::Uri = url
        .parse()
        .map_err(|source| TransferError::InvalidUri(Arc::new(source)))?;
    // Uri equality ignores scheme/authority case; compare serialized bytes.
    let serialized_uri = uri.to_string();
    if serialized_uri != url {
        return Err(TransferError::ChangedUrl);
    }
    Ok(())
}

/// Checks a returned URL as [`at`] does, using the client's error type for a refusal.
///
/// The error is Build, with the [`NamedCall`]'s endpoint, zero attempts, no response and a
/// [`TransferError`] as its source. The call still checks the origin when building the request.
/// Use a separate description without the API's credentials or middleware.
///
/// ```no_run
/// use concord_api::Body;
///
/// concord_api::api! {
///     client Uploads {
///         base "https://uploads.example.test";
///         PUT put(bytes: Body) { body bytes; }
///     }
/// }
///
/// async fn upload(uploads: &Uploads, url: &str, bytes: Body) -> uploads::Result<()> {
///     concord_api::transfer::at_call(uploads.put(bytes), url)?.await
/// }
/// ```
#[must_use = "send the validated call to perform the transfer"]
pub fn at_call<C: NamedCall>(call: C, url: &str) -> Result<C, Error<C::Problem>> {
    at(call, url).map_err(|source| {
        concord_core::__private::transfer_url_error(C::ENDPOINT, Box::new(source))
    })
}
