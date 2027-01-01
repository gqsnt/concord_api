//! In-flight limits under virtual time.
#![cfg(feature = "limit")]

use concord_api::error::Class;
use concord_api::http::StatusCode;
use concord_api::reqwest::{Method, Request};
use concord_api::transport::{TransportError, TryInfo};
use concord_api::{Middleware, Next};
use concord_extras::limit::Limit;
use concord_testkit::Script;
use std::{error::Error, time::Duration};
use tokio::time::{timeout, Instant};

const RELEASE_DELAY: Duration = Duration::from_secs(2);
const TEST_DEADLINE: Duration = Duration::from_secs(10);

async fn read_status(limit: &Limit, script: &Script) -> Result<StatusCode, Box<dyn Error>> {
    let request = Request::new(Method::GET, "https://limit.test/data".parse()?);
    let response = limit
        .handle(request, TryInfo::new("get", 1), Next::to(script))
        .await?;
    let status = response.status();
    response.bytes().await?;
    Ok(status)
}

fn dispatch_times(script: &Script, start: Instant) -> Vec<Duration> {
    script
        .requests()
        .iter()
        .map(|request| request.at() - start)
        .collect()
}

#[tokio::test(start_paused = true)]
async fn queued_request_enters_as_soon_as_a_successful_body_ends() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(200).pause(RELEASE_DELAY).body("first");
    script.answer(200).pause(2 * RELEASE_DELAY).body("second");
    script.answer(200).body("queued");
    let limit = Limit::new().max_in_flight(2);
    let start = Instant::now();

    let (first, second, queued) = timeout(TEST_DEADLINE, async {
        tokio::join!(
            read_status(&limit, &script),
            read_status(&limit, &script),
            read_status(&limit, &script),
        )
    })
    .await?;

    assert_eq!(first?, StatusCode::OK);
    assert_eq!(second?, StatusCode::OK);
    assert_eq!(queued?, StatusCode::OK);
    // Both places are used immediately, and the third request waits for the first body.
    assert_eq!(
        dispatch_times(&script, start),
        [Duration::ZERO, Duration::ZERO, RELEASE_DELAY]
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn queued_request_enters_as_soon_as_a_500_body_ends() -> Result<(), Box<dyn Error>> {
    let script = Script::new();
    script.answer(500).pause(RELEASE_DELAY).body("server error");
    script.answer(200).body("queued");
    let limit = Limit::new().max_in_flight(1);
    let start = Instant::now();

    let (failed, queued) = timeout(TEST_DEADLINE, async {
        tokio::join!(biased; read_status(&limit, &script), read_status(&limit, &script))
    })
    .await?;

    assert_eq!(failed?, StatusCode::INTERNAL_SERVER_ERROR);
    assert_eq!(queued?, StatusCode::OK);
    assert_eq!(
        dispatch_times(&script, start),
        [Duration::ZERO, RELEASE_DELAY]
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn queued_request_enters_as_soon_as_a_transport_attempt_fails() -> Result<(), Box<dyn Error>>
{
    let script = Script::new();
    script.fail(TransportError::connect()).after(RELEASE_DELAY);
    script.answer(200).body("queued");
    let limit = Limit::new().max_in_flight(1);
    let start = Instant::now();

    let (failed, queued) = timeout(TEST_DEADLINE, async {
        tokio::join!(biased; read_status(&limit, &script), read_status(&limit, &script))
    })
    .await?;

    let class = failed
        .as_ref()
        .err()
        .and_then(|error| error.downcast_ref::<TransportError>())
        .map(TransportError::class);
    assert_eq!(class, Some(Class::Connect));
    assert_eq!(queued?, StatusCode::OK);
    assert_eq!(
        dispatch_times(&script, start),
        [Duration::ZERO, RELEASE_DELAY]
    );
    Ok(())
}
