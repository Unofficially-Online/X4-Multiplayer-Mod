"""lockstep.launcher.netlobby and netcli: x4ls lobby's netplay backend without X4 (the pump between the page's log rows
and the state file, sessions installed by starting the lane's X4 again, the relay on this PC, the session's config
written before the page hears 'session') and the x4ls host / join / games command lines. X4, the relay and new-session
are fakes here."""
import dataclasses
import time
import io
import json
import subprocess
import sys
import types
import unittest
from contextlib import redirect_stdout
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import __main__ as x4ls, lobby, netcli, netkit, netlobby, netplay, rejoin, session  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from test_launcher_lobby import fake_overlay  # noqa: E402

NL = chr(13) + chr(10)
# A player path reads the player's own Timelines progress (timelines.own_line); these tests read no real profile.
_NO_OWN_PROGRESS = mock.patch.object(netlobby.timelines, 'own_line', return_value='')


def setUpModule():
    _NO_OWN_PROGRESS.start()


def tearDownModule():
    _NO_OWN_PROGRESS.stop()


class FakeGame:
    """LobbyGame's surface for the backend and the pump: a target folder, a log, a generation, starts recorded."""

    def __init__(self, folder):
        self.folder = self.run_dir = Path(folder)
        self.generation = 0
        self.target = None
        self.log_path = None
        self.form = None
        self.files = ['ui/native_gate_probe.lua']
        self.started = []
        self.taken = []
        self.held = 0
        self.profile_id = 45850
        self.proc = None
        self.x4_open = False      # open(): an X4 runs (the page the player looks at)
        self.takes = False        # take(): this X4 takes another session in place
        self.new_target()

    def new_target(self):
        self.generation += 1
        self.target = self.folder / f'start{self.generation}' / 'x4_lan_lab'
        (self.target / 'lobby').mkdir(parents=True)
        (self.target / 'ui').mkdir()
        self.log_path = self.folder / f'start{self.generation}' / 'x4ls-c1.log'
        self.log_path.write_bytes(b'')

    def save_there(self, form):
        return True

    def runs(self, form):
        return form.same(self.form)

    def open(self):
        return self.x4_open

    def take(self, form):
        if not self.takes:
            return False
        self.taken.append(form)
        self.form = form
        return True

    def start(self, form):
        self.started.append(form)
        self.form = form
        self.x4_open = True
        self.new_target()

    def hold(self, why=''):
        self.held += 1
        self.x4_open = False


class Pumping(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.game = FakeGame(self.folder.path / 'game')
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        config = netplay.FlowConfig(kit=kit, release=kit.release, master_url=None)
        self.flow = netplay.Flow(config, fakes.FakeBackend(self.folder.path / 'work'),
                                 net=fakes.network(None, landisco=fakes.FakeLandisco()), log=lambda text: None)
        self.mirror = self.folder.path / 'mirror.lua'
        self.pump = netlobby.Pump(self.game, self.flow, self.mirror, log=lambda text: None).start()

    def tearDown(self):
        self.pump.stop()
        self.flow.cancel()
        self.folder.cleanup()

    def row(self, text):
        with self.game.log_path.open('ab') as log:
            log.write(('[=ERROR=] 4.2 [X4LAN] LOBBY ' + text + NL).encode())

    def state(self, target=None):
        path = (target or self.game.target) / 'lobby' / 'state.lua'
        for _ in range(50):                    # the lobby may be writing it right now (Windows: sharing violation)
            try:
                return path.read_text() if path.is_file() else ''
            except PermissionError:
                time.sleep(.02)
        return path.read_text()

    def test_rows_become_requests_and_the_state_follows_x4_restarts(self):
        self.assertTrue(fakes.wait_for(lambda: "phase = 'idle'" in self.state()))
        self.assertEqual(self.mirror.read_text(), self.state())          # the Steam helper's copy
        self.row('READY files=0')
        self.row('REQUEST BROWSE')
        self.assertTrue(fakes.wait_for(lambda: "phase = 'browsing'" in self.state()), self.state())
        old = self.game.target
        self.game.start(netlobby.Form())                                 # X4 started again: a new view and log
        self.assertTrue(fakes.wait_for(lambda: "phase = 'browsing'" in self.state()), self.state())   # rewritten there
        self.row('REQUEST CANCEL')
        self.assertTrue(fakes.wait_for(lambda: "phase = 'idle'" in self.state()), self.state())
        self.assertIn("phase = 'browsing'", self.state(old))             # the old view is not written any more

    def test_the_page_of_a_refused_x4_does_not_leave_for_its_player(self):
        """24 Dec, ib3: the ended page of an X4 that refused its runtime IDs asks LEAVE by itself. The launcher starts X4
        again into the same round, but the server had heard 'left' and given the player's slot up."""
        refusal = ('[=ERROR=] 30.9 [X4LAN] NATIVE_GATE ERROR ./extensions/x4_lan_lab/ui/native_gate_probe.lua:13750: runtime ids '
                   'refused mode=off base=0 stage=again_foreign_used' + NL).encode()
        kept_in_a_resync = {'role': 'join'}
        for played, rejoin, refused, passed in ((2, kept_in_a_resync, True, ['BROWSE']), (2, kept_in_a_resync, False, ['LEAVE', 'BROWSE']),
                                                (1, kept_in_a_resync, True, ['LEAVE', 'BROWSE']), (2, None, True, ['LEAVE', 'BROWSE'])):
            with self.subTest(played=played, rejoin=rejoin, refused=refused):
                heard = []
                with mock.patch.object(self.flow, 'request', heard.append):
                    self.game.start(netlobby.Form())
                    self.game.played = played
                    self.flow.session_info['rejoin'] = rejoin
                    if refused:
                        with self.game.log_path.open('ab') as log:
                            log.write(refusal)
                    self.row('REQUEST LEAVE')
                    self.row('REQUEST BROWSE')
                    self.assertTrue(fakes.wait_for(lambda: 'BROWSE' in heard), heard)
                self.assertEqual(heard, passed)


class PumpBeforeItsX4(unittest.TestCase):
    def test_the_log_before_this_launchers_x4_starts_is_not_read(self):
        # 29 Nov (#112): launch() sets the target before the profile is wiped and X4 starts; the log there then is
        # another X4's, and its LEAVE reached the joiner's running join job
        folder = fakes.Folder()
        asked = []

        class Flow:
            state = netplay.State()

            def request(self, text):
                asked.append(text)
        try:
            game = FakeGame(folder.path / 'game')
            game.generation = 0                      # launch() under way: the target set, no X4 of this launcher yet
            with game.log_path.open('ab') as log:
                log.write(('[=ERROR=] 4.2 [X4LAN] LOBBY REQUEST LEAVE' + NL).encode())
            pump = netlobby.Pump(game, Flow(), None, log=lambda text: None).start()
            try:
                time.sleep(8 * netlobby.PUMP_S)
                self.assertEqual(asked, [])
                # this launcher's X4 started (LobbyGame.start): its view and fresh log first, then the generation
                game.target = game.folder / 'started' / 'x4_lan_lab'
                (game.target / 'lobby').mkdir(parents=True)
                game.log_path = game.folder / 'started' / 'x4ls-c1.log'
                game.log_path.write_bytes(b'')
                game.generation = 1
                with game.log_path.open('ab') as log:
                    log.write(('[=ERROR=] 4.2 [X4LAN] LOBBY REQUEST BROWSE' + NL).encode())
                self.assertTrue(fakes.wait_for(lambda: asked == ['BROWSE']), asked)
            finally:
                pump.stop()
        finally:
            folder.cleanup()


class Backend(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.game = FakeGame(self.folder.path / 'game')
        self.kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        self.options = lobby.LobbyOptions(runs=self.folder.path / 'local' / 'runs')   # reports stay in the test's folder
        self.backend = netlobby.LobbyBackend(self.options, self.kit, self.game, self.folder.path / 'run', log=lambda text: None)
        self.notices = []
        self.backend.notice = lambda title, text: self.notices.append(text) or types.SimpleNamespace(
            show=lambda: None, close=lambda: self.notices.append('closed'))
        self.backend.close_notice_s = 0

    def tearDown(self):
        self.folder.cleanup()

    def test_install_starts_x4_again_only_for_another_session(self):
        files = fakes.make_session(self.folder.path / 'session')
        with mock.patch.object(netlobby.extension, 'verify_overlay', lambda overlay: None):
            seen = []
            self.backend.install_session(files, seen.append)
            self.assertEqual(self.game.started, [netlobby.Form(files.overlay, files.snapshot, 2)])
            self.backend.install_session(files, seen.append)                  # it runs that one already
            other = fakes.make_session(self.folder.path / 'other', players=3, save=b'SAVE-3')
            self.game.takes = True                                            # the same start-time files: in place
            self.backend.install_session(other, seen.append)
        self.assertEqual(len(self.game.started), 1)
        self.assertEqual(self.game.taken, [netlobby.Form(other.overlay, other.snapshot, 3)])
        self.assertEqual(seen, [0.1, 1.0, 0.1, 1.0])
        self.assertEqual(self.backend.default_form(), netlobby.Form())        # a release kit without sessions: the page

    def fetch_mods(self, wait, in_menu=True, cancelled=lambda: False, close=None, others=()):
        """workshop_sync with stand-ins for the own X4: (what happened in its order, the page's lines)."""
        from lockstep.launcher import workshop
        order, said = [], []
        own = mock.Mock(pid=4711)
        hold, start = self.game.hold, self.game.start
        self.game.hold = lambda why='': (order.append('page closes'), hold(why))
        self.game.start = lambda form: (order.append(('page', form)), start(form))

        def own_start(install, log=False):
            order.append(('own X4', install, log))
            return own

        def waiting(install, items, process, over):
            over()
            order.append('waits')
            wait(items)
        with mock.patch.object(workshop, 'forget_sync_logs'), \
                mock.patch.object(netlobby.session, 'other_clients', lambda: [(1, True), *others]), \
                mock.patch.object(workshop, 'in_start_menu', lambda since: in_menu), \
                mock.patch.object(workshop, 'close_own_x4', close or (lambda process: order.append('own X4 closes'))):
            try:
                self.backend.workshop_sync('C:/X4', [{'workshop': '5', 'name': 'Mod', 'version': '1'}], said.append,
                                           cancelled=cancelled, start=own_start, wait=waiting, sleep=lambda s: None)
            except workshop.WorkshopError as error:
                order.append(str(error))
        return order, said

    def test_the_games_mods_are_fetched_by_the_players_own_x4(self):
        """Row 336: this launcher had no second step; the page told its player to do it by hand."""
        page = ('page', netlobby.Form())
        order, said = self.fetch_mods(lambda items: None)
        self.assertEqual(order, ['page closes', ('own X4', 'C:/X4', True), 'waits', 'own X4 closes', page])
        self.assertEqual(said, [netlobby.MODS_NOTICE])

    def test_the_page_comes_back_whatever_came_of_the_mods(self):
        from lockstep.launcher import workshop

        def missing(items):
            raise workshop.WorkshopError('still missing', items)
        page = ('page', netlobby.Form())
        self.assertEqual(self.fetch_mods(missing)[0][-3:], ['own X4 closes', page, 'still missing'])

    def test_the_page_comes_back_after_a_fault_of_the_launcher_too(self):
        page = ('page', netlobby.Form())
        stays = mock.Mock(side_effect=subprocess.TimeoutExpired('X4', 30))
        self.assertEqual(self.fetch_mods(lambda items: None, close=stays)[0][-2:], ['waits', page])
        stays.assert_called_once()
        self.game.hold = mock.Mock(side_effect=OSError('no list of processes'))
        self.assertEqual(self.fetch_mods(lambda items: None)[0],
                         ['page closes', page, 'X4 did not start: no list of processes'])

    def test_a_page_that_does_not_come_back_is_started_once_more_by_the_menu_loop(self):
        """LobbyGame's own start, whose X4 is launched and ends before its menu: busy stands then, and proc is an ended one."""
        game = netlobby.LobbyGame(types.SimpleNamespace(), 'C:/X4', self.folder.path / 'view', 1, self.folder.path, {'pids': []},
                                  lambda: None, lambda text: None)
        x4s, menus = [], iter([SystemExit('X4 exited before its start menu'), True, True])

        def menu():
            came = next(menus)
            if isinstance(came, BaseException):
                raise came
            return came
        with mock.patch.multiple(game, launch=lambda form: x4s.append(mock.Mock(pid=len(x4s) + 1, **{'poll.return_value': None})) or x4s[-1],
                                 note_process=mock.Mock(), note_start=mock.Mock(), wait_start_menu=menu,
                                 end_process=mock.Mock(side_effect=OSError('its log is held'))):
            self.game.start = game.start
            self.game.give_up = game.give_up
            self.fetch_mods(lambda items: None)
            self.assertEqual((game.proc, game.busy, game.started_once, game.exited()), (None, False, False, False))
            flow = mock.Mock(**{'take_start.side_effect': [None, 'a start']})
            flow.state.phase = 'error'
            o = types.SimpleNamespace(request='', auto=None, page_first=False, lobby_timeout=0)
            with mock.patch.object(netlobby, 'activate_chosen_mods'), mock.patch.object(netlobby, 'activate_chosen_dlcs'), \
                    mock.patch.object(netlobby, 'auto_request', lambda auto: None), \
                    mock.patch.object(game, 'open', lambda: True), mock.patch.object(game, 'again', True):
                netlobby.wait_for_start(o, flow, game, self.backend, lambda text: None)
        self.assertEqual(len(x4s), 2)   # the loop started the second one
        self.assertTrue(game.started_once)

    def test_with_the_own_x4_open_nothing_is_fetched(self):
        order, _said = self.fetch_mods(lambda items: None, others=[(77, False)])
        self.assertEqual((order, self.game.held), (['your own X4 is open: close it first'], 0))

    def test_an_own_x4_that_never_came_to_its_menu_stays(self):
        self.assertNotIn('own X4 closes', self.fetch_mods(lambda items: None, in_menu=False)[0])

    def test_cancel_in_the_notice_closes_nothing(self):
        order, _said = self.fetch_mods(lambda items: None, cancelled=lambda: True)
        self.assertEqual((order, self.game.held, self.game.started), (['cancelled: X4 stays open'], 0, []))

    def test_the_hosted_start_and_its_story_form_reach_the_session_tool(self):
        cadet = 'x4ep1_gamestart_terran1'
        asked, made = [], []

        def cached(*args, **kwargs):
            asked.append(args[1:])
            return None

        def make(kit, players, mode, base_start, progress, log, cancelled, **options):
            made.append((players, base_start, options.get('story')))
            return 'made'
        with mock.patch.object(netlobby.netkit, 'cached_session', cached), \
                mock.patch.object(netlobby.netkit, 'make_session', make):
            self.assertEqual(self.backend.host_session(2, None, None, base_start=cadet, story=True), 'made')
            self.assertEqual(self.backend.host_session(3, None, None, open_slots=(3,)), 'made')   # the default, story unknown
        self.assertEqual(asked, [(2, 'coop', cadet, (), True), (3, 'coop', netkit.HOST_SESSION_START, (3,), None)])
        self.assertEqual(made, [(2, cadet, True), (3, netkit.HOST_SESSION_START, None)])
        self.options.base_start = cadet   # x4ls lobby --base-start: the default when the request names none
        with mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: args[3]),                 mock.patch.object(netlobby.netkit, 'current_session', lambda kit, files, log=print: files):
            self.assertEqual(self.backend.host_session(2, None, None), cadet)
        # the Host form's starts: this lobby's X4's own game data
        self.game.install = self.folder.path / 'X4'
        with mock.patch.object(netlobby.hoststarts, 'load', lambda game, mode='coop', log=print: (game, mode)):
            self.assertEqual(self.backend.host_starts('coop'), (self.game.install, 'coop'))

    def test_host_session_from_the_cache_or_made_beside_the_page(self):
        made = []
        beside_fails = []

        def make(kit, players, mode, base_start, progress, log, cancelled, steam_fix=False, open_slots=(), game=None,
                 lanes=None, beside=False, story=None):
            made.append((players, mode, base_start, beside) + ((tuple(open_slots),) if open_slots else ()))
            if beside and beside_fails:
                raise netkit.KitError('The session could not be made: X4 is running; close it first')
            return 'made'
        with mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: 'cached'),                 mock.patch.object(netlobby.netkit, 'current_session', lambda kit, files, log=print: files):
            self.assertEqual(self.backend.host_session(3, None, None), 'cached')
        self.assertEqual(self.game.held, 0)
        start = netkit.HOST_SESSION_START
        with mock.patch.dict(netlobby.os.environ, {netlobby.SAME_X4_ENV: '0'}), \
                mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: None), \
                mock.patch.object(netlobby.netkit, 'make_session', make), \
                mock.patch.object(netlobby.netkit, 'beside_fits', lambda **kwargs: True):
            # no X4 runs yet (x4ls host, a hand-over): made before X4 starts, nothing to hold
            self.assertEqual(self.backend.host_session(3, None, None), 'made')
            self.assertEqual((self.game.held, made[-1]), (0, (3, 'coop', start, False)))
            # the page runs: made beside it, which stays (no hold: no restart for the capture)
            self.game.x4_open = True
            self.assertEqual(self.backend.host_session(3, None, None), 'made')
            self.assertEqual((self.game.held, made[-1]), (0, (3, 'coop', start, True)))
            self.assertEqual(self.backend.host_session(3, None, None, open_slots=(3,)), 'made')   # drop-in slots too
            self.assertEqual(made[-1], (3, 'coop', start, True, (3,)))
            # the capture beside failed: X4 is held, and the session made once more alone
            beside_fails.append(True)
            self.assertEqual(self.backend.host_session(2, None, None), 'made')
            self.assertEqual(([entry[3] for entry in made[-2:]], self.game.held), ([True, False], 1))
        beside_fails.clear()
        with mock.patch.dict(netlobby.os.environ, {netlobby.SAME_X4_ENV: '1'}), \
                mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: None), \
                mock.patch.object(netlobby.netkit, 'beside_fits', lambda **kwargs: True), \
                mock.patch.object(netlobby.netkit, 'make_session') as made_by:
            # the page's X4 makes a new game itself, not when it runs with other DLCs than the game is to have (its own then)
            self.game.x4_open, self.game.target = True, self.game
            self.backend.host_session(2, None, None)
            self.assertIn('same_x4', made_by.call_args.kwargs)
            self.game.other_dlcs = lambda: 'this X4 runs without Hyperion Pack'
            self.backend.host_session(2, None, None)
            self.assertNotIn('same_x4', made_by.call_args.kwargs)
            del self.game.other_dlcs, self.game.target
        with mock.patch.dict(netlobby.os.environ, {netlobby.SAME_X4_ENV: '0'}), \
                mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: None), \
                mock.patch.object(netlobby.netkit, 'make_session', make), \
                mock.patch.object(netlobby.netkit, 'beside_fits', lambda **kwargs: False):
            self.game.x4_open = True   # too little memory free for a second X4: held at once
            self.assertEqual(self.backend.host_session(2, None, None), 'made')
            self.assertEqual((self.game.held, made[-1][3]), (2, False))
        self.assertEqual(self.backend.save_folder().name, 'save')

        def fails(*args, **kwargs):
            raise netkit.KitError('X4 is running; close it first')
        with mock.patch.dict(netlobby.os.environ, {netlobby.SAME_X4_ENV: '0'}), \
                mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: None), \
                mock.patch.object(netlobby.netkit, 'make_session', fails):
            with self.assertRaises(netkit.KitError):
                self.backend.host_session(2, None, None)
        self.assertEqual(self.game.started[-1], netlobby.Form())              # back to the page, which says why

    def test_without_memory_for_a_second_x4_the_page_says_why_before_x4_closes(self):
        shown = []
        job = types.SimpleNamespace(show=lambda phase, *lines, **fields: shown.append((phase, lines, self.game.held)))
        self.backend.flow = types.SimpleNamespace(job=job)
        self.game.x4_open = True

        def make(kit, players, mode, base_start, progress, log, cancelled, **options):
            self.assertEqual((self.game.held, self.notices[-1:]), (1, [self.notices[0]]))   # X4 closed, the notice open
            return 'made'
        with mock.patch.dict(netlobby.os.environ, {netlobby.SAME_X4_ENV: '0'}), \
                mock.patch.object(netlobby.netkit, 'cached_session', lambda *args, **kwargs: None), \
                mock.patch.object(netlobby.netkit, 'make_session', make), \
                mock.patch.object(netlobby.netkit, 'beside_fits', lambda **kwargs: False):
            self.assertEqual(self.backend.host_session(2, None, None), 'made')
        phase, lines, held = shown[0]
        self.assertEqual((phase, held), ('preparing', 0))                                  # said while X4 is still open
        self.assertEqual(lines[0], 'X4 will restart into the multiplayer profile to host a new game for 2 players.')
        self.assertEqual(lines[1], 'X4 closes first: this PC has less than 6 GB of memory free for a second X4.')
        self.assertIn('Then a second X4 prepares and saves a new game for 2 players (about 2 minutes); a small window says so.',
                      lines)
        self.assertIn('X4 comes back by itself, straight into the game. The game is kept: hosting it again starts at once.', lines)
        self.assertIn("Silver's Multiplayer Mod has started a second X4 to prepare and save a new game for 2 players (about 2 minutes, "
                      '6-8 GB of memory). It closes itself.', self.notices[0])
        self.assertEqual(self.notices[-1], 'closed')                                       # gone once the session is made

    def test_the_page_alone(self):
        target, files = netlobby.install_page_only(self.folder.path / 'extensions', show=True)
        self.assertEqual(files, [])
        self.assertIn("X4LAN_CONFIG.lobby = {files = {}, show = true, netplay = true}", (target / 'ui/config.lua').read_text())
        self.assertIn('ui/native_gate_lobby.lua', (target / 'ui.xml').read_text())
        self.assertTrue((target / 'ui/sha256.lua').is_file() and (target / 'lobby').is_dir())

    def test_auto_requests(self):
        self.assertEqual([netlobby.auto_request(text) for text in ('', 'host', 'join', 'X4MP-1')],
                         ['', 'HOST', 'JOIN', 'JOINCODE|X4MP-1'])


class SessionStart(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.overlay = self.folder.path / 'overlay'
        fake_overlay(self.overlay, config='X4LAN_CONFIG.native_gate_pilot_window = {40,640}\nX4LAN_CONFIG.native_gate_lookahead = 2\n')
        self.snapshot = self.folder.path / 'save.xml.gz'
        self.snapshot.write_bytes(b'SAVE')
        self.options = lobby.LobbyOptions(lane=1, runs=self.folder.path / 'local' / 'runs')
        self.run_dir = self.folder.path / 'run'
        self.run_dir.mkdir()

    def tearDown(self):
        self.folder.cleanup()

    def test_the_relay_here_binds_every_interface_and_allows_what_the_lobby_saw(self):
        allow = self.folder.path / 'allow.txt'
        plan = netplay.RelayPlan(port=47000, token='ab' * 16, allow_file=allow, allow_from=('192.0.2.7',))
        start = netplay.SessionStart(slot=1, clients=2, relay_host='127.0.0.1', port=47000, token='ab' * 16, arm_at=1800000000,
                                     overlay=self.overlay, snapshot=self.snapshot, mode='direct', relay=plan)
        commands = []

        class Proc:
            pid = 4242

            def __init__(self, command, **kwargs):
                commands.append(command)
        record = {'relay_pid': None}
        with mock.patch.object(netlobby.subprocess, 'Popen', Proc):
            relay, relay_log = netlobby.start_relay(self.options, start, self.run_dir, record, lambda: None, lambda text: None)
        relay_log.close()
        command = commands[0]
        self.assertEqual(command[command.index('--bind') + 1], '0.0.0.0')
        self.assertEqual(command[command.index('--allow-from') + 1].split(','), ['127.0.0.1', '192.0.2.7', '0.0.0.0'])
        self.assertEqual(command[command.index('--allow-file') + 1], str(allow))
        self.assertEqual((command[command.index('--port') + 1], command[command.index('--token') + 1]), ('47000', 'ab' * 16))
        self.assertIn('--keep-going', command)
        self.assertEqual(record['relay_pid'], 4242)
        # a server whose players come over the lobby server's relay: its own relay (nobody there yet) hears this PC alone
        for environ, address in (({'X4LS_SERVER_SLOT': '1'}, '0.0.0.0'), ({netplay.RELAY_ONLY_ENV: '1'}, '0.0.0.0'),
                                 ({'X4LS_SERVER_SLOT': '1', netplay.RELAY_ONLY_ENV: '1'}, '127.0.0.1')):
            with mock.patch.object(netlobby.subprocess, 'Popen', Proc), mock.patch.dict(netlobby.os.environ, environ):
                netlobby.start_relay(self.options, start, self.run_dir, record, lambda: None, lambda text: None)[1].close()
            self.assertEqual(commands[-1][commands[-1].index('--bind') + 1], address, environ)
        no_relay = netplay.SessionStart(slot=2, clients=2, relay_host='203.0.113.50', port=47200, token='ab' * 16,
                                        arm_at=1800000000, overlay=self.overlay, snapshot=self.snapshot, mode='relay')
        self.assertEqual(netlobby.start_relay(self.options, no_relay, self.run_dir, record, lambda: None, print), (None, None))

    def test_the_hosts_own_relay_waits_for_a_live_loader_as_long_as_this_releases_dll_allows(self):
        """A host's own relay (direct / LAN: every player has this release's DLL, first permit 900 s) waits 840 s for a
        live loader; the relay command the lobby server's relay also uses (session.relay_command) keeps the default
        (240 s), safe against a DLL that waits 300 s (a relay that waited longer would end the game for everyone)."""
        plan = netplay.RelayPlan(port=47000, token='ab' * 16, allow_file=self.folder.path / 'allow.txt', allow_from=())
        start = netplay.SessionStart(slot=1, clients=2, relay_host='127.0.0.1', port=47000, token='ab' * 16, arm_at=1800000000,
                                     overlay=self.overlay, snapshot=self.snapshot, mode='direct', relay=plan, adaptive=True)
        commands = []

        class Proc:
            pid = 4243

            def __init__(self, command, **kwargs):
                commands.append(command)
        with mock.patch.object(netlobby.subprocess, 'Popen', Proc):
            _relay, relay_log = netlobby.start_relay(self.options, start, self.run_dir, {'relay_pid': None}, lambda: None,
                                                     lambda text: None)
        relay_log.close()
        command = commands[0]
        self.assertIn('--adaptive', command)
        self.assertIn('--stall-drop-ms', command)
        self.assertEqual(command[command.index('--load-alive-drop-ms') + 1], str(session.OWN_RELAY_LOAD_ALIVE_MS))
        self.assertEqual(session.OWN_RELAY_LOAD_ALIVE_MS, session.FIRST_WAIT_MS - 60000)
        play = session.Options(clients=2, overlay=self.overlay, snapshot=self.snapshot)
        play.adaptive, play.stall_drop_ms = True, 15000
        self.assertNotIn('--load-alive-drop-ms', session.relay_command(play, 47000, 'ab' * 16, self.run_dir))

    def test_x4_starts_after_other_sessions_clients_gave_up_the_instance_mutex(self):
        """3 Dec: a lobby X4 (a page preview) started beside other sessions' launcher clients said "Game is already
        running" and quit: one of them held X4's instance mutex. The lobby frees it in them first, as a play client's
        start does (session.release_beside; never in an X4 that is not a launcher client)."""
        calls = []

        class Proc:
            pid = 5151

            def __init__(self, command, **kwargs):
                calls.append('popen')
        game = netlobby.LobbyGame(self.options, self.folder.path / 'x4', self.folder.path / 'view', 1, self.run_dir,
                                  {'views': []}, lambda: None, lambda text: None)
        with mock.patch.object(netlobby.game, 'create_view', lambda install, view, leave_out=(): None),                 mock.patch.object(netlobby, 'install_page_only', lambda *a, **k: (self.folder.path / 'ext', [])),                 mock.patch.object(netlobby.profile, 'prepare', lambda *a, **k: None),                 mock.patch.object(netlobby.game, 'dlc_ids', lambda view: []),                 mock.patch.object(netlobby.session, 'client_command', lambda *a: ['X4.exe']),                 mock.patch.object(netlobby.session, 'full_speed', lambda proc: None),                 mock.patch.object(netlobby.session, 'release_beside', lambda own, log: calls.append(('beside', set(own)))),                 mock.patch.object(netlobby.subprocess, 'Popen', Proc):
            game.launch(netlobby.Form())
        self.assertEqual(calls, [('beside', set()), 'popen'])

    def test_the_release_patch_paths_are_there_before_x4_starts(self):
        """X4 remembers a patch path it found missing until it exits (reports/INPLACE-STUDY-20261126.txt 2.1): the page's
        extension gets an empty <diff/> at each patch path of the release's sessions before X4 is started."""
        seen = {}
        target = self.folder.path / 'view' / 'extensions' / 'x4_lan_lab'

        class Proc:
            pid = 5152

            def __init__(self, command, **kwargs):
                seen.update({name: (target / name).is_file() for name in netlobby.release_patch_paths()})
        game = netlobby.LobbyGame(self.options, self.folder.path / 'x4', self.folder.path / 'view', 1, self.run_dir,
                                  {'views': []}, lambda: None, lambda text: None)
        with mock.patch.object(netlobby.game, 'create_view', lambda install, view, leave_out=(): (view / 'extensions').mkdir(parents=True)), \
                mock.patch.object(netlobby.profile, 'prepare', lambda *a, **k: None), \
                mock.patch.object(netlobby.game, 'dlc_ids', lambda view: []), \
                mock.patch.object(netlobby.session, 'client_command', lambda *a: ['X4.exe']), \
                mock.patch.object(netlobby.session, 'full_speed', lambda proc: None), \
                mock.patch.object(netlobby.session, 'release_beside', lambda own, log: None), \
                mock.patch.object(netlobby.subprocess, 'Popen', Proc):
            game.launch(netlobby.Form())
        self.assertIn('aiscripts/build.shiptrader.xml', seen)
        self.assertTrue(all(seen.values()), seen)
        self.assertEqual((target / 'aiscripts/build.shiptrader.xml').read_text(encoding='utf-8'), netlobby.PLACEHOLDER)

    def test_an_x4_that_waits_has_no_save_of_a_session_in_its_folder(self):
        game = netlobby.LobbyGame(self.options, self.folder.path / 'x4', self.folder.path / 'view', 1, self.run_dir,
                                  {'views': []}, lambda: None, lambda text: None)
        form = netlobby.Form(self.overlay, self.snapshot, 2)
        for waits, save in ((False, self.snapshot), (True, None)):
            with mock.patch.object(netlobby.game, 'create_view', lambda install, view, leave_out=(): None), \
                    mock.patch.object(netlobby.lobby, 'install_lobby', lambda *a, **k: (self.folder.path / 'ext', [])), \
                    mock.patch.object(netlobby, 'add_placeholders', lambda target: []), \
                    mock.patch.object(game, 'leave_out', lambda form: ()), \
                    mock.patch.object(netlobby.game, 'dlc_ids', lambda view: []), \
                    mock.patch.object(netlobby.profile, 'prepare', side_effect=InterruptedError) as made, \
                    self.assertRaises(InterruptedError):
                game.launch(dataclasses.replace(form, waits=waits))
            self.assertEqual(made.call_args.args[4], save)

    def test_the_config_is_written_before_the_page_hears_session(self):
        game = FakeGame(self.folder.path / 'game')
        game.form = netlobby.Form(self.overlay, self.snapshot, 2)
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        start = netplay.SessionStart(slot=2, clients=2, relay_host='192.168.10.7', port=47000, token='cd' * 16,
                                     arm_at=1800000000, overlay=self.overlay, snapshot=self.snapshot, mode='lan')
        seen = {}

        def monitor(play, run_dir, relay, clients, log):
            seen['config'] = (game.target / 'ui/config.lua').read_text()
            seen['running'] = flow.session_started.is_set()
            seen['ticks'] = play.ticks
            seen['alive_to'], seen['clients'] = play.alive_to, clients
            return {'outcome': 'played'}
        with mock.patch.object(netlobby.session, 'monitor_play', monitor):
            result = netlobby.play_session(self.options, flow, game, start, None, self.run_dir, lambda text: None)
        self.assertTrue(seen['running'])
        # busy is not gone: this PC's launcher says its X4 lives to the relay its gate reports to, as player 2 (session.Alive)
        lane = seen['clients'][0][0]
        self.assertEqual(seen['alive_to'], ('192.168.10.7', 47000, 'cd' * 16, {lane: 2}))
        for part in ('X4LAN_CONFIG.slot = "p2"', 'X4LAN_CONFIG.token = "' + 'cd' * 16 + '"', 'X4LAN_CONFIG.port = 47000',
                     "native_gate_relay_host = '192.168.10.7'", 'native_gate_arm_at = 1800000000', 'session = true'):
            self.assertIn(part, seen['config'])
        self.assertNotIn('native_gate_chat_again', seen['config'])
        self.assertEqual(seen['ticks'], 640 + session.PLAY_TAIL_TICKS)
        self.assertEqual((result['slot'], result['mode']), (2, 'lan'))
        # a round that goes on with a game this PC was in: its chat says the colour its player had (/color)
        flow.config.rejoin = {'role': 'join'}
        with mock.patch.object(netlobby.session, 'monitor_play', monitor):
            netlobby.play_session(self.options, flow, game, start, None, self.run_dir, lambda text: None)
        self.assertIn('X4LAN_CONFIG.native_gate_chat_again = true\n', seen['config'])
        other = netplay.SessionStart(slot=2, clients=2, relay_host='192.168.10.7', port=47000, token='cd' * 16,
                                     arm_at=1800000000, overlay=self.folder.path / 'elsewhere', snapshot=self.snapshot, mode='lan')
        with self.assertRaisesRegex(SystemExit, 'not the one this X4 runs'):
            netlobby.play_session(self.options, flow, game, other, None, self.run_dir, lambda text: None)

    def test_who_is_not_here_goes_into_the_config_and_the_next_round(self):
        """The owner, 30 December: a save of four, two players, then a Resync player 2 does not come back from."""
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))

        def round_of(before, here, stand_in, *log, slot=1):
            game = FakeGame(self.folder.path / f'game{slot}{len(here)}{len(stand_in)}')
            game.form = netlobby.Form(self.overlay, self.snapshot, 4)
            flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                                net=fakes.network(None), log=lambda text: None)
            flow.state.set('loading', ['The game starts: reaching the host...'])   # the page has no list of players by now
            flow.session_info['rejoin'] = info = {'role': 'host', 'off': True}
            start = netplay.SessionStart(slot=slot, clients=4, relay_host='127.0.0.1', port=47000, token='cd' * 16, arm_at=1800000000,
                                         overlay=self.overlay, snapshot=self.snapshot, mode='lan', stand_in=stand_in, here=here)
            self.options.rejoin = before
            seen = {}

            def monitor(play, run_dir, relay, clients, log_to):
                seen['config'] = (game.target / 'ui/config.lua').read_text()
                for line in log:
                    play.client_hook(1, f'[=ERROR=] 9.0 [X4LAN] NATIVE_GATE {line}')
                return {'outcome': 'played'}
            with mock.patch.object(netlobby.session, 'monitor_play', monitor):
                netlobby.play_session(self.options, flow, game, start, None, self.run_dir, lambda text: None)
            named = [line for line in seen['config'].splitlines() if 'not_here' in line]
            return named, info
        named, info = round_of(None, (1, 2), (3, 4), 'SESSION_WATCH slot=p1 active=1 dropped=12 poll=nil at=1')
        self.assertEqual(named, ['X4LAN_CONFIG.native_gate_not_here = {3, 4}'])
        self.assertEqual((info['here'], info['not_here']), ([1, 2], [3, 4]))
        named, info = round_of(info, (1,), (2, 3, 4), 'SESSION_WATCH slot=p1 active=1 dropped=14 poll=nil at=1')
        self.assertEqual(named, ['X4LAN_CONFIG.native_gate_not_here = {3, 4}'])   # player 2 was here: he is named
        self.assertEqual(info['here'], [1])
        self.assertEqual(round_of(info, (1, 2, 3, 4), ())[0], [])
        named, info = round_of(None, (1, 2), (), 'SESSION_WATCH slot=p2 active=1 dropped=12 poll=nil at=1', slot=2)   # player 2's PC
        self.assertEqual((named, info['here']), (['X4LAN_CONFIG.native_gate_not_here = {3, 4}'], [1, 2]))

    def test_a_restarted_game_says_back_in_sync_only_after_its_first_steps_ran_equal(self):
        """24 Dec: a continued game whose start the gate refused (no step ever ran) had 'Back in sync' in its chat."""
        game = FakeGame(self.folder.path / 'game')
        game.form = netlobby.Form(self.overlay, self.snapshot, 2)
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        start = netplay.SessionStart(slot=2, clients=2, relay_host='192.168.10.7', port=47000, token='cd' * 16,
                                     arm_at=1800000000, overlay=self.overlay, snapshot=self.snapshot, mode='lan')
        self.options.rejoin = {'x': 1}
        seen = []

        def monitor(play, run_dir, relay, clients, log):
            for tick in (None, 300, 610):
                if tick:
                    flow.client_line(2, f'[=ERROR=] 9.0 [X4LAN] NATIVE_GATE STATUS_ROWS slot=p2 tick={tick} rows=1')
                seen.append(dict(flow.state.view()[3]['resync']))
            return {'outcome': 'played'}
        with mock.patch.object(netlobby.session, 'monitor_play', monitor):
            netlobby.play_session(self.options, flow, game, start, None, self.run_dir, lambda text: None)
        for resync in seen[:2]:
            self.assertEqual((resync['phase'], resync['text']), ('back', rejoin.TEXT['started_again']))
            self.assertNotIn('in sync', (resync['text'] + resync['news']).lower())
        self.assertEqual((seen[2]['phase'], seen[2]['text']), ('back', 'Back in sync.'))
        self.assertEqual(seen[2]['news'], seen[0]['news'])   # said in the chat already: no second line of it

    def test_a_master_start_arms_the_gate_by_this_pcs_clock(self):
        """armclock: a master game's start with arm_shift 1 (this PC behind the master): the gate's config names the
        master's second less one; the round itself keeps the master's second. Mocked, no X4."""
        game = FakeGame(self.folder.path / 'game')
        game.form = netlobby.Form(self.overlay, self.snapshot, 2)
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        start = netplay.SessionStart(slot=2, clients=2, relay_host='203.0.113.50', port=47200, token='cd' * 16,
                                     arm_at=1800000000, overlay=self.overlay, snapshot=self.snapshot, mode='relay',
                                     arm_shift=1)
        seen = {}

        def monitor(play, run_dir, relay, clients, log):
            seen['config'] = (game.target / 'ui/config.lua').read_text()
            return {'outcome': 'played'}
        with mock.patch.object(netlobby.session, 'monitor_play', monitor):
            netlobby.play_session(self.options, flow, game, start, None, self.run_dir, lambda text: None)
        self.assertIn('native_gate_arm_at = 1799999999', seen['config'])
        self.assertNotIn('native_gate_arm_at = 1800000000', seen['config'])
        self.assertEqual(start.arm_at, 1800000000)

    def test_the_config_waits_for_the_page_of_x4s_first_ui_state(self):
        """Live 3 Dec 2026: an X4 started again for a story session (and a quick joiner's first X4) came up after the
        session's config was in place, so its first UI state had no page: X4's main menu until the load. The config
        is written once X4's log has the page's READY row, at most until a few seconds before the load second."""
        game = FakeGame(self.folder.path / 'game')
        game.form = netlobby.Form(self.overlay, self.snapshot, 2)
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)

        class Running:
            def poll(self):
                return None
        game.proc = Running()
        start = netplay.SessionStart(slot=2, clients=2, relay_host='192.168.10.7', port=47000, token='cd' * 16,
                                     arm_at=int(time.time()) + 60, overlay=self.overlay, snapshot=self.snapshot, mode='lan')
        config = game.target / 'ui/config.lua'
        config.write_text('X4LAN_CONFIG.lobby = {files = {}, show = true}\n')
        seen, lines = {}, []

        def x4_reaches_its_menu():
            time.sleep(0.6)
            seen['before_ready'] = config.read_text()
            with open(game.log_path, 'ab') as f:
                f.write(b'[General] 0.00 Entering startmenu' + NL.encode() + b'[=ERROR=] 2.10 [X4LAN] LOBBY READY files=72' + NL.encode())
        import threading
        writer = threading.Thread(target=x4_reaches_its_menu)
        writer.start()

        def monitor(play, run_dir, relay, clients, log):
            seen['config'] = config.read_text()
            return {'outcome': 'played'}
        with mock.patch.object(netlobby.session, 'monitor_play', monitor):
            netlobby.play_session(self.options, flow, game, start, None, self.run_dir, lines.append)
        writer.join()
        self.assertNotIn('session = true', seen['before_ready'])   # the page's config until X4's menu was there
        self.assertIn('session = true', seen['config'])
        self.assertTrue(any('X4 built its menu (READY)' in line for line in lines), lines)
        # X4 started with the session's config already (its state has no page) or never logs: no wait past the deadline
        self.assertIsNone(netlobby.page_ran(self.folder.path / 'none.log'))
        log = self.folder.path / 'x4.log'
        log.write_bytes(b'x' * (3 << 20) + b'[=ERROR=] 4.58 [X4LAN] LOBBY SESSION_FILES run=72' + NL.encode())
        self.assertEqual(netlobby.page_ran(log), '[X4LAN] LOBBY SESSION_FILES')
        game.log_path = self.folder.path / 'silent.log'
        began = time.time()
        self.assertFalse(netlobby.wait_for_page(game, time.time() + 0.5, lines.append, poll_s=0.1))
        self.assertLess(time.time() - began, 3)
        self.assertIn('no menu of this X4 yet', lines[-1])

        class Exited:
            def poll(self):
                return 1
        game.proc = Exited()
        self.assertFalse(netlobby.wait_for_page(game, time.time() + 60, lines.append, poll_s=0.1))
        game.proc = None   # no X4 of this lane (a test double): nothing to wait for
        self.assertFalse(netlobby.wait_for_page(game, time.time() + 60, lines.append))

    def test_a_player_is_ready_once_its_page_is_up(self):
        """9 Dec: the ready waits for the page (netplay.LOAD_LEAD_S): the READY row of this X4's log, at most wait_s; the
        row of an X4 that started with the session's files, a silent log, an X4 gone: not up (the long wait)."""
        game = FakeGame(self.folder.path / 'game')

        class Running:
            def poll(self):
                return None
        game.proc = Running()
        game.log_path = self.folder.path / 'x4.log'
        game.log_path.write_bytes(b'[General] 0.00 Entering startmenu' + NL.encode())
        lines = []

        def page_comes():
            time.sleep(0.4)
            with open(game.log_path, 'ab') as f:
                f.write(b'[=ERROR=] 2.10 [X4LAN] LOBBY READY files=72' + NL.encode())
        import threading
        writer = threading.Thread(target=page_comes)
        writer.start()
        self.assertTrue(netlobby.page_up(game, 10, lines.append, poll_s=0.1))
        writer.join()
        backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
        backend.game, backend.log = game, lines.append
        self.assertTrue(backend.page_up(0))                       # up already: no wait
        game.log_path.write_bytes(b'[=ERROR=] 4.58 [X4LAN] LOBBY SESSION_FILES run=72' + NL.encode())
        self.assertFalse(netlobby.page_up(game, 10, lines.append, poll_s=0.1))
        game.log_path = self.folder.path / 'silent.log'
        began = time.time()
        self.assertFalse(netlobby.page_up(game, 0.3, lines.append, poll_s=0.1))
        self.assertLess(time.time() - began, 3)
        self.assertIn('the long wait', lines[-1])

        class Cancelled(Exception):
            pass

        def cancel():
            raise Cancelled()
        with self.assertRaises(Cancelled):                        # a cancel ends the wait
            netlobby.page_up(game, 60, lines.append, check=cancel, poll_s=0.1)
        game.proc = None
        self.assertFalse(netlobby.page_up(game, 60, lines.append))

    def test_a_drop_in_slot_closes_this_x4_and_hot_joins_the_running_game(self):
        game = FakeGame(self.folder.path / 'game')
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        start = netplay.SessionStart(slot=2, clients=2, relay_host='203.0.113.50', port=47205, token='ef' * 16,
                                     arm_at=1700000000, overlay=self.overlay, snapshot=self.snapshot, mode='relay', late=True,
                                     over=lambda: 'asked')
        joins = []

        def hot_join(options, log):
            joins.append(options)
            return {'outcome': 'played'}
        for others_running in (False, True):   # True: another player's X4 on this PC (a second window)
            with mock.patch('lockstep.launcher.hotjoin.hot_join', hot_join), \
                    mock.patch.object(netlobby.session, 'x4_running', lambda: others_running):
                result = netlobby.late_join(self.options, flow, game, start, lambda text: None)
            self.assertEqual((result['outcome'], result['late'], result['slot']), ('played', True, 2))
        alone, beside = joins
        self.assertEqual((alone.relay, alone.token, alone.slot, alone.offer_wait), ('203.0.113.50:47205', 'ef' * 16, 2, 780))
        self.assertEqual(alone.overlay, self.overlay.resolve())
        self.assertEqual(alone.over(), 'asked')   # its wait for the relay asks whether the game is still there
        self.assertEqual((alone.same_pc, alone.state), (False, self.options.state))
        self.assertTrue(beside.same_pc)
        self.assertNotEqual(beside.state, self.options.state)   # its own state file beside the other X4's session
        self.assertEqual(game.held, 2)                            # this lane's X4 closed each time
        # the hot join's X4 runs in this lane's multiplayer profile (its window, size and the settings changed in
        # multiplayer: ownsettings STAMP / OVERRIDES), not in slot 2's (a players' report, 0.27.2: "ignoring window
        # settings again ie window size")
        self.assertEqual((alone.profile_id, beside.profile_id), (45850, 45850))
        self.assertTrue(flow.session_started.is_set())

        def refused(options, log):
            raise SystemExit('the relay refused the join: slot_not_absent')
        with mock.patch('lockstep.launcher.hotjoin.hot_join', refused), \
                mock.patch.object(netlobby.session, 'x4_running', lambda: False):
            result = netlobby.late_join(self.options, flow, game, start, lambda text: None)
        self.assertEqual(result['outcome'], 'failed')
        self.assertIn('slot_not_absent', result['ended'])

    def test_the_hosts_resync_takes_a_player_who_joined_late_along(self):
        # 25 Dec: a late join had no Watch: its player stood on the ended page while the host waited for them
        game = FakeGame(self.folder.path / 'game')
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        flow.session_info['rejoin'] = {'role': 'join', 'mode': 'relay', 'slot': 3, 'code': 'ABCDEFGH', 'game_id': 'g1',
                                       'address': '', 'tcp_port': 0, 'tell': lambda word: True}
        start = netplay.SessionStart(slot=3, clients=3, relay_host='203.0.113.50', port=47205, token='ef' * 16,
                                     arm_at=1700000000, overlay=self.overlay, snapshot=self.snapshot, mode='relay', late=True,
                                     over=lambda: False)
        word = rejoin.where_word('ABCDEFGH', 0, [])[2:]
        heard, resync = [], [True]

        def monitor(play, run_dir, relay, clients, log, **more):
            for line in ('[X4LAN] NATIVE_GATE BREAKUP_RNG tick=2123 installed=0', '[X4LAN] NATIVE_GATE BREAKUP_RNG tick=2124 installed=0',
                         *([f'[X4LAN] NATIVE_GATE RESYNC_END_SEEN slot=3 where={word} at=4400'] if resync[0] else [])):
                play.client_hook(3, line)
            play.rejoin.poll()
            return {'outcome': 'played', 'rejoin': play.rejoin.result()} if play.rejoin.over() else {'outcome': 'played'}

        def hot_join(options, log):   # as session.join and join_running make the monitor's options
            self.assertIs(options.rejoin.gone, start.over)
            self.assertIs(options.rejoin.late, True)
            return monitor(netlobby.session.Options(clients=3, overlay=self.overlay, rejoin=options.rejoin,
                                                    client_hook=options.client_hook), None, None, [], log)
        flow.client_line = lambda k, line: heard.append(line)
        for resync[0] in (True, False):
            heard.clear()
            with mock.patch('lockstep.launcher.hotjoin.hot_join', hot_join), \
                    mock.patch.object(netlobby.session, 'x4_running', lambda: False):
                result = netlobby.late_join(self.options, flow, game, start, lambda text: None)
            self.assertEqual(len(heard), 3 if resync[0] else 2)
            again = rejoin.next_round(result, result.get('rejoin_info'))
            self.assertEqual(again, 'JOINCODE|ABCDEFGH' if resync[0] else None)
            self.assertNotIn('tell', result.get('rejoin_info') or {})
        # the Resync before the files are here: the next round waits for the continued game, if the server says it ended
        for over, code in ((True, 'ABCDEFGH'), (False, 'ABCDEFGH'), (True, '')):
            flow.session_info['rejoin']['code'] = code
            with mock.patch('lockstep.launcher.hotjoin.hot_join', side_effect=SystemExit('the game ended while this PC was joining it')), \
                    mock.patch.object(netlobby.session, 'x4_running', lambda: False):
                result = netlobby.late_join(self.options, flow, game, dataclasses.replace(start, over=lambda: over),
                                            lambda text: None)
            again = rejoin.next_round(result, result.get('rejoin_info'))
            self.assertEqual((again, result.get('error')), ('JOINCODE|ABCDEFGH', None) if over and code else (None, True))

    def test_a_refused_join_is_said_in_the_progress_window(self):
        # 24 Dec: the join's files failed the server's check; X4 closed and so did the window, without a word
        from lockstep.launcher import joinfiles, progress
        game = FakeGame(self.folder.path / 'game')
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        start = netplay.SessionStart(slot=2, clients=2, relay_host='203.0.113.50', port=47205, token='ef' * 16,
                                     arm_at=1700000000, overlay=self.overlay, snapshot=self.snapshot, mode='relay', late=True)
        for error, line in (
                (joinfiles.JoinRefused('attk_shape'),
                 'The copy of the running game that was made for you did not pass its check (attk_shape). Join again; if it '
                 'says the same, the host can press Resync to bring you in.'),
                (SystemExit('the relay refused the join: slot_not_absent'),
                 'the drop-in join failed: the relay refused the join: slot_not_absent'),
                (SystemExit('the game ended while this PC was joining it'),
                 'The game ended while you were joining it. If the host starts it again, wait until its lobby is open, then '
                 'join again.')):
            with mock.patch('lockstep.launcher.hotjoin.hot_join', side_effect=error), \
                    mock.patch.object(netlobby.session, 'x4_running', lambda: False):
                result = netlobby.late_join(self.options, flow, game, start, lambda text: None)
            self.assertEqual((result['outcome'], result['error']), ('failed', True))
            feed = progress.Feed(self.folder.path / 'progress.json', log=lambda *_: None, launch=False)
            try:
                feed.begin('join')
                feed.phase('session', ['You are player 2 of 2, joined while it runs.'], {'late': True})
                feed.end(result)
                self.assertEqual((feed.tracker.state, feed.tracker.failure['lines']), ('failed', [line]))
            finally:
                feed.stopped.set()

    def test_a_kept_x4_plays_the_drop_in_join_with_its_next_dll_copy_unless_switched_off(self):
        # sync-4, J2/J3 13 Dec: the join resync's player comes back as a drop-in; its X4 kept from the last round closed
        # (J2), and played in place in the last session's DLL copy without the switch's prepare (J3: 'join pctl refused')
        game = FakeGame(self.folder.path / 'game')
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        start = netplay.SessionStart(slot=2, clients=2, relay_host='203.0.113.50', port=47205, token='ef' * 16,
                                     arm_at=1700000000, overlay=self.overlay, snapshot=self.snapshot, mode='direct', late=True)
        for env, in_place, prepared in (
            ({'X4MP_INPLACE_JOIN': '0'}, False, 0),
            ({'X4MP_ZERO_RESTART': '0'}, False, 0),
            ({'X4MP_INPLACE_JOIN': ''}, True, 1),   # on when nobody says otherwise, since 0.28
            ({'X4MP_ZERO_RESTART': '1'}, True, 1),
            ({'X4MP_INPLACE_JOIN': '1'}, True, 1),
        ):
            game.again, game.held, runs, prepares, extras = True, 0, [], [], []
            game.open = lambda: not game.held
            with mock.patch('lockstep.launcher.hotjoin.hot_join', lambda options, log: runs.append(options.running) or
                            extras.append(options.config_extra) or {'outcome': 'played'}), \
                    mock.patch.object(netlobby, 'InPlaceJoin', lambda lobby_game, flow: 'in-place'), \
                    mock.patch.object(netlobby, 'inplace_prepare', lambda *a: prepares.append(a[2]) or 1), \
                    mock.patch.object(netlobby.session, 'x4_running', lambda: False), \
                    mock.patch.dict(netlobby.os.environ, env, clear=False):
                netlobby.late_join(self.options, flow, game, start, lambda text: None)
            self.assertEqual((runs[0] == 'in-place', len(prepares)), (in_place, prepared), env)
            self.assertIn('native_gate_again = ', extras[-1])   # the joiner's config has the host's in-place switches
            self.assertNotIn('split_sides', extras[-1])

    def test_who_turned_the_automatic_reports_off_sends_no_ships_behind_a_split(self):
        from lockstep.launcher import report
        line = "X4LAN_CONFIG.native_gate_split_sides = 'hear'\n"
        for settings, said in (({'auto': True}, ''), ({'auto': False}, line), ({}, line), (None, ''),
                               ({'auto': False, 'saved_auto': True}, ''),       # a test rig's word is not the player's
                               ({'auto': True, 'saved_auto': False}, line)):
            self.assertEqual(report.sides_line(settings), said, settings)
            self.assertEqual(netlobby.sides_line(mock.Mock(report_settings=settings)), said, settings)
        self.assertEqual(netlobby.sides_line(object()), '')

    def test_play_session_writes_again_foreign_when_reused(self):
        game = FakeGame(self.folder.path / 'game')
        game.form = netlobby.Form(self.overlay, self.snapshot, 2)
        game.again = True
        game.proc = mock.Mock(pid=999, poll=lambda: None)
        kit = netkit.Kit(fakes.release_kit(self.folder.path / 'kit'))
        flow = netplay.Flow(netplay.FlowConfig(kit=kit, release=kit.release), fakes.FakeBackend(self.folder.path / 'work'),
                            net=fakes.network(None), log=lambda text: None)
        start = netplay.SessionStart(slot=1, clients=2, relay_host='127.0.0.1', port=47000, token='cd' * 16,
                                     arm_at=1800000000, overlay=self.overlay, snapshot=self.snapshot, mode='lan')
        seen = {}

        def monitor(play, run_dir, relay, clients, log, **kw):
            seen['config'] = (game.target / 'ui/config.lua').read_text()
            return {'outcome': 'played'}
        with mock.patch.object(netlobby.session, 'monitor_play', monitor), \
                mock.patch.object(netlobby, 'wait_for_page', return_value=True), \
                mock.patch.object(netlobby.profile, 'profile_dir', return_value=self.folder.path):
            netlobby.play_session(self.options, flow, game, start, None, self.run_dir, lambda text: None)
        self.assertIn('X4LAN_CONFIG.native_gate_again_foreign = true', seen['config'])

    def test_a_kept_x4s_drop_in_is_monitored_from_its_new_rows(self):
        # sync-4, J5 14 Dec: the kept X4's log held the last session's 'ended (resync)' row: the drop-in ended at once
        from types import SimpleNamespace
        game = SimpleNamespace(view=None, profile_id=45855, proc=None, lane=1, log_path=self.folder.path / 'x4ls-c1.log')
        game.log_path.write_text('RESYNC_END_SEEN slot=2 where=-\n', encoding='utf-8')
        for again, expected in ((True, game.log_path.stat().st_size), (False, None)):
            game.again = again
            self.assertEqual(netlobby.InPlaceJoin(game, None).log_from, expected)


class CommandLines(unittest.TestCase):
    def run_x4ls(self, argv):
        chosen = []
        with mock.patch.object(netcli, 'run_lobby', lambda options: chosen.append(options) or 0):
            code = x4ls.main(argv)
        return code, chosen[0] if chosen else None

    def test_host_and_join_are_the_lobby_with_its_first_request(self):
        code, options = self.run_x4ls(['host', '--players', '3', '--name', 'Friday|night', '--public', '--no-master',
                                       '--port', '47010', '--show'])
        self.assertEqual(code, 0)
        self.assertEqual((options.request, options.no_master, options.port, options.show), ('HOST|1|3|Fridaynight', True, 47010, True))
        _, options = self.run_x4ls(['join', '--code', 'k7qx-3fna', '--master', 'https://master.example.org/x4mp'])
        self.assertEqual((options.request, options.master), ('JOINCODE|k7qx-3fna', 'https://master.example.org/x4mp'))
        _, options = self.run_x4ls(['join', '--address', '10.20.0.5:47001,100.64.1.2'])
        self.assertEqual(options.request, 'JOINCODE|10.20.0.5:47001,100.64.1.2')
        _, options = self.run_x4ls(['join', '--game-id', 'g1'])
        self.assertEqual(options.request, 'JOINGAME|g1')
        with self.assertRaisesRegex(SystemExit, 'one of --code'):
            self.run_x4ls(['join', '--code', 'K7QX-3FNA', '--game-id', 'g1'])
        with self.assertRaisesRegex(SystemExit, 'needs --overlay'):
            self.run_x4ls(['join', '--relay', '192.0.2.1:47000', '--token', 'ab' * 16, '--slot', '2'])
        with self.assertRaisesRegex(SystemExit, '--players must be'):
            self.run_x4ls(['host', '--players', '9'])
        # the start: in the request, as the page's Start sends it (and the lobby's default start too)
        _, options = self.run_x4ls(['host', '--players', '2', '--base-start', 'x4ep1_gamestart_terran1', '--name', 'Cadets'])
        self.assertEqual((options.request, options.base_start), ('HOST|0|2|Cadets|x4ep1_gamestart_terran1', 'x4ep1_gamestart_terran1'))
        self.assertEqual(netplay.parse_request(options.request).start, 'x4ep1_gamestart_terran1')
        with self.assertRaisesRegex(SystemExit, 'not a gamestart id'):
            self.run_x4ls(['host', '--base-start', 'Terran Cadet'])

    def test_games_lists_the_public_and_the_lan(self):
        master = fakes.FakeMaster()
        master.api_create_game('Friday', True, 'rel-1', 4, 'a' * 64)
        master.api_create_game('Secret', False, 'rel-1', 2, 'a' * 64)
        lan = fakes.FakeLandisco([{'ip': '192.168.10.9', 'candidates': ['192.168.10.9'], 'release': 'rel-2', 'code': '-',
                                   'name': 'Basement', 'tcp_port': 47001, 'players': 1, 'players_max': 2}])
        kit = types.SimpleNamespace(release='rel-1')
        rows = netcli.list_games(kit, 'http://master.example.org:47100', lan=True, net=fakes.network(master, landisco=lan))
        self.assertEqual([(row['where'], row['name'], row['compatible']) for row in rows],
                         [('public', 'Friday', True), ('lan', 'Basement', False)])   # a private game is not listed
        args = types.SimpleNamespace(kit=None, master='http://master.example.org:47100', no_master=False, lan=True, json=True)
        out = io.StringIO()
        with redirect_stdout(out):
            netcli.run_games(args, net=fakes.network(master, landisco=lan))
        self.assertEqual(len(json.loads(out.getvalue())), 2)
        self.assertEqual(netcli.list_games(kit, None, lan=False, net=fakes.network(master)), [])


if __name__ == '__main__':
    unittest.main()


class BackToThePage(unittest.TestCase):
    """--player-closes: Back to the Multiplayer page on a session's ended page (the result's to_page) starts the lobby
    again, without the first request; otherwise one lobby, as before."""

    def test_the_lobby_runs_again_on_the_page_only_when_asked(self):
        seen = []

        def run_once(o, log):
            seen.append((o.request, o.auto, o.page_first))
            return {'outcome': 'played', 'to_page': len(seen) == 1}
        o = lobby.LobbyOptions(kit=Path('kit'), request='HOST|0|2|game', auto='host', page_first=True, close_when_over=True,
                               player_closes=True)
        lines = []
        with mock.patch.object(netlobby, 'run_once', run_once):
            result = netlobby.run(o, lines.append)
        self.assertEqual(seen, [('HOST|0|2|game', 'host', True), ('', '', False)])
        self.assertEqual(result, {'outcome': 'played', 'to_page': False})
        self.assertTrue(any('back to the Multiplayer page' in line for line in lines))
        seen.clear()
        with mock.patch.object(netlobby, 'run_once', run_once):
            netlobby.run(lobby.LobbyOptions(kit=Path('kit'), close_when_over=True), lines.append)
        self.assertEqual(len(seen), 1)   # without --player-closes: no second lobby

    def test_the_option_reaches_the_play_monitor(self):
        start = mock.Mock(overlay=Path('o'), snapshot=Path('s'), clients=2, port=47000)
        with mock.patch.object(netlobby.session, 'play_settings', return_value=(1, 30, 6000)):
            play = netlobby.play_options(lobby.LobbyOptions(close_when_over=True, player_closes=True), start)
        self.assertTrue(play.close_when_over and play.ended_waits)
