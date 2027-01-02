"""X4 from GOG on Linux (docs/LINUX-PROTON.md): gogplat's search in Heroic's and Lutris' own files, and what linuxplat makes of it:
which X4, which prefix, which Proton or Wine, and what a player reads when a piece is missing.

Synthetic only: fake homes with the files these programs write (their formats read from their sources, December 2026). No Heroic, no
Lutris, no Proton and no X4 runs here."""
import contextlib
import io
import json
import os
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import game, gogplat, linuxplat, shop  # noqa: E402
from test_linux_proton import FLATPAK, POSIX, SHELL, Scripts, fake_steam, write  # noqa: E402

HEROIC, HEROIC_FLATPAK = '.config/heroic', '.var/app/com.heroicgameslauncher.hgl/config/heroic'
LUTRIS, LUTRIS_FLATPAK = '.local/share/lutris', '.var/app/net.lutris.Lutris/data/lutris'
ELF = b'\x7fELF\x02\x01\x01' + bytes(9) + b'\x02\x00\x3e\x00' + bytes(60)


def gog_x4(folder, native=False):
    """X4 as GOG's installers leave it, with nothing of X4 in it but names."""
    folder = Path(folder)
    if native:
        (folder / 'game').mkdir(parents=True)
        (folder / 'game/X4').write_bytes(ELF)
    else:
        write(folder / 'X4.exe', 'not X4')
        write(folder / f'goggame-{gogplat.X4_ID}.info', '{}')
    return folder


def proton(folder, app='4183110'):
    write(Path(folder) / 'proton', '#!/bin/sh\n')
    write(Path(folder) / 'toolmanifest.vdf', '"manifest"\n{\n\t"version" "2"\n' + (f'\t"require_tool_appid" "{app}"\n' if app else '')
          + '}\n')
    return Path(folder)


def umu(home, name='steamrt4'):
    entry = write(Path(home) / '.local/share/umu' / name / '_v2-entry-point', '#!/bin/sh\nexit 0\n')
    entry.chmod(0o755)
    return entry


def prefix(folder, made_by=None, umus=False, user='steamuser'):
    """A Proton's data folder after X4 ran in it. umus: as umu leaves it (pfx is a link to the folder itself)."""
    folder = Path(folder)
    inner = folder if umus else folder / 'pfx'
    (inner / 'drive_c/users' / user / 'Documents/Egosoft/X4').mkdir(parents=True, exist_ok=True)
    if umus:
        (folder / 'pfx').symlink_to('.')
    if made_by:
        write(folder / 'config_info', f'11.0-100\n{made_by}/files/share/fonts/\n')
    return folder


def heroic(home, where=HEROIC, x4=None, platform='windows', pfx=None, version=None, settings=True, sideload=False, **more):
    """Heroic's files for one X4. version: (type, program, name) of the Wine it is set to."""
    root = Path(home) / where
    own = dict(more)
    if pfx:
        own['winePrefix'] = str(pfx)
    if version:
        own['wineVersion'] = dict(zip(('type', 'bin', 'name'), map(str, version)))
    app = 'aBcD123' if sideload else gogplat.X4_ID
    if sideload:
        write(root / 'sideload_apps/library.json', json.dumps({'games': [
            {'app_name': 'other', 'install': {'executable': '/x/Other.exe', 'platform': 'windows'}},
            {'app_name': app, 'title': 'X4', 'install': {'executable': str(Path(x4) / 'X4.exe'), 'platform': 'windows'}}]}))
    else:
        write(root / 'gog_store/installed.json', json.dumps({'installed': [
            {'appName': '1207658924', 'install_path': '/x/Other', 'platform': 'windows'},
            {'appName': app, 'install_path': str(x4), 'platform': platform, 'executable': ''}]}))
    if settings:
        write(root / f'GamesConfig/{app}.json', json.dumps({app: own, 'version': 'v0', 'explicit': True}))
    else:
        write(root / 'config.json', json.dumps({'defaultSettings': own, 'version': 'v0'}))
    return root


def lutris(home, yml, where=LUTRIS, runner='wine', directory='', service='gog', service_id=gogplat.X4_ID, installed=1, config=None):
    root = Path(home) / where
    root.mkdir(parents=True, exist_ok=True)
    with contextlib.closing(sqlite3.connect(root / 'pga.db')) as db, db:
        db.execute('CREATE TABLE games (id INTEGER PRIMARY KEY, name TEXT, slug TEXT, runner TEXT, executable TEXT, directory TEXT, '
                   'installed INTEGER, configpath TEXT, service TEXT, service_id TEXT)')
        db.execute('INSERT INTO games (name, runner, directory, installed, configpath, service, service_id) VALUES (?,?,?,?,?,?,?)',
                   ('Other', 'wine', '/x', 1, 'other-1', 'gog', '1207658924'))
        db.execute('INSERT INTO games (name, runner, directory, installed, configpath, service, service_id) VALUES (?,?,?,?,?,?,?)',
                   ('X4: Foundations', runner, str(directory), installed, 'x4-foundations-1766000000', service, service_id))
    write((Path(home) / config if config else root) / 'games/x4-foundations-1766000000.yml', yml)
    return root


def tree(folder):
    """{path: (kind, size, time, content or link)} of everything under a folder."""
    out = {}
    for path in sorted(Path(folder).rglob('*')):
        info = path.lstat()
        content = os.readlink(path) if path.is_symlink() else path.read_bytes() if path.is_file() else None
        out[str(path.relative_to(folder))] = (path.is_symlink(), info.st_size if path.is_file() else 0, info.st_mtime_ns, content)
    return out


class Home(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, True)
        self.addCleanup(shop.here, shop.HERE)
        for patch in (mock.patch.object(game, 'LOCAL', self.home / 'kit/.local'), mock.patch.dict(game._READ, clear=True)):
            patch.start()
            self.addCleanup(patch.stop)

    def discover(self, **environ):
        return linuxplat.discover(self.home, environ)

    def problem(self, kind, **environ):
        with self.assertRaises(linuxplat.Problem) as caught:
            self.discover(**environ)
        self.assertEqual(caught.exception.kind, kind, caught.exception)
        return str(caught.exception)

    def heroic_x4(self, where=HEROIC, name='Proton 11.0', umus=False, **more):
        """Heroic with GOG's Windows X4, started once: (X4, Proton, prefix)."""
        x4 = gog_x4(self.home / 'Games/Heroic/X4 Foundations')
        tool = proton(self.home / where / 'tools/proton' / name)
        pfx = prefix(self.home / 'Games/Heroic/Prefixes/shared', tool, umus)
        heroic(self.home, where, x4, pfx=pfx, version=('proton', tool / 'proton', name), **more)
        return x4, tool, pfx


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class TheLinuxX4IsInstalled(Home):
    """The case most of GOG's players on Linux meet first: Heroic and Lutris offer the Linux X4 before the Windows one."""

    def test_heroic_says_what_is_there_and_the_steps(self):
        for where in (HEROIC, HEROIC_FLATPAK):
            for steam in (None, 'empty'):
                with self.subTest(where=where, steam=steam):
                    shutil.rmtree(self.home)
                    if steam:
                        fake_steam(self.home, x4=None, prefix=False)
                    heroic(self.home, where, gog_x4(self.home / 'Games/Heroic/X4 Foundations', native=True), platform='linux')
                    said = self.problem('native-build')
                    self.assertEqual(said.splitlines(), [
                        "You have the Linux version of X4 from GOG. Silver's Multiplayer Mod needs the Windows version, which Heroic runs through Proton.",
                        'In Heroic: open X4: Foundations and choose Uninstall, then Install again, and pick Windows under "Select '
                        'Platform Version to Install".',
                        'Start X4 once there (to the main menu, then quit), then run this again.',
                        'Your saves from the Linux version stay in ~/.config/EgoSoft/X4. The Windows version starts with its own, empty '
                        'list.',
                        'To go on with one of them, copy its file from the folder "save" there into the folder "save" of the Windows '
                        'version (Documents/Egosoft/X4 in its Wine prefix).'])
        self.assertEqual(linuxplat.CODES['native-build'], 12)

    def test_lutris_says_it_in_its_own_words(self):
        x4 = gog_x4(self.home / 'Games/x4', native=True)
        lutris(self.home, f'game:\n  exe: {x4}/start.sh\n', runner='linux', directory=x4)
        said = self.problem('native-build')
        self.assertIn('which Lutris runs through Wine.', said)
        self.assertIn('pick the Wine version in the list of installers', said)
        self.assertNotIn('Heroic', said)

    def test_the_folder_of_the_linux_x4_named_by_the_player(self):
        x4 = gog_x4(self.home / 'Games/Heroic/X4 Foundations', native=True)
        said = self.problem('native-build', X4ONLINE_GAME=str(x4))
        self.assertIn("This folder holds the Linux version of X4. Silver's Multiplayer Mod needs", said)
        self.assertIn('Install X4 again with Heroic or Lutris and pick the Windows version', said)
        heroic(self.home, x4=x4, platform='linux')
        for folder in (x4, x4 / 'game'):
            self.assertIn('In Heroic: open X4', self.problem('native-build', X4ONLINE_GAME=str(folder)))

    def test_a_windows_x4_beside_it_is_played(self):
        heroic(self.home, x4=gog_x4(self.home / 'Games/Heroic/X4 Foundations', native=True), platform='linux')
        x4, pfx = gog_x4(self.home / 'pfx-lutris/drive_c/GOG Games/X4 Foundations'), self.home / 'pfx-lutris'
        wine = write(self.home / LUTRIS / 'runners/wine/lutris-GE-8-26/bin/wine')
        lutris(self.home, f'game:\n  exe: {x4}/X4.exe\n  prefix: {pfx}\nwine:\n  version: lutris-GE-8-26\n')
        found = self.discover()
        self.assertEqual((found.program, found.game, found.wine), ('Lutris', x4, wine))


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class Heroic(Home):
    def test_native_package_and_flatpak(self):
        for where in (HEROIC, HEROIC_FLATPAK):
            with self.subTest(where):
                shutil.rmtree(self.home)
                x4, tool, pfx = self.heroic_x4(where)
                found = self.discover()
                self.assertEqual((found.program, found.game, found.proton, found.compatdata), ('Heroic', x4, tool, pfx))
                self.assertEqual((found.steam, found.library, found.wine, found.runtime, found.own_prefix), (None, None, None, None, False))
                self.assertEqual(found.documents, pfx / 'pfx/drive_c/users/steamuser/Documents')
                self.assertEqual(found.drive_c, pfx / 'pfx/drive_c')
                self.assertEqual(linuxplat.data_home(found, self.home, {}), self.home / '.local/share/x4-online')

    def test_umus_container_and_umus_prefix(self):
        for umus in (False, True):
            with self.subTest(umus=umus):
                shutil.rmtree(self.home)
                _x4, tool, pfx = self.heroic_x4(HEROIC_FLATPAK, umus=umus)
                entry = umu(self.home)       # a Flatpak's umu lays its container into this PC's own folder
                umu(self.home, 'steamrt3')   # another Proton's
                found = self.discover()
                self.assertEqual(found.runtime, entry)
                self.assertEqual(linuxplat.proton_command(found, '/v/X4.exe', ['-x'], which=lambda _n: None, sys_node=self.home),
                                 [str(entry), '--verb=waitforexitandrun', '--', str(tool / 'proton'), 'waitforexitandrun', '/v/X4.exe',
                                  '-x'])
                self.assertTrue((found.documents / 'Egosoft/X4').is_dir())
                env = linuxplat.proton_environment(found, {'PATH': '/bin'}, {'X4ONLINE_HOME': '/data/x4-online'}, ntsync_dev=None)
                self.assertEqual((env['STEAM_COMPAT_DATA_PATH'], env['STEAM_COMPAT_CLIENT_INSTALL_PATH']), (str(pfx), ''))
                self.assertEqual(env['STEAM_COMPAT_MOUNTS'].split(':'), ['/data/x4-online', str(found.game), str(pfx), str(tool)])
                self.assertEqual(env['STEAM_COMPAT_APP_ID'], '392160')
                # with a SteamGameId Proton's steam.exe looks for a Steam client and hangs in an error box where there is none
                env = linuxplat.proton_environment(found, {'SteamGameId': '1', 'SteamAppId': '1'}, {}, ntsync_dev=None)
                self.assertFalse({'SteamGameId', 'SteamAppId'} & set(env))
                # umu's words: GE-Proton asks for the game's number, and ends where nothing in the prefix's path is one
                self.assertEqual((env['UMU_ID'], env['STORE'], env['PWD']), ('umu-0', 'gog', str(found.game)))
                self.assertNotIn('shadercache', json.dumps(env))
                self.assertNotIn('Steam', env['STEAM_COMPAT_TOOL_PATHS'])
                self.assertIsNone(self.discover(X4ONLINE_NO_CONTAINER='1').runtime)

    def test_plain_wine(self):
        x4, pfx = gog_x4(self.home / 'Games/X4'), self.home / 'Prefixes/x4'
        (pfx / 'drive_c/users/ann/Documents/Egosoft/X4').mkdir(parents=True)
        wine = write(self.home / HEROIC / 'tools/wine/Wine-GE-8-26/bin/wine')
        heroic(self.home, x4=x4, pfx=pfx, version=('wine', wine, 'Wine-GE-8-26'))
        with mock.patch.dict(os.environ, {'USER': 'ann'}):
            found = self.discover()
            self.assertEqual((found.wine, found.proton, found.runtime, found.proton_name), (wine, None, None, 'Wine-GE-8-26'))
            self.assertEqual(found.documents, pfx / 'drive_c/users/ann/Documents')
        self.assertEqual(linuxplat.proton_command(found, '/v/X4.exe', ['-x'], which=lambda _n: None, sys_node=self.home),
                         [str(wine), '/v/X4.exe', '-x'])
        env = linuxplat.proton_environment(found, {'WINEFSYNC': '0'}, {}, ntsync_dev=None)
        self.assertEqual((env['WINEPREFIX'], env['WINEESYNC'], env['WINEFSYNC']), (str(pfx), '1', '0'))
        self.assertNotIn('STEAM_COMPAT_DATA_PATH', env)
        self.assertEqual(linuxplat.wine_to_unix('C:\\users\\ann', found), str(pfx / 'drive_c/users/ann'))
        prefix(pfx)      # a Proton's prefix of before beside it: plain Wine keeps to its own
        self.assertEqual(self.discover().drive_c, pfx / 'drive_c')

    def test_a_wine_is_started_as_a_64_bit_program_with_its_own_libraries(self):
        root = self.home / HEROIC / 'tools/wine/Wine-GE-8-26'
        wine = write(root / 'bin/wine')
        pfx = self.home / 'Prefixes/x4'
        (pfx / 'drive_c/users/ann/Documents/Egosoft/X4').mkdir(parents=True)
        heroic(self.home, x4=gog_x4(self.home / 'Games/X4'), pfx=pfx, version=('wine', wine, 'Wine-GE-8-26'))
        self.assertEqual(self.discover().wine, wine, 'newer builds have no wine64')
        self.assertNotIn('LD_LIBRARY_PATH', linuxplat.proton_environment(self.discover(), {}, {}))
        write(root / 'bin/wine64')
        for lib in ('lib', 'lib64'):
            (root / lib / 'wine').mkdir(parents=True)
        (root / 'lib64/gstreamer-1.0').mkdir()
        found = self.discover()
        self.assertEqual(found.wine, root / 'bin/wine64')
        env = linuxplat.proton_environment(found, {'LD_LIBRARY_PATH': '/his'}, {})
        self.assertEqual((env['LD_LIBRARY_PATH'], env['GST_PLUGIN_SYSTEM_PATH_1_0']),
                         (f'{root}/lib64:{root}/lib:/his', f'{root}/lib64/gstreamer-1.0'))
        self.assertEqual(gogplat.library_paths('/usr/bin/wine', {}), {})

    def test_what_the_player_turned_off_stays_off(self):
        ntsync = write(self.home / 'dev-ntsync')
        self.heroic_x4(enableEsync=False, enableFsync=False, disableNTSync=True)
        env = linuxplat.proton_environment(self.discover(), {}, {}, ntsync_dev=ntsync)
        self.assertEqual({k: env.get(k) for k in ('PROTON_NO_ESYNC', 'PROTON_NO_FSYNC', 'PROTON_NO_NTSYNC', 'PROTON_USE_NTSYNC')},
                         {'PROTON_NO_ESYNC': '1', 'PROTON_NO_FSYNC': '1', 'PROTON_NO_NTSYNC': '1', 'PROTON_USE_NTSYNC': None})
        self.heroic_x4(enableEsync=True, enableFsync=True, disableNTSync=False)
        env = linuxplat.proton_environment(self.discover(), {}, {}, ntsync_dev=ntsync)
        self.assertEqual((env['PROTON_USE_NTSYNC'], [k for k in env if k.startswith('PROTON_NO')]), ('1', []))
        shutil.rmtree(self.home / HEROIC)
        pfx = self.home / 'Games/x4'
        gog_x4(pfx / 'drive_c/X4')
        root = lutris(self.home, f'game:\n  exe: {pfx}/drive_c/X4/X4.exe\nwine:\n  fsync: false\n  version: wine-9\n')
        write(root / 'runners/wine/wine-9/bin/wine')
        write(root / 'runners/wine.yml', 'wine:\n  esync: false\n  fsync: true\n')
        env = linuxplat.proton_environment(self.discover(), {}, {}, ntsync_dev=ntsync)
        self.assertEqual((env['WINEESYNC'], env['WINEFSYNC']), ('0', '0'))

    def test_the_programs_general_settings_and_a_program_added_by_hand(self):
        self.heroic_x4(settings=False)
        self.assertEqual(self.discover().proton_name, 'Proton 11.0')
        shutil.rmtree(self.home)
        x4, tool, _pfx = self.heroic_x4(sideload=True)
        self.assertEqual((self.discover().game, self.discover().proton), (x4, tool))

    def test_not_started_yet_and_no_proton_any_more(self):
        x4 = gog_x4(self.home / 'Games/X4')
        tool = proton(self.home / HEROIC / 'tools/proton/GE-Proton10-25')
        heroic(self.home, x4=x4, pfx=self.home / 'Prefixes/x4', version=('proton', tool / 'proton', 'Proton - GE-Proton10-25'))
        said = self.problem('no-prefix')
        self.assertIn('X4 has not run in Heroic on this PC yet', said)
        self.assertIn('Start X4 once in Heroic (to the main menu, then quit)', said)
        (self.home / 'Prefixes/x4/drive_c').mkdir(parents=True)      # a plain Wine prefix: a Proton would make a new one in it
        self.problem('no-prefix')
        prefix(self.home / 'Prefixes/x4')
        self.assertEqual(self.discover().proton, tool)
        shutil.rmtree(tool)
        proton(self.home / HEROIC / 'tools/proton/GE-Proton9-1')     # never another Proton than the one that is set
        said = self.problem('no-proton')
        self.assertIn('Heroic runs X4 with "Proton - GE-Proton10-25", which Silver\'s Multiplayer Mod cannot find', said)
        self.assertEqual(self.discover(X4ONLINE_PROTON=str(self.home / HEROIC / 'tools/proton/GE-Proton9-1')).proton_name, 'chosen')
        (x4 / 'X4.exe').unlink()
        self.assertIn('there is no X4.exe in that folder', self.problem('no-x4'))

    def test_damaged_files_are_no_x4(self):
        for text in ('', '{', '[]', '{"installed": {"a": 1}}', '{"installed": [1, null, {"appName": 1588366064}]}'):
            with self.subTest(text):
                write(self.home / HEROIC / 'gog_store/installed.json', text)
                write(self.home / HEROIC / 'sideload_apps/library.json', text)
                self.assertEqual(gogplat.heroic(self.home, {}), [])


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class Lutris(Home):
    def test_its_gog_installer(self):
        for where, config in ((LUTRIS, None), (LUTRIS_FLATPAK, None), (LUTRIS, '.config/lutris')):
            with self.subTest(where=where, config=config):
                shutil.rmtree(self.home)
                directory = self.home / 'Games/gog/x4-foundations'
                x4 = gog_x4(directory / 'pfx/drive_c/GOG Games/X4 Foundations')
                (directory / 'pfx/drive_c/users/steamuser/Documents').mkdir(parents=True)
                (directory / 'pfx/pfx').symlink_to('.')
                old = proton(self.home / '.local/share/umu/compatibilitytools/GE-Proton10-9')
                proton(self.home / '.local/share/umu/compatibilitytools/GE-Proton10-25')
                write(directory / 'pfx/config_info', f'x\n{old}/files/share/fonts/\n')
                # as Lutris writes it: a long path is broken at its space and goes on one step further in
                lutris(self.home, f'game:\n  arch: win64\n  args: ""\n  exe: {directory}/pfx/drive_c/GOG\n    Games/X4 Foundations/X4.exe\n'
                                  f"  prefix: '{directory}/pfx'\nsystem: {{}}\nwine:\n  version: ge-proton\n", where,
                       directory=directory, config=config)
                found = self.discover()
                self.assertEqual((found.program, found.game, found.compatdata), ('Lutris', x4, directory / 'pfx'))
                self.assertEqual(found.proton, old)    # the one that made the prefix, not the newest
                (directory / 'pfx/config_info').unlink()
                self.assertEqual(self.discover().proton.name, 'GE-Proton10-25')

    def test_its_own_wine_the_prefix_above_the_game_and_the_general_setting(self):
        pfx = self.home / 'Games/x4'
        x4 = gog_x4(pfx / 'drive_c/GOG Games/X4 Foundations')
        root = lutris(self.home, 'game:\n  exe: drive_c/GOG Games/X4 Foundations/X4.exe\n', directory=pfx, service='', service_id='')
        write(root / 'runners/wine.yml', 'wine:\n  version: wine-ge-8-26-x86_64\n')
        self.assertIn('Lutris runs X4 with "wine-ge-8-26-x86_64"', self.problem('no-proton'))
        wine = write(root / 'runners/wine/wine-ge-8-26-x86_64/bin/wine')
        found = self.discover()
        self.assertEqual((found.game, found.compatdata, found.wine), (x4, pfx, wine))

    def test_the_systems_wine_and_one_of_the_players(self):
        pfx = self.home / 'Games/x4'
        gog_x4(pfx / 'drive_c/X4')
        mine = write(self.home / 'my wine/bin/wine')
        for yml, which, runner in (('system', lambda _n: '/usr/bin/wine', Path('/usr/bin/wine')), ('system', lambda _n: None, None),
                                   (f'custom\n  custom_wine_path: {mine}', None, mine)):
            shutil.rmtree(self.home / LUTRIS, True)
            lutris(self.home, f'game:\n  exe: {pfx}/drive_c/X4/X4.exe\nwine:\n  version: {yml}\n')
            copy, = gogplat.lutris(self.home, {}, {}, which)
            self.assertEqual((copy.kind, copy.runner, copy.prefix), ('wine', runner, pfx))

    def test_no_prefix_anywhere(self):
        x4 = gog_x4(self.home / 'Games/x4')
        lutris(self.home, f'game:\n  exe: {x4}/X4.exe\nwine:\n  version: ge-proton\n')
        self.assertIn('X4 has not run in Lutris on this PC yet (no Wine prefix).', self.problem('no-prefix'))

    def test_not_installed_and_a_damaged_library(self):
        lutris(self.home, 'game:\n  exe: /x/X4.exe\n', installed=0)
        self.assertEqual(gogplat.lutris(self.home, {}), [])
        (self.home / LUTRIS / 'pga.db').write_bytes(b'no database')
        self.assertEqual(gogplat.lutris(self.home, {}), [])

    def test_yaml_as_lutris_writes_it(self):
        path = write(self.home / 'a.yml', "# x\ngame:\n    exe: /home/a/it's X4/X4.exe\n    env:\n        A: b\n    prefix: \"/a b/\\\n        \\ c\"\n"
                                          "    list:\n    - one\n    q: 'it''s'\nscalar: 3\nwine: {}\nsystem:\n    env:\n      exe: no\n")
        data = gogplat.read_yaml(path)
        self.assertEqual(data['game']['exe'], "/home/a/it's X4/X4.exe")
        self.assertEqual(data['game']['prefix'], '/a b/ c')
        self.assertEqual((data['game']['env'], data['game']['q']), ('', "it's"))
        self.assertNotIn('exe', data['system'])
        self.assertEqual(gogplat.read_yaml(self.home / 'none.yml'), {})


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class WhichX4(Home):
    def test_steams_players_see_no_change(self):
        fake_steam(self.home)
        before = self.discover()
        self.assertEqual((before.program, before.game.parent.name), ('Steam', 'common'))
        self.heroic_x4()
        with mock.patch.object(game, 'playable', lambda folder: True):
            self.assertEqual(self.discover(), before)
        with mock.patch.object(game, 'playable', lambda folder: 'Heroic' in str(folder)):    # Steam's is an older X4: as on Windows
            self.assertEqual(self.discover().program, 'Heroic')
        with mock.patch.object(game, 'playable', lambda folder: False):
            self.assertEqual(self.discover(), before)

    def test_gogs_x4_on_a_pc_with_steam(self):
        steam = fake_steam(self.home)
        x4, _tool, _pfx = self.heroic_x4()
        found = self.discover(X4ONLINE_GAME=str(x4))
        self.assertEqual((found.program, found.steam, found.library), ('Heroic', steam.resolve(), None))
        env = linuxplat.proton_environment(found, {}, {}, ntsync_dev=None)
        self.assertEqual(env['STEAM_COMPAT_CLIENT_INSTALL_PATH'], str(steam.resolve()))     # as Heroic does it
        self.assertNotIn('SteamGameId', env)

    def test_two_steams_and_the_folder_kept_for_a_start(self):
        fake_steam(self.home, x4=None, prefix=False)
        fake_steam(self.home, FLATPAK)
        found = self.discover()
        self.assertEqual(found.flavour, 'flatpak')
        self.assertEqual(self.discover(X4ONLINE_GAME=str(found.game)), found)

    def test_a_missing_step_in_steam_is_said_not_gogs(self):
        fake_steam(self.home, prefix=False)
        heroic(self.home, x4=gog_x4(self.home / 'X4', native=True), platform='linux')
        self.assertIn('Start X4 once from Steam', self.problem('no-prefix'))

    def test_nothing_anywhere(self):
        said = self.problem('no-steam')
        self.assertIn('X4 from GOG: install its Windows version with Heroic or Lutris', said)
        self.assertIn('--x4 /path/to/X4', said)
        fake_steam(self.home, x4=None, prefix=False)
        self.assertIn('x4-online folder', self.problem('no-x4'))

    def test_a_folder_heroic_knows_and_one_nobody_knows(self):
        x4, tool, pfx = self.heroic_x4()
        found = self.discover(X4ONLINE_GAME=str(x4))
        self.assertEqual((found.program, found.compatdata, found.own_prefix), ('Heroic', pfx, False))
        other = gog_x4(self.home / 'elsewhere/X4')
        found = self.discover(X4ONLINE_GAME=str(other), X4ONLINE_HOME=str(self.home / 'data'))
        self.assertEqual((found.program, found.game, found.compatdata, found.proton), ('', other, self.home / 'data/gog-prefix', tool))
        self.assertTrue(found.own_prefix)
        self.assertEqual(found.documents, self.home / 'data/gog-prefix/pfx/drive_c/users/steamuser/Documents')
        self.assertFalse((self.home / 'data').exists())     # looking makes nothing

    def test_a_folder_in_a_prefix_whose_proton_is_known(self):
        self.heroic_x4()
        tool = proton(self.home / HEROIC / 'tools/proton/GE-Proton10-9')
        pfx = prefix(self.home / 'mine', tool)
        found = self.discover(X4ONLINE_GAME=str(gog_x4(pfx / 'pfx/drive_c/Games/X4')))
        self.assertEqual((found.compatdata, found.proton, found.own_prefix), (pfx, tool, False))

    def test_no_proton_for_a_folder_of_the_players(self):
        x4 = gog_x4(self.home / 'elsewhere/X4')
        self.assertIn('Install Heroic or Lutris and a Proton in it', self.problem('no-proton', X4ONLINE_GAME=str(x4)))

    def test_the_chosen_folder_is_kept_and_an_update_knows_it(self):
        fake_steam(self.home)
        x4, _tool, _pfx = self.heroic_x4()
        out = []
        with mock.patch.object(linuxplat.Path, 'home', return_value=self.home), \
                mock.patch.dict(os.environ, {'X4ONLINE_HOME': str(self.home / 'data')}), \
                mock.patch.object(game, 'refusal', return_value=None):
            self.assertEqual(linuxplat.choose_folder(str(x4 / 'X4.exe'), out.append), 0)
            self.assertEqual(game.chosen_folder(), x4)
            self.assertEqual(self.discover().program, 'Heroic')
            self.assertEqual(linuxplat.choose_folder(str(self.home), out.append), linuxplat.CODES['no-x4'])
            self.assertIn('There is no X4.exe', out[-1])
            self.assertEqual(linuxplat.choose_folder('-', out.append), 0)
            self.assertEqual(self.discover().program, 'Steam')
        # the installer's check runs from a new package: the choice lies in the installed one
        write(self.home / 'data/current/kit/repo/.local/launcher-settings.json', json.dumps({'game': str(x4)}))
        self.assertEqual(self.discover(X4ONLINE_HOME=str(self.home / 'data')).program, 'Heroic')
        shutil.rmtree(x4)      # a kept folder without X4 stands in nobody's way
        self.assertEqual(self.discover(X4ONLINE_HOME=str(self.home / 'data')).program, 'Steam')

    def test_a_refused_folder_is_not_kept(self):
        x4, _tool, _pfx = self.heroic_x4()
        out = []
        with mock.patch.object(linuxplat.Path, 'home', return_value=self.home):
            self.assertEqual(linuxplat.choose_folder(str(x4), out.append), linuxplat.CODES['no-x4'])     # not a known X4.exe
        self.assertIsNone(game.chosen_folder())


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class NothingOfThePlayersIsTouched(Home):
    def test_looking_and_the_command_write_nothing(self):
        self.heroic_x4(umus=True)
        pfx = self.home / 'Games/x4'
        gog_x4(pfx / 'drive_c/X4')
        lutris(self.home, f'game:\n  exe: {pfx}/drive_c/X4/X4.exe\nwine:\n  version: system\n')
        umu(self.home)
        before = tree(self.home)
        found = self.discover()
        linuxplat.proton_command(found, '/v/X4.exe')
        linuxplat.proton_environment(found, {}, {'X4ONLINE_HOME': str(self.home / 'data')})
        self.assertEqual(tree(self.home), before)


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class Play(Home):
    def play(self, found, results=(), made=False):
        """linuxplat.play with a stand-in for every program: (its answer, the commands, what the player reads)."""
        calls, out = [], []

        def run(argv, **options):
            calls.append((list(map(str, argv)), options.get('env') or {}))
            if made and 'cmd.exe' in str(argv):
                (found.compatdata / 'pfx/drive_c').mkdir(parents=True)
            return subprocess.CompletedProcess(argv, results.pop(0) if results else 0)
        results = list(results)
        with mock.patch.object(linuxplat, 'install'), mock.patch.object(linuxplat, '_SETUP', found), \
                mock.patch.object(linuxplat, 'linux_x4s', return_value=[]), mock.patch.object(linuxplat, 'steam_pids', return_value=[]), \
                mock.patch.dict(os.environ, {'X4ONLINE_HOME': str(self.home / 'data')}), \
                mock.patch.object(linuxplat, 'discover', lambda: linuxplat.dataclasses.replace(found, runtime=None)):
            code = linuxplat.play(kit=self.home, run=run, out=out.append)
        return code, calls, '\n'.join(out)

    def test_no_steam_is_asked_and_one_x4_stays_for_the_whole_start(self):
        x4, _tool, _pfx = self.heroic_x4()
        umu(self.home)
        code, calls, said = self.play(self.discover())
        self.assertEqual((code, said), (0, ''))
        self.assertEqual(calls[0][0][1:], ['--verb=waitforexitandrun', '--', 'true'])
        self.assertEqual([c[0][2] for c in calls[1:]], ['doctor', 'lobby'])
        self.assertEqual({c[1]['X4ONLINE_GAME'] for c in calls[1:]}, {str(x4)})
        self.assertNotIn('X4ONLINE_NO_CONTAINER', calls[1][1])

    def test_steams_x4_still_needs_steam(self):
        fake_steam(self.home)
        code, calls, said = self.play(self.discover())
        self.assertEqual((code, calls), (4, []))
        self.assertIn('Steam is not running', said)

    def test_a_system_without_the_container(self):
        self.heroic_x4()
        umu(self.home)
        code, calls, said = self.play(self.discover(), [1])
        self.assertEqual(code, 0)
        self.assertIn('X4 runs without it', said)
        self.assertEqual(calls[1][1]['X4ONLINE_NO_CONTAINER'], '1')

    def test_a_prefix_of_our_own_is_made_first_and_said(self):
        self.heroic_x4()
        x4 = gog_x4(self.home / 'elsewhere/X4')
        found = self.discover(X4ONLINE_GAME=str(x4), X4ONLINE_HOME=str(self.home / 'data'))
        code, calls, said = self.play(found, made=True)
        self.assertEqual(code, 0)
        self.assertIn('Your own keys, settings and custom starts are not known there', said)
        self.assertTrue(calls[0][0][-4].endswith('cmd.exe'))
        self.assertEqual(calls[0][1]['STEAM_COMPAT_DATA_PATH'], str(self.home / 'data/gog-prefix'))
        shutil.rmtree(self.home / 'data')
        code, calls, said = self.play(found)
        self.assertEqual((code, len(calls)), (linuxplat.CODES['no-prefix'], 1))
        self.assertIn('could not make the Wine prefix', said)


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class InPlace(Home):
    def test_install_in_a_process_of_its_own(self):
        x4, tool, pfx = self.heroic_x4()
        script = (
            'import json\nfrom pathlib import Path\nfrom lockstep.launcher import linuxplat as m\n'
            f'm._SETUP = m.discover(Path({str(self.home)!r}), {{}})\nm.install()\n'
            'from lockstep.launcher import game, session, steam, profile, shop\n'
            f'game.LOCAL = Path({str(self.home / "kit/.local")!r})\n'
            "folder, source = game.locate()\ncmd = session.client_command(Path('/v'), 45841, 1, 7)\n"
            'print(json.dumps({"locate": [str(folder), source, shop.HERE], "steam": steam.status(), "gog": str(game.gog_install()),\n'
            '  "cmd": cmd, "docs": str(profile.known_documents()), "manager": shop.manager(), "view": game.copy_view(),\n'
            '  "words": shop.words("Install them in Steam", shop.GOG)}))\n')
        env = dict(os.environ, PYTHONPATH=str(ROOT / 'src'), X4ONLINE_HOME=str(self.home / 'data'), HOME=str(self.home))
        env.pop('X4ONLINE_PLATFORM', None)
        out = subprocess.run([sys.executable, '-B', '-c', script], capture_output=True, text=True, env=env, check=True)
        result = json.loads(out.stdout)
        self.assertEqual(result['locate'], [str(x4), 'gog', 'gog'])
        self.assertEqual((result['steam'][0], result['gog'], result['view']), (True, str(x4), None))
        self.assertIn(str(tool / 'proton'), result['cmd'])
        self.assertEqual(result['docs'], str(pfx / 'pfx/drive_c/users/steamuser/Documents'))
        self.assertEqual((result['manager'], result['words']), ('Heroic', 'Install them in Heroic or Lutris'))


@unittest.skipUnless(SHELL, 'the scripts run on Linux (not as root)')
class GogScripts(Scripts):
    """install.sh and x4-online with X4 from GOG and no Steam at all (Scripts' own tests stay in their module)."""

    def test_heroic_without_steam(self):
        x4 = gog_x4(self.home / 'Games/Heroic/X4 Foundations')
        tool = proton(self.home / HEROIC / 'tools/proton/Proton 11.0')
        pfx = prefix(self.home / 'Games/Heroic/Prefixes/shared', tool)
        heroic(self.home, x4=x4, pfx=pfx, version=('proton', tool / 'proton', 'Proton 11.0'))
        players = tree(self.home)
        out = self.run_script(self.package / 'install.sh', check=0)
        self.assertIn('From:    GOG, played in Heroic', out.stdout)
        self.assertNotIn('Steam must be running', out.stdout)
        data = self.home / '.local/share/x4-online'
        self.assertIn(str(pfx), self.run_script(data / 'x4-online', 'check', check=0).stdout)
        self.run_script(data / 'uninstall.sh', '--purge', check=0)
        now = tree(self.home)
        self.assertEqual({k: v for k, v in now.items() if k in players and v[3] is not None},
                         {k: v for k, v in players.items() if v[3] is not None})
        self.assertFalse(data.exists())

    def test_the_linux_x4_is_said_and_nothing_is_installed(self):
        heroic(self.home, HEROIC_FLATPAK, gog_x4(self.home / 'Games/Heroic/X4 Foundations', native=True), platform='linux')
        out = self.run_script(self.package / 'install.sh', check=12)
        self.assertIn('You have the Linux version of X4 from GOG', out.stdout + out.stderr)
        self.assertFalse((self.home / '.local/share/x4-online').exists())

    def test_the_menu_entry_shows_every_line_of_it(self):
        fake_steam(self.home)
        self.run_script(self.package / 'install.sh', check=0)
        shutil.rmtree(self.home / '.local/share/Steam')
        heroic(self.home, x4=gog_x4(self.home / 'Games/Heroic/X4 Foundations', native=True), platform='linux')
        notice = write(self.tmp / 'bin/notify-send', f'#!/bin/sh\nprintf "%s\\n" "$@" > {self.tmp}/notice\n')
        notice.chmod(0o755)
        self.env['PATH'] = f'{notice.parent}:{self.env["PATH"]}'
        self.run_script(self.home / '.local/share/x4-online/x4-online', check=12)
        shown = (self.tmp / 'notice').read_text()
        self.assertIn('You have the Linux version of X4 from GOG.', shown)
        self.assertIn('pick Windows under', shown)
        self.assertIn('copy its file from the folder "save"', shown)

    def test_a_folder_named_to_the_installer(self):
        x4 = gog_x4(self.home / 'my games/X4')
        proton(self.home / '.local/share/umu/compatibilitytools/GE-Proton10-25')
        self.run_script(self.package / 'install.sh', check=10)
        out = self.run_script(self.package / 'install.sh', '--x4', x4 / 'X4.exe', check=0)
        self.assertIn('a folder of your own', out.stdout)
        self.assertIn('Wine prefix of its own', out.stdout)
        self.assertIn('The folder was not kept', out.stdout)      # (this X4.exe is no X4)
        self.assertEqual(self.run_script(self.package / 'install.sh', '--x4', self.home / 'nowhere').returncode, 64)


for name in [n for n in dir(Scripts) if n.startswith('test_')]:
    setattr(GogScripts, name, None)      # not run twice
del Scripts, name


if __name__ == '__main__':
    unittest.main()
