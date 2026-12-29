"""host-norestart (18 Dec): Host without X4 closing. The capture by the host's own X4 (X4MP_HOST_SAME_X4), the memory
rule beside it, the restart rows and the mods line before the press. Synthetic tests (temporary folders, fake X4
processes and logs); no X4 runs."""
import json
import os
import sys
import threading
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
from lockstep.launcher import netkit, netlobby, session  # noqa: E402
import netplay_fakes as fakes  # noqa: E402

GIB = 1 << 30


class Alive:
    pid = 4242

    def __init__(self, alive=True):
        self.alive = alive

    def poll(self):
        return None if self.alive else 0


def capture_overlay(root):
    overlay = Path(root) / 'capture-overlay'
    (overlay / 'ui').mkdir(parents=True)
    (overlay / 'md').mkdir()
    (overlay / 'md' / 'x4lan_session_hulls.xml').write_text('<mdscript/>')
    (overlay / 'ui' / 'native_gate_snapshot.lua').write_text('-- capture')
    (overlay / 'ui' / 'config.lua.append').write_text("X4LAN_CONFIG = {enabled = false, native_gate_snapshot = 'capture'}\n")
    (overlay / 'ui.xml.files').write_text('ui/native_gate_snapshot.lua\n')
    return overlay


def page_game(root, overlay=None):
    page = netlobby.LobbyGame.__new__(netlobby.LobbyGame)
    page.lock = threading.RLock()
    page.proc = Alive()
    page.target = Path(root) / 'view' / 'extensions' / 'x4_lan_lab'
    (page.target / 'ui').mkdir(parents=True)
    (page.target / 'ui' / 'config.lua').write_text('X4LAN_CONFIG = {enabled = false}\nX4LAN_CONFIG.lobby = {files = {}}\n')
    page.view = Path(root) / 'view'
    page.start_files = {'ui/config.lua'}
    page.form_files = set()
    page.form, page.files = None, []
    page.story = False
    page.seed = session.SESSION_SEED
    page.mods_key = ''
    page.profile_id = 45863
    page.o = mock.Mock(show=False, preview_pipe=False, single_player_mark=None)
    page.log = lambda text: None
    page.log_name = 'x4ls-c1.log'
    return page


class Handoff(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.addCleanup(self.folder.cleanup)

    def serve(self, answer_of):
        ended = threading.Event()
        self.addCleanup(ended.set)
        folder = self.folder.path / 'handoff'
        thread = threading.Thread(target=netkit.serve_handoff, args=(folder, answer_of, ended, lambda text: None, 0.02),
                                  daemon=True)
        thread.start()
        return folder

    def test_the_host_x4_saves_and_new_session_has_the_save(self):
        made = self.folder.path / 'made.xml.gz'
        made.write_bytes(b'save')
        asked = []

        def answer(request):
            asked.append(request)
            return {'outcome': 'saved', 'save': str(made), 'rows': ['SAVE_WAIT 1']}
        folder = self.serve(answer)
        out = self.folder.path / 'out' / 'session-save.xml.gz'
        rows = []
        outcome = session.capture_handed_off(folder, out, capture_overlay(self.folder.path), 'x4lan_start', 4711, 30,
                                             rows.append, poll_s=0.02)
        self.assertEqual(outcome, 'saved')
        self.assertEqual(out.read_bytes(), b'save')
        self.assertEqual((asked[0]['gamestart'], asked[0]['seed']), ('x4lan_start', 4711))
        self.assertTrue(asked[0]['save_to'].endswith('same-x4-save.xml.gz'))
        self.assertTrue(any(row.startswith('capture client pid') for row in rows))   # netkit's first progress mark
        self.assertIn('capture: SAVE_WAIT 1', rows)

    def test_a_refusal_of_the_host_x4_is_declined_and_a_failure_of_it_is_said(self):
        folder = self.serve(lambda request: (_ for _ in ()).throw(RuntimeError('no')))
        outcome = session.capture_handed_off(folder, self.folder.path / 'o.gz', capture_overlay(self.folder.path), 's',
                                             1, 30, lambda text: None, poll_s=0.02)
        self.assertEqual(outcome, 'declined')

    def test_capture_once_falls_back_to_its_own_x4_when_declined(self):
        with mock.patch.dict(os.environ, {session.CAPTURE_HANDOFF_ENV: str(self.folder.path / 'h')}), \
                mock.patch.object(session, 'capture_handed_off', return_value='declined') as handed, \
                mock.patch.object(session, 'x4_running', return_value=True):
            with self.assertRaises(SystemExit) as stop:   # the way of before: its own checks, its own X4
                session.capture_once(self.folder.path / 'o.gz', 's', None, None, 1, self.folder.path / 'runs',
                                     self.folder.path / 'state', lambda text: None, 1, False,
                                     capture_overlay(self.folder.path), None, None, True)
        handed.assert_called_once()
        self.assertIn('X4 is running', str(stop.exception))


class Memory(unittest.TestCase):
    def test_what_the_page_x4_gives_back_counts(self):
        with mock.patch.dict(os.environ, {netkit.TEST_FREE_ENV: ''}):
            self.assertFalse(netkit.beside_fits(status=lambda: 4 * GIB))
            self.assertTrue(netkit.beside_fits(status=lambda: 4 * GIB, reclaim=2 * GIB))
            self.assertFalse(netkit.beside_fits(status=lambda: 8 * GIB, commit=lambda: 3 * GIB))   # commit decides too
            self.assertTrue(netkit.beside_fits(status=lambda: 8 * GIB, commit=lambda: 9 * GIB))

    def test_the_test_setting_forces_the_low_branch(self):
        rows = []
        with mock.patch.dict(os.environ, {netkit.TEST_FREE_ENV: '5'}):
            self.assertFalse(netkit.beside_fits(status=lambda: 64 * GIB, reclaim=8 * GIB, log=rows.append))
        self.assertIn('(test setting)', rows[0])

    def test_trimmable_keeps_a_floor(self):
        page = page_game(fakes.Folder().path)
        with mock.patch.object(netkit, 'process_memory', return_value={'ws': 3 * GIB, 'private': 4 * GIB}):
            self.assertEqual(page.trimmable(), 2 * GIB)
        page.proc = Alive(False)
        self.assertEqual(page.trimmable(), 0)


class InstallInPlace(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.addCleanup(self.folder.cleanup)
        self.overlay = capture_overlay(self.folder.path)
        self.page = page_game(self.folder.path)

    def test_the_capture_config_then_the_page_back_then_its_files_out(self):
        page = self.page
        self.assertIsNone(page.capture_refusal(self.overlay, session.SESSION_SEED))
        page.capture_install(self.overlay, 'x4lan_start', session.SESSION_SEED)
        config = (page.target / 'ui' / 'config.lua').read_text()
        self.assertIn('X4LAN_CONFIG.x4ls_autostart = "x4lan_start"', config)
        self.assertIn('native_gate_snapshot_menu_after = true', config)
        self.assertIn("'ui/native_gate_snapshot.lua','ui/x4ls_autostart.lua'}, session = true", config)
        self.assertTrue((page.target / netlobby.CAPTURE_AUTOSTART).is_file())
        self.assertTrue((page.target / 'md' / 'x4lan_session_hulls.xml').is_file())
        page.capture_back()
        self.assertNotIn('session = true', (page.target / 'ui' / 'config.lua').read_text())
        page.capture_clear()
        self.assertFalse((page.target / netlobby.CAPTURE_AUTOSTART).exists())
        self.assertFalse((page.target / 'md' / 'x4lan_session_hulls.xml').exists())
        self.assertIsNone(page.form)

    def test_refused_for_a_library_patch_and_other_mods(self):
        (self.overlay / 'libraries').mkdir()
        (self.overlay / 'libraries' / 'wares.xml').write_text('<diff/>')
        self.assertIn('patch path', self.page.capture_refusal(self.overlay, session.SESSION_SEED))
        self.page.start_files.add('libraries/wares.xml')   # a placeholder at the start (add_placeholders): fine
        self.assertIsNone(self.page.capture_refusal(self.overlay, session.SESSION_SEED))
        with mock.patch.object(netlobby.mods, 'key', return_value='a-mod'):
            self.assertIn('mods', self.page.capture_refusal(self.overlay, session.SESSION_SEED))
        with mock.patch.object(self.page, 'dlcs_left_out', return_value=('ego_dlc_mini_01', 'ego_dlc_mini_02')):
            self.assertEqual(self.page.capture_refusal(self.overlay, session.SESSION_SEED),
                             'this X4 runs without Hyperion Pack, Envoy Pack')
        self.page.proc = Alive(False)
        self.assertEqual(self.page.capture_refusal(self.overlay, session.SESSION_SEED), 'no X4 of this lobby runs')

    def test_the_dlcs_this_x4_runs_without(self):
        def dlc(root, *names):
            for name in names:
                (root / 'extensions' / name).mkdir(parents=True, exist_ok=True)
                (root / 'extensions' / name / 'content.xml').write_text(f'<content id="{name}" version="900"/>')
            return root
        page = self.page
        page.install = dlc(self.folder.path / 'installed', 'ego_dlc_split', 'ego_dlc_mini_01')
        page.view = dlc(self.folder.path / 'its-view', 'ego_dlc_split')
        self.assertEqual(page.dlcs_left_out(), ('ego_dlc_mini_01',))   # the last game was made without; or turned on since
        self.assertIn('Hyperion Pack', page.capture_refusal(self.overlay, session.SESSION_SEED))
        dlc(page.view, 'ego_dlc_mini_01')
        self.assertEqual(page.dlcs_left_out(), ())
        self.assertIsNone(page.capture_refusal(self.overlay, session.SESSION_SEED))
        page.view = self.folder.path / 'no-view'
        self.assertEqual(page.dlcs_left_out(), ())


class SameX4Capture(unittest.TestCase):
    def setUp(self):
        self.folder = fakes.Folder()
        self.addCleanup(self.folder.cleanup)
        self.overlay = capture_overlay(self.folder.path)
        self.page = page_game(self.folder.path)
        self.profile = self.folder.path / 'profile'
        (self.profile / 'save').mkdir(parents=True)
        self.log_path = self.profile / 'x4ls-c1.log'
        self.log_path.write_text('Entering startmenu\n')
        backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
        backend.game = self.page
        self.rows = []
        backend.log = self.rows.append
        backend.flow = mock.Mock()
        self.shown = []
        backend.flow.job.show = lambda phase, *lines, **fields: self.shown.append(phase)
        self.backend = backend
        patches = [mock.patch.object(netlobby.profile, 'profile_dir', return_value=self.profile),
                   mock.patch.object(type(self.page), 'log_path', new=mock.PropertyMock(return_value=self.log_path)),
                   mock.patch.object(netlobby.session, 'snapshot_seed', return_value=session.SESSION_SEED)]
        for patch in patches:
            patch.start()
            self.addCleanup(patch.stop)

    def x4_plays(self, rows, after=0.2):
        def play():
            time.sleep(after)
            with self.log_path.open('a') as log:
                for row in rows:
                    log.write(row + '\n')
                    log.flush()
                    if 'SAVED' in row:
                        (self.profile / 'save' / 'save_009.xml.gz').write_bytes(b'tick0')
                        time.sleep(0.3)   # the page's config back, then the start menu
        threading.Thread(target=play, daemon=True).start()

    def test_a_staged_save_in_the_page_profile_is_gone_before_the_capture(self):
        # hn3 live: the page profile held a session's save_009 and the capture's Lua stopped ('snapshot slot occupied')
        slot = self.profile / 'save' / 'save_009.xml.gz'
        slot.write_bytes(b'staged')
        seen = []

        def install(*args):
            seen.append(slot.exists())
            raise RuntimeError('stop here')
        with mock.patch.object(self.page, 'capture_install', side_effect=install), \
                mock.patch.object(self.page, 'capture_back'), mock.patch.object(self.page, 'capture_clear'):
            answer = self.backend.same_x4_capture({'overlay': str(self.overlay), 'gamestart': 'x4lan_start',
                                                   'seed': session.SESSION_SEED}, poll_s=0.05, settle_s=0.01, menu_s=3)
        self.assertEqual(answer['outcome'], 'declined')
        self.assertEqual(seen, [False])

    def test_saved_back_on_the_page_without_a_restart(self):
        self.x4_plays(['[X4LAN] X4LS_AUTOSTART new game x4lan_start', 'NATIVE_SNAPSHOT SAVED slot=save_009',
                       'Entering startmenu'])
        save_to = self.folder.path / 'copy.xml.gz'
        with mock.patch.object(self.page, 'start') as start, \
                mock.patch.dict(os.environ, {netlobby.SAME_X4_KEEP_ENV: '1'}):   # a gate that takes this X4 again
            answer = self.backend.same_x4_capture({'overlay': str(self.overlay), 'gamestart': 'x4lan_start',
                                                   'seed': session.SESSION_SEED, 'save_to': str(save_to)},
                                                  poll_s=0.05, settle_s=0.01, menu_s=3)
        self.assertEqual(answer['outcome'], 'saved')
        self.assertEqual(save_to.read_bytes(), b'tick0')
        start.assert_not_called()
        self.assertEqual(self.shown[:2], ['capture', 'preparing'])
        self.assertFalse(any(row.startswith('host: X4 restart') for row in self.rows))
        self.assertNotIn('session = true', (self.page.target / 'ui' / 'config.lua').read_text())
        self.assertFalse((self.page.target / netlobby.CAPTURE_AUTOSTART).exists())

    def test_without_keep_the_session_restarts_x4_once_and_no_menu_wait(self):
        # hn2 (live): the session's runtime-ID arm is refused in the X4 that made the capture: with the gate DLLs of today
        # (X4MP_HOST_SAME_X4_KEEP off) that X4 starts again for the session: no wait for its start menu first
        self.x4_plays(['[X4LAN] X4LS_AUTOSTART new game x4lan_start', 'NATIVE_SNAPSHOT SAVED slot=save_009'])
        with mock.patch.object(self.page, 'start') as start, \
                mock.patch.object(self.backend, 'capture_menu_wait', create=True) as menu_wait, \
                mock.patch.dict(os.environ, {netlobby.SAME_X4_KEEP_ENV: '0'}):
            answer = self.backend.same_x4_capture({'overlay': str(self.overlay), 'gamestart': 'x4lan_start',
                                                   'seed': session.SESSION_SEED,
                                                   'save_to': str(self.folder.path / 'c.gz')},
                                                  poll_s=0.05, settle_s=0.01, menu_s=3)
            self.assertEqual(answer['outcome'], 'saved')
            menu_wait.assert_not_called()
            start.assert_not_called()   # the restart is the session's (take refused), not the capture's
            self.assertTrue(self.page.foreign)
            self.assertEqual(self.page.refusal(self.overlay, session.SESSION_SEED), netlobby.FOREIGN_UNIVERSE)
        self.assertFalse((self.page.target / netlobby.CAPTURE_AUTOSTART).exists())
        with mock.patch.dict(os.environ, {netlobby.SAME_X4_KEEP_ENV: '1'}):
            self.assertNotEqual(self.page.refusal(self.overlay, session.SESSION_SEED), netlobby.FOREIGN_UNIVERSE)
        self.page.foreign = False   # a new X4 process (LobbyGame.start)
        self.assertNotEqual(self.page.refusal(self.overlay, session.SESSION_SEED), netlobby.FOREIGN_UNIVERSE)

    def test_a_refused_runtime_id_start_makes_the_next_take_a_restart(self):
        # the players' report (0.27.1): an X4 kept open refused its runtime IDs at the game's start; the round ended
        row = ('NATIVE_GATE ERROR [string "native_gate_probe.lua"]:12673: runtime ids refused mode=off '
               'stage=head_past_base head_before=69926')
        why = session.PROBE_REFUSED.search(row).group(1).strip()
        lines = []
        self.assertIsNone(self.page.refusal(self.overlay, session.SESSION_SEED))
        self.assertFalse(netlobby.note_ids_refused(self.page, {'outcome': 'played', 'refused_why': {}}, lines.append))
        self.assertFalse(netlobby.note_ids_refused(self.page, {'refused_why': {'client1': 'other refusal'}}, lines.append))
        self.assertFalse(netlobby.note_ids_refused(self.page, 'timeout', lines.append))
        self.assertFalse(getattr(self.page, 'ids_spent', False))   # a page made before any game: not marked
        self.assertTrue(netlobby.note_ids_refused(self.page, {'refused_why': {'client1': why}}, lines.append))
        self.assertTrue(self.page.ids_spent)
        self.assertEqual(self.page.refusal(self.overlay, session.SESSION_SEED), netlobby.IDS_SPENT)
        self.assertEqual(lines, [f'host: X4 restart next: {netlobby.IDS_SPENT}'])
        self.page.ids_spent = False   # a new X4 process (LobbyGame.start)
        self.assertIsNone(self.page.refusal(self.overlay, session.SESSION_SEED))

    def test_a_kept_x4_that_refused_starts_again_into_the_same_round(self):
        """24 Dec, the test game ib2: a refused player's X4 started again and asked to join the running game, which takes
        nobody (every place was taken at its start): it asked for ever. The others wait at the load, so it comes back there."""
        start = netlobby.netplay.SessionStart(2, 2, '10.0.0.1', 47010, 'a' * 32, 1000, self.overlay, self.overlay, 'direct', arm_shift=3)
        refused, played = {'refused_why': {'client2': 'runtime ids refused mode=off'}}, {'outcome': 'played'}
        for role in ('join', 'host'):                                  # a resync's round: this PC's player or its host
            with self.subTest(role=role):
                did, lines, relay = [], [], object()
                self.page.played, self.page.form = 3, 'the form'
                self.page.start = lambda form: did.append(('start', form, running.is_set()))
                running = netlobby.threading.Event()
                flow = netlobby.SimpleNamespace(session_info={'rejoin': {'role': role}}, session_started=running)

                class Lives:
                    def __init__(self, host, port, token, slots, live):
                        self.live = live
                        did.append((host, port, token, slots, live(1)))

                    def start(self):
                        did.append('alive')
                        return self

                    def stop(self):
                        did.append(('alive ends', self.live(1)))

                    def gone(self, lane):
                        did.append(('gone', lane))

                def play(o, flow, page, again, given, run_dir, log):
                    did.append(('play', again, given))
                    running.set()   # the config is written: from here on the session's own word counts
                    return played

                def over(result):
                    return netlobby.start_over(netlobby.SimpleNamespace(lane=1), flow, self.page, start, relay, self.folder.path, result,
                                               lines.append)

                with mock.patch.object(session, 'Alive', Lives), mock.patch.object(netlobby, 'play_session', play), \
                        mock.patch.object(netlobby, 'page_up', lambda *a: did.append('page')):
                    began = int(time.time())
                    running.set()
                    self.assertIs(over(refused), played)
                    self.assertEqual(did[:-2], [('10.0.0.1', 47010, 'a' * 32, {1: 2}, True), 'alive',
                                                ('start', 'the form', False), 'page'])   # its page hears 'loading'
                    self.assertEqual(did[-1], ('alive ends', False))
                    _, again, given = did[-2]
                    self.assertIs(given, relay)
                    self.assertGreaterEqual(netlobby.netplay.local_arm(again), began + netlobby.PAGE_WAIT_MARGIN_S)
                    self.assertEqual((again.slot, again.port, again.token, again.overlay), (2, 47010, 'a' * 32, self.overlay))
                    # X4 does not start: the others hear it and play on
                    del did[:]
                    self.page.start = mock.Mock(side_effect=SystemExit('no start menu'))
                    self.assertIs(over(refused), refused)
                    self.assertEqual(did[1:], ['alive', ('gone', 1), ('alive ends', True)])
                    # an X4 its player closed, one in its first session, a game that is no resync's: as before
                    del did[:]
                    self.assertEqual(over(dict(refused, exited={'client2': 0}))['exited'], {'client2': 0})
                    self.page.played = 1
                    self.assertIs(over(refused), refused)
                    self.page.played, flow.session_info = 3, {}
                    self.assertIs(over(refused), refused)
                    self.assertEqual(did, [])

    def test_the_page_of_an_x4_started_again_never_hears_session_before_its_config_is_written(self):
        """24 Dec: a page runs the session's config ONCE, at the first 'session' it hears. An X4 that starts again for the
        same round has a new page, and the job's loop said 'session' every second: 'config has no session' for good."""
        from lockstep.launcher import nethost, netjoin
        start = netlobby.netplay.SessionStart(1, 2, '10.0.0.1', 47010, 'a' * 32, 0, self.overlay, self.overlay, 'lan')
        for kind in (netjoin.JoinJob, nethost.HostJob):
            with self.subTest(job=kind.__name__):
                started, over, shown = netlobby.threading.Event(), netlobby.threading.Event(), []
                started.set()
                job = object.__new__(kind)
                job.flow = netlobby.SimpleNamespace(session_over=over, session_started=started, session_info={}, host_inbox=None,
                                                    config=netlobby.SimpleNamespace(rejoin=None), log=lambda *a: None,
                                                    lobby_news=lambda *a: None, check_local_desync=lambda: None)
                job.cancelled, job.command = netlobby.threading.Event(), lambda: None
                job.load_share = lambda *a: netlobby.SimpleNamespace(tick=lambda players: None, host_gone=None)

                def show(phase, *lines, **fields):
                    shown.append((phase, started.is_set()))
                    if len(shown) > 12:   # a loop that never hears of it ends the test
                        over.set()

                def sleep(_):
                    if len(shown) == 2:     # the refused X4 starts again (start_over)
                        started.clear()
                    elif len(shown) == 5:   # the new session's config is written (Flow.session_running)
                        started.set()
                    elif len(shown) == 7:
                        over.set()
                job.show, job.sleep, job.open_the_room = show, sleep, lambda *a: None   # (no waiting room here)
                rows = [netlobby.SimpleNamespace(poll=lambda: None, rows=lambda: [])] if kind is nethost.HostJob else []
                job.in_session(start, {'network': {'mode': 'lan'}, 'players': []}, *rows)
                self.assertEqual(shown, [('session', True)] * 2 + [('loading', False)] * 3 + [('session', True)] * 2)

    def test_the_foreign_line_only_for_the_kept_capture_x4(self):
        # host-norestart-3 + Fix 1A + GitHub #42: native_gate_again_foreign is enabled whenever `again` is true OR
        # (`foreign` is true and capture-keep is explicitly opted in via SAME_X4_KEEP_ENV=1). X4MP_ZERO_RESTART=1 alone
        # does NOT enable same_x4_keep because a fresh-capture NewGame leaves live IDs past the lockstep base.
        game = mock.Mock(foreign=True, again=False)
        self.assertEqual(netlobby.foreign_lines(game, {}), '')
        self.assertEqual(netlobby.foreign_lines(game, {netlobby.SAME_X4_KEEP_ENV: '1'}),
                         'X4LAN_CONFIG.native_gate_again_foreign = true\n')
        self.assertEqual(netlobby.foreign_lines(game, {netlobby.ZERO_RESTART_SWITCH: '1'}), '')
        self.assertEqual(netlobby.foreign_lines(game, {netlobby.SAME_X4_KEEP_ENV: '0'}), '')
        self.assertEqual(netlobby.foreign_lines(game, {netlobby.ZERO_RESTART_SWITCH: '0'}), '')
        game.foreign = False
        self.assertEqual(netlobby.foreign_lines(game, {netlobby.SAME_X4_KEEP_ENV: '1'}), '')
        self.assertEqual(netlobby.foreign_lines(object(), {netlobby.SAME_X4_KEEP_ENV: '1'}), '')
        # Reused X4 (`again=True`): always emits native_gate_again_foreign = true (fail-closed floor rebuild)
        game.again = True
        self.assertEqual(netlobby.foreign_lines(game, {netlobby.ZERO_RESTART_SWITCH: '0'}),
                         'X4LAN_CONFIG.native_gate_again_foreign = true\n')
        game.again = False
        self.assertEqual(netlobby.foreign_lines(game, {}, again=True),
                         'X4LAN_CONFIG.native_gate_again_foreign = true\n')

    def test_a_save_of_another_seed_fails(self):
        self.x4_plays(['X4LS_AUTOSTART new game s', 'NATIVE_SNAPSHOT SAVED slot=save_009', 'Entering startmenu'])
        with mock.patch.object(netlobby.session, 'snapshot_seed', return_value=99):
            answer = self.backend.same_x4_capture({'overlay': str(self.overlay), 'gamestart': 's',
                                                   'seed': session.SESSION_SEED,
                                                   'save_to': str(self.folder.path / 'c.gz')},
                                                  poll_s=0.05, settle_s=0.01, menu_s=3)
        self.assertEqual(answer['outcome'], 'failed')

    def test_no_way_back_to_the_menu_is_a_said_restart(self):
        self.x4_plays(['X4LS_AUTOSTART new game s', 'NATIVE_SNAPSHOT ERROR the fixture'])
        with mock.patch.object(netlobby.session, 'capture_failed', side_effect=lambda text: 'ERROR' in text), \
                mock.patch.object(self.page, 'start') as start:
            self.backend.default_form = lambda: netlobby.Form()
            answer = self.backend.same_x4_capture({'overlay': str(self.overlay), 'gamestart': 's',
                                                   'seed': session.SESSION_SEED,
                                                   'save_to': str(self.folder.path / 'c.gz')},
                                                  poll_s=0.05, settle_s=0.01, menu_s=0.3)
        self.assertEqual(answer['outcome'], 'failed')
        start.assert_called_once()
        self.assertIn('host: X4 restart: this X4 did not come back to its start menu after the capture', self.rows)

    def test_declined_changes_nothing(self):
        with mock.patch.object(netlobby.mods, 'key', return_value='a-mod'):
            answer = self.backend.same_x4_capture({'overlay': str(self.overlay), 'gamestart': 's', 'seed': 1})
        self.assertEqual(answer['outcome'], 'declined')
        self.assertEqual(self.shown, [])
        self.assertNotIn('session = true', (self.page.target / 'ui' / 'config.lua').read_text())

    def test_zero_restart_default_off_and_opt_in(self):
        # Experimental default: X4MP_ZERO_RESTART is ON unless explicitly disabled with X4MP_ZERO_RESTART=0.
        self.assertTrue(netlobby.zero_restart_on({}))
        self.assertTrue(netlobby.same_x4_on({}))
        self.assertFalse(netlobby.same_x4_keep({}))
        self.assertTrue(netlobby.again_join_on({}))
        self.assertFalse(netlobby.zero_restart_on({netlobby.ZERO_RESTART_SWITCH: '0'}))
        self.assertFalse(netlobby.same_x4_on({netlobby.ZERO_RESTART_SWITCH: '0'}))
        self.assertFalse(netlobby.again_join_on({netlobby.AGAIN_JOIN_SWITCH: '0'}))
        opt_in = {netlobby.ZERO_RESTART_SWITCH: '1'}
        self.assertTrue(netlobby.zero_restart_on(opt_in))
        self.assertTrue(netlobby.same_x4_on(opt_in))
        # GitHub #42: X4MP_ZERO_RESTART=1 enables same-X4 capture (no second X4) and in-place resync/join,
        # but never keeps a foreign fresh-capture X4 in place (avoids runtime ids refused again_foreign_used).
        self.assertFalse(netlobby.same_x4_keep(opt_in))
        self.assertTrue(netlobby.same_x4_keep({netlobby.SAME_X4_KEEP_ENV: '1'}))
        self.assertTrue(netlobby.same_x4_keep({netlobby.ZERO_RESTART_SWITCH: '1', netlobby.SAME_X4_KEEP_ENV: '1'}))
        self.assertTrue(netlobby.again_join_on(opt_in))
        self.assertFalse(netlobby.same_x4_on({netlobby.ZERO_RESTART_SWITCH: '1', netlobby.SAME_X4_ENV: '0'}))
        self.assertTrue(netlobby.same_x4_on({netlobby.ZERO_RESTART_SWITCH: '0', netlobby.SAME_X4_ENV: '1'}))

    def test_issue42_zero_restart_restarts_foreign_capture_x4_instead_of_reusing_in_place(self):
        # GitHub #42 regression: even with X4MP_ZERO_RESTART=1 (Experimental default), a fresh-session capture
        # marks the lobby X4 as foreign and refuses in-place take with FOREIGN_UNIVERSE so X4 restarts once cleanly.
        self.x4_plays(['X4LS_AUTOSTART new game custom_creative', 'NATIVE_SNAPSHOT SAVED slot=save_009'])
        out = self.folder.path / 'issue42.gz'
        with mock.patch.dict(os.environ, {netlobby.ZERO_RESTART_SWITCH: '1'}):
            with mock.patch.object(netlobby.session, 'snapshot_seed', return_value=session.SESSION_SEED):
                answer = self.backend.same_x4_capture({'overlay': str(self.overlay), 'gamestart': 'custom_creative',
                                                       'seed': session.SESSION_SEED, 'save_to': str(out)},
                                                      poll_s=0.05, settle_s=0.01, menu_s=0.2)
            self.assertEqual(answer['outcome'], 'saved')
            self.assertTrue(self.page.foreign)
            self.assertEqual(self.page.refusal(self.overlay, session.SESSION_SEED), netlobby.FOREIGN_UNIVERSE)
            self.assertEqual(netlobby.foreign_lines(self.page), '')

    def test_import_start_forwarded_and_cleaned_up_in_same_x4_capture(self):
        xml = '<gamestart id="x4mp_card_1"/>\n'
        self.page.capture_install(self.overlay, 'custom_budgeted', session.SESSION_SEED, import_start=('x4mp_card_1', xml))
        config = (self.page.target / 'ui' / 'config.lua').read_text(encoding='utf-8')
        self.assertIn('X4LAN_CONFIG.x4ls_autostart = "custom_budgeted"', config)
        self.assertIn('X4LAN_CONFIG.x4ls_autostart_import = "x4mp_card_1"', config)
        card_file = self.profile / 'customgamestart' / 'x4mp_card_1.xml'
        self.assertTrue(card_file.is_file())
        self.assertEqual(card_file.read_text(encoding='utf-8'), xml)
        self.page.capture_clear()
        self.assertFalse(card_file.exists())

    def test_a_start_with_the_players_own_building_plans_needs_them_in_this_x4(self):
        plans = '<plans><plan id="player_1" name="A"><entry index="1" macro="m"/></plan></plans>'
        start = ('x4mp_card_1', '<gamestarts/>', plans)
        with self.assertRaises(ValueError):   # X4 read its plans at its start: declined, the capture X4 has them
            self.page.capture_install(self.overlay, 'custom_creative', session.SESSION_SEED, import_start=start)
        self.assertFalse((self.profile / 'customgamestart' / 'x4mp_card_1.xml').exists())
        self.assertNotIn('x4ls_autostart_import', (self.page.target / 'ui' / 'config.lua').read_text(encoding='utf-8'))
        (self.profile / netlobby.profile.STATION_PLANS).write_text(plans.replace('<plans>', '<plans>\n '), encoding='utf-8')
        self.page.capture_install(self.overlay, 'custom_creative', session.SESSION_SEED, import_start=start)
        self.assertTrue((self.profile / 'customgamestart' / 'x4mp_card_1.xml').is_file())

    def test_capture_handed_off_forwards_import_start(self):
        made = self.folder.path / 'made.xml.gz'
        made.write_bytes(b'save')
        asked = []
        ended = threading.Event()
        self.addCleanup(ended.set)
        handoff = self.folder.path / 'handoff_import'
        threading.Thread(
            target=netkit.serve_handoff,
            args=(handoff, lambda req: asked.append(req) or {'outcome': 'saved', 'save': str(made), 'rows': []},
                  ended, lambda text: None, 0.02),
            daemon=True,
        ).start()
        out = self.folder.path / 'out_import' / 'session-save.xml.gz'
        outcome = session.capture_handed_off(handoff, out, self.overlay, 'custom_creative', 4711, 30,
                                             lambda text: None, poll_s=0.02,
                                             import_start=('host_card', '<custom/>'))
        self.assertEqual(outcome, 'saved')
        self.assertEqual(asked[0]['import_start'], ['host_card', '<custom/>'])

    def test_md_diff_patches_fail_closed_after_first_load(self):
        (self.overlay / 'md' / 'unknown_patch.xml').write_text('<diff><add sel="/x"/></diff>\n', encoding='utf-8')
        # Before first load: allowed (g_FileIO+0xc0 hasn't negatively cached md/*.xml yet)
        self.page.played, self.page.foreign = 0, False
        self.assertIsNone(self.page.refusal(self.overlay, session.SESSION_SEED))
        # After first load or capture: unknown md <diff> patch fails closed
        self.page.played = 1
        self.assertIn('md/unknown_patch.xml is a patch path', self.page.refusal(self.overlay, session.SESSION_SEED))
        self.page.played, self.page.foreign = 0, True
        with mock.patch.dict(os.environ, {netlobby.SAME_X4_KEEP_ENV: '1'}):
            self.assertIn('md/unknown_patch.xml is a patch path', self.page.refusal(self.overlay, session.SESSION_SEED))
            # Once present at startup (start_files / placeholders): allowed!
            self.page.start_files.add('md/unknown_patch.xml')
            self.assertIsNone(self.page.refusal(self.overlay, session.SESSION_SEED))

    def test_activate_chosen_mods_at_boot(self):
        install = self.folder.path / 'x4_install'
        mod_dir = install / 'extensions' / 'cool_mod'
        mod_dir.mkdir(parents=True)
        (mod_dir / 'content.xml').write_text('<content id="cool_mod" name="Cool Mod" version="100"/>', encoding='utf-8')
        (mod_dir / 'md').mkdir()
        (mod_dir / 'md' / 'cool.xml').write_text('<mdscript name="Cool"/>', encoding='utf-8')
        logs = []
        with mock.patch.dict(os.environ, {}, clear=False):
            os.environ.pop(netlobby.mods.ENV, None)
            netlobby.mods.no_game()
            with mock.patch.object(netlobby.mods, 'chosen', return_value=['cool_mod']), \
                    mock.patch.object(netlobby.mods, 'default_cache', return_value=netlobby.mods.HashCache(self.folder.path / 'cache.json')):
                rec = netlobby.activate_chosen_mods(install, logs.append)
                self.assertEqual([m['folder'] for m in rec], ['cool_mod'])
                self.assertTrue(netlobby.mods.key())
            os.environ.pop(netlobby.mods.ENV, None)
            # If any chosen mod is missing, do not activate partial mods
            with mock.patch.object(netlobby.mods, 'chosen', return_value=['cool_mod', 'missing_mod']), \
                    mock.patch.object(netlobby.mods, 'default_cache', return_value=netlobby.mods.HashCache(self.folder.path / 'cache2.json')):
                rec2 = netlobby.activate_chosen_mods(install, logs.append)
                self.assertEqual(rec2, [])
                self.assertEqual(netlobby.mods.key(), '')


class ModsLine(unittest.TestCase):
    def test_said_before_the_press_only_when_the_mods_differ(self):
        backend = netlobby.LobbyBackend.__new__(netlobby.LobbyBackend)
        backend.game = page_game(fakes.Folder().path)
        with mock.patch.object(netlobby.mods, 'key', return_value=''):
            self.assertIsNone(backend.mods_changed_line())
        with mock.patch.object(netlobby.mods, 'key', return_value='a-mod'):
            self.assertIn('hosting will restart X4 once', backend.mods_changed_line())
        backend.game.proc = Alive(False)
        with mock.patch.object(netlobby.mods, 'key', return_value='a-mod'):
            self.assertIsNone(backend.mods_changed_line())


if __name__ == '__main__':
    unittest.main()


try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover - the Lua page tests need lupa too
    LuaRuntime = None


@unittest.skipIf(LuaRuntime is None, 'lupa (LuaJIT) not installed')
class SnapshotProfileGuard(unittest.TestCase):
    """hn2 (18 Dec, live): the capture Lua refused the host's own X4 ('snapshot outside disposable profile': it admitted
    profile 45841 only). The guard now admits the page X4's own disposable profile when the launcher's capture config
    says so (native_gate_snapshot_menu_after, test_profile = that profile), and nothing else."""

    def guard(self, cfg, path):
        text = (ROOT / 'tools' / 'dev' / 'native_gate_snapshot.lua').read_text(encoding='utf-8')
        start = text.index('local own=')
        end = text.index("'snapshot outside disposable profile')", start) + len("'snapshot outside disposable profile')")
        lua = LuaRuntime()
        lua.execute(f'cfg = {cfg}; path = "{path}"')
        return lua.eval(f'(pcall(function() {text[start:end]} end))')   # ok only

    def test_the_capture_x4_and_the_page_x4_only(self):
        self.assertTrue(self.guard("{test_profile = '45841'}", 'C:/u/Documents/Egosoft/X4/45841/save'))
        self.assertTrue(self.guard("{test_profile = '45857', native_gate_snapshot_menu_after = true}",
                                   'C:/u/Documents/Egosoft/X4/45857/save'))
        self.assertFalse(self.guard("{test_profile = '45857'}", 'C:/u/Documents/Egosoft/X4/45857/save'))
        self.assertFalse(self.guard("{test_profile = '45857', native_gate_snapshot_menu_after = true}",
                                    'C:/u/Documents/Egosoft/X4/45850/save'))
        self.assertFalse(self.guard("{test_profile = 'own', native_gate_snapshot_menu_after = true}",
                                    'C:/u/Documents/Egosoft/X4/own/save'))
