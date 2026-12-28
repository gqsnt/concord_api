use super::*;

struct Hosts {
    region: Url,
    platform: Url,
}

trait Endpoint {
    type Output: DeserializeOwned;
    const NAME: &'static str;

    fn url(&self, hosts: &Hosts) -> Result<Url>;

    fn read(reply: Reply) -> Result<Self::Output> {
        reply.json()
    }
}

struct Desk {
    http: Client,
    hosts: Hosts,
    record: fn(&'static str, Duration, bool),
}

impl Desk {
    async fn run<E: Endpoint>(&self, op: E) -> Result<E::Output> {
        let start = Instant::now();
        let result = async {
            let url = op.url(&self.hosts)?;
            let reply = get(&self.http, url).await?;
            E::read(reply)
        }
        .await;
        (self.record)(E::NAME, start.elapsed(), result.is_ok());
        result
    }
}

struct FindAccount<'a> {
    name: &'a str,
    tag: &'a str,
}

impl Endpoint for FindAccount<'_> {
    type Output = Option<Account>;
    const NAME: &'static str = "account.by_riot_id";
    fn url(&self, h: &Hosts) -> Result<Url> {
        url(&h.region, ACCOUNTS, &["by-riot-id", self.name, self.tag])
    }
    fn read(reply: Reply) -> Result<Self::Output> {
        reply.lookup()
    }
}

struct Ids<'a> {
    player: &'a Puuid,
    count: u32,
    queue: Option<i32>,
    start_time: Option<i64>,
}

impl Endpoint for Ids<'_> {
    type Output = Vec<MatchId>;
    const NAME: &'static str = "matches.ids";

    fn url(&self, h: &Hosts) -> Result<Url> {
        let parts = ["by-puuid", &self.player.0, "ids"];
        let mut u = url(&h.region, MATCHES, &parts)?;
        u.query_pairs_mut()
            .append_pair("count", &self.count.to_string());
        if let Some(q) = self.queue {
            u.query_pairs_mut().append_pair("queue", &q.to_string());
        }
        if let Some(t) = self.start_time {
            u.query_pairs_mut().append_pair("startTime", &t.to_string());
        }
        Ok(u)
    }
}

struct Game<'a> {
    id: &'a MatchId,
}

impl Endpoint for Game<'_> {
    type Output = Option<Match>;
    const NAME: &'static str = "matches.get";
    fn url(&self, h: &Hosts) -> Result<Url> {
        url(&h.region, MATCHES, &[&self.id.0])
    }
    fn read(reply: Reply) -> Result<Self::Output> {
        reply.lookup()
    }
}

struct Frames<'a> {
    id: &'a MatchId,
}

impl Endpoint for Frames<'_> {
    type Output = Option<Timeline>;
    const NAME: &'static str = "matches.timeline";

    fn url(&self, h: &Hosts) -> Result<Url> {
        url(&h.region, MATCHES, &[&self.id.0, "timeline"])
    }

    fn read(reply: Reply) -> Result<Self::Output> {
        reply.lookup()
    }
}

const TFT: &str = "/tft/match/v1/matches";

struct TftIds<'a> {
    player: &'a Puuid,
}

impl Endpoint for TftIds<'_> {
    type Output = Vec<TftMatchId>;
    const NAME: &'static str = "tft_matches.ids";
    fn url(&self, h: &Hosts) -> Result<Url> {
        url(&h.region, TFT, &["by-puuid", &self.player.0, "ids"])
    }
}

struct TftGame<'a> {
    id: &'a TftMatchId,
}

impl Endpoint for TftGame<'_> {
    type Output = Option<TftMatch>;
    const NAME: &'static str = "tft_matches.get";
    fn url(&self, h: &Hosts) -> Result<Url> {
        url(&h.region, TFT, &[&self.id.0])
    }
    fn read(reply: Reply) -> Result<Self::Output> {
        reply.lookup()
    }
}

const MASTERY: &str = "/lol/champion-mastery/v4";
fn mastery(h: &Hosts, player: &Puuid, suffix: &[&str]) -> Result<Url> {
    let mut parts = vec!["champion-masteries", "by-puuid", &player.0];
    parts.extend_from_slice(suffix);
    url(&h.platform, MASTERY, &parts)
}

struct Masteries<'a>(&'a Puuid);

impl Endpoint for Masteries<'_> {
    type Output = Vec<ChampionMastery>;
    const NAME: &'static str = "mastery.all";
    fn url(&self, h: &Hosts) -> Result<Url> {
        mastery(h, self.0, &[])
    }
}

struct Champion<'a> {
    player: &'a Puuid,
    champion: ChampionId,
}

impl Endpoint for Champion<'_> {
    type Output = Option<ChampionMastery>;
    const NAME: &'static str = "mastery.champion";
    fn url(&self, h: &Hosts) -> Result<Url> {
        let id = self.champion.0.to_string();
        mastery(h, self.player, &["by-champion", &id])
    }
    fn read(reply: Reply) -> Result<Self::Output> {
        reply.lookup()
    }
}

struct Top<'a> {
    player: &'a Puuid,
}

impl Endpoint for Top<'_> {
    type Output = Vec<ChampionMastery>;
    const NAME: &'static str = "mastery.top";

    fn url(&self, h: &Hosts) -> Result<Url> {
        mastery(h, self.player, &["top"])
    }
}

struct Score<'a> {
    player: &'a Puuid,
}

impl Endpoint for Score<'_> {
    type Output = i32;
    const NAME: &'static str = "mastery.score";
    fn url(&self, h: &Hosts) -> Result<Url> {
        url(
            &h.platform,
            MASTERY,
            &["scores", "by-puuid", &self.player.0],
        )
    }
}

struct Live<'a> {
    player: &'a Puuid,
}

impl Endpoint for Live<'_> {
    type Output = Option<CurrentGame>;
    const NAME: &'static str = "spectator.active_game";
    fn url(&self, h: &Hosts) -> Result<Url> {
        url(
            &h.platform,
            "/lol/spectator/v5/active-games/by-summoner",
            &[&self.player.0],
        )
    }
    fn read(reply: Reply) -> Result<Self::Output> {
        reply.lookup()
    }
}

struct Rotation;

impl Endpoint for Rotation {
    type Output = ChampionRotations;
    const NAME: &'static str = "champion_rotations";
    fn url(&self, h: &Hosts) -> Result<Url> {
        url(&h.platform, "/lol/platform/v3/champion-rotations", &[])
    }
}

#[tokio::test]
async fn the_twelve_operations_after_the_edits() -> Result<()> {
    let server = concord_testkit::Server::start().await;
    let mut hosts = Hosts {
        region: Url::parse("https://europe.api.riotgames.com")?,
        platform: Url::parse("https://euw1.api.riotgames.com")?,
    };
    let player = Puuid::from("p/1");
    let id = MatchId("EUW1_7".into());
    let top = Top { player: &player };
    let frames = Frames { id: &id };
    assert_eq!(
        frames.url(&hosts)?.host_str(),
        Some("europe.api.riotgames.com")
    );
    assert_eq!(top.url(&hosts)?.host_str(), Some("euw1.api.riotgames.com"));
    hosts.region = Url::parse(&server.url())?;
    hosts.platform = hosts.region.clone();
    let desk = Desk {
        http: client("test-key")?,
        hosts,
        record: |name, _, ok| assert_eq!(ok, name != "matches.ids"),
    };
    let paths = [
        ("/riot/account/v1/accounts/by-riot-id/A/B", 404, ""),
        (
            "/lol/match/v5/matches/by-puuid/p%2F1/ids?count=5&queue=420&startTime=10",
            404,
            "",
        ),
        ("/lol/match/v5/matches/EUW1_7", 404, ""),
        ("/lol/match/v5/matches/EUW1_7/timeline", 404, ""),
        ("/tft/match/v1/matches/by-puuid/p%2F1/ids", 200, "[]"),
        ("/tft/match/v1/matches/TFT_5", 404, ""),
        (
            "/lol/champion-mastery/v4/champion-masteries/by-puuid/p%2F1",
            200,
            "[]",
        ),
        (
            "/lol/champion-mastery/v4/champion-masteries/by-puuid/p%2F1/by-champion/7",
            404,
            "",
        ),
        (
            "/lol/champion-mastery/v4/champion-masteries/by-puuid/p%2F1/top",
            200,
            "[]",
        ),
        ("/lol/champion-mastery/v4/scores/by-puuid/p%2F1", 200, "42"),
        ("/lol/spectator/v5/active-games/by-summoner/p%2F1", 404, ""),
        ("/lol/platform/v3/champion-rotations", 200, "{}"),
    ];
    for (path, status, body) in paths {
        server.on("GET", path).reply(status).body(body);
    }
    desk.run(FindAccount {
        name: "A",
        tag: "B",
    })
    .await?;
    let list = Ids {
        player: &player,
        count: 5,
        queue: Some(420),
        start_time: Some(10),
    };
    assert!(desk.run(list).await.is_err());
    desk.run(Game { id: &id }).await?;
    let missing: Option<Timeline> = desk.run(frames).await?;
    assert!(missing.is_none());
    desk.run(TftIds { player: &player }).await?;
    desk.run(TftGame {
        id: &TftMatchId("TFT_5".into()),
    })
    .await?;
    desk.run(Masteries(&player)).await?;
    desk.run(Champion {
        player: &player,
        champion: ChampionId(7),
    })
    .await?;
    desk.run(top).await?;
    assert_eq!(desk.run(Score { player: &player }).await?, 42);
    desk.run(Live { player: &player }).await?;
    desk.run(Rotation).await?;
    let sent = server.requests();
    assert_eq!(sent.len(), paths.len());
    for (request, (path, _, _)) in sent.iter().zip(paths) {
        assert_eq!(request.target(), path);
        assert_eq!(request.header("x-riot-token"), Some("test-key"));
    }
    Ok(())
}
