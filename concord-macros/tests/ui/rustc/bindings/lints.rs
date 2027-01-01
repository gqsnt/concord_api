#![deny(unused_variables)]
#![forbid(unused_mut)]
concord_api::api! {
    pub client Api {
        base "https://example.test";
        GET get() {
            query { "key" = { let unused = 1; let mut value = 2; value }; }
        }
    }
}
fn main() {}
