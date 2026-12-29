//! Compile accepted programs and verify macro and Rust diagnostics.

#[path = "support/compiler_snapshots.rs"]
mod compiler_snapshots;

/// C1.18: each structural message uses the page's three lines and original token.
#[test]
fn c1_18_messages_15_through_20_on_stable() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/diagnostics/structure/*.rs");
}

/// C1.18: the compiler refuses unknown messages and incomplete bindings.
#[test]
fn c1_18_typed_catalogue_cannot_be_partially_bound() -> std::io::Result<()> {
    let snapshots = compiler_snapshots::CompilerSnapshots::new()?;
    let tests = trybuild::TestCases::new();
    snapshots.compile_fail(&tests, "tests/compiler-errors/catalogue-api")
}

/// C1.18: all 46 messages and their contextual variants on stable Rust.
#[test]
fn c1_18_rule_diagnostics_on_stable() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/diagnostics/rules/*.rs");
}

/// every catalogue message also occurs in a complete docs/examples description.
#[test]
fn c1_18_api_diagnostics_on_stable() {
    let tests = trybuild::TestCases::new();
    tests.compile_fail("tests/diagnostics/api/*.rs");
}

#[test]
fn c1_10_each_request_writer_has_its_own_lexical_block() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/compiler-errors/expressions/headers_*.rs");
    t.compile_fail("tests/compiler-errors/expressions/query_*.rs");
    t.compile_fail("tests/compiler-errors/expressions/body_*.rs");
    t.compile_fail("tests/compiler-errors/expressions/path_*.rs");
    t.pass("tests/accepted/module_function.rs");
    t.pass("tests/accepted/placements.rs");
}

#[test]
fn c1_11_authored_types_are_reached_from_the_invocation_module() {
    trybuild::TestCases::new().pass("tests/accepted/invocation_types.rs");
}
#[test]
fn c1_16_arm_returns_keep_the_result_context() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/compiler-errors/expressions/arm_return.rs");
    t.pass("tests/accepted/returns.rs");
}
#[test]
fn c1_16_expressions_cannot_name_self() {
    trybuild::TestCases::new().compile_fail("tests/compiler-errors/expressions/self_expr.rs");
}
#[test]
fn c1_7_bare_none_needs_a_type_for_a_three_state_input() {
    trybuild::TestCases::new().compile_fail("tests/compiler-errors/expressions/bare_none.rs");
}
#[test]
fn c1_20_unit_problem_compiles_through_rustc() {
    trybuild::TestCases::new().pass("tests/accepted/unit_problem.rs");
}
#[test]
fn c1_18_the_actual_compiler_pins_each_page_message_and_place() {
    trybuild::TestCases::new().compile_fail("tests/diagnostics/catalogue/*.rs");
}

#[test]
fn c1_20_flat_expressions_reach_rustc() {
    let t = trybuild::TestCases::new();
    t.pass("tests/accepted/flat_expressions.rs");
    t.compile_fail("tests/compiler-errors/expressions/flat_too_long.rs");
}
#[test]
fn c1_7_c2_14_three_state_inputs_reach_the_wire() {
    trybuild::TestCases::new().pass("tests/accepted/three_states.rs");
}

#[test]
fn c1_18_one_refused_endpoint_keeps_two_callable_siblings_under_one_message() {
    trybuild::TestCases::new().compile_fail("tests/compiler-errors/bindings/recovery.rs");
}
#[test]
fn c1_12_internal_locals_are_hygienic() {
    let t = trybuild::TestCases::new();
    t.pass("tests/accepted/hygiene.rs");
    t.compile_fail("tests/compiler-errors/bindings/capture.rs");
}
#[test]
fn c1_16_return_precedes_adaptation() {
    trybuild::TestCases::new().pass("tests/accepted/returns.rs");
}
#[test]
fn c1_12_prelude_and_crate_names_may_be_shadowed() {
    trybuild::TestCases::new().pass("tests/accepted/shadow.rs");
}
#[test]
fn c1_12_generated_deprecated_uses_are_quiet_and_author_expressions_are_not() {
    let t = trybuild::TestCases::new();
    t.pass("tests/accepted/deprecated_node.rs");
    t.pass("tests/accepted/deprecated_pager.rs");
    t.compile_fail("tests/compiler-errors/bindings/deprecated_expression.rs");
}
#[test]
fn c1_12_relative_visibility_rejects_outside_access() {
    trybuild::TestCases::new().compile_fail("tests/compiler-errors/bindings/visibility.rs");
}
/// C1.16: a reader that does not fit names the author's token and the note of the trait.
///
/// Only the error's code and message, its span and its note are compared, not the rest of the
/// compiler's output: rustc lists the types that implement `Reader`, and that list grows with
/// every reader that the library adds.
#[test]
fn c1_16_a_reader_that_does_not_fit_points_at_the_author_and_says_what_fits() {
    const NOTE: &str = "the value of `read` must be a reader of the endpoint's type";
    let cases = [
        (
            "01_reader.rs",
            "3 | read Bad;",
            "  |      ^^^",
            "--> src/main.rs:3:6",
            ": one of `concord::read`, or a type that implements `concord::Reader<u32>`",
        ),
        (
            "02_problem_reader.rs",
            "3 | problem u32 read Bad;",
            "  |                  ^^^",
            "--> src/main.rs:3:18",
            ": one of `concord::read`, or a type that implements `concord::Reader<u32>`",
        ),
    ];
    for (file, line, caret, place, note) in cases {
        let stderr = reader_note::check(file);
        let header = "error[E0277]: `Bad` cannot read a `u32`";
        let expected = [
            header.to_owned(),
            place.to_owned(),
            line.to_owned(),
            caret.to_owned(),
            format!("= note: {NOTE}{note}"),
        ];
        for text in expected {
            assert!(
                stderr.contains(&text),
                "{file}: missing {text:?} in:\n{stderr}"
            );
        }
        // The same error, before and after the client's problem type is inferred; no other.
        let errors = stderr.matches("error[E").count();
        assert!(
            errors >= 1 && errors == stderr.matches(header).count(),
            "{file}: only this error in:\n{stderr}"
        );
    }
}

#[cfg(test)]
mod reader_note {
    use std::path::{Path, PathBuf};
    use std::process::Command;

    /// Checks one fixture of `tests/compiler-errors/reader-note` as the `main.rs` of a crate of
    /// its own, beside trybuild's projects, and returns the compiler's output.
    pub fn check(file: &str) -> String {
        let macros = Path::new(env!("CARGO_MANIFEST_DIR"));
        let workspace = macros.parent().unwrap_or(macros);
        let target = workspace.join("target/tests/trybuild");
        let name = file.trim_end_matches(".rs").replace('_', "-");
        let project: PathBuf = workspace
            .join("target/tests/reader-note")
            .join(format!("note-{name}"));
        std::fs::create_dir_all(project.join("src")).unwrap();
        std::fs::copy(
            macros.join("tests/compiler-errors/reader-note").join(file),
            project.join("src/main.rs"),
        )
        .unwrap();
        std::fs::copy(workspace.join("Cargo.lock"), project.join("Cargo.lock")).unwrap();
        let api = workspace.join("concord-api");
        std::fs::write(
            project.join("Cargo.toml"),
            format!(
                "[package]\nname = \"note-{name}\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n\
                 [workspace]\n\n[dependencies]\nconcord = {{ package = \"concord-api\", path = {:?} }}\n",
                api.display().to_string()
            ),
        )
        .unwrap();
        let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
        let output = Command::new(cargo)
            .args(["check", "--offline", "--quiet", "--color", "never"])
            .current_dir(&project)
            .env("CARGO_TARGET_DIR", target)
            .env_remove("RUSTFLAGS")
            .output()
            .unwrap();
        assert!(!output.status.success(), "{file} compiled");
        String::from_utf8_lossy(&output.stderr).into_owned()
    }
}

/// C11.13: a declared type whose error names another problem type than the client's does not
/// compile, however it is spelled; the check meets none of the author's names.
#[test]
fn c11_13_a_stream_of_another_problem_type_is_refused_at_the_declared_type() -> std::io::Result<()>
{
    let snapshots = compiler_snapshots::CompilerSnapshots::new()?;
    let t = trybuild::TestCases::new();
    snapshots.compile_fail(&t, "tests/compiler-errors/problem-type")?;
    t.pass("tests/accepted/problem_check_isolated.rs");
    t.pass("tests/accepted/check_names_modules.rs");
    t.pass("tests/accepted/check_names_witness.rs");
    t.pass("tests/accepted/check_names_self.rs");
    Ok(())
}

#[test]
fn c1_16_rust_bounds_point_at_author_tokens() -> std::io::Result<()> {
    let snapshots = compiler_snapshots::CompilerSnapshots::new()?;
    let tests = trybuild::TestCases::new();
    snapshots.compile_fail(&tests, "tests/compiler-errors/spans")
}
/// Rust reports constant-pattern conflicts and concrete trait-bound failures.
#[test]
fn stable_rust_limits_have_compiler_diagnostics() -> std::io::Result<()> {
    let snapshots = compiler_snapshots::CompilerSnapshots::new()?;
    let tests = trybuild::TestCases::new();
    snapshots.compile_fail(&tests, "tests/compiler-errors/limits")
}

#[test]
fn c1_18_guessed_settings_get_contextual_help() {
    trybuild::TestCases::new().compile_fail("tests/diagnostics/suggestions/settings_*.rs");
}
#[test]
fn c1_16_rustc_resolves_bare_constructor_names_and_their_payloads() {
    let t = trybuild::TestCases::new();
    t.compile_fail("tests/diagnostics/suggestions/constructor_*.rs");
    t.pass("tests/accepted/*.rs");
}

#[test]
fn problem_reader_factories_are_evaluated_before_refusal_evidence_is_checked() {
    trybuild::TestCases::new().pass("tests/accepted/problem_reader_factory.rs");
}
#[test]
fn reader_expressions_can_use_question_mark_with_a_compatible_return_type() {
    trybuild::TestCases::new().pass("tests/accepted/reader_question_mark.rs");
}
