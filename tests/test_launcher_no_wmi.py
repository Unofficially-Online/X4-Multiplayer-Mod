"""The launcher on a Windows whose tasklist and PowerShell fail (WMI switched off or damaged).

24 Dec: a player joined with a code and the launcher ended with "CalledProcessError: Command ['tasklist', ...
'IMAGENAME eq steam.exe' ...] returned non-zero exit status 1". The running programs are asked from Windows itself
now (wineplat.listed); tasklist and PowerShell only when that gives nothing, and where nobody can say, the game goes on.
Synthetic: no X4 and no Steam runs here; the process list, tasklist and PowerShell are stand-ins."""
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
from lockstep.launcher import game, hangstacks, profile, session, steam, steamlib, steamplay, wineplat  # noqa: E402

VIEW = r'C:\x4ls-lanes\c1\X4.exe'
OWN = r'D:\Steam\steamapps\common\X4 Foundations\X4.exe'
ROWS = {'x4.exe': [(101, 'X4.exe', VIEW, f'"{VIEW}" -personalfolderid 45850 -skipintro'), (102, 'X4.exe', OWN, f'"{OWN}"')],
        'steam.exe': [(7, 'steam.exe', r'D:\Steam\steam.exe', r'"D:\Steam\steam.exe" -silent')],
        'pythonw.exe': [(11, 'pythonw.exe', r'C:\K\python\pythonw.exe', r'"C:\K\python\pythonw.exe" "C:\K\helper.pyw" --quiet')]}


def refused(command, check=False, **_options):
    """What the player's PC did: exit status 1, the reason on stderr only."""
    done = subprocess.CompletedProcess(command, 1, '', 'ERROR: not found')
    if check:
        done.check_returncode()
    return done


def missing(command, **_options):
    raise FileNotFoundError(2, 'The system cannot find the file specified', command[0])


def silent(command, timeout=None, **_options):
    if timeout is None:
        raise AssertionError(f'{command[0]} is asked without a time limit')
    raise subprocess.TimeoutExpired(command, timeout)


@unittest.skipUnless(sys.platform == 'win32', "Windows' process list")
class NoTasklistNoPowerShell(unittest.TestCase):
    def everywhere(self):
        """Every way tasklist and PowerShell fail, for run() and for Popen."""
        for run in (refused, missing, silent):
            with self.subTest(run.__name__), mock.patch.object(wineplat, '_ORIG_SUBPROCESS_RUN', run), \
                    mock.patch.object(subprocess, 'run', run), mock.patch.object(subprocess, 'Popen', missing):
                yield

    def test_the_running_programs_are_found_without_them(self):
        def processes(names, _snapshot):
            return [row for name in sorted(names) for row in ROWS.get(name, [])]
        for _ in self.everywhere():
            with mock.patch.object(wineplat, 'processes', processes), \
                    mock.patch.object(steam, 'registered_pid', return_value=7), \
                    mock.patch.object(steam, 'reach', return_value=steam.YES):
                self.assertEqual(steam.steam_pids(), [7])
                self.assertEqual(steam.status(), (True, 'Steam pid 7 is registered.'))
                self.assertTrue(steamlib.steam_running())
                self.assertTrue(session.x4_running())
                self.assertTrue(steamplay.x4_running())
                self.assertEqual(session.other_clients(), [(101, True), (102, False)])
                self.assertEqual(session.other_clients(timeout=5), [(101, True), (102, False)])
                self.assertEqual(steamplay.running_x4s(), ([101], [102]))
                self.assertEqual(steamplay.x4_list()[1], (102, OWN, f'"{OWN}"'))
                self.assertEqual(steamplay.running_commands()[1], f'{OWN} "{OWN}"')
                self.assertEqual(steamplay.helper_pids(Path('C:/K')), [11])
                self.assertEqual(steamplay.other_kit_helpers(Path('C:/L'), is_kit_dir=lambda d: True), [(11, r'C:\K')])
                self.assertEqual(game.x4_executables(), [(101, VIEW), (102, OWN)])
                self.assertEqual(game.view_holders(Path(VIEW).parent), [101])
                self.assertEqual(profile.running_profiles(), {45850: 101})
                self.assertEqual(hangstacks.x4_command_lines()[102], f'"{OWN}"')

    def test_nothing_runs(self):
        for _ in self.everywhere():
            with mock.patch.object(wineplat, 'processes', return_value=[]):
                self.assertFalse(session.x4_running() or steamplay.x4_running() or steamlib.steam_running())
                self.assertEqual((session.other_clients(), steamplay.x4_list(), steamplay.running_commands()), ([], [], []))
                self.assertEqual(steam.status(), (False, 'Steam is not running. Start Steam and log in first.'))

    def test_when_windows_cannot_say_either_the_game_goes_on(self):
        for _ in self.everywhere():
            for broken in (mock.patch.object(wineplat, '_snapshot', side_effect=OSError(5, 'denied')),
                           mock.patch.object(wineplat, '_snapshot', return_value=[])):
                with broken:
                    self.assertIsNone(wineplat.listed({'x4.exe'}))
                    self.assertIsNone(steam.steam_pids())
                    ok, message = steam.status()
                    self.assertTrue(ok, message)   # what lobby, netlobby and session ask before a game starts
                    self.assertTrue(steamlib.steam_running())   # unknown: its files are not written
                    self.assertFalse(session.x4_running() or steamplay.x4_running())
                    self.assertEqual((session.other_clients(), steamplay.helper_pids(Path('C:/K')), game.x4_executables(),
                                      profile.running_profiles(), hangstacks.x4_command_lines()), ([], [], [], {}, {}))
                    session.release_beside(set(), log=self.fail)
                    self.assertEqual(steamplay.release_player_mutex(log=lambda text: None), ([], 0))
                    with self.assertRaises(subprocess.SubprocessError):   # its callers write it down and go on
                        steamplay.x4_list()

    def test_an_uninstall_that_cannot_list_the_x4s_removes_no_view(self):
        with tempfile.TemporaryDirectory() as folder:
            (Path(folder) / 'c1').mkdir()
            (Path(folder) / 'c1' / game.MARKER).write_text('')
            lines = []
            for _ in self.everywhere():
                with mock.patch.object(wineplat, '_snapshot', side_effect=OSError):
                    self.assertEqual(steamplay.remove_lanes(folder, log=lines.append), [])
            self.assertEqual(len(lines), 3)
            self.assertTrue((Path(folder) / 'c1').is_dir())


@unittest.skipUnless(os.name == 'nt', 'tasklist')
class Asked(unittest.TestCase):
    """tasklist and PowerShell, when Windows' own list is not to be had (or a test stands in for run())."""

    def answer(self, stdout, code=0):
        return mock.patch.object(subprocess, 'run', lambda command, **_o: subprocess.CompletedProcess(command, code, stdout, ''))

    def test_steam_by_tasklist(self):
        with self.answer('"steam.exe","4321","Console","1","200 K"\n"steam.exe","99","Console","1","1 K"\n'):
            self.assertEqual(steam.steam_pids(), [4321, 99])
        with self.answer('INFO: No tasks are running which match the specified criteria.\n'):
            self.assertEqual(steam.steam_pids(), [])
        with self.answer('"steam.exe"\n'):   # cut off: no error
            self.assertEqual(steam.steam_pids(), [])
        with self.answer('', 1):
            self.assertIsNone(steam.steam_pids())

    def test_a_registration_that_cannot_be_read_is_no_error(self):
        # denied or odd: X4 is asked. No entry at all (28 Dec): X4's own library reads the same one and would find no Steam
        for error, goes in ((PermissionError(13, 'denied'), True), (ValueError('text'), True), (FileNotFoundError(2, 'no key'), False)):
            with mock.patch.object(steam, 'steam_pids', return_value=[5]), \
                    mock.patch.object(steam, 'registered_pid', side_effect=error):
                self.assertEqual(steam.status()[0], goes)
        with mock.patch.object(steam, 'steam_pids', return_value=[5]), mock.patch.object(steam, 'registered_pid', return_value=0):
            self.assertFalse(steam.status()[0])   # as before: that X4 would stop with "Steam client is required"

    def test_the_real_list_holds_this_process(self):
        rows = wineplat.listed({Path(sys.executable).name.lower()})
        self.assertIn(os.getpid(), [row[0] for row in rows or ()])


class NoCommandEndsAGame(unittest.TestCase):
    def test_an_instance_mutex_windows_keeps_ends_no_start(self):
        from lockstep.launcher import instance, netlobby
        lines = []
        game_ = mock.Mock(proc=mock.Mock(pid=5), log_path='x', start_wait=1, log=lines.append)
        with mock.patch.object(instance, 'release_instance_mutex', side_effect=OSError('cannot open process 5: 5')), \
                mock.patch.object(session, 'wait_for_log'):
            netlobby.LobbyGame.wait_start_menu(game_)
        self.assertEqual(lines, ['lobby: released 0 instance mutex handle(s)'])

    def test_an_x4_closed_here_before_its_menu_ends_no_launcher(self):
        """A host whose new game begins the moment X4 has started: the X4 is held, and its start still waits for the menu."""
        from lockstep.launcher import netlobby
        lines = []
        gone = mock.Mock(pid=5)
        with mock.patch.object(session, 'wait_for_log', side_effect=SystemExit('X4 exited (-9) before "Entering startmenu"')):
            held = mock.Mock(proc=gone, closed_here=gone, log_path='x', start_wait=1, log=lines.append)
            self.assertIs(netlobby.LobbyGame.wait_start_menu(held), False)
            self.assertEqual(lines, ['lobby: X4 pid 5 was closed here before its start menu'])
            died = mock.Mock(proc=gone, closed_here=mock.Mock(pid=4), log_path='x', start_wait=1, log=lines.append)
            died.start_again.return_value = None
            with self.assertRaises(SystemExit):   # an X4 that ends by itself is said as before
                netlobby.LobbyGame.wait_start_menu(died)

    def test_a_start_that_ends_before_x4_began_is_made_once_more(self):
        """With real processes that end as Proton's do now and then: code 225, and X4's log was never opened."""
        import threading
        from lockstep.launcher import instance, netlobby
        BEGINS = 'begins'

        class Game(netlobby.LobbyGame):
            log_path = property(lambda self: self.path)

            def __init__(self, path, ends):
                self.path, self.lines, self.log = path, [], lambda line: self.lines.append(line)
                self.lock, self.form, self.record = threading.RLock(), object(), {'pids': []}
                self.profile_id = 1
                self.closed_here, self.tried_again, self.start_wait, self.ends = None, False, 20, list(ends)
                self.proc = self.first = self.spawn(self.form)

            def spawn(self, form):
                end = self.ends.pop(0)
                work = (f"import time; open({str(self.path)!r}, 'w').write('Entering startmenu'); time.sleep(60)" if end == BEGINS
                        else f'import sys; sys.exit({end})')
                self.spawned_at = netlobby.time.monotonic()
                return subprocess.Popen([sys.executable, '-I', '-c', work])

            def save_record(self):
                pass

        def shut(game_):
            if game_.proc is not None:
                game_.proc.kill()
                game_.proc.wait(30)

        with tempfile.TemporaryDirectory() as folder, mock.patch.object(netlobby, 'NEVER_BEGAN_PAUSE_S', 0), \
                mock.patch.object(netlobby.lobby, 'stamp_pid'), mock.patch.object(netlobby.progress, 'event'), \
                mock.patch.object(instance, 'freed', return_value=0):
            path = Path(folder) / 'x4ls-c1.log'
            with mock.patch.object(netlobby.sys, 'platform', 'linux'):
                for code in (225, 1):
                    game_ = Game(path, [code, BEGINS])
                    try:
                        self.assertTrue(game_.wait_start_menu())
                        self.assertIsNot(game_.proc, game_.first)
                        self.assertEqual(game_.record['pids'], [game_.proc.pid])
                        self.assertIn(f'lobby: X4 pid {game_.first.pid} ended ({code}) before it began: started once more, '
                                      f'pid {game_.proc.pid}', game_.lines)
                    finally:
                        shut(game_)
                    path.unlink()

                def given_up(ends, left, late=0):
                    game_ = Game(path, ends)
                    game_.spawned_at -= late
                    with self.assertRaises(SystemExit):
                        game_.wait_start_menu()
                    self.assertEqual(len(game_.ends), left)

                given_up([225, 225, BEGINS], 1)      # once, never twice
                given_up([3, BEGINS], 1)             # another end
                given_up([225, BEGINS], 1, late=30)  # an X4 that was there for longer
                path.write_text('X4 opened its log', encoding='utf-8')
                given_up([225, BEGINS], 1)           # X4 had begun
                path.unlink()
                closed = Game(path, [225, BEGINS])   # closed here while it waited for the second try
                with mock.patch.object(netlobby.time, 'sleep',
                                       side_effect=lambda s: s or closed.__dict__.update(closed_here=closed.first, proc=None)):
                    self.assertIs(closed.wait_start_menu(), False)
                self.assertEqual(len(closed.ends), 1)
            with mock.patch.object(netlobby.sys, 'platform', 'win32'):
                given_up([225, BEGINS], 1)           # never on Windows

    def test_no_command_of_the_launcher_is_checked(self):
        """subprocess with check=True raises on a PC where a Windows program fails: no launcher source uses it."""
        folder = Path(__file__).resolve().parents[1] / 'src/lockstep/launcher'
        for path in sorted(folder.glob('*.py')):
            text = path.read_text(encoding='utf-8').replace('memory_check=True', '')
            for word in ('check=True', 'check_output(', 'check_call('):
                self.assertNotIn(word, text, path.name)


if __name__ == '__main__':
    unittest.main()
