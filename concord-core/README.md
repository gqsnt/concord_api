# concord-core

The traits and the engine of [Concord](https://github.com/gqsnt/concord_api), which turns the
description of an HTTP API into a typed Rust client.

**Applications depend on `concord-api`**, which re-exports what they need from this crate.

Depend on `concord-core` when you publish a reader, a pager, a middleware or a transport for others
to use. It has no default features, so your crate does not choose a TLS stack or proxy settings for
the applications that use it.

```toml
[dependencies]
concord-core = "5"
```

> [!NOTE]
> Version 5.0.0 is not on crates.io yet. Until it is, depend on the repository:
> `concord-core = { git = "https://github.com/gqsnt/concord_api" }`.

The module `__private` serves the code that the macro generates. It is not part of the public API.
