#![allow(dead_code, unused_braces, unused_imports, unused_macros, unreachable_code, clippy::all)]
use concord_api::page::{Call, Slot};
use concord_api::{Answer, Json};
#[derive(serde::Deserialize)]
pub struct Page { pub next: Option<String> }
fn wrap<F>(f: F) -> F { f }
fn next_page<C: Call<Value = Page>>(call: C, page: &Answer<Page>) -> Option<C> { page.value().next.as_ref().map(|_| call) }
fn author_pager<C: Call<Value = Page>>(after: impl Slot<C, Value = String>) -> impl Fn(C, &Answer<Page>) -> Option<C> + Send + 'static {
    move |call, page| page.value().next.clone().map(|next| after.set(call, next))
}
macro_rules! make_pager { ($slot:expr) => { move |call, page| page.value().next.clone().map(|next| $slot.set(call, next)) }; }
macro_rules! make_empty { () => { |_, _| None }; }
macro_rules! last_page { () => { |call, page| if page.value().next.is_none() { None } else { Some(call) } }; }
macro_rules! shipped { ($slot:expr) => { concord_api::by_cursor($slot, |page: &Page| page.next.clone()) }; }
concord_api::api! {
    pub client Probe {
        base "https://probe.example.test";
        read Json;
        GET list(after?: String) -> Page { query { after; } paginate { let pager: Box<dyn concord_api::page::Pager<probe::Call<probe::List>>> = if true { Box::new(concord_api::by_cursor(after, |page: &Page| page.next.clone())) } else { Box::new(concord_api::page::Paging::from_fn(|call: probe::Call<probe::List>, page: &Answer<Page>| page.value().next.as_ref().map(|_| call))) }; pager }; }
    }
}
fn main() {}
