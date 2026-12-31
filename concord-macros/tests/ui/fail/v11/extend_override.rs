concord_api::api! {
    pub client Github {
        base "https://api.test";
        headers { "accept" = "application/json"; }
    }
}

mod repos {
    crate::github::extend! {
        GET get() { headers { "accept" = "text/plain"; } }
    }
}
fn main() {}
