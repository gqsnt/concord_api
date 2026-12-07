//! Socket-free GA regressions for the shipped pagers.

use concord::{Error, Json};
use concord_extras::page::{by_cursor, by_link, by_next_url, by_offset};
use concord_testkit::Script;
use futures_util::TryStreamExt;
use serde::Deserialize;

#[derive(Deserialize)]
struct Page {
    items: Vec<u64>,
    next: Option<String>,
}

concord::api! {
    client Catalog {
        base "https://catalog.test";
        read Json;

        GET offsets(start?: u64, limit?: u64) -> Vec<u64> {
            path "offsets";
            query { start; limit; }
            paginate by_offset(start);
        }

        GET cursors(after?: String) -> Page {
            path "cursors";
            query { after; }
            paginate by_cursor(after, |page: &Page| {
                page.next.as_ref().filter(|cursor| !cursor.is_empty()).cloned()
            });
        }

        GET links() -> Vec<u64> {
            path "links";
            paginate by_link();
        }

        GET next_urls() -> Page {
            path "next-urls";
            paginate by_next_url(|page: &Page| page.next.clone());
        }
    }
}

fn catalog(script: &Script) -> Catalog {
    Catalog::new().with_transport(script.clone())
}

fn request_urls(script: &Script) -> Vec<String> {
    script
        .requests()
        .iter()
        .map(|request| request.url().to_string())
        .collect()
}

#[tokio::test]
async fn empty_first_page_ends_after_one_request() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body("[]");

    let mut pages = catalog(&script).offsets().pages();
    assert_eq!(pages.try_next().await?, Some(vec![]));
    assert_eq!(pages.try_next().await?, None);
    assert_eq!(request_urls(&script), ["https://catalog.test/offsets"]);
    Ok(())
}

#[tokio::test]
async fn by_cursor_follows_each_cursor_until_none_or_empty() -> Result<(), Error> {
    for terminal_page in [r#"{"items":[3]}"#, r#"{"items":[3],"next":""}"#] {
        let script = Script::new();
        script.answer(200).body(r#"{"items":[1],"next":"first"}"#);
        script.answer(200).body(r#"{"items":[2],"next":"second"}"#);
        script.answer(200).body(terminal_page);

        let pages: Vec<_> = catalog(&script)
            .cursors()
            .pages()
            .map_ok(|page| page.items)
            .try_collect()
            .await?;
        assert_eq!(pages, [vec![1], vec![2], vec![3]], "{terminal_page}");
        assert_eq!(
            request_urls(&script),
            [
                "https://catalog.test/cursors",
                "https://catalog.test/cursors?after=first",
                "https://catalog.test/cursors?after=second",
            ],
            "{terminal_page}"
        );
    }
    Ok(())
}

#[tokio::test]
async fn by_link_follows_next_and_stops_at_a_link_header_without_next() -> Result<(), Error> {
    let script = Script::new();
    script
        .answer(200)
        .header(
            "link",
            r#"</links>; rel="first", </links?page=2>; rel="next""#,
        )
        .body("[1]");
    script
        .answer(200)
        .header("link", r#"</links>; rel="prev""#)
        .body("[2]");

    let pages: Vec<_> = catalog(&script).links().pages().try_collect().await?;
    assert_eq!(pages, [vec![1], vec![2]]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/links",
            "https://catalog.test/links?page=2"
        ]
    );
    Ok(())
}

#[tokio::test]
async fn by_offset_keeps_advancing_after_full_pages_until_empty() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body("[1,2]");
    script.answer(200).body("[3,4]");
    script.answer(200).body("[]");

    let pages: Vec<_> = catalog(&script)
        .offsets()
        .start(0)
        .limit(2)
        .pages()
        .try_collect()
        .await?;
    assert_eq!(pages, [vec![1, 2], vec![3, 4], vec![]]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/offsets?start=0&limit=2",
            "https://catalog.test/offsets?start=2&limit=2",
            "https://catalog.test/offsets?start=4&limit=2",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn by_next_url_follows_the_body_url_and_stops_when_it_is_absent() -> Result<(), Error> {
    let script = Script::new();
    script
        .answer(200)
        .body(r#"{"items":[1],"next":"/returned?page=2"}"#);
    script.answer(200).body(r#"{"items":[2]}"#);

    let pages: Vec<_> = catalog(&script)
        .next_urls()
        .pages()
        .map_ok(|page| page.items)
        .try_collect()
        .await?;
    assert_eq!(pages, [vec![1], vec![2]]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/next-urls",
            "https://catalog.test/returned?page=2",
        ]
    );
    Ok(())
}
