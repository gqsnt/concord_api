//! Exercise emitted code with downstream lint levels and a wrapper macro.
#![deny(warnings, clippy::empty_enums, clippy::too_many_arguments)]
#![forbid(unused_mut)]

macro_rules! define {
    () => {
        concord_api::api! {
            client Api {
                base "https://example.test";
                POST wide(a: u32, b: u32, c: u32, d: u32, e: u32, f: u32, g: u32, r#type: String) {
                    query { a; b; c; d; e; f; g; r#type; }
                    body concord_api::body::json { r#type; }
                }
            }
        }
    };
}

define!();

#[test]
fn raw_inputs_use_unescaped_wire_names() {
    let request = Api::new()
        .wide(1, 2, 3, 4, 5, 6, 7, "alpha")
        .request()
        .unwrap();
    assert_eq!(
        request.url().query(),
        Some("a=1&b=2&c=3&d=4&e=5&f=6&g=7&type=alpha")
    );
    assert_eq!(
        request.body().unwrap().as_bytes().unwrap(),
        br#"{"type":"alpha"}"#
    );
}
