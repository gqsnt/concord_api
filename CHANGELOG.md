# Changelog

The crates `concord-api`, `concord-core`, `concord-macros`, `concord-extras` and `concord-testkit`
share one version and this changelog. The format follows
[Keep a Changelog](https://keepachangelog.com), and the versions follow
[Semantic Versioning](https://semver.org).

## Unreleased

## 5.0.0 - not yet published

The first release on crates.io, as `concord-api`. It is a new design: a description written for
Concord 4, which was available only from the repository, has to be rewritten.

### The language

- `concord::api!` describes a client as a tree of scopes and endpoints. The base, the path, the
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
