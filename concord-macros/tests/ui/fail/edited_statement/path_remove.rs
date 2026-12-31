concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch() { remove path "records"; } }
}
fn main() {}
