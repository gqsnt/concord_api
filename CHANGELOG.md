# Changelog

The crates `concord-api`, `concord-core`, `concord-macros`, `concord-extras` and `concord-testkit`
share one version and this changelog. The format follows
[Keep a Changelog](https://keepachangelog.com), and the versions follow
[Semantic Versioning](https://semver.org).

## Unreleased

## 1.1.0 - 2026-12-31

### Migration from 1.0

- Keep the Cargo package `concord-api` and change Rust paths from `concord::` to `concord_api::`.
  To retain the old spelling, rename the dependency in Cargo and put `crate concord;`
  inside each client.
- `Script` and `Server` now fail on drop for unmatched requests and unused rules.
  Call `.lenient()` when a test deliberately permits them.
- Use the generated client module's `extend!` macro to add resources in separate files.
  Visible clients can supply shared inputs and parts used only in those files.

### Behaviour that changes

- `concord_api::Http` states that a request was not sent when no connection was made for it: the name
  did not resolve, the connection was refused, the TLS handshake failed, or the connect timeout
  expired. `Error::request_not_sent` is `true` then, and an exchange of `Rotating` that maps its error
  with `RenewalError::from_call` keeps the refresh token. An identity server that is down for a while no
  longer locks an account out.
- `Renewed` goes on sending a token that is still valid inside the `early_by` margin, and renews it
  beside those requests. Only an expired token makes a call wait. After an early renewal that
  failed, the next one waits a second.
- `after_401` allows its one retry whichever attempt receives the `401`, so `503`, `401`, `200` is a
  call that succeeds.
- The body that `send_raw` hands over is under the idle timeout and the call timeout.
- A list whose next page repeats any of its recent requests is an error, not only one that repeats
  the last request. A next page with a user name or a password in its URL is refused.
- The announced length of a response without a body (`HEAD`, `1xx`, `204`, `304`) is not enforced.
- A `Link` header with an empty `rel` is an error instead of the end of the list, and the longest of
  several `Retry-After` headers counts.
- A body timeout that the transport reports has the class `Timeout`, so `is_timeout()` is `true`.
- `Error::details` hides the headers that usually carry credentials, and the query of a `Location`. A connection that was made and
  broke reads "connection lost before a response". A timeout after an attempt that had a status names
  that status.
- In `concord-testkit`, `Debug` of a recorded request leaves out its body and the values that
  usually carry credentials, and a builder that panics adds nothing.

### Added

- Settings of a client and of a call: `with_attempt_timeout`, and `with_redirects`, which follows
  redirects without giving another origin credentials, a body or headers of your own.
  `Http::follow_redirects` does the same for a transport. A redirect that Concord follows does
  not leave the origin when the `reqwest` client has default headers or cookies of its own. A
  `reqwest::Client` passed as the transport needs `Policy::none()` to leave redirects to Concord.
- `Retry::backoff` with `Jitter`, `Retry::when_exactly` for a rule whose wait is not randomized, and
  `Tried::earlier`.
- `auth::replay_after_401`, which covers a `POST`; `Renewed::driver`, a future that finishes a renewal
  when calls are too short to wait for it; and `Rotating::reuse_within`, for a provider that
  accepts a replaced refresh token for a while.
- `Middleware::on_call_end` and `CallEnd`, the final outcome of each call; `TryInfo::path_template`;
  and `tracing` spans for calls and attempts, with an event at the end of each call.
- `Error::previous_status` and `Error::problem_error`.
- `Pages::with_max_pages`, `with_total_timeout`, `with_links_from` for an API behind a gateway,
  `next_url` to continue a walk later, and `last_page`.
- `bearer` and `api_key` at the root of `concord_api`, and `try_basic`, which refuses what HTTP Basic cannot
  carry.
- The features `native-tls`, `brotli`, `zstd` and `cookies`.
- `concord-testkit`: conditions on a header, a query parameter or a JSON body; `times(n)` and
  `always()`; `Script::on`; `strict()` on both fakes; `Server::assert_exhausted`; `Request::json` and
  `Request::full_debug`; and a report on stderr for a request that nothing takes.

### Changed

- The minimum supported Rust version is 1.88, down from 1.96.
- `Items` over pages that are all empty gives other tasks a turn.
- `concord-testkit` accepts any `concord-core` from 1.1 on, below 2.0.

### Documentation

- A [website](https://gqsnt.github.io/concord_api/) with the guide, the reference and the examples, and a
  search over all of them.
- New chapters: getting started, observability, recipes and a glossary.
- Every GitHub client in the documentation sends a `user-agent`, and the examples that download an
  archive allow its redirect.

## 1.0.0 - 2026-12-30

The initial 1.0.0 release on crates.io, as `concord-api`.

### The language

- `concord_api::api!` describes a client as a tree of scopes and endpoints. The base, the path, the
  query, the headers, the reader and the status arms are inherited; `override` and `remove` are the
  only ways to change an inherited line.
- Parts share inputs, and the statements that place them, between endpoints.
- Optional inputs, marked `name?: T`, become methods of the call.
- `status { }` gives a status its own meaning, such as `404 => None`.
- An inherited `Secret` does not compile under another `base` until it is written there again.

### Calls

- One error type per client, with four kinds: Build, Transport, Refused and Mismatch. `problem T;`
  decodes the API's own error body.
- An idle timeout of 30 seconds by default, and an optional timeout for the whole call.
- Retries that are off by default, and repeat a request only when that is known to be safe.
- Pages and items as streams, with pagers for `Link` headers, cursors, offsets, page numbers and
  next-page URLs.
- Conditional requests, raw responses, edits of the built request, and calls to a URL that the API
  returned.

### Included

- Bodies: JSON, JSON lines, flat and nested forms, multipart, gzip, and streams that can be
  reopened for another attempt.
- Readers: JSON, text, bytes, byte streams, JSON lines and server-sent events.
- Middleware: `auth::Renewed`, `auth::Rotating`, `sign::SigV4` and `limit::Limit`.
- `concord-testkit`: a scripted transport on a virtual clock, and a scripted local server.
