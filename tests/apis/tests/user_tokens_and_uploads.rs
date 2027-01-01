//! Requests that need more than a value in a field: a user token that rotates, a related
//! multipart upload, and a compressed bulk write.
#![allow(
    dead_code,
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic
)]

use concord_testkit::Script;
use std::fs;

#[path = "recipes/github_user_token.rs"]
mod rotating;

#[tokio::test]
async fn github_renews_a_users_token_and_saves_the_new_pair_first() {
    use apis::github::{Github, GithubLogin, QuotaLog};
    use concord_api::auth::{CredentialStore, RotationError, Stored, TokenPair};
    use rotating::{as_user, work_as_user, FileStore};

    let directory = std::env::temp_dir().join(format!("concord-github-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let store = FileStore(directory.join("user.json"));
    store
        .save(Stored::Ready(TokenPair::new("old-access", "r0", None)))
        .await
        .unwrap();

    let tokens = Script::new();
    tokens
        .answer(200)
        .header("content-type", "application/json")
        .body("{\"access_token\":\"a1\",\"expires_in\":28800,\"refresh_token\":\"r1\",\"token_type\":\"bearer\"}");
    let api = Script::new();
    api.answer(200)
        .header("content-type", "application/json")
        .body("{}");
    let github = Github::new("my-app/1.0", QuotaLog::default()).with_transport(api.clone());
    let login = GithubLogin::new().with_transport(tokens.clone());
    let (github, driver) = as_user(
        github,
        login,
        store.clone(),
        "Iv1.app".into(),
        "PRIVATE_SECRET".into(),
    )
    .unwrap();
    work_as_user(github, driver, store.clone()).await.unwrap();

    let exchanges = tokens.requests();
    assert_eq!(exchanges.len(), 1);
    assert_eq!(
        exchanges[0].url().as_str(),
        "https://github.com/login/oauth/access_token"
    );
    assert_eq!(exchanges[0].header("accept"), Some("application/json"));
    assert_eq!(
        exchanges[0].body().unwrap(),
        b"client_id=Iv1.app&client_secret=PRIVATE_SECRET&refresh_token=r0&grant_type=refresh_token"
    );
    let calls = api.requests();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].url().as_str(), "https://api.github.com/user");
    assert_eq!(calls[0].header("authorization"), Some("Bearer a1"));
    match store.load().await.unwrap() {
        Stored::Ready(pair) => {
            assert_eq!(&*pair.access().expose(), "a1");
            assert_eq!(&*pair.refresh().expose(), "r1");
        }
        Stored::Refreshing => panic!("the new pair was not saved"),
    }

    // A refused refresh: the call fails, the refresh token is not sent twice, and the user
    // must sign in again.
    let tokens = Script::new();
    tokens
        .answer(200)
        .header("content-type", "application/json")
        .body("{\"error\":\"bad_refresh_token\",\"error_description\":\"expired\"}");
    store
        .save(Stored::Ready(TokenPair::new("a1", "r1", None)))
        .await
        .unwrap();
    let api = Script::new();
    let github = Github::new("my-app/1.0", QuotaLog::default()).with_transport(api.clone());
    let login = GithubLogin::new().with_transport(tokens.clone());
    let (github, driver) = as_user(
        github,
        login,
        store.clone(),
        "Iv1.app".into(),
        "PRIVATE_SECRET".into(),
    )
    .unwrap();
    let driver = tokio::spawn(driver);
    let first = github.user().get().await.unwrap_err();
    assert!(RotationError::find(&first).is_some(), "{first}");
    let second = github.user().get().await.unwrap_err();
    assert!(
        matches!(
            RotationError::find(&second),
            Some(RotationError::NeedsReauthorization)
        ),
        "{second}"
    );
    drop(github);
    assert!(matches!(
        driver.await.unwrap(),
        Err(RotationError::Renewal(_))
    ));
    assert_eq!(tokens.requests().len(), 1);
    assert!(api.requests().is_empty());
    fs::remove_dir_all(&directory).unwrap();
}

#[tokio::test(start_paused = true)]
async fn drive_uploads_metadata_and_content_in_one_related_body() {
    use apis::drive::{Drive, NewFile};
    use concord_api::Body;
    let script = Script::new();
    script
        .answer(200)
        .header("content-type", "application/json")
        .body("{\"id\":\"f1\",\"name\":\"report.csv\"}");
    let drive = Drive::new("PRIVATE_TOKEN").with_transport(script.clone());
    let metadata = NewFile {
        name: Some("report.csv".into()),
        parents: vec!["folder-1".into()],
        ..Default::default()
    };
    let file = drive
        .upload(metadata, Body::new("a,b\n1,2\n", "text/csv"))
        .await
        .unwrap();
    assert_eq!(file.id, "f1");

    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(
        request.url().as_str(),
        "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart"
    );
    assert_eq!(
        request.header("authorization"),
        Some("Bearer PRIVATE_TOKEN")
    );
    let content_type = request.header("content-type").unwrap();
    let boundary = content_type
        .strip_prefix("multipart/related; type=\"application/json\"; boundary=")
        .unwrap_or_else(|| panic!("{content_type}"));
    let expected = format!(
        "--{boundary}\r\ncontent-type: application/json; charset=UTF-8\r\n\r\n\
         {{\"name\":\"report.csv\",\"parents\":[\"folder-1\"]}}\r\n\
         --{boundary}\r\ncontent-type: text/csv\r\n\r\na,b\n1,2\n\r\n--{boundary}--\r\n"
    );
    assert_eq!(
        std::str::from_utf8(request.body().unwrap()).unwrap(),
        expected
    );
}

#[tokio::test(start_paused = true)]
async fn elasticsearch_sends_the_bulk_lines_compressed_with_gzip() {
    use apis::elasticsearch::Elasticsearch;
    use concord_api::Body;
    let script = Script::new();
    script.answer(204);
    let api = Elasticsearch::new(
        "https://search.test".parse::<concord_api::Base>().unwrap(),
        "PRIVATE_API_KEY",
    )
    .with_transport(script.clone());
    api.bulk_gzip(vec![
        serde_json::json!({"index":{"_id":"42"}}),
        serde_json::json!({"title":"Dune"}),
    ])
    .send_raw()
    .await
    .unwrap();
    let requests = script.requests();
    assert_eq!(requests.len(), 1);
    let request = &requests[0];
    assert_eq!(request.url().as_str(), "https://search.test/_bulk");
    assert_eq!(request.header("content-encoding"), Some("gzip"));
    assert_eq!(request.header("content-type"), Some("application/x-ndjson"));
    let lines = Body::new(
        "{\"index\":{\"_id\":\"42\"}}\n{\"title\":\"Dune\"}\n",
        "application/x-ndjson",
    );
    let compressed = concord_api::gzip(lines).unwrap();
    assert_eq!(request.body().unwrap(), compressed.as_bytes().unwrap());
    assert_eq!(&request.body().unwrap()[..2], [0x1f, 0x8b]);
}
