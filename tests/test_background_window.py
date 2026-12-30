"""A game that stays behind the person's windows (src/lockstep/launcher/background.py): the decisions, with a PC made up."""
import os
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
from lockstep.launcher import background   # noqa: E402

X4, X4_B, EDITOR, BROWSER, TASKBAR, OTHER = 100, 101, 200, 201, 300, 400
PROCESS = {X4: 10, X4_B: 11, EDITOR: 20, BROWSER: 21, TASKBAR: 30, OTHER: 40}
INSIDE = {X4: (0, 0, 960, 540), X4_B: (960, 0, 1920, 540)}


class Pc:
    """The windows from the top to the bottom, the front one, the mouse: what Windows would say."""

    def __init__(self):
        self.order, self.at_front, self.mouse, self.held = [EDITOR, BROWSER], EDITOR, (700, 700), None
        self.down = self.alt_tab = False
        self.minimized, self.lowered, self.given = set(), [], []

    # what the person and X4 do
    def open(self, window):
        self.order.append(window)

    def x4_takes_the_front(self, window=X4, holds_the_mouse=True):
        self.order.remove(window)
        self.order.insert(0, window)
        self.at_front = window
        if holds_the_mouse:
            area = INSIDE[window]
            self.held, self.mouse = window, ((area[0] + area[2]) // 2, (area[1] + area[3]) // 2)

    def goes_to(self, window):
        if window in self.order:
            self.order.remove(window)
        self.order.insert(0, window)
        self.at_front = window

    # what background.Windows offers
    def process(self, window): return PROCESS[window]
    def kind(self, window): return 'Shell_TrayWnd' if window == TASKBAR else 'Any'
    def is_x4(self, window): return window in (X4, X4_B, OTHER)
    def front(self): return self.at_front
    def usable(self, window): return window in self.order and window not in self.minimized
    def cursor(self): return self.mouse
    def set_cursor(self, at): self.mouse = at
    def button_down(self): return self.down
    def alt_tab_down(self): return self.alt_tab
    def windows(self, own): return [w for w in self.order if PROCESS[w] in own]
    def hidden_share(self, own): return 0.5 if self.windows(own) else None

    def below(self, window, own):
        return next((w for w in self.order[self.order.index(window) + 1:] if PROCESS[w] not in own and self.usable(w)), None)

    def covers_others(self, window, own): return self.below(window, own) is not None

    def sink(self, window):
        self.order.remove(window)
        self.order.append(window)

    def give_front(self, window):
        self.goes_to(window)
        self.given.append(window)
        return True

    def window_at(self, at):
        return next((w for w in self.order if w not in INSIDE or INSIDE[w][0] <= at[0] < INSIDE[w][2] and at[1] < INSIDE[w][3]), None)

    def free_cursor(self, own):
        if self.held and PROCESS[self.held] in own:
            self.held = None

    def is_middle(self, at, own):
        return any(at == ((a[0] + a[2]) // 2, (a[1] + a[3]) // 2) for w, a in INSIDE.items() if PROCESS[w] in own)

    def lower_priority(self, pid):
        self.lowered.append(pid)
        return True


class BackgroundWindowTests(unittest.TestCase):
    def setUp(self):
        self.pc, self.now, self.own = Pc(), 0.0, [10]
        self.keeper = background.Keeper(lambda: self.own, api=self.pc, clock=lambda: self.now)

    def pass_time(self, seconds=0.025):
        for _ in range(max(1, round(seconds / 0.025))):
            self.now += 0.025
            self.keeper.look()

    def test_a_new_window_goes_to_the_bottom_and_below_normal_priority(self):
        self.pass_time()
        self.pc.order.insert(0, X4)          # shown on top, not activated
        self.pass_time(0.3)
        self.assertEqual(self.pc.order[-1], X4)
        self.assertEqual((self.pc.at_front, self.pc.lowered), (EDITOR, [10]))
        self.pass_time(2)
        self.assertEqual((self.pc.lowered, self.keeper.sunk), ([10], 1))   # once, and left alone at the bottom

    def test_x4_takes_the_front_and_gives_it_back_with_the_mouse(self):
        self.pc.open(X4)
        self.pass_time(1)
        self.pc.x4_takes_the_front()
        self.keeper.front(X4, since=self.now)
        self.assertEqual((self.pc.at_front, self.pc.order[-1]), (EDITOR, X4))
        self.assertEqual((self.pc.mouse, self.pc.held), ((700, 700), None))
        counts = self.keeper.counts()
        self.assertEqual((counts['took_the_front'], counts['given_back'], counts['mouse_put_back']), (1, 1, 1))
        self.assertEqual((counts['chosen_by_the_person'], counts['hidden_share']), (0, 0.5))

    def test_x4_catches_the_mouse_a_moment_after_it_gave_the_front_back(self):
        self.pc.open(X4)
        self.pass_time(1)
        self.pc.x4_takes_the_front(holds_the_mouse=False)
        self.keeper.front(X4)
        self.pc.held, self.pc.mouse = X4, (480, 270)
        self.pass_time()
        self.assertEqual((self.pc.mouse, self.pc.held), ((700, 700), None))

    def test_the_mouse_the_person_moves_meanwhile_stays(self):
        self.pc.open(X4)
        self.pass_time(1)
        self.pc.x4_takes_the_front(holds_the_mouse=False)
        self.pc.mouse = (300, 900)
        self.keeper.front(X4)
        self.assertEqual(self.pc.mouse, (300, 900))

    def test_a_front_change_windows_did_not_tell_is_found_at_the_next_look(self):
        self.pc.open(X4)
        self.pass_time(1)
        self.pc.x4_takes_the_front()
        self.pass_time()
        self.assertEqual((self.pc.at_front, self.pc.order[-1]), (EDITOR, X4))

    def test_a_click_on_the_window_keeps_it_in_front_until_the_person_leaves(self):
        self.pc.order, self.pc.mouse = [EDITOR, X4], (100, 100)
        self.pc.window_at = lambda at: X4     # nothing lies over it there
        self.pass_time(1)
        self.pc.down = True
        self.pc.x4_takes_the_front()
        self.keeper.front(X4)
        self.pc.down = False
        self.pass_time(5)
        self.assertEqual((self.pc.at_front, self.pc.order[0], self.pc.held), (X4, X4, X4))
        self.pc.goes_to(EDITOR)
        self.keeper.front(EDITOR)
        self.assertEqual(self.pc.order[-1], X4)
        self.pc.x4_takes_the_front()          # by itself again
        self.keeper.front(X4)
        self.assertEqual(self.pc.at_front, EDITOR)
        self.assertEqual(self.keeper.counts()['chosen_by_the_person'], 1)

    def test_a_click_meant_for_another_window_does_not_choose_x4(self):
        self.pc.open(X4)
        self.pc.mouse = (100, 100)            # over the editor; X4 rises right under the mouse
        self.pass_time(1)
        self.pc.down = True
        self.pc.x4_takes_the_front()
        self.keeper.front(X4)
        self.assertEqual(self.pc.at_front, EDITOR)

    def test_the_taskbar_and_alt_tab_choose_it(self):
        for way in ('taskbar', 'alt tab'):
            with self.subTest(way):
                self.setUp()
                self.pc.open(X4)
                self.pass_time(1)
                if way == 'taskbar':
                    self.pc.goes_to(TASKBAR)
                    self.keeper.front(TASKBAR)
                else:
                    self.pc.alt_tab = True
                    self.pass_time()
                    self.pc.alt_tab = False
                self.pc.x4_takes_the_front()
                self.keeper.front(X4)
                self.assertEqual(self.pc.at_front, X4)

    def test_never_focus_returns_both_scripted_clients_even_after_explicit_selection(self):
        self.own.append(11)
        self.keeper = background.Keeper(lambda: self.own, api=self.pc, clock=lambda: self.now, never_focus=True)
        self.pc.open(X4)
        self.pc.open(X4_B)
        self.pass_time(1)
        self.pc.alt_tab = True
        self.pass_time()
        self.pc.alt_tab = False
        self.pc.x4_takes_the_front(X4)
        self.keeper.front(X4)
        self.assertEqual((self.pc.at_front, self.pc.mouse, self.pc.held), (EDITOR, (700, 700), None))

        self.pass_time(1)
        self.pc.window_at = lambda at: X4_B
        self.pass_time()
        self.pc.down = True
        self.pc.x4_takes_the_front(X4_B)
        self.pass_time()  # polling fallback when the foreground event was missed
        self.assertEqual((self.pc.at_front, self.pc.held), (EDITOR, None))
        self.pc.down = False
        self.pc.goes_to(TASKBAR)
        self.keeper.front(TASKBAR)
        self.pc.x4_takes_the_front(X4)
        self.keeper.front(X4)
        self.assertEqual((self.pc.at_front, self.keeper.choices, self.keeper.returned), (EDITOR, 0, 3))

    def test_the_taskbar_is_never_the_persons_window(self):
        self.pc.open(X4)
        self.pass_time(1)
        self.pc.goes_to(TASKBAR)
        self.pass_time(5)
        self.assertEqual(self.keeper.person, EDITOR)

    def test_another_launchers_x4_is_not_the_persons_window_in_its_first_moment(self):
        self.pc.open(X4)
        self.pass_time(1)
        self.pc.goes_to(OTHER)
        self.keeper.front(OTHER)
        self.pass_time(1)
        self.pc.x4_takes_the_front()
        self.keeper.front(X4)
        self.assertEqual(self.pc.at_front, EDITOR)
        self.pc.goes_to(OTHER)
        self.pass_time(4)                     # the person plays there
        self.assertEqual(self.keeper.person, OTHER)

    def test_the_persons_window_was_closed_the_next_one_has_the_front(self):
        self.pc.open(X4)
        self.pass_time(1)
        self.pc.order.remove(EDITOR)
        self.pc.x4_takes_the_front()
        self.keeper.front(X4)
        self.assertEqual(self.pc.at_front, BROWSER)

    def test_only_the_given_processes(self):
        self.own = [10, 11]
        self.pc.order = [X4, OTHER, X4_B, EDITOR]
        self.pass_time(0.3)
        self.assertEqual(self.pc.order[:2], [OTHER, EDITOR])   # another X4 stays where it was
        self.assertEqual(sorted(self.pc.lowered), [10, 11])

    def test_the_mixer_mutes_ours_once_and_lets_every_switch_go(self):
        class Volume:
            def __init__(self): self.muted, self.freed = 0, 0
            def number(self, index): return self.muted
            def call(self, index, value, _context, types): self.muted = value
            def free(self): self.freed += 1
        ours, theirs = Volume(), Volume()
        muter = background.Muter(lambda: [10], print, find=lambda: [(10, ours), (20, theirs)])
        muter.look()
        muter.look()
        self.assertEqual((ours.muted, theirs.muted, muter.counts()), (1, 0, {'sessions': 1, 'error': None}))
        self.assertEqual((ours.freed, theirs.freed), (2, 2))

    def test_the_games_have_a_folder_of_their_own(self):
        self.assertEqual(background.lanes(Path('D:/x4ls-lanes')), Path('D:/x4ls-lanes-background'))

    @unittest.skipUnless(os.name == 'nt', "Windows' own calls")
    def test_the_calls_exist(self):
        api = background.Windows()
        front = api.front()
        self.assertEqual(api.windows(set()), [])
        self.assertIsNone(api.hidden_share({0x7ffffff0}))
        if front:
            self.assertGreater(api.process(front), 0)
            self.assertIsInstance(api.is_x4(front), bool)


if __name__ == '__main__':
    unittest.main()
