concord_api::api! {
    pub client Github(token: concord_api::Secret) {
        base "https://api.test";
        headers { "authorization" = "Bearer {token}"; }
    }
}

mod uploads {
    crate::github::extend! {
        POST upload() { base "https://uploads.test"; }
    }
}
fn main() {}
