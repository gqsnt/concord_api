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

/// A pager of the author's own.
pub struct Mine;
impl<C: Call<Value = Page>> concord_api::page::Pager<C> for Mine {
    fn next_call(&mut self, call: C, page: &Answer<Page>) -> Result<Option<C>, concord_api::Fail<C::Problem>> {
        Ok(page.value().next.as_ref().map(|_| call))
    }
}
impl<C: Call<Value = Page>> concord_api::page::Pager<C> for Box<Mine> {
    fn next_call(&mut self, call: C, page: &Answer<Page>) -> Result<Option<C>, concord_api::Fail<C::Problem>> {
        concord_api::page::Pager::next_call(&mut **self, call, page)
    }
}

concord_api::api! {
    pub client Probe {
        base "https://probe.example.test";
        read Json;
        GET list(after?: String) -> Page { query { after; } paginate Box::new(Mine); }
    }
}
fn main() {}
