//! Socket-free GA regressions for middleware stack ordering and request forwarding.

use concord_core::__private::{Core, Draft, Idempotent, Options, Piece, Run};
use concord_core::error::{Class, Kind};
use concord_core::http::{HeaderValue, Method, StatusCode};
use concord_core::reqwest::{Request, Response};
use concord_core::transport::{TransportError, TryInfo};
use concord_core::{fake, reply, Answer, Error, Middleware, Next, Transport};
use concord_testkit::Script;
use std::sync::mpsc::{self, Sender};

fn draft() -> Draft {
    Draft::from_literal(Method::GET, "https://example.test/items")
}

async fn send(core: Core<()>, draft: Draft) -> Result<Answer<()>, Error> {
    let options = Options::default();
    let run = Run::start(&core, &options, "ga.items");
    draft
        .prepare(
            run,
            core,
            options,
            Idempotent::ByMethod,
            |response, _info| async move {
                Ok(Answer::new(
                    response.status(),
                    response.headers().clone().into(),
                    (),
                ))
            },
        )?
        .send()
        .await
}

#[derive(Debug, PartialEq, Eq)]
enum Event {
    Request(&'static str),
    Transport,
    Response(&'static str),
}

impl Event {
    fn record(self, events: &Sender<Self>) -> Result<(), TransportError> {
        events
            .send(self)
            .map_err(|error| TransportError::blocked().with_source(error))
    }
}

struct Recorder {
    name: &'static str,
    events: Sender<Event>,
}

impl Middleware for Recorder {
    async fn handle(
        &self,
        request: Request,
        info: TryInfo,
        next: Next<'_>,
    ) -> Result<Response, TransportError> {
        Event::Request(self.name).record(&self.events)?;
        let response = next.send(request, info).await?;
        Event::Response(self.name).record(&self.events)?;
        Ok(response)
    }
}

fn recording_transport(events: Sender<Event>) -> impl Transport {
    fake(move |_| {
        Event::Transport.record(&events)?;
        Ok(reply(200, ""))
    })
}

#[tokio::test]
async fn middleware_runs_outer_to_inner_then_unwinds_in_reverse() -> Result<(), Error> {
    let (events, recorded) = mpsc::channel();
    let layer = |name| Recorder {
        name,
        events: events.clone(),
    };
    let core = Core::default()
        .add_middleware(layer("declared first"))
        .add_middleware(layer("declared second"))
        .with_middleware(layer("caller first"))
        .with_middleware(layer("caller second"))
        .with_transport(recording_transport(events));

    assert_eq!(send(core, draft()).await?.status(), StatusCode::OK);
    assert_eq!(
        recorded.try_iter().collect::<Vec<_>>(),
        [
            Event::Request("caller first"),
            Event::Request("caller second"),
            Event::Request("declared first"),
            Event::Request("declared second"),
            Event::Transport,
            Event::Response("declared second"),
            Event::Response("declared first"),
            Event::Response("caller second"),
            Event::Response("caller first"),
        ]
    );
    Ok(())
}

struct Reject(Sender<Event>);

impl Middleware for Reject {
    async fn handle(
        &self,
        _request: Request,
        _info: TryInfo,
        _next: Next<'_>,
    ) -> Result<Response, TransportError> {
        Event::Request("outer").record(&self.0)?;
        Err(TransportError::blocked())
    }
}

#[tokio::test]
async fn outer_error_skips_inner_middleware_and_transport() {
    let (events, recorded) = mpsc::channel();
    let core = Core::default()
        .with_middleware(Reject(events.clone()))
        .with_middleware(Recorder {
            name: "inner",
            events: events.clone(),
        })
        .with_transport(recording_transport(events));

    let result = send(core, draft()).await;
    assert!(
        matches!(&result, Err(error) if error.kind() == Kind::Transport
            && error.class() == Some(Class::Blocked)),
        "expected the outer middleware's blocked error, got {result:?}"
    );
    assert_eq!(
        recorded.try_iter().collect::<Vec<_>>(),
        [Event::Request("outer")]
    );
}

struct SetHeaders;

impl Middleware for SetHeaders {
    async fn handle(
        &self,
        mut request: Request,
        info: TryInfo,
        next: Next<'_>,
    ) -> Result<Response, TransportError> {
        let headers = request.headers_mut();
        headers.insert("x-tenant", HeaderValue::from_static("updated"));
        headers.insert("x-signed", HeaderValue::from_static("yes"));
        next.send(request, info).await
    }
}

#[tokio::test]
async fn transport_receives_inserted_and_replaced_headers() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200);
    let core = Core::default()
        .with_middleware(SetHeaders)
        .with_transport(script.clone());
    let mut request = draft();
    request.header("x-tenant", &[Piece::Lit("original")]);

    assert_eq!(send(core, request).await?.status(), StatusCode::OK);
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    assert_eq!(
        requests
            .first()
            .and_then(|request| request.header("x-tenant")),
        Some("updated")
    );
    assert_eq!(
        requests
            .first()
            .and_then(|request| request.header("x-signed")),
        Some("yes")
    );
    Ok(())
}
