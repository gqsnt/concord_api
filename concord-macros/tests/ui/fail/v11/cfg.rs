concord_api::api! {
    pub client Api {
        base "https://example.test";
        #[cfg()]
        GET missing();
        #[cfg_attr(test, allow(dead_code))]
        scope hidden {}
        #[cfg(any())]
        GET duplicate();
        #[cfg(all())]
        GET duplicate();
        GET valid();
    }
}
fn main() { let _ = Api::new().valid(); }
