"""Build libx4mp_big_pages.so (Linux, LD_PRELOAD: X4's own memory in pages of 2 MB, X4MP_BIG_PAGES=1) and test it.

  python tools/dev/build_big_pages.py [--zig <zig 0.15.2>] [--cc gcc] [--test]

See src/native/big_pages/big_pages.c. With Zig (or X4LAN_ZIG) it is built for x86_64-linux-gnu.2.17, so it also loads
inside older Steam runtimes; --cc builds with the host's compiler. --test (a Linux host) runs a program of our own that
holds X4's kinds of memory, never X4: under X4's name with the switch on, with it off, and under another name. The output
goes to .local/big-pages/."""
import argparse
import os
from pathlib import Path
import shutil
import subprocess

ROOT = Path(__file__).resolve().parents[2]
SOURCE = ROOT / 'src/native/big_pages'
OUT = ROOT / '.local/big-pages'
NAME = 'libx4mp_big_pages.so'
FLAGS = ['-std=c11', '-O2', '-Wall', '-Wextra', '-Werror']
SHARED = ['-shared', '-fPIC', '-fvisibility=hidden', '-pthread', '-s']   # -s: no names of the builder's folders in it


def build(command):
    OUT.mkdir(parents=True, exist_ok=True)
    out = OUT / NAME
    subprocess.run([*command, *FLAGS, *SHARED, str(SOURCE / 'big_pages.c'), '-o', str(out)], check=True)
    return out


def test(library, cc):
    x4, other, prefix = OUT / 'X4.exe', OUT / 'not-x4', OUT / 'prefix'
    rows = prefix / 'drive_c/users/steamuser/Documents/Egosoft/X4/777/x4lan-big-pages.txt'   # as Proton lays X4's profile
    rows.parent.mkdir(parents=True, exist_ok=True)
    subprocess.run([cc, *FLAGS, '-pthread', str(SOURCE / 'test_big_pages.c'), '-o', str(x4)], check=True)
    shutil.copy2(x4, other)
    # name, program, X4MP_BIG_PAGES, _TEST, _LEAVE_MB, what the program must find of its memory, what the rows must say
    cases = (('on', x4, '1', '1', '64', 'big', (' state=on',)),
             ('off', x4, '0', '1', '64', 'small', ()),
             ('another program', other, '1', '1', '64', 'small', ()),
             ('little memory', x4, '1', '1', '99999999', 'small', (' state=on', ' end=little_memory for_good=0 ', ' all_asked_mb=0 ')),
             ('every piece long', x4, '1', '2', '64', 'some', (' end=too_slow for_good=1 ', ' all_asked_mb=6 ', ' over_20ms_playing=3 ',
                                                         ' leave_mb=64')))
    for name, program, switch, how, leave, finds, words in cases:
        rows.unlink(missing_ok=True)
        env = dict(os.environ, LD_PRELOAD=str(library), X4MP_BIG_PAGES=switch, X4MP_BIG_PAGES_TEST=how,
                   X4MP_BIG_PAGES_LEAVE_MB=leave, WINEPREFIX=str(prefix), STEAM_COMPAT_DATA_PATH='/nowhere')
        done = subprocess.run([str(program), '8', finds, '-personalfolderid', '777'], env=env, capture_output=True, text=True)
        said = rows.read_text(encoding='utf-8') if rows.is_file() else ''
        print(f'{name}: {done.stdout.strip()}{done.stderr.strip()}')
        print(''.join(f'  {line}\n' for line in said.splitlines()), end='')
        if done.returncode or bool(said) != bool(words) or any(word not in said for word in words):
            raise SystemExit(f'{name}: exit {done.returncode}, rows {said!r}')
    print(f'big pages: {len(cases)} of {len(cases)} right')


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--zig', help='Zig 0.15.2 (default: X4LAN_ZIG when set)')
    parser.add_argument('--cc', help='a compiler of this Linux host instead')
    parser.add_argument('--test', action='store_true')
    args = parser.parse_args()
    zig = args.zig or os.environ.get('X4LAN_ZIG')
    if not (args.cc or zig):
        parser.error('give --zig or --cc')
    library = build([args.cc] if args.cc else [zig, 'cc', '-target', 'x86_64-linux-gnu.2.17'])
    print(library)
    if args.test:
        test(library, args.cc or 'cc')


if __name__ == '__main__':
    main()
