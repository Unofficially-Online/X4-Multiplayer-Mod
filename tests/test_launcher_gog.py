"""X4 from GOG beside X4 from Steam (launcher shop.py, game.locate): Steam only, GOG only, both, neither, an X4.exe nobody
knows, and an X4 that changed between two starts. Synthetic folders and a synthetic build table only: no Steam, no GOG,
no X4 of this PC is asked."""
import ast
import contextlib
import hashlib
import json
import os
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
from lockstep.launcher import game, lobby, machine, netplay, ownsettings, playername, profile, progress  # noqa: E402
from lockstep.launcher import reportsummary, shop, steam, steamplay, workshop  # noqa: E402
import make_mac_package  # noqa: E402

LAUNCHER = ROOT / 'src' / 'lockstep' / 'launcher'


def exe(word, at):
    """A small file with a PE header of that link time, another one for every word."""
    return (b'MZ'.ljust(0x3c, b'\0') + (0x40).to_bytes(4, 'little') + b'PE\0\0\x64\x86\1\0' + at.to_bytes(4, 'little')
            + word.encode())


STEAM_AT, GOG_AT = 1_796_141_393, 1_796_140_908   # GOG's was made some minutes before Steam's
OLD, STEAM, GOG = exe('an old one', 1_780_395_501), exe('steam', STEAM_AT), exe('from gog', GOG_AT)


def row(name, number, data, at, **more):
    return {'name': name, 'number': number, 'steam': 1, 'size': len(data), 'sha256': hashlib.sha256(data).hexdigest(),
            'timestamp': at, **more}


BUILDS = (row('9.00', 611726, OLD, 1_780_395_501), row('environment_zone', 634655, STEAM, STEAM_AT),
          row('gog', 634655, GOG, GOG_AT, shop='gog'))


class Case(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.root = Path(folder.name)
        self.local = self.root / 'kit' / 'repo' / '.local'
        self.steam = self.root / 'Steam'
        self.listed = []   # GOG's list of installed games
        self.addCleanup(shop.here, shop.HERE)
        shop.here(shop.STEAM)
        for patch in (mock.patch.multiple(game, BUILDS=BUILDS, PLAYED=BUILDS[1], PLAYED_FILES=BUILDS[1:],
                                          EXE_SIZES=frozenset(b['size'] for b in BUILDS), LOCAL=self.local),
                      mock.patch.dict(game._READ, clear=True), mock.patch.dict(game.VERIFIED, clear=True),
                      mock.patch.object(shop, 'gog_paths', lambda: list(self.listed))):
            patch.start()
            self.addCleanup(patch.stop)

    def steam_x4(self, data=STEAM):
        (self.steam / 'steamapps').mkdir(parents=True, exist_ok=True)
        (self.steam / 'steamapps' / 'libraryfolders.vdf').write_text('"libraryfolders" {}')
        (self.steam / 'steamapps' / f'appmanifest_{game.APP_ID}.acf').write_text('"AppState" { "buildid" "27093066" }')
        folder = self.steam / 'steamapps' / 'common' / 'X4 Foundations'
        folder.mkdir(parents=True, exist_ok=True)
        (folder / 'X4.exe').write_bytes(data)
        (folder / 'steam_api64.dll').write_bytes(b'x')
        return folder

    def gog_x4(self, data=GOG, listed=True):
        folder = self.root / 'GOG Galaxy' / 'Games' / 'X4 Foundations'
        folder.mkdir(parents=True, exist_ok=True)
        (folder / 'X4.exe').write_bytes(data)
        (folder / 'goggame-1395669635.info').write_text('{}')
        if listed:
            self.listed = [self.root / 'GOG Galaxy' / 'Games' / 'Another game', folder]
        return folder

    def locate(self):
        return game.locate(steam=self.steam, local=self.local)

    def choose(self, folder):
        game.write_settings({'game': str(folder), 'other': 1}, self.local)


class Find(Case):
    def test_steam_only(self):
        x4 = self.steam_x4()
        self.assertEqual(self.locate(), (x4, 'steam'))
        self.assertEqual(shop.HERE, shop.STEAM)
        self.assertIsNone(game.copy_view(self.local, self.steam))
        with mock.patch.object(steam, 'steam_pids', return_value=[]):   # Steam's X4 needs Steam, as ever
            self.assertEqual(steam.status(), (False, 'Steam is not running. Start Steam and log in first.'))
        self.assertEqual(steam.client_environment()['SteamAppId'], '392160')
        self.assertEqual(game.verify_exe(x4)['name'], 'environment_zone')

    def test_gog_only_asks_no_steam(self):
        x4 = self.gog_x4()
        self.assertEqual(self.locate(), (x4, 'gog'))
        self.assertEqual(shop.HERE, shop.GOG)
        self.assertEqual(game.verify_exe(x4)['name'], 'gog')
        self.assertEqual(game.local_build(), 'x4-634655')   # the same name as Steam's: they join each other
        self.assertIsNone(game.build_refusal('x4-634655', game.local_build()))
        with mock.patch.object(steam, 'steam_pids', side_effect=AssertionError('Steam was asked')):
            self.assertEqual(steam.status(), (True, 'not needed: this X4 is from GOG.'))
        with mock.patch.dict(os.environ):
            os.environ.pop('SteamAppId', None)
            self.assertNotIn('SteamAppId', steam.client_environment())
        self.assertIsNone(game.copy_view(self.local, self.steam))

    def test_both_steams_first_and_the_chosen_one_before_it(self):
        ours, theirs = self.steam_x4(), self.gog_x4()
        self.assertEqual(self.locate(), (ours, 'steam'))
        self.assertEqual(game.copy_view(self.local, self.steam), {'now': 'steam', 'next': 'steam'})
        self.assertEqual(game.choose_copy('gog', self.local, self.steam), theirs)
        self.assertEqual(game.copy_view(self.local, self.steam), {'now': 'steam', 'next': 'gog'})   # until the next start
        self.assertEqual((self.locate(), shop.HERE), ((theirs, 'chosen'), 'gog'))
        self.assertEqual(game.copy_view(self.local, self.steam), {'now': 'gog', 'next': 'gog'})
        self.assertEqual(game.choose_copy('steam', self.local, self.steam), ours)
        self.assertEqual((self.locate(), shop.HERE), ((ours, 'chosen'), 'steam'))
        self.assertEqual(set(game.known_folders(self.steam, self.local)), {ours, theirs})   # the removal's: both

    def test_a_chosen_folder_that_cannot_play_stands_in_nobodys_way(self):
        ours, theirs = self.steam_x4(), self.gog_x4()
        copy = self.root / 'copy'
        copy.mkdir()
        self.choose(copy)                                       # nothing in it any more
        self.assertEqual(self.locate(), (ours, 'steam'))
        (copy / 'X4.exe').write_bytes(OLD)                      # an outdated copy
        self.assertEqual(self.locate(), (ours, 'steam'))
        (ours / 'X4.exe').write_bytes(OLD)                      # Steam's is outdated, too: GOG's plays
        self.assertEqual(self.locate(), (theirs, 'gog'))
        (theirs / 'X4.exe').write_bytes(OLD)                    # none plays: Steam's is the one that is refused in words
        self.assertEqual(self.locate(), (ours, 'steam'))
        self.listed = []
        self.assertIsNone(game.choose_copy('gog', self.local, self.steam))

    def test_neither(self):
        with self.assertRaises(game.NotFound) as caught:
            self.locate()
        self.assertEqual(caught.exception.kind, 'none')
        self.assertIn("not in GOG's list of installed games", str(caught.exception))
        title, lines, help_lines = steamplay.game_refusal(self.root / 'kit', locate=self.locate)
        self.assertIn('Steam and GOG', lines[0])
        self.assertIn('through Steam or GOG', help_lines[0])

    def test_an_unknown_x4_is_said_and_not_started(self):
        for folder, at, words in (
                (self.gog_x4, GOG_AT + 86400, ("newer than this version of Silver's Multiplayer Mod", 'an X4.exe from GOG', 'made on 2 Dec 2026')),
                (self.gog_x4, GOG_AT - 86400, ('update X4 in GOG Galaxy', 'from Steam or GOG (build 634655)', 'made on 30 Nov 2026')),
                (self.gog_x4, GOG_AT, ('does not know', 'Verify / Repair', 'from Steam or GOG (build 634655)', 'bytes')),
                (self.steam_x4, STEAM_AT, ('does not know', 'let Steam update X4', 'an X4.exe from Steam')),
                (self.steam_x4, STEAM_AT - 86400, ('please update X4 in Steam', 'from Steam or GOG (build 634655)'))):
            x4 = folder(exe('patched', at))
            with self.subTest(words=words), self.assertRaises(SystemExit) as refused:
                game.verify_exe(x4)
            for word in words:
                self.assertIn(word, str(refused.exception))
            self.assertIsNone(game.local_build())   # nothing was accepted, so nothing is started or hooked
        gog = self.gog_x4(exe('patched', GOG_AT))
        self.steam = self.root / 'no Steam'
        self.assertEqual((self.locate(), shop.HERE), ((gog, 'gog'), 'gog'))   # by its place: no row names it
        title, lines, help_lines = steamplay.game_refusal(self.root / 'kit', locate=self.locate)
        self.assertIn('GOG Galaxy', help_lines[0])
        self.assertNotIn('Steam', help_lines[0])

    def test_x4_changed_between_two_starts(self):
        """The shop is told by X4.exe at every start: the same folder, first Steam's X4, then GOG's, then Steam's."""
        folder = self.root / 'Games' / 'X4'
        folder.mkdir(parents=True)
        self.choose(folder)
        for turn, (data, name) in enumerate(((STEAM, 'steam'), (GOG, 'gog'), (STEAM, 'steam'))):
            (folder / 'X4.exe').write_bytes(data)
            os.utime(folder / 'X4.exe', (1_800_000_000 + turn, 1_800_000_000 + turn))
            self.assertEqual((self.locate(), shop.HERE), ((folder, 'chosen'), name))
            self.assertEqual(shop.of_build(game.verify_exe(folder)), name)
            with mock.patch.object(steam, 'steam_pids', return_value=[]):
                self.assertEqual(steam.status()[0], name == 'gog')

    def test_a_given_folder_says_its_shop(self):
        self.assertEqual(game.install_of(str(self.gog_x4())), self.listed[1])
        self.assertEqual(shop.HERE, shop.GOG)
        self.assertEqual(game.install_of(self.steam_x4()), self.steam / 'steamapps' / 'common' / 'X4 Foundations')
        self.assertEqual(shop.HERE, shop.STEAM)

    def test_a_folder_the_player_may_not_change_is_said(self):
        x4 = self.gog_x4()
        with mock.patch.object(game.os, 'link', side_effect=PermissionError(13, 'Access is denied')), \
                self.assertRaises(SystemExit) as refused:
            game.create_view(x4, self.root / 'lanes' / 'lobby1', junction=lambda target, link: None)
        said = progress.plain_reason(str(refused.exception).replace(str(x4), 'C:/Program Files/GOG Games/X4 Foundations'))
        self.assertIn('may not change the X4 folder', said)
        self.assertTrue(said.endswith('then start the mod again.'), said)   # whole in the window
        for name, program in (('steam', 'until Steam has finished'), ('gog', 'until GOG Galaxy has finished')):
            shop.here(name)
            held = PermissionError(13, 'The process cannot access the file')
            held.winerror = 32   # another program holds it (an update): no word of an administrator
            with mock.patch.object(game.os, 'link', side_effect=held), self.assertRaises(SystemExit) as refused:
                game.create_view(x4, self.root / 'lanes' / 'lobby1', junction=lambda target, link: None)
            self.assertIn(program, str(refused.exception))
            self.assertNotIn('administrator', str(refused.exception))

    def test_x4_on_a_drive_without_links_is_said_before_any_link(self):
        for name, way, other in (('steam', 'in Steam, right-click X4, Properties, Installed Files, Move install folder.', 'GOG'),
                                 ('gog', 'With GOG, install X4 on an NTFS drive.', 'in Steam')):
            x4, view, links, logs = self.gog_x4(), self.root / 'lanes' / 'lobby1', [], []
            shop.here(name)
            with mock.patch.object(game, 'volume_of', lambda path: ('exFAT', 0x20206)), \
                    mock.patch.object(game.os, 'link', lambda *a: links.append(a)), self.assertRaises(SystemExit) as refused:
                game.create_view(x4, view, junction=lambda *a: links.append(a), log=logs.append)
            said = progress.plain_reason(str(refused.exception))
            self.assertEqual(said, str(refused.exception))   # whole in the window
            self.assertTrue(said.startswith("X4 is on a drive that can't hold the links Silver's Multiplayer Mod needs (usually exFAT)."), said)
            self.assertTrue(said.endswith(way), said)
            self.assertNotIn(other, said)
            self.assertEqual((links, view.exists()), ([], False))
            self.assertIn('exFAT, features 0x20206', logs[-1])

    def test_a_link_the_drive_does_not_know_is_said_and_windows_error_kept(self):
        def unknown(*_):
            error = OSError('[WinError 1] Incorrect function')
            error.winerror = 1
            raise error
        x4 = self.gog_x4()
        (x4 / 'data').mkdir(exist_ok=True)
        for volume in (None, ('oddfs', 0x80)):   # the drive does not answer, or names one of the two alone
            for links in ({'junction': unknown}, {'junction': lambda *a: None, 'link': unknown}):
                logs = []
                with mock.patch.object(game, 'volume_of', lambda path, said=volume: said), \
                        mock.patch.object(game.os, 'link', links.get('link') or (lambda *a: None)), \
                        self.assertRaises(SystemExit) as refused:
                    game.create_view(x4, self.root / 'lanes' / 'lobby1', junction=links['junction'], log=logs.append)
                self.assertIn("can't hold the links", str(refused.exception))
                self.assertIn('[WinError 1] Incorrect function', logs[-1])

    def test_a_drive_that_holds_links_is_not_refused(self):
        x4, made = self.gog_x4(), []
        for volume in (('NTFS', 0), ('NTFS', 0x1c706ff), ('ReFS', 0x80), None):   # Wine names NTFS without its features
            with mock.patch.object(game, 'volume_of', lambda path, said=volume: said), \
                    mock.patch.object(game.os, 'link', lambda *a: made.append(a)):
                view = game.create_view(x4, self.root / 'lanes' / 'lobby1', junction=lambda *a: None, log=lambda text: None)
            self.assertTrue((view / game.MARKER).is_file())
        self.assertTrue(made)
        other = OSError('[WinError 1] Incorrect function')
        other.winerror = 1   # NTFS refuses like that too, under an old Wine: not a matter of the drive
        with mock.patch.object(game, 'volume_of', lambda path: ('NTFS', 0)), \
                mock.patch.object(game.os, 'link', side_effect=other), self.assertRaises(OSError) as raised:
            game.create_view(x4, self.root / 'lanes' / 'lobby1', junction=lambda *a: None, log=lambda text: None)
        self.assertIs(raised.exception, other)

    def test_the_folder_is_found_before_steam_is_asked(self):
        for name in ('session.py', 'lobby.py', 'netlobby.py'):
            for function in ast.walk(ast.parse((LAUNCHER / name).read_text(encoding='utf-8'))):
                if isinstance(function, ast.FunctionDef):
                    calls = {ast.unparse(c.func): c.lineno for c in ast.walk(function) if isinstance(c, ast.Call)}
                    if 'steam.status' in calls:
                        self.assertLess(calls['game.install_of'], calls['steam.status'], f'{name} {function.name}')

    def test_on_linux_it_is_played_and_nobody_is_sent_to_gog_galaxy(self):
        x4 = self.gog_x4()
        with mock.patch.object(game, 'os', types.SimpleNamespace(name='posix', environ={}, path=os.path)):
            self.assertIsNone(game.refusal(x4 / 'X4.exe', BUILDS[2]))
        steams = [steam for steam, _gog in shop.WORDS]
        for name, said in (('Heroic', 'Heroic'), ('', 'Heroic or Lutris')):
            with self.subTest(said), mock.patch.object(shop, 'program', lambda name=name: name), \
                    mock.patch.object(shop, 'WORDS', shop.linux_words()):
                old = game.refusal(self.gog_x4(OLD) / 'X4.exe', {**BUILDS[0], 'shop': 'gog'})
                self.assertIn(f'please update X4 in {said}, then', old)
                self.assertIn(said, shop.said('update X4 in GOG Galaxy'))
                for text in (old, *(shop.words(steam, shop.GOG) for steam in steams)):
                    self.assertNotIn('Galaxy', text)
                    self.assertNotIn('Verify / Repair', text)
        self.assertEqual(shop.said('update X4 in GOG Galaxy'), 'update X4 in GOG Galaxy')    # Windows: as it was

    def test_gogs_list_of_installed_games(self):
        class Key:
            def __init__(self, name):
                self.name = name

            def __enter__(self):
                return self

            def __exit__(self, *_):
                return False
        tree = {shop.GOG_KEYS[0]: {'1': r'D:\Games\X4', '2': r'd:\games\X4' if os.name == 'nt' else r'D:\Games\X4', '3': None},
                shop.GOG_KEYS[1]: {}}

        def open_key(parent, name):
            if parent == 'HKLM' and name in tree:
                return Key(name)
            if isinstance(parent, Key):
                return Key((parent.name, name))
            raise OSError('no such key')

        def value(key, name):
            path = tree[key.name[0]][key.name[1]]
            if name != 'path' or path is None:
                raise OSError('no such value')
            return path, 1
        fake = types.SimpleNamespace(HKEY_LOCAL_MACHINE='HKLM', HKEY_CURRENT_USER='HKCU', OpenKey=open_key, QueryValueEx=value,
                                     QueryInfoKey=lambda key: (len(tree[key.name]), 0, 0),
                                     EnumKey=lambda key, index: sorted(tree[key.name])[index])
        mock.patch.stopall()
        with mock.patch.dict(sys.modules, winreg=fake), \
                mock.patch.object(shop, 'os', types.SimpleNamespace(name='nt', path=os.path)):
            self.assertEqual([str(p) for p in shop.gog_paths()], [r'D:\Games\X4'])
        with mock.patch.object(shop, 'os', types.SimpleNamespace(name='posix', path=os.path)):
            self.assertEqual(shop.gog_paths(), [])


class Words(Case):
    def strings(self):
        """Every text of the launcher's modules, as Python joins it (an f-string's fixed parts)."""
        out = []
        for path in LAUNCHER.glob('*.py'):
            if path.name != 'shop.py':
                out += [n.value for n in ast.walk(ast.parse(path.read_text(encoding='utf-8')))
                        if isinstance(n, ast.Constant) and isinstance(n.value, str)]
        return out

    def test_every_phrase_is_one_of_ours(self):
        page = (ROOT / 'tools' / 'dev' / 'native_gate_lobby.lua').read_text(encoding='utf-8')
        joined = [text for value in progress.STUCK.values() for text in value]   # put together as the module loads
        texts = '\n'.join([*self.strings(), *joined, page])
        for steam_words, _gog in shop.WORDS:
            self.assertIn(steam_words, texts)

    def test_steams_players_read_what_they_always_read(self):
        for text in self.strings():
            self.assertIs(shop.words(text), text)

    def test_the_window_names_steam_to_no_gog_player(self):
        shop.here(shop.GOG)
        for value in (progress.STEPS, progress.STUCK, progress.HELP):
            self.assertNotIn('Steam', json.dumps(shop.words(value)))
            self.assertIn('Steam', json.dumps(value))
        for text in (progress.installed_snapshot('0.29.5.3')['lines']):
            self.assertNotIn('Steam', shop.words(text))
        for _pattern, plain in progress.PLAIN:
            if isinstance(plain, str) and 'Steam' in plain and 'not signed in' not in plain:
                self.assertRegex(shop.words(plain), r'^((?!Steam).)*$|Steam or GOG')

    def test_the_window_file(self):
        def feed(name):
            path = self.root / f'{name}.json'
            stage = progress.Feed(path, launch=False)
            stage.begin('launch')
            stage.write_now()
            return path.read_text(encoding='utf-8')
        self.assertNotIn('"shop"', feed('steam'))
        shop.here(shop.GOG)
        text = feed('gog')
        self.assertIn('"shop": "gog"', text)
        self.assertNotIn('Steam', text)

    def test_the_pages_state(self):
        fields = {'mods_get': None, 'host_starts': {'a': 1}}
        line = 'Every player needs the same DLCs: install them in Steam, then join again.'
        self.assertEqual(lobby.state_text(1, 'error', [line], **fields),
                         "return {stamp = 1, phase = 'error', host_starts = {a = 1}, lines = {'" + line + "'}}\n")
        shop.here(shop.GOG)
        text = lobby.state_text(1, 'error', [line], **fields)
        self.assertIn('shop = ' + lobby.lua_string('gog'), text)
        self.assertIn('install them in GOG Galaxy, then join again.', text)

    def test_a_mod_of_the_workshop_is_had_from_its_author(self):
        from lockstep.launcher import mods
        line = shop.words(mods.missing_line({'folder': 'ws_1', 'name': 'A mod', 'workshop': '123', 'version': '1'}), shop.GOG)
        self.assertIn("Look whether the mod's author offers it somewhere else too, for example on Nexus Mods", line)
        self.assertTrue(line.endswith("put it into X4's extensions folder, then join again."), line)
        hint = shop.words('version 2' + mods.update_hint({'workshop': '123'}), shop.GOG)
        self.assertIn("offers the host's version somewhere else too", hint)
        for text in (line, hint):   # other people's mods are not handed round
            self.assertNotIn('ask the host', text)
            self.assertNotIn('Steam subscribes you', text)


class Around(Case):
    def test_the_players_choice_on_the_page(self):
        request = netplay.parse_request('X4COPY|gog')
        self.assertEqual((request.kind, request.text), ('X4COPY', 'gog'))
        self.assertEqual(netplay.request_text(request), 'X4COPY|gog')
        for bad in ('X4COPY', 'X4COPY|', 'X4COPY|epic', 'X4COPY|C:/x'):
            self.assertIsNone(netplay.parse_request(bad))
        ours, theirs = self.steam_x4(), self.gog_x4()
        notes, state = [], netplay.State()
        flow = types.SimpleNamespace(backend=object(), state=state, note=notes.append, log=notes.append)
        flow.copy_view = lambda: netplay.Flow.copy_view(flow)
        flow.refresh_steam = lambda: netplay.Flow.refresh_steam(flow)
        with mock.patch.object(game, 'steam_root', lambda: self.steam):
            self.locate()
            flow.refresh_steam()
            self.assertEqual(state.view()[3]['x4_copy'], {'now': 'steam', 'next': 'steam'})
            netplay.Flow.pick_copy(flow, 'gog')
            self.assertEqual(state.view()[3]['x4_copy'], {'now': 'steam', 'next': 'gog'})
            self.assertIn('X4 from GOG from its next start on', notes[-1])
            self.assertEqual(game.read_settings(self.local)['game'], str(theirs))
            netplay.Flow.pick_copy(flow, 'steam')
            self.assertIn('goes on with your X4 from Steam', notes[-1])
            self.listed = []
            netplay.Flow.pick_copy(flow, 'gog')
            self.assertIn('not on this PC any more', notes[-1])
            self.assertNotIn('x4_copy', state.view()[3])   # one X4: no row

    def test_the_helper_goes_on_with_the_chosen_x4(self):
        ours, theirs = self.steam_x4(), self.gog_x4()
        kit = self.root / 'kit'
        (kit / 'steam-menu').mkdir(parents=True)
        (kit / 'steam-menu' / 'content.xml').write_text('<content/>')
        (kit / 'release.json').write_text('{}')
        refreshed, applied = [], []
        helper = types.SimpleNamespace(install=ours, local=self.local, choice=None, kit_dir=kit, log=refreshed.append,
                                       want_steam_restart=False, icon=lambda: '',
                                       steam=types.SimpleNamespace(apply=lambda icon: applied.append(icon)),
                                       flow=types.SimpleNamespace(refresh_steam=lambda: refreshed.append('page')))
        helper.follow_choice = lambda: steamplay.NetHelper.follow_choice(helper)
        with mock.patch.object(game, 'steam_root', lambda: self.steam):
            steamplay.NetHelper.steam_step(helper)
            self.assertEqual((helper.install, refreshed, applied), (ours, [], ['']))
            game.choose_copy('gog', self.local, self.steam)
            steamplay.NetHelper.steam_step(helper)
        self.assertEqual((helper.install, refreshed[-1], applied), (theirs, 'page', ['']))   # nothing into Steam's files
        menu = steamplay.identity_of(kit).menu_id
        self.assertTrue((theirs / 'extensions' / menu / 'content.xml').is_file())

    def test_the_own_profile_is_not_steams(self):
        docs = self.root / 'Egosoft' / 'X4'
        for turn, name in enumerate(('333', '77', '12345')):
            (docs / name).mkdir(parents=True)
            (docs / name / 'config.xml').write_text('<config/>')
            os.utime(docs / name / 'config.xml', (1_000 - turn, 1_000 - turn))
        self.assertEqual(ownsettings.own_profile([docs], '333').name, '333')
        shop.here(shop.GOG)
        self.assertEqual(ownsettings.own_profile([docs], '333').name, '77')   # the newest that is not Steam's
        for name in ('77', '12345'):
            (docs / name / 'config.xml').unlink()
        self.assertEqual(ownsettings.own_profile([docs], '333').name, '333')   # better than none
        (docs / 'config.xml').write_text('<config/>')
        self.assertEqual(ownsettings.own_profile([docs], '333'), docs)

    def test_a_gog_player_who_never_changed_a_setting(self):
        """X4 writes config.xml only when a setting is changed (measured with GOG's X4): userdata.xml says whose folder."""
        docs, made = self.root / 'Egosoft' / 'X4', self.root / 'made'
        (docs / '333').mkdir(parents=True)
        (docs / '333' / 'config.xml').write_text('<root><fov>1.1</fov></root>')
        (docs / 'userdata.xml').write_text('<userdata/>')
        self.assertEqual(ownsettings.own_profile([docs], '333').name, '333')   # Steam's X4: as it was
        self.assertIsNone(ownsettings.own_profile([docs / 'none'], ''))
        shop.here(shop.GOG)
        self.assertEqual(ownsettings.own_profile([docs], '333'), docs)
        (docs / '77').mkdir()
        self.assertEqual(ownsettings.own_profile([docs], '333'), docs)   # an empty folder is nobody's
        (docs / '77' / 'userdata.xml').write_text('<userdata/>')
        for name, age in (('77', 100), ('.', 200)):
            os.utime(docs / name / 'userdata.xml', (10_000 - age, 10_000 - age))
        self.assertEqual(ownsettings.own_profile([docs], '333').name, '77')   # the one X4 wrote into last
        made.mkdir()
        (made / 'config.xml').write_text(profile.config_xml(1280, 720, False, False))
        note = ownsettings.apply(made, docs, build='x4-634655')
        text = (made / 'config.xml').read_text(encoding='utf-8')
        self.assertIn("X4's defaults", note)
        self.assertNotIn('<res_width>', text)   # X4's own window, not the launcher's test window
        self.assertIn('<autosave>false</autosave>', text)

    def test_the_name_without_steam(self):
        """The page's name, a /name, Steam's when this PC has a Steam; else none: the others see Player and the number."""
        nobody = self.root / 'none.json'
        self.assertEqual(playername.resolve('', '', nobody, steam=lambda: ''), ('', 'none'))
        self.assertEqual(playername.resolve('', 'Rin', nobody, steam=lambda: ''), ('Rin', 'chat'))

    def test_what_the_reports_say(self):
        x4 = self.gog_x4()
        facts = machine.x4_facts(x4)
        self.assertEqual((facts['shop'], facts['exe_build']['number'], facts['steam_build']), ('gog', 634655, None))
        one = {'x4': reportsummary.x4_of({'x4': facts})}
        two = {'x4': reportsummary.x4_of({'x4': machine.x4_facts(self.steam_x4())})}
        for summary in (one, two):
            summary.update(mod={}, session={})
        words = [word for word, _values in reportsummary.differences({1: one, 2: two})]
        self.assertIn('SHOPS DIFFER', words)
        self.assertNotIn('BUILDS DIFFER', words)   # one X4 build: they play together

    def test_a_row_says_its_shop(self):
        self.assertEqual([shop.of_build(b) for b in (*BUILDS, {'steam': 0}, {'steam': 5, 'shop': 'gog'}, None)],
                         ['steam', 'steam', 'gog', 'gog', 'gog', None])

    def test_no_workshop_and_nothing_for_the_mac(self):
        self.assertIsNone(workshop.dll_path(self.gog_x4()))
        with mock.patch('lockstep.launcher.x4_builds.BUILDS', BUILDS):
            self.assertEqual(make_mac_package.x4_builds(), [b['sha256'] for b in BUILDS[:2]])


if __name__ == '__main__':
    unittest.main()
