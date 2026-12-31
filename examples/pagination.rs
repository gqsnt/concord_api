//! Lists that come in pages: GitHub's `Link` headers, read page by page and item by item.
//!
//! `cargo run -p examples --example pagination` (no network)

use concord_api::{by_link, Json};
use concord_testkit::Script;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
struct Issue {
    number: u64,
    title: String,
}

concord_api::api! {
    client Github {
        base "https://api.github.com";
        headers { "user-agent" = "concord-example"; }
        read Json;

        GET issues(owner: String, repo: String, per_page?: u32) -> Vec<Issue> {
            path "repos/{owner}/{repo}/issues";
            query { per_page; }
            // Where the next page is: a fact of the API, so callers never deal with it.
            paginate by_link();
        }
    }
}

/// A server with two pages.
fn two_pages() -> Script {
    let next = "<https://api.github.com/repositories/1/issues?per_page=2&page=2>; rel=\"next\"";
    let script = Script::new();
    script
        .ok_json(r#"[{"number":31,"title":"Typo"},{"number":30,"title":"Slow build"}]"#)
        .header("link", next);
    script.ok_json(r#"[{"number":29,"title":"Crash on exit"}]"#);
    script
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> github::Result<()> {
    let server = two_pages();
    let github = Github::new().with_transport(server.clone());

    println!("page by page:");
    let mut pages = github.issues("me", "app").per_page(2).pages();
    while let Some(page) = pages.try_next().await? {
        let numbers: Vec<_> = page.iter().map(|issue| issue.number).collect();
        println!("  {numbers:?}");
    }

    println!("item by item:");
    let github = github.with_transport(two_pages());
    let mut issues = github.issues("me", "app").per_page(2).pages().items();
    while let Some(issue) = issues.try_next().await? {
        println!("  #{} {}", issue.number, issue.title);
    }

    println!("what was sent:");
    for request in server.requests() {
        println!("  {} {}", request.method(), request.url());
    }
    Ok(())
}
