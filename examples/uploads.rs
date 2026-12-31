//! A file streamed to a second host, and sent again from its start when the connection fails.
//!
//! `cargo run -p examples --example uploads` (no network)

use concord_api::transport::TransportError;
use concord_api::{Body, Json, Retry, Secret};
use concord_testkit::Script;
use serde::Deserialize;
use std::{io, path::PathBuf};
use tokio_util::io::ReaderStream;

#[derive(Debug, Deserialize)]
struct Asset {
    browser_download_url: String,
}

concord_api::api! {
    client Github(token: Secret) {
        base "https://api.github.com";
        headers {
            "user-agent" = "concord-example";
            "authorization" = "Bearer {token}";
        }
        read Json;

        /// GitHub takes the files of a release on a host of its own.
        scope uploads(owner: String, repo: String) {
            base "https://uploads.github.com";
            path "repos/{owner}/{repo}/releases";
            // The token was meant for the other host. Sending it here too is a decision, and
            // the description does not compile until it is written down.
            headers { override "authorization" = "Bearer {client.token}"; }

            POST asset(release: u64, name: String, size: u64, file: Body) -> Asset {
                path "{release}/assets";
                query { name; }
                headers { "content-length" = size; }
                body file;
                // GitHub refuses a second asset of the same name, so repeating is safe.
                idempotent;
            }
        }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let archive: PathBuf = concat!(env!("CARGO_MANIFEST_DIR"), "/uploads.rs").into();
    let size = tokio::fs::metadata(&archive).await?.len();

    // A function that opens the file, not an open file: each attempt reads it from the start.
    let file = Body::repeatable(move || {
        let archive = archive.clone();
        async move { Ok::<_, io::Error>(ReaderStream::new(tokio::fs::File::open(archive).await?)) }
    })
    .content_type("text/plain");

    // The first connection breaks after the upload, the second one works.
    let server = Script::new();
    server.fail(TransportError::connect()).read_upload();
    server
        .created_json(r#"{"browser_download_url":"https://github.com/me/app/uploads.rs"}"#)
        .read_upload();

    let github = Github::new("ghp_example")
        .with_retry(Retry::standard())
        .with_transport(server.clone());

    let asset = github
        .uploads("me", "app")
        .asset(1, "uploads.rs", size, file)
        .await?;
    println!("published {}", asset.browser_download_url);

    for request in server.requests() {
        println!(
            "attempt {}: {} bytes to {}",
            request.info().number(),
            request.upload().bytes().len(),
            request.url()
        );
    }
    Ok(())
}
