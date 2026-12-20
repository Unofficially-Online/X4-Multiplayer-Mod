"""x4ls play with several clients on one PC: they start together (the owner, 19 Dec: 'launch them both at the same time').
X4 refuses a second start while another X4 holds its instance mutex EGOSOFT_X4_INSTANCE ('Game is already running!',
exit 50), so the launcher closes each client's mutex handle the moment X4 has made it (free_own_mutex, a look every
0.1 s) and starts the next client then, not at the first one's start menu. X4LS_PARALLEL_START=0 = one after the other.
Offline: every process start is mocked; no X4 runs here."""
import os
from pathlib import Path
import sys
import tempfile
import threading
import time
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import session  # noqa: E402
from test_launcher_solo import options, write_overlay  # noqa: E402


class LiveProc:
    """A started process that stays alive (poll None) unless `ended`."""
    pids = iter(range(5100, 5200))

    def __init__(self, cmd, ended=False, **_):
        self.cmd, self.pid, self.returncode = list(cmd), next(self.pids), (50 if ended else None)

    def poll(self):
        return self.returncode


def run_two_clients(tmp, parallel, mutex_after=3):
    """session.run for a 2-client session on this PC, every start mocked; returns the ordered events."""
    overlay = write_overlay(tmp / 'ov', players=2)
    events, lines, looks = [], [], {}

    def popen(cmd, **kw):
        proc = LiveProc(cmd, **kw)
        if Path(cmd[0]).name == 'X4.exe':
            events.append(('start', cmd[-1]))   # x4ls-cK.log
        return proc

    def release(pid):
        looks[pid] = looks.get(pid, 0) + 1
        events.append(('look', pid))
        return 1 if looks[pid] >= mutex_after else 0   # X4 makes its mutex at the third look

    def wait_for_log(path, text, proc, timeout):
        events.append(('menu', Path(path).name))

    def compose(overlay_dir, extensions, slot, port, token, clients, **kw):
        target = Path(extensions) / 'x4_lan_lab'
        (target / 'ui').mkdir(parents=True, exist_ok=True)
        (target / 'ui/config.lua').write_text(f'slot p{slot}\n')
        return target

    def profile_dir(profile_id, root=None):
        path = tmp / 'profiles' / str(profile_id)
        path.mkdir(parents=True, exist_ok=True)
        return path

    class Lock:
        def __init__(self, log=print, timeout=300):
            pass

        def __enter__(self):
            events.append(('lock',))

        def __exit__(self, *exc):
            events.append(('unlock',))
            return False

    o = options(overlay, clients=2, solo=None, snapshot=tmp / 's.xml.gz', state=tmp / 'state', runs=tmp / 'runs',
                lanes=tmp / 'lanes', game=tmp / 'game')
    patches = [mock.patch.object(session.subprocess, 'Popen', popen), mock.patch.object(session, 'x4_running', return_value=False),
               mock.patch.object(session.steam, 'status', return_value=(True, 'ok')),
               mock.patch.object(session.extension, 'verify_overlay'), mock.patch.object(session.extension, 'compose', compose),
               mock.patch.object(session.game, 'verify_exe'), mock.patch.object(session.game, 'create_view'),
               mock.patch.object(session.game, 'dlc_ids', return_value=[]), mock.patch.object(session.game, 'remove_view'),
               mock.patch.object(session.profile, 'prepare', lambda profile_id, *a, **kw: events.append(('prepare', profile_id))),
               mock.patch.object(session.profile, 'collect'),
               mock.patch.object(session.profile, 'unstage'), mock.patch.object(session.profile, 'profile_dir', profile_dir),
               mock.patch.object(session.profile, 'client_settings', return_value=[]),
               mock.patch.object(session, 'snapshot_seed', return_value=1234), mock.patch.object(session, 'release_beside'),
               mock.patch.object(session, 'wait_for_log', wait_for_log), mock.patch.object(session, 'kill'),
               mock.patch.object(session.instance, 'release_instance_mutex', release),
               mock.patch.object(session, 'start_lock', Lock),
               mock.patch.object(session, 'monitor_play', return_value={'outcome': 'played'}),
               mock.patch.object(session.time, 'sleep'),
               mock.patch.dict(os.environ, {'X4LS_PARALLEL_START': '1' if parallel else '0'})]
    for p in patches:
        p.start()
    try:
        session.run(o, log=lines.append)
    finally:
        for p in reversed(patches):
            p.stop()
    return events, lines


class TogetherStartTests(unittest.TestCase):
    def test_the_second_client_starts_once_the_firsts_mutex_is_closed_not_at_its_start_menu(self):
        with tempfile.TemporaryDirectory() as tmp:
            events, lines = run_two_clients(Path(tmp), parallel=True)
        kinds = [e[0] if e[0] not in ('start', 'menu', 'prepare') else f'{e[0]} {e[1]}' for e in events]
        looks = [e for e in events if e[0] == 'look']
        self.assertEqual(len(looks), 3, events)   # client 1 looked at until its mutex existed; client 2 (the last) keeps its own
        p1, p2 = session.profile.PROFILES[:2]
        self.assertEqual(kinds, [f'prepare {p1}', f'prepare {p2}',   # every view and profile first: the starts back to back
                                 'lock', 'start x4ls-c1.log', 'look', 'look', 'look', 'unlock',
                                 'lock', 'start x4ls-c2.log', 'unlock',
                                 'menu x4ls-c1.log', 'menu x4ls-c2.log'], events)
        self.assertTrue(any(l.startswith('client 1: released 1 instance mutex handle(s) ') and '(3 look(s), ' in l for l in lines),
                        lines)
        self.assertTrue(any(l.startswith('all 2 local client(s) at the start menu (started together, ') for l in lines), lines)

    def test_one_after_the_other_with_parallel_start_0(self):
        with tempfile.TemporaryDirectory() as tmp:
            events, lines = run_two_clients(Path(tmp), parallel=False)
        order = [e for e in events if e[0] in ('start', 'menu', 'prepare')]
        p1, p2 = session.profile.PROFILES[:2]
        self.assertEqual(order, [('prepare', p1), ('start', 'x4ls-c1.log'), ('menu', 'x4ls-c1.log'), ('prepare', p2),
                                 ('start', 'x4ls-c2.log'), ('menu', 'x4ls-c2.log')], events)   # as before
        self.assertNotIn(('lock',), events)
        self.assertEqual(len([e for e in events if e[0] == 'look']), 1, events)   # once, at client 1's start menu


class FreeOwnMutexTests(unittest.TestCase):
    def test_looks_every_tenth_of_a_second_until_x4_made_it(self):
        answers = iter([0, 0, 0, 0, 1])
        with mock.patch.object(session.instance, 'release_instance_mutex', lambda pid: next(answers)), \
                mock.patch.object(session.time, 'sleep') as sleep:
            freed, after, looks = session.free_own_mutex(LiveProc(['X4.exe']))
        self.assertEqual((freed, looks), (1, 5))
        self.assertEqual([c.args for c in sleep.call_args_list], [(0.1,)] * 4)
        self.assertGreaterEqual(after, 0)

    def test_an_x4_that_ended_or_never_made_it(self):
        with mock.patch.object(session.instance, 'release_instance_mutex', side_effect=AssertionError):
            self.assertEqual(session.free_own_mutex(LiveProc(['X4.exe'], ended=True))[::2], (0, 1))
        with mock.patch.object(session.instance, 'release_instance_mutex', side_effect=OSError('gone')), \
                mock.patch.object(session.time, 'sleep'):
            self.assertEqual(session.free_own_mutex(LiveProc(['X4.exe']), limit=1)[::2], (0, 10))


@unittest.skipUnless(os.name == 'nt', 'a Windows kernel mutex')
class StartLockTests(unittest.TestCase):
    def test_one_x4_start_per_pc_across_launchers(self):
        class TestLock(session.start_lock):
            NAME = f'Local\\X4LS_X4_START_TEST_{os.getpid()}'

        got, lines = [], []

        def other(timeout):
            with TestLock(lines.append, timeout=timeout) as lock:
                got.append(lock.handle is not None)

        with TestLock(lines.append) as mine:
            self.assertIsNotNone(mine.handle)
            t = threading.Thread(target=other, args=(0.3,))
            t.start(); t.join()
        self.assertEqual(got, [False])   # another launcher's start waited 0.3 s, then started anyway
        self.assertTrue(any('not had in 0.3 s' in line for line in lines), lines)
        t0 = time.time()
        t = threading.Thread(target=other, args=(5,))
        t.start(); t.join()
        self.assertEqual(got, [False, True])
        self.assertLess(time.time() - t0, 2)


if __name__ == '__main__':
    unittest.main()
