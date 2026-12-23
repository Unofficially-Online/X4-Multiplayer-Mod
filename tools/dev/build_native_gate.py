"""Build the opt-in Windows gate experiment, separately from playable packages."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT/'src'))
from native.engine.build import compiler_path

# Monocypher 4.0.2 (CC0 or BSD-2-Clause, third_party/monocypher-4.0.2): the wire crypto's
# primitives (core/net/wire_crypto.h). Compiled into the gate, its tests and the relay library.
MONOCYPHER = ROOT/'third_party/monocypher-4.0.2'
MONOCYPHER_INCLUDES = ['-I', str(MONOCYPHER/'src'), '-I', str(MONOCYPHER/'src/optional')]
MONOCYPHER_SOURCES = [str(MONOCYPHER/'src/monocypher.c'), str(MONOCYPHER/'src/optional/monocypher-ed25519.c')]


# The compiles are independent of each other (each one names its own -o output), so they all start at once on a
# pool; each test run waits only for the outputs it names and runs in the script's order, as before. --jobs 1 is
# the old strictly serial build.
POOL = None
PENDING = {}
# With --test every test program runs and the failures are listed together at the end (exit code 1): FAILURES is that
# list, FAILED_OUTPUTS the outputs whose compile failed (a program among them is not run, and its stale file from an
# earlier build is removed before the compile, so no older build can answer). A plain build stops at the first error.
FAILURES = None
FAILED_OUTPUTS = set()


def fail(what, error=RuntimeError):
    if FAILURES is None:
        raise error(what)
    FAILURES.append(what)
    print(f'TEST FAILURE: {what}', flush=True)


def label(cmd):
    names = [Path(str(a)).name for a in cmd[1:] if str(a).endswith(('.exe', '.py', '.dll'))]
    return ' '.join([Path(str(cmd[0])).name]+names[:2])


def compile_(cmd, **kw):
    target = str(cmd[cmd.index('-o')+1])
    if FAILURES is not None:
        kw = dict(kw, check=False)   # looked at in compiled()
        try:
            Path(target).unlink(missing_ok=True)
        except OSError:
            pass   # held open: the compile cannot write it either, and fails
    if POOL is None:
        compiled(target, subprocess.run(cmd, **kw))
        return
    PENDING[target] = POOL.submit(subprocess.run, cmd, **kw)


def compiled(target, result):
    if FAILURES is not None and result.returncode and target not in FAILED_OUTPUTS:
        FAILED_OUTPUTS.add(target)
        fail(f'compile of {Path(target).name} exited {result.returncode}')


def wait_for(target):
    future = PENDING.get(target)
    if future is not None:
        compiled(target, future.result())


def run(cmd, **kw):
    for arg in cmd:
        wait_for(str(arg))
    if FAILURES is None:
        return subprocess.run(cmd, **kw)
    if any(str(arg) in FAILED_OUTPUTS for arg in cmd):
        fail(f'{label(cmd)} not run: its compile failed')
        return subprocess.CompletedProcess(cmd, 1, '', '')
    check = kw.pop('check', False)
    result = subprocess.run(cmd, **kw)
    if check and result.returncode:
        fail(f'{label(cmd)} exited {result.returncode}')
    return result


def checked(result, what):
    """A result whose output is looked at: its failure noted, true when it passed."""
    if result.returncode:
        print(result.stdout+result.stderr)
        if FAILURES is None:
            result.check_returncode()
        fail(f'{what} exited {result.returncode}')
        return False
    return True


def wait_all():
    for target in list(PENDING):
        wait_for(target)


def luaopen_fixtures(source, out, flags):
    """Build private Lua runtimes and derive the expected static callbacks from the C registration list."""
    import re

    out.mkdir(parents=True, exist_ok=True)
    listed = source/'core/gate/methods.h'   # the list rust_shell.py generates from the Rust probe's NAMES
    gate = listed.read_text(encoding='utf-8')
    names = re.findall(r'^\s*METHOD\(\s*(\w+)\s*\);', gate, re.MULTILINE)
    if not names or len(names) != len(re.findall(r'^\s*METHOD\(', gate, re.MULTILINE)):
        raise SystemExit('could not read every METHOD row in core/gate/methods.h')
    (out/'luaopen_methods.inc').write_text(''.join(f'{{"{name}", lua_{name}}},\n' for name in names),
                                           encoding='utf-8')
    stubs = []
    # test_gate_luaopen.h's luaopen_variants[] in the same order: complete, each export missing alone (in the order the
    # gate binds them), both optional exports missing
    exports = ('TONUMBER', 'TOLSTRING', 'PUSHNUMBER', 'PUSHNIL', 'PUSHLSTRING', 'CREATETABLE', 'SETFIELD',
               'PUSHCCLOSURE', 'RAWSETI', 'TOUSERDATA')
    for variant, missing in [('full', ())] + [('no_' + e.lower(), (e,)) for e in exports] + \
                            [('no_optional', ('RAWSETI', 'TOUSERDATA'))]:
        dll = out/variant/'lua51_64.dll'
        dll.parent.mkdir(parents=True, exist_ok=True)
        compile_(flags + ['-shared', str(source/'core/tests/luaopen_stub.c')] +
                 ['-DOMIT_' + name for name in missing] + ['-o', str(dll)], check=True)
        stubs.append(str(dll))
    return stubs


# The gate's Rust (docs/NATIVE-RUST.md): one static library, x4mp_gate.lib, built by cargo for the MSVC target and linked
# by zig cc into the DLL and every test program (--rust). no_std, panic=abort: no Rust runtime, no unwinder, nothing
# but kernel32 (already linked). The toolchain is pinned in src/native/rust/rust-toolchain.toml.
RUST = ROOT/'src/native/rust'
RUST_TARGET = 'x86_64-pc-windows-msvc'


def rust_modules(args):
    """The modules built from Rust: modules.txt's defaults, plus --rust-modules, less --c-modules (docs/NATIVE-RUST.md)."""
    listed = []
    path = RUST/'modules.txt'
    if path.exists():
        for line in path.read_text(encoding='utf-8').splitlines():
            line = line.split('#', 1)[0].split()
            if len(line) == 2:
                listed.append((line[0], line[1]))
    def find(name):
        found = [m for m, _ in listed if m == name or Path(m).name == name]
        if len(found) != 1:
            raise SystemExit(f'--rust-modules/--c-modules: "{name}" is not one module of {path}')
        return found[0]
    chosen = {m for m, default in listed if default == 'rust'}
    chosen |= {find(n) for n in args.rust_modules.split(',') if n}
    chosen -= {find(n) for n in args.c_modules.split(',') if n}
    return [m for m, _ in listed if m in chosen], [m for m, _ in listed]


def gate_dll_flags(selected, ported):
    """Only the DLL with every module in Rust can omit helpers used by the C twins and tests."""
    return ['-DX4MP_ALL_RUST_DLL'] if selected and selected == ported else []


def depfile_deps(dep_path):
    """Parse a Clang/Zig -MD -MF depfile into prerequisite Paths, or None if unreadable."""
    try:
        text = dep_path.read_text(encoding='utf-8')
    except OSError:
        return None
    text = text.replace('\\\r\n', ' ').replace('\\\n', ' ')
    idx = text.find(': ')
    if idx < 0:
        return None
    body = text[idx + 2:]
    paths, cur, i = [], [], 0
    while i < len(body):
        ch = body[i]
        if ch == '\\' and i + 1 < len(body) and body[i + 1] in (' ', '\t', '#'):
            cur.append(body[i + 1])
            i += 2
            continue
        if ch in (' ', '\t', '\r', '\n'):
            if cur:
                paths.append(Path(''.join(cur)))
                cur = []
        else:
            cur.append(ch)
        i += 1
    if cur:
        paths.append(Path(''.join(cur)))
    return paths or None


def is_obj_fresh(obj_path, dep_path, src_path):
    """True when cached object `obj_path` is at least as new as `src_path` and every header in `dep_path`."""
    try:
        obj_mtime = obj_path.stat().st_mtime
        if src_path.stat().st_mtime > obj_mtime:
            return False
    except OSError:
        return False
    deps = depfile_deps(dep_path)
    if not deps:
        return False
    for dep in deps:
        try:
            if dep.stat().st_mtime > obj_mtime:
                return False
        except OSError:
            return False
    return True


def compile_obj(cc_flags, src_path, obj_dir, label_prefix=None):
    """Compile one C translation unit to a flag-keyed cached .o file using -MD -MF dependency tracking."""
    src_path = Path(src_path)
    obj_dir.mkdir(parents=True, exist_ok=True)
    sig = hashlib.sha256('\0'.join(str(a) for a in cc_flags).encode('utf-8')).hexdigest()[:10]
    stem = label_prefix or src_path.stem
    obj = obj_dir / f'{stem}_{sig}.o'
    dep = obj_dir / f'{stem}_{sig}.d'
    if is_obj_fresh(obj, dep, src_path):
        return str(obj)
    compile_(cc_flags + ['-c', '-MD', '-MF', str(dep), str(src_path), '-o', str(obj)], check=True)
    return str(obj)


def build_rust(fast=False, jobs=None):
    """cargo build of src/native/rust; the library's path. CARGO_TARGET_DIR is the caller's, else .local/cargo-target."""
    env = dict(os.environ)
    env.setdefault('CARGO_TARGET_DIR', str(ROOT/'.local/cargo-target'))
    if jobs is not None:
        env.setdefault('CARGO_BUILD_JOBS', str(jobs))
    profile = 'fast' if fast else 'release'
    cmd = ['cargo', 'build', '--locked', '-p', 'gate', '--target', RUST_TARGET,
           '--manifest-path', str(RUST/'Cargo.toml')]
    cmd += ['--profile', 'fast'] if fast else ['--release']
    subprocess.run(cmd, check=True, env=env, cwd=RUST)   # cwd: rustup reads rust-toolchain.toml
    return Path(env['CARGO_TARGET_DIR'])/RUST_TARGET/profile/'x4mp_gate.lib'


# Minimal MSVC /GS runtime shim for linking rustc's MSVC profiler_builtins (-C profile-generate)
# into zig cc (x86_64-windows-gnu / MinGW CRT) binaries. profiler_builtins emits /DEFAULTLIB:uuid.lib
# (from <windows.h>, referencing zero COM/GUID symbols) plus MSVC /GS __security_cookie and
# __security_check_cookie references that Zig's MinGW CRT does not provide.
# Preserves rax/xmm0 and all non-volatile registers on the fast path (matching MSVC amdsecgs.asm).
_PGO_MSVC_SHIM_ASM = """\
\t.data
\t.balign 8
\t.globl __security_cookie
__security_cookie:
\t.quad 0x00002B992DDFA232

\t.text
\t.balign 16
\t.globl __security_check_cookie
\t.def __security_check_cookie; .scl 2; .type 32; .endef
__security_check_cookie:
\tcmpq __security_cookie(%rip), %rcx
\tjne 1f
\tret
1:
\tmovl $2, %ecx
\tint $0x29
"""
_PGO_SHIM_MARKERS = (
    b'/DEFAULTLIB:uuid.lib',
    b'/defaultlib:uuid.lib',
    b'__llvm_profile_runtime',
    b'__security_check_cookie',
)


def rust_lib_needs_pgo_shim(rust_lib):
    """True when x4mp_gate.lib embeds MSVC profiler_builtins directives or /GS cookie refs."""
    path = Path(rust_lib)
    if not path.is_file():
        return False
    overlap = b''
    with path.open('rb') as fh:
        while True:
            chunk = fh.read(4 * 1024 * 1024)
            if not chunk:
                return False
            buf = overlap + chunk
            for marker in _PGO_SHIM_MARKERS:
                if marker in buf:
                    return True
            overlap = buf[-64:]


def build_pgo_msvc_shim(compiler, out):
    """Build out/pgo-shim/libuuid.a (+ uuid.lib) providing MSVC /GS shim for PGO-instrumented Rust."""
    shim_dir = out / 'pgo-shim'
    shim_dir.mkdir(parents=True, exist_ok=True)
    src = shim_dir / 'pgo_msvc_shim.S'
    obj = shim_dir / 'pgo_msvc_shim.o'
    libuuid = shim_dir / 'libuuid.a'
    uuid_lib = shim_dir / 'uuid.lib'
    if not src.is_file() or src.read_text(encoding='utf-8') != _PGO_MSVC_SHIM_ASM:
        src.write_text(_PGO_MSVC_SHIM_ASM, encoding='utf-8')
    src_mtime = src.stat().st_mtime
    if not obj.is_file() or obj.stat().st_mtime < src_mtime:
        subprocess.run([compiler, 'cc', '-target', 'x86_64-windows-gnu', '-c', str(src), '-o', str(obj)], check=True)
    obj_mtime = obj.stat().st_mtime
    if not libuuid.is_file() or libuuid.stat().st_mtime < obj_mtime:
        libuuid.unlink(missing_ok=True)
        subprocess.run([compiler, 'ar', 'rcs', str(libuuid), str(obj)], check=True)
    if not uuid_lib.is_file() or uuid_lib.stat().st_mtime < libuuid.stat().st_mtime:
        shutil.copyfile(libuuid, uuid_lib)
    return shim_dir, libuuid


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('--zig', type=Path, required=True)
    p.add_argument('--test', action='store_true')
    p.add_argument('--native-image', type=Path, help='with --test, verify hook emission against the pinned image read-only')
    p.add_argument('--jobs', type=int, default=min(12, max(1, (os.cpu_count() or 2)//2)),
                   help='compiles run at once (default: half the logical processors, at most 12; 1 = serial)')
    p.add_argument('--fast', action='store_true',
                   help='rapid iteration build: Cargo [profile.fast] (opt-level=2, no LTO, incremental), '
                        'cached C .o files, and -g0 -s link without PDB')
    p.add_argument('--rust', action='store_true',
                   help="link the gate's Rust (src/native/rust, docs/NATIVE-RUST.md) into the DLL and every test program")
    p.add_argument('--rust-view-points', action='store_true',
                   help='the same as --rust-modules view_points (the view points port; kept for older recipes)')
    p.add_argument('--rust-modules', default='',
                   help='comma-separated modules of src/native/rust/modules.txt to build from Rust (names or paths), '
                        'beside those whose default is rust; implies --rust')
    p.add_argument('--c-modules', default='',
                   help='comma-separated modules to build from C although their default is rust')
    p.add_argument('--c-x86-64-v3', action='store_true',
                   help='compile C translation units with -march=x86-64-v3 -mno-fma (FMA strictly disabled)')
    p.add_argument('--pgo-shim', action='store_true',
                   help='link generated MSVC /GS + libuuid.a shim for PGO-instrumented Rust (also auto-detected)')
    args = p.parse_args()
    global POOL
    if args.jobs > 1:
        from concurrent.futures import ThreadPoolExecutor
        POOL = ThreadPoolExecutor(max_workers=args.jobs)
    try:
        build(args, p)
    finally:
        if POOL is not None:
            POOL.shutdown(wait=True, cancel_futures=True)


def build(args, p):
    global FAILURES
    if args.native_image and not args.test:p.error('--native-image requires --test')
    FAILURES = [] if args.test else None
    if args.native_image:   # the evidence checkers map 9.00 RVAs to this image's build (tools/dev/x4_rva_map.py)
        os.environ['X4LAN_NATIVE_IMAGE'] = str(args.native_image.resolve())
    compiler = compiler_path(args.zig)
    os.environ.setdefault('ZIG_LOCAL_CACHE_DIR', str(ROOT/'.local/zig-cache/local'))
    os.environ.setdefault('ZIG_GLOBAL_CACHE_DIR', str(ROOT/'.local/zig-cache/global'))
    Path(os.environ['ZIG_LOCAL_CACHE_DIR']).mkdir(parents=True, exist_ok=True)
    Path(os.environ['ZIG_GLOBAL_CACHE_DIR']).mkdir(parents=True, exist_ok=True)
    out = ROOT/'.local/native-lockstep/build'
    out.mkdir(parents=True, exist_ok=True)
    obj_dir = out/'obj'
    cc_base = [compiler, 'cc', '-target', 'x86_64-windows-gnu', '-mcx16', '-std=c11',
               '-O2', '-Wall', '-Wextra', '-Werror', '-fms-extensions', '-ffp-contract=off']
    if args.c_x86_64_v3:
        cc_base += ['-mcpu=x86_64_v3-fma']
    if args.fast:
        cc_base.append('-g0')
    source = ROOT/'src/native/engine'
    cc_base += ['-I', str(source)]   # the modules name each other by their paths from here
    cc_base += MONOCYPHER_INCLUDES
    support_sources = [ROOT/'src/native/portable_math/portable_math.c',
                       ROOT/'src/native/portable_math/portable_decimal.c'] + [Path(s) for s in MONOCYPHER_SOURCES]
    support_objs = [compile_obj(cc_base, src, obj_dir) for src in support_sources]
    common_c = list(cc_base) + list(support_objs)   # the C module's flags, for the comparisons with a Rust module
    if args.rust_view_points:   # an alias of --rust-modules view_points
        args.rust_modules = ','.join(n for n in (args.rust_modules, 'view_points') if n)
    selected, ported = rust_modules(args)
    view_points_rust = any(Path(m).name == 'view_points' for m in selected)   # its C vs Rust text dump runs
    args.rust = args.rust or bool(selected)
    rust_lib = None
    rust_defines = []
    if args.rust:
        rust_lib = str(build_rust(fast=args.fast, jobs=args.jobs))
        rust_defines.append('-DX4_RUST_BRIDGE')
        if ported and not args.fast:   # every ported module's C names have the C module's types (tools/dev/rust_shell.py)
            # zig cc answers -fsyntax-only with FileNotFound: compile to a scratch object at -O0 and drop it.
            flags = [str(a) for a in cc_base if not str(a).endswith(('.c', '.o'))]
            check = out/'rust-shell-check.o'
            subprocess.run(flags + ['-O0', '-DX4_RUST_BRIDGE', '-DX4MP_RUST_SHELL_CHECK', '-c', str(source/'core/gate.c'),
                                    '-o', str(check)], check=True)
            check.unlink(missing_ok=True)
    rust_defines += ['-DX4MP_RUST_' + Path(m).name.upper() for m in selected]
    if selected:
        print('rust modules:', ' '.join(selected), flush=True)
    cc_rust = list(cc_base) + list(rust_defines)
    dll_cc = list(cc_rust) + gate_dll_flags(selected, ported)
    gate_obj = compile_obj(dll_cc, source/'core/gate.c', obj_dir, label_prefix='gate')
    wire_obj = compile_obj(cc_rust, source/'core/net/wire_crypto_lib.c', obj_dir, label_prefix='wire_crypto_lib')
    for obj in support_objs + [gate_obj, wire_obj]:
        wait_for(obj)
    link_base = [compiler, 'cc', '-target', 'x86_64-windows-gnu', '-shared'] + (['-s'] if args.fast else [])
    rust_link = [rust_lib] if rust_lib else []
    pgo_shim_active = bool(
        rust_lib and (args.pgo_shim or os.environ.get('X4MP_PGO_SHIM') == '1' or rust_lib_needs_pgo_shim(rust_lib))
    )
    if pgo_shim_active:
        shim_dir, shim_lib = build_pgo_msvc_shim(compiler, out)
        rust_link += ['-L', str(shim_dir), str(shim_lib)]
    compile_(link_base + [gate_obj] + support_objs + rust_link + ['-lbcrypt', '-lws2_32',
                          '-o', str(out/'x4lan_gate_64.dll')], check=True)
    # The relay's wire crypto (tools/dev/native_gate_crypto.py loads it through ctypes).
    # In pgo-gen (codegen-units=1 without LTO), x4mp_gate.lib's single engine CGU references gate.c C exports;
    # x4mp_wire_crypto.dll is never profiled and is rebuilt cleanly in v3-lto / pgo-use.
    if not pgo_shim_active:
        compile_(link_base + [wire_obj] + support_objs + rust_link + ['-o', str(out/'x4mp_wire_crypto.dll')], check=True)
    common = list(cc_rust) + list(support_objs) + rust_link
    if args.test:
        # Every compile is started here, the longest first; a run below waits for the programs it names.
        luaopen = out/'luaopen'
        stubs = luaopen_fixtures(source, luaopen, [a for a in cc_base if not str(a).endswith(('.c', '.o'))])
        # When portable_math is in Rust, test_gate.c embeds test_portable_math_bits.c which compiles portable_math.c
        # and portable_decimal.c directly under their un-prefixed C names to compare C vs Rust bit-for-bit.
        pm_in_rust = any(Path(m).name == 'portable_math' for m in selected)
        gate_test_objs = ([o for o in support_objs if not Path(o).name.startswith(('portable_math_', 'portable_decimal_'))]
                          if pm_in_rust else list(support_objs))
        gate_test_common = list(cc_rust) + gate_test_objs + rust_link
        compile_(gate_test_common+['-DX4MP_TEST_LUAOPEN', '-I', str(luaopen), str(source/'core/tests/test_gate.c'),
                         '-lbcrypt', '-lws2_32', '-o', str(out/'test_gate.exe')], check=True)
        compile_(common+[str(MONOCYPHER/'tests/test.c'), str(MONOCYPHER/'tests/utils.c'),
                              '-o', str(out/'test_monocypher.exe')], check=True)
        compile_(common+[str(source/'core/net/tests/test_wire_crypto.c'), '-lbcrypt', '-lws2_32',
                              '-o', str(out/'test_wire_crypto.exe')], check=True)
        compile_(common+[str(source/'determinism/float/tests/test_rotation_xml_scope.c'),
                              '-o', str(out/'test_rotation_scope.exe')], check=True)
        compile_(common+[str(source/'determinism/random/tests/test_creation_forward.c'), '-lbcrypt', '-lws2_32',
                              '-o', str(out/'test_creation_forward.exe')], check=True)
        compile_(common+[str(source/'determinism/random/tests/test_actor_unwind.c'), '-lbcrypt', '-lws2_32',
                              '-o', str(out/'test_actor_unwind.exe')], check=True)
        compile_(common+[str(source/'core/net/tests/test_portable_wire.c'),
                              '-o', str(out/'test_portable_wire.exe')], check=True)
        portable = source/'core/net/tests/test_portable_windows.c'
        if portable.exists():
            compile_(common+[str(portable), '-lbcrypt', '-lws2_32',
                                  '-o', str(out/'test_portable_windows.exe')], check=True)
        compile_(common+[str(source/'core/net/tests/test_portable_transport.c'), '-lbcrypt', '-lws2_32',
                              '-o', str(out/'test_portable_transport.exe')], check=True)
        compile_(common+[str(source/'core/net/tests/test_nat.c'), '-lbcrypt', '-lws2_32',
                              '-o', str(out/'test_nat.exe')], check=True)
        compile_(common+[str(source/'session/tests/test_world_nav.c'), '-lbcrypt', '-lws2_32',
                              '-o', str(out/'test_world_nav.exe')], check=True)
        if args.native_image:
            compile_(common+[str(source/'session/tests/test_world_golden.c'), '-lbcrypt', '-lws2_32',
                                  '-o', str(out/'test_world_golden.exe')], check=True)
        if args.rust:   # the Rust core's own tests
            compile_(common+[str(source/'x4/tests/test_x4_rust.c'), '-lbcrypt', '-lws2_32', '-o', str(out/'test_x4_rust.exe')],
                     check=True)
            compile_(common+[str(source/'x4/tests/test_x4_patch.c'), '-lbcrypt', '-lws2_32', '-o', str(out/'test_x4_patch.exe')],
                     check=True)
            compile_(common+[str(source/'x4/tests/test_x4_near.c'), '-lbcrypt', '-lws2_32', '-o', str(out/'test_x4_near.exe')],
                     check=True)
            compile_(common+[str(source/'x4/tests/test_x4_crypto.c'), '-lbcrypt', '-lws2_32', '-o', str(out/'test_x4_crypto.exe')],
                     check=True)
            compile_(common+[str(source/'x4/tests/test_x4_net.c'), '-lbcrypt', '-lws2_32', '-o', str(out/'test_x4_net.exe')],
                     check=True)
        if view_points_rust:   # the view points' text from both languages
            dump = source/'determinism/attention/view_points/tests/test_view_points_dump.c'
            compile_(common+[str(dump), '-lbcrypt', '-lws2_32', '-o', str(out/'test_view_points_dump_rs.exe')], check=True)
            compile_(common_c+[str(dump), '-lbcrypt', '-lws2_32', '-o', str(out/'test_view_points_dump_c.exe')], check=True)
        # Monocypher's own test suite and vectors, then our known answers, layouts and fail-closed cases.
        run([str(out/'test_monocypher.exe')], check=True, stdout=subprocess.DEVNULL)
        run([str(out/'test_wire_crypto.exe')], check=True)
        run([str(out/'test_rotation_scope.exe')], check=True)
        run([str(out/'test_gate.exe'), '--luaopen', *stubs], check=True)
        gate_env=dict(os.environ,X4LAN_XRCP_EXPORT=str(out/'xrcp-export.bin')) if args.native_image else None
        run([str(out/'test_gate.exe')]+([str(args.native_image.resolve())] if args.native_image else []), check=True,env=gate_env)
        if args.native_image:
            try:
                import capstone  # noqa: F401  (the trampoline proof decodes with capstone)
            except ImportError:
                print('check_exact_reciprocal.py skipped: capstone not installed')
            else:
                run([sys.executable,str(ROOT/'tools/dev/check_exact_reciprocal.py'),'--windows',str(args.native_image.resolve()),
                                '--export',str(out/'xrcp-export.bin')],check=True)
        run([str(out/'test_creation_forward.exe')], check=True)
        run([str(out/'test_actor_unwind.exe')], check=True)
        run([str(out/'test_portable_wire.exe')], check=True)
        if portable.exists():
            run([str(out/'test_portable_windows.exe')], check=True)
        run([str(out/'test_portable_transport.exe')], check=True)
        # NAT traversal for the optional direct player links (roadmap B7): primitives, codecs
        # and core refusals; the simulated-NAT matrix is tests/test_nat_traversal.py.
        run([str(out/'test_nat.exe')], check=True)
        run([str(out/'test_world_nav.exe')]+([str(args.native_image.resolve())] if args.native_image else []), check=True)
        if args.native_image:
            # The synthetic world through the Windows world hash must still print the text the
            # Linux gate is tested against (src/native/engine/linux/test_gate_world_golden.txt).
            golden=out/'world-golden.txt'
            # A Windows checkout (core.autocrlf) turns the file's line ends into CRLF.
            if (run([str(out/'test_world_golden.exe'),str(args.native_image.resolve()),str(golden)],check=True).returncode==0 and
                golden.read_bytes()!=(source/'linux/test_gate_world_golden.txt').read_bytes().replace(b'\r\n',b'\n')):
                fail('Windows world hash text differs from linux/test_gate_world_golden.txt',SystemExit)
        if args.rust:
            run([str(out/'test_x4_rust.exe')], check=True)
            run([str(out/'test_x4_patch.exe')], check=True)
            run([str(out/'test_x4_near.exe')], check=True)
            run([str(out/'test_x4_crypto.exe')], check=True)
            run([str(out/'test_x4_net.exe')], check=True)
        if view_points_rust:
            texts = []
            for variant in ('c', 'rs'):
                result = run([str(out/f'test_view_points_dump_{variant}.exe')], capture_output=True)
                if checked(result, f'test_view_points_dump_{variant}.exe'):
                    (out/f'view-points-dump-{variant}.txt').write_bytes(result.stdout)
                    texts.append(result.stdout)
            if len(texts) == 2:
                if texts[0] != texts[1]:
                    fail('view points text differs between C and Rust (view-points-dump-c.txt, view-points-dump-rs.txt)')
                else:
                    import hashlib
                    lines = texts[0].count(b'\n')
                    print(f'view points text: C and Rust byte-identical, {lines} lines, '
                          f'sha256 {hashlib.sha256(texts[0]).hexdigest()[:16]} PASS')
    wait_all()
    print(out/'x4lan_gate_64.dll')
    if FAILURES:
        print(f'{len(FAILURES)} test failure(s):')
        for what in FAILURES:
            print(f'  {what}')
        raise SystemExit(1)


if __name__ == '__main__':
    main()
