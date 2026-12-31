# Contributing

Bug reports, questions and pull requests are all welcome. For a change to the language of `api!`
or to a public type, please open an issue first: it is much easier to discuss a description on
paper than an implementation.

[ARCHITECTURE.md](ARCHITECTURE.md) explains how the code is laid out.

## Running the checks

You need stable Rust, and 1.88 for the minimum supported version. Nothing else.

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --all-features --no-deps
cargo check --manifest-path fuzz/Cargo.toml
```

All features include `native-tls`, which needs the headers of OpenSSL on Linux (`libssl-dev`,
`openssl-devel`).

The full test run takes a few minutes, most of it in the compile-time tests of the macro. While you
work, run the package that you are changing:

| You change | Run |
|---|---|
| `concord-core`, `concord-extras` | `cargo test -p concord-core -p concord-extras --all-features` |
| `concord-macros` | `cargo test -p concord-macros` |
| What a client does as a whole | `cargo test -p integration --all-features` |

No test contacts a real service. Those in `tests/integration/tests/wire` open sockets on
`127.0.0.1`.

## Changing the macro

A message of the macro is part of its interface. Each has a case in `concord-macros/tests/ui/fail`,
with the expected output next to it. When you add or change one:

```sh
TRYBUILD=overwrite cargo test -p concord-macros --test ui   # rewrite the expected messages
UPDATE_SNAPSHOTS=1 cargo test -p concord-macros --lib       # rewrite the resolved descriptions
```

Then read the diff as a user would read the message. It should say what is wrong, point at the
line that caused it, and give text that can be pasted.

The files in `ui/rustc` record errors that `rustc` words itself. Their text changes between
compilers, so it is compared only on the version that `ui.rs` names.

## Changing the engine

Behaviour that a caller can observe needs a test that sends a request, usually with
`concord_testkit::Script`. If the change is about when something happens, use the paused clock and
assert the instant.

## Changing the documentation

The guide in `concord-api/src/guide` and the reference in `concord-macros/src/reference.md` are shown on
docs.rs and on the [website](https://gqsnt.github.io/concord_api/), which renders the same files. Their
examples are doc tests. After an edit, run `cargo test --doc -p concord-api -p concord-macros
--all-features`, then `node website/build.mjs && node website/check.mjs`.
[website/README.md](website/README.md) says which file each page comes from.

## What belongs in Concord

`concord-extras` ships something when it is easy to get wrong and the same for every API that needs
it: framing a stream of records, renewing a token once for many callers, signing for AWS. What
differs from one API to the next belongs in the description of that API, or in a few lines of the
user's own code; there, Concord's part is to make those lines possible.

## Releasing

The five crates share one version and are released together.

1. Set the version in the root `Cargo.toml` and in the `=` requirements between the crates. Raise the
   requirement of `concord-testkit` only when it uses something new of the core.
2. Give the release a date in [CHANGELOG.md](CHANGELOG.md).
3. Run the checks above, and `cargo package` for the five crates.
4. Tag the commit, then publish in this order: `concord-core`, `concord-macros`, `concord-extras`,
   `concord-testkit`, `concord-api`.

Cargo's rules for [semantic versioning](https://doc.rust-lang.org/cargo/reference/semver.html)
apply to the public API and to the signatures that `api!` generates. The hidden `__private` module,
the wording of messages and the generated documentation may change in any release.

`concord-api`, `concord-core`, `concord-macros` and `concord-extras` require each other with `=`,
because the generated code uses hidden items of the core. `concord-testkit` uses its public traits
only, and accepts any later 1.x release of it.

### A new major version of `reqwest`

The types of `reqwest`, `http` and `bytes` are part of the public API: `Transport` and `Middleware`
take a `reqwest::Request`, and all three crates are re-exported. So the version in the root
`Cargo.toml` is a promise:

- A release of `reqwest` that Cargo treats as compatible (0.13.x) is taken in any release.
- An incompatible one (0.14, or 1.0) is a breaking change here too, however little of our own code it
  touches, and waits for the next major version of Concord. The same holds for `http` and `bytes`.
- The features of `reqwest` that Concord forwards may grow in a minor release. None is removed.

A user who needs another version of `reqwest` before that can implement `Transport` over it.

### Names that generated code may use

`api!` writes methods next to those that a description names, so a new one could clash with an
input or an endpoint that already exists. The reference of the macro reserves every name that
starts with `with_`, on the client, its scopes and its calls. A new setting is therefore called
`with_…`, and may come in a minor release. A generated method with any other name is a breaking
change, unless its name was already refused.

## License

Contributions are dual licensed under the MIT and Apache 2.0 licenses, like the rest of Concord.
