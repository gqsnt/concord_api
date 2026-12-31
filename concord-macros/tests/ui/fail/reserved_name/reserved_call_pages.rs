concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch(pages?: String) { query { pages; } } }
}
fn main() {}
