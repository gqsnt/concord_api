#![allow(dead_code, unused_imports, unused_macros)]
use concord_api::page::{Call, IntoNext, Slot};
use concord_api::{Answer, Json};
use serde::Deserialize;

#[derive(Deserialize)]
pub struct Batch { more: Option<bool>, next: Option<String> }

concord_api::api! {
    pub client Probe {
        base "https://probe.example.test";
        read Json;
        GET list(after?: String, before?: String) -> Batch { query { after; before; } paginate 'pager: { if true { break 'pager move |call, page| page.value().next.clone().map(|next| after.set(call, next)); } move |call, page| page.value().next.clone().map(|next| after.set(call, next)) }; }
    }
}
fn main() {  }
