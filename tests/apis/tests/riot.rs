//! What the Riot client sends, and what its answers mean.
use apis::riot::{riot, MatchId, Puuid, Region, Riot};
use concord_api::Secret;
use concord_testkit::Script;

type Check = Result<(), Box<dyn std::error::Error>>;

#[tokio::test]
async fn the_second_page_moves_the_offset_and_keeps_the_selection() -> Check {
    let wire = Script::new();
    wire.answer(200).body(r#"["EUW1_7","EUW1_8"]"#);
    wire.answer(200).body(r#"["EUW1_9"]"#);
    let riot = Riot::new("test-key").with_transport(wire.clone());
    let puuid = Puuid::from("p-1");
    let matches = riot.matches(Region::Europe);
    let mut ids = matches
        .ids(&puuid)
        .count(2)
        .start_time(10)
        .queue(420)
        .pages()
        .items();

    let mut seen = Vec::new();
    while let Some(id) = ids.try_next().await? {
        seen.push(id.0);
    }
    assert_eq!(seen, ["EUW1_7", "EUW1_8", "EUW1_9"]);

    let requests = wire.requests();
    let [first, second] = requests.as_slice() else {
        return Err("one full page and one short page should suffice".into());
    };
    for request in &requests {
        assert_eq!(request.url().host_str(), Some("europe.api.riotgames.com"));
        assert_eq!(
            request.url().path(),
            "/lol/match/v5/matches/by-puuid/p-1/ids"
        );
        assert_eq!(request.header("x-riot-token"), Some("test-key"));
    }
    assert_eq!(first.url().query(), Some("count=2&startTime=10&queue=420"));
    assert_eq!(
        second.url().query(),
        Some("start=2&count=2&startTime=10&queue=420")
    );
    Ok(())
}

#[tokio::test]
async fn a_missing_game_and_a_missing_history_have_different_meanings() -> Check {
    let wire = Script::new();
    wire.answer(404);
    wire.answer(404);
    wire.answer(404);
    let riot = Riot::new("test-key").with_transport(wire.clone());
    let puuid = Puuid::from("p-1");
    let matches = riot.matches(Region::Europe);
    let id = MatchId("EUW1_7".into());
    assert!(matches.get(&id).await?.is_none());
    assert!(matches.timeline(&id).await?.is_none());
    let history = matches.ids(&puuid).send().await;
    assert!(history.is_err_and(|e| e.is_status(404)));

    let requests = wire.requests();
    let [game, timeline, ids] = requests.as_slice() else {
        return Err("expected one request per operation".into());
    };
    assert_eq!(game.url().path(), "/lol/match/v5/matches/EUW1_7");
    assert_eq!(
        timeline.url().path(),
        "/lol/match/v5/matches/EUW1_7/timeline"
    );
    assert_eq!(ids.url().path(), "/lol/match/v5/matches/by-puuid/p-1/ids");
    Ok(())
}

#[tokio::test]
async fn histories_share_options_but_keep_their_own_paths_and_credentials() -> Check {
    let wire = Script::new();
    wire.answer(200).body("[]");
    wire.answer(200).body(r#"["EUW1_7"]"#);
    wire.answer(404);
    let riot = Riot::new("test-key").with_transport(wire.clone());
    let puuid = Puuid::from("p-1");

    riot.tft_matches(Region::Europe)
        .ids(&puuid)
        .start_time(10)
        .send()
        .await?;
    let token = Secret::from("test-token");
    let mine = riot.rso_matches(Region::Europe, &token);
    let ids = mine.ids().start_time(10).queue(420).send().await?;
    let id = ids.first().ok_or("missing signed-in match")?;
    assert!(mine.get(id).await?.is_none());

    let requests = wire.requests();
    let [tft, player, game] = requests.as_slice() else {
        return Err("expected both histories and one match lookup".into());
    };
    assert_eq!(tft.url().path(), "/tft/match/v1/matches/by-puuid/p-1/ids");
    assert_eq!(tft.url().query(), Some("startTime=10"));
    assert_eq!(tft.header("x-riot-token"), Some("test-key"));
    assert_eq!(player.url().path(), "/lol/rso-match/v1/matches/ids");
    assert_eq!(player.url().query(), Some("startTime=10&queue=420"));
    assert_eq!(game.url().path(), "/lol/rso-match/v1/matches/EUW1_7");
    for request in [player, game] {
        assert_eq!(request.header("x-riot-token"), None);
        assert_eq!(request.header("authorization"), Some("Bearer test-token"));
    }
    Ok(())
}

#[tokio::test]
async fn bad_json_preserves_a_refusal_but_breaks_a_promised_success() -> Check {
    use concord_api::error::Kind;

    let wire = Script::new();
    wire.answer(200).body("bad json");
    wire.answer(429).header("retry-after", "5").body("bad json");
    let riot = Riot::new("test-key").with_transport(wire);
    let matches = riot.matches(Region::Europe);
    let puuid = Puuid::from("p-1");

    let mismatch = matches
        .ids(&puuid)
        .send()
        .await
        .err()
        .ok_or("expected an error")?;
    assert_eq!(mismatch.kind(), Kind::Mismatch);

    let refusal = matches
        .ids(&puuid)
        .send()
        .await
        .err()
        .ok_or("expected a refusal")?;
    assert_eq!(refusal.kind(), Kind::Refused);
    assert!(refusal.is_status(429));
    assert_eq!(
        refusal.headers().and_then(|h| h.get("retry-after")),
        Some("5")
    );
    assert!(refusal.problem().is_none());
    Ok(())
}

/// Any call of the client, with its own answer type.
async fn timed<E: riot::Endpoint>(call: riot::Call<E>) -> riot::Result<E::Value> {
    let started = std::time::Instant::now();
    let result = call.send().await;
    let _elapsed = started.elapsed();
    result
}

#[tokio::test]
async fn one_function_wraps_the_calls_of_every_endpoint() -> riot::Result<()> {
    let wire = Script::new();
    wire.answer(200)
        .body(r#"{"puuid":"p-1","gameName":"Ada","tagLine":"EUW"}"#);
    wire.answer(200).body(r#"["EUW1_10"]"#);
    let client = Riot::new("test-key").with_transport(wire);

    let account = timed(client.account(Region::Europe).by_riot_id("Ada", "EUW")).await?;
    assert!(account.is_some());
    let ids = timed(client.matches(Region::Europe).ids(Puuid::from("p-1"))).await?;
    assert_eq!(ids.len(), 1);
    Ok(())
}
