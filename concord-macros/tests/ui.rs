//! Descriptions that must compile and run, and descriptions that must be refused.
//!
//! - `ui/pass` holds programs that compile and run.
//! - `ui/fail` holds mistakes that the macro itself reports, in a directory for each kind. Its
//!   messages are the same with every recent compiler. A few cases also show an error of
//!   `rustc`, which older ones word differently, so CI does not compare them on the minimum
//!   supported version.
//! - `ui/rustc` holds mistakes that only the compiler can see. Its wording changes between
//!   releases, so these are compared with one release only, [`PINNED`].
//!
//! After a deliberate change of a message, run with `TRYBUILD=overwrite` and review the diff.

/// The compiler that rendered the snapshots in `ui/rustc`.
const PINNED: &str = "1.101";

#[test]
fn pass() {
    let tests = trybuild::TestCases::new();
    tests.pass("tests/ui/pass/*.rs");
    tests.pass("tests/ui/pass/paginate/*.rs");
}

#[test]
fn fail() {
    trybuild::TestCases::new().compile_fail("tests/ui/fail/*/*.rs");
}

#[test]
fn rustc() {
    let rustc = std::env::var_os("RUSTC").unwrap_or_else(|| "rustc".into());
    let output = std::process::Command::new(rustc)
        .arg("--version")
        .output()
        .unwrap();
    let version = String::from_utf8(output.stdout).unwrap();
    if !version.starts_with(&format!("rustc {PINNED}.")) {
        eprintln!("skipped: the snapshots are for Rust {PINNED}, and this is {version}");
        return;
    }
    trybuild::TestCases::new().compile_fail("tests/ui/rustc/*/*.rs");
}
