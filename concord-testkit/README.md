# concord-testkit

Test tools for clients made with [Concord](https://github.com/gqsnt/concord_api).

```toml
[dev-dependencies]
concord-testkit = "5"
tokio = { version = "1", features = ["macros", "rt", "test-util"] }
```

> [!NOTE]
> Version 5.0.0 is not on crates.io yet. Until it is, depend on the repository:
> `concord-testkit = { git = "https://github.com/gqsnt/concord_api" }`.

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

Both record every request, with its real header values and body. Use made-up credentials in tests.

For a client that needs only one canned answer, `concord::fake` is enough.
