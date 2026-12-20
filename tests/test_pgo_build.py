"""Unit tests for tools/dev/pgo_build.py (Section 6 #4 deterministic PGO + ThinLTO tooling)."""
from __future__ import annotations

import contextlib
import io
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools" / "dev"))
import pgo_build  # noqa: E402


class TestRustflagsAndDeterminism(unittest.TestCase):
    def test_v3_lto_flags(self):
        flags = pgo_build.build_rustflags("v3-lto")
        self.assertEqual(
            flags,
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -C lto=thin -C codegen-units=1",
        )
        self.assertIn("-C target-feature=-fma", flags)
        self.assertNotIn("+fma", flags)

    def test_pgo_gen_flags(self):
        prof_dir = Path(r"C:\tmp\x4_pgo_profiles")
        flags = pgo_build.build_rustflags("pgo-gen", prof_dir=prof_dir)
        self.assertIn("-C target-cpu=x86-64-v3", flags)
        self.assertIn("-C target-feature=-fma", flags)
        self.assertIn(f"-C profile-generate={prof_dir}", flags)
        self.assertNotIn("+fma", flags)

    def test_pgo_use_flags(self):
        merged = Path(r"C:\tmp\x4_pgo_profiles\merged.profdata")
        flags = pgo_build.build_rustflags("pgo-use", merged_profdata=merged)
        self.assertIn("-C target-cpu=x86-64-v3", flags)
        self.assertIn("-C target-feature=-fma", flags)
        self.assertIn("-C lto=thin", flags)
        self.assertIn("-C codegen-units=1", flags)
        self.assertIn(f"-C profile-use={merged}", flags)
        self.assertNotIn("+fma", flags)

    def test_validate_rejects_missing_disable_fma(self):
        with self.assertRaises(pgo_build.DeterminismError):
            pgo_build.validate_rustflags("-C target-cpu=x86-64-v3 -C lto=thin -C codegen-units=1")

    def test_validate_rejects_plus_fma_variants(self):
        bad_cases = [
            "-C target-cpu=x86-64-v3 -C target-feature=+fma",
            "-C target-cpu=x86-64-v3 -C target-feature=-fma,+fma",
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -C target-feature=+fma",
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -Ctarget-feature=+fma",
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -C target-feature=+fma4",
        ]
        for bad in bad_cases:
            with self.subTest(rustflags=bad):
                with self.assertRaises(pgo_build.DeterminismError):
                    pgo_build.validate_rustflags(bad)

    def test_validate_rejects_fast_math_variants(self):
        bad_cases = [
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -ffast-math",
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -C llvm-args=-fast-math",
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -C llvm-args=-enable-unsafe-fp-math",
            "-C target-cpu=x86-64-v3 -C target-feature=-fma -C llvm-args=-fp-contract=fast",
        ]
        for bad in bad_cases:
            with self.subTest(rustflags=bad):
                with self.assertRaises(pgo_build.DeterminismError):
                    pgo_build.validate_rustflags(bad)

    def test_extra_rustflags_rejects_plus_fma(self):
        with self.assertRaises(pgo_build.DeterminismError):
            pgo_build.build_rustflags("v3-lto", extra_rustflags="-C target-feature=+fma")

    def test_extra_rustflags_allows_safe_flags(self):
        flags = pgo_build.build_rustflags("v3-lto", extra_rustflags="-C symbol-mangling-version=v0")
        self.assertIn("-C target-feature=-fma", flags)
        self.assertIn("-C symbol-mangling-version=v0", flags)


class TestIsolatedDirsAndJobCap(unittest.TestCase):
    def test_default_isolated_dirs_and_jobs_6(self):
        plan = pgo_build.create_build_plan(mode="v3-lto", dry_run=True)
        self.assertEqual(plan.env["CARGO_TARGET_DIR"], str((ROOT / ".local" / "pgo-target").resolve()))
        zig_root = (ROOT / ".local" / "pgo-zig-cache").resolve()
        self.assertEqual(plan.env["ZIG_GLOBAL_CACHE_DIR"], str(zig_root / "global"))
        self.assertEqual(plan.env["ZIG_LOCAL_CACHE_DIR"], str(zig_root / "local"))
        self.assertEqual(plan.env["CARGO_BUILD_JOBS"], "6")
        self.assertEqual(plan.env["CARGO_PROFILE_RELEASE_LTO"], "thin")
        self.assertEqual(plan.env["CARGO_PROFILE_RELEASE_CODEGEN_UNITS"], "1")
        self.assertEqual(plan.toolchain_channel, "1.94.1")

        # Verify build_native_gate.py command receives --jobs 6 and --rust.
        self.assertIn(str(ROOT / "tools" / "dev" / "build_native_gate.py"), plan.build_cmd)
        jobs_idx = plan.build_cmd.index("--jobs")
        self.assertEqual(plan.build_cmd[jobs_idx + 1], "6")
        self.assertIn("--rust", plan.build_cmd)
        self.assertIsNone(plan.merge_cmd)

    def test_pgo_use_discovers_sorted_profraw_files(self):
        with tempfile.TemporaryDirectory() as tmp:
            prof_dir = Path(tmp) / "profiles"
            prof_dir.mkdir()
            (prof_dir / "b.profraw").write_bytes(b"prof-b")
            (prof_dir / "a.profraw").write_bytes(b"prof-a")
            plan = pgo_build.create_build_plan(
                mode="pgo-use",
                prof_dir=prof_dir,
                llvm_profdata=Path("llvm-profdata"),
                zig=Path("zig"),
                dry_run=False,
            )
            self.assertIsNotNone(plan.merge_cmd)
            assert plan.merge_cmd is not None
            self.assertEqual(plan.merge_cmd[0:3], ["llvm-profdata", "merge", "-o"])
            self.assertEqual(plan.merge_cmd[3], str((prof_dir / "merged.profdata").resolve()))
            self.assertEqual(
                plan.merge_cmd[4:],
                [str((prof_dir / "a.profraw").resolve()), str((prof_dir / "b.profraw").resolve())],
            )
            self.assertIn(f"-C profile-use={(prof_dir / 'merged.profdata').resolve()}", plan.rustflags)

    def test_invalid_jobs_rejected(self):
        with self.assertRaises(ValueError):
            pgo_build.create_build_plan(mode="v3-lto", jobs=0, dry_run=True)


class TestLiveBuildGuardrails(unittest.TestCase):
    def test_refuses_when_x4_running(self):
        with tempfile.TemporaryDirectory() as tmp:
            missing_lock = Path(tmp) / "MAIN-WINDOW.txt"
            plan = pgo_build.create_build_plan(
                mode="v3-lto",
                zig=Path("zig"),
                target_dir=Path(tmp) / "target",
                zig_cache_dir=Path(tmp) / "zig-cache",
            )
            runner = mock.Mock()
            with self.assertRaises(pgo_build.BuildGuardError) as ctx:
                pgo_build.execute_plan(
                    plan,
                    dry_run=False,
                    allow_running_x4=False,
                    lock_file=missing_lock,
                    x4_running_fn=lambda: True,
                    runner=runner,
                )
            self.assertIn("X4.exe", str(ctx.exception))
            runner.assert_not_called()

    def test_refuses_when_main_window_lock_exists(self):
        with tempfile.TemporaryDirectory() as tmp:
            lock_file = Path(tmp) / "MAIN-WINDOW.txt"
            lock_file.write_text("active benchmark window\n", encoding="utf-8")
            plan = pgo_build.create_build_plan(
                mode="v3-lto",
                zig=Path("zig"),
                target_dir=Path(tmp) / "target",
                zig_cache_dir=Path(tmp) / "zig-cache",
            )
            runner = mock.Mock()
            with self.assertRaises(pgo_build.BuildGuardError) as ctx:
                pgo_build.execute_plan(
                    plan,
                    dry_run=False,
                    allow_running_x4=True,  # MAIN-WINDOW.txt still blocks even with --allow-running-x4
                    lock_file=lock_file,
                    x4_running_fn=lambda: False,
                    runner=runner,
                )
            self.assertIn("MAIN-WINDOW.txt", str(ctx.exception))
            runner.assert_not_called()

    def test_allow_running_x4_permits_live_execution_and_sanitizes_env(self):
        with tempfile.TemporaryDirectory() as tmp:
            missing_lock = Path(tmp) / "MAIN-WINDOW.txt"
            plan = pgo_build.create_build_plan(
                mode="v3-lto",
                zig=Path("zig"),
                target_dir=Path(tmp) / "target",
                zig_cache_dir=Path(tmp) / "zig-cache",
            )
            runner = mock.Mock()
            with mock.patch.dict(
                os.environ,
                {
                    "RUSTFLAGS": "-C target-feature=+fma -ffast-math",
                    "CARGO_ENCODED_RUSTFLAGS": "-C\x1ftarget-feature=+fma",
                },
                clear=False,
            ):
                rc = pgo_build.execute_plan(
                    plan,
                    dry_run=False,
                    allow_running_x4=True,
                    lock_file=missing_lock,
                    x4_running_fn=lambda: True,
                    runner=runner,
                )
            self.assertEqual(rc, 0)
            runner.assert_called_once()
            called_cmd, called_kwargs = runner.call_args.args[0], runner.call_args.kwargs
            self.assertEqual(called_cmd, plan.build_cmd)
            child_env = called_kwargs["env"]
            self.assertEqual(child_env["RUSTFLAGS"], plan.rustflags)
            self.assertNotIn("+fma", child_env["RUSTFLAGS"])
            self.assertNotIn("CARGO_ENCODED_RUSTFLAGS", child_env)
            if os.name == "nt":
                self.assertEqual(
                    called_kwargs.get("creationflags"),
                    getattr(subprocess, "IDLE_PRIORITY_CLASS", 0x00000040),
                )


class TestDryRunCLI(unittest.TestCase):
    def test_dry_run_all_modes_exit_zero_without_spawning_compilers(self):
        for mode in ("v3-lto", "pgo-gen", "pgo-use"):
            with self.subTest(mode=mode):
                stdout = io.StringIO()
                stderr = io.StringIO()
                with (
                    mock.patch.object(
                        subprocess,
                        "run",
                        side_effect=AssertionError("dry-run must never spawn subprocesses"),
                    ),
                    contextlib.redirect_stdout(stdout),
                    contextlib.redirect_stderr(stderr),
                ):
                    rc = pgo_build.main(["--mode", mode, "--dry-run"])
                self.assertEqual(rc, 0, msg=stderr.getvalue())
                output = stdout.getvalue()
                self.assertIn(f"mode: {mode}", output)
                self.assertIn("RUSTFLAGS=", output)
                self.assertIn("-C target-cpu=x86-64-v3", output)
                self.assertIn("-C target-feature=-fma", output)
                self.assertIn("CARGO_TARGET_DIR=", output)
                self.assertIn("CARGO_BUILD_JOBS=6", output)
                self.assertIn("ZIG_GLOBAL_CACHE_DIR=", output)
                self.assertIn("ZIG_LOCAL_CACHE_DIR=", output)
                self.assertIn("build_native_gate.py", output)
                if mode == "pgo-gen":
                    self.assertIn("-C profile-generate=", output)
                elif mode == "pgo-use":
                    self.assertIn("merge_cmd:", output)
                    self.assertIn("merge -o", output)
                    self.assertIn("-C profile-use=", output)

    def test_dry_run_still_rejects_forbidden_rustflags(self):
        stdout = io.StringIO()
        stderr = io.StringIO()
        with (
            mock.patch.object(
                subprocess,
                "run",
                side_effect=AssertionError("must not spawn subprocesses"),
            ),
            contextlib.redirect_stdout(stdout),
            contextlib.redirect_stderr(stderr),
        ):
            rc = pgo_build.main(
                ["--mode", "v3-lto", "--dry-run", "--extra-rustflags", "-C target-feature=+fma"]
            )
        self.assertEqual(rc, 2)
        self.assertIn("DETERMINISM ERROR", stderr.getvalue())

    def test_cli_live_build_returns_nonzero_when_lock_present(self):
        with tempfile.TemporaryDirectory() as tmp:
            lock_file = Path(tmp) / "MAIN-WINDOW.txt"
            lock_file.write_text("locked\n", encoding="utf-8")
            stderr = io.StringIO()
            with (
                mock.patch.object(
                    subprocess,
                    "run",
                    side_effect=AssertionError("blocked live build must not spawn subprocesses"),
                ),
                contextlib.redirect_stderr(stderr),
            ):
                rc = pgo_build.main(
                    [
                        "--mode",
                        "v3-lto",
                        "--zig",
                        "zig",
                        "--lock-file",
                        str(lock_file),
                    ]
                )
            self.assertEqual(rc, 1)
            self.assertIn("BUILD GUARD ERROR", stderr.getvalue())


if __name__ == "__main__":
    unittest.main()
