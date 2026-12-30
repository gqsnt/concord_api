# concord-extras

The formats, pagers and middleware that ship with
[Concord](https://github.com/gqsnt/concord_api), which turns the description of an HTTP API into a
typed Rust client.

**Applications depend on `concord-api`**, which re-exports this crate and forwards its features.

It holds the body writers (JSON, forms, multipart, gzip), the readers (JSON, text, bytes, JSON lines
and server-sent events), the pagers, and the optional middleware: tokens that are renewed, AWS
signatures and rate limits. All of it is written against the public traits of `concord-core`, so its
source is also a set of worked examples for writing your own.
