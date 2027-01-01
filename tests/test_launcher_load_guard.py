"""A resync's round whose X4 does not load (launcher loadguard.py, 25 Dec): X4 that never begins its load starts again into
the same round by itself, once; X4 that stops inside its load is offered to the player in the window; a slow PC is
neither. Mocked rows and clocks: no X4 runs here."""
import gzip
import json
import os
from pathlib import Path
import re
import shutil
import sys
import tempfile
import threading
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
for folder in (ROOT/'src', ROOT/'tools/dev', ROOT/'tests'):
    if str(folder) not in sys.path:
        sys.path.insert(0, str(folder))

from lockstep.launcher import loadguard, netlobby, profile, progress, progresswin, rejoin, session  # noqa: E402

FIRST = "[Init   ] 0.00 Loading saved game 'save_009', first pass"
SECOND = "[Init   ] 3021.03 Loading saved game 'save_009', second pass"
STEP = '[=ERROR=] 1.00 [X4LAN] NATIVE_GATE WORLD_HASH tick=1 value=0'


class Clock:
    def __init__(self, now=1000.0):
        self.now = now

    def __call__(self):
        return self.now


class GuardTests(unittest.TestCase):
    def setUp(self):
        self.clock, self.said, self.shown, self.pressed = Clock(), [], [], []
        self.guard = loadguard.Guard(1010.0, self.said.append, self.clock, hangs=self.shown.append,
                                     asked=lambda: bool(self.pressed and self.pressed.pop()))

    def at(self, now):
        self.clock.now = float(now)
        return self.guard.poll()

    def test_dead_at_the_menu(self):
        self.assertIsNone(self.at(1069))                      # 59 s after the second
        self.assertEqual(self.at(1070), 'never')
        self.assertIn('60 s after the common second', self.said[-1])

    def test_the_minutes_own_row_is_no_life(self):
        """25 Dec, a played game: X4 stood in the start menu, wrote these rows every 60.0 s, and was never started again."""
        for at in (39.57, 99.57):
            self.clock.now = 1000 + at
            for text in ('[General] %.2f ======================================' % at, '', '[=ERROR=] %.2f [X4LAN] SYNCVIEW_STATUS '
                         'frames=5974 fps=60.0 ctypes=812 on=true shown=none shows=0 layer=0:none' % at,
                         '[General] %.2f ======================================\n' % at):
                self.guard.line(text)
            self.assertEqual(self.guard.poll(), None if at < 60 else 'never')

    def test_slow_but_alive_at_the_menu(self):
        for now in range(1010, 1180, 30):                     # it still writes: not started again
            self.clock.now = float(now)
            self.guard.line('[General] 0.00 something')
            self.assertIsNone(self.at(now + 29))
        self.guard.line(FIRST)                                # and then it loads
        self.assertIsNone(self.at(1450))
        self.assertEqual((self.shown, self.said), ([], []))

    def test_it_writes_and_never_loads(self):
        for now in range(1010, 1190, 10):
            self.clock.now = float(now)
            self.guard.line('[General] 0.00 something')
        self.assertIsNone(self.at(1189))
        self.assertEqual(self.at(1190), 'never')              # three minutes behind the second: no load comes any more
        self.assertIn('180 s after the common second', self.said[-1])

    def test_dead_in_the_load(self):
        self.clock.now = 1030.0
        self.guard.line(FIRST)
        self.assertIsNone(self.at(1329))
        self.assertEqual(self.shown, [])
        self.assertIsNone(self.at(1330))                      # five minutes without a row: offered, nothing by itself
        self.assertIsNone(self.at(9000))
        self.assertEqual(self.shown, [True])
        self.pressed.append(1)
        self.assertEqual(self.at(9001), 'asked')

    def test_slow_but_alive_in_the_load(self):
        self.guard.line(FIRST)
        self.assertIsNone(self.at(1300))
        self.assertEqual(self.shown, [True])
        self.guard.line(SECOND)                               # it writes again: the offer goes away
        self.assertEqual(self.shown, [True, False])
        self.pressed.append(1)
        self.assertIsNone(self.at(1301))

    def test_nothing_once_it_plays(self):
        for line in (STEP, FIRST, STEP):                      # a row with a step before the second pass is the old game's
            self.guard.line(line)
            self.assertNotEqual(self.guard.phase, 'plays')
        self.guard.line(SECOND)
        self.guard.line(STEP)
        self.assertEqual(self.guard.phase, 'plays')
        self.assertIsNone(self.at(99999))
        self.assertEqual(self.shown, [])


class MonitorTests(unittest.TestCase):
    """session.monitor_play with a guard: over X4's log file, without X4."""

    def round(self, rows, guard=True, polls=12, step_s=10.0):
        """The round's result (None: it still went on after `polls` looks); rows: {look: text}."""
        class Proc:
            pid, returncode = 12, None

            def poll(self):
                return self.returncode

        class On(Exception):
            pass
        clock, looks, lines = Clock(), [0], []
        with tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp)/'run', Path(tmp)/'docs'
            run_dir.mkdir()
            (docs/str(profile.PROFILES[0])).mkdir(parents=True)
            log = docs/str(profile.PROFILES[0])/'x4ls-c1.log'
            log.write_text('')

            def sleep(_):
                looks[0] += 1
                clock.now += step_s
                if looks[0] > polls:
                    raise On()
                if looks[0] in rows:
                    with log.open('a') as f:
                        f.write(rows[looks[0]] + '\n')
            with mock.patch.object(session.time, 'sleep', sleep), mock.patch.object(profile, 'documents', lambda: docs):
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True)
                o.load_guard = (loadguard.OwnGame() if guard == 'own' else loadguard.Guard(clock.now, lines.append, clock)
                                if guard else None)
                try:
                    return session.monitor_play(o, run_dir, None, [(1, profile.PROFILES[0], Proc())], lines.append), lines
                except On:
                    return None, lines

    def test_an_x4_that_never_begins_its_load_ends_the_round_here(self):
        result, lines = self.round({})
        self.assertEqual((result['load_again'], result['exited'], result['stopped']), ('never', {}, {}))
        self.assertFalse([x for x in lines if 'told the relay' in x])   # the others wait for it at the load
        self.assertIsNone(self.round({}, guard=False)[0])               # as before: for good

    def test_a_game_the_player_opened_himself_ends_the_round_here_in_every_round(self):
        rows = {1: FIRST, 3: '[=ERROR=] 17.48 [X4LAN] NATIVE_GATE OWN_GAME used=0 active=0 reason=0 issued=0 boot=0/0'}
        result, lines = self.round(rows, guard='own')
        self.assertEqual((result['load_again'], result['exited'], result['stopped']), ('own_game', {}, {}))
        self.assertFalse([x for x in lines if 'told the relay' in x])   # the others wait for it at the load
        self.assertIsNone(self.round({1: FIRST}, guard='own', polls=30)[0])

    def test_one_that_writes_or_loads_goes_on(self):
        self.assertIsNone(self.round({k: '[General] 0.00 x' for k in range(0, 40, 3)}, polls=17)[0])
        self.assertIsNone(self.round({3: FIRST}, polls=30)[0])

    def test_a_refusal_or_an_end_is_its_own_case(self):
        ended = '[=ERROR=] 655.24 [X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=error reason=0 tick=0 text=...'
        result, _ = self.round({2: ended}, polls=30)
        self.assertNotIn('load_again', result or {})


class SaveTests(unittest.TestCase):
    """A save X4 writes in the player's own game is done before X4 is closed."""
    def waited(self, grows_until):
        clock, lines = Clock(), []
        began = clock.now
        with tempfile.TemporaryDirectory() as tmp:
            save = Path(tmp)/'save_001.xml.gz'
            save.write_bytes(b'old')

            def sleep(seconds):
                clock.now += seconds
                if clock.now - began < grows_until:
                    with save.open('ab') as f:
                        f.write(b'more')
            loadguard.let_save_finish(tmp, lines.append, clock, sleep)
            loadguard.let_save_finish(Path(tmp)/'none', lines.append, clock, sleep)   # no such folder: nothing to wait for but the look
        return clock.now - began - loadguard.SAVE_QUIET_S, lines

    def test_it_waits_for_the_save_and_not_for_ever(self):
        took, lines = self.waited(0)
        self.assertEqual((took, lines), (loadguard.SAVE_QUIET_S, []))
        took, lines = self.waited(20)
        self.assertTrue(19.5 <= took - loadguard.SAVE_QUIET_S <= 21, took)
        self.assertIn('finished a save', lines[0])
        took, lines = self.waited(10**6)
        self.assertEqual(took, loadguard.SAVE_LONGEST_S)
        self.assertIn('did not come to rest', lines[0])


class OwnSavesTests(unittest.TestCase):
    """Every start makes X4's profile anew: what a player saved there in a game of his own is in X4's save menu again."""
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.root, self.pid = Path(tmp.name), profile.PROFILES[0]
        self.own = self.root / '12345678'                     # his single-player profile
        (self.own / 'save').mkdir(parents=True)
        (self.own / 'save' / 'save_001.xml.gz').write_bytes(b'single player')
        self.sent = self.root / 'sent.xml.gz'
        self.sent.write_bytes(gzip.compress(b'<savegame></savegame>'))
        self.folder = profile.profile_dir(self.pid, self.root) / 'save'
        self.slot = self.folder / profile.SNAPSHOT_SLOT

    def start(self, own=True, snapshot=None):
        profile.prepare(self.pid, [], snapshot=snapshot, root=self.root, own=str(self.own) if own else None)

    def end(self, name):                                      # X4 is closed: what the run folder gets
        out = self.root / name
        profile.collect(self.pid, 'x4ls-c1.log', out, root=self.root)
        profile.unstage(self.pid, root=self.root)
        return {path.name: path.read_bytes() for path in out.iterdir()}

    def saves(self):
        return {path.name: path.read_bytes() for path in self.folder.iterdir()}

    def test_the_players_saves_live_on_from_start_to_start(self):
        self.start()
        self.assertEqual(self.saves(), {})                    # nothing of his single-player profile
        (self.folder / 'save_001.xml.gz').write_bytes(b'one')
        (self.folder / 'quicksave.xml.gz').write_bytes(b'quick')
        (self.folder / 'x4ls-t100.xml.gz').write_bytes(b'a session wrote it')
        (self.folder / 'mpjoin').mkdir()
        (self.folder / 'mpjoin' / 'j1.xml.gz').write_bytes(b'a join')
        (self.folder.parent / 'x4ls-c1.log').write_bytes(b'row')
        self.assertEqual(sorted(self.end('first')), ['engine-output.log', 'x4ls-t100.xml.gz'])   # his own stay where they are
        kept = {'save_001.xml.gz': b'one', 'quicksave.xml.gz': b'quick'}
        self.start()
        self.assertEqual(self.saves(), kept)
        self.assertIn('own saves kept=2 beyond_slot_10=0', profile.last_note)
        self.assertFalse((self.folder.parent / 'x4ls-c1.log').exists())
        (self.folder / 'save_001.xml.gz').write_bytes(b'one, later')
        self.assertEqual(self.end('second'), {})
        self.start(snapshot=self.sent)
        self.assertEqual(self.saves(), {**kept, 'save_001.xml.gz': b'one, later', self.slot.name: self.sent.read_bytes()})
        self.assertEqual(self.end('third'), {})
        self.assertNotIn(self.slot.name, self.saves())
        self.assertEqual((self.own / 'save' / 'save_001.xml.gz').read_bytes(), b'single player')

    def test_one_in_the_sessions_slot_goes_to_a_free_one(self):
        mine = b'mine, over the snapshot'
        for how in ('closed', 'killed', 'staged', 'no snapshot'):
            with self.subTest(how=how):
                self.start(snapshot=None if how == 'no snapshot' else self.sent)
                (self.folder / 'save_001.xml.gz').write_bytes(b'one')
                self.slot.write_bytes(mine)
                if how == 'staged':                           # the same X4 takes the next session
                    profile.stage(self.pid, self.sent, root=self.root)
                    self.assertEqual(self.slot.read_bytes(), self.sent.read_bytes())
                elif how != 'killed':                         # else the launcher went with it: the next start finds it
                    self.assertEqual(self.end(how), {})
                self.start()
                self.assertEqual(self.saves(), {'save_001.xml.gz': b'one', 'save_002.xml.gz': mine})
                for path in self.folder.iterdir():
                    path.unlink()

    def test_what_x4_saves_for_the_launcher_is_not_the_players(self):
        self.start()
        profile.note_saves(self.folder.parent, self.slot, ours=True)
        self.slot.write_bytes(b'the new game a host starts')
        self.assertEqual(self.end('capture'), {})
        self.assertEqual(self.saves(), {})
        self.slot.write_bytes(b'one that failed')             # its file as it stands is the launcher's, a later one is not
        profile.note_saves(self.folder.parent, self.slot)
        self.slot.write_bytes(b'his own, later')
        self.end('later')
        self.assertEqual(self.saves(), {'save_001.xml.gz': b'his own, later'})

    def test_the_connection_lost_save_has_no_slot_of_x4s_menu(self):
        probe = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        name = re.search(r"LOCAL_FILE='(\w+)'", probe).group(1)
        self.assertIsNone(profile.OWN_SAVES.fullmatch(name + '.xml.gz'))
        self.start()
        (self.folder / 'save_010.xml.gz').write_bytes(b'his own')
        self.start()
        self.assertEqual(self.saves(), {'save_010.xml.gz': b'his own'})

    def test_the_first_start_after_an_older_version(self):
        def named(name):
            return gzip.compress(b'<?xml version="1.0"?><savegame><info><save name="' + name + b'" date="1"/>', mtime=0)   # (else the second)
        for name, his in ((b'#009 Home', True), (b'X4 game - Coop', False), (b'X4 Online: the connection was lost', False),
                          (b'Native lockstep disposable starting fixture', False), (b'MP join 2', False), (b'MP save 5400', False)):
            with self.subTest(name=name):
                self.start(own=False)                         # as the older one left it: no note
                self.slot.write_bytes(named(name))
                self.start()
                self.assertEqual(self.saves(), {'save_001.xml.gz': named(name)} if his else {})

    def test_the_saves_of_earlier_runs_come_back_once(self):
        def run(name, files):
            for path, (body, age) in files.items():
                file = self.root / 'runs' / name / path
                file.parent.mkdir(parents=True, exist_ok=True)
                file.write_bytes(gzip.compress(b'<savegame><info><save name="' + body + b'"/>'))
                os.utime(file, (1000 - age, 1000 - age))
        run('20261201-100000-lobby1', {'client1/save_001.xml.gz': (b'old', 9), 'client1/quicksave.xml.gz': (b'old quick', 8),
                                       'saves/player/a-t1.xml.gz': (b'X4 game', 1), 'client1/x4ls-t9.xml.gz': (b'x', 1)})
        run('20261202-100000-lobby1', {'client1-start2/save_001.xml.gz': (b'newer', 5), 'client1/quicksave.xml.gz': (b'quick', 4),
                                       'client1/save_010.xml.gz': (b'X4 Online: the connection was lost', 1)})
        run('20261202-100000-lobby2', {'client2/save_003.xml.gz': (b'another PC', 1)})
        self.start()
        (self.folder / 'save_002.xml.gz').write_bytes(b'there')
        copy = self.root / 'runs/20261202-100000-lobby1/client1/save_002.xml.gz'   # that day's copy of it
        shutil.copy2(self.folder / 'save_002.xml.gz', copy)
        self.assertEqual(profile.bring_back(self.pid, self.root / 'runs', 1, root=self.root), (4, 0))
        names = {name: gzip.decompress(body).split(b'"')[1] if body != b'there' else body for name, body in self.saves().items()}
        self.assertEqual(names, {'quicksave.xml.gz': b'quick', 'save_001.xml.gz': b'newer', 'save_002.xml.gz': b'there',
                                 'save_003.xml.gz': b'old quick', 'save_004.xml.gz': b'old'})
        self.assertIsNone(profile.bring_back(self.pid, self.root / 'runs', 1, root=self.root))
        self.assertTrue((self.root / 'runs/20261201-100000-lobby1/client1/save_001.xml.gz').is_file())   # the copies stay
        self.start()
        self.assertEqual(len(self.saves()), 5)

    def test_only_as_many_come_back_as_x4s_menu_has_slots(self):
        for k in range(12):
            file = self.root / 'runs' / f'202612{k + 1:02d}-100000-lobby1' / 'client1' / 'save_001.xml.gz'
            file.parent.mkdir(parents=True)
            file.write_bytes(b'%d' % k)
            os.utime(file, (k, k))
        self.start()
        self.assertEqual(profile.bring_back(self.pid, self.root / 'runs', 1, root=self.root), (9, 3))
        self.assertNotIn(self.slot.name, self.saves())
        self.assertEqual(self.saves()['save_001.xml.gz'], b'11')

    def test_a_test_profile_is_wiped_as_before(self):
        self.start(own=False, snapshot=self.sent)
        (self.folder / 'save_001.xml.gz').write_bytes(b'one')
        self.slot.write_bytes(b'x')
        self.assertEqual(self.end('test'), {'save_001.xml.gz': b'one'})
        self.assertFalse(self.slot.exists())
        self.start(own=False)
        self.assertEqual(self.saves(), {})

    def test_the_lobbys_x4_lets_a_save_finish(self):
        for own in (True, False):
            with self.subTest(own=own), tempfile.TemporaryDirectory() as tmp:
                did = []
                game = netlobby.LobbyGame(mock.Mock(), Path(tmp), Path(tmp), 1, Path(tmp), {}, lambda: None, lambda text: None)
                game.proc, game.own_game = mock.Mock(pid=5), own
                game.proc.poll.return_value = None
                with mock.patch.object(loadguard, 'let_save_finish', lambda folder, log: did.append(folder.name)), \
                        mock.patch.object(netlobby.session, 'kill', lambda pid: did.append('kill')), \
                        mock.patch.object(netlobby.time, 'sleep'), \
                        mock.patch.object(profile, 'profile_dir', lambda _, root=None: Path('p')), \
                        mock.patch.object(profile, 'collect', lambda *a: did.append('collect')), \
                        mock.patch.object(profile, 'unstage', lambda *a: did.append('unstage')):
                    game.stop_process()
                self.assertEqual(did, [*(['save'] if own else []), 'kill', 'collect', 'unstage'])
                self.assertFalse(game.own_game)


class StartAgainTests(unittest.TestCase):
    def setUp(self):
        self.page = netlobby.SimpleNamespace(played=1, form='the form')
        self.info = {'role': 'join'}
        self.flow = netlobby.SimpleNamespace(session_info={'rejoin': self.info}, session_started=threading.Event(),
                                             state=mock.Mock())
        self.o = netlobby.SimpleNamespace(lane=1, rejoin={'game_id': 'x'})
        self.lines = []

    def guard(self):
        return netlobby.load_guard(self.o, self.flow, self.page, 5.0, self.lines.append)

    def test_only_a_resyncs_round_is_watched_and_once(self):
        self.assertIsInstance(self.guard().guard, loadguard.Guard)
        self.page.over_round = rejoin.ROUNDS[0]               # started again in this round already
        self.assertIsNone(self.guard().guard)
        self.page.over_round = rejoin.ROUNDS[0] - 1           # the round before
        self.assertIsNotNone(self.guard().guard)
        self.o.rejoin = None                                  # a new game
        self.assertIsNone(self.guard().guard)
        self.o.rejoin, self.info['role'] = {'game_id': 'x'}, 'other'
        self.assertIsNone(self.guard().guard)

    def test_every_rounds_x4_is_watched_for_a_game_of_the_players_own(self):
        self.o.rejoin = None
        guard = self.guard()
        self.assertIsNone(guard.poll())
        guard.line('[=ERROR=] 17.48 [X4LAN] NATIVE_GATE OWN_GAME used=0 active=0')
        self.assertEqual(guard.poll(), 'own_game')

    def test_x4_starts_again_once_for_a_players_own_game(self):
        start = netlobby.netplay.SessionStart(2, 1, '10.0.0.1', 47010, 'a' * 32, 1000, Path('o'), Path('s'), 'direct')
        own = {'load_again': 'own_game', 'exited': {}}
        for left, ended in (([{'outcome': 'played'}], None), ([dict(own)], loadguard.OWN_TWICE_TEXT)):
            with self.subTest(ended=ended):
                did = []
                self.page.own_game = False
                self.o.rejoin, self.page.over_round = None, None
                self.flow.session_info = {}
                self.page.start = lambda form: did.append((form, self.page.own_game))
                with mock.patch.object(session, 'Alive') as told, mock.patch.object(netlobby, 'page_up'), \
                        mock.patch.object(netlobby, 'play_session', lambda *a: did.append('play') or left.pop(0)), \
                        mock.patch.object(netlobby.progress, 'load_again') as window:
                    told.return_value.start.return_value = told.return_value
                    result = netlobby.over_again(self.o, self.flow, self.page, start, None, Path('r'), dict(own), self.lines.append)
                self.assertEqual(did, [('the form', True), 'play'])      # the X4 that is closed has saves of his own
                window.assert_called_once_with(loadguard.OWN_TEXT)
                self.assertEqual(self.flow.session_info['load_note'], loadguard.OWN_TEXT)
                self.assertIsNone(self.page.over_round)       # a load that does not come is still watched afterwards
                self.assertEqual((result.get('ended'), result.get('error')), (ended, True if ended else None))
                self.assertEqual(progress.plain_reason(ended or 'x'), ended or 'x')          # the window's words, whole
                self.assertEqual(told.return_value.gone.call_count, 1 if ended else 0)       # the others hear it at once
        self.assertTrue(any(loadguard.OWN_TEXT in line for line in self.lines))

    def test_an_x4_that_did_not_start_again_is_not_started_once_more(self):
        start = netlobby.netplay.SessionStart(2, 1, '10.0.0.1', 47010, 'a' * 32, 1000, Path('o'), Path('s'), 'direct')
        own, tries = {'load_again': 'own_game', 'exited': {}}, []

        def fails(form):
            tries.append(form)
            raise OSError('no X4')
        self.page.start = fails
        with mock.patch.object(session, 'Alive') as told:
            told.return_value.start.return_value = told.return_value
            self.assertIs(netlobby.over_again(self.o, self.flow, self.page, start, None, Path('r'), own, self.lines.append), own)
        self.assertEqual(len(tries), 1)
        told.return_value.gone.assert_called_once_with(1)

    def test_x4_starts_again_into_the_same_round(self):
        start = netlobby.netplay.SessionStart(2, 2, '10.0.0.1', 47010, 'a' * 32, 1000, Path('o'), Path('s'), 'direct', arm_shift=3)
        for why, text in (('never', loadguard.NEVER_TEXT), ('asked', loadguard.ASKED_TEXT)):
            with self.subTest(why=why):
                did, played, alive = [], {'outcome': 'played'}, mock.Mock()
                self.page.start = lambda form: did.append(('start', form))
                self.page.over_round = None
                with mock.patch.object(session, 'Alive', return_value=alive) as told, \
                        mock.patch.object(netlobby, 'page_up', lambda *a: did.append('page')), \
                        mock.patch.object(netlobby, 'play_session', lambda *a: (did.append('play'), played)[1]):
                    alive.start.return_value = alive
                    self.assertIs(netlobby.start_over(self.o, self.flow, self.page, start, None, Path('r'),
                                                      {'load_again': why}, self.lines.append), played)
                self.assertEqual(did, [('start', 'the form'), 'page', 'play'])
                self.assertEqual(told.call_args.args[:4], ('10.0.0.1', 47010, 'a' * 32, {1: 2}))
                self.assertEqual(self.flow.state.stick.call_args.kwargs['resync']['text'], text)
                self.assertIsNone(self.guard().guard)         # never twice a round
                self.assertTrue(any(text in line for line in self.lines))
        gone = {'load_again': 'never', 'exited': {'client1': 0}}   # closed by its player meanwhile
        self.assertIs(netlobby.start_over(self.o, self.flow, self.page, start, None, Path('r'), gone, self.lines.append), gone)

    def test_the_test_switch_keeps_the_second_from_x4(self):
        for value, there in ((None, True), ('1', False)):
            with self.subTest(value=value), tempfile.TemporaryDirectory() as tmp:
                game = netlobby.SimpleNamespace(played=1, profile_id=1, target=Path(tmp), proc=netlobby.SimpleNamespace(pid=7))
                env = {loadguard.TEST_HOLD_ENV: value} if value else {}
                with mock.patch.dict('os.environ', env), mock.patch.object(profile, 'profile_dir', lambda _: Path(tmp)), \
                        mock.patch.object(netlobby, 'make_copies', return_value=True), \
                        mock.patch.object(netlobby.netplay, 'local_arm', return_value=1234):
                    netlobby.inplace_prepare(game, None, True, self.lines.append)
                self.assertEqual((Path(tmp)/netlobby.ARM_AGAIN_FILE).is_file(), there)


class WindowTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.clock = Clock()
        self.path = Path(self.tmp.name)/'progress-1.json'
        self.feed = progress.Feed(self.path, log=lambda text: None, launch=False, clock=self.clock)
        self.feed.rejoin('join', {'phase': 'restarting', 'text': 'X4 stays open'}, {'players': 2, 'slot': 2})
        self.feed.phase('loading', ['Starting the game'], {'load_in': 1})

    def written(self):
        return json.loads(self.path.read_text(encoding='utf-8'))

    def app(self):
        app = progresswin.App.__new__(progresswin.App)
        app.file, app.snap, app.hwnd, app.exit_code = self.path, self.written(), None, 3
        return app

    def test_the_offer_and_its_button(self):
        self.assertNotIn('ask', self.written())
        self.feed.load_hangs(True)
        snap = self.written()
        self.assertTrue(snap['stuck'])
        self.assertIn('5 minutes', snap['note'])
        for scale in (1.0, 1.5, 2.0):
            width, height, _ = progresswin.render(snap, scale, False)
            ((x, y, w, h, action),) = snap['_buttons']
            self.assertEqual(action, 'x4_again')
            self.assertLessEqual((x + w) * scale, width)
            self.assertLessEqual((y + h) * scale, height)
        self.assertFalse(self.feed.load_asked())              # not pressed yet
        app = self.app()
        self.assertFalse(app.act('x4_again'))                 # the window stays open
        self.assertTrue(self.feed.load_asked())
        self.assertFalse(self.feed.load_asked())              # one press, one answer
        self.feed.load_again(loadguard.ASKED_TEXT)
        snap = self.written()
        self.assertNotIn('ask', snap)
        self.assertEqual((snap['step'], snap['detail']), ('loading', loadguard.ASKED_TEXT))

    def test_an_answer_to_another_wait_is_none(self):
        self.feed.load_hangs(True)
        app = self.app()
        app.snap['wait'] = 'another'
        app.act('x4_again')
        self.assertFalse(self.feed.load_asked())
        self.app().act('x4_again')
        self.feed.load_hangs(False)                           # X4 writes again: the press is void
        self.assertFalse(self.feed.load_asked())
        self.assertNotIn('ask', self.written())

    def test_a_window_closed_earlier_comes_back_for_it(self):
        progress.closed_marker(self.path).write_text(self.feed.wait_id, encoding='utf-8')
        self.feed.dismissed = True
        self.assertTrue(self.feed.closed_by_player())
        self.feed.load_hangs(True)
        self.assertFalse(self.feed.dismissed or self.feed.closed_by_player())

    def test_it_is_large_over_x4(self):
        app = self.app()
        app.missing_since = app.failed_at = None
        app.clock, app.screen, app.owner_alive = self.clock, None, lambda snap: True
        with mock.patch.object(progresswin, 'process_window', return_value=5), \
                mock.patch.object(progresswin, 'monitor_rects', return_value=None), \
                mock.patch.object(progresswin, 'user32', mock.Mock()):
            app.snap = dict(app.snap, show=True)
            self.assertEqual(app.decide(), (True, True, False))
            app.snap = dict(app.snap, ask=progress.LOAD_HANGS['ask'])
            self.assertEqual(app.decide(), (True, False, False))


if __name__ == '__main__':
    unittest.main()
