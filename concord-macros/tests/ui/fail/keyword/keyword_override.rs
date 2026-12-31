concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch(override: String) { query { override; } } }
}
fn main() {}
