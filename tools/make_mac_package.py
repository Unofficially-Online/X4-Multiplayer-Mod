"""The Mac (CrossOver) package of a release: python tools/make_mac_package.py --msi X4-Online-<version>-windows.msi --out DIR

A Mac player runs the Windows X4 under CrossOver; X4 Online for them is the SAME Windows installer, installed into the
CrossOver bottle that holds Steam and X4 (docs/MAC-CROSSOVER.md). This tool puts that installer, unchanged, beside the
two Mac scripts and the guide into one zip:

  X4-Online-<version>-mac-crossover.zip
    X4-Online-<version>-mac-crossover/
      install-crossover.command     tools/mac/, with this installer's name and SHA-256 and the X4 builds it plays
      uninstall-crossover.command
      MAC-CROSSOVER.md              docs/MAC-CROSSOVER.md
      X4-Online-<version>-windows.msi   the release's installer, byte for byte (so the release id is the Windows players')

The scripts are executable in the zip (macOS's Archive Utility keeps the bits). The zip is reproducible: fixed times,
fixed order. Nothing of X4 is in it."""
import argparse
import hashlib
import re
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCRIPTS = ('install-crossover.command', 'uninstall-crossover.command')
GUIDE = 'MAC-CROSSOVER.md'
MSI_MAGIC = bytes.fromhex('d0cf11e0a1b11ae1')   # a Windows Installer database is an OLE compound file
STAMP = (2026, 1, 1, 0, 0, 0)
PLACEHOLDER = re.compile(r'@[A-Z0-9_]+@')


def refuse(text):
    raise SystemExit('make_mac_package: ' + text)


def x4_builds():
    sys.path.insert(0, str(ROOT / 'src'))
    try:
        from lockstep.launcher import shop
        from lockstep.launcher.x4_builds import BUILDS
    finally:
        sys.path.pop(0)
    return [build['sha256'] for build in BUILDS if shop.of_build(build) == shop.STEAM]   # GOG's X4: on Windows only


def version_of(msi, version=None):
    if version:
        text = str(version).lstrip('v')
    else:
        m = re.fullmatch(r'X4-Online-(.+?)(-windows)?\.msi', Path(msi).name)   # without the word up to 0.29.9.5
        if not m:
            refuse(f'{Path(msi).name}: name the version with --version (the installer is not X4-Online-<version>-windows.msi)')
        text = m[1]
    if not re.fullmatch(r'\d{1,3}\.\d{1,3}\.\d{1,5}(\.\d{1,5})?(-(pre\d+|experimental\d*))?', text):
        refuse(f'{text!r} is no release version (0.26.5, 0.26.5.3, 0.26.6-pre1, 0.29.9.9-experimental)')
    return text


def sha256(path):
    digest = hashlib.sha256()
    with open(path, 'rb') as f:
        for block in iter(lambda: f.read(1 << 20), b''):
            digest.update(block)
    return digest.hexdigest()


def filled(text, values):
    """A script with its @NAME@ placeholders filled; every placeholder must be known."""
    for key, value in values.items():
        text = text.replace(f'@{key}@', value)
    left = sorted(set(PLACEHOLDER.findall(text)))
    if left:
        refuse('placeholders left in a script: ' + ', '.join(left))
    return text


def entry(name, mode):
    info = zipfile.ZipInfo(name, STAMP)
    info.external_attr = (0o100000 | mode) << 16
    info.create_system = 3   # Unix: the mode bits count
    info.compress_type = zipfile.ZIP_DEFLATED
    return info


REQUIRED = 'wineplat.py'   # the launcher's Wine module: an installer from before it has no Mac support


def msi_files(msi):
    """The long names of the files an installer installs (its File table), or None where msilib is missing (it is
    Windows' and Python 3.12's or older)."""
    try:
        import warnings
        with warnings.catch_warnings():
            warnings.simplefilter('ignore', DeprecationWarning)
            import msilib
    except ImportError:
        return None
    view = msilib.OpenDatabase(str(msi), msilib.MSIDBOPEN_READONLY).OpenView('SELECT `FileName` FROM `File`')
    view.Execute(None)
    names = set()
    while (row := view.Fetch()) is not None:
        names.add(row.GetString(1).rpartition('|')[2])
    view.Close()
    return names


def build(msi, out, version=None, files=msi_files):
    msi = Path(msi)
    if not msi.is_file():
        refuse(f'no installer at {msi}')
    with open(msi, 'rb') as f:
        if f.read(8) != MSI_MAGIC:
            refuse(f'{msi} is not a Windows Installer file')
    names = files(msi)
    if names is None:
        print(f'make_mac_package: cannot read {msi.name}\'s files here (no msilib): {REQUIRED} not checked')
    elif REQUIRED not in names:
        refuse(f'{msi.name} has no {REQUIRED}: its launcher would not work under CrossOver (an installer built '
               'before the Mac support); build the installer from a tree that has src/lockstep/launcher/wineplat.py')
    version = version_of(msi, version)
    msi_name = f'X4-Online-{version}-windows.msi'
    values = {'VERSION': version, 'MSI_NAME': msi_name, 'MSI_SHA256': sha256(msi), 'X4_SHA256S': ' '.join(x4_builds())}
    folder = f'X4-Online-{version}-mac-crossover'
    out = Path(out)
    out.mkdir(parents=True, exist_ok=True)
    target = out / f'{folder}.zip'
    tmp = target.with_name(target.name + '.new')
    with zipfile.ZipFile(tmp, 'w', compression=zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for script in SCRIPTS:
            text = (ROOT / 'tools' / 'mac' / script).read_text(encoding='utf-8').replace('\r\n', '\n')   # a CRLF checkout
            z.writestr(entry(f'{folder}/{script}', 0o755), filled(text, values).encode('utf-8'))
        z.writestr(entry(f'{folder}/{GUIDE}', 0o644), (ROOT / 'docs' / GUIDE).read_bytes())
        with open(msi, 'rb') as source, z.open(entry(f'{folder}/{msi_name}', 0o644), 'w') as sink:
            for block in iter(lambda: source.read(1 << 20), b''):
                sink.write(block)
    tmp.replace(target)
    return target, values


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument('--msi', required=True, help='the release installer X4-Online-<version>-windows.msi')
    parser.add_argument('--version', help='the release version (default: from the installer name)')
    parser.add_argument('--out', default='dist', help='folder for the zip (default dist)')
    args = parser.parse_args(argv)
    target, values = build(args.msi, args.out, args.version)
    print(f'{target} ({target.stat().st_size} bytes): installer {values["MSI_NAME"]} sha256 {values["MSI_SHA256"]}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
