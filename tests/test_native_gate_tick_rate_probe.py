"""The probe under a step rate that changes during play (native_gate_tick_dynamic; tools/dev/native_gate_probe.lua): the
arming and its rows, the autosave interval and the milestones' times. Synthetic: LuaJIT with a stand-in gate; no X4."""
import importlib.util
from pathlib import Path
import unittest

spec = importlib.util.spec_from_file_location('milestones_probe_tests', Path(__file__).with_name('test_native_gate_milestones_probe.py'))
base = importlib.util.module_from_spec(spec)
spec.loader.exec_module(base)
DONE = base.DONE


class RateProbeTests(unittest.TestCase):
    start, rows = base.MilestoneProbeTests.start, base.MilestoneProbeTests.rows

    def setUp(self):
        base.MilestoneProbeTests.setUp(self)
        # rates: {first tick, steps per second} in order; the gate's session clock and the game time follow them
        self.lua.execute('''
          rates={{1,60}};armed={};loads_set={}
          function rate_at(t) local hz=60;for _,r in ipairs(rates) do if r[1]<=t then hz=r[2] end end;return hz end
          X4LAN_CONFIG.native_gate_tick_hz=60;X4LAN_CONFIG.native_gate_tick_dynamic='20:35'
          units=0
          stand_in.tick_rate=function(hz) return 1 end
          stand_in.tick_dynamic=function(lo,hi) armed[#armed+1]=lo..':'..hi;return 1 end
          stand_in.tick_test_load=function(ms,from,to) loads_set[#loads_set+1]=ms..','..from..','..to;return 1 end
          stand_in.tick_dynamic_status=function() return 'dynamic=1' end
          stand_in.tick_now=function()
            local n=0;for i=2,#rates do if rates[i][1]<=state.issued then n=n+1 end end
            return rate_at(state.issued),n,n,units
          end
          function to(tick)
            for t=state.issued+1,tick do
              state.issued=t;units=units+60*1000000/rate_at(t);game_time=game_time+1/rate_at(t);update()
            end
          end
        ''')

    def begin(self):
        self.start()
        self.lua.execute('units=1000000')   # step 1

    def to(self, tick):
        self.lua.execute(f'to({tick})')

    def saves(self):
        return [int(c.split(',')[0]) for c in self.lua.globals().calls.values()]

    def test_the_range_always_holds_the_start_rate(self):
        self.start()
        self.assertEqual(set(self.lua.globals().armed.values()), {'20:60'})   # 60 Hz chosen: 20..35 widened, never refused
        self.assertTrue(self.rows('TICK_DYNAMIC_ARMED min=20 max=60 start=60'))

    def test_a_gate_without_it_keeps_the_start_rate(self):
        self.lua.execute('stand_in.tick_dynamic=nil')
        self.start()
        self.assertTrue(self.rows('TICK_DYNAMIC off why=no_gate'))
        self.assertFalse(self.rows('REFUSED'))

    def test_a_switch_is_a_row_of_its_own(self):
        self.lua.execute('rates={{1,60},{451,30}}')
        self.begin()
        self.to(700)
        self.assertEqual(len(self.rows('TICK_RATE tick=')), 1)
        self.assertTrue(self.rows('TICK_RATE tick=451 hz=60->30 dynamic=1'))
        self.assertTrue(self.rows('TICK_DYNAMIC tick=600 dynamic=1'))

    def test_the_test_load_is_its_slots_only(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_tick_test_load={20,100,200,'p2'}")
        self.start()
        self.assertEqual(list(self.lua.globals().loads_set.values()), [])
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_tick_test_load={20,100,200,'p1'}")
        self.start()
        self.assertEqual(set(self.lua.globals().loads_set.values()), {'20,100,200'})

    def test_the_autosave_interval_is_real_time_at_any_rate(self):
        """300 start-rate steps are 5 s: at 30 steps a second the next save comes 150 ticks on, not 300."""
        self.lua.execute('X4LAN_CONFIG.native_gate_save_every=300;rates={{1,60},{451,30}}')
        self.begin()
        for T in (300, 525, 675, 825):
            self.to(T)
            self.assertEqual(self.saves()[-1], T)
            self.lua.execute(f"save_text='done|{T}{DONE}'")
        self.to(900)
        self.assertEqual(self.saves(), [300, 525, 675, 825])

    def saves_at(self, holds, rates, end, more=''):
        """The autosaves up to step end at N = 300, with the interval that adapts; holds: X4's save call of each in ms (else 10)."""
        self.setUp()
        self.lua.execute(f"X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_adapt=true;rates={rates};{more}")
        self.begin()
        done = 0
        for tick in range(2, end):
            self.to(tick)
            if len(self.saves()) > done and self.saves()[-1] == tick:
                self.lua.execute(f"save_text='done|{tick}|5|'..string.rep('ab',32)..'|{holds.get(tick, 10)}|-'")
                done += 1
        return self.saves()

    def test_a_falling_rate_leaves_no_autosave_out(self):
        """The least distance behind a save was N in steps at the rate of that moment: at a rate that fell a little the next
        multiple came some steps sooner and was left out, 10 minutes for 5 (share-audit, 27 Dec: 14,306 against 14,323)."""
        self.assertEqual(self.saves_at({}, '{{1,60},{400,57}}', 1200), [300, 590, 875, 1160])
        self.assertFalse(self.rows('PERIODIC_SAVE deferred'))
        self.assertEqual(self.saves_at({}, '{{1,60}}', 1300), [300, 600, 900, 1200])

    def test_a_long_hold_still_leaves_autosaves_out(self):
        # 200 ms at a share of 0.02 are 10 s, 600 steps: 600 is left out, 900 comes; at 57 steps a second as at 60
        self.assertEqual(self.saves_at({300: 200}, '{{1,60}}', 1300), [300, 900, 1200])
        self.assertEqual(len(self.rows('PERIODIC_SAVE deferred tick=600 next=900')), 1)
        self.assertEqual(self.saves_at({300: 150}, '{{1,60},{400,57}}', 1200), [300, 875, 1160])

    def test_a_rate_change_after_the_arming_makes_no_second_save(self):
        # armed at 30 steps a second for tick 150 (the clock's 300); faster again at 140: at 150 the clock is not yet there
        self.lua.execute('X4LAN_CONFIG.native_gate_save_every=300;rates={{1,60},{2,30},{140,60}}')
        self.begin()
        self.to(140)
        first = self.saves()
        self.assertEqual(len(first), 1)
        self.to(first[0])
        self.lua.execute(f"save_text='done|{first[0]}{DONE}'")
        self.to(first[0] + 200)
        self.assertEqual(self.saves(), first)

    def test_a_milestones_tick_comes_from_the_rate_at_its_time(self):
        """The fixed conversion (game time x start rate) would be 601 here: 180 ticks, six seconds, late, and more every hour."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}};rates={{1,60},{241,30}}")
        self.begin()
        self.to(300)
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,12)")
        self.to(301)
        self.assertTrue(self.rows('age=12 due=421 save=481 at=301'), self.rows('MILESTONE'))

    def test_a_joiner_goes_on_with_the_sessions_clock(self):
        self.lua.execute('''X4LAN_CONFIG.native_gate_save_every=300;rates={{1,60},{101,30}};provided={}
          X4LAN_JOIN_CORE={provide=function(name,save,restore) provided[name]={save=save,restore=restore} end}''')
        try:
            self.begin()
        except base.LuaError:
            self.skipTest('the stand-in has no whole join core')
        self.to(150)
        text = self.lua.eval('provided.tick_clock.save()')
        self.assertEqual(text, '200000000|0')   # 100 steps at 60, 50 at 30: 200 start-rate steps
        self.lua.execute("units=0;provided.tick_clock.restore('200000000|0')")
        self.assertEqual(self.lua.eval('provided.tick_clock.save()'), '200000000|0')


if __name__ == '__main__':
    unittest.main()
