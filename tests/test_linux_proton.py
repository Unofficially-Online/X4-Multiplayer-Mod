"""X4 Online on Linux (Proton): linuxplat's discovery on fake Steam trees, the Proton command, the functions it
replaces, the package builder, and (on Linux with sh) install.sh / x4-online / uninstall.sh end to end on a fake home.

Synthetic only: no Steam, no Proton, no X4 runs here. docs/LINUX-PROTON.md."""
import contextlib
import hashlib
import inspect
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
from lockstep.launcher import linuxplat  # noqa: E402
import make_linux_package  # noqa: E402

LINUX = sys.platform.startswith('linux')
POSIX = os.name == 'posix'
FLATPAK = '.var/app/com.valvesoftware.Steam/.local/share/Steam'
SNAP = 'snap/steam/common/.local/share/Steam'


def write(path, text=''):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding='utf-8')
    return path


def acf(app, installdir):
    return f'"AppState"\n{{\n\t"appid"\t\t"{app}"\n\t"installdir"\t\t"{installdir}"\n}}\n'


def fake_steam(home, where='.local/share/Steam', x4='windows', protons=('Proton 11.0',), mapping=None,
               config_info=None, runtime=True, library=None, prefix=True, user='12345'):
    """A Steam folder as Steam leaves it, with nothing of X4 in it but names. library: X4 in a second library folder
    (libraryfolders.vdf); x4: 'windows' (X4.exe), 'native' (the Linux build), None (not installed)."""
    root = Path(home) / where
    lib = Path(library) if library else root
    write(root / 'steamapps/libraryfolders.vdf',
          '"libraryfolders"\n{\n\t"0"\n\t{\n\t\t"path"\t\t"' + str(root) + '"\n\t}\n'
          + ('\t"1"\n\t{\n\t\t"path"\t\t"' + str(lib) + '"\n\t\t"apps"\n\t\t{\n\t\t\t"392160"\t\t"1"\n\t\t}\n\t}\n'
             if library else '') + '}\n')
    if x4:
        write(lib / 'steamapps/appmanifest_392160.acf', acf('392160', 'X4 Foundations'))
        game = lib / 'steamapps/common/X4 Foundations'
        write(game / ('X4.exe' if x4 == 'windows' else 'X4'), 'not X4')
        write(game / 'extensions/ego_dlc_split/content.xml', '<content/>')
    if prefix:
        (lib / 'steamapps/compatdata/392160/pfx/drive_c/users/steamuser/Documents').mkdir(parents=True)
    for name in protons:
        folder = (root / 'compatibilitytools.d' / name) if name.startswith('GE-') else (root / 'steamapps/common' / name)
        write(folder / 'proton', '#!/bin/sh\n')
        write(folder / 'version', f'1700000000 {name.replace(" ", "-").lower()}\n')
        write(folder / 'toolmanifest.vdf', '"manifest"\n{\n\t"version" "2"\n\t"commandline" "/proton %verb%"\n'
                                           '\t"require_tool_appid" "1628350"\n}\n')
        if name.startswith('GE-'):
            write(folder / 'compatibilitytool.vdf', '"compatibilitytools"\n{\n\t"compat_tools"\n\t{\n\t\t"' + name
                  + '"\n\t\t{\n\t\t\t"install_path" "."\n\t\t\t"display_name" "' + name + '"\n\t\t}\n\t}\n}\n')
    if runtime:
        write(root / 'steamapps/appmanifest_1628350.acf', acf('1628350', 'SteamLinuxRuntime_sniper'))
        write(root / 'steamapps/common/SteamLinuxRuntime_sniper/_v2-entry-point', '#!/bin/sh\n')
    if mapping:
        write(root / 'config/config.vdf', '"InstallConfigStore"\n{\n\t"Software"\n\t{\n\t\t"Valve"\n\t\t{\n\t\t\t"Steam"\n'
              '\t\t\t{\n\t\t\t\t"CompatToolMapping"\n\t\t\t\t{\n\t\t\t\t\t"392160"\n\t\t\t\t\t{\n\t\t\t\t\t\t"name"\t\t"'
              + mapping + '"\n\t\t\t\t\t\t"config"\t\t""\n\t\t\t\t\t}\n\t\t\t\t}\n\t\t\t}\n\t\t}\n\t}\n}\n')
    if config_info:
        write(lib / 'steamapps/compatdata/392160/config_info', config_info)
    if user:
        (root / 'userdata' / user / 'config').mkdir(parents=True)
    return root


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class Discovery(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, True)

    def discover(self, **environ):
        return linuxplat.discover(self.home, environ)

    def test_native_steam(self):
        root = fake_steam(self.home)
        found = self.discover()
        self.assertEqual(found.steam, root.resolve())
        self.assertEqual(found.game.name, 'X4 Foundations')
        self.assertEqual(found.flavour, 'native')
        self.assertEqual(found.proton.name, 'Proton 11.0')
        self.assertEqual(found.runtime.name, '_v2-entry-point')
        self.assertEqual(found.documents, found.compatdata / 'pfx/drive_c/users/steamuser/Documents')
        self.assertEqual(linuxplat.data_home(found, self.home, {}), self.home / '.local/share/x4-online')

    def test_flatpak_and_snap_keep_their_data_beside_steam(self):
        for where, kind in ((FLATPAK, 'flatpak'), (SNAP, 'snap')):
            with self.subTest(kind):
                home = Path(tempfile.mkdtemp())
                self.addCleanup(shutil.rmtree, home, True)
                root = fake_steam(home, where)
                found = linuxplat.discover(home, {})
                self.assertEqual(found.flavour, kind)
                self.assertEqual(linuxplat.data_home(found, home, {}), root.resolve().parent / 'x4-online')

    def test_x4_in_a_second_library(self):
        library = self.home / 'games/SteamLibrary'
        fake_steam(self.home, library=library)
        found = self.discover()
        self.assertEqual(found.library, library)
        self.assertEqual(found.compatdata, library / 'steamapps/compatdata/392160')

    def test_native_linux_build_says_the_steam_steps(self):
        fake_steam(self.home, x4='native')
        with self.assertRaises(linuxplat.Problem) as caught:
            self.discover()
        self.assertEqual(caught.exception.kind, 'native-build')
        text = str(caught.exception)
        self.assertIn('Force the use of a specific Steam Play compatibility tool', text)
        self.assertIn('Properties..., Compatibility', text)
        self.assertEqual(linuxplat.CODES['native-build'], 12)

    def test_missing_pieces(self):
        cases = {'no-steam': {}, 'no-x4': {'x4': None}, 'no-prefix': {'prefix': False},
                 'no-proton': {'protons': ()}, 'no-runtime': {'runtime': False}}
        for code, options in cases.items():
            with self.subTest(code):
                home = Path(tempfile.mkdtemp())
                self.addCleanup(shutil.rmtree, home, True)
                if code != 'no-steam':
                    fake_steam(home, **options)
                with self.assertRaises(linuxplat.Problem) as caught:
                    linuxplat.discover(home, {})
                self.assertEqual(caught.exception.kind, code)
                self.assertIn(code, linuxplat.CODES)

    def test_proton_by_steams_mapping(self):
        fake_steam(self.home, protons=('Proton 9.0 (Beta)', 'Proton 10.0', 'Proton 11.0', 'Proton - Experimental'),
                   mapping='proton_10')
        found = self.discover()
        self.assertEqual((found.proton.name, found.proton_name), ('Proton 10.0', 'mapping proton_10'))

    def test_proton_mapping_experimental_and_custom(self):
        fake_steam(self.home, protons=('Proton 11.0', 'Proton - Experimental'), mapping='proton_experimental')
        self.assertEqual(self.discover().proton.name, 'Proton - Experimental')
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, True)
        fake_steam(home, protons=('Proton 11.0', 'GE-Proton10-4'), mapping='GE-Proton10-4')
        found = linuxplat.discover(home, {})
        self.assertEqual((found.proton.name, found.proton.parent.name), ('GE-Proton10-4', 'compatibilitytools.d'))

    def test_proton_by_the_prefix_then_the_newest(self):
        fake_steam(self.home, protons=('Proton 9.0 (Beta)', 'Proton 10.0', 'Proton 11.0'),
                   config_info='10.0-100\n/x/steamapps/common/Proton 10.0/files/share/fonts/\n')
        # config_info names the folder by a path of the PC that made the prefix: found here by its name
        self.assertEqual(self.discover().proton_name, 'prefix')
        self.assertEqual(self.discover().proton.name, 'Proton 10.0')
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, True)
        fake_steam(home, protons=('Proton 9.0 (Beta)', 'Proton 11.0', 'Proton 10.0'))
        found = linuxplat.discover(home, {})
        self.assertEqual((found.proton.name, found.proton_name), ('Proton 11.0', 'newest'))

    def test_proton_chosen_by_the_player(self):
        fake_steam(self.home)
        mine = self.home / 'my-proton'
        write(mine / 'proton', '#!/bin/sh\n')
        found = self.discover(X4ONLINE_PROTON=str(mine))
        self.assertEqual((found.proton, found.proton_name, found.runtime), (mine, 'chosen', None))
        with self.assertRaises(linuxplat.Problem):
            self.discover(X4ONLINE_PROTON=str(self.home / 'nothing'))

    def test_vdf_keys_are_case_insensitive(self):
        entries = [('AppState', [('InstallDir', 'X4 Foundations')])]
        self.assertEqual(linuxplat.vdf_get(entries, 'appstate', 'installdir'), 'X4 Foundations')
        self.assertIsNone(linuxplat.vdf_get(entries, 'AppState', 'nothing'))

    def test_stale_native_manifest_in_first_library_finds_proton_in_second(self):
        lib2 = self.home / 'drive2'
        steam = fake_steam(self.home, library=lib2)
        # Put a stale appmanifest_392160.acf + native X4 (no X4.exe) in the primary Steam root
        write(steam / 'steamapps/appmanifest_392160.acf', '"AppState"\n{\n  "installdir" "X4 Foundations"\n}\n')
        write(steam / 'steamapps/common/X4 Foundations/X4', 'elf')
        found = self.discover()
        self.assertEqual(found.library, lib2)
        self.assertEqual(found.game, lib2 / 'steamapps/common/X4 Foundations')
        # X4ONLINE_GAME override also picks an explicit folder
        found_ov = self.discover(X4ONLINE_GAME=str(found.game))
        self.assertEqual(found_ov.game, found.game)


@unittest.skipUnless(POSIX, 'Linux paths (linuxplat runs on Linux only)')
class Running(unittest.TestCase):
    def setUp(self):
        self.home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.home, True)
        fake_steam(self.home)
        self.setup = linuxplat.discover(self.home, {})

    def test_proton_command_is_steams(self):
        view = Path('/lanes/c1')
        command = linuxplat.proton_command(self.setup, view / 'X4.exe', ['-personalfolderid', 45841])
        self.assertEqual(command[:3], [str(self.setup.runtime), '--verb=waitforexitandrun', '--'])
        self.assertEqual(command[3:], [str(self.setup.proton / 'proton'), 'waitforexitandrun', str(view / 'X4.exe'),
                                       '-personalfolderid', '45841'])
        beside = linuxplat.proton_command(self.setup, '/kit/python/python.exe', ['-m', 'x'], verb='run')   # with X4 open
        self.assertEqual(beside[1:3] + beside[4:], ['--verb=run', '--', 'run', '/kit/python/python.exe', '-m', 'x'])

    def test_proton_environment(self):
        fake_ntsync = self.home / 'ntsync'
        fake_ntsync.write_text('')
        env = linuxplat.proton_environment(self.setup, {'PATH': '/usr/bin'}, {'X4ONLINE_PROTON_LOG': '1',
                                                                             'X4ONLINE_HOME': '/data/x4-online'},
                                           ntsync_dev=fake_ntsync)
        self.assertEqual(env['STEAM_COMPAT_DATA_PATH'], str(self.setup.compatdata))
        self.assertEqual(env['STEAM_COMPAT_CLIENT_INSTALL_PATH'], str(self.setup.steam))
        self.assertEqual((env['SteamAppId'], env['SteamGameId'], env['STEAM_COMPAT_APP_ID']), ('392160',) * 3)
        self.assertEqual(env['STEAM_COMPAT_INSTALL_PATH'], str(self.setup.game))
        self.assertEqual(env['STEAM_COMPAT_SHADER_PATH'], str(self.setup.library / 'steamapps/shadercache/392160'))
        self.assertEqual(env['MESA_SHADER_CACHE_DIR'],
                         str(self.setup.library / 'steamapps/shadercache/392160/mesa_shader_cache_sf'))
        self.assertEqual(env['MESA_SHADER_CACHE_MAX_SIZE'], '10G')
        self.assertEqual(env['__GL_SHADER_DISK_CACHE_PATH'],
                         str(self.setup.library / 'steamapps/shadercache/392160/nvidiav1'))
        self.assertEqual(env['__GL_SHADER_DISK_CACHE_SKIP_CLEANUP'], '1')
        self.assertIn('/data/x4-online', env['STEAM_COMPAT_MOUNTS'].split(':'))
        self.assertIn(str(self.setup.library / 'steamapps/shadercache/392160'), env['STEAM_COMPAT_MOUNTS'].split(':'))
        self.assertEqual(env['PROTON_USE_NTSYNC'], '1')
        self.assertEqual((env['PROTON_LOG'], env['PROTON_LOG_DIR']), ('1', str(Path('/data/x4-online/logs'))))
        self.assertEqual(env['PATH'], '/usr/bin')
        # Respects explicit override and omits PROTON_USE_NTSYNC when /dev/ntsync is absent.
        env_off = linuxplat.proton_environment(self.setup, {'PROTON_USE_NTSYNC': '0'}, {}, ntsync_dev=fake_ntsync)
        self.assertEqual(env_off['PROTON_USE_NTSYNC'], '0')
        env_no = linuxplat.proton_environment(self.setup, {}, {}, ntsync_dev=self.home / 'missing_ntsync')
        self.assertNotIn('PROTON_USE_NTSYNC', env_no)

    def test_big_pages_unless_switched_off_and_the_container_shows_the_library(self):
        library = self.home / 'kit/native/libx4mp_big_pages.so'
        library.parent.mkdir(parents=True)
        library.write_bytes(b'ELF')
        base = {'X4ONLINE_BIG_PAGES_SO': str(library), 'LD_PRELOAD': '/usr/lib/other.so'}
        for on in ({}, {'X4MP_BIG_PAGES': '1'}):
            env = linuxplat.proton_environment(self.setup, base | on, {}, ntsync_dev=None)
            self.assertEqual((env['LD_PRELOAD'], env['X4MP_BIG_PAGES']), (f'{library}:/usr/lib/other.so', '1'))
            self.assertIn(str(library.parent), env['STEAM_COMPAT_MOUNTS'].split(':'))
        for off in ({'X4MP_BIG_PAGES': '0'}, {'X4MP_BIG_PAGES': 'off'}):
            env = linuxplat.proton_environment(self.setup, base | off, {}, ntsync_dev=None)
            self.assertEqual(env['LD_PRELOAD'], '/usr/lib/other.so')
            self.assertNotIn(str(library.parent), env['STEAM_COMPAT_MOUNTS'].split(':'))
        # LD_PRELOAD is split at spaces: such a folder plays without the library, and the launcher says so
        spaced = self.home / 'a kit/libx4mp_big_pages.so'
        spaced.parent.mkdir()
        spaced.write_bytes(b'ELF')
        with contextlib.redirect_stderr(io.StringIO()) as said:
            env = linuxplat.proton_environment(self.setup, {'X4MP_BIG_PAGES': '1', 'X4ONLINE_BIG_PAGES_SO': str(spaced)}, {},
                                               ntsync_dev=None)
        self.assertNotIn('LD_PRELOAD', env)
        self.assertIn('not used', said.getvalue())
        for part in (str(spaced), str(spaced.parent), spaced.parent.name, str(self.home)):   # it can hold a person's name
            self.assertNotIn(part, said.getvalue())
        # a kit without the library plays without it
        env = linuxplat.proton_environment(self.setup, {'X4MP_BIG_PAGES': '1'}, {}, ntsync_dev=None)
        self.assertNotIn('LD_PRELOAD', env)

    def test_wine_paths(self):
        self.assertEqual(linuxplat.wine_to_unix('Z:\\home\\a\\X4.exe', self.setup), '/home/a/X4.exe')
        self.assertEqual(linuxplat.wine_to_unix('C:\\users\\x', self.setup),
                         str(self.setup.compatdata / 'pfx/drive_c/users/x'))
        self.assertEqual(linuxplat.wine_to_unix('/home/a/X4.exe', self.setup), '/home/a/X4.exe')

    def test_running_x4s_and_steam_from_proc(self):
        proc = self.home / 'proc'
        for pid, words, comm in ((10, ['Z:\\lanes\\c1\\X4.exe', '-skipintro'], 'X4.exe'),
                                 (11, ['/rt/_v2-entry-point', '--verb=waitforexitandrun', '--', 'proton'], 'pv'),
                                 (12, ['/p/proton', 'waitforexitandrun', '/lanes/c1/X4.exe'], 'python3'),
                                 (13, ['/home/u/.steam/ubuntu12_32/steam'], 'steam'),
                                 # Proton's steam.exe starts X4.exe with X4's command line after its own name
                                 (14, ['c:\\windows\\system32\\steam.exe', '/lanes/c1/X4.exe', '-skipintro'], 'steam.exe')):
            write(proc / str(pid) / 'cmdline', '\0'.join(words) + '\0')
            write(proc / str(pid) / 'comm', comm + '\n')
        self.assertEqual(linuxplat.linux_x4s(self.setup, proc), [(10, '/lanes/c1/X4.exe')])
        self.assertEqual(linuxplat.x4_rows(self.setup, proc), [(10, '/lanes/c1/X4.exe', 'Z:\\lanes\\c1\\X4.exe -skipintro')])
        self.assertEqual(linuxplat.steam_pids(self.home, proc), [13])

    def test_a_start_ends_with_its_x4(self):
        """Without the runtime's container X4.exe hangs below process 1: the start's own one is known by its command line."""
        proc, args = self.home / 'proc', ['-personalfolderid', '45841', '-logfile', 'x4ls-capture.log']
        for pid, words in ((20, ['python3', '/p/Proton 11.0/proton', 'waitforexitandrun', '/lanes/capture/X4.exe', *args]),
                           (21, ['c:\\windows\\system32\\steam.exe', '/lanes/capture/X4.exe', *args]),
                           (22, ['Z:\\lanes\\capture\\X4.exe', *args]),
                           (23, ['Z:\\lanes\\capture\\X4.exe', '-personalfolderid', '45842']),   # another start's
                           (24, ['Z:\\games\\X4\\X4.exe', *args]),                              # another folder's
                           (30, ['python3', 'relay.py'])):
            write(proc / str(pid) / 'cmdline', '\0'.join(words) + '\0')
        self.assertEqual(linuxplat.own_x4s(20, self.setup, proc), [22])
        self.assertEqual([linuxplat.own_x4s(pid, self.setup, proc) for pid in (30, 99)], [[], []])
        from lockstep.launcher import proctree
        for by_tree, all_of_it in (([21, 20], [21, 20, 22]), ([22, 21, 20], [22, 21, 20]), ([], [])):   # []: not ours
            with mock.patch.object(linuxplat, 'own_x4s', lambda *_a: [22]), mock.patch.object(proctree, 'end') as end, \
                    mock.patch.object(linuxplat, 'setup_or_none', lambda: self.setup), \
                    mock.patch.object(proctree, 'kill', lambda *_a, **_k: list(by_tree)):
                self.assertEqual(linuxplat.kill(20), all_of_it)
                self.assertEqual([c.args[0] for c in end.call_args_list], all_of_it[len(by_tree):])

    def test_no_second_x4_beside_the_players(self):
        from lockstep.launcher import netkit, netlobby
        self.assertEqual(netkit.NO_SECOND_X4, '')   # Windows and a Mac's bottle: the capture X4 may run beside
        source = inspect.getsource(netlobby)
        self.assertLess(source.index('if netkit.NO_SECOND_X4:'), source.index('elif netkit.beside_fits('))
        self.assertIn("netkit.NO_SECOND_X4 = 'on Linux", inspect.getsource(linuxplat.install))

    def test_process_list_answers(self):
        rows = [(10, '/v/c1/X4.exe', 'Z:\\v\\c1\\X4.exe -personalfolderid 45850 -skipintro'),
                (20, '/games/X4/X4.exe', 'Z:\\games\\X4\\X4.exe')]
        original = linuxplat.x4_rows
        linuxplat.x4_rows = lambda *_args, **_kwargs: rows
        try:
            self.assertTrue(linuxplat.x4_running())
            self.assertEqual(linuxplat.running_profiles(), {45850: 10})
            self.assertEqual(linuxplat.other_clients(), [(10, True), (20, False)])
            self.assertEqual(linuxplat.x4_command_lines()[20], 'Z:\\games\\X4\\X4.exe')
            self.assertEqual(linuxplat.running_commands()[0], '/v/c1/X4.exe ' + rows[0][2])
            self.assertEqual(linuxplat.x4_list(), rows)
            rows.clear()
            self.assertFalse(linuxplat.x4_running())
        finally:
            linuxplat.x4_rows = original

    def test_steam_entry_only_while_steam_is_closed(self):
        program = self.home / '.local/share/x4-online/x4-online'
        said = []
        self.assertEqual(linuxplat.steam_entry('add', program, self.home, said.append, running=[42]), 5)
        self.assertEqual(linuxplat.steam_entry('add', program, self.home, said.append, running=[]), 0)
        vdf = next(self.home.rglob('shortcuts.vdf'))
        self.assertIn(b"Silver's Multiplayer Mod", vdf.read_bytes())
        self.assertIn(str(program).encode(), vdf.read_bytes())
        self.assertEqual(linuxplat.steam_entry('remove', program, self.home, said.append, running=[]), 0)
        self.assertNotIn(b"Silver's Multiplayer Mod", vdf.read_bytes())


class PlayOptions(unittest.TestCase):
    """`x4-online play --port N`: the player's lobby options reach x4ls lobby (a program that holds TCP 47001 already,
    as a lobby server on the same machine did in the first Proton host test)."""

    def test_lobby_options_pass_through(self):
        from unittest import mock
        from lockstep.launcher import linuxplat
        calls = []

        def run(argv, cwd=None, env=None):
            calls.append(list(argv))
            return subprocess.CompletedProcess(argv, 0)
        found = mock.Mock(flavour='native', program='Steam', own_prefix=False)
        with tempfile.TemporaryDirectory() as tmp, \
                mock.patch.object(linuxplat, 'install'), mock.patch.object(linuxplat, 'setup', return_value=found), \
                mock.patch.object(linuxplat, 'linux_x4s', return_value=[]), \
                mock.patch.object(linuxplat, 'steam_pids', return_value=[7]), \
                mock.patch.object(linuxplat, 'data_home', return_value=Path(tmp)):
            self.assertEqual(linuxplat.play(kit=tmp, run=run, extra=['--port', '47100']), 0)
            with mock.patch.object(linuxplat, 'play', return_value=0) as play:
                self.assertEqual(linuxplat.main(['play', '--port', '47100']), 0)
                self.assertEqual(list(play.call_args.kwargs['extra']), ['--port', '47100'])
                linuxplat.main(['play'])
                self.assertEqual(list(play.call_args.kwargs['extra']), [])
        self.assertEqual(calls[0][-1], 'doctor')
        self.assertEqual(calls[1][2], 'lobby')
        self.assertEqual(calls[1][-3:], ['--player-closes', '--port', '47100'])


class Clipboard(unittest.TestCase):
    """The host's code goes to the desktop's clipboard through its own wl-copy / xclip / xsel, when it has one."""

    def test_tool_by_session(self):
        have = {'wl-paste', 'wl-copy', 'xclip'}
        which = lambda name: f'/usr/bin/{name}' if name in have else None
        self.assertEqual(linuxplat.clipboard_tool({'WAYLAND_DISPLAY': 'wayland-0', 'DISPLAY': ':0'}, which)[1][0],
                         'wl-copy')
        self.assertEqual(linuxplat.clipboard_tool({'DISPLAY': ':0'}, which)[0][0], 'xclip')
        self.assertIsNone(linuxplat.clipboard_tool({}, which))
        self.assertIsNone(linuxplat.clipboard_tool({'DISPLAY': ':0'}, lambda name: None))

    def test_get_and_set(self):
        calls = []

        def run(argv, **kwargs):
            calls.append((argv, kwargs.get('input')))
            return subprocess.CompletedProcess(argv, 0, stdout=b'X4MP-code\n')

        tool = (['paste'], ['copy'])
        self.assertEqual(linuxplat.clipboard_get(run, tool), 'X4MP-code\n')
        self.assertTrue(linuxplat.clipboard_set('X4MP-abc', run, tool))
        self.assertEqual(calls[-1], (['copy'], b'X4MP-abc'))

        def broken(argv, **kwargs):
            raise subprocess.TimeoutExpired(argv, 3)

        self.assertEqual(linuxplat.clipboard_get(broken, tool), '')
        self.assertFalse(linuxplat.clipboard_set('x', broken, tool))

    def test_without_a_program_the_display_is_asked_and_the_page_says_what_is_true(self):
        """25 Dec 2026: 'The clipboard is empty' to a player whose PC has no clipboard program."""
        answer = {}

        def run(argv, **kwargs):
            self.assertEqual((Path(argv[-2]).name, argv[-1]), ('x11clip.py', answer['what']))
            return subprocess.CompletedProcess(argv, answer['exit'], stdout=answer['text'])

        with mock.patch.object(linuxplat, 'clipboard_tool', return_value=None):
            for exit_code, text, got, missing in ((0, b'K7QX-3FNA', 'K7QX-3FNA', ''), (0, b'', '', ''),
                                                  (3, b'', '', linuxplat.NO_CLIPBOARD)):
                with self.subTest(exit_code, text=text):
                    answer.update(exit=exit_code, text=text, what='get')
                    self.assertEqual(linuxplat.clipboard_get(run), got)
                    answer['what'] = 'probe'   # the text is not read for this
                    self.assertEqual(linuxplat.clipboard_missing(run), missing)
        with mock.patch.object(linuxplat, 'clipboard_tool', return_value=(['wl-paste'], ['wl-copy'])):
            self.assertEqual(linuxplat.clipboard_missing(run), '')
            self.assertEqual(linuxplat.clipboard_facts({'XDG_SESSION_TYPE': 'wayland', 'XDG_CURRENT_DESKTOP': 'KDE'}),
                             {'session': 'wayland', 'desktop': 'KDE', 'clipboard': 'wl-paste'})

    @unittest.skipUnless(sys.platform.startswith('linux') and shutil.which('Xvfb'), 'needs Linux and Xvfb')
    def test_the_display_itself(self):
        """A display of its own: the code goes on its clipboard and is read again, without any program for it."""
        read, write = os.pipe()
        server = subprocess.Popen(['Xvfb', '-displayfd', str(write), '-screen', '0', '64x64x24', '-nolisten', 'tcp'], pass_fds=(write,),
                                  stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        os.close(write)
        self.addCleanup(server.wait)
        self.addCleanup(server.terminate)
        with os.fdopen(read) as said:
            display = ':' + said.readline().strip()
        with mock.patch.object(linuxplat, 'clipboard_tool', return_value=None):
            with mock.patch.dict(os.environ, {'DISPLAY': display}):
                self.assertEqual((linuxplat.clipboard_get(), linuxplat.clipboard_missing()), ('', ''))   # empty, and readable
                for text in ('K7QX-3FNA', 'X4MP-a-longer-\u00e4bc'):   # the second takes it from the first
                    self.assertTrue(linuxplat.clipboard_set(text))
                    self.assertEqual(linuxplat.clipboard_get(), text)
            with mock.patch.dict(os.environ, {'DISPLAY': ':9999'}):   # no such display
                self.assertEqual((linuxplat.clipboard_get(), linuxplat.clipboard_missing()), ('', linuxplat.NO_CLIPBOARD))
                self.assertFalse(linuxplat.clipboard_set('K7QX-3FNA'))


class Replaced(unittest.TestCase):
    """Every Windows function linuxplat replaces still exists with the parameters it expects: a rename in a Windows
    release fails here (on Windows CI too) instead of breaking Linux players."""

    def test_replaced_functions_exist(self):
        import importlib
        for (module, name), params in linuxplat.REPLACED.items():
            with self.subTest(f'{module}.{name}'):
                function = getattr(importlib.import_module(f'lockstep.launcher.{module}'), name)
                have = list(inspect.signature(function).parameters)
                self.assertEqual(have[:len(params)], list(params))

    def test_install_in_a_process_of_its_own(self):
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, True)
        fake_steam(home)
        script = (
            'import json, sys\n'
            'from pathlib import Path\n'
            'from lockstep.launcher import linuxplat as m\n'
            f'm._SETUP = m.discover(Path({str(home)!r}), {{}})\n'
            'm.install(); m.install()\n'
            'from lockstep.launcher import game, session, steam, profile, steamplay\n'
            'import subprocess\n'
            "cmd = session.client_command(Path('/v'), 45841, 1, 7)\n"
            'print(json.dumps({"cmd": cmd, "lanes": str(game.lanes_root("/x")), "docs": str(profile.known_documents()),\n'
            '  "env": steam.client_environment()["STEAM_COMPAT_DATA_PATH"], "popen": subprocess.Popen is m._Popen,\n'
            '  "py": str(steamplay.kit_python("/k"))}))\n')
        env = dict(os.environ, PYTHONPATH=str(ROOT / 'src'), X4ONLINE_HOME=str(home / 'data'))
        env.pop('X4ONLINE_PLATFORM', None)
        out = subprocess.run([sys.executable, '-B', '-c', script], capture_output=True, text=True, env=env, check=True)
        result = json.loads(out.stdout)
        setup = linuxplat.discover(home, {})
        self.assertEqual(result['cmd'][:5], [str(setup.runtime), '--verb=waitforexitandrun', '--',
                                             str(setup.proton / 'proton'), 'waitforexitandrun'])
        self.assertEqual(result['cmd'][5:8], [str(Path('/v') / 'X4.exe'), '-personalfolderid', '45841'])
        self.assertEqual(result['cmd'].count('waitforexitandrun'), 1)   # installed once
        self.assertEqual(result['lanes'], str(home / 'data/lanes'))
        self.assertEqual(result['docs'], str(setup.documents))
        self.assertEqual(result['env'], str(setup.compatdata))
        self.assertTrue(result['popen'])
        self.assertEqual(result['py'], sys.executable)

    @unittest.skipUnless(LINUX, 'symbolic links of a view: Linux')
    def test_view_of_links(self):
        home = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, home, True)
        fake_steam(home)
        script = (
            'from pathlib import Path\n'
            'from lockstep.launcher import linuxplat as m, game\n'
            f'm._SETUP = m.discover(Path({str(home)!r}), {{}}); m.install()\n'
            f'view = game.create_view(m._SETUP.game, Path({str(home / "lanes/c1")!r}))\n'
            'assert (view / "X4.exe").is_file() and (view / "extensions/ego_dlc_split").is_symlink()\n'
            'game.remove_view(view)\n'
            'assert not view.exists() and (m._SETUP.game / "X4.exe").is_file()\n'
            # a pack the host turned off: X4's Extensions page still lists it, by its content.xml alone (dlcs.py)
            '(m._SETUP.game / "extensions/ego_dlc_split/content.xml").write_text("<content id=\\"ego_dlc_split\\"/>")\n'
            f'view = game.create_view(m._SETUP.game, Path({str(home / "lanes/c1")!r}), leave_out=("ego_dlc_split",),\n'
            '                        turned_off=("ego_dlc_split",))\n'
            'pack = view / "extensions/ego_dlc_split"\n'
            'assert not pack.is_symlink() and [f.name for f in pack.iterdir()] == ["content.xml"]\n'
            'assert game.installed_dlcs(view) == {} and game.dlc_ids(view) == []\n')
        env = dict(os.environ, PYTHONPATH=str(ROOT / 'src'))
        env.pop('X4ONLINE_PLATFORM', None)
        subprocess.run([sys.executable, '-B', '-c', script], env=env, check=True)


def fake_kit(folder, release='0123456789ab-ba9876543210'):
    """A release kit with this checkout's launcher and tools and the Linux files; a stand-in gate DLL."""
    import make_playtest_kit
    kit = Path(folder)
    shutil.copytree(ROOT / 'src/lockstep', kit / 'repo/src/lockstep', ignore=shutil.ignore_patterns('__pycache__'))
    (kit / 'repo/tools').mkdir(parents=True)
    for tool in ROOT.joinpath('tools').glob('*.py'):   # x4ls.py, make_release_kit.py and what it imports
        shutil.copy2(tool, kit / 'repo/tools' / tool.name)
    shutil.copytree(ROOT / 'tools/linux', kit / 'repo/tools/linux')
    write(kit / 'repo/docs/LINUX-PROTON.md', (ROOT / 'docs/LINUX-PROTON.md').read_text(encoding='utf-8'))
    (kit / 'native').mkdir()
    (kit / 'native/x4lan_gate_64.dll').write_bytes(b'MZ not a gate')
    data = {'release': release, 'commit': '0123456789ab' * 3, 'gate_dll_sha256': 'ba9876543210' * 5,
            'built': '2026-12-11T12:00:00Z'}
    write(kit / 'release.json', json.dumps(data))
    manifest = {'schema': 'x4-online-release-kit-v1', **data, 'files': make_playtest_kit.tree(kit)}
    write(kit / make_playtest_kit.MANIFEST, json.dumps(manifest))
    return kit


class Package(unittest.TestCase):
    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.kit = fake_kit(self.tmp / 'kit')

    def test_tar_holds_the_kit_byte_for_byte(self):
        release = make_linux_package.check_kit(self.kit, '0123456789ab-ba9876543210')
        data = make_linux_package.build_tar(self.kit, '0.26.6', release)
        self.assertEqual(data, make_linux_package.build_tar(self.kit, '0.26.6', release))   # reproducible
        with tarfile.open(fileobj=io.BytesIO(data)) as tar:
            members = {m.name: m for m in tar.getmembers()}
            top = 'X4-Online-0.26.6-linux-proton'
            for name in ('install.sh', 'uninstall.sh', 'x4-online'):
                self.assertEqual(members[f'{top}/{name}'].mode, 0o755)
                self.assertNotIn(b'\r', tar.extractfile(f'{top}/{name}').read())
                self.assertTrue(tar.extractfile(f'{top}/{name}').read().startswith(b'#!/bin/sh\n'))
            self.assertEqual(tar.extractfile(f'{top}/VERSION').read(), b'0.26.6\n')
            self.assertTrue(tar.extractfile(f'{top}/x4-online.png').read().startswith(b'\x89PNG\r\n'))
            manifest = json.loads(tar.extractfile(f'{top}/kit/kit-manifest.json').read())
            for rel, digest in manifest['files'].items():
                self.assertEqual(hashlib.sha256(tar.extractfile(f'{top}/kit/{rel}').read()).hexdigest(), digest, rel)
            kit_members = [n for n in members if n.startswith(f'{top}/kit/') and members[n].isfile()]
            self.assertEqual(len(kit_members), len(manifest['files']) + 1)

    def test_refusals(self):
        with self.assertRaises(SystemExit):
            make_linux_package.check_kit(self.kit, 'another-release')
        (self.kit / 'native/x4lan_gate_64.dll').write_bytes(b'MZ changed')
        with self.assertRaises(SystemExit):
            make_linux_package.check_kit(self.kit)
        (self.kit / 'repo/tools/linux/install.sh').unlink()
        with self.assertRaises(SystemExit):
            make_linux_package.check_kit(self.kit)

    def test_check_of_a_made_package(self):
        out = self.tmp / 'dist'
        with contextlib.redirect_stdout(io.StringIO()):
            make_linux_package.main(['--kit', str(self.kit), '--version', '0.26.6', '--out', str(out), '--run'])
        tgz, run = (out / f'X4-Online-0.26.6-linux-proton.{ext}' for ext in ('tar.gz', 'run'))
        for package in (tgz, run):
            self.assertEqual(make_linux_package.check_package(package, '0123456789ab-ba9876543210')['release'],
                             '0123456789ab-ba9876543210')
            with self.assertRaises(SystemExit):
                make_linux_package.check_package(package, 'another-release')
        # a kit file changed inside the archive, a script with CR line ends: both refused
        data = make_linux_package.package_bytes(run)
        self.assertEqual(data, tgz.read_bytes())
        top = 'X4-Online-0.26.6-linux-proton'
        for name, change in ((f'{top}/kit/native/x4lan_gate_64.dll', lambda b: b + b'!'),
                             (f'{top}/install.sh', lambda b: b.replace(b'\n', b'\r\n'))):
            raw = io.BytesIO()
            with tarfile.open(fileobj=io.BytesIO(data), mode='r:gz') as src, tarfile.open(fileobj=raw, mode='w:gz') as dst:
                for member in src.getmembers():
                    body = src.extractfile(member).read() if member.isfile() else None
                    if member.name == name:
                        body = change(body)
                        member.size = len(body)
                    dst.addfile(member, io.BytesIO(body) if body is not None else None)
            bad = self.tmp / 'bad.tar.gz'
            bad.write_bytes(raw.getvalue())
            with self.assertRaises(SystemExit):
                make_linux_package.check_package(bad)
        with self.assertRaises(SystemExit):
            make_linux_package.check_package(self.kit / 'release.json')

    def test_scripts_stay_lf(self):
        self.assertIn('tools/linux/* text eol=lf', (ROOT / '.gitattributes').read_text(encoding='utf-8').splitlines())
        for script in sorted((ROOT / 'tools/linux').iterdir()):
            self.assertNotIn(b'\r', script.read_bytes(), script.name)

    def test_run_header_skips_to_the_archive(self):
        header = make_linux_package.run_header('0.26.6')
        skip = int(header.decode().split('tail -n +')[1].split()[0])
        self.assertEqual(header.count(b'\n') + 1, skip)

    def test_command_line(self):
        out = self.tmp / 'dist'
        with contextlib.redirect_stdout(io.StringIO()), contextlib.redirect_stderr(io.StringIO()):
            self.command_line(out)

    def command_line(self, out):
        code = make_linux_package.main(['--kit', str(self.kit), '--version', '0.26.6', '--out', str(out), '--run',
                                        '--expect-release', '0123456789ab-ba9876543210'])
        self.assertEqual(code, 0)
        self.assertTrue((out / 'X4-Online-0.26.6-linux-proton.tar.gz').is_file())
        self.assertTrue((out / 'X4-Online-0.26.6-linux-proton.run').is_file())
        with self.assertRaises(SystemExit):
            make_linux_package.main(['--kit', str(self.kit), '--version', 'v1', '--out', str(out)])
        for good in ('0.26.6', '0.26.6-pre1', '0.29.9.9-experimental'):
            self.assertTrue(make_linux_package.VERSION.match(good), good)


SHELL = LINUX and shutil.which('sh') and os.geteuid() != 0


@unittest.skipUnless(SHELL, 'the scripts run on Linux (not as root)')
class Scripts(unittest.TestCase):
    """install.sh, x4-online and uninstall.sh on a fake home: what they write, say and remove."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        kit = fake_kit(self.tmp / 'kit')
        release = make_linux_package.check_kit(kit)
        with tarfile.open(fileobj=io.BytesIO(make_linux_package.build_tar(kit, '0.26.6', release))) as tar:
            tar.extractall(self.tmp / 'unpacked', filter='tar') if hasattr(tarfile, 'data_filter') else \
                tar.extractall(self.tmp / 'unpacked')
        self.package = self.tmp / 'unpacked/X4-Online-0.26.6-linux-proton'
        self.home = self.tmp / 'home'
        self.home.mkdir()
        self.env = {'HOME': str(self.home), 'PATH': os.environ.get('PATH', '/usr/bin:/bin'),
                    'X4ONLINE_PYTHON': sys.executable}

    def run_script(self, *args, check=None):
        out = subprocess.run(list(map(str, args)), capture_output=True, text=True, env=self.env, cwd=self.tmp)
        if check is not None:
            self.assertEqual(out.returncode, check, out.stdout + out.stderr)
        return out

    def test_install_check_uninstall(self):
        fake_steam(self.home)
        out = self.run_script(self.package / 'install.sh', check=0)
        data = self.home / '.local/share/x4-online'
        self.assertIn('kit verified', out.stdout)
        self.assertTrue((data / 'current/kit/release.json').is_file())
        self.assertEqual(os.readlink(data / 'current'), '0.26.6')
        self.assertEqual(os.readlink(self.home / '.local/bin/x4-online'), str(data / 'x4-online'))
        desktop = (self.home / '.local/share/applications/x4-online.desktop').read_text()
        self.assertIn(f'Exec="{data}/x4-online"', desktop)
        self.assertIn("Name=Silver's Multiplayer Mod", desktop)
        self.assertIn(f'Icon={data}/x4-online.png\n', desktop)   # our own picture, not the system's for games
        self.assertEqual((data / 'x4-online.png').read_bytes(), make_linux_package.PICTURE.read_bytes())
        check = self.run_script(self.home / '.local/bin/x4-online', 'check', check=0)
        self.assertIn('Proton 11.0', check.stdout)
        # an update keeps what the old version made while playing
        write(data / 'current/kit/repo/.local/launcher-settings.json', '{}')
        self.run_script(self.package / 'install.sh', check=0)
        self.assertTrue((data / '0.26.6/kit/repo/.local/launcher-settings.json').is_file())
        write(data / 'logs/x4-online.log', 'a log')
        out = self.run_script(data / 'uninstall.sh', check=0)
        self.assertFalse((self.home / '.local/bin/x4-online').exists())
        self.assertFalse((self.home / '.local/share/applications/x4-online.desktop').exists())
        self.assertEqual(sorted(p.name for p in data.iterdir()), ['kept-saves', 'logs'])
        self.assertEqual((data / 'kept-saves/0.26.6/launcher-settings.json').read_text(), '{}')
        self.assertIn('kept-saves/0.26.6', out.stdout)
        self.assertTrue((self.home / '.local/share/Steam/steamapps/common/X4 Foundations/X4.exe').is_file())

    def test_steam_entry_and_purge(self):
        fake_steam(self.home, FLATPAK)
        out = self.run_script(self.package / 'install.sh', '--steam-entry', check=0)
        data = self.home / '.var/app/com.valvesoftware.Steam/.local/share/x4-online'
        self.assertIn('added', out.stdout)
        self.assertIn(f'steam-entry {data}/x4-online', (data / 'installed.txt').read_text())
        vdf = next(self.home.rglob('shortcuts.vdf'))
        self.assertIn(b"Silver's Multiplayer Mod", vdf.read_bytes())
        self.run_script(data / 'uninstall.sh', '--purge', check=0)
        self.assertNotIn(b"Silver's Multiplayer Mod", vdf.read_bytes())
        self.assertFalse(data.exists())

    def test_native_build_refused_with_the_steam_steps(self):
        fake_steam(self.home, x4='native')
        out = self.run_script(self.package / 'install.sh', check=12)
        self.assertIn('Force the use of a specific Steam Play compatibility tool', out.stdout)
        self.assertFalse((self.home / '.local/share/x4-online').exists())

    def test_old_python_and_no_python(self):
        fake_steam(self.home)
        self.env['X4ONLINE_PYTHON'] = 'no-such-python3'
        self.assertIn('python3 was not found', self.run_script(self.package / 'install.sh', check=2).stderr)

    def test_changed_package_refused(self):
        fake_steam(self.home)
        (self.package / 'kit/native/x4lan_gate_64.dll').write_bytes(b'MZ changed')
        self.run_script(self.package / 'install.sh', check=1)
        self.assertFalse((self.home / '.local/bin/x4-online').exists())

    @unittest.skipUnless(shutil.which('shellcheck'), 'no shellcheck on this PC')
    def test_shellcheck(self):
        for name in ('install.sh', 'uninstall.sh', 'x4-online'):
            out = subprocess.run(['shellcheck', '-s', 'sh', '-S', 'warning', str(ROOT / 'tools/linux' / name)],
                                 capture_output=True, text=True)
            self.assertEqual(out.returncode, 0, out.stdout)


class NumaPinning(unittest.TestCase):
    """Threadripper WX memoryless-die NUMA auto-pinning in linuxplat.proton_command."""

    def setUp(self):
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)

    def _make_nodes(self, spec):
        root = self.tmp / 'node'
        for nid, (cpus, mem_kb) in spec.items():
            d = root / f'node{nid}'
            d.mkdir(parents=True, exist_ok=True)
            (d / 'cpulist').write_text(cpus + '\n', encoding='utf-8')
            (d / 'meminfo').write_text(f'Node {nid} MemTotal:       {mem_kb} kB\n', encoding='utf-8')
        return root

    def test_threadripper_wx_pins_dram_local_nodes_with_numactl_and_taskset_fallback(self):
        # Threadripper 2970WX: nodes 0 & 2 have DRAM, nodes 1 & 3 are memoryless compute dies (0 kB)
        nodes_dir = self._make_nodes({
            0: ('0-5,24-29', 32948224),
            1: ('6-11,30-35', 0),
            2: ('12-17,36-41', 32948224),
            3: ('18-23,42-47', 0),
        })
        self.assertEqual(
            linuxplat.dram_local_numa_nodes(nodes_dir),
            ((0, 2), '0-5,24-29,12-17,36-41'),
        )
        self.assertEqual(
            linuxplat.numa_prefix(environ={}, sys_node=nodes_dir, which=lambda n: '/usr/bin/numactl' if n == 'numactl' else None),
            ['/usr/bin/numactl', '--cpunodebind=0,2', '--membind=0,2'],
        )
        # Fallback to taskset when numactl is absent
        self.assertEqual(
            linuxplat.numa_prefix(environ={}, sys_node=nodes_dir, which=lambda n: '/usr/bin/taskset' if n == 'taskset' else None),
            ['/usr/bin/taskset', '-c', '0-5,24-29,12-17,36-41'],
        )
        # Escape hatch disables auto-pinning
        self.assertEqual(
            linuxplat.numa_prefix(environ={'X4LS_NUMA_PIN': '0'}, sys_node=nodes_dir, which=lambda n: '/usr/bin/numactl'),
            [],
        )

    def test_symmetric_or_single_node_untouched(self):
        sym = self._make_nodes({0: ('0-7', 16384000), 1: ('8-15', 16384000)})
        self.assertEqual(linuxplat.dram_local_numa_nodes(sym), ((), ''))
        self.assertEqual(linuxplat.numa_prefix(environ={}, sys_node=sym, which=lambda n: '/usr/bin/numactl'), [])
        single = self._make_nodes({0: ('0-15', 32768000)})
        self.assertEqual(linuxplat.dram_local_numa_nodes(single), ((), ''))


def find_posix_sh():
    """Return (sh_path, extra_path_dir) for running tools/linux/*.sh on both Linux and Windows (Git Bash)."""
    if POSIX:
        sh = shutil.which('sh')
        return (sh, None) if sh else (None, None)
    for candidate in (
        Path(r'C:\Program Files\Git\usr\bin\sh.exe'),
        Path(r'C:\Program Files (x86)\Git\usr\bin\sh.exe'),
    ):
        if candidate.is_file():
            return str(candidate), str(candidate.parent)
    return None, None


def to_sh_path(path):
    """Convert a host path to a POSIX path understood by /bin/sh or Git Bash MSYS2."""
    p = str(Path(path).resolve())
    if POSIX:
        return p
    if len(p) >= 2 and p[1] == ':':
        return '/' + p[0].lower() + p[2:].replace('\\', '/')
    return p.replace('\\', '/')


class UninstallKeepSaves(unittest.TestCase):
    """End-to-end tests for install.sh / uninstall.sh save preservation (runs on Linux and Windows Git Bash)."""

    @classmethod
    def setUpClass(cls):
        cls.sh, cls.sh_bin = find_posix_sh()
        if not cls.sh or (POSIX and hasattr(os, 'geteuid') and os.geteuid() == 0):
            cls._cls_tmp = None
            return
        cls._cls_tmp = Path(tempfile.mkdtemp())
        kit = fake_kit(cls._cls_tmp / 'kit')
        release = make_linux_package.check_kit(kit)
        dest = cls._cls_tmp / 'pkg-base'
        with tarfile.open(fileobj=io.BytesIO(make_linux_package.build_tar(kit, '0.29.0', release))) as tar:
            tar.extractall(dest, filter='tar') if hasattr(tarfile, 'data_filter') else tar.extractall(dest)
        cls._base_pkg = dest / 'X4-Online-0.29.0-linux-proton'

    @classmethod
    def tearDownClass(cls):
        if getattr(cls, '_cls_tmp', None):
            shutil.rmtree(cls._cls_tmp, True)

    def setUp(self):
        if not self.sh:
            self.skipTest('no POSIX sh or Git Bash available')
        if POSIX and hasattr(os, 'geteuid') and os.geteuid() == 0:
            self.skipTest('install.sh refuses root')
        self.tmp = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.tmp, True)
        self.home = self.tmp / 'home'
        self.home.mkdir()
        fake_steam(self.home)
        self.data = self.tmp / 'x4-online-data'

    def unpack_version(self, version):
        pkg = self.tmp / f'X4-Online-{version}-linux-proton'
        if pkg.exists():
            shutil.rmtree(pkg)
        shutil.copytree(self._base_pkg, pkg)
        (pkg / 'VERSION').write_bytes(f'{version}\n'.encode('utf-8'))
        return pkg

    def make_env(self, extra_path=None):
        env = os.environ.copy()
        path_parts = []
        if extra_path:
            path_parts.append(str(extra_path))
        if self.sh_bin:
            path_parts.append(self.sh_bin)
        if env.get('PATH'):
            path_parts.append(env['PATH'])
        env['PATH'] = os.pathsep.join(path_parts)
        env['HOME'] = to_sh_path(self.home)
        env['USERPROFILE'] = str(self.home)
        env['XDG_DATA_HOME'] = to_sh_path(self.home / '.local/share')
        env['XDG_BIN_HOME'] = to_sh_path(self.home / '.local/bin')
        env['X4ONLINE_PYTHON'] = to_sh_path(sys.executable)
        env['X4ONLINE_NO_INSTALL_DEPS'] = '1'
        if not POSIX:
            env['MSYS'] = 'winsymlinks:lnk'
        return env

    def run_sh(self, script, *args, env=None, check=None):
        cmd = [self.sh, to_sh_path(script), *args]
        out = subprocess.run(cmd, capture_output=True, text=True, env=env or self.make_env(), cwd=self.tmp)
        if check is not None:
            self.assertEqual(out.returncode, check, out.stdout + out.stderr)
        return out

    def seed_saves(self, version, save_bytes=b'\x1f\x8bSAVE-DATA-V1\x00\xff', settings='{"nick":"pilot1"}\n'):
        local = self.data / version / 'kit/repo/.local'
        save = local / 'runs/session-42/save_001.xml.gz'
        save.parent.mkdir(parents=True, exist_ok=True)
        save.write_bytes(save_bytes)
        (local / 'launcher-settings.json').write_text(settings, encoding='utf-8')
        return save_bytes, settings

    def test_saves_survive_uninstall_and_collision_never_clobbers(self):
        pkg = self.unpack_version('0.29.0')
        self.run_sh(pkg / 'install.sh', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        save_bytes, settings = self.seed_saves('0.29.0')

        out = self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), check=0)
        self.assertIn('Multiplayer saves and settings kept in:', out.stdout)
        self.assertIn('kept-saves/0.29.0', out.stdout)
        self.assertFalse((self.data / '0.29.0').exists())
        kept = self.data / 'kept-saves/0.29.0'
        self.assertEqual((kept / 'runs/session-42/save_001.xml.gz').read_bytes(), save_bytes)
        self.assertEqual((kept / 'launcher-settings.json').read_text(encoding='utf-8'), settings)

        # Collision: if kept-saves/0.29.0 already exists, a second uninstall of 0.29.0 must NOT clobber it.
        # Put an active install back with fresh saves (via in-place install, seeding a new save directly).
        pkg2 = self.unpack_version('0.29.0')
        # Keep the old backup in place by creating an active .local first or reinstalling and replacing kept-saves/0.29.0
        self.run_sh(pkg2 / 'install.sh', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        # Re-create an older kept-saves/0.29.0 to simulate a pre-existing backup collision
        write(self.data / 'kept-saves/0.29.0/launcher-settings.json', '{"old":"backup"}\n')
        new_bytes = b'SECOND-SAVE-BYTES'
        self.seed_saves('0.29.0', save_bytes=new_bytes, settings='{"nick":"pilot2"}\n')
        out2 = self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), check=0)
        self.assertEqual((self.data / 'kept-saves/0.29.0/launcher-settings.json').read_text(encoding='utf-8'), '{"old":"backup"}\n')
        backups = sorted(p.name for p in (self.data / 'kept-saves').iterdir() if p.is_dir())
        self.assertEqual(len(backups), 2, backups)
        stamped = [b for b in backups if b.startswith('0.29.0-')][0]
        self.assertIn(f'kept-saves/{stamped}', out2.stdout)
        self.assertEqual((self.data / 'kept-saves' / stamped / 'runs/session-42/save_001.xml.gz').read_bytes(), new_bytes)

    def test_saves_survive_uninstall_and_reinstall_picks_newest(self):
        pkg_old = self.unpack_version('0.29.0')
        self.run_sh(pkg_old / 'install.sh', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        save_bytes, settings = self.seed_saves('0.29.0', save_bytes=b'\x00\x01\x02BYTES-029\xff', settings='{"v":"0.29.0"}\n')
        self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), check=0)
        self.assertFalse((self.data / '0.29.0').exists())

        # Reinstall newer version: saves automatically restored byte-for-byte, empty kept-saves removed
        pkg_new = self.unpack_version('0.30.0')
        reinstall = self.run_sh(pkg_new / 'install.sh', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        self.assertIn('Restored multiplayer saves and settings from:', reinstall.stdout)
        restored = self.data / '0.30.0/kit/repo/.local'
        self.assertEqual((restored / 'runs/session-42/save_001.xml.gz').read_bytes(), save_bytes)
        self.assertEqual((restored / 'launcher-settings.json').read_text(encoding='utf-8'), settings)
        self.assertFalse((self.data / 'kept-saves').exists())

        # Multiple kept folders: picks newest by mtime and reports older remaining folders
        self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), check=0)
        older = self.data / 'kept-saves/0.28.0'
        write(older / 'launcher-settings.json', '{"v":"0.28.0"}\n')
        os.utime(older, (1700000000, 1700000000))
        newer = self.data / 'kept-saves/0.30.0'
        os.utime(newer, (1750000000, 1750000000))

        pkg_next = self.unpack_version('0.30.1')
        out_multi = self.run_sh(pkg_next / 'install.sh', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        self.assertIn('kept-saves/0.30.0', out_multi.stdout)
        self.assertIn('Older kept saves remain in', out_multi.stdout)
        self.assertIn('0.28.0', out_multi.stdout)
        self.assertEqual((self.data / '0.30.1/kit/repo/.local/launcher-settings.json').read_text(encoding='utf-8'), settings)
        self.assertEqual((self.data / 'kept-saves/0.28.0/launcher-settings.json').read_text(encoding='utf-8'), '{"v":"0.28.0"}\n')

    def test_purge_removes_versions_and_kept_saves(self):
        pkg = self.unpack_version('0.30.0')
        self.run_sh(pkg / 'install.sh', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        self.seed_saves('0.30.0')
        write(self.data / 'kept-saves/0.28.0/launcher-settings.json', '{"old":true}\n')
        write(self.data / 'logs/x4-online.log', 'log line\n')

        out = self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), '--purge', check=0)
        self.assertIn('--purge', out.stdout)
        self.assertIn('kept-saves', out.stdout)
        self.assertFalse(self.data.exists())

    def test_move_failure_aborts_and_deletes_nothing(self):
        pkg = self.unpack_version('0.30.0')
        self.run_sh(pkg / 'install.sh', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        save_bytes, settings = self.seed_saves('0.30.0')
        desktop = self.home / '.local/share/applications/x4-online.desktop'
        self.assertTrue(desktop.is_file())

        # Case 1: failing `mv` command -> uninstall exits non-zero and deletes NOTHING
        fake_bin = self.tmp / 'fake-bin'
        fake_bin.mkdir()
        mv_shim = fake_bin / 'mv'
        mv_shim.write_text('#!/bin/sh\necho "simulated mv failure" >&2\nexit 1\n', encoding='utf-8')
        mv_shim.chmod(0o755)
        out = self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), env=self.make_env(extra_path=fake_bin))
        self.assertNotEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertIn('nothing was deleted', out.stderr)
        self.assertEqual((self.data / '0.30.0/kit/repo/.local/runs/session-42/save_001.xml.gz').read_bytes(), save_bytes)
        self.assertEqual((self.data / '0.30.0/kit/repo/.local/launcher-settings.json').read_text(encoding='utf-8'), settings)
        self.assertTrue((self.data / '0.30.0/kit/release.json').is_file())
        self.assertTrue((self.data / 'installed.txt').is_file())
        self.assertTrue((self.data / 'uninstall.sh').is_file())
        self.assertTrue(desktop.is_file())

        # Case 2: kept-saves is a regular file blocking mkdir -p -> exits non-zero and deletes NOTHING
        if (self.data / 'kept-saves').is_dir():
            shutil.rmtree(self.data / 'kept-saves')
        (self.data / 'kept-saves').write_text('blocking file', encoding='utf-8')
        out2 = self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data))
        self.assertNotEqual(out2.returncode, 0, out2.stdout + out2.stderr)
        self.assertIn('nothing was deleted', out2.stderr)
        self.assertEqual((self.data / '0.30.0/kit/repo/.local/runs/session-42/save_001.xml.gz').read_bytes(), save_bytes)
        self.assertTrue((self.data / '0.30.0/kit/release.json').is_file())
        self.assertTrue((self.data / 'installed.txt').is_file())
        self.assertTrue(desktop.is_file())

    def test_move_failure_preserves_steam_entry(self):
        pkg = self.unpack_version('0.30.0')
        out_inst = self.run_sh(pkg / 'install.sh', '--steam-entry', '--no-install-deps', '--data', to_sh_path(self.data), check=0)
        self.assertIn('added', out_inst.stdout)
        vdf = next(self.home.rglob('shortcuts.vdf'))
        self.assertIn(b"Silver's Multiplayer Mod", vdf.read_bytes())

        # Seed two version folders: 0.29.0 succeeds and 0.30.0 fails mv -> Steam entry must still be intact.
        write(self.data / '0.29.0/kit/release.json', '{"version":"0.29.0"}\n')
        save_old, _ = self.seed_saves('0.29.0', save_bytes=b'OLD-VER-SAVE', settings='{"v":"0.29.0"}\n')
        save_new, settings_new = self.seed_saves('0.30.0', save_bytes=b'NEW-VER-SAVE', settings='{"v":"0.30.0"}\n')

        real_mv = shutil.which('mv', path=self.sh_bin) if self.sh_bin else shutil.which('mv')
        real_mv_sh = to_sh_path(real_mv) if real_mv else '/bin/mv'
        fake_bin = self.tmp / 'fake-bin-steam'
        fake_bin.mkdir()
        mv_shim = fake_bin / 'mv'
        mv_shim.write_text(
            '#!/bin/sh\n'
            'for a in "$@"; do\n'
            '  case "$a" in\n'
            '    */0.30.0/*) echo "simulated second-version mv failure" >&2; exit 1 ;;\n'
            '  esac\n'
            'done\n'
            f'exec "{real_mv_sh}" "$@"\n',
            encoding='utf-8',
        )
        mv_shim.chmod(0o755)

        out = self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data),
                          env=self.make_env(extra_path=fake_bin))
        self.assertNotEqual(out.returncode, 0, out.stdout + out.stderr)
        self.assertIn('nothing was deleted', out.stderr)
        # Steam library entry must NOT have been removed when saving .local failed
        self.assertIn(b"Silver's Multiplayer Mod", vdf.read_bytes())
        self.assertTrue((self.data / 'installed.txt').is_file())
        self.assertTrue((self.data / '0.30.0/kit/release.json').is_file())
        self.assertEqual((self.data / '0.30.0/kit/repo/.local/runs/session-42/save_001.xml.gz').read_bytes(), save_new)
        self.assertEqual((self.data / '0.30.0/kit/repo/.local/launcher-settings.json').read_text(encoding='utf-8'), settings_new)
        self.assertEqual((self.data / 'kept-saves/0.29.0/runs/session-42/save_001.xml.gz').read_bytes(), save_old)

        # Now run uninstall without the failing shim: succeeds, keeps 0.30.0 saves, and removes the Steam entry.
        out_ok = self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), check=0)
        self.assertIn('kept-saves/0.30.0', out_ok.stdout)
        self.assertNotIn(b"Silver's Multiplayer Mod", vdf.read_bytes())
        self.assertEqual((self.data / 'kept-saves/0.30.0/runs/session-42/save_001.xml.gz').read_bytes(), save_new)
        self.assertEqual((self.data / 'kept-saves/0.29.0/runs/session-42/save_001.xml.gz').read_bytes(), save_old)

    def test_an_entry_the_record_forgot_is_found_in_steams_file(self):
        """Under the mod's old name install.sh dropped 'steam-entry' from its record at every update without --steam-entry. So
        Steam's own file is asked: by the update, which gives the entry today's name, and by the uninstall."""
        from lockstep.launcher import steamlib
        pkg, install = self.unpack_version('0.30.0'), ('--no-install-deps', '--data', to_sh_path(self.data))
        self.run_sh(pkg / 'install.sh', '--steam-entry', *install, check=0)
        record, vdf = self.data / 'installed.txt', next(self.home.rglob('shortcuts.vdf'))

        def names():
            return [entry[1]['AppName'][1] for entry in steamlib.read_binary(vdf.read_bytes())['shortcuts'][1].values()]

        def forget():
            text = record.read_text(encoding='utf-8')
            self.assertIn('steam-entry ', text)
            record.write_bytes(''.join(f'{line}\n' for line in text.splitlines() if not line.startswith('steam-entry ')).encode())
        self.assertEqual(names(), ["Silver's Multiplayer Mod"])
        forget()
        vdf.write_bytes(vdf.read_bytes().replace(linuxplat.STEAM_ENTRY.encode(), linuxplat.OLD_NAMES[0].encode()))   # as 0.29.8 left both
        out = self.run_sh(pkg / 'install.sh', *install, check=0)
        self.assertIn('renamed (1 of 1', out.stdout)
        self.assertEqual(names(), ["Silver's Multiplayer Mod"])
        forget()
        # a file of Steam's that nobody can read: said in one line, and neither the update nor the uninstall ends there
        good = vdf.read_bytes()
        vdf.write_bytes(good[:-9])
        out = self.run_sh(pkg / 'install.sh', *install, check=0)
        self.assertEqual(out.stdout.count('cannot be read'), 1, out.stdout)
        self.assertNotIn('Traceback', out.stdout + out.stderr)
        self.assertNotIn('steam-entry ', record.read_text(encoding='utf-8'))
        vdf.write_bytes(good)
        self.run_sh(self.data / 'uninstall.sh', '--data', to_sh_path(self.data), check=0)
        self.assertEqual(names(), [])

    def test_syntax_check_sh(self):
        for name in ('install.sh', 'uninstall.sh', 'x4-online'):
            out = subprocess.run([self.sh, '-n', to_sh_path(ROOT / 'tools/linux' / name)],
                                 capture_output=True, text=True, env=self.make_env())
            self.assertEqual(out.returncode, 0, f'{name}: {out.stderr}')


if __name__ == '__main__':
    unittest.main()
