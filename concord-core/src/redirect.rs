//! Following a redirect, for a caller that asked for it.
//!
//! The rules live here once, for [`Http::follow_redirects`](crate::Http::follow_redirects) and
//! for the `with_redirects` setting of a client or a call.

use http::{header, HeaderMap, HeaderName, Method, StatusCode};
use reqwest::{Request, Response, Url};

/// What another origin may still learn about the request: what it needs to choose a
/// representation. Everything else (credentials, signatures, a description's own headers) was
/// written for the origin that the caller chose.
const KEPT_ACROSS_ORIGINS: [HeaderName; 11] = [
    header::ACCEPT,
    header::ACCEPT_ENCODING,
    header::ACCEPT_LANGUAGE,
    header::CACHE_CONTROL,
    header::IF_MATCH,
    header::IF_MODIFIED_SINCE,
    header::IF_NONE_MATCH,
    header::IF_RANGE,
    header::IF_UNMODIFIED_SINCE,
    header::RANGE,
    header::USER_AGENT,
];

/// The headers that describe a body, dropped with it.
const OF_THE_BODY: [HeaderName; 6] = [
    header::CONTENT_ENCODING,
    header::CONTENT_LANGUAGE,
    header::CONTENT_LENGTH,
    header::CONTENT_LOCATION,
    header::CONTENT_TYPE,
    header::TRANSFER_ENCODING,
];

/// What is kept of a sent request, to build the one that follows a redirect.
pub(crate) struct Followed {
    method: Method,
    url: Url,
    headers: HeaderMap,
    version: http::Version,
    /// The whole request with its body; `None` when that body can be sent only once.
    copy: Option<Request>,
}

impl Followed {
    pub(crate) fn new(request: &Request) -> Self {
        Self {
            method: request.method().clone(),
            url: request.url().clone(),
            headers: request.headers().clone(),
            version: request.version(),
            copy: request.try_clone(),
        }
    }

    /// The request that this response asks for, and whether it goes to another origin. `None`
    /// when the response is final: it is not a redirect, or it is one that is not followed.
    pub(crate) fn next(self, response: &Response) -> Option<(Request, bool)> {
        let status = response.status();
        if !matches!(status.as_u16(), 301 | 302 | 303 | 307 | 308) {
            return None;
        }
        let url = target(&self.url, response.headers())?;
        let becomes_get = match status {
            StatusCode::MOVED_PERMANENTLY | StatusCode::FOUND => self.method == Method::POST,
            StatusCode::SEE_OTHER => self.method != Method::GET && self.method != Method::HEAD,
            _ => false,
        };
        let same_origin = url.origin() == self.url.origin();
        let mut request = if becomes_get {
            let mut request = Request::new(Method::GET, url);
            *request.headers_mut() = self.headers;
            *request.version_mut() = self.version;
            for name in OF_THE_BODY {
                request.headers_mut().remove(name);
            }
            request
        } else {
            let mut request = self.copy?;
            *request.url_mut() = url;
            request
        };
        // The host of the first URL, when the caller wrote one.
        request.headers_mut().remove(header::HOST);
        if !same_origin {
            // A body, or a method that changes something, was meant for the first origin.
            if request.body().is_some()
                || (request.method() != Method::GET && request.method() != Method::HEAD)
            {
                return None;
            }
            let all = std::mem::take(request.headers_mut());
            for name in KEPT_ACROSS_ORIGINS {
                for value in all.get_all(&name).iter().filter(|v| !v.is_sensitive()) {
                    request.headers_mut().append(name.clone(), value.clone());
                }
            }
        }
        Some((request, !same_origin))
    }
}

/// Whether this client adds something of its own to every request that another origin must
/// not receive: a default header other than those that choose a representation, or cookies.
///
/// `reqwest` adds them after the request left our hands, and has no accessor for them. Its
/// `Debug` output names both, so it is read here, in memory only. An output of another form
/// counts as a client that adds something: the redirect is then not followed.
pub(crate) fn adds_its_own(client: &reqwest::Client) -> bool {
    let shown = format!("{client:?}");
    let mut parts = shown.split("default_headers: {");
    let (Some(before), Some(headers), None) = (parts.next(), parts.next(), parts.next()) else {
        return true;
    };
    before.contains("cookie_store") || !names_only_kept_headers(headers)
}

/// Reads `"name": "value", …}` as `HeaderMap` prints it. A sensitive value has no quotes.
///
/// A quote inside a value is printed after a backslash, and a backslash is printed as it is, so
/// a text with one can be read in two ways: any backslash counts as something unknown.
fn names_only_kept_headers(mut text: &str) -> bool {
    if text.starts_with('}') {
        return true;
    }
    loop {
        let Some((name, rest)) = text
            .strip_prefix('"')
            .and_then(|text| text.split_once("\": \""))
        else {
            return false;
        };
        let Some((value, rest)) = rest.split_once('"') else {
            return false;
        };
        if value.contains('\\') || !KEPT_ACROSS_ORIGINS.iter().any(|kept| kept == name) {
            return false;
        }
        match rest.strip_prefix(", ") {
            Some(next) => text = next,
            None => return rest.starts_with('}'),
        }
    }
}

/// The URL of the only `Location`, resolved against the URL that answered.
fn target(from: &Url, headers: &HeaderMap) -> Option<Url> {
    let mut locations = headers.get_all(header::LOCATION).iter();
    let location = locations.next()?.to_str().ok()?;
    if locations.next().is_some() {
        return None;
    }
    let mut url = from.join(location).ok()?;
    url.set_fragment(None);
    let usable = match url.scheme() {
        "https" => true,
        // Never from https to http: what was asked over TLS stays under TLS.
        "http" => from.scheme() == "http",
        _ => false,
    };
    (usable && url.username().is_empty() && url.password().is_none()).then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request(method: Method, url: &str, body: Option<&'static str>) -> Request {
        let mut request = Request::new(method, url.parse().unwrap());
        let mut secret = http::HeaderValue::from_static("PRIVATE_SENTINEL");
        secret.set_sensitive(true);
        for name in [
            "authorization",
            "cookie",
            "proxy-authorization",
            "x-api-key",
            "x-unmarked",
        ] {
            request
                .headers_mut()
                .insert(name, http::HeaderValue::from_static("PRIVATE_SENTINEL"));
        }
        // A marked value never crosses, whatever the name of its header.
        request
            .headers_mut()
            .insert("user-agent", http::HeaderValue::from_static("agent"));
        request.headers_mut().append("user-agent", secret);
        request
            .headers_mut()
            .insert("accept", http::HeaderValue::from_static("text/plain"));
        if let Some(body) = body {
            request
                .headers_mut()
                .insert("content-type", http::HeaderValue::from_static("text/plain"));
            *request.body_mut() = Some(body.into());
        }
        request
    }

    fn follow(request: &Request, status: u16, location: &str) -> Option<Request> {
        Followed::new(request)
            .next(&crate::reply_with(status, &[("location", location)], ""))
            .map(|(next, _)| next)
    }

    // Pins what `reqwest` prints: if it changes, no client may silently count as plain.
    #[test]
    fn a_client_that_adds_headers_of_its_own_is_recognized() {
        let with = |entries: &[(&'static str, &str, bool)]| {
            let mut headers = HeaderMap::new();
            for (name, value, sensitive) in entries {
                let mut value = http::HeaderValue::from_str(value).unwrap();
                value.set_sensitive(*sensitive);
                headers.append(*name, value);
            }
            reqwest::Client::builder()
                .default_headers(headers)
                .build()
                .unwrap()
        };
        assert!(!adds_its_own(&reqwest::Client::new()));
        let agent = reqwest::Client::builder().user_agent("a/1 (b; {c}, d)");
        assert!(!adds_its_own(&agent.build().unwrap()));
        assert!(!adds_its_own(&with(&[
            ("accept", "text/plain", false),
            ("accept", "text/html", false),
            ("accept-language", "en", false),
        ])));
        for entries in [
            &[("authorization", "Bearer x", false)][..],
            &[("x-api-key", "x", false)],
            &[("cookie", "a=b", false)],
            &[("user-agent", "secret", true)],
            &[("accept", "a\", \"b", false), ("x-own", "1", false)],
            // `http` escapes a quote, and leaves a backslash as it is.
            &[("accept", "a\\\"}", false), ("x-own", "1", false)],
            &[("accept", "a\\", false), ("x-own", "1", false)],
            &[("accept", "default_headers: {}", false)],
        ] {
            assert!(adds_its_own(&with(entries)), "{entries:?}");
        }
        for text in [
            "",
            "\"accept\"",
            "\"accept\": \"a",
            "\"accept\": \"a\";",
            "accept: a}",
        ] {
            assert!(!names_only_kept_headers(text), "{text:?}");
        }
    }

    #[test]
    fn another_origin_receives_only_the_listed_headers() {
        let first = request(Method::GET, "https://api.test/a?token=PRIVATE", None);
        for other in [
            "https://files.test/b",
            "https://api.test:8443/b",
            "//files.test/b",
        ] {
            let next = follow(&first, 302, other).unwrap();
            let mut names: Vec<_> = next.headers().keys().map(HeaderName::as_str).collect();
            names.sort_unstable();
            assert_eq!(names, ["accept", "user-agent"], "{other}");
            assert_eq!(next.headers().get_all("user-agent").iter().count(), 1);
            assert_eq!(next.url().query(), None);
            for value in next.headers().values() {
                assert_ne!(value, "PRIVATE_SENTINEL");
            }
        }
    }

    #[test]
    fn the_same_origin_keeps_the_headers_and_a_later_return_does_not_restore_them() {
        let first = request(Method::GET, "https://api.test/a", None);
        let next = follow(&first, 307, "/b?c=1#part").unwrap();
        assert_eq!(next.url().as_str(), "https://api.test/b?c=1");
        assert_eq!(
            next.headers().get("authorization").unwrap(),
            "PRIVATE_SENTINEL"
        );
        let away = follow(&next, 302, "https://files.test/").unwrap();
        let back = follow(&away, 302, "https://api.test/b").unwrap();
        assert!(back.headers().get("authorization").is_none());
        assert!(back.headers().get("cookie").is_none());
    }

    #[test]
    fn the_method_and_the_body_follow_the_status() {
        for (status, method, expected, body) in [
            (301, Method::POST, Some(Method::GET), false),
            (302, Method::POST, Some(Method::GET), false),
            (303, Method::POST, Some(Method::GET), false),
            (303, Method::PUT, Some(Method::GET), false),
            (303, Method::HEAD, Some(Method::HEAD), true),
            (302, Method::PUT, Some(Method::PUT), true),
            (307, Method::POST, Some(Method::POST), true),
            (308, Method::POST, Some(Method::POST), true),
            (300, Method::GET, None, false),
            (304, Method::GET, None, false),
            (305, Method::GET, None, false),
            (200, Method::GET, None, false),
        ] {
            let first = request(method.clone(), "https://api.test/a", Some("body"));
            let next = follow(&first, status, "/b");
            assert_eq!(
                next.as_ref().map(|next| next.method().clone()),
                expected,
                "{status} {method}"
            );
            if let Some(next) = next {
                assert_eq!(next.body().is_some(), body, "{status} {method}");
                assert_eq!(next.headers().contains_key("content-type"), body);
            }
        }
    }

    #[test]
    fn a_body_or_an_unsafe_method_never_reaches_another_origin() {
        let other = "https://files.test/";
        for status in [307, 308] {
            let post = request(Method::POST, "https://api.test/a", Some("PRIVATE"));
            assert!(follow(&post, status, other).is_none());
            let delete = request(Method::DELETE, "https://api.test/a", None);
            assert!(follow(&delete, status, other).is_none());
        }
        let post = request(Method::POST, "https://api.test/a", Some("PRIVATE"));
        let next = follow(&post, 303, other).unwrap();
        assert!(next.body().is_none());
        assert_eq!(next.method(), Method::GET);
    }

    #[test]
    fn a_one_shot_body_is_not_sent_again() {
        let mut post = request(Method::POST, "https://api.test/a", None);
        *post.body_mut() = Some(reqwest::Body::wrap_stream(futures_util::stream::iter([
            Ok::<_, std::io::Error>("body"),
        ])));
        assert!(follow(&post, 307, "/b").is_none());
        assert_eq!(follow(&post, 303, "/b").unwrap().method(), Method::GET);
    }

    #[test]
    fn an_unusable_location_is_not_followed() {
        let first = request(Method::GET, "https://api.test/a", None);
        for location in [
            "http://api.test/b",
            "ftp://api.test/b",
            "file:///etc/hosts",
            "https://user@api.test/b",
            "https://user:pass@files.test/b",
            "https://",
        ] {
            assert!(follow(&first, 302, location).is_none(), "{location}");
        }
        let response = crate::reply_with(302, &[], "");
        assert!(Followed::new(&first).next(&response).is_none());
        let response = crate::reply_with(302, &[("location", "/b"), ("location", "/c")], "");
        assert!(Followed::new(&first).next(&response).is_none());
        let plain = request(Method::GET, "http://api.test/a", None);
        assert!(follow(&plain, 302, "https://api.test/b").is_some());
        assert!(follow(&plain, 302, "http://api.test/b").is_some());
    }
}
