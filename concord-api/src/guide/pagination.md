Lists that span several responses.

How an API pages its lists is a fact about the API, so the description states it, once. Callers
then choose between one page and all of them.

```rust
use concord_api::{by_link, fake, reply_with, Json};
# #[derive(serde::Deserialize)] pub struct Issue { pub number: u64 }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;

        GET issues(owner: String, repo: String, per_page?: u32) -> Vec<Issue> {
            path "repos/{owner}/{repo}/issues";
            query { per_page; }
            paginate by_link();
        }
    }
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new().with_transport(fake(|request| {
    let next = r#"<https://api.github.com/repos/me/app/issues?page=2>; rel="next""#;
    Ok(match request.url().query() {
        Some("page=2") => reply_with(200, &[], r#"[{ "number": 1 }]"#),
        _ => reply_with(200, &[("link", next)], r#"[{ "number": 3 }, { "number": 2 }]"#),
    })
}));

// Item by item. The next page is requested when it is needed.
let mut issues = github.issues("me", "app").pages().items();
let mut numbers = Vec::new();
while let Some(issue) = issues.try_next().await? {
    numbers.push(issue.number);
}
assert_eq!(numbers, [3, 2, 1]);

// One page, on purpose.
assert_eq!(github.issues("me", "app").send().await?.len(), 2);
# Ok(())
# }
```

[`Pages`](crate::Pages) and [`Items`](crate::Items) also implement `Stream`.

A paginated call has no `.await`, so that one page is never taken for the whole list. Writing one is a
compile error that says what to write (abridged):

```text
error[E0277]: a paged call cannot be awaited directly
   |
   |     let issues = github.issues("me", "app").await?;
   |                                             ^^^^^ this endpoint declares `paginate`
   = note: use `.send().await` for one page, or `.pages()` for all pages
```

`rustc` adds a suggestion of its own at the end, to remove the `.await`. Follow the note instead.

# The shipped pagers

| Pager | The next page comes from |
|---|---|
| [`by_link()`](crate::by_link) | The `Link` header, as GitHub sends it. |
| [`by_next_url(f)`](crate::by_next_url) | A URL in the body. |
| [`by_cursor(after, f)`](crate::by_cursor) | A cursor in the body, set on the input `after`. |
| [`by_page(page, first)`](crate::by_page) | The next page number, until a page is empty. |
| [`by_page_bounds(page, f)`](crate::by_page_bounds) | The current and last page numbers in the body. |
| [`by_offset(start)`](crate::by_offset) | An offset, moved by the number of items received. |
| [`by_offset_limit(start, count)`](crate::by_offset_limit) | The same, ending on a short page. |
| [`by_offset_total(start, f)`](crate::page::by_offset_total) | The same, ending at a total in the body. |

Inside `paginate`, an input stands for its slot on the call, which the pager moves from one page
to the next. Everything else about the call is kept.

Each returns a [`Paging`](crate::page::Paging), whose methods add what else the API says. A cursor
with an explicit "more" flag, over a list type of your own:

```rust
use concord_api::{by_cursor, page::IntoItems, Json};

#[derive(serde::Deserialize)]
pub struct Batch<T> { data: Vec<T>, has_more: bool, last_id: Option<String> }

impl<T: Send> IntoItems for Batch<T> {
    type Item = T;
    fn into_items(self) -> Vec<T> { self.data }
    fn count(&self) -> usize { self.data.len() }
}

concord_api::api! {
    pub client Shop {
        base "https://shop.example.com";
        read Json;

        GET customers(limit?: u32, after?: String) -> Batch<String> {
            path "customers";
            query { limit; after; }
            paginate by_cursor(after, |page| page.last_id.clone())
                .has_more(|page| page.has_more);
        }
    }
}
# fn main() {}
```

When most lists page alike, put the inputs and the `paginate` line in a
[part](crate::guide::describing#parts-share-across-branches).

# No silent endings

A loop over pages ends early only if the API said it was over:

- A page that announces more items and gives no way to reach them is an error, not the end.
- A next page that would repeat one of the last requests of the walk is an error, not an endless
  loop: also when page A leads to B and B back to A.
- A next page on another origin is refused before anything is sent there, so a response cannot
  steer your credentials to another host.

The page that arrived is always delivered first.

For a list that you do not trust to end, [`with_max_pages`](crate::Pages::with_max_pages) and
[`with_total_timeout`](crate::Pages::with_total_timeout) make a walk that goes on too long an error.

# Gateways and checkpoints

Behind a gateway, an API still writes links to itself, and they would be refused. Name the base
that those links use, and each is requested at the same place under your own base:

```rust
use concord_api::{by_link, fake, reply_with, Json};

#[derive(Debug, PartialEq, serde::Deserialize)]
pub struct Repository { pub id: u64 }

concord_api::api! {
    pub client Github {
        base "https://api.github.com";
        headers { "user-agent" = "my-app"; }
        read Json;
        GET repos() -> Vec<Repository> { path "user/repos"; paginate by_link(); }
    }
}

# #[tokio::main(flavor = "current_thread")]
# async fn main() -> github::Result<()> {
let github = Github::new().with_base("https://gateway.example/github").with_transport(fake(|request| {
    assert_eq!(request.url().path(), "/github/user/repos");
    let next = r#"<https://api.github.com/user/repos?page=2>; rel="next""#;
    Ok(match request.url().query() {
        Some("page=2") => reply_with(200, &[], r#"[{ "id": 3 }]"#),
        _ => reply_with(200, &[("link", next)], r#"[{ "id": 1 }, { "id": 2 }]"#),
    })
}));

let mut pages = github.repos().pages().with_links_from("https://api.github.com");
assert_eq!(pages.try_next().await?, Some(vec![Repository { id: 1 }, Repository { id: 2 }]));

// Where the walk stands. Save it, and go on from there later.
use concord_api::page::Call as _; // for `at_url`
let next = pages.next_url().unwrap();
assert_eq!(next.as_str(), "https://gateway.example/github/user/repos?page=2");
assert_eq!(pages.last_page().unwrap().number(), 1);

let mut rest = github.repos().at_url(next.as_str()).pages();
assert_eq!(rest.try_next().await?, Some(vec![Repository { id: 3 }]));
# Ok(())
# }
```

# Your own rule

A closure from the call and its page to the next call is a pager too:

```rust
# use concord_api::Json;
# #[derive(serde::Deserialize)] pub struct Batch { pub next: Option<String> }
# concord_api::api! { pub client Shop { base "https://shop.example.com"; read Json;
GET orders(after?: String) -> Batch {
    query { after; }
    paginate move |call, page| page.value().next.clone().map(|next| call.after(next));
}
# } }
# fn main() {}
```
