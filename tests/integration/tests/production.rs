//! What a client in production relies on, through generated code: redirects, the timeout of an
//! attempt, the end of a call as middleware and logs see it, what an error keeps, the body
//! that `send_raw` hands over, and walks that end.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use concord_api::error::{Class, Kind};
use concord_api::http::Method;
use concord_api::middleware::CallEnd;
use concord_api::page::{Call as _, IntoItems};
use concord_api::reqwest::{Request, Response};
use concord_api::transport::{TransportError, TryInfo};
use concord_api::{by_link, Http, Jitter, Json, Middleware, Next, Retry, Secret, Transport};
use concord_testkit::{Script, Server};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::time::Instant;

#[derive(Debug, serde::Deserialize)]
pub struct Problem {
    message: String,
}

concord_api::api! {
    pub client Files(token: Secret) {
        base "https://api.test/v1";
        headers { "authorization" = "Bearer {token}"; "x-team" = "blue"; "accept" = "*/*"; }
        read concord_api::Text;
        problem Problem read Json;

        GET whole(owner: String) -> String { path "files/{owner}"; }
        HEAD exists(owner: String) { path "files/{owner}"; }
        POST store(text: String) -> String {
            path "files";
            body concord_api::Body::new(text.clone(), "text/plain");
        }
        GET numbers(page?: u32) -> Vec<u32> {
            path "numbers";
            query { page; }
            read Json;
            paginate by_link();
        }
        GET keyed(key: Secret) -> Vec<u32> {
            path "keyed";
            query { key; }
            read Json;
            paginate by_link();
        }
        GET kept() -> Vec<u32> {
            path "kept";
            read Json;
            // Two pages, and the call of the second is kept.
            paginate |call, page| {
                let link = page.headers().require("link")?.to_owned();
                KEPT.set(Some(call.clone()));
                let second = link.contains("page=2");
                let url = link.trim_start_matches('<').split('>').next().unwrap_or_default();
                Ok(second.then(|| call.at_url(url)))
            };
        }
        GET hidden(key: Secret, part: u32) -> Vec<u32> {
            path "hidden/{key}/{part}";
            read Json;
            paginate by_link();
        }
    }
}

thread_local! {
    /// The last call that the pager of `kept` received.
    static KEPT: std::cell::RefCell<Option<files::Call<files::Kept>>> = Default::default();
    /// What the pager of `Prefixed` sends through, and the number of its links.
    static OTHER: std::cell::RefCell<(Script, u32)> = Default::default();
}

concord_api::api! {
    pub client Prefixed(key: Secret) {
        base "https://api.test/v1/{key}";
        GET items() -> Vec<u32> {
            path "items";
            read Json;
            paginate |_, _| {
                let other = Prefixed::new("x").with_base("https://api.test/v1");
                let (script, next) = OTHER.with_borrow_mut(|(script, next)| {
                    *next += 1;
                    (script.clone(), format!("next{next}"))
                });
                Some(other.with_transport(script).items().at_url(&next))
            };
        }
    }
}

const TOKEN: &str = "s3cr3t";

fn secs(n: u64) -> Duration {
    Duration::from_secs(n)
}
fn files(script: &Script) -> Files {
    Files::new(TOKEN).with_transport(script.clone())
}
fn plain() -> Http {
    Http::with(|builder| builder.no_proxy()).unwrap()
}

// Redirects ---------------------------------------------------------------------------

#[tokio::test]
async fn a_redirect_is_a_response_until_the_caller_allows_it() {
    let (api, other) = (Server::start().await, Server::start().await);
    let away = format!("{}/zip?sig=1", other.url());
    for _ in 0..3 {
        let from = api.on("GET", "/v1/files/me").reply(302);
        drop(from.header("location", &away));
    }
    other.on("GET", "/zip").times(2).reply(200).body("PK");
    let base = format!("{}/v1", api.url());
    let client = |http: Http| Files::new(TOKEN).with_base(&base).with_transport(http);

    let error = client(plain()).whole("me").await.unwrap_err();
    assert!(error.is_status(302));
    assert!(other.requests().is_empty());

    // The setting of the call, then that of the transport.
    let call = client(plain()).whole("me").with_redirects(1);
    assert_eq!(call.await.unwrap(), "PK");
    let http = plain().follow_redirects(1);
    assert_eq!(client(http).whole("me").await.unwrap(), "PK");

    for sent in api.requests() {
        assert_eq!(sent.header("authorization"), Some("Bearer s3cr3t"));
    }
    for sent in other.requests() {
        assert_eq!(sent.target(), "/zip?sig=1");
        assert_eq!(sent.header("authorization"), None);
        assert_eq!(sent.header("x-team"), None);
        assert_eq!(sent.header("accept"), Some("*/*"));
    }
}

#[tokio::test(start_paused = true)]
async fn a_call_can_refuse_the_redirects_of_its_client() {
    let script = Script::new();
    script.answer(302).header("location", "/v1/b");
    let client = files(&script).with_redirects(5);
    let error = client.whole("me").with_redirects(0).await.unwrap_err();
    assert!(error.is_status(302));
    assert_eq!(script.request_count(), 1);

    // On the same origin the credentials stay; past the maximum, the 3xx is the response.
    script.answer(307).header("location", "/v1/b");
    script.answer(307).header("location", "/v1/c");
    let error = client.whole("me").with_redirects(1).await.unwrap_err();
    assert!(error.is_status(307));
    let sent = script.requests();
    assert_eq!(sent[2].path(), "/v1/b");
    assert_eq!(sent[2].header("authorization"), Some("Bearer s3cr3t"));
    // One attempt, whatever the number of requests.
    assert_eq!((sent.len(), error.tries()), (3, 1));
}

#[tokio::test(start_paused = true)]
async fn a_body_never_follows_a_redirect_to_another_origin() {
    let script = Script::new();
    script
        .answer(307)
        .header("location", "https://other.test/b");
    let call = files(&script).store("private").with_redirects(5);
    assert!(call.await.unwrap_err().is_status(307));
    // After a 303, a GET without the body: it may go there.
    script
        .answer(303)
        .header("location", "https://other.test/b");
    script.ok_text("done");
    let call = files(&script).store("private").with_redirects(5);
    assert_eq!(call.await.unwrap(), "done");
    let last = &script.requests()[2];
    assert_eq!(last.method(), Method::GET);
    assert_eq!((last.body(), last.header("content-type")), (None, None));
    assert_eq!(last.header("authorization"), None);
}

#[tokio::test(start_paused = true)]
async fn a_failure_after_a_redirect_does_not_claim_that_nothing_was_sent() {
    let script = Script::new();
    script.answer(302).header("location", "/v1/b");
    script.fail(TransportError::connect().not_sent());
    let call = files(&script).whole("me").with_redirects(5);
    let error = call.await.unwrap_err();
    assert_eq!(error.class(), Some(Class::Connect));
    assert!(!error.request_not_sent());
}

/// A transport that sends through a chain of its own.
struct Inner(Script);
impl Transport for Inner {
    async fn send(&self, request: Request, info: TryInfo) -> Result<Response, TransportError> {
        Next::to(&self.0).send(request, info).await
    }
}

/// A transport of the caller's own around another one.
struct Wrapped<T>(T);
impl<T: Transport> Transport for Wrapped<T> {
    async fn send(&self, request: Request, info: TryInfo) -> Result<Response, TransportError> {
        self.0.send(request, info).await
    }
}

/// `reqwest` adds the default headers of its client to every request it sends, also to those
/// that follow a redirect: such a client must not leave the origin.
#[tokio::test]
async fn the_default_headers_of_a_client_never_reach_another_origin() {
    use concord_api::reqwest;
    let (api, other) = (Server::start().await, Server::start().await);
    let away = format!("{}/zip", other.url());
    let base = format!("{}/v1", api.url());
    let from = || {
        drop(
            api.on("GET", "/v1/files/me")
                .reply(302)
                .header("location", &away),
        )
    };
    let with = |name: &'static str| {
        let mut headers = concord_api::http::HeaderMap::new();
        headers.insert(name, "private".parse().unwrap());
        move |builder: reqwest::ClientBuilder| builder.no_proxy().default_headers(headers.clone())
    };
    let files = || Files::new(TOKEN).with_base(&base);
    for name in ["authorization", "x-api-key", "cookie"] {
        let http = || Http::with(with(name)).unwrap();
        let own = reqwest::Client::builder().redirect(reqwest::redirect::Policy::none());
        let own = with(name)(own).build().unwrap();
        for client in [
            files().with_transport(http().follow_redirects(2)),
            files().with_transport(Arc::new(http().follow_redirects(2))),
            files().with_transport(Wrapped(http().follow_redirects(2))),
            files().with_transport(http()).with_redirects(2),
            files().with_transport(Wrapped(http())).with_redirects(2),
            files().with_transport(own).with_redirects(2),
        ] {
            from();
            let error = client.whole("me").await.unwrap_err();
            assert!(error.is_status(302), "{name}: {error}");
        }
    }
    assert!(other.requests().is_empty());

    // What chooses a representation may go there, as it may from the description.
    for engine in [false, true] {
        from();
        other.on("GET", "/zip").reply(200).body("PK");
        let http = Http::with(|builder| builder.no_proxy().user_agent("agent/1")).unwrap();
        let client = if engine {
            files().with_transport(http).with_redirects(1)
        } else {
            files().with_transport(Wrapped(http.follow_redirects(1)))
        };
        assert_eq!(client.whole("me").await.unwrap(), "PK");
    }
    for sent in other.requests() {
        assert_eq!(sent.header("user-agent"), Some("agent/1"));
        assert_eq!(sent.header("authorization"), None);
    }
}

/// The engine follows the redirects that `Http::follow_redirects` allows, so that each request
/// has an idle clock of its own, as with the setting of a client or a call.
#[tokio::test(start_paused = true)]
async fn each_request_that_follows_a_redirect_has_its_own_idle_clock() {
    struct Follows(Script);
    impl Transport for Follows {
        async fn send(&self, request: Request, info: TryInfo) -> Result<Response, TransportError> {
            self.0.send(request, info).await
        }
        fn __redirects(&self) -> u32 {
            2
        }
    }
    let script = Script::new();
    for to in ["/v1/b", "/v1/c"] {
        script.answer(302).header("location", to).after(secs(4));
    }
    script.answer(200).body("end").after(secs(4));
    let client = Files::new(TOKEN).with_transport(Arc::new(Follows(script)));
    let call = client.whole("me").with_idle_timeout(secs(5));
    assert_eq!(call.await.unwrap(), "end");
}

// Timeouts and waits ------------------------------------------------------------------

#[tokio::test(start_paused = true)]
async fn an_attempt_that_is_too_slow_leaves_time_for_another() {
    let script = Script::new();
    script.never();
    script.answer(200).body("a").stall();
    script.ok_text("third");
    let retry = Retry::standard().backoff(secs(1), secs(1), Jitter::None);
    let client = files(&script)
        .with_attempt_timeout(secs(2))
        .with_timeout(secs(60))
        .with_retry(retry);
    let start = Instant::now();
    assert_eq!(client.whole("me").await.unwrap(), "third");
    // Two attempts of 2 s, each followed by the wait of 1 s.
    assert_eq!(start.elapsed(), secs(6));

    script.never();
    let call = client.whole("me").with_retry(Retry::none());
    let error = call.await.unwrap_err();
    assert!(error.is_timeout(), "{error}");
    assert_eq!(error.tries(), 1);
}

#[tokio::test(start_paused = true)]
async fn the_wait_of_an_exact_rule_and_of_a_short_backoff_are_kept() {
    let script = Script::new();
    for status in [500, 503, 503] {
        script.answer(status);
    }
    script.ok_text("ok");
    let ms = Duration::from_millis;
    let retry = Retry::standard()
        .tries(4)
        .backoff(ms(20), ms(30), Jitter::None)
        .when_exactly(|tried| (tried.status()? == 500).then_some(Duration::ZERO));
    let start = Instant::now();
    files(&script).with_retry(retry).whole("me").await.unwrap();
    let at: Vec<_> = script.requests().iter().map(|r| r.at() - start).collect();
    // At once, then the schedule of attempts 3 and 4, at its cap.
    assert_eq!(at, [ms(0), ms(0), ms(30), ms(60)]);
}

#[tokio::test(start_paused = true)]
async fn the_body_of_a_raw_response_keeps_the_clocks_of_its_call() {
    let script = Script::new();
    let client = files(&script);
    script.answer(200).body("a").stall();
    let raw = client.whole("me").with_idle_timeout(secs(5));
    let raw = raw.send_raw().await.unwrap();
    let start = Instant::now();
    let error = raw.bytes().await.unwrap_err();
    assert!(error.is_body() || error.is_decode(), "{error:?}");
    assert_eq!(start.elapsed(), secs(5));

    script
        .answer(200)
        .body("a")
        .pause(secs(4))
        .body("b")
        .pause(secs(4));
    let raw = client.whole("me").with_timeout(secs(6)).send_raw();
    let raw = raw.await.unwrap();
    let start = Instant::now();
    assert!(raw.bytes().await.is_err());
    assert_eq!(start.elapsed(), secs(6));

    script.answer(500).body("kept as it is");
    let raw = client.whole("me").send_raw().await.unwrap();
    assert_eq!(raw.status(), 500);
    assert_eq!(raw.text().await.unwrap(), "kept as it is");
}

#[tokio::test(start_paused = true)]
async fn an_attempt_whose_time_is_over_sends_nothing_more() {
    /// Uses all the time of the attempt, then passes the request on.
    struct Slow;
    impl Middleware for Slow {
        async fn handle(
            &self,
            request: Request,
            info: TryInfo,
            next: Next<'_>,
        ) -> Result<Response, TransportError> {
            tokio::time::sleep(secs(2)).await;
            next.send(request, info).await
        }
    }
    let script = Script::new().lenient();
    script.ok_text("late");
    let client = files(&script).with_middleware(Slow);
    let call = client.whole("me").with_attempt_timeout(secs(2));
    let error = call.await.unwrap_err();
    assert!(error.is_timeout(), "{error}");
    assert!(error.to_string().contains("attempt"), "{error}");
    assert_eq!(script.request_count(), 0);
}

/// The first attempt times out after its head, the second before: the error names the status
/// that a server did give.
#[tokio::test(start_paused = true)]
async fn an_attempt_that_times_out_after_its_head_leaves_its_status_in_the_history() {
    let script = Script::new();
    script.answer(206).body("a").stall();
    script.never();
    let client = files(&script).with_retry(Retry::standard().tries(2));
    let call = client.whole("me").with_attempt_timeout(secs(2));
    let error = call.await.unwrap_err();
    assert!(error.is_timeout());
    assert_eq!((error.tries(), error.status()), (2, None));
    let previous = error.previous_status().map(|status| status.as_u16());
    assert_eq!(previous, Some(206));
}

/// The idle clock belongs to the attempt too, not to the `TryInfo` that a middleware passes.
#[tokio::test(start_paused = true)]
async fn a_try_info_without_clocks_still_has_the_idle_clock() {
    struct Renames;
    impl Middleware for Renames {
        async fn handle(
            &self,
            request: Request,
            _: TryInfo,
            next: Next<'_>,
        ) -> Result<Response, TransportError> {
            next.send(request, TryInfo::new("mine", 1)).await
        }
    }
    let script = Script::new();
    script.never();
    let client = files(&script).with_middleware(Renames);
    let start = Instant::now();
    let error = client
        .whole("me")
        .with_idle_timeout(secs(5))
        .await
        .unwrap_err();
    assert!(error.is_timeout(), "{error}");
    assert_eq!(start.elapsed(), secs(5));
}

/// A transport that sends through a chain of its own, with the `TryInfo` it received: that one
/// came from a call that is over, and the clocks are those of the call that sends.
#[tokio::test(start_paused = true)]
async fn a_try_info_of_an_earlier_call_brings_no_clock_of_its_own() {
    #[derive(Default)]
    struct Keeps(Mutex<Option<TryInfo>>);
    impl Middleware for Keeps {
        async fn handle(
            &self,
            request: Request,
            info: TryInfo,
            next: Next<'_>,
        ) -> Result<Response, TransportError> {
            let first = self.0.lock().unwrap().get_or_insert(info).clone();
            next.send(request, first).await
        }
    }
    let script = Script::new();
    script.ok_text("one");
    script.ok_text("two");
    let client = Files::new(TOKEN)
        .with_transport(Inner(script))
        .with_middleware(Keeps::default())
        .with_timeout(secs(1));
    assert_eq!(client.whole("me").await.unwrap(), "one");
    tokio::time::sleep(secs(2)).await;
    assert_eq!(client.whole("me").await.unwrap(), "two");
}

/// Middleware passes on what a transport was told for another call, which followed nothing.
#[tokio::test(start_paused = true)]
async fn the_redirect_setting_of_another_call_is_not_carried_over() {
    /// Keeps the first `TryInfo` that reaches it, and follows a redirect by itself, as an
    /// `Http` in a wrapper does, unless the engine said that it does.
    struct Follows(Script, Arc<Mutex<Option<TryInfo>>>);
    impl Transport for Follows {
        async fn send(&self, request: Request, info: TryInfo) -> Result<Response, TransportError> {
            self.1.lock().unwrap().get_or_insert(info.clone());
            Next::to(&Told(self.0.clone())).send(request, info).await
        }
    }
    /// The inner transport, with a setting of its own.
    struct Told(Script);
    impl Transport for Told {
        async fn send(&self, request: Request, info: TryInfo) -> Result<Response, TransportError> {
            self.0.send(request, info).await
        }
        fn __redirects(&self) -> u32 {
            1
        }
    }
    struct Replays(Arc<Mutex<Option<TryInfo>>>);
    impl Middleware for Replays {
        async fn handle(
            &self,
            request: Request,
            info: TryInfo,
            next: Next<'_>,
        ) -> Result<Response, TransportError> {
            let kept = self.0.lock().unwrap().clone();
            next.send(request, kept.unwrap_or(info)).await
        }
    }
    let (script, kept) = (Script::new(), Arc::default());
    let client = Files::new(TOKEN)
        .with_transport(Follows(script.clone(), Arc::clone(&kept)))
        .with_middleware(Replays(kept));
    script.answer(302).header("location", "/v1/b");
    let error = client.whole("me").with_redirects(0).await.unwrap_err();
    assert!(error.is_status(302));
    script.answer(302).header("location", "/v1/b");
    script.ok_text("followed");
    assert_eq!(client.whole("me").await.unwrap(), "followed");
}

#[tokio::test(start_paused = true)]
async fn a_chain_inside_a_transport_does_not_follow_redirects_twice() {
    let script = Script::new();
    script.answer(302).header("location", "/v1/b");
    script.answer(302).header("location", "/v1/c");
    let client = Files::new(TOKEN).with_transport(Inner(script.clone()));
    let error = client.whole("me").with_redirects(1).await.unwrap_err();
    assert!(error.is_status(302));
    assert_eq!(script.request_count(), 2);
}

/// Middleware that blocks past the end of the attempt, and passes on a `TryInfo` of its own.
#[tokio::test]
async fn a_try_info_without_clocks_does_not_outlive_the_attempt() {
    struct Blocks;
    impl Middleware for Blocks {
        async fn handle(
            &self,
            request: Request,
            info: TryInfo,
            next: Next<'_>,
        ) -> Result<Response, TransportError> {
            std::thread::sleep(Duration::from_millis(60));
            let info = TryInfo::new(info.endpoint(), info.number());
            next.send(request, info).await
        }
    }
    let script = Script::new().lenient();
    script.ok_text("late");
    let client = files(&script).with_middleware(Blocks);
    let call = client
        .whole("me")
        .with_attempt_timeout(Duration::from_millis(20));
    assert!(call.await.unwrap_err().is_timeout());
    assert_eq!(script.request_count(), 0);
}

#[test]
fn a_raw_body_outlives_the_runtime_of_its_call() {
    let runtime = || {
        let mut builder = tokio::runtime::Builder::new_current_thread();
        builder.enable_all().start_paused(true).build().unwrap()
    };
    // One without timers, while the runtime of the call lives: that one's timer is used.
    let script = Script::new();
    script.answer(200).body("a").stall();
    let (first, bare) = (
        runtime(),
        tokio::runtime::Builder::new_current_thread().build(),
    );
    let mut raw = first
        .block_on(files(&script).whole("me").send_raw())
        .unwrap();
    bare.unwrap().block_on(async {
        assert!(raw.chunk().await.unwrap().is_some());
        assert!(futures_util::FutureExt::now_or_never(raw.chunk()).is_none());
    });

    let pieces = futures_util::StreamExt::chain(
        futures_util::stream::iter([Ok::<_, std::io::Error>("a")]),
        futures_util::stream::pending(),
    );
    let body = Mutex::new(Some(concord_api::reqwest::Body::wrap_stream(pieces)));
    let stalls = concord_api::fake(move |_| {
        Ok(concord_api::reply(
            200,
            body.lock().unwrap().take().unwrap(),
        ))
    });
    let client = Files::new(TOKEN).with_transport(stalls);
    let first = runtime();
    let call = client.whole("me").with_idle_timeout(secs(5));
    let mut raw = first.block_on(call.send_raw()).unwrap();
    first.block_on(async {
        assert!(raw.chunk().await.unwrap().is_some());
        // A read that waits, so that a timer of this runtime exists.
        let waits = tokio::time::timeout(secs(1), raw.chunk()).await;
        assert!(waits.is_err());
    });
    // It lives, but nothing drives it: the runtime that reads keeps the time.
    let error = runtime().block_on(raw.chunk()).unwrap_err();
    assert!(error.is_timeout(), "{error:?}");

    // And gone altogether.
    let script = Script::new();
    script.answer(200).body("a").stall();
    let call = files(&script).whole("me").with_idle_timeout(secs(5));
    let mut raw = first.block_on(call.send_raw()).unwrap();
    first.block_on(async {
        assert!(raw.chunk().await.unwrap().is_some());
        assert!(futures_util::FutureExt::now_or_never(raw.chunk()).is_none());
    });
    drop(first);
    let error = runtime().block_on(raw.chunk()).unwrap_err();
    assert!(error.is_timeout(), "{error:?}");
}

/// `Handle::block_on` on a runtime that nothing drives: the runtime of the call wakes the read.
#[test]
fn a_raw_body_that_waits_is_woken_by_the_runtime_of_its_call() {
    let running = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .unwrap();
    let still = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let script = Script::new();
    script.answer(200).stall();
    let call = files(&script).whole("me");
    let call = call.with_idle_timeout(Duration::from_millis(50));
    let mut raw = running.block_on(call.send_raw()).unwrap();
    let error = still.handle().block_on(raw.chunk()).unwrap_err();
    assert!(error.is_timeout(), "{error:?}");
}

#[test]
fn a_raw_body_can_be_read_outside_of_the_runtime() {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let script = Script::new();
    script.ok_text("whole");
    script.answer(200).body("a").stall();
    let client = files(&script);
    let raw = runtime.block_on(client.whole("me").send_raw()).unwrap();
    assert_eq!(
        futures_util::FutureExt::now_or_never(raw.text())
            .unwrap()
            .unwrap(),
        "whole"
    );
    // This read has to wait: its timer was made with the response.
    let mut raw = runtime.block_on(client.whole("me").send_raw()).unwrap();
    let mut read = || futures_util::FutureExt::now_or_never(raw.chunk());
    assert!(read().unwrap().unwrap().is_some());
    assert!(read().is_none());
}

// What is observed ----------------------------------------------------------------------

/// `(endpoint, template, status, kind, attempts, elapsed)` of each call that ended.
type Ended = (
    String,
    Option<&'static str>,
    Option<u16>,
    Option<Kind>,
    u32,
    Duration,
);

#[derive(Clone, Default)]
struct Observer {
    ended: Arc<Mutex<Vec<Ended>>>,
    templates: Arc<Mutex<Vec<Option<&'static str>>>>,
}
impl Middleware for Observer {
    async fn handle(
        &self,
        request: Request,
        info: TryInfo,
        next: Next<'_>,
    ) -> Result<Response, TransportError> {
        self.templates.lock().unwrap().push(info.path_template());
        next.send(request, info).await
    }
    fn on_call_end(&self, end: &CallEnd<'_>) {
        self.ended.lock().unwrap().push((
            format!("{} {}", end.method(), end.endpoint()),
            end.path_template(),
            end.status().map(|status| status.as_u16()),
            end.kind(),
            end.attempts(),
            end.elapsed(),
        ));
    }
}

#[tokio::test(start_paused = true)]
async fn middleware_sees_how_each_call_ended() {
    let script = Script::new();
    let observer = Observer::default();
    let client = files(&script)
        .with_middleware(observer.clone())
        .with_retry(Retry::standard().backoff(secs(1), secs(1), Jitter::None));
    script.answer(503);
    script.ok_text("ok");
    client.whole("me").await.unwrap();
    // A 200 that is not JSON: `handle` saw a success, the caller got an error.
    script.answer(200).body("<html>");
    client.numbers().send().await.unwrap_err();
    script.answer(404);
    client.whole("me").await.unwrap_err();
    script.fail(TransportError::timeout());
    client.store("x").await.unwrap_err();
    // Dropped before its end: nothing to report.
    script.never();
    let dropped = tokio::time::timeout(secs(1), client.whole("me").send());
    assert!(dropped.await.is_err());

    const FILE: Option<&str> = Some("/files/{owner}");
    let none = Duration::ZERO;
    let get = "GET files.whole".to_owned();
    assert_eq!(
        *observer.ended.lock().unwrap(),
        [
            (get.clone(), FILE, Some(200), None, 2, secs(1)),
            (
                "GET files.numbers".to_owned(),
                Some("/numbers"),
                Some(200),
                Some(Kind::Mismatch),
                1,
                none
            ),
            (get, FILE, Some(404), Some(Kind::Refused), 1, none),
            (
                "POST files.store".to_owned(),
                Some("/files"),
                None,
                Some(Kind::Transport),
                1,
                none
            ),
        ]
    );
    // Every attempt, the one that was dropped included.
    assert_eq!(observer.templates.lock().unwrap().len(), 6);
    assert_eq!(observer.templates.lock().unwrap()[0], FILE);
}

thread_local! {
    /// The lines of this test: each runs on its own thread.
    static LINES: std::cell::RefCell<Vec<String>> = const { std::cell::RefCell::new(Vec::new()) };
}
/// Writes down each span, record and event as one line of text. It is the subscriber of the
/// whole program: with one for a single thread, a place in the code that another thread
/// reaches first can stay off.
struct Lines;
fn note(line: Line) -> u64 {
    LINES.with_borrow_mut(|lines| {
        lines.push(line.0);
        lines.len() as u64
    })
}
struct Line(String);
impl tracing::field::Visit for Line {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        self.0.push_str(&format!(" {}={value:?}", field.name()));
    }
}
impl tracing::Subscriber for Lines {
    fn enabled(&self, metadata: &tracing::Metadata<'_>) -> bool {
        metadata.target() == "concord"
    }
    fn new_span(&self, span: &tracing::span::Attributes<'_>) -> tracing::span::Id {
        let mut line = Line(format!("span {}", span.metadata().name()));
        span.record(&mut line);
        tracing::span::Id::from_u64(note(line))
    }
    fn record(&self, _: &tracing::span::Id, values: &tracing::span::Record<'_>) {
        let mut line = Line("record".to_owned());
        values.record(&mut line);
        note(line);
    }
    fn record_follows_from(&self, _: &tracing::span::Id, _: &tracing::span::Id) {}
    fn event(&self, event: &tracing::Event<'_>) {
        let mut line = Line(format!("event {}", event.metadata().name()));
        event.record(&mut line);
        note(line);
    }
    fn enter(&self, _: &tracing::span::Id) {}
    fn exit(&self, _: &tracing::span::Id) {}
}

#[tokio::test(start_paused = true)]
async fn the_log_names_calls_and_attempts_and_never_a_value() {
    tracing::subscriber::set_global_default(Lines).unwrap();
    let script = Script::new();
    script.answer(503).body("PRIVATE body");
    script.answer(404).body(r#"{"message":"PRIVATE"}"#);
    let client = files(&script).with_retry(Retry::standard());
    client.whole("PRIVATE-owner").await.unwrap_err();
    let lines = LINES.take().join("\n");
    for expected in [
        "span call endpoint=\"files.whole\" method=\"GET\" url.template=\"/files/{owner}\"",
        "span attempt endpoint=\"files.whole\" attempt=1",
        "span attempt endpoint=\"files.whole\" attempt=2",
        "event call_end message=call ended endpoint=\"files.whole\" method=\"GET\" url.template=\"/files/{owner}\" status=404 attempts=2",
        "event retry",
    ] {
        assert!(lines.contains(expected), "no {expected:?} in\n{lines}");
    }
    assert!(
        !lines.contains("PRIVATE") && !lines.contains(TOKEN),
        "{lines}"
    );
}

// What an error keeps ---------------------------------------------------------------------

#[tokio::test(start_paused = true)]
async fn a_timeout_after_a_503_still_names_the_503() {
    let script = Script::new();
    script.answer(503);
    script.never();
    let client = files(&script).with_retry(Retry::standard());
    let error = client.whole("me").with_timeout(secs(9)).await.unwrap_err();
    assert!(error.is_timeout());
    assert_eq!(error.status(), None);
    assert_eq!(error.previous_status().unwrap(), 503);
    assert!(error.to_string().contains("503"), "{error}");
}

#[tokio::test(start_paused = true)]
async fn a_problem_that_cannot_be_read_says_why_and_details_hide_credentials() {
    let script = Script::new();
    script
        .answer(502)
        .header("set-cookie", "id=PRIVATE")
        .header("location", "https://files.test/zip?sig=PRIVATE")
        .header("x-request-id", "r1")
        .body("<html>");
    let error = files(&script).whole("me").await.unwrap_err();
    assert!(error.problem().is_none());
    assert!(error.problem_error().is_some());
    let details = error.details().to_string();
    let place = "location: https://files.test/zip?(hidden)";
    assert!(details.contains(place), "{details}");
    assert!(details.contains("problem: not read"), "{details}");
    assert!(details.contains("set-cookie: (hidden)"), "{details}");
    assert!(details.contains("x-request-id: r1"), "{details}");
    assert!(!details.contains("PRIVATE"), "{details}");

    script.answer(404).body(r#"{"message":"none"}"#);
    let error = files(&script).whole("me").await.unwrap_err();
    assert_eq!(error.problem().unwrap().message, "none");
    assert!(error.problem_error().is_none());
}

#[tokio::test]
async fn an_announced_length_without_a_body_is_not_a_body_cut_short() {
    let server = Server::start().await;
    server.on("HEAD", "/v1/files/me").reply(200).body("12345");
    let client = Files::new(TOKEN)
        .with_base(format!("{}/v1", server.url()))
        .with_transport(plain());
    let answer = client.exists("me").send_full().await.unwrap();
    // Not enforced, and still there to read.
    assert_eq!(answer.headers().get("content-length"), Some("5"));

    let script = Script::new();
    script.answer(304).header("content-length", "5");
    let answer = files(&script).whole("me").send_if_none_match("\"v1\"");
    assert_eq!(answer.await.unwrap().value(), &None);
}

// Walks -------------------------------------------------------------------------------------

fn page(script: &Script, body: &'static str, next: Option<&str>) {
    let mut answer = script.ok_json(body);
    if let Some(next) = next {
        answer = answer.header("link", &format!("<{next}>; rel=\"next\""));
    }
    drop(answer);
}

#[tokio::test(start_paused = true)]
async fn a_walk_that_goes_round_is_an_error() {
    let script = Script::new();
    page(&script, "[1]", Some("/v1/numbers?page=2"));
    page(&script, "[2]", Some("/v1/numbers?page=3"));
    page(&script, "[3]", Some("/v1/numbers?page=2"));
    let mut items = files(&script).numbers().pages().items();
    let mut got = Vec::new();
    let error = loop {
        match items.try_next().await {
            Ok(Some(item)) => got.push(item),
            Ok(None) => panic!("the walk ended"),
            Err(error) => break error,
        }
    };
    assert_eq!(got, [1, 2, 3]);
    assert_eq!(error.kind(), Kind::Mismatch);
    assert_eq!(script.request_count(), 3);
}

#[tokio::test(start_paused = true)]
async fn a_walk_has_a_number_of_pages_and_a_time() {
    let script = Script::new();
    for next in ["/v1/numbers?page=2", "/v1/numbers?page=3"] {
        page(&script, "[1]", Some(next));
    }
    let mut pages = files(&script).numbers().pages().with_max_pages(2);
    assert!(pages.try_next().await.unwrap().is_some());
    assert!(pages.try_next().await.unwrap().is_some());
    let error = pages.try_next().await.unwrap_err();
    assert_eq!(error.kind(), Kind::Mismatch);
    assert_eq!(script.request_count(), 2);

    // A walk that ends at the maximum is a whole one.
    page(&script, "[1]", None);
    let mut pages = files(&script).numbers().pages().with_max_pages(1);
    assert!(pages.try_next().await.unwrap().is_some());
    assert!(pages.try_next().await.unwrap().is_none());

    // Zero pages is no walk: the first page is requested all the same.
    page(&script, "[1]", Some("/v1/numbers?page=2"));
    let mut pages = files(&script).numbers().pages().with_max_pages(0);
    assert!(pages.try_next().await.unwrap().is_some());
    assert!(pages.try_next().await.is_err());

    // An answer that arrives when the time is over is too late.
    script.answer(200).after(secs(10)).body("[1]");
    let pages = files(&script).numbers().pages();
    let mut pages = pages.with_total_timeout(secs(10));
    assert!(pages.try_next().await.unwrap_err().is_timeout());

    page(&script, "[1]", Some("/v1/numbers?page=2"));
    script.never();
    let pages = files(&script).numbers().pages();
    let mut pages = pages.with_total_timeout(secs(10));
    let start = Instant::now();
    assert!(pages.try_next().await.unwrap().is_some());
    tokio::time::sleep(secs(4)).await;
    let error = pages.try_next().await.unwrap_err();
    assert_eq!(error.class(), Some(Class::Timeout));
    assert_eq!(start.elapsed(), secs(10));
}

#[tokio::test(start_paused = true)]
async fn links_that_an_api_writes_behind_a_gateway_come_back_to_it() {
    let script = Script::new();
    let client = files(&script).with_base("https://gate.test/api");
    let link = "https://api.test/v1/numbers?page=2";
    page(&script, "[1]", Some(link));
    let mut pages = client.numbers().pages();
    pages.try_next().await.unwrap();
    // Without the option, another origin is refused before anything is sent.
    assert_eq!(pages.try_next().await.unwrap_err().kind(), Kind::Build);
    assert_eq!(script.request_count(), 1);

    page(&script, "[1]", Some(link));
    page(&script, "[2]", Some("https://evil.test/v1/numbers?page=3"));
    let pages = client.numbers().pages();
    let mut pages = pages.with_links_from("https://api.test/v1");
    pages.try_next().await.unwrap();
    assert_eq!(
        pages.next_url().unwrap().as_str(),
        "https://gate.test/api/numbers?page=2"
    );
    pages.try_next().await.unwrap();
    assert_eq!(pages.last_page().unwrap().number(), 2);
    assert_eq!(pages.try_next().await.unwrap_err().kind(), Kind::Build);
    let sent = script.requests();
    assert_eq!(sent.len(), 3);
    assert_eq!(
        sent[2].url().as_str(),
        "https://gate.test/api/numbers?page=2"
    );
    assert_eq!(sent[2].header("authorization"), Some("Bearer s3cr3t"));
}

/// The API writes links under `https://api.test`, and the call's own base is under it too.
#[tokio::test(start_paused = true)]
async fn a_link_that_is_under_the_own_base_already_is_left_alone() {
    let script = Script::new();
    page(&script, "[1]", Some("https://api.test/v1/numbers?page=2"));
    page(&script, "[2]", Some("https://api.test/numbers?page=3"));
    page(&script, "[3]", None);
    let pages = files(&script).numbers().pages();
    let mut pages = pages.with_links_from("https://api.test");
    while pages.try_next().await.unwrap().is_some() {}
    let sent = script.requests();
    assert_eq!(sent[1].url().as_str(), "https://api.test/v1/numbers?page=2");
    assert_eq!(sent[2].url().as_str(), "https://api.test/v1/numbers?page=3");

    // A saved position is under the own base, also when it looks like a link of the API.
    page(&script, "[1]", None);
    let saved = "https://api.test/v1/numbers";
    let call = files(&script).with_base("https://api.test").numbers();
    let mut pages = call
        .at_url(saved)
        .pages()
        .with_links_from("https://api.test/v1");
    pages.try_next().await.unwrap();
    assert_eq!(script.requests()[3].url().as_str(), saved);

    // Also in a call that a pager received, which keeps what its own link was relative to.
    page(&script, "[1]", Some("https://api.test/v1/kept?page=2"));
    page(&script, "[2]", Some("https://api.test/v1/kept?page=3"));
    let client = files(&script).with_base("https://api.test");
    let mut pages = client.kept().pages();
    while pages.try_next().await.unwrap().is_some() {}
    let kept = KEPT.take().unwrap();
    let saved = "https://api.test/v1/kept?page=3";
    page(&script, "[3]", None);
    let pages = kept.at_url(saved).pages();
    let mut pages = pages.with_links_from("https://api.test/v1");
    pages.try_next().await.unwrap();
    assert_eq!(script.requests()[6].url().as_str(), saved);
}

#[tokio::test(start_paused = true)]
async fn a_position_whose_path_may_hold_a_secret_is_not_shown() {
    let script = Script::new();
    // Relative: the segment before the last one is still the key.
    page(&script, "[1]", Some("2"));
    page(&script, "[2]", None);
    let mut pages = files(&script).hidden("PRIVATE", 1).pages();
    assert!(pages.next_url().is_none());
    pages.try_next().await.unwrap();
    assert!(pages.next_url().is_none());
    pages.try_next().await.unwrap();
    assert_eq!(script.requests()[1].path(), "/v1/hidden/PRIVATE/2");

    // A redirect copied the key from the query into its path.
    script.answer(302).header("location", "/v1/s/PRIVATE/list");
    page(&script, "[1]", Some("?page=2"));
    // Or, the second time, into another parameter.
    script.answer(302).header("location", "?cursor=PRIVATE");
    page(&script, "[1]", Some("#next"));
    for _ in 0..2 {
        let call = files(&script).keyed("PRIVATE").with_redirects(1);
        let mut pages = call.pages();
        pages.try_next().await.unwrap();
        assert!(pages.next_url().is_none());
    }

    // The link is relative to the page that arrived, whatever call the pager makes of it.
    let client = Prefixed::new("PRIVATE").with_transport(script.clone());
    OTHER.set((script.clone(), 0));
    let mut pages = client.items().pages();
    for _ in 0..3 {
        page(&script, "[1]", None);
        pages.try_next().await.unwrap();
        assert!(pages.next_url().is_none());
    }
    assert_eq!(script.requests()[8].path(), "/v1/PRIVATE/next2");
}

#[tokio::test(start_paused = true)]
async fn a_saved_position_holds_no_secret_and_continues_the_walk() {
    let script = Script::new();
    page(&script, "[1]", Some("/v1/keyed?key=s3cr3t&page=2"));
    let client = files(&script);
    let mut pages = client.keyed(TOKEN).pages();
    pages.try_next().await.unwrap();
    let saved = pages.next_url().unwrap();
    assert_eq!(saved.as_str(), "https://api.test/v1/keyed?page=2");
    page(&script, "[2]", None);
    let mut rest = client.keyed(TOKEN).at_url(saved.as_str()).pages();
    assert_eq!(rest.try_next().await.unwrap(), Some(vec![2]));
    let last = script.requests().pop().unwrap();
    assert!(last.query().unwrap().contains("key=s3cr3t"));
    assert!(last.query().unwrap().contains("page=2"));
}

/// A page with no items, of a list that goes on.
#[derive(Debug, serde::Deserialize)]
pub struct Empty {
    next: u32,
}
impl IntoItems for Empty {
    type Item = u32;
    fn into_items(self) -> Vec<u32> {
        Vec::new()
    }
    fn count(&self) -> usize {
        0
    }
}
concord_api::api! {
    client Endless {
        base "https://api.test";
        read Json;
        GET list(after?: u32) -> Empty {
            query { after; }
            paginate move |call, page| Some(call.after(page.value().next));
        }
    }
}

/// Every page is ready at once, empty, and followed by another: other tasks still run.
#[tokio::test]
async fn a_list_of_empty_pages_lets_other_tasks_run() {
    let count = Arc::new(Mutex::new(0_u32));
    let pages = count.clone();
    let client = Endless::new().with_transport(concord_api::fake(move |_| {
        let mut pages = pages.lock().unwrap();
        *pages += 1;
        Ok(concord_api::reply(200, format!("{{\"next\":{pages}}}")))
    }));
    let mut items = client.list().pages().items();
    let turn = tokio::time::timeout(Duration::from_millis(20), items.try_next());
    assert!(turn.await.is_err(), "the walk never ends by itself");
    assert!(*count.lock().unwrap() > 1);
}
