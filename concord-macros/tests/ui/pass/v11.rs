#![deny(warnings)]
#![forbid(unused_mut)]
#![allow(non_upper_case_globals, non_camel_case_types)]
extern crate concord_api as http_api;
const id: u64 = 10;
struct label;

macro_rules! client {
    () => {
        http_api::api! {
            client Api(id: u64) {
                crate http_api;
                base "https://example.test/{id}";
                pub(crate) scope admin(label: String, id?: u64) {
                    query { label; id; }
                    pub(crate) POST save(id: u64, r#type?: String, label?: String) {
                        path "{id}";
                        query { r#type; }
                        body http_api::body::json { r#type; label; }
                    }
                }
            }
        }
    }
}
client!();

fn main() {
    let _ = label;
    let request = Api::new(id).admin("demo").id(1).save(2).r#type("alpha").label("beta").request().unwrap();
    assert_eq!(request.url().as_str(), "https://example.test/10/2?label=demo&id=1&type=alpha");
    assert_eq!(request.body().unwrap().as_bytes().unwrap(), br#"{"type":"alpha","label":"beta"}"#);
}

http_api::api! {
    pub client Gated {
        crate http_api;
        base "https://example.test";
        #[cfg_attr(all(), cfg(any()))]
        scope disabled {
            GET fetch(value: MissingType) { query { value; } }
        }
        #[cfg_attr(any(), cfg(any()))]
        pub(crate) GET active();
    }
}

pub async fn direct<E: gated::Endpoint>(call: gated::Call<E>) -> gated::Result<E::Value>
where E::Paging: http_api::call::AwaitWithoutPaginate {
    call.await
}
