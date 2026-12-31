//! The generated clients, read back: every item, its bounds and its documentation.
use super::{description, package};
use crate::pipeline_tests::{client_source, CLIENTS};
use quote::ToTokens;
use std::collections::{BTreeMap, BTreeSet};

/// The tokens without their spacing. A string literal is kept as its decoded text, written
/// in hexadecimal between quotes, so that no rewriting of paths or names below can reach
/// inside it: `"tasks.cre ate"` and `"tasks.concord_api::reqwest::create"` differ from
/// `"tasks.create"`, and a raw string equals an ordinary one.
fn spelled(tokens: proc_macro2::TokenStream) -> String {
    use proc_macro2::{Delimiter, TokenTree};
    tokens
        .into_iter()
        .map(|token| match token {
            TokenTree::Group(group) => {
                let (open, close) = match group.delimiter() {
                    Delimiter::Parenthesis => ("(", ")"),
                    Delimiter::Brace => ("{", "}"),
                    Delimiter::Bracket => ("[", "]"),
                    Delimiter::None => ("", ""),
                };
                format!("{open}{}{close}", spelled(group.stream()))
            }
            TokenTree::Literal(literal) => {
                match syn::parse2::<syn::LitStr>(TokenTree::Literal(literal.clone()).into()) {
                    Ok(text) => format!(
                        "\"{}\"",
                        text.value()
                            .bytes()
                            .map(|byte| format!("{byte:02x}"))
                            .collect::<String>()
                    ),
                    Err(_) => literal.to_string(),
                }
            }
            other => other.to_string(),
        })
        .collect()
}

fn canonical(tokens: impl ToTokens) -> String {
    let mut text = spelled(tokens.to_token_stream());
    for (old, new) in [
        ("::concord_api::", "concord_api::"),
        ("::std::", "std::"),
        ("::core::", "std::"),
        ("core::", "std::"),
        ("std::result::Result", "Result"),
        ("std::option::Option", "Option"),
        ("std::vec::Vec", "Vec"),
        ("std::string::String", "String"),
        ("std::marker::Send", "Send"),
        ("std::marker::Sync", "Sync"),
        ("std::future::Future", "Future"),
        ("std::ops::Fn", "Fn"),
        ("std::time::Duration", "Duration"),
        ("std::primitive::str", "str"),
        ("concord_api::reqwest::", ""),
        ("concord_api::Sending", "Sending"),
        ("concord_api::Answer", "Answer"),
        ("concord_api::Pages", "Pages"),
    ] {
        text = text.replace(old, new);
    }
    text
}

fn check_impl_gates(file: &syn::File, violations: &mut Vec<String>) {
    let mut gates = BTreeSet::new();
    for (module, block) in super::generation::impls(file) {
        let owner = canonical(&block.self_ty);
        if !owner.contains("Call<E") {
            continue;
        }
        let trait_name = block
            .trait_
            .as_ref()
            .map(|(_, name, _)| name.segments.last().unwrap().ident.to_string());
        for item in &block.items {
            let syn::ImplItem::Fn(method) = item else {
                continue;
            };
            let name = method.sig.ident.to_string();
            if matches!(trait_name.as_deref(), Some("IntoFuture" | "Future")) {
                let mode = if name == "into_future" {
                    "NoPaginate"
                } else {
                    "Paged"
                };
                assert!(owner.ends_with(&format!("Call<E,concord_api::call::{mode}>")));
                let gate = if name == "into_future" {
                    "AwaitWithoutPaginate"
                } else {
                    assert!(canonical(&block.generics).contains("Paging=concord_api::call::Paged"));
                    "DirectAwait"
                };
                assert_eq!(
                    canonical(&block.generics.where_clause),
                    format!("whereE::Paging:concord_api::call::{gate}")
                );
                assert!(gates.insert(name));
                continue;
            }
            let (field, gate) = match (trait_name.as_deref(), name.as_str()) {
                (None, "pages") => ("Paging", "DeclaresPaginate"),
                (None, "send_if_none_match" | "__prepare_if_none_match")
                | (Some("ConditionalCall"), "set_if_none_match") => ("Conditional", "IsGetOrHead"),
                _ => continue,
            };
            assert!(gates.insert(name.clone()), "duplicate {name}");
            let expected = format!("whereE::{field}:concord_api::call::{gate}");
            let gated = if trait_name.is_some() {
                &block.generics
            } else {
                &method.sig.generics
            };
            let actual = gated.where_clause.as_ref().map_or(String::new(), |clause| {
                canonical(clause).trim_end_matches(',').to_string()
            });
            let expected_parameter = owner.split_once("::").map_or_else(
                || "Endpoint".into(),
                |(root, _)| format!("{root}::Endpoint"),
            );
            let correct_parameter = block.generics.params.len() == 1
                && block
                    .generics
                    .type_params()
                    .next()
                    .is_some_and(|parameter| {
                        parameter.ident == "E"
                            && parameter.default.is_none()
                            && canonical(&parameter.bounds) == expected_parameter
                    });
            if actual != expected || !correct_parameter || !method.sig.generics.params.is_empty() {
                violations.push(format!(
                    "{module} {owner}::{name} must be gated by {expected}; got {actual} and {}",
                    canonical(&method.sig.generics)
                ));
            }
        }
    }
    let expected = [
        "into_future",
        "poll",
        "pages",
        "send_if_none_match",
        "__prepare_if_none_match",
        "set_if_none_match",
    ]
    .map(str::to_owned)
    .into();
    if gates != expected {
        violations.push(format!(
            "eligibility impls: expected {expected:?}, got {gates:?}"
        ));
    }
}

fn check_authored_arguments(
    description: proc_macro2::TokenStream,
    file: &syn::File,
    violations: &mut Vec<String>,
) {
    use crate::ast::Node;
    type Method = (String, String);
    fn expected<'a>(
        node: &'a Node,
        root: &str,
        module: &str,
        parent: &str,
        levels: &[crate::flat::Level<'a>],
        methods: &mut BTreeMap<Method, BTreeMap<String, (bool, String)>>,
    ) {
        let local = node.name.to_string();
        let kind = &node.kind;
        let is_client = matches!(kind, crate::ast::NodeKind::Client);
        let is_scope = matches!(kind, crate::ast::NodeKind::Scope);
        let typed = if is_client {
            local.clone()
        } else {
            format!("{module}::{}", crate::name::type_name(&local))
        };
        let factory = if is_client {
            (typed.clone(), "new".into())
        } else {
            (parent.into(), local.clone())
        };
        let level = levels
            .iter()
            .find(|level| std::ptr::eq(level.node, node))
            .unwrap();
        for entry in level
            .inputs
            .iter()
            .filter(|entry| std::ptr::eq(entry.owner, node))
        {
            let input = entry.input;
            let optional = input.optional.is_some();
            let name = input.name.to_string();
            let targets = if optional {
                vec![
                    (typed.clone(), name.clone()),
                    (format!("{root}::Call<{typed}>"), name.clone()),
                ]
            } else {
                vec![factory.clone()]
            };
            for target in targets {
                methods.entry(target).or_default().insert(
                    name.clone(),
                    (optional, input.ty.to_token_stream().to_string()),
                );
            }
        }
        let child_module = if is_scope {
            format!("{module}::{local}")
        } else {
            module.into()
        };
        for child in &node.children {
            expected(child, root, &child_module, &typed, levels, methods);
        }
    }

    fn generic_type<'a>(ty: &'a syn::Type, name: &str) -> Option<&'a syn::Type> {
        let syn::Type::Path(path) = ty else {
            return None;
        };
        let segment = path.path.segments.last()?;
        if segment.ident != name {
            return None;
        }
        let syn::PathArguments::AngleBracketed(args) = &segment.arguments else {
            return None;
        };
        match args.args.first()? {
            syn::GenericArgument::Type(value) if args.args.len() == 1 => Some(value),
            _ => None,
        }
    }

    let mut parsed = crate::parse::parse(description);
    let client = parsed.client.as_ref().unwrap();
    let flat = crate::resolve::resolve(client, &mut parsed.diagnostics);
    assert!(parsed.diagnostics.is_empty());
    let root = client.node.name.to_string().to_ascii_lowercase();
    let mut methods = BTreeMap::new();
    expected(&client.node, &root, &root, "", &flat.levels, &mut methods);
    for (module, block) in super::generation::impls(file) {
        if block.trait_.is_some() {
            continue;
        }
        let owner = canonical(&block.self_ty);
        let owner = if module.is_empty() {
            owner
        } else {
            format!("{module}::{owner}")
        };
        for item in &block.items {
            let syn::ImplItem::Fn(method) = item else {
                continue;
            };
            let Some(inputs) = methods.remove(&(owner.clone(), method.sig.ident.to_string()))
            else {
                continue;
            };
            assert!(
                matches!(method.vis, syn::Visibility::Public(_)),
                "{owner}::{}",
                method.sig.ident
            );
            for (name, (optional, expected)) in inputs {
                let actual = method.sig.inputs.iter().find_map(|arg| match arg {
                    syn::FnArg::Typed(arg) if matches!(&*arg.pat, syn::Pat::Ident(binding) if binding.ident == name.as_str()) => Some(&*arg.ty),
                    _ => None,
                }).and_then(|ty| {
                    let syn::Type::ImplTrait(ty) = ty else { return None };
                    let syn::TypeParamBound::Trait(bound) = ty.bounds.first()? else { return None };
                    let plain = syn::Type::Path(syn::TypePath { qself: None, path: bound.path.clone() });
                    let arg = generic_type(&plain, "Arg")?;
                    let authored = if optional { generic_type(arg, "Option")? } else { arg };
                    Some(authored.to_token_stream().to_string())
                });
                if actual.as_deref() != Some(&expected) {
                    violations.push(format!(
                        "{owner}::{} argument {name}: expected authored {expected}, got {actual:?}",
                        method.sig.ident
                    ));
                }
            }
        }
    }
    for ((owner, method), _) in methods {
        violations.push(format!("missing authored signature {owner}::{method}"));
    }
}

pub(super) fn rendered_signature(item: &str) -> String {
    let (_, declaration) = item.split_once("<h4 class=\"code-header\">").unwrap();
    let (declaration, _) = declaration.split_once("</h4>").unwrap();
    signature_text(declaration)
}

pub(super) fn signature_text(declaration: &str) -> String {
    let mut label = String::new();
    let mut tag = false;
    for ch in declaration.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag => label.push(ch),
            _ => {}
        }
    }
    label
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn rustdoc_output(probe: &str, source_text: &str) -> std::path::PathBuf {
    use std::{fs, process::Command};
    let work = package().join("../target/call-surface-doc").join(probe);
    // Standalone rustdoc merges the previous index, whose format differs
    // between stable and the MSRV. Each probe owns its whole output directory.
    if work.try_exists().unwrap() {
        fs::remove_dir_all(&work).unwrap();
    }
    fs::create_dir_all(&work).unwrap();
    let source = work.join("surface.rs");
    fs::write(&source, source_text).unwrap();
    let mut rustdoc = Command::new(std::env::var_os("RUSTDOC").unwrap_or_else(|| "rustdoc".into()));
    super::facade::Facade::get().link(&mut rustdoc);
    let output = rustdoc
        .args(["--edition=2021", "--crate-name", probe])
        .arg("-o")
        .arg(&work)
        .arg(&source)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    work.join(probe)
}

fn documented_call_signatures() -> (String, bool, String) {
    let output = rustdoc_output(
        "surface_probe",
        r#"concord_api::api! {
            pub client Riot {
                base "https://types.test"; read concord_api::Json; problem String;
                GET get();
            }
        }"#,
    );
    let page = std::fs::read_to_string(output.join("riot/struct.Call.html")).unwrap();
    let (before, item) = page
        .split_once("id=\"associatedtype.Output\"")
        .expect("missing IntoFuture::Output");
    let (_, future) = before
        .rsplit_once("id=\"impl-IntoFuture-for-Call")
        .expect("missing IntoFuture impl");
    let alias_prose = future.contains("Awaiting an unpaged call gives")
        && future.contains("<code>riot::Result&lt;E::Value&gt;</code>")
        && future.contains("href=\"type.Result.html\"");
    let (_, retry) = page.split_once("id=\"method.with_retry\"").unwrap();
    (
        rendered_signature(item),
        alias_prose,
        rendered_signature(retry),
    )
}

/// Every argument and setter has the type that its author wrote, and what a call can do follows
/// from its endpoint.
#[test]
fn generated_signatures_follow_the_description() {
    let mut violations = Vec::new();
    for client in CLIENTS {
        let authored = description(&client_source(client));
        let file: syn::File = syn::parse2(crate::expand(authored.clone())).unwrap();
        check_authored_arguments(authored, &file, &mut violations);
        check_impl_gates(&file, &mut violations);
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
}

#[test]
fn rustdoc_shows_the_result_and_the_problem_type_of_a_call() {
    let (output, alias_prose, retry) = documented_call_signatures();
    assert_eq!(
        output,
        "type Output = Result<<E as Endpoint>::Value, Error<String>>"
    );
    assert!(alias_prose, "awaiting must link riot::Result<E::Value>");
    assert_eq!(
        retry,
        "pub fn with_retry(self, retry: Retry<String>) -> Self"
    );
}
