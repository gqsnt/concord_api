//! Properties of generated clients: `request()` shows exactly what is sent, and nothing printed holds a
//! secret.
#![allow(clippy::unwrap_used)]
use clients::*;
use concord_api::{error, fake, http, reply, reply_with, reqwest, transport, Body, Secret};
use proptest::prelude::*;
use std::sync::{Arc, Mutex};
#[derive(Debug, PartialEq)]
struct Wire {
    method: http::Method,
    url: String,
    headers: http::HeaderMap,
    body: Option<Vec<u8>>,
}
fn wire(r: &reqwest::Request) -> Wire {
    Wire {
        method: r.method().clone(),
        url: r.url().to_string(),
        headers: r.headers().clone(),
        body: r.body().and_then(|b| b.as_bytes().map(<[u8]>::to_vec)),
    }
}
fn diagnostics(error: &(dyn std::error::Error + 'static)) -> String {
    let mut out = String::new();
    let mut error = Some(error);
    for _ in 0..32 {
        match error {
            None => return out,
            Some(e) => {
                out.push_str(&format!("{e} {e:?}"));
                error = e.source();
            }
        }
    }
    assert!(error.is_none());
    out
}
proptest! {
    #![proptest_config(ProptestConfig{failure_persistence:None,..Default::default()})]
    #[test]
    fn inspected_request_is_exactly_the_request_sent(
        puuid in ".{0,80}",secret in ".{0,80}",start in prop::option::of(any::<u32>()),count in prop::option::of(any::<u32>()),
    ){
        let sent = Arc::new(Mutex::new(Vec::new()));
        let captured = sent.clone();
        let client = Riot::new(Secret::new(secret)).with_transport(fake(move |request| {
            captured.lock().unwrap().push(wire(request));
            Ok(reply_with(
                200,
                &[("content-type", "application/json")],
                "[]",
            ))
        }));
        let call = client
            .matches(MatchRoute::Europe)
            .ids(Puuid::from(puuid.as_str()))
            .start(start)
            .count(count);
        let expected = call.request();
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let answer = rt.block_on(call.send());
        match expected {
            Ok(r) => {
                prop_assert!(answer.is_ok(), "{:?}", answer);
                assert_eq!(sent.lock().unwrap().as_slice(), &[wire(&r)]);
            }
            Err(e) => {
                prop_assert_eq!(e.kind(), error::Kind::Build);
                prop_assert_eq!(answer.unwrap_err().kind(), error::Kind::Build);
                prop_assert!(sent.lock().unwrap().is_empty());
            }
        }
    }
    #[test]
    fn clients_handles_calls_and_engine_errors_hide_secrets(
        payload in ".{0,100}",status in prop::sample::select(vec![200u16,400,401,429,500,503]),
        class in prop::sample::select(vec![error::Class::Connect,error::Class::Timeout,error::Class::Body,error::Class::Blocked,error::Class::Other]),
    ){
        let secret = format!("SECRET_BEGIN{payload}SECRET_END");
        let shared = Secret::new(secret.clone());
        let client = Riot::new(shared.clone());
        let handle = client.account(AccountRoute::Europe);
        let call = handle.me(shared.clone());
        assert!(!format!("{client:?} {handle:?} {call:?}").contains(&secret));
        let accepted = call.request().is_ok();
        let files = Files::new(shared.clone());
        assert!(
            !format!("{files:?} {:?}", files.grant("grant", "id", shared.clone())).contains(&secret)
        );
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        rt.block_on(async {
            let bad_base = client
                .clone()
                .with_base("not a base")
                .account(AccountRoute::Europe)
                .me(shared.clone())
                .send()
                .await
                .unwrap_err();
            assert_eq!(bad_base.kind(), error::Kind::Build);
            assert!(!diagnostics(&bad_base).contains(&secret));
            let failed = client
                .clone()
                .with_transport(fake(move |_| Err(transport::TransportError::new(class))))
                .account(AccountRoute::Europe)
                .me(shared.clone())
                .send()
                .await
                .unwrap_err();
            assert_eq!(
                failed.kind(),
                if accepted {
                    error::Kind::Transport
                } else {
                    error::Kind::Build
                }
            );
            assert!(!diagnostics(&failed).contains(&secret));
            let body = secret.clone();
            let response = client
                .with_transport(fake(move |_| Ok(reply(status, body.clone()))))
                .account(AccountRoute::Europe)
                .me(shared)
                .send()
                .await
                .unwrap_err();
            assert_eq!(
                response.kind(),
                if !accepted {
                    error::Kind::Build
                } else if status == 200 {
                    error::Kind::Mismatch
                } else {
                    error::Kind::Refused
                }
            );
            assert!(!diagnostics(&response).contains(&secret));
        });
    }
}
#[test]
fn every_model_client_handle_call_and_send_future_holds_contracts() {
    fn typed<T: Clone + Send + Sync + Unpin + 'static>() {}
    typed::<Tasks>();
    typed::<Riot>();
    typed::<Files>();
    typed::<Feed>();
    typed::<tasks::Call<tasks::List>>();
    typed::<tasks::Call<tasks::Create>>();
    typed::<tasks::Call<tasks::Get>>();
    typed::<tasks::Call<tasks::Delete>>();
    typed::<riot::Matches>();
    typed::<riot::Account>();
    typed::<riot::Call<riot::matches::Ids>>();
    typed::<riot::Call<riot::matches::Get>>();
    typed::<riot::Call<riot::account::ByRiotId>>();
    typed::<riot::Call<riot::account::Me>>();
    typed::<files::Call<files::Grant>>();
    typed::<files::Call<files::Exists>>();
    typed::<files::Call<files::Readme>>();
    typed::<files::Call<files::Download>>();
    typed::<files::Call<files::Upload>>();
    typed::<files::Call<files::Search>>();
    typed::<feed::Call<feed::List>>();
    typed::<feed::Call<feed::ByCursor>>();
    typed::<feed::Call<feed::Linked>>();
    fn future<T: std::future::Future + Send + 'static>(_: T) {}
    future(Tasks::new().list().send());
    future(
        Tasks::new()
            .create(NewTask {
                title: String::new(),
            })
            .send(),
    );
    future(Tasks::new().get(1u64).send());
    future(Tasks::new().delete(1u64).send());
    let riot = Riot::new("key");
    future(
        riot.matches(MatchRoute::Europe)
            .ids(Puuid::from("p"))
            .send(),
    );
    future(
        riot.matches(MatchRoute::Europe)
            .get(MatchId::from("id"))
            .send(),
    );
    future(riot.account(AccountRoute::Europe).me("key").send());
    future(
        riot.account(AccountRoute::Europe)
            .by_riot_id("name", "tag")
            .send(),
    );
    let files = Files::new("key");
    future(files.grant("g", "id", "key").send());
    future(files.exists(DocId::from("id")).send());
    future(files.readme("repo").send());
    future(files.download(FileId::from("id")).send());
    future(files.upload("name", Body::from("bytes")).send());
    future(files.search("query").send());
    future(Feed::new().list().send());
    future(Feed::new().by_cursor().send());
    future(Feed::new().linked().send());
    let mut pages = Feed::new().list().pages();
    fn borrowed<T: std::future::Future + Send>(_: T) {}
    borrowed(pages.try_next());
    future(async move { pages.try_next().await });
}
