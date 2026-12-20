"""The first game prepared in the background, and the kept sessions of a release that ships none (docs/NETPLAY.md
"Sessions made on the host's PC"): netprep's preparer (when it starts, when it stops, its state and the page's lines),
a Host that waits for it or stops it, a join that stops it; netkit's background capture (priority, the mark, a cancel
that ends the capture at once), the sessions an upgrade set aside, an older release's kept session built again with this
release's code, and a joiner that keeps the host's session save already. new-session, X4 and the overlay build are
fakes here; no X4 runs."""
import io
import json
import os
import shutil
import sys
import threading
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import netjoin, netkit, netplay, netprep, rejoin, steamplay  # noqa: E402
import netplay_fakes as fakes  # noqa: E402

KEY_ARGS = (netprep.PLAYERS, netprep.MODE, netprep.START)


def alive(pid):
    return pid == os.getpid()


class Base(unittest.TestCase):
    def setUp(self):
        kept = rejoin.RESYNC_T0[0]
        rejoin.RESYNC_T0[0] = None   # no resync left running by an earlier test: report work waits while one runs
        self.addCleanup(rejoin.RESYNC_T0.__setitem__, 0, kept)
        self.folder = fakes.Folder()
        self.kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        self.logs = []

    def tearDown(self):
        self.folder.cleanup()

    def log(self, text):
        self.logs.append(text)


class FakeJob:
    """What before_host and stop use of a netplay.Job: its flow's log, step, show, progress and check."""

    def __init__(self, cancelled=None):
        self.flow = types.SimpleNamespace(log=lambda text: self.logs.append(text))
        self.logs, self.steps, self.shown, self.done = [], [], [], []
        self.cancelled = cancelled or threading.Event()

    def step(self, text):
        self.steps.append(text)

    def show(self, phase, *lines, **fields):
        self.shown.append((phase, lines))

    def progress(self, what, done):
        self.done.append((what, done))

    def check(self):
        if self.cancelled.is_set():
            raise netplay.Cancelled()


class StateAndMarks(Base):
    def test_running_needs_a_live_fresh_state(self):
        now = time.time()
        state = {'state': 'running', 'pid': os.getpid(), 'updated': now}
        self.assertTrue(netprep.running(state, now=now, alive=alive))
        self.assertFalse(netprep.running(dict(state, state='done'), now=now, alive=alive))
        self.assertFalse(netprep.running(dict(state, pid=os.getpid() + 1), now=now, alive=alive))    # its helper ended
        self.assertFalse(netprep.running(state, now=now + netprep.STALE_S + 1, alive=alive))         # not written lately
        self.assertFalse(netprep.running({}, now=now))

    def test_a_reused_pid_is_not_a_running_preparation_or_a_busy_launcher(self):
        """12 Dec: a stored pid alone proves nothing (Windows reuses it): the state and the marks carry its stamp."""
        now = time.time()
        stamp = netprep.lobby.process_stamp(os.getpid())
        state = {'state': 'running', 'pid': os.getpid(), 'updated': now, 'stamp': stamp}
        self.assertTrue(netprep.running(state, now=now))
        self.assertFalse(netprep.running(dict(state, stamp=dict(stamp, created=stamp['created'] + 1)), now=now))
        netprep.mark_busy(self.kit, 'session', pid=os.getpid())
        mark = netprep.busy_folder(self.kit) / f'{os.getpid()}.json'
        self.assertEqual(json.loads(mark.read_text())['stamp'], stamp)
        self.assertEqual(netprep.busy(self.kit, own=0), {os.getpid(): 'session'})
        data = json.loads(mark.read_text())
        mark.write_text(json.dumps(dict(data, stamp=dict(stamp, created=stamp['created'] + 1))))   # another process now
        self.assertEqual(netprep.busy(self.kit, own=0), {})
        self.assertFalse(mark.exists())

    def test_the_page_shows_the_preparation_while_it_runs(self):
        self.assertEqual(netprep.page_view(self.kit), ((), None))
        netprep.write_json(netprep.state_path(self.kit), {'state': 'running', 'pid': os.getpid(), 'updated': time.time(),
                                                          'done': 0.4})
        self.assertEqual(netprep.page_view(self.kit), (netprep.LINES, {'what': 'prepare', 'done': 0.4}))
        self.assertEqual(netprep.LINES, ('X4 Online is starting a second X4 in the background to prepare and save your first '
                                         'game (about 2 minutes, 6-8 GB of memory).', 'You can keep playing; it closes itself.'))
        ended = time.time()
        netprep.write_json(netprep.state_path(self.kit), {'state': 'done', 'pid': os.getpid(), 'updated': ended})
        self.assertEqual(netprep.page_view(self.kit), (netprep.READY_LINES, {'what': 'prepare', 'done': 1.0, 'ready': True}))
        self.assertTrue(netprep.READY_LINES[0].startswith('The game is ready.'))
        self.assertEqual(netprep.page_view(self.kit, now=ended + netprep.READY_SHOW_S + 1), ((), None))   # for a while
        netprep.write_json(netprep.state_path(self.kit), {'state': 'failed', 'pid': os.getpid(), 'updated': ended})
        self.assertEqual(netprep.page_view(self.kit), ((), None))

    def test_busy_marks_of_other_launchers(self):
        netprep.mark_busy(self.kit, 'session', pid=os.getpid())
        self.assertEqual(netprep.busy(self.kit, own=0, alive=alive), {os.getpid(): 'session'})
        self.assertEqual(netprep.busy(self.kit, alive=alive), {})                        # its own mark is not another's
        netprep.mark_busy(self.kit, 'idle', pid=os.getpid())                            # idle: the mark goes
        self.assertEqual(netprep.busy(self.kit, own=0, alive=alive), {})
        netprep.mark_busy(self.kit, 'hosting', pid=4242)                                # an ended launcher's mark
        self.assertEqual(netprep.busy(self.kit, own=0, alive=alive), {})
        self.assertFalse((netprep.busy_folder(self.kit) / '4242.json').exists())         # taken away
        netprep.mark_busy(self.kit, 'loading', pid=os.getpid())
        later = time.time() + netprep.BUSY_STALE_S + 1
        self.assertEqual(netprep.busy(self.kit, own=0, alive=alive, now=later), {})      # not refreshed: stale

    def test_a_busy_mark_writes_on_a_change_and_refreshes(self):
        clock = [1000.0]
        mark = netprep.BusyMark(self.kit, clock=lambda: clock[0])
        path = netprep.busy_folder(self.kit) / f'{os.getpid()}.json'
        mark.update('idle')
        self.assertFalse(path.exists())
        mark.update('session')
        first = path.read_text()
        clock[0] += 1
        mark.update('session')
        self.assertEqual(path.read_text(), first)                                        # no write each round
        clock[0] += netprep.BUSY_REFRESH_S
        mark.update('session')
        self.assertNotEqual(json.loads(path.read_text())['updated'], json.loads(first)['updated'])
        mark.clear()
        self.assertFalse(path.exists())


class PreparerCase(Base):
    def setUp(self):
        super().setUp()
        self.made = []
        self.gate = self.kit.gate_dll
        self.release = threading.Event()   # a fake capture waits for this (or its cancel)
        self.release.set()
        self.failure = None
        self.free = [True]

    def make(self, kit, players, mode, base_start, progress, log, cancelled, beside=False, background=False, story=None,
             **options):
        self.made.append({'players': players, 'mode': mode, 'start': base_start, 'beside': beside,
                          'background': background, 'story': story})
        progress(0.3)
        while not self.release.wait(0.05):
            if cancelled.is_set():
                raise netkit.KitError('cancelled')
        if cancelled.is_set():
            raise netkit.KitError('cancelled')
        if self.failure:
            raise netkit.KitError(self.failure)
        folder = fakes.host_session(kit.root, players)
        return netkit.session_of_overlay(folder / 'overlay', folder / netkit.SESSION_SAVE)

    def preparer(self, blocked=None, started=0.0, interrupt=None, announce_s=0, announce=None):
        return netprep.Preparer(self.kit, self.log, make=self.make, fits=lambda gib: self.free[0], blocked=blocked,
                                interrupt=interrupt, started=started, alive=alive, announce_s=announce_s, announce=announce)

    def wait_for(self, preparer, state, limit=10):
        end = time.time() + limit
        while time.time() < end:
            if netprep.read_state(self.kit).get('state') == state and not preparer.thread.is_alive():
                return netprep.read_state(self.kit)
            time.sleep(0.05)
        self.fail(f'the preparation did not end {state}: {netprep.read_state(self.kit)}')


class Preparing(PreparerCase):
    def test_the_first_game_is_made_in_the_background_and_kept(self):
        preparer = self.preparer()
        self.assertIsNone(preparer.step())
        state = self.wait_for(preparer, 'done')
        self.assertEqual(self.made, [{'players': 2, 'mode': 'coop', 'start': netkit.HOST_SESSION_START, 'beside': True,
                                      'background': True, 'story': False}])
        self.assertEqual((state['key'], state['done'], state['failures']), (netprep.key(self.kit), 1.0, 0))
        files = netkit.cached_session(self.kit, *KEY_ARGS)
        self.assertIsNotNone(files)
        self.assertEqual(preparer.step(), 'the session is kept already')                 # once: nothing more to do
        self.assertEqual(len(self.made), 1)
        self.assertTrue(any('background preparation of the first game: starts' in line for line in self.logs))

    def test_what_keeps_it_from_starting(self):
        blocked = [None]
        preparer = self.preparer(blocked=lambda: blocked[0], started=time.time())
        self.assertEqual(preparer.step(), 'the helper has just started')
        preparer.started = 0.0
        blocked[0] = 'X4 runs in your own profile, not on its Multiplayer page'
        self.assertEqual(preparer.step(), blocked[0])
        blocked[0] = None
        netprep.mark_busy(self.kit, 'session', pid=os.getpid())                         # another launcher plays a game
        with mock.patch.object(netprep, 'busy', lambda kit, own=None, alive=None, now=None: {77: 'session'}):
            self.assertIn('a game is hosted, joined or played (77: session)', preparer.step())
        netprep.mark_busy(self.kit, 'idle', pid=os.getpid())
        capture = self.kit.local / netkit.CAPTURE_STATE / 'session.json'
        capture.parent.mkdir(parents=True)
        capture.write_text('{"launcher": 4242}')
        with mock.patch.object(netkit.session, 'recorded_alive', lambda data, at, table=None: [4242]):
            self.assertEqual(preparer.step(), 'a session is being made')                # a Host's capture runs
        capture.unlink()
        self.free[0] = False
        self.assertEqual(preparer.step(), f'less than {netprep.FREE_GIB} GB of memory free')
        self.assertEqual(self.made, [])
        checkout = netprep.Preparer(netkit.Kit(None), self.log, make=self.make, started=0.0)
        self.assertEqual(checkout.reason(), 'not a release kit with its gate DLL')

    def test_a_failure_waits_and_two_failures_leave_it_to_a_host(self):
        self.failure = 'The session could not be made: the capture of x ended failed'
        preparer = self.preparer()
        preparer.step()
        state = self.wait_for(preparer, 'failed')
        self.assertEqual(state['failures'], 1)
        self.assertEqual(preparer.step(), 'it failed a moment ago')
        state['updated'] = time.time() - netprep.RETRY_S - 1
        netprep.write_json(netprep.state_path(self.kit), state)
        self.assertIsNone(preparer.step())
        state = self.wait_for(preparer, 'failed')
        self.assertEqual(state['failures'], 2)
        state['updated'] = 0
        netprep.write_json(netprep.state_path(self.kit), state)
        self.assertIn('failed 2 times with this gate DLL', preparer.step())
        state['gate'] = 'feedf00d'                                                       # an update with another gate DLL
        netprep.write_json(netprep.state_path(self.kit), state)
        self.failure = None
        self.assertIsNone(preparer.step())
        self.assertEqual(self.wait_for(preparer, 'done')['failures'], 0)

    def test_a_stop_and_a_game_that_starts_end_it(self):
        self.release.clear()
        preparer = self.preparer()
        preparer.step()
        self.assertTrue(netprep.stop(self.kit, 'a game is joined', log=self.log, wait=10))
        state = self.wait_for(preparer, 'stopped')
        self.assertEqual(state['why'], 'a game is joined')
        self.assertFalse(netprep.stop_path(self.kit).exists())
        self.assertEqual(preparer.step(), 'it was stopped a moment ago')
        state['updated'] = time.time() - netprep.STOPPED_RETRY_S - 1
        netprep.write_json(netprep.state_path(self.kit), state)
        games = [{}]
        with mock.patch.object(netprep, 'busy', lambda kit, own=None, alive=None, now=None: games[0]):
            preparer.step()
            games[0] = {88: 'loading'}                                                    # a game loads in another launcher
            state = self.wait_for(preparer, 'stopped')
        self.assertIn('(loading)', state['why'])                                     # at its start or later
        state['updated'] = 0
        netprep.write_json(netprep.state_path(self.kit), state)
        why = [None]
        preparer = self.preparer(interrupt=lambda: why[0])
        preparer.step()
        why[0] = 'the page is restart'
        self.assertIn('the page is restart', self.wait_for(preparer, 'stopped')['why'])
        self.assertFalse(netprep.stop(self.kit, 'nothing runs', log=self.log))         # nothing to stop

    def test_a_host_of_this_game_waits_for_it_and_another_stops_it(self):
        self.release.clear()
        preparer = self.preparer()
        preparer.step()
        job = FakeJob()
        threading.Timer(0.5, self.release.set).start()
        self.assertEqual(netprep.before_host(job, self.kit, 2, '', '', (), sleep=lambda s: time.sleep(0.05)), 'done')
        self.assertEqual(job.shown[0], ('preparing', (netprep.WAIT_TEXT,)))
        self.assertTrue(job.done and all(what == 'session' for what, _ in job.done))
        self.assertIsNotNone(netkit.cached_session(self.kit, *KEY_ARGS))                  # the Host takes it now
        preparer.thread.join(5)
        shutil.rmtree(self.kit.sessions)
        self.release.clear()
        preparer.step()
        job = FakeJob()
        self.assertEqual(netprep.before_host(job, self.kit, 3, 'coop', netkit.HOST_SESSION_START, (), sleep=lambda s: time.sleep(0.05)),
                         'stopped')
        self.assertEqual(self.wait_for(preparer, 'stopped')['why'], 'a game of another setup is hosted')
        self.assertIsNone(netprep.before_host(FakeJob(), self.kit, 2, '', ''))             # nothing runs: nothing to wait for

    def test_the_hosts_cancel_leaves_the_preparation_running(self):
        self.release.clear()
        preparer = self.preparer()
        preparer.step()
        job = FakeJob()
        threading.Timer(0.3, job.cancelled.set).start()
        with self.assertRaises(netplay.Cancelled):
            netprep.before_host(job, self.kit, 2, 'coop', '', (), sleep=lambda s: time.sleep(0.05))
        self.assertTrue(netprep.running(netprep.read_state(self.kit), alive=alive))
        self.release.set()
        self.wait_for(preparer, 'done')


class Announcing(PreparerCase):
    def test_the_pages_say_it_before_the_second_x4_starts(self):
        said = []
        preparer = self.preparer(announce_s=0.6, announce=said.append)
        preparer.step()
        time.sleep(0.2)
        state = netprep.read_state(self.kit)
        self.assertEqual((state['state'], state['stage']), ('running', 'announced'))
        self.assertEqual(self.made, [])                                                  # not yet: said first
        self.assertEqual(netprep.page_view(self.kit)[0], netprep.LINES)
        self.assertEqual(said, [True])
        state = self.wait_for(preparer, 'done')
        self.assertEqual(state['stage'], 'capture')
        self.assertEqual(len(self.made), 1)
        self.assertEqual(said, [True, False])                                           # the helper's notice closes

    def test_a_stop_while_it_is_said_starts_no_x4(self):
        preparer = self.preparer(announce_s=30)
        preparer.step()
        self.assertTrue(netprep.stop(self.kit, 'a game is joined', log=self.log, wait=10))
        self.assertEqual(self.wait_for(preparer, 'stopped')['why'], 'a game is joined')
        self.assertEqual(self.made, [])


class TheHelper(PreparerCase):
    def helper(self, x4s=((), ()), running=False):
        return steamplay.NetHelper(self.kit.root, prefix='x4mp-test-unused', log=self.log, running=lambda: running,
                                   master_url='', make=self.make, fits=lambda gib=6: True, steam=types.SimpleNamespace(view=lambda: None),
                                   starts=lambda mode: ([], {}), x4s=lambda: x4s)

    def test_the_helper_lets_it_start_only_while_nobody_hosts_joins_or_plays(self):
        helper = self.helper()
        self.assertIsNone(helper.prepare_blocked())                                         # no X4 at all
        helper.mirrored = ('state', 1)
        self.assertEqual(helper.prepare_blocked(), 'a game runs in the multiplayer profile')
        self.assertEqual(helper.prepare_interrupt(), 'a game runs in the multiplayer profile')
        helper.mirrored = None
        helper.flow.state.set('preparing', ('Getting the game ready...',))
        self.assertEqual(helper.prepare_blocked(), 'the page is preparing')
        self.assertIsNone(helper.prepare_interrupt())                                       # a Host that waits for it
        helper.flow.state.set('restart', ('X4 closes now',))
        self.assertEqual(helper.prepare_interrupt(), 'the page is restart')
        helper.flow.idle()
        own = self.helper(x4s=((), (4711,)), running=True)                                 # the player's own X4 runs
        self.assertEqual(own.prepare_blocked(), 'X4 runs in your own profile, not on its Multiplayer page')
        own.page_heard = time.time()                                                        # ... on its Multiplayer page
        self.assertIsNone(own.prepare_blocked())
        launcher = self.helper(x4s=((4712,), ()), running=True)                            # X4 Online's own X4
        self.assertIsNone(launcher.prepare_blocked())

    def test_the_helpers_page_shows_it(self):
        helper = self.helper()
        netprep.write_json(netprep.state_path(self.kit), {'state': 'running', 'pid': os.getpid(), 'updated': time.time(),
                                                          'done': 0.25})
        helper.flow.background(*netprep.page_view(self.kit))
        _stamp, phase, lines, fields = helper.flow.state.view()
        self.assertEqual(phase, 'idle')
        self.assertIn(netprep.TEXT, lines)
        self.assertEqual(fields['progress'], {'what': 'prepare', 'done': 0.25})
        self.assertEqual(fields['background'], list(netprep.LINES))   # the page's notice of the second X4
        netprep.write_json(netprep.state_path(self.kit), {'state': 'done', 'pid': os.getpid(), 'updated': time.time()})
        helper.flow.background(*netprep.page_view(self.kit))
        _stamp, phase, lines, fields = helper.flow.state.view()
        self.assertNotIn(netprep.TEXT, lines)
        self.assertEqual(fields['background'], list(netprep.READY_LINES))   # 'The game is ready' for a while
        self.assertTrue(fields['progress']['ready'])
        netprep.write_json(netprep.state_path(self.kit), {'state': 'done', 'pid': os.getpid(), 'updated': 0})
        helper.flow.background(*netprep.page_view(self.kit))
        _stamp, phase, lines, fields = helper.flow.state.view()
        self.assertNotIn('progress', fields)
        self.assertNotIn('background', fields)
        # not over a host or a join: the lines wait for the idle page
        helper.flow.state.set('joining', ('Joining...',))
        netprep.write_json(netprep.state_path(self.kit), {'state': 'running', 'pid': os.getpid(), 'updated': time.time()})
        helper.flow.background(*netprep.page_view(self.kit))
        self.assertEqual(helper.flow.state.view()[1:3], ('joining', ('Joining...',)))
        helper.flow.cancel()
        self.assertIn(netprep.TEXT, helper.flow.state.view()[2])

    def test_the_restarted_x4_is_told_its_game(self):
        helper = self.helper()
        commands = []

        def run(command, **kwargs):
            commands.append(command)
            return types.SimpleNamespace(returncode=0, stdout='', stderr='')
        helper.restarted_game = 'the game "Friday"'
        with mock.patch.object(steamplay.subprocess, 'run', run):
            helper.start_lobby('HOST|0|2|Friday')
        lobby_command = commands[-1]
        self.assertEqual(lobby_command[lobby_command.index('--restarted') + 1], 'the game "Friday"')
        helper.restarted_game = ''
        with mock.patch.object(steamplay.subprocess, 'run', run):
            helper.start_lobby('HOST|0|2|Friday')
        self.assertNotIn('--restarted', commands[-1])

    def test_the_multiplayer_profile_restart_opens_the_page_and_stays(self):
        # host-norestart: MPPROFILE (the page's one click in a Steam-started X4): x4ls lobby with no request and no
        # --close-when-over, so that X4 stays on its Multiplayer page and hosting or joining needs no restart from there
        helper = self.helper()
        commands = []

        def run(command, **kwargs):
            commands.append(command)
            return types.SimpleNamespace(returncode=0, stdout='', stderr='')
        with mock.patch.object(steamplay.subprocess, 'run', run):
            helper.start_lobby('MPPROFILE')
        lobby_command = commands[-1]
        self.assertIn('lobby', lobby_command)
        for absent in ('--request', '--close-when-over', '--player-closes', 'MPPROFILE'):
            self.assertNotIn(absent, lobby_command)
        self.assertIn('--show', lobby_command)
        backend = steamplay.HelperBackend(helper)
        request = netplay.parse_request('MPPROFILE')
        self.assertTrue(backend.restart_for(request))
        self.assertIsNone(backend.handover_job(request))   # nothing to ready: X4 restarts at once

    def test_with_no_x4_page_open_a_small_window_says_it(self):
        shown = []

        class Notice:
            def __init__(self, title, text):
                shown.append(text)

            def show(self):
                return self

            def close(self):
                shown.append('closed')
        helper = self.helper()
        helper.notice = Notice
        helper.prepare_notice(True)
        helper.prepare_notice(False)
        self.assertEqual(shown, [netprep.NOTICE_TEXT, 'closed'])
        self.assertIn('second X4', netprep.NOTICE_TEXT)
        shown.clear()
        helper.page_heard = time.time()                                                     # a page shows it instead
        helper.prepare_notice(True)
        helper.prepare_notice(False)
        self.assertEqual(shown, [])

    def test_the_mutex_of_a_steam_x4_on_its_page_is_freed_before_the_capture(self):
        helper = self.helper(running=True)
        freed = []
        helper.release_mutex = lambda log: freed.append(True) or ([4711], 1)
        helper.prepare_before()
        self.assertEqual(freed, [True])


class BackgroundCapture(Base):
    def popen(self, calls, options, block=None):
        kit = self.kit

        class Proc:
            pid = 99999999

            def __init__(self, command, **kwargs):
                calls.append(command)
                options.append(kwargs)
                self.killed = threading.Event()
                self.code = None
                if block is None:
                    out = Path(command[command.index('--out') + 1])
                    made = fakes.make_session(out, 2, dll=kit.gate_dll.read_bytes())
                    (out / 'session.json').write_text(json.dumps(dict(made.recipe['session'], fixture_form='none')))
                    self.stdout = io.StringIO('capture client pid 4: starting x\nsaved: out\n play it with\n')
                    self.code = 0
                else:
                    proc = self

                    def lines():
                        yield 'capture client pid 4: starting x\n'
                        block.set()
                        proc.killed.wait(10)   # X4 loads; new-session prints nothing meanwhile
                    self.stdout = lines()

            def wait(self):
                return self.code if self.code is not None else 1

            def poll(self):
                return self.code if self.code is not None else (1 if self.killed.is_set() else None)

            def kill(self):
                self.killed.set()
        return Proc

    def test_below_normal_priority_and_no_restart(self):
        calls, options = [], []
        files = netkit.make_session(self.kit, 2, log=self.log, popen=self.popen(calls, options), background=True, story=False)
        self.assertEqual((options[0]['env']['X4LS_BESIDE'], options[0]['env']['X4LS_BACKGROUND']), ('1', '1'))
        if sys.platform == 'win32':
            self.assertEqual(options[0]['creationflags'], netkit.BELOW_NORMAL_PRIORITY | netkit.NO_WINDOW)
        self.assertIn('--no-focus', calls[0])
        self.assertTrue(self.logs[0].startswith(netkit.SESSION_BACKGROUND_MARK))
        self.assertEqual(netkit.count_restarts('\n'.join(self.logs)), 0)
        self.assertTrue(netkit.built_by_this_kit(self.kit, files.overlay.parent))         # made by this release

    def test_a_cancel_ends_the_capture_at_once_and_cleans_up_after_it(self):
        calls, options, cleaned = [], [], []
        printed, cancelled = threading.Event(), threading.Event()
        threading.Thread(target=lambda: printed.wait(5) and cancelled.set(), daemon=True).start()
        started = time.time()
        with mock.patch.object(netkit, 'kill_tree', lambda proc: proc.kill()):
            with self.assertRaisesRegex(netkit.KitError, 'cancelled'):
                netkit.make_session(self.kit, 2, log=self.log, popen=self.popen(calls, options, block=printed),
                                    cancelled=cancelled, background=True, story=False, clean=cleaned.append)
        self.assertLess(time.time() - started, 5)                                          # not after its next line
        self.assertEqual(len(cleaned), 1)
        self.assertEqual([p.name for p in self.kit.sessions.iterdir()], [])                # the work folder went

    def test_only_a_captures_record_is_cleaned(self):
        state = self.folder.path / 'x4ls'
        state.mkdir()
        (state / 'session.json').write_text(json.dumps({'run': str(self.folder.path / 'runs' / '20261201-lobby1'),
                                                        'views': [], 'pids': []}))
        self.assertFalse(netkit.clean_capture(self.log, state))
        (state / 'session.json').write_text(json.dumps({'run': str(self.folder.path / 'runs' / 'snapshot-20261201-101010'),
                                                        'views': [], 'pids': []}))
        self.assertTrue(netkit.clean_capture(self.log, state))
        self.assertFalse((state / 'session.json').exists())


class KeptSessions(Base):
    def test_the_sessions_an_upgrade_set_aside_come_back_when_they_are_this_gates(self):
        mine = fakes.host_session(self.kit.root, 2)
        other = fakes.host_session(self.kit.root, 3)
        twice = fakes.host_session(self.kit.root, 4)
        mine.rename(str(mine) + netkit.KEPT_SUFFIX)
        foreign = other.with_name(other.name.replace(other.name.split('-')[-2], 'deadbeef'))
        other.rename(str(foreign) + netkit.KEPT_SUFFIX)
        shutil.copytree(twice, str(twice) + netkit.KEPT_SUFFIX)
        restored = netkit.restore_kept_sessions(self.kit, self.log)
        self.assertEqual(restored, [mine.name])
        self.assertEqual(sorted(p.name for p in self.kit.sessions.iterdir()), sorted([mine.name, twice.name]))
        self.assertEqual(sorted(netkit.host_sessions(self.kit)), sorted([mine.name, twice.name]))

    def test_an_older_releases_kept_session_is_built_again_with_this_ones_code(self):
        folder = fakes.host_session(self.kit.root, 2, built=False)
        files = netkit.cached_session(self.kit, *KEY_ARGS)
        builds = []
        with mock.patch.object(netkit.subprocess, 'run', fakes.fake_build(builds)):
            fresh = netkit.current_session(self.kit, files, self.log)
            self.assertEqual(len(builds), 1)
            self.assertTrue(netkit.built_by_this_kit(self.kit, folder))
            self.assertEqual((fresh.overlay, fresh.sha256, fresh.players), (folder / 'overlay', files.sha256, 2))
            self.assertTrue(any("has this release's overlay now" in line for line in self.logs))
            self.assertFalse((folder / 'overlay.new').exists() or (folder / 'overlay.old').exists())
            self.assertIs(netkit.current_session(self.kit, fresh, self.log), fresh)       # once is enough
            self.assertEqual(len(builds), 1)
            self.assertIsNotNone(netkit.cached_session(self.kit, *KEY_ARGS))
        with mock.patch.object(netkit.subprocess, 'run', fakes.fake_build(builds)):
            self.assertEqual(netprep.tidy(self.kit, self.log), [])                         # the helper's start: nothing to do
        self.assertEqual(len(builds), 1)

    def test_the_helpers_start_builds_no_kept_session_only_a_host_does(self):
        # 9 Dec: nothing is prepared ahead of need: the helper's start (after an install or an update) puts the set-aside
        # sessions back (a rename) and builds none; an older release's session is built when it is hosted, once.
        folder = fakes.host_session(self.kit.root, 2, built=False)
        aside = fakes.host_session(self.kit.root, 3, built=False)
        aside.rename(str(aside) + netkit.KEPT_SUFFIX)
        builds = []
        with mock.patch.object(netkit.subprocess, 'run', fakes.fake_build(builds)):
            self.assertEqual(netprep.tidy(self.kit, self.log), [aside.name])
            self.assertEqual(builds, [])                                                   # no overlay built at the start
            self.assertFalse(netkit.built_by_this_kit(self.kit, folder))
            self.assertFalse(netkit.built_by_this_kit(self.kit, aside))
            files = netkit.cached_session(self.kit, *KEY_ARGS)                             # the Host of that game
            netkit.current_session(self.kit, files, self.log)
            self.assertEqual(len(builds), 1)
            again = netkit.cached_session(self.kit, *KEY_ARGS)                             # the same game hosted again
            netkit.current_session(self.kit, again, self.log)
            self.assertEqual(len(builds), 1)
            self.assertFalse(netkit.built_by_this_kit(self.kit, aside))                    # the other one still as it was

    def test_a_joiner_finds_a_save_it_keeps_already(self):
        folder = fakes.host_session(self.kit.root, 2)
        files = netkit.cached_session(self.kit, *KEY_ARGS)
        self.assertEqual(netkit.local_save(self.kit, files.sha256), folder / netkit.SESSION_SAVE)
        self.assertIsNone(netkit.local_save(self.kit, 'ab' * 32))
        self.assertIsNone(netkit.local_save(self.kit, 'not a hash'))
        (folder / netkit.SESSION_SAVE).write_bytes(b'changed')                             # the recipe's hash no more
        self.assertIsNone(netkit.local_save(self.kit, files.sha256))

    def test_the_join_links_the_save_instead_of_downloading_it(self):
        folder = fakes.host_session(self.kit.root, 2)
        files = netkit.cached_session(self.kit, *KEY_ARGS)
        flow = types.SimpleNamespace(log=self.log)
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow, shown = flow, []
        job.show = lambda phase, *lines, **fields: shown.append(lines)
        with mock.patch.object(netjoin.JoinJob, 'config', types.SimpleNamespace(kit=self.kit)):
            dest = self.kit.sessions / 'joined-0123456789abcdef-0123456789ab' / netkit.SESSION_SAVE
            dest.parent.mkdir(parents=True)
            spec = {'sha256': files.sha256, 'size': (folder / netkit.SESSION_SAVE).stat().st_size}
            self.assertTrue(job.have_already(netkit.SESSION_SAVE, spec, dest))
            self.assertEqual(netkit.sha256_file(dest), files.sha256)
            self.assertFalse(job.have_already(netkit.RECIPE, spec, dest))                  # only the save is looked for
            self.assertFalse(job.have_already(netkit.SESSION_SAVE, {'sha256': 'cd' * 32}, dest))
        self.assertEqual(shown, [("This PC has the host's session already: no download.",)])


class NothingAheadOfNeed(PreparerCase):
    """9 Dec: installing or updating X4 Online, starting the helper (with Windows, after the installer) or Steam's X4
    prepares no game: no second X4, no capture, no build. A Host makes its session then (beside its page, with the
    progress), keeps it and takes it again the next time."""

    def helper(self, **options):
        return steamplay.NetHelper(self.kit.root, prefix='x4mp-test-unused', log=self.log, running=lambda: False,
                                   master_url='', make=self.make, fits=lambda gib=6: True,
                                   release_mutex=lambda log: (False, False),
                                   steam=types.SimpleNamespace(view=lambda: None, apply=lambda icon: False),
                                   starts=lambda mode: ([], {}), x4s=lambda: ((), ()), **options)

    def test_the_helper_has_no_background_preparation(self):
        self.assertIsNone(self.helper().preparer)

    def test_a_running_helper_prepares_nothing(self):
        folder = fakes.host_session(self.kit.root, 3, built=False)                         # a kept one of an older release
        builds = []
        helper = self.helper()
        with mock.patch.object(netprep, 'DELAY_S', 0), mock.patch.object(netprep, 'STEP_S', 0),                 mock.patch.object(netprep, 'ANNOUNCE_S', 0), mock.patch.object(steamplay, 'TextPipes'),                 mock.patch.object(netkit.subprocess, 'run', fakes.fake_build(builds)):
            running = threading.Thread(target=helper.run, daemon=True)
            running.start()
            time.sleep(1.5)
            helper.stopping = True
            running.join(10)
        self.assertFalse(running.is_alive())
        self.assertEqual(self.made, [])                                                    # no capture, no second X4
        self.assertEqual(builds, [])                                                       # no overlay built
        self.assertEqual(netprep.read_state(self.kit), {})                                 # no preparation ever started
        self.assertIsNone(netkit.cached_session(self.kit, *KEY_ARGS))
        self.assertFalse(netkit.built_by_this_kit(self.kit, folder))
        self.assertTrue(any('helper stopped' in line for line in self.logs))

    def test_a_host_makes_the_session_then_once_and_takes_it_again(self):
        helper = self.helper()
        self.assertIsNone(netkit.cached_session(self.kit, *KEY_ARGS))
        files = helper.make_session_beside(netprep.PLAYERS, (), lambda done: None, threading.Event(), netprep.START,
                                           False, netprep.MODE)                            # what the Host runs (HostHandOver)
        self.assertEqual(len(self.made), 1)
        self.assertTrue(self.made[0]['beside'] and not self.made[0]['background'])
        again = netkit.cached_session(self.kit, *KEY_ARGS)                                 # the next Host of that game
        self.assertIsNotNone(again)
        self.assertEqual(again.sha256, files.sha256)
        self.assertEqual(len(self.made), 1)


if __name__ == '__main__':
    unittest.main()
