"""No pause stands at step 1 (tools/dev/native_gate_probe.lua, ticklog.first_pause): a menu that asks for the pause between
the load and the first step is refused, a pause that stands all the same is taken back. Synthetic: LuaJIT with a stand-in
gate and X4's pause as its functions keep it (one count, a menu's byte, the client's byte); no X4."""
import unittest

import test_native_gate_milestones_probe as probe_tests

# X4 9.00: Lua's Pause() holds the menu's byte, Pause(true) and the pause key the client's; each counts once.
X4_PAUSE = '''
  count=0;menu_held=false;client_held=false
  Pause=function(client)
    if client then if not client_held then client_held=true;count=count+1 end
    elseif not menu_held then menu_held=true;count=count+1 end
  end
  Unpause=function(client)
    if client then if client_held then client_held=false;count=count-1 end
    elseif menu_held then menu_held=false;count=count-1 end
  end
  SaveGame=function() end
  require('ffi').C.IsGamePaused=function() return count>0 end
  X4LAN_CONFIG.native_gate_ui_lua='block'
  X4LAN_CONFIG.native_gate_ui_lua_names={'Pause','Unpause','SaveGame','LoadGame'}
'''


class FirstPauseTests(unittest.TestCase):
    rows = probe_tests.MilestoneProbeTests.rows

    def setUp(self):
        probe_tests.MilestoneProbeTests.setUp(self)
        self.lua.execute(X4_PAUSE)

    def menu(self):
        """The start menu's UI asks for the load."""
        self.lua.execute(probe_tests.SOURCE)
        self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.eval('loads'), 1)

    def game_ui(self):
        """The loaded game's UI: its script starts before the save is read, some frames run, then the load's own frames, in
        which the gate answers nothing to this thread."""
        self.lua.execute('is_menu=false')
        self.lua.execute(probe_tests.SOURCE)
        self.lua.execute('update();held=state;state=nil;update()')

    def first_step(self):
        """The frame of step 1 is one look more: the probe hears of the step later in that frame."""
        self.lua.execute('state=held;state.boot_phase=3;state.issued=1;update();update()')

    def row(self):
        rows = self.rows('FIRST_PAUSE ')
        self.assertEqual(len(rows), 1, rows)
        return rows[0].split('FIRST_PAUSE ')[1]

    def test_the_gate_sees_to_the_flight_keys_between_the_load_and_step_1(self):
        """Asked in every answered look before step 1; the gate itself does nothing until the load has made the controls."""
        self.lua.execute('asked_at={};loaded=false')
        self.menu()
        self.lua.execute('''package.loadlib('gate')().start_stand=function()
          asked_at[#asked_at+1]=state.issued;return loaded and state.issued==0 and 1 or 0 end''')
        self.game_ui()
        before = self.lua.eval('#asked_at')
        self.lua.execute('update();update()')   # frames of the load: no answer from the gate, nobody asked
        self.assertEqual(self.lua.eval('#asked_at'), before)
        self.lua.execute('loaded=true;state=held;update()')   # the rest of the load's own frame
        self.assertEqual(self.lua.eval('#asked_at'), before + 1)
        self.first_step()
        self.lua.execute('for t=2,5 do state.issued=t;update() end')
        self.assertLessEqual(max(self.lua.eval('asked_at[%d]' % n) for n in range(1, self.lua.eval('#asked_at') + 1)), 1)
        self.assertTrue(self.row().endswith(' keys=1'), self.row())
        self.assertFalse(self.rows('ERROR'))

    def test_a_menu_open_before_step_1_does_not_pause(self):
        self.menu()
        self.game_ui()
        self.lua.execute('Pause()')   # the options menu opens (Escape)
        self.assertEqual(self.lua.eval('count'), 0)
        self.first_step()
        self.assertEqual(self.row(), 'at=step on=1 looks=3 refused=1 stood=0 taken=0 late=0 keys=0')
        self.lua.execute('Pause()')   # and a session refuses it as ever
        self.assertEqual(self.lua.eval('count'), 0)
        self.assertFalse(self.rows('ERROR'))

    def test_a_pause_that_stands_is_taken_back_before_step_1(self):
        """Taken before the refusal stood (a menu's), or by X4 itself (-pauseonload, the pause key)."""
        for held, name in (('Pause()', 'menu'), ('Pause(true)', 'client'), ('Pause();Pause(true)', 'both')):
            with self.subTest(name):
                self.setUp()
                self.menu()
                self.lua.execute('x4_pause=Pause;is_menu=false')
                self.lua.execute(held)
                self.assertGreater(self.lua.eval('count'), 0)
                self.game_ui()
                self.assertEqual(self.lua.eval('count'), 0)
                self.lua.execute('x4_pause(true);update()')   # the key, past the wrapped global
                self.assertEqual(self.lua.eval('count'), 0)
                self.first_step()
                self.assertEqual(self.row(), 'at=step on=1 looks=4 refused=0 stood=2 taken=2 late=0 keys=0')
                self.assertEqual(self.lua.eval('UI_LUA_RELAYING'), False)
                self.assertFalse(self.rows('ERROR'))

    def test_the_pause_key_is_taken_back_until_the_controls_start(self):
        """The gate refuses the key itself from the controls' first step on; X4 hands out keys before the UI of the same frame."""
        self.lua.execute('X4LAN_CONFIG.native_gate_pilot_window={40,72000}')
        self.menu()
        self.lua.execute('x4_pause=Pause')
        self.game_ui()
        self.first_step()
        self.lua.execute('for t=2,5 do state.issued=t;update() end;x4_pause(true);update()')
        self.assertEqual(self.lua.eval('count'), 0)
        self.assertFalse(self.rows('FIRST_PAUSE '))
        self.lua.execute('for t=6,40 do state.issued=t;update() end;update()')
        self.assertRegex(self.row(), r'^at=step on=1 looks=\d+ refused=0 stood=1 taken=1 late=1 keys=0$')
        self.lua.execute('x4_pause(true);update()')   # from here on it is the gate's
        self.assertEqual(self.lua.eval('count'), 1)
        self.assertFalse(self.rows('ERROR'))

    def test_without_the_lua_guard_the_pause_is_still_taken_back(self):
        self.lua.execute('X4LAN_CONFIG.native_gate_ui_lua=nil;X4LAN_CONFIG.native_gate_ui_lua_names=nil')
        self.menu()
        self.game_ui()
        self.lua.execute('Pause();update()')
        self.assertEqual(self.lua.eval('count'), 0)
        self.first_step()
        self.assertEqual(self.row(), 'at=step on=1 looks=4 refused=0 stood=1 taken=1 late=0 keys=0')

    def test_the_start_menu_and_a_game_of_ones_own_keep_their_pause(self):
        self.menu()
        self.lua.execute('Pause();update()')   # the load asked, still the start menu's UI
        self.assertEqual(self.lua.eval('count'), 1)
        self.setUp()
        self.menu()
        self.lua.execute('is_menu=false;state.active=0;state.boot_phase=0')
        self.lua.execute('update();Pause();update()')
        self.assertEqual(self.lua.eval('count'), 1)
        self.assertFalse(self.rows('FIRST_PAUSE '))

    def test_x4_still_names_the_start_menu_until_the_load_runs(self):
        self.menu()
        self.lua.execute(probe_tests.SOURCE)
        self.lua.execute('update();held=state;state=nil;update();is_menu=false;update()')
        self.lua.execute('Pause()')
        self.assertEqual(self.lua.eval('count'), 0)
        self.first_step()
        self.assertEqual(self.row(), 'at=step on=1 looks=2 refused=1 stood=0 taken=0 late=0 keys=0')

    def test_a_fault_of_its_own_says_so_and_gives_the_pause_back(self):
        self.menu()
        self.game_ui()
        self.lua.execute("Unpause=function() error('no such call') end;x4=require('ffi').C.IsGamePaused;"
                         "require('ffi').C.IsGamePaused=function() return true end;state=held;update()")
        self.assertEqual(len(self.rows('ERROR first_pause')), 1, self.rows('ERROR'))
        self.assertEqual(self.lua.eval('UI_LUA_RELAYING'), False)
        self.lua.execute("require('ffi').C.IsGamePaused=x4;Pause();update()")
        self.assertEqual(self.lua.eval('count'), 1)
        self.assertFalse(self.rows('FIRST_PAUSE '))

    def test_a_stop_before_step_1_ends_it_and_the_ended_page_may_pause(self):
        self.menu()
        self.game_ui()
        self.lua.execute('state=held;state.active=0;state.reason=3;state.completed=0;state.restored=1;state.wait_game_delta=0;state.max_dt_error=0')
        self.lua.execute('update()')
        self.assertEqual(self.row(), 'at=stop on=1 looks=2 refused=0 stood=0 taken=0 late=0 keys=0')
        self.lua.execute('count=0;menu_held=false;Pause();update()')
        self.assertEqual(self.lua.eval('count'), 1)


if __name__ == '__main__':
    unittest.main()
