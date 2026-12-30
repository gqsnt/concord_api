//! The Rust that the macro writes.
use crate::pipeline_tests::{client_source, snapshot};
use std::{fs, path::PathBuf};

fn package() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

fn description(source: &str) -> proc_macro2::TokenStream {
    let file = syn::parse_file(source).unwrap();
    file.items
        .into_iter()
        .find_map(|item| match item {
            syn::Item::Macro(item) if item.mac.path.segments.last().unwrap().ident == "api" => {
                Some(item.mac.tokens)
            }
            _ => None,
        })
        .unwrap()
}

#[test]
fn an_expansion_is_readable_and_stable() {
    let expanded = crate::expand(description(&client_source("tasks")));
    let text = prettyplease::unparse(&syn::parse2(expanded).unwrap());
    let file = package().join("tests/descriptions/clients/tasks.expanded.rs");
    snapshot(&file, &text);
}

#[test]
fn descriptions_expand_to_rust() {
    for entry in fs::read_dir(package().join("tests/descriptions")).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|extension| extension != "api") {
            continue;
        }
        let expanded = crate::expand(description(&fs::read_to_string(&path).unwrap()));
        assert!(
            !expanded.to_string().contains("compile_error"),
            "{}",
            path.display()
        );
        syn::parse2::<syn::File>(expanded)
            .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    }
}

#[test]
fn retry_alias_reserves_its_generated_type_namespace() {
    for (kind, name) in [("GET", "retry"), ("scope", "call"), ("scope", "endpoint")] {
        let node = if kind == "scope" {
            format!("scope {name} {{ GET get(); }}")
        } else {
            format!("{kind} {name}();")
        };
        let expanded = crate::expand(
            format!(r#"client Names {{ base "https://names.test"; {node} }}"#)
                .parse()
                .unwrap(),
        )
        .to_string();
        assert!(
            expanded.contains(&format!("`{name}` is reserved by Concord")),
            "{expanded}"
        );
    }
}

#[path = "generated_docs.rs"]
mod docs;

#[path = "../support/facade.rs"]
mod facade;
#[path = "generated_surface.rs"]
mod surface;

#[path = "generation.rs"]
mod generation;
