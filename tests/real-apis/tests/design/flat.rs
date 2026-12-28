use super::*;

pub struct Riot {
    http: Client,
    region: Url,
}

impl Riot {
    pub fn europe(key: &str) -> Result<Self> {
        Ok(Self {
            http: client(key)?,
            region: Url::parse("https://europe.api.riotgames.com")?,
        })
    }

    pub async fn account(&self, name: &str, tag: &str) -> Result<Option<Account>> {
        let url = url(&self.region, ACCOUNTS, &["by-riot-id", name, tag])?;
        get(&self.http, url).await?.lookup()
    }

    pub async fn saved(&self, player: &Puuid) -> Result<Option<Account>> {
        let url = url(&self.region, ACCOUNTS, &["by-puuid", &player.0])?;
        get(&self.http, url).await?.lookup()
    }

    pub async fn ids(&self, player: &Puuid, count: u32) -> Result<Vec<MatchId>> {
        let mut url = url(&self.region, MATCHES, &["by-puuid", &player.0, "ids"])?;
        url.query_pairs_mut()
            .append_pair("count", &count.to_string());
        get(&self.http, url).await?.json()
    }

    pub async fn game(&self, id: &MatchId) -> Result<Option<Match>> {
        let url = url(&self.region, MATCHES, &[&id.0])?;
        get(&self.http, url).await?.lookup()
    }
}

#[tokio::test]
async fn four_reads_on_a_local_server() -> Result<()> {
    let server = concord_testkit::Server::start().await;
    let base = "/riot/account/v1/accounts";
    server
        .on("GET", &format!("{base}/by-riot-id/A%2FB/EUW"))
        .reply(200)
        .body(r#"{"puuid":"p-1"}"#);
    server.on("GET", &format!("{base}/by-puuid/p-1")).reply(404);
    server
        .on("GET", "/lol/match/v5/matches/by-puuid/p-1/ids?count=5")
        .reply(200)
        .body(r#"["EUW1_7"]"#);
    server.on("GET", "/lol/match/v5/matches/EUW1_7").reply(404);
    let mut riot = Riot::europe("test-key")?;
    riot.region = Url::parse(&server.url())?;
    let player = riot
        .account("A/B", "EUW")
        .await?
        .ok_or("missing account")?
        .puuid;
    assert!(riot.saved(&player).await?.is_none());
    let ids = riot.ids(&player, 5).await?;
    let id = ids.first().ok_or("no games")?;
    assert_eq!(id.0, "EUW1_7");
    assert!(riot.game(id).await?.is_none());
    Ok(())
}
