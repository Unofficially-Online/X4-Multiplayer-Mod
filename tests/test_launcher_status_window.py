"""The launcher's status window from the X4 Online icon on (progress.py's 'launch' and 'page' waits, the first stage of
helper.pyw --play and second.pyw, its hand-over to x4ls lobby, the stuck texts, the failures in plain words, the
installer's end): synthetic tests with the launcher's real event and error formats. No X4, no window (every feed here
has launch=False), no Steam."""
import dataclasses
import json
import os
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import netlobby, progress, progresswin, steamplay  # noqa: E402


class Clock:
    def __init__(self, now=1000.0):
        self.now = now

    def __call__(self):
        return self.now

    def go(self, seconds, feed=None):
        end = self.now + seconds
        while self.now < end:
            self.now = min(end, self.now + 1.0)
            if feed is not None:
                feed.tick()


class Base(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.folder = Path(self.tmp.name)
        self.clock = Clock()
        self.saved = (progress.FEED, progress.STAGE)
        progress.FEED = progress.STAGE = None
        for name in (progress.ENV_FILE, progress.ENV_WINDOW, progress.ENV_KIND, progress.ENV_T0, progress.ENV_WAIT,
                     progress.ENV_STEP, progress.SWITCH):
            patcher = mock.patch.dict(os.environ, {}, clear=False)
            patcher.start()
            self.addCleanup(patcher.stop)
            os.environ.pop(name, None)

    def tearDown(self):
        progress.FEED, progress.STAGE = self.saved
        self.tmp.cleanup()

    def read(self, path):
        return json.loads(Path(path).read_text(encoding='utf-8'))

    def stage(self):
        return progress.icon_stage(self.folder / 'kit', launch=False, clock=self.clock, environ={})


class LaunchWaitTests(Base):
    def test_the_icon_shows_a_window_state_at_its_first_event(self):
        feed = self.stage()
        snap = self.read(feed.path)
        self.assertEqual((snap['kind'], snap['state'], snap['step'], snap['show']), ('launch', 'active', 'opening', True))
        self.assertEqual(snap['title'], "Starting Silver's Multiplayer Mod")
        self.assertFalse(snap['hide_when_x4'])   # it stays (as the banner) until X4's menu is up
        self.assertEqual([step['label'] for step in snap['steps']],
                         ["Opening Silver's Multiplayer Mod", 'Checking Steam, X4 and the installed files',
                          "Setting up X4's multiplayer profile", 'Starting X4', 'X4 opens its main menu',
                          'The Multiplayer page'])
        self.assertTrue(snap['log'].endswith(f'second-{os.getpid()}.log'))
        self.assertEqual(feed.path.name, f'progress-start-{os.getpid()}.json')

    def test_the_number_of_x4_starts_comes_from_the_step_lists(self):
        self.assertEqual(progress.starts_text('launch'),
                         'X4 starts once now. When you host, continue or join a game, X4 may close and open once more '
                         'to load it.')
        self.assertEqual(progress.starts_text('host'), 'X4 may close and open once more to load the game: that is expected.')
        self.assertEqual(progress.starts_text('restart_host'), 'X4 closes and opens once, straight into the game.')
        self.assertEqual(progress.starts_text('page'), 'X4 opens once more.')
        # a flow without its restart (the "no restarts" design): the text follows its step list
        kinds = {kind: dict(spec) for kind, spec in progress.KINDS.items()}
        for kind in progress.GAME_KINDS:
            kinds[kind]['steps'] = tuple(step for step in kinds[kind]['steps'] if step != 'x4')
        with mock.patch.object(progress, 'KINDS', kinds):
            self.assertEqual(progress.starts_text('launch'), 'X4 starts once now.')
            self.assertEqual(progress.starts_text('host'), '')
        self.assertEqual(progress.count_text(2), 'twice')
        self.assertEqual(progress.count_text(3), '3 times')

    def test_every_step_of_the_launch_from_its_events(self):
        stage = self.stage()
        progress.stage_step(stage, 'checking')
        self.clock.go(4, stage)
        env = stage.child_env(environ={})
        stage.pause()
        before = self.read(stage.path)['fraction']
        self.assertEqual((env[progress.ENV_KIND], env[progress.ENV_STEP]), ('launch', 'checking'))
        # the lobby (another process): the same file, the same wait
        self.clock.go(2)
        feed = progress.feed_for(self.folder / 'state' / 'progress-1.json', log=lambda text: None, launch=False,
                                 log_path=self.folder / 'launcher.log', environ=env)
        feed.clock = self.clock
        self.assertEqual(feed.path, stage.path)
        self.assertEqual(feed.adopted, None)   # (no window pid: launch=False)
        progress.go_on('', environ=env)
        snap = self.read(feed.path)
        self.assertEqual((snap['kind'], snap['step'], snap['wait']), ('launch', 'setup', stage.wait_id))
        self.assertGreaterEqual(snap['fraction'], before)
        self.assertEqual(snap['elapsed'], '6 s')          # counted from the click
        self.assertTrue(snap['log'].endswith('launcher.log'))
        self.assertNotIn(progress.ENV_KIND, env)          # once: a later round is a wait of its own
        progress.event('x4_started', pid=4242)
        self.assertEqual(self.read(feed.path)['step'], 'x4')
        with mock.patch.object(feed, 'window_of', return_value=True):
            feed.tick()
        self.assertEqual(self.read(feed.path)['step'], 'menu')
        progress.event('x4_menu')
        snap = self.read(feed.path)
        self.assertEqual((snap['state'], snap['fraction']), ('done', 1.0))
        # the page's Host later: a wait of its own replaces nothing that runs
        progress.request('HOST|0|2|Friday')
        self.assertEqual(self.read(feed.path)['kind'], 'host')

    def test_a_steam_hand_over_goes_on_from_its_step(self):
        stage = progress.stage(self.folder / 'h.json', 'host', launch=False, clock=self.clock, environ={})
        progress.stage_step(stage, 'x4', 'X4 closed')
        env = stage.child_env(environ={})
        feed = progress.feed_for(self.folder / 'other.json', launch=False, log=lambda text: None, environ=env)
        feed.clock = self.clock
        progress.go_on('HOST|0|2|Friday', environ=env)
        progress.request('HOST|0|2|Friday')
        snap = self.read(stage.path)
        self.assertEqual((snap['kind'], snap['step'], snap['wait']), ('host', 'x4', stage.wait_id))

    def test_back_to_the_page_after_a_game(self):
        results = iter([{'outcome': 'ended', 'to_page': True}, {'outcome': 'closed'}])
        begun = []
        with mock.patch.object(netlobby, 'run_once', side_effect=lambda o, log: next(results)), \
                mock.patch.object(progress, 'begin', side_effect=lambda kind, info=None: begun.append(kind)), \
                mock.patch.object(netlobby.rejoin, 'next_round', return_value=None):
            options = dataclasses.make_dataclass('O', ['player_closes', 'request', 'auto', 'page_first', 'restarted'])
            netlobby.run_rounds(options(True, '', '', False, ''), lambda text: None)
        self.assertEqual(begun, ['page'])


class StuckTests(Base):
    def test_no_event_for_far_too_long_says_what_and_what_to_do(self):
        t = progress.Tracker('launch', clock=self.clock)
        t.enter('x4')
        self.clock.go(30)
        self.assertNotIn('stuck', t.snapshot())
        self.clock.go(31)   # 61 s: STUCK_MIN_S
        snap = t.snapshot()
        self.assertTrue(snap['stuck'])
        self.assertEqual(snap['left'], 'This is taking too long')
        self.assertIn('This is taking too long: the mod is waiting for X4 to start.', snap['note'])
        self.assertIn(progress.STUCK['x4'][1], snap['note'])
        t.enter('menu')   # an event: not stuck any more
        self.assertNotIn('stuck', t.snapshot())

    def test_every_step_that_can_hang_has_its_words_and_waiting_for_players_never_hangs(self):
        for kind, spec in progress.KINDS.items():
            for step in spec['steps']:
                if step in ('players', 'back'):
                    continue
                self.assertIn(step, progress.STUCK, (kind, step))
        t = progress.Tracker('host', clock=self.clock)
        t.enter('players')
        self.clock.go(3600)
        self.assertIsNone(t.stuck())

    def test_a_steps_own_event_resets_the_time(self):
        t = progress.Tracker('host', clock=self.clock)
        t.enter('preparing')
        self.clock.go(300)
        t.floor('preparing', 0.5)
        self.assertIsNone(t.stuck())
        self.clock.go(361)
        self.assertIsNotNone(t.stuck())


class FailureTests(Base):
    def test_errors_in_plain_words(self):
        plain = progress.plain_reason
        self.assertEqual(plain('error\nSteam is not running. Start Steam and log in first.'),
                         'Steam is not running, or you are not signed in to Steam.')
        self.assertEqual(plain('X4 exited (4294967295) before "Entering startmenu" in x4ls-c1.log'),
                         'X4 closed before its main menu came up.')
        self.assertIn('Steam or X4 message', plain('no "Entering startmenu" in x4ls-c1.log after 180 s (a Steam ...)'))
        for text in ('X4 Foundations not found in any Steam library; pass --game', str(steamplay.game.NotFound('none'))):
            said = plain(text)
            self.assertTrue(said.startswith("Silver's Multiplayer Mod could not find X4: Foundations on this PC."), said)
            self.assertIn('Choose the X4 folder', said)
            self.assertNotIn('--game', said)
        old = steamplay.game.refusal('X4.exe', steamplay.game.BUILDS[0])
        self.assertIn('please update X4 in Steam', old)
        self.assertEqual(plain(f'x\nC:\\X4\\X4.exe is not the X4 build that is played (size 5): {old}\n'), old)
        self.assertEqual(plain('lane 1 is in use: its X4 window is still open'), "One of the mod's own X4 windows is still open.")
        self.assertEqual(plain('Traceback (most recent call last):\n  File "x.py", line 1\nValueError: bad'), 'ValueError: bad')
        # a path with "steam" in it is not a Steam problem
        self.assertEqual(plain(r'c:\program files (x86)\steam\steamapps\common\X4 Foundations: access denied'),
                         r'c:\program files (x86)\steam\steamapps\common\X4 Foundations: access denied')

    def test_the_lobby_failing_before_x4_is_up(self):
        stage = self.stage()
        env = stage.child_env(environ={})
        stage.pause()
        feed = progress.feed_for(self.folder / 'x.json', launch=False, log=lambda text: None, environ=env)
        feed.clock = self.clock
        progress.go_on('', environ=env)
        progress.end({'ended': 'X4 exited (1) before "Entering startmenu" in x4ls-c1.log', 'error': True})
        snap = self.read(stage.path)
        self.assertEqual(snap['state'], 'failed')
        self.assertEqual(snap['title'], "Silver's Multiplayer Mod could not start X4.")
        self.assertEqual(snap['failure']['lines'], ['X4 closed before its main menu came up.'])
        self.assertIn('click the "Silver\'s Multiplayer Mod" icon again', snap['failure']['help'][0])
        # the first stage, back after the lobby's end, keeps the lobby's own failure
        self.assertTrue(progress.stage_failed(stage, 'something else', 'output'))
        self.assertEqual(self.read(stage.path)['failure']['lines'], ['X4 closed before its main menu came up.'])

    def test_the_lobby_failing_before_its_feed(self):
        stage = self.stage()
        stage.pause()
        output = 'lobby: kit release ...\nSteam is not running. Start Steam and log in first.'
        progress.stage_failed(stage, progress.plain_reason(output), output, log_path=self.folder / 'second-1.log')
        snap = self.read(stage.path)
        self.assertEqual(snap['state'], 'failed')
        self.assertEqual(snap['failure']['lines'][0], 'Steam is not running, or you are not signed in to Steam.')
        self.assertIn('The last line of the log: Steam is not running.', snap['failure']['lines'][1])
        self.assertTrue(snap['log'].endswith('second-1.log'))
        self.assertEqual(snap['keep_s'], progress.KEEP_UNTIL_CLOSED)   # X4 Online's own start: until the player closes it
        # a game's wait (not the icon's start) keeps its time limit
        feed = progress.Feed(self.folder / 'g.json', log=lambda text: None, launch=False, clock=self.clock)
        feed.begin('host')
        feed.end({'ended': 'the session could not be made', 'error': True})
        self.assertEqual(self.read(feed.path)['keep_s'], progress.FAILED_KEEP_S)

    def test_a_good_end_closes_quietly(self):
        stage = self.stage()
        stage.pause()
        progress.stage_done(stage)
        self.assertEqual(self.read(stage.path)['state'], 'closed')

    def test_a_game_wait_failing_with_an_error_says_so(self):
        feed = progress.Feed(self.folder / 'p.json', log=lambda text: None, launch=False, clock=self.clock)
        feed.begin('host')
        feed.end({'ended': 'the session could not be made', 'error': True})
        self.assertEqual(self.read(feed.path)['state'], 'failed')
        feed.begin('join')
        feed.end({'ended': 'X4 was closed in the menu'})
        self.assertEqual(self.read(feed.path)['state'], 'closed')


class StarterTests(Base):
    """steamplay.second and play: the window instead of message boxes."""

    def kit(self):
        kit = self.folder / 'kit'
        (kit / 'repo' / '.local').mkdir(parents=True)
        return kit

    def run_second(self, doctor=0, lobby=0, output='', environ=None):
        kit = self.kit()
        stage = progress.icon_stage(kit, launch=False, clock=self.clock, environ={})
        calls = []

        def run(command, **kwargs):
            calls.append((command, kwargs))
            if 'doctor' in command:
                return mock.Mock(returncode=doctor, stdout=output if doctor else '', stderr='')
            kwargs['stdout'].write(output)
            return mock.Mock(returncode=lobby)
        told = []
        with mock.patch.object(steamplay.subprocess, 'run', run), \
                mock.patch.object(steamplay, 'say', lambda *a, **k: told.append(a)):
            code = steamplay.second(kit, None)
        return code, stage, calls, told

    def test_the_lobby_gets_the_window_and_the_wait(self):
        code, stage, calls, told = self.run_second()
        self.assertEqual((code, told), (0, []))
        env = calls[1][1]['env']
        self.assertEqual((env[progress.ENV_FILE], env[progress.ENV_KIND], env[progress.ENV_WAIT]),
                         (str(stage.path), 'launch', stage.wait_id))
        self.assertEqual(env[progress.ENV_STEP], 'setup')
        self.assertEqual(self.read(stage.path)['state'], 'closed')   # the lobby ended well (X4 closed)

    def test_a_failed_check_is_shown_in_the_window_not_a_message_box(self):
        code, stage, calls, told = self.run_second(doctor=1, output='Steam is not running. Start Steam and log in first.')
        self.assertEqual((code, told, len(calls)), (1, [], 1))
        snap = self.read(stage.path)
        self.assertEqual((snap['state'], snap['title'], snap['failure']['title']),
                         ('failed', "Silver's Multiplayer Mod could not start X4.", 'X4 cannot be started for multiplayer.'))
        self.assertEqual(snap['failure']['lines'][0], 'Steam is not running, or you are not signed in to Steam.')

    def test_a_report_can_say_why_no_x4_was_started(self):
        """helper.log goes into a report, second-<pid>.log does not (28 Dec)."""
        self.run_second(doctor=1, output='Documents: D\nSteam: it has more rights.\nno X4 started: Steam level=closed')
        log = (self.folder / 'kit' / 'repo' / '.local' / 'helper.log').read_text(encoding='utf-8')
        self.assertIn(': Steam: it has more rights.\n', log)
        self.assertIn(': no X4 started: Steam level=closed\n', log)
        self.assertNotIn('Documents', log)

    def test_a_lobby_that_ended_with_a_problem(self):
        code, stage, calls, told = self.run_second(lobby=1, output='lobby: ...\nSystemExit: the view could not be made')
        self.assertEqual((code, told), (1, []))
        self.assertEqual(self.read(stage.path)['failure']['lines'][0], 'SystemExit: the view could not be made')

    def test_without_the_window_the_message_boxes_stay(self):
        kit = self.kit()
        told = []
        with mock.patch.dict(os.environ, {progress.SWITCH: '0'}), \
                mock.patch.object(steamplay.subprocess, 'run', lambda command, **k: mock.Mock(returncode=1, stdout='x', stderr='')), \
                mock.patch.object(steamplay, 'say', lambda *a, **k: told.append(a)):
            self.assertEqual(steamplay.second(kit, None), 1)
        self.assertEqual(len(told), 1)

    def play(self, kit, x4s=(), locate=None, fits=True, free=True, alive=lambda pid: False, again=None):
        """steamplay.play with every outside thing a stand-in: (exit code, the window's state, second's calls, said)."""
        stage = progress.icon_stage(kit, launch=False, clock=self.clock, environ={})
        told, started, freed = [], [], []
        with mock.patch.object(steamplay, 'say', lambda *a, **k: told.append(a)), \
                mock.patch.object(steamplay, 'installed_shortcut', lambda identity, folders=None: again):
            code = steamplay.play(kit, None, owner=lambda: None, popen=lambda *a, **k: None,
                                  start_second=lambda kit, snapshot: started.append(kit) or 0,
                                  x4s=lambda: list(x4s), locate=locate or (lambda: (self.folder / 'X4', 'steam')),
                                  fits=lambda: fits, free_mutex=lambda pids: freed.append(pids) or free, alive=alive)
        snap = self.read(stage.path)
        return code, snap, started, told, freed

    def lobby_record(self, kit, pids, launcher=None):
        view = self.folder / 'x4ls-lanes' / 'c1'
        state = kit / 'repo' / '.local' / 'x4ls'
        state.mkdir(parents=True, exist_ok=True)
        (state / 'lobby-1.json').write_text(json.dumps({'pids': pids, 'views': [str(view)], 'launcher': launcher}))
        return view

    def test_x4_running_in_the_own_profile_runs_beside_it(self):
        # the player's own X4 (Steam's, its own profile): X4 Online's X4 starts beside it when the PC has the memory
        # and X4's instance mutex is freed in it (as the Steam helper's Host does): no refusal
        own = (77, r'C:\Steam\steamapps\common\X4 Foundations\X4.exe', r'"C:\Steam\...\X4.exe" -skipintro')
        code, snap, started, told, freed = self.play(self.kit(), x4s=[own])
        self.assertEqual((code, len(started), told, freed), (0, 1, [], [[77]]))
        self.assertNotEqual(snap['state'], 'failed')
        self.assertIn('Your own X4 stays open', snap['detail'])

    def test_x4_running_in_the_own_profile_without_the_memory_is_said_truthfully(self):
        own = (77, r'C:\Steam\steamapps\common\X4 Foundations\X4.exe', '"X4.exe"')
        code, snap, started, told, _ = self.play(self.kit(), x4s=[own], fits=False, again=r"C:\d\Silver's Multiplayer Mod.lnk")
        self.assertEqual((code, started, told, snap['state']), (0, [], [], 'failed'))
        self.assertEqual((snap['failure']['title'], snap['failure']['tone']), ('X4 is open.', 'info'))
        self.assertIn('less than 6 GB of memory free for a second X4', snap['failure']['lines'][0])
        self.assertEqual(snap['failure']['help'], ['Close that X4, then press Try again (or click the "Silver\'s Multiplayer Mod" icon again).'])
        self.assertEqual((snap['keep_s'], snap['again']), (0, r"C:\d\Silver's Multiplayer Mod.lnk"))   # stays; Try again = the icon
        self.assertEqual(snap['title'], "Starting Silver's Multiplayer Mod")   # a word for the player, not "this did not work"
        _, snap, started, _, _ = self.play(self.kit2(), x4s=[own], free=False)   # X4 does not let a second one start
        self.assertIn('does not let a second X4 start', snap['failure']['lines'][0])

    def rows(self, kit):
        """What the starts wrote into helper.log, without the time and the process."""
        text = (kit / 'repo' / '.local' / 'helper.log').read_text(encoding='utf-8')
        return [line.split(': ', 1)[1] for line in text.splitlines()]

    def test_every_start_that_ends_without_x4_has_a_row_that_says_so(self):
        """31 Dec: a player's X4 had crashed, and X4 Online did not start again. No row told of any try."""
        own = (77, r'C:\Steam\steamapps\common\X4 Foundations\X4.exe', '"X4.exe"')
        kit = self.kit()
        self.play(kit, x4s=[own], fits=False)
        self.assertEqual(self.rows(kit)[0], 'a start: the X4 Online icon')
        self.assertTrue(self.rows(kit)[-1].startswith('this start ends here: X4 is open on this PC'))
        kit = self.kit2()
        self.lobby_record(kit, [], launcher=4321)
        self.play(kit, alive=lambda pid: pid == 4321)
        self.assertEqual(self.rows(kit)[-1], 'this start ends here: X4 Online is starting X4 already, from an earlier click')

    def test_a_click_beside_the_last_games_report_starts_at_once(self):
        """The lane is free before the report is made (netlobby: finish, then game_over), so a click then finds no record and
        waits for nothing, though that launcher still runs and sends."""
        kit = self.kit()
        slept = []
        with mock.patch.object(steamplay.time, 'sleep', slept.append):
            code, snap, started, told, _ = self.play(kit, alive=lambda pid: True)
        self.assertEqual((code, len(started), told, slept), (0, 1, [], []))
        import inspect

        from lockstep.launcher import netlobby
        ends = inspect.getsource(netlobby.run_once)
        self.assertLess(ends.index('finish(o, lobby_game, run_dir, state_file'), ends.index('game_over(flow, result, run_dir'))
        over = inspect.getsource(netlobby.finish)
        self.assertLess(over.index('state_file.unlink('), over.index('perflog.summarize_report(run_dir, Path(o.runs).parent)',
                                                                   over.index('state_file.unlink(')))

    def test_no_argument_is_a_click_in_a_release_and_the_helper_in_a_playtest_kit(self):
        """The Start menu's "X4 Online" had no argument: it started the helper alone, which runs since the log-in, so a click
        on it did nothing. An entry pinned from there has none still."""
        release, playtest = self.kit(), self.kit2()
        (release / 'release.json').write_text('{}', encoding='utf-8')
        played = []
        with mock.patch.object(steamplay, 'play', lambda kit, snapshot=None, **more: played.append((kit, more)) or 0), \
                mock.patch.object(steamplay, 'redirection_guarded', lambda: False), \
                mock.patch.object(steamplay, 'replace_stale_helper', lambda kit, identity: False), \
                mock.patch.object(steamplay, 'first_instance', lambda pipe: None):   # a helper runs already
            self.assertEqual(steamplay.main(release, argv=[]), 0)
            self.assertEqual([kit for kit, _ in played], [release])
            self.assertIn('Start menu', played[0][1]['by'])
            self.assertEqual(steamplay.main(release, argv=['--quiet']), 0)   # at the log-in: no window, one row
            self.assertEqual(steamplay.main(playtest, argv=[]), 0)
        self.assertEqual(len(played), 1)
        for kit in (release, playtest):
            self.assertEqual(self.rows(kit), ['the helper: one runs already, this one ends'])

    def test_the_helper_started_by_the_installer_starts_once_more_by_its_own_shortcut(self):
        kit = self.kit()
        (kit / 'release.json').write_text('{}', encoding='utf-8')
        alone = kit / 'X4 Online (helper).lnk'
        alone.write_bytes(b'lnk')
        opened = []
        with mock.patch.object(steamplay, 'redirection_guarded', lambda: True), \
                mock.patch.object(steamplay.subprocess, 'Popen', opened.append):
            self.assertEqual(steamplay.main(kit, argv=['--quiet']), 0)
        self.assertEqual(opened, [['explorer.exe', str(alone)]])   # not the Start menu's, which opens X4
        self.assertEqual(steamplay.helper_shortcut(self.kit2(), steamplay.PLAYTEST).name, steamplay.PLAYTEST.title + '.lnk')

    def kit2(self):
        kit = self.folder / 'kit2'
        (kit / 'repo' / '.local').mkdir(parents=True)
        return kit

    def test_x4_onlines_x4_open_already(self):
        kit = self.kit()
        view = self.lobby_record(kit, [78])
        ours = (78, str(view / 'X4.exe'), f'"{view}\\X4.exe" -personalfolderid 45850 -skipintro')
        code, snap, started, _, _ = self.play(kit, x4s=[ours])
        self.assertEqual((code, started), (0, []))
        self.assertEqual(snap['failure']['title'], "Silver's Multiplayer Mod is already open.")
        self.assertIn('look for X4 on the taskbar', snap['failure']['lines'][0])
        self.assertEqual(snap['keep_s'], progress.KEEP_UNTIL_CLOSED)   # 9 Dec: it closed itself after 10 s, unread
        # an X4 that has just crashed stands there for some seconds more: Try again, and the window says when
        self.assertIn(('Try again', 'again'), progresswin.failure_buttons(dict(snap, again='x.lnk')))
        self.assertIn('crashed', snap['failure']['help'][0])
        self.assertEqual(self.rows(kit), ['a start: the X4 Online icon',
                                          "X4s running: X4 Online's [78], other launchers' [], the player's own []",
                                          "this start ends here: X4 Online's own X4 is open already (pid 78)"])

    def test_another_tools_x4_is_not_x4_onlines(self):
        # 9 Dec, the second test PC: another tool's test clients (launcher profiles 45850/45851, their own folder) were
        # counted as X4 Online's own and the icon said "X4 Online is already open". They are not: X4 Online starts.
        kit = self.kit()
        self.lobby_record(kit, [11])   # X4 Online's own lobby record names other pids
        tool = [(pid, rf'C:\Tools\lanes\c{k}\X4.exe', rf'"C:\Tools\lanes\c{k}\X4.exe" -personalfolderid {45849 + k} -skipintro')
                for k, pid in ((1, 501), (2, 502))]
        code, snap, started, told, freed = self.play(kit, x4s=tool)
        self.assertEqual((code, len(started), told, freed), (0, 1, [], []))
        self.assertNotEqual(snap['state'], 'failed')

    def test_a_reused_pid_outside_the_lobbys_view_is_not_x4_onlines(self):
        view = self.folder / 'lanes' / 'c1'
        lobbies = [{'pids': [5, 6], 'views': [str(view)]}]
        x4s = [(5, str(view / 'X4.exe'), '-personalfolderid 45850'),
               (6, r'D:\Games\X4 Foundations\X4.exe', 'X4.exe'),              # pid 6 reused by the player's own X4
               (7, str(self.folder / 'lanes' / 'c10' / 'X4.exe'), '-personalfolderid 45851'),   # c10 is not c1
               (8, '', '')]                                                    # no path (no rights): the player's
        self.assertEqual(steamplay.sort_x4s(x4s, lobbies), ([5], [7], [6, 8]))

    def test_a_click_while_x4_online_is_starting_already(self):
        kit = self.kit()
        self.lobby_record(kit, [], launcher=4321)
        code, snap, started, _, _ = self.play(kit, alive=lambda pid: pid == 4321)
        self.assertEqual((code, started), (0, []))
        self.assertEqual(snap['failure']['title'], "Silver's Multiplayer Mod is already starting.")
        # the record of a lobby that ended (its launcher gone): no word, X4 Online starts
        _, snap, started, _, _ = self.play(self.kit2(), alive=lambda pid: False)
        self.assertEqual(len(started), 1)

    def test_a_click_while_the_last_game_is_still_closing_waits_for_it(self):
        """startbtn-1 (11 Dec): a click 2 s after Quit X4 found the last game's launcher still sending its report (its X4
        gone) and was told "already starting"; nothing came and the owner clicked again. Now the click waits for it."""
        kit = self.kit()
        self.lobby_record(kit, [49], launcher=4321)   # its X4 (49) is not running any more
        polls = []

        def alive(pid):   # the old launcher ends after a few looks
            polls.append(pid)
            return pid == 4321 and len(polls) < 4
        with mock.patch.object(steamplay, 'FINISH_POLL_S', 0):
            code, snap, started, _, _ = self.play(kit, alive=alive)
        self.assertEqual((code, len(started)), (0, 1))
        self.assertNotEqual(snap['state'], 'failed')
        log = (kit / 'repo' / '.local' / 'helper.log').read_text(encoding='utf-8')
        self.assertIn("the last game's launcher is still finishing", log)
        self.assertIn("the last game's launcher ended", log)
        # a launcher whose X4 runs, or that started none yet, is not finishing
        self.assertFalse(steamplay.lobby_finishing([{'launcher': 1, 'pids': [49]}], [(49, 'x', '')], lambda pid: True))
        self.assertFalse(steamplay.lobby_finishing([{'launcher': 1, 'pids': []}], [], lambda pid: True))
        self.assertTrue(steamplay.lobby_finishing([{'launcher': 1, 'pids': [49]}], [], lambda pid: True))
        self.assertFalse(steamplay.lobby_finishing([{'launcher': 1, 'pids': [49]}], [], lambda pid: False))
        # 12 Dec: a record's launcher counts only as that very process (its stamp), not a pid reused since
        stamp = steamplay.lobby.process_stamp(os.getpid())
        own = {'launcher': os.getpid(), 'stamps': {str(os.getpid()): stamp}}
        self.assertTrue(steamplay.lobby_starting([own]))
        self.assertFalse(steamplay.lobby_starting([dict(own, stamps={str(os.getpid()): dict(stamp, created=1)})]))
        self.assertTrue(steamplay.lobby_starting([{'launcher': os.getpid()}]))       # an old record: a Python
        with mock.patch.object(steamplay.lobby, 'process_identity', lambda pid: (5, 'openconsole.exe')):
            self.assertFalse(steamplay.lobby_starting([{'launcher': os.getpid()}]))

    def test_x4_not_found_offers_choose_the_x4_folder(self):
        def missing():
            raise steamplay.game.NotFound('none')
        code, snap, started, told, _ = self.play(self.kit(), locate=missing, again=r"C:\d\Silver's Multiplayer Mod.lnk")
        self.assertEqual((code, started, told), (1, [], []))   # no message box (9 Dec: "pass --game")
        failure = snap['failure']
        self.assertEqual(failure['title'], "Silver's Multiplayer Mod could not find X4: Foundations on this PC.")
        self.assertTrue(failure['choose'])
        self.assertIn('install it through Steam or GOG, then press Try again', failure['help'][0])
        self.assertIn('press "Choose the X4 folder"', failure['help'][1])
        self.assertNotIn('--game', json.dumps(snap))
        self.assertEqual(snap['keep_s'], progress.KEEP_UNTIL_CLOSED)
        self.assertEqual([label for label, _ in progresswin.failure_buttons(snap)],
                         [progresswin.CHOOSE_LABEL, 'Try again', 'Close'])

    def test_the_installed_icon_found_as_a_path_reaches_the_window_file_as_text(self):
        """9 Dec, installer candidate pre6-rc1 on a PC without Steam's X4: installed_shortcut gives a Path; play put it
        into the stage as it was and writing the window's file failed (WindowsPath is not JSON serializable), so the
        window said "stopped before X4 was ready" instead of "could not find X4" with Choose the X4 folder. Here the
        real installed_shortcut finds a real desktop icon."""
        kit = self.kit()
        desktop = self.folder / 'Desktop'
        desktop.mkdir()
        icon = desktop / (steamplay.identity_of(kit).title + '.lnk')
        icon.write_bytes(b'L')

        def missing():
            raise steamplay.game.NotFound('none')
        stage = progress.icon_stage(kit, launch=False, clock=self.clock, environ={})
        with mock.patch.object(steamplay, 'say', lambda *a, **k: None),                 mock.patch.object(steamplay, 'user_folder', lambda csidl: desktop if csidl == 0x10 else None):
            self.assertEqual(steamplay.installed_shortcut(steamplay.identity_of(kit)), icon)   # a Path
            code = steamplay.play(kit, None, owner=lambda: None, popen=lambda *a, **k: None,
                                  start_second=lambda kit, snapshot: 0, x4s=lambda: [], locate=missing,
                                  fits=lambda: True, free_mutex=lambda pids: True, alive=lambda pid: False)
        snap = self.read(stage.path)
        self.assertEqual(code, 1)
        self.assertEqual(snap['failure']['title'], "Silver's Multiplayer Mod could not find X4: Foundations on this PC.")
        self.assertTrue(snap['failure']['choose'])
        self.assertEqual(snap['again'], str(icon))
        self.assertNotIn('stopped', (kit / 'repo' / '.local' / 'helper.log').read_text(encoding='utf-8')
                         if (kit / 'repo' / '.local' / 'helper.log').exists() else '')
        # the stage keeps its paths as text whoever sets them later: its file is always JSON
        stage.again = desktop / 'Other.lnk'
        stage.log_path = desktop / 'other.log'
        self.assertEqual((stage.again, stage.log_path), (str(desktop / 'Other.lnk'), str(desktop / 'other.log')))
        stage.again = None
        self.assertIsNone(stage.again)
        json.dumps(stage.snapshot())

    def test_a_chosen_folder_that_is_gone_is_asked_for_again(self):
        def gone():
            raise steamplay.game.NotFound('gone', Path(r'E:\X4 Foundations'))
        _, snap, started, _, _ = self.play(self.kit(), locate=gone)
        self.assertEqual(snap['failure']['title'], "Silver's Multiplayer Mod cannot find X4: Foundations any more.")
        self.assertIn(r'E:\X4 Foundations', snap['failure']['lines'][0])
        self.assertTrue(snap['failure']['choose'])

    def test_the_folder_chosen_in_the_window_is_checked_and_kept(self):
        kit = self.kit()
        local = kit / 'repo' / '.local'
        (local / 'x4ls').mkdir(parents=True)
        empty = self.folder / 'Empty'
        empty.mkdir()
        progresswin.write_choice(local / 'x4ls' / 'progress-start-1.json', empty)
        _, snap, started, _, _ = self.play(kit, locate=lambda: steamplay.game.locate(steam=self.folder / 'nosteam', local=local))
        self.assertEqual(snap['failure']['title'], 'That folder holds no X4 the mod can use.')
        self.assertIn('There is no X4.exe in', snap['failure']['lines'][0])
        self.assertTrue(snap['failure']['choose'])
        self.assertEqual(started, [])
        game_dir = self.folder / 'Games' / 'X4 Foundations'
        game_dir.mkdir(parents=True)
        (game_dir / 'X4.exe').write_bytes(b'MZ')
        progresswin.write_choice(local / 'x4ls' / 'progress-start-2.json', self.folder / 'Games')   # the folder above
        with mock.patch.object(steamplay.game, 'exe_build', return_value=steamplay.game.BUILDS[1]):
            _, snap, started, _, _ = self.play(kit, locate=lambda: steamplay.game.locate(steam=self.folder / 'nosteam', local=local))
        self.assertEqual(len(started), 1)
        self.assertEqual(steamplay.game.chosen_folder(local), game_dir)
        self.assertFalse((local / 'x4ls' / 'game-choice.json').exists())

    def test_a_chosen_folder_whose_x4_changed_build(self):
        kit = self.kit()
        local = kit / 'repo' / '.local'
        game_dir = self.folder / 'X4 Foundations'
        game_dir.mkdir()
        (game_dir / 'X4.exe').write_bytes(b'MZ')
        steamplay.game.write_settings({'game': str(game_dir)}, local)
        _, snap, started, _, _ = self.play(kit, locate=lambda: steamplay.game.locate(steam=self.folder / 'nosteam', local=local))
        self.assertEqual(snap['failure']['title'], "This X4 cannot play with Silver's Multiplayer Mod yet.")
        self.assertIn('build 634655', snap['failure']['lines'][0])
        self.assertTrue(snap['failure']['choose'])
        self.assertEqual(started, [])

    def test_steams_older_x4_is_told_to_update_and_does_not_start(self):
        game_dir = self.folder / 'X4 Foundations'
        game_dir.mkdir()
        (game_dir / 'X4.exe').write_bytes(b'MZ')
        kit = self.kit()
        for row, starts in ((steamplay.game.BUILDS[0], 0), (steamplay.game.PLAYED, 1)):
            with self.subTest(row['number']), mock.patch.object(steamplay.game, 'exe_build', return_value=row):
                _, snap, started, _, _ = self.play(kit, locate=lambda: (game_dir, 'steam'))
                self.assertEqual(len(started), starts)
                if not starts:
                    self.assertIn('please update X4 in Steam', snap['failure']['lines'][0])
                    self.assertIn('Steam', snap['failure']['help'][0])

    def test_an_unexpected_problem_is_said_in_the_window(self):
        def broken():
            raise ValueError('bad table')
        told = []
        kit = self.kit()
        stage = progress.icon_stage(kit, launch=False, clock=self.clock, environ={})
        with mock.patch.object(steamplay, 'say', lambda *a, **k: told.append(a)):
            code = steamplay.play(kit, None, owner=lambda: None, x4s=broken, locate=lambda: (self.folder, 'steam'))
        snap = self.read(stage.path)
        self.assertEqual((code, told, snap['state']), (1, [], 'failed'))
        self.assertEqual(snap['failure']['lines'][0], "Silver's Multiplayer Mod stopped with a problem it did not expect.")
        self.assertIn('ValueError: bad table', snap['failure']['lines'][1])

    def test_the_helper_at_log_in_stays_quiet_without_x4(self):
        # 9 Dec: at every install (and log-in) a message box "...: X4 Foundations not found in any Steam library; pass
        # --game", hidden under the installer's window. Now only the log; the icon's window says it.
        kit = self.kit()
        told, logged = [], []
        helper = mock.Mock(log=logged.append)

        def missing():
            raise steamplay.game.NotFound('none')
        with mock.patch.object(steamplay, 'say', lambda *a, **k: told.append(a)), \
                mock.patch.object(steamplay, 'redirection_guarded', return_value=False), \
                mock.patch.object(steamplay, 'first_instance', return_value=object()), \
                mock.patch.object(steamplay, 'Helper', return_value=helper), \
                mock.patch.object(steamplay.game, 'find_install', missing):
            self.assertEqual(steamplay.main(kit, 'snapshot/x.xml.gz', argv=['--quiet']), 1)
        self.assertEqual(told, [])
        self.assertIn('menu extension not installed', logged[0])
        helper.run.assert_not_called()

    def test_the_starters_open_the_window_before_the_launcher_loads(self):
        sys.path.insert(0, str(ROOT / 'tools'))
        try:
            import make_playtest_kit as kit_tool
        finally:
            sys.path.remove(str(ROOT / 'tools'))
        for text in (kit_tool.HELPER, kit_tool.SECOND):
            self.assertLess(text.index('progress.icon_stage(KIT)'), text.index('from lockstep.launcher import steamplay'))
        # only a click: the icon's, or a release's without an argument, not the helper at the log-in (--quiet)
        self.assertIn("if '--play' in ARGS or not ARGS and (KIT / 'release.json').is_file():", kit_tool.HELPER)

    def test_a_launcher_that_cannot_be_loaded_leaves_a_row(self):
        import subprocess
        sys.path.insert(0, str(ROOT / 'tools'))
        try:
            import make_playtest_kit as kit_tool
        finally:
            sys.path.remove(str(ROOT / 'tools'))
        kit = self.folder / 'halfway'   # as in the middle of an update: no launcher's files
        (kit / 'repo' / '.local').mkdir(parents=True)
        (kit / 'helper.pyw').write_text(kit_tool.HELPER, encoding='utf-8')
        ended = subprocess.run([sys.executable, '-I', str(kit / 'helper.pyw'), '--play'], capture_output=True)
        self.assertNotEqual(ended.returncode, 0)
        row = (kit / 'repo' / '.local' / 'helper.log').read_text(encoding='utf-8')
        self.assertIn('(--play): the launcher could not be loaded: ModuleNotFoundError', row)


class InstalledTests(Base):
    def kit(self):
        kit = self.folder / 'kit'
        (kit / 'repo' / '.local').mkdir(parents=True)
        (kit / 'release.json').write_text('{}', encoding='utf-8')
        return kit

    def test_a_first_install(self):
        kit = self.kit()
        menu = self.folder / 'menu'
        menu.mkdir()
        (menu / "Silver's Multiplayer Mod.lnk").write_bytes(b'lnk')          # the helper alone: not the icon
        (menu / "Silver's Multiplayer Mod (play).lnk").write_bytes(b'lnk')   # the icon's twin in the Start menu
        started = []
        code = steamplay.installed(kit, ['--installed', '0.26.5', '--upgrade'], start=lambda path, owner: started.append(path),
                                   folders=(None, menu))
        self.assertEqual(code, 0)
        snap = self.read(started[0])
        self.assertEqual((snap['state'], snap['title']), ('info', "Silver's Multiplayer Mod 0.26.5 is installed"))
        self.assertIn('start it with "Silver\'s Multiplayer Mod (play)" in the Start menu (open Start and type Silver)',
                      snap['lines'][0])   # no icon there
        self.assertNotIn('icon', ' '.join(snap['lines']))
        self.assertEqual(snap['button']['label'], "Start Silver's Multiplayer Mod now")
        self.assertEqual(snap['button']['open'], str(menu / "Silver's Multiplayer Mod (play).lnk"))
        desktop = self.folder / 'desktop'
        desktop.mkdir()
        (desktop / "Silver's Multiplayer Mod.lnk").write_bytes(b'lnk')
        self.assertEqual(steamplay.installed_shortcut(steamplay.RELEASE, (desktop, menu)), desktop / "Silver's Multiplayer Mod.lnk")
        steamplay.installed(kit, ['--installed', '0.26.5', '--upgrade'], start=lambda path, owner: started.append(path),
                            folders=(desktop, menu))
        self.assertIn('the "Silver\'s Multiplayer Mod" icon on your desktop, or with "Silver\'s Multiplayer Mod (play)" in the Start menu',
                      self.read(started[1])['lines'][0])
        self.assertIsNone(steamplay.installed_shortcut(steamplay.RELEASE, (None, self.folder)))
        self.assertEqual((kit / 'repo' / '.local' / steamplay.INSTALLED_VERSION).read_text().split(),
                         ['0.26.5', steamplay.INSTALLED_MARK, steamplay.INSTALLED_NAMED])

    def test_the_installers_end_says_once_that_x4_was_not_found_yet(self):
        kit = self.kit()
        started = []

        def missing():
            raise steamplay.game.NotFound('none')
        steamplay.installed(kit, ['--installed', '0.26.5'], start=lambda path, owner: started.append(path),
                            folders=(None, None), locate=missing)
        self.assertEqual(self.read(started[0])['lines'][-1], steamplay.NOT_FOUND_YET)
        steamplay.installed(kit, ['--installed', '0.26.5'], start=lambda path, owner: started.append(path),
                            folders=(None, None), locate=lambda: (self.folder, 'steam'))
        self.assertNotIn(steamplay.NOT_FOUND_YET, self.read(started[1])['lines'])

    def test_the_icon_is_said_to_have_moved_only_where_the_update_made_it_again(self):
        """Under the new name it is another icon: said at the update from a version with the old one, and never again."""
        moved = lambda *a, **k: 'another place' in ' '.join(progress.installed_snapshot('0.31.0', *a, **k)['lines'])
        for before in ('', None, '0.28.14', '0.30.0'):
            self.assertTrue(moved(before, upgrade=True, renamed=True), before)
            self.assertFalse(moved(before, upgrade=True), before)
        self.assertFalse(moved('0.29.7', upgrade=True, renamed=True, icon=False))   # the player deleted it, and it stays deleted
        self.assertFalse(moved(renamed=True))   # no update

    def test_an_update_names_both_versions_and_the_moved_icon(self):
        kit = self.kit()
        (kit / 'repo' / '.local' / steamplay.INSTALLED_VERSION).write_text('0.26.4\n' + steamplay.INSTALLED_MARK + '\n')
        started = []
        # An install without a known game has an extra final line, covered by the missing-game test above.
        # Keep this update case independent of the test machine's Steam libraries.
        def located():
            return self.folder, 'steam'

        steamplay.installed(kit, ['--installed', '0.26.5', '--upgrade', '{OLD}'], start=lambda path, owner: started.append(path),
                            folders=(None, None), locate=located)
        snap = self.read(started[0])
        self.assertEqual(snap['title'], "Silver's Multiplayer Mod is updated: 0.26.4 to 0.26.5")
        self.assertIn('another place on your desktop', snap['lines'][-1])
        self.assertNotIn('button', snap)   # no shortcut found: no button
        # an update from a release that wrote no version note
        (kit / 'repo' / '.local' / steamplay.INSTALLED_VERSION).unlink()
        steamplay.installed(kit, ['--installed', '0.26.6', '--upgrade', '{OLD}'], start=lambda path, owner: started.append(path),
                            folders=(None, None), locate=located)
        self.assertEqual(self.read(started[-1])['title'], "Silver's Multiplayer Mod is updated to 0.26.6")
        # owner 19 Dec: a note of the 0.26.5 line (the version alone) went stale over the 0.27 installers that showed
        # nothing: no "from" out of it (not "updated: 0.26.5.10 to 0.27.2.3")
        (kit / 'repo' / '.local' / steamplay.INSTALLED_VERSION).write_text('0.26.5.10\n')
        steamplay.installed(kit, ['--installed', '0.27.2.3', '--upgrade', '{OLD}'], start=lambda path, owner: started.append(path),
                            folders=(None, None), locate=located)
        self.assertEqual(self.read(started[-1])['title'], "Silver's Multiplayer Mod is updated to 0.27.2.3")
        # the next update names it again: this install's note is trusted
        steamplay.installed(kit, ['--installed', '0.27.2.4', '--upgrade', '{OLD}'], start=lambda path, owner: started.append(path),
                            folders=(None, None), locate=located)
        self.assertEqual(self.read(started[-1])['title'], "Silver's Multiplayer Mod is updated: 0.27.2.3 to 0.27.2.4")
        self.assertNotIn('another place', ' '.join(self.read(started[-1])['lines']))   # it was said with the one before

    def test_the_button_starts_only_an_installed_shortcut_through_explorer(self):
        link = self.folder / "Silver's Multiplayer Mod.lnk"
        link.write_bytes(b'lnk')
        started = []
        self.assertTrue(progresswin.press({'button': {'open': str(link)}}, start=started.append))
        self.assertTrue(started[0][0].lower().endswith('explorer.exe'))
        self.assertEqual(started[0][1], str(link))
        self.assertFalse(progresswin.press({'button': {'open': str(self.folder / 'evil.exe')}}, start=started.append))
        self.assertFalse(progresswin.press({'button': {'open': str(self.folder / 'missing.lnk')}}, start=started.append))
        self.assertEqual(len(started), 1)

    def test_the_window_shows_it_large_whatever_runs(self):
        app = progresswin.App.__new__(progresswin.App)
        app.snap = progress.installed_snapshot('0.26.5')
        app.missing_since, app.screen, app.failed_at, app.owner, app.clock = None, None, None, 0, Clock()
        with mock.patch.object(progresswin, 'process_window', return_value=5), \
                mock.patch.object(progresswin, 'process_alive', return_value=False), \
                mock.patch.object(progresswin, 'monitor_rects', return_value=None), \
                mock.patch.object(progresswin, 'user32', mock.Mock()):
            self.assertEqual(app.decide(), (True, False, False))
            app.clock.now += progress.INSTALLED_KEEP_S + 1
            self.assertEqual(app.decide(), (False, False, True))

    def test_the_window_owner_is_the_lobby_or_the_first_stage(self):
        app = progresswin.App.__new__(progresswin.App)
        app.owner = 10
        with mock.patch.object(progresswin, 'process_alive', side_effect=lambda pid: pid == 20):
            self.assertTrue(app.owner_alive({'owner': 20}))
            self.assertFalse(app.owner_alive({'owner': 30}))


@unittest.skipUnless(sys.platform == 'win32', 'GDI drawing')
class DrawingTests(Base):
    def test_every_new_state_draws(self):
        for kind in ('launch', 'page'):
            t = progress.Tracker(kind, clock=self.clock)
            for step in t.order[:-1]:
                t.enter(step, 'detail')
                for compact in (False, True):
                    snap = t.snapshot()
                    snap['log'] = r'C:\Users\someone\AppData\Local\X4 Online\repo\.local\second-1.log'
                    width, height, pixels = progresswin.render(snap, 1.0, compact)
                    self.assertEqual(len(pixels), width * height * 4)
            self.clock.go(400)
            self.assertTrue(t.snapshot()['stuck'])
            progresswin.render(t.snapshot(), 1.0, False)
            t.fail(['why'], tone='info')
            progresswin.render(t.snapshot(), 1.0, False)
        snap = progress.installed_snapshot('0.26.5', '0.26.4', shortcut=r'C:\x.lnk')
        progresswin.render(snap, 1.0, False)
        self.assertEqual(len(snap['_button_box']), 4)   # placed where a click finds it

    def test_a_failure_has_its_buttons_where_a_click_finds_them(self):
        t = progress.Tracker('launch', clock=self.clock)
        t.enter('checking')
        t.fail(["The mod looks for X4 in the game folders this PC's Steam knows."], title='Not found', choose=True)
        snap = dict(t.snapshot(), again=r"C:\d\Silver's Multiplayer Mod.lnk", log=r'C:\k\repo\.local\helper.log')
        for scale in (1.0, 1.5, 2.0):
            width, height, _ = progresswin.render(snap, scale, False)
            boxes = snap['_buttons']
            self.assertEqual([box[4] for box in boxes], ['choose', 'again', 'close'])
            for x, y, w, h, action in boxes:
                self.assertLessEqual((x + w) * scale, width)
                self.assertLessEqual((y + h) * scale, height)
                self.assertEqual(progresswin.hit_button(snap, (x + w / 2) * scale, (y + h / 2) * scale, scale), action)
            self.assertIsNone(progresswin.hit_button(snap, 1, 1, scale))
        # a game's failure (not the icon's start): Close only; the installer's word: no failure buttons
        t = progress.Tracker('host', clock=self.clock)
        t.fail(['why'])
        self.assertEqual(progresswin.failure_buttons(dict(t.snapshot(), again='x.lnk')), [('Close', 'close')])
        self.assertEqual(progresswin.failure_buttons(progress.installed_snapshot('1')), [])


class ButtonTests(Base):
    """What a failure's buttons do (progresswin.App.act), without a window."""

    def app(self, snap):
        app = progresswin.App.__new__(progresswin.App)
        app.file, app.snap, app.hwnd, app.exit_code = self.folder / 'x4ls' / 'progress-start-1.json', snap, None, 3
        app.file.parent.mkdir(parents=True, exist_ok=True)
        return app

    def snap(self):
        link = self.folder / "Silver's Multiplayer Mod.lnk"
        link.write_bytes(b'lnk')
        return {'kind': 'launch', 'state': 'failed', 'wait': 'launch-1', 'again': str(link),
                'failure': {'title': 't', 'lines': [], 'help': [], 'choose': True}}

    def test_close_is_the_x(self):
        app = self.app(self.snap())
        self.assertTrue(app.act('close'))
        self.assertEqual(app.exit_code, 0)
        self.assertEqual(Path(str(app.file) + '.closed').read_text(), 'launch-1')

    def test_try_again_clicks_the_icon(self):
        app = self.app(self.snap())
        started = []
        self.assertTrue(app.act('again', start=started.append))
        self.assertEqual(started[0][1], app.snap['again'])
        app.snap['again'] = str(self.folder / 'evil.exe')   # only an installed shortcut, through Explorer
        self.assertFalse(app.act('again', start=started.append))
        self.assertEqual(len(started), 1)

    def test_choose_writes_the_folder_and_starts_again(self):
        app = self.app(self.snap())
        started = []
        self.assertFalse(app.act('choose', choose=lambda owner: None, start=started.append))   # cancelled
        self.assertEqual(started, [])
        self.assertTrue(app.act('choose', choose=lambda owner: r'E:\Games\X4 Foundations', start=started.append))
        choice = json.loads((app.file.parent / 'game-choice.json').read_text(encoding='utf-8'))
        self.assertEqual(choice['folder'], r'E:\Games\X4 Foundations')
        self.assertEqual(len(started), 1)   # X4 Online's start again, which checks the folder (game.take_choice)

    def test_an_icon_starts_failure_stays_until_closed(self):
        app = progresswin.App.__new__(progresswin.App)
        app.snap = {'kind': 'launch', 'state': 'failed', 'show': True, 'keep_s': 0, 'failure': {'title': 't'}}
        app.missing_since, app.screen, app.failed_at, app.owner, app.clock = None, None, None, 0, Clock()
        with mock.patch.object(progresswin, 'process_window', return_value=None), \
                mock.patch.object(progresswin, 'user32', mock.Mock()):
            self.assertEqual(app.decide(), (True, False, False))
            app.clock.now += 24 * 3600
            self.assertEqual(app.decide(), (True, False, False))
            app.snap = dict(app.snap, keep_s=900)
            self.assertEqual(app.decide(), (False, False, True))
        self.assertIsNone(progresswin.keep_for({'keep_s': 0}))
        self.assertEqual(progresswin.keep_for({}), 900.0)
        lost = progresswin.lost_launcher({'kind': 'launch', 'state': 'active', 'steps': []})
        self.assertIsNone(progresswin.keep_for(lost))


if __name__ == '__main__':
    unittest.main()
