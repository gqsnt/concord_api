concord_api::api! { client C { base "https://span.test"; read concord_api::Json;
GET get() -> u32 { paginate again; }
} }
fn again(_:c::Call<c::Get>,_:&concord_api::Answer<u32>)->Option<c::Call<c::Get>>{None}
fn caller(){ let _=C::new().get().pages().items(); }
fn main() {}
