"""Deterministic PGO + ThinLTO + x86-64-v3 (-fma) build orchestrator for x4lan_gate_64.dll.

Implements Section 6 #4 of docs/PERFORMANCE-60HZ-PLAN.md on top of tools/dev/build_native_gate.py
without modifying existing build scripts or Cargo.toml.

Modes:
  v3-lto     Build with -C target-cpu=x86-64-v3 -C target-feature=-fma -C lto=thin -C codegen-units=1
  pgo-gen    Build an instrumented x4lan_gate_64.dll with -C profile-generate=<prof_dir>
             (enables MSVC /GS + libuuid.a shim automatically for zig cc linking)
  pgo-merge  Merge collected .profraw files via llvm-profdata into merged.profdata (no build)
  pgo-use    Build final PGO + ThinLTO + x86-64-v3 (-fma) x4lan_gate_64.dll using --profdata
             (auto-merges .profraw files first if --profdata does not yet exist)

Lockstep determinism & machine-hygiene guardrails:
  - Strictly enforces -C target-feature=-fma and rejects +fma / fast-math flags.
  - Defaults to isolated .local/pgo-target and .local/pgo-zig-cache directories.
  - Defaults to -j 6 (CARGO_BUILD_JOBS=6) and Windows IDLE_PRIORITY_CLASS.
  - Refuses live builds if X4.exe is running (unless --allow-running-x4) or if
    C:\\x4ls-locks\\MAIN-WINDOW.txt exists.
"""
from __future__ import annotations

import argparse
from dataclasses import dataclass
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
RUST_DIR = ROOT / "src" / "native" / "rust"
RUST_TOOLCHAIN_TOML = RUST_DIR / "rust-toolchain.toml"
RUST_TARGET = "x86_64-pc-windows-msvc"
BUILD_NATIVE_GATE = ROOT / "tools" / "dev" / "build_native_gate.py"

MAIN_WINDOW_LOCK = Path(r"C:\x4ls-locks\MAIN-WINDOW.txt")
DEFAULT_JOBS = 6
DEFAULT_TARGET_DIR = ROOT / ".local" / "pgo-target"
DEFAULT_ZIG_CACHE_DIR = ROOT / ".local" / "pgo-zig-cache"
DEFAULT_PROF_DIR = ROOT / ".local" / "pgo-profiles"
MODES = ("v3-lto", "pgo-gen", "pgo-merge", "pgo-use")
BUILD_MODES = ("v3-lto", "pgo-gen", "pgo-use")

_FORBIDDEN_SUBSTRINGS = (
    "fast-math",
    "fast_math",
    "unsafe-fp-math",
    "fp-contract=fast",
)
_PROFILE_OPT_PREFIXES = ("profile-generate=", "profile-use=")


class DeterminismError(ValueError):
    """Raised when RUSTFLAGS violates lockstep floating-point determinism invariants."""


class BuildGuardError(RuntimeError):
    """Raised when a live-build safety guardrail blocks execution."""


@dataclass(frozen=True)
class BuildPlan:
    """Complete, sanitized build plan for a single PGO/LTO build invocation."""

    mode: str
    rustflags: str
    env: dict[str, str]
    prof_dir: Path
    merged_profdata: Path
    merge_cmd: list[str] | None
    build_cmd: list[str] | None
    toolchain_channel: str | None
    idle_priority: bool


def read_pinned_toolchain(toolchain_toml: Path = RUST_TOOLCHAIN_TOML) -> dict[str, str]:
    """Read pinned channel and target from src/native/rust/rust-toolchain.toml."""
    info: dict[str, str] = {"target": RUST_TARGET}
    if not toolchain_toml.is_file():
        return info
    text = toolchain_toml.read_text(encoding="utf-8")
    try:
        import tomllib

        data = tomllib.loads(text)
        tc = data.get("toolchain", {})
        if isinstance(tc.get("channel"), str):
            info["channel"] = tc["channel"]
        targets = tc.get("targets")
        if isinstance(targets, list) and targets and isinstance(targets[0], str):
            info["target"] = targets[0]
        return info
    except ImportError:
        pass
    m_chan = re.search(r'^\s*channel\s*=\s*"([^"]+)"', text, re.MULTILINE)
    if m_chan:
        info["channel"] = m_chan.group(1)
    m_tgt = re.search(r'^\s*targets\s*=\s*\[\s*"([^"]+)"', text, re.MULTILINE)
    if m_tgt:
        info["target"] = m_tgt.group(1)
    return info


def validate_rustflags(rustflags: str) -> str:
    """Enforce lockstep IEEE-754 determinism invariants on RUSTFLAGS.

    Requirements:
      1. Must explicitly disable FMA contraction via `-C target-feature=-fma`
         (or `-fma` inside a `-C target-feature=...` list).
      2. Must never enable `+fma` / `+fma4`.
      3. Must never enable `fast-math`, `unsafe-fp-math`, or `fp-contract=fast`.
    """
    tokens = rustflags.split()
    if not tokens:
        raise DeterminismError("RUSTFLAGS must not be empty; -C target-feature=-fma is required.")

    has_disable_fma = False
    i = 0
    while i < len(tokens):
        tok = tokens[i]
        codegen_opt: str | None = None
        if tok == "-C" and i + 1 < len(tokens):
            codegen_opt = tokens[i + 1]
            i += 2
        elif tok.startswith("-C") and len(tok) > 2:
            codegen_opt = tok[2:]
            i += 1
        else:
            lower_tok = tok.lower()
            if "+fma" in lower_tok:
                raise DeterminismError(
                    f"Forbidden FMA enablement in RUSTFLAGS token {tok!r}; "
                    "lockstep determinism requires -C target-feature=-fma."
                )
            for forbidden in _FORBIDDEN_SUBSTRINGS:
                if forbidden in lower_tok:
                    raise DeterminismError(
                        f"Forbidden non-deterministic float flag {forbidden!r} in RUSTFLAGS token {tok!r}."
                    )
            i += 1
            continue

        # Profile paths may contain arbitrary directory names; do not inspect the path payload.
        if codegen_opt.startswith(_PROFILE_OPT_PREFIXES):
            continue

        lower_opt = codegen_opt.lower()
        if "+fma" in lower_opt:
            raise DeterminismError(
                f"Forbidden FMA enablement in RUSTFLAGS option -C {codegen_opt!r}; "
                "lockstep determinism requires -C target-feature=-fma."
            )
        for forbidden in _FORBIDDEN_SUBSTRINGS:
            if forbidden in lower_opt:
                raise DeterminismError(
                    f"Forbidden non-deterministic float flag {forbidden!r} in RUSTFLAGS option -C {codegen_opt!r}."
                )

        if lower_opt.startswith("target-feature="):
            features = [f.strip() for f in lower_opt.split("=", 1)[1].split(",") if f.strip()]
            for feat in features:
                if feat.startswith("+fma"):
                    raise DeterminismError(
                        f"Forbidden feature {feat!r} in -C {codegen_opt!r}; "
                        "lockstep determinism requires -C target-feature=-fma."
                    )
                if feat == "-fma":
                    has_disable_fma = True

    if not has_disable_fma:
        raise DeterminismError(
            "RUSTFLAGS must strictly contain -C target-feature=-fma to preserve "
            "cross-CPU IEEE-754 lockstep determinism."
        )
    return " ".join(tokens)


def build_rustflags(
    mode: str,
    *,
    prof_dir: Path | None = None,
    merged_profdata: Path | None = None,
    extra_rustflags: str = "",
) -> str:
    """Construct and validate deterministic RUSTFLAGS for the requested build mode."""
    if mode not in BUILD_MODES:
        raise ValueError(f"Unsupported build mode {mode!r}; expected one of {', '.join(BUILD_MODES)}.")

    parts = ["-C", "target-cpu=x86-64-v3", "-C", "target-feature=-fma"]
    if mode == "v3-lto":
        parts += ["-C", "lto=thin", "-C", "codegen-units=1"]
    elif mode == "pgo-gen":
        if prof_dir is None:
            raise ValueError("pgo-gen mode requires prof_dir.")
        parts += ["-C", f"profile-generate={prof_dir}"]
    elif mode == "pgo-use":
        if merged_profdata is None:
            raise ValueError("pgo-use mode requires merged_profdata.")
        parts += [
            "-C",
            "lto=thin",
            "-C",
            "codegen-units=1",
            "-C",
            f"profile-use={merged_profdata}",
            "-C",
            "llvm-args=-pgo-warn-missing-function=false",
        ]

    extra = extra_rustflags.strip()
    if extra:
        parts.extend(extra.split())

    return validate_rustflags(" ".join(parts))


def is_x4_running() -> bool:
    """Return True if X4.exe is currently running on Windows."""
    if os.name != "nt":
        return False
    try:
        res = subprocess.run(
            ["tasklist", "/FI", "IMAGENAME eq X4.exe", "/FO", "CSV", "/NH"],
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError:
        return False
    for line in res.stdout.splitlines():
        cleaned = line.strip()
        if cleaned.lower().startswith('"x4.exe"'):
            return True
    return False


def check_live_build_guardrails(
    *,
    allow_running_x4: bool = False,
    lock_file: Path = MAIN_WINDOW_LOCK,
    x4_running_fn=None,
) -> None:
    """Refuse to start a live build during a benchmark window or while X4.exe is running."""
    if lock_file.exists():
        raise BuildGuardError(
            f"Refusing to start live build: benchmark/window lock exists at {lock_file}."
        )
    if not allow_running_x4:
        checker = x4_running_fn if x4_running_fn is not None else is_x4_running
        if checker():
            raise BuildGuardError(
                "Refusing to start live build: X4.exe is currently running. "
                "Close X4.exe first, or pass --allow-running-x4 for non-local testing."
            )


def discover_profraw_files(prof_dir: Path) -> list[Path]:
    """Return deterministically sorted .profraw files inside prof_dir."""
    if not prof_dir.is_dir():
        return []
    return sorted(p for p in prof_dir.glob("*.profraw") if p.is_file())


def llvm_tools_install_hint(toolchain_channel: str | None = None) -> str:
    """Return the exact rustup command to install llvm-tools for the pinned toolchain."""
    if toolchain_channel:
        return f"rustup component add llvm-tools --toolchain {toolchain_channel}-{RUST_TARGET}"
    return "rustup component add llvm-tools"


def resolve_llvm_profdata(
    explicit: Path | None = None,
    *,
    toolchain_channel: str | None = None,
    dry_run: bool = False,
) -> str:
    """Locate llvm-profdata without spawning any compiler."""
    if explicit is not None:
        return str(explicit)
    found = shutil.which("llvm-profdata")
    if found:
        return found
    if toolchain_channel:
        rustup_home = Path(os.environ.get("RUSTUP_HOME", Path.home() / ".rustup"))
        exe_name = "llvm-profdata.exe" if os.name == "nt" else "llvm-profdata"
        candidate = (
            rustup_home
            / "toolchains"
            / f"{toolchain_channel}-{RUST_TARGET}"
            / "lib"
            / "rustlib"
            / RUST_TARGET
            / "bin"
            / exe_name
        )
        if candidate.is_file():
            return str(candidate)
    if dry_run:
        return "llvm-profdata"
    hint = llvm_tools_install_hint(toolchain_channel)
    raise FileNotFoundError(
        f"Could not locate llvm-profdata. Install the Rust llvm-tools component "
        f"({hint}) or pass --llvm-profdata <path>."
    )


def resolve_zig(explicit: Path | None = None, *, dry_run: bool = False) -> str:
    """Locate Zig 0.15.2 without spawning it."""
    if explicit is not None:
        return str(explicit)
    env_zig = os.environ.get("X4LAN_ZIG")
    if env_zig:
        return env_zig
    which_zig = shutil.which("zig")
    if which_zig:
        return which_zig
    if dry_run:
        return "zig"
    raise FileNotFoundError(
        "Zig 0.15.2 is required by build_native_gate.py; supply --zig or set X4LAN_ZIG."
    )


def create_build_plan(
    *,
    mode: str,
    zig: Path | None = None,
    jobs: int = DEFAULT_JOBS,
    target_dir: Path = DEFAULT_TARGET_DIR,
    zig_cache_dir: Path = DEFAULT_ZIG_CACHE_DIR,
    prof_dir: Path = DEFAULT_PROF_DIR,
    merged_profdata: Path | None = None,
    llvm_profdata: Path | None = None,
    skip_merge: bool = False,
    extra_rustflags: str = "",
    rust_modules: str = "",
    c_modules: str = "",
    c_x86_64_v3: bool = False,
    run_tests: bool = False,
    native_image: Path | None = None,
    idle_priority: bool = True,
    dry_run: bool = False,
) -> BuildPlan:
    """Assemble a validated, sanitized BuildPlan for v3-lto, pgo-gen, pgo-merge, or pgo-use."""
    if mode not in MODES:
        raise ValueError(f"Unsupported mode {mode!r}; expected one of {', '.join(MODES)}.")
    if jobs < 1:
        raise ValueError(f"--jobs must be >= 1, got {jobs}.")
    if native_image is not None and not run_tests:
        raise ValueError("--native-image requires --test.")

    toolchain = read_pinned_toolchain()
    toolchain_channel = toolchain.get("channel")

    resolved_target = Path(target_dir).resolve()
    resolved_zig_cache = Path(zig_cache_dir).resolve()
    zig_global_cache = resolved_zig_cache / "global"
    zig_local_cache = resolved_zig_cache / "local"
    resolved_prof_dir = Path(prof_dir).resolve()
    explicit_profdata = merged_profdata is not None
    resolved_merged = (
        Path(merged_profdata).resolve()
        if explicit_profdata
        else resolved_prof_dir / "merged.profdata"
    )

    if mode == "pgo-merge":
        profdata_bin = resolve_llvm_profdata(
            llvm_profdata,
            toolchain_channel=toolchain_channel,
            dry_run=dry_run,
        )
        profraws = discover_profraw_files(resolved_prof_dir)
        if profraws:
            merge_cmd = [profdata_bin, "merge", "-o", str(resolved_merged), *(str(p) for p in profraws)]
        elif dry_run:
            merge_cmd = [
                profdata_bin,
                "merge",
                "-o",
                str(resolved_merged),
                str(resolved_prof_dir / "*.profraw"),
            ]
        else:
            raise FileNotFoundError(
                f"No .profraw files found in {resolved_prof_dir}. "
                "Run a --mode pgo-gen build and benchmark session first."
            )
        return BuildPlan(
            mode=mode,
            rustflags="",
            env={"CARGO_BUILD_JOBS": str(jobs)},
            prof_dir=resolved_prof_dir,
            merged_profdata=resolved_merged,
            merge_cmd=merge_cmd,
            build_cmd=None,
            toolchain_channel=toolchain_channel,
            idle_priority=idle_priority,
        )

    rustflags = build_rustflags(
        mode,
        prof_dir=resolved_prof_dir,
        merged_profdata=resolved_merged,
        extra_rustflags=extra_rustflags,
    )

    env = {
        "RUSTFLAGS": rustflags,
        "CARGO_TARGET_DIR": str(resolved_target),
        "CARGO_BUILD_JOBS": str(jobs),
        "CARGO_PROFILE_RELEASE_LTO": "off" if mode == "pgo-gen" else "thin",
        "CARGO_PROFILE_RELEASE_CODEGEN_UNITS": "1",
        "ZIG_GLOBAL_CACHE_DIR": str(zig_global_cache),
        "ZIG_LOCAL_CACHE_DIR": str(zig_local_cache),
    }
    if mode == "pgo-gen":
        env["X4MP_PGO_SHIM"] = "1"

    merge_cmd: list[str] | None = None
    reuse_existing_profdata = mode == "pgo-use" and (
        skip_merge or (explicit_profdata and resolved_merged.is_file())
    )
    if mode == "pgo-use" and not reuse_existing_profdata:
        profdata_bin = resolve_llvm_profdata(
            llvm_profdata,
            toolchain_channel=toolchain_channel,
            dry_run=dry_run,
        )
        profraws = discover_profraw_files(resolved_prof_dir)
        if profraws:
            merge_cmd = [profdata_bin, "merge", "-o", str(resolved_merged), *(str(p) for p in profraws)]
        elif dry_run:
            merge_cmd = [
                profdata_bin,
                "merge",
                "-o",
                str(resolved_merged),
                str(resolved_prof_dir / "*.profraw"),
            ]
        else:
            raise FileNotFoundError(
                f"No .profraw files found in {resolved_prof_dir}. "
                "Run a --mode pgo-gen build and benchmark session first, or pass an existing --profdata file."
            )
    elif mode == "pgo-use" and skip_merge and not dry_run and not resolved_merged.is_file():
        raise FileNotFoundError(
            f"--skip-merge requested, but merged profile does not exist: {resolved_merged}"
        )

    zig_bin = resolve_zig(zig, dry_run=dry_run)
    build_cmd = [
        sys.executable,
        str(BUILD_NATIVE_GATE),
        "--zig",
        zig_bin,
        "--jobs",
        str(jobs),
        "--rust",
    ]
    if mode == "pgo-gen":
        build_cmd.append("--pgo-shim")
    if c_x86_64_v3:
        build_cmd.append("--c-x86-64-v3")
    if rust_modules:
        build_cmd += ["--rust-modules", rust_modules]
    if c_modules:
        build_cmd += ["--c-modules", c_modules]
    if run_tests:
        build_cmd.append("--test")
    if native_image is not None:
        build_cmd += ["--native-image", str(native_image)]

    return BuildPlan(
        mode=mode,
        rustflags=rustflags,
        env=env,
        prof_dir=resolved_prof_dir,
        merged_profdata=resolved_merged,
        merge_cmd=merge_cmd,
        build_cmd=build_cmd,
        toolchain_channel=toolchain_channel,
        idle_priority=idle_priority,
    )


def _format_cmd(cmd: list[str]) -> str:
    return subprocess.list2cmdline(cmd)


def format_plan(plan: BuildPlan) -> str:
    """Format a human-readable summary of the sanitized environment and commands."""
    lines = [
        f"mode: {plan.mode}",
        f"rust_toolchain: {plan.toolchain_channel or 'unknown'} ({RUST_TARGET})",
        f"idle_priority: {'enabled' if plan.idle_priority else 'disabled'}",
    ]
    for key in (
        "RUSTFLAGS",
        "CARGO_TARGET_DIR",
        "CARGO_BUILD_JOBS",
        "CARGO_PROFILE_RELEASE_LTO",
        "CARGO_PROFILE_RELEASE_CODEGEN_UNITS",
        "ZIG_GLOBAL_CACHE_DIR",
        "ZIG_LOCAL_CACHE_DIR",
        "X4MP_PGO_SHIM",
    ):
        if key in plan.env:
            lines.append(f"{key}={plan.env[key]}")
    if plan.merge_cmd is not None:
        lines.append(f"merge_cmd: {_format_cmd(plan.merge_cmd)}")
        if plan.merge_cmd[0] == "llvm-profdata" and shutil.which("llvm-profdata") is None:
            lines.append(f"note: llvm-profdata not installed yet; run: {llvm_tools_install_hint(plan.toolchain_channel)}")
    if plan.build_cmd is not None:
        lines.append(f"build_cmd: {_format_cmd(plan.build_cmd)}")
    return "\n".join(lines)


def execute_plan(
    plan: BuildPlan,
    *,
    dry_run: bool = False,
    allow_running_x4: bool = False,
    lock_file: Path = MAIN_WINDOW_LOCK,
    x4_running_fn=None,
    runner=subprocess.run,
    stream=None,
) -> int:
    """Validate and either print (--dry-run) or execute a BuildPlan."""
    if plan.build_cmd is not None:
        validate_rustflags(plan.rustflags)
    out = stream if stream is not None else sys.stdout

    if dry_run:
        print(format_plan(plan), file=out)
        return 0

    check_live_build_guardrails(
        allow_running_x4=allow_running_x4,
        lock_file=lock_file,
        x4_running_fn=x4_running_fn,
    )

    for dir_key in ("CARGO_TARGET_DIR", "ZIG_GLOBAL_CACHE_DIR", "ZIG_LOCAL_CACHE_DIR"):
        if dir_key in plan.env:
            Path(plan.env[dir_key]).mkdir(parents=True, exist_ok=True)
    if plan.mode in ("pgo-gen", "pgo-merge", "pgo-use"):
        plan.prof_dir.mkdir(parents=True, exist_ok=True)
        plan.merged_profdata.parent.mkdir(parents=True, exist_ok=True)

    child_env = dict(os.environ)
    child_env.pop("CARGO_ENCODED_RUSTFLAGS", None)
    child_env.update(plan.env)

    run_kwargs: dict[str, object] = {"check": True, "env": child_env}
    if os.name == "nt" and plan.idle_priority:
        run_kwargs["creationflags"] = getattr(subprocess, "IDLE_PRIORITY_CLASS", 0x00000040)

    if plan.merge_cmd is not None:
        runner(plan.merge_cmd, **run_kwargs)
    if plan.build_cmd is not None:
        runner(plan.build_cmd, **run_kwargs)
    return 0


def build_parser() -> argparse.ArgumentParser:
    p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    p.add_argument(
        "--mode",
        choices=MODES,
        required=True,
        help="Build mode: v3-lto (ThinLTO + x86-64-v3 -fma), pgo-gen (instrumented), "
        "pgo-merge (merge .profraw -> .profdata), or pgo-use (PGO + ThinLTO).",
    )
    p.add_argument(
        "--dry-run",
        action="store_true",
        help="Print sanitized RUSTFLAGS, isolated cache/target dirs, and commands without invoking compilers.",
    )
    p.add_argument(
        "--zig",
        type=Path,
        default=None,
        help="Path to Zig 0.15.2 executable (defaults to X4LAN_ZIG or PATH).",
    )
    p.add_argument(
        "-j",
        "--jobs",
        type=int,
        default=DEFAULT_JOBS,
        help=f"Parallel job cap for CARGO_BUILD_JOBS and build_native_gate.py --jobs (default: {DEFAULT_JOBS}).",
    )
    p.add_argument(
        "--target-dir",
        type=Path,
        default=DEFAULT_TARGET_DIR,
        help=f"Isolated CARGO_TARGET_DIR (default: {DEFAULT_TARGET_DIR}).",
    )
    p.add_argument(
        "--zig-cache-dir",
        type=Path,
        default=DEFAULT_ZIG_CACHE_DIR,
        help=f"Isolated root for ZIG_GLOBAL_CACHE_DIR and ZIG_LOCAL_CACHE_DIR (default: {DEFAULT_ZIG_CACHE_DIR}).",
    )
    p.add_argument(
        "--prof-dir",
        type=Path,
        default=DEFAULT_PROF_DIR,
        help=f"Directory for PGO .profraw files (default: {DEFAULT_PROF_DIR}).",
    )
    p.add_argument(
        "--profdata",
        "--merged-profdata",
        dest="merged_profdata",
        type=Path,
        default=None,
        help="Path for merged .profdata file in pgo-merge / pgo-use mode (default: <prof-dir>/merged.profdata).",
    )
    p.add_argument(
        "--llvm-profdata",
        type=Path,
        default=None,
        help="Explicit path to llvm-profdata executable for pgo-use merging.",
    )
    p.add_argument(
        "--skip-merge",
        action="store_true",
        help="In pgo-use mode, skip llvm-profdata merge and reuse an existing --merged-profdata file.",
    )
    p.add_argument(
        "--extra-rustflags",
        default="",
        help="Additional RUSTFLAGS appended after mode defaults (strictly validated for lockstep determinism).",
    )
    p.add_argument("--rust-modules", default="", help="Forwarded to build_native_gate.py --rust-modules.")
    p.add_argument("--c-modules", default="", help="Forwarded to build_native_gate.py --c-modules.")
    p.add_argument(
        "--c-x86-64-v3",
        action="store_true",
        help="Also compile C units with -march=x86-64-v3 -mno-fma (forwarded to build_native_gate.py).",
    )
    p.add_argument("--test", action="store_true", help="Forwarded to build_native_gate.py --test.")
    p.add_argument(
        "--native-image",
        type=Path,
        default=None,
        help="Forwarded to build_native_gate.py --native-image (requires --test).",
    )
    p.add_argument(
        "--allow-running-x4",
        action="store_true",
        help="Allow starting a live build while X4.exe is running (for non-local testing only).",
    )
    p.add_argument(
        "--lock-file",
        type=Path,
        default=MAIN_WINDOW_LOCK,
        help=f"Benchmark/window lock file that blocks live builds (default: {MAIN_WINDOW_LOCK}).",
    )
    p.add_argument(
        "--normal-priority",
        action="store_true",
        help="Disable Windows IDLE_PRIORITY_CLASS when spawning build processes.",
    )
    return p


def main(argv: list[str] | None = None) -> int:
    args = build_parser().parse_args(argv)
    try:
        plan = create_build_plan(
            mode=args.mode,
            zig=args.zig,
            jobs=args.jobs,
            target_dir=args.target_dir,
            zig_cache_dir=args.zig_cache_dir,
            prof_dir=args.prof_dir,
            merged_profdata=args.merged_profdata,
            llvm_profdata=args.llvm_profdata,
            skip_merge=args.skip_merge,
            extra_rustflags=args.extra_rustflags,
            rust_modules=args.rust_modules,
            c_modules=args.c_modules,
            c_x86_64_v3=args.c_x86_64_v3,
            run_tests=args.test,
            native_image=args.native_image,
            idle_priority=not args.normal_priority,
            dry_run=args.dry_run,
        )
        return execute_plan(
            plan,
            dry_run=args.dry_run,
            allow_running_x4=args.allow_running_x4,
            lock_file=args.lock_file,
        )
    except DeterminismError as exc:
        print(f"DETERMINISM ERROR: {exc}", file=sys.stderr)
        return 2
    except BuildGuardError as exc:
        print(f"BUILD GUARD ERROR: {exc}", file=sys.stderr)
        return 1
    except (FileNotFoundError, ValueError) as exc:
        print(f"ERROR: {exc}", file=sys.stderr)
        return 1
    except subprocess.CalledProcessError as exc:
        print(f"BUILD FAILED (exit {exc.returncode}): {_format_cmd(list(exc.cmd))}", file=sys.stderr)
        return exc.returncode or 1


if __name__ == "__main__":
    raise SystemExit(main())
