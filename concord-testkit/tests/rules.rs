//! What both fakes check for the test: routes and matchers, unused and unmatched requests,
//! and what their messages and `Debug` leave out.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use concord_core::error::Class;
use concord_core::reqwest::{self, Request};
use concord_core::transport::{Transport, TransportError, TryInfo};
use concord_testkit::{Script, Server};
use http::Method;
use std::panic::{catch_unwind, AssertUnwindSafe};

/// The panic message of `f`.
fn panic_of(f: impl FnOnce()) -> String {
    let payload = catch_unwind(AssertUnwindSafe(f)).unwrap_err();
    match payload.downcast::<String>() {
        Ok(text) => *text,
        Err(payload) => (*payload.downcast::<&str>().unwrap()).to_owned(),
    }
}

fn request(method: Method, url: &str) -> Request {
    Request::new(method, url.parse().unwrap())
}

async fn play(script: &Script, request: Request) -> Result<u16, Class> {
    let sent = script.send(request, TryInfo::new("tasks.any", 1)).await;
    sent.map(|answer| answer.status().as_u16())
        .map_err(|error| error.class())
}

fn http() -> reqwest::Client {
    reqwest::Client::builder().no_proxy().build().unwrap()
}

#[tokio::test(start_paused = true)]
async fn a_routed_attempt_waits_for_its_request_and_the_others_keep_their_order() {
    let script = Script::new().strict();
    script.answer(201);
    script.on("GET", "/health").always().answer(204);
    script
        .on("GET", "/tasks")
        .times(2)
        .fail(TransportError::timeout);
    script.on("GET", "/tasks?page=2").answer(206);
    script.on("PUT", "/tasks").never();
    let get = |path: &str| request(Method::GET, &format!("http://api.test{path}#top"));
    // The first attempt has no route: it is for whatever comes first.
    assert_eq!(play(&script, get("/health")).await, Ok(201));
    assert_eq!(play(&script, get("/health")).await, Ok(204));
    assert_eq!(
        play(&script, get("/tasks?page=2")).await,
        Err(Class::Timeout)
    );
    assert_eq!(play(&script, get("/tasks")).await, Err(Class::Timeout));
    assert_eq!(play(&script, get("/tasks?page=2")).await, Ok(206));
    assert_eq!(play(&script, get("/health")).await, Ok(204));
    assert_eq!(script.unused(), 1);
    let put = play(&script, request(Method::PUT, "http://api.test/tasks"));
    assert!(tokio::time::timeout(std::time::Duration::from_secs(9), put)
        .await
        .is_err());
    script.assert_exhausted();
}

#[tokio::test(start_paused = true)]
async fn a_script_matches_headers_queries_and_json_in_memory() {
    let script = Script::new().lenient();
    script
        .on("POST", "/tasks")
        .with_header("X-Team", "blue")
        .with_query("name", "a b&c")
        .with_json(serde_json::json!({"title": "x", "tags": [1]}))
        .answer(201);
    let make = |body: reqwest::Body| {
        let mut request = request(Method::POST, "http://api.test/tasks?name=a+b%26c");
        let team = http::HeaderValue::from_static("blue");
        request.headers_mut().insert("x-team", team);
        *request.body_mut() = Some(body);
        request
    };
    assert_eq!(
        play(&script, make(r#"{"title":"y"}"#.into())).await,
        Ok(599)
    );
    let json = r#"{ "tags": [1], "title": "x" }"#;
    let stream = futures_util::stream::iter([Ok::<_, std::io::Error>(json)]);
    // A stream is not read to choose an attempt.
    assert_eq!(
        play(&script, make(reqwest::Body::wrap_stream(stream))).await,
        Ok(599)
    );
    assert_eq!(play(&script, make(json.into())).await, Ok(201));
    let sent: serde_json::Value = script.requests()[2].json().unwrap();
    assert_eq!(sent["title"], "x");
    assert!(script.requests()[1].json::<serde_json::Value>().is_err());
}

#[tokio::test]
async fn a_server_matches_repeats_and_reads_json() {
    let server = Server::start().await.strict();
    server.on("GET", "/health").always().reply(204);
    server
        .on("POST", "/tasks")
        .with_header("x-team", "blue")
        .with_query("page", "2")
        .with_json(serde_json::json!({"title": "x"}))
        .times(2)
        .reply(201)
        .body("made");
    let client = http();
    let url = |path: &str| format!("{}{path}", server.url());
    for _ in 0..3 {
        let sent = client.get(url("/health")).send().await.unwrap();
        assert_eq!(sent.status(), 204);
    }
    for left in [1, 0] {
        let sent = client
            .post(url("/tasks?size=5&page=2"))
            .header("X-Team", "blue")
            .body(r#"{"title" : "x"}"#)
            .send()
            .await
            .unwrap();
        assert_eq!(sent.status(), 201);
        assert_eq!(sent.text().await.unwrap(), "made");
        assert_eq!(server.unused(), left);
    }
    #[derive(serde::Deserialize)]
    struct Task {
        title: String,
    }
    let requests = server.requests();
    assert_eq!(requests[3].json::<Task>().unwrap().title, "x");
    server.assert_exhausted();
}

#[test]
fn assert_exhausted_names_what_is_left_and_where_it_was_written() {
    let script = Script::new().lenient();
    script.answer(200);
    script.on("GET", "/tasks/8").answer(503);
    let text = panic_of(|| script.assert_exhausted());
    assert!(
        text.starts_with(
            "concord-testkit: 2 unused scripted attempts:\n  any request -> answer 200 ("
        ),
        "{text}"
    );
    assert!(text.contains("\n  GET /tasks/8 -> answer 503 ("), "{text}");
    assert_eq!(text.matches("rules.rs:").count(), 2, "{text}");
}

#[tokio::test]
async fn a_server_names_its_unused_rules() {
    let server = Server::start().await.lenient();
    server.assert_exhausted();
    server.on("DELETE", "/tasks/8").reply(204);
    server.on("GET", "/").close();
    let text = panic_of(|| server.assert_exhausted());
    assert!(
        text.starts_with("concord-testkit: 2 unused rules:\n  DELETE /tasks/8 -> reply 204 ("),
        "{text}"
    );
    assert!(text.contains("\n  GET / -> close ("), "{text}");
}

#[tokio::test]
async fn a_strict_fake_fails_the_test_that_ignores_an_error() {
    // The client deletes task 7, the test scripted task 8, and nobody looks at the result.
    let server = Server::start().await.strict();
    server.on("DELETE", "/tasks/8").reply(204);
    let _ = http()
        .delete(format!("{}/tasks/7?token=s3cr3t", server.url()))
        .send()
        .await;
    let text = panic_of(|| drop(server));
    assert!(
        text.starts_with(
            "concord-testkit: 1 request that no rule takes:\n  DELETE /tasks/7?token=(hidden)\n1 unused rule:\n  DELETE /tasks/8"
        ),
        "{text}"
    );

    let script = Script::new().strict();
    let _ = play(&script, request(Method::GET, "http://a.test/x")).await;
    // The clone that the client holds checks nothing.
    drop(script.clone());
    let text = panic_of(|| drop(script));
    assert_eq!(
        text,
        "concord-testkit: 1 request that no scripted attempt takes:\n  GET http://a.test/x (attempt 1 of tasks.any)"
    );
}

#[tokio::test]
async fn a_strict_fake_is_silent_when_all_was_used_and_while_a_test_fails() {
    drop(Server::start().await.strict());
    drop(Script::new().strict());
    let text = panic_of(|| {
        let script = Script::new().strict();
        script.answer(200);
        panic!("the failure of the test");
    });
    assert_eq!(text, "the failure of the test");
}

#[tokio::test]
async fn a_builder_that_panics_adds_nothing_and_prints_no_value() {
    let script = Script::new();
    let server = Server::start().await;
    let panics = [
        panic_of(|| drop(script.answer(200).header("x-a", "s3cr3t\n"))),
        panic_of(|| drop(script.answer(200).header("content-length", "s3cr3t"))),
        panic_of(|| drop(server.on("GET", "/").reply(200).header("x-a", "s3cr3t\n"))),
        panic_of(|| drop(script.answer(1))),
    ];
    for text in panics {
        assert!(text.starts_with("concord-testkit: "), "{text}");
        assert!(!text.contains("s3cr3t"), "{text}");
    }
    assert_eq!((script.unused(), server.unused()), (0, 0));
}

#[tokio::test]
async fn debug_leaves_out_credentials_and_the_full_one_prints_them() {
    const SECRET: &str = "s3cr3t";
    let script = Script::new();
    script.answer(200).read_upload();
    let mut sent = request(
        Method::POST,
        "http://user:s3cr3t@api.test/tasks?page=2&access_token=s3cr3t",
    );
    for (name, value) in [("authorization", "Bearer s3cr3t"), ("x-page", "two")] {
        let value = http::HeaderValue::from_static(value);
        sent.headers_mut().insert(name, value);
    }
    let mut marked = http::HeaderValue::from_static(SECRET);
    marked.set_sensitive(true);
    sent.headers_mut().insert("x-own", marked);
    *sent.body_mut() = Some("password=s3cr3t".into());
    play(&script, sent).await.unwrap();

    let server = Server::start().await;
    server.on("POST", "/tasks").reply(200);
    let answer = http()
        .post(format!("{}/tasks?page=2&api_key=s3cr3t", server.url()))
        .header("cookie", "id=s3cr3t")
        .header("x-page", "two")
        .body("password=s3cr3t")
        .send();
    assert_eq!(answer.await.unwrap().status(), 200);

    let (played, received) = (&script.requests()[0], &server.requests()[0]);
    for (text, full) in [
        (format!("{played:?}"), format!("{:?}", played.full_debug())),
        (
            format!("{received:?}"),
            format!("{:?}", received.full_debug()),
        ),
    ] {
        assert!(!text.contains(SECRET), "{text}");
        for shown in ["page=2", "x-page", "two", "(hidden)", "15 bytes"] {
            assert!(text.contains(shown), "no {shown:?} in {text}");
        }
        assert!(full.matches(SECRET).count() >= 3, "{full}");
    }
    assert_eq!(played.header("authorization"), Some("Bearer s3cr3t"));
}
