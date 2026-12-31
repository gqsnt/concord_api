//! Requests JSON metadata and a unified diff for the same GitHub pull request.
//!
//! All responses come from a fake transport so the example runs offline:
//!
//! ```sh
//! cargo run -p examples --example pull_request
//! ```

use concord_api::bytes::Bytes;
use concord_api::{by_link, fake, reply, Binary, Json};
use serde::Deserialize;

#[derive(Deserialize)]
struct PullInfo {
    title: String,
}

#[derive(Deserialize)]
struct ChangedFile {
    filename: String,
}

#[derive(Deserialize)]
struct Issue {
    number: u64,
}

concord_api::api! {
    client Github {
        base "https://api.github.com";
        headers {
            "user-agent" = "review-tool";
            "accept" = "application/vnd.github+json";
        }
        read Json;

        part page(per_page?: u32) {
            query { per_page; }
            paginate by_link();
        }

        scope repo(owner: String, name: String) {
            path "repos/{owner}/{name}";

            GET issues(..page) -> Vec<Issue> {
                path "issues";
            }

            scope pull(number: u64) {
                path "pulls/{number}";

                GET get() -> PullInfo;
                GET diff() -> Bytes {
                    headers {
                        override "accept" = "application/vnd.github.diff";
                    }
                    read Binary;
                }
                GET files(..page) -> Vec<ChangedFile> {
                    path "files";
                }
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> github::Result<()> {
    let github = Github::new().with_transport(fake(|request| {
        assert_eq!(request.method(), "GET");
        assert_eq!(
            request
                .headers()
                .get("user-agent")
                .and_then(|v| v.to_str().ok()),
            Some("review-tool")
        );
        let accept = request
            .headers()
            .get("accept")
            .and_then(|v| v.to_str().ok());
        println!("GET {}  Accept: {accept:?}", request.url());
        if accept == Some("application/vnd.github.diff") {
            assert_eq!(request.url().path(), "/repos/acme/engine/pulls/42");
            return Ok(reply(200, "-old\n+new\n"));
        }
        assert_eq!(accept, Some("application/vnd.github+json"));
        let body = match request.url().path() {
            "/repos/acme/engine/pulls/42" => r#"{"title":"Fix the parser"}"#,
            "/repos/acme/engine/pulls/42/files" => {
                assert_eq!(request.url().query(), Some("per_page=50"));
                r#"[{"filename":"parser.rs"}]"#
            }
            "/repos/acme/engine/issues" => r#"[{"number":7}]"#,
            _ => return Ok(reply(404, "")),
        };
        Ok(reply(200, body))
    }));

    let repo = github.repo("acme", "engine");
    let pull = repo.pull(42);
    let info: PullInfo = pull.get().await?;
    let patch: Bytes = pull.diff().await?;
    let page = pull.files().per_page(50).send().await?;

    assert_eq!(info.title, "Fix the parser");
    assert_eq!(patch, "-old\n+new\n");
    assert_eq!(
        page.first().map(|file| file.filename.as_str()),
        Some("parser.rs")
    );

    let mut issues = repo.issues().pages().items();
    assert_eq!(issues.try_next().await?.map(|issue| issue.number), Some(7));
    assert!(issues.try_next().await?.is_none());
    Ok(())
}
