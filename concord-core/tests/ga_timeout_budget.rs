//! Socket-free GA regressions for the whole-call timeout budget.

use concord_core::__private::{refused_plain, Core, Draft, Idempotent, Options, Run};
use concord_core::error::Kind;
use concord_core::{Answer, Error, Retry};
use concord_testkit::Script;
use http::{Method, StatusCode};
use std::time::Duration;
use tokio::time::Instant;

const CALL_TIMEOUT: Duration = Duration::from_secs(3);
const TIMER_TICK: Duration = Duration::from_millis(1);

async fn get(script: &Script) -> Result<Answer<()>, Error> {
    let core = Core::default()
        .with_transport(script.clone())
        .with_timeout(CALL_TIMEOUT)
        .with_retry(Retry::standard().tries(2));
    let options = Options::default();
    let run = Run::start(&core, &options, "ga.timeout_budget");
    Draft::from_literal(Method::GET, "https://example.test/items")
        .prepare(
            run,
            core,
            options,
            Idempotent::ByMethod,
            |response, info| async move {
                let status = response.status();
                if !status.is_success() {
                    return Err(refused_plain(response, &info).await);
                }
                Ok(Answer::new(status, response.headers().clone().into(), ()))
            },
        )?
        .send()
        .await
}

#[tokio::test(start_paused = true)]
async fn slow_response_times_out_at_the_call_deadline() {
    let script = Script::new();
    script.answer(200).after(Duration::from_secs(30));

    let start = Instant::now();
    let result = get(&script).await;
    let elapsed = start.elapsed();

    assert!(
        matches!(&result, Err(error) if error.is_timeout() && error.tries() == 1),
        "expected a timeout on the first attempt, got {result:?}"
    );
    assert!(
        (CALL_TIMEOUT..=CALL_TIMEOUT + TIMER_TICK).contains(&elapsed),
        "expected timeout at {CALL_TIMEOUT:?}, elapsed {elapsed:?}"
    );
    assert_eq!(script.requests().len(), 1);
}

#[tokio::test(start_paused = true)]
async fn retry_after_that_exceeds_the_remaining_budget_returns_the_429() {
    let response_delay = Duration::from_millis(1500);
    let script = Script::new();
    script
        .answer(429)
        .after(response_delay)
        .header("Retry-After", "2");
    script.answer(200);

    let start = Instant::now();
    let result = get(&script).await;
    let elapsed = start.elapsed();

    assert!(
        matches!(&result, Err(error) if error.kind() == Kind::Refused
            && error.status() == Some(StatusCode::TOO_MANY_REQUESTS)
            && error.retry_after() == Some(Duration::from_secs(2))
            && error.tries() == 1),
        "expected the original 429 after one attempt, got {result:?}"
    );
    assert!(
        (response_delay..=response_delay + TIMER_TICK).contains(&elapsed),
        "expected the refusal as soon as the response arrived, elapsed {elapsed:?}"
    );
    assert_eq!(script.requests().len(), 1);
    assert_eq!(script.unused(), 1);
}

#[tokio::test(start_paused = true)]
async fn response_just_inside_the_call_deadline_succeeds() -> Result<(), Error> {
    let response_delay = CALL_TIMEOUT - Duration::from_millis(10);
    let script = Script::new();
    script.answer(200).after(response_delay);

    let start = Instant::now();
    let answer = get(&script).await?;
    let elapsed = start.elapsed();

    assert_eq!(answer.status(), StatusCode::OK);
    assert!(
        (response_delay..CALL_TIMEOUT).contains(&elapsed),
        "expected success just before {CALL_TIMEOUT:?}, elapsed {elapsed:?}"
    );
    assert_eq!(script.requests().len(), 1);
    Ok(())
}
