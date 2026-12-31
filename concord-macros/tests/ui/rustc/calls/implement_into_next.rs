#![allow(dead_code)]
// Only Concord's two pager results implement `IntoNext`, each for its own call.
concord_api::api! {
    pub client Api {
        base "https://calls.test/";
        GET get();
    }
}
struct LocalError;
type Generated = api::Call<api::Get>;
impl concord_api::page::IntoNext<Generated> for Result<Option<Generated>, LocalError> {
    fn into_next(self) -> Result<Option<Generated>, concord_api::Fail<()>> {
        self.map_err(|_| concord_api::mismatch("pager failure"))
    }
}
fn main() {}
