//! Reads a repository, its latest release and a few issues from the real GitHub API.
//!
//! ```sh
//! cargo run -p examples --example github
//! cargo run -p examples --example github -- tokio-rs axum
//! ```
//!
//! No account is needed. Set `GITHUB_TOKEN` if you run it often: GitHub allows 60 anonymous
//! requests per hour.

use concord_api::{by_link, Json, Retry, Secret};
use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub struct Repository {
    pub full_name: String,
    pub description: Option<String>,
    pub stargazers_count: u64,
}

#[derive(Debug, Deserialize)]
pub struct Release {
    pub tag_name: String,
}

#[derive(Debug, Deserialize)]
pub struct Issue {
    pub number: u64,
    pub title: String,
}

/// The body of GitHub's errors.
#[derive(Debug, Deserialize)]
pub struct Problem {
    pub message: String,
}

concord_api::api! {
    /// Part of the GitHub REST API.
    pub client Github(token?: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "concord-example";
            "accept" = "application/vnd.github+json";
            "authorization" = "Bearer {token}";
        }
        read Json;
        problem Problem;

        scope repo(owner: String, name: String) {
            path "repos/{owner}/{name}";

            GET get() -> Repository;

            /// `None` when the repository has no release.
            GET latest_release() -> Option<Release> {
                path "releases/latest";
                status { 404 => None }
            }

            /// Newest first. GitHub lists pull requests here too.
            GET issues(labels?: Vec<String>, per_page?: u32) -> Vec<Issue> {
                path "issues";
                query {
                    "labels" = labels.as_ref().map(|v| v.join(","));
                    per_page;
                }
                paginate by_link();
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> github::Result<()> {
    let mut args = std::env::args().skip(1);
    let owner = args.next().unwrap_or_else(|| "tokio-rs".into());
    let name = args.next().unwrap_or_else(|| "tokio".into());

    let mut github = Github::new().with_retry(Retry::standard());
    if let Ok(token) = std::env::var("GITHUB_TOKEN") {
        github = github.token(token);
    }

    let repo = github.repo(owner, name);

    let about = repo.get().await?;
    println!("{}, {} stars", about.full_name, about.stargazers_count);
    if let Some(description) = about.description {
        println!("{description}");
    }

    match repo.latest_release().await? {
        Some(release) => println!("latest release: {}", release.tag_name),
        None => println!("no release yet"),
    }

    // Pages are fetched as the loop needs them, so this sends a single request.
    let mut issues = repo.issues().per_page(5).pages().items();
    for _ in 0..5 {
        let Some(issue) = issues.try_next().await? else {
            break;
        };
        println!("#{} {}", issue.number, issue.title);
    }
    Ok(())
}
