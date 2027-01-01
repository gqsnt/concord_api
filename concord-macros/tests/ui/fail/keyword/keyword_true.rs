concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch(true: String) { query { true; } } }
}
fn main() {}
