"""No `as` from a float to an integer in the Rust engine (RESHAPE\\PORT.md 3.10, checks 4.5 step 1).

Rust's `as` saturates and turns NaN into 0; C's cast of a float to an integer is the optimised build's instruction.
A port writes `x4::float::to_i32_c / to_i64_c / to_u32_c / to_u64_c` instead. clippy finds every such cast with
cast_possible_truncation and cast_sign_loss, but those lints also fire on the many integer narrowings C-style code
needs; this tool keeps only the casts FROM f32/f64 TO an integer.

  python tools/dev/rust_float_casts.py               (runs clippy on the engine crate; CARGO_TARGET_DIR from the
                                                      environment, else .local/cargo-target)
  python tools/dev/rust_float_casts.py --from-json F (reads clippy's --message-format=json output from a file)
Exit 1 and one line per cast (file:line: the cast) when any is found.

The clippy run is NOT a local check: cargo runs only on the build machine (the pool's chain on the second PC sets
X4MP_POOL_BUILD=1). Anywhere else the run without --from-json says so and exits 0 without starting cargo
(RESHAPE\\NO-LOCAL-BUILDS.txt); --from-json is pure Python and runs everywhere.
"""
import json
import os
import re
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
WORKSPACE = ROOT / 'src/native/rust'
LINTS = ('clippy::cast_possible_truncation', 'clippy::cast_sign_loss')
FLOAT_TO_INT = re.compile(r'casting `f(?:32|64)` to `[iu](?:8|16|32|64|128|size)`')


def casts(lines):
    """The float-to-integer casts in clippy's JSON messages, as sorted 'file:line: message' lines."""
    found = set()
    for line in lines:
        line = line.strip()
        if not line.startswith('{'):
            continue
        try:
            record = json.loads(line)
        except json.JSONDecodeError:
            continue
        if record.get('reason') != 'compiler-message':
            continue
        message = record.get('message') or {}
        code = (message.get('code') or {}).get('code')
        text = message.get('message') or ''
        if code not in LINTS or not FLOAT_TO_INT.search(text):
            continue
        spans = [s for s in message.get('spans') or [] if s.get('is_primary')] or message.get('spans') or [{}]
        span = spans[0]
        found.add(f"{span.get('file_name', '?')}:{span.get('line_start', '?')}: {text}")
    return sorted(found)


def run_clippy():
    """clippy's JSON messages for the engine crate with the two cast lints turned on."""
    env = dict(os.environ)
    env.setdefault('CARGO_TARGET_DIR', str(ROOT / '.local/cargo-target'))
    command = ['cargo', 'clippy', '--release', '--target', 'x86_64-pc-windows-msvc', '-p', 'engine', '-p', 'perf_engine',
               '--message-format=json', '--', *(f'-W{lint}' for lint in LINTS)]
    result = subprocess.run(command, cwd=WORKSPACE, env=env, capture_output=True, text=True)
    if result.returncode != 0 and '"reason":"compiler-message"' not in result.stdout:
        sys.stderr.write(result.stderr)
        raise SystemExit(2)
    return result.stdout.splitlines()


POOL_ONLY = ('rust_float_casts.py: not a local check: runs cargo: pool only (X4MP_POOL_BUILD=1 on the build machine); '
             'skipped. Without cargo: --from-json FILE with clippy JSON made on the second PC.')


def on_build_machine():
    """True only where the pool's chain said so: cargo never starts on a desktop by accident."""
    return os.environ.get('X4MP_POOL_BUILD') == '1'


def main(argv):
    if argv[:1] == ['--from-json']:
        if len(argv) != 2:
            raise SystemExit('usage: rust_float_casts.py [--from-json FILE]')
        lines = Path(argv[1]).read_text(encoding='utf-8').splitlines()
    elif argv:
        raise SystemExit('usage: rust_float_casts.py [--from-json FILE]')
    elif not on_build_machine():
        print(POOL_ONLY)
        return 0
    else:
        lines = run_clippy()
    found = casts(lines)
    for line in found:
        print(line)
    return 1 if found else 0


if __name__ == '__main__':
    sys.exit(main(sys.argv[1:]))
