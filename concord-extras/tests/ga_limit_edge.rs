//! GA regressions for limit admission under virtual time.
#![cfg(feature = "limit")]

use concord::http::StatusCode;
use concord::reqwest::{Method, Request};
use concord::transport::TryInfo;
use concord::{Middleware, Next};
use concord_extras::limit::{Bucket, Limit, Window};
use concord_testkit::Script;
use std::{error::Error, time::Duration};
use tokio::time::{advance, Instant};

async fn dispatch(limit: &Limit, script: &Script) -> Result<StatusCode, Box<dyn Error>> {
    let request = Request::new(Method::GET, "https://limit.test/data".parse()?);
    let response = limit
        .handle(request, TryInfo::new("get", 1), Next::to(script))
        .await?;
    Ok(response.status())
}

fn dispatch_times(script: &Script, start: Instant) -> Vec<Duration> {
    script
        .requests()
        .iter()
        .map(|request| request.at() - start)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn zero_and_past_retry_after_allow_immediate_dispatch() -> Result<(), Box<dyn Error>> {
    for retry_after in ["0", "Sun, 06 Nov 1994 08:49:37 GMT"] {
        let script = Script::new();
        script
            .answer(429)
            .header("date", "Mon, 07 Nov 1994 08:49:37 GMT")
            .header("retry-after", retry_after);
        script.answer(200);
        // A missing or unreadable header would take the fallback delay.
        let limit = Limit::new().without_retry_after(Duration::from_secs(10));
        let start = Instant::now();

        assert_eq!(
            dispatch(&limit, &script).await?,
            StatusCode::TOO_MANY_REQUESTS
        );
        assert_eq!(dispatch(&limit, &script).await?, StatusCode::OK);
        assert_eq!(
            dispatch_times(&script, start),
            [Duration::ZERO; 2],
            "Retry-After: {retry_after}"
        );
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn retry_after_delta_seconds_hold_dispatch() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(429).header("retry-after", "5");
    script.answer(200);
    script.answer(200);
    let limit = Limit::new();
    let start = Instant::now();

    assert_eq!(
        dispatch(&limit, &script).await?,
        StatusCode::TOO_MANY_REQUESTS
    );
    advance(Duration::from_secs(2)).await;
    assert_eq!(dispatch(&limit, &script).await?, StatusCode::OK);
    assert_eq!(dispatch(&limit, &script).await?, StatusCode::OK);
    let deadline = Duration::from_secs(5);
    assert_eq!(
        dispatch_times(&script, start),
        [Duration::ZERO, deadline, deadline]
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn rolling_bucket_paces_sequential_calls() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    for _ in 0..5 {
        script.answer(200);
    }
    let limit = Limit::new().bucket(
        Bucket::new(|_| Some("shared".into())).window(Window::rolling(2, Duration::from_secs(4))),
    );
    let start = Instant::now();

    assert_eq!(dispatch(&limit, &script).await?, StatusCode::OK);
    advance(Duration::from_secs(1)).await;
    for _ in 0..4 {
        assert_eq!(dispatch(&limit, &script).await?, StatusCode::OK);
    }
    assert_eq!(
        dispatch_times(&script, start),
        [0, 1, 4, 5, 8].map(Duration::from_secs)
    );
    Ok(())
}
