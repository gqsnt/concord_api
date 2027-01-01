concord_api::api! {
    client Workshop { base "https://workshop.test"; read Reader; GET fetch() { headers { "HOST" = "host.test"; } } }
}
fn main() {}
