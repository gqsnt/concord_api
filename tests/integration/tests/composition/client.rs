use concord_api::{
    reqwest,
    transport::{TransportError, TryInfo},
    Middleware, Next, Secret,
};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Sequence(AtomicUsize);

impl Middleware for Sequence {
    async fn handle(
        &self,
        mut request: reqwest::Request,
        info: TryInfo,
        next: Next<'_>,
    ) -> Result<reqwest::Response, TransportError> {
        let n = self.0.fetch_add(1, Ordering::SeqCst);
        request.headers_mut().insert("x-sequence", n.into());
        next.send(request, info).await
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct Problem {
    pub reason: String,
}

concord_api::api! {
    pub client Github(token?: Secret) {
        base "https://api.test";
        headers {
            "authorization" = "Bearer {token}";
            "accept" = "application/json";
        }
        query { "format" = "wide"; }
        read concord_api::Json;
        problem Problem;
        middleware Sequence(AtomicUsize::new(0));
        part paging(page?: u32) { query { page; } }
    }
}
