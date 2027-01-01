//! Every line that the engine can print, each produced through the public API and compared whole.
//!
//! Malformed responses and failed uploads are in a second table, over local sockets and the real clock.

mod common;

use clients::{Filter, Item, Trace};
use common::engine::*;
use common::stream;
use concord_api::error::Class;
use concord_api::transport::{Transport, TransportError, TryInfo};
use concord_api::{reqwest, MIB};
use concord_testkit::Script;
use std::time::Duration;

const COLUMN: &str = "printed text";

/// The first error of the pages, as its printed line.
async fn first_line<T: Send, E: Send>(
    mut pages: concord_api::Pages<T, E>,
) -> Result<String, String> {
    loop {
        match pages.try_next().await {
            Ok(Some(_)) => continue,
            Ok(None) => return Err("the end, and no error".to_owned()),
            Err(error) => return Ok(error.to_string()),
        }
    }
}

/// A row: `check` gives the line that the call printed, compared with `expected`.
fn row<F>(row: &'static str, expected: &'static str, check_line: F) -> Cell
where
    F: std::future::Future<Output = Result<String, String>> + Send + 'static,
{
    cell(row, COLUMN, async move {
        let line = check_line.await?;
        check(line == expected, || format!("{line:?}"))
    })
}

/// The printed line of the error of a call, or a text that says it gave a value.
fn printed<T, E>(result: Result<T, concord_api::Error<E>>) -> Result<String, String> {
    match result {
        Ok(_) => Err("a value, not an error".to_owned()),
        Err(error) => Ok(error.to_string()),
    }
}

/// The next try answers this status with a JSON label and this body.
fn give(script: &Script, status: u16, body: &'static str) {
    script
        .answer(status)
        .header("content-type", "application/json")
        .body(body);
}

/// A transport of the caller's: every try fails as a connection, with this `io` kind behind.
#[derive(Debug)]
struct Fails(Option<std::io::ErrorKind>);

impl Transport for Fails {
    async fn send(
        &self,
        _request: reqwest::Request,
        _info: TryInfo,
    ) -> Result<reqwest::Response, TransportError> {
        Err(match self.0 {
            Some(kind) => TransportError::connect().with_source(std::io::Error::from(kind)),
            None => TransportError::connect(),
        })
    }
}

/// A resolver of names that knows none.
struct NoName;

impl reqwest::dns::Resolve for NoName {
    fn resolve(&self, _name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(async { Err("no such name".into()) })
    }
}

/// A resolver of names that never answers: the connection is never made.
struct NeverResolves;

impl reqwest::dns::Resolve for NeverResolves {
    fn resolve(&self, _name: reqwest::dns::Name) -> reqwest::dns::Resolving {
        Box::pin(std::future::pending())
    }
}

fn titled(title: &str) -> Item {
    Item {
        id: 1,
        title: title.to_owned(),
    }
}

/// These cases compare the error lines of a request that could not be built.
fn the_texts_of_a_request() -> Vec<Cell> {
    vec![
        row(
            "Invalid base, with a with_base that is no base",
            "build error: the base is not a usable URL (with_base), in shapes.again",
            async { printed(clients::Shapes::new().with_base("not a url").again(1).request()) },
        ),
        row(
            "Invalid host hole",
            "build error: input tenant cannot be used in this host label, in shapes.hosted",
            async { printed(clients::Shapes::new().hosted("a.b").request()) },
        ),
        row(
            "An empty path value, or a finished segment that is . or ..",
            "build error: input path_key is empty or produces a dot path segment, in shapes.guarded",
            async {
                let lines: Vec<_> = ["", ".", ".."]
                    .into_iter()
                    .map(|key| printed(clients::Shapes::new().guarded(key).request()))
                    .collect();
                if lines.windows(2).any(|pair| pair[0] != pair[1]) {
                    return Err(format!("{lines:?}"));
                }
                printed(clients::Shapes::new().guarded("..").request())
            },
        ),
        row(
            "4 and A shape that cannot be written at that place (a query)",
            "build error: input filter cannot be serialized into a query, in shapes.search",
            async {
                let filter = Filter {
                    owner: "ann".into(),
                    open: true,
                };
                printed(clients::Shapes::new().search(1.5).filter(filter).request())
            },
        ),
        row(
            "Nonfinite number",
            "build error: input ratio is not a finite number, in shapes.search",
            async { printed(clients::Shapes::new().search(f64::NAN).request()) },
        ),
        row(
            "Invalid final header value",
            "build error: the value of header x-cursor is invalid, in shapes.headed",
            async { printed(clients::Shapes::new().headed().cursor("a\nb").send().await) },
        ),
        row(
            "6 and The label of a body that is not a legal header value",
            "build error: the value of header content-type is invalid, in shapes.upload",
            async {
                let body = concord_api::Body::new("abc", "text/plain\r\nx-injected: 1");
                printed(clients::Shapes::new().upload(body).request())
            },
        ),
        row(
            "A URL longer than 65,534 bytes",
            "build error: the URL is too long to be sent, in files.readme",
            async {
                let files = clients::Files::new("key");
                printed(files.readme("a".repeat(65_535)).request())
            },
        ),
        row(
            "A body that could not be written",
            "build error: the body could not be constructed, in shapes.measured",
            async { printed(clients::Shapes::new().measured(titled(""), 20).request()) },
        ),
        row(
            "An entry whose expression fails",
            "build error: input n could not be evaluated, in shapes.parsed",
            async { printed(clients::Shapes::new().parsed("twelve").request()) },
        ),
        row(
            "request() on a call whose body is a one-shot stream",
            "build error: request() cannot take a one-shot body stream (use into_request), in shapes.upload",
            async { printed(clients::Shapes::new().upload(stream("abc")).request()) },
        ),
        row(
            "A body that is a one-shot stream, sent a second time",
            "build error: the one-shot body stream cannot be used in this request, in shapes.streamed",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .read_upload()
                    .header("content-type", "application/json")
                    .body(r#"{"items":[],"next":"b"}"#);
                first_line(shapes(&script).streamed(stream("abc")).pages()).await
            },
        ),
        row(
            "A page that leaves the origin of the first request",
            "build error: the URL leaves the origin of the call, in shapes.roaming",
            async {
                let script = Script::new();
                give(&script, 200, r#"{"items":[],"next":"other"}"#);
                first_line(shapes(&script).roaming("first").pages()).await
            },
        ),
        row(
            "A content-length written by the description that is not the length",
            "build error: the content-length does not match the body length, in shapes.measured",
            async { printed(clients::Shapes::new().measured(titled("t"), 3).request()) },
        ),
    ]
}

/// These cases compare transport error lines.
fn the_texts_of_a_transport() -> Vec<Cell> {
    vec![
        row(
            "A middleware or a transport that will not send",
            "transport error: the request was blocked before it was sent, in shapes.again",
            async {
                let script = Script::new();
                printed(
                    shapes(&script)
                        .with_middleware(Blocks::default())
                        .again(1)
                        .await,
                )
            },
        ),
        row(
            "A body that breaks or ends early",
            "transport error: the response body could not be read after status 200, in shapes.again",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .header("content-type", "application/json")
                    .body("{")
                    .cut();
                printed(shapes(&script).again(1).await)
            },
        ),
        row(
            "A connection that failed: connection refused",
            "transport error: connection refused, in shapes.again",
            async {
                let shapes = clients::Shapes::new()
                    .with_transport(Fails(Some(std::io::ErrorKind::ConnectionRefused)));
                printed(shapes.again(1).await)
            },
        ),
        row(
            "22 and A connection that failed: connection failed",
            "transport error: connection failed, in shapes.again",
            async {
                let shapes = clients::Shapes::new()
                    .with_transport(Fails(Some(std::io::ErrorKind::ConnectionReset)));
                printed(shapes.again(1).await)
            },
        ),
        row(
            "A connection that failed: no connection",
            "transport error: no connection, in shapes.again",
            async { printed(clients::Shapes::new().with_transport(Fails(None)).again(1).await) },
        ),
        row(
            "A connection that failed: the host name could not be resolved",
            "transport error: the host name could not be resolved, in shapes.again",
            async {
                let http = concord_api::Http::with(|builder| builder.no_proxy().dns_resolver(NoName))
                    .map_err(|error| error.to_string())?;
                printed(clients::Shapes::new().with_transport(http).again(1).await)
            },
        ),
        row(
            "The connect timeout of Concord's own HTTP client, changed by Http::with: its length is not known",
            "transport error: no connection (the connect timeout of the HTTP client), in shapes.again",
            async {
                let http =
                    concord_api::Http::with(|builder| builder.no_proxy().dns_resolver(NeverResolves))
                        .map_err(|error| error.to_string())?;
                let shapes = clients::Shapes::new()
                    .with_transport(http)
                    .with_idle_timeout(secs(600));
                printed(shapes.again(1).await)
            },
        ),
        row(
            "The connect timeout of a caller's HTTP client, whose length is not known",
            "transport error: no connection (the connect timeout of the HTTP client), in shapes.again",
            async {
                let client = reqwest::Client::builder()
                    .no_proxy()
                    .dns_resolver(NeverResolves)
                    .connect_timeout(secs(5))
                    .build()
                    .map_err(|error| error.to_string())?;
                let shapes = clients::Shapes::new()
                    .with_transport(client)
                    .with_idle_timeout(secs(600));
                printed(shapes.again(1).await)
            },
        ),
        row(
            "Silence for longer than idle_timeout",
            "transport error: no response for 30 s (with_idle_timeout changes it), in shapes.again",
            async {
                let script = Script::new();
                script.never();
                printed(within_deadline(secs(30), shapes(&script).again(1)).await)
            },
        ),
        row(
            "23 and A clock length with a decimal part",
            "transport error: no response for 1.5 s (with_idle_timeout changes it), in shapes.again",
            async {
                let script = Script::new();
                script.never();
                let shapes = shapes(&script).with_idle_timeout(Duration::from_millis(1500));
                printed(within_deadline(Duration::from_millis(1500), shapes.again(1)).await)
            },
        ),
        row(
            "Silence before a head, on a clock that the description set",
            "transport error: no response for 5 s (with_idle_timeout on the call changes it), in shapes.order",
            async {
                let script = Script::new();
                script.never();
                printed(within_deadline(secs(5), shapes(&script).order(Trace::new(false, secs(5)))).await)
            },
        ),
        row(
            "A body that was silent after its head",
            "transport error: no body data for 30 s after status 200 (with_idle_timeout changes it), in shapes.again",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .header("content-type", "application/json")
                    .body("{")
                    .stall();
                printed(shapes(&script).again(1).await)
            },
        ),
        row(
            "A body that was silent after its head, on a clock that the description set",
            "transport error: no body data for 5 s after status 200 (with_idle_timeout on the call changes it), in shapes.order",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .header("content-type", "application/json")
                    .body("{")
                    .stall();
                printed(shapes(&script).order(Trace::new(false, secs(5))).await)
            },
        ),
        row(
            "The whole call longer than timeout",
            "transport error: the call took longer than 60 s (with_timeout), in shapes.again",
            async {
                let script = Script::new();
                script.never();
                let shapes = shapes(&script)
                    .with_timeout(secs(60))
                    .with_idle_timeout(secs(600));
                printed(within_deadline(secs(60), shapes.again(1)).await)
            },
        ),
        row(
            "Class Other",
            "transport error: the transport failed, in shapes.again",
            async {
                let shapes = clients::Shapes::new().with_transport(FailsWith(Class::Other));
                printed(shapes.again(1).await)
            },
        ),
        row(
            "A timeout that a transport reported",
            "transport error: the transport reported a timeout, in shapes.again",
            async {
                let shapes = clients::Shapes::new().with_transport(FailsWith(Class::Timeout));
                printed(shapes.again(1).await)
            },
        ),
        row(
            "A body that broke with no head known",
            "transport error: the body could not be read, in shapes.again",
            async {
                let shapes = clients::Shapes::new().with_transport(FailsWith(Class::Body));
                printed(shapes.again(1).await)
            },
        ),
    ]
}

/// These cases compare error lines of a response.
fn the_texts_of_an_answer() -> Vec<Cell> {
    const TALLY: &str = r#"{"counts":{"key":[{"kind":"a","n":1},{"kind":"b","n":"x"}]}}"#;
    vec![
        row(
            "A status with no arm, not a 2xx",
            "refused: status 404, in shapes.again",
            async {
                let script = Script::new();
                script.answer(404);
                printed(shapes(&script).again(1).await)
            },
        ),
        row(
            "The same, after tries",
            "refused: status 503, in shapes.again, after 3 attempts",
            async {
                let script = Script::new();
                for _ in 0..3 {
                    script.answer(503);
                }
                let shapes = shapes(&script).with_retry(concord_api::Retry::standard());
                printed(shapes.again(1).await)
            },
        ),
        row(
            "A reader that holds the server to its label",
            "mismatch: status 200, the content type is not the one the reader expects, in shapes.strict",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .header("content-type", "text/plain")
                    .body(ITEM);
                printed(shapes(&script).strict().await)
            },
        ),
        row(
            "A body larger than its limit",
            "mismatch: status 200, the body exceeds the reader's size limit, in shapes.again",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .header("content-type", "application/json")
                    .declare_length(10 * MIB as u64 + 1)
                    .stall();
                printed(shapes(&script).again(1).await)
            },
        ),
        row(
            "A body that does not decode, with its place",
            "mismatch: status 200, counts[key][1].n could not be decoded, in shapes.counts",
            async {
                let script = Script::new();
                give(&script, 200, TALLY);
                printed(shapes(&script).counts().await)
            },
        ),
        row(
            "15 and A place, when the label was not the reader's either",
            "mismatch: status 200, counts[key][1].n could not be decoded (unexpected content type), in shapes.counts",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .header("content-type", "text/plain")
                    .body(TALLY);
                printed(shapes(&script).counts().await)
            },
        ),
        row(
            "A body that does not read, when its label was not the reader's either",
            "mismatch: status 200, the body could not be decoded (unexpected content type), in shapes.counts",
            async {
                let script = Script::new();
                script
                    .answer(200)
                    .header("content-type", "text/html")
                    .body("<html></html>");
                printed(shapes(&script).counts().await)
            },
        ),
        row(
            "A Mismatch at the root with the reader's label",
            "mismatch: status 200, the body could not be decoded, in shapes.counts",
            async {
                let script = Script::new();
                give(&script, 200, "not json");
                printed(shapes(&script).counts().await)
            },
        ),
        row(
            "A body of no bytes that a reader refuses",
            "mismatch: status 204, the body is empty, in shapes.again",
            async {
                let script = Script::new();
                script.answer(204);
                printed(shapes(&script).again(1).await)
            },
        ),
        row(
            "A body of no bytes, whose label was not the reader's",
            "mismatch: status 200, the body is empty (unexpected content type), in shapes.again",
            async {
                let script = Script::new();
                script.answer(200).header("content-type", "text/plain");
                printed(shapes(&script).again(1).await)
            },
        ),
        row(
            "A 2xx that no arm takes, under the arrow of a HEAD",
            "mismatch: status 200, no arm matches this status, in shapes.present",
            async {
                let script = Script::new();
                script.answer(200);
                printed(shapes(&script).present(1).await)
            },
        ),
        row(
            "mismatch(…) or require(…) in an arm",
            "mismatch: status 201, the status arm rejected the response, in shapes.create",
            async {
                let script = Script::new();
                script.answer(201);
                printed(shapes(&script).create(item()).await)
            },
        ),
        row(
            "A pager that refuses a page",
            "mismatch: status 200, the next page cannot be requested, in shapes.guarded",
            async {
                let script = Script::new();
                give(&script, 200, r#"{"items":[],"more":true}"#);
                first_line(shapes(&script).guarded("pk").pages()).await
            },
        ),
        row(
            "A pager that fails with the API's problem",
            "refused: status 200, in shapes.guarded",
            async {
                let script = Script::new();
                give(
                    &script,
                    200,
                    r#"{"items":[],"refusal":{"code":"stop","message":"no"}}"#,
                );
                first_line(shapes(&script).guarded("pk").pages()).await
            },
        ),
    ]
}

/// What a request that failed on the wire prints: a real connection to a server on
/// `127.0.0.1`, through Concord's own client, so these rows run on the real clock.
fn the_texts_on_the_wire() -> Vec<Cell> {
    fn shapes_on(base: &str) -> clients::Shapes {
        clients::Shapes::new()
            .with_transport(concord_api::Http::with(|builder| builder.no_proxy()).expect("an Http"))
            .with_base(base)
    }
    vec![
        row(
            "A head of the answer that cannot be read",
            "transport error: the response status line or headers could not be parsed, in shapes.again",
            async {
                let (base, _) = raw_server(Some(b"not HTTP at all\r\n\r\n".to_vec()));
                printed(shapes_on(&base).again(1).await)
            },
        ),
        row(
            "The caller's body of the request that fails while it is sent",
            "transport error: the body of the request failed, in shapes.upload",
            async {
                let (base, _) = raw_server(None);
                let body = concord_api::Body::stream(BreaksAfterOnePiece(0));
                printed(shapes_on(&base).upload(body).await)
            },
        ),
    ]
}

#[tokio::test(start_paused = true)]
async fn every_text_that_the_engine_prints() {
    let mut cells = Vec::new();
    cells.extend(the_texts_of_a_request());
    cells.extend(the_texts_of_a_transport());
    cells.extend(the_texts_of_an_answer());
    run_cells("the texts at run time", cells).await;
}

#[tokio::test(start_paused = true)]
async fn a_next_url_that_is_no_url() {
    // "A next URL that is no URL: `build error: the URL passed to at_url could not be parsed, in
    // <endpoint>`."
    let script = Script::new();
    give(&script, 200, r#"{"items":[],"next":"http://["}"#);
    let line = first_line(shapes(&script).addressed().pages()).await;
    assert_eq!(
        line.as_deref(),
        Ok("build error: the URL passed to at_url could not be parsed, in shapes.addressed")
    );
}

#[tokio::test]
async fn the_texts_of_a_request_that_failed_on_the_wire() {
    run_cells("the texts on the wire", the_texts_on_the_wire()).await;
}
