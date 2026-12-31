//! Free value references in the lexical environment of one DSL expression.
use proc_macro2::{Span, TokenStream, TokenTree};
use std::collections::BTreeMap;
use syn::{
    ext::IdentExt,
    parse::Parser,
    punctuated::Punctuated,
    visit::{self, Visit},
    Expr, Ident, Token,
};

#[derive(Default)]
pub(crate) struct Uses {
    bare: BTreeMap<String, Span>,
    fields: BTreeMap<(String, String), Span>,
    bound: Vec<String>,
}

impl Uses {
    pub(crate) fn new(expr: &Expr, bindings: impl IntoIterator<Item = Ident>) -> Self {
        let mut uses = Self::default();
        for name in bindings {
            uses.bind(&name);
        }
        uses.visit_expr(expr);
        uses
    }

    pub(crate) fn get(&self, owner: Option<&str>, name: &str) -> Option<Span> {
        let name = name.trim_start_matches("r#");
        match owner {
            None => self.bare.get(name),
            Some(owner) => self.fields.get(&(owner.into(), name.into())),
        }
        .copied()
    }

    fn bind(&mut self, id: &Ident) {
        self.bound.push(id.unraw().to_string());
    }
    fn free(&self, name: &str) -> bool {
        !self.bound.iter().rev().any(|b| b == name)
    }
    fn record(&mut self, name: &str, span: Span) {
        if self.free(name) {
            self.bare.entry(name.into()).or_insert(span);
        }
    }
    fn scoped(&mut self, f: impl FnOnce(&mut Self)) {
        let start = self.bound.len();
        f(self);
        self.bound.truncate(start);
    }

    // Only formatting macros interpret string text as implicit Rust captures.
    fn format(&mut self, literal: &syn::LitStr, named: &[String]) {
        let text = literal.value();
        let mut rest = text.as_str();
        while let Some((_, tail)) = rest.split_once('{') {
            if let Some(tail) = tail.strip_prefix('{') {
                rest = tail;
                continue;
            }
            let Some((field, tail)) = tail.split_once('}') else {
                break;
            };
            rest = tail;
            let (arg, spec) = field.split_once(':').unwrap_or((field, ""));
            let mut capture = |name: &str| {
                if !name.is_empty() && !named.iter().any(|n| n == name) {
                    self.record(name, literal.span());
                }
            };
            capture(arg.trim_end());
            for (end, _) in spec.match_indices('$') {
                if let Some(prefix) = spec.get(..end) {
                    capture(
                        prefix
                            .rsplit(|c: char| !c.is_alphanumeric() && c != '_')
                            .next()
                            .unwrap_or_default(),
                    );
                }
            }
        }
    }

    fn arguments(&mut self, tokens: TokenStream, format_index: Option<usize>) {
        if let Ok(args) = crate::parse::guard_tokens(tokens.clone(), 64, true)
            .and_then(|()| Punctuated::<Expr, Token![,]>::parse_terminated.parse2(tokens.clone()))
        {
            let mut named = Vec::new();
            for (i, arg) in args.iter().enumerate() {
                if format_index.is_some_and(|index| i > index) {
                    if let Expr::Assign(assign) = arg {
                        if let Some(name) = simple_path(&assign.left) {
                            named.push(name.unraw().to_string());
                            self.visit_expr(&assign.right);
                            continue;
                        }
                    }
                }
                self.visit_expr(arg);
            }
            if let Some(Expr::Lit(lit)) = format_index.and_then(|i| args.get(i)) {
                if let syn::Lit::Str(text) = &lit.lit {
                    self.format(text, &named);
                }
            }
        } else {
            // An opaque macro may use a custom grammar (e.g. json! or vec![x; n]).
            // Keep potential references conservatively, excluding member names.
            let mut previous = None;
            let mut dot = false;
            for token in tokens {
                match token {
                    TokenTree::Ident(id) => {
                        let name = id.unraw().to_string();
                        if dot {
                            if let Some(owner) = previous.take() {
                                self.field(owner, name, id.span());
                            }
                        } else {
                            self.record(&name, id.span());
                            previous = Some(name);
                        }
                        dot = false;
                    }
                    TokenTree::Punct(p) if p.as_char() == '.' => dot = true,
                    other => {
                        if let TokenTree::Group(g) = other {
                            self.arguments(g.stream(), None);
                        }
                        previous = None;
                        dot = false;
                    }
                }
            }
        }
    }
    fn field(&mut self, owner: String, name: String, span: Span) {
        if self.free(&owner) {
            self.fields.entry((owner, name)).or_insert(span);
        }
    }
}

fn simple_path(expr: &Expr) -> Option<&Ident> {
    match expr {
        Expr::Path(p) if p.qself.is_none() => p.path.get_ident(),
        Expr::Group(g) => simple_path(&g.expr),
        Expr::Paren(p) => simple_path(&p.expr),
        _ => None,
    }
}

impl<'ast> Visit<'ast> for Uses {
    fn visit_expr_path(&mut self, path: &'ast syn::ExprPath) {
        if let Some(id) = path.path.get_ident().filter(|_| path.qself.is_none()) {
            self.record(&id.unraw().to_string(), id.span());
        }
    }
    fn visit_expr_field(&mut self, field: &'ast syn::ExprField) {
        if let (Some(owner), syn::Member::Named(name)) = (simple_path(&field.base), &field.member) {
            self.field(
                owner.unraw().to_string(),
                name.unraw().to_string(),
                name.span(),
            );
        }
        self.visit_expr(&field.base);
    }
    fn visit_macro(&mut self, mac: &'ast syn::Macro) {
        let Some(segment) = mac.path.segments.last() else {
            return;
        };
        let index = match segment.ident.to_string().as_str() {
            "format" | "format_args" | "print" | "println" | "eprint" | "eprintln" | "panic"
            | "unreachable" | "todo" | "unimplemented" => Some(0),
            "write" | "writeln" | "assert" | "debug_assert" => Some(1),
            "assert_eq" | "assert_ne" | "debug_assert_eq" | "debug_assert_ne" => Some(2),
            "stringify" => return,
            _ => None,
        };
        self.arguments(mac.tokens.clone(), index);
    }
    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.scoped(|s| visit::visit_block(s, block));
    }
    fn visit_local(&mut self, local: &'ast syn::Local) {
        if let Some(init) = &local.init {
            self.visit_local_init(init);
        }
        self.visit_pat(&local.pat);
    }
    fn visit_pat_ident(&mut self, pat: &'ast syn::PatIdent) {
        self.bind(&pat.ident);
        if let Some((_, sub)) = &pat.subpat {
            self.visit_pat(sub);
        }
    }
    fn visit_expr_closure(&mut self, expr: &'ast syn::ExprClosure) {
        self.scoped(|s| visit::visit_expr_closure(s, expr));
    }
    fn visit_arm(&mut self, arm: &'ast syn::Arm) {
        self.scoped(|s| visit::visit_arm(s, arm));
    }
    fn visit_expr_for_loop(&mut self, expr: &'ast syn::ExprForLoop) {
        self.visit_expr(&expr.expr);
        self.scoped(|s| {
            s.visit_pat(&expr.pat);
            s.visit_block(&expr.body);
        });
    }
    fn visit_expr_if(&mut self, expr: &'ast syn::ExprIf) {
        self.scoped(|s| {
            s.visit_expr(&expr.cond);
            s.visit_block(&expr.then_branch);
        });
        if let Some((_, otherwise)) = &expr.else_branch {
            self.visit_expr(otherwise);
        }
    }
    fn visit_expr_while(&mut self, expr: &'ast syn::ExprWhile) {
        self.scoped(|s| visit::visit_expr_while(s, expr));
    }
    fn visit_expr_let(&mut self, expr: &'ast syn::ExprLet) {
        self.visit_expr(&expr.expr);
        self.visit_pat(&expr.pat);
    }
    fn visit_item(&mut self, _: &'ast syn::Item) {}
    fn visit_type(&mut self, _: &'ast syn::Type) {}
}
