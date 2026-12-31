//! Preparing and sending a conditional request.

use concord_api::__private::{Call, Prepared};

// This compile-only check must spell the exact conditional handoff signatures.
#[allow(clippy::type_complexity)]
async fn handoff<C: Call>(
    call: C,
    prepare: fn(
        C,
        &str,
    )
        -> Result<Prepared<Option<C::Value>, C::Problem>, concord_api::Error<C::Problem>>,
    send: fn(C, &str) -> concord_api::Sending<concord_api::Answer<Option<C::Value>>, C::Problem>,
) -> Result<(), concord_api::Error<C::Problem>> {
    let prepared = prepare(call.clone(), "etag")?;
    assert_eq!(
        prepared
            .request
            .headers()
            .get("if-none-match")
            .map(|v| v.as_bytes()),
        Some(b"etag".as_slice())
    );
    assert!(prepared.send().await?.value().is_none());
    assert!(send(call, "etag").await?.value().is_none());
    Ok(())
}

#[tokio::test]
async fn every_get_and_head_provides_the_conditional_handoff(
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let tasks = clients::Tasks::new()
        .with_transport(concord_api::fake(|_| Ok(concord_api::reply(304, ""))));
    let riot = clients::Riot::new("key")
        .with_transport(concord_api::fake(|_| Ok(concord_api::reply(304, ""))));
    let files = clients::Files::new("key")
        .with_transport(concord_api::fake(|_| Ok(concord_api::reply(304, ""))));
    let feed =
        clients::Feed::new().with_transport(concord_api::fake(|_| Ok(concord_api::reply(304, ""))));
    handoff(
        tasks.list(),
        clients::tasks::Call::<clients::tasks::List>::__prepare_if_none_match,
        clients::tasks::Call::<clients::tasks::List>::send_if_none_match,
    )
    .await?;
    handoff(
        tasks.get(1),
        clients::tasks::Call::<clients::tasks::Get>::__prepare_if_none_match,
        clients::tasks::Call::<clients::tasks::Get>::send_if_none_match,
    )
    .await?;
    handoff(
        riot.matches(clients::Europe).ids(clients::Puuid::from("p")),
        clients::riot::Call::<clients::riot::matches::Ids>::__prepare_if_none_match,
        clients::riot::Call::<clients::riot::matches::Ids>::send_if_none_match,
    )
    .await?;
    handoff(
        riot.matches(clients::Europe)
            .get(clients::MatchId::from("id")),
        clients::riot::Call::<clients::riot::matches::Get>::__prepare_if_none_match,
        clients::riot::Call::<clients::riot::matches::Get>::send_if_none_match,
    )
    .await?;
    handoff(
        riot.account(clients::Europe).by_riot_id("a", "b"),
        clients::riot::Call::<clients::riot::account::ByRiotId>::__prepare_if_none_match,
        clients::riot::Call::<clients::riot::account::ByRiotId>::send_if_none_match,
    )
    .await?;
    handoff(
        riot.account(clients::Europe).me("token"),
        clients::riot::Call::<clients::riot::account::Me>::__prepare_if_none_match,
        clients::riot::Call::<clients::riot::account::Me>::send_if_none_match,
    )
    .await?;
    handoff(
        files.exists(clients::DocId::from("doc")),
        clients::files::Call::<clients::files::Exists>::__prepare_if_none_match,
        clients::files::Call::<clients::files::Exists>::send_if_none_match,
    )
    .await?;
    handoff(
        files.readme("repo"),
        clients::files::Call::<clients::files::Readme>::__prepare_if_none_match,
        clients::files::Call::<clients::files::Readme>::send_if_none_match,
    )
    .await?;
    handoff(
        files.download(clients::FileId::from("file")),
        clients::files::Call::<clients::files::Download>::__prepare_if_none_match,
        clients::files::Call::<clients::files::Download>::send_if_none_match,
    )
    .await?;
    handoff(
        feed.list(),
        clients::feed::Call::<clients::feed::List>::__prepare_if_none_match,
        clients::feed::Call::<clients::feed::List>::send_if_none_match,
    )
    .await?;
    handoff(
        feed.by_cursor(),
        clients::feed::Call::<clients::feed::ByCursor>::__prepare_if_none_match,
        clients::feed::Call::<clients::feed::ByCursor>::send_if_none_match,
    )
    .await?;
    handoff(
        feed.linked(),
        clients::feed::Call::<clients::feed::Linked>::__prepare_if_none_match,
        clients::feed::Call::<clients::feed::Linked>::send_if_none_match,
    )
    .await?;
    Ok(())
}

#[test]
fn conditional_send_defers_preparation_and_does_not_borrow_the_etag() {
    let sending = {
        let etag = String::from("etag");
        clients::Tasks::new().get(1).send_if_none_match(&etag)
    };
    // Construction must not prepare or borrow the caller's ETag.
    drop(sending);
}
