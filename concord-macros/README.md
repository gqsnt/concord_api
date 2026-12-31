# concord-macros

The macro `api!` of [Concord](https://github.com/gqsnt/concord_api), which turns the description of
an HTTP API into a typed Rust client.

**Do not depend on this crate directly.** Depend on `concord-api` and write `concord_api::api! { … }`:
the generated code names items of that crate, at exactly the same version.

The [documentation of `api!`](https://docs.rs/concord-api/latest/concord_api/macro.api.html) is the
reference of the language.
