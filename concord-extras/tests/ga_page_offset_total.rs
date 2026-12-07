//! Socket-free GA regressions for offset and numbered pagination.

use concord::page::IntoItems;
use concord::{Error, Json};
use concord_extras::page::{by_offset_limit, by_offset_total, by_page};
use concord_testkit::Script;
use futures_util::TryStreamExt;
use serde::Deserialize;

#[derive(Deserialize)]
struct TotalPage {
    items: Vec<u64>,
    total: u64,
}

impl IntoItems for TotalPage {
    type Item = u64;

    fn into_items(self) -> Vec<Self::Item> {
        self.items
    }

    fn count(&self) -> usize {
        self.items.len()
    }
}

concord::api! {
    client Catalog {
        base "https://catalog.test";
        read Json;

        GET limited(offset?: u64, limit?: u64) -> Vec<u64> {
            path "limited";
            query { offset; limit; }
            paginate by_offset_limit(offset, limit);
        }

        GET totals(offset?: u64, limit?: u64) -> TotalPage {
            path "totals";
            query { offset; limit; }
            paginate by_offset_total(offset, |page: &TotalPage| page.total);
        }

        GET numbered(page?: u64) -> Vec<u64> {
            path "numbered";
            query { page; }
            paginate by_page(page, 1);
        }

        GET numbered_with_limit(page?: u64, limit?: u64) -> Vec<u64> {
            path "numbered";
            query { page; limit; }
            paginate by_page(page, 1).stop_on_short_page(limit, 2);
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
async fn by_offset_total_zero_yields_no_items_after_one_request() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body(r#"{"items":[],"total":0}"#);

    let mut items = catalog(&script).totals().offset(0).limit(2).pages().items();
    assert_eq!(items.try_next().await?, None);
    assert_eq!(
        request_urls(&script),
        ["https://catalog.test/totals?offset=0&limit=2"]
    );
    Ok(())
}

#[tokio::test]
async fn by_offset_total_stops_on_a_full_final_page() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body(r#"{"items":[4,1],"total":4}"#);
    script.answer(200).body(r#"{"items":[3,2],"total":4}"#);

    let items: Vec<_> = catalog(&script)
        .totals()
        .offset(0)
        .limit(2)
        .pages()
        .items()
        .try_collect()
        .await?;
    assert_eq!(items, [4, 1, 3, 2]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/totals?offset=0&limit=2",
            "https://catalog.test/totals?offset=2&limit=2",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn by_offset_total_collects_a_partial_final_page_in_order() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body(r#"{"items":[5,1],"total":5}"#);
    script.answer(200).body(r#"{"items":[4,2],"total":5}"#);
    script.answer(200).body(r#"{"items":[3],"total":5}"#);

    let items: Vec<_> = catalog(&script)
        .totals()
        .offset(0)
        .limit(2)
        .pages()
        .items()
        .try_collect()
        .await?;
    assert_eq!(items, [5, 1, 4, 2, 3]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/totals?offset=0&limit=2",
            "https://catalog.test/totals?offset=2&limit=2",
            "https://catalog.test/totals?offset=4&limit=2",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn by_offset_limit_collects_a_short_final_page_in_order() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body("[3,1]");
    script.answer(200).body("[2]");

    let items: Vec<_> = catalog(&script)
        .limited()
        .offset(0)
        .limit(2)
        .pages()
        .items()
        .try_collect()
        .await?;
    assert_eq!(items, [3, 1, 2]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/limited?offset=0&limit=2",
            "https://catalog.test/limited?offset=2&limit=2",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn by_page_increments_until_an_empty_page() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body("[3]");
    script.answer(200).body("[1]");
    script.answer(200).body("[]");

    let items: Vec<_> = catalog(&script)
        .numbered()
        .page(1)
        .pages()
        .items()
        .try_collect()
        .await?;
    assert_eq!(items, [3, 1]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/numbered?page=1",
            "https://catalog.test/numbered?page=2",
            "https://catalog.test/numbered?page=3",
        ]
    );
    Ok(())
}

#[tokio::test]
async fn by_page_with_a_short_page_rule_stops_after_the_partial_page() -> Result<(), Error> {
    let script = Script::new();
    script.answer(200).body("[3,1]");
    script.answer(200).body("[2]");

    let items: Vec<_> = catalog(&script)
        .numbered_with_limit()
        .page(1)
        .limit(2)
        .pages()
        .items()
        .try_collect()
        .await?;
    assert_eq!(items, [3, 1, 2]);
    assert_eq!(
        request_urls(&script),
        [
            "https://catalog.test/numbered?page=1&limit=2",
            "https://catalog.test/numbered?page=2&limit=2",
        ]
    );
    Ok(())
}
