concord_api::api! { client C { base "https://span.test"; GET get(); } }
fn main() {
    let _ = C::new().with_retry(concord_api::Retry::<u32>::none());
    let _ = C::new().get().with_retry(concord_api::Retry::<u32>::none());
}
