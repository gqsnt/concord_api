//! The parser, the messages and the generator of `concord_api::api!`.
//!
//! Descriptions are parsed, named, resolved, checked, and expanded into Rust code.

use proc_macro::TokenStream;

mod ast;
mod check;
mod diag;
mod flat;
mod name;
mod parse;
mod resolve;
mod usage;
mod write;

#[doc = include_str!("reference.md")]
#[proc_macro]
pub fn api(description: TokenStream) -> TokenStream {
    expand(description.into()).into()
}

/// The compiler-independent entry point, shared by the macro and unit tests.
fn expand(description: proc_macro2::TokenStream) -> proc_macro2::TokenStream {
    compile(parse::parse(description))
}

/// Entry point of the client-specific `extend!` macro.
#[doc(hidden)]
#[proc_macro]
pub fn __extend(input: TokenStream) -> TokenStream {
    syn::parse_macro_input!(input with extension).into()
}

fn extension(input: syn::parse::ParseStream<'_>) -> syn::Result<proc_macro2::TokenStream> {
    let defaults;
    syn::braced!(defaults in input);
    // macro_rules! gives forwarded declarations definition-site hygiene for
    // locals. Bind client and spread inputs in the resource's context, keeping
    // the source locations of inherited statements for diagnostics.
    let mut parsed = parse::parse(in_context(defaults.parse()?, input.span()));
    let parent = if input.peek(syn::Token![in]) {
        input.parse::<syn::Token![in]>()?;
        let path = input.call(syn::Path::parse_mod_style)?;
        input.parse::<syn::Token![;]>()?;
        path
    } else {
        syn::parse_quote!(crate)
    };
    let body: proc_macro2::TokenStream = input.parse()?;
    let fragment = parse::parse(quote::quote!(client Fragment { #body }));
    if !fragment.diagnostics.is_empty() {
        return Ok(fragment.diagnostics.into_tokens());
    }
    if let (Some(client), Some(fragment)) = (&mut parsed.client, fragment.client) {
        if let Some(statement) = fragment.node.statements.first() {
            return Err(syn::Error::new(
                statement.keyword.span(),
                "put client defaults in api!; extend! accepts parts, scopes and endpoints",
            ));
        }
        if let Some(path) = fragment.node.facade {
            return Err(syn::Error::new_spanned(path, "set the facade path in api!"));
        }
        client.extension = Some(ast::Extension {
            parent,
            inherited_parts: client.node.parts.len(),
        });
        client.node.parts.extend(fragment.node.parts);
        client.node.children = fragment.node.children;
    }
    Ok(compile(parsed))
}

fn in_context(
    tokens: proc_macro2::TokenStream,
    context: proc_macro2::Span,
) -> proc_macro2::TokenStream {
    use proc_macro2::{Group, TokenTree};
    tokens
        .into_iter()
        .map(|mut token| {
            let span = token.span().resolved_at(context);
            if let TokenTree::Group(group) = token {
                token = TokenTree::Group(Group::new(
                    group.delimiter(),
                    in_context(group.stream(), context),
                ));
            }
            token.set_span(span);
            token
        })
        .collect()
}

fn compile(mut parsed: parse::Parsed) -> proc_macro2::TokenStream {
    let mut written = proc_macro2::TokenStream::new();
    if let Some(client) = &parsed.client {
        name::check(client, &mut parsed.diagnostics);
        write::check_client_type_names(client, &mut parsed.diagnostics);
        let flat = resolve::resolve(client, &mut parsed.diagnostics);
        check::check(client, &flat, &mut parsed.diagnostics);
        if client.extension.is_none() || parsed.diagnostics.is_empty() {
            written = write::sound_client(client, &flat, &parsed.diagnostics);
        }
    }
    if !parsed.diagnostics.is_empty() {
        written.extend(parsed.diagnostics.into_tokens());
    }
    written
}

#[cfg(test)]
#[path = "../tests/unit/parser.rs"]
mod tests;

#[cfg(test)]
#[path = "../tests/unit/resolution.rs"]
mod pipeline_tests;

#[cfg(test)]
#[path = "../tests/unit/expansion.rs"]
mod write_tests;
