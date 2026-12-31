# concord-testkit

Test tools for clients made with [Concord](https://github.com/gqsnt/concord_api).

```toml
[dev-dependencies]
concord-testkit = "1"
tokio = { version = "1", features = ["macros", "rt", "test-util"] }
```

- `Script` is a transport that plays the answers you queue, on Tokio's virtual clock. With
  `start_paused = true`, a test about a 30-second timeout takes no time.
- `Server` is a real HTTP/1.1 server on `127.0.0.1`, for when the bytes on the wire are the point.

```rust
use concord_testkit::Script;
use std::time::Duration;
use tokio::time::Instant;

concord::api! {
    client Github {
        base "https://api.github.com";
        GET zen() -> String { path "zen"; read concord::Text; }
    }
}

#[tokio::test(start_paused = true)]
async fn a_busy_server_is_tried_again() {
    let script = Script::new();
    script.answer(503).header("retry-after", "20");
    script.ok_text("Design for failure.");

    let github = Github::new()
        .with_retry(concord::Retry::standard())
        .with_transport(script.clone());

    let start = Instant::now();
    assert_eq!(github.zen().await.unwrap(), "Design for failure.");
    assert!(start.elapsed() >= Duration::from_secs(20));
    assert_eq!(script.request_count(), 2);
}
```

A request that nothing takes gets a `599`, and a report on stderr that names the closest rules. Code
that ignores errors would still pass, so ask for more:

```rust
use concord_testkit::Server;

#[tokio::test]
async fn a_finished_task_is_deleted() {
    // Strict: the test fails for a request that no rule takes, and for a rule left unused.
    let server = Server::start().await.strict();
    server.on("GET", "/health").always().reply(204);
    server.on("GET", "/tasks").times(2).reply(503);
    server.on("POST", "/tasks").with_json(serde_json::json!({ "title": "x" })).reply(201);
    server.on("DELETE", "/tasks/8").with_header("x-team", "blue").reply(204);
    // …
}
```

`Script::on(method, path)` takes the same conditions, for calls whose order is not fixed.

Both record every request, with its real header values and body; `request.json::<T>()` reads a JSON
body. `Debug` leaves out bodies and the values that usually carry credentials, and
`request.full_debug()` prints them all. Use made-up credentials in tests.

For a client that needs only one canned answer, `concord::fake` is enough.
