#![allow(dead_code, unused_imports, unused_macros)]
use concord_api::page::{Call, IntoNext, Slot};
use concord_api::{Answer, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Batch { more: Option<bool>, next: Option<String> }
fn wrapping<C: Call<Value = Vec<String>>>(from: impl Slot<C, Value = u32>, size: impl Slot<C, Value = u32>)
 -> impl Fn(C, &Answer<Vec<String>>) -> Result<Option<C>, concord_api::Fail<C::Problem>> {
    let pager = concord_api::by_offset_limit(from, size);
    move |call, page| pager(call, page)
}

concord_api::api! {
    pub client Probe {
        base "https://probe.example.test";
        read Json;
        GET list(after?: String, before?: String) -> Batch { query { after; before; } paginate |call, page| page.value().next.as_ref().map(|_| call); }
    }
}
fn main() {  }
