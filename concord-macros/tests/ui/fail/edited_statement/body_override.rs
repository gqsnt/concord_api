concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch() { override body make(); } }
}
fn main() {}
