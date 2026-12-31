"""The server package: a release's kit whose launcher can also hold a server (docs/NETPLAY.md "Headless server").

  python tools/make_server_package.py --kit KIT --no-card DIR --label "test 1" --out DIR [--zip FILE] [--tar FILE]

KIT is the release kit of the version the friends play (tools/make_release_kit.py). Its gate library, its release id and its
lobby server stay byte for byte, so players of the ordinary release join this server and need nothing new. New are the launcher
and the tools (this checkout's, which must be made from that release's line), the stand-in for a graphics card (DIR:
vulkan-1.dll and XINPUT1_3.dll, src/native/vk_null/build.py) and the starters.

  GUIDE.txt                                     how to set a server up, one page
  START SERVER.cmd, STOP SERVER.cmd, ...        Windows (x4ls server-start)
  server.sh                                     Linux; server-mac.command: CrossOver on a Mac
  app/                                          the kit, without the helper that puts a menu into X4

Refused: a kit that is not complete; anything between the kit's commit and this checkout that the players' PCs must have
alike (ALIKE: such a server would play another game than they do); a file that must not leave this PC
(make_release_kit.private_files)."""
import argparse
import json
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

TOOLS = Path(__file__).resolve().parent
ROOT = TOOLS.parent
sys.path.insert(0, str(TOOLS))
import make_playtest_kit as playtest_kit  # noqa: E402
import make_release_kit as release_kit  # noqa: E402

NAME = 'X4-Online-Server'
NO_CARD = ('vulkan-1.dll', 'XINPUT1_3.dll')
HELPER = ('helper.pyw', 'second.pyw', 'steam-menu', 'KIT.txt', 'VERIFY.cmd')   # the player's side: a server puts nothing into X4
SOURCES = ROOT / 'tools' / 'server_package'                                     # GUIDE.txt and the starters
# What every PC of a game must have alike: the gate library's source, and what the launcher puts into X4's game
ALIKE = ('src/native', 'src/rust', 'tools/dev', 'tools/build_play_overlay.py')
# the stand-in, a library of its own; and the page's words when a server was stopped (x4ls server --stop), no part of the world
APART = ('src/native/vk_null/', 'tools/dev/native_gate_probe.lua')


def refuse(text):
    raise SystemExit(f'make_server_package: {text}')


def game_changes(commit, root=ROOT):
    """The files the players' PCs must have alike that differ between the kit's commit and this checkout."""
    done = subprocess.run(['git', 'diff', '--name-only', commit, 'HEAD', '--', *ALIKE], cwd=root, capture_output=True, text=True)
    if done.returncode:
        refuse(f'the kit\'s commit {commit[:12]} is not in this checkout: {done.stderr.strip()[:200]}')
    return [name for name in done.stdout.splitlines() if not name.startswith(APART)]


def build(kit, no_card, out, label, root=ROOT, changes=game_changes, export=playtest_kit.export_repo, sources=SOURCES):
    """The package's folder out/NAME; returns (its path, its manifest)."""
    kit, no_card, out = Path(kit).resolve(), Path(no_card), Path(out).resolve()
    manifest, wrong = release_kit.verify(kit)
    if wrong:
        refuse(f'{kit} is not a complete release kit: ' + '; '.join(wrong[:5]))
    release = json.loads((kit / 'release.json').read_text(encoding='utf-8'))
    changed = changes(release['commit'], root)
    if changed:
        refuse(f'{len(changed)} files of the game differ from the kit\'s, first {changed[0]}: players of '
               f'{release["release"]} would not play what this server plays')
    package = out / NAME
    if package.exists():
        refuse(f'{package} exists: a package is never written over another')
    app = package / 'app'
    shutil.copytree(kit, app, ignore=lambda folder, names: [n for n in names if Path(folder) == kit and n in ('repo', *HELPER)])
    commit = export(app / 'repo', root, exclude=release_kit.REPO_LEFT_OUT)
    (app / 'native' / 'no-card').mkdir()
    for name in NO_CARD:
        release_kit.copy_dll(no_card / name, app / 'native' / 'no-card' / name)
    release_kit.write_json(app / 'release.json', {**release, 'server': {'label': label, 'commit': commit}})
    words = {'@VERSION@': str(release.get('version') or release['release']), '@LABEL@': label}
    for source in sorted(Path(sources).iterdir()):
        text = source.read_text(encoding='utf-8')
        for word, value in words.items():
            text = text.replace(word, value)
        end = '\n' if source.suffix in ('.sh', '.command') else release_kit.CRLF
        target = package / source.name
        target.write_bytes(text.replace('\r\n', '\n').replace('\n', end).encode('utf-8'))
        if end == '\n':
            target.chmod(0o755)
    found = release_kit.private_files(app)
    if found:
        refuse('the package would hold private files: ' + '; '.join(f'{path}: {why}' for path, why in found[:10]))
    made = {k: v for k, v in manifest.items() if k not in ('files', 'sessions')}
    made |= {'server': {'label': label, 'commit': commit}, 'files': playtest_kit.tree(app)}
    release_kit.write_json(app / release_kit.MANIFEST, made)
    return package, made


def pack_zip(package, target):
    with zipfile.ZipFile(target, 'w', zipfile.ZIP_DEFLATED) as archive:
        for path in sorted(package.rglob('*')):
            if path.is_file():
                archive.write(path, path.relative_to(package.parent).as_posix())


def pack_tar(package, target):
    """For Linux and Mac: the starters may run (a zip made on Windows does not say so)."""
    def rights(info):
        info.mode = 0o755 if info.isdir() or info.name.endswith(('.sh', '.command')) else 0o644
        info.uid = info.gid = 0
        info.uname = info.gname = ''
        return info
    with tarfile.open(target, 'w:gz') as archive:
        archive.add(package, package.name, filter=rights)


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument('--kit', required=True, type=Path)
    parser.add_argument('--no-card', required=True, type=Path)
    parser.add_argument('--label', required=True, help='which server version this is, e.g. "test 1"')
    parser.add_argument('--out', required=True, type=Path)
    parser.add_argument('--zip', type=Path)
    parser.add_argument('--tar', type=Path)
    args = parser.parse_args(argv)
    package, manifest = build(args.kit, args.no_card, args.out, args.label)
    print(f'{package}: release {manifest["release"]}, server {manifest["server"]["commit"][:12]}, {len(manifest["files"])} files')
    for target, pack in ((args.zip, pack_zip), (args.tar, pack_tar)):
        if target:
            pack(package, target)
            print(f'{target}  {target.stat().st_size} bytes  sha256 {playtest_kit.sha256(target)}')
    return 0


if __name__ == '__main__':
    sys.exit(main())
