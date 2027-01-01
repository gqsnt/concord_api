//! Compiler and documentation checks for call types and methods.
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::{fs, io};

#[path = "support/facade.rs"]
mod facade;

const CLIENT: &str = include_str!("support/call_client.rs");

struct Compiler {
    directory: PathBuf,
}

impl Compiler {
    fn new(suite: &str) -> io::Result<Self> {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../target/call-probes")
            .join(format!("{}-{suite}", std::process::id()));
        fs::create_dir_all(&directory)?;
        let compiler = Self { directory };
        let library = compiler.compile("client", CLIENT, false)?;
        assert!(library.status.success(), "{}", stderr(&library));
        Ok(compiler)
    }

    fn compile(&self, name: &str, source: &str, dependent: bool) -> io::Result<Output> {
        self.compile_with(name, source, dependent, &[])
    }

    fn compile_with(
        &self,
        name: &str,
        source: &str,
        dependent: bool,
        extra: &[&str],
    ) -> io::Result<Output> {
        let path = self.directory.join(format!("{name}.rs"));
        fs::write(&path, source)?;
        let mut rustc = Command::new(std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into()));
        facade::Facade::get().link(&mut rustc);
        rustc
            .args(["--edition=2021", "--crate-type=rlib", "--crate-name", name])
            .arg("--color=never")
            .args(["-Adead_code", "-Aunused_imports"])
            .arg("--out-dir")
            .arg(&self.directory);
        if dependent {
            rustc.arg("--extern").arg(format!(
                "client={}",
                self.directory.join("libclient.rlib").display()
            ));
        }
        rustc.args(extra).arg(path).output()
    }

    fn document(&self, name: &str, source: &str, cfg: &[&str]) -> io::Result<PathBuf> {
        let path = self.directory.join(format!("{name}.rs"));
        fs::write(&path, source)?;
        let output = self.directory.join(format!("{name}-doc"));
        let mut rustdoc =
            Command::new(std::env::var_os("RUSTDOC").unwrap_or_else(|| "rustdoc".into()));
        facade::Facade::get().link(&mut rustdoc);
        let rustdoc = rustdoc
            .args(["--edition=2021", "--crate-name", name])
            .args(cfg)
            .arg("-o")
            .arg(&output)
            .arg(path)
            .output()?;
        assert!(rustdoc.status.success(), "{}", stderr(&rustdoc));
        Ok(output.join(name))
    }

    fn reject_in_both_contexts(
        &self,
        name: &str,
        code: &str,
        error: &str,
        evidence: &str,
    ) -> io::Result<()> {
        assert!(!code.contains("__"), "{name} uses a reserved internal name");
        for (context, description, dependent) in [
            ("invocation", CLIENT, false),
            ("dependent", "use client::{gate, Gate};", true),
        ] {
            let output = self.compile(
                &format!("{name}_{context}"),
                &format!("{description}\n{code}"),
                dependent,
            )?;
            let text = stderr(&output);
            assert!(
                !output.status.success()
                    && text.contains(error)
                    && public_rule_names(&text).contains(evidence),
                "{name} ({context}) should fail with {error} and {evidence}\n{text}"
            );
        }
        Ok(())
    }
}

fn public_rule_names(text: &str) -> String {
    text.replace("concord_core::call::", "")
        .replace("concord_api::call::", "")
        .replace("client::gate::", "")
        .replace("gate::", "")
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn only_a_factory_returns_a_call() -> io::Result<()> {
    let compiler = Compiler::new("endpoint")?;
    compiler.reject_in_both_contexts(
        "construct_endpoint_type",
        "fn probe() { let _ = gate::Plain; }",
        "error[E0423]",
        // Both rustc wordings identify the endpoint type.
        "`Plain`",
    )?;
    compiler.reject_in_both_contexts(
        "endpoint_type_as_parameter",
        "fn old(_: gate::Plain) {} fn probe() { old(Gate::new().plain(1)); }",
        "error[E0308]",
        "Call<Plain,",
    )?;
    Ok(())
}

#[test]
fn only_the_description_grants_call_capabilities() -> io::Result<()> {
    let compiler = Compiler::new("capabilities")?;
    let probes = [
        (
            "await_paged",
            "async fn probe() { let _ = Gate::new().paged().await; }",
            "error[E0277]",
            "a paged call cannot be awaited directly",
        ),
        (
            "page_unpaged",
            "fn probe() { let _ = Gate::new().plain(1).pages(); }",
            "error[E0277]",
            "this call has no pager",
        ),
        (
            "conditional_post",
            r#"fn probe() { let _ = Gate::new().post().send_if_none_match("\"v1\""); }"#,
            "error[E0277]",
            "only a GET or HEAD",
        ),
        (
            "conditional_other",
            r#"fn probe() { let _ = Gate::new().delete().send_if_none_match("tag"); }"#,
            "error[E0277]",
            "only a GET or HEAD",
        ),
        (
            "conditional_prepare_post",
            r#"fn probe() { let _ = Gate::new().post().prepare_if_none_match("\"v1\""); }"#,
            "error[E0599]",
            "prepare_if_none_match",
        ),
        (
            "conditional_preparation_through_page_trait",
            "fn probe<C: concord_api::page::Call>(call: C) { let _ = call.prepare().unwrap().conditional(); } fn use_post() { probe(Gate::new().post()); }",
            "error[E0599]",
            "prepare",
        ),
        (
            "grant_conditional_mode",
            "impl concord_api::call::IsGetOrHead for <gate::Post as gate::Endpoint>::Conditional {}",
            "error[E0117]",
            "not defined in the current crate",
        ),
        (
            "read_input",
            "fn probe() { let _ = Gate::new().plain(1).id; }",
            "error[E0609]",
            "field `id`",
        ),
        (
            "set_input",
            "fn probe() { let mut call = Gate::new().paged(); call.only_plain = Some(2); }",
            "error[E0609]",
            "field `only_plain`",
        ),
        (
            "foreign_setter",
            "fn probe() { let _ = Gate::new().paged().only_plain(2); }",
            "error[E0599]",
            "only_plain",
        ),
        (
            "cross_slot_read",
            "fn probe(slot: impl concord_api::page::Slot<gate::Call<gate::Plain>, Value = u32>) { let _ = slot.get(&Gate::new().paged()); }",
            "error[E0308]",
            "Call<Paged,",
        ),
        (
            "cross_slot_write",
            "fn probe(slot: impl concord_api::page::Slot<gate::Call<gate::Plain>, Value = u32>) { let _ = slot.set(Gate::new().paged(), 2); }",
            "error[E0308]",
            "Call<Paged,",
        ),
        (
            "register_endpoint",
            "struct Extra; impl gate::Endpoint for Extra { type Value = (); }",
            "error[E0277]",
            "Sealed",
        ),
    ];
    for (name, code, error, evidence) in probes {
        compiler.reject_in_both_contexts(name, code, error, evidence)?;
    }

    // The pager binds the actual generated slot. An opaque Slot bound in
    // caller code would hide a second implementation for another endpoint.
    for (name, attempt) in [
        (
            "concrete_slot_get",
            "let _ = concord_api::page::Slot::get(&cursor, &plain);",
        ),
        (
            "concrete_slot_set",
            "let _ = concord_api::page::Slot::set(&cursor, plain, 2);",
        ),
    ] {
        let pager =
            format!("move |call, _| {{ let plain = Gate::new().plain(1); {attempt} Some(call) }}");
        let source = CLIENT.replace("concord_api::by_offset(cursor)", &pager);
        assert!(!source.contains("__"));
        let output = compiler.compile(name, &source, false)?;
        let text = stderr(&output);
        assert!(
            !output.status.success()
                && text.contains("error[E0308]")
                && text.contains("Call<Paged,")
                && text.contains("Call<Plain,"),
            "{name} must reject use of the concrete slot on Plain
{text}"
        );
    }
    Ok(())
}

#[test]
fn rule_diagnostics_explain_the_remedy_at_the_call_site() -> io::Result<()> {
    let compiler = Compiler::new("rule_diagnostics")?;
    let mut violations = Vec::new();
    for (name, code, required) in [
        (
            "await_paged",
            "async fn probe() { let _ = Gate::new().paged().await; }",
            [
                "error[E0277]",
                "a paged call cannot be awaited directly",
                "this endpoint declares `paginate`",
                "use `.send().await` for one page, or `.pages()` for all pages",
            ],
        ),
        (
            "page_unpaged",
            "fn probe() { let _ = Gate::new().plain(1).pages(); }",
            [
                "error[E0277]",
                "this call has no pager",
                "this endpoint does not declare `paginate`",
                "use `.await` or `.send().await`",
            ],
        ),
        (
            "conditional_post",
            r#"fn probe() { let _ = Gate::new().post().send_if_none_match("tag"); }"#,
            [
                "error[E0277]",
                "this call cannot be sent with `If-None-Match`",
                "only a GET or HEAD",
                "use `.send().await`",
            ],
        ),
        (
            "conditional_other",
            r#"fn probe() { let _ = Gate::new().delete().send_if_none_match("tag"); }"#,
            [
                "error[E0277]",
                "this call cannot be sent with `If-None-Match`",
                "only a GET or HEAD",
                "use `.send().await`",
            ],
        ),
    ] {
        for (context, declaration, dependent) in [
            ("invocation", CLIENT, false),
            ("dependent", "use client::{gate, Gate};", true),
        ] {
            let output = compiler.compile(
                &format!("{name}_{context}"),
                &format!("{declaration}\n{code}"),
                dependent,
            )?;
            let printed = stderr(&output);
            // No private name anywhere, the hint of a paged `.await` included.
            if printed.contains("__") {
                violations.push(format!(
                    "{name} ({context}) names a private item\n{printed}"
                ));
            }
            let text = printed;
            let expected_line = declaration.bytes().filter(|byte| *byte == b'\n').count() + 2;
            let primary = text
                .lines()
                .find(|line| line.trim_start().starts_with("-->"));
            let rules = public_rule_names(&text);
            let missing: Vec<_> = required
                .iter()
                .filter(|needle| !rules.contains(**needle))
                .collect();
            if output.status.success()
                || !missing.is_empty()
                || text.contains("__")
                || text
                    .lines()
                    .any(|line| line.contains("| / concord_api::api!"))
                || !primary.is_some_and(|line| line.contains(&format!(".rs:{expected_line}:")))
            {
                violations.push(format!("{name} ({context}), missing {missing:?}\n{text}"));
            }
        }
    }
    assert!(violations.is_empty(), "{}", violations.join("\n"));
    Ok(())
}

#[test]
fn discarded_calls_give_the_text_for_each_operation() -> io::Result<()> {
    const GENERAL: &str = "a call does nothing until sent or awaited";
    const PAGED: &str = "await `.send()` for one page, or use `.pages()` for all pages";
    let compiler = Compiler::new("must_use")?;
    let mut failures = Vec::new();
    for (name, statement, expected) in [
        ("plain_factory", "Gate::new().plain(1);", GENERAL),
        ("paged_factory", "Gate::new().paged();", PAGED),
        ("post_factory", "Gate::new().post();", GENERAL),
        (
            "plain_setter",
            "Gate::new().plain(1).only_plain(2);",
            GENERAL,
        ),
        ("paged_setter", "Gate::new().paged().cursor(2);", PAGED),
        (
            "plain_function",
            "gate::Plain::only_plain(Gate::new().plain(1), 2);",
            GENERAL,
        ),
        (
            "paged_function",
            "gate::Paged::cursor(Gate::new().paged(), 2);",
            PAGED,
        ),
        (
            "plain_timeout",
            "Gate::new().plain(1).with_timeout(Duration::from_secs(1));",
            GENERAL,
        ),
        (
            "paged_timeout",
            "Gate::new().paged().with_timeout(Duration::from_secs(1));",
            GENERAL,
        ),
        (
            "clone_call",
            "Gate::new().plain(1).clone();",
            "cloning is often expensive and is not expected to have side effects",
        ),
    ] {
        let output = compiler.compile(
            name,
            &format!("#![deny(unused_must_use)]\nuse client::{{gate, Gate}};\nuse std::time::Duration;\nfn probe() {{ {statement} }}"),
            true,
        )?;
        let text = stderr(&output);
        let found = text.lines().any(|line| {
            let line = line.trim();
            line == format!("= note: {expected}") || line == format!("= help: {expected}")
        });
        if output.status.success()
            || text.matches("that must be used").count() != 1
            || !found
            || (expected == GENERAL && text.contains(PAGED))
        {
            failures.push(format!("{name}: expected {expected}\n{text}"));
        }
    }
    let config = compiler.compile(
        "unused_configuration",
        r#"#![deny(unused_must_use)]
        concord_api::api! {
            client Config {
                base "https://settings.test";
                scope group(limit?: u32) { query { limit; } GET list(); }
            }
        }
        fn probe() {
            Config::new().with_base("https://other.test");
            Config::new().group().limit(2);
        }"#,
        false,
    )?;
    let text = stderr(&config);
    assert_eq!(text.matches("that must be used").count(), 2, "{text}");
    let awaited = compiler.compile(
        "awaited",
        "#![deny(unused_must_use)]\nuse client::Gate;\nasync fn probe() { Gate::new().paged().await; }",
        true,
    )?;
    let text = stderr(&awaited);
    if awaited.status.success()
        || !text.contains("a paged call cannot be awaited directly")
        || text.contains(GENERAL)
        || text.contains(PAGED)
    {
        failures.push(format!(
            "awaited: expected the pager error without a must-use message\n{text}"
        ));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

const ATTRIBUTES: &str = r#"
#[cfg(feature = "extra")]
pub type FeatureInput = u32;

concord_api::api! {
    pub client Attributed {
        base "https://attributes.test";
        read concord_api::Json;
        GET visible(visible_option?: u32) { query { visible_option; } }

        #[deprecated(note = "use visible instead")]
        GET old(old_option?: u32) { query { old_option; } }

        #[doc(hidden)]
        GET secret_endpoint(secret_option?: u32) { query { secret_option; } }

        #[cfg(feature = "extra")]
        GET feature_endpoint(feature_option?: FeatureInput) -> Vec<u32> {
            query { feature_option; }
            paginate concord_api::by_offset(feature_option);
        }
    }
}
"#;

#[test]
fn each_deprecated_entry_point_warns() -> io::Result<()> {
    let compiler = Compiler::new("deprecated")?;
    let mut failures = Vec::new();
    for (name, code, kind, member) in [
        ("factory", "let _ = Attributed::new().old();", "method", "old"),
        ("setter", "#[allow(deprecated)] let call = Attributed::new().old(); let _ = call.old_option(3);", "method", "old_option"),
        ("function", "#[allow(deprecated)] let call = Attributed::new().old(); let _ = attributed::Old::old_option(call, 3);", "associated function", "old_option"),
    ] {
        let output = compiler.compile(name, &format!("#![deny(deprecated)]\n{ATTRIBUTES}\nfn probe() {{ {code} }}"), false)?;
        let text = stderr(&output);
        let warning = text.lines().any(|line| {
            line.contains(&format!("use of deprecated {kind}"))
                && line.contains(&format!("{member}`: use visible instead"))
        });
        if output.status.success() || !warning {
            failures.push(format!("{name}: expected a deprecation of {kind} {member}\n{text}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    Ok(())
}

fn public_pages(path: &Path) -> io::Result<Vec<(PathBuf, String)>> {
    let mut pages = Vec::new();
    for entry in fs::read_dir(path)? {
        let path = entry?.path();
        if path.is_dir() {
            pages.extend(public_pages(&path)?);
        } else if path.extension().is_some_and(|ext| ext == "html") {
            let html = fs::read_to_string(&path)?;
            pages.push((path, html));
        }
    }
    Ok(pages)
}

#[test]
fn hidden_endpoint_has_no_public_pages_or_signatures() -> io::Result<()> {
    let compiler = Compiler::new("hidden_endpoint")?;
    let page = compiler.document("hidden_endpoint", ATTRIBUTES, &[])?;
    assert!(page.join("attributed/enum.Visible.html").is_file());
    assert!(page.join("attributed/enum.Old.html").is_file());
    let mut leaks = Vec::new();
    for (path, html) in public_pages(&page)? {
        for name in ["SecretEndpoint", "secret_endpoint", "secret_option"] {
            if html.contains(name) {
                leaks.push(format!("{} exposes {name}", path.display()));
            }
        }
    }
    assert!(leaks.is_empty(), "{}", leaks.join("\n"));
    Ok(())
}

#[test]
fn cfg_removes_the_endpoint_type_factory_and_setters() -> io::Result<()> {
    let compiler = Compiler::new("cfg_endpoint")?;
    let output = compiler.compile(
        "feature_off",
        &format!(
            "{ATTRIBUTES}\nfn probe() {{ let _ = Attributed::new().visible().visible_option(3); }}"
        ),
        false,
    )?;
    assert!(output.status.success(), "{}", stderr(&output));

    let output = compiler.compile(
        "missing_factory",
        &format!("{ATTRIBUTES}\nfn probe() {{ let _ = Attributed::new().feature_endpoint(); }}"),
        false,
    )?;
    let text = stderr(&output);
    assert!(
        !output.status.success()
            && text.contains("error[E0599]")
            && text.contains("feature_endpoint"),
        "{text}"
    );

    let output = compiler.compile(
        "missing_endpoint_type",
        &format!("{ATTRIBUTES}\nuse attributed::FeatureEndpoint;"),
        false,
    )?;
    let text = stderr(&output);
    assert!(
        !output.status.success()
            && text.contains("error[E0432]")
            && text.contains("FeatureEndpoint"),
        "{text}"
    );

    const ON: &[&str] = &["--cfg", "feature=\"extra\""];
    let output = compiler.compile_with("feature_on", &format!("{ATTRIBUTES}\nfn probe() {{ let call = Attributed::new().feature_endpoint().feature_option(3); let _ = attributed::FeatureEndpoint::feature_option(call, 2).pages(); }}"), false, ON)?;
    assert!(output.status.success(), "{}", stderr(&output));

    let off = compiler.document("cfg_off_docs", ATTRIBUTES, &[])?;
    let on = compiler.document("cfg_on_docs", ATTRIBUTES, ON)?;
    assert!(on.join("attributed/enum.FeatureEndpoint.html").is_file());
    assert!(fs::read_to_string(on.join("struct.Attributed.html"))
        .unwrap()
        .contains("id=\"method.feature_endpoint\""));
    let mut leaks = Vec::new();
    for (path, html) in public_pages(&off)? {
        for name in ["FeatureEndpoint", "feature_endpoint", "feature_option"] {
            if html.contains(name) {
                leaks.push(format!("{} exposes {name}", path.display()));
            }
        }
    }
    assert!(leaks.is_empty(), "{}", leaks.join("\n"));
    Ok(())
}

const RIOT_DOCS: &str = r#"
pub type Count = u32;

concord_api::api! {
    pub client Riot {
        base "https://riot.test";
        scope champion_mastery {
            GET top(count?: Count) { query { count; } }
        }
    }
}
"#;

#[test]
fn the_endpoint_page_labels_the_call_type() -> io::Result<()> {
    let compiler = Compiler::new("doc_call_type")?;
    let docs = compiler.document("doc_call_type", RIOT_DOCS, &[])?;
    let page = fs::read_to_string(docs.join("riot/champion_mastery/enum.Top.html")).unwrap();
    let call = "<code>riot::Call&lt;riot::champion_mastery::Top&gt;</code>";
    assert!(
        page.contains(&format!("Call type: {call}")),
        "expected Call type on Top's page, found {:?}",
        page.split_once(call)
            .and_then(|(before, _)| before.rsplit_once("<p>"))
            .map(|(_, label)| label)
    );
    assert!(!page.contains(&format!("Value: {call}")));
    Ok(())
}

#[test]
fn rustdoc_setter_shows_the_call_parameter_and_authored_type() -> io::Result<()> {
    let compiler = Compiler::new("doc_setter_type")?;
    let docs = compiler.document("doc_setter_type", RIOT_DOCS, &[])?;
    let call = fs::read_to_string(docs.join("riot/struct.Call.html"))?;
    assert!(
        !call.contains("id=\"method.count\""),
        "the shared Call page shows an endpoint-specific setter"
    );
    let page = fs::read_to_string(docs.join("riot/champion_mastery/enum.Top.html")).unwrap();
    let (_, method) = page.split_once("id=\"method.count\"").unwrap();
    let (_, header) = method.split_once("<h4 class=\"code-header\">").unwrap();
    let (header, _) = header.split_once("</h4>").unwrap();
    let mut signature = String::new();
    let mut tag = false;
    for ch in header.chars() {
        match ch {
            '<' => tag = true,
            '>' => tag = false,
            _ if !tag && !ch.is_whitespace() => signature.push(ch),
            _ => {}
        }
    }
    let signature = signature
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("mut__call:", "__call:");
    assert!(
        signature.contains("fncount(__call:Call<Top>,count:implArg<Option<Count>>")
            && !signature.contains("__Types"),
        "unexpected rendered setter signature: {signature}"
    );
    Ok(())
}

/// Check compiler-emitted resolved-arrow diagnostics and primary spans via JSON
/// output so the guarantee is verified on every compiler, including the MSRV.
#[test]
fn resolved_arrow_messages_and_their_spans() -> io::Result<()> {
    let compiler = Compiler::new("resolved_arrow")?;
    let source = include_str!("ui/rustc/bindings/arrow.rs");
    let output = compiler.compile_with("arrow", source, false, &["--error-format=json"])?;
    let diagnostics = stderr(&output);
    assert!(!output.status.success(), "{diagnostics}");

    let errors = diagnostics
        .lines()
        .map(artifact_json::from_str::<artifact_json::Value>)
        .collect::<Result<Vec<_>, _>>()?;
    let mut errors = errors
        .iter()
        .filter(|d| d["level"] == "error" && !d["spans"].as_array().unwrap().is_empty());
    for (line, column, ty, message) in [
        (
            16,
            27,
            "MaybeNumber",
            "write `Option` literally after the arrow",
        ),
        (
            17,
            25,
            "DomainNumber",
            "write `Result` literally after the arrow",
        ),
        (
            27,
            31,
            "Option",
            "this output is a custom type named `Option` or `Result`; qualify its path after the arrow",
        ),
    ] {
        let error = errors.next().expect("missing arrow diagnostic");
        assert_eq!(error["code"]["code"], "E0080", "{error}");
        assert!(
            error["message"].as_str().unwrap().ends_with(message),
            "{error}"
        );
        let span = error["spans"]
            .as_array()
            .unwrap()
            .iter()
            .find(|s| s["is_primary"] == true)
            .unwrap();
        assert_eq!(span["line_start"], line);
        assert_eq!(span["column_start"], column);
        let start = span["byte_start"].as_u64().unwrap() as usize;
        let end = span["byte_end"].as_u64().unwrap() as usize;
        assert_eq!(&source[start..end], ty);
    }
    assert!(errors.next().is_none(), "{diagnostics}");
    Ok(())
}

/// Check the `Secret`-across-`base` refusal and its primary span via JSON output
/// so it is verified on every compiler, including the MSRV.
#[test]
fn secret_crossing_base_diagnostic_and_span() -> io::Result<()> {
    let compiler = Compiler::new("secret_crossing_base")?;
    let source = include_str!("ui/rustc/spans/header_gate.rs");
    let output = compiler.compile_with("header_gate", source, false, &["--error-format=json"])?;
    let diagnostics = stderr(&output);
    assert!(!output.status.success(), "{diagnostics}");

    let errors = diagnostics
        .lines()
        .map(artifact_json::from_str::<artifact_json::Value>)
        .collect::<Result<Vec<_>, _>>()?;
    let error = errors
        .iter()
        .find(|d| d["level"] == "error" && d["code"]["code"] == "E0277")
        .expect("missing E0277 diagnostic");
    assert_eq!(
        error["message"].as_str(),
        Some("a secret does not follow a change of base"),
        "{error}"
    );
    let span = error["spans"]
        .as_array()
        .unwrap()
        .iter()
        .find(|s| s["is_primary"] == true)
        .expect("missing primary span");
    let start = span["byte_start"].as_u64().unwrap() as usize;
    let end = span["byte_end"].as_u64().unwrap() as usize;
    assert_eq!(&source[start..end], "key");
    let has_override_note = error["children"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|child| {
            child["message"]
                .as_str()
                .is_some_and(|m| m.contains("declare this entry again with `override`"))
        });
    assert!(has_override_note, "missing override guidance note: {error}");
    Ok(())
}

#[test]
fn renamed_facade_compiles_and_documents_without_the_default_extern() -> io::Result<()> {
    let compiler = Compiler::new("rename")?;
    let path = compiler.directory.join("rename.rs");
    fs::write(
        &path,
        r#"
        concord::api! {
            pub client Renamed {
                crate concord;
                base "https://rename.test";
                read concord::Json;
                pub(crate) scope admin { pub(crate) GET audit(); }
                GET records(id: u32) -> u32 { path "{id}"; }
            }
        }
        pub mod extra {
            crate::renamed::extend! {
                GET details() -> u32 { path "details"; }
            }
        }
        pub async fn run() -> renamed::Result<u32> {
            let client = Renamed::new();
            let _ = client.admin().audit();
            let _: renamed::Call<extra::renamed::Details> = client.details();
            client.records(42).await
        }
    "#,
    )?;
    for (tool, default) in [("RUSTC", "rustc"), ("RUSTDOC", "rustdoc")] {
        let mut command = Command::new(std::env::var_os(tool).unwrap_or_else(|| default.into()));
        facade::Facade::get().link_as(&mut command, "concord");
        let output = command
            .args(["--edition=2021", "--crate-type=rlib", "-Dwarnings", "-o"])
            .arg(compiler.directory.join(if tool == "RUSTC" {
                "librename.rlib"
            } else {
                "docs"
            }))
            .arg(&path)
            .output()?;
        assert!(output.status.success(), "{}", stderr(&output));
    }
    Ok(())
}
