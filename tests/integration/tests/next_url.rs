//! Preparing a request from the URL of the response before it.

use concord_api::__private::{Call, Prepared};

// This compile-only check must spell the exact answered-from preparation signature.
#[allow(clippy::type_complexity)]
fn prepare_next<C: Call>(
    call: C,
    response_url: concord_api::reqwest::Url,
) -> Result<Prepared<C::Value, C::Problem>, concord_api::Error<C::Problem>> {
    call.answered_from(response_url).prepare()
}

fn send_raw<C: Call>(
    prepared: Prepared<C::Value, C::Problem>,
) -> concord_api::Sending<concord_api::reqwest::Response, C::Problem> {
    prepared.send_raw()
}

fn handoff<C: Call>() {
    // Also preserve the explicit generic handoff signatures.
    let _ = prepare_next::<C>;
    let _ = send_raw::<C>;
}

#[test]
fn every_call_provides_answer_context_and_raw_preparation_handoffs() {
    handoff::<clients::tasks::Call<clients::tasks::List>>();
    handoff::<clients::tasks::Call<clients::tasks::Create>>();
    handoff::<clients::tasks::Call<clients::tasks::Get>>();
    handoff::<clients::tasks::Call<clients::tasks::Delete>>();
    handoff::<clients::riot::Call<clients::riot::matches::Ids>>();
    handoff::<clients::riot::Call<clients::riot::matches::Get>>();
    handoff::<clients::riot::Call<clients::riot::account::ByRiotId>>();
    handoff::<clients::riot::Call<clients::riot::account::Me>>();
    handoff::<clients::files::Call<clients::files::Grant>>();
    handoff::<clients::files::Call<clients::files::Exists>>();
    handoff::<clients::files::Call<clients::files::Readme>>();
    handoff::<clients::files::Call<clients::files::Download>>();
    handoff::<clients::files::Call<clients::files::Upload>>();
    handoff::<clients::files::Call<clients::files::Search>>();
    handoff::<clients::feed::Call<clients::feed::List>>();
    handoff::<clients::feed::Call<clients::feed::ByCursor>>();
    handoff::<clients::feed::Call<clients::feed::Linked>>();
}

#[test]
fn raw_send_defers_preparation_after_recording_an_answer_url() {
    let url: concord_api::reqwest::Url = "https://example.test/a/page".parse().unwrap();
    drop(
        clients::Feed::new()
            .linked()
            .answered_from(url.clone())
            .send_raw(),
    );
    drop(
        clients::Riot::new("key")
            .account(clients::Europe)
            .me("token")
            .answered_from(url.clone())
            .send_raw(),
    );
    drop(
        clients::Files::new("key")
            .download(clients::FileId::from("file"))
            .answered_from(url)
            .send_raw(),
    );
}

#[tokio::test]
async fn every_call_runs_the_answer_context_and_raw_handoff() {
    async fn run<C: Call>(call: C) {
        let url = "https://example.test/a/page".parse().unwrap();
        let prepared = prepare_next(call, url).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            send_raw::<C>(prepared)
                .await
                .unwrap_or_else(|e| panic!("{e}"))
                .status(),
            200
        );
    }
    let tasks = clients::Tasks::new()
        .with_transport(concord_api::fake(|_| Ok(concord_api::reply(200, ""))));
    run(tasks.list()).await;
    run(tasks.get(1)).await;
    run(tasks.create(clients::NewTask {
        title: "task".into(),
    }))
    .await;
    run(tasks.delete(1)).await;
    let riot = clients::Riot::new("key")
        .with_transport(concord_api::fake(|_| Ok(concord_api::reply(200, ""))));
    run(riot.matches(clients::Europe).ids(clients::Puuid::from("p"))).await;
    run(riot
        .matches(clients::Europe)
        .get(clients::MatchId::from("id")))
    .await;
    run(riot.account(clients::Europe).by_riot_id("a", "b")).await;
    run(riot.account(clients::Europe).me("token")).await;
    let files = clients::Files::new("key")
        .with_transport(concord_api::fake(|_| Ok(concord_api::reply(200, ""))));
    run(files.grant("client_credentials", "id", "secret")).await;
    run(files.exists(clients::DocId::from("doc"))).await;
    run(files.readme("repo")).await;
    run(files.download(clients::FileId::from("file"))).await;
    run(files.upload("f", concord_api::Body::new("bytes", "text/plain"))).await;
    run(files.search("needle")).await;
    let feed =
        clients::Feed::new().with_transport(concord_api::fake(|_| Ok(concord_api::reply(200, ""))));
    run(feed.list()).await;
    run(feed.by_cursor()).await;
    run(feed.linked()).await;
}
