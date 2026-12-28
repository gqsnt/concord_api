"""Mutation-runner infrastructure regressions; no Cargo commands are launched."""

from contextlib import redirect_stdout
import io
import fcntl
import json
import os
from pathlib import Path
from types import SimpleNamespace
import sys
import select
import subprocess
import tempfile
import unittest
from unittest.mock import patch

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
import mutate
import matrix
from links import anchors


def diagnostic(level="error", spans=None):
    if spans is None:
        spans = [dict(file_name="src/lib.rs", line_start=12, is_primary=True)]
    return json.dumps(dict(reason="compiler-message",
                           message=dict(level=level, message="mismatched types", spans=spans)))


class RunnerTests(unittest.TestCase):
    def setUp(self):
        target = mutate.REPO_ROOT / "target"
        target.mkdir(exist_ok=True)
        self.temporary = tempfile.TemporaryDirectory(dir=target, prefix="mutation-runner-")
        self.addCleanup(self.temporary.cleanup)
        self.root = Path(self.temporary.name)
        (self.root / "source/concord-core/src").mkdir(parents=True)
        (self.root / "source/concord-core/src/lib.rs").write_text("unmutated source")
        (self.root / "source/docs/reference").mkdir(parents=True)
        (self.root / "source/docs/reference/messages.md").write_text("macro catalogue fixture")
        (self.root / "rustlib").mkdir()

    def args(self, sockets=False):
        return SimpleNamespace(packages=["all"], exclude_test_target=[], skip_test=[],
                               build_timeout=10, timeout=10, with_sockets=sockets)

    def invoke(self, command, cwd, env, log, timeout):
        if command[0] == "cargo":
            packages = [{"name": "concord-core", "id": "core", "targets": []},
                        {"name": "concord-testkit", "id": "kit", "targets": [
                            {"name": "server", "kind": ["test"]}]}]
            log.write_text(json.dumps({"workspace_members": ["core", "kit"], "packages": packages}) + "\n")
        else:
            log.write_text(str(self.root / "rustlib") + "\n")
        return 0, False

    def test_a_killed_runs_mutated_build_is_never_reused(self):
        poison = self.root / "worker-1/target/debug/mutated-binary"
        poison.parent.mkdir(parents=True)
        poison.write_text("compiled mutated source, misleading old mtime")
        with patch.dict(os.environ), patch.object(mutate, "ROOT", self.root), patch.object(mutate, "invoke", self.invoke):
            os.environ.pop("CARGO_BUILD_JOBS", None)
            worker = mutate.Worker(1, self.args())
        self.assertFalse(poison.exists())
        self.assertEqual((worker.source / "concord-core/src/lib.rs").read_text(), "unmutated source")
        self.assertEqual((worker.source / "docs/reference/messages.md").read_text(), "macro catalogue fixture")
        self.assertEqual(worker.rustlib, str(self.root / "rustlib"))
        self.assertEqual(worker.env["CARGO_BUILD_JOBS"], "4")

    def test_socket_target_is_excluded_only_without_the_explicit_flag(self):
        for sockets in (False, True):
            args = self.args(sockets)
            with patch.object(mutate, "ROOT", self.root), patch.object(mutate, "invoke", self.invoke):
                mutate.Worker(1, args)
            self.assertEqual("concord-testkit::server" in args.exclude_test_target, not sockets)

    def test_root_snapshot_keeps_nested_members_and_docs_without_build_or_git_data(self):
        source = self.root / "source"
        for name in ("Cargo.toml", "tests/tour/src/lib.rs", "docs/reference/contracts.md",
                     "target/debug/output", ".git/config", "tests/tour/target/output"):
            path = source / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(name)
        destination = self.root / "snapshot"
        mutate.copy_sources(source, destination)
        for name in ("Cargo.toml", "tests/tour/src/lib.rs", "docs/reference/contracts.md"):
            self.assertEqual((destination / name).read_text(), name)
        for name in ("target", ".git", "tests/tour/target"):
            self.assertFalse((destination / name).exists())

    def test_cargo_and_test_children_keep_the_invocation_lock_after_parent_death(self):
        ready, release, done = [self.root / name for name in ("ready", "release", "done")]
        for path in (ready, release, done):
            os.mkfifo(path)
        ready_fd = os.open(ready, os.O_RDWR | os.O_NONBLOCK)
        done_fd = os.open(done, os.O_RDWR | os.O_NONBLOCK)
        child = """
import os, sys
release = os.open(sys.argv[3], os.O_RDWR)
with open(sys.argv[2], 'w') as ready:
    ready.write(str(os.getpid()))
os.read(release, 1)
os.close(int(sys.argv[1]))
with open(sys.argv[4], 'w') as done:
    done.write('released')
"""
        launcher = """
import fcntl, os, pathlib, sys
sys.path.insert(0, sys.argv[1])
import mutate
root = pathlib.Path(sys.argv[2])
with (root / 'lock').open('a') as lock:
    fcntl.flock(lock, fcntl.LOCK_EX)
    mutate.RUN_LOCK_FD = lock.fileno()
    mutate.invoke([sys.executable, '-c', sys.argv[3], str(lock.fileno()),
                   str(root / 'ready'), str(root / 'release'), str(root / 'done')],
                  root, os.environ.copy(), root / 'child.log', 10)
"""
        parent = subprocess.Popen([sys.executable, "-B", "-c", launcher,
                                   str(Path(mutate.__file__).parent), str(self.root), child],
                                  stdout=subprocess.DEVNULL, stderr=subprocess.PIPE)
        child_pid = None
        released = False
        try:
            self.assertTrue(select.select([ready_fd], [], [], 10)[0], "child did not become ready")
            child_pid = int(os.read(ready_fd, 64))
            parent.kill()  # SIGKILL bypasses the runner's Python cleanup.
            parent.wait(timeout=10)
            with (self.root / "lock").open("a") as contender:
                with self.assertRaises(BlockingIOError):
                    fcntl.flock(contender, fcntl.LOCK_EX | fcntl.LOCK_NB)
                with release.open("wb") as unblock:
                    unblock.write(b"x")
                self.assertTrue(select.select([done_fd], [], [], 10)[0], "child did not release its lock")
                released = os.read(done_fd, 64) == b"released"
                self.assertTrue(released)
                fcntl.flock(contender, fcntl.LOCK_EX | fcntl.LOCK_NB)
        finally:
            if parent.poll() is None:
                parent.kill()
            parent.communicate(timeout=10)
            if child_pid is not None and not released:
                try:
                    os.kill(child_pid, 9)
                except ProcessLookupError:
                    pass
            os.close(ready_fd)
            os.close(done_fd)

    def test_catalogue_anchors_and_socket_contract_are_current(self):
        catalogue = mutate.catalog()
        for item in catalogue:
            source = (mutate.REPO_ROOT / item["file"]).read_text()
            self.assertEqual(source.count(item["find"]), 1, item["id"])
        by_id = {item["id"]: item for item in catalogue}
        self.assertTrue(by_id["M46"]["requires_sockets"])
        self.assertIn("C2.16", by_id["M92"]["contract"])
        self.assertNotEqual(mutate.DEFAULT_PACKAGES, ("all",))

    def test_macro_growth_mutations_opt_in_without_changing_default_packages(self):
        self.assertNotIn("concord-macros", mutate.DEFAULT_PACKAGES)
        by_id = {item["id"]: item for item in mutate.catalog()}
        for ident in ("M255", "M256", "M257", "M258"):
            self.assertIn("macro-growth", by_id[ident].get("checks", ()), ident)

    def test_call_mutations_select_test_targets_without_changing_default_packages(self):
        self.assertNotIn("concord-macros", mutate.DEFAULT_PACKAGES)
        self.assertNotIn("tour-gen", mutate.DEFAULT_PACKAGES)
        self.assertEqual(mutate.EXTRA_TEST_TARGETS, {
            "macro-unit": ("concord-macros", "--lib"),
            "macro-compiler": ("concord-macros", "--test", "compiler", "--test", "call_rules",
                               "--test", "call_surface"),
            "generated-tour": ("tour-gen", "--lib", "--tests"),
        })
        by_id = {item["id"]: item for item in mutate.catalog()}
        self.assertEqual(by_id["M263"]["checks"], ["macro-unit"])
        self.assertEqual(by_id["M271"]["checks"], ["macro-compiler"])
        self.assertEqual(by_id["M275"]["checks"], ["generated-tour"])
        self.assertEqual(by_id["M280"]["checks"], ["macro-unused-calls"])

    def test_watchdog_expiry_is_inconclusive_and_real_failures_are_caught(self):
        args = self.args(sockets=True)
        args.build_timeout = 420
        mutation = dict(id="M99", area="test", file="concord-core/src/lib.rs",
                        find="unmutated", replace="mutated", checks=["macro-compiler"])
        with patch.object(mutate, "ROOT", self.root), patch.object(mutate, "invoke", self.invoke):
            worker = mutate.Worker(1, args)
        source = worker.source / mutation["file"]
        artifact = dict(reason="compiler-artifact", executable="/fake-test",
                        filenames=[], profile={"test": True}, package_id="core",
                        target={"name": "dummy"},
                        manifest_path=str(worker.source / "concord-core/Cargo.toml"))

        for stage, reason, expected in (
                ("build-timeout", "build timeout", "inconclusive"),
                ("runtime-timeout", "timeout in concord-core::dummy", "inconclusive"),
                ("probe-timeout", "macro-compiler regression check (timeout)", "inconclusive"),
                ("build-exit", "build: exit 101, no rustc error with a source span", "inconclusive"),
                ("runtime-exit", "concord-core::dummy: exit 1, no libtest failure", "inconclusive"),
                ("runtime-signal", "concord-core::dummy: killed by signal 9", "inconclusive"),
                ("probe-exit", "macro-compiler: exit 1, no probe assertion or diagnostic", "inconclusive"),
                ("probe-launch", "check-macro-compiler.log: missing cargo", "inconclusive"),
                ("compile-error", "compile error", "caught"),
                ("test-failure", "concord-core::dummy::check_contract", "caught"),
                ("probe-failure", "macro-compiler regression check", "caught")):
            with self.subTest(stage=stage):
                budgets = []

                def invoke(command, cwd, env, log, timeout):
                    budgets.append(timeout)
                    if command[:2] == ["cargo", "test"] and "--no-run" in command:
                        if stage == "build-timeout":
                            return -9, True
                        if stage == "build-exit":
                            log.write_text("error: could not compile package\n")
                            return 101, False
                        if stage == "compile-error":
                            log.write_text(diagnostic() + "\n")
                            return 101, False
                        log.write_text(json.dumps(artifact) + "\n")
                        return 0, False
                    if command[0] == "/fake-test":
                        self.assertIn(str(self.root / "rustlib"), env["LD_LIBRARY_PATH"].split(os.pathsep))
                        if stage == "runtime-timeout":
                            return -9, True
                        if stage == "runtime-exit":
                            return 1, False
                        if stage in ("test-failure", "runtime-signal"):
                            log.write_text("test check_contract ... FAILED\n")
                            return (-9 if stage == "runtime-signal" else 101), False
                        log.write_text("test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out\n")
                        return 0, False
                    self.assertIn("--message-format=json", command)
                    if stage == "probe-launch":
                        raise OSError("missing cargo")
                    if stage == "probe-exit":
                        return 1, False
                    log.write_text("test check_contract ... FAILED\n")
                    return (-9, True) if stage == "probe-timeout" else (101, False)

                with patch.object(mutate, "ROOT", self.root), patch.object(mutate, "invoke", invoke):
                    result = worker.mutate(mutation)
                self.assertEqual(result["status"], expected)
                self.assertEqual(result["reason"], reason)
                self.assertEqual(source.read_text(), "unmutated source")
                self.assertEqual(budgets[0], 420)
                if len(budgets) > 1:
                    self.assertEqual(budgets[1], 10)
                if len(budgets) > 2:
                    self.assertEqual(budgets[2], 420)
                    self.assertEqual(result["passed"], 1)

    def test_build_rejection_requires_a_rustc_error_at_a_source_location(self):
        for output in ("error[E0308]: mismatched types", "{broken", diagnostic("warning"),
                       diagnostic(spans=[]), diagnostic(spans=[{}]), diagnostic(spans=[None]),
                       diagnostic(spans=[dict(file_name="", line_start=1)]),
                       diagnostic(spans=[dict(file_name="lib.rs", line_start=0)]),
                       diagnostic().replace("compiler-message", "compiler-artifact")):
            with self.subTest(output=output), self.assertRaises(mutate.Inconclusive):
                mutate.check_exit(101, output, "build")
        self.assertEqual(mutate.check_exit(101, diagnostic(), "build"), "compile error")

    def test_probe_evidence_is_specific_to_the_command(self):
        assertion = ("FAIL: test_surface (tools.test_public_surface.ReleaseContracts.test_surface)\n"
                     "Traceback (most recent call last):\nAssertionError: mismatch\n"
                     "Ran 11 tests in 0.003s\n\nFAILED (failures=1)\n")
        panic = "thread 'main' (12) panicked at ../../concord-api/benches/macro_get.rs:106:9:\n"
        rust_failure = "test check_contract ... FAILED\n"
        for stage in mutate.EXTRA_CHECKS:
            for output in ("", "Traceback (most recent call last):\nOSError: disk full",
                           "error: could not compile", "FAILED", "test result: ok. 1 passed; 0 failed;"):
                with self.subTest(stage=stage, output=output), self.assertRaises(mutate.Inconclusive):
                    mutate.check_exit(1, output, stage)
            if stage in ("surface", "docs-pages", "allocations"):
                with self.subTest(stage=stage), self.assertRaises(mutate.Inconclusive):
                    mutate.check_exit(1, rust_failure, stage)
            else:
                for evidence in (rust_failure, diagnostic(), "test result: FAILED. 2 passed; 1 failed;"):
                    self.assertEqual(mutate.check_exit(101, evidence, stage), f"{stage} regression check")
        for stage, output in (
                ("surface", assertion),
                ("docs-pages", "DOCS: missing concord::arg::Arg page\n"),
                ("docs-pages", "DOCS: Arg blanket implementations became visible in struct.Sending.html\n"),
                ("docs-core", "test src/retry.rs - retry::tries (line 117) - compile fail ... FAILED\n"),
                ("allocations", panic + "allocation regression: 24 added\n"),
                ("allocations", panic + "scalar template storage allocated an extra collection\n"),
                ("allocations", panic + "ordinary stream construction allocated 4 times; legacy construction needs 2\n"),
                ("allocations", diagnostic())):
            with self.subTest(stage=stage, output=output):
                self.assertEqual(mutate.check_exit(1, output, stage), f"{stage} regression check")
        for stage, output in (
                ("surface", assertion.replace("AssertionError", "OSError")),
                ("surface", assertion.replace("failures=1", "failures=1, errors=1")),
                ("surface", "Traceback (most recent call last):\nAssertionError: harness broke"),
                ("docs-pages", "DOCS: 1 name-only comments\nerror: cargo failed"),
                ("allocations", panic + "called Result::unwrap() on an Err value"),
                ("macro-unit", "test result: FAILED. 0 passed; 0 failed;")):
            with self.subTest(stage=stage, output=output), self.assertRaises(mutate.Inconclusive):
                mutate.check_exit(1, output, stage)

    def test_process_failure_overrides_partial_evidence(self):
        for stage, output in (("build", diagnostic()), ("core::unit", "test a ... FAILED"),
                              ("macro-compiler", "test a ... FAILED")):
            for code, detail in ((-9, ""), (137, ""), (101, "(signal: 9, SIGKILL: kill)"),
                                 (101, "error: failed to download dependency"),
                                 (1, "Traceback (most recent call last):\nValueError: broken probe"),
                                 (101, "Operation not permitted (os error 1)"),
                                 (101, 'Os { code: 1, kind: PermissionDenied, message: "denied" }')):
                with self.subTest(stage=stage, code=code, detail=detail), self.assertRaises(mutate.Inconclusive):
                    mutate.check_exit(code, output + "\n" + detail, stage)

    def test_inconclusive_mutation_and_baseline_are_release_failures(self):
        args = self.args(sockets=True)
        args.jobs = 1
        mutation = dict(id="M99", area="test", checks=[])
        result = dict(id="M99", area="test", status="inconclusive",
                      reason="build timeout", passed=0, skipped=0, seconds=1)
        with patch.object(mutate, "ROOT", self.root), patch.object(mutate, "RUN_LOCK_FD", None), \
                patch.object(mutate, "copy_sources"), patch.object(mutate, "Worker") as worker:
            worker.return_value.suite.return_value = (None, 1, 0)
            worker.return_value.mutate.return_value = result
            with redirect_stdout(io.StringIO()) as output:
                self.assertEqual(mutate.run(args, [mutation]), 1)
            self.assertIn("inconclusive: 1", output.getvalue())
            self.assertEqual(json.loads((self.root / "last-run.json").read_text())["results"], [result])

            worker.reset_mock()
            worker.return_value.suite.side_effect = mutate.WatchdogTimeout("build timeout")
            with self.assertRaisesRegex(mutate.RunnerError, "baseline-1 failed: build timeout"):
                mutate.run(args, [mutation])
            worker.return_value.mutate.assert_not_called()
            self.assertEqual(json.loads((self.root / "last-run.json").read_text())["baselines"][0]["failure"],
                             "build timeout")

    def test_default_build_watchdog_leaves_runtime_deadline_unchanged(self):
        with patch.object(sys, "argv", ["mutate.py", "M01"]), patch.object(mutate, "run", return_value=0) as run:
            self.assertEqual(mutate.main(), 0)
            args = run.call_args.args[0]
            self.assertEqual(args.build_timeout, 420)
            self.assertEqual(args.timeout, 10)

    def test_listing_needs_no_baseline_build(self):
        with patch.object(sys, "argv", ["mutate.py", "--list"]), redirect_stdout(io.StringIO()), patch.object(mutate, "run") as run:
            self.assertEqual(mutate.main(), 0)
            run.assert_not_called()

    def test_contract_references_name_current_contracts_or_page_headings(self):
        root = mutate.REPO_ROOT
        known = {item.number for item in matrix.read_contracts(root / "docs/reference/contracts.md")}
        for item in mutate.catalog():
            reference = item["contract"]
            with self.subTest(mutation=item["id"], reference=reference):
                if "#" in reference:
                    page, heading = reference.split("#", 1)
                    self.assertIn(heading, anchors(root / page))
                else:
                    self.assertRegex(reference, r"^C\d+\.\d+(?:, C\d+\.\d+)*$")
                    self.assertLessEqual(set(reference.split(", ")), known)


if __name__ == "__main__":
    unittest.main()
