#![allow(dead_code)]
use concord_api::{by_offset, Json};
concord_api::api! {
    pub client Api {
        base "https://calls.test/";
        POST create();
        GET get();
        GET list(start?: u32) -> Vec<u32> {
            query { start; }
            read Json;
            paginate by_offset(start);
        }
    }
}
fn main() {
    let post = Api::new().create();
    let _ = api::Call::<api::Get> {
        __data: post.__data,
        __options: post.__options,
    };
}
