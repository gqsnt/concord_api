# Contributing to Concord

This page is for anyone who wants to change Concord. It covers what you need, the one command that checks everything, how the tests are organised, and how a release is made.

## What you need

- Rust 1.101.0 with Clippy and rustfmt, plus Rust 1.96 (`rustup toolchain install 1.96`). The minimum supported release remains 1.96.
- [`just`](https://github.com/casey/just), to run the checks.
- [`cargo-nextest`](https://nexte.st), which runs the tests.
- Python 3.13 or later for the full suite. Packaging uses `glob.translate`.

Every check is offline (`cargo --offline`), so fetch the dependencies once before you start: `cargo fetch --locked`, and `cargo fetch --locked --manifest-path tools/measure/Cargo.toml` for `just bench` and the `allocations` mutation check in `just release`. Some tests open a socket on `127.0.0.1`.

## Continuous integration

[CI](.github/workflows/ci.yml) runs on pull requests, pushes to main and manual dispatch.
The Linux jobs use the locked dependency graph and allow loopback sockets.

| Target | Rust | Checks |
|---|---|---|
| x86-64 Linux | 1.101.0 | Format, tool tests, links, default and all-feature checks, Clippy, `just features-smoke`, workspace build, nextest including compiler fixtures, doctests, the pull request example, strict docs, packaging and consumers |
| x86-64 Linux | 1.96 | All-feature workspace check and the full macro package tests, including diagnostics |
| x86-64 Linux | nightly-2026-10-13 | Exact public surface comparison of `concord` and `concord-testkit` |
| macOS and Windows hosted runners | 1.101.0 | Facade without defaults and the default quickstart example only |

These are check configurations. The smoke jobs make no broader platform guarantee.
CI pins just 1.60.0 and cargo-nextest 0.9.154. Match the current compiler locally with
`rustup toolchain install 1.101.0 --component rustfmt,clippy` and
`export RUSTUP_TOOLCHAIN=1.101.0`. When advancing it, review every changed
[compiler diagnostic](concord-macros/tests/README.md) on both toolchains.

For a short local feature check, `just features-smoke` tests defaults, no defaults,
each of the 15 flags alone and all features. Release qualification still requires
`just release`, including both large feature checks and all 412 mutations.

## The one command

```sh
just gate
```

It runs these steps in order and stops at the first failure:

| Step | What it checks |
|---|---|
| `props` | The property tests of `concord-core` and `concord-extras` (256 cases each; `PROPTEST_CASES=4096 just props` for more). |
| `fmt` | `cargo fmt --check`. |
| `check` | The workspace and every target, with the default features, then with every feature (`--all-features`). |
| `lint` | Clippy on every target; a warning is an error. |
| `test` | Every test, with `cargo nextest`, then the doc tests. |
| `doc` | The documentation builds. |
| `msrv` | The all-feature workspace checks and the macro package tests run on Rust 1.96. |
| `features` | Defaults plus 1,030 combinations for `concord-api`. Each subset of Concord flags runs with none and all of the reqwest forwarders, then each forwarder runs alone. |
| `todo` | Counts the `todo!()` left in each crate (Clippy rejects them). |
| `matrix` | Lists the tests of each contract, found by the number in their names, in `target/contracts-matrix.md`. It only reports: a contract with no test does not stop the gate. `just matrix --strict` fails on a contract with neither a test nor a reason in [`tools/NO-TEST.md`](tools/NO-TEST.md). |
| `links` | Every link between the Markdown files points to a file that exists, and every link to a heading points to a heading on that page (`tools/links.py`). A missing file or a missing heading fails. |

Each step is also a recipe of its own: `just test`, `just lint`, `just matrix`, `just links`. `just` alone lists every recipe.

Where local sockets cannot be opened, `CONCORD_SKIP_SOCKETS=1 just gate` skips the tests that need one, and prints how many it skipped.

## The slower checks

| Command | What it does |
|---|---|
| `just release` | Everything a release needs, in order: `surface`, `gate`, `docs-audit`, `doc-examples`, `call-doc-search`, `call-editor`, `panics`, `package`, `features-all`, `mutants`. The call probes need Node, `rust-analyzer`, and `rust-src`. |
| `just surface` | Compares all-feature public signatures and default-feature public paths for `concord-api` and `concord-testkit` with the checked-in snapshot. |
| `just mutants` | Puts known bugs into the engine, one at a time, and checks that a test catches each one. |
| `just package` | Checks the files and licenses in all five archives and runs default, no-default and all-feature checks on each. Runs both README programs and a text call without defaults against extracted sources in separate Cargo workspaces under `target/` (under `RUNNER_TEMP` outside the checkout in CI). |
| `just features-all` | Repeats the 1,030 combinations on stable and 1.96, plus default and no-default checks for every isolated member. |
| `just panics` | Lists every place in the library code that could panic; each one needs a `PANIC-SAFETY` comment that explains why it cannot. |
| `just docs-audit` | Builds the documentation of `concord-api`, `concord-core`, `concord-extras` and `concord-testkit` with strict `rustdoc`, and lists the doc comments that only repeat a name. |
| `just doc-examples` | Checks that the complete descriptions in the guide, the reference overview, this repository's `README.md` and the example pages match their copies in `tests/real-apis`, and that those copies compile. `just test` runs it too. To refresh the copies, `python3 -B tools/doc_examples.py` writes candidates under `target/doc-examples/`; review them and copy them to the paths shown there. The recipes of the guide are kept whole in `tests/real-apis` (most in `fixtures/recipes`); its tests run them and check each against its page, word for word. |
| `just bench` | Opt-in measurements: the time and the allocations of a call. |

The tests of the tools themselves have no recipe; run them by hand: `python3 -B -m unittest discover -s tools`.

## Changing the public API

`just surface` needs an installed Rust nightly toolchain with rustdoc JSON
format 61 (the 2026-10-13 nightly) and the `x86_64-unknown-linux-gnu` target.
It runs offline and selects `nightly-2026-10-13` by default. Set
`CONCORD_SURFACE_TOOLCHAIN` to compare with another installed toolchain.
The other release steps continue to use their usual toolchains.

Run `just surface` before refreshing the snapshot. When it reports public changes,
name each reported Rust path in inline code under `## Unreleased` in
[CHANGELOG.md](CHANGELOG.md), for example `concord_testkit::script::Request::url`.
Include each public alias the check reports. For changes to an implementation,
use the path shown in the diff. An Unreleased entry covers later changes to
the same path in that release, so inspect the diff printed by `just surface`
and the snapshot diff before committing. `just surface --update` refreshes
the snapshot once the public entries are present. Hidden changes require only
a snapshot refresh. `just release` requires an exact match via
`just surface --release`.

The snapshot covers feature gating that changes which public paths are
available with default features. Other feature combinations, `Send` inferred
from an `async` function body, and the `api!` grammar are outside its scope.

## The layout

```text
concord-api/      the crate a user depends on (library name `concord`): the facade, and examples/
concord-core/     the engine and the traits
concord-macros/   api!; its documentation is src/reference.md
concord-extras/   the body writers, the readers, the pagers, basic, auth, sign, limit, transfer, tower
concord-testkit/  for tests: a scripted local server, a transport with virtual time
tests/            workspace crates that are never published (see tests/README.md)
tools/            the scripts behind `just`
docs/             the guide, the reference, real APIs, internals, design
```

## Before you propose a new value

A need that the description cannot express becomes a value in `concord-extras`, a recipe in the guide, or nothing in Concord. Read [a value, a recipe, or nothing](docs/design/scope.md#a-value-a-recipe-or-nothing) first: it gives the rule and the cases that decided it.

## How the tests are organised

**A contract has a number.** [The contracts](docs/reference/contracts.md) say what the engine and the generated code must do, line by line: `C5.4` is the line about a body read whole and its limit. A test that checks a contract starts its name with the contract's number: `c5_4_an_announced_size_over_the_limit_is_a_mismatch_before_anything_is_read`. `just matrix` lists the tests of each contract.

**The same tests run twice.** The test clients (`Tasks` and `Riot` of [the tour](docs/guide/tour.md), and `Files`, `Feed`, `Shapes`) exist in two versions: written by hand in `tests/tour`, exactly as the macro would generate them, and generated by the macro in `tests/tour-gen`. The test files live in `tests/tour/tests` and `tests/conformance/tests`; each `-gen` crate includes the same files with `#[path = …]`, so one test runs on both clients. Any difference between the macro and the hand-written model makes a test fail. [`tests/README.md`](tests/README.md) describes what each crate contains.

**To add an endpoint to a tour client:**

1. Add it to the description in `tests/tour-gen/src/<client>.rs`.
2. Add the same lines to the description that appears as a comment at the top of `tests/tour/src/<client>.rs`. A test (`c1_20_…`) compares the two.
3. In `tests/tour/src/<client>.rs`, write by hand the code that the macro generates for it, in the same way as the endpoints around it.
4. Write its test once, in `tests/tour/tests` or `tests/conformance/tests`. It runs on both sides.

**Against a real server.** `tests/wire` puts generated clients against a local [axum](https://github.com/tokio-rs/axum) server, over HTTP/1.1 and over HTTP/2 without TLS: retries, HTTP/2 connections, redirects, compression, bodies, records, pages and limits, as a real server stack frames them. Each test starts its own server on `127.0.0.1`; a test that waits runs on Tokio's paused clock, which the server shares. `just wire` runs them alone. Every test there opens a socket, so a new one is also added to `tools/socket-tests.txt`, where `CONCORD_SKIP_SOCKETS=1` finds it.

## The rules of the code

The workspace lints enforce these rules, and `just gate` fails on any violation:

- No `unsafe` (`unsafe_code = "forbid"`).
- No `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, `dbg!`, no printing, and no indexing that can panic, outside tests (`clippy.toml` allows them in tests).
- Every public item is documented (`missing_docs = "deny"`).
- The macro's messages are part of its interface: the 46 messages in [the messages](docs/reference/messages.md) are compared with the macro, word for word.

## How a release is made

The five library crates share one version, in `[workspace.package]` of the root `Cargo.toml`, and pin each other with an exact version (`=5.0.0`). Publishing is blocked by `publish = false`: the libraries inherit it from `[workspace.package]`. The test packages set it directly.

1. Set the new version in `[workspace.package]` and in every `=` pin between the crates; update `Cargo.lock` and move qualified Unreleased changes into its entry in [CHANGELOG.md](CHANGELOG.md) and the crate changelogs. Keep the 5.x lineage for a stable v5 release.
2. Switch install snippets in the root and crate READMEs, guide, and Rust documentation from adjacent source paths to the candidate’s version (for example `concord-api = "5.0.0"`, or `{ version = "5.0.0", features = [...] }` where needed). Remove source-preview wording only when appropriate. The package check accepts the literal adjacent path or the exact candidate version and resolves both from its own archives. Do not claim crates.io availability before actual publication.
3. Run `just release`. Every step must pass on the final release candidate.
4. Only with owner approval, enable publication for the five libraries in `[workspace.package]` and repeat qualification. Keep all test packages private. Publish in dependency order: `concord-core`, `concord-macros`, `concord-extras`, `concord-api`, `concord-testkit`. Confirm each package/version is visible in the registry before its dependent package. Verify the actual registry installation from a clean consumer afterwards. The offline archive gate is not proof of registry acceptance.

## Build the documentation site

`python3 tools/site.py` writes only `index.html`, `guide.html`, `design.html` and `.nojekyll` under `target/pages`. Open `target/pages/index.html` locally. The builder retains links between the three pages and pins links to source and Markdown documentation to the exact Git revision. It fails on missing local pages or anchors.

To publish this artifact after the candidate is approved and on `main`, choose GitHub Actions as the repository’s Pages source in Settings, then manually run the [Concord documentation workflow](.github/workflows/pages.yml) on `main`. Nothing is deployed from a pull request or automatically when a branch changes. Only after a successful deployment add the live Pages URL to the repository homepage and README.

## Licence

A contribution is licensed under either of the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at the user's option, like the rest of Concord.
