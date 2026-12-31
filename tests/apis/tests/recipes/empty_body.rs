concord_api::api! {
    pub client Store(token: concord_api::Secret) {
        base "https://store.example.com";
        headers { "authorization" = "Bearer {token}"; }

        /// No body, and a length all the same: the server refuses a `POST` without one.
        POST archive(id: u64) {
            path "items/{id}/archive";
            headers { "content-length" = "0"; }
        }
        /// A body that is present and holds no bytes.
        PUT touch(id: u64) {
            path "items/{id}/touched";
            body concord_api::Body::from(Vec::new());
        }
        /// A JSON body when the caller sets `options`. Otherwise the body is omitted.
        DELETE delete(id: u64, options?: DeleteOptions) {
            path "items/{id}";
            body options.as_ref().map(concord_api::json).transpose();
        }
        /// Declares a length of zero only when no configuration is supplied.
        PUT configure(id: u64, configuration?: concord_api::Body) {
            path "items/{id}/configuration";
            headers { "content-length" = configuration.is_none().then_some("0"); }
            body configuration.as_ref();
        }
    }
}

#[derive(Clone, serde::Serialize)]
pub struct DeleteOptions {
    pub grace_seconds: u32,
}

/// Send a delete with any options the caller supplied.
pub async fn remove(store: &Store, id: u64, options: Option<DeleteOptions>) -> store::Result<()> {
    store.delete(id).options(options).await
}

#[tokio::test(start_paused = true)]
async fn no_body_an_empty_body_and_an_optional_body_are_three_different_requests() {
    let script = concord_testkit::Script::new();
    for _ in 0..6 {
        script.answer(204);
    }
    let store = Store::new("PRIVATE_TOKEN").with_transport(script.clone());
    store.archive(7).await.unwrap();
    store.touch(7).await.unwrap();
    store.delete(7).await.unwrap();
    store
        .delete(7)
        .options(DeleteOptions { grace_seconds: 30 })
        .await
        .unwrap();
    remove(&store, 7, None).await.unwrap();
    remove(&store, 7, Some(DeleteOptions { grace_seconds: 5 }))
        .await
        .unwrap();

    let sent = script.requests();
    assert_eq!(sent.len(), 6);
    assert_eq!(sent[0].body(), None);
    assert_eq!(sent[0].header("content-length"), Some("0"));
    assert_eq!(sent[1].body(), Some(&b""[..]));
    assert!(!sent[1].headers().contains_key("content-type"));
    assert!(!sent[1].headers().contains_key("content-length"));
    assert_eq!(sent[2].body(), None);
    assert!(!sent[2].headers().contains_key("content-type"));
    assert!(!sent[2].headers().contains_key("content-length"));
    assert_eq!(sent[3].body(), Some(&br#"{"grace_seconds":30}"#[..]));
    assert_eq!(sent[3].header("content-type"), Some("application/json"));
    assert_eq!(sent[4].method(), "DELETE");
    assert_eq!(sent[4].body(), None);
    assert!(!sent[4].headers().contains_key("content-type"));
    assert!(!sent[4].headers().contains_key("content-length"));
    assert_eq!(sent[5].body(), Some(&br#"{"grace_seconds":5}"#[..]));
}
