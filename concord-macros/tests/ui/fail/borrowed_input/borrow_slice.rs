concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch(label: &[u8]) { query { label; } } }
}
fn main() {}
