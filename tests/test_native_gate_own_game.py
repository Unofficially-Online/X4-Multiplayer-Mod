"""A game the player opened himself in X4's start menu while the page still made this one (28 Dec 2026): the probe arms nothing
in it and says so once (X4LAN_OWN_GAME); the launcher then starts X4 again into the same round (test_launcher_load_guard)."""
from pathlib import Path
import re
import unittest
from lupa.luajit21 import LuaRuntime

SOURCE = (Path(__file__).resolve().parents[1]/'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
CHECK = re.search(r'^function X4LAN_OWN_GAME\(\)\n.*?^end\n', SOURCE, re.M | re.S).group(0)
FRESH, ARMED, LOADS, PLAYS, OVER = ('used=0 active=0 reason=0 issued=0 boot=0/0', 'used=1 active=1 reason=0 issued=0 boot=1/0',
                                    'used=1 active=1 reason=0 issued=0 boot=1/1', 'used=1 active=1 reason=0 issued=9 boot=1/3',
                                    'used=1 active=0 reason=0 issued=9 boot=1/3')


class OwnGameTests(unittest.TestCase):
    def setUp(self):
        self.lua = LuaRuntime()
        self.lua.execute("snapshot='s';menu=false;now=100;rows={};status='';gate={again_state=function() return status end};"
                         "log=function(s) rows[#rows+1]=s end;ffi={C={IsStartmenu=function() return menu end,"
                         "GetCurrentUTCDataTime=function() return now end}}")
        self.lua.execute(CHECK)

    def look(self, status, now, menu=False):
        g = self.lua.globals()
        g.status, g.now, g.menu = status, now, menu
        return g.X4LAN_OWN_GAME()

    def rows(self):
        return list(self.lua.globals().rows.values())

    def test_a_loaded_game_is_said_once_and_nothing_is_armed(self):
        for status in (FRESH, ARMED):
            with self.subTest(status=status):
                self.setUp()
                self.assertEqual([self.look(status, at) for at in (100, 104)], [True, True])
                self.assertEqual(self.rows(), [])
                self.assertEqual([self.look(status, at) for at in (105, 106, 200)], [True] * 3)
                self.assertEqual(self.rows(), ['OWN_GAME ' + status])

    def test_the_start_menu_and_the_sessions_own_game_go_on(self):
        for status in (FRESH, ARMED):
            self.assertFalse(self.look(status, 100, menu=True))
        for status in (LOADS, PLAYS, OVER):
            self.assertEqual([self.look(status, at) for at in (100, 200)], [False, False])
        self.assertEqual(self.rows(), [])

    def test_a_start_menu_that_comes_up_in_time_is_none(self):
        self.assertTrue(self.look(FRESH, 100))
        self.assertFalse(self.look(FRESH, 104, menu=True))
        self.assertTrue(self.look(FRESH, 105))       # counted anew
        self.assertTrue(self.look(FRESH, 109))
        self.assertEqual(self.rows(), ['START_MENU late=4 s'])   # said, to see how near slow PCs come

    def test_without_a_save_or_with_an_older_library_all_is_as_before(self):
        self.lua.execute('snapshot=nil')
        self.assertFalse(self.look(FRESH, 100))
        self.lua.execute("snapshot='s';gate.again_state=nil")
        self.assertFalse(self.look(FRESH, 100))

    def test_the_probe_asks_before_it_arms_and_before_it_loads(self):
        self.assertIn('stages.arm_wait=function()\n  if X4LAN_OWN_GAME() then return end\n', SOURCE)
        self.assertIn('if not ffi.C.IsStartmenu() then X4LAN_OWN_GAME();return end', SOURCE)


if __name__ == '__main__':
    unittest.main()
