crate::github::extend! {
    scope repos(owner: String, name: String) {
        path "repos/{owner}/{name}";
        headers { override "accept" = "application/vnd.test+json"; }
        GET list(..paging) -> Vec<u32> { path "issues"; }
    }
}
