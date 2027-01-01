concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch(code: String) { query { "x-code" = "{*code}"; } } }
}
fn main() {}
