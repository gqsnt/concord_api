#![cfg(feature = "sign")]
//! GA regression tests for SigV4 canonicalization and origin matching.

use concord_core::http::{HeaderValue, Method};
use concord_core::reqwest::Request;
use concord_core::Base;
use concord_extras::sign::{check_origin, CanonicalPath, Credentials, SigV4, SignError};
use hmac::{Hmac, KeyInit, Mac};
use sha2::{Digest, Sha256};
use std::error::Error;

const REGION: &str = "us-east-1";
const EMPTY_DIGEST: &str = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855";
type TestResult = Result<(), Box<dyn Error>>;

fn signer() -> Result<SigV4, Box<dyn Error>> {
    Ok(SigV4::new(
        &"https://s3.test".parse()?,
        Credentials::new("EXAMPLE", "fixture-secret"),
        REGION,
        "s3",
        CanonicalPath::Preserve,
    ))
}

fn header<'a>(request: &'a Request, name: &str) -> Result<&'a str, Box<dyn Error>> {
    let value = request
        .headers()
        .get(name)
        .ok_or_else(|| format!("missing {name} header"))?;
    Ok(value.to_str()?)
}

fn hmac(key: &[u8], text: &str) -> Result<Vec<u8>, Box<dyn Error>> {
    let mut mac = Hmac::<Sha256>::new_from_slice(key)?;
    mac.update(text.as_bytes());
    Ok(mac.finalize().into_bytes().to_vec())
}

// Compute the expected authorization from literal canonical fields and the
// signer's timestamp. The paused clock keeps that timestamp fixed across calls.
fn assert_get_signature(
    request: &Request,
    query: &str,
    extra_headers: &str,
    signed_headers: &str,
) -> TestResult {
    let timestamp = header(request, "x-amz-date")?;
    let (date, _) = timestamp
        .split_once('T')
        .ok_or("invalid signing timestamp")?;
    let scope = format!("{date}/{REGION}/s3/aws4_request");
    let canonical = format!(
        "GET\n/object\n{query}\nhost:s3.test\nx-amz-content-sha256:{EMPTY_DIGEST}\n\
         x-amz-date:{timestamp}\n{extra_headers}\n{signed_headers}\n{EMPTY_DIGEST}"
    );
    let hash = hex::encode(Sha256::digest(canonical.as_bytes()));
    let text = format!("AWS4-HMAC-SHA256\n{timestamp}\n{scope}\n{hash}");
    let key = hmac(b"AWS4fixture-secret", date)?;
    let key = hmac(&key, REGION)?;
    let key = hmac(&key, "s3")?;
    let key = hmac(&key, "aws4_request")?;
    let signature = hex::encode(hmac(&key, &text)?);
    assert_eq!(
        header(request, "authorization")?,
        format!("AWS4-HMAC-SHA256 Credential=EXAMPLE/{scope}, SignedHeaders={signed_headers}, Signature={signature}")
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn sigv4_sorts_and_encodes_query_pairs_deterministically() -> TestResult {
    let signer = signer()?;
    let mut first = Request::new(
        Method::GET,
        "https://s3.test/object?z=a+b&dup=%2f&flag&dup=%2B&caf%C3%A9=%26%3d".parse()?,
    );
    let mut reordered = Request::new(
        Method::GET,
        "https://s3.test/object?dup=%2b&caf%C3%A9=%26%3D&dup=%2F&z=a%20b&flag=".parse()?,
    );
    signer.sign(&mut first, REGION)?;
    signer.sign(&mut reordered, REGION)?;

    assert_get_signature(
        &first,
        "caf%C3%A9=%26%3D&dup=%2B&dup=%2F&flag=&z=a%20b",
        "",
        "host;x-amz-content-sha256;x-amz-date",
    )?;
    assert_eq!(
        header(&first, "authorization")?,
        header(&reordered, "authorization")?
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn sigv4_hashes_empty_and_binary_payloads_stably() -> TestResult {
    const BINARY: &[u8] = b"\x00\xff\x80\r\n\x00";
    const BINARY_DIGEST: &str = "192345604f36cfa29999f86d1cb4805fa790075df3d053d566d3b9fb4d680cdc";

    let signer = signer()?;
    let sign = |body: Option<&'static [u8]>, digest| -> Result<Request, Box<dyn Error>> {
        let mut request = Request::new(Method::PUT, "https://s3.test/object".parse()?);
        *request.body_mut() = body.map(Into::into);
        signer.sign(&mut request, REGION)?;
        assert_eq!(header(&request, "x-amz-content-sha256")?, digest);
        Ok(request)
    };

    let absent = sign(None, EMPTY_DIGEST)?;
    let empty = sign(Some(b""), EMPTY_DIGEST)?;
    let binary = sign(Some(BINARY), BINARY_DIGEST)?;
    let repeated = sign(Some(BINARY), BINARY_DIGEST)?;
    assert_eq!(
        header(&absent, "authorization")?,
        header(&empty, "authorization")?
    );
    assert_eq!(
        header(&binary, "authorization")?,
        header(&repeated, "authorization")?
    );
    assert_ne!(
        header(&empty, "authorization")?,
        header(&binary, "authorization")?
    );
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn sigv4_trims_collapses_and_joins_header_values() -> TestResult {
    let signer = signer()?;
    let mut request = Request::new(Method::GET, "https://s3.test/object".parse()?);
    for value in ["  alpha\t  beta \t", "\tgamma   delta  "] {
        request
            .headers_mut()
            .append("x-amz-meta-note", HeaderValue::from_static(value));
    }
    signer.sign(&mut request, REGION)?;

    assert_get_signature(
        &request,
        "",
        "x-amz-meta-note:alpha beta,gamma delta\n",
        "host;x-amz-content-sha256;x-amz-date;x-amz-meta-note",
    )
}

#[test]
fn check_origin_matches_scheme_host_and_effective_port() -> TestResult {
    let base: Base = "https://s3.test/prefix".parse()?;
    let matching = Request::new(Method::GET, "https://s3.test:443/object".parse()?);
    check_origin(&matching, &base)?;

    for target in [
        "https://other.test/object",
        "http://s3.test:443/object",
        "https://s3.test:444/object",
    ] {
        let request = Request::new(Method::GET, target.parse()?);
        assert!(
            matches!(check_origin(&request, &base), Err(SignError::WrongOrigin)),
            "{target}"
        );
    }
    Ok(())
}
