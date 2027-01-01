//! The names that a description may use: their spelling, and those reserved in each position.
use super::*;

/// Where a name is tried. Each probe is a description with `NAME` in that position; the
/// scopes around the name and the children of its node are listed. A position that inherits takes
/// the rules of the position it names.
struct Position {
    id: &'static str,
    probe: &'static str,
    enclosing: &'static [&'static str],
    children: &'static [&'static str],
    inherits: Option<&'static str>,
}

const POSITIONS: [Position; 15] = [
    Position {
        id: "client",
        probe: r#"client NAME { base "https://a.test"; GET probe(); }"#,
        enclosing: &[],
        children: &["probe"],
        inherits: None,
    },
    Position {
        id: "client_input",
        probe: r#"client Probe(NAME: String) { base "https://a.test"; query { NAME; } GET probe(); }"#,
        enclosing: &[],
        children: &["probe"],
        inherits: None,
    },
    Position {
        id: "client_option",
        probe: r#"client Probe(NAME?: String) { base "https://a.test"; query { NAME; } GET probe(); }"#,
        enclosing: &[],
        children: &["probe"],
        inherits: None,
    },
    Position {
        id: "scope_in_client",
        probe: r#"client Probe { base "https://a.test"; scope NAME { GET probe(); } }"#,
        enclosing: &[],
        children: &[],
        inherits: None,
    },
    Position {
        id: "scope_in_scope",
        probe: r#"client Probe { base "https://a.test"; scope outer { scope NAME { GET probe(); } } }"#,
        enclosing: &["outer"],
        children: &[],
        inherits: None,
    },
    Position {
        id: "scope_input",
        probe: r#"client Probe { base "https://a.test"; scope outer(NAME: String) { query { NAME; } GET probe(); } }"#,
        enclosing: &["outer"],
        children: &["probe"],
        inherits: None,
    },
    Position {
        id: "scope_option",
        probe: r#"client Probe { base "https://a.test"; scope outer(NAME?: String) { query { NAME; } GET probe(); } }"#,
        enclosing: &["outer"],
        children: &["probe"],
        inherits: None,
    },
    Position {
        id: "endpoint_in_client",
        probe: r#"client Probe { base "https://a.test"; GET NAME(); }"#,
        enclosing: &[],
        children: &[],
        inherits: None,
    },
    Position {
        id: "endpoint_in_scope",
        probe: r#"client Probe { base "https://a.test"; scope outer { GET NAME(); } }"#,
        enclosing: &["outer"],
        children: &[],
        inherits: None,
    },
    Position {
        id: "endpoint_input",
        probe: r#"client Probe { base "https://a.test"; scope outer { GET probe(NAME: String) { query { NAME; } } } }"#,
        enclosing: &["outer"],
        children: &[],
        inherits: None,
    },
    Position {
        id: "endpoint_option",
        probe: r#"client Probe { base "https://a.test"; scope outer { GET probe(NAME?: String) { query { NAME; } } } }"#,
        enclosing: &["outer"],
        children: &[],
        inherits: None,
    },
    Position {
        id: "part",
        probe: r#"client Probe { base "https://a.test"; part NAME(shared?: String) { query { shared; } } GET probe(..NAME); }"#,
        enclosing: &[],
        children: &[],
        inherits: None,
    },
    Position {
        id: "part_input",
        probe: r#"client Probe { base "https://a.test"; part shared(NAME: String) { query { NAME; } } scope outer { GET probe(..shared); } }"#,
        enclosing: &["outer"],
        children: &[],
        inherits: Some("endpoint_input"),
    },
    Position {
        id: "part_option",
        probe: r#"client Probe { base "https://a.test"; part shared(NAME?: String) { query { NAME; } } scope outer { GET probe(..shared); } }"#,
        enclosing: &["outer"],
        children: &[],
        inherits: Some("endpoint_option"),
    },
    Position {
        id: "part_option_in_scope",
        probe: r#"client Probe { base "https://a.test"; part shared(NAME?: String) { query { NAME; } } scope outer { scope inner(..shared) { GET probe(); } } }"#,
        enclosing: &["outer", "inner"],
        children: &["probe"],
        inherits: Some("scope_option"),
    },
];

const CHILDREN: [&str; 4] = [
    "scope_in_client",
    "scope_in_scope",
    "endpoint_in_client",
    "endpoint_in_scope",
];
const INPUTS: [&str; 6] = [
    "client_input",
    "client_option",
    "scope_input",
    "scope_option",
    "endpoint_input",
    "endpoint_option",
];
const OPTIONS: [&str; 3] = ["client_option", "scope_option", "endpoint_option"];

/// How a reservation matches a name.
enum Match {
    Names(Vec<&'static str>),
    Prefix(&'static str),
    Types(Vec<String>),
    Enclosing,
    Children,
}

struct Reservation {
    id: &'static str,
    positions: Vec<&'static str>,
    matches: Match,
    accept: &'static [(&'static str, &'static str)],
    refuse: &'static [(&'static str, &'static str)],
}

/// The receivers' methods: those of every receiver, then each one's own, sorted.
fn methods(own: &[&'static str]) -> Vec<&'static str> {
    let mut all: Vec<_> = name::EVERY_RECEIVER.iter().chain(own).copied().collect();
    all.sort_unstable();
    all
}

/// The items at the root of a client's module, read from the module the macro writes.
fn root_items() -> Vec<String> {
    let file: syn::File = syn::parse2(crate::expand(
        r#"pub client Minimal { base "https://a.test"; }"#.parse().unwrap(),
    ))
    .unwrap();
    let module = file
        .items
        .iter()
        .find_map(|item| match item {
            syn::Item::Mod(module) if module.ident == "minimal" => Some(module),
            _ => None,
        })
        .unwrap();
    let mut root: Vec<String> = module
        .content
        .as_ref()
        .unwrap()
        .1
        .iter()
        .filter_map(|item| match item {
            syn::Item::Struct(item) => Some(item.ident.to_string()),
            syn::Item::Trait(item) => Some(item.ident.to_string()),
            syn::Item::Type(item) => Some(item.ident.to_string()),
            syn::Item::Enum(item) => Some(item.ident.to_string()),
            syn::Item::Mod(item) => Some(item.ident.to_string()),
            syn::Item::Const(item) => Some(item.ident.to_string()),
            syn::Item::Fn(item) => Some(item.sig.ident.to_string()),
            _ => None,
        })
        .filter(|ident| !ident.starts_with("__"))
        .collect();
    root.sort_unstable();
    root
}

fn reservations() -> Vec<Reservation> {
    let both = |a: &[&'static str], b: &[&'static str]| a.iter().chain(b).copied().collect();
    vec![
        Reservation {
            id: "keywords",
            positions: POSITIONS
                .iter()
                .filter(|p| p.id != "client" && p.inherits.is_none())
                .map(|p| p.id)
                .collect(),
            matches: Match::Names(name::KEYWORDS.to_vec()),
            accept: &[
                ("endpoint_input", "kind"),
                ("endpoint_input", "r#type"),
                ("scope_in_client", "matches"),
            ],
            refuse: &[
                ("endpoint_input", "type"),
                ("scope_in_client", "match"),
                ("part", "self"),
                ("part_option", "loop"),
            ],
        },
        Reservation {
            id: "client_owner",
            positions: both(&INPUTS, &["scope_in_client", "scope_in_scope"]),
            matches: Match::Names(vec!["client"]),
            accept: &[("endpoint_in_client", "client"), ("part", "client")],
            refuse: &[
                ("endpoint_input", "client"),
                ("scope_in_client", "client"),
                ("part_input", "client"),
            ],
        },
        Reservation {
            id: "enclosing_scopes",
            positions: vec![
                "scope_input",
                "scope_option",
                "endpoint_input",
                "endpoint_option",
                "scope_in_scope",
            ],
            matches: Match::Enclosing,
            accept: &[("endpoint_in_scope", "outer"), ("scope_in_client", "outer")],
            refuse: &[
                ("endpoint_input", "outer"),
                ("scope_input", "outer"),
                ("scope_in_scope", "outer"),
                ("part_option", "outer"),
                ("part_option_in_scope", "inner"),
            ],
        },
        Reservation {
            id: "client_methods",
            positions: vec!["scope_in_client", "endpoint_in_client", "client_option"],
            matches: Match::Names(methods(&name::CLIENT_METHODS)),
            accept: &[("endpoint_in_scope", "new"), ("client_input", "new")],
            refuse: &[("endpoint_in_client", "new"), ("client_option", "clone")],
        },
        Reservation {
            id: "handle_methods",
            positions: vec!["scope_in_scope", "endpoint_in_scope", "scope_option"],
            matches: Match::Names(methods(&name::HANDLE_METHODS)),
            accept: &[("scope_input", "call")],
            refuse: &[
                ("endpoint_in_scope", "call"),
                ("scope_option", "clone"),
                ("part_option_in_scope", "call"),
            ],
        },
        Reservation {
            id: "call_methods",
            positions: vec!["endpoint_option"],
            matches: Match::Names(methods(&name::CALL_METHODS)),
            accept: &[
                ("endpoint_input", "send"),
                ("endpoint_in_scope", "pages"),
                ("part_input", "send"),
            ],
            refuse: &[
                ("endpoint_option", "send"),
                ("endpoint_option", "at_url"),
                ("part_option", "send"),
            ],
        },
        Reservation {
            id: "settings",
            positions: both(&CHILDREN, &OPTIONS),
            matches: Match::Prefix(name::SETTER_PREFIX),
            accept: &[
                ("endpoint_input", "with_tag"),
                ("client_input", "with_tag"),
                ("part", "with_tag"),
            ],
            refuse: &[
                ("endpoint_option", "with_tag"),
                ("endpoint_in_client", "with_tag"),
                ("scope_in_scope", "with_tag"),
                ("part_option", "with_tag"),
            ],
        },
        Reservation {
            id: "root_items",
            positions: vec!["scope_in_client", "endpoint_in_client"],
            matches: Match::Types(root_items()),
            accept: &[("endpoint_in_scope", "retry"), ("scope_in_scope", "error")],
            refuse: &[
                ("endpoint_in_client", "retry"),
                ("scope_in_client", "endpoint"),
                ("endpoint_in_client", "result"),
            ],
        },
        Reservation {
            id: "children",
            positions: vec!["client_option", "scope_option"],
            matches: Match::Children,
            accept: &[("client_input", "probe"), ("endpoint_option", "probe")],
            refuse: &[
                ("client_option", "probe"),
                ("scope_option", "probe"),
                ("part_option_in_scope", "probe"),
            ],
        },
    ]
}

/// Examples in their positions: those to accept, then those to refuse.
type Examples = (
    &'static [(&'static str, &'static str)],
    &'static [(&'static str, &'static str)],
);

const NAME_EXAMPLES: Examples = (
    &[
        ("endpoint_input", "by_puuid"),
        ("endpoint_input", "r#ok"),
        ("scope_in_client", "v2"),
        ("endpoint_in_scope", "get_sha256sum"),
        ("part", "lol_filter"),
    ],
    &[
        ("endpoint_input", "a__b"),
        ("endpoint_input", "tail_"),
        ("endpoint_input", "_x"),
        ("scope_in_client", "Get"),
        ("endpoint_in_client", "getMany"),
    ],
);

const CLIENT_EXAMPLES: Examples = (
    &[
        ("client", "Riot"),
        ("client", "GitHub"),
        ("client", "V2Api"),
        ("client", "Types"),
    ],
    &[
        ("client", "riot"),
        ("client", "Git_Hub"),
        ("client", "Self"),
        ("client", "Type"),
        ("client", "Mod"),
    ],
);

/// Whole descriptions: rules between several names, which no single position shows.
const COLLISIONS: [(&str, &str, &str); 4] = [
    (
        "sibling_types",
        r#"client Probe { base "https://a.test"; scope one2 { GET probe(); } scope one_3 { GET probe(); } }"#,
        r#"client Probe { base "https://a.test"; scope one2 { GET probe(); } scope one_2 { GET probe(); } }"#,
    ),
    (
        "duplicate_children",
        r#"client Probe { base "https://a.test"; GET probe(); scope inner { GET probe(); } }"#,
        r#"client Probe { base "https://a.test"; GET probe(); POST probe(); }"#,
    ),
    (
        "duplicate_inputs",
        r#"client Probe { base "https://a.test"; part p(a?: String) { query { a; } } GET probe(b: String, ..p) { query { b; } } }"#,
        r#"client Probe { base "https://a.test"; part p(a?: String) { query { a; } } GET probe(a: String, ..p) { query { a; } } }"#,
    ),
    (
        "repeated_spread",
        r#"client Probe { base "https://a.test"; part p() {} part q() {} GET probe(..p, ..q); }"#,
        r#"client Probe { base "https://a.test"; part p() {} GET probe(..p, ..p); }"#,
    ),
];

/// The macro's verdict on a whole description: accepted when it reports nothing.
fn accepted_whole(source: &str) -> bool {
    let Ok(tokens) = source.parse::<proc_macro2::TokenStream>() else {
        return false;
    };
    let mut parsed = parse::parse(tokens);
    if let Some(client) = &parsed.client {
        name::check(client, &mut parsed.diagnostics);
        crate::write::check_client_type_names(client, &mut parsed.diagnostics);
        let model = resolve::resolve(client, &mut parsed.diagnostics);
        check::check(client, &model, &mut parsed.diagnostics);
    } else {
        return false;
    }
    parsed.diagnostics.is_empty()
}

fn probe(position: &Position, name: &str) -> String {
    position.probe.replace("NAME", name)
}

fn position(id: &str) -> &'static Position {
    POSITIONS.iter().find(|p| p.id == id).unwrap()
}

/// Checks one name through the whole macro as well as through its checks alone.
fn verdict(id: &str, name: &str, accepted: bool) {
    let source = probe(position(id), name);
    let expanded = crate::expand(source.parse().unwrap()).to_string();
    assert_eq!(
        !expanded.contains("compile_error"),
        accepted,
        "{id}: `{name}`"
    );
    assert_eq!(accepted_whole(&source), accepted, "{id}: `{name}`");
}

#[test]
fn names_are_spelled_and_reserved_as_documented() {
    let reservations = reservations();
    let examples = reservations
        .iter()
        .map(|r| (r.accept, r.refuse))
        .chain([NAME_EXAMPLES, CLIENT_EXAMPLES]);
    for (accept, refuse) in examples {
        for (id, name) in accept {
            verdict(id, name, true);
        }
        for (id, name) in refuse {
            verdict(id, name, false);
        }
    }
}

#[test]
fn every_reserved_name_is_refused_in_each_of_its_positions() {
    for reservation in reservations() {
        for place in &POSITIONS {
            let rules = place.inherits.unwrap_or(place.id);
            if !reservation.positions.contains(&rules) {
                continue;
            }
            let names: Vec<String> = match &reservation.matches {
                Match::Names(names) => names.iter().map(|&name| name.into()).collect(),
                Match::Prefix(prefix) => vec![format!("{prefix}anything")],
                Match::Types(types) => types.iter().map(|ty| name::module_name(ty)).collect(),
                Match::Enclosing => place.enclosing.iter().map(|&name| name.into()).collect(),
                Match::Children => place.children.iter().map(|&name| name.into()).collect(),
            };
            for name in names {
                let source = probe(place, &name);
                assert!(
                    !accepted_whole(&source),
                    "{} in {}: `{name}`",
                    reservation.id,
                    place.id
                );
            }
        }
    }
}

#[test]
fn names_that_collide_with_each_other_are_refused() {
    for (what, accept, refuse) in COLLISIONS {
        assert!(accepted_whole(accept), "{what}");
        assert!(!accepted_whole(refuse), "{what}");
    }
}
