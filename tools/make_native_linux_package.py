"""The Native Linux (ELF64) package of a release:

  python tools/make_native_linux_package.py --kit KIT --gate-so GATE_SO --portable-math-so MATH_SO \
      [--wire-crypto-so CRYPTO_SO] --version X.Y.Z --out DIR [--run] [--expect-release ID]

Produces:
  X4-Online-<version>-linux-native.tar.gz   (and with --run, self-extracting .run)
    X4-Online-<version>-linux-native/
      install-native.sh  uninstall-native.sh  x4-online-native   (0755, LF)
      README-LINUX-NATIVE.txt                                    (0644, from repo/docs/LINUX-NATIVE.md)
      VERSION                                                    (0644)
      kit/
        release.json            same schema + "platform": "linux-native"
        kit-manifest.json       SHA-256 of every kit file (including native/*.so)
        native/
          libx4lan_gate_64.so
          libx4mp_portable_math.so
          [libx4mp_wire_crypto.so]
        repo/                   from KIT/repo

Verification:
  python tools/make_native_linux_package.py --check PACKAGE [--expect-release ID]
checks layout, scripts LF + 0755, every kit file SHA-256 against kit-manifest.json,
"platform": "linux-native" in release.json, and ELF64 x86-64 shared-object headers
(\\x7fELF\\x02\\x01\\x01, ET_DYN, EM_X86_64) on every bundled native/*.so."""
import argparse
import gzip
import hashlib
import io
import json
import re
import struct
import sys
import tarfile
from datetime import datetime
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import make_release_kit as release_kit  # noqa: E402
import oldest_python  # noqa: E402

SCRIPTS = ('install-native.sh', 'uninstall-native.sh', 'x4-online-native')
GATE_SO = 'libx4lan_gate_64.so'
PORTABLE_MATH_SO = 'libx4mp_portable_math.so'
WIRE_CRYPTO_SO = 'libx4mp_wire_crypto.so'
VK_DISCARD_SO = 'vklayer/libVkLayer_x4mp_discard.so'
VK_DISCARD_JSON = 'vklayer/VkLayer_x4mp_discard.json'
REQUIRED_SO = (GATE_SO, PORTABLE_MATH_SO)
VERSION = re.compile(r'^\d{1,3}\.\d{1,3}\.\d{1,5}(\.\d{1,5})?(-(pre\d{1,3}|experimental\d*))?$')

ELF64_LE_MAGIC = b'\x7fELF\x02\x01\x01'
ET_DYN = 3
EM_X86_64 = 62


def package_name(version):
    return f'X4-Online-{version}-linux-native'


def validate_elf64_so(data, label):
    """Validate that `data` is a 64-bit little-endian x86-64 ELF shared object (ET_DYN, EM_X86_64)."""
    if len(data) < 64:
        raise SystemExit(f'{label}: too small to be an ELF64 shared object ({len(data)} bytes)')
    if data[:7] != ELF64_LE_MAGIC:
        raise SystemExit(f'{label}: not a 64-bit little-endian ELF binary (magic {data[:7]!r})')
    e_type, e_machine = struct.unpack_from('<HH', data, 16)
    if e_type != ET_DYN:
        raise SystemExit(f'{label}: expected ELF ET_DYN ({ET_DYN}), got e_type={e_type}')
    if e_machine != EM_X86_64:
        raise SystemExit(f'{label}: expected ELF EM_X86_64 ({EM_X86_64}), got e_machine={e_machine}')


def check_inputs(kit, gate_so, portable_math_so, wire_crypto_so=None, expect_release=None, vk_discard_dir=None):
    """Validate the input kit and native Linux .so binaries; return parsed release.json."""
    kit = Path(kit)
    needed = ['release.json', release_kit.MANIFEST, 'repo/docs/LINUX-NATIVE.md',
              *(f'repo/tools/linux/{name}' for name in SCRIPTS)]
    missing = [name for name in needed if not (kit / name).is_file()]
    if missing:
        raise SystemExit(f'{kit} is missing required native Linux kit files: {", ".join(missing)}')
    _, problems = release_kit.verify(kit)
    if problems:
        raise SystemExit(f'{kit} differs from its manifest: ' + '; '.join(problems[:10]))
    release = json.loads((kit / 'release.json').read_text(encoding='utf-8'))
    if expect_release and release.get('release') != expect_release:
        raise SystemExit(f'{kit} is release {release.get("release")}, not {expect_release}')
    manifest = json.loads((kit / release_kit.MANIFEST).read_text(encoding='utf-8'))
    oldest_python.refuse(oldest_python.folder_files(kit, manifest['files']), kit)   # a Linux player's own Python runs the launcher

    binaries = {}
    for target_name, src in (
        (GATE_SO, gate_so),
        (PORTABLE_MATH_SO, portable_math_so),
        *(([(WIRE_CRYPTO_SO, wire_crypto_so)]) if wire_crypto_so else []),
    ):
        p = Path(src)
        if not p.is_file():
            raise SystemExit(f'{target_name}: file not found: {p}')
        raw = p.read_bytes()
        validate_elf64_so(raw, f'{target_name} ({p})')
        binaries[target_name] = raw

    vk_dir = Path(vk_discard_dir) if vk_discard_dir else (Path(gate_so).parent / 'vklayer')
    vk_so = vk_dir / 'libVkLayer_x4mp_discard.so'
    vk_json = vk_dir / 'VkLayer_x4mp_discard.json'
    if vk_discard_dir and not (vk_so.is_file() and vk_json.is_file()):
        raise SystemExit(f'vk-discard-dir missing layer files: {vk_dir}')
    if vk_so.is_file() and vk_json.is_file():
        raw_vk = vk_so.read_bytes()
        validate_elf64_so(raw_vk, f'{VK_DISCARD_SO} ({vk_so})')
        binaries[VK_DISCARD_SO] = raw_vk
        binaries[VK_DISCARD_JSON] = vk_json.read_bytes().replace(b'\r\n', b'\n')
    return release, binaries


def stamp(release):
    """Archive timestamp: kit build time (release.json 'built', ISO), else 0."""
    try:
        return int(datetime.fromisoformat(str(release.get('built', '')).replace('Z', '+00:00')).timestamp())
    except ValueError:
        return 0


def _info(name, size, mode, mtime, kind=tarfile.REGTYPE):
    info = tarfile.TarInfo(name)
    info.size, info.mode, info.mtime, info.type = size, mode, mtime, kind
    info.uid = info.gid = 0
    info.uname = info.gname = ''
    return info


def build_tar(kit, version, release, binaries):
    """Build reproducible PAX .tar.gz bytes for X4-Online-<version>-linux-native."""
    kit = Path(kit)
    top = package_name(version)
    mtime = stamp(release)

    extra = {
        f'{top}/{name}': ((kit / 'repo/tools/linux' / name).read_bytes().replace(b'\r\n', b'\n'), 0o755)
        for name in SCRIPTS
    }
    extra[f'{top}/README-LINUX-NATIVE.txt'] = ((kit / 'repo/docs/LINUX-NATIVE.md').read_bytes().replace(b'\r\n', b'\n'), 0o644)
    extra[f'{top}/VERSION'] = (f'{version}\n'.encode('utf-8'), 0o644)

    # Assemble kit entries: copy repo/ and non-Windows kit metadata from input kit, replace native/ with ELF64 .so files.
    old_manifest = json.loads((kit / release_kit.MANIFEST).read_text(encoding='utf-8'))
    kit_entries = {}
    for rel in sorted(old_manifest.get('files', {})):
        if rel == 'release.json' or rel == release_kit.MANIFEST:
            continue
        if rel.startswith('native/') or rel.startswith('python/') or rel.endswith('.cmd') or rel.endswith('.pyw'):
            continue
        kit_entries[rel] = ((kit / rel).read_bytes(), 0o644)

    for so_name, so_bytes in sorted(binaries.items()):
        mode = 0o755 if so_name.endswith('.so') else 0o644
        kit_entries[f'native/{so_name}'] = (so_bytes, mode)

    native_release = dict(release)
    native_release['platform'] = 'linux-native'
    native_release['native'] = {
        so_name: hashlib.sha256(so_bytes).hexdigest() for so_name, so_bytes in sorted(binaries.items())
    }
    release_bytes = (json.dumps(native_release, indent=2, sort_keys=True) + '\n').encode('utf-8')
    kit_entries['release.json'] = (release_bytes, 0o644)

    new_manifest = {
        'schema': old_manifest.get('schema', release_kit.SCHEMA),
        'platform': 'linux-native',
        'files': {rel: hashlib.sha256(data).hexdigest() for rel, (data, _mode) in sorted(kit_entries.items())},
    }
    manifest_bytes = (json.dumps(new_manifest, indent=2, sort_keys=True) + '\n').encode('utf-8')
    kit_entries[release_kit.MANIFEST] = (manifest_bytes, 0o644)

    raw = io.BytesIO()
    with tarfile.open(fileobj=raw, mode='w', format=tarfile.PAX_FORMAT) as tar:
        folders = set()

        def folder(path):
            parts = path.split('/')[:-1]
            for i in range(1, len(parts) + 1):
                name = '/'.join(parts[:i])
                if name not in folders:
                    folders.add(name)
                    tar.addfile(_info(name, 0, 0o755, mtime, tarfile.DIRTYPE))

        for name, (data, mode) in sorted(extra.items()):
            folder(name)
            tar.addfile(_info(name, len(data), mode, mtime), io.BytesIO(data))
        for rel, (data, mode) in sorted(kit_entries.items()):
            name = f'{top}/kit/{rel}'
            folder(name)
            tar.addfile(_info(name, len(data), mode, mtime), io.BytesIO(data))

    out = io.BytesIO()
    with gzip.GzipFile(fileobj=out, mode='wb', mtime=mtime, compresslevel=9) as gz:
        gz.write(raw.getvalue())
    return out.getvalue()


def run_header(version):
    """Self-extracting .run shell header unpacking and running install-native.sh."""
    top = package_name(version)
    text = ('#!/bin/sh\n'
            f"# Silver's Multiplayer Mod {version} for Native Linux (ELF64): unpacks into a temporary folder and runs install-native.sh\n"
            '# (sh X4-Online-...run --help for options). The archive follows this header.\n'
            'set -eu\n'
            'tmp=$(mktemp -d "${TMPDIR:-/tmp}/x4-online-native.XXXXXX")\n'
            "trap 'rm -rf \"$tmp\"' EXIT\n"
            f'tail -n +{{SKIP}} "$0" | tar -xzf - -C "$tmp"\n'
            'status=0\n'
            f'"$tmp/{top}/install-native.sh" "$@" || status=$?\n'
            'exit "$status"\n')
    skip = text.count('\n') + 1
    return text.replace('{SKIP}', str(skip)).encode('utf-8')


def package_bytes(path):
    """Return .tar.gz bytes from either a .tar.gz or a self-extracting .run."""
    data = Path(path).read_bytes()
    if data.startswith(b'#!/bin/sh\n'):
        header = data.split(b'\n')
        skip = re.search(rb'tail -n \+(\d+) ', data[:4096])
        if not skip:
            raise SystemExit(f'{path}: a .run without its tail line')
        data = b'\n'.join(header[int(skip.group(1)) - 1:])
    return data


def check_package(path, expect_release=None):
    """Verify a made .tar.gz or .run native Linux package; return parsed release.json or SystemExit."""
    data = package_bytes(path)
    try:
        tar = tarfile.open(fileobj=io.BytesIO(data), mode='r:gz')
    except (tarfile.TarError, OSError) as error:
        raise SystemExit(f'{path}: no package archive ({error})')

    with tar:
        members = {m.name: m for m in tar.getmembers()}
        tops = {name.split('/')[0] for name in members}
        if len(tops) != 1 or not next(iter(tops)).endswith('-linux-native'):
            raise SystemExit(f'{path}: one top folder X4-Online-<version>-linux-native expected, not {sorted(tops)}')
        top = next(iter(tops))

        def read(name):
            member = members.get(f'{top}/{name}')
            if member is None or not member.isfile():
                raise SystemExit(f'{path}: {name} is missing')
            return member, tar.extractfile(member).read()

        problems = []
        for name in SCRIPTS:
            member, text = read(name)
            if b'\r' in text:
                problems.append(f'{name} has CR line ends')
            if member.mode != 0o755:
                problems.append(f'{name} is mode {member.mode:o}, not 755')
        read('README-LINUX-NATIVE.txt')
        read('VERSION')

        _, manifest_raw = read(f'kit/{release_kit.MANIFEST}')
        manifest = json.loads(manifest_raw)
        want = manifest.get('files', {})
        have = {}
        for name, m in members.items():
            if m.isfile() and name.startswith(f'{top}/kit/'):
                rel = name[len(f'{top}/kit/'):]
                blob = tar.extractfile(m).read()
                have[rel] = hashlib.sha256(blob).hexdigest()
                if rel.startswith('native/') and rel.endswith('.so'):
                    try:
                        validate_elf64_so(blob, f'{path}:{rel}')
                    except SystemExit as err:
                        problems.append(str(err))
        have.pop(release_kit.MANIFEST, None)

        for req in REQUIRED_SO:
            if f'native/{req}' not in have:
                problems.append(f'required native library missing: native/{req}')

        missing = sorted(set(want) - set(have))
        extra = sorted(set(have) - set(want))
        changed = sorted(name for name in set(want) & set(have) if want[name] != have[name])
        for label, names in (('missing', missing), ('not in the manifest', extra), ('changed', changed)):
            if names:
                problems.append(f'kit files {label}: {", ".join(names[:5])}')

        release = json.loads(read('kit/release.json')[1])
        if release.get('platform') != 'linux-native':
            problems.append(f'release.json platform is {release.get("platform")!r}, not "linux-native"')
        if expect_release and release.get('release') != expect_release:
            problems.append(f'release {release.get("release")}, not {expect_release}')

        if problems:
            raise SystemExit(f'{path}: ' + '; '.join(problems))
    return release


def write(out, name, data):
    path = Path(out) / name
    path.write_bytes(data)
    if name.endswith('.run'):
        path.chmod(0o755)
    return path, hashlib.sha256(data).hexdigest()


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--kit', help='a release kit folder (tools/make_release_kit.py)')
    parser.add_argument('--gate-so', help='path to ELF64 libx4lan_gate_64.so')
    parser.add_argument('--portable-math-so', help='path to ELF64 libx4mp_portable_math.so')
    parser.add_argument('--wire-crypto-so', help='optional path to ELF64 libx4mp_wire_crypto.so')
    parser.add_argument('--vk-discard-dir', help='optional directory with libVkLayer_x4mp_discard.so + json')
    parser.add_argument('--version', help='the release number X.Y.Z or X.Y.Z-preN')
    parser.add_argument('--out', help='the folder for the package')
    parser.add_argument('--check', metavar='PACKAGE', help='check a made .tar.gz or .run instead of making one')
    parser.add_argument('--expect-release', help='the release id the kit must have (release.json "release")')
    parser.add_argument('--run', action='store_true', help='also write the self-extracting .run')
    args = parser.parse_args(argv)

    if args.check:
        release = check_package(args.check, args.expect_release)
        print(f'{args.check}: native Linux package OK, release {release.get("release")}')
        return 0
    if not (args.kit and args.gate_so and args.portable_math_so and args.version and args.out):
        parser.error('--kit, --gate-so, --portable-math-so, --version and --out are needed (or --check PACKAGE)')
    if not VERSION.match(args.version):
        parser.error(f'--version: X.Y.Z[.W] or X.Y.Z-preN, not {args.version!r}')

    release, binaries = check_inputs(
        args.kit, args.gate_so, args.portable_math_so, args.wire_crypto_so, args.expect_release,
        vk_discard_dir=args.vk_discard_dir,
    )
    Path(args.out).mkdir(parents=True, exist_ok=True)
    data = build_tar(args.kit, args.version, release, binaries)
    made = [write(args.out, package_name(args.version) + '.tar.gz', data)]
    if args.run:
        made.append(write(args.out, package_name(args.version) + '.run', run_header(args.version) + data))
    for path, digest in made:
        print(f'{digest}  {path.name}  ({path.stat().st_size} bytes, release {release.get("release")})')
    return 0


if __name__ == '__main__':
    sys.exit(main())
