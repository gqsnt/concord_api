#![allow(dead_code)]
struct Option;
struct Result;
struct Some;
struct None;
struct Ok;
struct Err;
struct String;
struct Vec;
struct Box;
mod concord_api {}
mod core {}
mod std {}

fn drop<T>(_: T) {
    panic!("the macro resolved the author's drop");
}

#[allow(unused_macros)]
macro_rules! concat {
    ($($tokens:tt)*) => {
        compile_error!("the macro resolved the author's concat");
    };
}

::concord_api::api! {
    client Shadow {
        base "https://shadow.test";
        read ::concord_api::Json;
        GET get() -> u32;
        HEAD head() -> bool { status { 204 => true } }
        POST post();
        GET page(start?: u32) -> ::std::vec::Vec<u32> {
            path "page";
            query { start; }
            paginate ::concord_api::by_offset(start);
        }
        GET stream() -> ::concord_api::ByteStream { path "stream"; read ::concord_api::read::Stream; }
    }
}

fn main() {
    ::tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(async {
            let client = Shadow::new().with_transport(::concord_api::fake(|request| {
                let response = match request.method().as_str() {
                    "HEAD" => ::concord_api::reply(204, ""),
                    "POST" => ::concord_api::reply(200, ""),
                    _ => {
                        let url = request.url();
                        if let ::core::option::Option::Some(etag) =
                            request.headers().get("if-none-match")
                        {
                            assert_eq!(etag, "tag");
                        }
                        if url.path().ends_with("/stream") {
                            ::concord_api::reply(200, "body")
                        } else if url.path().ends_with("/page") {
                            ::concord_api::reply(
                                200,
                                if url.query().is_some() { "[]" } else { "[1,2]" },
                            )
                        } else if request.headers().contains_key("if-none-match") {
                            ::concord_api::reply(304, "")
                        } else {
                            ::concord_api::reply(200, "7")
                        }
                    }
                };
                ::core::result::Result::Ok(response)
            }));

            assert_eq!(
                client.get().request().unwrap().method(),
                ::concord_api::http::Method::GET
            );
            assert!(client.get().into_request().is_ok());
            assert_eq!(client.get().await.unwrap(), 7);
            assert_eq!(
                client
                    .get()
                    .read_response(::concord_api::reply(200, "7"))
                    .await
                    .unwrap(),
                7,
            );
            assert_eq!(client.get().send_raw().await.unwrap().status(), 200);
            assert!(client
                .get()
                .send_if_none_match("tag")
                .await
                .unwrap()
                .value()
                .is_none());
            assert_eq!(
                client
                    .get()
                    .with_retry(::concord_api::Retry::none())
                    .with_timeout(::std::time::Duration::from_secs(5))
                    .with_idle_timeout(::std::time::Duration::from_secs(1))
                    .edit_request(|_| {})
                    .send_full()
                    .await
                    .unwrap()
                    .into_value(),
                7,
            );
            assert_eq!(
                client.head().request().unwrap().method(),
                ::concord_api::http::Method::HEAD
            );
            assert_eq!(
                client
                    .head()
                    .send_if_none_match("tag")
                    .await
                    .unwrap()
                    .status(),
                204
            );
            assert!(client.head().await.unwrap());
            client.post().await.unwrap();
            let mut pages = client.page().pages();
            assert_eq!(pages.try_next().await.unwrap().unwrap(), [1, 2]);
            assert!(pages.try_next().await.unwrap().unwrap().is_empty());
            assert!(pages.try_next().await.unwrap().is_none());
            let mut stream = client.stream().await.unwrap();
            assert_eq!(stream.try_next().await.unwrap().unwrap(), "body");
            assert!(stream.try_next().await.unwrap().is_none());
            let mut conditional = client
                .stream()
                .send_if_none_match("tag")
                .await
                .unwrap()
                .into_value()
                .unwrap();
            assert_eq!(conditional.try_next().await.unwrap().unwrap(), "body");
        });
}
