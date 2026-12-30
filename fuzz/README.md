# Fuzzing

One target for each piece of code that reads what a server sent. Each checks more than the absence
of a panic: a stream ends, an accepted value has the form that its grammar gives, and an error
shows none of the input.

```sh
cargo install cargo-fuzz
cargo +nightly fuzz run sse
```

| Target | Reads |
|---|---|
| `sse`, `json_lines` | A body cut into chunks, under a small bound for each record |
| `link`, `next_url` | The next page, from `Link` headers and from a URL in the body |
| `retry_after`, `date`, `rfc3339` | The times that servers state |
| `counts`, `remaining` | Rate limits in headers |
| `content_length`, `json_label` | The size and the type that a response announces |
| `transfer_at` | A URL that the API returned |

An input worth keeping goes, as a line of its own, in the file of its reader under
`concord-core/tests/corpus` or `concord-extras/tests/corpus`, where the ordinary tests read it.

This directory is a workspace of its own, which the main one never builds.
