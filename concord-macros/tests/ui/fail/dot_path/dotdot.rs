concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch() { path "records/../meta"; } }
}
fn main() {}
