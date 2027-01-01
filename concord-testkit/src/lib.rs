//! Tools for testing Concord clients with scripted responses, virtual time, or a local HTTP server.
//!
//! - [`Server`]: a real local HTTP/1.1 server that a test scripts, for what must be
//!   checked on the wire. It records every request exactly as it arrived.
//! - [`Script`]: a [`Transport`](concord_core::Transport) with virtual time, for what
//!   depends on time. No socket: it works under `#[tokio::test(start_paused = true)]`.
//!
//! Both choose what to answer by the method and the path ([`Server::on`], [`Script::on`]), and by
//! a header, a query parameter or a JSON body when asked. A request that nothing takes gets a
//! `599` and a report on stderr. Dropping the server or original script fails the test for
//! unmatched requests and unused rules, unless the thread is already panicking.
//! Opt out with [`Script::lenient`] or [`Server::lenient`].
//!
//! A test needs these lines in `Cargo.toml`. `start_paused` needs Tokio's `test-util` feature,
//! and it works on the current-thread runtime only (the default flavor of `#[tokio::test]`).
//! A [`Script`] also works on a multi-thread runtime, with real time there: see its documentation.
//!
//! ```toml
//! [dev-dependencies]
//! concord-testkit = "1.1"
//! tokio = { version = "1", features = ["macros", "rt", "test-util"] }
//! ```
//!
//! # A server
//!
//! ```
//! # use concord_core as concord_api;
//! use concord_testkit::Server;
//!
//! # #[tokio::main(flavor = "current_thread")]
//! # async fn main() {
//! let server = Server::start().await;
//! server.on("GET", "/tasks").reply(503);
//! server
//!     .on("GET", "/tasks")
//!     .reply(200)
//!     .header("content-type", "application/json")
//!     .body("[]");
//!
//! let client = concord_api::reqwest::Client::builder().no_proxy().build().unwrap();
//! let url = format!("{}/tasks?page=2", server.url());
//! assert_eq!(client.get(&url).send().await.unwrap().status(), 503);
//! let answer = client.get(&url).send().await.unwrap();
//! assert_eq!(answer.status(), 200);
//! assert_eq!(answer.text().await.unwrap(), "[]");
//!
//! let requests = server.requests();
//! assert_eq!(requests.len(), 2);
//! assert_eq!(requests[1].target(), "/tasks?page=2");
//! # }
//! ```
//!
//! # A script
//!
//! ```
//! # use concord_core as concord_api;
//! use concord_api::transport::{Transport, TransportError, TryInfo};
//! use concord_testkit::Script;
//! use std::time::Duration;
//! use tokio::time::Instant;
//!
//! # #[tokio::main(flavor = "current_thread", start_paused = true)]
//! # async fn main() {
//! let script = Script::new();
//! script.fail(TransportError::connect()).after(Duration::from_secs(1));
//! script.answer(200).after(Duration::from_secs(30)).body("ok");
//!
//! let start = Instant::now();
//! let request = || {
//!     let url = "http://api.test/tasks".parse().unwrap();
//!     concord_api::reqwest::Request::new(concord_api::reqwest::Method::GET, url)
//! };
//! assert!(script.send(request(), TryInfo::new("tasks.list", 1)).await.is_err());
//! let answer = script.send(request(), TryInfo::new("tasks.list", 2)).await.unwrap();
//! assert_eq!(answer.status(), 200);
//! assert_eq!(start.elapsed(), Duration::from_secs(31)); // virtual time
//!
//! let tries = script.requests();
//! assert_eq!(tries[1].info().number(), 2);
//! assert_eq!(tries[1].at() - start, Duration::from_secs(1));
//! # }
//! ```

#![forbid(unsafe_code)]
#![warn(missing_debug_implementations)]

mod redact;
mod rule;
pub mod script;
pub mod server;

pub use script::Script;
pub use server::{Gate, Server};

#[cfg(test)]
mod verification {
    use super::*;
    use concord_core::reqwest::{Client, Method, Request};
    use concord_core::transport::{Transport, TryInfo};
    use std::panic::{catch_unwind, AssertUnwindSafe};

    fn failure(f: impl FnOnce()) -> String {
        let panic = catch_unwind(AssertUnwindSafe(f)).unwrap_err();
        *panic.downcast::<String>().unwrap()
    }

    #[tokio::test]
    async fn original_script_checks_every_miss_and_unused_attempt_by_default() {
        let script = Script::default();
        script.on("GET", "/first").answer(200);
        script.on("GET", "/second").answer(201);
        for path in ["one", "two"] {
            let url = format!("https://test.invalid/{path}").parse().unwrap();
            let request = Request::new(Method::GET, url);
            let _ = script
                .clone()
                .send(request, TryInfo::new("test.get", 1))
                .await;
        }
        let report = failure(|| drop(script));
        for text in [
            "2 requests",
            "/one",
            "/two",
            "2 unused scripted attempts",
            "/first",
            "/second",
        ] {
            assert!(report.contains(text), "{report}");
        }
    }

    #[tokio::test]
    async fn server_checks_every_miss_and_unused_rule_by_default() {
        let server = Server::start().await;
        server.on("GET", "/first").reply(200);
        server.on("GET", "/second").reply(201);
        let client = Client::builder().no_proxy().build().unwrap();
        for path in ["one", "two"] {
            let url = format!("{}/{path}", server.url());
            assert_eq!(client.get(url).send().await.unwrap().status(), 599);
        }
        let report = failure(|| drop(server));
        for text in [
            "2 requests",
            "/one",
            "/two",
            "2 unused rules",
            "/first",
            "/second",
        ] {
            assert!(report.contains(text), "{report}");
        }
    }

    #[tokio::test]
    async fn neither_fake_panics_again_during_unwinding() {
        let server = Server::start().await;
        server.on("GET", "/unused").reply(200);
        let script = Script::new();
        script.answer(200);
        let result = catch_unwind(AssertUnwindSafe(move || {
            let _both = (server, script);
            panic!("original");
        }));
        assert_eq!(
            result.unwrap_err().downcast_ref::<&str>(),
            Some(&"original")
        );
    }
}
