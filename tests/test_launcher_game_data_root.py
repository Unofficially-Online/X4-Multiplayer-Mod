"""This PC's game data for a continue with new players (milestone.game_data_root): the tree the launcher unpacked for the
X4 the start found, never unpacked a second time; the X4 folder passed down from the start (the lobby's, the helper's);
the removal's folders (Steam's X4 and the chosen one). Synthetic: X4 folders with catalogs written here, a Steam folder
with its library file, the launcher's settings in a temporary folder. No X4, no Steam, nothing of this PC's is read."""
import hashlib
import json
import os
from pathlib import Path
import sys
import tempfile
import types
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import game, gamedata, milestone, netkit, netlobby, netplay, steamplay  # noqa: E402
import test_launcher_milestone as tm  # noqa: E402
import test_native_gate_session_start as tss  # noqa: E402

BASE = 'x4ep1_gamestart_discover'
# The stock data of the session tests, as an X4 folder's catalogs hold it (the base game's and one DLC's)
STOCK = {'base': {'libraries/gamestarts.xml': tss.GAMESTARTS.replace('id="war_start"', f'id="{BASE}"'),
                  'libraries/god.xml': tss.GOD, 'md/gs_alpha.xml': tss.GS_ALPHA, 'md/gs_station.xml': tss.GS_STATION},
         'ego_dlc_split': {'libraries/gamestarts.xml': tss.DLC_DIFF, 'md/other.xml': tss.OTHER}}


def write_catalog(cat, files):
    """One catalog pair: NN.cat's lines (path, size, time, MD5) and NN.dat the bytes in that order."""
    lines, data = [], b''
    for path, text in files.items():
        body = text.encode('utf-8')
        lines.append(f'{path} {len(body)} 1700000000 {hashlib.md5(body).hexdigest()}\n')
        data += body
    cat.parent.mkdir(parents=True, exist_ok=True)
    cat.write_text(''.join(lines), encoding='utf-8')
    cat.with_suffix('.dat').write_bytes(data)


def make_x4(folder):
    """An X4 folder: X4.exe (a stand-in: the finder looks only for the file) and the stock data's catalogs."""
    folder = Path(folder)
    folder.mkdir(parents=True, exist_ok=True)
    (folder / 'X4.exe').write_bytes(b'MZ')
    write_catalog(folder / '01.cat', STOCK['base'])
    write_catalog(folder / 'extensions/ego_dlc_split/ext_01.cat', STOCK['ego_dlc_split'])
    return folder


def make_steam(root, x4_library=None):
    """A Steam folder: its library file naming one more library; X4 in x4_library (its appmanifest and its folder)."""
    root = Path(root)
    library = Path(x4_library) if x4_library else root.parent / 'library2'
    (root / 'steamapps').mkdir(parents=True, exist_ok=True)
    (root / 'steamapps/libraryfolders.vdf').write_text(
        '"libraryfolders"\n{\n "0"\n {\n  "path" "%s"\n }\n "1"\n {\n  "path" "%s"\n }\n}\n'
        % (str(root).replace('\\', '\\\\'), str(library).replace('\\', '\\\\')), encoding='utf-8')
    if x4_library:
        (library / 'steamapps').mkdir(parents=True, exist_ok=True)
        (library / f'steamapps/appmanifest_{game.APP_ID}.acf').write_text('"AppState"\n{\n}\n', encoding='utf-8')
        make_x4(library / 'steamapps/common/X4 Foundations')
    return root


class Writes:
    """Counts gamedata.write_tree: one call is one unpack of the game data."""

    def __init__(self):
        self.calls = 0
        self.real = gamedata.write_tree

    def __call__(self, found, folder, files=()):
        self.calls += 1
        return self.real(found, folder, files)


class Base(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)
        self.cache = self.root / 'local/x4ls/gamedata'
        self.local = self.root / 'local'
        self.writes = Writes()
        env = {k: v for k, v in os.environ.items() if k not in ('X4LS_EXTRA_EXTENSIONS', 'X4LS_UNIVERSE')}
        env['X4MP_CONTINUE_APART'] = '0'   # the stand-ins of these tests are in this process only
        env['X4LS_GAMEDATA'] = str(self.cache)
        for patch in (mock.patch.dict(os.environ, env, clear=True),
                      mock.patch.object(gamedata, 'write_tree', self.writes),
                      mock.patch.object(game, 'LOCAL', self.local),   # the launcher's settings (the chosen folder)
                      mock.patch.object(game, 'steam_root', lambda: self.root / 'no-steam')):   # no Steam on this "PC"
            patch.start()
            self.addCleanup(patch.stop)

    def choose(self, folder):
        game.write_settings({'game': str(folder)}, self.local)


class GameDataRootTests(Base):
    def test_the_tree_the_launcher_unpacked_is_found_without_a_second_unpack(self):
        """9 Dec live (the second test PC: X4 in no Steam library): the lobby had unpacked its X4's data into
        gamedata/<key>/, and game_data_root looked only for gamedata/catalogs.json (the layout of 0.25.2), then for X4 in
        Steam's libraries, and the continue with a new player was refused."""
        x4 = make_x4(self.root / 'Games/X4')
        tree = gamedata.unpack(x4, self.cache, log=lambda *_: None)   # the lobby's (host starts, story copies)
        self.assertEqual((tree.parent, self.writes.calls), (self.cache, 1))
        # the folder the start found, passed down: the same tree, nothing unpacked
        with mock.patch.object(game, 'find_install', side_effect=AssertionError('looked for X4 again')):
            self.assertEqual(milestone.game_data_root(lambda *_: None, x4), tree)
        # none passed: the launcher's finder (no Steam; the folder the player chose)
        self.choose(x4)
        self.assertEqual(milestone.game_data_root(lambda *_: None), tree)
        # no X4 found at all (the chosen folder gone, nothing chosen): the tree unpacked before
        said = []
        game.write_settings({}, self.local)
        self.assertEqual(milestone.game_data_root(said.append), tree)
        self.assertTrue(said and said[0].startswith(f'game data: the tree unpacked before, {tree.name}'), said)
        self.assertEqual(self.writes.calls, 1)

    def test_a_steam_install_is_not_unpacked_twice(self):
        steam = make_steam(self.root / 'Steam', self.root / 'SteamLibrary')
        with mock.patch.object(game, 'steam_root', lambda: steam):
            x4 = game.find_install()
            self.assertEqual(x4, self.root / 'SteamLibrary/steamapps/common/X4 Foundations')
            tree = gamedata.unpack(x4, self.cache, log=lambda *_: None)
            for _ in range(3):
                self.assertEqual(milestone.game_data_root(lambda *_: None), tree)
                self.assertEqual(milestone.game_data_root(lambda *_: None, x4), tree)
        self.assertEqual(self.writes.calls, 1)

    def test_unpacked_once_when_there_is_no_tree_yet(self):
        x4 = make_x4(self.root / 'Games/X4')
        tree = milestone.game_data_root(lambda *_: None, x4)
        self.assertTrue((tree / gamedata.STAMP).is_file())
        self.assertEqual(milestone.game_data_root(lambda *_: None, x4), tree)
        self.assertEqual(self.writes.calls, 1)

    def test_a_cache_that_is_one_tree_is_taken_as_it_is(self):
        """X4LS_GAMEDATA naming one tree (a rig's), or the flat cache of 0.25.2."""
        tree = gamedata.unpack(make_x4(self.root / 'Games/X4'), self.cache, log=lambda *_: None)
        with mock.patch.object(game, 'find_install', side_effect=AssertionError('looked for X4')):
            self.assertEqual(milestone.game_data_root(lambda *_: None, cache=tree), tree)

    def test_no_game_data_says_why_and_what_the_player_can_do(self):
        why = []
        self.assertIsNone(milestone.game_data_root(lambda *_: None, why=why))
        self.assertEqual(why, [(milestone.NO_X4_TEXT, milestone.NO_X4_HELP)])
        why = []
        broken = self.root / 'Broken'   # X4.exe, no catalogs
        broken.mkdir()
        (broken / 'X4.exe').write_bytes(b'MZ')
        self.assertIsNone(milestone.game_data_root(lambda *_: None, broken, why=why))
        self.assertEqual(why, [(f'{milestone.UNREADABLE_TEXT} ({broken})', milestone.UNREADABLE_HELP)])
        with self.assertRaises(milestone.ContinueError) as caught:
            milestone.start_catalog(lambda *_: None)
        self.assertEqual((str(caught.exception), caught.exception.help), (milestone.NO_X4_TEXT, milestone.NO_X4_HELP))


class ContinueWithANewPlayerTests(Base):
    """milestone.prepare with a third player and no start catalog given: the starts read from this PC's game data."""
    setUp_continue = tm.ContinueTests.setUp
    milestone = tm.ContinueTests.milestone
    prepare = tm.ContinueTests.prepare

    def setUp(self):
        super().setUp()
        self.setUp_continue()   # its own folder (self.root) for the save and the session; the cache stays where it was

    def test_no_steam_and_a_chosen_folder(self):
        x4 = make_x4(self.root / 'Games/X4')
        self.choose(x4)
        tree = gamedata.unpack(x4, self.cache, log=lambda *_: None)
        result, _ = self.prepare(self.milestone(), players=3)
        session = json.loads((self.root / 'new/session.json').read_text())
        self.assertEqual((result['outcome'], session['players'], session['slots']['3']['gamestart']), ('ready', 3, BASE))
        self.assertEqual(self.writes.calls, 1)   # the lobby's unpack only
        self.assertTrue((tree / gamedata.STAMP).is_file())

    def test_the_folder_the_start_found_is_passed_down(self):
        """The lobby started with --game (no Steam X4, nothing chosen): its folder reaches the continue."""
        x4 = make_x4(self.root / 'Games/X4')
        gamedata.unpack(x4, self.cache, log=lambda *_: None)
        with mock.patch.object(game, 'find_install', side_effect=AssertionError('looked for X4 again')):
            result, _ = self.prepare(self.milestone(), players=3, game=x4)
        self.assertEqual(result['outcome'], 'ready')
        self.assertEqual(self.writes.calls, 1)

    def test_the_lobby_page_continue_of_the_live_finding(self):
        """The live case end to end (9 Dec, the second test PC): the lobby found its X4 by --game (no Steam X4, nothing
        chosen) and the page's Continue a game with a third player went through netkit.milestone_session, which looked
        for X4 again and refused ("this PC's game data could not be read")."""
        x4 = make_x4(self.root / 'Games/X4')
        kit = types.SimpleNamespace(gate_dll=self.root / 'gate.dll', sessions=self.root / 'sessions', kind='checkout')
        kit.gate_dll.write_bytes(b'dll')
        backend = netlobby.LobbyBackend(types.SimpleNamespace(), kit, types.SimpleNamespace(install=x4), None,
                                        lambda *_: None)
        run = lambda cmd, **_: mock.Mock(returncode=0, stdout='', stderr='')   # noqa: E731 - the overlay builder
        with mock.patch.object(milestone.subprocess, 'run', run), \
                mock.patch.object(netkit, 'session_of_overlay', lambda overlay, save: ('made', Path(overlay).parent)):
            made, folder = backend.continue_session({'save': self.milestone(), 'players': 2}, None, None, players=3)
        session = json.loads((folder / 'session.json').read_text())
        self.assertEqual((made, session['players'], session['slots']['3']['gamestart']), ('made', 3, BASE))
        self.assertEqual(self.writes.calls, 1)   # unpacked once: none was there

    def test_no_x4_found_reads_the_tree_unpacked_before(self):
        """Old signature only (game_data_root(log)): no Steam X4 and nothing chosen, the lobby's tree in the cache."""
        tree = gamedata.unpack(make_x4(self.root / 'Games/X4'), self.cache, log=lambda *_: None)
        self.assertEqual(milestone.game_data_root(lambda *_: None), tree)
        self.assertEqual(self.writes.calls, 1)

    def test_no_x4_and_no_game_data_is_refused_in_plain_words(self):
        with self.assertRaises(milestone.ContinueError) as caught:
            self.prepare(self.milestone(), players=3)
        self.assertEqual(caught.exception.help, milestone.NO_X4_HELP)
        self.assertIn('cannot find X4 on this PC', str(caught.exception))


class PassedDownTests(Base):
    def test_the_lobby_passes_its_x4_to_the_continue(self):
        seen = {}

        def session(*args, **kw):
            seen.update(kw)
        backend = netlobby.LobbyBackend(types.SimpleNamespace(), None, types.SimpleNamespace(install=Path('D:/X4')), None,
                                        lambda *_: None)
        with mock.patch.object(netkit, 'milestone_session', session):
            backend.continue_session({'save': Path('s.xml.gz'), 'players': 2}, None, None, players=3)
        self.assertEqual(seen['game'], Path('D:/X4'))

    def test_milestone_session_passes_the_folder_and_keeps_the_help(self):
        kit = types.SimpleNamespace(gate_dll=self.root / 'gate.dll', sessions=self.root / 'sessions', kind='checkout')
        kit.gate_dll.write_bytes(b'dll')
        save = self.root / 's.xml.gz'
        save.write_bytes(b'save')
        seen = {}

        def prepare(o, log):
            seen['game'] = o.game
            raise milestone.no_game_data((milestone.NO_X4_TEXT, milestone.NO_X4_HELP))
        with mock.patch.object(netkit, 'milestone_players', lambda *_: 2), self.assertRaises(netkit.KitError) as caught:
            netkit.milestone_session(kit, save, 3, prepare=prepare, log=lambda *_: None, game=self.root / 'X4')
        self.assertEqual(seen['game'], self.root / 'X4')
        lines = netkit.failure_lines('The saved game cannot be continued:', caught.exception)
        self.assertEqual(lines[0], 'The saved game cannot be continued:')
        self.assertTrue(lines[1].startswith('the new players'), lines)
        self.assertTrue(lines[1].endswith(' (save: s.xml.gz)'), lines)
        self.assertEqual(lines[2], milestone.NO_X4_HELP)
        self.assertEqual(netkit.failure_lines('T', netkit.KitError('plain')), ('T', 'plain'))

    def test_a_refused_continue_says_why_before_it_names_the_save(self):
        """24 Dec, two players' reports: the text began with the save's path of 150 characters, the page's row and the
        launcher's log ended inside it, and nobody could tell why the game was refused."""
        folder = self.root / ('runs' * 12) / ('20261222-115003-lobby1' * 3) / 'saves'
        folder.mkdir(parents=True)
        save = folder / 'evening-c1-t367944.xml.gz'
        save.write_bytes(b'save')
        kit = types.SimpleNamespace(gate_dll=self.root / 'gate.dll', sessions=self.root / 'sessions', kind='checkout')
        kit.gate_dll.write_bytes(b'dll')
        why = 'its first pool was not read (not a whole save?)'

        def refused(o, log):
            raise milestone.ContinueError(f'{save}: {why}')
        with mock.patch.object(netkit, 'milestone_players', lambda *_: 2), self.assertRaises(netkit.KitError) as caught:
            netkit.milestone_session(kit, save, 3, prepare=refused, log=lambda *_: None)
        lines = netkit.failure_lines('The saved game cannot be continued:', caught.exception)
        self.assertEqual(lines[1], f'{why} (save: evening-c1-t367944.xml.gz)')
        logged = []
        flow = types.SimpleNamespace(log=logged.append, failed=lambda *_, **__: None, ended=lambda *_: None)
        job = netplay.Job.__new__(netplay.Job)
        long_help = 'What to do: ' + 'x' * 400 + ' and then this.'
        job.flow, job.stall_limit, job.step_text, job.cleanups = flow, 0, 'starting', []
        job.run = mock.Mock(side_effect=netplay.JobFailed(*lines, long_help))
        job.main()
        self.assertIn(why, logged[0])
        self.assertTrue(logged[0].endswith('and then this.'), logged[0][-60:])   # the log keeps all of it
        state = netplay.State()
        state.set('error', lines)
        self.assertTrue(all(len(line) <= netplay.ERROR_LINE_MAX_CHARS for line in state.lines) and why in state.lines[1])

    def test_a_refusal_is_shown_to_its_end(self):
        """The refusal of a start new players cannot take ends with the way out, and the page cut it off (27 Dec)."""
        why = ('new players cannot start with custom_budgeted: it begins docked or on foot, and its ship would need a safe place '
               'found at random (choose a start in a ship in open space) (save: evening-c1-t367944.xml.gz)')
        self.assertGreater(len(why), netplay.LINE_MAX_CHARS)
        state = netplay.State()
        state.set('error', ('The saved game cannot be continued:', why))
        self.assertEqual(state.lines[1], why)
        state.set('error', ('x' * 1000,))
        self.assertEqual(len(state.lines[0]), netplay.ERROR_LINE_MAX_CHARS)
        state.set('preparing', ('x' * 1000,))   # a status line stays one row
        self.assertEqual(len(state.lines[0]), netplay.LINE_MAX_CHARS)

    def test_only_the_save_loses_its_folder(self):
        save = Path('D:/games/saves/a.xml.gz')
        self.assertEqual(netkit.refusal_reason(f'{save}.json: not JSON', save), 'a.xml.gz.json: not JSON (save: a.xml.gz)')
        self.assertEqual(netkit.refusal_reason('a.xml.gz: another file', save), 'another file (save: a.xml.gz)')
        self.assertEqual(netkit.refusal_reason('slot 2: no ship', save), 'slot 2: no ship (save: a.xml.gz)')

    def test_the_helper_passes_the_x4_its_start_found(self):
        helper = steamplay.NetHelper.__new__(steamplay.NetHelper)
        helper.install = None
        self.assertEqual(helper.game_kw(), {})
        self.choose(make_x4(self.root / 'Games/X4'))
        self.assertEqual(helper.x4_folder(), self.root / 'Games/X4')   # the finder, when the start passed none
        helper.install = Path('D:/X4')
        with mock.patch.object(game, 'find_install', side_effect=AssertionError('looked for X4 again')):
            self.assertEqual((helper.x4_folder(), helper.game_kw()), (Path('D:/X4'), {'game': Path('D:/X4')}))


class RemovalTests(Base):
    def test_steams_x4_and_the_chosen_folder_both_are_tidied(self):
        steam = make_steam(self.root / 'Steam', self.root / 'SteamLibrary')
        chosen = make_x4(self.root / 'Games/X4')
        self.choose(chosen)
        (chosen / 'X4.exe').unlink()   # X4 gone from the chosen folder: what X4 Online put there still goes
        x4 = self.root / 'SteamLibrary/steamapps/common/X4 Foundations'
        with mock.patch.object(game, 'steam_root', lambda: steam):
            self.assertEqual(game.known_folders(), [x4, chosen])
            drive = os.path.splitdrive(str(self.root))[0]
            self.assertEqual(steamplay.all_lanes(self.local), [Path(drive + '\\x4ls-lanes')])   # one drive: once
        self.assertEqual(game.known_folders(), [chosen])   # no Steam
        game.write_settings({}, self.local)
        self.assertEqual(game.known_folders(), [])


if __name__ == '__main__':
    unittest.main()
