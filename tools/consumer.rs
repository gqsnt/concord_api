//! Package smoke test with only concord-api (no defaults) and Tokio.
use concord::{fake, reply, Text};

concord::api! {
    client Health {
        base "http://service.test";
        read Text;

        GET check() -> String { path "health"; }
    }
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> health::Result<()> {
    let client = Health::new().with_transport(fake(|request| {
        assert_eq!(request.method(), "GET");
        assert_eq!(request.url().as_str(), "http://service.test/health");
        Ok(reply(200, "ready"))
    }));
    assert_eq!(client.check().await?, "ready");
    Ok(())
}
