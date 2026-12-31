//! Every line that a paged call can print. The pages end after the failure.

mod common;

use common::engine::*;
use common::stream;
use concord_api::error::Class;
use concord_api::MIB;
use concord_testkit::Script;

/// The first error of the pages, as its printed line; then the pages must be over.
async fn first_line<T: Send, E: Send>(
    mut pages: concord_api::Pages<T, E>,
) -> Result<String, String> {
    loop {
        match pages.try_next().await {
            Ok(Some(_)) => continue,
            Ok(None) => return Err("the end, and no error".to_owned()),
            Err(error) => {
                let line = error.to_string();
                return match pages.try_next().await {
                    Ok(None) => Ok(line),
                    Ok(Some(_)) => Err(format!("{line:?}, then a page")),
                    Err(again) => Err(format!("{line:?}, then {again}")),
                };
            }
        }
    }
}

/// A cell: the pages that `make` gives print `expected` as their first error.
fn text<T, E, F>(row: &'static str, expected: &'static str, make: F) -> Cell
where
    T: Send + 'static,
    E: Send + 'static,
    F: std::future::Future<Output = concord_api::Pages<T, E>> + Send + 'static,
{
    check_text(row, expected, async move { first_line(make.await).await })
}

fn check_text(
    row: &'static str,
    expected: &'static str,
    reading: impl std::future::Future<Output = Result<String, String>> + Send + 'static,
) -> Cell {
    cell(row, "printed text", async move {
        let line = reading.await?;
        check(line == expected, || format!("{line:?}"))
    })
}

/// A page of `Feed` with a cursor, so that a second page is asked.
const FEED_MORE: &str = r#"{"data":[{"id":"a","name":"a"}],"next_cursor":"b"}"#;

/// The next try answers `200` with this JSON body.
fn give(script: &Script, body: &'static str) {
    script
        .answer(200)
        .header("content-type", "application/json")
        .body(body);
}

/// `Feed` over this script.
fn feed(script: &Script) -> clients::Feed {
    clients::Feed::new().with_transport(script.clone())
}

#[tokio::test(start_paused = true)]
async fn the_texts_that_pages_can_produce() {
    let mut cells = Vec::new();

    // A host hole.
    cells.push(text(
        "Invalid host hole",
        "build error: input tenant cannot be used in this host label, in shapes.roaming",
        async {
            let script = Script::new();
            shapes(&script).roaming("a.b").pages()
        },
    ));
    // An empty path value.
    cells.push(text(
        "An empty path value",
        "build error: input path_key is empty or produces a dot path segment, in shapes.guarded",
        async {
            let script = Script::new();
            shapes(&script).guarded("").pages()
        },
    ));
    // A header value.
    cells.push(text(
        "Invalid final header value",
        "build error: the value of header x-cursor is invalid, in shapes.headed",
        async {
            let script = Script::new();
            shapes(&script).headed().cursor("a\nb").pages()
        },
    ));
    // A one-shot body at the second page.
    cells.push(text(
        "A body that is a one-shot stream, sent a second time",
        "build error: the one-shot body stream cannot be used in this request, in shapes.streamed",
        async {
            let script = Script::new().lenient();
            script
                .answer(200)
                .read_upload()
                .header("content-type", "application/json")
                .body(r#"{"items":[],"next":"b"}"#);
            shapes(&script).streamed(stream("abc")).pages()
        },
    ));
    // A middleware that will not send.
    cells.push(text(
        "A middleware or a transport that will not send",
        "transport error: the request was blocked before it was sent, in feed.list",
        async {
            let script = Script::new();
            feed(&script)
                .with_middleware(Blocks::default())
                .list()
                .pages()
        },
    ));
    // A status with no arm, at the second page.
    cells.push(text(
        "A status with no arm, not a 2xx",
        "refused: status 404, in feed.list",
        async {
            let script = Script::new().lenient();
            give(&script, FEED_MORE);
            script.answer(404);
            feed(&script).list().pages()
        },
    ));
    // After tries.
    cells.push(text(
        "The same, after tries",
        "refused: status 429, in riot.matches.ids, after 3 attempts",
        async {
            let script = Script::new().lenient();
            for _ in 0..3 {
                script.answer(429);
            }
            riot(&script)
                .with_retry(concord_api::Retry::standard())
                .matches(clients::Europe)
                .ids(clients::Puuid::from("p"))
                .pages()
        },
    ));
    // Larger than the limit.
    cells.push(text(
        "A body larger than its limit",
        "mismatch: status 200, the body exceeds the reader's size limit, in feed.list",
        async {
            let script = Script::new().lenient();
            script
                .answer(200)
                .header("content-type", "application/json")
                .declare_length(10 * MIB as u64 + 1)
                .stall();
            feed(&script).list().pages()
        },
    ));
    // A body that does not decode, with its place.
    cells.push(text(
        "A body that does not decode",
        "mismatch: status 200, data[0].name could not be decoded, in feed.list",
        async {
            let script = Script::new().lenient();
            give(
                &script,
                r#"{"data":[{"id":"a","name":5}],"next_cursor":null}"#,
            );
            feed(&script).list().pages()
        },
    ));
    // And its label was not the reader's.
    cells.push(text(
        "A body that does not read, when its label was not the reader's either",
        "mismatch: status 200, the body could not be decoded (unexpected content type), in feed.list",
        async {
            let script = Script::new().lenient();
            script
                .answer(200)
                .header("content-type", "text/html")
                .body("<html></html>");
            feed(&script).list().pages()
        },
    ));
    // (30): at the root, with the reader's label.
    cells.push(text(
        "A Mismatch at the root with the reader's label",
        "mismatch: status 200, the body could not be decoded, in feed.list",
        async {
            let script = Script::new().lenient();
            give(&script, "<html></html>");
            feed(&script).list().pages()
        },
    ));
    // A body that breaks.
    cells.push(text(
        "A body that breaks or ends early",
        "transport error: the response body could not be read after status 200, in feed.list",
        async {
            let script = Script::new().lenient();
            script
                .answer(200)
                .header("content-type", "application/json")
                .body("{")
                .cut();
            feed(&script).list().pages()
        },
    ));
    // A pager that refuses a page.
    cells.push(text(
        "A pager that refuses a page",
        "mismatch: status 200, the next page cannot be requested, in shapes.guarded",
        async {
            let script = Script::new().lenient();
            give(&script, r#"{"items":[],"more":true}"#);
            shapes(&script).guarded("pk").pages()
        },
    ));
    // Or asks for the request that was just sent.
    cells.push(text(
        "A pager that asks for the request that was just sent",
        "mismatch: status 200, the next page cannot be requested, in feed.list",
        async {
            let script = Script::new().lenient();
            give(&script, FEED_MORE);
            give(&script, FEED_MORE);
            feed(&script).list().pages()
        },
    ));
    // A pager that fails with the API's problem.
    cells.push(text(
        "A pager that fails with the API's problem",
        "refused: status 200, in shapes.guarded",
        async {
            let script = Script::new().lenient();
            give(
                &script,
                r#"{"items":[],"refusal":{"code":"stop","message":"no"}}"#,
            );
            shapes(&script).guarded("pk").pages()
        },
    ));
    // Another origin.
    cells.push(text(
        "A page that leaves the origin of the first request",
        "build error: the URL leaves the origin of the call, in shapes.roaming",
        async {
            let script = Script::new().lenient();
            give(&script, r#"{"items":[],"next":"other"}"#);
            shapes(&script).roaming("first").pages()
        },
    ));
    // Silence before a head.
    cells.push(check_text(
        "Silence for longer than idle_timeout",
        "transport error: no response for 30 s (with_idle_timeout changes it), in feed.list",
        async {
            let script = Script::new();
            script.never();
            let pages = feed(&script).list().pages();
            within_deadline(secs(30), first_line(pages)).await
        },
    ));
    // The whole call.
    cells.push(check_text(
        "The whole call longer than timeout",
        "transport error: the call took longer than 60 s (with_timeout), in feed.list",
        async {
            let script = Script::new();
            script.never();
            let pages = feed(&script)
                .with_timeout(secs(60))
                .with_idle_timeout(secs(600))
                .list()
                .pages();
            within_deadline(secs(60), first_line(pages)).await
        },
    ));
    // (27 to 29): what a transport says.
    for (row, class, expected) in [
        (
            "Class Other",
            Class::Other,
            "transport error: the transport failed, in feed.list",
        ),
        (
            "A timeout that a transport reported",
            Class::Timeout,
            "transport error: the transport reported a timeout, in feed.list",
        ),
        (
            "A body that broke with no head known",
            Class::Body,
            "transport error: the body could not be read, in feed.list",
        ),
    ] {
        cells.push(text(row, expected, async move {
            clients::Feed::new()
                .with_transport(FailsWith(class))
                .list()
                .pages()
        }));
    }

    run_cells("the texts of pages", cells).await;
}

#[tokio::test(start_paused = true)]
async fn timeout_empty_body_and_base_messages_through_pages() {
    // "After a head, while a body is read: `transport error: the body was
    // silent for 30 s after status 200 (<hint>), in <endpoint>`." "The label sentence
    // [...] is printed only when the answer had a `Content-Type`." "A `with_base` that
    // is no base: `build error: the base is not a usable URL (with_base), in
    // <endpoint>`."
    let mut cells = Vec::new();
    // 1, with a `with_base` that is no base.
    cells.push(text(
        "Invalid base (with_base)",
        "build error: the base is not a usable URL (with_base), in feed.list",
        async {
            let script = Script::new();
            feed(&script).with_base("not a url").list().pages()
        },
    ));
    // a body of no bytes.
    cells.push(text(
        "A body of no bytes that the reader refuses",
        "mismatch: status 204, the body is empty, in feed.list",
        async {
            let script = Script::new().lenient();
            script.answer(204);
            feed(&script).list().pages()
        },
    ));
    // silence while a body is read.
    cells.push(text(
        "A body that was silent after its head",
        "transport error: no body data for 30 s after status 200 (with_idle_timeout changes it), in feed.list",
        async {
            let script = Script::new().lenient();
            script
                .answer(200)
                .header("content-type", "application/json")
                .body("{")
                .stall();
            feed(&script).list().pages()
        },
    ));

    run_cells("the error lines of paged calls", cells).await;
}

#[tokio::test]
async fn a_connection_that_was_refused_ends_the_pages() {
    let (_bound, port) = refusing_port();
    let http = concord_api::Http::with(|builder| builder.no_proxy()).unwrap();
    let pages = clients::Feed::new()
        .with_transport(http)
        .with_base(format!("http://127.0.0.1:{port}"))
        .list()
        .pages();

    assert_eq!(
        first_line(pages).await.unwrap(),
        "transport error: connection refused, in feed.list"
    );
}
