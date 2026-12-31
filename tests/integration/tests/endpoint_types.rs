//! Code that is generic over the endpoints of a client.
use clients::{riot, Europe, MatchId, Puuid, Riot};

async fn timed<E: riot::Endpoint>(call: riot::Call<E>) -> riot::Result<E::Value> {
    let start = std::time::Instant::now();
    let result = call.send().await;
    let _elapsed = start.elapsed();
    result
}

#[tokio::test]
async fn timed_accepts_paged_and_unpaged_endpoints_with_distinct_values() -> riot::Result<()> {
    let riot = Riot::new("test-key").with_transport(concord_api::fake(|request| {
        let body = if request.url().path().ends_with("/ids") {
            r#"["EUW1_1"]"#
        } else {
            assert!(request.url().path().ends_with("/accounts/me"));
            r#"{"puuid":"p-1","gameName":"Faker","tagLine":"KR1"}"#
        };
        Ok(concord_api::reply(200, body))
    }));
    let ids: Vec<MatchId> = timed(riot.matches(Europe).ids(Puuid::from("p-1"))).await?;
    assert_eq!(
        ids.into_iter().map(|id| id.0).collect::<Vec<_>>(),
        ["EUW1_1"]
    );
    let account = timed(riot.account(Europe).me("player-token")).await?;
    assert_eq!(account.puuid.0, "p-1");
    Ok(())
}

/// What `info.endpoint()` reported for each try, in order.
#[derive(Clone, Default)]
struct Reported(std::sync::Arc<std::sync::Mutex<Vec<&'static str>>>);

impl concord_api::Middleware for Reported {
    async fn handle(
        &self,
        _request: concord_api::reqwest::Request,
        info: concord_api::transport::TryInfo,
        _next: concord_api::Next<'_>,
    ) -> Result<concord_api::reqwest::Response, concord_api::transport::TransportError> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(info.endpoint());
        Ok(concord_api::reply(200, "[]"))
    }
}

// A generic key for limits and logs, read from the endpoint's type alone.
fn key<E: riot::Endpoint>(_: &riot::Call<E>) -> &'static str {
    E::NAME
}

#[tokio::test]
async fn endpoint_name_is_the_text_that_try_info_reports() {
    use clients::{tasks, Tasks};

    let reported = Reported::default();
    let tasks = Tasks::new().with_middleware(reported.clone());
    tasks.list().await.unwrap();
    let riot = Riot::new("test-key").with_middleware(reported.clone());
    let ids = riot.matches(Europe).ids(Puuid::from("p-1"));
    assert_eq!(key(&ids), "riot.matches.ids");
    ids.send().await.unwrap();

    assert_eq!(<tasks::List as tasks::Endpoint>::NAME, "tasks.list");
    assert_eq!(
        <riot::matches::Ids as riot::Endpoint>::NAME,
        "riot.matches.ids"
    );
    assert_eq!(
        *reported.0.lock().unwrap(),
        [
            <tasks::List as tasks::Endpoint>::NAME,
            <riot::matches::Ids as riot::Endpoint>::NAME,
        ]
    );
}

concord_api::api! {
    client Rankings {
        base "https://rankings.example";
        scope champion_mastery {
            path "mastery";
            GET top(player: String, count?: u32) {
                path "{player}";
                query { count; }
            }
        }
    }
}

#[test]
fn the_endpoint_function_and_fluent_setter_build_the_same_request() -> rankings::Result<()> {
    use rankings::champion_mastery::Top;

    let call = Rankings::new().champion_mastery().top("p-1").count(9);
    let associated = Top::count(call.clone(), 3).request()?;
    let fluent = call.count(3).request()?;
    assert_eq!(associated.method(), fluent.method());
    assert_eq!(associated.url(), fluent.url());
    assert_eq!(associated.headers(), fluent.headers());
    assert!(associated.body().is_none() && fluent.body().is_none());
    assert_eq!(
        associated.url().as_str(),
        "https://rankings.example/mastery/p-1?count=3"
    );
    Ok(())
}

#[test]
fn files_single_response_calls_implement_into_future() {
    fn awaitable(_: impl std::future::IntoFuture) {}

    let files = clients::Files::new("test-key");
    awaitable(files.download(clients::FileId::from("file")));
    awaitable(files.exists(clients::DocId::from("doc")));
    awaitable(files.grant("client_credentials", "client", "secret"));
    awaitable(files.readme("repo"));
    awaitable(files.search("term"));
}
