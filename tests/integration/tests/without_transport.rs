//! Building a request and reading a response without sending anything.
#[tokio::test]
async fn generated_tasks_builds_and_reads_without_transport() {
    let tasks = clients::Tasks::new();
    let request = tasks.list().done(false).request().unwrap();
    assert_eq!(
        request.url().as_str(),
        "https://tasks.example.com/api/tasks?done=false"
    );
    assert_eq!(tasks.get(7).request().unwrap().url().path(), "/api/tasks/7");
    let task = tasks
        .get(7)
        .read_response(concord_api::reqwest::Response::from(
            concord_api::http::Response::new(r#"{"id":7,"title":"generated","done":false}"#),
        ))
        .await
        .unwrap();
    assert_eq!(task.id, 7);
    assert_eq!(
        tasks
            .create(clients::NewTask {
                title: "generated".into()
            })
            .request()
            .unwrap()
            .method(),
        concord_api::http::Method::POST
    );
    tasks
        .delete(7)
        .read_response(concord_api::reqwest::Response::from(
            concord_api::http::Response::new(""),
        ))
        .await
        .unwrap();
}

#[tokio::test]
async fn generated_feed_cursor_pages_run_the_shipped_pager() {
    let feed = clients::Feed::new().with_transport(concord_api::fake(|_| {
        Ok(concord_api::reqwest::Response::from(
            concord_api::http::Response::new(r#"{"data":[],"has_more":false}"#),
        ))
    }));
    assert_eq!(
        feed.by_cursor()
            .starting_after("next")
            .request()
            .unwrap()
            .url()
            .query(),
        Some("starting_after=next")
    );
    let mut pages = feed.by_cursor().pages();
    assert!(pages.try_next().await.unwrap().is_some());
    assert!(pages.try_next().await.unwrap().is_none());
}

#[tokio::test]
async fn a_pager_factory_can_take_owned_data_from_the_client_view() {
    use concord_api::page::Slot;

    concord_api::api! {
        client CursorClient(root: String) {
            base "https://pages.test";
            read concord_api::Json;
            GET list(cursor?: String) -> Vec<u32> {
                query { cursor; }
                paginate {
                    let next = (*client.root).clone();
                    move |call, page| {
                        (page.value().first() == Some(&1)).then(|| cursor.set(call, next.clone()))
                    }
                };
            }
        }
    }
    let client = CursorClient::new("next").with_transport(concord_api::fake(|request| {
        let body = match request.url().query() {
            None => "[1]",
            Some("cursor=next") => "[2]",
            query => panic!("unexpected page query {query:?}"),
        };
        Ok(concord_api::http::Response::new(body).into())
    }));
    let mut pages = client.list().pages();
    drop(client);
    assert_eq!(pages.try_next().await.unwrap(), Some(vec![1]));
    assert_eq!(pages.try_next().await.unwrap(), Some(vec![2]));
    assert_eq!(pages.try_next().await.unwrap(), None);
}

#[tokio::test]
async fn generated_riot_preserves_scopes_and_the_option_arm() {
    let riot = clients::Riot::new("key");
    let request = riot
        .matches(clients::Europe)
        .ids(clients::Puuid::from("p"))
        .start(2)
        .count(5)
        .request()
        .unwrap();
    assert_eq!(
        request.url().as_str(),
        "https://europe.api.riotgames.com/lol/match/v5/matches/by-puuid/p/ids?start=2&count=5"
    );
    assert!(request.headers()["x-riot-token"].is_sensitive());
    let response = concord_api::http::Response::builder()
        .status(404)
        .body("")
        .unwrap();
    assert!(riot
        .account(clients::Europe)
        .by_riot_id("name", "tag")
        .read_response(response.into())
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn generated_body_parts_and_files_secrets_and_head() {
    use concord_api::json;
    concord_api::api! {
        client BodyParts {
            base "https://body-parts.test";
            part search_cursor(cursor?: String) { body json { cursor; } }
            POST search(text: String, ..search_cursor) {
                body json { "query" = text; "k" = Some(cursor); }
            }
        }
    }
    let request = BodyParts::new().search("needle").request().unwrap();
    assert_eq!(
        request.body().unwrap().as_bytes().unwrap(),
        br#"{"query":"needle","k":null}"#
    );
    let files = clients::Files::new("key");
    let request = files
        .grant("client_credentials", "client", "a&b")
        .request()
        .unwrap();
    assert_eq!(
        request.body().unwrap().as_bytes().unwrap(),
        b"grant_type=client_credentials&client_id=client&client_secret=a%26b"
    );
    let response = concord_api::http::Response::builder()
        .status(404)
        .body("")
        .unwrap();
    assert!(!files
        .exists(clients::DocId::from("absent"))
        .read_response(response.into())
        .await
        .unwrap());
}
