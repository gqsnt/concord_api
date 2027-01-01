//! What `Debug`, a report and a panic message leave out: the values that carry credentials.

/// What stands for a value that is not shown.
pub(crate) const HIDDEN: &str = "(hidden)";

/// Whether a header or a query parameter of this name usually carries a credential. The names
/// that are only common words, such as `code`, count too: a hidden value costs a look at the
/// request, and a shown one can stay in a log.
pub(crate) fn is_credential(name: &str) -> bool {
    const WHOLE: [&str; 17] = [
        "auth",
        "authorization",
        "code",
        "cookie",
        "cookie2",
        "jwt",
        "key",
        "pass",
        "password",
        "secret",
        "session",
        "set-cookie",
        "set-cookie2",
        "sid",
        "sig",
        "signature",
        "token",
    ];
    const END: [&str; 11] = [
        "-auth",
        "-authorization",
        "-credential",
        "-key",
        "-password",
        "-secret",
        "-session-id",
        "-signature",
        "-token",
        "apikey",
        "token",
    ];
    let name = name.to_ascii_lowercase().replace('_', "-");
    // An encoded name is not worth decoding to decide: hide its value.
    name.contains('%')
        || WHOLE.contains(&name.as_str())
        || END.iter().any(|end| name.ends_with(end))
}

/// The value of a field as text, or [`HIDDEN`].
pub(crate) fn field(name: &str, value: &[u8]) -> String {
    if is_credential(name) {
        HIDDEN.to_owned()
    } else {
        String::from_utf8_lossy(value).into_owned()
    }
}

/// A path and query, or a whole URL, without the values of its credential parameters.
pub(crate) fn target(target: &str) -> String {
    let Some((path, rest)) = target.split_once('?') else {
        return target.to_owned();
    };
    let (query, fragment) = match rest.split_once('#') {
        Some((query, fragment)) => (query, Some(fragment)),
        None => (rest, None),
    };
    let mut text = format!("{path}?");
    for (index, pair) in query.split('&').enumerate() {
        if index > 0 {
            text.push('&');
        }
        match pair.split_once('=') {
            Some((name, _)) if is_credential(name) => {
                text.push_str(name);
                text.push('=');
                text.push_str(HIDDEN);
            }
            _ => text.push_str(pair),
        }
    }
    if let Some(fragment) = fragment {
        text.push('#');
        text.push_str(fragment);
    }
    text
}

/// Fields as `Debug` shows them: `[("name", "value"), …]`.
pub(crate) fn fields<'a>(
    fields: impl Iterator<Item = (&'a str, &'a [u8])>,
) -> Vec<(&'a str, String)> {
    fields
        .map(|(name, value)| (name, field(name, value)))
        .collect()
}

/// How `Debug` names a body that it does not show.
pub(crate) struct Size(pub(crate) usize);

impl std::fmt::Debug for Size {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} bytes", self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credentials_are_known_by_the_name_that_carries_them() {
        for name in [
            "Authorization",
            "proxy-authorization",
            "Cookie",
            "set-cookie",
            "X-Api-Key",
            "api_key",
            "apikey",
            "access_token",
            "client_secret",
            "X-Amz-Signature",
            "X-Amz-Credential",
            "x-amz-security-token",
            "code",
            "%74oken",
        ] {
            assert!(is_credential(name), "{name}");
        }
        for name in [
            "page",
            "per_page",
            "content-type",
            "x-request-id",
            "q",
            "keyword",
        ] {
            assert!(!is_credential(name), "{name}");
        }
    }

    #[test]
    fn a_target_keeps_everything_but_credential_values() {
        for (sent, shown) in [
            ("/tasks", "/tasks"),
            ("/tasks?", "/tasks?"),
            ("/tasks?page=2&flag&x=", "/tasks?page=2&flag&x="),
            (
                "https://api.test/a?token=s&page=2&key=a=b#top",
                "https://api.test/a?token=(hidden)&page=2&key=(hidden)#top",
            ),
        ] {
            assert_eq!(target(sent), shown);
        }
    }
}
