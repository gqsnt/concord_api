//! Which rule answers a request, how often, and what is said when none does.
//!
//! Shared by the two fakes: a rule of a server always has a route, a step of a script may
//! have none, and then takes any request.

use crate::redact;
use concord_core::reqwest::Url;
use serde_json::Value;
use std::cmp::Reverse;
use std::panic::Location;

/// A request, as a rule looks at it.
pub(crate) struct Seen<'a> {
    pub(crate) method: &'a str,
    /// The path and query, as sent.
    pub(crate) target: &'a str,
    pub(crate) headers: Vec<(&'a str, &'a [u8])>,
    /// `None`: a stream, which no rule reads.
    pub(crate) body: Option<&'a [u8]>,
}

pub(crate) fn path_of(target: &str) -> &str {
    target.split_once('?').map_or(target, |(path, _)| path)
}

/// What a request must be for a rule to answer it.
#[derive(Clone, Default)]
pub(crate) struct When {
    route: Option<(String, String)>,
    headers: Vec<(String, String)>,
    query: Vec<(String, String)>,
    json: Option<Value>,
}

impl When {
    pub(crate) fn route(method: &str, path: &str) -> When {
        When {
            route: Some((method.to_owned(), path.to_owned())),
            ..When::default()
        }
    }

    pub(crate) fn header(&mut self, name: &str, value: &str) {
        self.headers.push((name.to_owned(), value.to_owned()));
    }

    pub(crate) fn query(&mut self, name: &str, value: &str) {
        self.query.push((name.to_owned(), value.to_owned()));
    }

    // This test helper documents a value that is not JSON as a programmer error.
    #[allow(clippy::panic)]
    #[track_caller]
    pub(crate) fn json(&mut self, value: impl serde::Serialize) {
        match serde_json::to_value(value) {
            Ok(value) => self.json = Some(value),
            Err(_) => panic!("concord-testkit: the value given to `with_json` is not JSON"),
        }
    }

    /// Every reason why the request is not the one, in words and without its values.
    fn misses(&self, seen: &Seen<'_>) -> Vec<String> {
        let mut misses = Vec::new();
        if let Some((method, path)) = &self.route {
            if method != seen.method {
                misses.push("another method".to_owned());
            }
            let whole = path.contains('?');
            if path_of(path) != path_of(seen.target) {
                misses.push("another path".to_owned());
            } else if whole && path != seen.target {
                misses.push("another query".to_owned());
            }
        }
        for (name, value) in &self.headers {
            let mut values = seen
                .headers
                .iter()
                .filter(|(given, _)| given.eq_ignore_ascii_case(name))
                .peekable();
            if values.peek().is_none() {
                misses.push(format!("no header `{name}`"));
            } else if !values.any(|(_, given)| *given == value.as_bytes()) {
                misses.push(format!("another value of the header `{name}`"));
            }
        }
        if !self.query.is_empty() {
            let pairs = query_pairs(seen.target);
            for (name, value) in &self.query {
                let mut values = pairs.iter().filter(|(given, _)| given == name).peekable();
                if values.peek().is_none() {
                    misses.push(format!("no query parameter `{name}`"));
                } else if !values.any(|(_, given)| given == value) {
                    misses.push(format!("another value of the query parameter `{name}`"));
                }
            }
        }
        if let Some(expected) = &self.json {
            match seen.body.map(serde_json::from_slice::<Value>) {
                None => misses.push("a body that is a stream, which is not read to match".into()),
                Some(Err(_)) => misses.push("a body that is not JSON".into()),
                Some(Ok(body)) if body != *expected => misses.push("another JSON body".into()),
                Some(Ok(_)) => {}
            }
        }
        misses
    }

    fn text(&self) -> String {
        let mut text = match &self.route {
            Some((method, path)) => format!("{method} {}", redact::target(path)),
            None => "any request".to_owned(),
        };
        for (name, value) in &self.query {
            text.push_str(&format!(
                ", query {name}={}",
                redact::field(name, value.as_bytes())
            ));
        }
        for (name, value) in &self.headers {
            text.push_str(&format!(
                ", header {name}: {}",
                redact::field(name, value.as_bytes())
            ));
        }
        if self.json.is_some() {
            text.push_str(", a JSON body");
        }
        text
    }
}

fn query_pairs(target: &str) -> Vec<(String, String)> {
    let query = target.split_once('?').map_or("", |(_, query)| query);
    // The parser of a URL decodes `+` and `%xx`, as a server does.
    Url::parse(&format!("http://testkit.invalid/?{query}")).map_or_else(
        |_| Vec::new(),
        |url| url.query_pairs().into_owned().collect(),
    )
}

/// How many requests a rule answers.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Times {
    Exactly(u32),
    Always,
}

impl Times {
    #[track_caller]
    pub(crate) fn exactly(times: u32) -> Times {
        assert!(
            times > 0,
            "concord-testkit: a rule that answers 0 times does nothing"
        );
        Times::Exactly(times)
    }
}

/// What a rule does with a request.
pub(crate) trait Action: Sized {
    /// A copy, for a rule that answers more than once.
    fn again(&self) -> Self;
    /// `answer 200`.
    fn text(&self) -> String;
}

struct Rule<A> {
    when: When,
    times: Times,
    answered: u32,
    /// `None` once it has answered for the last time.
    action: Option<A>,
    text: String,
    at: &'static Location<'static>,
}

impl<A> Rule<A> {
    fn is_live(&self) -> bool {
        self.action.is_some()
    }

    fn is_unused(&self) -> bool {
        match self.times {
            Times::Exactly(_) => self.is_live(),
            Times::Always => self.answered == 0,
        }
    }

    fn line(&self) -> String {
        format!(
            "{} -> {} ({}:{})",
            self.when.text(),
            self.text,
            self.at.file(),
            self.at.line()
        )
    }
}

/// The rules of a fake in the order they were written, and the requests that none answered.
pub(crate) struct Rules<A> {
    rules: Vec<Rule<A>>,
    /// Every rule before this one has answered for the last time.
    first: usize,
    unmatched: Vec<String>,
    one: &'static str,
    many: &'static str,
}

impl<A: Action> Rules<A> {
    /// `one` and `many` are what the messages call a rule, and several.
    pub(crate) fn new(one: &'static str, many: &'static str) -> Rules<A> {
        Rules {
            rules: Vec::new(),
            first: 0,
            unmatched: Vec::new(),
            one,
            many,
        }
    }

    pub(crate) fn push(
        &mut self,
        when: When,
        times: Times,
        action: A,
        at: &'static Location<'static>,
    ) {
        self.rules.push(Rule {
            when,
            times,
            answered: 0,
            text: action.text(),
            action: Some(action),
            at,
        });
    }

    /// The action of the first rule that takes this request; otherwise what to print. `what`
    /// names the request in the report.
    pub(crate) fn choose(&mut self, seen: &Seen<'_>, what: &str) -> Result<A, String> {
        while self.rules.get(self.first).is_some_and(|r| !r.is_live()) {
            self.first += 1;
        }
        let found = self
            .rules
            .iter_mut()
            .skip(self.first)
            .find(|rule| rule.is_live() && rule.when.misses(seen).is_empty());
        if let Some(rule) = found {
            rule.answered = rule.answered.saturating_add(1);
            let last = matches!(rule.times, Times::Exactly(times) if rule.answered >= times);
            let action = if last {
                rule.action.take()
            } else {
                rule.action.as_ref().map(Action::again)
            };
            if let Some(action) = action {
                return Ok(action);
            }
        }
        let report = self.report(seen, what);
        self.unmatched.push(what.to_owned());
        Err(report)
    }

    fn report(&self, seen: &Seen<'_>, what: &str) -> String {
        let mut report = format!("concord-testkit: no {} takes {what}", self.one);
        let spent = |rule: &&Rule<A>| !rule.is_live() && rule.when.misses(seen).is_empty();
        if let Some(rule) = self.rules.iter().rev().find(spent) {
            report.push_str(&format!(
                "\n  answered already, {}: {}",
                match rule.answered {
                    1 => "once".to_owned(),
                    n => format!("{n} times"),
                },
                rule.line()
            ));
        }
        let mut close: Vec<_> = self
            .rules
            .iter()
            .filter(|rule| rule.is_live())
            .map(|rule| (rule.when.misses(seen), rule))
            .collect();
        // Stable: rules as close as each other stay in the order they were written.
        close.sort_by_key(|(misses, rule)| {
            let path = rule.when.route.as_ref().map_or("", |(_, path)| path);
            let shared = path
                .bytes()
                .zip(seen.target.bytes())
                .take_while(|(a, b)| a == b)
                .count();
            (misses.len(), Reverse(shared))
        });
        for (misses, rule) in close.iter().take(3) {
            report.push_str(&format!(
                "\n  closest: {}\n    the request has {}",
                rule.line(),
                misses.join(", ")
            ));
        }
        if self.rules.is_empty() {
            report.push_str(&format!("\n  there is no {} at all", self.one));
        } else if close.is_empty() {
            report.push_str(&format!("\n  every {} was used", self.one));
        }
        report
    }

    pub(crate) fn unused(&self) -> usize {
        self.rules.iter().filter(|rule| rule.is_unused()).count()
    }

    /// `2 unused rules:` and a line for each; `None` when all were used.
    pub(crate) fn unused_text(&self) -> Option<String> {
        let unused = self.unused();
        if unused == 0 {
            return None;
        }
        let noun = if unused == 1 { self.one } else { self.many };
        let mut text = format!("{unused} unused {noun}:");
        for rule in self.rules.iter().filter(|rule| rule.is_unused()) {
            text.push_str(&format!("\n  {}", rule.line()));
            if let Times::Exactly(times @ 2..) = rule.times {
                text.push_str(&format!(", answered {} of {times} times", rule.answered));
            }
        }
        Some(text)
    }

    /// What a strict fake finds wrong at its end.
    pub(crate) fn fault(&self) -> Option<String> {
        let mut parts = Vec::new();
        if !self.unmatched.is_empty() {
            let (count, one) = (self.unmatched.len(), self.one);
            let noun = if count == 1 { "request" } else { "requests" };
            let mut text = format!("{count} {noun} that no {one} takes:");
            for request in &self.unmatched {
                text.push_str(&format!("\n  {request}"));
            }
            parts.push(text);
        }
        parts.extend(self.unused_text());
        (!parts.is_empty()).then(|| parts.join("\n"))
    }
}

/// Prints the report of a request that nothing takes. Under `cargo test`, it is shown with the
/// output of the test when that test fails.
// The one place where the kit prints: a fake cannot return an error to the test, and the
// client under test may drop the 599.
#[allow(clippy::print_stderr)]
pub(crate) fn print(report: &str) {
    // `eprintln!` alone reaches the captured output of a test, and it panics when standard
    // error is closed: a report that cannot be printed must not end the fake.
    let _ = std::panic::catch_unwind(|| eprintln!("{report}"));
}

/// Ends a strict fake: panics with what is wrong, unless a panic is under way already.
// Verification is the default for the original script handle and server.
#[allow(clippy::panic)]
pub(crate) fn end_strict(fault: Option<String>) {
    if let Some(fault) = fault {
        if !std::thread::panicking() {
            panic!("concord-testkit: {fault}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone)]
    struct Reply(u16);
    impl Action for Reply {
        fn again(&self) -> Self {
            self.clone()
        }
        fn text(&self) -> String {
            format!("reply {}", self.0)
        }
    }

    fn seen<'a>(method: &'a str, target: &'a str) -> Seen<'a> {
        Seen {
            method,
            target,
            headers: vec![
                ("authorization", b"Bearer s3cr3t"),
                ("x-a", b"1"),
                ("X-A", b"2"),
            ],
            body: Some(br#"{ "b": [1, 2], "a": "s3cr3t" }"#),
        }
    }

    fn rules() -> Rules<Reply> {
        Rules::new("rule", "rules")
    }

    #[test]
    fn every_condition_must_hold_and_a_miss_never_prints_a_value() {
        let seen = seen("POST", "/tasks?page=2&q=a%20b&q=c+d&token=s3cr3t");
        let mut when = When::route("POST", "/tasks");
        when.header("X-a", "2");
        when.query("page", "2");
        when.query("q", "c d");
        when.json(serde_json::json!({"a": "s3cr3t", "b": [1, 2]}));
        assert!(when.misses(&seen).is_empty());

        let mut when = When::route("PUT", "/tasks?page=3");
        when.header("authorization", "Bearer other");
        when.header("x-b", "1");
        when.query("token", "other");
        when.query("size", "1");
        when.json(serde_json::json!({"a": "other"}));
        let misses = when.misses(&seen);
        assert_eq!(
            misses,
            [
                "another method",
                "another query",
                "another value of the header `authorization`",
                "no header `x-b`",
                "another value of the query parameter `token`",
                "no query parameter `size`",
                "another JSON body",
            ]
        );
        assert!(!when.text().contains("other"), "{}", when.text());
    }

    #[test]
    fn a_rule_answers_as_often_as_it_says_in_the_order_written() {
        let mut rules = rules();
        let at = Location::caller();
        rules.push(When::route("GET", "/a"), Times::exactly(2), Reply(1), at);
        rules.push(When::route("GET", "/a"), Times::exactly(1), Reply(2), at);
        rules.push(When::route("GET", "/a"), Times::Always, Reply(3), at);
        rules.push(When::route("GET", "/b"), Times::Always, Reply(4), at);
        assert_eq!(rules.unused(), 4);
        let mut got = Vec::new();
        for _ in 0..6 {
            got.push(rules.choose(&seen("GET", "/a?x=1"), "").unwrap().0);
        }
        assert_eq!(got, [1, 1, 2, 3, 3, 3]);
        assert_eq!(rules.unused(), 1);
        assert_eq!(
            rules.fault().unwrap().lines().next(),
            Some("1 unused rule:")
        );
    }

    #[test]
    fn a_report_names_the_closest_rules_and_the_one_that_was_used_up() {
        let mut rules = rules();
        let at = Location::caller();
        let place = format!("({}:{})", at.file(), at.line());
        assert_eq!(
            rules.choose(&seen("GET", "/a"), "GET /a").err().unwrap(),
            "concord-testkit: no rule takes GET /a\n  there is no rule at all"
        );
        rules.push(
            When::route("DELETE", "/tasks/7"),
            Times::exactly(1),
            Reply(204),
            at,
        );
        rules.push(
            When::route("GET", "/users"),
            Times::exactly(1),
            Reply(200),
            at,
        );
        rules.push(
            When::route("GET", "/tasks/8"),
            Times::exactly(1),
            Reply(200),
            at,
        );
        rules.push(
            When::route("DELETE", "/tasks/8"),
            Times::exactly(3),
            Reply(204),
            at,
        );
        rules.push(
            When::route("PUT", "/z?key=k3y"),
            Times::exactly(1),
            Reply(200),
            at,
        );
        rules.choose(&seen("DELETE", "/tasks/7"), "").unwrap();
        rules.choose(&seen("DELETE", "/tasks/8"), "").unwrap();
        let what = "DELETE /tasks/7";
        assert_eq!(
            rules
                .choose(&seen("DELETE", "/tasks/7"), what)
                .err()
                .unwrap(),
            format!(
                "concord-testkit: no rule takes DELETE /tasks/7
  answered already, once: DELETE /tasks/7 -> reply 204 {place}
  closest: DELETE /tasks/8 -> reply 204 {place}
    the request has another path
  closest: GET /tasks/8 -> reply 200 {place}
    the request has another method, another path
  closest: GET /users -> reply 200 {place}
    the request has another method, another path"
            )
        );
        assert_eq!(
            rules.fault().unwrap(),
            format!(
                "2 requests that no rule takes:
  GET /a
  DELETE /tasks/7
4 unused rules:
  GET /users -> reply 200 {place}
  GET /tasks/8 -> reply 200 {place}
  DELETE /tasks/8 -> reply 204 {place}, answered 1 of 3 times
  PUT /z?key=(hidden) -> reply 200 {place}"
            )
        );
    }

    #[test]
    #[should_panic(expected = "answers 0 times")]
    fn zero_times_is_refused() {
        let _ = Times::exactly(0);
    }
}
