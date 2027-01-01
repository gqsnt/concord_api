concord_api::api! {
    pub client Archives(token: concord_api::Secret) {
        base "https://api.example.com";
        headers { "authorization" = "Bearer {token}"; }
        GET download(id: u64) { path "archives/{id}"; }
    }
}
concord_api::api! {
    pub client Downloads(origin: concord_api::Base) {
        base origin;
        GET fetch() -> concord_api::ByteStream { read concord_api::read::Stream; }
    }
}

/// `downloads` makes the client of the chosen host: `Downloads::new` in a program, and
/// a client with a test transport in a test.
async fn download(
    api: &Archives,
    id: u64,
    downloads: impl FnOnce(concord_api::Base) -> Downloads,
) -> Result<concord_api::ByteStream, Box<dyn std::error::Error + Send + Sync>> {
    let response = api.download(id).send_raw().await?;
    if response.status() != concord_api::http::StatusCode::FOUND {
        return Err("the archive did not return its documented 302".into());
    }
    let location = response
        .headers()
        .get("location")
        .ok_or("the download Location is missing")?
        .to_str()?
        .to_owned();
    let url = concord_api::reqwest::Url::parse(&location)?;
    if url.scheme() != "https"
        || url.port_or_known_default() != Some(443)
        || !url
            .host_str()
            .is_some_and(|host| host.ends_with(".downloads.example.com"))
    {
        return Err("the download host is not allowed".into());
    }
    let origin: concord_api::Base = url.origin().ascii_serialization().parse()?;
    drop(response);
    let downloads = downloads(origin);
    Ok(concord_api::transfer::at(downloads.fetch(), &location)?.await?)
}

#[tokio::test(start_paused = true)]
async fn download_recipe_refuses_undocumented_or_untrusted_redirects() {
    for (status, location, expected) in [
        (200, None, "the archive did not return its documented 302"),
        (302, None, "the download Location is missing"),
        (302, Some("/relative"), "relative URL without a base"),
        (
            302,
            Some("https://internal.test/file"),
            "the download host is not allowed",
        ),
        (
            302,
            Some("https://downloads.example.com/file"),
            "the download host is not allowed",
        ),
        (
            302,
            Some("http://bucket.downloads.example.com/file"),
            "the download host is not allowed",
        ),
        (
            302,
            Some("https://bucket.downloads.example.com:444/file"),
            "the download host is not allowed",
        ),
    ] {
        let script = concord_testkit::Script::new();
        let answer = script.answer(status);
        if let Some(location) = location {
            answer.header("location", location);
        } else {
            drop(answer);
        }
        let api = Archives::new("PRIVATE_API_KEY").with_transport(script.clone());
        // Each case is refused before the second client is made.
        let error = download(&api, 7, Downloads::new).await.unwrap_err();
        assert_eq!(error.to_string(), expected);
        let requests = script.requests();
        assert_eq!(requests.len(), 1);
        assert_eq!(
            requests[0].url().as_str(),
            "https://api.example.com/archives/7"
        );
        assert_eq!(requests[0].info().number(), 1);
    }
}

#[tokio::test(start_paused = true)]
async fn download_recipe_follows_the_location_through_the_transport_it_is_given() {
    let script = concord_testkit::Script::new();
    script.answer(302).header(
        "location",
        "https://eu.downloads.example.com/archives/7?sig=a%2Fb",
    );
    script.answer(200).body("the ").body("archive");
    let archives = Archives::new("PRIVATE_API_KEY").with_transport(script.clone());

    let mut archive = download(&archives, 7, |origin| {
        Downloads::new(origin).with_transport(script.clone())
    })
    .await
    .unwrap();
    let mut bytes = Vec::new();
    while let Some(chunk) = archive.try_next().await.unwrap() {
        bytes.extend_from_slice(&chunk);
    }
    assert_eq!(bytes, b"the archive");

    let sent = script.requests();
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].url().as_str(), "https://api.example.com/archives/7");
    assert_eq!(
        sent[0].header("authorization"),
        Some("Bearer PRIVATE_API_KEY")
    );
    assert_eq!(
        sent[1].url().as_str(),
        "https://eu.downloads.example.com/archives/7?sig=a%2Fb"
    );
    assert!(!sent[1].headers().contains_key("authorization"));
    assert_eq!(sent[1].info().endpoint(), "downloads.fetch");
    assert_eq!(script.unused(), 0);
}
