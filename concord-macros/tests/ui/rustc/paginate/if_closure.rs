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
        GET list(after?: String, before?: String) -> Batch { query { after; before; } paginate if true { |call, page| page.value().next.as_ref().map(|_| call) } else { |call, page| page.value().next.as_ref().map(|_| call) }; }
    }
}
fn main() {  }
