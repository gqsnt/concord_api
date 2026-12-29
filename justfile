# List contributor commands.
[private]
default:
    @just --list

# Run property tests; set PROPTEST_CASES to change the default 256 cases.
[no-exit-message]
props:
    @python3 -B tools/gate.py props

# Check Rust formatting.
[no-exit-message]
fmt:
    @python3 -B tools/gate.py fmt

# Check every workspace target with default and optional features.
[no-exit-message]
check:
    @python3 -B tools/gate.py check

# Run Clippy with warnings treated as errors.
[no-exit-message]
lint:
    @python3 -B tools/gate.py lint

# Run tests and doctests; CONCORD_SKIP_SOCKETS=1 reports and skips local-socket cases.
[no-exit-message]
test:
    @python3 -B tools/gate.py test

# Run the tests against a local axum server, over HTTP/1.1 and HTTP/2; they open sockets.
[no-exit-message]
wire:
    @cargo nextest run --offline -p wire --all-features

# Build documentation with warnings treated as errors.
[no-exit-message]
doc:
    @python3 -B tools/gate.py doc

# Check the workspace and test the whole macro package on Rust 1.96.
[no-exit-message]
msrv:
    @python3 -B tools/gate.py msrv

# Check the facade with defaults, no defaults, each individual feature and all features.
[no-exit-message]
features-smoke:
    @python3 -B tools/gate.py features-smoke

# Check Concord feature combinations with each optional feature off and on.
[no-exit-message]
features:
    @python3 -B tools/gate.py features

# Count unfinished todo! calls in workspace crates.
[no-exit-message]
todo:
    @python3 -B tools/gate.py todo

# List tests by contract; --strict rejects gaps without a reason in tools/NO-TEST.md.
[no-exit-message]
matrix *args:
    @python3 -B tools/matrix.py {{args}}

# Check files and heading anchors in every tracked Markdown page.
[no-exit-message]
links:
    @python3 -B tools/links.py

# Run all workspace checks and print each result; supports CONCORD_SKIP_SOCKETS=1.
[no-exit-message]
gate:
    @python3 -B tools/gate.py gate

# Verify tests catch each source mutation; supports CONCORD_SKIP_SOCKETS=1.
[no-exit-message]
mutants *args:
    @python3 -B tools/mutate.py {{args}}

# Run opt-in timing and allocation measurements; --expansion [FILE] measures the macro.
[no-exit-message]
bench *args:
    @python3 -B tools/bench.py {{args}}

# Measure opt-in compile time, peak memory and expansion for generated clients.
[no-exit-message]
weight *args:
    @python3 -B tools/weight.py {{args}}

# Check panic-prone operations have local safety reasons.
[no-exit-message]
panics:
    @python3 -B tools/panics.py --list --compiler

# Check feature combinations and detached crates on stable and Rust 1.96.
[no-exit-message]
features-all:
    @python3 -B tools/features.py

# Check the lowest cached dependency resolution on a scratch copy. Nightly is required.
[no-exit-message]
minimal-versions *overrides:
    @python3 -B tools/minimal_versions.py {{overrides}}

# Check public documentation and the rendered facade API.
[no-exit-message]
docs-audit:
    @python3 -B tools/docs.py

# Compare the public API with the release snapshot; --update rewrites it.
[no-exit-message]
surface *args:
    @python3 -B tools/surface.py {{args}}

# Check whole documentation descriptions against their pages and compile them.
[no-exit-message]
doc-examples:
    @cargo test --offline -p real-apis --test pages

# Check that rustdoc search finds an option on its endpoint type.
[no-exit-message]
call-doc-search:
    @python3 -B concord-macros/tests/call_documentation.py call-doc-search

# Check generated call methods in rust-analyzer completion and hover.
[no-exit-message]
call-editor:
    @python3 -B concord-macros/tests/call_documentation.py call-editor

# Package all five libraries and check their unpacked contents and feature sets.
[no-exit-message]
package:
    @python3 -B tools/package.py

# Run the surface check, gate, documentation, packaging, and other release checks.
[no-exit-message]
release:
    @python3 -B tools/release.py
