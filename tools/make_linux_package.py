"""The Linux (Proton) package of a release: python tools/make_linux_package.py --kit KIT --version X.Y.Z --out DIR

  X4-Online-<version>-linux-proton.tar.gz   (and with --run the same as one self-extracting X4-Online-<version>-linux-proton.run)
    X4-Online-<version>-linux-proton/
      install.sh  uninstall.sh  x4-online   from the kit's own repo/tools/linux (the release's commit)
      README-LINUX.txt                      the kit's docs/LINUX-PROTON.md
      VERSION                               the release number
      kit/                                  the release kit, byte for byte: the same files as the Windows installer's
                                            (the same gate DLL and release id, so Linux and Windows players of one
                                            release play together; python/ is Windows': on Linux only workshop.py uses it)

The kit must match its manifest (make_release_kit.verify), and with --expect-release its release id must be that one
(the release workflow passes the id of the kit the MSI was made from). The archive is reproducible: files sorted, owner
0, one time stamp (the kit's build time), modes 0755 for the scripts and folders, 0644 for every other file. Runs on any
OS (the release workflow makes it on Windows beside the Mac package, from the kit the MSI is made from).
docs/LINUX-PROTON.md says what the scripts do.

  python tools/make_linux_package.py --check PACKAGE [--expect-release ID]
checks a made .tar.gz or .run (the release workflow's Linux job does, on Linux): the layout, the scripts LF and 0755,
every kit file equal to the kit's manifest, the release id."""
import argparse
import gzip
import hashlib
import io
import json
import re
import sys
import tarfile
from datetime import datetime
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
sys.path.insert(0, str(TOOLS))
import make_release_kit as release_kit  # noqa: E402
import oldest_python  # noqa: E402

SCRIPTS = ('install.sh', 'uninstall.sh', 'x4-online')
PICTURE = TOOLS / 'pictures' / 'x4-online.png'   # our own drawing, for the menu entry (install.sh)
NEEDED = ('release.json', 'native/x4lan_gate_64.dll', 'repo/src/lockstep/launcher/linuxplat.py',
          'repo/docs/LINUX-PROTON.md', *(f'repo/tools/linux/{name}' for name in SCRIPTS))
VERSION = re.compile(r'^\d{1,3}\.\d{1,3}\.\d{1,5}(\.\d{1,5})?(-(pre\d{1,3}|experimental\d*))?$')


def package_name(version):
    return f'X4-Online-{version}-linux-proton'


def check_kit(kit, expect_release=None):
    """The kit's release.json, or SystemExit: a kit that differs from its manifest, lacks the Linux files, or is
    another release than expected."""
    kit = Path(kit)
    missing = [name for name in NEEDED if not (kit / name).is_file()]
    if missing:
        raise SystemExit(f'{kit} is no release kit with the Linux files: missing {", ".join(missing)}')
    _, problems = release_kit.verify(kit)
    if problems:
        raise SystemExit(f'{kit} differs from its manifest: ' + '; '.join(problems[:10]))
    release = json.loads((kit / 'release.json').read_text(encoding='utf-8'))
    if expect_release and release.get('release') != expect_release:
        raise SystemExit(f'{kit} is release {release.get("release")}, not {expect_release}')
    oldest_python.refuse(oldest_python.folder_files(kit, kit_files(kit)), kit)   # a Linux player's own Python runs the launcher
    return release


def stamp(release):
    """The archive's time stamp: the kit's build time (release.json 'built', ISO), else 0."""
    try:
        return int(datetime.fromisoformat(str(release.get('built', '')).replace('Z', '+00:00')).timestamp())
    except ValueError:
        return 0


def kit_files(kit):
    """The kit's files to pack: its manifest's (in the manifest's order, sorted), nothing a PC made while playing."""
    manifest = json.loads((Path(kit) / release_kit.MANIFEST).read_text(encoding='utf-8'))
    return sorted([*manifest['files'], release_kit.MANIFEST])


def _info(name, size, mode, mtime, kind=tarfile.REGTYPE):
    info = tarfile.TarInfo(name)
    info.size, info.mode, info.mtime, info.type = size, mode, mtime, kind
    info.uid = info.gid = 0
    info.uname = info.gname = ''
    return info


def build_tar(kit, version, release):
    """The .tar.gz's bytes."""
    kit = Path(kit)
    top = package_name(version)
    mtime = stamp(release)
    # the scripts as sh reads them: LF only (.gitattributes keeps them so; a kit exported with CRLF would stop them)
    extra = {f'{top}/{name}': ((kit / 'repo/tools/linux' / name).read_bytes().replace(b'\r\n', b'\n'), 0o755)
             for name in SCRIPTS}
    extra[f'{top}/README-LINUX.txt'] = ((kit / 'repo/docs/LINUX-PROTON.md').read_bytes(), 0o644)
    extra[f'{top}/VERSION'] = (f'{version}\n'.encode(), 0o644)
    extra[f'{top}/{PICTURE.name}'] = (PICTURE.read_bytes(), 0o644)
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
        for rel in kit_files(kit):
            data = (kit / rel).read_bytes()
            name = f'{top}/kit/{rel}'
            folder(name)
            tar.addfile(_info(name, len(data), 0o644, mtime), io.BytesIO(data))
    out = io.BytesIO()
    with gzip.GzipFile(fileobj=out, mode='wb', mtime=mtime, compresslevel=9) as gz:
        gz.write(raw.getvalue())
    return out.getvalue()


def run_header(version, lines=None):
    """The self-extracting .run's shell part (the .tar.gz follows it): unpacks into a temporary folder and runs
    install.sh there with the .run's arguments."""
    top = package_name(version)
    text = ('#!/bin/sh\n'
            f"# Silver's Multiplayer Mod {version} for Linux (Proton): unpacks itself into a temporary folder and runs its install.sh\n"
            '# there (sh X4-Online-...run --help for its options). The archive follows this header.\n'
            'set -eu\n'
            'tmp=$(mktemp -d "${TMPDIR:-/tmp}/x4-online.XXXXXX")\n'
            "trap 'rm -rf \"$tmp\"' EXIT\n"
            f'tail -n +{{SKIP}} "$0" | tar -xzf - -C "$tmp"\n'
            'status=0\n'
            f'"$tmp/{top}/install.sh" "$@" || status=$?\n'
            'exit "$status"\n')
    skip = text.count('\n') + 1
    return text.replace('{SKIP}', str(skip)).encode()


def package_bytes(path):
    """The .tar.gz bytes of a made package: the file itself, or the archive after a .run's header."""
    data = Path(path).read_bytes()
    if data.startswith(b'#!/bin/sh\n'):
        header = data.split(b'\n')
        skip = re.search(rb'tail -n \+(\d+) ', data[:4096])
        if not skip:
            raise SystemExit(f'{path}: a .run without its tail line')
        data = b'\n'.join(header[int(skip.group(1)) - 1:])
    return data


def check_package(path, expect_release=None):
    """The kit's release.json of a made package, or SystemExit naming what is wrong."""
    data = package_bytes(path)
    try:
        tar = tarfile.open(fileobj=io.BytesIO(data), mode='r:gz')
    except (tarfile.TarError, OSError) as error:
        raise SystemExit(f'{path}: no package archive ({error})')
    with tar:
        members = {m.name: m for m in tar.getmembers()}
        tops = {name.split('/')[0] for name in members}
        if len(tops) != 1 or not next(iter(tops)).endswith('-linux-proton'):
            raise SystemExit(f'{path}: one top folder X4-Online-<version>-linux-proton expected, not {sorted(tops)}')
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
        read('README-LINUX.txt')
        read(PICTURE.name)
        _, manifest = read(f'kit/{release_kit.MANIFEST}')
        want = json.loads(manifest)['files']
        have = {name[len(f'{top}/kit/'):]: hashlib.sha256(tar.extractfile(m).read()).hexdigest()
                for name, m in members.items() if m.isfile() and name.startswith(f'{top}/kit/')}
        have.pop(release_kit.MANIFEST, None)
        missing = sorted(set(want) - set(have))
        extra = sorted(set(have) - set(want))
        changed = sorted(name for name in set(want) & set(have) if want[name] != have[name])
        for label, names in (('missing', missing), ('not in the manifest', extra), ('changed', changed)):
            if names:
                problems.append(f'kit files {label}: {", ".join(names[:5])}')
        release = json.loads(read('kit/release.json')[1])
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
    parser.add_argument('--version', help='the release number X.Y.Z or X.Y.Z-preN')
    parser.add_argument('--out', help='the folder for the package')
    parser.add_argument('--check', metavar='PACKAGE', help='check a made .tar.gz or .run instead of making one')
    parser.add_argument('--expect-release', help='the release id the kit must have (release.json "release")')
    parser.add_argument('--run', action='store_true', help='also the self-extracting .run')
    args = parser.parse_args(argv)
    if args.check:
        release = check_package(args.check, args.expect_release)
        print(f'{args.check}: package OK, release {release.get("release")}')
        return 0
    if not (args.kit and args.version and args.out):
        parser.error('--kit, --version and --out are needed to make a package (or --check PACKAGE)')
    if not VERSION.match(args.version):
        parser.error(f'--version: X.Y.Z[.W], X.Y.Z-preN or X.Y.Z[.W]-experimental, not {args.version!r}')
    release = check_kit(args.kit, args.expect_release)
    Path(args.out).mkdir(parents=True, exist_ok=True)
    data = build_tar(args.kit, args.version, release)
    made = [write(args.out, package_name(args.version) + '.tar.gz', data)]
    if args.run:
        made.append(write(args.out, package_name(args.version) + '.run', run_header(args.version) + data))
    for path, digest in made:
        print(f'{digest}  {path.name}  ({path.stat().st_size} bytes, release {release.get("release")})')
    return 0


if __name__ == '__main__':
    sys.exit(main())
