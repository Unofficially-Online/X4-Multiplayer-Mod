"""Build vulkan-1.dll for a PC without a graphics card, XINPUT1_3.dll for a Windows that has none, and their test
program, with Zig 0.15.2's C compiler.

    python src/native/vk_null/build.py --zig ZIG --out FOLDER                 writes the three
    FOLDER/vk_null_check.exe FOLDER/vulkan-1.dll FOLDER/XINPUT1_3.dll         the test; exit 0 is green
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
    with tempfile.TemporaryDirectory(prefix='vk-null-') as scratch:
        for name, words in (('vulkan-1.dll', ['-shared', str(HERE / 'vk_null.c'), '-luser32']),
                            ('XINPUT1_3.dll', ['-shared', str(HERE / 'no_pads.c')]),
                            ('vk_null_check.exe', ['-municode', str(HERE / 'tests/check.c')])):
            made = Path(scratch) / name
            subprocess.run([zig, *FLAGS, *words, '-o', str(made)], check=True)
            data = made.read_bytes()
            (args.out / name).write_bytes(data)
            print(name, len(data), hashlib.sha256(data).hexdigest())


if __name__ == '__main__':
    main()
