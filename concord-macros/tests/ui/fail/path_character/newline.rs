concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch() { path "record\ndata"; } }
}
fn main() {}
