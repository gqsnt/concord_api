# Architecture

A map for people who want to change Concord. For how to use it, see the crate documentation.

## The crates

```text
concord-api      the facade (library name: concord_api); re-exports the rest
├── concord-macros   api!, from a description to Rust
├── concord-core     the traits, and the engine that runs a call
└── concord-extras   json, form, multipart, pagers, auth, sign, limit, tower
concord-testkit  a scripted transport and a scripted server, for tests
```

Two rules keep the layers apart:

- **The macro knows shapes, not formats.** It understands the tree, the statements, templates and
  status keys. `Json`, `json` and `by_link` are Rust expressions that it copies. It does not know
  that they exist.
- **The core knows traits, not implementations.** It has no format, no authentication scheme and
  no pager. Everything in `concord-extras` is built on traits that users have too. When something
  there needs a private door into the core, the public trait is probably missing something.

The five crates share one version and depend on each other with `=`. Generated code calls
`concord_core::__private`, which is hidden and may change in any release, so a macro and an engine
from different releases must never meet.

## The macro

`concord-macros/src` is a small compiler:

| Step | File | Does |
|---|---|---|
| Parse | `parse.rs`, `ast.rs` | Tokens to a tree. The words of the language are contextual: `query` is a keyword only where a statement can start. |
| Name | `name.rs` | Works out every generated name, and refuses the ones that collide. |
| Resolve | `resolve.rs`, `flat.rs` | One flat list per endpoint of everything that applies to it, with the node that wrote each line. Inheritance, parts, `override` and `remove` end here. |
| Check | `check.rs` | What can only be seen on the flat list: unused inputs, paths, headers, status keys. |
| Write | `write/` | Rust, and its documentation. |

`diag.rs` has every message of the macro, one constructor each.

Three properties are easy to break and are guarded by tests:

- **All mistakes are reported at once.** Each step collects its errors and goes on where it can.
  A mistake in one endpoint does not take away the methods of the others, so that completion keeps
  working while a description is being written. Nothing is reported about what lies under a node
  that did not parse.
- **The author's Rust means what it meant.** Types and expressions are emitted in the module of
  the description, inside an anonymous constant, with their own spans. Everything that the macro
  writes itself uses full paths (`::core::option::Option`), so a client compiles next to a type
  named `Option` or `String`. A bare name is an input of the node that wrote the line; the input of
  an ancestor needs the name of its owner (`repo.owner`).
- **Some checks belong to `rustc`.** Whether a reader fits a type, or an inherited value holds a
  `Secret`, depends on types. The generated code then calls a function whose trait bound has a
  `#[diagnostic::on_unimplemented]` message.

### One client in several files

The client module exports a crate-local `extend!` macro. It forwards the original signature,
client statements and parts to the hidden `__extend!` proc macro along with the resource's
tokens. Inline endpoints stay in the original expansion. Each resource goes through the
same resolver and checks, then emits inherent methods and local markers implementing the
original client's `Endpoint`. A separate storage key in each module keeps slot indices local.
The client lends its input view and core to these methods. Only `api!` declares the client,
initializes middleware and defines the call and error types. No expansion reads source files
or depends on the order in which the compiler expands sibling modules.

## The engine

`concord-core/src/__private` runs a call. Nothing happens before the first poll.

1. **Start.** `Run` holds the two clocks. The call timeout begins here.
2. **Build.** Generated code fills a `Draft`: base, path, query, headers, body, from the root down.
   `Draft` encodes and checks each value. A value that would change the shape of the URL is an
   error, and so is anything that the URL library would silently rewrite.
3. **Attempt.** A copy of the request goes through the middleware, then the transport. The generated
   reader turns the response into a value, a refusal or a mismatch.
4. **Decide.** `Retry` says whether the outcome deserves another attempt. It asks three questions in
   order: can the request be sent again, may it be, and is it worth it. The previous response is
   dropped before the next attempt.

A page is one such call. The pager looks at the page and returns the next call, or none;
`page.rs` refuses a next request that is identical to the last one, or that goes to another origin.

What must stay true:

- **Concord never spawns a task and has no global state.** Dropping a future stops the work.
  A renewal or a limit that several callers share is driven by whichever of them is polled, or by a
  driver that the application polls.
- **A request that may have been applied is not repeated on a guess.** `concord_api::Http` turns off
  the retries and the redirects of `reqwest` for the same reason. When a caller allows redirects,
  Concord follows them itself (`concord-core/src/redirect.rs`), and gives another origin neither
  credentials nor a body.
- **Values do not leak into text.** `Debug`, `Display` and the logs name endpoints, inputs and
  statuses. They never show what was sent or received. `Error::details` is the exception, by name.
- **The library does not panic.** The lints in `Cargo.toml` deny `unwrap`, `expect`, `panic!` and
  indexing outside tests. An index or a cast that remains has a comment that says why it is in range.
- **Memory is bounded by the caller.** Every reader that collects has a limit, and an error keeps
  at most 64 KiB of a body.

## The tests

| Where | What |
|---|---|
| `concord-*/tests` | The crate on its own. Files named `prop_*` are property tests. |
| `concord-macros/tests/ui` | Descriptions that must compile, and the exact message of each that must not. |
| `concord-macros/tests/descriptions` | Large descriptions, and what the macro resolves them to. |
| `tests/integration` | Generated clients, end to end: what is sent, what comes back, and when. `wire/` uses real sockets. |
| `tests/apis` | Descriptions of real services, run against scripted responses. |
| `tests/type-macro` | A helper macro for one of the `ui` tests. |
| `fuzz` | `cargo fuzz` targets for everything that reads a server's response. |

Time is virtual in most tests (`start_paused`), so a test about an hour takes no time. Prefer
`concord_testkit::Script` to a real socket unless the bytes on the wire are the point.
