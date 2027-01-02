"""Build XINPUT1_3.dll for a game view whose X4 lies on a drive without links (far_drive.c), and its test program, with Zig
0.15.2's C compiler.

    python src/native/far_drive/build.py --zig ZIG --out FOLDER        writes the two
    FOLDER/far_drive_check.exe FOLDER/XINPUT1_3.dll                    the test (Windows or Wine); exit 0 is green
"""
import argparse
import hashlib
from pathlib import Path
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
FLAGS = ['cc', '-target', 'x86_64-windows-gnu', '-std=gnu11', '-O2', '-Wall', '-Wextra', '-Werror']


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--zig', required=True, type=Path)
    parser.add_argument('--out', required=True, type=Path)
    args = parser.parse_args()
    args.out.mkdir(parents=True, exist_ok=True)
    zig = str(args.zig.resolve())
    # The import library and debug file the linker writes beside its output stay behind in the scratch folder.
    with tempfile.TemporaryDirectory(prefix='far-drive-') as scratch:
        for name, words in (('XINPUT1_3.dll', ['-shared', str(HERE / 'far_drive.c'), '-luser32']),
                            ('far_drive_check.exe', ['-municode', str(HERE / 'tests/check.c')])):
            made = Path(scratch) / name
            subprocess.run([zig, *FLAGS, *words, '-o', str(made)], check=True)
            data = made.read_bytes()
            (args.out / name).write_bytes(data)
            print(name, len(data), hashlib.sha256(data).hexdigest())


if __name__ == '__main__':
    main()
