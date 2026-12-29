"""The probe's side of the held control settings (players/input/pilot_stock.h pstk_settings_hold): the row, the notice and the
test's poke. Synthetic: the function out of the probe under mocks, no X4."""
from pathlib import Path
import unittest
from lupa.luajit21 import LuaRuntime

SOURCE = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8').replace('\r', '')


class SettingsHeld(unittest.TestCase):
    def lua(self, cfg='{}', gate='{pilot_settings_held=function() return count,"Auto roll" end,pilot_settings_poke=poke}'):
        at = SOURCE.index('function ticklog.settings_options()')
        body = SOURCE[at:SOURCE.index('\nend\n', SOURCE.index('function ticklog.settings_held(tick)', at)) + 5]
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute("count=0;rows={};told={};poked={};ticklog={write=function(t) rows[#rows+1]=t end,notice=function(t) told[#told+1]=t end}\n"
                    "function poke(i) if i>2 then return nil end;poked[#poked+1]=i;count=count+1;return 'Setting '..i end\n"
                    "eject=true;ffi={cdef=function() end,C={GetEmergencyEjectOption=function() return eject end,"
                    "SetEmergencyEjectOption=function(v) eject=v end}}\n"      # no Speak Target Name there: left alone
                    f"cfg={cfg};gate={gate}\n" + body)
        self.out = lambda name: list(lua.globals()[name].values())
        return lua

    def test_a_value_put_back_is_a_row_and_a_notice_at_most_every_three_seconds(self):
        lua = self.lua()
        for tick, count in ((10, 0), (11, 1), (12, 1), (50, 2), (101, 3)):
            lua.execute(f'count={count};ticklog.settings_held({tick})')
        self.assertEqual(self.out('rows'), [f'SETTINGS_HELD tick={t} count={c} name=Auto roll' for t, c in ((11, 1), (50, 2), (101, 3))])
        self.assertEqual(self.out('told'), ['Multiplayer keeps "Auto roll" the same for every player: not changed.'] * 2)

    def test_the_poke_is_one_clients_and_ends_with_the_settings(self):
        for slot, want in ((2, [0, 1, 2]), (1, [])):
            lua = self.lua("{slot='p2',native_gate_settings_poke={slot=%d,from=100,every=30}}" % slot)
            lua.execute('for tick=1,400 do ticklog.settings_held(tick) end')
            self.assertEqual(self.out('poked'), want)

    def test_emergency_eject_goes_back_too(self):
        lua = self.lua()
        lua.execute('ticklog.settings_held(5);eject=false;ticklog.settings_held(6);ticklog.settings_held(7)')
        self.assertTrue(lua.globals().eject)
        self.assertEqual(self.out('rows'), ['SETTINGS_HELD tick=6 count=1 name=Emergency eject'])
        self.assertEqual(self.out('told'), ['Multiplayer keeps "Emergency eject" the same for every player: not changed.'])

    def test_the_autosave_interval_goes_back_too(self):
        # the MD's AutoSave cues read player.autosave.factor: one PC's own interval is put back like Emergency Eject
        self.assertIn("{'AutosaveInterval','Autosave interval','float','AutosaveIntervalInfo','factor'}", SOURCE)
        lua = self.lua()
        lua.execute("ffi.C.GetAutosaveIntervalOption=function() return {mintime=1,maxtime=2,factor=factor} end;ffi.C.SetAutosaveIntervalOption=function(v) factor=v end;factor=1.0")
        lua.execute('ticklog.held_options=nil;ticklog.settings_held(10);factor=0.5;ticklog.settings_held(11)')
        self.assertEqual(lua.eval('factor'), 1.0)
        self.assertIn('SETTINGS_HELD tick=11 count=1 name=Autosave interval', self.out('rows'))

    def test_density_and_reduced_speed_go_back_too(self):
        # config chardensity, trafficdensity, gamespeed: the session's at the start; a change on one PC goes back at its next tick
        lua = self.lua()
        lua.execute("chars,traffic,speed=1.0,0.5,0.3\n"
                    "function GetCharacterDensityOption() return chars end;function SetCharacterDensityOption(v) chars=v end\n"
                    "function GetTrafficDensityOption() return traffic end;function SetTrafficDensityOption(v) traffic=v end\n"
                    "ffi.C.GetReducedSpeedModeOption=function() return speed end;ffi.C.SetReducedSpeedModeOption=function(v) speed=v end")
        lua.execute('ticklog.held_options=nil;ticklog.settings_held(10)')
        self.assertEqual([o.name for o in lua.eval('ticklog.held_options').values()],
                         ['Emergency eject', 'Reduced speed mode', 'Character density', 'Traffic density'])
        for tick, change, name in ((11, 'chars=0.2', 'Character density'), (12, 'traffic=1.0', 'Traffic density'),
                                   (13, 'speed=0.8', 'Reduced speed mode')):
            lua.execute(f'{change};ticklog.settings_held({tick})')
            self.assertEqual(self.out('rows')[-1], f'SETTINGS_HELD tick={tick} count={tick - 10} name={name}')
        lua.execute('ticklog.settings_held(14)')                 # put back: nothing more
        self.assertEqual(len(self.out('rows')), 3)
        self.assertEqual((lua.eval('chars'), lua.eval('traffic'), lua.eval('speed')), (1.0, 0.5, 0.3))
        self.assertEqual(self.out('told'), ['Multiplayer keeps "Character density" the same for every player: not changed.'])

    def test_the_held_settings_of_the_gate(self):
        """Match the probe and gate counts and keep local input options out of the held settings."""
        import re
        folder = Path(__file__).resolve().parents[1] / 'src/native/engine/players/input/pilot_stock'
        c = ''.join((folder / name).read_text(encoding='utf-8') for name in ('settings.h', 'c_shared.h'))
        names = re.search(r'pstk_held_names\[\]\s*=\s*\{(.*?)\};', c, re.S).group(1)
        options = re.search(r'pstk_options\[\]\s*=\s*\{(.*?)\};', c, re.S).group(1)
        fields = re.search(r'pstk_input_fields\[\]\s*=\s*\{(.*?)\};', c, re.S).group(1)
        held = len(re.findall(r'"[^"]*"', names))
        self.assertIn(f'i>={held} then name=ticklog.settings_menu(i-{held - 1})', SOURCE)
        self.assertNotIn('Throttle axis', names)
        found = {int(x, 16) for x in re.findall(r'0x[0-9a-f]+', fields)}
        self.assertEqual(found & {0x8e20, 0x9129, 0x912a, 0x912b, 0x6340, 0x6348, 0x8fd4, 0x8fd8}, set())
        self.assertNotIn('0x38f52d6', options)

    def test_looks_for_the_log_rest_three_steps_of_four_each_group_on_its_own(self):
        """X4MP_V3_PROBE part 4: every fourth step makes a group's look; group 0's falls on the status steps (phase 20 of 60)."""
        lua = self.lua()
        lua.execute("answer=1;asked,told={},0;ticklog.phase=20\n"
                    "function gate.path_parallel_status(what,rested) asked[#asked+1]=what;told=told+rested;return answer end\n"
                    "function looks(from,group) local at={};for t=from,from+7 do ticklog.v3_step(t);"
                    "if not ticklog.v3_rest(t,group) then at[#at+1]=t end end;return table.concat(at,' ') end")
        looks = lua.globals().looks
        self.assertEqual([looks(77, group) for group in range(4)], ['80 84', '77 81', '78 82', '79 83'])
        self.assertEqual(lua.eval('told'), 0)                    # told every 60 steps: 6 of 8 rested, four times
        lua.execute('ticklog.v3_step(120);ticklog.v3_step(180)')
        self.assertEqual((lua.eval('told'), lua.eval('ticklog.v3_rested')), (24, 0))
        lua.execute('answer=0')                                  # off in this step (X4MP_AB): every look is made
        self.assertEqual(looks(77, 3), '77 78 79 80 81 82 83 84')
        lua.execute('answer=nil;asked={}')                       # not named: asked once, never again
        self.assertEqual((looks(77, 1), lua.eval('#asked')), ('77 78 79 80 81 82 83 84', 1))
        for older in ("function() return 'pp=1' end", 'nil'):    # a gate without it answers its row
            lua.execute(f'ticklog.v3_none,ticklog.v3_looks=nil,nil;gate.path_parallel_status={older}')
            self.assertEqual(looks(77, 2), '77 78 79 80 81 82 83 84')

    def test_an_older_gate_and_the_frame_call(self):
        lua = self.lua(gate='{}')
        lua.execute('ticklog.settings_held(5)')
        self.assertEqual(self.out('rows'), [])
        self.assertIn("'pilot status unavailable')\n ticklog.settings_held(tick)\n", SOURCE)


if __name__ == '__main__':
    unittest.main()
