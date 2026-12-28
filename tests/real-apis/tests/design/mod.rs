//! The two ordinary Rust clients in the design essay, sharing one HTTP implementation.
//! The reqwest re-export keeps this test on the workspace version.
use concord::reqwest::{self, header, Client, StatusCode, Url};
use real_apis::riot::*;
use serde::de::DeserializeOwned;
use std::time::{Duration, Instant};

mod endpoints;
mod flat;

type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;

const ACCOUNTS: &str = "/riot/account/v1/accounts";
const MATCHES: &str = "/lol/match/v5/matches";

fn url(root: &Url, prefix: &str, parts: &[&str]) -> Result<Url> {
    let mut url = root.clone();
    url.set_path(prefix);
    for &part in parts {
        if matches!(part, "" | "." | "..") || part.chars().any(char::is_control) {
            return Err("invalid path segment".into());
        }
        url.path_segments_mut()
            .map_err(|_| "invalid base")?
            .push(part);
    }
    Ok(url)
}

fn client(key: &str) -> Result<Client> {
    let mut token = header::HeaderValue::from_str(key)?;
    token.set_sensitive(true);
    let mut headers = header::HeaderMap::new();
    headers.insert("x-riot-token", token);
    Ok(Client::builder()
        .default_headers(headers)
        .redirect(reqwest::redirect::Policy::none())
        .retry(reqwest::retry::never())
        .timeout(Duration::from_secs(8))
        .build()?)
}

struct Reply {
    status: StatusCode,
    body: Vec<u8>,
}

async fn get(http: &Client, url: Url) -> Result<Reply> {
    let mut response = http.get(url).send().await?;
    let status = response.status();
    let mut body = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if body.len() + chunk.len() > 8 * 1024 * 1024 {
            return Err("response too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(Reply { status, body })
}

impl Reply {
    fn json<T: DeserializeOwned>(self) -> Result<T> {
        if !self.status.is_success() {
            return Err(format!("HTTP {}", self.status).into());
        }
        Ok(serde_json::from_slice(&self.body)?)
    }

    fn lookup<T: DeserializeOwned>(self) -> Result<Option<T>> {
        if self.status == StatusCode::NOT_FOUND {
            return Ok(None);
        }
        self.json().map(Some)
    }
}

#[test]
fn segment_boundaries_are_preserved() -> Result<()> {
    let host = Url::parse("https://example.test/")?;
    let path = url(&host, MATCHES, &["a/b?#%", "x%2Fy"])?;
    assert_eq!(path.path(), "/lol/match/v5/matches/a%2Fb%3F%23%25/x%252Fy");
    assert_eq!(path.query(), None);
    assert_eq!(path.fragment(), None);
    for bad in ["", ".", "..", ".\n."] {
        assert!(url(&host, MATCHES, &[bad]).is_err());
    }
    Ok(())
}

#[test]
fn the_essay_prints_the_compiled_implementations() -> Result<()> {
    let essay = include_str!("../../../../docs/design.html");
    for (name, source, expected) in [
        ("flat.rs", include_str!("flat.rs"), 1),
        ("mod.rs", include_str!("mod.rs"), 2),
        ("endpoints.rs", include_str!("endpoints.rs"), 4),
    ] {
        let marker = format!("<figcaption><a href=\"../tests/real-apis/tests/design/{name}\">");
        let mut found = 0;
        for listing in essay.split(&marker).skip(1) {
            let (_, code) = listing
                .split_once("<pre><code class=\"rust\">")
                .ok_or("missing code")?;
            let (code, _) = code.split_once("</code>").ok_or("unterminated listing")?;
            let code = code
                .replace("&lt;", "<")
                .replace("&gt;", ">")
                .replace("&amp;", "&");
            assert!(
                source.contains(&code),
                "listing differs from {name}: {code}"
            );
            found += 1;
        }
        assert_eq!(found, expected, "number of excerpts from {name}");
    }
    Ok(())
}
