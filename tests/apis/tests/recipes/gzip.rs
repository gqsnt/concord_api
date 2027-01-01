concord_api::api! {
    pub client Logs {
        base "https://logs.example.com";
        POST write(events: Vec<String>) {
            headers { "content-encoding" = "gzip"; }
            body concord_api::gzip(concord_api::json(events)?);
        }
    }
}
