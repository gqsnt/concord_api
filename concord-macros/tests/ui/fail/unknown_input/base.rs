concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch() { base missing_base; } }
}
fn main() {}
