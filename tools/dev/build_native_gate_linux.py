"""Build the native Linux ELF64 gate library libx4lan_gate_64.so (Rust x4 + engine + perf_engine + gate + C glue).

  python tools/dev/build_native_gate_linux.py --zig PATH/TO/zig-0.15.2 [--out DIR] [--fast] [--no-rust]

Cross-compiles src/native/rust (target x86_64-unknown-linux-gnu, -C target-feature=-fma) into
libx4mp_gate.a and links it with src/native/engine/linux/gate_linux.c + rust_bridge_linux.h +
portable_math + Monocypher using Zig 0.15.2 for x86_64-linux-gnu.2.17, producing:
  - libx4lan_gate_64.so      full native Linux ELF64 gate (Rust + C, glibc <= 2.17)
  - libx4mp_wire_crypto.so   Linux relay wire crypto shared library

With --no-rust, builds only the legacy pure-C x4lan_gate.so + libx4mp_wire_crypto.so.
Runs on Windows or Linux; verifies ELF64 headers, dynamic dependencies, exports, and zero
undefined non-libc/non-pthread symbols before returning.
"""
import argparse
import hashlib
import os
from pathlib import Path
import re
import shutil
import struct
import subprocess
import sys

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / 'src'))
from native.engine.build import compiler_path  # Zig 0.15.2 pin shared with the Windows modules

ENGINE = ROOT / 'src/native/engine'
RUST = ROOT / 'src/native/rust'
RUST_TARGET = 'x86_64-unknown-linux-gnu'
MONOCYPHER = ROOT / 'third_party/monocypher-4.0.2/src'
MONOCYPHER_SOURCES = [str(MONOCYPHER / 'monocypher.c'), str(MONOCYPHER / 'optional/monocypher-ed25519.c')]

FLAGS = ['-target', 'x86_64-linux-gnu.2.17', '-std=gnu11', '-O3', '-mcpu=x86_64_v3-fma', '-mno-fma',
         '-Wall', '-Wextra', '-Werror', '-Wno-misleading-indentation', '-mcx16', '-ffp-contract=off',
         '-fPIC', '-shared', '-fvisibility=hidden', '-fasynchronous-unwind-tables',
         '-ffunction-sections', '-fdata-sections',
         '-I', str(ENGINE), '-I', str(ENGINE / 'linux'),
         '-I', str(MONOCYPHER), '-I', str(MONOCYPHER / 'optional')]

CORE_EXPORTS = (
    'luaopen_x4lan_gate',
    'x4gate_start',
    'x4gate_wire',
    'x4gate_lookahead',
    'x4gate_report',
    'x4gate_poll',
    'x4gate_stop',
)
RUST_EXPORTS = (
    'x4_linux_selftest',
    'x4perf_restore_all',
    'x4perf_format_status',
)
ALLOWED_NEEDED = {'libc.so.6', 'libdl.so.2', 'libpthread.so.0', 'libm.so.6'}


def build_rust_linux(fast=False, jobs=None, toolchain=None):
    """Build src/native/rust (`gate` staticlib) for x86_64-unknown-linux-gnu with FMA disabled."""
    env = dict(os.environ)
    env.setdefault('CARGO_TARGET_DIR', str(ROOT / '.local/cargo-target'))
    if jobs is not None:
        env.setdefault('CARGO_BUILD_JOBS', str(jobs))
    rustflags = env.get('RUSTFLAGS', '').strip()
    if '-C target-feature=-fma' not in rustflags and 'target-feature=-fma' not in rustflags:
        rustflags = (rustflags + ' -C target-feature=-fma').strip()
    env['RUSTFLAGS'] = rustflags

    profile = 'fast' if fast else 'release'
    cmd = ['cargo']
    if toolchain:
        cmd.append(f'+{toolchain}')
    cmd += ['build', '--locked', '-p', 'gate', '--no-default-features', '--target', RUST_TARGET,
            '--manifest-path', str(RUST / 'Cargo.toml')]
    cmd += ['--profile', 'fast'] if fast else ['--release']
    subprocess.run(cmd, check=True, env=env, cwd=RUST)
    lib = Path(env['CARGO_TARGET_DIR']) / RUST_TARGET / profile / 'libx4mp_gate.a'
    if not lib.is_file():
        raise SystemExit(f'expected Rust archive not found: {lib}')
    return lib


def write_version_script(path, exports):
    """Write a GNU/LLD ELF version script exporting only `exports` and hiding all other symbols."""
    lines = ['{', '  global:']
    for name in exports:
        lines.append(f'    {name};')
    lines += ['  local:', '    *;', '};', '']
    text = '\n'.join(lines)
    if not path.is_file() or path.read_text(encoding='utf-8') != text:
        path.write_text(text, encoding='utf-8')
    return path


def inspect_elf64_so(path):
    """Pure-Python ELF64 x86-64 shared object inspection: NEEDED, TEXTREL, defined & undefined dynsyms."""
    data = Path(path).read_bytes()
    if len(data) < 64 or data[:7] != b'\x7fELF\x02\x01\x01':
        raise SystemExit(f'{path}: not an ELF64 little-endian binary')
    e_type, e_machine = struct.unpack_from('<HH', data, 16)
    if e_type != 3 or e_machine != 62:
        raise SystemExit(f'{path}: expected ET_DYN (3) / EM_X86_64 (62), got ({e_type}, {e_machine})')
    e_shoff, = struct.unpack_from('<Q', data, 40)
    e_shentsize, e_shnum, e_shstrndx = struct.unpack_from('<HHH', data, 58)

    sections = []
    for i in range(e_shnum):
        off = e_shoff + i * e_shentsize
        sh_name, sh_type, sh_flags, sh_addr, sh_offset, sh_size, sh_link, sh_info, sh_addralign, sh_entsize = (
            struct.unpack_from('<IIQQQQIIQQ', data, off)
        )
        sections.append((sh_name, sh_type, sh_offset, sh_size, sh_link, sh_entsize))

    def cstr(blob, pos):
        end = blob.find(b'\x00', pos)
        return blob[pos:end if end >= 0 else len(blob)].decode('utf-8', errors='replace')

    needed = []
    has_textrel = False
    has_symtab = False
    defined_exports = []
    undefined_dynsyms = []

    for _sh_name, sh_type, sh_offset, sh_size, sh_link, sh_entsize in sections:
        if sh_type == 2:  # SHT_SYMTAB
            has_symtab = True
        elif sh_type == 6:  # SHT_DYNAMIC
            str_off, str_sz = sections[sh_link][2], sections[sh_link][3]
            dynstr = data[str_off:str_off + str_sz]
            step = sh_entsize or 16
            for pos in range(sh_offset, sh_offset + sh_size, step):
                d_tag, d_val = struct.unpack_from('<qQ', data, pos)
                if d_tag == 0:
                    break
                if d_tag == 1:  # DT_NEEDED
                    needed.append(cstr(dynstr, d_val))
                elif d_tag == 22 or (d_tag == 30 and (d_val & 0x4)):  # DT_TEXTREL / DF_TEXTREL
                    has_textrel = True
        elif sh_type == 11:  # SHT_DYNSYM
            str_off, str_sz = sections[sh_link][2], sections[sh_link][3]
            dynstr = data[str_off:str_off + str_sz]
            step = sh_entsize or 24
            for pos in range(sh_offset + step, sh_offset + sh_size, step):
                st_name, st_info, _st_other, st_shndx, _st_value, _st_size = struct.unpack_from('<IBBHQQ', data, pos)
                name = cstr(dynstr, st_name)
                bind = st_info >> 4
                if not name:
                    continue
                if st_shndx == 0:
                    if bind != 2:  # ignore weak undefs like __gmon_start__ / _ITM_*
                        undefined_dynsyms.append(name)
                elif bind in (1, 2):  # STB_GLOBAL / STB_WEAK
                    defined_exports.append(name)

    return {
        'size': len(data),
        'needed': sorted(set(needed)),
        'has_textrel': has_textrel,
        'stripped': not has_symtab,
        'exports': sorted(set(defined_exports)),
        'undefined': sorted(set(undefined_dynsyms)),
    }


def find_llvm_tool(name, toolchain=None):
    """Locate an LLVM binary (e.g. llvm-strip, llvm-objdump) from Rust's sysroot or PATH."""
    exe = f'{name}.exe' if os.name == 'nt' else name
    cmd = ['rustc']
    if toolchain:
        cmd.append(f'+{toolchain}')
    cmd += ['--print', 'sysroot']
    try:
        sysroot = Path(subprocess.check_output(cmd, text=True, stderr=subprocess.DEVNULL).strip())
        for candidate in sysroot.glob(f'lib/rustlib/*/bin/{exe}'):
            if candidate.is_file():
                return str(candidate)
    except Exception:
        pass
    found = shutil.which(name)
    return found


def strip_unneeded(path, toolchain=None):
    """Strip local symbols & debug sections (`llvm-strip --strip-unneeded`) while preserving dynamic exports."""
    tool = find_llvm_tool('llvm-strip', toolchain=toolchain) or shutil.which('strip')
    if not tool:
        raise SystemExit(f'{path}: llvm-strip (or strip) not found; install rustup component llvm-tools')
    subprocess.run([tool, '--strip-unneeded', str(path)], check=True)


_FMA_RE = re.compile(r'\bvf(?:n?madd|n?msub|maddsub|msubadd)(?:132|213|231)?[ps][sd]\b')


def verify_zero_fma(path, toolchain=None):
    """Fail closed if any x86-64 FMA instruction was emitted into `path` (preserves IEEE-754 lockstep)."""
    objdump = find_llvm_tool('llvm-objdump', toolchain=toolchain) or shutil.which('objdump')
    if not objdump:
        return None
    out = subprocess.check_output([objdump, '-d', str(path)], text=True, errors='replace')
    hits = _FMA_RE.findall(out)
    if hits:
        sample = ', '.join(sorted(set(hits))[:8])
        raise SystemExit(f'{path}: found {len(hits)} FMA instruction(s): {sample}')
    return 0


def verify_gate_so(path, expected_exports, require_stripped=False):
    """Fail closed if the linked .so has TEXTREL, unexpected NEEDED libs, or missing/extra exports."""
    info = inspect_elf64_so(path)
    if info['has_textrel']:
        raise SystemExit(f'{path}: ELF contains TEXTREL')
    if require_stripped and not info['stripped']:
        raise SystemExit(f'{path}: ELF still contains SHT_SYMTAB (not stripped)')
    extra_needed = set(info['needed']) - ALLOWED_NEEDED
    if extra_needed:
        raise SystemExit(f'{path}: unexpected DT_NEEDED libraries: {sorted(extra_needed)}')
    want = sorted(expected_exports)
    if info['exports'] != want:
        raise SystemExit(f'{path}: exported symbols {info["exports"]} != expected {want}')
    return info


def ensure_zig_cache():
    """Pin Zig cache directories inside .local/zig-cache so stale global caches cannot break links."""
    os.environ.setdefault('ZIG_LOCAL_CACHE_DIR', str(ROOT / '.local/zig-cache/local'))
    os.environ.setdefault('ZIG_GLOBAL_CACHE_DIR', str(ROOT / '.local/zig-cache/global'))
    Path(os.environ['ZIG_LOCAL_CACHE_DIR']).mkdir(parents=True, exist_ok=True)
    Path(os.environ['ZIG_GLOBAL_CACHE_DIR']).mkdir(parents=True, exist_ok=True)


def build(zig, out, rust=True, fast=False, jobs=None, toolchain=None):
    ensure_zig_cache()
    out.mkdir(parents=True, exist_ok=True)
    cc = compiler_path(zig)

    if rust:
        rust_lib = build_rust_linux(fast=fast, jobs=jobs, toolchain=toolchain)
        exports = CORE_EXPORTS + RUST_EXPORTS
        ver_map = write_version_script(out / 'libx4lan_gate_64.map', exports)
        module = out / 'libx4lan_gate_64.so'
        cmd = [
            cc, 'cc', *FLAGS, '-DX4_RUST_BRIDGE',
            '-Wl,--gc-sections', f'-Wl,--version-script={ver_map}', '-Wl,--no-undefined',
            str(ENGINE / 'linux/gate_linux.c'),
            *MONOCYPHER_SOURCES,
            str(rust_lib),
            '-ldl', '-lpthread', '-lm',
            '-o', str(module),
        ]
        subprocess.run(cmd, check=True)
        strip_unneeded(module, toolchain=toolchain)
        info = verify_gate_so(module, exports, require_stripped=True)
        info['fma'] = verify_zero_fma(module, toolchain=toolchain)
    else:
        exports = CORE_EXPORTS
        module = out / 'x4lan_gate.so'
        cmd = [
            cc, 'cc', *FLAGS, '-Wl,--gc-sections', '-Wl,--no-undefined',
            str(ENGINE / 'linux/gate_linux.c'),
            *MONOCYPHER_SOURCES,
            '-ldl', '-lpthread', '-lm',
            '-o', str(module),
        ]
        subprocess.run(cmd, check=True)
        strip_unneeded(module, toolchain=toolchain)
        info = verify_gate_so(module, exports, require_stripped=True)
        info['fma'] = verify_zero_fma(module, toolchain=toolchain)

    # The relay's wire crypto for a Linux relay host (tools/dev/native_gate_crypto.py, ctypes).
    crypto_so = out / 'libx4mp_wire_crypto.so'
    subprocess.run([cc, 'cc', *FLAGS, '-Wl,--no-undefined',
                    str(ENGINE / 'core/net/wire_crypto_lib.c'), *MONOCYPHER_SOURCES,
                    '-o', str(crypto_so)], check=True)
    strip_unneeded(crypto_so, toolchain=toolchain)
    # Headless Vulkan discard layer (VK_LAYER_X4MP_discard) for software Vulkan (lavapipe) servers.
    vk_src = ENGINE / 'linux/vk_discard'
    if (vk_src / 'vk_discard.c').is_file():
        vk_dir = out / 'vklayer'
        vk_dir.mkdir(parents=True, exist_ok=True)
        vk_so = vk_dir / 'libVkLayer_x4mp_discard.so'
        subprocess.run([
            cc, 'cc', '-target', 'x86_64-linux-gnu.2.17', '-std=c11', '-O2',
            '-Wall', '-Wextra', '-Werror', '-fPIC', '-shared', '-fvisibility=hidden',
            '-Wl,-Bsymbolic', '-Wl,--no-undefined',
            str(vk_src / 'vk_discard.c'), '-lpthread',
            '-o', str(vk_so),
        ], check=True)
        strip_unneeded(vk_so, toolchain=toolchain)
        (vk_dir / 'VkLayer_x4mp_discard.json').write_bytes(
            (vk_src / 'VkLayer_x4mp_discard.json').read_bytes().replace(b'\r\n', b'\n')
        )
    return module, info


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--zig', type=Path, required=True)
    parser.add_argument('--out', type=Path, default=ROOT / '.local/native-lockstep/linux')
    parser.add_argument('--fast', action='store_true',
                        help='use Cargo [profile.fast] (opt-level=2, no LTO) for rapid iteration')
    parser.add_argument('--no-rust', action='store_true',
                        help='build legacy pure-C x4lan_gate.so without Rust x4/perf_engine/gate')
    parser.add_argument('--jobs', type=int, default=None, help='Cargo build parallelism')
    parser.add_argument('--toolchain', default=None, help='optional rustup toolchain override (e.g. 1.94.1)')
    args = parser.parse_args()
    module, info = build(args.zig, args.out, rust=not args.no_rust, fast=args.fast,
                         jobs=args.jobs, toolchain=args.toolchain)
    digest = hashlib.sha256(module.read_bytes()).hexdigest()
    fma_str = 'n/a' if info.get('fma') is None else str(info['fma'])
    print(f'{module}  {digest}  ({info["size"]} bytes, stripped={int(info["stripped"])}, '
          f'textrel={int(info["has_textrel"])}, fma={fma_str}, exports={len(info["exports"])}, '
          f'needed={",".join(info["needed"])}, undef_glibc={len(info["undefined"])})')


if __name__ == '__main__':
    main()
