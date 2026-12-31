crate::github::extend! {
    part preview() { headers { "x-preview" = "yes"; } }
    GET public_asset() {
        base "https://assets.test";
        headers { remove "authorization"; }
    }
    GET issue(id: u32, ..paging, ..preview) -> u32 { path "issues/{id}"; }
}
