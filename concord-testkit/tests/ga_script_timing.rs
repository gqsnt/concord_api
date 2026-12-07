//! GA integration coverage for concurrent, socket-free scripted responses.

use std::cell::RefCell;
use std::error::Error;
use std::time::Duration;

use concord_core::reqwest::{Request, Url};
use concord_core::transport::{Transport, TryInfo};
use concord_testkit::Script;
use http::{HeaderValue, Method, StatusCode};
use tokio::time::Instant;

#[tokio::test(start_paused = true)]
async fn concurrent_answers_resolve_at_their_scripted_delays() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    let slow = Duration::from_millis(300);
    let fast = Duration::from_millis(100);
    let middle = Duration::from_millis(200);
    let slow_uri = "https://api.test/items/slow";
    let fast_uri = "https://api.test/items/fast?tag=a%2Fb";
    let middle_uri = "https://api.test/items/middle";

    // Queue answers in the order join! first polls the callers.
    script.answer(200).after(slow).header("x-answer", "slow");
    script.answer(202).after(fast).header("x-answer", "fast");
    script
        .answer(404)
        .after(middle)
        .header("x-answer", "middle");

    let start = Instant::now();
    let completions = RefCell::new(Vec::new());
    let send = async |uri| -> Result<_, Box<dyn Error>> {
        let request = Request::new(Method::GET, Url::parse(uri)?);
        let response = script.send(request, TryInfo::new("items.get", 1)).await?;
        completions.borrow_mut().push((uri, start.elapsed()));
        Ok(response)
    };

    let (slow_response, fast_response, middle_response) =
        tokio::join!(send(slow_uri), send(fast_uri), send(middle_uri));

    assert_eq!(
        completions.into_inner(),
        [(fast_uri, fast), (middle_uri, middle), (slow_uri, slow)]
    );
    for (response, status, header) in [
        (slow_response?, StatusCode::OK, "slow"),
        (fast_response?, StatusCode::ACCEPTED, "fast"),
        (middle_response?, StatusCode::NOT_FOUND, "middle"),
    ] {
        assert_eq!(response.status(), status);
        assert_eq!(
            response.headers().get("x-answer"),
            Some(&HeaderValue::from_static(header))
        );
    }

    let requests = script.requests();
    assert_eq!(requests.len(), 3);
    let uris: Vec<_> = requests
        .iter()
        .map(|request| request.url().as_str())
        .collect();
    assert_eq!(uris, [slow_uri, fast_uri, middle_uri]);
    assert!(requests.iter().all(|request| request.at() == start));
    Ok(())
}
