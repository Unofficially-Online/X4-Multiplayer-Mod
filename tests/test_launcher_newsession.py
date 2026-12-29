"""x4ls starts / new-session, offline: the game data unpacked from catalog pairs (gamedata.py) gives the start catalog the
same rows as the extracted layout, a later catalog and an extension's subst catalog win, unsafe paths are refused, the
cache's tree is reused while the catalogs are unchanged; new-session refuses an unusable start before anything is captured."""
import importlib.util
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import gamedata, newsession  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402

spec = importlib.util.spec_from_file_location('session_start_tests', ROOT / 'tests/test_native_gate_session_start.py')
stock = importlib.util.module_from_spec(spec)
spec.loader.exec_module(stock)


def pack(cat, files):
    """A catalog pair: the index lines (path size time md5) and the bytes in that order."""
    cat = Path(cat)
    cat.parent.mkdir(parents=True, exist_ok=True)
    with open(cat, 'w', encoding='utf-8', newline='\n') as index, open(cat.with_suffix('.dat'), 'wb') as dat:
        for path, text in files:
            data = text.encode('utf-8')
            index.write(f'{path} {len(data)} 1700000000 {"0" * 32}\n')
            dat.write(data)


def fake_game(root):
    """The synthetic stock data of the session start tests, packed the way X4 ships it."""
    root = Path(root)
    pack(root / '01.cat', [('libraries/gamestarts.xml', stock.GAMESTARTS), ('ui/addons/x.lua', 'return 1'),
                           ('md/gs_alpha.xml', '<mdscript name="Stale"/>')])
    pack(root / '02.cat', [('libraries/god.xml', stock.GOD), ('md/gs_alpha.xml', stock.GS_ALPHA), ('md/gs_station.xml', stock.GS_STATION)])
    pack(root / '02_sig.cat', [('libraries/god.xml', 'signature, not data')])
    pack(root / 'extensions/ego_dlc_split/ext_01.cat', [('libraries/gamestarts.xml', stock.DLC_DIFF), ('md/other.xml', stock.OTHER)])
    pack(root / 'extensions/not_stock/ext_01.cat', [('libraries/gamestarts.xml', '<diff><remove sel="/gamestarts"/></diff>')])
    return root


class GameDataTests(unittest.TestCase):
    def test_unpacked_catalog_matches_the_extracted_layout(self):
        with tempfile.TemporaryDirectory() as d:
            game, cache = fake_game(Path(d) / 'game'), Path(d) / 'cache'
            lines = []
            tree = gamedata.unpack(game, cache, lines.append)
            self.assertEqual(tree.parent, cache)                               # the tree of these catalogs in the cache
            self.assertEqual(len(lines), 1)
            self.assertEqual((tree / 'base/md/gs_alpha.xml').read_text(encoding='utf-8'), stock.GS_ALPHA)   # the later catalog wins
            self.assertFalse((tree / 'base/ui').exists())                      # only libraries/ and md/
            self.assertFalse((tree / 'not_stock').exists())                    # only stock extensions
            self.assertEqual((tree / 'base/libraries/god.xml').read_text(encoding='utf-8'), stock.GOD)   # no _sig catalog
            unpacked = gamestarts.Catalog(tree, tree).rows()
            expected = stock.catalog_in(Path(d) / 'layout').rows()
            self.assertEqual([(r['id'], r['class'], bool(r['base']), bool(r['per_player'])) for r in unpacked],
                             [(r['id'], r['class'], bool(r['base']), bool(r['per_player'])) for r in expected])
            # Unchanged catalogs: the tree is used as it is.
            (tree / 'base/md/marker.xml').write_text('kept')
            self.assertEqual(gamedata.unpack(game, cache, lines.append), tree)
            self.assertTrue((tree / 'base/md/marker.xml').exists())
            self.assertEqual(len(lines), 1)
            # An extension's subst catalog replaces a base file; a changed catalog unpacks a new tree.
            pack(game / 'extensions/ego_dlc_split/subst_01.cat', [('md/gs_station.xml', '<mdscript name="Subst"/>')])
            changed = gamedata.unpack(game, cache, lines.append)
            self.assertNotEqual(changed, tree)
            self.assertFalse((changed / 'base/md/marker.xml').exists())
            self.assertEqual((changed / 'base/md/gs_station.xml').read_text(encoding='utf-8'), '<mdscript name="Subst"/>')

    def test_refusals(self):
        with tempfile.TemporaryDirectory() as d:
            with self.assertRaisesRegex(SystemExit, 'no X4 catalogs'):
                gamedata.unpack(Path(d), Path(d) / 'cache', lambda *_: None)
            pack(Path(d) / '01.cat', [('md/../../evil.xml', '<x/>')])
            with self.assertRaisesRegex(ValueError, 'unsafe catalog path'):
                gamedata.unpack(Path(d), Path(d) / 'cache', lambda *_: None)
            (Path(d) / '01.cat').write_text('not a catalog line\n')
            with self.assertRaisesRegex(ValueError, 'not a catalog line'):
                gamedata.unpack(Path(d), Path(d) / 'cache2', lambda *_: None)


class NewSessionTests(unittest.TestCase):
    def test_starts_and_refusals_before_any_capture(self):
        with tempfile.TemporaryDirectory() as d:
            game, cache = fake_game(Path(d) / 'game'), Path(d) / 'cache'
            lines = []
            rows = newsession.starts(game, cache, log=lines.append)
            self.assertIn('war_start', [r['id'] for r in rows])
            self.assertTrue(any(l.startswith('war_start') and 'session-base=yes' in l for l in lines))
            self.assertTrue(any(l.startswith('beta_start') and 'player-start=yes' in l for l in lines))
            with mock.patch('lockstep.launcher.session.capture_snapshot') as capture:
                for kwargs, text in ((dict(base_start='station_start'), 'session base refused'),
                                     (dict(base_start='war_start', starts={2: 'station_start'}), 'class b'),
                                     (dict(base_start='war_start', players=9), 'players')):
                    o = newsession.NewSessionOptions(**{'players': 2, 'mode': 'coop', 'out': Path(d) / 'out', 'gate_dll': Path('x.dll'),
                                                        'game': game, 'cache': cache, **kwargs})
                    with self.subTest(text=text), self.assertRaisesRegex(SystemExit, text):
                        newsession.new_session(o, log=lambda *_: None)
                    self.assertFalse((Path(d) / 'out').exists())
                capture.assert_not_called()
                # A good spec writes spec.json and the capture overlay, then captures; a failed capture registers nothing.
                capture.return_value = 'failed'
                o = newsession.NewSessionOptions(base_start='war_start', players=2, mode='coop', out=Path(d) / 'out',
                                                 gate_dll=Path('x.dll'), starts={2: 'beta_start'}, game=game, cache=cache)
                with self.assertRaisesRegex(SystemExit, 'ended failed; nothing registered'):
                    newsession.new_session(o, log=lambda *_: None)
                self.assertTrue((Path(d) / 'out/spec.json').is_file())
                self.assertTrue((Path(d) / 'out/capture-overlay/md/x4lan_session_hulls.xml').is_file())
                self.assertFalse((Path(d) / 'out/session.json').exists())
                self.assertEqual(capture.call_args.kwargs['overlay'], Path(d) / 'out/capture-overlay')


class OwnStartTests(unittest.TestCase):
    """Every slot 2..N without --start starts in the session start's own ship beside slot 1 (24 Nov: in a two-PC game at
    the Terran cadet start, player 2 flew one of the capture fixture's Argon fighters instead)."""

    def options(self, d, **kwargs):
        return newsession.NewSessionOptions(**{'base_start': 'war_start', 'players': 4, 'mode': 'coop', 'out': Path(d) / 'out',
                                               'gate_dll': Path('x.dll'), 'game': Path(d) / 'game', 'cache': Path(d) / 'cache',
                                               **kwargs})

    def test_slots_without_a_start_take_the_base_start_ship(self):
        with tempfile.TemporaryDirectory() as d:
            fake_game(Path(d) / 'game')
            cat = newsession.catalog(Path(d) / 'game', Path(d) / 'cache', log=lambda *_: None)
            starts, omit = newsession.own_starts(self.options(d, starts={2: 'beta_start'}, omit={3: 'reputation'}, open='4'), cat)
            self.assertEqual(starts, {2: 'beta_start', 3: 'war_start', 4: 'war_start'})   # open slot 4 too
            self.assertEqual(omit, {3: 'reputation,world', 4: 'world'})
            self.assertEqual(newsession.own_starts(self.options(d, fixture_ships=True), cat), ({}, {}))
            lines = []
            gamestarts, _ = newsession.tools()
            with mock.patch.object(gamestarts, 'per_player_refusal', return_value='no ship'):
                self.assertEqual(newsession.own_starts(self.options(d), cat, log=lines.append), ({}, {}))
            self.assertEqual(lines, ['slots 2, 3, 4: fixture ships (no ship)'])

    def test_the_spec_gives_every_player_a_hull_and_no_fixture(self):
        import json
        with tempfile.TemporaryDirectory() as d:
            fake_game(Path(d) / 'game')
            with mock.patch('lockstep.launcher.session.capture_snapshot', return_value='failed'):
                with self.assertRaisesRegex(SystemExit, 'nothing registered'):
                    newsession.new_session(self.options(d, players=3), log=lambda *_: None)
            spec = json.loads((Path(d) / 'out/spec.json').read_text(encoding='utf-8'))
            self.assertEqual(sorted(spec['slots']), ['2', '3'])
            self.assertEqual({s['gamestart'] for s in spec['slots'].values()}, {'war_start'})
            self.assertEqual(spec['fixture'], 'none')
            spawn = (Path(d) / 'out/capture-overlay/md/native_gate_battle.xml').read_text(encoding='utf-8').partition('<cue name="Engage">')[0]
            self.assertNotIn('<warp', spawn)
            self.assertIn('<do_all exact="0" counter="$i">', spawn)   # no fixture ships


class CaptureFailTests(unittest.TestCase):
    """The capture ends on its scripts' errors, but not on a start ship's equipment mod X4 cannot place (live 23 Nov:
    x4ep1_gamestart_dlc_mini_02 as player 2, its bomber's third shield mod; the hull was made)."""

    def test_a_mod_that_cannot_be_placed_does_not_end_the_capture(self):
        from lockstep.launcher import session
        mod = ("[=ERROR=] 7.09 Error in MD cue md.X4LAN_SessionHulls.Create: Evaluated EquipmentModsDefinition ware "
               "'mod_shield_capacity_01_mk1' cannot be applied to any shield group")
        made = "[X4LAN] SESSION_HULLS created=1 failed="
        self.assertFalse(session.capture_failed(mod + chr(10) + made))
        other = "[=ERROR=] 7.09 Error in MD cue md.X4LAN_SessionHulls.Create: Property lookup failed: $ship.sector"
        self.assertTrue(session.capture_failed(mod + chr(10) + other))
        self.assertTrue(session.capture_failed("[X4LAN] SESSION_HULL_FAILED slot=2 place=zone001 found=0"))
        self.assertFalse(session.capture_failed("[X4LAN] NATIVE_SNAPSHOT SAVE_REQUEST time=7.1"))
        # an error in one of the capture script's event handlers (27 Dec): X4's own rows, no NATIVE_SNAPSHOT one
        self.assertTrue(session.capture_failed("[=ERROR=] 7.26 Error while executing onEvent script for event: gameSaved." + chr(10)
                                               + "Errormessage: ./extensions/x4_lan_lab/ui/native_gate_snapshot.lua:202: any"))
        # a save X4 took back and the script asks for again (its own second try) ends nothing
        self.assertFalse(session.capture_failed("[=ERROR=] 7.26 Saving failed for 'save_009'" + chr(10)
                                                + "[X4LAN] NATIVE_SNAPSHOT SAVE_FAILED count=1 time=7.2 reason=cutscene"))

    def test_a_capture_x4_refused_to_save_is_made_again(self):
        """4 Dec 2026: a host's capture of the Terran cadet start got no save from X4 for 180 s and the host had no game;
        the next capture of the same start saved at second 17. Such a capture is made again with a fresh X4, up to
        CAPTURE_TRIES; any other failure stands at once. Synthetic: capture_once stood in."""
        from lockstep.launcher import session
        said = []
        for outcomes, result, calls in ((['refused', 'saved'], 'saved', 2), (['failed'], 'failed', 1),
                                        (['refused'] * 3, 'failed', 3), (['timeout'], 'timeout', 1)):
            with mock.patch.object(session, 'capture_once', side_effect=list(outcomes)) as once:
                self.assertEqual(session.capture_snapshot('out.xml.gz', 'x4ep1_gamestart_terran1', log=said.append), result)
            self.assertEqual(once.call_count, calls)
        self.assertEqual(session.CAPTURE_TRIES, 3)
        self.assertIn('X4 allowed the capture no save (capture 1 of 3): a fresh capture X4 starts', said)
        # a live test's shorter wait (X4LS_TEST_CAPTURE_SAVE_WAIT), in the capture's config; none without it
        with mock.patch.dict('os.environ', {'X4LS_TEST_CAPTURE_SAVE_WAIT': '4'}):
            self.assertEqual(session.capture_save_wait_tail(), 'X4LAN_CONFIG.native_gate_snapshot_save_wait = 4\n')
        with mock.patch.dict('os.environ', {'X4LS_TEST_CAPTURE_SAVE_WAIT': '0'}), self.assertRaises(SystemExit):
            session.capture_save_wait_tail()
        with mock.patch.dict('os.environ', {}, clear=False):
            import os
            os.environ.pop('X4LS_TEST_CAPTURE_SAVE_WAIT', None)
            self.assertEqual(session.capture_save_wait_tail(), '')

    def test_the_capture_says_x4s_save_wait_as_it_comes(self):
        from lockstep.launcher import session
        said = []
        text = ("[=ERROR=] 7.10 [X4LAN] NATIVE_SNAPSHOT SAVE_WAIT time=7.1 reason=conversationactive conversation=true "
                "notifications=0\n[=ERROR=] 9.00 [X4LAN] NATIVE_SNAPSHOT HULLS_READY count=1\n"
                "[=ERROR=] 37.1 [X4LAN] NATIVE_SNAPSHOT WAIT stage=save_possible time=37.1 X4 allows no save yet: reason=")
        seen = session.say_capture_rows(text, 0, said.append)
        self.assertEqual(said, ['capture: SAVE_WAIT time=7.1 reason=conversationactive conversation=true notifications=0'])
        self.assertEqual(seen, 2)                                  # the last line is still being written
        text += "conversationactive conversation=true notifications=0\n"
        seen = session.say_capture_rows(text, seen, said.append)
        self.assertEqual(said[-1], 'capture: WAIT stage=save_possible time=37.1 X4 allows no save yet: '
                                   'reason=conversationactive conversation=true notifications=0')
        self.assertEqual((seen, len(said)), (3, 2))
        self.assertEqual(session.say_capture_rows(text, seen, said.append), 3)   # nothing said twice

    def test_the_lane_tools_fail_pattern_agrees(self):
        import re
        import native_gate_session_start as start
        spec = {'base_start': 'x4ep1_gamestart_discover', 'slots': {'2': {}}}
        command = start.capture_command(spec, 'OVERLAY', 'COLLECT')
        fail = re.search(r'--fail-on "([^"]+)"', command).group(1)
        self.assertIsNone(re.search(fail, "Error in MD cue md.X4LAN_SessionHulls.Create: Evaluated EquipmentModsDefinition ware 'x'"))
        self.assertIsNotNone(re.search(fail, "Error in MD cue md.X4LAN_SessionHulls.Create: Property lookup failed"))


if __name__ == '__main__':
    unittest.main()
