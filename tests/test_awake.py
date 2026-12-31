"""launcher/awake.py: an X4 that is minimized before its library is armed is shown again, behind the other windows."""
import sys
import threading
import types
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parent.parent / 'src'))
from lockstep.launcher import awake, netlobby  # noqa: E402

ARMED_ROW = '[=ERROR=] 13.67 [X4LAN] NATIVE_GATE ARMED slot=p2 hash_scope=battle'


class Proc:
    def __init__(self, pid=41):
        self.pid, self.code = pid, None

    def poll(self):
        return self.code


class Desktop:
    """X4's windows, and what was asked of them. A window that is shown is no longer minimized."""
    def __init__(self, minimized=()):
        self.left, self.asked, self.pids, self.seen = list(minimized), [], [], threading.Event()

    def minimized(self, pid):
        self.pids.append(pid)
        return list(self.left)

    def show_behind(self, window):
        self.asked.append(window)
        self.left.remove(window)
        self.seen.set()


def threads():
    return [thread for thread in threading.enumerate() if thread.name == 'x4-awake']


class WatchTests(unittest.TestCase):
    def setUp(self):
        self.said, self.proc = [], Proc()
        patch = mock.patch.object(awake, 'LOOK_S', 0.01)
        patch.start()
        self.addCleanup(patch.stop)

    def watch(self, desktop):
        return awake.Watch(lambda: self.proc, self.said.append, desktop)

    def gone(self):
        for thread in threads():
            thread.join(5)
        self.assertEqual(threads(), [])

    def test_a_minimized_x4_is_shown_and_it_is_said_once(self):
        desktop = Desktop(['x4'])
        watch = self.watch(desktop)
        watch.look()
        watch.look()
        desktop.left.append('x4')   # the player minimizes it again before the library is armed
        watch.look()
        self.assertEqual((desktop.asked, watch.shown, desktop.pids), (['x4', 'x4'], 2, [41, 41, 41]))
        self.assertEqual(self.said, [awake.SAID])

    def test_a_window_that_stands_is_left_alone(self):
        desktop = Desktop()
        self.watch(desktop).look()
        self.assertEqual((desktop.asked, self.said), ([], []))

    def test_no_look_without_an_x4_and_at_the_new_one_when_it_was_started_again(self):
        desktop = Desktop()
        watch = self.watch(desktop)
        self.proc.code = 1
        watch.look()
        self.proc = None
        watch.look()
        self.assertEqual(desktop.pids, [])
        self.proc = Proc(42)
        watch.look()
        self.assertEqual(desktop.pids, [42])

    def test_it_ends_when_the_library_is_armed(self):
        desktop = Desktop()
        with awake.begin(lambda: self.proc, self.said.append, desktop) as watch:
            watch.client_line(1, '[X4LAN] NATIVE_GATE BOOTING')
            self.assertFalse(watch.over.is_set())
            desktop.left.append('x4')
            self.assertTrue(desktop.seen.wait(5))
            watch.client_line(1, ARMED_ROW)
            self.gone()
            desktop.left.append('x4')   # from now on it may be minimized
        self.assertEqual(desktop.asked, ['x4'])

    def test_it_ends_with_its_block_whatever_ends_that(self):
        with self.assertRaises(SystemExit):
            with awake.begin(lambda: self.proc, self.said.append, Desktop()):
                self.assertEqual(len(threads()), 1)
                raise SystemExit('refused')
        self.gone()

    def test_a_window_that_goes_away_between_two_calls_ends_nothing(self):
        desktop = Desktop(['x4'])
        desktop.show_behind = mock.Mock(side_effect=OSError('gone'))
        watch = self.watch(desktop)
        with mock.patch.object(watch.over, 'wait', side_effect=lambda _: watch.end()):
            watch.run()
        self.assertEqual(desktop.show_behind.call_count, 1)

    def test_on_another_system_nothing_is_looked_for(self):
        with mock.patch.object(awake.os, 'name', 'posix'):
            with awake.begin(lambda: self.proc, self.said.append) as watch:
                self.assertEqual(threads(), [])
                watch.client_line(1, ARMED_ROW)


class User:
    """user32 as far as this asks it: `flags` of the window's placement, and who has the keyboard once it is shown."""
    def __init__(self, desk, flags):
        self.desk, self.flags, self.shows = desk, flags, []

    def ShowWindowAsync(self, window, how):   # noqa: N802
        self.shows.append(how)
        if how == awake.RESTORE:
            self.desk.fronts = ['editor', window]   # the keyboard goes over a moment later

    def GetWindowPlacement(self, _, placement):   # noqa: N802
        placement.flags = self.flags
        return 1


class Desk:
    """background.Windows' part."""
    def __init__(self, flags, front='editor'):
        self.user, self.fronts, self.sunk, self.given = User(self, flags), [front], [], []

    def front(self):
        return self.fronts.pop(0) if len(self.fronts) > 1 else self.fronts[0]

    def usable(self, window):
        return window == 'editor'

    def give_front(self, window):
        self.given.append(window)

    def sink(self, window):
        self.sunk.append((window, list(self.given)))


def windows(desk):
    own = awake.Windows.__new__(awake.Windows)
    own.api, own.byref, own.size = desk, lambda placement: placement, 44
    own.placement = lambda length: types.SimpleNamespace(length=length, flags=0)
    return own


class KeyboardTests(unittest.TestCase):
    def test_a_window_is_shown_without_the_keyboard_and_goes_to_the_bottom(self):
        desk = Desk(flags=0)
        windows(desk).show_behind('x4')
        self.assertEqual((desk.user.shows, desk.given, desk.sunk), ([awake.SHOW_NO_ACTIVATE], [], [('x4', [])]))

    def test_who_had_the_keyboard_has_it_again_behind_a_maximized_window(self):
        desk = Desk(flags=awake.TO_MAXIMIZED)
        windows(desk).show_behind('x4')
        self.assertEqual((desk.user.shows, desk.given, desk.sunk), ([awake.RESTORE], ['editor'], [('x4', [])]))   # to the bottom first

    def test_a_keyboard_that_x4_does_not_take_is_nobodys_to_give(self):
        desk = Desk(flags=awake.TO_MAXIMIZED)
        with mock.patch.object(awake, 'FRONT_S', 0.05):
            windows(desk).keep_front('x4', 'editor')
        self.assertEqual(desk.given, [])

    def test_a_window_that_is_gone_gets_nothing(self):
        desk = Desk(flags=awake.TO_MAXIMIZED, front='closed')
        windows(desk).show_behind('x4')
        self.assertEqual(desk.given, [])


class PlacesTests(unittest.TestCase):
    """Where the launcher waits for an X4 that could sleep."""
    def beginning(self, order):
        def begin(whose, log):
            watch = awake.Watch(whose, log, None)
            order.append(('begin', whose().pid))
            watch.end = lambda: order.append('end')
            return watch
        return mock.patch.object(netlobby.awake, 'begin', begin)

    def test_a_session_is_watched_from_before_the_page_to_its_end(self):
        start = mock.Mock(overlay='o', snapshot='s', clients=2)
        game = mock.Mock(proc=Proc(), form=netlobby.Form('o', 's', 2))
        for ends in (None, SystemExit('refused')):
            order = []

            def plays(*_):
                order.append('plays')
                if ends:
                    raise ends
                return 'over'
            with self.subTest(ends), self.beginning(order), mock.patch.object(netlobby.netplay, 'local_arm', return_value=9), \
                    mock.patch.object(netlobby, 'play_awake', side_effect=plays):
                try:
                    self.assertEqual(netlobby.play_session(None, None, game, start, None, None, print), 'over')
                except SystemExit as error:
                    self.assertIs(error, ends)
            self.assertEqual(order, [('begin', 41), 'plays', 'end'])

    def test_the_way_to_the_start_menu_is_watched(self):
        order = []
        game = types.SimpleNamespace(proc=Proc(), log=lambda _: None, log_path='x4.log', profile_id=7,
                                     stuck_watch=lambda: None)
        with self.beginning(order), mock.patch.object(netlobby.menuwait, 'MenuWait'), \
                mock.patch.object(netlobby.instance, 'freed', return_value=1), \
                mock.patch.object(netlobby.session, 'wait_for_log', side_effect=lambda *_, **__: order.append('waits')):
            self.assertTrue(netlobby.LobbyGame.wait_start_menu(game))
        self.assertEqual(order, [('begin', 41), 'waits', 'end'])


if __name__ == '__main__':
    unittest.main()
