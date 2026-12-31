concord_api::api! {
    pub client Api {
        base "https://example.test";
        GET first();
        GET wrong() => String;
        GET comma(),
        GET missing() -> String
        #[doc(hidden)]
        pub(crate) GET middle();
        PURGE cache();
        scope group {
            GET broken(x:);
            GET last();
        }
    }
}
fn main() {
    let c = Api::new();
    let _ = (c.first(), c.middle(), c.group().last());
}
