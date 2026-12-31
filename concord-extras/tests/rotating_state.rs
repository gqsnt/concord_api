//! Rotating credentials and their durable state.
#![cfg(feature = "rotating")]

use std::error::Error;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use concord_api::{Retry, Secret};
use concord_extras::auth::{
    after_401, CredentialStore, RenewalError, Rotating, RotationDriver, RotationError, Stored,
    TokenPair,
};
use concord_testkit::Script;
use serde::Deserialize;
use tokio::sync::Mutex;

const LIFETIME: Duration = Duration::from_secs(60);
const TIMEOUT: Duration = Duration::from_secs(10);

concord_api::api! {
    client ResourceApi {
        base "https://resource.test";
        read concord_api::Text;
        GET resource() -> String { path "resource"; }
    }
}

concord_api::api! {
    client TokenApi {
        base "https://token.test";
        read concord_api::Json;
        POST exchange(refresh: Secret) -> Issued {
            path "token";
            body concord_api::form { "refresh_token" = refresh; }
        }
    }
}

#[derive(Deserialize)]
struct Issued {
    access: String,
    refresh: String,
}

#[derive(Clone)]
struct MemoryStore(Arc<Mutex<Stored>>);

impl CredentialStore for MemoryStore {
    async fn load(&self) -> Result<Stored, RenewalError> {
        Ok(self.0.lock().await.clone())
    }

    async fn save(&self, record: Stored) -> Result<(), RenewalError> {
        *self.0.lock().await = record;
        Ok(())
    }
}

fn client(
    resources: &Script,
    tokens: &Script,
    lifetime: Duration,
) -> Result<(ResourceApi, RotationDriver, MemoryStore), Box<dyn Error>> {
    let base = "https://resource.test".parse()?;
    let store = MemoryStore(Arc::new(Mutex::new(Stored::Ready(TokenPair::expires_in(
        "old-access",
        "old-refresh",
        lifetime,
    )))));
    let issuer = TokenApi::new()
        .with_transport(tokens.clone())
        .with_timeout(TIMEOUT);
    let (auth, driver) = Rotating::new(&base, store.clone(), move |exchange| {
        let issuer = issuer.clone();
        async move {
            let issued = issuer
                .exchange(exchange.refresh())
                .await
                .map_err(RenewalError::from_call)?;
            Ok(TokenPair::expires_in(
                issued.access,
                issued.refresh,
                LIFETIME,
            ))
        }
    });
    let api = ResourceApi::new()
        .with_transport(resources.clone())
        .with_middleware(auth)
        .with_timeout(TIMEOUT);
    Ok((api, driver, store))
}

fn issue_replacement(tokens: &Script) {
    tokens
        .answer(200)
        .read_upload()
        .body(r#"{"access":"new-access","refresh":"new-refresh"}"#);
}

fn assert_attempts(resources: &Script, expected: &[(u32, Option<&str>)]) {
    let requests = resources.requests();
    let attempts: Vec<_> = requests
        .iter()
        .map(|request| (request.info().number(), request.header("authorization")))
        .collect();
    assert_eq!(attempts, expected);
}

fn assert_old_refresh_exchanged_once(tokens: &Script) {
    let requests = tokens.requests();
    let uploads: Vec<_> = requests
        .iter()
        .map(|request| request.upload().bytes())
        .collect();
    assert_eq!(uploads, [b"refresh_token=old-refresh".as_slice()]);
}

async fn ready_pair(store: &MemoryStore) -> Result<TokenPair, Box<dyn Error>> {
    match store.load().await? {
        Stored::Ready(pair) => Ok(pair),
        Stored::Refreshing => Err(io::Error::other("expected a stored token pair").into()),
    }
}

async fn assert_replacement(store: &MemoryStore) -> Result<(), Box<dyn Error>> {
    let pair = ready_pair(store).await?;
    assert_eq!(&*pair.access().expose(), "new-access");
    assert_eq!(&*pair.refresh().expose(), "new-refresh");
    assert!(pair.expires_at().is_some());
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn sends_initial_credential_without_rotating() -> Result<(), Box<dyn Error>> {
    let resources = Script::new();
    resources.answer(200).body("ok");
    let tokens = Script::new();
    let (api, driver, store) = client(&resources, &tokens, LIFETIME)?;
    let initial_expiry = ready_pair(&store).await?.expires_at();
    let task = tokio::spawn(driver);

    assert_eq!(api.resource().await?, "ok");
    drop(api);
    task.await??;

    assert_attempts(&resources, &[(1, Some("Bearer old-access"))]);
    assert!(tokens.requests().is_empty());
    let pair = ready_pair(&store).await?;
    assert_eq!(&*pair.access().expose(), "old-access");
    assert_eq!(&*pair.refresh().expose(), "old-refresh");
    assert_eq!(pair.expires_at(), initial_expiry);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn rotates_expired_credential_before_sending() -> Result<(), Box<dyn Error>> {
    let resources = Script::new();
    resources.answer(200).body("ok");
    let tokens = Script::new();
    issue_replacement(&tokens);
    let (api, driver, store) = client(&resources, &tokens, Duration::ZERO)?;
    let task = tokio::spawn(driver);

    assert_eq!(api.resource().await?, "ok");
    assert_replacement(&store).await?;
    drop(api);
    task.await??;

    assert_old_refresh_exchanged_once(&tokens);
    assert_attempts(&resources, &[(1, Some("Bearer new-access"))]);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn rotates_after_401_and_retries_with_the_replacement() -> Result<(), Box<dyn Error>> {
    let resources = Script::new();
    resources.answer(401);
    resources.answer(200).body("ok");
    let tokens = Script::new();
    issue_replacement(&tokens);
    let (api, driver, store) = client(&resources, &tokens, LIFETIME)?;
    let api = api.with_retry(Retry::none().tries(2).when(after_401));
    let task = tokio::spawn(driver);

    assert_eq!(api.resource().await?, "ok");
    assert_replacement(&store).await?;
    drop(api);
    task.await??;

    assert_old_refresh_exchanged_once(&tokens);
    assert_attempts(
        &resources,
        &[
            (1, Some("Bearer old-access")),
            (2, Some("Bearer new-access")),
        ],
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn failed_exchange_preserves_the_refreshing_marker() -> Result<(), Box<dyn Error>> {
    let resources = Script::new();
    let tokens = Script::new();
    tokens.answer(500).read_upload();
    let (api, driver, store) = client(&resources, &tokens, Duration::ZERO)?;
    let task = tokio::spawn(driver);

    let result = api.resource().await;
    assert!(matches!(
        result
            .as_ref()
            .err()
            .and_then(|error| RotationError::find(error)),
        Some(RotationError::Renewal(RenewalError::Failed(_)))
    ));
    let next = api.resource().await;
    assert!(matches!(
        next.as_ref()
            .err()
            .and_then(|error| RotationError::find(error)),
        Some(RotationError::NeedsReauthorization)
    ));
    assert!(matches!(store.load().await?, Stored::Refreshing));
    drop(api);
    assert!(task.await?.is_err());

    assert_old_refresh_exchanged_once(&tokens);
    assert!(resources.requests().is_empty());
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn unsent_exchange_restores_the_prior_pair() -> Result<(), Box<dyn Error>> {
    let resources = Script::new();
    let tokens = Script::new();
    tokens.fail(concord_api::transport::TransportError::blocked());
    let (api, driver, store) = client(&resources, &tokens, Duration::ZERO)?;
    let task = tokio::spawn(driver);

    let result = api.resource().await;
    assert!(matches!(
        result
            .as_ref()
            .err()
            .and_then(|error| RotationError::find(error)),
        Some(RotationError::Renewal(RenewalError::NotSent(_)))
    ));
    let pair = ready_pair(&store).await?;
    assert_eq!(&*pair.access().expose(), "old-access");
    assert_eq!(&*pair.refresh().expose(), "old-refresh");
    assert_eq!(pair.expires_at(), None);
    drop(api);
    assert!(task.await?.is_err());

    assert_eq!(tokens.requests().len(), 1);
    assert!(resources.requests().is_empty());
    Ok(())
}
