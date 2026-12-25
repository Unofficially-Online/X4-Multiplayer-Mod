"""A resync's round whose X4 does not load (launcher loadguard.py, 25 Dec): X4 that never begins its load starts again into
the same round by itself, once; X4 that stops inside its load is offered to the player in the window; a slow PC is
neither. Mocked rows and clocks: no X4 runs here."""
import json
from pathlib import Path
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
                o.load_guard = loadguard.Guard(clock.now, lines.append, clock) if guard else None
                try:
                    return session.monitor_play(o, run_dir, None, [(1, profile.PROFILES[0], Proc())], lines.append), lines
                except On:
                    return None, lines

    def test_an_x4_that_never_begins_its_load_ends_the_round_here(self):
        result, lines = self.round({})
        self.assertEqual((result['load_again'], result['exited'], result['stopped']), ('never', {}, {}))
        self.assertFalse([x for x in lines if 'told the relay' in x])   # the others wait for it at the load
        self.assertIsNone(self.round({}, guard=False)[0])               # as before: for good

    def test_one_that_writes_or_loads_goes_on(self):
        self.assertIsNone(self.round({k: '[General] 0.00 x' for k in range(0, 40, 3)}, polls=17)[0])
        self.assertIsNone(self.round({3: FIRST}, polls=30)[0])

    def test_a_refusal_or_an_end_is_its_own_case(self):
        ended = '[=ERROR=] 655.24 [X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=error reason=0 tick=0 text=...'
        result, _ = self.round({2: ended}, polls=30)
        self.assertNotIn('load_again', result or {})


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
        self.assertIsInstance(self.guard(), loadguard.Guard)
        self.page.over_round = rejoin.ROUNDS[0]               # started again in this round already
        self.assertIsNone(self.guard())
        self.page.over_round = rejoin.ROUNDS[0] - 1           # the round before
        self.assertIsNotNone(self.guard())
        self.o.rejoin = None                                  # a new game
        self.assertIsNone(self.guard())
        self.o.rejoin, self.info['role'] = {'game_id': 'x'}, 'other'
        self.assertIsNone(self.guard())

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
                self.assertIsNone(self.guard())               # never twice a round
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
