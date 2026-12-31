//! Three requests in any ten seconds, for every task that shares a client.
//!
//! `cargo run -p examples --example rate_limits` (no network, on a virtual clock)

use concord_api::limit::{Bucket, Limit, Window};
use concord_api::Text;
use concord_testkit::Script;
use std::time::Duration;
use tokio::time::Instant;

concord_api::api! {
    client Github {
        base "https://api.github.com";
        headers { "user-agent" = "concord-example"; }
        GET zen() -> String { path "zen"; read Text; }
    }
}

#[tokio::main(flavor = "current_thread", start_paused = true)]
async fn main() -> github::Result<()> {
    // A limit that the server states in its headers is learned instead: see `Bucket::learn`.
    let limit = Limit::new().bucket(
        Bucket::new(|_| Some("github".into())).window(Window::rolling(3, Duration::from_secs(10))),
    );

    let server = Script::new();
    for _ in 0..7 {
        server.ok_text("Keep it logically awesome.");
    }
    let github = Github::new()
        .with_middleware(limit)
        .with_transport(server.clone());

    let start = Instant::now();
    let calls: Vec<_> = (0..7).map(|_| tokio::spawn(github.zen().send())).collect();
    for call in calls {
        call.await.expect("the task ends")?;
    }

    for (index, request) in server.requests().iter().enumerate() {
        println!("request {}: after {:?}", index + 1, request.at() - start);
    }
    Ok(())
}
