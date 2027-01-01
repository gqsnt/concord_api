//! `Error::request_not_sent` and `RenewalError::from_call` on real
//! connections, through each shipped middleware, on a later page, and in a refresh-token
//! exchange written as a Concord call.
#![cfg(all(
    feature = "rotating",
    feature = "sign",
    feature = "limit",
    feature = "json"
))]
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use concord_api::auth::{
    AccessToken, CredentialStore, Exchange, RenewalError, Renewed, Rotating, RotationError, Stored,
    TokenPair,
};
use concord_api::limit::Limit;
use concord_api::sign::{CanonicalPath, Credentials, SigV4};
use concord_api::transport::{TransportError, TryInfo};
use concord_api::{reqwest, Base, Http, Middleware, Secret, Transport};
use concord_testkit::{Script, Server};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

#[derive(serde::Deserialize)]
struct Reply {
    access: String,
    refresh: String,
}

concord_api::api! {
    client Tokens {
        base "http://identity.test";
        POST exchange(refresh: Secret) -> Reply {
            path "token";
            body concord_api::form { "grant_type" = "refresh_token"; "refresh_token" = refresh; }
            read concord_api::Json;
        }
    }
}

concord_api::api! {
    client Data {
        base "http://data.test";
        read concord_api::Text;
        GET get() -> String { path "data"; }
    }
}

concord_api::api! {
    client Listing {
        base "http://listing.test";
        GET list(page?: u32) -> Vec<u32> {
            path "list";
            query { page; }
            read concord_api::Json;
            paginate concord_api::by_page(page, 1);
        }
    }
}

fn http() -> Http {
    Http::with(|builder| builder.no_proxy()).unwrap()
}

/// Refuses one request before handing it to the HTTP client.
struct FailBeforeSend {
    http: Http,
    calls: AtomicUsize,
    fail_at: usize,
}

impl FailBeforeSend {
    fn after(calls: usize) -> Self {
        Self {
            http: http(),
            calls: AtomicUsize::new(0),
            fail_at: calls,
        }
    }
}

impl Transport for FailBeforeSend {
    async fn send(
        &self,
        request: reqwest::Request,
        info: TryInfo,
    ) -> Result<reqwest::Response, TransportError> {
        if self.calls.fetch_add(1, Ordering::Relaxed) == self.fail_at {
            return Err(TransportError::connect().not_sent());
        }
        self.http.send(request, info).await
    }
}

#[derive(Clone)]
struct Memory(Arc<Mutex<Stored>>);

impl CredentialStore for Memory {
    async fn load(&self) -> Result<Stored, RenewalError> {
        Ok(self.0.lock().unwrap().clone())
    }
    async fn save(&self, record: Stored) -> Result<(), RenewalError> {
        *self.0.lock().unwrap() = record;
        Ok(())
    }
}

impl Memory {
    fn pair(&self) -> (String, String) {
        match &*self.0.lock().unwrap() {
            Stored::Ready(pair) => (
                pair.access().expose().to_string(),
                pair.refresh().expose().to_string(),
            ),
            Stored::Refreshing => panic!("the marker, not a pair"),
        }
    }
}

async fn exchange_through(middleware: Option<impl Middleware>, base: &str) -> concord_api::Error {
    let script = Script::new();
    script.fail(TransportError::connect().not_sent());
    let mut tokens = Tokens::new().with_base(base).with_transport(script);
    if let Some(middleware) = middleware {
        tokens = tokens.with_middleware(middleware);
    }
    match tokens.exchange(Secret::new("r0")).await {
        Ok(_) => panic!("the transport must fail before sending"),
        Err(error) => error,
    }
}

fn assert_not_sent(error: concord_api::Error) {
    assert_eq!(
        error.class(),
        Some(concord_api::error::Class::Connect),
        "{error}"
    );
    assert_eq!(error.tries(), 1);
    assert!(error.request_not_sent(), "{error}");
    let error = error.map_problem(|()| ());
    assert!(error.request_not_sent());
    assert!(matches!(
        RenewalError::from_call(error),
        RenewalError::NotSent(_)
    ));
}

#[tokio::test]
async fn each_shipped_middleware_passes_not_sent_on() {
    let url = "http://identity.test";
    let base: Base = url.parse().unwrap();

    assert_not_sent(exchange_through(None::<Limit>, url).await);
    assert_not_sent(exchange_through(Some(Limit::new()), url).await);

    let renewed = Renewed::new(&base, || async {
        AccessToken::expires_in("a0", Duration::from_secs(3600))
    });
    assert_not_sent(exchange_through(Some(renewed), url).await);

    let signer = SigV4::new(
        &base,
        Credentials::new("ACCESS", "secret-key"),
        "us-east-1",
        "sts",
        CanonicalPath::Preserve,
    );
    assert_not_sent(exchange_through(Some(signer), url).await);

    let store = Memory(Arc::new(Mutex::new(Stored::Ready(TokenPair::expires_in(
        "a0",
        "r0",
        Duration::from_secs(3600),
    )))));
    let (rotating, driver) = Rotating::new(&base, store, |_: Exchange| async {
        Err::<TokenPair, _>(RenewalError::failed(std::io::Error::other("not called")))
    });
    let driver = tokio::spawn(driver);
    assert_not_sent(exchange_through(Some(rotating), url).await);
    drop(driver);
}

#[tokio::test]
async fn from_call_is_failed_when_the_server_may_have_read_the_request() {
    // The server reads the request and closes the connection without an answer.
    let server = Server::start().await;
    server.on("POST", "/token").close();
    let tokens = Tokens::new().with_base(server.url()).with_transport(http());
    let error = tokens.exchange(Secret::new("r0")).await.err().unwrap();
    let requests = server.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests[0].body(),
        b"grant_type=refresh_token&refresh_token=r0"
    );
    assert_eq!(error.class(), Some(concord_api::error::Class::Connect));
    assert!(!error.request_not_sent());
    assert!(matches!(
        RenewalError::from_call(error),
        RenewalError::Failed(_)
    ));
}

#[tokio::test]
async fn from_call_is_failed_for_a_later_page() {
    let server = Server::start().await;
    server
        .on("GET", "/list")
        .reply(200)
        .header("content-type", "application/json")
        .body("[1]");
    // The first page reaches the server. The transport can prove the second was never sent.
    let listing = Listing::new()
        .with_base(server.url())
        .with_transport(FailBeforeSend::after(1));
    let mut pages = listing.list().pages();
    assert_eq!(pages.try_next().await.unwrap(), Some(vec![1]));
    let error = pages.try_next().await.unwrap_err();
    assert_eq!(server.requests().len(), 1);
    assert_eq!(error.class(), Some(concord_api::error::Class::Connect));
    assert_eq!(error.tries(), 1);
    assert!(!error.request_not_sent(), "the first page was sent");
    assert!(matches!(
        RenewalError::from_call(error),
        RenewalError::Failed(_)
    ));

    // The same failure on the first page states it.
    let listing = Listing::new().with_transport(FailBeforeSend::after(0));
    let error = listing.list().pages().try_next().await.unwrap_err();
    assert!(error.request_not_sent());
}

#[tokio::test]
async fn an_exchange_stopped_before_send_keeps_the_refresh_token() {
    // The transport stops the first exchange before handing it to Http. The second reaches the server.
    let identity = Server::start().await;
    identity
        .on("POST", "/token")
        .reply(200)
        .header("content-type", "application/json")
        .body(r#"{ "access": "a1", "refresh": "r1" }"#);
    let api = Server::start().await;
    api.on("GET", "/data").reply(200).body("ok");

    let tokens = Tokens::new()
        .with_base(identity.url())
        .with_transport(FailBeforeSend::after(0));
    let store = Memory(Arc::new(Mutex::new(Stored::Ready(TokenPair::new(
        "a0", "r0", None,
    )))));
    let base: Base = api.url().parse().unwrap();
    let (rotating, driver) = Rotating::new(&base, store.clone(), move |exchange: Exchange| {
        let tokens = tokens.clone();
        async move {
            let reply = tokens
                .exchange(exchange.refresh())
                .await
                .map_err(RenewalError::from_call)?;
            Ok(TokenPair::expires_in(
                reply.access,
                reply.refresh,
                Duration::from_secs(3600),
            ))
        }
    });
    let driver = tokio::spawn(driver);
    let data = Data::new()
        .with_base(api.url())
        .with_transport(http())
        .with_middleware(rotating);

    // The exchange is not sent: the call fails, and the store holds the same pair.
    let error = data.get().await.unwrap_err();
    match RotationError::find(&error) {
        Some(RotationError::Renewal(RenewalError::NotSent(cause))) => {
            let call = cause.downcast_ref::<concord_api::Error>().unwrap();
            assert!(call.request_not_sent());
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(store.pair(), ("a0".into(), "r0".into()));
    assert!(identity.requests().is_empty());
    assert!(api.requests().is_empty());

    // The next call exchanges the same refresh token, once, and uses the new access token.
    assert_eq!(data.get().await.unwrap(), "ok");
    let exchanges = identity.requests();
    assert_eq!(exchanges.len(), 1);
    assert_eq!(
        exchanges[0].body(),
        b"grant_type=refresh_token&refresh_token=r0"
    );
    let calls = api.requests();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].header("authorization"), Some("Bearer a1"));
    assert_eq!(store.pair(), ("a1".into(), "r1".into()));
    drop(data);
    driver.await.unwrap().unwrap();
}

#[tokio::test]
async fn an_http_dns_failure_keeps_the_pair_and_the_next_call_tries_again() {
    #[derive(Default)]
    struct NoHost(AtomicUsize);
    impl reqwest::dns::Resolve for NoHost {
        fn resolve(&self, _: reqwest::dns::Name) -> reqwest::dns::Resolving {
            self.0.fetch_add(1, Ordering::Relaxed);
            Box::pin(async { Err(std::io::Error::from(std::io::ErrorKind::NotFound).into()) })
        }
    }
    let resolver = Arc::new(NoHost::default());
    let http = Http::with(|builder| builder.no_proxy().dns_resolver(resolver.clone())).unwrap();
    let tokens = Tokens::new().with_transport(http);
    let store = Memory(Arc::new(Mutex::new(Stored::Ready(TokenPair::new(
        "a0", "r0", None,
    )))));
    let script = Script::new();
    let (rotating, driver) = Rotating::new(
        &"http://data.test".parse().unwrap(),
        store.clone(),
        move |exchange: Exchange| {
            let tokens = tokens.clone();
            async move {
                let reply = tokens
                    .exchange(exchange.refresh())
                    .await
                    .map_err(RenewalError::from_call)?;
                Ok(TokenPair::new(reply.access, reply.refresh, None))
            }
        },
    );
    let driver = tokio::spawn(driver);
    let data = Data::new()
        .with_transport(script.clone())
        .with_middleware(rotating);
    let error = data.get().await.unwrap_err();
    match RotationError::find(&error) {
        // No connection existed, so the identity server cannot have seen the refresh token.
        Some(RotationError::Renewal(RenewalError::NotSent(cause))) => {
            let call = cause.downcast_ref::<concord_api::Error>().unwrap();
            assert_eq!(call.class(), Some(concord_api::error::Class::Connect));
            assert!(call.request_not_sent());
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(store.pair(), ("a0".into(), "r0".into()));
    let error = data.get().await.unwrap_err();
    assert!(matches!(
        RotationError::find(&error),
        Some(RotationError::Renewal(RenewalError::NotSent(_)))
    ));
    assert_eq!(store.pair(), ("a0".into(), "r0".into()));
    assert_eq!(resolver.0.load(Ordering::Relaxed), 2);
    assert!(script.requests().is_empty());
    drop(data);
    // The driver ends with the failure of the last exchange, and holds no pair to save.
    assert!(matches!(
        driver.await.unwrap(),
        Err(RotationError::Renewal(RenewalError::NotSent(_)))
    ));
}

#[tokio::test]
async fn an_exchange_that_the_server_read_leaves_the_marker() {
    // The token endpoint reads the exchange and closes the connection without an answer:
    // the refresh token may be consumed.
    let identity = Server::start().await;
    identity.on("POST", "/token").close();
    let api = Server::start().await;

    let tokens = Tokens::new()
        .with_base(identity.url())
        .with_transport(http());
    let store = Memory(Arc::new(Mutex::new(Stored::Ready(TokenPair::new(
        "a0", "r0", None,
    )))));
    let base: Base = api.url().parse().unwrap();
    let (rotating, driver) = Rotating::new(&base, store.clone(), move |exchange: Exchange| {
        let tokens = tokens.clone();
        async move {
            let reply = tokens
                .exchange(exchange.refresh())
                .await
                .map_err(RenewalError::from_call)?;
            Ok(TokenPair::expires_in(
                reply.access,
                reply.refresh,
                Duration::from_secs(3600),
            ))
        }
    });
    let driver = tokio::spawn(driver);
    let data = Data::new()
        .with_base(api.url())
        .with_transport(http())
        .with_middleware(rotating);

    let error = data.get().await.unwrap_err();
    assert!(
        matches!(
            RotationError::find(&error),
            Some(RotationError::Renewal(RenewalError::Failed(_)))
        ),
        "{error}"
    );
    assert!(matches!(*store.0.lock().unwrap(), Stored::Refreshing));
    let error = data.get().await.unwrap_err();
    assert!(matches!(
        RotationError::find(&error),
        Some(RotationError::NeedsReauthorization)
    ));
    assert!(matches!(*store.0.lock().unwrap(), Stored::Refreshing));
    // One exchange reached the server in all, and no call reached the API.
    let exchanges = identity.requests();
    assert_eq!(exchanges.len(), 1);
    assert_eq!(
        exchanges[0].body(),
        b"grant_type=refresh_token&refresh_token=r0"
    );
    assert!(api.requests().is_empty());
    drop(data);
    assert!(driver.await.unwrap().is_err());
}

#[tokio::test(start_paused = true)]
async fn from_call_is_failed_after_more_than_one_attempt() {
    // Two attempts, neither of which was sent: the call states it, and `from_call` still asks
    // for one attempt.
    let script = concord_testkit::Script::new();
    script.fail(concord_api::transport::TransportError::connect().not_sent());
    script.fail(concord_api::transport::TransportError::connect().not_sent());
    let data = Data::new()
        .with_transport(script.clone())
        .with_retry(concord_api::Retry::standard().tries(2));
    let error = data.get().await.unwrap_err();
    assert_eq!(script.requests().len(), 2);
    assert_eq!(error.tries(), 2);
    assert!(error.request_not_sent());
    assert!(matches!(
        RenewalError::from_call(error),
        RenewalError::Failed(_)
    ));
}

/// The identity server is down when the pair must be exchanged, and comes back: nothing listens
/// on its port, then something does. The account keeps its refresh token through the outage.
#[tokio::test]
async fn an_account_recovers_from_an_identity_server_that_refused_connections() {
    // Bound, then closed: a connection to this port is refused.
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = port.local_addr().unwrap();
    drop(port);
    let api = Server::start().await;
    api.on("GET", "/data").reply(200).body("ok");

    let tokens = Tokens::new()
        .with_base(format!("http://{address}"))
        .with_transport(http());
    let store = Memory(Arc::new(Mutex::new(Stored::Ready(TokenPair::new(
        "a0", "r0", None,
    )))));
    let base: Base = api.url().parse().unwrap();
    let (rotating, driver) = Rotating::new(&base, store.clone(), move |exchange: Exchange| {
        let tokens = tokens.clone();
        async move {
            let reply = tokens
                .exchange(exchange.refresh())
                .await
                .map_err(RenewalError::from_call)?;
            Ok(TokenPair::expires_in(
                reply.access,
                reply.refresh,
                Duration::from_secs(3600),
            ))
        }
    });
    let driver = tokio::spawn(driver);
    let data = Data::new()
        .with_base(api.url())
        .with_transport(http())
        .with_middleware(rotating);

    for _ in 0..3 {
        let error = data.get().await.unwrap_err();
        assert!(
            matches!(
                RotationError::find(&error),
                Some(RotationError::Renewal(RenewalError::NotSent(_)))
            ),
            "{error}"
        );
        assert_eq!(store.pair(), ("a0".into(), "r0".into()));
    }
    assert!(api.requests().is_empty());

    // The identity server is back at the same address, and answers one exchange by hand.
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    let identity = tokio::spawn(async move {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut read = Vec::new();
        while !read.ends_with(b"refresh_token=r0") {
            assert_ne!(stream.read_buf(&mut read).await.unwrap(), 0);
        }
        let body = r#"{ "access": "a1", "refresh": "r1" }"#;
        let answer = format!(
            "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\n\r\n{body}",
            body.len()
        );
        stream.write_all(answer.as_bytes()).await.unwrap();
    });
    assert_eq!(data.get().await.unwrap(), "ok");
    identity.await.unwrap();
    assert_eq!(store.pair(), ("a1".into(), "r1".into()));
    let calls = api.requests();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].header("authorization"), Some("Bearer a1"));
    drop(data);
    driver.await.unwrap().unwrap();
}
