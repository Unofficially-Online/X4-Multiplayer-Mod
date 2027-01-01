"""netlobby's resync in place (0.26.5.2): the lobby's X4 kept for the next round, the gate DLL copies, the session's
in-place lines, the start-menu step and every fallback to the restart of before. X4 is a fake here; the profile folder is
a temporary one (never a real profile)."""
import os
import sys
import tempfile
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import netkit, netlobby  # noqa: E402


# On by default again (0.26.5.6; 0.26.5.4 / 0.26.5.5: off); these tests are of the path with the switch on, whatever the
# environment of the test run says.
_SWITCH = mock.patch.dict('os.environ', {'X4MP_INPLACE': '1'})


def setUpModule():
    _SWITCH.start()


def tearDownModule():
    _SWITCH.stop()


class DefaultOn(unittest.TestCase):
    def test_on_unless_the_switch_says_0(self):
        for env in ({}, {'X4MP_INPLACE': '1'}, {'X4MP_INPLACE': 'yes'}, {'X4MP_INPLACE': ''}):
            self.assertTrue(netlobby.inplace_on(env), env)
        for env in ({'X4MP_INPLACE': '0'}, {'X4MP_INPLACE': ' 0 '}):
            self.assertFalse(netlobby.inplace_on(env))

    def test_every_pc_names_the_same_switches_whatever_its_own_switch(self):
        for env in ({}, {'X4MP_INPLACE': '0'}):
            with mock.patch.dict('os.environ', env, clear=True):
                text = netlobby.inplace_lines(3)
                for line in (f'native_gate_again = {netlobby.INPLACE_COPIES}', 'native_gate_again_evict = true',
                             'native_gate_again_release_players = true', 'native_gate_inplace_left = 3'):
                    self.assertIn('X4LAN_CONFIG.' + line, text)
                self.assertEqual(netlobby.inplace_lines(0).replace('\n', ' ').count('X4LAN_CONFIG.'), 3)

    def test_the_default_keeps_x4_for_the_next_round(self):
        with tempfile.TemporaryDirectory() as root, mock.patch.dict('os.environ', {}, clear=True), \
                mock.patch.object(netkit, 'available_memory', return_value=16 << 30), \
                mock.patch.object(netkit, 'memory_status', return_value=None):
            game = Game(root)
            with mock.patch.object(netlobby.profile, 'profile_dir', lambda pid: game.profile):
                self.assertEqual(netlobby.inplace_prepare(game, mock.Mock(arm_at=1800000000), False, print), 32)
                self.assertEqual(sorted(p.name for p in (game.target / 'native').glob('x4lan_gate_64_*.dll')),
                                 ['x4lan_gate_64_2.dll', 'x4lan_gate_64_3.dll'])
                self.assertIsNone(netlobby.inplace_refusal(game))
                flow = mock.Mock()
                flow.state.text.return_value = 'return {}\n'

                def menu():   # the probe leaves for X4's start menu when it sees the menu word
                    for _ in range(250):
                        if (game.profile / netlobby.MENU_NOW_FILE).exists():
                            with open(game.log_path, 'a', encoding='utf-8') as f:
                                f.write('AGAIN menu_now\nEntering startmenu\n')
                            break
                        time.sleep(0.02)
                thread = threading.Thread(target=menu)
                thread.start()
                result = {'outcome': 'restart after a desync', 'rejoin': {'role': 'join', 'where': {'code': 'ABCD'}},
                          'rejoin_info': {'mode': 'master', 'code': 'ABCD'}}
                with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                        mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5):
                    self.assertTrue(netlobby.hand_over(Options(), flow, game, result, print))
                thread.join()
                self.assertIs(netlobby.HANDED[0], game)
                netlobby.HANDED[0] = None

    def test_off_makes_no_copies_and_hands_nothing_over(self):
        with tempfile.TemporaryDirectory() as root, mock.patch.dict('os.environ', {'X4MP_INPLACE': '0'}, clear=True):
            game = Game(root)
            with mock.patch.object(netlobby.profile, 'profile_dir', lambda pid: game.profile):
                self.assertEqual(netlobby.inplace_prepare(game, mock.Mock(arm_at=1800000000), False, print), 0)
            self.assertEqual(list((game.target / 'native').glob('x4lan_gate_64_*.dll')), [])
            self.assertNotIn('inplace_left', netlobby.inplace_lines(0))   # left 0: no 'X4 stays open' words
            flow = mock.Mock()
            with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                    mock.patch.object(netlobby, 'to_start_menu') as menu:
                result = {'outcome': 'restart after a desync', 'rejoin': {'role': 'join', 'where': {'code': 'ABCD'}},
                          'rejoin_info': {'mode': 'master', 'code': 'ABCD'}}
                self.assertFalse(netlobby.hand_over(mock.Mock(), flow, game, result, print))
            menu.assert_not_called()
            flow.state.stick.assert_not_called()


class Proc:
    def __init__(self, pid=4242, code=None):
        self.pid, self.code = pid, code

    def poll(self):
        return self.code


class Game:
    """LobbyGame's surface for the in-place steps."""

    def __init__(self, root):
        self.root = Path(root)
        self.target = self.root / 'view' / 'x4_lan_lab'
        for part in ('native', 'ui', 'lobby'):
            (self.target / part).mkdir(parents=True, exist_ok=True)
        (self.target / 'native' / 'x4lan_gate_64.dll').write_bytes(b'MZ' + bytes(100))
        self.profile = self.root / 'profile'
        self.profile.mkdir()
        self.log_path = self.profile / 'x4ls-c1.log'
        self.log_path.write_text('Entering startmenu\nround one\n', encoding='utf-8')
        self.profile_id = 45852
        self.proc = Proc()
        self.lock = threading.RLock()
        self.files = ['ui/native_gate_probe.lua']
        self.generation = 1
        self.played = 0
        self.again = False
        self.log_from = None

    def open(self):
        return self.proc.poll() is None

    def single(self):
        return False


class Options:
    show = True


class InPlace(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.game = Game(self.tmp.name)
        self.lines = []
        patch = mock.patch.object(netlobby.profile, 'profile_dir', lambda pid: self.game.profile)
        patch.start()
        self.addCleanup(patch.stop)
        self.addCleanup(self.tmp.cleanup)
        memory = mock.patch.object(netkit, 'available_memory', return_value=16 << 30)
        memory.start()
        self.addCleanup(memory.stop)
        status = mock.patch.object(netkit, 'memory_status', return_value=None)   # the safety net: its own tests
        status.start()
        self.addCleanup(status.stop)
        netlobby.HANDED[0] = None

    def log(self, text):
        self.lines.append(text)

    def test_every_session_names_the_kits_three_switches(self):
        text = netlobby.inplace_lines(3)
        for line in ('native_gate_again = 32', 'native_gate_again_evict = true', 'native_gate_again_release_players = true',
                     'native_gate_inplace_left = 3'):
            self.assertIn('X4LAN_CONFIG.' + line, text)
        self.assertNotIn('inplace_left', netlobby.inplace_lines(0))
        self.assertIn('native_gate_again = 32', netlobby.inplace_lines(0))   # the same switches on every PC

    def test_the_copies_are_byte_copies_made_once(self):
        self.assertTrue(netlobby.make_copies(self.game.target, self.log, played=1))
        dll = (self.game.target / 'native' / 'x4lan_gate_64.dll').read_bytes()
        # Lazy provisioning: only played+1 (2) and played+2 (3) created upfront, not all 32
        self.assertEqual(sorted(p.name for p in (self.game.target / 'native').glob('x4lan_gate_64_*.dll')),
                         ['x4lan_gate_64_2.dll', 'x4lan_gate_64_3.dll'])
        for n in (2, 3):
            self.assertEqual((self.game.target / 'native' / f'x4lan_gate_64_{n}.dll').read_bytes(), dll)
        self.lines.clear()
        self.assertTrue(netlobby.make_copies(self.game.target, self.log, played=1))
        self.assertEqual(self.lines, [])
        # Next round (played=2) lazily provisions copy 4 only
        self.assertTrue(netlobby.make_copies(self.game.target, self.log, played=2))
        self.assertEqual(sorted(p.name for p in (self.game.target / 'native').glob('x4lan_gate_64_*.dll')),
                         ['x4lan_gate_64_2.dll', 'x4lan_gate_64_3.dll', 'x4lan_gate_64_4.dll'])
        # Cap at 32 (copy 33 is the last one, copy 34 never created)
        self.assertTrue(netlobby.make_copies(self.game.target, self.log, played=32))
        self.assertTrue((self.game.target / 'native' / 'x4lan_gate_64_33.dll').is_file())
        self.assertFalse((self.game.target / 'native' / 'x4lan_gate_64_34.dll').exists())

    def test_a_fresh_x4s_session_counts_and_writes_nothing_in_the_profile(self):
        start = mock.Mock(arm_at=1800000000)
        self.assertEqual(netlobby.inplace_prepare(self.game, start, False, self.log), 32)
        self.assertEqual(self.game.played, 1)
        self.assertFalse((self.game.profile / netlobby.ARM_AGAIN_FILE).exists())
        with mock.patch.dict('os.environ', {netlobby.INPLACE_SWITCH: '0'}):
            self.assertEqual(netlobby.inplace_prepare(self.game, start, False, self.log), 0)

    def test_a_kept_x4s_next_copy_loads_at_the_rounds_second(self):
        self.game.played = 1
        left = netlobby.inplace_prepare(self.game, mock.Mock(arm_at=1800000123), True, self.log)
        self.assertEqual(left, 31)
        self.assertEqual((self.game.profile / netlobby.ARM_AGAIN_FILE).read_text(), '1800000123 4000000000\n')
        self.assertFalse(self.game.again)

    def test_a_kept_x4_of_a_master_resync_arms_by_this_pcs_clock(self):
        # armclock: a master round's start with arm_shift 1 (this PC 1.15 s behind the master): the next copy waits
        # for the master's second by this PC's clock
        self.game.played = 1
        start = mock.Mock(arm_at=1800000123, arm_shift=1)
        netlobby.inplace_prepare(self.game, start, True, self.log)
        self.assertEqual((self.game.profile / netlobby.ARM_AGAIN_FILE).read_text(), '1800000122 4000000000\n')

    def test_the_load_second_is_gone_once_the_continued_game_plays(self):
        # ssg2 (24 Dec): the host left a continued game by X4's own exit; its start menu read the old second and loaded
        # the ended game again, 115 s, until 'relay timeout'
        path = self.game.profile / netlobby.ARM_AGAIN_FILE
        self.game.played = 1
        netlobby.inplace_prepare(self.game, mock.Mock(arm_at=1800000123), True, self.log)
        hook = netlobby.second_used(path, self.log)
        for line in ('[X4LAN] NATIVE_GATE STATUS tick=2125 left over', '[X4LAN] NATIVE_GATE ARMED slot=p1',
                     "[Savegame] Loading saved game 'x', first pass", "[Savegame] Loading saved game 'x', second pass",
                     '[X4LAN] NATIVE_GATE BOOT tick=0 phase=2'):
            hook(1, line)
            self.assertTrue(path.exists(), line)   # the load's own interface still reads it
        hook(1, '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=1 sample=00')
        self.assertFalse(path.exists())
        path.write_text('next round')              # the hook is done: a later round's file is not its business
        hook(1, '[X4LAN] NATIVE_GATE DIGEST_PARTS tick=2 sample=00')
        self.assertTrue(path.exists())

    def menu_reached_later(self):
        def later():
            for _ in range(100):
                if (self.game.profile / netlobby.MENU_NOW_FILE).exists():
                    with open(self.game.log_path, 'a', encoding='utf-8') as f:
                        f.write('AGAIN menu_now\nEntering startmenu\n')
                    return
                time.sleep(0.02)
        thread = threading.Thread(target=later)
        thread.start()
        return thread

    def test_the_start_menu_step(self):
        size = self.game.log_path.stat().st_size
        thread = self.menu_reached_later()
        why = netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01)
        thread.join()
        self.assertIsNone(why)
        self.assertTrue(self.game.again)
        self.assertEqual(self.game.log_from, (1, size))   # the round's old 'Entering startmenu' does not count
        self.assertFalse((self.game.profile / netlobby.MENU_NOW_FILE).exists())
        config = (self.game.target / 'ui' / 'config.lua').read_text()
        self.assertIn('enabled = false', config)
        self.assertNotIn('session = true', config)
        self.assertNotIn("'session'", (self.game.target / 'lobby' / 'state.lua').read_text())
        self.assertEqual(netlobby.log_start(self.game), size)

    def test_the_page_says_what_happens_while_x4_leaves(self):
        # live 13 Dec: two minutes of nothing on the page; now its line every few seconds, the start menu's page after
        seen = []
        def later():
            for _ in range(300):
                try:
                    state = (self.game.target / 'lobby' / 'state.lua').read_text()
                except OSError:   # replaced at this moment (write_atomic)
                    state = ''
                if 'leaving the game for its start menu' in state:
                    seen.append(state)
                    with open(self.game.log_path, 'a', encoding='utf-8') as f:
                        f.write('[X4LAN] NATIVE_GATE AGAIN menu_now cause=resync\nEntering startmenu\n')
                    return
                time.sleep(0.01)
        thread = threading.Thread(target=later)
        thread.start()
        with mock.patch.object(netlobby, 'INPLACE_PAGE_EVERY_S', 0.05):
            why = netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01)
        thread.join()
        self.assertIsNone(why)
        self.assertEqual(len(seen), 1)
        self.assertIn("phase = 'starting'", seen[0])
        self.assertIn("running = true", seen[0])
        self.assertIn('s so far). Then the continued game loads in this X4, which stays open.', seen[0])
        self.assertNotIn("'session'", seen[0])
        self.assertEqual((self.game.target / 'lobby' / 'state.lua').read_text(), netlobby.INPLACE_PAGE_STATE)

    def test_a_ui_reload_that_lost_the_ended_page_ends_the_wait_early(self):
        # live 13 Dec (0.26.5.9): the probe booted again 0.4 s after the end and never read the menu word: 120 s for nothing
        def later():   # the reload's boot row, after the menu word
            for _ in range(200):
                if (self.game.profile / netlobby.MENU_NOW_FILE).exists():
                    with open(self.game.log_path, 'a', encoding='utf-8') as f:
                        f.write('[=ERROR=] 1.0 [X4LAN] NATIVE_GATE DEFAULTS version=1 applied=348\n')
                    return
                time.sleep(0.01)
        thread = threading.Thread(target=later)
        thread.start()
        with mock.patch.object(netlobby, 'INPLACE_RELOAD_GRACE_S', 0.05), mock.patch.object(netlobby, 'INPLACE_STUCK_EVERY_S', 0.01):
            began = time.time()
            why = netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01)
        thread.join()
        self.assertLess(time.time() - began, 2)
        self.assertEqual(why, 'X4 reloaded its interface after the game ended and lost its way to the start menu')
        self.assertFalse((self.game.profile / netlobby.MENU_NOW_FILE).exists())

    def test_leave_stuck(self):
        path, start = self.game.log_path, self.game.log_path.stat().st_size
        self.assertIsNone(netlobby.leave_stuck(path, start, 30))
        self.assertIn('did not start leaving the game within', netlobby.leave_stuck(path, start, netlobby.INPLACE_MENU_ROW_S))
        with open(path, 'a', encoding='utf-8') as f:
            f.write('[X4LAN] NATIVE_GATE DEFAULTS version=1\n')
        self.assertIsNone(netlobby.leave_stuck(path, start, netlobby.INPLACE_RELOAD_GRACE_S - 1))   # its page may come back
        self.assertIn('reloaded its interface', netlobby.leave_stuck(path, start, netlobby.INPLACE_RELOAD_GRACE_S))
        with open(path, 'a', encoding='utf-8') as f:   # the probe's safety net: the ended page back after the reload
            f.write('[X4LAN] NATIVE_GATE SESSION_ENDED_RESUMED slot=p1 cause=resync reason=0 tick=9 why=ui_reload\n')
        self.assertIsNone(netlobby.leave_stuck(path, start, netlobby.INPLACE_RELOAD_GRACE_S))
        with open(path, 'a', encoding='utf-8') as f:   # on its way: the world's teardown can take long
            f.write('[X4LAN] NATIVE_GATE AGAIN menu_now cause=resync\n')
        self.assertIsNone(netlobby.leave_stuck(path, start, netlobby.INPLACE_MENU_ROW_S + 60))

    def test_where_a_stuck_x4_stands_is_written_when_asked(self):
        with mock.patch.object(netlobby.hangstacks, 'take') as take, mock.patch.object(netlobby, 'INPLACE_MENU_ROW_S', 0.02), \
                mock.patch.object(netlobby, 'INPLACE_STUCK_EVERY_S', 0.01):
            with mock.patch.dict(os.environ, {'X4LS_HANG_STACKS': '0'}):
                why = netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01)
            self.assertIn('did not start leaving', why)
            take.assert_not_called()                       # a player's X4: nothing is looked at
            with mock.patch.dict(os.environ, {'X4LS_HANG_STACKS': '1'}):
                self.assertEqual(netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01), why)
                self.assertEqual(take.call_args.args, (self.game.proc.pid,))
                out = Path(take.call_args.kwargs['out'])
                self.assertEqual((out.parent, out.name[:17]), (Path(self.game.log_path).parent, 'hang-stacks-menu-'))
                take.side_effect = OSError('gone')         # not taken: the Resync goes its way all the same
                self.assertEqual(netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01), why)

    def test_no_start_menu_in_time_or_x4_gone_is_said(self):
        self.assertIn('not at its start menu', netlobby.to_start_menu(Options(), self.game, self.log, wait_s=0.05, poll_s=0.01))
        self.assertFalse((self.game.profile / netlobby.MENU_NOW_FILE).exists())
        self.game.proc = Proc(code=1)
        self.assertIn('exited', netlobby.to_start_menu(Options(), self.game, self.log, wait_s=1, poll_s=0.01))

    def test_refusals(self):
        self.game.played = 1
        self.assertEqual(netlobby.inplace_refusal(self.game), 'the gate DLL copies are missing')
        netlobby.make_copies(self.game.target, self.log, played=1)
        self.assertIsNone(netlobby.inplace_refusal(self.game))
        # Only checks next needed copy (played+1): played=5 needs copy 6
        self.game.played = 5
        self.assertEqual(netlobby.inplace_refusal(self.game), 'the gate DLL copies are missing')
        netlobby.make_copies(self.game.target, self.log, played=5)
        self.assertIsNone(netlobby.inplace_refusal(self.game))
        self.game.played = 33
        self.assertIn('all 32 gate DLL copies', netlobby.inplace_refusal(self.game))
        self.game.played = 1
        with mock.patch.object(netkit, 'available_memory', return_value=1 << 30):
            self.assertIn('memory', netlobby.inplace_refusal(self.game))
        with mock.patch.dict('os.environ', {netlobby.INPLACE_SWITCH: '0'}):
            self.assertIn('X4MP_INPLACE=0', netlobby.inplace_refusal(self.game))

    def result(self):
        return {'outcome': 'restart after a desync', 'rejoin': {'role': 'join', 'where': {'code': 'ABCD'}},
                'rejoin_info': {'mode': 'master', 'code': 'ABCD'}}

    def test_the_lost_device_restart_is_off_by_default(self):
        self.assertFalse(netlobby.lost_device_restart_on({}))
        self.assertFalse(netlobby.lost_device_restart_on({netlobby.LOST_DEVICE_RESTART_SWITCH: '0'}))
        self.assertTrue(netlobby.lost_device_restart_on({netlobby.LOST_DEVICE_RESTART_SWITCH: '1'}))
        with mock.patch.dict('os.environ', {}, clear=False):
            os.environ.pop(netlobby.LOST_DEVICE_RESTART_SWITCH, None)
            self.assertFalse(netlobby.lost_device_restart_on())

    def test_a_seen_lost_device_keeps_x4_open_and_is_said_once(self):
        # Default (the owner's word: zero restart resyncs): X4's failed second graphics setup (a lost device it rebuilt
        # with Streamline active) keeps the resync in place; the log says it, the game says it once (the next round's news).
        env = mock.patch.dict('os.environ')
        env.start()
        self.addCleanup(env.stop)
        os.environ.pop(netlobby.LOST_DEVICE_RESTART_SWITCH, None)
        netlobby.make_copies(self.game.target, self.log)
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        watch = netlobby.rejoin.Watch('join', self.tmp.name, 0, log=self.log)
        watch.inplace = True
        watch.client_line(1, '[=ERROR=] 6.67 SLHelper::Implementation::SetVulkanInfo() error: Result::eErrorInvalidIntegration')
        self.assertTrue(watch.result().get('streamline'))
        for _ in range(2):   # two resyncs in place after the lost device
            result = self.result()
            result['rejoin'].update(watch.result(), role='join')
            netlobby.HANDED[0] = None
            thread = self.menu_reached_later()
            with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                    mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5):
                self.assertTrue(netlobby.hand_over(Options(), flow, self.game, result, self.log))   # in place
            thread.join()
            self.assertIs(netlobby.HANDED[0], self.game)
        self.assertEqual(sum(netlobby.LOST_DEVICE_TEXT in line for line in self.lines), 1)   # the log: once
        self.assertEqual(netlobby.lost_device_news(self.game), netlobby.LOST_DEVICE_TEXT)  # the game: once
        self.assertEqual(netlobby.lost_device_news(self.game), '')
        self.assertFalse(any('X4 closes' in line or 'not possible this time' in line for line in self.lines))

    def test_streamline_loaded_keeps_x4_open_and_a_seen_lost_device_restarts_it_with_the_switch(self):
        # Streamline active (sl=1xxx) is no reason to restart (live 13 Dec P3: plain resyncs in place). X4's failed
        # second graphics setup (a lost device it rebuilt) is, with X4MP_LOST_DEVICE_RESTART=1.
        netlobby.make_copies(self.game.target, self.log)
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        switch = mock.patch.dict('os.environ', {netlobby.LOST_DEVICE_RESTART_SWITCH: '1'})
        switch.start()
        self.addCleanup(switch.stop)
        for role, state in (('host', '1000'), ('join', '1110')):
            watch = netlobby.rejoin.Watch(role, self.tmp.name, 0, log=self.log)
            watch.inplace = True
            watch.client_line(1, f'[X4LAN] NATIVE_GATE RENDER_MIDSTEP tick=3 sl={state} tokens=1')
            self.assertTrue(watch.inplace)
            self.assertNotIn('streamline', watch.result())
            result = self.result()
            result['rejoin'].update(watch.result(), role='join')
            netlobby.HANDED[0] = None
            thread = self.menu_reached_later()
            with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                    mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5):
                self.assertTrue(netlobby.hand_over(Options(), flow, self.game, result, self.log))   # in place
            thread.join()
            self.assertIs(netlobby.HANDED[0], self.game)
            watch.client_line(1, '[=ERROR=] 6.67 SLHelper::Implementation::SetVulkanInfo() error: Result::eErrorInvalidIntegration')
            watch.client_line(1, '[=ERROR=] 6.67 SLHelper::Implementation::Shutdown(): Could not shutdown Streamline: Result::eErrorExceptionHandler')
            self.assertTrue(watch.result().get('streamline'))
            result = self.result()
            result['rejoin'].update(watch.result(), role='join')
            netlobby.HANDED[0] = None
            with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                    mock.patch.object(netlobby, 'to_start_menu') as menu, mock.patch.object(netlobby.time, 'sleep'):
                self.assertFalse(netlobby.hand_over(Options(), flow, self.game, result, self.log))   # the restart, said
                menu.assert_not_called()
            self.assertIsNone(netlobby.HANDED[0])
            self.assertIn('graphics device', flow.state.stick.call_args.kwargs['resync']['text'])
        self.assertEqual(sum('a lost device' in line for line in self.lines), 2)   # once per Watch

    def test_the_free_memory_is_judged_at_the_start_menu(self):
        # g9 (18 Dec): under 3 GB free while X4 still held the ended game -> X4 restarted (102 s). Now the check waits
        # for the start menu, where the unloaded game's memory is free again: the resync stays in place.
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        netlobby.make_copies(self.game.target, self.log)
        self.game.played = 1
        asked, menu = [], []
        leave = netlobby.to_start_menu

        def to_menu(*args, **kwargs):
            why = leave(*args, **kwargs)
            menu.append(why is None)
            return why

        def free_now():   # 1 GB while X4 holds its game (never asked now), 6 GB once it is at its start menu
            asked.append(bool(menu))
            return (6 << 30) if menu else (1 << 30)
        clock = iter(range(1000))
        with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5), \
                mock.patch.object(netlobby, 'to_start_menu', side_effect=to_menu), \
                mock.patch.object(netkit, 'available_memory', side_effect=free_now):
            thread = self.menu_reached_later()
            self.assertTrue(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
            thread.join()
        self.assertTrue(asked and all(asked))   # asked only at the menu
        self.assertIs(netlobby.HANDED[0], self.game)
        self.assertFalse(any(netkit.RESTART_MARK in line for line in self.lines))
        # the poll itself, by a fake clock: 1 GB, 1 GB, then 6 GB within the wait -> None, said in the log
        free = iter([1 << 30, 1 << 30, 6 << 30, 6 << 30])
        sleeps = []
        with mock.patch.object(netkit, 'available_memory', side_effect=lambda: next(free)):
            self.assertIsNone(netlobby.free_refusal_at_menu(self.log, wait_s=5, clock=lambda: next(clock),
                                                            sleep=sleeps.append))
        self.assertEqual(len(sleeps), 2)
        self.assertTrue(any('6.0 GB of memory free at the start menu' in line for line in self.lines))
        # still short at the end of the wait: the refusal names the short figure (X4 restarts from its menu)
        with mock.patch.object(netkit, 'available_memory', return_value=1 << 30), \
                mock.patch.object(netkit, 'memory_status', return_value={'commit_available': 20 << 30}):
            ticks = iter([0, 1, 2, 3, 6])
            why = netlobby.free_refusal_at_menu(self.log, wait_s=5, clock=lambda: next(ticks), sleep=lambda s: None)
        self.assertEqual(why, 'memory: 1.0 GB of RAM free, a load in place needs 3 GB (20.0 GB of commit left)')
        self.assertTrue(netlobby.memory_refusal(why))

    def test_the_menu_check_asks_what_a_load_in_place_needs(self):
        # A host round of 19 Dec: 'less than 3 GB of memory free' at the start menu with 15.5 GB of RAM free: the check
        # asked the 6 GB of commit a second capture X4 needs (netkit.beside_fits), on a PC with a 2 GB page file. A load
        # in place needs 3 GB of RAM and 2.7 GB of commit (the safety net's own figures): X4 stays; the row says both.
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        netlobby.make_copies(self.game.target, self.log)
        self.game.played = 1
        gib = 1 << 30
        status = {'total': 32 * gib, 'available': int(15.5 * gib), 'commit_limit': 34 * gib,
                  'commit_available': 4 * gib}
        with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5), \
                mock.patch.object(netlobby, 'FREE_AT_MENU_WAIT_S', 0), \
                mock.patch.object(netkit, 'available_memory', return_value=status['available']), \
                mock.patch.object(netkit, 'memory_status', return_value=status), \
                mock.patch.object(netkit, 'process_memory', return_value={'private': 12 * gib, 'ws': 9 * gib}):
            thread = self.menu_reached_later()
            self.assertTrue(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
            thread.join()
        self.assertIs(netlobby.HANDED[0], self.game)
        self.assertFalse(any(netkit.RESTART_MARK in line for line in self.lines))
        self.assertTrue(any('15.5 GB of memory free at the start menu, 4.0 GB of commit left' in line
                            for line in self.lines), self.lines)

    def test_the_menu_refusal_names_the_short_figure(self):
        gib = 1 << 30
        cases = (((6 * gib, 2 * gib), 'memory: 2.0 GB of commit left, a load in place needs 2.7 GB (6.0 GB of RAM free)'),
                 ((1 * gib, 20 * gib), 'memory: 1.0 GB of RAM free, a load in place needs 3 GB (20.0 GB of commit left)'),
                 ((1 * gib, None), 'memory: 1.0 GB of RAM free, a load in place needs 3 GB'),
                 ((None, 2 * gib), 'memory: 2.0 GB of commit left, a load in place needs 2.7 GB'))
        for (free, left), text in cases:
            self.assertEqual(netlobby.inplace_free_refusal(free, left), text)
            self.assertTrue(netlobby.memory_refusal(text))
        for free, left in ((3 * gib, int(2.7 * gib) + 1), (6 * gib, 4 * gib), (None, None), (16 * gib, None)):
            self.assertIsNone(netlobby.inplace_free_refusal(free, left), (free, left))
        # the same figures where the check is made before the leave (the switch off), and the test setting
        status = {'total': 32 * gib, 'available': 6 * gib, 'commit_limit': 34 * gib, 'commit_available': 4 * gib}
        netlobby.make_copies(self.game.target, self.log)
        with mock.patch.object(netkit, 'available_memory', return_value=6 * gib), \
                mock.patch.object(netkit, 'memory_status', return_value=status), \
                mock.patch.object(netkit, 'process_memory', return_value={'private': 12 * gib, 'ws': 9 * gib}):
            self.assertIsNone(netlobby.inplace_refusal(self.game))
            status['commit_available'] = 2 * gib
            self.assertIn('2.0 GB of commit left', netlobby.inplace_refusal(self.game))
        with mock.patch.dict('os.environ', {netkit.TEST_FREE_ENV: '2'}):
            self.assertEqual(netlobby.inplace_memory_figures(), (2 * gib, None))
        with mock.patch.dict('os.environ', {netkit.TEST_FREE_ENV: '20, 3.5'}):
            self.assertEqual(netlobby.inplace_memory_figures(), (20 * gib, int(3.5 * gib)))
            self.assertTrue(netkit.beside_fits(6))   # the second X4's check knows the first figure alone, as before
        figures = Path(self.tmp.name) / 'free.txt'
        with mock.patch.dict('os.environ', {netkit.TEST_FREE_ENV: f'@{figures}'}):
            self.assertIsNone(netkit.test_free_gib())
            for text, free, left in (('9,4.5', 9, 4.5), ('7', 7, None), ('x,y', None, None)):
                figures.write_text(text, encoding='ascii')
                self.assertEqual((netkit.test_free_gib(), netkit.test_free_gib(commit=True)), (free, left))

    def test_inplace_memory_refusal_waits_for_start_menu_unload(self):
        # Bug A: inplace_memory_refusal must NOT reject before X4 unloads to the start menu when free_after_menu_on()
        # is True. While the ended game is loaded X4 holds 14 GB (too big for 16 GB RAM), but at the start menu it
        # drops to 4 GB -> resync stays in place.
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        netlobby.make_copies(self.game.target, self.log)
        self.game.played = 1
        gib = 1 << 30
        unloaded = []
        leave = netlobby.to_start_menu

        def to_menu(*args, **kwargs):
            why = leave(*args, **kwargs)
            unloaded.append(why is None)
            return why

        def proc_mem(_pid):
            return {'private': (4 if unloaded else 14) * gib, 'ws': 3 * gib}

        def mem_status():
            return {'total': 16 * gib, 'available': (8 if unloaded else 1) * gib,
                    'commit_limit': 24 * gib, 'commit_available': (13 if unloaded else 3) * gib}

        with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5), \
                mock.patch.object(netlobby, 'FREE_AT_MENU_WAIT_S', 0), \
                mock.patch.object(netlobby, 'to_start_menu', side_effect=to_menu), \
                mock.patch.object(netkit, 'available_memory', side_effect=lambda: (8 if unloaded else 1) * gib), \
                mock.patch.object(netkit, 'memory_status', side_effect=mem_status), \
                mock.patch.object(netkit, 'process_memory', side_effect=proc_mem):
            self.assertIsNone(netlobby.inplace_refusal(self.game, free=False))
            thread = self.menu_reached_later()
            self.assertTrue(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
            thread.join()
        self.assertEqual(unloaded, [True])
        self.assertIs(netlobby.HANDED[0], self.game)

    def test_the_free_memory_at_the_menu_refuses_and_x4_restarts(self):
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        netlobby.make_copies(self.game.target, self.log)
        self.game.played = 1
        with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5), \
                mock.patch.object(netlobby, 'FREE_AT_MENU_WAIT_S', 0), \
                mock.patch.object(netkit, 'available_memory', return_value=1 << 30):
            thread = self.menu_reached_later()
            self.assertFalse(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
            thread.join()
        self.assertTrue(any(netkit.RESTART_MARK in line and 'GB of RAM free, a load in place needs 3 GB' in line
                            for line in self.lines))
        self.assertTrue(flow.state.stick.call_args.kwargs['resync']['text'].startswith(netlobby.MEMORY_RESTART_TEXT))

    def a_resync(self, commit_left, free, held=10.3, menu=7.2, peak=None, played=1):
        """hand_over of a resync's round on a PC with these GB; X4 holds `held` with the game and `menu` at its start menu
        (25 Dec, a busy save's second round). Returns whether X4 stays."""
        flow, gib, unloaded = mock.Mock(), 1 << 30, []
        flow.state.text.return_value = 'return {}\n'
        netlobby.make_copies(self.game.target, self.log)
        self.game.played, self.lines[:], self.flow = played, [], flow
        self.game.trim = lambda: self.fail('X4 is told to give back the pages its load needs at once')
        leave = netlobby.to_start_menu

        def to_menu(*args, **kwargs):
            why = leave(*args, **kwargs)
            unloaded.append(why is None)
            return why

        def used(_pid):
            return {'private': int((menu if unloaded else held) * gib), 'ws': 3 * gib, 'peak': int((peak or held) * gib)}

        def status():
            return {'total': 32 * gib, 'available': int(free * gib), 'commit_limit': 40 * gib,
                    'commit_available': int(commit_left * gib)}
        with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5), \
                mock.patch.object(netlobby, 'FREE_AT_MENU_WAIT_S', 0), \
                mock.patch.object(netlobby, 'to_start_menu', side_effect=to_menu), \
                mock.patch.object(netkit, 'available_memory', side_effect=lambda: int(free * gib)), \
                mock.patch.object(netkit, 'memory_status', side_effect=status), \
                mock.patch.object(netkit, 'process_memory', side_effect=used):
            thread = self.menu_reached_later()
            stays = netlobby.hand_over(Options(), flow, self.game, self.result(), self.log)
            thread.join()
        return stays

    def test_a_resync_asks_for_the_memory_its_load_takes(self):
        # 25 Dec, MEASURED: from the start menu a busy save takes 3.1 GB (7.2 -> 10.3) and about 1 GB a round stays for good. The
        # check asked 2.7 GB of commit: a PC with 2.8 passed, and X4 ran out of memory in the load.
        for commit_left, free, short in ((2.8, 20, '2.8 GB of commit left, a load in place needs 5.1 GB'),
                                         (5.0, 20, '5.0 GB of commit left, a load in place needs 5.1 GB'),
                                         (20, 2.9, '2.9 GB of RAM free, a load in place needs 3 GB')):   # read before anything
            self.setUp()
            self.assertFalse(self.a_resync(commit_left, free))
            self.assertTrue(any(netkit.RESTART_MARK in line and short in line for line in self.lines), self.lines)
            self.assertTrue(self.flow.state.stick.call_args.kwargs['resync']['text'].startswith(netlobby.MEMORY_RESTART_TEXT))
        self.setUp()
        self.assertTrue(self.a_resync(5.2, 3.1))   # enough: X4 stays, and the row says all three figures
        self.assertIn('resync in place: 3.1 GB of memory free at the start menu, 5.2 GB of commit left; the load takes about 4.1 GB',
                      self.lines)

    def test_a_small_world_asks_no_less_than_before(self):
        self.assertFalse(self.a_resync(2.6, 20, held=7.4, menu=7.2, peak=7.4))
        self.setUp()
        self.assertTrue(self.a_resync(2.8, 3.1, held=7.4, menu=7.2, peak=7.4))

    def test_an_x4_that_was_at_its_menu_already_is_asked_for_the_most_it_ever_held(self):
        self.assertFalse(self.a_resync(4.5, 20, held=7.2, menu=7.2, peak=10.3))
        self.setUp()   # and Wine, which keeps no such figure: as before
        self.assertTrue(self.a_resync(4.5, 20, held=7.2, menu=7.2, peak=7.2))

    def test_without_the_figures_the_check_is_the_one_of_before(self):
        gib = 1 << 30
        for held, now in ((None, {'private': gib}), ({'private': 9 * gib}, None), ({}, {}), ({'private': 5 * gib}, {'private': 6 * gib})):
            self.assertIsNone(netlobby.inplace_load_bytes(held, now))
        self.assertEqual(netlobby.inplace_load_bytes({'private': 10 * gib}, {'private': 7 * gib}), 4 * gib)
        with mock.patch.object(netkit, 'available_memory', return_value=4 * gib), \
                mock.patch.object(netkit, 'memory_status', return_value=None), \
                mock.patch.object(netkit, 'process_memory', return_value=None):
            self.assertIsNone(netlobby.free_refusal_at_menu(self.log, wait_s=0, pid=1, held={'private': 10 * gib}))
            self.assertIsNone(netlobby.free_refusal_at_menu(self.log, wait_s=0, pid=1))

    def test_the_free_memory_switch_off_keeps_the_check_before_the_leave(self):
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        netlobby.make_copies(self.game.target, self.log)
        self.game.played = 1
        self.assertTrue(netlobby.free_after_menu_on({}))
        self.assertFalse(netlobby.free_after_menu_on({netlobby.FREE_AFTER_MENU_SWITCH: '0'}))
        with mock.patch.dict('os.environ', {netlobby.FREE_AFTER_MENU_SWITCH: '0'}), \
                mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                mock.patch.object(netlobby, 'to_start_menu') as leave, \
                mock.patch.object(netkit, 'available_memory', return_value=1 << 30), \
                mock.patch.object(netlobby.time, 'sleep'):
            self.assertFalse(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
        leave.assert_not_called()   # the old order: refused before X4 leaves its game
        self.assertIsNone(netlobby.inplace_refusal(self.game, free=False))
        with mock.patch.object(netkit, 'available_memory', return_value=1 << 30):
            self.assertIn('GB of RAM free', netlobby.inplace_refusal(self.game))

    def test_hand_over_keeps_x4_or_says_the_restart(self):
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        with mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'):
            self.assertFalse(netlobby.hand_over(Options(), flow, self.game, {'outcome': 'played'}, self.log))
            self.game.played = 1   # no base DLL -> copies cannot be provisioned: immediate restart, said
            dll = self.game.target / 'native' / 'x4lan_gate_64.dll'
            saved_dll = dll.read_bytes()
            dll.unlink()
            with mock.patch.object(netlobby.time, 'sleep'):
                self.assertFalse(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
            dll.write_bytes(saved_dll)
            self.assertTrue(any(netkit.RESTART_MARK in line for line in self.lines))
            self.assertIn('closes this time', flow.state.stick.call_args.kwargs['resync']['text'])
            netlobby.make_copies(self.game.target, self.log)
            thread = self.menu_reached_later()
            with mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5):
                self.assertTrue(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
            thread.join()
            self.assertIs(netlobby.HANDED[0], self.game)
            with mock.patch.object(netlobby, 'to_start_menu', side_effect=OSError('disk')), \
                    mock.patch.object(netlobby.time, 'sleep'):   # any error: the restart of before
                self.assertFalse(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))
        with mock.patch.object(netlobby.rejoin, 'next_round', return_value=None):   # no next round: nothing kept
            self.assertFalse(netlobby.hand_over(Options(), flow, self.game, self.result(), self.log))

    def test_to_page_hands_over_in_place_and_trims_working_set(self):
        # Fix 1B & Fix 1F: Back to the Multiplayer page keeps X4 open via HANDED[0], writes idle TO_PAGE_STATE,
        # trims working set before sampling RAM at start menu, and skips lobby_game.start() in wait_for_start().
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        self.game.played = 1
        order = []
        self.game.trim = lambda: order.append('trim') or True
        self.game.no_game = lambda: order.append('no_game')
        opts = mock.Mock(show=True, player_closes=True)
        result = {'outcome': 'played', 'to_page': True}
        thread = self.menu_reached_later()
        with mock.patch.object(netlobby, 'INPLACE_MENU_WAIT_S', 5), \
                mock.patch.object(netlobby, 'free_refusal_at_menu',
                                  side_effect=lambda *a, **k: order.append('ram_check') or None):
            self.assertTrue(netlobby.hand_over(opts, flow, self.game, result, self.log))
        thread.join()
        self.assertIs(netlobby.HANDED[0], self.game)
        self.assertTrue(self.game.again)
        self.assertEqual(order, ['trim', 'ram_check', 'no_game'])
        self.assertEqual((self.game.target / 'lobby' / 'state.lua').read_text(), netlobby.TO_PAGE_STATE)
        flow.state.stick.assert_not_called()
        # next_round_options preserves inplace log & clears rejoin without starting progress popup
        from lockstep.launcher import lobby as _lobby
        o = _lobby.LobbyOptions(kit=Path('kit'), request='HOST|0|2|g', player_closes=True, rejoin={'x': 1})
        with mock.patch.object(netlobby.progress, 'begin') as begin:
            nxt = netlobby.next_round_options(o, {'outcome': 'played', 'to_page': True, 'inplace': True}, self.log)
        begin.assert_not_called()
        self.assertEqual((nxt.request, nxt.rejoin), ('', None))
        # wait_for_start skips lobby_game.start() when already kept open at start menu with request == ''
        self.game.started_once = True
        self.game.busy = False
        self.game.exited = lambda: False
        self.game.start = mock.Mock(side_effect=AssertionError('must not restart kept X4 on to_page'))
        wait_o = mock.Mock(request='', auto='', page_first=False, lobby_timeout=0.05)
        wait_flow = mock.Mock(take_start=lambda: None, state=mock.Mock(phase='idle'))
        with mock.patch.object(netlobby, 'PUMP_S', 0.01):
            res, start = netlobby.wait_for_start(wait_o, wait_flow, self.game, mock.Mock(single=False), self.log)
        self.assertIsNone(start)
        self.game.start.assert_not_called()

    def test_host_restarts_from_the_saved_round_if_x4_never_acknowledged_the_end(self):
        # A reused X4 has SESSION_ENDED in its log from a prior round. Only the
        # current monitor result can tell whether the menu command can run.
        self.game.played = 2
        netlobby.make_copies(self.game.target, self.log)
        self.game.log_path.write_text('NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0 tick=453\n'
                                      'Entering startmenu\nNATIVE_GATE PLAYER_SAVE saved tick=36936\n')
        result = {'ended': 'restart after a desync', 'session_ended': {},
                  'log_start': len('NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0 tick=453\n'),
                  'rejoin': {'role': 'host', 'save_id': 'test-save', 'tick': 36936,
                             'parts_s': {'told_end': 5, 'relay_end': 35}},
                  'rejoin_info': {'name': 'Flight', 'slot': 1}}
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        with mock.patch.object(netlobby, 'to_start_menu') as menu, mock.patch.object(netlobby.time, 'sleep'), \
                mock.patch.object(netlobby, 'HOST_END_WAIT_S', 0.05):   # this round's row never comes
            self.assertFalse(netlobby.hand_over(Options(), flow, self.game, result, self.log))
            menu.assert_not_called()
        self.assertIsNone(netlobby.HANDED[0])
        self.assertIn('did not confirm the end', flow.state.stick.call_args.kwargs['resync']['text'])
        self.assertEqual(netlobby.rejoin.next_round(result, result['rejoin_info']), 'CONTINUE|0|test-save|Flight|slot=1')
        self.assertFalse((self.game.profile / netlobby.MENU_NOW_FILE).exists())

    def host_result(self, start):
        return {'ended': 'restart after a desync', 'session_ended': {}, 'log_start': start,
                'rejoin': {'role': 'host', 'save_id': 'test-save', 'tick': 1179,
                           'parts_s': {'told_end': 10.3, 'relay_end': 12.3}},
                'rejoin_info': {'name': 'Flight', 'slot': 1}}

    def test_host_whose_end_row_comes_after_its_round_ended_keeps_x4(self):
        # Live 13 Dec (norestart-14, N1): the host's Watch ended at the relay's end; monitor_play's last read had no
        # SESSION_ENDED (nor STOP) yet; X4 wrote both rows seconds later, after its save hold. Before the fix the host
        # restarted X4 ('X4 did not confirm the end of the saved session').
        self.game.played = 1
        netlobby.make_copies(self.game.target, self.log)
        start = self.game.log_path.stat().st_size

        def late():
            time.sleep(0.15)   # after hand_over began: the row arrives late
            with open(self.game.log_path, 'a', encoding='utf-8') as f:
                f.write('[=ERROR=] 59.47 [X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0 tick=1215 text=x\n')
        thread = threading.Thread(target=late)
        thread.start()
        with mock.patch.object(netlobby, 'to_start_menu', return_value=None) as menu, \
                mock.patch.object(netlobby, 'HOST_END_WAIT_S', 5):
            self.assertTrue(netlobby.hand_over(Options(), mock.Mock(), self.game, self.host_result(start), self.log))
        thread.join()
        menu.assert_called_once()
        self.assertIs(netlobby.HANDED[0], self.game)
        self.assertFalse(any(netkit.RESTART_MARK in line for line in self.lines))
        self.assertTrue(any('confirmed the end' in line for line in self.lines))

    def test_host_end_row_written_before_the_rounds_start_does_not_count_and_x4_gone_stops_the_wait(self):
        self.game.played = 1
        netlobby.make_copies(self.game.target, self.log)
        with open(self.game.log_path, 'a', encoding='utf-8') as f:   # the last round's row of a kept X4
            f.write('NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0 tick=453\n')
        start = self.game.log_path.stat().st_size
        self.assertFalse(netlobby.host_end_seen(self.game, start, self.log, wait_s=0.05, poll_s=0.01))
        self.assertTrue(netlobby.host_end_seen(self.game, 0, self.log, wait_s=0.05, poll_s=0.01))
        self.game.proc = Proc(code=1)
        began = time.time()
        self.assertFalse(netlobby.host_end_seen(self.game, start, self.log, wait_s=5, poll_s=0.01))
        self.assertLess(time.time() - began, 1)

    def rows_after_the_menu_word(self, *rows):
        """X4's log gets these rows once the launcher's menu word is there."""
        def later():
            for _ in range(300):
                if (self.game.profile / netlobby.MENU_NOW_FILE).exists():
                    with open(self.game.log_path, 'a', encoding='utf-8') as f:
                        f.write(''.join(f'[=ERROR=] 14.0 [X4LAN] {row}\n' for row in rows))
                    return
                time.sleep(0.01)
        thread = threading.Thread(target=later)
        thread.start()
        self.addCleanup(thread.join)
        return thread

    def test_host_end_seen_and_to_start_menu_accept_mp_menu_at_start_without_stalling(self):
        # Bug B: pressing RESTART from the start menu logs MP_MENU_AT_START (no fresh SESSION_ENDED); neither
        # host_end_seen nor to_start_menu should stall waiting for SESSION_ENDED / a second Entering startmenu.
        # 24 Dec (two players' reports): that start menu is the ended round's interface with its settings; taken as ready
        # it started the continued game with them, and the gate refused it. The page loads itself again there first.
        self.game.played = 1
        netlobby.make_copies(self.game.target, self.log)
        start = self.game.log_path.stat().st_size
        with open(self.game.log_path, 'a', encoding='utf-8') as f:
            f.write('[=ERROR=] 120.0 [X4LAN] MP_MENU_AT_START the game was left: the page offers Back\n')
        began = time.time()
        self.assertTrue(netlobby.host_end_seen(self.game, start, self.log, wait_s=5, poll_s=0.01))
        self.assertLess(time.time() - began, 1)
        thread = self.rows_after_the_menu_word('NATIVE_GATE AGAIN page_reload ok=true', 'LOBBY READY files=76')
        self.assertIsNone(netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01, since=start))
        thread.join()
        self.assertTrue(self.game.again)
        self.assertTrue(any('already at its start menu' in line for line in self.lines), self.lines)
        # the page's own rows count from its load: the ended interface's Restart press is before it
        log = self.game.log_path.read_bytes()
        self.assertEqual(self.game.requests_from, (self.game.generation, log.index(b'READY files=76') + len(b'READY files=')))
        self.assertFalse((self.game.profile / netlobby.MENU_NOW_FILE).exists())

    def test_a_start_menu_that_keeps_the_ended_games_settings_is_never_taken_as_ready(self):
        # unfixed: None at once (the next round's game never ran a step). Without the page X4 starts again: it holds.
        self.game.played = 1
        netlobby.make_copies(self.game.target, self.log)
        start = self.game.log_path.stat().st_size
        with open(self.game.log_path, 'a', encoding='utf-8') as f:   # a page's row of before is not this one's
            f.write('[X4LAN] LOBBY READY files=76\n[X4LAN] MP_MENU_AT_START the game was left: the page offers Back\n')
        with mock.patch.object(netlobby, 'INPLACE_PAGE_AGAIN_S', 0.05):
            why = netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01, since=start)
        self.assertEqual(why, "its start menu still holds the ended game's settings")
        self.assertFalse(self.game.again)
        self.assertFalse((self.game.profile / netlobby.MENU_NOW_FILE).exists())
        flow = mock.Mock()
        flow.state.text.return_value = 'return {}\n'
        with mock.patch.object(netlobby, 'INPLACE_PAGE_AGAIN_S', 0.05), mock.patch.object(netlobby.time, 'sleep'):
            self.assertFalse(netlobby.hand_over(Options(), flow, self.game, self.host_result(start), self.log))
        self.assertTrue(any(netkit.RESTART_MARK in line for line in self.lines), self.lines)

    def test_a_player_at_the_start_menu_who_opened_no_page_is_found_there_too(self):
        # left by X4's own exit, the Multiplayer entry never opened: no MP_MENU_AT_START row, the launcher cannot know;
        # the interface reads the same word (before: 45 s of nothing, then X4 started again)
        self.game.played = 1
        thread = self.rows_after_the_menu_word('NATIVE_GATE AGAIN page_reload ok=true', 'LOBBY READY files=76')
        self.assertIsNone(netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01, since=0))
        thread.join()
        self.assertTrue(self.game.again)

    def test_acknowledged_host_and_joiner_in_transit_can_still_keep_x4(self):
        self.game.played = 1
        netlobby.make_copies(self.game.target, self.log)
        host = {'rejoin': {'role': 'host', 'save_id': 'test-save'}, 'rejoin_info': {'slot': 1},
                'session_ended': {'client1': 'resync'}}
        joiner = dict(self.result(), session_ended={})
        with mock.patch.object(netlobby, 'to_start_menu', return_value=None) as menu:
            for result in (host, joiner):
                with self.subTest(role=result['rejoin']['role']):
                    netlobby.HANDED[0] = None
                    self.assertTrue(netlobby.hand_over(Options(), mock.Mock(), self.game, result, self.log))
                    self.assertIs(netlobby.HANDED[0], self.game)
        self.assertEqual(menu.call_count, 2)

    def test_rounds_pass_the_kept_x4_on_and_close_it_when_no_round_comes(self):
        calls, killed = [], []

        def run_once(o, log, kept=None):
            calls.append(kept)
            if len(calls) == 1:
                netlobby.HANDED[0] = self.game
            return {'outcome': 'played'}
        steps = iter([object(), None])
        with mock.patch.object(netlobby, 'run_once', run_once), \
                mock.patch.object(netlobby, 'next_round_options', lambda o, r, log=print: next(steps)), \
                mock.patch.object(netlobby.session, 'kill', killed.append):
            netlobby.run_rounds(object(), self.log)
        self.assertEqual(calls, [None, self.game])
        self.assertEqual(killed, [])   # the second round took it (and did not hand it on): not killed here
        calls.clear()
        steps = iter([None])

        def run_once_keeps(o, log, kept=None):
            netlobby.HANDED[0] = self.game
            return {'outcome': 'played'}
        with mock.patch.object(netlobby, 'run_once', run_once_keeps), \
                mock.patch.object(netlobby, 'next_round_options', lambda o, r, log=print: next(steps)), \
                mock.patch.object(netlobby.session, 'kill', killed.append):
            netlobby.run_rounds(object(), self.log)
        self.assertEqual(killed, [self.game.proc.pid])

    # 0.26.5.3: live 11 Dec (0.26.5.2) a joiner's THIRD round (its second in place) read the ended round's LEAVE

    def end_round(self, leave_after_menu_word=True):
        """A round of the kept X4 ends for a resync: its page writes LEAVE when its game ends (mp_menu_end), which can be
        after the launcher's menu word (the launcher's round had ended first), then the probe leaves for the start menu."""
        def later():
            for _ in range(200):
                if (self.game.profile / netlobby.MENU_NOW_FILE).exists():
                    with open(self.game.log_path, 'a', encoding='utf-8') as f:
                        if leave_after_menu_word:
                            f.write('[=ERROR=] 9.1 [X4LAN] SESSION_ENDED slot=2 cause=relay\n')
                            f.write('[=ERROR=] 9.1 [X4LAN] LOBBY REQUEST LEAVE\n')
                        f.write('[=ERROR=] 9.9 [X4LAN] NATIVE_GATE AGAIN menu_now cause=resync\nEntering startmenu\n')
                        f.write('[=ERROR=] 1.0 [X4LAN] LOBBY READY\n')
                    return
                time.sleep(0.01)
        thread = threading.Thread(target=later)
        thread.start()
        self.assertIsNone(netlobby.to_start_menu(Options(), self.game, self.log, wait_s=5, poll_s=0.01))
        thread.join()

    def pump_requests(self, page_rows=()):
        """What the next round's Pump hands to the flow from the kept X4's log (page_rows: the player's own clicks)."""
        flow = mock.Mock()
        flow.state.view.return_value = (1, 'joining', [], {})
        flow.state.text.return_value = 'return {}\n'
        self.game.started_at = None
        pump = netlobby.Pump(self.game, flow, None, self.log)
        with mock.patch.object(netlobby, 'PUMP_S', 0.01), mock.patch.object(netlobby.progress, 'request'), \
                mock.patch.object(netlobby.progress, 'phase'):
            pump.start()
            time.sleep(0.15)
            with open(self.game.log_path, 'a', encoding='utf-8') as f:
                for row in page_rows:
                    f.write(f'[=ERROR=] 2.0 [X4LAN] LOBBY REQUEST {row}\n')
            time.sleep(0.15)
            pump.stop()
        return [call.args[0] for call in flow.request.call_args_list], pump

    def test_the_ended_rounds_leave_never_reaches_the_next_round_three_rounds(self):
        netlobby.make_copies(self.game.target, self.log)
        for round_ in (2, 3, 4):   # rounds 2, 3 and 4 in the X4 of round 1
            self.end_round()
            asked, pump = self.pump_requests()
            self.assertEqual(asked, [], f'round {round_}')
            self.assertFalse(pump.left)
            self.assertIsNotNone(netlobby.page_ran(self.game.log_path, start=netlobby.log_start(self.game)))
            netlobby.inplace_prepare(self.game, mock.Mock(arm_at=1800000000 + round_), True, self.log)
            self.assertEqual(self.game.played, round_ - 1)
        self.end_round(leave_after_menu_word=False)
        asked, pump = self.pump_requests(page_rows=('LEAVE',))   # the player's own Leave at the start menu counts
        self.assertEqual(asked, ['LEAVE'])
        self.assertTrue(pump.left)

    def test_a_fresh_x4s_requests_follow_lobby_requests_own_rule(self):
        self.assertIsNone(netlobby.request_start(self.game))
        self.game.requests_from = (0, 99)   # another generation's: not this X4's
        self.assertIsNone(netlobby.request_start(self.game))


class MemorySafetyNet(unittest.TestCase):
    """norestart-14: a load in place that would likely not fit restarts this PC's X4 for the round instead."""
    GIB = 1 << 30

    def status(self, total=16, commit_left=10):
        return {'total': total * self.GIB, 'available': 6 * self.GIB, 'commit_limit': (total + 8) * self.GIB,
                'commit_available': int(commit_left * self.GIB)}

    def test_room_left_keeps_x4(self):
        self.assertIsNone(netlobby.inplace_memory_refusal(1, self.status(), {'private': 9 * self.GIB, 'ws': 5 * self.GIB}))
        self.assertIsNone(netlobby.inplace_memory_refusal(1, self.status(total=32), {'private': 14 * self.GIB}))

    def test_too_little_commit_left(self):
        why = netlobby.inplace_memory_refusal(1, self.status(commit_left=2.5), {'private': 4 * self.GIB})
        self.assertTrue(why.startswith('memory: 2.5 GB of commit left'), why)
        self.assertTrue(netlobby.memory_refusal(why))
        self.assertIsNone(netlobby.inplace_memory_refusal(1, self.status(commit_left=2.8), {'private': 4 * self.GIB}))

    def test_x4_would_outgrow_the_ram(self):
        # 16 GB PC: the measured rc4 X4 (11.6 GB in round 1, +1.6 GB per load) is kept once, then restarted
        self.assertIsNone(netlobby.inplace_memory_refusal(1, self.status(), {'private': int(11.6 * self.GIB)}))
        why = netlobby.inplace_memory_refusal(1, self.status(), {'private': int(13.2 * self.GIB)})
        self.assertIn('X4 holds 13.2 GB, 14.9 GB after another load in place (this PC has 16.0 GB of RAM)', why)
        self.assertTrue(netlobby.memory_refusal(why))

    def test_unknown_figures_try_the_load(self):
        with mock.patch.object(netkit, 'memory_status', return_value=None), \
                mock.patch.object(netkit, 'process_memory', return_value=None):
            self.assertIsNone(netlobby.inplace_memory_refusal(1))
        self.assertIsNone(netlobby.inplace_memory_refusal(1, self.status(), {}))

    def test_real_figures_read_on_windows(self):
        if sys.platform != 'win32':
            self.skipTest('Windows figures')
        status = netkit.memory_status()
        self.assertGreater(status['total'], 0)
        self.assertGreater(status['commit_limit'], status['commit_available'])
        own = netkit.process_memory(os.getpid())
        self.assertGreater(own['private'], 1 << 20)
        self.assertGreater(own['ws'], 1 << 20)
        self.assertIsNone(netkit.process_memory(0))

    def test_the_refusal_restarts_this_pc_only_with_one_plain_line(self):
        with tempfile.TemporaryDirectory() as root:
            game = Game(root)
            netlobby.make_copies(game.target, print)
            game.played = 2
            lines = []
            flow = mock.Mock()
            flow.state.text.return_value = 'return {}\n'
            result = {'outcome': 'restart after a desync', 'rejoin': {'role': 'join', 'where': {'code': 'ABCD'}},
                      'rejoin_info': {'mode': 'master', 'code': 'ABCD'}}
            netlobby.HANDED[0] = None
            with mock.patch.object(netlobby.profile, 'profile_dir', lambda pid: game.profile), \
                    mock.patch.object(netlobby, 'to_start_menu', return_value=None), \
                    mock.patch.object(netlobby, 'FREE_AT_MENU_WAIT_S', 0), \
                    mock.patch.object(netkit, 'available_memory', return_value=6 << 30), \
                    mock.patch.object(netkit, 'memory_status', return_value=self.status()), \
                    mock.patch.object(netkit, 'process_memory', return_value={'private': 14 * self.GIB, 'ws': 9 * self.GIB}), \
                    mock.patch.object(netlobby.rejoin, 'next_round', return_value='JOINCODE|ABCD'), \
                    mock.patch.object(netlobby.time, 'sleep'):
                self.assertTrue(netlobby.memory_refusal(netlobby.inplace_refusal(game)))
                self.assertFalse(netlobby.hand_over(Options(), flow, game, result, lines.append))
            self.assertIsNone(netlobby.HANDED[0])
            self.assertTrue(any(netkit.RESTART_MARK in line and 'memory: X4 holds 14.0 GB' in line for line in lines))
            text = flow.state.stick.call_args.kwargs['resync']['text']
            self.assertTrue(text.startswith(netlobby.MEMORY_RESTART_TEXT), text)
            self.assertNotIn('memory:', text)


class TakeFallsBack(unittest.TestCase):
    """Any failure inside a take is the restart of before, said (never an exception out of take into the join's job)."""

    def fake(self, error):
        lines = []

        def install(overlay, seed):
            raise error
        game = mock.Mock(lock=threading.RLock(), proc=Proc(), target=Path('t'), leave=(), log=lines.append,
                         install_in_place=install, mods_key='',   # started without mods (mods.py), as the game
                         profile_id=45870)   # take_refusal asks this profile's mod options
        game.refusal.return_value = None
        game.leave_out.return_value = ()
        game.take_refusal = lambda form: netlobby.LobbyGame.take_refusal(game, form)
        return game, lines

    def test_any_error_in_the_take_falls_back(self):
        form = mock.Mock(overlay='overlay', snapshot=None)
        form.seed.return_value = 1
        for error in (ValueError('relative'), KeyError('x'), RuntimeError('y')):
            game, lines = self.fake(error)
            self.assertFalse(netlobby.LobbyGame.take(game, form))
            self.assertIn('X4 starts again', lines[-1])
            self.assertIn(type(error).__name__, lines[-1])
            game, lines = self.fake(error)
            self.assertFalse(netlobby.LobbyGame.take_join(game, 'overlay', 2, 47000, 'tok', 2, 'h', 1))
            self.assertIn('the drop-in join starts X4 again', lines[-1])


class Flow:
    """netplay.Flow's surface for wait_for_start: a join job that ends (a LEAVE took it) or brings a start."""

    def __init__(self, job_ends=True):
        self.requests, self.job_ends, self.start = [], job_ends, None
        self.state = mock.Mock(phase='joining')
        self.job = None

    def request(self, text):
        self.requests.append(text)
        job = mock.Mock()
        if len(self.requests) == 1 and self.job_ends:
            job.alive.return_value = False   # the join left (live: the ended round's LEAVE), phase idle
            self.state.phase = 'idle'
        elif len(self.requests) == 1:
            job.alive.return_value = True    # a join that never brings its start
        else:
            job.alive.return_value = True
            self.start = mock.Mock(late=False)
        self.job = job

    def take_start(self):
        start, self.start = self.start, None
        return start


class KeptGame(Game):
    def __init__(self, root):
        super().__init__(root)
        self.again, self.busy, self.started_once, self.stopped = True, False, True, []

    def exited(self):
        return False

    def stop_process(self, why=''):
        self.stopped.append(why)
        self.proc = None

    def start(self, form):
        raise AssertionError('the page is not started while the restarted join runs')


class Guard(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.game = KeptGame(self.tmp.name)
        self.lines = []
        self.o = mock.Mock(request='JOINCODE|10.0.0.1:47311', auto='', page_first=False, lobby_timeout=0, server=None)   # a player's PC

    def wait(self, flow, pump=None, **guard):
        done = {}
        cls = netlobby.InPlaceGuard
        with mock.patch.object(netlobby, 'PUMP_S', 0.01), mock.patch.object(netlobby.progress, 'request'), \
                mock.patch.object(netlobby, 'InPlaceGuard',
                                  lambda *a, **k: cls(*a, **{**k, 'gone_s': guard.get('gone_s', 0.05),
                                                              'wait_s': guard.get('wait_s', 60)})):
            thread = threading.Thread(target=lambda: done.update(r=netlobby.wait_for_start(
                self.o, flow, self.game, mock.Mock(single=False), self.lines.append, pump=pump)), daemon=True)
            thread.start()
            thread.join(guard.get('join_s', 3))
        return done.get('r')

    def test_a_kept_x4s_join_that_ended_without_a_start_falls_back_to_the_restart(self):
        flow = Flow(job_ends=True)
        result = self.wait(flow)
        self.assertIsNotNone(result, 'wait_for_start stood still: the player would stay at Joining the game')
        self.assertIsNotNone(result[1])
        self.assertEqual(flow.requests, [self.o.request, self.o.request])   # asked again: its job starts a new X4
        self.assertEqual(len(self.game.stopped), 1)
        self.assertIsNone(self.game.proc)
        self.assertFalse(self.game.again)
        self.assertTrue(any(netkit.RESTART_MARK in line and 'resync in place' in line for line in self.lines))
        self.assertIn('closes this time', flow.state.stick.call_args.kwargs['resync']['text'])

    def test_no_start_in_time_falls_back_too(self):
        flow = Flow(job_ends=False)
        result = self.wait(flow, wait_s=0.2)
        self.assertIsNotNone(result)
        self.assertEqual(len(flow.requests), 2)
        self.assertTrue(any('no start within' in line for line in self.lines))

    def test_the_players_own_leave_keeps_the_page(self):
        flow = Flow(job_ends=True)
        self.o.lobby_timeout = 0.4   # ends the wait of this test (the page stays for the player)
        self.assertIsNone(self.wait(flow, pump=mock.Mock(left=True))[1])
        self.assertEqual(flow.requests, [self.o.request])
        self.assertEqual(self.game.stopped, [])

    def test_a_fresh_x4s_round_has_no_guard(self):
        self.game.again = False
        flow = Flow(job_ends=True)
        self.o.lobby_timeout = 0.4
        self.assertIsNone(self.wait(flow)[1])
        self.assertEqual(flow.requests, [self.o.request])


if __name__ == '__main__':
    unittest.main()
