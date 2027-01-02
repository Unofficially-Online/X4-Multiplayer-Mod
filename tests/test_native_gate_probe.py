"""LuaJIT lifecycle checks: loading must not skip the first admitted report."""
from pathlib import Path
import random
import re
import unittest
from native_text import code, module  # noqa: E402
from lupa.luajit21 import LuaRuntime,LuaError

SOURCE = (Path(__file__).resolve().parents[1]/'tools/dev/native_gate_probe.lua').read_text()
MUX = (Path(__file__).resolve().parents[1]/'tools/dev/native_gate_inputs_core.lua').read_text()
import importlib.util
_INPUTS_SPEC = importlib.util.spec_from_file_location('native_gate_inputs_ref', Path(__file__).resolve().parents[1]/'tools/dev/native_gate_inputs.py')
inputs_ref = importlib.util.module_from_spec(_INPUTS_SPEC)
_INPUTS_SPEC.loader.exec_module(inputs_ref)
# Fields the probe's STOP block reads when the gate ends a session.
STOP_FIELDS = ('state.completed=state.issued;state.restored=1;state.wait_game_delta=0;state.max_dt_error=0;state.path_joins=0;state.path_restored=1;state.rng_seeds=0;state.dt_restored=1;')


class SnapshotProbeTests(unittest.TestCase):
    def join_probe(self, extra=''):
        self.lua.execute(MUX)
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_clients=3
          X4LAN_CONFIG.native_gate_join=true
          local gate=package.loadlib('gate')()
          gate.join_arm=true;gate.join_result=true;gate.join_load=true;gate.join_handover=true;gate.join_lua=true
          gate.join_avdc=function(value) avdc=value;return 1 end
          gate.join_avdc_at=function(t) avdc_at=t;return t end
          X4LAN_JOIN_CORE={provide=function() end,client=function(j)
            save_at=j.save_at
            return {sample=function() return '' end,apply=function() end}
          end}
        """+extra)
        self.lua.execute(SOURCE)

    def test_join_avdc_arms_a_non_saver_even_with_the_switch_off(self):
        for value in ('nil', 'true', 'false'):
            with self.subTest(value=value):
                self.setUp()
                self.join_probe('X4LAN_CONFIG.native_gate_join_avdc='+value)
                self.assertEqual(self.lua.globals().avdc, 0 if value=='false' else None)
                self.lua.execute('save_at(3,1000,2)')  # slot one is outside the saver mask
                self.assertEqual(self.lua.globals().avdc_at, 1000)

    def test_join_avdc_refusals(self):
        with self.assertRaisesRegex(LuaError, 'join avdc refused'):
            self.join_probe('X4LAN_CONFIG.native_gate_join_avdc=false;gate.join_avdc=nil')
        self.setUp()
        self.join_probe('gate.join_avdc_at=function() return -1 end')
        self.lua.execute('save_at(3,1000,2)')
        self.assertIn('[X4LAN] NATIVE_GATE JOIN_AVDC refused T=1000', list(self.lua.globals().logs.values()))

    def test_world_hash_schema_selects_only_the_explicit_export(self):
        for version in (1,2):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_hash_stride=1
              local gate=package.loadlib('gate')();legacy_calls=0;enriched_calls=0
              gate.world_capture=function(tick) legacy_calls=legacy_calls+1;return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick end
              gate.world_capture_nav_v2=function(tick) enriched_calls=enriched_calls+1;return 'tick='..tick..' state=WORLD_IMPORTED_2:'..tick end
              gate.world_banks=function() return 'test' end
              gate.world_page=function(n) assert(n==0);return 0 end
              gate.world_detail=function(n) assert(n==0);return 0 end
              X4LAN_SHA256.digest=function(data) hashed_data=data;return string.rep('b',64) end
              state.boot_phase=3;state.issued=1;is_menu=false
            ''')
            if version==2:self.lua.execute("X4LAN_CONFIG.native_gate_world_hash_schema='WORLD_IMPORTED_2'")
            self.lua.execute(SOURCE);self.lua.execute('update()')
            self.assertEqual(self.lua.globals().legacy_calls,int(version==1))
            self.assertEqual(self.lua.globals().enriched_calls,int(version==2))
            self.assertEqual(self.lua.globals().reports,1)
            self.assertIn(f'WORLD_IMPORTED_{version}:1',self.lua.globals().hashed_data)

    def test_seta_tells_every_player_the_votes_the_rule_that_it_runs_and_what_cancelled_it(self):
        """session/seta.h: each tick the probe reads the session's SETA (gate.seta_state) and says each change in the chat
        box and the info line: how many voted and what the session's rule needs (again every 300 ticks), running, and a
        cancel's cause (every vote ends with it); 'off' answers a refused start."""
        self.lua.execute('''
          local gate=package.loadlib('gate')()
          seta={1,0,3,0,0,0,0,0,100.0,0,1,0,0,0,0}
          gate.seta_state=function() return unpack(seta) end
          gate.seta_status=function() return 'armed=1' end
          X4LAN_CHAT={started=true,notices={},section={name_of=function(k) return ({'Mara','Tobi','Ren'})[k] end}}
          X4LAN_CHAT.notice=function(text,color,kind) X4LAN_CHAT.notices[#X4LAN_CHAT.notices+1]=text end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('X4LAN_SETA_VIEW.armed=true')
        def tick(t, values):
            self.lua.execute('seta={%s};state.issued=%d;update()' % (values, t))
        # speed,engaged,present,requests,veto,last_slot,last_reason,last_tick,game,fast,rule,cause,cause_mask,cause_tick,refused
        tick(1, '1,0,3,0,0,0,0,0,100.0,0,1,0,0,0,0')          # nobody votes: nothing to say
        tick(2, '1,0,3,1,0,0,0,0,100.0,0,1,0,0,0,0')          # Mara votes
        tick(3, '1,0,3,1,0,0,0,0,100.1,0,1,0,0,0,0')          # still waiting: said once
        tick(303, '1,0,3,1,0,0,0,0,110.0,0,1,0,0,0,0')        # 300 ticks later: again
        tick(304, '1.2,1,3,3,0,0,0,0,110.1,0,1,0,0,0,0')      # Tobi votes too: running
        tick(305, '6,1,3,3,0,0,0,0,111.0,0,1,0,0,0,0')
        tick(400, '1,0,3,3,3,2,10,399,130.0,0,1,1,2,400,0')   # Tobi under fire: a cancel, both votes held until they end
        tick(401, '1,0,3,0,0,2,10,399,130.0,0,1,1,2,400,0')   # the votes ended: nothing more
        tick(402, '1,0,3,1,0,2,10,399,130.1,0,1,1,2,400,0')   # Mara votes again
        tick(403, '1.1,1,3,3,0,2,10,399,130.2,0,1,1,2,400,0') # both: running
        tick(404, '5.9,0,3,1,1,2,10,399,130.3,0,1,2,2,404,0') # Tobi turns his off: a cancel
        tick(405, '1.1,1,3,3,0,2,10,399,131.0,0,1,2,2,404,0') # both again
        tick(500, '1,0,7,3,3,2,10,399,140.0,0,1,3,4,500,0')   # Ren joins: a cancel
        tick(600, '1,0,7,1,0,2,10,399,141.0,0,2,3,4,500,0')   # majority: one of three
        tick(601, '1.1,1,7,5,0,2,10,399,141.1,0,2,3,4,500,0') # two of three: running
        tick(700, '1,0,7,2,0,2,10,399,150.0,0,3,2,1,690,0')   # host: Tobi votes, the host has not (a cancel at 690 said first)
        tick(800, '1,0,7,0,0,2,10,399,160.0,0,4,2,1,690,0')   # off
        tick(801, '1,0,7,0,0,2,10,399,160.1,0,4,2,1,690,1')   # a refused start
        tick(900, '1,0,3,3,3,2,12,899,170.0,0,1,1,3,900,1')   # one X4 check ended both (12: the one player controller)
        tick(1000, '1,0,3,0,0,2,12,899,180.0,0,1,6,3,1000,1') # a session whose save held votes
        tick(1100, '1,0,7,4,0,2,12,899,190.0,0,3,6,3,1000,1,1')   # host, slot 1 parked (never votes): the host is Tobi
        notices = list(self.lua.globals().X4LAN_CHAT.notices.values())
        self.assertEqual(notices, [
            'SETA: 1 of 2 voted, all needed - waiting for Tobi', 'SETA: 1 of 2 voted, all needed - waiting for Tobi', 'SETA 6x (all voted)',
            'SETA stopped: Tobi is under fire - every vote cleared', 'SETA: 1 of 2 voted, all needed - waiting for Tobi', 'SETA 6x (all voted)',
            'SETA stopped: Tobi turned it off - every vote cleared', 'SETA 6x (all voted)', 'SETA stopped: Ren joined - every vote cleared',
            'SETA: 1 of 3 voted, 2 needed (majority)', 'SETA 6x (2 of 3 voted, majority)',
            'SETA stopped: Mara turned it off - every vote cleared', 'SETA: 1 of 3 voted, the host decides - waiting for Mara',
            "SETA is off in this session (the host's setting)", 'SETA stopped: Tobi was moved (Mara too) - every vote cleared',
            'SETA: the votes in the save were cleared', 'SETA: 1 of 2 voted, the host decides - waiting for Tobi'])
        logs = chr(10).join(self.lua.globals().logs.values())
        self.assertIn('SETA_NOTICE tick=900 text=SETA stopped: Tobi was moved (Mara too) - every vote cleared', logs)
        self.assertIn('SETA_STATE tick=304 state=run rule=1 speed=1.2000 engaged=1 present=3 requests=3 veto=0 voters=3 cause=0 game=110.100000', logs)
        self.assertEqual(self.lua.eval('X4LAN_SETA_VIEW.names(7)'), 'Mara, Tobi and Ren')
        self.assertEqual([self.lua.eval('X4LAN_SETA_VIEW.rule_of(%s)' % v) for v in ('true', "'all'", "'majority'", "'host'", "'off'", "'x'")],
                         [1, 1, 2, 3, 4, None])
        # the slots that never vote: the parked host the launcher names on every client, the session's server slots
        for cfg, mask in (('{_seta_parked_slot=1,native_gate_seta_skip={3,3,9}}', 5), ('{}', 0), ('{native_gate_seta_skip={2}}', 2),
                          ('{native_gate_server_slot=1}', 1), ('{native_gate_server_slot=2,_seta_parked_slot=2}', 2)):
            self.assertEqual(self.lua.eval('X4LAN_SETA_VIEW.skip_of(%s)' % cfg), mask, cfg)

    def test_play_mode_keeps_the_world_digest_and_skips_the_pages(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_hash_stride=1
          X4LAN_CONFIG.native_gate_play_mode=true
          local gate=package.loadlib('gate')();pages=0
          gate.play_mode=function() return 1 end
          gate.world_capture=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick end
          gate.world_banks=function() return 'test' end
          gate.world_page=function(n) pages=pages+1;return 0 end
          gate.world_detail=function(n) pages=pages+1;return 0 end
          X4LAN_SHA256.digest=function(data) hashed_data=data;return string.rep('b',64) end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().reports,1)
        self.assertIn('WORLD_IMPORTED_1:1',self.lua.globals().hashed_data)
        self.assertEqual(self.lua.globals().pages,0)

    def test_invalid_world_schema_fails_before_loading_or_booting(self):
        for value in ('false','2',"'WORLD_IMPORTED_3'","'WORLD_IMPORTED_2'"):
            self.setUp();self.lua.execute('X4LAN_CONFIG.native_gate_world_hash_schema='+value)
            with self.assertRaises(LuaError):self.lua.execute(SOURCE)
            self.assertEqual(self.lua.globals().loads,0);self.assertEqual(self.lua.globals().boots,0)
        for value in ('0','-1','1.5','18001','true',"'1'",'0/0'):
            self.setUp();self.lua.execute("X4LAN_CONFIG.native_gate_world_hash_schema='WORLD_IMPORTED_2';X4LAN_CONFIG.native_gate_world_hash_stride="+value)
            with self.assertRaises(LuaError):self.lua.execute(SOURCE)
            self.assertEqual(self.lua.globals().loads,0);self.assertEqual(self.lua.globals().boots,0)

    def test_nav_stride_needs_the_enriched_census_below_its_stride(self):
        for config in ("X4LAN_CONFIG.native_gate_world_hash_stride=300;X4LAN_CONFIG.native_gate_world_nav_stride=30",
                       "X4LAN_CONFIG.native_gate_world_hash_schema='WORLD_IMPORTED_2';X4LAN_CONFIG.native_gate_world_hash_stride=300;"
                       "X4LAN_CONFIG.native_gate_world_nav_stride=300",
                       "X4LAN_CONFIG.native_gate_world_hash_schema='WORLD_IMPORTED_2';X4LAN_CONFIG.native_gate_world_hash_stride=300;"
                       "X4LAN_CONFIG.native_gate_world_nav_stride=1.5"):
            self.setUp();self.lua.execute(config)
            with self.assertRaisesRegex(LuaError,'native_gate_world_nav_stride'):self.lua.execute(SOURCE)
            self.assertEqual(self.lua.globals().loads,0);self.assertEqual(self.lua.globals().boots,0)

    def test_nav_hash_joins_every_digest_between_captures(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_hash_stride=10
          X4LAN_CONFIG.native_gate_world_hash_schema='WORLD_IMPORTED_2'
          X4LAN_CONFIG.native_gate_world_nav_stride=5
          local gate=package.loadlib('gate')();nav_calls={};digests={}
          gate.world_capture_nav_v2=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_2:'..tick end
          gate.world_nav_hash=function(tick) nav_calls[#nav_calls+1]=tick;return 'NAV_1:'..tick..':3:'..string.rep('c',64) end
          gate.world_nav_status=function() return 'hashes=1 index=3' end
          gate.world_banks=function() return 'test' end
          gate.world_page=function(n) assert(n==0);return 0 end
          gate.world_detail=function(n) assert(n==0);return 0 end
          X4LAN_SHA256.digest=function(data) digests[#digests+1]=data;return string.rep('b',64) end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        for tick in range(1, 13):
            self.lua.execute(f'state.issued={tick};update()')
        g = self.lua.globals()
        self.assertEqual(list(g.nav_calls.values()), [5])          # 10 is a census tick: no nav hash there
        digests = [d for d in g.digests.values() if d.startswith('CLOCK_ONLY_1|')]   # the tick digests (the first is the snapshot's)
        self.assertEqual(len(digests), 12)
        self.assertTrue(all(d.endswith('|NAV_1:-') for d in digests[:4]), digests[:4])
        self.assertTrue(all(d.endswith('|NAV_1:5:3:' + 'c' * 64) for d in digests[4:]), digests[4:])

    def test_enriched_capture_never_falls_back_or_reports_legacy_summary(self):
        for mode in ('missing','failed','legacy'):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_hash_stride=1
              X4LAN_CONFIG.native_gate_world_hash_schema='WORLD_IMPORTED_2'
              local gate=package.loadlib('gate')();legacy_calls=0
              gate.world_capture=function() legacy_calls=legacy_calls+1;error('legacy fallback') end
              gate.world_banks=function() return 'test' end
              state.boot_phase=3;state.issued=1;is_menu=false
            ''')
            if mode=='missing':
                with self.assertRaises(LuaError):self.lua.execute(SOURCE)
                self.assertEqual(self.lua.globals().boots,0)
            else:
                body="return nil,'nav_pending_reference_unknown'" if mode=='failed' else "return 'tick=1 state=WORLD_IMPORTED_1:1'"
                self.lua.execute('package.loadlib("gate")().world_capture_nav_v2=function() '+body+' end')
                self.lua.execute(SOURCE);self.lua.execute('update()')
                self.assertEqual(self.lua.globals().state.active,0)
            self.assertEqual(self.lua.globals().legacy_calls,0);self.assertEqual(self.lua.globals().reports,0)

    def test_cutscene_keep_is_opt_in_before_load_and_refusal_does_not_cancel_load(self):
        for setting, result, expected in (('nil', 1, 0), ('false', 1, 0), ('true', 1, 1), ('true', 0, 1)):
            with self.subTest(setting=setting, result=result):
                self.setUp()
                self.lua.execute('X4LAN_CONFIG.native_gate_cutscene_keep=' + setting)
                self.lua.globals().keep_result = result
                self.lua.execute('''
                  local gate=package.loadlib('gate')()
                  keep_calls=0
                  gate.cutscene_keep=function()
                    assert(state.boot_phase==0 and loads==0)
                    keep_calls=keep_calls+1
                    return keep_result
                  end
                  gate.cutscene_keep_status=function() return 'cutscene_keep='..keep_result end
                ''')
                self.lua.execute(SOURCE)
                self.lua.execute('update();update();update()')
                self.assertEqual(self.lua.globals().keep_calls, expected)
                self.assertEqual(self.lua.globals().loads, 1)
                lines = list(self.lua.globals().logs.values())
                self.assertEqual(any('CUTSCENE_KEEP_ARMED' in line for line in lines), bool(expected and result))
                self.assertEqual(any('ERROR cutscene_keep' in line for line in lines), not result)

    def test_ui_half_limits_only_a_requested_map_rate(self):
        for requested, expected in ((None, None), (False, None), (1, 1), (20, 20), (120, 120)):
            with self.subTest(requested=requested):
                self.setUp()
                self.lua.globals().X4LAN_CONFIG.native_gate_ui_half = requested
                self.lua.execute('''
                    local gate=package.loadlib('gate')()
                    gate.ui_half=function(hz) map_hz=hz;return 1 end
                    gate.ui_half_status=function() return 'hz='..map_hz..' installed=1' end
                ''')
                self.lua.execute(SOURCE)
                self.lua.execute('update();update();update()')
                self.assertEqual(self.lua.globals().loads, 1)
                self.assertEqual(self.lua.globals().map_hz, expected)
                if expected:
                    self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
                    self.lua.execute(SOURCE)
                    self.lua.execute('update()')
                    self.assertTrue(any(f'UI_HALF tick=1 hz={expected} installed=1' in line
                                        for line in self.lua.globals().logs.values()))

    def test_ui_half_refuses_a_missing_hook_or_invalid_rate_before_loading(self):
        for requested in (True, 0, 121, 1.5, 20):
            with self.subTest(requested=requested):
                self.setUp()
                self.lua.globals().X4LAN_CONFIG.native_gate_ui_half = requested
                self.lua.execute(SOURCE)
                self.lua.execute('update();update();update()')
                self.assertEqual(self.lua.globals().loads, 0)
                self.assertTrue(any('ui_half' in line for line in self.lua.globals().logs.values()))

    def test_path_determinism_arms_before_loading_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_serial_pathing=true
          X4LAN_CONFIG.native_gate_path_determinism=3
          local gate=package.loadlib('gate')();arm_calls=0
          gate.path_determinism=function(mask) assert(mask==3);arm_calls=arm_calls+1;return 1 end
          gate.path_determinism_status=function() return 'armed=1 mask=3 frames=1 failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.assertTrue(any('PATH_DETERMINISM_ARMED mask=3' in line for line in lines))
        self.assertTrue(any('PATH_DETERMINISM tick=1 armed=1 mask=3' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_travel_determinism_arms_after_path_determinism_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_serial_pathing=true
          X4LAN_CONFIG.native_gate_path_determinism=3
          X4LAN_CONFIG.native_gate_travel_determinism=true
          local gate=package.loadlib('gate')();order={}
          gate.path_determinism=function(mask) order[#order+1]='path';return 1 end
          gate.path_determinism_status=function() return 'armed=1 mask=3' end
          gate.travel_determinism=function() order[#order+1]='travel';return 1 end
          gate.travel_determinism_status=function() return 'armed=1 installed=1 tick=1 failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(#order==2);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()),['path','travel'])
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('TRAVEL_DETERMINISM_ARMED' in line for line in lines))
        self.assertTrue(any('TRAVEL_DETERMINISM tick=1 armed=1 installed=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_path_parallel_arms_after_travel_determinism_with_the_slot_test_override(self):
        # determinism/navigation/path_parallel.h: after the travel module; true is seven helpers; native_gate_path_parallel_test gives
        # one slot its own helper count and order; every admitted tick logs PATH_PARALLEL.
        for slot, expect in (('p1', '7:size'), ('p2', '0:reverse')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=true
              X4LAN_CONFIG.native_gate_path_determinism=3
              X4LAN_CONFIG.native_gate_travel_determinism=true
              X4LAN_CONFIG.native_gate_path_budget=100
              X4LAN_CONFIG.native_gate_path_parallel=true
              X4LAN_CONFIG.native_gate_path_parallel_test={2,0,'reverse'}
              X4LAN_CONFIG.slot='%s'
              local gate=package.loadlib('gate')();order={}
              gate.path_determinism=function(mask) order[#order+1]='path';return 1 end
              gate.path_determinism_status=function() return 'armed=1 mask=3' end
              gate.travel_determinism=function() order[#order+1]='travel';return 1 end
              gate.travel_determinism_status=function() return 'armed=1' end
              gate.path_budget=function(n) return 1 end
              gate.path_budget_status=function() return 'installed=1 n=100' end
              gate.path_parallel=function(h,o) order[#order+1]=h..':'..o;return 1 end
              gate.path_parallel_status=function() return 'armed=1 installed=1 helpers=7 failures=0' end
            ''' % slot)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().order.values()), ['path', 'travel', expect])
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update()')
            lines = list(self.lua.globals().logs.values())
            self.assertTrue(any('PATH_PARALLEL_ARMED helpers=%s order=%s' % tuple(expect.split(':')) in line for line in lines))
            self.assertTrue(any('PATH_PARALLEL tick=1 armed=1 installed=1' in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_path_stamp_goes_with_path_parallel(self):
        # determinism/navigation/path_stamp.h: gate.path_parallel's fourth argument; _test leaves a slot without it, _check_test checks;
        # PATH_STAMP on every admitted tick; a gate without the function arms the pathing module alone.
        for slot, off, check, has, expect in (('p1', '2', '', True, 'nil:stamp:own'), ('p2', '2', '', True, 'nil:nil:nil'),
                                              ('p2', '', '2', True, 'nil:check:own'), ('p1', '', '', False, 'nil:nil:nil')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=true
              X4LAN_CONFIG.native_gate_path_determinism=3
              X4LAN_CONFIG.native_gate_travel_determinism=true
              X4LAN_CONFIG.native_gate_path_budget=100
              X4LAN_CONFIG.native_gate_path_parallel=7
              X4LAN_CONFIG.native_gate_path_stamp=true
              X4LAN_CONFIG.native_gate_path_pass=true
              X4LAN_CONFIG.native_gate_path_pass_test={%s}
              X4LAN_CONFIG.native_gate_path_stamp_test={%s}
              X4LAN_CONFIG.native_gate_path_stamp_check_test={%s}
              X4LAN_CONFIG.slot='%s'
              local gate=package.loadlib('gate')();modes={}
              gate.path_determinism=function() return 1 end
              gate.path_determinism_status=function() return 'armed=1' end
              gate.travel_determinism=function() return 1 end
              gate.travel_determinism_status=function() return 'armed=1' end
              gate.path_budget=function(n) return 1 end
              gate.path_budget_status=function() return 'installed=1' end
              gate.path_parallel=function(h,o,lean,stamp,pass) modes[#modes+1]=tostring(lean)..':'..tostring(stamp)..':'..tostring(pass);return 1 end
              gate.path_parallel_status=function() return 'armed=1' end
              if %s then gate.path_stamp_status=function() return 'mode=x failures=0' end;gate.path_pass_status=gate.path_stamp_status end
            ''' % (off, off, check, slot, 'true' if has else 'false'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()), [expect])
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update()')
            lines = list(self.lua.globals().logs.values())
            self.assertEqual(any('PATH_STAMP tick=1 mode=x' in line for line in lines), has)
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_path_parallel_test_override_minus_one_runs_that_client_inline(self):
        # the mixed test: native_gate_path_parallel_test = {slot, -1} leaves that client on the inline mode
        for slot, expect in (('p1', ['7:size']), ('p2', [])):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=true
              X4LAN_CONFIG.native_gate_path_determinism=3
              X4LAN_CONFIG.native_gate_travel_determinism=true
              X4LAN_CONFIG.native_gate_path_budget=100
              X4LAN_CONFIG.native_gate_path_parallel=7
              X4LAN_CONFIG.native_gate_path_parallel_test={2,-1}
              X4LAN_CONFIG.slot='%s'
              local gate=package.loadlib('gate')();calls={}
              gate.path_determinism=function() return 1 end
              gate.path_determinism_status=function() return 'armed=1' end
              gate.travel_determinism=function() return 1 end
              gate.travel_determinism_status=function() return 'armed=1' end
              gate.path_budget=function(n) return 1 end
              gate.path_budget_status=function() return 'installed=1' end
              gate.path_parallel=function(h,o) calls[#calls+1]=h..':'..o;return 1 end
              gate.path_parallel_status=function() return 'armed=0' end
            ''' % slot)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().calls.values()), expect)
            self.assertFalse(any('CONFIG_REFUSED' in line for line in self.lua.globals().logs.values()))

    def test_gravidar_overlap_arms_per_slot_with_the_test_override(self):
        # determinism/scripts/radar/gravidar.h: native_gate_gravidar_overlap_test = {slot, on} turns it on for that client alone.
        for slot, expect in (('p1', 1), ('p2', 0)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=true
              X4LAN_CONFIG.native_gate_radar_serial=true
              X4LAN_CONFIG.native_gate_gravidar_overlap_test={1,true}
              X4LAN_CONFIG.slot='%s'
              local gate=package.loadlib('gate')();overlap_calls=0
              gate.gravidar_overlap=function() overlap_calls=overlap_calls+1;return 1 end
              gate.gravidar_overlap_status=function() return 'armed=1 pending=0 kicks=0' end
            ''' % slot)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().overlap_calls, expect)
            lines = list(self.lua.globals().logs.values())
            self.assertEqual(any('GRAVIDAR_OVERLAP_ARMED' in line for line in lines), bool(expect))
            self.assertFalse(any('CONFIG_REFUSED' in line for line in lines))

    def test_gravidar_overlap_modes(self):
        # determinism/scripts/radar/gravidar.h: true is 'early'; 'pass' publishes right before the pathing release; 'before'/'after' order the
        # two passes (diagnostic); 'shadow' runs them side by side, the pathing pass reading the radar as at the publish
        # (determinism/scripts/radar/gravidar_shadow.h); the test key takes slot/mode pairs.
        for config, slot, expect in (("X4LAN_CONFIG.native_gate_gravidar_overlap='pass'", 'p2', 'pass'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap='shadow';X4LAN_CONFIG.native_gate_gravidar_first=true", 'p1', 'shadow:first'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap='shadow';X4LAN_CONFIG.native_gate_gravidar_first=true;"
                                      "X4LAN_CONFIG.native_gate_gravidar_first_test={2}", 'p2', 'shadow'),
                                     ('X4LAN_CONFIG.native_gate_gravidar_overlap=true', 'p1', 'early'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap_test={2,'pass'}", 'p2', 'pass'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap='pass';X4LAN_CONFIG.native_gate_gravidar_overlap_test={1,false}", 'p1', None),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap='before'", 'p1', 'before'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap_test={1,'before',2,'after'}", 'p2', 'after'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap_test={1,'before',2,'after'}", 'p1', 'before'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap='pass';X4LAN_CONFIG.native_gate_gravidar_overlap_test={1,'before'}", 'p2', 'pass'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap='shadow'", 'p2', 'shadow'),
                                     ("X4LAN_CONFIG.native_gate_gravidar_overlap_test={1,'shadow',2,'after'}", 'p1', 'shadow')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=true
              X4LAN_CONFIG.native_gate_radar_serial=true
              %s
              X4LAN_CONFIG.slot='%s'
              local gate=package.loadlib('gate')();overlap_mode='none'
              gate.gravidar_overlap=function(mode,first) overlap_mode=mode..(first and ':'..first or '');return 1 end
              gate.gravidar_overlap_status=function() return 'armed=2 mode=pass pending=0 kicks=0' end
            ''' % (config, slot))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().overlap_mode, expect or 'none', config)
            lines = list(self.lua.globals().logs.values())
            self.assertEqual(any(('GRAVIDAR_OVERLAP_ARMED mode=%s' % (expect or '').split(':')[0]) in line for line in lines), bool(expect), config)
            self.assertFalse(any('CONFIG_REFUSED' in line for line in lines))

    def test_path_parallel_refuses_without_travel_determinism(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_serial_pathing=true
          X4LAN_CONFIG.native_gate_path_determinism=3
          X4LAN_CONFIG.native_gate_path_parallel=4
          local gate=package.loadlib('gate')();parallel_calls=0
          gate.path_determinism=function() return 1 end
          gate.path_determinism_status=function() return 'armed=1' end
          gate.path_parallel=function() parallel_calls=parallel_calls+1;return 1 end
          gate.path_parallel_status=function() return 'armed=0' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().parallel_calls, 0)
        self.assertTrue(any('path parallel refused' in line for line in self.lua.globals().logs.values()))

    def test_linux_path_transform_observer_arms_after_ordered_batches(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_serial_pathing=true
          X4LAN_CONFIG.native_gate_path_determinism=3
          X4LAN_CONFIG.native_gate_travel_determinism=true
          X4LAN_CONFIG.native_gate_path_transform_observe={8461,8520}
          local gate=package.loadlib('gate')();order={}
          gate.path_determinism=function() order[#order+1]='path';return 1 end
          gate.path_determinism_status=function() return 'armed=1' end
          gate.travel_determinism=function() order[#order+1]='travel';return 1 end
          gate.travel_determinism_status=function() return 'armed=1' end
          gate.path_transform_observe=function(first,last)
            assert(first==8461 and last==8520);order[#order+1]='observer';return 1
          end
          gate.path_transform_observe_status=function() return 'installed=1 rows=0 failures=0' end
          gate.path_transform_observe_row=function() return nil end
          local load=LoadGame;LoadGame=function(slot) assert(#order==3);load(slot) end
        """)
        self.lua.execute(SOURCE)
        self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()), ['path', 'travel', 'observer'])
        self.assertTrue(any('PATH_TRANSFORM_OBSERVE_ARMED' in line for line in self.lua.globals().logs.values()))
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def test_navmesh_post_observer_load_rows_retry_and_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_navmesh_post_observe={1,5}
          local gate=package.loadlib('gate')();arms=0;available=0
          local fakeffi=require('ffi');fakeffi.cast=package.loaders[1]('ffi')().cast
          gate.platform=function() return 'linux' end
          gate.saved_identity=function(id) saved_runtime=id;return '0000000000036fe9' end
          gate.navmesh_post_observe=function(first,last)
            assert(first==1 and last==5);arms=arms+1;return 1
          end
          gate.navmesh_post_observe_status=function()
            return 'installed='..(state.active==0 and '0' or '1')..' attempts=2 eligible=2 recorded=2 overflow=0 unreadable=0 inflight=0 restored='..
              (state.active==0 and '1' or '0')..' cleanup_uncertain=0'
          end
          gate.navmesh_post_observe_row=function(index)
            if index>=available then return nil end
            return 'index='..index..' phase=1 runtime=ffffffffffffffff'
          end
          local load=LoadGame;LoadGame=function(slot) assert(arms==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads, 1)
        self.lua.execute('available=1;update()')
        self.assertFalse(any('NAVMESH_POST_ROW ' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('available=1;state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.lua.execute('available=2;state.issued=2;update()')
        self.lua.execute(STOP_FIELDS + 'state.reason=1;state.active=0;update()')
        logs = list(self.lua.globals().logs.values())
        rows = [line for line in logs if 'NAVMESH_POST_ROW ' in line]
        self.assertEqual(len(rows), 2, logs)
        self.assertTrue(any('index=0 ' in line for line in rows))
        self.assertTrue(any('index=1 ' in line for line in rows))
        self.assertTrue(any('NAVMESH_POST_STOP ' in line for line in logs))
        self.assertEqual(self.lua.globals().saved_runtime, '18446744073709551615')
        self.assertTrue(any('NAVMESH_POST_IDENTITY index=0 saved_hint=0000000000036fe9 lookup=drain' in line for line in logs))

    def test_navmesh_post_observer_refuses_incomplete_configuration(self):
        for window, platform, identities in (('{0,2}', 'linux', True), ('{2,1}', 'linux', True),
                                             ('true', 'linux', True), ('{1,2}', 'windows', True),
                                             ('{1,2}', 'linux', False)):
            self.setUp()
            self.lua.execute(f"X4LAN_CONFIG.native_gate_navmesh_post_observe={window};"
                             f"X4LAN_CONFIG.native_gate_world_identities={'true' if identities else 'false'};"
                             "local gate=package.loadlib('gate')();"
                             f"gate.platform=function() return '{platform}' end;"
                             "gate.navmesh_post_observe=function() return 1 end;"
                             "gate.navmesh_post_observe_status=function() return '' end;"
                             "gate.navmesh_post_observe_row=function() end")
            with self.subTest(window=window, platform=platform, identities=identities), self.assertRaises(LuaError):
                self.lua.execute(SOURCE)
            self.assertEqual(self.lua.globals().loads, 0)

    def test_navmesh_post_observer_rejects_incomplete_stop(self):
        for recorded, overflow in ((1, 0), (0, 1)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=true
              X4LAN_CONFIG.native_gate_navmesh_post_observe={1,2}
              local gate=package.loadlib('gate')()
              gate.platform=function() return 'linux' end
              gate.navmesh_post_observe=function() return 1 end
              gate.navmesh_post_observe_status=function()
                return 'installed=0 attempts=1 eligible=1 recorded='..recorded..
                  ' overflow='..overflow..' unreadable=0 inflight=0 restored=1 cleanup_uncertain=0'
              end
              gate.navmesh_post_observe_row=function() return nil end
            ''' + f'recorded={recorded};overflow={overflow}')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.lua.execute(STOP_FIELDS + 'state.reason=1;state.active=0;update()')
            logs = list(self.lua.globals().logs.values())
            self.assertTrue(any('NAVMESH_POST_STOP' in line for line in logs), logs)
            self.assertTrue(any('navmesh post evidence incomplete' in line for line in logs), logs)

    def test_travel_snapshot_arms_after_path_determinism_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_serial_pathing=true
          X4LAN_CONFIG.native_gate_path_determinism=3
          X4LAN_CONFIG.native_gate_travel_snapshot=true
          local gate=package.loadlib('gate')();order={}
          gate.path_determinism=function(mask) order[#order+1]='path';return 1 end
          gate.path_determinism_status=function() return 'armed=1 mask=3' end
          gate.travel_snapshot=function() order[#order+1]='snapshot';return 1 end
          gate.travel_snapshot_status=function() return 'armed=1 installed=1 read=1 tick=1 failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(#order==2);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()),['path','snapshot'])
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('TRAVEL_SNAPSHOT_ARMED' in line for line in lines))
        self.assertTrue(any('TRAVEL_SNAPSHOT tick=1 armed=1 installed=1 read=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))

    PILOT_PREREQUISITES = '''
      X4LAN_CONFIG.native_gate_serial_pathing=true
      X4LAN_CONFIG.native_gate_world_identities=true
      X4LAN_CONFIG.native_gate_pilot_inputs=true
      X4LAN_CONFIG.native_gate_pilot_slots={'0000000000176a13','0000000000176a74'}
    '''

    def test_pilot_script_arms_before_loading_logs_ticks_hashes_receipt_and_stops(self):
        self.lua.execute(self.PILOT_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_pilot_source='script'
          X4LAN_CONFIG.native_gate_pilot_window={30,600}
          local gate=package.loadlib('gate')();arm_calls=0;captures=0
          gate.pilot_inputs=function(...)
            local manifest,source,delay,first,last,suppress=...
            assert(select('#',...)==6 and manifest=='0000000000176a13,0000000000176a74' and source=='script' and
              delay==0 and first==30 and last==600 and suppress==0);arm_calls=arm_calls+1;return 1
          end
          gate.pilot_inputs_status=function() return 'armed=1 installed=1 source=script frame_tick=1 failures=0' end
          gate.pilot_inputs_frame=function() return 'PILOT_1:1:0:0000000000000000' end
          gate.pilot_capture=function() captures=captures+1;return string.rep('0',56) end
          X4LAN_SHA256.digest=function(data) hashed_data=data;return string.rep('b',64) end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2);self.assertEqual(self.lua.globals().captures,0)
        self.assertIn('|PILOT_1:1:0:0000000000000000',self.lua.globals().hashed_data)
        # Optional live capture is logged, and a refused capture is not fatal for scripted records.
        self.lua.execute("""X4LAN_CONFIG.native_gate_pilot_capture=true
          package.loadlib('gate')().pilot_capture=function() captures=captures+1;if captures==1 then return string.rep('0',56) end;return nil,'no_player_controller' end
          state.issued=2;update();state.issued=3;update()""")
        self.assertEqual(self.lua.globals().captures,2);self.assertEqual(self.lua.globals().reports,3)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'PILOT_INPUTS_ARMED source=script delay=0 window=30-600 slots=0000000000176a13,0000000000176a74 suppress=0' in line)
        tick=next(i for i,line in enumerate(lines) if 'PILOT_INPUTS tick=1 armed=1 installed=1' in line)
        self.assertTrue(any('PILOT_PLAYER tick=1 occupied=unknown' in line for line in lines))
        self.assertTrue(any('PILOT_CAPTURE tick=2 record='+'0'*56 in line for line in lines))
        self.assertTrue(any('PILOT_CAPTURE tick=3 refused=no_player_controller' in line for line in lines))
        stop=next(i for i,line in enumerate(lines) if 'PILOT_INPUTS_STOP armed=1' in line)
        self.assertLess(armed,tick);self.assertLess(tick,stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_pilot_wire_stages_every_slot_then_captures_and_proposes_the_local_record(self):
        self.lua.execute(self.PILOT_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_pilot_source='wire'
          X4LAN_CONFIG.native_gate_pilot_delay=4
          X4LAN_CONFIG.native_gate_pilot_suppress_local=true
          X4LAN_CONFIG.native_gate_clients=2
          local gate=package.loadlib('gate')();order={}
          gate.wire=function(version,clients) return (version==3 and clients==2) and 1 or 0 end
          gate.pilot_inputs=function(manifest,source,delay,first,last,suppress)
            assert(source=='wire' and delay==4 and first==30 and last==600 and suppress==1);return 1
          end
          gate.pilot_inputs_status=function() return 'armed=1 source=wire failures=0' end
          gate.pilot_inputs_frame=function() return 'PILOT_1:1:0:0000000000000000' end
          gate.pilot_apply=function(slot,record) order[#order+1]='apply'..slot..':'..record;return 1 end
          gate.pilot_capture=function() order[#order+1]='capture';return '01'..string.rep('1',54) end
          gate.propose=function(tick,record) assert(tick==state.issued);order[#order+1]='propose:'..record;return 1 end
          gate.report=function(tick) order[#order+1]='report';reports=reports+1;state.report_tick=tick;return 1 end
        ''')
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;state.inputs={'01'..string.rep('a',54),'01'..string.rep('c',54)}")
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(list(self.lua.globals().order.values()),
            ['apply1:01'+'a'*54,'apply2:01'+'c'*54,'capture','propose:01'+'1'*54,'report'])
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('PILOT_INPUTS_ARMED source=wire delay=4 window=30-600' in line and 'suppress=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        # A refused record stops the probe before it can report the tick.
        self.lua.execute("package.loadlib('gate')().pilot_apply=function() return 0 end;state.issued=2;update()")
        self.assertEqual(self.lua.globals().reports,1)
        self.assertTrue(any('pilot record refused slot=1' in line for line in self.lua.globals().logs.values()))

    HYBRID_GATE = '''
      X4LAN_CONFIG.native_gate_pilot_source='wire'
      X4LAN_CONFIG.native_gate_pilot_delay=4
      X4LAN_CONFIG.native_gate_pilot_suppress_local=true
      X4LAN_CONFIG.native_gate_clients=2
      X4LAN_CONFIG.native_gate_view_points='players'
      local gate=package.loadlib('gate')();order={}
      gate.wire=function(version,clients) return (version==3 and clients==2) and 1 or 0 end
      gate.pilot_inputs=function() return 1 end
      gate.pilot_inputs_status=function() return 'armed=1 source=wire failures=0' end
      gate.pilot_inputs_frame=function() return 'PILOT_1:1:0:0000000000000000' end
      gate.pilot_apply=function(slot,record) return 1 end
      gate.pilot_capture=function() return '01'..string.rep('1',54) end
      gate.propose=function(tick,blob) order[#order+1]='blob:'..blob;return 1 end
      gate.report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end
      gate.view_points=function(mode) order[#order+1]='view';return 1 end
      gate.view_points_frame=function(tick) order[#order+1]='latch:'..tick;return 1 end
      gate.view_points_status=function() return 'mode=players' end
      gate.hybrid=function(mask,tick,poses,...) assert(select('#',...)==0);order[#order+1]='hybrid:'..mask..':'..tick..':'..poses;return native or 1 end
      gate.hybrid_status=function() return 'armed=1 active=0 why=none' end
      gate.hybrid_frame=function(tick) order[#order+1]='frame:'..tick;return 1 end
      gate.hybrid_apply=function(tick,n,payloads) order[#order+1]='apply:'..tick..':'..n..':'..payloads;return 'HYB_1|'..tick..'|0|0|0|0000000000000000' end
      gate.hybrid_proposal=function(tick,budget) order[#order+1]='propose:'..tick..':'..budget;return '01'..string.rep('0',48) end
      gate.hybrid_private=function(slot) return slot==2 and 1 or 0 end
      gate.hybrid_inside=function() return 0 end
      gate.hybrid_census=function() return nil end
    '''

    def test_hybrid_arms_after_view_points_rides_the_input_mux_and_frames_after_the_latch(self):
        self.lua.execute(self.PILOT_PREREQUISITES+self.HYBRID_GATE+"X4LAN_CONFIG.native_gate_hybrid={owners={2},tick=30}")
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;"
                         "state.inputs={'01'..string.rep('a',54),'01'..string.rep('c',54)}")
        self.lua.execute(SOURCE);self.lua.execute('update()')
        order=list(self.lua.globals().order.values())
        self.assertEqual(order[:2],['view','hybrid:2:30:4'])
        self.assertLess(order.index('apply:1:2:,'),order.index('latch:1'))
        self.assertEqual(order.index('frame:1'),order.index('latch:1')+1)
        propose=next(i for i,o in enumerate(order) if o.startswith('propose:1:'))
        self.assertTrue(order[propose+1].startswith('blob:4d01') and order[propose+1].endswith('5919'+'01'+'0'*48))
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('INPUT_SECTION ARMED section=hybrid owner=hybrid' in line for line in lines))
        self.assertTrue(any('HYBRID_ARMED owners=2 tick=30 poses=4' in line for line in lines))
        self.assertTrue(any('HYBRID tick=1 armed=1 active=0' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        # Refusals: the table's shape and prerequisites at load, the gate's refusal at arming.
        for config in ('X4LAN_CONFIG.native_gate_hybrid={owners={3},tick=30}','X4LAN_CONFIG.native_gate_hybrid={owners={2},tick=1}',
                       'X4LAN_CONFIG.native_gate_hybrid={owners={2,2},tick=30}','X4LAN_CONFIG.native_gate_hybrid={owners={2},tick=30,poses=6}',
                       'X4LAN_CONFIG.native_gate_hybrid={owners={2},tick=30,extra=1}','X4LAN_CONFIG.native_gate_hybrid=true',
                       "X4LAN_CONFIG.native_gate_hybrid={owners={2},tick=30};X4LAN_CONFIG.native_gate_view_points='observe'"):
            self.setUp()
            self.lua.execute(self.PILOT_PREREQUISITES+self.HYBRID_GATE+config)
            self.lua.execute(MUX)
            with self.assertRaises(LuaError,msg=config):self.lua.execute(SOURCE)
            self.assertEqual(self.lua.globals().loads,0,config)
        self.setUp()
        self.lua.execute(self.PILOT_PREREQUISITES+self.HYBRID_GATE+"X4LAN_CONFIG.native_gate_hybrid={owners={2},tick=30};native=0")
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('hybrid refused armed=1 active=0 why=none' in line for line in self.lua.globals().logs.values()))

    def test_pilot_requires_its_prerequisites(self):
        cases=['X4LAN_CONFIG.native_gate_serial_pathing=nil','X4LAN_CONFIG.native_gate_world_identities=nil',
               "X4LAN_CONFIG.native_gate_pilot_source='wire'",
               "X4LAN_CONFIG.native_gate_pilot_source='keys'",'X4LAN_CONFIG.native_gate_pilot_slots={}',
               "X4LAN_CONFIG.native_gate_pilot_slots={'1','2','3','4','5'}",'X4LAN_CONFIG.native_gate_pilot_inputs=1',
               'X4LAN_CONFIG.native_gate_pilot_suppress_local=false','X4LAN_CONFIG.native_gate_pilot_window={30}']
        for case in cases:
            self.setUp()
            self.lua.execute(self.PILOT_PREREQUISITES+"""
              X4LAN_CONFIG.native_gate_pilot_source='script'
              local gate=package.loadlib('gate')();pilot_calls=0
              gate.pilot_inputs=function() pilot_calls=pilot_calls+1;return 1 end
            """+case)
            self.lua.execute(SOURCE);self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('pilot inputs refused' in line for line in lines),case)
            self.assertEqual(self.lua.globals().pilot_calls,0,case);self.assertEqual(self.lua.globals().loads,0,case)
        self.setUp()
        self.lua.execute(self.PILOT_PREREQUISITES+"""
          X4LAN_CONFIG.native_gate_pilot_source='script'
          package.loadlib('gate')().pilot_inputs=function() return 0 end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertTrue(any('pilot inputs refused' in line for line in self.lua.globals().logs.values()))
        self.assertEqual(self.lua.globals().loads,0)

    PILOT_SANDBOX = PILOT_PREREQUISITES+'''
      X4LAN_CONFIG.native_gate_pilot_source='script'
      X4LAN_CONFIG.native_gate_pilot_window={30,600}
      local gate=package.loadlib('gate')();device_calls={}
      gate.pilot_inputs=function() return 1 end
      gate.pilot_inputs_status=function() return 'armed=1 source=script failures=0' end
      gate.pilot_inputs_frame=function() return 'PILOT_1:1:0:0000000000000000' end
      gate.pilot_device=function(kind,pad,invert) device_calls[#device_calls+1]=kind..':'..pad..':'..invert;return 1,1 end
      gate.render_rng_split=function(mode) assert(mode=='split');return 1 end
      gate.render_rng_split_status=function() return 'mode=split' end
      X4LAN_SHA256.digest=function(data) hashed_data=data;return string.rep('b',64) end
    '''

    def run_admitted(self,ticks):
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;is_menu=false')
        self.lua.execute(SOURCE)
        for tick in ticks:self.lua.execute(f'state.issued={tick};update()')
        return list(self.lua.globals().logs.values())

    def select_nav_gate_copy(self, first_has_stores, next_has_stores):
        """Select an unused second gate at the start menu, with independent store providers."""
        self.lua.execute("""
          local first_has_stores,next_has_stores=...
          package.config=string.char(92);jit.os='Windows'
          X4LAN_CONFIG.native_gate_again=1
          X4LAN_CONFIG.native_gate_nav_stores='batched'
          require('ffi').C.GetGameStartName=function() return 'startmenu' end
          local first=package.loadlib('gate')()
          local stores=function() return 1 end
          local copy=setmetatable({spent=function() return 0 end},{__index=first})
          first.spent=function() return 1 end
          first.nav_stores=first_has_stores and stores or nil
          copy.nav_stores=next_has_stores and stores or false
          copies=0
          images=0
          copy.image_take=function() images=images+1;return 1 end
          copy.image_status=function() return 'test' end
          package.loadlib=function(path)
            if path:find('x4lan_gate_64_2.dll',1,true) then
              copies=copies+1
              return function() return copy end
            end
            return function() return first end
          end
        """, first_has_stores, next_has_stores)

    def test_missing_nav_stores_on_selected_copy_stops_before_image_capture(self):
        self.select_nav_gate_copy(True, False)
        with self.assertRaisesRegex(LuaError,'native_gate_nav_stores needs a Windows gate with nav_stores'):
            self.lua.execute(SOURCE)
        self.assertEqual(self.lua.globals().copies,1)
        self.assertEqual(self.lua.globals().images,0)
        self.assertEqual(self.lua.globals().loads,0)

    def test_nav_stores_on_selected_copy_allows_image_capture(self):
        self.select_nav_gate_copy(False, True)
        self.lua.execute(SOURCE)
        self.assertEqual(self.lua.globals().copies,1)
        self.assertEqual(self.lua.globals().images,1)

    def test_windows_retired_boot_options_require_providers_on_the_active_copy(self):
        options = (
            ('mass_diag', 'mass'), ('damage_diag', 'damage'), ('contact_diag', 'contact'),
            ('registry_md_trace', 'registry_md'), ('construction_test', 'ship_bind'),
            ('registry_creation_schema', 'registry_creation_config'),
            ('creation_trace_schema', 'creation_trace_config'), ('creation_rng_schema', 'creation_rng_config'),
            ('nav_store_owner', 'nav_stores'), ('nav_stores', 'nav_stores'),
        )
        for option, method in options:
            with self.subTest(option=option):
                self.setUp()
                self.lua.execute("""
                  local key,name=...
                  package.config=string.char(92);jit.os='Windows'
                  X4LAN_CONFIG[key]=true
                  package.loadlib('gate')()[name]=nil
                """, 'native_gate_' + option, method)
                message = 'native_gate_' + option + ' needs a Windows gate with ' + method
                with self.assertRaisesRegex(LuaError, message):
                    self.lua.execute(SOURCE)
                self.assertEqual(self.lua.globals().loads, 0)
                self.assertEqual(self.lua.globals().boots, 0)

    def test_missing_device_sampler_refuses_a_requested_device_before_load(self):
        self.lua.execute(self.PILOT_SANDBOX+"""
          X4LAN_CONFIG.native_gate_pilot_device='kbm'
          package.loadlib('gate')().pilot_device=nil
        """)
        self.lua.execute(SOURCE)
        self.lua.execute('update()')
        self.assertTrue(any('needs the device sampler' in line for line in self.lua.globals().logs.values()))
        self.assertEqual(self.lua.globals().loads,0)

    def test_pilot_device_arms_this_clients_entry_with_pad_and_invert_mask(self):
        for slot,expected in (('p1','kbm:0:0'),('p2','xinput:1:5')):
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+f'''
              X4LAN_CONFIG.slot='{slot}'
              X4LAN_CONFIG.native_gate_pilot_device={{'kbm','xinput'}}
              X4LAN_CONFIG.native_gate_pilot_pad={{0,1}}
              X4LAN_CONFIG.native_gate_pilot_invert={{nil,{{'pitch','roll'}}}}
            ''')
            lines=self.run_admitted([1])
            self.assertEqual(list(self.lua.globals().device_calls.values()),[expected,expected])  # armed again after the UI reload
            kind,pad,_=expected.split(':')
            names='pitch+roll' if slot=='p2' else 'none'
            self.assertTrue(any(f'PILOT_DEVICE_ARMED kind={kind} pad={pad} invert={names} xinput=1' in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))
        # One value for every client; a missing table entry leaves this client on native capture.
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+"X4LAN_CONFIG.native_gate_pilot_device='both'")
        self.run_admitted([1]);self.assertEqual(list(self.lua.globals().device_calls.values()),['both:0:0','both:0:0'])
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+"X4LAN_CONFIG.native_gate_pilot_device={nil,'xinput'}")
        lines=self.run_admitted([1]);self.assertEqual(len(self.lua.globals().device_calls),0)
        self.assertFalse(any('PILOT_DEVICE_ARMED' in line or 'ERROR' in line for line in lines))

    def test_pilot_device_refuses_invalid_settings_before_loading(self):
        cases=["X4LAN_CONFIG.native_gate_pilot_device='mouse'","X4LAN_CONFIG.native_gate_pilot_device='kbm';X4LAN_CONFIG.native_gate_pilot_pad=4",
               "X4LAN_CONFIG.native_gate_pilot_device='kbm';X4LAN_CONFIG.native_gate_pilot_pad=0.5",
               "X4LAN_CONFIG.native_gate_pilot_device='kbm';X4LAN_CONFIG.native_gate_pilot_invert={'pitch','pitch'}",
               "X4LAN_CONFIG.native_gate_pilot_device='kbm';X4LAN_CONFIG.native_gate_pilot_invert={'throttle'}",
               "X4LAN_CONFIG.native_gate_pilot_device='kbm';X4LAN_CONFIG.native_gate_pilot_invert='pitch'",
               "X4LAN_CONFIG.native_gate_pilot_device='kbm';package.loadlib('gate')().pilot_device=function() return 0 end"]
        for case in cases:
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+case)
            self.lua.execute(SOURCE);self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('pilot device refused' in line or 'pilot invert' in line for line in lines),case)
            self.assertEqual(self.lua.globals().loads,0,case)

    def test_pilot_predict_arms_per_client_logs_rows_and_stays_out_of_the_hash(self):
        self.lua.execute(self.PILOT_SANDBOX+'''
          X4LAN_CONFIG.slot='p2'
          X4LAN_CONFIG.native_gate_render_rng_split=true
          X4LAN_CONFIG.native_gate_pilot_predict={false,'present'}
          X4LAN_CONFIG.native_gate_pilot_predict_horizon=4
          X4LAN_CONFIG.native_gate_pilot_predict_tau=80
          X4LAN_CONFIG.native_gate_pilot_predict_raw=true
          local gate=package.loadlib('gate')();predict_arms={};predict_frames={}
          gate.pilot_predict=function(mode,horizon,tau) predict_arms[#predict_arms+1]=mode..':'..horizon..':'..tau;return 1 end
          gate.pilot_predict_frame=function(tick)
            predict_frames[#predict_frames+1]=tick
            if tick==31 then return nil,'frame' end
            return 'tick='..tick..' horizon=4 s2=0.0100/0.00010/0.0100/0.2000/5.0000/0.0120/7'
          end
          gate.pilot_predict_raw=function(slot) if slot==2 then return 'slot=2 tick=30 driven=1' end end
          gate.pilot_predict_status=function() return 'mode=present armed=1 present_failures=0' end
        ''')
        lines=self.run_admitted([30,31,600])
        self.assertEqual(list(self.lua.globals().predict_arms.values()),['present:4:80','present:4:80'])  # again after the UI reload
        self.assertEqual(list(self.lua.globals().predict_frames.values()),[30,31,600])
        self.assertTrue(any('PILOT_PREDICT_ARMED slot=2 mode=present horizon=4 tau_ms=80' in line for line in lines))
        self.assertTrue(any('PILOT_PREDICT tick=30 horizon=4 s2=0.0100/' in line for line in lines))
        self.assertTrue(any('PILOT_PREDICT tick=31 refused=frame' in line for line in lines))  # never fatal
        self.assertTrue(any('PILOT_PREDICT_RAW slot=2 tick=30 driven=1' in line for line in lines))
        self.assertTrue(any('PILOT_PREDICT_STATUS tick=600 mode=present armed=1' in line for line in lines))
        self.assertEqual(self.lua.globals().reports,3)
        hashed=self.lua.globals().hashed_data
        self.assertNotIn('PILOT_PREDICT',hashed);self.assertNotIn('s2=0.0100',hashed);self.assertNotIn('present',hashed)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end});update()")
        self.assertTrue(any('PILOT_PREDICT_STOP mode=present armed=1' in line for line in self.lua.globals().logs.values()))
        # The other client's false entry never arms or calls the predictor.
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+'''
          X4LAN_CONFIG.native_gate_pilot_predict={false,'observe'}
          local gate=package.loadlib('gate')();predict_calls=0
          gate.pilot_predict=function() predict_calls=predict_calls+1;return 1 end
          gate.pilot_predict_frame=function() predict_calls=predict_calls+1;return 'tick=1' end
        ''')
        lines=self.run_admitted([30,31])
        self.assertEqual(self.lua.globals().predict_calls,0)
        self.assertFalse(any('PILOT_PREDICT' in line or 'ERROR' in line for line in lines))
        # true means observe; the script source defaults to 3 ticks ahead.
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+'''
          X4LAN_CONFIG.native_gate_pilot_predict=true
          local gate=package.loadlib('gate')();predict_arms={}
          gate.pilot_predict=function(mode,horizon,tau) predict_arms[#predict_arms+1]=mode..':'..horizon..':'..tau;return 1 end
          gate.pilot_predict_frame=function(tick) return 'tick='..tick..' horizon=3' end
        ''')
        lines=self.run_admitted([30])
        self.assertEqual(list(self.lua.globals().predict_arms.values()),['observe:3:100','observe:3:100'])
        self.assertTrue(any('PILOT_PREDICT_ARMED slot=1 mode=observe horizon=3 tau_ms=100' in line for line in lines))

    def test_pilot_predict_refuses_invalid_settings_before_loading(self):
        cases=["X4LAN_CONFIG.native_gate_pilot_predict='present'",  # without the render RNG split
               "X4LAN_CONFIG.native_gate_pilot_predict='fast'",
               "X4LAN_CONFIG.native_gate_pilot_predict=true;X4LAN_CONFIG.native_gate_pilot_predict_horizon=0",
               "X4LAN_CONFIG.native_gate_pilot_predict=true;X4LAN_CONFIG.native_gate_pilot_predict_horizon=31",
               "X4LAN_CONFIG.native_gate_pilot_predict=true;X4LAN_CONFIG.native_gate_pilot_predict_horizon=2.5",
               "X4LAN_CONFIG.native_gate_pilot_predict=true;X4LAN_CONFIG.native_gate_pilot_predict_tau=2001",
               "X4LAN_CONFIG.native_gate_pilot_predict=true;X4LAN_CONFIG.native_gate_pilot_predict_raw='yes'",
               "X4LAN_CONFIG.native_gate_pilot_predict=true;package.loadlib('gate')().pilot_predict=function() return 0 end",
               "X4LAN_CONFIG.native_gate_pilot_predict=true;package.loadlib('gate')().pilot_predict=nil"]
        for case in cases:
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+"package.loadlib('gate')().pilot_predict=function() return 1 end\n"+case)
            self.lua.execute(SOURCE);self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('pilot predict refused' in line for line in lines),case)
            self.assertEqual(self.lua.globals().loads,0,case)

    HIT_CLAIMS = '''
      X4LAN_CONFIG.native_gate_pilot_source='wire'
      X4LAN_CONFIG.native_gate_pilot_delay=3
      X4LAN_CONFIG.native_gate_clients=2
      X4LAN_CONFIG.native_gate_bullet_rng=true
      X4LAN_CONFIG.native_gate_bullet_cadence='every'
      X4LAN_CONFIG.native_gate_hit_claims=true
      local gate=package.loadlib('gate')();order={};arms={};budgets={}
      gate.wire=function(version,clients) return (version==3 and clients==2) and 1 or 0 end
      gate.pilot_inputs=function() return 1 end
      gate.pilot_inputs_status=function() return 'armed=1 source=wire failures=0' end
      gate.pilot_inputs_frame=function() return 'PILOT_1:1:0:0000000000000000' end
      gate.bullet_cadence=function(mode) return (mode=='every' or mode=='observe') and 1 or 0 end
      gate.bullet_cadence_status=function() return 'mode=every' end
      gate.hit_claims=function(policy) arms[#arms+1]=policy;return 1 end
      gate.pilot_apply=function(slot,record) order[#order+1]='apply'..slot..':'..record;return 1 end
      gate.hit_claims_admit=function(slot,hits) order[#order+1]='admit'..slot..':'..hits;return admit_result or 1 end
      gate.hit_claims_resolve=function(tick)
        order[#order+1]='resolve'..tick
        return tick==1 and 'HITS_1:1:1:00000000000000aa,1/b/c/applied' or 'HITS_1:'..tick..':0:0000000000000000'
      end
      gate.hit_claims_proposal=function(tick,budget) order[#order+1]='proposal'..tick;budgets[#budgets+1]=budget;return proposal_hits[tick] end
      gate.hit_claims_status=function() return 'armed=1 policy=shooter' end
      gate.pilot_capture=function() order[#order+1]='capture';return '01'..string.rep('1',54) end
      gate.propose=function(tick,record) order[#order+1]='propose:'..record;return 1 end
      gate.report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end
      X4LAN_SHA256.digest=function(data) hashed_data=data;return string.rep('b',64) end
    '''

    def test_native_hit_claims_section_stages_resolves_and_proposes(self):
        claim=inputs_ref.encode_hits([{'kind':1,'observe16':0,'projectile':'00000000000000b1','target':'0000000000176a13','point':[0,0,-40]}])
        mine=inputs_ref.encode_hits([{'kind':2,'observe16':1,'projectile':'00000000000000c1','target':'0000000000176a74','point':[0,0,8]}])
        pilot1,pilot2,local='01'+'a'*54,'01'+'c'*54,'01'+'1'*54
        blob1=inputs_ref.encode({'pilot':pilot1,'hits':claim})
        self.lua.execute(self.PILOT_PREREQUISITES+self.HIT_CLAIMS+"proposal_hits={[1]='%s'}" % mine)
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;state.inputs={'%s','%s'}" % (blob1,pilot2))
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(list(self.lua.globals().arms.values()),['shooter','shooter'])  # armed again after the UI reload
        order=list(self.lua.globals().order.values())
        proposed=inputs_ref.encode({'pilot':local,'hits':mine})
        self.assertEqual(order,['admit1:'+claim,'apply1:'+pilot1,'apply2:'+pilot2,'resolve1','capture','proposal1','propose:'+proposed])
        budget=list(self.lua.globals().budgets.values())[0]
        self.assertEqual(budget,2*(240-2-(2+28)-2))  # after the container header and the pilot section
        data=self.lua.globals().hashed_data
        self.assertIn('|HITS_1:1:1:00000000000000aa,1/b/c/applied',data)
        self.assertIn('staged=1/refused=0',data)  # the multiplexer's fold of the hits section
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('HIT_CLAIMS_ARMED policy=shooter' in line for line in lines))
        self.assertTrue(any('HIT_CLAIMS tick=1 HITS_1:1:1:' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        # Nothing admitted or due, nothing proposed: no row, the bare pilot record is proposed.
        self.lua.execute("order={};state.issued=2;state.inputs={'%s','%s'};update()" % (pilot1,pilot2))
        self.assertEqual(list(self.lua.globals().order.values()),['apply1:'+pilot1,'apply2:'+pilot2,'resolve2','capture','proposal2','propose:'+local])
        self.assertFalse(any('HIT_CLAIMS tick=2' in line for line in self.lua.globals().logs.values()))
        self.assertIn('|HITS_1:2:0:0000000000000000',self.lua.globals().hashed_data)
        # A refused hits section is identical on every client: logged, not fatal.
        self.lua.execute("admit_result=0;state.issued=3;state.inputs={'%s','%s'};update()" % (blob1,pilot2))
        self.assertTrue(any('HIT_CLAIMS_REFUSED tick=3 slot=1' in line for line in self.lua.globals().logs.values()))
        self.assertIn('staged=0/refused=1',self.lua.globals().hashed_data)
        self.lua.execute("state.active=0;state.completed=3;setmetatable(state,{__index=function() return 0 end});update()")
        self.assertTrue(any('HIT_CLAIMS_STOP armed=1 policy=shooter' in line for line in self.lua.globals().logs.values()))

    def test_hit_claim_events_are_written_on_held_status_ticks(self):
        claim=inputs_ref.encode_hits([{'kind':1,'observe16':0,'projectile':'00000000000000b1','target':'0000000000176a13','point':[0,0,-40]}])
        pilot1,pilot2='01'+'a'*54,'01'+'c'*54
        blob1=inputs_ref.encode({'pilot':pilot1,'hits':claim})
        self.lua.execute(self.PILOT_PREREQUISITES+self.HIT_CLAIMS+'proposal_hits={};X4LAN_CONFIG.native_gate_status_stride=2')
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;state.inputs={'%s','%s'}" % (pilot1,pilot2))
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        # Tick 3 is held (not among the first two, odd): its refused claim is still written at once.
        self.lua.execute("admit_result=0;state.issued=3;state.inputs={'%s','%s'};update()" % (blob1,pilot2))
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('HIT_CLAIMS_REFUSED tick=3 slot=1' in line for line in lines))
        self.assertTrue(any('PILOT_INPUTS tick=2 ' in line for line in lines))
        self.assertFalse(any('PILOT_INPUTS tick=3 ' in line for line in lines))
        # A refused claim is loud (reports/LOCKSTEP-DEFAULTS-20261101.txt): an ERROR row, nothing else is an error.
        self.assertTrue(any('ERROR HIT_CLAIMS_REFUSED tick=3 slot=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line and 'HIT_CLAIMS_REFUSED' not in line for line in lines))

    def test_pilot_fire_arms_and_adds_its_receipt_to_the_declared_state(self):
        for mode,expected in (('true','record'),("'script'",'script')):
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+'''
              X4LAN_CONFIG.native_gate_actor_rng_all=true
              X4LAN_CONFIG.native_gate_agent_rng=true
              X4LAN_CONFIG.native_gate_ship_rng=true
              X4LAN_CONFIG.native_gate_bullet_rng=true
              X4LAN_CONFIG.native_gate_bullet_cadence='every'
              X4LAN_CONFIG.native_gate_pilot_fire=%s
              local gate=package.loadlib('gate')();fire_arms={}
              gate.actor_rng_all=function() return 1 end
              gate.actor_rng_all_status=function() return 'armed=1' end
              gate.bullet_cadence=function(mode) return mode=='every' and 1 or 0 end
              gate.bullet_cadence_status=function() return 'mode=every' end
              gate.pilot_fire=function(m,slots,both) fire_arms[#fire_arms+1]=m;fire_both=both;return 1 end
              gate.pilot_fire_frame=function() return 'PFIRE_1:'..state.issued..':2:00000000000000ff' end
              gate.pilot_fire_status=function() return 'mode=record armed=1' end
            ''' % mode)
            lines=self.run_admitted([30,31])
            self.assertEqual(list(self.lua.globals().fire_arms.values()),[expected,expected])
            self.assertTrue(any('PILOT_FIRE_ARMED mode='+expected+' both=0' in line for line in lines))
            self.assertEqual(self.lua.globals().fire_both,0)
            self.assertIn('|PFIRE_1:31:2:00000000000000ff',self.lua.globals().hashed_data)
            self.assertFalse(any('ERROR' in line for line in lines))
        for case in ("X4LAN_CONFIG.native_gate_pilot_fire='always'","X4LAN_CONFIG.native_gate_pilot_fire=true;X4LAN_CONFIG.native_gate_actor_rng_all=nil",
                     "X4LAN_CONFIG.native_gate_pilot_fire=true;X4LAN_CONFIG.native_gate_bullet_cadence=nil",
                     "X4LAN_CONFIG.native_gate_pilot_fire=true;package.loadlib('gate')().pilot_fire=function() return 0 end"):
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+'''
              X4LAN_CONFIG.native_gate_actor_rng_all=true
              X4LAN_CONFIG.native_gate_agent_rng=true
              X4LAN_CONFIG.native_gate_ship_rng=true
              X4LAN_CONFIG.native_gate_bullet_rng=true
              X4LAN_CONFIG.native_gate_bullet_cadence='every'
              local gate=package.loadlib('gate')()
              gate.actor_rng_all=function() return 1 end
              gate.actor_rng_all_status=function() return 'armed=1' end
              gate.bullet_cadence=function() return 1 end
              gate.bullet_cadence_status=function() return 'mode=every' end
              gate.pilot_fire=function() return 1 end
              gate.pilot_fire_frame=function() return 'PFIRE_1:0:0:0' end
            '''+case)
            self.lua.execute(SOURCE);self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('pilot fire refused' in line for line in lines),case)
            self.assertEqual(self.lua.globals().loads,0,case)

    def test_hit_claims_refuse_invalid_settings_before_loading(self):
        cases=["X4LAN_CONFIG.native_gate_hit_claims='always'",
               "X4LAN_CONFIG.native_gate_hit_claims=1",
               "X4LAN_CONFIG.native_gate_bullet_cadence=nil",
               "X4LAN_CONFIG.native_gate_bullet_cadence='observe'",
               "package.loadlib('gate')().hit_claims=function() return 0 end",
               "package.loadlib('gate')().hit_claims_admit=nil",
               "X4LAN_CONFIG.native_gate_pilot_source='script';X4LAN_CONFIG.native_gate_pilot_delay=nil"]
        for case in cases:
            self.setUp()
            self.lua.execute(self.PILOT_PREREQUISITES+self.HIT_CLAIMS+case)
            self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('hit claims refused' in line for line in lines),case)
            self.assertEqual(self.lua.globals().loads,0,case)
        # Native claims without the pilot slots are refused; 'carry' (the Lua carrier) is not.
        self.setUp()
        self.lua.execute(self.HIT_CLAIMS)
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertTrue(any('hit claims refused: native claims need native_gate_pilot_inputs' in line for line in self.lua.globals().logs.values()))
        self.assertEqual(self.lua.globals().loads,0)

    def test_probe_strings_hashes_the_same_pilot_receipt(self):
        baseline=None
        for mode in ('nil',"'verify'","'fast'"):
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+'''
              X4LAN_CONFIG.native_gate_probe_strings=%s
              X4LAN_CONFIG.native_gate_pilot_ship_state=true
              reads=0
              package.loadlib('gate')().pilot_ship=function() reads=reads+1 end
            ''' % mode)
            lines=self.run_admitted([59,60])
            self.assertEqual(self.lua.globals().reads,4)
            data=self.lua.globals().hashed_data
            self.assertIn('|PILOT_1:1:0:0000000000000000|PILOT_SHIPS_1:',data)
            if mode=='nil':
                baseline=data
            else:
                self.assertEqual(data,baseline)
                self.assertTrue(any('PROBE_STRINGS tick=60' in s and 'receipts=2' in s and 'mismatch=0' in s for s in lines))

    def test_pilot_ship_state_enters_the_declared_state_every_tick(self):
        self.lua.execute(self.PILOT_SANDBOX+'''
          X4LAN_CONFIG.native_gate_pilot_ship_state=true
          local gate=package.loadlib('gate')()
          ships={[1]={41472,'00000000000ae79c'},[2]={41728,'0000000000176ad5'}}
          gate.pilot_ship=function(slot) local s=ships[slot];if s then return s[1],s[2] end end
          local ffi=require('ffi')
          ffi.new=function(kind,value) assert(kind=='UniverseID');return value end
          dead={}
          ffi.C.IsComponentOperational=function(id) return not dead[id] end
          ffi.C.GetObjectPositionInSector=function(id) return {x=id,y=0.5,z=-1,yaw=1,pitch=2,roll=3} end
          ConvertStringToLuaID=function(text) return 'lua'..text end
          GetComponentData=function(id,a,b) assert(a=='hullpercent' and b=='shieldpercent');return id=='lua41472' and 100 or 50,25 end
        ''')
        lines=self.run_admitted([1])
        row='PILOT_SHIPS_1:1/00000000000ae79c/41472/0.5/-1/1/2/3/100/25,2/0000000000176ad5/41728/0.5/-1/1/2/3/50/25'
        self.assertIn('|PILOT_1:1:0:0000000000000000|'+row,self.lua.globals().hashed_data)
        self.assertTrue(any('PILOT_SHIPS tick=1 1/00000000000ae79c/41472/' in line for line in lines))
        self.lua.execute("dead[41728]=true;ships[1]=nil;state.issued=2;update()")
        self.assertIn('PILOT_SHIPS_1:1/0000000000176a13/unresolved,2/0000000000176ad5/dead',self.lua.globals().hashed_data)
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))
        # One PC works out the place slot 2's ship is in (sector sharing): the others have an older state of it, so it is not
        # compared. The log keeps it and names the slot.
        self.lua.execute("""dead={};ships[1]={41472,'00000000000ae79c'}
          local gate=package.loadlib('gate')()
          gate.pilot_ship=function(slot) return ships[slot][1],ships[slot][2],slot==2 and 1 or 0 end
          state.issued=3;update()""")
        data=self.lua.globals().hashed_data
        self.assertIn('PILOT_SHIPS_1:1/00000000000ae79c/41472/0.5/-1/1/2/3/100/25,2/0000000000176ad5/owned',data)
        self.assertNotIn('41728',data)
        rows=[line for line in self.lua.globals().logs.values() if 'PILOT_SHIPS tick=3 ' in line]
        self.assertTrue(all(row.endswith('2/0000000000176ad5/41728/0.5/-1/1/2/3/50/25 owned=2') for row in rows),rows)
        # A ship that is lost there stays compared: it goes in one step on every PC.
        self.lua.execute('dead[41728]=true;state.issued=4;update()')
        self.assertIn(',2/0000000000176ad5/dead',self.lua.globals().hashed_data)
        # Without the option the declared state is unchanged.
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX)
        self.run_admitted([1])
        self.assertNotIn('PILOT_SHIPS',self.lua.globals().hashed_data)

    def test_pilot_block_orders_wraps_stock_order_entries_and_map_hotkeys_once(self):
        self.lua.execute(self.PILOT_SANDBOX+'''
          X4LAN_CONFIG.native_gate_pilot_block_orders=true
          stock={}
          local function entry(name) return function() stock[#stock+1]=name;return 1 end end
          interact={name='InteractMenu',orderAttack=entry('orderAttack'),orderMoveWait=entry('orderMoveWait'),
            buttonTravelMode=entry('buttonTravelMode'),buttonExternal=entry('buttonExternal'),ordering=entry('ordering'),
            orderIconText=entry('orderIconText')}
          map={name='MapMenu',orderMoveWait=entry('map.orderMoveWait'),buttonNewOrder=entry('buttonNewOrder'),
            orderAmountHelper=entry('orderAmountHelper'),
            hotkey=function(action) stock[#stock+1]='hotkey:'..action end}
          Menus={interact,map,{name='OptionsMenu',orderAttack=entry('options')}}
        ''')
        lines=self.run_admitted([1,2])
        self.lua.execute('''
          results={interact.orderAttack(1,2),interact.orderMoveWait(),interact.buttonTravelMode(true),interact.buttonExternal(),
            interact.ordering(),map.orderMoveWait(),map.buttonNewOrder()}
          map.hotkey('INPUT_ACTION_ADDON_DETAILMONITOR_A_SHIFT');map.hotkey('INPUT_ACTION_ADDON_DETAILMONITOR_TRAVELMODE')
          map.hotkey('INPUT_ACTION_ADDON_DETAILMONITOR_SETA');map.hotkey('INPUT_ACTION_ADDON_DETAILMONITOR_T')
          Menus[3].orderAttack()
          helpers={interact.orderIconText('Attack'),map.orderAmountHelper(1,2,3)}
        ''')
        # Blocked entries return 0 and never reach the stock code; others still run.
        self.assertEqual(list(self.lua.globals().stock.values()),['buttonExternal','ordering','hotkey:INPUT_ACTION_ADDON_DETAILMONITOR_T','options',
                                                                  'orderIconText','orderAmountHelper'])
        # ...and what is named order... and orders nothing stays the menu's own: the interact menu's icon text, the
        # trade menu's amount helper (blocked until 17 Nov: entries began with a 0, the trade sliders set nothing)
        self.assertEqual(list(self.lua.globals().helpers.values()),[1,1])
        self.assertEqual(list(self.lua.globals().results.values()),[0,0,0,1,1,0,0])
        lines=list(self.lua.globals().logs.values())
        self.assertEqual(sum('PILOT_ORDERS_BLOCKED menu=InteractMenu entries=3' in line for line in lines),1)  # wrapped once
        self.assertEqual(sum('PILOT_ORDERS_BLOCKED menu=MapMenu entries=3' in line for line in lines),1)
        for entry in ('menu=InteractMenu entry=orderAttack','menu=MapMenu entry=hotkey:INPUT_ACTION_ADDON_DETAILMONITOR_SETA'):
            self.assertTrue(any('PILOT_ORDER_BLOCKED '+entry in line for line in lines),entry)
        self.assertFalse(any('ERROR' in line for line in lines))
        # Without the option the menus stay untouched.
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+"called=0;Menus={{name='MapMenu',orderMoveWait=function() called=called+1;return 1 end}}")
        self.run_admitted([1]);self.lua.execute('Menus[1].orderMoveWait()')
        self.assertEqual(self.lua.globals().called,1)

    def test_pilot_native_observation_logs_the_native_record_next_to_the_capture(self):
        self.lua.execute(self.PILOT_SANDBOX+'''
          X4LAN_CONFIG.native_gate_pilot_capture=true
          X4LAN_CONFIG.native_gate_pilot_observe_native=true
          local gate=package.loadlib('gate')()
          gate.pilot_capture=function() return string.rep('1',56) end
          native=0;gate.pilot_native_capture=function() native=native+1;if native==1 then return string.rep('2',56) end;return nil,'no_player_controller' end
        ''')
        lines=self.run_admitted([1,2])
        self.assertTrue(any('PILOT_CAPTURE tick=1 record='+'1'*56+' native='+'2'*56 in line for line in lines))
        self.assertTrue(any('PILOT_CAPTURE tick=2 record='+'1'*56+' native_refused=no_player_controller' in line for line in lines))
        self.assertNotIn('2'*56,self.lua.globals().hashed_data)
        for case in ("X4LAN_CONFIG.native_gate_pilot_capture=nil","package.loadlib('gate')().pilot_native_capture=nil",
                     "X4LAN_CONFIG.native_gate_pilot_observe_native='yes'"):
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+"""
              X4LAN_CONFIG.native_gate_pilot_capture=true
              X4LAN_CONFIG.native_gate_pilot_observe_native=true
              package.loadlib('gate')().pilot_native_capture=function() return string.rep('2',56) end
            """+case)
            self.lua.execute(SOURCE);self.lua.execute('update()')
            self.assertTrue(any('pilot native observation' in line for line in self.lua.globals().logs.values()),case)
            self.assertEqual(self.lua.globals().loads,0,case)

    PILOT_NATIVE = '''
      X4LAN_CONFIG.native_gate_pilot_suppress_local=true
      X4LAN_CONFIG.native_gate_pilot_capture=true
      local gate=package.loadlib('gate')();native_calls={};refusal_calls=0
      gate.pilot_capture=function() return string.rep('1',56) end
      gate.pilot_native=function(requests) native_calls[#native_calls+1]=requests;return 1 end
      gate.pilot_native_refusals=function()
        refusal_calls=refusal_calls+1
        if refusal_calls==1 then return '1:action:0x12f:TOGGLE_TRAVEL_MODE:1,1:range:0x11:FIRE_PRIMARY_WEAPON:-1' end
      end
    '''

    def test_pilot_native_controls_arm_per_client_and_log_refusals(self):
        self.lua.execute(self.PILOT_SANDBOX+self.PILOT_NATIVE+"X4LAN_CONFIG.native_gate_pilot_capture_source={'native','device'}"
                         +";X4LAN_CONFIG.native_gate_pilot_device={nil,'xinput'}")
        lines=self.run_admitted([1,2])
        self.assertEqual(list(self.lua.globals().native_calls.values()),[1,1])  # armed again after the UI reload
        self.assertEqual(len(self.lua.globals().device_calls),0)
        self.assertTrue(any('PILOT_NATIVE_ARMED slot=1 requests=1' in line for line in lines))
        refused=[line for line in lines if 'PILOT_NATIVE_REFUSED' in line]
        self.assertEqual(len(refused),2)
        self.assertIn('PILOT_NATIVE_REFUSED tick=1 kind=action id=0x12f input=TOGGLE_TRAVEL_MODE value=1',refused[0])
        self.assertIn('PILOT_NATIVE_REFUSED tick=1 kind=range id=0x11 input=FIRE_PRIMARY_WEAPON value=-1',refused[1])
        self.assertEqual(self.lua.globals().refusal_calls,2)
        self.assertNotIn('TOGGLE_TRAVEL_MODE',self.lua.globals().hashed_data)
        # Refused inputs are loud: ERROR rows (the info line at most every 90 ticks), nothing else is an error.
        self.assertTrue(all('ERROR PILOT_NATIVE_REFUSED' in line for line in refused))
        self.assertFalse(any('ERROR' in line and 'PILOT_NATIVE_REFUSED' not in line for line in lines))
        # The other client of the same table arms the device sampler; requests=false keeps the channels.
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+self.PILOT_NATIVE+"X4LAN_CONFIG.slot='p2';X4LAN_CONFIG.native_gate_pilot_capture_source={'native','device'}"
                         +";X4LAN_CONFIG.native_gate_pilot_device={nil,'xinput'}")
        lines=self.run_admitted([1])
        self.assertEqual(len(self.lua.globals().native_calls),0)
        self.assertEqual(list(self.lua.globals().device_calls.values()),['xinput:0:0','xinput:0:0'])
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+self.PILOT_NATIVE+"X4LAN_CONFIG.native_gate_pilot_capture_source='native'"
                         +";X4LAN_CONFIG.native_gate_pilot_native_requests=false")
        lines=self.run_admitted([1])
        self.assertEqual(list(self.lua.globals().native_calls.values()),[0,0])
        self.assertTrue(any('PILOT_NATIVE_ARMED slot=1 requests=0' in line for line in lines))
        # Without the option nothing is armed and no refusal is drained.
        self.setUp()
        self.lua.execute(self.PILOT_SANDBOX+self.PILOT_NATIVE)
        lines=self.run_admitted([1])
        self.assertEqual(len(self.lua.globals().native_calls),0);self.assertEqual(self.lua.globals().refusal_calls,0)

    def test_pilot_native_controls_refuse_invalid_settings_before_loading(self):
        cases=["X4LAN_CONFIG.native_gate_pilot_capture_source='keys'",
               "X4LAN_CONFIG.native_gate_pilot_capture_source='device'",
               "X4LAN_CONFIG.native_gate_pilot_capture_source='native';X4LAN_CONFIG.native_gate_pilot_device='kbm'",
               "X4LAN_CONFIG.native_gate_pilot_capture_source='native';X4LAN_CONFIG.native_gate_pilot_suppress_local=nil",
               "X4LAN_CONFIG.native_gate_pilot_capture_source='native';X4LAN_CONFIG.native_gate_pilot_capture=nil",
               "X4LAN_CONFIG.native_gate_pilot_capture_source='native';X4LAN_CONFIG.native_gate_pilot_native_requests='yes'",
               "X4LAN_CONFIG.native_gate_pilot_capture_source='native';package.loadlib('gate')().pilot_native=nil",
               "X4LAN_CONFIG.native_gate_pilot_capture_source='native';package.loadlib('gate')().pilot_native=function() return 0 end"]
        for case in cases:
            self.setUp()
            self.lua.execute(self.PILOT_SANDBOX+self.PILOT_NATIVE+case)
            self.lua.execute(SOURCE);self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('pilot capture source' in line or 'pilot native controls refused' in line or 'pilot inputs refused' in line
                                for line in lines),case)
            self.assertEqual(self.lua.globals().loads,0,case)

    def test_battle_engage_false_keeps_the_fixture_idle(self):
        for setting,expected in (('nil',['Engage']),('false',[])):
            self.setUp()
            self.lua.execute(f'''
              X4LAN_CONFIG.native_gate_hash='battle'
              X4LAN_CONFIG.native_gate_battle_engage={setting}
              events={{}};AddUITriggeredEvent=function(screen,control) events[#events+1]=control end
            ''')
            self.run_admitted([10])
            self.assertEqual(list(self.lua.globals().events.values()),expected)
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_battle_engage=true")
        with self.assertRaises(LuaError):self.lua.execute(SOURCE)

    def test_travel_snapshot_excludes_inline_mode_and_requires_its_prerequisites(self):
        for serial,mask,inline,value in (('false','3','nil','true'),('true','1','nil','true'),('true','3','true','true'),('true','3','nil',"'1'")):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=%s
              X4LAN_CONFIG.native_gate_path_determinism=%s
              X4LAN_CONFIG.native_gate_travel_determinism=%s
              X4LAN_CONFIG.native_gate_travel_snapshot=%s
              local gate=package.loadlib('gate')()
              gate.path_determinism=function() return 1 end
              gate.travel_determinism=function() return 1 end
              gate.travel_snapshot=function() snapshot_calls=(snapshot_calls or 0)+1;return 1 end
            ''' % (serial,mask,inline,value))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertIsNone(self.lua.globals().snapshot_calls);self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('refused' in line for line in self.lua.globals().logs.values()))

    def test_render_rng_split_arms_before_loading_and_logs_every_admitted_tick(self):
        for value,mode in (('true','split'),("'observe'",'observe')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_render_rng_split=%s
              local gate=package.loadlib('gate')();modes={}
              gate.render_rng_split=function(mode) modes[#modes+1]=mode;return 1 end
              gate.render_rng_split_status=function() return 'mode=%s armed=1 installed=1 frame=0 calls=3 failures=0' end
              local load=LoadGame;LoadGame=function(slot) assert(#modes==1);load(slot) end
            ''' % (value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode,mode]) # identical rerun after the UI reload
            self.lua.execute('%sstate.active=0;state.reason=1;update()' % STOP_FIELDS)
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('RENDER_RNG_SPLIT_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('RENDER_RNG_SPLIT tick=1 mode='+mode+' armed=1' in line for line in lines))
            self.assertTrue(any('RENDER_RNG_SPLIT_STOP mode='+mode in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_sample_profile_arms_logs_ticks_and_rows_at_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_sample_profile=2
          local gate=package.loadlib('gate')();periods={}
          gate.sample_profile=function(ms,...) assert(select('#',...)==0);periods[#periods+1]=ms;return 1 end
          gate.sample_profile_status=function() return 'armed=1 period_ms=2 modules=90 samples=7 step=5 stage=sampling' end
          local rows={'index=0 kind=mark label=moveworker_run rva=ef4400 count=7 step=5','index=1 kind=inner rva=ba600 site=0 count=3 step=3'}
          gate.sample_profile_row=function(i) return rows[i+1] end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().periods.values()),[2]);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.lua.execute('%sstate.active=0;state.reason=1;update()' % STOP_FIELDS)
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('SAMPLE_PROFILE_ARMED ms=2' in line for line in lines))
        self.assertTrue(any('SAMPLE_PROFILE tick=1 armed=1 period_ms=2' in line for line in lines))
        self.assertTrue(any('SAMPLE_PROFILE_STOP armed=1' in line for line in lines))
        self.assertTrue(any('SAMPLE_PROFILE_ROW index=0 kind=mark label=moveworker_run' in line for line in lines))
        self.assertTrue(any('SAMPLE_PROFILE_ROW index=1 kind=inner rva=ba600' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_sample_profile=0","X4LAN_CONFIG.native_gate_sample_profile=51",
                       "X4LAN_CONFIG.native_gate_sample_profile=2.5","X4LAN_CONFIG.native_gate_sample_profile='2'",
                       "X4LAN_CONFIG.native_gate_sample_profile=true","X4LAN_CONFIG.native_gate_sample_profile=2;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.sample_profile=function() return native or 1 end
              gate.sample_profile_status=function() return 'stage=tables' end
              gate.sample_profile_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('sample profile refused stage=tables' in line for line in self.lua.globals().logs.values()),config)

    def test_render_rng_split_refuses_unknown_modes_and_native_refusal(self):
        for value,native in (("'yes'",1),('1',1),("'SPLIT'",1),('true',0)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_render_rng_split=%s
              local gate=package.loadlib('gate')()
              gate.render_rng_split=function(mode) split_calls=(split_calls or 0)+1;return %d end
              gate.render_rng_split_status=function() return 'mode=off' end
            ''' % (value,native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('render RNG split refused' in line for line in self.lua.globals().logs.values()))
            self.assertEqual(self.lua.globals().split_calls,1 if value=='true' else None)

    def test_bullet_cadence_arms_before_loading_and_logs_every_admitted_tick(self):
        for value,mode,module in (('true','every','rng'),("'every'",'every','diag'),("'observe'",'observe','rng')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_bullet_%s=true
              X4LAN_CONFIG.native_gate_bullet_cadence=%s
              local gate=package.loadlib('gate')();modes={}
              gate.bullet_cadence=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.bullet_cadence_status=function() return 'mode=%s armed=1 installed=1 site=33eb frame='..state.issued..' failures=0' end
              gate.bullet=function() return 0 end;gate.bullet_clear=function() return 1 end
              local load=LoadGame;LoadGame=function(slot) assert(#modes==1);load(slot) end
            ''' % (module,value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode,mode]) # identical rerun after the UI reload
            bullet_stop='state.bullet_calls=0;state.bullet_created=0;state.bullet_restored=1;state.bullet_failures=0;state.bullet_unknown=0;state.bullet_outside=0;state.bullet_unsupported=0;'
            self.lua.execute('%s%sstate.active=0;state.reason=1;update()' % (STOP_FIELDS,bullet_stop))
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('BULLET_CADENCE_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('BULLET_CADENCE tick=1 mode='+mode+' armed=1 installed=1 site=33eb frame=1' in line for line in lines))
            self.assertTrue(any('BULLET_CADENCE_STOP mode='+mode in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_bullet_cadence_requires_a_known_mode_the_bullet_module_and_native_acceptance(self):
        for value,module,native,called in (("'yes'",'rng',1,False),('1',"rng",1,False),("'EVERY'",'rng',1,False),
                                           ('true',None,1,False),("'observe'",None,1,False),('true','rng',0,True)):
            self.setUp()
            self.lua.execute('''
              %s
              X4LAN_CONFIG.native_gate_bullet_cadence=%s
              local gate=package.loadlib('gate')()
              gate.bullet_cadence=function(mode) cadence_calls=(cadence_calls or 0)+1;return %d end
              gate.bullet_cadence_status=function() return 'mode=off' end
            ''' % ('X4LAN_CONFIG.native_gate_bullet_%s=true' % module if module else '',value,native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('bullet cadence refused' in line for line in self.lua.globals().logs.values()))
            self.assertEqual(self.lua.globals().cadence_calls,1 if called else None)

    def test_nav_cadence_arms_before_loading_and_logs_every_admitted_tick(self):
        for value,mode,module in (('true','far','rng'),("'every'",'every','initial_refresh'),("'observe'",'observe','rng')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_nav_%s=true
              X4LAN_CONFIG.native_gate_nav_cadence=%s
              local gate=package.loadlib('gate')();modes={}
              gate.nav_cadence=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.nav_cadence_status=function() return 'mode=%s armed=1 installed=1 sites=05eb:14eb:9066:17eb frame='..state.issued..' failures=0' end
              local load=LoadGame;LoadGame=function(slot) assert(#modes==1);load(slot) end
            ''' % (module,value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode,mode]) # identical rerun after the UI reload
            self.lua.execute('%sstate.active=0;state.reason=1;update()' % STOP_FIELDS)
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('NAV_CADENCE_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('NAV_CADENCE tick=1 mode='+mode+' armed=1 installed=1 sites=05eb:14eb:9066:17eb frame=1' in line for line in lines))
            self.assertTrue(any('NAV_CADENCE_STOP mode='+mode in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_actor_rng_all_arms_before_loading_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_agent_rng=true
          X4LAN_CONFIG.native_gate_ship_rng=true
          X4LAN_CONFIG.native_gate_actor_rng_all=true
          local gate=package.loadlib('gate')();arms=0
          gate.actor_rng_all=function(...) assert(select('#',...)==0);arms=arms+1;return 1 end
          gate.actor_rng_all_status=function() return 'armed=1 frames='..state.issued..' last_tick='..state.issued..' table_full=0 failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(arms==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual((self.lua.globals().arms, self.lua.globals().loads), (1, 1))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arms, 2)  # identical rerun after the UI reload
        identity = ('state.world_identity_calls=0;state.world_identity_count=0;state.world_identity_late=0;'
                    'state.world_identity_restored=1;state.world_identity_failures=0;')
        self.lua.execute('%s%sstate.active=0;state.reason=1;update()' % (STOP_FIELDS, identity))
        lines = list(self.lua.globals().logs.values())
        self.assertTrue(any('ACTOR_RNG_ALL_ARMED' in line for line in lines))
        self.assertTrue(any('ACTOR_RNG_ALL tick=1 armed=1 frames=1 last_tick=1' in line for line in lines))
        self.assertTrue(any('ACTOR_RNG_ALL_STOP armed=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_ship_sound_rng_arms_before_loading_and_logs_every_admitted_tick(self):
        for value,mode in (('true','split'),("'split'",'split'),("'observe'",'observe')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_ship_sound_rng=%s
              local gate=package.loadlib('gate')();modes={}
              gate.ship_sound_rng=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.ship_sound_rng_status=function() return 'mode=%s installed=1 frame=1 calls=2 drew=1 draws=3' end
            ''' % (value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('SHIP_SOUND_RNG_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('SHIP_SOUND_RNG tick=1 mode=%s installed=1' % mode in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_ship_sound_rng='drop'","X4LAN_CONFIG.native_gate_ship_sound_rng='split';native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.ship_sound_rng=function() return native or 1 end
              gate.ship_sound_rng_status=function() return 'mode=split' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('ship sound RNG refused' in line for line in self.lua.globals().logs.values()))

    def test_player_timer_arms_before_loading_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_player_timer=true
          local gate=package.loadlib('gate')();calls=0
          gate.player_timer=function(...) assert(select('#',...)==0);calls=calls+1;return 1 end
          gate.player_timer_status=function() return 'installed=1 calls=3 admitted=1 rebased=1 first=1' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('PLAYER_TIMER_ARMED' in line for line in lines))
        self.assertTrue(any('PLAYER_TIMER tick=1 installed=1 calls=3 admitted=1 rebased=1 first=1' in line for line in lines))
        self.lua.execute('state.active=0;state.reason=1;update()')
        self.assertTrue(any('PLAYER_TIMER_STOP installed=1' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_player_timer='rebase'","X4LAN_CONFIG.native_gate_player_timer=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.player_timer=function() return native or 1 end
              gate.player_timer_status=function() return 'stage=pins' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('player timer refused' in line for line in self.lua.globals().logs.values()))

    def test_hazard_check_arms_after_the_player_timer_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_player_timer=true;X4LAN_CONFIG.native_gate_hazard_check=true
          local gate=package.loadlib('gate')();order={}
          gate.player_timer=function() order[#order+1]='timer';return 1 end
          gate.player_timer_status=function() return 'installed=1' end
          gate.hazard_check=function(...) assert(select('#',...)==0);order[#order+1]='hazard';return 1 end
          gate.hazard_check_status=function() return 'installed=1 calls=2 admitted=1 blocked=1 checks=1' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()), ['timer', 'hazard']);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('HAZARD_CHECK_ARMED installed=1' in line for line in lines))
        self.assertTrue(any('HAZARD_CHECK tick=1 installed=1 calls=2 admitted=1 blocked=1 checks=1' in line for line in lines))
        self.lua.execute('state.active=0;state.reason=1;update()')
        self.assertTrue(any('HAZARD_CHECK_STOP installed=1' in line for line in self.lua.globals().logs.values()))
        # refused: without the player timer, another value, or the gate's refusal
        for config in ("X4LAN_CONFIG.native_gate_hazard_check=true", "X4LAN_CONFIG.native_gate_player_timer=true;X4LAN_CONFIG.native_gate_hazard_check='grid'",
                       "X4LAN_CONFIG.native_gate_player_timer=true;X4LAN_CONFIG.native_gate_hazard_check=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.player_timer=function() return 1 end
              gate.player_timer_status=function() return 'installed=1' end
              gate.hazard_check=function() return native or 1 end
              gate.hazard_check_status=function() return 'stage=pins' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('hazard check refused' in line for line in self.lua.globals().logs.values()))

    def test_warp_exit_arms_on_the_linux_gate_only(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_warp_exit=true
          local gate=package.loadlib('gate')();calls=0
          gate.platform=function() return 'linux' end
          gate.warp_exit=function(...) assert(select('#',...)==0);calls=calls+1;return 1 end
          gate.warp_exit_status=function() return 'installed=1 restored=0 calls=1 failures=0 state=1 pin=1 stage=armed' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('WARP_EXIT_ARMED' in line for line in lines))
        self.assertTrue(any('WARP_EXIT tick=1 installed=1 restored=0 calls=1' in line for line in lines))
        self.lua.execute('state.active=0;state.reason=1;update()')
        self.assertTrue(any('WARP_EXIT_STOP installed=1' in line for line in self.lua.globals().logs.values()))
        # Windows keeps its own order: nothing to arm, no status lines.
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_warp_exit=true
          local gate=package.loadlib('gate')()
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        self.assertFalse(any('WARP_EXIT' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_warp_exit='order'","X4LAN_CONFIG.native_gate_warp_exit=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.platform=function() return 'linux' end
              gate.warp_exit=function() return native or 1 end
              gate.warp_exit_status=function() return 'stage=pins' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('warp exit refused' in line for line in self.lua.globals().logs.values()))

    def test_warp_rng_arms_before_loading_and_drains_rows_every_admitted_tick(self):
        for value,mode in (('true','split'),("'split'",'split'),("'observe'",'observe')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=true
              X4LAN_CONFIG.native_gate_warp_rng=%s
              local gate=package.loadlib('gate')();modes={}
              gate.warp_rng=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.warp_rng_status=function() return 'mode=%s installed=1 calls=1 admitted=1' end
              rows={'index=0 tick=1 key=s:00000000000add39 ordinal=1 space=000000000013e75f flag=1 direction=0 keyed=1 natural=1 word=2 draws=2'}
              gate.warp_rng_row=function(i) return rows[i+1] end
            ''' % (value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update();update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('WARP_RNG_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('WARP_RNG tick=1 mode=%s installed=1' % mode in line for line in lines))
            self.assertEqual(sum('WARP_RNG_ROW index=0 tick=1 key=s:00000000000add39 ordinal=1' in line for line in lines),1)
        for config in ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_warp_rng='key'",
                       "X4LAN_CONFIG.native_gate_warp_rng=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_warp_rng=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.warp_rng=function() return native or 1 end
              gate.warp_rng_status=function() return 'stage=pins' end
              gate.warp_rng_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('warp RNG refused' in line for line in self.lua.globals().logs.values()),config)

    def test_physics_trace_children_arm_after_the_trace_and_drain_child_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_physics_trace=0
          X4LAN_CONFIG.native_gate_physics_trace_children=3
          local gate=package.loadlib('gate')();order={}
          gate.physics_trace=function(rows) order[#order+1]='trace:'..rows;return 1 end
          gate.physics_trace_children=function(t,from,...) assert(select('#',...)==0);order[#order+1]='children:'..t..':'..from;return 1 end
          gate.physics_trace_status=function() return 'installed=1 child_ticks=3' end
          rows={[3]={'index=0 tick=1 step=1 scene=0 key=0000000000074f4a klass=0 which=0 child=0/2 class=02a2ad00'}}
          gate.physics_trace_row=function(kind,i,f) return rows[kind] and rows[kind][i+1] end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values()),['trace:0','children:3:1'])
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update();state.issued=2;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('PHYSICS_TRACE_CHILDREN_ARMED ticks=3 from=1' in line for line in lines))
        self.assertEqual(sum('PHYSICS_CHILD index=0 tick=1 step=1 scene=0 key=0000000000074f4a' in line for line in lines),1)
        for config in ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace_children=3",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=0;X4LAN_CONFIG.native_gate_physics_trace_children=0",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=0;X4LAN_CONFIG.native_gate_physics_trace_children=3601",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=0;X4LAN_CONFIG.native_gate_physics_trace_children=3;X4LAN_CONFIG.native_gate_physics_trace_children_from=4",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=0;X4LAN_CONFIG.native_gate_physics_trace_children_from=1",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=0;X4LAN_CONFIG.native_gate_physics_trace_children=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=0;X4LAN_CONFIG.native_gate_physics_trace_children=3;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.physics_trace=function() return 1 end
              gate.physics_trace_children=function() return native or 1 end
              gate.physics_trace_status=function() return 'stage=armed' end
              gate.physics_trace_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('physics trace children refused' in line for line in self.lua.globals().logs.values()),config)

    def test_physics_trace_children_window_and_saved_body_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_physics_trace=900
          X4LAN_CONFIG.native_gate_physics_trace_children=700
          X4LAN_CONFIG.native_gate_physics_trace_children_from=600
          X4LAN_CONFIG.native_gate_physics_trace_saved=true
          local gate=package.loadlib('gate')();order={}
          gate.physics_trace=function(rows) order[#order+1]='trace:'..rows;return 1 end
          gate.physics_trace_children=function(t,from) order[#order+1]='children:'..t..':'..from;return 1 end
          gate.physics_trace_saved=function(...) assert(select('#',...)==0);order[#order+1]='saved';return 1 end
          gate.physics_trace_status=function() return 'installed=1' end
          gate.physics_trace_row=function() return nil end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values()),['trace:900','children:700:600','saved'])
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('PHYSICS_TRACE_CHILDREN_ARMED ticks=700 from=600' in line for line in lines))
        self.assertTrue(any('PHYSICS_TRACE_SAVED_ARMED rows=900' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=0;X4LAN_CONFIG.native_gate_physics_trace_saved=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace_saved=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=900;X4LAN_CONFIG.native_gate_physics_trace_saved=1",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=900;X4LAN_CONFIG.native_gate_physics_trace_saved=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.physics_trace=function() return 1 end
              gate.physics_trace_saved=function() return native or 1 end
              gate.physics_trace_status=function() return 'stage=armed' end
              gate.physics_trace_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('physics trace saved rows refused' in line for line in self.lua.globals().logs.values()),config)

    def test_tempzone_order_arms_before_loading_and_logs_status_and_rows_every_admitted_tick(self):
        for value,mode,tsnap in (('true','order',True),("'order'",'order',True),("'observe'",'observe',False)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=true
              X4LAN_CONFIG.native_gate_serial_pathing=true
              X4LAN_CONFIG.native_gate_path_determinism=3
              X4LAN_CONFIG.native_gate_travel_snapshot=%s
              X4LAN_CONFIG.native_gate_tempzone_order=%s
              local gate=package.loadlib('gate')();modes={}
              gate.path_determinism=function() return 1 end
              gate.path_determinism_status=function() return 'armed=1 mask=3' end
              gate.travel_snapshot=function() return 1 end
              gate.travel_snapshot_status=function() return 'armed=1 installed=1 read=1 tick=1 failures=0' end
              gate.tempzone_order=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.tempzone_order_status=function() return 'mode=%s installed=1 passes=1 blocks=1' end
              rows={'index=0 tick=1 kind=grant site=e91241 thread=moveworker sector=s:0000000000000010 pos=1,2,3 zone=88001 active=0 n=3 set=1 draws=0'}
              gate.tempzone_order_row=function(i) return rows[i+1] end
            ''' % (tsnap and 'true' or 'nil',value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update();update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('TEMPZONE_ORDER_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('TEMPZONE_ORDER tick=1 mode=%s installed=1' % mode in line for line in lines))
            self.assertEqual(sum('TEMPZONE_ROW index=0 tick=1 kind=grant site=e91241' in line for line in lines),1)
            self.lua.execute('state.active=0;state.reason=144;update()')
            self.assertTrue(any('TEMPZONE_ORDER_STOP mode='+mode in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_tempzone_order='sort'",
                       "X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_tempzone_order='observe'",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_tempzone_order='observe'",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_tempzone_order=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_tempzone_order='observe';native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.tempzone_order=function() return native or 1 end
              gate.tempzone_order_status=function() return 'stage=pins' end
              gate.tempzone_order_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('tempzone order refused' in line for line in self.lua.globals().logs.values()),config)

    def test_tempzone_live_arms_after_tempzone_order_and_refuses_without_order_or_binding(self):
        # The Windows gate's binding takes no argument; the Linux gate has none.
        self.tempzone_part_arms_after_tempzone_order('live')

    def test_tempzone_near_arms_after_tempzone_order_and_refuses_without_order_or_binding(self):
        self.tempzone_part_arms_after_tempzone_order('near')

    def tempzone_part_arms_after_tempzone_order(self, part):
        config = '''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_serial_pathing=true
          X4LAN_CONFIG.native_gate_path_determinism=3
          X4LAN_CONFIG.native_gate_travel_snapshot=true
          X4LAN_CONFIG.native_gate_tempzone_order=%s
          X4LAN_CONFIG.native_gate_tempzone_PART=true
          local gate=package.loadlib('gate')()
          calls={}
          gate.path_determinism=function() return 1 end
          gate.path_determinism_status=function() return 'armed=1 mask=3' end
          gate.travel_snapshot=function() return 1 end
          gate.travel_snapshot_status=function() return 'armed=1 installed=1 read=1 tick=1 failures=0' end
          gate.tempzone_order=function(mode) calls[#calls+1]='order:'..mode;return 1 end
          gate.tempzone_order_status=function() return 'mode=order installed=1 live=1' end
          gate.tempzone_order_row=function() return nil end
          %s
        '''.replace('PART', part)
        binding = "gate.tempzone_PART=function(...) assert(select('#',...)==0);calls[#calls+1]='PART';return %s end".replace('PART', part)
        self.setUp()
        self.lua.execute(config % ("'order'", binding % '1'))
        self.lua.execute(SOURCE)
        self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().calls.values()), ['order:order', part])
        self.assertEqual(self.lua.globals().loads, 1)
        self.assertTrue(any('TEMPZONE_%s_ARMED' % part.upper() in line for line in self.lua.globals().logs.values()))
        for mode, gate_binding in (("'observe'", binding % '1'), ("'order'", ''), ("'order'", binding % '0')):
            with self.subTest(mode=mode, binding=gate_binding):
                self.setUp()
                self.lua.execute(config % (mode, gate_binding))
                self.lua.execute(SOURCE)
                self.lua.execute('update();update();update()')
                self.assertEqual(self.lua.globals().loads, 0)
                self.assertTrue(any('tempzone %s refused' % part in line for line in self.lua.globals().logs.values()))

    def test_path_transforms_arm_before_loading_and_log_status_and_rows_every_admitted_tick(self):
        for mode in ('sim','observe'):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=true
              X4LAN_CONFIG.native_gate_path_transforms='%s'
              local gate=package.loadlib('gate')();modes={}
              gate.path_transforms=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.path_transforms_status=function() return 'mode=%s installed=1 restored=0 stage=armed diverted=4' end
              rows={'index=0 tick=1 site=walk_end mode=%s a=0000000000176ad5/0/0 b=000000000013e75f/0/0 differs=0'}
              gate.path_transforms_row=function(i) return rows[i+1] end
            ''' % (mode,mode,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update();update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('PATH_TRANSFORMS_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('PATH_TRANSFORMS tick=1 mode=%s installed=1' % mode in line for line in lines))
            self.assertEqual(sum('PATH_TRANSFORMS_ROW index=0 tick=1 site=walk_end' in line for line in lines),1)
            self.lua.execute('state.active=0;state.reason=180;update()')
            self.assertTrue(any('PATH_TRANSFORMS_STOP mode='+mode in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_path_transforms='sim'",
                       "X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_path_transforms=true",
                       "X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_path_transforms='view'",
                       "X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_path_transforms='sim';native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.path_transforms=function() return native or 1 end
              gate.path_transforms_status=function() return 'stage=pins' end
              gate.path_transforms_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('path transforms refused' in line for line in self.lua.globals().logs.values()),config)

    def test_body_pose_arms_before_loading_and_logs_status_and_rows_every_admitted_tick(self):
        for mode in ('sim','observe'):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_body_pose='%s'
              local gate=package.loadlib('gate')();modes={}
              gate.body_pose=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.body_pose_status=function() return 'mode=%s installed=1 restored=0 stage=armed diverted=2' end
              rows={'index=0 tick=1 kind=%s a=0000000000176ad5/0/0 b=000000000013e75f/0/0 ctrl=02c3f5f0 differs=0',
                    'index=1 tick=1 kind=%s a=0000000000176ad5/0/0 b=000000000013e75f/0/0 ctrl=02c3f5f0 differs=0'}
              gate.body_pose_row=function(i) return rows[i+1] end
            ''' % (mode,mode,mode,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update();update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('BODY_POSE_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('BODY_POSE tick=1 mode=%s installed=1' % mode in line for line in lines))
            self.assertEqual(sum('BODY_POSE_ROW index=0 tick=1 kind='+mode in line for line in lines),1)
            self.assertEqual(sum('BODY_POSE_ROW index=1 tick=1 kind='+mode in line for line in lines),1)
            self.lua.execute('state.active=0;state.reason=181;update()')
            self.assertTrue(any('BODY_POSE_STOP mode='+mode in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_body_pose=true",
                       "X4LAN_CONFIG.native_gate_body_pose='view'",
                       "X4LAN_CONFIG.native_gate_body_pose='sim';native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.body_pose=function() return native or 1 end
              gate.body_pose_status=function() return 'stage=pins' end
              gate.body_pose_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('body pose refused' in line for line in self.lua.globals().logs.values()),config)

    def test_actor_rng_rows_arm_after_the_all_ship_rng_and_drain_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_agent_rng=true
          X4LAN_CONFIG.native_gate_ship_rng=true
          X4LAN_CONFIG.native_gate_actor_rng_all=true
          X4LAN_CONFIG.native_gate_actor_rng_rows=true
          local gate=package.loadlib('gate')();order={};rows={'index=0 tick=1 path=ship id=00000000000ae79c draws=1'}
          gate.actor_rng_all=function() order[#order+1]='all';return 1 end
          gate.actor_rng_all_status=function() return 'armed=1 frames=1' end
          gate.actor_rng_rows=function(...) assert(select('#',...)==0);order[#order+1]='rows';return 1 end
          gate.actor_rng_row=function(i) return rows[i+1] end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()),['all','rows']);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('ACTOR_RNG_ROWS_ARMED' in line for line in lines))
        self.assertTrue(any('ACTOR_RNG_ROW index=0 tick=1 path=ship id=00000000000ae79c draws=1' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_actor_rng_rows=true",'actor RNG rows need native_gate_actor_rng_all'),
                           ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_agent_rng=true;X4LAN_CONFIG.native_gate_ship_rng=true;"
                            "X4LAN_CONFIG.native_gate_actor_rng_all=true;X4LAN_CONFIG.native_gate_actor_rng_rows=true;native=0",'actor RNG rows refused')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.actor_rng_all=function() return 1 end
              gate.actor_rng_all_status=function() return 'armed=1' end
              gate.actor_rng_rows=function() return native or 1 end
              gate.actor_rng_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_actor_rng_all_requires_true_identities_seeded_modules_and_native_acceptance(self):
        full = {'native_gate_world_identities': 'true', 'native_gate_agent_rng': 'true', 'native_gate_ship_rng': 'true'}
        cases = [('1', full, 1, False), ("'on'", full, 1, False), ('true', full, 0, True)]
        for missing in full:
            cases.append(('true', {k: v for k, v in full.items() if k != missing}, 1, False))
        for value, flags, native, called in cases:
            self.setUp()
            self.lua.execute('\n'.join(f'X4LAN_CONFIG.{k}={v}' for k, v in flags.items())+'''
              X4LAN_CONFIG.native_gate_actor_rng_all=%s
              local gate=package.loadlib('gate')()
              gate.actor_rng_all=function() arm_calls=(arm_calls or 0)+1;return %d end
              gate.actor_rng_all_status=function() return 'armed=0' end
            ''' % (value, native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            case = (value, sorted(flags), native)
            self.assertEqual(self.lua.globals().loads, 0, case)
            self.assertTrue(any('all-ship actor RNG refused' in line for line in self.lua.globals().logs.values()), case)
            self.assertEqual(self.lua.globals().arm_calls, 1 if called else None, case)

    def test_nav_cadence_requires_a_known_mode_the_nav_module_and_native_acceptance(self):
        for value,module,native,called in (("'fixed'",'rng',1,False),("'FAR'",'rng',1,False),('1','rng',1,False),
                                           ('true',None,1,False),("'every'",None,1,False),("'far'",'diag',0,True)):
            self.setUp()
            self.lua.execute('''
              %s
              X4LAN_CONFIG.native_gate_nav_cadence=%s
              local gate=package.loadlib('gate')()
              gate.nav_cadence=function(mode) cadence_calls=(cadence_calls or 0)+1;return %d end
              gate.nav_cadence_status=function() return 'mode=off' end
            ''' % ('X4LAN_CONFIG.native_gate_nav_%s=true' % module if module else '',value,native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('nav cadence refused' in line for line in self.lua.globals().logs.values()))
            self.assertEqual(self.lua.globals().cadence_calls,1 if called else None)

    def test_view_points_arm_before_loading_and_latch_every_admitted_tick(self):
        for value,mode in (('true','players'),("'observe'",'observe')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_view_points=%s
              local gate=package.loadlib('gate')();modes={};frames={}
              gate.view_points=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.view_points_frame=function(tick) frames[#frames+1]=tick;return 1 end
              gate.view_points_status=function() return 'mode=%s armed=1 installed=1 frame='..state.issued..' source=player viewpoints=1 failures=0' end
              local load=LoadGame;LoadGame=function(slot) assert(#modes==1 and #frames==0);load(slot) end
            ''' % (value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode,mode]) # identical rerun after the UI reload
            self.assertEqual(list(self.lua.globals().frames.values()),[1,2])
            self.lua.execute('%sstate.active=0;state.reason=1;update()' % STOP_FIELDS)
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('VIEW_POINTS_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('VIEW_POINTS tick=2 mode='+mode+' armed=1 installed=1 frame=2 source=player' in line for line in lines))
            self.assertTrue(any('VIEW_POINTS_STOP mode='+mode in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_gravidar_digest_arms_and_logs_every_admitted_tick(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_gravidar_digest=true
          local gate=package.loadlib('gate')();armed=0
          gate.gravidar_digest=function(...) assert(select('#',...)==0);armed=armed+1;return 1 end
          gate.gravidar_digest_frame=function() return 'tick='..state.issued..' units=3 unmapped=0 stage=ok' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().armed,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('GRAVIDAR_DIGEST_ARMED' in line for line in lines))
        self.assertTrue(any('GRAVIDAR_DIGEST tick=2 tick=2 units=3' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_gravidar_digest=1;local gate=package.loadlib('gate')();"
                         "gate.gravidar_digest=function() return 1 end;gate.gravidar_digest_frame=function() return 'x' end")
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('Gravidar digest refused' in line for line in self.lua.globals().logs.values()))

    def test_gravidar_digest_rows_arm_with_the_tick_count_and_drain_after_each_digest(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_gravidar_digest=true
          X4LAN_CONFIG.native_gate_gravidar_digest_rows=8
          local gate=package.loadlib('gate')();armed={}
          gate.gravidar_digest=function(...) assert(select('#',...)==1);armed[#armed+1]=select(1,...);return 1 end
          gate.gravidar_digest_frame=function() return 'tick='..state.issued..' units=3 unmapped=0 stage=ok' end
          gate.gravidar_digest_row=function(index) if index<state.issued*2 then return 'index='..index..' tick='..state.issued..' kind=a' end end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().armed.values()),[8]);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        self.assertEqual(list(self.lua.globals().armed.values()),[8,8]) # identical rerun after the UI reload
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('GRAVIDAR_DIGEST_ARMED rows=8' in line for line in lines))
        rows=[line.split('GRAVIDAR_DIGEST_ROW ')[1] for line in lines if 'GRAVIDAR_DIGEST_ROW ' in line]
        self.assertEqual(rows,['index=0 tick=1 kind=a','index=1 tick=1 kind=a','index=2 tick=2 kind=a','index=3 tick=2 kind=a'])
        digest=next(i for i,line in enumerate(lines) if 'GRAVIDAR_DIGEST tick=2 tick=2' in line)
        self.assertLess(digest,next(i for i,line in enumerate(lines) if 'GRAVIDAR_DIGEST_ROW index=2 ' in line))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_gravidar_digest_rows_need_the_digest_a_tick_count_and_the_row_reader(self):
        for digest,rows,reader,native,refusal in (
                ('nil','8',True,1,'Gravidar digest rows need native_gate_gravidar_digest'),
                ('true','0',True,1,'Gravidar digest rows refused'),('true','1.5',True,1,'Gravidar digest rows refused'),
                ('true',"'8'",True,1,'Gravidar digest rows refused'),('true','1000001',True,1,'Gravidar digest rows refused'),
                ('true','8',False,1,'Gravidar digest rows refused'),('true','8',True,0,'Gravidar digest refused')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_gravidar_digest=%s
              X4LAN_CONFIG.native_gate_gravidar_digest_rows=%s
              local gate=package.loadlib('gate')()
              gate.gravidar_digest=function() return %d end
              gate.gravidar_digest_frame=function() return 'x' end
              if %s then gate.gravidar_digest_row=function() end end
            ''' % (digest,rows,native,'true' if reader else 'false'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            case=(digest,rows,reader,native)
            self.assertEqual(self.lua.globals().loads,0,case)
            self.assertTrue(any(refusal in line for line in self.lua.globals().logs.values()),case)

    def test_view_triggers_arm_after_view_points(self):
        for mode in ('block','observe'):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_view_points='players'
              X4LAN_CONFIG.native_gate_view_triggers='%s'
              local gate=package.loadlib('gate')();order={}
              gate.view_points=function(mode) order[#order+1]='view';return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_points_triggers=function(m,...) assert(select('#',...)==0);order[#order+1]='triggers:'..m;return 1 end
            """ % mode)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().order.values()),['view','triggers:'+mode]);self.assertEqual(self.lua.globals().loads,1)
            self.assertTrue(any('VIEW_TRIGGERS_ARMED mode='+mode in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_view_triggers='block'",'view triggers need native_gate_view_points'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_triggers='drop'",'view triggers refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_points_triggers=function() return 1 end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_view_ui_arms_after_view_points_and_block_needs_the_local_lists(self):
        for mode,local in (('block','true'),('observe','nil'),('observe','true')):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_view_points='players'
              X4LAN_CONFIG.native_gate_view_ui='%s'
              X4LAN_CONFIG.native_gate_runtime_ids_local=%s
              local gate=package.loadlib('gate')();order={}
              gate.view_points=function(mode) order[#order+1]='view';return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.runtime_ids_probe=function() end
              gate.view_points_ui=function(m,...) assert(select('#',...)==0);order[#order+1]='ui:'..m;return 1 end
            """ % (mode,local))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            # (runtime_ids_local alone is refused later, at the load: this harness has no runtime IDs)
            self.assertEqual(list(self.lua.globals().order.values()),['view','ui:'+mode]);self.assertEqual(self.lua.globals().loads,0 if local=='true' else 1)
            self.assertTrue(any('VIEW_UI_ARMED mode='+mode in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_view_ui='observe'",'view ui needs native_gate_view_points'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_ui='block'",'view ui refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_ui=true",'view ui refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.runtime_ids_probe=function() end
              gate.view_points_ui=function() return 1 end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)
        # The probe's frame is marked for the gate with view ui alone too (its own evaluations are not the UI's).
        self.assertIn(" local probe_mark=(cfg.native_gate_runtime_ids_local or cfg.native_gate_view_ui) and gate and gate.runtime_ids_probe",SOURCE)
        # View rows go to the log at once: a held tick dropped them.
        self.assertIn("ticklog.write('VIEW_POINTS_ROW '..row)",SOURCE)

    def test_pilot_local_script_runs_presentation_ids_at_once(self):
        text=SOURCE.replace(chr(13),'')
        self.assertIn("for _,e in ipairs(pilot_view.local_script and pilot_view.local_script[tick] or {}) do\n"
                      "  ticklog.write('PILOT_LOCAL_PRESS tick='..tick..' kind='..e[1]..' id='..string.format('0x%x',e[2])..' queued='..tostring(gate.pilot_stock_local(e[1],e[2],e[3])))",text)
        # Validation: the slot's own events by tick, inside the pilot window.
        block=text[text.index("    local local_plan=cfg.native_gate_pilot_local_script"):text.index("    log('PILOT_LOCAL_SCRIPT_ARMED slot='..slot..' events='..count)")]
        lua=LuaRuntime(unpack_returned_tuples=True)
        lua.execute("""
          function run(plan,slot)
            pilot_view={}
            local fn=assert(loadstring('local cfg,gate,slot,window,pilot_view=...;'..[==[%s]==]..' return count end'))
            local ok,count=pcall(fn,{native_gate_pilot_local_script=plan,native_gate_pilot_slots={'a','b','c','d'}},{pilot_stock_local=function() return 1 end},slot,{40,24600},pilot_view)
            return ok,count,pilot_view.local_script
          end
        """ % block)
        ok,count,by=lua.eval("run({{4,3000,'action',0x71,0},{1,6000,'action',0x71,0},{4,3000,'range',3,0.5}},4)")
        self.assertTrue(ok);self.assertEqual(count,2);self.assertEqual(len(by[3000]),2);self.assertEqual(by[3000][1][2],0x71)
        ok,count,by=lua.eval("run({{4,3000,'action',0x71,0},{1,6000,'action',0x71,0}},1)")
        self.assertTrue(ok);self.assertEqual(count,1);self.assertIsNotNone(by[6000])
        for bad in ("{{5,3000,'action',0x71,0}}","{{4,40,'action',0x71,0}}","{{4,24600,'action',0x71,0}}","{{4,3000,'key',0x71,0}}",
                    "{{4,3000,'action',512,0}}","{{4,3000.5,'action',0x71,0}}","{{4,3000,'action',0x71}}","'map'"):
            ok,message,_=lua.eval("run(%s,4)" % bad)
            self.assertFalse(ok,bad);self.assertIn('pilot local script',str(message),bad)

    def test_view_points_source_arms_after_view_points(self):
        for src in ('ship','player'):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_view_points='players'
              X4LAN_CONFIG.native_gate_view_points_source='%s'
              local gate=package.loadlib('gate')();order={}
              gate.view_points=function(mode) order[#order+1]='view';return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_points_source=function(m,...) assert(select('#',...)==0);order[#order+1]='source:'..m;return 1 end
            """ % src)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().order.values()),['view','source:'+src]);self.assertEqual(self.lua.globals().loads,1)
            self.assertTrue(any('VIEW_POINTS_SOURCE_ARMED source='+src in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_view_points_source='ship'",'view points source needs native_gate_view_points'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_points_source='camera'",'view points source refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_points_source='ship';native=0",'view points source refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_points_source=function() return native or 1 end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_view_present_arms_after_view_points(self):
        for value,mode,name in (('true',2,'all'),("'all'",2,'all'),("'left'",1,'left')):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_view_points='players'
              X4LAN_CONFIG.native_gate_view_present=%s
              local gate=package.loadlib('gate')();order={}
              gate.view_points=function(mode) order[#order+1]='view';return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_present=function(m,...) assert(select('#',...)==0);order[#order+1]='present:'..m;return 1 end
            """ % value)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().order.values()),['view','present:%d' % mode]);self.assertEqual(self.lua.globals().loads,1)
            self.assertTrue(any('VIEW_PRESENT_ARMED mode=%s' % name in line for line in self.lua.globals().logs.values()))
        # the test form: one slot's client alone runs another mode (this client is p1)
        for test,want in (("{1,false}",['view']),("{2,false}",['view','present:2']),("{1,'left'}",['view','present:1'])):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_view_points='players'
              X4LAN_CONFIG.native_gate_view_present=true
              X4LAN_CONFIG.native_gate_view_present_test=%s
              local gate=package.loadlib('gate')();order={}
              gate.view_points=function(mode) order[#order+1]='view';return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_present=function(m) order[#order+1]='present:'..m;return 1 end
            """ % test)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().order.values()),want,test);self.assertEqual(self.lua.globals().loads,1)
        for config,why in (("X4LAN_CONFIG.native_gate_view_present=true",'view present needs native_gate_view_points'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_present_test={1}",'view present test refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='observe';X4LAN_CONFIG.native_gate_view_present=true",'view present refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_present=1",'view present refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_present='some'",'view present refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_present=true;native=0",'view present refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_present=function() return native or 1 end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,why)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_view_points_mask_arms_after_view_points(self):
        for mask in (0,1,2,15,255):   # bit k-1 = slot k, all eight slots
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_view_points='players'
              X4LAN_CONFIG.native_gate_view_points_mask=%d
              local gate=package.loadlib('gate')();order={}
              gate.view_points=function(mode) order[#order+1]='view';return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_points_mask=function(m,...) assert(select('#',...)==0);order[#order+1]='mask:'..m;return 1 end
            """ % mask)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().order.values()),['view','mask:%d' % mask]);self.assertEqual(self.lua.globals().loads,1)
            self.assertTrue(any('VIEW_POINTS_MASK_ARMED mask=%d' % mask in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_view_points_mask=1",'view points mask needs native_gate_view_points'),
                           ("X4LAN_CONFIG.native_gate_view_points='observe';X4LAN_CONFIG.native_gate_view_points_mask=1",'view points mask refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_points_mask=256",'view points mask refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_points_mask=1.5",'view points mask refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_points_mask='1'",'view points mask refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_points_mask=1;native=0",'view points mask refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_points_mask=function() return native or 1 end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,why)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_region_camera_arms_after_the_synced_region_pass_and_updates_every_tick(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_region_camera='view'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) order[#order+1]='latch:'..t;return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) order[#order+1]='region:'..mode;return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='camera:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='camera_frame:'..t;return 1 end
          gate.region_camera_status=function() return 'mode=view viewpoint=5ca73' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        order=list(self.lua.globals().order.values())
        self.assertEqual(order[:3],['view','region:sync','camera:view'])
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('REGION_CAMERA_ARMED mode=view' in line for line in lines))
        # 'sim' (2 Dec): the same group with the pass's inputs from the simulation, asked for by its own name.
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_region_camera='sim'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) order[#order+1]='region:'..mode;return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='camera:'..m;return 1 end
          gate.region_camera_frame=function(t) return 1 end
          gate.region_camera_status=function() return 'mode=view viewpoint=5ca73' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[:3],['view','region:sync','camera:sim'])
        self.assertTrue(any('REGION_CAMERA_ARMED mode=sim' in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='observe';X4LAN_CONFIG.native_gate_region_camera='view'",'region camera refused'),
                           ("X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_region_camera='view'",'region camera refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_region_camera=true",'region camera refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_region_camera='view';native=0",'region camera refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function() return native or 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_region_fields_and_traffic_camera_arm_their_groups_and_share_the_frame(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_mass_traffic='sync'
          X4LAN_CONFIG.native_gate_region_fields='view'
          X4LAN_CONFIG.native_gate_mass_traffic_camera='view'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.mass_traffic=function(mode) order[#order+1]='traffic:'..mode;return 1 end
          gate.mass_traffic_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame';return 1 end
          gate.region_camera_status=function() return 'mode=view groups=fields,traffic' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        order=list(self.lua.globals().order.values())
        self.assertEqual(order[:4],['view','traffic:sync','group:fields','group:traffic'])
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('REGION_FIELDS_ARMED mode=view' in line for line in lines))
        self.assertTrue(any('MASS_TRAFFIC_CAMERA_ARMED mode=view' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_region_fields='view'",'region fields refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_fields='view'",'region fields refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_mass_traffic='sync';X4LAN_CONFIG.native_gate_region_fields=true",'region fields refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_mass_traffic_camera='view'",'mass traffic camera refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_mass_traffic='sync';X4LAN_CONFIG.native_gate_mass_traffic_camera='view';native=0",'mass traffic camera refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.mass_traffic=function() return 1 end
              gate.mass_traffic_status=function() return 'mode=sync' end
              gate.region_camera=function() return native or 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_effect_camera_arms_its_group_and_drives_the_frame(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_effect_camera='view'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) order[#order+1]='region:'..mode;return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame';return 1 end
          gate.region_camera_status=function() return 'mode=view groups=effects' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        order=list(self.lua.globals().order.values())
        self.assertEqual(order[:3],['view','region:sync','group:effects'])
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('EFFECT_CAMERA_ARMED mode=view' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_effect_camera='view'",'effect camera refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_effect_camera='view'",'effect camera refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_effect_camera='view';native=0",'effect camera refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function() return native or 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_highway_camera_arms_its_group_and_drives_the_frame(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_mass_traffic='sync'
          X4LAN_CONFIG.native_gate_highway_camera='view'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.mass_traffic=function(mode) order[#order+1]='traffic:'..mode;return 1 end
          gate.mass_traffic_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame:'..t;return 1 end
          gate.region_camera_status=function() return 'mode=view groups=highway' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        order=list(self.lua.globals().order.values())
        self.assertIn('group:highway',order)
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('HIGHWAY_CAMERA_ARMED mode=view' in line for line in lines))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        order=list(self.lua.globals().order.values())
        self.assertTrue(any(o.startswith('frame:') for o in order))
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('REGION_CAMERA tick=' in line and 'groups=highway' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_highway_camera='view'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_highway_camera='view'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_mass_traffic='sync';X4LAN_CONFIG.native_gate_highway_camera=true",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_mass_traffic='sync';X4LAN_CONFIG.native_gate_highway_camera='view';native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.mass_traffic=function() return 1 end
              gate.mass_traffic_status=function() return 'mode=sync' end
              gate.region_camera=function() return native or 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('highway camera refused' in line for line in self.lua.globals().logs.values()),config)

    def test_physics_scenes_arm_their_group_and_drive_the_frame(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_physics_scenes='viewpoints'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) order[#order+1]='region:'..mode;return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame:'..t;return 1 end
          gate.region_camera_status=function() return 'mode=view groups=scenes key2=0000000000000000' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertIn('group:scenes',list(self.lua.globals().order.values()))
        self.assertTrue(any('PHYSICS_SCENES_ARMED mode=viewpoints' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        self.assertTrue(any(o.startswith('frame:') for o in self.lua.globals().order.values()))
        for config in ("X4LAN_CONFIG.native_gate_physics_scenes='viewpoints'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_physics_scenes='viewpoints'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_physics_scenes='view'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_physics_scenes='viewpoints';native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function() return native or 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('physics scenes refused' in line for line in self.lua.globals().logs.values()),config)

    def test_mining_xs_and_probe_arm_their_groups_and_drive_the_frame(self):
        for key,value,group,armed in (('native_gate_mining_camera',"'view'",'mining','MINING_CAMERA_ARMED mode=view'),
                                      ('native_gate_xs_camera',"'view'",'xs_detail','XS_CAMERA_ARMED mode=view'),
                                      ('native_gate_camera_probe','true','camera_probe','CAMERA_PROBE_ARMED mode=true')):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_view_points='players'
              X4LAN_CONFIG.native_gate_region_pass='sync'
              X4LAN_CONFIG.%s=%s
              local gate=package.loadlib('gate')();order={}
              gate.view_points=function(mode) return 1 end
              gate.view_points_frame=function(t) return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function(mode) return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
              gate.region_camera_frame=function(t) order[#order+1]='frame:'..t;return 1 end
              gate.region_camera_status=function() return 'mode=view groups=x' end
            """ % (key,value))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,1,key)
            self.assertIn('group:'+group,list(self.lua.globals().order.values()))
            self.assertTrue(any(armed in line for line in self.lua.globals().logs.values()),key)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
            self.assertTrue(any(o.startswith('frame:') for o in self.lua.globals().order.values()),key)
            for config in ("X4LAN_CONFIG.%s=%s" % (key,value),
                           "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.%s=%s" % (key,value),
                           "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.%s=%s" %
                               (key,"'sector'" if value=="'view'" else "'view'"),
                           "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.%s=%s;native=0" % (key,value)):
                self.setUp()
                self.lua.execute(config+"""
                  local gate=package.loadlib('gate')()
                  gate.view_points=function() return 1 end
                  gate.view_points_frame=function() return 1 end
                  gate.view_points_status=function() return 'mode=players' end
                  gate.region_pass=function() return 1 end
                  gate.region_pass_status=function() return 'mode=sync' end
                  gate.region_camera=function() return native or 1 end
                  gate.region_camera_frame=function() return 1 end
                  gate.region_camera_status=function() return 'mode=off' end
                """)
                self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
                self.assertEqual(self.lua.globals().loads,0,config)
                self.assertTrue(any(' refused' in line for line in self.lua.globals().logs.values()),config)

    def test_linux_gate_arms_the_mining_group_without_view_points(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_mining_camera='view'
          local gate=package.loadlib('gate')();order={}
          gate.platform=function() return 'linux' end
          gate.region_pass=function(mode) return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame:'..t;return 1 end
          gate.region_camera_status=function() return 'installed=1 groups=mining' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertIn('group:mining',list(self.lua.globals().order.values()))
        self.assertTrue(any('MINING_CAMERA_ARMED mode=view' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        self.assertTrue(any(o.startswith('frame:') for o in self.lua.globals().order.values()))
        # Only the mining group: another group still needs view points on the Linux gate.
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_xs_camera='view'
          local gate=package.loadlib('gate')()
          gate.platform=function() return 'linux' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function() return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'stage=idle' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('xs camera refused' in line for line in self.lua.globals().logs.values()))

    def test_shape_refresh_arms_its_group_and_drives_the_frame(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_shape_refresh='view'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) order[#order+1]='pass:'..mode;return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame:'..t;return 1 end
          gate.region_camera_status=function() return 'mode=view groups=shape_refresh shape_refresh=0/0' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertIn('group:shape_refresh',list(self.lua.globals().order.values()))
        self.assertTrue(any('SHAPE_REFRESH_ARMED mode=view' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        self.assertTrue(any(o.startswith('frame:') for o in self.lua.globals().order.values()))
        self.assertTrue(any('REGION_CAMERA tick=' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_shape_refresh='view'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_shape_refresh='view'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_shape_refresh=true",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_shape_refresh='view';native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function() return native or 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'mode=off' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('shape refresh refused' in line for line in self.lua.globals().logs.values()),config)

    def test_camera_context_arms_its_group_and_drives_the_frame(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_mass_traffic='sync'
          X4LAN_CONFIG.native_gate_camera_context='view'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.mass_traffic=function(mode) order[#order+1]='traffic:'..mode;return 1 end
          gate.mass_traffic_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame:'..t;return 1 end
          gate.region_camera_status=function() return 'mode=view groups=context context_calls=0' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertIn('group:context',list(self.lua.globals().order.values()))
        self.assertTrue(any('CAMERA_CONTEXT_ARMED mode=view' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        self.assertTrue(any(o.startswith('frame:') for o in self.lua.globals().order.values()))
        self.assertTrue(any('REGION_CAMERA tick=' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_camera_context='view'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_camera_context='view'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_mass_traffic='sync';X4LAN_CONFIG.native_gate_camera_context=true",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_mass_traffic='sync';X4LAN_CONFIG.native_gate_camera_context='view';native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.mass_traffic=function() return 1 end
              gate.mass_traffic_status=function() return 'mode=sync' end
              gate.region_camera=function() return native or 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('camera context refused' in line for line in self.lua.globals().logs.values()),config)

    def test_viewpoint_policy_arms_after_its_groups(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_highway_camera='view'
          X4LAN_CONFIG.native_gate_viewpoint_policy='sector'
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) order[#order+1]='region:'..mode;return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m,...) assert(select('#',...)==0);order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) order[#order+1]='frame:'..t;return 1 end
          gate.region_camera_status=function() return 'mode=view groups=highway,policy policy=sector picks=0/0 alternations=0' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        order=list(self.lua.globals().order.values())
        self.assertIn('group:policy',order)
        self.assertLess(order.index('group:highway'),order.index('group:policy'))
        self.assertTrue(any('VIEWPOINT_POLICY_ARMED mode=sector' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_viewpoint_policy='sector'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_camera='view';X4LAN_CONFIG.native_gate_viewpoint_policy='two'",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_camera='view';X4LAN_CONFIG.native_gate_viewpoint_policy='sector';native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function(m) if m=='policy' then return native or 1 end return 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('viewpoint policy refused' in line for line in self.lua.globals().logs.values()),config)

    def test_viewpoint_policy_rows_arm_and_drain_every_tick(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_highway_camera='view'
          X4LAN_CONFIG.native_gate_viewpoint_policy='sector'
          X4LAN_CONFIG.native_gate_viewpoint_policy_rows=120
          local gate=package.loadlib('gate')();armed={}
          gate.view_points=function(mode) return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) return 1 end
          gate.region_camera_frame=function(t) return 1 end
          gate.region_camera_status=function() return 'mode=view policy=sector' end
          gate.region_camera_policy_rows=function(t,from,...) assert(select('#',...)==0 and from==0);armed[#armed+1]=t;return 1 end
          local rows={'index=0 tick=1 site=7 two=1 key=0000000000000000 runtime=777 mover=1','index=1 tick=1 site=102 two=0 key=0000000000000000 runtime=888 mover=0'}
          gate.region_camera_policy_row=function(i) return rows[i+1] end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().armed.values()),[120])
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('VIEWPOINT_POLICY_ROWS_ARMED ticks=120' in line for line in lines))
        self.assertEqual(sum('POLICY_ROW index=' in line for line in lines),2)
        # A status stride holds tick 70's lines; the rows are written anyway.
        self.lua.execute('''X4LAN_CONFIG.native_gate_status_stride=60
          local gate=package.loadlib('gate')();local before=gate.region_camera_policy_row
          gate.region_camera_policy_row=function(i)
            if i==2 then return 'index=2 tick=70 site=10a two=0 key=0000000000000000 runtime=777 mover=1 a=1 b=1 pend=0' end
            return before(i)
          end''')
        self.lua.execute(SOURCE);self.lua.execute('state.issued=70;update()')
        self.assertTrue(any('POLICY_ROW index=2 tick=70 site=10a' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_viewpoint_policy_rows=10",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_camera='view';X4LAN_CONFIG.native_gate_viewpoint_policy='sector';X4LAN_CONFIG.native_gate_viewpoint_policy_rows=601",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_camera='view';X4LAN_CONFIG.native_gate_viewpoint_policy='sector';X4LAN_CONFIG.native_gate_viewpoint_policy_rows=true"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function() return 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
              gate.region_camera_policy_rows=function() return 1 end
              gate.region_camera_policy_row=function() return nil end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('viewpoint policy rows refused' in line for line in self.lua.globals().logs.values()),config)

    def test_runtime_ids_config_validation_refuses_bad_values(self):
        for config,refused in (("X4LAN_CONFIG.native_gate_runtime_ids=true",'runtime ids refused'),
                               ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_runtime_ids=0",'runtime ids refused'),
                               ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_runtime_ids=524289",'runtime ids refused'),
                               ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_runtime_ids='set'",'runtime ids refused'),
                               ("X4LAN_CONFIG.native_gate_runtime_ids_barrier=true",'runtime ids barrier refused')):
            self.assertIn(refused,self._runtime_ids_probe(config),config)

    def test_runtime_ids_arm_right_before_the_load(self):
        for value,base in (('true',524288),("'observe'",0),('70000',70000)):
            lines=self._runtime_ids_probe("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_runtime_ids="+value)
            self.assertIn('ORDER runtime_ids '+str(base)+' load_requested',lines,value)
            self.assertIn('RUNTIME_IDS_ARMED mode=x',lines,value)

    def test_runtime_ids_local_arms_after_the_set_and_before_the_load(self):
        ids="X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_created_identities=true;"
        lines=self._runtime_ids_probe(ids+"X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_local=true")
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_local load_requested',lines)
        self.assertIn('RUNTIME_IDS_LOCAL_ARMED',lines)
        for config in ("X4LAN_CONFIG.native_gate_runtime_ids_local=true",
                       ids+"X4LAN_CONFIG.native_gate_runtime_ids='observe';X4LAN_CONFIG.native_gate_runtime_ids_local=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_local=true",
                       ids+"X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_local=1"):
            lines=self._runtime_ids_probe(config)
            self.assertIn('runtime ids local refused',lines,config)
            self.assertNotIn('load_requested',lines,config)

    def test_guidance_local_arms_after_the_local_lists_and_before_the_load(self):
        guidance="gate.guidance_local=function() order[#order+1]='guidance_local';return 1 end;gate.guidance_local_status=function() return 'armed=1' end;"
        ids=("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_created_identities=true;"
             "X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_local=true;")
        frames="X4LAN_CONFIG.native_gate_script_rng='key';X4LAN_CONFIG.native_gate_script_rng_mask=7;X4LAN_CONFIG.native_gate_md_timed_rng=true;"
        lines=self._runtime_ids_probe(guidance+ids+frames+"X4LAN_CONFIG.native_gate_guidance_local=true")
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_local guidance_local load_requested',lines)
        self.assertIn('GUIDANCE_LOCAL_ARMED armed=1',lines)
        # Off: nothing armed, nothing asked of the gate.
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_local load_requested',self._runtime_ids_probe(ids+frames))
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_local load_requested',
                      self._runtime_ids_probe(guidance+ids+frames+"X4LAN_CONFIG.native_gate_guidance_local=false"))
        for config in (guidance+ids+frames+"X4LAN_CONFIG.native_gate_guidance_local=1",
                       guidance+ids.replace('X4LAN_CONFIG.native_gate_runtime_ids_local=true;','')+frames+"X4LAN_CONFIG.native_gate_guidance_local=true",
                       guidance+ids+"X4LAN_CONFIG.native_gate_md_timed_rng=true;X4LAN_CONFIG.native_gate_guidance_local=true",
                       guidance+ids+frames.replace('mask=7','mask=5')+"X4LAN_CONFIG.native_gate_guidance_local=true",
                       guidance+ids+frames.replace('X4LAN_CONFIG.native_gate_md_timed_rng=true;','')+"X4LAN_CONFIG.native_gate_guidance_local=true",
                       ids+frames+"X4LAN_CONFIG.native_gate_guidance_local=true",
                       guidance.replace('return 1 end;gate.guidance_local_status','return 0 end;gate.guidance_local_status')+ids+frames+
                       "X4LAN_CONFIG.native_gate_guidance_local=true"):
            lines=self._runtime_ids_probe(config)
            self.assertIn('guidance local refused',lines,config)
            self.assertNotIn('load_requested',lines,config)
        text=SOURCE.replace(chr(13),'')
        self.assertIn("  if cfg.native_gate_guidance_local and gate.guidance_local_status then ticklog.status('GUIDANCE_LOCAL',tick,gate.guidance_local_status,'guidance local status unavailable') end",text)
        self.assertIn("  if cfg.native_gate_guidance_local then log('GUIDANCE_LOCAL_STOP '..tostring(gate.guidance_local_status())) end",text)

    def test_runtime_ids_caller_stride_is_checked_and_written_at_once(self):
        for value in ("0","1.5","'x'","3601"):
            self.setUp();self.lua.execute("X4LAN_CONFIG.native_gate_runtime_ids=65536;X4LAN_CONFIG.native_gate_runtime_ids_caller_stride="+value)
            with self.assertRaises(Exception) as caught: self.lua.execute(SOURCE)
            self.assertIn('native_gate_runtime_ids_caller_stride',str(caught.exception))
        self.setUp();self.lua.execute("X4LAN_CONFIG.native_gate_runtime_ids_caller_stride=5")
        with self.assertRaises(Exception) as caught: self.lua.execute(SOURCE)
        self.assertIn('native_gate_runtime_ids_caller_stride',str(caught.exception))
        # On a tick the status stride holds, log() would drop the row: it goes to the log directly.
        text=SOURCE.replace(chr(13),'')
        self.assertIn("if every then ticklog.write('RUNTIME_IDS_CALLER tick='..tick..' '..row) else ticklog.slow_log('RUNTIME_IDS_CALLER tick='..tick..' '..row) end",text)
        self.assertIn('if (every and tick%every==0 or not every and ticklog.callers_due(tick))',text)

    def test_runtime_ids_rows_arm_with_the_set_before_the_load_and_are_written_at_once(self):
        rows="gate.runtime_ids_rows=function() order[#order+1]='runtime_ids_rows';return 1 end;gate.runtime_ids_row=function() end;"
        ids="X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_created_identities=true;"
        lines=self._runtime_ids_probe(rows+ids+"X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_rows=true")
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_rows load_requested',lines)
        self.assertIn('RUNTIME_IDS_ROWS_ARMED',lines)
        for config in (rows+"X4LAN_CONFIG.native_gate_runtime_ids_rows=true",
                       rows+ids+"X4LAN_CONFIG.native_gate_runtime_ids='observe';X4LAN_CONFIG.native_gate_runtime_ids_rows=true",
                       rows+"X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_rows=true",
                       rows+ids+"X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_rows=1",
                       ids+"X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_rows=true"):
            lines=self._runtime_ids_probe(config)
            self.assertIn('runtime ids rows refused',lines,config)
            self.assertNotIn('load_requested',lines,config)
        text=SOURCE.replace(chr(13),'')
        self.assertIn("    local row=gate.runtime_ids_row(row_cursors.runtime_ids)\n    if not row then break end\n"
                      "    ticklog.write('RUNTIME_IDS_ROW '..row);row_cursors.runtime_ids=row_cursors.runtime_ids+1",text)
        self.assertIn(",runtime_ids=0} -- one upvalue",text)

    def test_runtime_ids_probe_mark_is_around_the_frame_and_caller_rows_reach_the_table(self):
        start=SOURCE.index(" local paused=gate and gate.pilot_present_pause")
        block=SOURCE[start:SOURCE.index(" if paused==1 then gate.pilot_present_resume() end",start)]
        self.assertLess(block.index('probe_mark(1)'),block.index('pcall(frame)'))
        self.assertLess(block.index('pcall(frame)'),block.index('probe_mark(0)'))
        # the loop reaches a diagnostic gate's larger table too (RID_CALLERS 16384) and ends at the last row
        self.assertRegex(SOURCE.replace(chr(13),''),r'for i=0,16383 do[^\n]*\n    local row=gate\.runtime_ids_caller_row\(i\)\n    if not row then break end')

    def test_id_maps_arm_right_before_the_load(self):
        """native_gate_id_maps (determinism/creation/id_maps.h): gate.id_maps() right before load_requested (after the join's package);
        an IDMAPS_ARMED row; refused (no load) with a value other than true or when the gate refuses."""
        idm=("gate.id_maps=function() order[#order+1]='id_maps';return 1 end;"
             "gate.id_maps_status=function() return 'installed=1 armed=1' end;")
        ids=("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_created_identities=true;"
             "X4LAN_CONFIG.native_gate_runtime_ids=true;")
        lines=self._runtime_ids_probe(idm+ids+"X4LAN_CONFIG.native_gate_id_maps=true")
        self.assertIn('ORDER runtime_ids 524288 id_maps load_requested',lines)
        self.assertIn('IDMAPS_ARMED installed=1 armed=1',lines)
        self.assertIn('ORDER runtime_ids 524288 load_requested',self._runtime_ids_probe(idm+ids))
        for config in (idm+ids+"X4LAN_CONFIG.native_gate_id_maps=1",ids+"X4LAN_CONFIG.native_gate_id_maps=true",
                       idm.replace("return 1 end;","return 0 end;")+ids+"X4LAN_CONFIG.native_gate_id_maps=true"):
            lines=self._runtime_ids_probe(config)
            self.assertIn('id maps refused',lines,config)
            self.assertNotIn('load_requested',lines,config)

    def test_tempzone_local_arms_after_the_local_lists_and_before_the_load(self):
        """native_gate_tempzone_local (determinism/navigation/tempzone_local.h): gate.tempzone_local(1) after runtime_ids_local, before the
        load; refused (no load) without the local lists, with a value other than true, or when the gate refuses."""
        temp=("gate.tempzone_local=function(on) order[#order+1]='tempzone_local '..tostring(on);return 1 end;"
              "gate.tempzone_local_status=function() return 'installed=1' end;")
        ids=("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_created_identities=true;"
             "X4LAN_CONFIG.native_gate_runtime_ids=true;X4LAN_CONFIG.native_gate_runtime_ids_local=true;")
        lines=self._runtime_ids_probe(temp+ids+"X4LAN_CONFIG.native_gate_tempzone_local=true")
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_local tempzone_local 1 load_requested',lines)
        self.assertIn('TEMPZONE_LOCAL_ARMED installed=1',lines)
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_local load_requested',self._runtime_ids_probe(temp+ids))
        self.assertIn('ORDER runtime_ids 524288 runtime_ids_local load_requested',
                      self._runtime_ids_probe(temp+ids+"X4LAN_CONFIG.native_gate_tempzone_local=false"))
        for config in (temp+ids+"X4LAN_CONFIG.native_gate_tempzone_local=1",
                       temp+ids.replace('X4LAN_CONFIG.native_gate_runtime_ids_local=true;','')+"X4LAN_CONFIG.native_gate_tempzone_local=true",
                       ids+"X4LAN_CONFIG.native_gate_tempzone_local=true",
                       temp.replace("return 1 end;gate.tempzone_local_status","return 0 end;gate.tempzone_local_status")+ids+
                       "X4LAN_CONFIG.native_gate_tempzone_local=true"):
            lines=self._runtime_ids_probe(config)
            self.assertIn('tempzone local refused',lines,config)
            self.assertNotIn('load_requested',lines,config)

    def _runtime_ids_probe(self,config):
        # The arming block of frame(), extracted: the snapshot boot's start-menu path it sits in needs the whole game.
        block=SOURCE[SOURCE.index("  -- Runtime IDs: the same slots on every client"):SOURCE.index("  log('LOAD_REQUEST snapshot=")]
        lua=LuaRuntime(unpack_returned_tuples=True)
        lua.execute("""
          X4LAN_CONFIG={};order={};lines={}
          local function log(text) lines[#lines+1]=text end
          gate={runtime_ids=function(b) order[#order+1]='runtime_ids '..b;return 1 end,runtime_ids_status=function() return 'mode=x' end,
                runtime_ids_local=function() order[#order+1]='runtime_ids_local';return 1 end,runtime_ids_probe=function() end,
                runtime_ids_word=function() return 'a' end,runtime_ids_map_row=function() return 'b' end,runtime_ids_caller_row=function() return nil end,
                load_requested=function() order[#order+1]='load_requested';return 1 end}
          function run_block(text)
            local cfg=X4LAN_CONFIG
            local fn=assert(loadstring('local cfg,gate,log=...;'..text))
            return pcall(fn,cfg,gate,log)
          end
        """)
        lua.execute(config)
        result=lua.globals().run_block(block)
        ok,message=result if isinstance(result,tuple) else (result,None)
        return 'ORDER '+' '.join(lua.globals().order.values())+' | '+' | '.join(lua.globals().lines.values())+' | '+str(message)

    def test_highway_speed_arms_with_view_points_a_pass_join_and_identities(self):
        setup = """
          local gate=package.loadlib('gate')();groups={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view highway_speed=0/0' end
        """
        base="X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
        for extra,refused in (("X4LAN_CONFIG.native_gate_highway_speed='view';X4LAN_CONFIG.native_gate_world_identities=true",'highway speed refused'),
                              ("X4LAN_CONFIG.native_gate_highway_speed='key'",'highway speed needs native_gate_world_identities')):
            self.setUp()
            self.lua.execute(base+extra+setup)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(refused in line for line in self.lua.globals().logs.values()),extra)
        self.setUp()
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_highway_speed='key';X4LAN_CONFIG.native_gate_world_identities=true"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('HIGHWAY_SPEED_ARMED mode=key' in line for line in lines),lines[-8:])
        self.assertIn('highway_speed',list(self.lua.globals().groups.values()))

    def test_uncovered_view_points_are_logged_when_the_count_changes(self):
        text=SOURCE.replace(chr(13),'')
        start=text.index("  if gate.region_camera_uncovered then")
        block=text[start:text.index("   end\n  end\n",start)+len("   end\n  end\n")]
        lua=LuaRuntime(unpack_returned_tuples=True)
        lua.execute("""
          lines={};counts={2,2,0,0,1}
          gate={region_camera_uncovered=function() return table.remove(counts,1) end}
          function run_block(text,tick)
            local fn=assert(loadstring('local gate,log,row_cursors,tick,cfg=...;'..text))
            fn(gate,function(t) lines[#lines+1]=t end,cursors,tick,{})
          end
          cursors={}
        """)
        for tick in range(1,6):
            lua.globals().run_block(block,tick)
        lines=list(lua.globals().lines.values())
        self.assertEqual([line.split(' no physics')[0] for line in lines],['VIEW_POINTS_UNCOVERED tick=1 count=2','VIEW_POINTS_UNCOVERED tick=3 count=0','VIEW_POINTS_UNCOVERED tick=5 count=1'])
        self.assertIn('no physics scene',lines[0])
        self.assertNotIn('no physics scene',lines[1])

    def test_view_scenes_arm_after_the_scenes_group(self):
        setup = """
          local gate=package.loadlib('gate')();groups={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view view_scenes=1' end
          gate.view_scenes_arrival=function(on) arrival_mode=on;return 1 end
        """
        base="X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_view_scenes=true"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('view scenes need native_gate_physics_scenes' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_physics_scenes='viewpoints';X4LAN_CONFIG.native_gate_view_scenes=true"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('VIEW_SCENES_ARMED mode=true' in line for line in lines),lines[-8:])
        groups=list(self.lua.globals().groups.values())
        self.assertLess(groups.index('scenes'),groups.index('view_scenes'))
        self.assertEqual(self.lua.globals().arrival_mode,0)

    def test_field_fill_arms_after_the_fields_group(self):
        setup = """
          local gate=package.loadlib('gate')();groups={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view field_fill=view' end
        """
        base="X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
        fields="X4LAN_CONFIG.native_gate_region_fields='view';"
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_field_fill='view'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('field fill refused' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute(base+fields+"X4LAN_CONFIG.native_gate_field_fill='everywhere'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        for mode,group in (('view','field_fill'),('views','field_fill_views'),('block','field_fill_block')):
            self.setUp()
            self.lua.execute(base+fields+"X4LAN_CONFIG.native_gate_field_fill='%s'" % mode+setup)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('FIELD_FILL_ARMED mode='+mode in line for line in lines),lines[-8:])
            groups=list(self.lua.globals().groups.values())
            self.assertLess(groups.index('fields'),groups.index(group))
        # field_stores (2 Dec): after the fill, with region 'sim' and fill 'views' only.
        sim="X4LAN_CONFIG.native_gate_region_camera='sim';"
        for config,armed in ((base+fields+sim+"X4LAN_CONFIG.native_gate_field_fill='views';X4LAN_CONFIG.native_gate_field_stores=true",True),
                             (base+fields+"X4LAN_CONFIG.native_gate_region_camera='view';X4LAN_CONFIG.native_gate_field_fill='views';X4LAN_CONFIG.native_gate_field_stores=true",False),
                             (base+fields+sim+"X4LAN_CONFIG.native_gate_field_fill='view';X4LAN_CONFIG.native_gate_field_stores=true",False)):
            self.setUp()
            self.lua.execute(config+setup)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            lines=list(self.lua.globals().logs.values())
            if armed:
                self.assertTrue(any('FIELD_STORES_ARMED mode=true' in line for line in lines),lines[-8:])
                groups=list(self.lua.globals().groups.values())
                self.assertLess(groups.index('field_fill_views'),groups.index('field_stores'))
            else:
                self.assertEqual(self.lua.globals().loads,0)
                self.assertTrue(any('field stores refused' in line for line in lines),lines[-8:])
        # effect_views (4 Dec): after the region camera, with region 'sim' only.
        for config,armed in ((base+fields+sim+"X4LAN_CONFIG.native_gate_effect_views=true",True),
                             (base+fields+"X4LAN_CONFIG.native_gate_region_camera='view';X4LAN_CONFIG.native_gate_effect_views=true",False),
                             (base+fields+sim+"X4LAN_CONFIG.native_gate_effect_views='yes'",False)):
            self.setUp()
            self.lua.execute(config+setup)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            lines=list(self.lua.globals().logs.values())
            if armed:
                self.assertTrue(any('EFFECT_VIEWS_ARMED mode=true' in line for line in lines),lines[-8:])
                groups=list(self.lua.globals().groups.values())
                self.assertLess(groups.index('sim'),groups.index('effect_views'))
            else:
                self.assertEqual(self.lua.globals().loads,0)
                self.assertTrue(any('effect views refused' in line for line in lines),lines[-8:])

    def test_world_hash_shields_arm_with_the_world_hash(self):
        setup = '''
          local gate=package.loadlib('gate')();shield_modes={}
          gate.world_capture=function() return 'objects=1 state=WORLD_IMPORTED_1:1:0:a:b:c:d' end
          gate.world_banks=function() return 'read=0 write=1' end
          gate.world_page=function() return 0 end
          gate.world_detail=function() return 0 end
          gate.world_hash_shields=function(mode,...) assert(select('#',...)==0);shield_modes[#shield_modes+1]=mode;return native or 1 end
          gate.world_hash_shields_status=function() return 'mode=canonical canonical=3' end
        '''
        for config in ("X4LAN_CONFIG.native_gate_world_hash_shields='canonical'",
                       "X4LAN_CONFIG.native_gate_world_hash_stride=300;X4LAN_CONFIG.native_gate_world_hash_shields='raw'",
                       "X4LAN_CONFIG.native_gate_world_hash_stride=300;X4LAN_CONFIG.native_gate_world_hash_shields='canonical';native=0"):
            self.setUp();self.lua.execute(config+setup);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('world hash shields refused' in line for line in self.lua.globals().logs.values()),config)
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_world_hash_stride=300;X4LAN_CONFIG.native_gate_world_hash_shields='canonical'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().shield_modes.values()),['canonical'])
        self.assertTrue(any('WORLD_HASH_SHIELDS_ARMED mode=canonical' in line for line in self.lua.globals().logs.values()))

    def test_speak_timer_arms_before_loading_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_speak_timer=true
          local gate=package.loadlib('gate')();arms=0
          gate.speak_timer=function(...) assert(select('#',...)==0);arms=arms+1;return 1 end
          gate.speak_timer_status=function() return 'installed=1 site=9090 restored=0 stage=armed failures=0' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arms,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('SPEAK_TIMER_ARMED' in line for line in lines))
        self.assertTrue(any('SPEAK_TIMER tick=1 installed=1 site=9090' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_speak_timer='audio'","X4LAN_CONFIG.native_gate_speak_timer=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.speak_timer=function() return native or 1 end
              gate.speak_timer_status=function() return 'stage=pins' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('speak timer refused' in line for line in self.lua.globals().logs.values()))

    def test_viewpoint_standins_arm_after_the_policy(self):
        setup = """
          local gate=package.loadlib('gate')();standins={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view standins=3/3' end
          gate.region_camera_standins=function(n,...) assert(select('#',...)==0);standins[#standins+1]=n;return 1 end
        """
        base=("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
              "X4LAN_CONFIG.native_gate_highway_camera='view';")
        for config in ("X4LAN_CONFIG.native_gate_viewpoint_standins=3",
                       "X4LAN_CONFIG.native_gate_viewpoint_policy='sector';X4LAN_CONFIG.native_gate_viewpoint_standins=5"):
            self.setUp();self.lua.execute(base+config+setup);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('viewpoint standins refused' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_viewpoint_policy='sector';X4LAN_CONFIG.native_gate_viewpoint_standins=3"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().standins.values()),[3])
        self.assertTrue(any('VIEWPOINT_STANDINS_ARMED n=3' in line for line in self.lua.globals().logs.values()))

    def test_traffic_rows_arm_with_view_points_and_a_pass_join(self):
        setup = """
          local gate=package.loadlib('gate')();groups={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view traffic_rows=early:0' end
        """
        base="X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_traffic_rows='yes'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.setUp()
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_traffic_rows=true"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('TRAFFIC_ROWS_ARMED mode=true' in line for line in lines),lines[-8:])
        self.assertIn('traffic_rows',list(self.lua.globals().groups.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        self.assertTrue(any('REGION_CAMERA tick=1 mode=view traffic_rows=early:0' in line for line in self.lua.globals().logs.values()))

    def test_traffic_views_arm_with_view_points_and_a_pass_join(self):
        setup = """
          local gate=package.loadlib('gate')();groups={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view groups=traffic_views' end
        """
        base="X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_traffic_views='all'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('traffic views refused' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_traffic_views='block'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('TRAFFIC_VIEWS_ARMED mode=block' in line for line in lines),lines[-8:])
        self.assertIn('traffic_views',list(self.lua.globals().groups.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        self.assertTrue(any('REGION_CAMERA tick=1 mode=view groups=traffic_views' in line for line in self.lua.globals().logs.values()))
        for mode,rows,expected in (('observe','',['traffic_rows','traffic_pass_observe']),('view','',['traffic_views','traffic_rows','traffic_pass_view']),
                                   ('observe','X4LAN_CONFIG.native_gate_traffic_rows=true;',['traffic_rows','traffic_pass_observe'])):
            self.setUp()
            self.lua.execute(base+rows+"X4LAN_CONFIG.native_gate_traffic_views='%s'" % mode+setup)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertTrue(any('TRAFFIC_VIEWS_ARMED mode='+mode in line for line in self.lua.globals().logs.values()))
            self.assertEqual(list(self.lua.globals().groups.values()),expected)

    def test_traffic_keep_arms_after_the_traffic_rows_and_rows_its_status(self):
        setup = """
          local gate=package.loadlib('gate')();groups={};keeps={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view groups=traffic_rows' end
          gate.traffic_keep=function(m) keeps[#keeps+1]=m;return keep_answer or 1 end
          gate.traffic_keep_status=function() return 'mode=on calls=9 far=3 kept=2 removed=1 by=0/2/0/0/0/0/0/0 unread=0 installed=1' end
        """
        base="X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
        for mode,expected in (('true',[2]),("'observe'",[1])):
            self.setUp()
            self.lua.execute(base+"X4LAN_CONFIG.native_gate_traffic_views='view';X4LAN_CONFIG.native_gate_traffic_keep=%s" % mode+setup)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('TRAFFIC_KEEP_ARMED mode=' in line and ' kept=2 ' in line for line in lines),lines[-8:])
            self.assertEqual(list(self.lua.globals().keeps.values()),expected)
            self.assertEqual(list(self.lua.globals().groups.values()),['traffic_views','traffic_rows','traffic_pass_view'])   # after the pass
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
            self.assertTrue(any('TRAFFIC_KEEP tick=1 mode=on calls=9' in line for line in self.lua.globals().logs.values()))
        # refused: a gate without it, a gate that says no, a wrong value, or no traffic pass to keep for: the session stops at the boot
        for config in ("X4LAN_CONFIG.native_gate_traffic_views='view';X4LAN_CONFIG.native_gate_traffic_keep=true;keep_answer=0",
                       "X4LAN_CONFIG.native_gate_traffic_views='view';X4LAN_CONFIG.native_gate_traffic_keep='all'",
                       "X4LAN_CONFIG.native_gate_traffic_views='block';X4LAN_CONFIG.native_gate_traffic_keep=true"):
            self.setUp()
            self.lua.execute(base+config+setup)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('traffic keep refused' in line for line in self.lua.globals().logs.values()),config)
        self.setUp()
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_traffic_views='view';X4LAN_CONFIG.native_gate_traffic_keep=false"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().keeps.values()),[])
        self.assertFalse(any('TRAFFIC_KEEP' in line for line in self.lua.globals().logs.values()))

    def test_sound_rng_arms_with_view_points_and_a_pass_join(self):
        setup = """
          local gate=package.loadlib('gate')();groups={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view sound=0/0' end
        """
        base="X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';"
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_sound_rng='key'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('sound rng refused' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute(base+"X4LAN_CONFIG.native_gate_sound_rng='split'"+setup)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('SOUND_RNG_ARMED mode=split' in line for line in lines),lines[-8:])
        self.assertIn('sound_rng',list(self.lua.globals().groups.values()))

    def test_highway_rows_arm_with_window_and_drain_every_tick(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_highway_camera='view'
          X4LAN_CONFIG.native_gate_highway_rows=600
          X4LAN_CONFIG.native_gate_highway_rows_from=1090
          local gate=package.loadlib('gate')();armed={};groups={};frames=0
          gate.view_points=function(mode) return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) groups[#groups+1]=m;return 1 end
          gate.region_camera_frame=function(t) frames=frames+1;return 1 end
          gate.region_camera_status=function() return 'mode=view highway_rows=0/0/0,rows:0' end
          gate.region_camera_highway_rows=function(t,f,...) assert(select('#',...)==0);armed[#armed+1]=t..'/'..f;return 1 end
          local rows={'index=0 tick=1 site=frame key=000000000000072e attention=8 mover=0 before=3e800000 v=3f000000,0,0,0',
                      'index=1 tick=1 site=offset key=000000000000072a attention=7 mover=0 before=3e800000 v=42c80000,0,0,0'}
          gate.region_camera_highway_row=function(i) return rows[i+1] end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().armed.values()),['600/1090'])
        self.assertIn('highway_rows',list(self.lua.globals().groups.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('HIGHWAY_ROWS_ARMED ticks=600 from=1090' in line for line in lines))
        self.assertEqual(sum('HIGHWAY_PARAM_ROW index=' in line for line in lines),2)
        self.assertGreater(self.lua.globals().frames,0)
        # Without the from tick the window starts at tick 1; without a pass join, out of range or not a number: refused.
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_highway_rows=5
          local gate=package.loadlib('gate')();armed={}
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function() return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function() return 1 end
          gate.region_camera_frame=function() return 1 end
          gate.region_camera_status=function() return 'mode=view' end
          gate.region_camera_highway_rows=function(t,f) armed[#armed+1]=t..'/'..f;return 1 end
          gate.region_camera_highway_row=function() return nil end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().armed.values()),['5/1'])
        for config in ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_highway_rows=10",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_rows=3601",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_rows=true",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_rows=10;X4LAN_CONFIG.native_gate_highway_rows_from=0",
                       "X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_highway_rows_from=10"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function() return 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
              gate.region_camera_highway_rows=function() return 1 end
              gate.region_camera_highway_row=function() return nil end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('highway rows' in line for line in self.lua.globals().logs.values()),config)

    def test_effect_rows_arm_and_drain_every_tick(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_region_pass='sync'
          X4LAN_CONFIG.native_gate_effect_rows=true
          local gate=package.loadlib('gate')();order={}
          gate.view_points=function(mode) return 1 end
          gate.view_points_frame=function(t) return 1 end
          gate.view_points_status=function() return 'mode=players' end
          gate.region_pass=function(mode) return 1 end
          gate.region_pass_status=function() return 'mode=sync' end
          gate.region_camera=function(m) order[#order+1]='group:'..m;return 1 end
          gate.region_camera_frame=function(t) return 1 end
          gate.region_camera_status=function() return 'mode=view' end
          local rows={'index=0 tick=1 key=0 deferred=1','index=1 tick=1 key=0 deferred=0'}
          gate.region_camera_effect_row=function(i) return rows[i+1] end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertIn('group:effect_rows',list(self.lua.globals().order.values()))
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('EFFECT_ROWS_ARMED' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_effect_rows=true",'effect rows refused'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_region_pass='sync';X4LAN_CONFIG.native_gate_effect_rows='yes'",'effect rows refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.region_pass=function() return 1 end
              gate.region_pass_status=function() return 'mode=sync' end
              gate.region_camera=function() return 1 end
              gate.region_camera_frame=function() return 1 end
              gate.region_camera_status=function() return 'stage=needs' end
              gate.region_camera_effect_row=function() return nil end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_weapon_fire_rng_arms_and_logs_every_tick(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_weapon_fire_rng=true
          local gate=package.loadlib('gate')();order={}
          gate.weapon_fire_rng=function(...) assert(select('#',...)==0);order[#order+1]='arm';return 1 end
          gate.weapon_fire_rng_status=function() order[#order+1]='status';return 'installed=1 keyed=2' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[0],'arm')
        self.assertTrue(any('WEAPON_FIRE_RNG_ARMED' in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_weapon_fire_rng=true",'weapon fire rng refused'),
                           ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_weapon_fire_rng=1",'weapon fire rng refused'),
                           ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_weapon_fire_rng=true;native=0",'weapon fire rng refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.weapon_fire_rng=function() return native or 1 end
              gate.weapon_fire_rng_status=function() return 'stage=pins' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_engine_refresh_rng_arms_with_the_world_identities_and_logs_at_stop(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_engine_refresh_rng=true
          local gate=package.loadlib('gate')();order={}
          gate.engine_refresh_rng=function(...) assert(select('#',...)==0);order[#order+1]='arm';return 1 end
          gate.engine_refresh_rng_status=function() order[#order+1]='status';return 'installed=1 keyed=2' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[0],'arm')
        self.assertTrue(any('ENGINE_REFRESH_RNG_ARMED' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_engine_refresh_rng=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_engine_refresh_rng=1",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_engine_refresh_rng=true;native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.engine_refresh_rng=function() return native or 1 end
              gate.engine_refresh_rng_status=function() return 'stage=pins' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('engine refresh rng refused' in line for line in self.lua.globals().logs.values()),config)

    def test_engine_event_arms_behind_the_refresh_and_must_hold(self):
        base = "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_engine_refresh_rng=true;"
        gate = """
          local gate=package.loadlib('gate')();order={}
          gate.engine_refresh_rng=function() order[#order+1]='rng';return 1 end
          gate.engine_refresh_rng_status=function() return 'event=0/0/0 pins' end
          gate.engine_event=function(on) assert(on==1);order[#order+1]='event';return native or 1 end
        """
        for config, loads, order in ((base + "X4LAN_CONFIG.native_gate_engine_event=true", 1, ['rng', 'event']),
                                     (base + "X4LAN_CONFIG.native_gate_engine_event=false", 1, ['rng']),
                                     (base + "X4LAN_CONFIG.native_gate_engine_event=1", 0, ['rng']),
                                     (base + "X4LAN_CONFIG.native_gate_engine_event=true;native=0", 0, ['rng', 'event'])):
            self.setUp()
            self.lua.execute(config + gate)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads, loads, config)
            self.assertEqual(list(self.lua.globals().order.values()), order, config)
            self.assertEqual(any('native_gate_engine_event must be true' in line for line in self.lua.globals().logs.values()), not loads, config)

    def test_portable_math_arms_before_the_load_and_logs_at_stop(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_portable_math=true
          local gate=package.loadlib('gate')();order={}
          gate.portable_math=function(...) assert(select('#',...)==0);order[#order+1]='arm';return 1 end
          gate.portable_math_status=function() order[#order+1]='status';return 'installed=1 sites=29' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[0],'arm')
        self.assertTrue(any('PORTABLE_MATH_ARMED installed=1 sites=29' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_portable_math=1",
                       "X4LAN_CONFIG.native_gate_portable_math='true'",
                       "X4LAN_CONFIG.native_gate_portable_math=true;native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.portable_math=function() return native or 1 end
              gate.portable_math_status=function() return 'stage=pins' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('portable math refused stage=pins' in line for line in self.lua.globals().logs.values()),config)

    def test_exact_reciprocal_arms_before_the_load_and_logs_at_stop(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_exact_reciprocal=true
          local gate=package.loadlib('gate')();order={}
          gate.exact_reciprocal=function(...) assert(select('#',...)==0);order[#order+1]='arm';return 1 end
          gate.exact_reciprocal_status=function() order[#order+1]='status';return 'installed=1 windows=819' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[0],'arm')
        self.assertTrue(any('EXACT_RECIPROCAL_ARMED installed=1 windows=819' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_exact_reciprocal=1",
                       "X4LAN_CONFIG.native_gate_exact_reciprocal=true;native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.exact_reciprocal=function() return native or 1 end
              gate.exact_reciprocal_status=function() return 'stage=pins' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('exact reciprocal refused stage=pins' in line for line in self.lua.globals().logs.values()),config)

    def test_cost_cuts_arm_only_when_asked(self):
        # Without the keys the gate never hears of them.
        self.lua.execute("""
          local gate=package.loadlib('gate')()
          gate.fast_reads=function() error('not configured') end
          gate.path_budget=function() error('not configured') end
          gate.pass_stride=function() error('not configured') end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertFalse(any('PATH_BUDGET' in line or 'FAST_READS' in line or 'STRIDE' in line for line in self.lua.globals().logs.values()))
        # fast reads: armed before the gate starts, a refusal never starts it
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_fast_reads=true
          local gate=package.loadlib('gate')();gate.fast_reads=function() return 1 end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('FAST_READS_ARMED' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_fast_reads=true
          local gate=package.loadlib('gate')();gate.fast_reads=function() return 0 end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('REFUSED fast_reads' in line for line in self.lua.globals().logs.values()))

    def test_tick_rate_is_set_before_the_gate_starts(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_tick_hz=30
          local gate=package.loadlib('gate')();order={}
          local boot=gate.boot
          gate.tick_rate=function(hz,pace) order[#order+1]='rate:'..hz..':'..pace;return 1 end
          gate.boot=function(...) order[#order+1]='boot';return boot(...) end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[:2],['rate:30:1','boot'])
        self.assertTrue(any('TICK_RATE_ARMED hz=30 pace=true' in line for line in self.lua.globals().logs.values()))
        # pace off, and a refused rate never starts the gate
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_tick_hz=30;X4LAN_CONFIG.native_gate_tick_pace=false
          local gate=package.loadlib('gate')();order={}
          gate.tick_rate=function(hz,pace) order[#order+1]='rate:'..hz..':'..pace;return 1 end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values())[0],'rate:30:0')
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_tick_hz=61
          local gate=package.loadlib('gate')();gate.tick_rate=function() return 0 end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('REFUSED tick_hz=61' in line for line in self.lua.globals().logs.values()))
        # no key: the gate never hears of it (old gates keep working)
        self.setUp()
        self.lua.execute("""
          local gate=package.loadlib('gate')();gate.tick_rate=function() error('not configured') end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)

    def test_fp_env_tick_is_not_tied_to_the_ui_thread(self):
        # The gate hook runs on the main thread and the UI on the MoveWorker: a tick gated on
        # ui_thread never ran live (FP_ENV_STOP samples=0 after 6003 ticks, play22-soak).
        gate = module(Path(__file__).resolve().parents[1]/'src/native/engine/core/gate.c')
        self.assertIn(code('if(fpenv_installed && !fpenv_tick(stats.issued))'), code(gate))
        self.assertNotIn('ui_thread && !fpenv_tick', gate)

    def test_fp_env_arms_with_its_mode_and_logs_at_stop(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_fp_env='default'
          local gate=package.loadlib('gate')();order={}
          gate.fp_env=function(mode,...) assert(select('#',...)==0);order[#order+1]='arm:'..mode;return 1 end
          gate.fp_env_status=function() order[#order+1]='status';return 'installed=1 mode=default' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[0],'arm:default')
        self.assertTrue(any('FP_ENV_ARMED installed=1 mode=default' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_fp_env=true",
                       "X4LAN_CONFIG.native_gate_fp_env='ftz'",
                       "X4LAN_CONFIG.native_gate_fp_env='observe';native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.fp_env=function() return native or 1 end
              gate.fp_env_status=function() return 'stage=pins' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('fp env refused stage=pins' in line for line in self.lua.globals().logs.values()),config)

    def test_decimal_arms_before_the_load_and_logs_at_stop(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_decimal=true
          local gate=package.loadlib('gate')();order={}
          gate.decimal=function(...) assert(select('#',...)==0);order[#order+1]='arm';return 1 end
          gate.decimal_status=function() order[#order+1]='status';return 'installed=1 readers=2' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[0],'arm')
        self.assertTrue(any('DECIMAL_ARMED installed=1 readers=2' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_decimal='on'",
                       "X4LAN_CONFIG.native_gate_decimal=true;native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.decimal=function() return native or 1 end
              gate.decimal_status=function() return 'stage=pins' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('decimal refused stage=pins' in line for line in self.lua.globals().logs.values()),config)

    def test_motion_watch_arms_each_id_and_drains_rows(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_motion_watch={'00000000000a214c','000000000006dd87'}
          local gate=package.loadlib('gate')();order={}
          gate.motion_watch=function(id,...) assert(select('#',...)==0);order[#order+1]='watch:'..id;return 1 end
          gate.motion_watch_frame=function(t) order[#order+1]='frame';return 1 end
          local rows={'index=0 tick=1 saved=00000000000a214c attention=5'}
          gate.motion_watch_row=function(i) return rows[i+1] end
          gate.motion_watch_status=function() return 'watched=2' end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        order=list(self.lua.globals().order.values())
        self.assertEqual(order[:2],['watch:00000000000a214c','watch:000000000006dd87'])
        self.assertTrue(any('MOTION_WATCH_ARMED watched=2' in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_motion_watch=true",'motion watch refused'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={'a214c'}",'motion watch refused'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={'00000000000a214c'};native=0",'motion watch refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.motion_watch=function() return native or 1 end
              gate.motion_watch_frame=function() return 1 end
              gate.motion_watch_row=function() return nil end
              gate.motion_watch_status=function() return 'watched=0' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_motion_watch_zones_and_digests(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_world_hash_stride=600
          X4LAN_CONFIG.native_gate_status_stride=60
          X4LAN_CONFIG.native_gate_motion_watch={}
          X4LAN_CONFIG.native_gate_motion_watch_zones={'000000000000072c'}
          X4LAN_CONFIG.native_gate_motion_watch_digest=true
          X4LAN_CONFIG.native_gate_motion_watch_orders=true
          local gate=package.loadlib('gate')();order={}
          gate.world_capture=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick end
          gate.world_banks=function() return 'test' end
          gate.world_page=function(n) return 0 end
          gate.world_detail=function(n) return 0 end
          gate.motion_watch=function(id) order[#order+1]='watch:'..id;return 1 end
          gate.motion_watch_zone=function(id,...) assert(select('#',...)==0);order[#order+1]='zone:'..id;return 1 end
          gate.motion_watch_frame=function(t) return 1 end
          local rows={'index=0 tick=7 saved=00000000000a1885 attention=6 cur=00'}
          gate.motion_watch_row=function(i) if state.issued==70 then return rows[i+1] end end
          gate.motion_watch_digest=function(i) if i==0 then return 'index=0 tick=7 saved=00000000000a1885 attention=6 cur=1a2b3c4d' end end
          gate.motion_watch_status=function() return 'watched=0 zones=1' end
          gate.motion_watch_orders=function() order[#order+1]='orders';return 1 end
          local events={'index=0 tick=7 saved=00000000000a1885 event=start_travel'}
          gate.motion_watch_order_row=function() return nil end
          gate.motion_watch_target_row=function() return nil end
          gate.motion_watch_event_row=function(i) if state.issued==70 then return events[i+1] end end
          gate.motion_watch_refresh_row=function() return nil end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[:2],['zone:000000000000072c','orders'])
        logs=list(self.lua.globals().logs.values())
        self.assertTrue(any('MOTION_WATCH_ZONES_ARMED zones=1' in line for line in logs))
        self.assertTrue(any('MOTION_WATCH_DIGEST_ARMED' in line for line in logs))
        # Tick 70 is held by the status stride (60): the digest and the event row are written at once, the full row is
        # held (here written by the flush after the stub world's missing baseline stops the frame).
        self.lua.execute('state.boot_phase=3;state.issued=70;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        logs=list(self.lua.globals().logs.values())
        at=lambda text:[i for i,line in enumerate(logs) if text in line]
        self.assertEqual(len(at('MOTION_DIGEST index=0 tick=7 saved=00000000000a1885 attention=6 cur=1a2b3c4d')),1)
        self.assertEqual(len(at('MOTION_EVENT index=0 tick=7 saved=00000000000a1885 event=start_travel')),1)
        held=at('STATUS_HELD first=70 last=70');self.assertEqual(len(held),1,logs)
        self.assertLess(at('MOTION_DIGEST index=0')[0],held[0]);self.assertLess(at('MOTION_EVENT index=0')[0],held[0])
        self.assertTrue(all(i>held[0] for i in at('MOTION_WATCH index=0 tick=7')),logs)
        for config,why in (("X4LAN_CONFIG.native_gate_motion_watch_zones={'000000000000072c'}",'motion watch zones, digests, doors and splines need native_gate_motion_watch'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={};X4LAN_CONFIG.native_gate_motion_watch_zones={'000000000000072c'}",'motion watch zones refused'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={};X4LAN_CONFIG.native_gate_world_hash_stride=600;"
                            "X4LAN_CONFIG.native_gate_motion_watch_zones={'72c'}",'motion watch zones refused'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={}",'motion watch refused'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={'00000000000a214c'};X4LAN_CONFIG.native_gate_motion_watch_digest='on'",'motion watch digest refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.world_capture=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick end
              gate.motion_watch=function() return 1 end
              gate.motion_watch_zone=function() return 1 end
              gate.motion_watch_digest=function() return nil end
              gate.motion_watch_frame=function() return 1 end
              gate.motion_watch_row=function() return nil end
              gate.motion_watch_status=function() return 'watched=0' end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_rng_rows_write_every_tick_at_once(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_status_stride=60
          X4LAN_CONFIG.native_gate_rng_rows=true
          state.boot_phase=3;state.issued=70;state.rng='0123456789abcdef';is_menu=false
        """)
        self.lua.execute(SOURCE);self.lua.execute('update()')
        logs=list(self.lua.globals().logs.values())
        self.assertEqual(sum('RNG tick=70 state=0123456789abcdef' in line for line in logs),1,logs)
        self.assertFalse(any('STATUS_HELD' in line for line in logs))
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_rng_rows='on'")
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('native_gate_rng_rows must be true' in line for line in self.lua.globals().logs.values()))

    def test_motion_watch_doors_arm_after_the_watch_and_write_rows_at_once(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_status_stride=60
          X4LAN_CONFIG.native_gate_motion_watch={'00000000000a1885'}
          X4LAN_CONFIG.native_gate_motion_watch_doors=true
          local gate=package.loadlib('gate')();order={}
          gate.motion_watch=function(id) order[#order+1]='watch';return 1 end
          gate.motion_watch_frame=function(t) return 1 end
          gate.motion_watch_row=function() return nil end
          gate.motion_watch_status=function() return 'watched=1' end
          gate.motion_watch_doors=function(...) assert(select('#',...)==0);order[#order+1]='doors';return 1 end
          local rows={'index=0 tick=70 door=0000000000059a2f/0/0/2ad9ca0 kind=test site=0041a62e state=2 result=0'}
          gate.motion_watch_door_row=function(i) if state.issued==70 then return rows[i+1] end end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[:2],['watch','doors'])
        self.assertTrue(any('MOTION_WATCH_DOORS_ARMED' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=70;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        logs=list(self.lua.globals().logs.values())
        at=[i for i,line in enumerate(logs) if 'MOTION_DOOR index=0 tick=70 door=0000000000059a2f/0/0/2ad9ca0 kind=test' in line]
        self.assertEqual(len(at),1,logs)
        held=[i for i,line in enumerate(logs) if 'STATUS_HELD' in line]
        self.assertTrue(not held or at[0]<held[0])
        for config,why in (("X4LAN_CONFIG.native_gate_motion_watch_doors=true",'motion watch zones, digests, doors and splines need native_gate_motion_watch'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={'00000000000a1885'};X4LAN_CONFIG.native_gate_motion_watch_doors=true;native=0",'motion watch doors refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.motion_watch=function() return 1 end
              gate.motion_watch_frame=function() return 1 end
              gate.motion_watch_row=function() return nil end
              gate.motion_watch_status=function() return 'watched=1' end
              gate.motion_watch_doors=function() return native or 1 end
              gate.motion_watch_door_row=function() return nil end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_motion_watch_splines_arm_after_the_watch_and_write_rows_at_once(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_status_stride=60
          X4LAN_CONFIG.native_gate_spline_diag=true
          X4LAN_CONFIG.native_gate_motion_watch={'00000000000a1885'}
          X4LAN_CONFIG.native_gate_motion_watch_splines=true
          local gate=package.loadlib('gate')();order={}
          gate.motion_watch=function(id) order[#order+1]='watch';return 1 end
          gate.motion_watch_frame=function(t) return 1 end
          gate.motion_watch_row=function() return nil end
          gate.motion_watch_status=function() return 'watched=1' end
          gate.motion_watch_splines=function(...) assert(select('#',...)==0);order[#order+1]='splines';return 1 end
          local rows={'index=0 tick=70 saved=00000000000a1885 request=1 in=1 status=0 flags=00000000 points=0 result=00000000 out=1 consumed=0'}
          gate.motion_watch_spline_row=function(i) if state.issued==70 then return rows[i+1] end end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[:2],['watch','splines'])
        self.assertTrue(any('MOTION_WATCH_SPLINES_ARMED' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=70;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        logs=list(self.lua.globals().logs.values())
        at=[i for i,line in enumerate(logs) if 'MOTION_SPLINE index=0 tick=70 saved=00000000000a1885 request=1 in=1 status=0' in line]
        self.assertEqual(len(at),1,logs)
        held=[i for i,line in enumerate(logs) if 'STATUS_HELD' in line]
        self.assertTrue(not held or at[0]<held[0])
        for config,why in (("X4LAN_CONFIG.native_gate_spline_diag=true;X4LAN_CONFIG.native_gate_motion_watch_splines=true",
                            'motion watch zones, digests, doors and splines need native_gate_motion_watch'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={'00000000000a1885'};X4LAN_CONFIG.native_gate_motion_watch_splines=true",
                            'motion watch splines refused'),
                           ("X4LAN_CONFIG.native_gate_spline_diag=true;X4LAN_CONFIG.native_gate_motion_watch={'00000000000a1885'};"
                            "X4LAN_CONFIG.native_gate_motion_watch_splines=true;native=0",'motion watch splines refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.motion_watch=function() return 1 end
              gate.motion_watch_frame=function() return 1 end
              gate.motion_watch_row=function() return nil end
              gate.motion_watch_status=function() return 'watched=1' end
              gate.motion_watch_splines=function() return native or 1 end
              gate.motion_watch_spline_row=function() return nil end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_spline_join_all_needs_the_spline_join(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_spline_join=true
          X4LAN_CONFIG.native_gate_spline_join_all=true
          local gate=package.loadlib('gate')();order={}
          gate.spline_join_all=function(...) assert(select('#',...)==0);order[#order+1]='join_all';return 1 end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values()),['join_all'])
        self.assertTrue(any('SPLINE_JOIN_ALL_ARMED' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_spline_join_all=true",
                       "X4LAN_CONFIG.native_gate_spline_join=true;X4LAN_CONFIG.native_gate_spline_join_all='on'",
                       "X4LAN_CONFIG.native_gate_spline_join=true;X4LAN_CONFIG.native_gate_spline_join_all=true;native=0"):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.spline_join_all=function() return native or 1 end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('spline join all refused' in line for line in self.lua.globals().logs.values()),config)

    def test_motion_watch_orders_arm_after_the_watch(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_motion_watch={'00000000000a214c'}
          X4LAN_CONFIG.native_gate_motion_watch_orders=true
          local gate=package.loadlib('gate')();order={}
          gate.motion_watch=function(id) order[#order+1]='watch';return 1 end
          gate.motion_watch_frame=function(t) return 1 end
          gate.motion_watch_row=function() return nil end
          gate.motion_watch_status=function() return 'watched=1' end
          gate.motion_watch_orders=function(...) assert(select('#',...)==0);order[#order+1]='orders';return 1 end
          local rows={'index=0 tick=193 saved=00000000000a214c site=006e0962'}
          gate.motion_watch_order_row=function(i) return rows[i+1] end
          local targets={'index=0 tick=194 saved=00000000000a214c model=02c4f610'}
          gate.motion_watch_target_row=function(i) return targets[i+1] end
          local events={'index=0 tick=574 saved=0000000000078855 event=start_travel'}
          gate.motion_watch_event_row=function(i) return events[i+1] end
          local refreshes={'index=0 tick=574 saved=0000000000078855 site=00ea1d9a'}
          gate.motion_watch_refresh_row=function(i) return refreshes[i+1] end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[:2],['watch','orders'])
        logs=list(self.lua.globals().logs.values())
        self.assertTrue(any('MOTION_ORDERS_ARMED' in line for line in logs))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        logs=list(self.lua.globals().logs.values())
        self.assertEqual(sum('MOTION_ORDER index=0 tick=193 saved=00000000000a214c site=006e0962' in line for line in logs),1)
        self.assertEqual(sum('MOTION_TARGET index=0 tick=194 saved=00000000000a214c model=02c4f610' in line for line in logs),1)
        self.assertEqual(sum('MOTION_EVENT index=0 tick=574 saved=0000000000078855 event=start_travel' in line for line in logs),1)
        self.assertEqual(sum('MOTION_REFRESH index=0 tick=574 saved=0000000000078855 site=00ea1d9a' in line for line in logs),1)
        for config,why in (("X4LAN_CONFIG.native_gate_motion_watch_orders=true",'motion watch orders need native_gate_motion_watch'),
                           ("X4LAN_CONFIG.native_gate_motion_watch={'00000000000a214c'};X4LAN_CONFIG.native_gate_motion_watch_orders=true;native=0",'motion watch orders refused')):
            self.setUp()
            self.lua.execute(config+"""
              local gate=package.loadlib('gate')()
              gate.motion_watch=function() return 1 end
              gate.motion_watch_frame=function() return 1 end
              gate.motion_watch_row=function() return nil end
              gate.motion_watch_status=function() return 'watched=1' end
              gate.motion_watch_orders=function() return native or 1 end
              gate.motion_watch_order_row=function() return nil end
              gate.motion_watch_target_row=function() return nil end
              gate.motion_watch_event_row=function() return nil end
              gate.motion_watch_refresh_row=function() return nil end
            """)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_physics_trace_from_arms_after_the_trace(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_physics_trace=2494
          X4LAN_CONFIG.native_gate_physics_trace_saved=true
          X4LAN_CONFIG.native_gate_physics_trace_from=2488
          local gate=package.loadlib('gate')();order={}
          gate.physics_trace=function(rows) order[#order+1]='trace:'..rows;return 1 end
          gate.physics_trace_saved=function() order[#order+1]='saved';return 1 end
          gate.physics_trace_from=function(from) order[#order+1]='from:'..from;return 1 end
          gate.physics_trace_status=function() return 'installed=1' end
          gate.physics_trace_row=function() return nil end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values()),['trace:2494','saved','from:2488'])
        self.assertTrue(any('PHYSICS_TRACE_FROM_ARMED from=2488' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=2000;X4LAN_CONFIG.native_gate_physics_trace_from=2488",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=2494;X4LAN_CONFIG.native_gate_physics_trace_from=0",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_physics_trace=2494;X4LAN_CONFIG.native_gate_physics_trace_from=2488;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.physics_trace=function() return 1 end
              gate.physics_trace_from=function() return native or 1 end
              gate.physics_trace_status=function() return 'stage=armed' end
              gate.physics_trace_row=function() return nil end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('physics trace from refused' in line for line in self.lua.globals().logs.values()),config)

    def test_view_rows_arm_after_view_points_and_drain_every_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_view_points='players'
          X4LAN_CONFIG.native_gate_view_rows=true
          local gate=package.loadlib('gate')();order={};rows={}
          gate.view_points=function(mode) order[#order+1]='view';return 1 end
          gate.view_points_frame=function() return 1 end
          gate.view_points_status=function() return 'mode=players frame='..state.issued end
          gate.view_points_rows=function(...) assert(select('#',...)==0);order[#order+1]='rows';return 1 end
          gate.view_points_row=function(i) if i<3 then return 'index='..i..' tick='..state.issued end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()),['view','rows']);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('VIEW_ROWS_ARMED' in line for line in lines))
        self.assertEqual(sum('VIEW_POINTS_ROW index=' in line for line in lines),3) # drained once, cursor kept
        self.assertFalse(any('ERROR' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_view_rows=true",'view rows need native_gate_view_points'),
                           ("X4LAN_CONFIG.native_gate_view_points='players';X4LAN_CONFIG.native_gate_view_rows=1",'view rows refused')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.view_points=function() return 1 end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=players' end
              gate.view_points_rows=function() return 1 end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_view_points_refuse_unknown_modes_native_refusal_and_a_failed_latch(self):
        for value,native,called in (("'camera'",1,False),("'PLAYERS'",1,False),('1',1,False),("'players'",0,True)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_view_points=%s
              local gate=package.loadlib('gate')()
              gate.view_points=function(mode) view_calls=(view_calls or 0)+1;return %d end
              gate.view_points_frame=function() return 1 end
              gate.view_points_status=function() return 'mode=off' end
            ''' % (value,native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('view points refused' in line for line in self.lua.globals().logs.values()))
            self.assertEqual(self.lua.globals().view_calls,1 if called else None)
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_view_points='players'
          local gate=package.loadlib('gate')()
          gate.view_points=function() return 1 end
          gate.view_points_frame=function() return 0 end
          gate.view_points_status=function() return 'stage=frame_guard failures=1' end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertEqual(self.lua.globals().state.active,0);self.assertEqual(self.lua.globals().reports,0)
        self.assertTrue(any('ERROR' in line and 'view points frame failed stage=frame_guard' in line for line in lines))

    def test_nav_probe_init_arms_after_the_cadence_and_needs_it(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_nav_rng=true
          X4LAN_CONFIG.native_gate_nav_cadence='far'
          X4LAN_CONFIG.native_gate_nav_probe_init=true
          local gate=package.loadlib('gate')();order={}
          gate.nav_cadence=function(mode) order[#order+1]='cadence';return 1 end
          gate.nav_cadence_status=function() return 'mode=far' end
          gate.nav_probe_init=function(...) assert(select('#',...)==0);order[#order+1]='probe';return 1 end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()),['cadence','probe']);self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('NAV_PROBE_INIT_ARMED' in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_nav_probe_init=true",'needs native_gate_nav_cadence'),
                           ("X4LAN_CONFIG.native_gate_nav_rng=true;X4LAN_CONFIG.native_gate_nav_cadence='far';X4LAN_CONFIG.native_gate_nav_probe_init=1",'nav probe init refused'),
                           ("X4LAN_CONFIG.native_gate_nav_rng=true;X4LAN_CONFIG.native_gate_nav_cadence='far';X4LAN_CONFIG.native_gate_nav_probe_init=true;native=0",'nav probe init refused')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.nav_cadence=function() return 1 end
              gate.nav_cadence_status=function() return 'mode=far' end
              gate.nav_probe_init=function() return native or 1 end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_command_order_arms_and_logs_status_and_rows_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_serial_pathing=true
          X4LAN_CONFIG.native_gate_path_determinism=3
          X4LAN_CONFIG.native_gate_travel_snapshot=true
          X4LAN_CONFIG.native_gate_command_order='sort'
          X4LAN_CONFIG.native_gate_command_order_rows=true
          local gate=package.loadlib('gate')();armed={};rows={'index=0 tick=1 source=saved:0000000000092d05 n=2 reordered=1 seq=x'}
          gate.command_order_rows=function(...) assert(select('#',...)==0);armed[#armed+1]='rows';return 1 end
          gate.path_determinism=function() return 1 end
          gate.path_determinism_status=function() return 'armed=1 mask=3' end
          gate.travel_snapshot=function() return 1 end
          gate.travel_snapshot_status=function() return 'armed=1 installed=1 read=1 tick=1 failures=0' end
          gate.command_order=function(mode,...) assert(select('#',...)==0);armed[#armed+1]=mode;return 1 end
          gate.command_order_status=function() return 'mode=sort armed=1 frame=1 multi=1' end
          gate.command_order_row=function(i) return rows[i+1] end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().armed.values()),['sort','rows']);self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('COMMAND_ORDER_ARMED mode=sort' in line for line in self.lua.globals().logs.values()))
        self.assertTrue(any('COMMAND_ORDER_ROWS_ARMED' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('COMMAND_ORDER tick=1 mode=sort armed=1 frame=1 multi=1' in line for line in lines))
        self.assertTrue(any('COMMAND_ORDER_ROW index=0 tick=1 source=saved:0000000000092d05' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_command_order='observe'",'command order refused'),
                           ("X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_command_order='sort'",'command order refused'),
                           ("X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_command_order='order'",'command order refused'),
                           ("X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_command_order='observe';native=0",'command order refused'),
                           ("X4LAN_CONFIG.native_gate_command_order_rows=true",'command order rows need native_gate_command_order'),
                           ("X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_command_order='observe';X4LAN_CONFIG.native_gate_command_order_rows=1",'command order rows refused')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.command_order=function() return native or 1 end
              gate.command_order_status=function() return 'mode=observe' end
              gate.command_order_row=function() return nil end
              gate.command_order_rows=function() return 1 end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_nav_params_init_arms_after_the_probe_init_before_the_player(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_nav_rng=true
          X4LAN_CONFIG.native_gate_nav_cadence='far'
          X4LAN_CONFIG.native_gate_nav_probe_init=true
          X4LAN_CONFIG.native_gate_nav_params_init=true
          X4LAN_CONFIG.native_gate_nav_player=true
          local gate=package.loadlib('gate')();order={}
          gate.nav_cadence=function(mode) order[#order+1]='cadence';return 1 end
          gate.nav_cadence_status=function() return 'mode=far' end
          gate.nav_probe_init=function() order[#order+1]='probe';return 1 end
          gate.nav_params_init=function(...) assert(select('#',...)==0);order[#order+1]='params';return 1 end
          gate.nav_player=function() order[#order+1]='player';return 1 end
          gate.nav_player_status=function() return 'installed=1' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()),['cadence','probe','params','player']);self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('NAV_PARAMS_INIT_ARMED' in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_nav_params_init=true",'nav params init needs native_gate_nav_cadence'),
                           ("X4LAN_CONFIG.native_gate_nav_rng=true;X4LAN_CONFIG.native_gate_nav_cadence='far';X4LAN_CONFIG.native_gate_nav_params_init=1",'nav params init refused'),
                           ("X4LAN_CONFIG.native_gate_nav_rng=true;X4LAN_CONFIG.native_gate_nav_cadence='far';X4LAN_CONFIG.native_gate_nav_params_init=true;native=0",'nav params init refused')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.nav_cadence=function() return 1 end
              gate.nav_cadence_status=function() return 'mode=far' end
              gate.nav_params_init=function() return native or 1 end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_nav_player_arms_after_the_probe_init_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_nav_rng=true
          X4LAN_CONFIG.native_gate_nav_cadence='far'
          X4LAN_CONFIG.native_gate_nav_probe_init=true
          X4LAN_CONFIG.native_gate_nav_player=true
          local gate=package.loadlib('gate')();order={}
          gate.nav_cadence=function(mode) order[#order+1]='cadence';return 1 end
          gate.nav_cadence_status=function() return 'mode=far' end
          gate.nav_probe_init=function() order[#order+1]='probe';return 1 end
          gate.nav_player=function(...) assert(select('#',...)==0);order[#order+1]='player';return 1 end
          gate.nav_player_status=function() return 'installed=1 frame=1 rows=0' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().order.values()),['cadence','probe','player']);self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('NAV_PLAYER_ARMED' in line for line in self.lua.globals().logs.values()))
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;update()')
        self.assertTrue(any('NAV_PLAYER tick=1 installed=1 frame=1 rows=0' in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_nav_player=true",'nav player needs native_gate_nav_cadence'),
                           ("X4LAN_CONFIG.native_gate_nav_rng=true;X4LAN_CONFIG.native_gate_nav_cadence='far';X4LAN_CONFIG.native_gate_nav_player=1",'nav player refused'),
                           ("X4LAN_CONFIG.native_gate_nav_rng=true;X4LAN_CONFIG.native_gate_nav_cadence='far';X4LAN_CONFIG.native_gate_nav_player=true;native=0",'nav player refused')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.nav_cadence=function() return 1 end
              gate.nav_cadence_status=function() return 'mode=far' end
              gate.nav_player=function() return native or 1 end
              gate.nav_player_status=function() return 'installed=1' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_attention_all_arms_after_boot_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_attention_rng=true
          X4LAN_CONFIG.native_gate_attention_all=true
          local gate=package.loadlib('gate')();order={}
          gate.attention_all=function(...) assert(select('#',...)==0);order[#order+1]='arm';return 1 end
          gate.attention_all_status=function() order[#order+1]='status';return 'armed=1 calls=3' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertEqual(list(self.lua.globals().order.values())[0],'arm')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('ATTENTION_ALL_ARMED' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_attention_all=true",'attention all refused'),
                           ("X4LAN_CONFIG.native_gate_attention_rng=true;X4LAN_CONFIG.native_gate_attention_all='yes'",'attention all refused'),
                           ("X4LAN_CONFIG.native_gate_attention_initial_refresh=true;X4LAN_CONFIG.native_gate_attention_all=true;native=0",'attention all refused')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.attention_all=function() return native or 1 end
              gate.attention_all_status=function() return 'armed=0' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),why)

    def test_fork_save_arms_on_the_first_admitted_tick_and_repeats(self):
        """native_gate_fork_save (D14): armed with the profile's save folder once admitted, a line per change of
        state, and with every=K the next request K ticks after the last, past the current tick."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_fork_save={tick=5,name='join',every=4,budget_ms=80}
          local gate=package.loadlib('gate')();calls={};fs_state='off'
          gate.platform=function() return 'linux' end
          gate.fork_save=function(tick,name,folder,budget,watchdog)
            calls[#calls+1]=table.concat({tick,name,folder,budget,watchdog},',');fs_state='armed';return 1
          end
          gate.fork_save_status=function() return 'state='..fs_state..' tick=0' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().calls.values()),[])  # not before admission
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(list(self.lua.globals().calls.values()),['5,join,fake/45841/save,80,0'])
        self.lua.execute("fs_state='running';state.issued=2;update()")
        self.lua.execute("state.issued=3;update()")
        self.lua.execute("fs_state='done';state.issued=12;update()")  # 9 passed while it ran: the next is 13+
        self.assertEqual(list(self.lua.globals().calls.values()),['5,join,fake/45841/save,80,0','17,join,fake/45841/save,80,0'])
        lines=[line for line in self.lua.globals().logs.values() if 'FORK_SAVE' in line]
        self.assertEqual(sum('state=running' in line for line in lines),1)
        self.assertTrue(any('FORK_SAVE at=12 state=done' in line for line in lines))
        self.assertTrue(any('FORK_SAVE_ARMED request=2 tick=17 name=join ok=1 at=12' in line for line in lines))
        # A list of ticks: each file named after its tick; a tick that passed while the child ran is skipped.
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_fork_save={tick={5,7,20},name='j'}
          local gate=package.loadlib('gate')();calls={};fs_state='off'
          gate.platform=function() return 'linux' end
          gate.fork_save=function(tick,name) calls[#calls+1]=tick..':'..name;fs_state='armed';return 1 end
          gate.fork_save_status=function() return 'state='..fs_state..' tick=0' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute("update();fs_state='running';state.issued=5;update();fs_state='done';state.issued=8;update()")
        self.assertEqual(list(self.lua.globals().calls.values()),['5:j5','20:j20'])
        self.assertTrue(any('FORK_SAVE_SKIPPED tick=7 at=8' in line for line in self.lua.globals().logs.values()))
        # slot='p2': this client (p1) never forks, its status is still logged.
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_fork_save={tick=5,name='join',slot='p2'}
          local gate=package.loadlib('gate')();calls=0
          gate.platform=function() return 'linux' end
          gate.fork_save=function() calls=calls+1;return 1 end
          gate.fork_save_status=function() return 'state=off tick=0' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        self.assertEqual(self.lua.globals().calls,0)
        self.assertTrue(any('FORK_SAVE at=1 state=off' in line for line in self.lua.globals().logs.values()))
        # Only the Linux gate has it.
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_fork_save={tick=5,name='join'}
          local gate=package.loadlib('gate')()
        ''')
        with self.assertRaisesRegex(LuaError,'native_gate_fork_save needs the Linux gate'):
            self.lua.execute(SOURCE)

    def test_a_raw_save_is_armed_raw_and_its_row_names_the_gates_file(self):
        """native_gate_save_raw: gate.save_arm's fourth argument 1 (X4's compression off for that save), and the
        PERIODIC_SAVE row names the file gate.save_file says (s<T>.xml); without the key 0 and a gate without save_file
        the .xml.gz as before (synthetic: a stand-in gate)."""
        for raw, has_file, want_arg, want_file in ((True, True, '1', 'mpsave/s300.xml'), (None, True, '0', 'mpsave/s300.xml.gz'),
                                                   (True, False, '1', 'mpsave/s300.xml.gz')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_raw=%s
              local gate=package.loadlib('gate')();calls={};save_text='idle|0|0|-|0|-'
              gate.save_arm=function(tick,folder,drop,raw) calls[#calls+1]=table.concat({tick,folder,drop,raw},',');save_text='armed|'..tick..'|0|-|0|-';return 1 end
              gate.save_result=function() return save_text end
              if %s then gate.save_file=function() return save_text:match('^done') and ('mpsave/s300.'..(%s and 'xml' or 'xml.gz')) or nil end end
            ''' % ('true' if raw else 'nil', 'true' if has_file else 'false', 'true' if raw else 'false'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update();state.issued=270;update()')
            self.assertEqual(list(self.lua.globals().calls.values()), ['300,fake/45841/save,0,' + want_arg])
            self.lua.execute("save_text='done|300|1234|"+'ab'*32+"|400|-';state.issued=301;update()")
            lines = [line for line in self.lua.globals().logs.values() if 'PERIODIC_SAVE saved' in line]
            self.assertEqual(len(lines), 1)
            self.assertIn(f'PERIODIC_SAVE saved tick=300 file={want_file} bytes=1234 sha256=' + 'ab'*32 + ' ms=400 at=301', lines[0])

    def test_a_gzip_save_is_armed_with_two_and_raw_wins(self):
        """native_gate_save_gzip: gate.save_arm's fourth argument 2 (X4 writes the XML, the gate's job gzips it off the step);
        native_gate_save_raw beside it wins (1) (synthetic: a stand-in gate)."""
        for gzip, raw, want_arg in ((True, None, '2'), (True, True, '1'), (False, None, '0')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_gzip=%s;X4LAN_CONFIG.native_gate_save_raw=%s
              local gate=package.loadlib('gate')();calls={};save_text='idle|0|0|-|0|-'
              gate.save_arm=function(tick,folder,drop,raw) calls[#calls+1]=table.concat({tick,folder,drop,raw},',');save_text='armed|'..tick..'|0|-|0|-';return 1 end
              gate.save_result=function() return save_text end
            ''' % ('true' if gzip else 'false', 'true' if raw else 'nil'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update();state.issued=270;update()')
            self.assertEqual(list(self.lua.globals().calls.values()), ['300,fake/45841/save,0,' + want_arg])

    def test_periodic_save_interval_adapts_to_the_hold(self):
        """native_gate_save_adapt without the input wire (one client): after the save of tick T the next one is the first
        multiple of N from T + hold/share on (60 Hz: a 300 ms hold at share 0.02 is 900 ticks), never sooner than N and
        never later than most x N; the multiples in between are deferred rows (synthetic: a stand-in gate)."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_adapt=true
          local gate=package.loadlib('gate')();calls={};last='idle|0|0|-|0|-';hold={[300]=300,[1200]=10,[1500]=100000}
          gate.save_arm=function(tick) calls[#calls+1]=tick;last='done|'..tick..'|5|'..string.rep('ab',32)..'|'..(hold[tick] or 1)..'|-';return 1 end
          gate.save_result=function() return last end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.lua.execute('for t=270,3500 do state.issued=t;update() end')
        # 300 (hold 300 ms: next 1200), 1200 (10 ms: the floor, 1500), 1500 (100 s: the ceiling, 6 x 300 = 1800 later: 3300).
        self.assertEqual(list(self.lua.globals().calls.values()), [300, 1200, 1500, 3300])
        lines = list(self.lua.globals().logs.values())
        self.assertTrue(any('PERIODIC_SAVE_HOLD tick=300 slot=1 ms=300 at=301' in l for l in lines))
        self.assertTrue(any('PERIODIC_SAVE_NEXT tick=300 hold_ms=300 interval=900 next=1200 every=300 share=0.02' in l for l in lines))
        self.assertTrue(any('PERIODIC_SAVE_NEXT tick=1500 hold_ms=100000 interval=1800 next=3300' in l for l in lines))
        self.assertEqual(sorted(int(l.split('deferred tick=')[1].split()[0]) for l in lines if 'PERIODIC_SAVE deferred' in l),
                         [600, 900, 1800, 2100, 2400, 2700, 3000])
        self.assertTrue(any('PERIODIC_SAVE deferred tick=600 next=1200' in l for l in lines))

    def test_periodic_save_holds_travel_in_the_save_section(self):
        """With the input wire every client sends its own hold in the 'save' section (version 1, T and ms as u32 LE) and
        every client applies the same reports: the longest hold of the clients sets the next save (synthetic: the probe's
        multiplexer adapter called directly, a stand-in gate)."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_adapt={share=0.05,most=4};X4LAN_CONFIG.native_gate_clients=2
          local gate=package.loadlib('gate')();calls={};last='idle|0|0|-|0|-'
          gate.save_arm=function(tick) calls[#calls+1]=tick;last='saved|'..tick..'|0|-|200|-';return 1 end
          gate.save_result=function(T) if T then return 'done|'..T..'|5|'..string.rep('ab',32)..'|200|-' end return last end
          gate.wire=function(version,clients) return (version==3 and clients==2) and 1 or 0 end
          blobs={};gate.propose=function(tick,blob) if blob~='' then blobs[#blobs+1]=tick..':'..blob end return 1 end
          gate.report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end
        ''')
        self.lua.execute("providers={};X4LAN_JOIN_CORE={provide=function(name,save,restore) providers[name]={save=save,restore=restore} end}")
        self.lua.execute(MUX);self.lua.execute(SOURCE)
        self.lua.execute("save=X4LAN_NATIVE_INPUTS.sections.save.adapter")
        self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;state.inputs={'',''}")
        self.lua.execute('for t=270,302 do state.issued=t;update() end')
        self.assertEqual(list(self.lua.globals().calls.values()), [300])
        # This client's report in its next blob, once: a container with the save section alone (01 | 300 | 200 ms).
        self.assertEqual(list(self.lua.globals().blobs.values()), ['301:4d01' + '5609' + '01' + '2c010000' + 'c8000000'])
        self.lua.execute("q=save.proposal(400,480)")
        self.assertIsNone(self.lua.globals().q)
        # Both clients' reports applied at tick 306: the other client's 900 ms (60 Hz, share 0.05: 1080 ticks -> next 1380).
        self.lua.execute("r=save.apply(306,{'01'..'2c010000'..'c8000000','01'..'2c010000'..'84030000'},2,1)")
        self.assertEqual(self.lua.globals().r, '1:300:200,2:300:900')
        self.lua.execute('for t=307,1700 do state.issued=t;update() end')
        self.assertEqual(list(self.lua.globals().calls.values()), [300, 1500])
        lines = list(self.lua.globals().logs.values())
        self.assertTrue(any('PERIODIC_SAVE_NEXT tick=300 hold_ms=900 interval=1080 next=1380' in l for l in lines))
        self.assertTrue(any('INPUT_SECTION ARMED section=save owner=periodic_save' in l for l in lines))
        # A joiner's package carries the state ('periodic_save' provider): the next allowed tick, the newest save's reports,
        # the interval of now, a retry's tick and count, the last multiple used.
        self.assertEqual(self.lua.eval('providers.periodic_save.save()'), '1380|300|1:200,2:900|300|-|0|1500|0')   # the save of 1500's reports not applied here
        self.lua.execute("providers.periodic_save.restore('2400|1500|1:7000|600|1830|2|1200|3')")
        self.assertEqual(self.lua.eval('providers.periodic_save.save()'), '2400|1500|1:7000|600|1830|2|1200|3')

    def _autosave_reports(self, own, reports, to=3700, scenes=0):
        """One client of two whose gate answers the saves as own says ({tick: result words}, else made), and the reports of
        both clients applied at ticks ({tick: (client 1's, client 2's)}): what this client armed. scenes: the full-screen scenes."""
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=3000;X4LAN_CONFIG.native_gate_save_adapt=true;X4LAN_CONFIG.native_gate_clients=2
          local gate=package.loadlib('gate')();calls={};own={};last='idle|0|0|-|0|-'
          gate.save_arm=function(tick) calls[#calls+1]=tick;last=own[tick] or 'saved|'..tick..'|0|-|200|-';return 1 end
          gate.save_result=function(T) if T then return 'done|'..T..'|5|'..string.rep('ab',32)..'|200|-' end return last end
          gate.wire=function(version,clients) return (version==3 and clients==2) and 1 or 0 end
          blobs={};gate.propose=function(tick,blob) if blob~='' then blobs[#blobs+1]=tick..':'..blob end return 1 end
          gate.report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end
        ''')
        self.lua.execute(f"package.loadlib('gate')().md_fullscreen_status=function() return 'armed=1 installed=1/1/1/1/1 live={scenes}/0/0 seen=1' end")
        for tick, words in own.items():
            self.lua.execute(f"own[{tick}]='failed|{tick}|0|-|0|{words}'")
        self.lua.execute("providers={};X4LAN_JOIN_CORE={provide=function(name,save,restore) providers[name]={save=save,restore=restore} end}")
        self.lua.execute(MUX);self.lua.execute(SOURCE)
        self.lua.execute("save=X4LAN_NATIVE_INPUTS.sections.save.adapter")
        self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;state.inputs={'',''}")
        at = 2960
        for tick in sorted(reports):
            self.lua.execute(f'for t={at},{tick} do state.issued=t;update() end')
            one, two = reports[tick]
            self.lua.execute(f"save.apply({tick},{{'{one}','{two}'}},2,1)")
            at = tick + 1
        self.lua.execute(f'for t={at},{to} do state.issued=t;update() end')
        return list(self.lua.globals().calls.values())

    @staticmethod
    def _save_report(tick, number):
        return '01' + tick.to_bytes(4, 'little').hex() + number.to_bytes(4, 'little').hex()

    def test_a_refused_autosave_is_tried_again_by_every_client_or_by_none(self):
        """26 Dec: X4 refused one client's autosave alone, that client alone prepared a second try 270 ticks on, and the
        worlds were unlike from there. The second try follows from the reports, which every client applies alike (synthetic:
        a stand-in gate, the probe's multiplexer adapter called directly)."""
        refused, made = (lambda T, code=3: self._save_report(T, 0xff000000 + code)), (lambda T: self._save_report(T, 200))
        nobody = {3000: 'is_saving_possible_3'}
        logs = lambda text: [line for line in self.lua.globals().logs.values() if text in line]
        # The other client has the save: the refused one does not try again, whichever report comes first.
        for reports in ({3006: (refused(3000), made(3000))}, {3006: (refused(3000), ''), 3040: ('', made(3000))},
                        {3006: ('', made(3000)), 3040: (refused(3000), '')}):
            self.assertEqual(self._autosave_reports(nobody, reports), [3000], reports)
            self.assertEqual(self.lua.eval('providers.periodic_save.save()').split('|')[4:6], ['-', '0'], reports)
            self.assertTrue(logs('PERIODIC_SAVE_RETRY tick=3000 to=0 for=made '), reports)
            self.assertEqual(self._autosave_reports({}, reports), [3000], reports)   # the client that made it
        # Its own refusal goes out once, with X4's code (3000 = 0xbb8, 3).
        self._autosave_reports(nobody, {})
        self.assertEqual([b.split(':')[1] for b in self.lua.globals().blobs.values()], ['4d01' + '5609' + refused(3000)])
        self.assertEqual(refused(3000), '01' + 'b80b0000' + '030000ff')
        self.assertTrue(logs('PERIODIC_SAVE_FAILED tick=3000 state=failed why=is_saving_possible_3 retry=asked at=3001'))
        # Without a report nobody tries again.
        self.assertEqual(self._autosave_reports(nobody, {}), [3000])
        # Refused by all, for reasons of their own: all try again at one tick. So does a client that could not write at all.
        for own in ('is_saving_possible_9', 'is_saving_possible_3', 'engine_save_pending', 'disk_full'):
            both = {3006: (refused(3000, 255), refused(3000, 3))}
            self.assertEqual(self._autosave_reports({3000: own}, both), [3000, 3300], own)
            self.assertTrue(logs('PERIODIC_SAVE_RETRY tick=3000 to=3300 slot=2 why=is_saving_possible_3 tries=0 at=3006'), own)
            self.assertTrue(logs('PERIODIC_SAVE_RETRY tick=3000 to=0 for=no_use slot=1 why=failed '), own)
        # No use for anybody: none.
        self.assertEqual(self._autosave_reports({3000: 'disk_full'}, {3006: (refused(3000, 255), refused(3000, 255))}), [3000])
        # A report applied when the second try could be under way changes nothing any more.
        self.assertEqual(self._autosave_reports(nobody, {3006: (refused(3000), ''), 3241: ('', made(3000))}), [3000, 3300])
        self.assertEqual(self._autosave_reports(nobody, {3241: (refused(3000), '')}), [3000])

    def test_an_autosave_in_a_talk_or_a_scene_is_left_out_by_every_client(self):
        """26 Dec: whichever report comes first and whatever the other client says of the same save: no second try for anybody, one
        row, and the next one at its time."""
        word, logs = self._save_report, lambda text: [line for line in self.lua.globals().logs.values() if text in line]
        for code in (6, 7, 249, 10):   # 249: X4's 9 while a full-screen scene is on
            busy, disk = word(3000, 0xff000000 + code), word(3000, 0xff000000 + 251)
            own = {3000: f'is_saving_possible_{9 if code == 249 else code}'}
            for reports in ({3006: (busy, busy)}, {3006: (busy, disk)}, {3006: (disk, busy)}, {3006: (disk, ''), 3040: ('', busy)},
                            {3006: (busy, ''), 3040: ('', disk)}):
                for mine in (own, {3000: 'engine_save_pending'}):
                    with self.subTest(code=code, reports=reports, mine=mine):
                        self.assertEqual(self._autosave_reports(mine, reports, to=6010), [3000, 6000])
                        self.assertEqual(len(logs('PERIODIC_SAVE left_out')), 1)
                        self.assertTrue(logs('PERIODIC_SAVE left_out tick=3000 for=' + ('talk' if code < 8 else 'scene') + ' count=1 '))
                        self.assertEqual(self.lua.eval('X4LAN_TALK.state()'), 'v2|6000|0|0|3000|1|-')
            # Somebody has it: it is not left out behind that, and the row behind an earlier one says so.
            self.assertEqual(self._autosave_reports(own, {3006: ('', word(3000, 200)), 3040: (busy, '')}), [3000])
            self.assertEqual(logs('PERIODIC_SAVE left_out'), [])
            self.assertEqual(self._autosave_reports(own, {3006: (busy, ''), 3040: ('', word(3000, 200))}), [3000])
            self.assertTrue(logs('PERIODIC_SAVE_RETRY tick=3000 to=0 for=made slot=2 '))

    def test_a_refusal_for_a_scene_says_so_in_the_report(self):
        """X4 has one reason, 9, for a full-screen scene and for a video call: the client's own table of scenes tells them apart."""
        for scenes, words, code in ((0, 'is_saving_possible_9', 9), (1, 'is_saving_possible_9', 249), (1, 'is_saving_possible_3', 3)):
            self._autosave_reports({3000: words}, {}, scenes=scenes)
            self.assertEqual([b.split(':')[1] for b in self.lua.globals().blobs.values()],
                             ['4d01' + '5609' + self._save_report(3000, 0xff000000 + code)], (scenes, words))
            errors = [line for line in self.lua.globals().logs.values() if 'PERIODIC_SAVE_FAILED' in line]
            self.assertEqual(len(errors), 1 if code == 3 else 0, (scenes, words))

    def test_an_autosave_in_a_call_is_tried_again_by_every_client(self):
        """29 Dec (r6-dock2-a-0296f13): a video call of 1,000 ticks cost the autosave, the next one was a whole interval away. A
        try disturbs no call: the save is made soon after it, and left out only when the last try meets a call too."""
        word, logs = self._save_report, lambda text: [line for line in self.lua.globals().logs.values() if text in line]
        state = lambda: self.lua.eval('providers.periodic_save.save()').split('|')
        call, name = (lambda T: word(T, 0xff000000 + 9)), 'is_saving_possible_9'
        disk = word(3000, 0xff000000 + 251)
        # Whichever report comes first, and for a client whose own X4 said something else: one more try at one tick, made.
        for first in ((call(3000), call(3000)), (call(3000), disk), (call(3000), '')):
            for mine in (name, 'engine_save_pending'):
                with self.subTest(first=first, mine=mine):
                    calls = self._autosave_reports({3000: mine}, {3006: first, 3306: (word(3300, 200),) * 2}, to=6010)
                    self.assertEqual(calls, [3000, 3300, 6000])
                    self.assertEqual(logs('PERIODIC_SAVE left_out'), [])
                    self.assertTrue(logs(f'PERIODIC_SAVE_RETRY tick=3000 to=3300 slot=1 why={name} tries=0 at=3006 calls=1'))
                    self.assertEqual(state()[4:], ['-', '0', '6000', '1'])
        # A talk or a full-screen scene beside the call keeps its rule, whichever of the two is heard first.
        for code, kind in ((6, 'talk'), (249, 'scene')):
            other = word(3000, 0xff000000 + code)
            for both in ((call(3000), other), (other, call(3000))):
                self.assertEqual(self._autosave_reports({3000: name}, {3006: both}, to=6010), [3000, 6000], both)
                self.assertEqual(len(logs(f'PERIODIC_SAVE left_out tick=3000 for={kind} count=1 ')), 1, both)
        # Calls without an end: twelve more tries, then this one is left out and the next one comes at its time.
        ticks = [3000 + 300 * i for i in range(13)]
        calls = self._autosave_reports({T: name for T in ticks}, {T + 6: (call(T),) * 2 for T in ticks}, to=9010)
        self.assertEqual(calls, ticks + [9000])
        self.assertEqual(len(logs('PERIODIC_SAVE left_out')), 1)
        self.assertTrue(logs(f'PERIODIC_SAVE left_out tick=6600 for=call count=1 slot=1 why={name} at=6606'))
        self.assertEqual(state()[4:], ['-', '0', '9000', '12'])

    def test_the_tries_of_a_refused_autosave_count_alike(self):
        """Six saves in all for a refusal that no talk and no scene explains: counted where every client prepares the save, so a
        joiner's package says the same from any client."""
        for code, tries in ((3, 5), (8, 5)):
            ticks = [3000 + 300 * i for i in range(9)]
            reports = {T + 6: (self._save_report(T, 0xff000000 + code),) * 2 for T in ticks}
            calls = self._autosave_reports({T: f'is_saving_possible_{code}' for T in ticks}, reports, to=5450)
            self.assertEqual(calls, ticks[:tries + 1], code)
            again, count = self.lua.eval('providers.periodic_save.save()').split('|')[4:6]
            self.assertEqual((again, count), ('-', '5'), code)

    def _opened(self, lists, own=(), every=1, more='', to=700):
        """A sharing game whose list of owners is lists ({tick: words}): the rows about its saves, and what the gate was asked to arm."""
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_sector_open_saves=%d;X4LAN_CONFIG.native_gate_sector_owner={every=600,spread=true,lane=true}
          X4LAN_CONFIG.native_gate_clients=2
          %s
          local gate=package.loadlib('gate')();calls={};own={};lists={};at=0;last='idle|0|0|-|0|-'
          gate.save_arm=function(tick,folder,drop) calls[#calls+1]=tick;last=own[tick] or 'saved|'..tick..'|0|-|200|-';return 1 end
          gate.save_result=function(T) if T then return 'done|'..T..'|5|'..string.rep('ab',32)..'|200|-' end return last end
          gate.own_snap=function(op) return op==19 and 'sectors=0  far=1' or op==20 and '1' or '' end
          gate.path_parallel_status=function(what) return what=='owners' and lists[state.issued] or what=='young' and 'py=1 sown_vs_sum=7 sown_dw_state=ab' or '' end
          gate.wire=function(version,clients) return (version==3 and clients==2) and 1 or 0 end
          gate.propose=function() return 1 end
          gate.report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end
          providers={};X4LAN_JOIN_CORE={provide=function(name,save,restore) providers[name]={save=save,restore=restore} end}
        ''' % (every, more))
        for tick, words in lists.items():
            self.lua.execute(f"lists[{tick}]='known=9 owned={len(words.split())}{' ' + words if words else ''}'")
        for tick, words in own:
            self.lua.execute(f"own[{tick}]='failed|{tick}|0|-|0|{words}'")
        self.lua.execute(MUX);self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;state.inputs={'',''}")
        self.lua.execute(f'for t=1,{to} do state.issued=t;update() end')
        rows = [line.split('NATIVE_GATE ')[1] for line in self.lua.globals().logs.values() if 'OPEN_SAVE' in line or 'PERIODIC_SAVE' in line]
        return list(self.lua.globals().calls.values()), rows

    def test_a_save_behind_an_opened_sector(self):
        """native_gate_sector_open_saves (a test's switch): X4 saves 3 ticks behind a step in which somebody's sector became
        everybody's, by the list of owners that is the same on every client, and nothing is prepared for it or tried again."""
        lists = {100: '1a/1 2b/2 3c/1', 200: '1a/1 2b/2 3c/2', 300: '1a/1', 400: '1a/1 2b/2', 500: ''}
        calls, rows = self._opened(lists)
        self.assertEqual(calls, [303, 503])   # not where one got another owner (200) or an owner (100, 400)
        self.assertIn('for=opening opened=2b/2,3c/2 nth=1', rows[0])
        self.assertTrue(rows[1].startswith('PERIODIC_SAVE saved tick=303 file=mpsave/s303.xml.gz '), rows)
        sums = [line.split('NATIVE_GATE ')[1] for line in self.lua.globals().logs.values() if 'OPEN_SUMS' in line]
        self.assertEqual(sums, [f'SECTOR_OPEN_SUMS tick={t} po_shapes=? pb_places=? ie_sum=? ma_sum=? ox_opened_sum=? vs_sum=7 dw_state=ab'
                                for t in (300, 301, 302, 303, 500, 501, 502, 503)])
        self.assertEqual(self._opened(lists, every=2)[0], [303])
        # X4's no: a row, no second try, no error.
        calls, rows = self._opened(lists, own=[(303, 'is_saving_possible_9')])
        self.assertEqual(calls, [303, 503])
        self.assertTrue(any(row.startswith('SECTOR_OPEN_SAVE none tick=303 why=is_saving_possible_9') for row in rows), rows)
        self.assertFalse([row for row in rows if 'FAILED' in row or 'RETRY' in row])
        # An autosave armed already goes before it; twelve at most.
        calls, rows = self._opened({100: '1a/1', 290: ''}, more='X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_sector_saves=false', to=310)
        self.assertEqual(calls, [300])
        self.assertTrue(any('none tick=293 why=another_save' in row for row in rows), rows)
        many = {t: '1a/1' if t % 40 else '' for t in range(20, 700, 20)}
        self.assertEqual(len(self._opened(many)[0]), 12)

    def test_periodic_save_passes_the_deflate_level(self):
        """native_gate_save_level (a session default, 1): gate.save_arm's fifth argument, X4's deflate level for that save;
        absent or not 1-9: 0, X4's own level; raw stays the fourth argument (synthetic: a stand-in gate)."""
        for level, want in (('1', '0,1'), ('nil', '0,0'), ('12', '0,0')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_level=%s
              local gate=package.loadlib('gate')();calls={}
              gate.save_arm=function(tick,folder,drop,raw,level) calls[#calls+1]=table.concat({tick,drop,raw,level},',');return 1 end
              gate.save_result=function() return 'armed|300|0|-|0|-' end
            ''' % level)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update();state.issued=270;update()')
            self.assertEqual(list(self.lua.globals().calls.values()), ['300,0,' + want], level)

    def test_periodic_save_rows_wait_for_the_hash_on_the_gates_thread(self):
        """A gate that hashes the file on a job thread (session/periodic_save.h): the arming says 'saved' at T+1 on every
        client and the probe goes on from there (the next save armed, the older one dropped), while the PERIODIC_SAVE row
        waits for gate.save_result(T) to say done; a hash not done 3600 ticks on is one ERROR row, no retry (synthetic: a
        stand-in gate)."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_keep=2
          local gate=package.loadlib('gate')();calls={};last='idle|0|0|-|0|-';jobs={};files={}
          gate.save_arm=function(tick,folder,drop) calls[#calls+1]=tick..','..drop;last='saved|'..tick..'|0|-|2500|-';jobs[tick]='hashing|'..tick..'|0|-|2500|-';return 1 end
          gate.save_result=function(T) if T then return jobs[T] or ('idle|'..T..'|0|-|0|-') end return last end
          gate.save_file=function(T) return files[T] end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.lua.execute('for t=270,575 do state.issued=t;update() end')
        logs=lambda text: [line for line in self.lua.globals().logs.values() if text in line]
        self.assertEqual(list(self.lua.globals().calls.values()),['300,0','600,0'])   # 600 armed while 300 still hashes
        self.assertFalse(logs('PERIODIC_SAVE saved') or logs('FAILED'))
        self.lua.execute("jobs[300]='done|300|1234|"+'ab'*32+"|2500|-';files[300]='mpsave/s300.xml';state.issued=576;update()")
        self.assertEqual(len(logs('PERIODIC_SAVE saved')),1)
        self.assertIn('PERIODIC_SAVE saved tick=300 file=mpsave/s300.xml bytes=1234 sha256='+'ab'*32+' ms=2500 at=576',logs('PERIODIC_SAVE saved')[0])
        self.lua.execute('for t=577,880 do state.issued=t;update() end')
        self.assertEqual(list(self.lua.globals().calls.values())[2],'900,300')   # made: 300 and 600, so 300 goes with 900
        # 600's hash never ends here: one ERROR row 3600 ticks on, and the saves after it go on
        self.lua.execute('for t=881,4200 do state.issued=t;update() end')
        self.assertFalse(logs('PERIODIC_SAVE_FAILED'))
        self.lua.execute('state.issued=4201;update()')
        self.assertEqual([r for r in logs('PERIODIC_SAVE_FAILED') if 'tick=600' in r][0].split('PERIODIC_SAVE_FAILED ')[1],
                         'tick=600 state=hashing why=- retry=0 at=4201')
        self.assertEqual(len(logs('PERIODIC_SAVE_FAILED')),1)

    def test_a_timed_save_is_said_before_and_after_in_the_chat_box(self):
        """native_gate_save_notice: 'Autosaving in N s.' once, at most 5 s before the save's tick, shown until then; after
        it 'Autosaved in X s.' with X4's stop, shown 4 s (synthetic: a stand-in gate and chat)."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=1200;X4LAN_CONFIG.native_gate_save_notice=true
          local gate=package.loadlib('gate')();save_text='idle|0|0|-|0|-'
          gate.save_arm=function(tick) save_text='armed|'..tick..'|0|-|0|-';return 1 end
          gate.save_result=function() return save_text end
          notices={}
          X4LAN_CHAT={notice=function(text,color,kind,show_s) notices[#notices+1]=text..'|'..kind..'|'..string.format('%.1f',show_s) end}
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE)
        for t in range(1, 1200, 5):
            self.lua.execute('state.issued=%d;update()' % t)
        said = list(self.lua.globals().notices.values())
        self.assertEqual(len(said), 1, said)
        text, kind, show = said[0].split('|')
        self.assertTrue(text.startswith('Autosaving in ') and text.endswith(' s.') and kind == 'save' and 0.5 < float(show) <= 5, said)
        self.lua.execute("save_text='done|1200|1234|"+'ab'*32+"|2800|-';state.issued=1201;update()")
        self.assertEqual(list(self.lua.globals().notices.values())[1:], ['Autosaved in 2.8 s.|save|4.0'])
        self.lua.execute('state.issued=1500;update()')
        self.assertEqual(len(self.lua.globals().notices), 2)   # the next one only near 2400

    def test_periodic_save_arms_each_multiple_ahead_and_reports_each_save(self):
        """native_gate_save_every: gate.save_arm for the next multiple of N at most 30 ticks ahead (with the profile's save
        folder and the save to drop, K saves back), one PERIODIC_SAVE row per save, an ERROR row for a failed one, and one
        row on a gate without the save (synthetic: a stand-in gate)."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=300;X4LAN_CONFIG.native_gate_save_keep=2
          local gate=package.loadlib('gate')();calls={};save_text='idle|0|0|-|0|-'
          gate.save_arm=function(tick,folder,drop) calls[#calls+1]=table.concat({tick,folder,drop},',');save_text='armed|'..tick..'|0|-|0|-';return 1 end
          gate.save_result=function() return save_text end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.lua.execute('state.issued=269;update()')
        self.assertEqual(list(self.lua.globals().calls.values()),[])   # 31 ticks ahead: not yet
        self.lua.execute('state.issued=270;update();state.issued=271;update()')
        self.assertEqual(list(self.lua.globals().calls.values()),['300,fake/45841/save,0'])   # once, nothing to drop yet
        self.lua.execute('state.issued=300;update()')   # step 300 issued: its boundary has not run
        self.lua.execute("save_text='done|300|1234|"+'ab'*32+"|2500|-';state.issued=301;update()")
        self.lua.execute('state.issued=575;update()')
        self.lua.execute("save_text='done|600|1234|"+'cd'*32+"|2500|-';state.issued=601;update()")
        self.lua.execute('state.issued=880;update()')   # the third save: with it two stay, the first goes
        # X4 refuses 900 (a call of the simulation): again at 1200 - which is the next multiple here - and at 1500 it is made
        self.lua.execute("save_text='failed|900|0|-|0|is_saving_possible';state.issued=901;update()")
        self.lua.execute('state.issued=1175;update()')
        self.lua.execute("save_text='done|1200|1234|"+'ef'*32+"|2500|-';state.issued=1201;update()")
        self.lua.execute('state.issued=1480;update()')
        self.assertEqual(list(self.lua.globals().calls.values()),
                         ['300,fake/45841/save,0','600,fake/45841/save,0','900,fake/45841/save,300','1200,fake/45841/save,300',
                          '1500,fake/45841/save,600'])
        lines=[line for line in self.lua.globals().logs.values() if 'PERIODIC_SAVE' in line]
        self.assertTrue(any('PERIODIC_SAVE armed tick=300 at=270' in line for line in lines))
        self.assertTrue(any('PERIODIC_SAVE saved tick=300 file=mpsave/s300.xml.gz bytes=1234 sha256='+'ab'*32+' ms=2500 at=301' in line for line in lines))
        self.assertTrue(any('ERROR PERIODIC_SAVE_FAILED tick=900 state=failed why=is_saving_possible retry=1200 at=901' in line for line in lines))
        self.assertEqual(sum('PERIODIC_SAVE saved' in line for line in lines),3)
        # With a long interval the retry comes 300 ticks after the refusal, between two multiples; another reason: no retry.
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=18000
          local gate=package.loadlib('gate')();calls={};save_text='idle|0|0|-|0|-'
          gate.save_arm=function(tick,folder,drop) calls[#calls+1]=tick;return 1 end
          gate.save_result=function() return save_text end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=17980;update()')
        self.lua.execute("save_text='failed|18000|0|-|0|is_saving_possible';state.issued=18001;update();state.issued=18275;update()")
        self.lua.execute("save_text='failed|18300|0|-|0|engine_save';state.issued=18301;update();state.issued=18580;update()")
        self.assertEqual(list(self.lua.globals().calls.values()),[18000,18300])
        # A talk (X4's codes 6 and 7), a full-screen scene (9 with one on) or a question (10) leaves this one out: no second try. A
        # video call or a spoken line (9 alone): twelve. Any other reason: five.
        for code, scenes, tries in ((9, 0, 13), (9, 1, 1), (10, 0, 1), (6, 0, 1), (7, 0, 1), (8, 0, 6), (8, 1, 6)):
            with self.subTest(code=code, scenes=scenes):
                self.setUp()
                self.lua.execute('''
                  X4LAN_CONFIG.native_gate_save_every=18000
                  local gate=package.loadlib('gate')();calls={};save_text='idle|0|0|-|0|-'
                  gate.save_arm=function(tick,folder,drop) calls[#calls+1]=tick;return 1 end
                  gate.save_result=function() return save_text end
                  gate.md_fullscreen_status=function() return 'armed=1 installed=1/1/1/1/1 live=%d/0/0 seen=1' end
                ''' % scenes)
                self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
                self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
                self.lua.execute(SOURCE);self.lua.execute('update();state.issued=17980;update()')
                for i in range(15):
                    T = 18000 + 300 * i
                    self.lua.execute(f"save_text='failed|{T}|0|-|0|is_saving_possible_{code}';state.issued={T + 1};update();"
                                     f"state.issued={T + 275};update()")
                self.assertEqual(list(self.lua.globals().calls.values()), [18000 + 300 * i for i in range(tries)])
        # An arming the gate refuses is tried again each tick and named once.
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_save_every=300
          local gate=package.loadlib('gate')();calls=0
          gate.save_arm=function() calls=calls+1;return 0 end
          gate.save_result=function() return 'idle|0|0|-|0|-' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=280;update();state.issued=281;update()')
        self.assertEqual(self.lua.globals().calls,2)
        self.assertEqual(sum('PERIODIC_SAVE_FAILED tick=300 state=refused' in line for line in self.lua.globals().logs.values()),1)
        # A gate without the save (the Linux gate): one row, the session runs on.
        self.setUp()
        self.lua.execute('X4LAN_CONFIG.native_gate_save_every=300')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=280;update()')
        self.assertEqual(sum('PERIODIC_SAVE unavailable' in line for line in self.lua.globals().logs.values()),1)
        # The interval is a whole number of ticks, at least 300.
        self.setUp()
        self.lua.execute('X4LAN_CONFIG.native_gate_save_every=120')
        with self.assertRaisesRegex(LuaError,'native_gate_save_every must be'):
            self.lua.execute(SOURCE)

    def test_mass_traffic_arms_before_loading_and_logs_every_admitted_tick(self):
        for value,mode in (('true','sync'),("'observe'",'observe')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_mass_traffic=%s
              local gate=package.loadlib('gate')();modes={}
              gate.mass_traffic=function(mode,...) assert(select('#',...)==0);modes[#modes+1]=mode;return 1 end
              gate.mass_traffic_status=function() return 'mode=%s armed=1 installed=1 frame='..state.issued..' tries=3 skips=0 failures=0' end
              local load=LoadGame;LoadGame=function(slot) assert(#modes==1);load(slot) end
            ''' % (value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
            self.assertEqual(list(self.lua.globals().modes.values()),[mode,mode]) # identical rerun after the UI reload
            self.lua.execute('%sstate.active=0;state.reason=1;update()' % STOP_FIELDS)
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('MASS_TRAFFIC_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('MASS_TRAFFIC tick=1 mode='+mode+' armed=1 installed=1 frame=1 tries=3' in line for line in lines))
            self.assertTrue(any('MASS_TRAFFIC tick=2 mode='+mode+' armed=1 installed=1 frame=2' in line for line in lines))
            self.assertTrue(any('MASS_TRAFFIC_STOP mode='+mode in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_region_pass_arms_before_loading_and_logs_every_admitted_tick(self):
        for value,mode in (('true','sync'),("'observe'",'observe')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_mass_traffic='sync'
              X4LAN_CONFIG.native_gate_region_pass=%s
              local gate=package.loadlib('gate')();modes={}
              gate.mass_traffic=function(mode) modes[#modes+1]='traffic:'..mode;return 1 end
              gate.mass_traffic_status=function() return 'mode=sync frame='..state.issued end
              gate.region_pass=function(mode,...) assert(select('#',...)==0);modes[#modes+1]='region:'..mode;return 1 end
              gate.region_pass_status=function() return 'mode=%s armed=1 installed=1 joins='..state.issued..' failures=0' end
            ''' % (value,mode))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(list(self.lua.globals().modes.values()),['traffic:sync','region:'+mode]);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update();%sstate.active=0;state.reason=1;update()' % STOP_FIELDS)
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('REGION_PASS_ARMED mode='+mode in line for line in lines))
            self.assertTrue(any('REGION_PASS tick=2 mode='+mode+' armed=1 installed=1 joins=2' in line for line in lines))
            self.assertTrue(any('REGION_PASS_STOP mode='+mode in line for line in lines))
            self.assertFalse(any('ERROR' in line for line in lines))
        for value in ("'off'",'1'):
            self.setUp()
            self.lua.execute('X4LAN_CONFIG.native_gate_region_pass=%s;local gate=package.loadlib("gate")();'
                             'gate.region_pass=function() return 1 end;gate.region_pass_status=function() return "x" end' % value)
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('region pass refused' in line for line in self.lua.globals().logs.values()))

    def test_mass_traffic_refuses_unknown_modes_and_a_native_refusal(self):
        for value,native,called in (("'off'",1,False),("'SYNC'",1,False),('1',1,False),("'sync'",0,True)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_mass_traffic=%s
              local gate=package.loadlib('gate')()
              gate.mass_traffic=function(mode) mass_calls=(mass_calls or 0)+1;return %d end
              gate.mass_traffic_status=function() return 'mode=off stage=pins' end
            ''' % (value,native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('mass traffic refused' in line for line in self.lua.globals().logs.values()))
            self.assertEqual(self.lua.globals().mass_calls,1 if called else None)

    def test_travel_determinism_requires_serial_pathing_and_the_lifted_budget(self):
        for serial,mask,value in (('false','3','true'),('true','1','true'),('true','nil','true'),('true','3',"'1'")):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=%s
              X4LAN_CONFIG.native_gate_path_determinism=%s
              X4LAN_CONFIG.native_gate_travel_determinism=%s
              local gate=package.loadlib('gate')()
              gate.path_determinism=function() return 1 end
              gate.travel_determinism=function() travel_calls=(travel_calls or 0)+1;return 1 end
            ''' % (serial,mask,value))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertIsNone(self.lua.globals().travel_calls);self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('refused' in line for line in self.lua.globals().logs.values()))

    def test_path_determinism_refresh_requires_serial_pathing_and_an_exact_mask(self):
        for mask,serial in (('1','false'),('3','false'),('0','true'),('4','true'),('1.5','true'),("'1'",'true')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_serial_pathing=%s
              X4LAN_CONFIG.native_gate_path_determinism=%s
              package.loadlib('gate')().path_determinism=function() arm_calls=(arm_calls or 0)+1;return 1 end
            ''' % (serial,mask))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertIsNone(self.lua.globals().arm_calls);self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('path determinism refused' in line for line in self.lua.globals().logs.values()))

    AI_SCHEDULE_PREREQUISITES = """
      X4LAN_CONFIG.native_gate_serial_pathing=true
      X4LAN_CONFIG.native_gate_radar_serial=true
      X4LAN_CONFIG.native_gate_gravidar_time_sync=true
      local gate=package.loadlib('gate')();time_calls=0
      gate.gravidar_time=function() time_calls=time_calls+1;return 1 end
      gate.gravidar_key_status=function() return 'armed=0 time_sync=1 failures=0' end
      gate.gravidar=function() return 'tick=0 calls=0' end
    """

    def test_ai_schedule_arms_after_gravidar_time_and_logs_ticks_and_stop(self):
        self.lua.execute(self.AI_SCHEDULE_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_ai_schedule=true
          local gate=package.loadlib('gate')();arm_calls=0
          gate.ai_schedule=function(...)
            assert(select('#',...)==1 and select(1,...)==1 and time_calls==arm_calls+1);arm_calls=arm_calls+1;return 1
          end
          gate.ai_schedule_status=function() return 'armed=1 mask=1 admitted=1 cursor=2 count=25 stage=frame failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'AI_SCHEDULE_ARMED mask=1' in line)
        self.assertLess(next(i for i,line in enumerate(lines) if 'GRAVIDAR_TIME_ARMED' in line),armed)
        tick=next(i for i,line in enumerate(lines) if 'AI_SCHEDULE tick=1 armed=1 mask=1 admitted=1' in line)
        stop=next(i for i,line in enumerate(lines) if 'AI_SCHEDULE_STOP armed=1' in line)
        self.assertLess(armed,tick);self.assertLess(tick,stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_gravidar_deadlines_arm_after_the_time_sync_and_logs_ticks_and_stop(self):
        self.lua.execute(self.AI_SCHEDULE_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_gravidar_deadlines=true
          local gate=package.loadlib('gate')();arm_calls=0
          gate.gravidar_deadlines=function(...) assert(select('#',...)==0 and time_calls==arm_calls+1);arm_calls=arm_calls+1;return 1 end
          gate.gravidar_deadlines_status=function() return 'armed=1 installed=1 active=1 restored=0 calls=3 rebased=2 failures=0 stage=admitted' end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'GRAVIDAR_DEADLINES_ARMED' in line)
        self.assertLess(next(i for i,line in enumerate(lines) if 'GRAVIDAR_TIME_ARMED' in line),armed)
        tick=next(i for i,line in enumerate(lines) if 'GRAVIDAR_DEADLINES tick=1 armed=1 installed=1' in line)
        stop=next(i for i,line in enumerate(lines) if 'GRAVIDAR_DEADLINES_STOP armed=1' in line)
        self.assertLess(armed,tick);self.assertLess(tick,stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_gravidar_deadlines_require_an_exact_flag_the_time_sync_identities_and_native_acceptance(self):
        cases=(('true','',True),('1','',False),("'on'",'',False),
               ('true','X4LAN_CONFIG.native_gate_gravidar_time_sync=nil',False),
               ('true','X4LAN_CONFIG.native_gate_world_identities=nil',False),
               ('true','gate.gravidar_deadlines_status=nil',False),
               ('true','gate.gravidar_deadlines=function() arm_calls=(arm_calls or 0)+1;return 0 end',False))
        for value,extra,accepted in cases:
            self.setUp()
            self.lua.execute(self.AI_SCHEDULE_PREREQUISITES+'''
              X4LAN_CONFIG.native_gate_world_identities=true
              X4LAN_CONFIG.native_gate_gravidar_deadlines=%s
              local gate=package.loadlib('gate')()
              gate.gravidar_deadlines=function() arm_calls=(arm_calls or 0)+1;return 1 end
              gate.gravidar_deadlines_status=function() return 'armed=1' end
              %s
            ''' % (value,extra))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('Gravidar deadlines refused' in line for line in self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().loads,int(accepted),(value,extra));self.assertEqual(refused,not accepted,(value,extra))

    def test_ai_schedule_logs_sector_fallbacks_when_they_change_and_at_stop(self):
        self.lua.execute(self.AI_SCHEDULE_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_ai_schedule=true
          X4LAN_CONFIG.native_gate_gravidar_sector_order=true
          X4LAN_CONFIG.native_gate_world_identities=true
          local gate=package.loadlib('gate')()
          gate.ai_schedule=function(mask) assert(mask==5);return 1 end
          gate.ai_schedule_status=function() return 'armed=1 mask=5 stage=frame failures=0' end
          fallback='fallback=1 unmapped=0 collisions=0 entries=[runtime=3e6 vt=2b1ea48 macro=cluster_99_sector001_macro parent=c8/7 key=8000000000000001]'
          gate.ai_schedule_fallbacks=function() return fallback end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update();state.issued=2;update()')
        self.lua.execute("fallback=fallback:gsub('fallback=1','fallback=2');state.issued=3;update()")
        self.lua.execute("state.active=0;state.completed=3;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        logged=[line for line in lines if 'AI_SCHEDULE_FALLBACK' in line]
        self.assertEqual(len(logged),3,logged)
        self.assertIn('AI_SCHEDULE_FALLBACK tick=1 fallback=1 unmapped=0 collisions=0 entries=[runtime=3e6',logged[0])
        self.assertIn('AI_SCHEDULE_FALLBACK tick=3 fallback=2',logged[1])
        self.assertIn('AI_SCHEDULE_FALLBACK stop=1 fallback=2',logged[2])
        self.assertLess(lines.index(logged[2]),next(i for i,line in enumerate(lines) if 'AI_SCHEDULE_STOP' in line))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_gravidar_load_pass_and_sector_order_extend_the_ai_schedule_mask(self):
        cases=(('','',1),('X4LAN_CONFIG.native_gate_gravidar_load_pass=true','',3),
               ('X4LAN_CONFIG.native_gate_gravidar_sector_order=true','X4LAN_CONFIG.native_gate_world_identities=true',5),
               ('X4LAN_CONFIG.native_gate_gravidar_load_pass=true;X4LAN_CONFIG.native_gate_gravidar_sector_order=true',
                'X4LAN_CONFIG.native_gate_world_identities=true',7),
               ('X4LAN_CONFIG.native_gate_gravidar_load_pass=1','',None),
               ('X4LAN_CONFIG.native_gate_gravidar_sector_order=true','',None), # needs saved identities
               ('X4LAN_CONFIG.native_gate_ai_schedule=nil;X4LAN_CONFIG.native_gate_gravidar_load_pass=true','',None),
               ('X4LAN_CONFIG.native_gate_ai_schedule=nil;X4LAN_CONFIG.native_gate_gravidar_sector_order=true',
                'X4LAN_CONFIG.native_gate_world_identities=true',None))
        for flags,extra,mask in cases:
            self.setUp()
            self.lua.execute(self.AI_SCHEDULE_PREREQUISITES+'''
              X4LAN_CONFIG.native_gate_ai_schedule=true
              %s
              %s
              local gate=package.loadlib('gate')()
              gate.ai_schedule=function(m) armed_mask=m;return 1 end
            ''' % (flags,extra))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            lines=list(self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().armed_mask,mask,(flags,extra))
            self.assertEqual(self.lua.globals().loads,int(mask is not None),(flags,extra))
            self.assertEqual(any('AI_SCHEDULE_ARMED mask=%s' % mask in line for line in lines),mask is not None,(flags,extra))
            self.assertEqual(any(' refused' in line for line in lines),mask is None,(flags,extra))

    def test_ai_schedule_requires_held_gravidar_publishes_and_an_exact_flag(self):
        cases=(('true','',True),('1','',False),("'on'",'',False),
               ('true','X4LAN_CONFIG.native_gate_gravidar_time_sync=nil',False),
               ('true','X4LAN_CONFIG.native_gate_radar_serial=nil',False), # the time sync refuses first
               ('true','X4LAN_CONFIG.native_gate_serial_pathing=nil',False),
               ('true','gate.ai_schedule=function() arm_calls=(arm_calls or 0)+1;return 0 end',False))
        for value,extra,accepted in cases:
            self.setUp()
            self.lua.execute(self.AI_SCHEDULE_PREREQUISITES+'''
              X4LAN_CONFIG.native_gate_ai_schedule=%s
              local gate=package.loadlib('gate')()
              gate.ai_schedule=function() arm_calls=(arm_calls or 0)+1;return 1 end
              %s
            ''' % (value,extra))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any(' refused' in line for line in self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().loads,int(accepted),(value,extra));self.assertEqual(refused,not accepted,(value,extra))

    SCRIPT_RNG_PREREQUISITES = """
      X4LAN_CONFIG.native_gate_interrupt_diag=true
      X4LAN_CONFIG.native_gate_nested_actions=true
      X4LAN_CONFIG.native_gate_world_identities=true
      local gate=package.loadlib('gate')()
      gate.interrupt=function() return 0 end;gate.interrupt_clear=function() return 1 end
      gate.interrupt_step=function() return 0 end;gate.interrupt_step_clear=function() return 1 end
      gate.nested_action=function() return 0 end;gate.nested_action_clear=function() return 1 end
    """

    def test_script_rng_arms_before_loading_and_logs_status_rows_and_stop(self):
        self.lua.execute(self.SCRIPT_RNG_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_script_rng='key'
          X4LAN_CONFIG.native_gate_script_rng_rows=true
          local gate=package.loadlib('gate')();arm_calls=0;rows={[0]='index=0 tick=1 src=1 state=1',[1]='index=1 evicted=1'}
          gate.script_rng=function(mode,mask,rows) assert(mode=='key' and mask==3 and rows==1);arm_calls=arm_calls+1;return 1 end
          gate.script_rng_status=function() return 'installed=1 mode=1 mask=3 failures=0' end
          gate.script_rng_row=function(i) return rows[i] end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('SCRIPT_RNG_ARMED mode=key mask=3' in line for line in lines))
        tick=next(i for i,line in enumerate(lines) if 'SCRIPT_RNG tick=1 installed=1 mode=1 mask=3' in line)
        row=next(i for i,line in enumerate(lines) if 'SCRIPT_RNG_ROW index=0 tick=1' in line)
        stop=next(i for i,line in enumerate(lines) if 'SCRIPT_RNG_STOP installed=1' in line)
        self.assertLess(tick,row);self.assertLess(row,stop)
        self.assertEqual(sum('SCRIPT_RNG_ROW' in line for line in lines),2)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_script_rng_rows_window_drains_only_its_ticks_at_once(self):
        self.lua.execute(self.SCRIPT_RNG_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_script_rng='key'
          X4LAN_CONFIG.native_gate_script_rng_rows=true
          X4LAN_CONFIG.native_gate_script_rng_rows_window={5,6}
          X4LAN_CONFIG.native_gate_status_stride=3600
          local gate=package.loadlib('gate')();asked=0
          -- 40000 rows: ticks 1..8, 5000 a tick; the ring holds the newest 32768, older ones say evicted
          gate.script_rng=function() return 1 end
          gate.script_rng_status=function() return 'installed=1 mode=1 mask=3 failures=0' end
          gate.script_rng_row=function(i) asked=asked+1
            if i>=40000 then return nil end
            if i<40000-32768 then return 'index='..i..' evicted=1' end
            return 'index='..i..' tick='..(math.floor(i/5000)+1)..' src=1' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;is_menu=false')
        for tick in (1,4,5,6,7):
            self.lua.execute('state.issued=%d' % tick);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        rows=[row for line in lines for row in line.split(chr(10)) if 'SCRIPT_RNG_ROW ' in row]
        ticks={int(r.split(' tick=')[1].split(' ')[0]) for r in rows}
        self.assertEqual(ticks,{5,6})
        self.assertEqual(len(rows),10000)
        self.assertFalse(any('evicted' in r for r in rows))
        self.assertLess(self.lua.globals().asked,40000)
        self.assertLess(len(lines),len(rows)/50) # batched, not a call per row
        for value in ('{6,5}','{1,700}','{0,5}','5'):
            self.setUp()
            self.lua.execute(self.SCRIPT_RNG_PREREQUISITES+"X4LAN_CONFIG.native_gate_script_rng='key';X4LAN_CONFIG.native_gate_script_rng_rows=true;"
                             "X4LAN_CONFIG.native_gate_script_rng_rows_window="+value)
            with self.assertRaises(Exception) as caught: self.lua.execute(SOURCE)
            self.assertIn('native_gate_script_rng_rows_window',str(caught.exception))

    def test_script_rng_requires_hooks_identities_and_exclusive_rng_writers(self):
        cases=(("'key'",'3','',True),("'observe'",'3','X4LAN_CONFIG.native_gate_interrupt_diag=nil',False),
               ("'key'",'3','X4LAN_CONFIG.native_gate_nested_actions=nil',False),
               ("'key'",'3','X4LAN_CONFIG.native_gate_world_identities=nil',False),
               ("'on'",'3','',False),("'key'",'4','',False),("'key'",'8','',False),("'key'",'1.5','',False),("'key'","'3'",'',False),
               ("'key'",'3','X4LAN_CONFIG.native_gate_script_rng_rows=1',False),
               ("'key'",'3','X4LAN_CONFIG.native_gate_ai_rng=true',False),("'key'",'3','X4LAN_CONFIG.native_gate_interrupt_rng=true',False),
               ("'key'",'3','X4LAN_CONFIG.native_gate_npc_rng=true',False),("'observe'",'3','X4LAN_CONFIG.native_gate_npc_rng=true;gate.npc_exec=function() return 0 end;gate.npc_exec_clear=function() return 1 end',True))
        for mode,mask,extra,accepted in cases:
            self.setUp()
            self.lua.execute(self.SCRIPT_RNG_PREREQUISITES+'''
              X4LAN_CONFIG.native_gate_script_rng=%s
              X4LAN_CONFIG.native_gate_script_rng_mask=%s
              %s
              local gate=package.loadlib('gate')()
              gate.script_rng=function(mode,mask,rows) assert(rows==0);arm_calls=(arm_calls or 0)+1;return 1 end
            ''' % (mode,mask,extra))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('script RNG hook refused' in line for line in self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().arm_calls,1 if accepted else None,(mode,mask,extra))
            self.assertEqual(self.lua.globals().loads,int(accepted),(mode,mask,extra));self.assertEqual(refused,not accepted)

    def test_script_rng_options_natural_rows_and_unmapped_keying(self):
        cases=(('','',0,True),('X4LAN_CONFIG.native_gate_script_rng_natural=true','',1,True),
               ("X4LAN_CONFIG.native_gate_script_rng_unmapped='key'",'',2,True),
               ("X4LAN_CONFIG.native_gate_script_rng_natural=true;X4LAN_CONFIG.native_gate_script_rng_unmapped='key'",'',3,True),
               ('X4LAN_CONFIG.native_gate_script_rng_natural=true','X4LAN_CONFIG.native_gate_script_rng_rows=nil',None,False),
               ('X4LAN_CONFIG.native_gate_script_rng_natural=1','',None,False),
               ('X4LAN_CONFIG.native_gate_script_rng_unmapped=true','',None,False),
               ("X4LAN_CONFIG.native_gate_script_rng_unmapped='key'",'X4LAN_CONFIG.native_gate_script_rng_mask=2',None,False),
               ('X4LAN_CONFIG.native_gate_script_rng_trace=true','',4,True),
               ("X4LAN_CONFIG.native_gate_script_rng_trace=true;X4LAN_CONFIG.native_gate_script_rng_unmapped='key'",'',6,True),
               ('X4LAN_CONFIG.native_gate_script_rng_trace=true','X4LAN_CONFIG.native_gate_script_rng_rows=nil',None,False),
               ('X4LAN_CONFIG.native_gate_script_rng_trace=1','',None,False))
        for option,extra,expected,accepted in cases:
            self.setUp()
            self.lua.execute(self.SCRIPT_RNG_PREREQUISITES+'''
              X4LAN_CONFIG.native_gate_script_rng='key'
              X4LAN_CONFIG.native_gate_script_rng_rows=true
              %s
              %s
              local gate=package.loadlib('gate')()
              gate.script_rng=function(mode,mask,rows,options) seen_options=options;arm_calls=(arm_calls or 0)+1;return 1 end
            ''' % (option,extra))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            lines=list(self.lua.globals().logs.values())
            refused=any('script RNG hook refused' in line for line in lines)
            self.assertEqual(refused,not accepted,(option,extra));self.assertEqual(self.lua.globals().seen_options,expected,(option,extra))
            if accepted: self.assertTrue(any('SCRIPT_RNG_ARMED mode=key mask=' in line and f' options={expected}' in line for line in lines))

    def test_md_timed_rng_arms_after_script_rng_and_logs_ticks_and_stop(self):
        self.lua.execute(self.SCRIPT_RNG_PREREQUISITES+'''
          X4LAN_CONFIG.native_gate_script_rng='key'
          X4LAN_CONFIG.native_gate_md_timed_rng=true
          local gate=package.loadlib('gate')();arm_calls=0;script_calls=0
          gate.script_rng=function() script_calls=script_calls+1;return 1 end
          gate.script_rng_status=function() return 'installed=1 mode=1 mask=3 timed=4 failures=0' end
          gate.script_rng_row=function() end
          gate.md_timed_rng=function(...)
            assert(select('#',...)==0 and script_calls==arm_calls+1);arm_calls=arm_calls+1;return 1
          end
          gate.md_timed_rng_status=function() return 'armed=1 sites=3 timed_calls=4 wait_calls=1 raise_calls=2 foreign=0 restored=0 failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        script=next(i for i,line in enumerate(lines) if 'SCRIPT_RNG_ARMED' in line)
        armed=next(i for i,line in enumerate(lines) if 'MD_TIMED_RNG_ARMED' in line)
        tick=next(i for i,line in enumerate(lines) if 'MD_TIMED_RNG tick=1 armed=1 sites=3' in line)
        stop=next(i for i,line in enumerate(lines) if 'MD_TIMED_RNG_STOP armed=1' in line)
        self.assertLess(script,armed);self.assertLess(armed,tick);self.assertLess(tick,stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_md_timed_rng_requires_script_rng_md_bit_and_an_exact_flag(self):
        cases=(('true',"X4LAN_CONFIG.native_gate_script_rng='key'",True),
               ('true',"X4LAN_CONFIG.native_gate_script_rng='observe';X4LAN_CONFIG.native_gate_script_rng_mask=6",True),
               ('true','',False),('1',"X4LAN_CONFIG.native_gate_script_rng='key'",False),
               ("'on'","X4LAN_CONFIG.native_gate_script_rng='key'",False),
               ('true',"X4LAN_CONFIG.native_gate_script_rng='key';X4LAN_CONFIG.native_gate_script_rng_mask=1",False),
               ('true',"X4LAN_CONFIG.native_gate_script_rng='key';X4LAN_CONFIG.native_gate_script_rng_mask=5",False),
               ('true',"X4LAN_CONFIG.native_gate_script_rng='key';gate.md_timed_rng=function() arm_calls=(arm_calls or 0)+1;return 0 end",False))
        for value,extra,accepted in cases:
            self.setUp()
            self.lua.execute(self.SCRIPT_RNG_PREREQUISITES+'''
              local gate=package.loadlib('gate')()
              gate.script_rng=function() return 1 end
              gate.md_timed_rng=function() arm_calls=(arm_calls or 0)+1;return 1 end
              X4LAN_CONFIG.native_gate_md_timed_rng=%s
              %s
            ''' % (value,extra))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any(' refused' in line for line in self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().loads,int(accepted),(value,extra));self.assertEqual(refused,not accepted,(value,extra))

    def test_boot_hold_arms_before_loading_and_logs_ticks_and_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_boot_hold=true
          local gate=package.loadlib('gate')();arm_calls=0
          gate.boot_hold=function(...) assert(select('#',...)==0);arm_calls=arm_calls+1;return 1 end
          gate.boot_hold_status=function() return 'armed=1 installed=1 active=1 held=1 moves=2 admitted=1 released=1 stage=released failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'BOOT_HOLD_ARMED' in line)
        tick=next(i for i,line in enumerate(lines) if 'BOOT_HOLD tick=1 armed=1 installed=1 active=1 held=1' in line)
        stop=next(i for i,line in enumerate(lines) if 'BOOT_HOLD_STOP armed=1' in line)
        self.assertLess(armed,tick);self.assertLess(tick,stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_boot_hold_requires_an_exact_flag_and_native_acceptance(self):
        for value,result,accepted in (('true','1',True),('1','1',False),("'on'",'1',False),('true','0',False)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_boot_hold=%s
              package.loadlib('gate')().boot_hold=function() arm_calls=(arm_calls or 0)+1;return %s end
            ''' % (value,result))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('boot hold refused' in line for line in self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().loads,int(accepted),value);self.assertEqual(refused,not accepted,value)

    def test_md_resume_rng_arms_before_loading_and_logs_ticks_rows_and_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_md_resume_rng=true
          local gate=package.loadlib('gate')();arm_calls=0;row_calls=0
          gate.md_resume_rng=function(...) assert(select('#',...)==0);arm_calls=arm_calls+1;return 1 end
          gate.md_resume_rng_status=function() return 'armed=1 installed=1 active=1 restored=0 calls=2 keyed=2 passed=0 failures=0' end
          gate.md_resume_rng_row=function(index)
            row_calls=row_calls+1
            if index<2 then return 'index='..index..' tick=0 owner=00000000000000a1 ord=1 draws=1 name=Other.Cue1' end
          end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'MD_RESUME_RNG_ARMED' in line)
        tick=next(i for i,line in enumerate(lines) if 'MD_RESUME_RNG tick=1 armed=1 installed=1 active=1' in line)
        rows=[i for i,line in enumerate(lines) if 'MD_RESUME_RNG_ROW index=' in line]
        stop=next(i for i,line in enumerate(lines) if 'MD_RESUME_RNG_STOP armed=1' in line)
        self.assertEqual(len(rows),2);self.assertLess(armed,tick);self.assertLess(tick,rows[0]);self.assertLess(rows[-1],stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_md_resume_rng_requires_an_exact_flag_and_native_acceptance(self):
        for value,result,rows,accepted in (('true','1',True,True),('1','1',True,False),("'on'",'1',True,False),
                                           ('true','0',True,False),('true','1',False,False)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_md_resume_rng=%s
              local gate=package.loadlib('gate')()
              gate.md_resume_rng=function() arm_calls=(arm_calls or 0)+1;return %s end
              if %s then gate.md_resume_rng_row=function() end end
            ''' % (value,result,'true' if rows else 'false'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('MD resume RNG refused' in line for line in self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().loads,int(accepted),(value,result,rows));self.assertEqual(refused,not accepted,(value,result,rows))

    def test_ai_wait_rng_arms_before_loading_and_logs_ticks_rows_and_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_ai_wait_rng=true
          local gate=package.loadlib('gate')();arm_calls=0
          gate.ai_wait_rng=function(...) assert(select('#',...)==0);arm_calls=arm_calls+1;return 1 end
          gate.ai_wait_rng_status=function() return 'armed=1 installed=1 shared=0 active=1 restored=0 calls=3 keyed=3 passed=0 failures=0' end
          gate.ai_wait_rng_row=function(index)
            if index<3 then return 'index='..index..' tick=0 owner=0000000000080d54 ord=1 draws=1 pre=0 thread=0 name=move.idle' end
          end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'AI_WAIT_RNG_ARMED' in line)
        tick=next(i for i,line in enumerate(lines) if 'AI_WAIT_RNG tick=1 armed=1 installed=1 shared=0 active=1' in line)
        rows=[i for i,line in enumerate(lines) if 'AI_WAIT_RNG_ROW index=' in line]
        stop=next(i for i,line in enumerate(lines) if 'AI_WAIT_RNG_STOP armed=1' in line)
        self.assertEqual(len(rows),3);self.assertLess(armed,tick);self.assertLess(tick,rows[0]);self.assertLess(rows[-1],stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_economy_load_rng_arms_before_loading_and_logs_ticks_and_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_economy_load_rng=true
          local gate=package.loadlib('gate')();arm_calls=0
          gate.economy_load_rng=function(...) assert(select('#',...)==0);arm_calls=arm_calls+1;return 1 end
          gate.economy_load_rng_status=function() return 'installed=1 calls=5 keyed=5 unmapped=0 failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'ECONOMY_LOAD_RNG_ARMED' in line)
        tick=next(i for i,line in enumerate(lines) if 'ECONOMY_LOAD_RNG tick=1 installed=1 calls=5' in line)
        stop=next(i for i,line in enumerate(lines) if 'ECONOMY_LOAD_RNG_STOP installed=1' in line)
        self.assertLess(armed,tick);self.assertLess(tick,stop)
        self.assertFalse(any('ERROR' in line for line in lines))
        for config in ('X4LAN_CONFIG.native_gate_economy_load_rng=1','X4LAN_CONFIG.native_gate_economy_load_rng=true;native=0',
                       'X4LAN_CONFIG.native_gate_economy_load_rng=true;X4LAN_CONFIG.native_gate_world_identities=nil'):
            self.setUp()
            self.lua.execute('X4LAN_CONFIG.native_gate_world_identities=true;'+config+'''
              local gate=package.loadlib('gate')()
              gate.economy_load_rng=function() return native or 1 end
              gate.economy_load_rng_status=function() return 'stage=pins' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,config)
            self.assertTrue(any('economy load RNG refused' in line for line in self.lua.globals().logs.values()),config)

    def test_region_rng_arms_before_loading_and_logs_ticks_rows_and_stop(self):
        for mode,number in (('key',1),('observe',0)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=true
              X4LAN_CONFIG.native_gate_region_rng='%s'
              local gate=package.loadlib('gate')();arm_calls=0
              gate.region_rng=function(...) assert(select('#',...)==1 and select(1,...)==%d);arm_calls=arm_calls+1;return 1 end
              gate.region_rng_status=function() return 'armed=1 installed=1 active=1 mode=%d restored=0 calls=3 failures=0' end
              gate.region_rng_row=function(index)
                if index<2 then return 'index='..index..' tick=1 region=00000000000007ce field=0 ord=1 mapped=1 seeded=1' end
              end
              local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
            ''' % (mode,number,number))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update()')
            self.assertEqual(self.lua.globals().arm_calls,2)
            self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
            self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            armed=next(i for i,line in enumerate(lines) if 'REGION_RNG_ARMED mode='+mode in line)
            tick=next(i for i,line in enumerate(lines) if f'REGION_RNG tick=1 armed=1 installed=1 active=1 mode={number}' in line)
            rows=[i for i,line in enumerate(lines) if 'REGION_RNG_ROW index=' in line]
            stop=next(i for i,line in enumerate(lines) if 'REGION_RNG_STOP armed=1' in line)
            self.assertEqual(len(rows),2);self.assertLess(armed,tick);self.assertLess(tick,rows[0]);self.assertLess(rows[-1],stop)
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_region_rng_requires_a_known_mode_identities_and_native_acceptance(self):
        for value,result,rows,identities,accepted in (
                ("'key'",'1',True,True,True),("'observe'",'1',True,True,True),('true','1',True,True,False),("'Key'",'1',True,True,False),
                ('1','1',True,True,False),("'key'",'0',True,True,False),("'key'",'1',False,True,False),("'key'",'1',True,False,False)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_region_rng=%s
              X4LAN_CONFIG.native_gate_world_identities=%s
              local gate=package.loadlib('gate')()
              gate.region_rng=function() arm_calls=(arm_calls or 0)+1;return %s end
              if %s then gate.region_rng_row=function() end end
            ''' % (value,'true' if identities else 'nil',result,'true' if rows else 'false'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('region RNG refused' in line for line in self.lua.globals().logs.values())
            case=(value,result,rows,identities)
            self.assertEqual(self.lua.globals().loads,int(accepted),case);self.assertEqual(refused,not accepted,case)

    def test_spawn_rng_arms_before_loading_and_logs_ticks_rows_and_stop(self):
        for mode,number in (('key',1),('observe',0)):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_spawn_rng='%s'
              local gate=package.loadlib('gate')();arm_calls=0
              gate.spawn_rng=function(...) assert(select('#',...)==1 and select(1,...)==%d);arm_calls=arm_calls+1;return 1 end
              gate.spawn_rng_status=function() return 'armed=1 installed=1 active=1 mode=%d restored=0 calls=3 failures=0' end
              gate.spawn_rng_row=function(index)
                if index<2 then return 'index='..index..' tick=0 phase=2 ui=1 mode=%d normal=1 state=0000000000000001' end
              end
              local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
            """ % (mode,number,number,number))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
            self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
            self.lua.execute(SOURCE);self.lua.execute('update()')
            self.assertEqual(self.lua.globals().arm_calls,2)
            self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
            self.lua.execute('update()')
            lines=list(self.lua.globals().logs.values())
            armed=next(i for i,line in enumerate(lines) if 'SPAWN_RNG_ARMED mode='+mode in line)
            tick=next(i for i,line in enumerate(lines) if f'SPAWN_RNG tick=1 armed=1 installed=1 active=1 mode={number}' in line)
            rows=[i for i,line in enumerate(lines) if 'SPAWN_RNG_ROW index=' in line]
            stop=next(i for i,line in enumerate(lines) if 'SPAWN_RNG_STOP armed=1' in line)
            self.assertEqual(len(rows),2);self.assertLess(armed,tick);self.assertLess(tick,rows[0]);self.assertLess(rows[-1],stop)
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_spawn_rng_requires_a_known_mode_and_native_acceptance(self):
        for value,result,rows,accepted in (("'key'",'1',True,True),("'observe'",'1',True,True),('true','1',True,False),
                                           ("'Key'",'1',True,False),('1','1',True,False),("'key'",'0',True,False),("'key'",'1',False,False)):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_spawn_rng=%s
              local gate=package.loadlib('gate')()
              gate.spawn_rng=function() arm_calls=(arm_calls or 0)+1;return %s end
              gate.spawn_rng_status=function() return 'armed=1' end
              if %s then gate.spawn_rng_row=function() end end
            """ % (value,result,'true' if rows else 'false'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('spawn RNG refused' in line for line in self.lua.globals().logs.values())
            case=(value,result,rows)
            self.assertEqual(self.lua.globals().loads,int(accepted),case);self.assertEqual(refused,not accepted,case)

    def test_ai_wait_rng_requires_exact_flag_identities(self):
        for value,result,rows,identities,accepted in (
                ('true','1',True,True,True),('1','1',True,True,False),("'on'",'1',True,True,False),
                ('true','0',True,True,False),('true','1',False,True,False),('true','1',True,False,False)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_ai_wait_rng=%s
              X4LAN_CONFIG.native_gate_world_identities=%s
              local gate=package.loadlib('gate')()
              gate.ai_wait_rng=function() arm_calls=(arm_calls or 0)+1;return %s end
              if %s then gate.ai_wait_rng_row=function() end end
            ''' % (value,'true' if identities else 'nil',result,'true' if rows else 'false'))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('AI wait RNG refused' in line for line in self.lua.globals().logs.values())
            case=(value,result,rows,identities)
            self.assertEqual(self.lua.globals().loads,int(accepted),case);self.assertEqual(refused,not accepted,case)

    def test_find_order_arms_before_loading_and_logs_ticks_rows_and_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_find_order='sort'
          local gate=package.loadlib('gate')();arm_calls=0;arm_mode=nil
          gate.find_order=function(mode,...) assert(select('#',...)==0);arm_mode=mode;arm_calls=arm_calls+1;return 1 end
          gate.find_order_status=function() return 'armed=1 installed=1 active=1 mode=2 restored=0 calls=3 applied=3 failures=0' end
          gate.find_order_row=function(index)
            if index<2 then return 'index='..index..' tick=1 scope=420342c014014929 ord=1 mode=2 raw=2 n=2 ids=100a,1014' end
          end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().arm_mode,2);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.lua.execute("state.active=0;state.completed=1;setmetatable(state,{__index=function() return 0 end})")
        self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        armed=next(i for i,line in enumerate(lines) if 'FIND_ORDER_ARMED mode=sort' in line)
        tick=next(i for i,line in enumerate(lines) if 'FIND_ORDER tick=1 armed=1 installed=1 active=1 mode=2' in line)
        rows=[i for i,line in enumerate(lines) if 'FIND_ORDER_ROW index=' in line]
        stop=next(i for i,line in enumerate(lines) if 'FIND_ORDER_STOP armed=1' in line)
        self.assertEqual(len(rows),2);self.assertLess(armed,tick);self.assertLess(tick,rows[0]);self.assertLess(rows[-1],stop)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_find_order_requires_a_known_mode_saved_ids_and_native_acceptance(self):
        for value,identities,result,accepted,mode in (("'observe'",'true','1',True,1),("'sort'",'true','1',True,2),
                                                      ("'sort'",'false','1',False,None),('true','true','1',False,None),
                                                      ("'key'",'true','1',False,None),("'sort'",'true','0',False,2)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=%s
              X4LAN_CONFIG.native_gate_find_order=%s
              local gate=package.loadlib('gate')()
              gate.find_order=function(mode) arm_mode=mode;return %s end
              gate.find_order_row=function() end
            ''' % (identities,value,result))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            refused=any('find order refused' in line for line in self.lua.globals().logs.values())
            self.assertEqual(self.lua.globals().loads,int(accepted),(value,identities,result))
            self.assertEqual(refused,not accepted,(value,identities,result));self.assertEqual(self.lua.globals().arm_mode,mode,(value,identities,result))

    def test_event_order_arms_before_loading_and_logs_every_admitted_tick(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_event_order=true
          local gate=package.loadlib('gate')();arm_calls=0
          gate.event_order=function(...) assert(select('#',...)==0);arm_calls=arm_calls+1;return 1 end
          gate.event_order_status=function() return 'armed=1 installed=1 passes=1 failures=0' end
          local load=LoadGame;LoadGame=function(slot) assert(arm_calls==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arm_calls,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertEqual(self.lua.globals().arm_calls,2)
        self.assertTrue(any('EVENT_ORDER_ARMED' in line for line in lines))
        self.assertTrue(any('EVENT_ORDER tick=1 armed=1 installed=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_event_order_requires_saved_identities_and_an_exact_flag(self):
        for value,identities in (('true','false'),('1','true'),("'true'",'true'),('false','true')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=%s
              X4LAN_CONFIG.native_gate_event_order=%s
              package.loadlib('gate')().event_order=function() arm_calls=(arm_calls or 0)+1;return 1 end
            ''' % (identities,value))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertIsNone(self.lua.globals().arm_calls)
            if value=='false':
                self.assertEqual(self.lua.globals().loads,1)
            else:
                self.assertEqual(self.lua.globals().loads,0)
                self.assertTrue(any('event order refused' in line for line in self.lua.globals().logs.values()))

    def test_event_rng_arms_after_event_order_logs_status_and_drains_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_event_order=true
          X4LAN_CONFIG.native_gate_event_rng='key'
          local gate=package.loadlib('gate')();order_calls=0;rng_arms={}
          gate.event_order=function() order_calls=order_calls+1;return 1 end
          gate.event_order_status=function() return 'armed=1 installed=1' end
          gate.event_rng=function(mode) assert(order_calls>#rng_arms);rng_arms[#rng_arms+1]=mode;return 1 end
          gate.event_rng_status=function() return 'armed=1 mode=key frame=1 calls=4 keyset=00000000000000aa drawset=00000000000000bb' end
          gate.event_rng_row=function(i) if i<2 then return 'index='..i..' tick=1 class=saved key=0000000000043cc2 stype=2b9bff8 etype=2ac17b8 due=404c000000000000 entry=0000000000001111 draws=3 keyed=1' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().rng_arms.values()),['key']);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('EVENT_RNG_ARMED mode=key' in line for line in lines))
        self.assertTrue(any('EVENT_RNG tick=1 armed=1 mode=key' in line for line in lines))
        rows=[line for line in lines if 'NATIVE_GATE EVENT_RNG_ROW ' in line]
        self.assertEqual([row.split('EVENT_RNG_ROW ')[1].split(' ')[0] for row in rows],['index=0','index=1'])
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_event_rng_rows_window_is_passed_to_the_arm(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_event_order=true
          X4LAN_CONFIG.native_gate_event_rng='observe'
          X4LAN_CONFIG.native_gate_event_rng_rows={1400,1420}
          local gate=package.loadlib('gate')();args={}
          gate.event_order=function() return 1 end
          gate.event_order_status=function() return 'armed=1' end
          gate.event_rng=function(...) args={...};return 1 end
          gate.event_rng_status=function() return 'armed=1 mode=observe' end
          gate.event_rng_row=function() end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),['observe',1400,1420]);self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('EVENT_RNG_ARMED mode=observe rows=1400-1420' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_event_order=true
          X4LAN_CONFIG.native_gate_event_rng='observe'
          X4LAN_CONFIG.native_gate_event_rng_rows=1400
          local gate=package.loadlib('gate')()
          gate.event_order=function() return 1 end
          gate.event_rng=function() return 1 end
          gate.event_rng_status=function() return 'x' end
          gate.event_rng_row=function() end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('event rng refused' in line for line in self.lua.globals().logs.values()))

    def test_event_rng_requires_event_order_identities_and_a_mode(self):
        for mode,order,identities,native in (("'key'",'false','true',1),("'key'",'true','false',1),('true','true','true',1),
                                             ("'sort'",'true','true',1),("'observe'",'true','true',0)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=%s
              X4LAN_CONFIG.native_gate_event_order=%s
              X4LAN_CONFIG.native_gate_event_rng=%s
              local gate=package.loadlib('gate')()
              gate.event_order=function() return 1 end
              gate.event_rng=function() rng_arms=(rng_arms or 0)+1;return %d end
              gate.event_rng_status=function() return 'stage=pins' end
              gate.event_rng_row=function() end
            ''' % (identities,order,mode,native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,(mode,order,identities,native))
            lines=list(self.lua.globals().logs.values())
            self.assertTrue(any('refused' in line for line in lines),(mode,order,identities,native))

    def test_build_rng_arms_before_the_load_and_logs_at_stop(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_build_rng=true
          local gate=package.loadlib('gate')();order={}
          gate.build_rng=function(...) assert(select('#',...)==0);order[#order+1]='arm';return 1 end
          gate.build_rng_status=function() return 'installed=1 keyed=2' end
          local load=LoadGame;LoadGame=function(slot) assert(#order==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('BUILD_RNG_ARMED' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_build_rng=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_build_rng='key'",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_build_rng=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.build_rng=function() return native or 1 end
              gate.build_rng_status=function() return 'stage=pins' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('build rng refused' in line for line in self.lua.globals().logs.values()),config)

    def test_economy_load_rng_arms_before_load_and_refuses_bad_config(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_economy_load_rng=true
          local gate=package.loadlib('gate')();order={}
          gate.economy_load_rng=function() order[#order+1]='arm';return 1 end
          gate.economy_load_rng_status=function() return 'installed=1' end
          local load=LoadGame;LoadGame=function(slot) assert(#order==1);load(slot) end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads, 1)
        self.assertTrue(any('ECONOMY_LOAD_RNG_ARMED' in line for line in self.lua.globals().logs.values()))
        for config in ("X4LAN_CONFIG.native_gate_economy_load_rng=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_economy_load_rng='key'",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_economy_load_rng=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.economy_load_rng=function() return native or 1 end
              gate.economy_load_rng_status=function() return 'stage=pins' end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads, 0)
            self.assertTrue(any('economy load RNG refused' in line for line in self.lua.globals().logs.values()), config)

    def test_build_rng_rows_survive_status_thinning(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_build_rng=true
          X4LAN_CONFIG.native_gate_status_stride=100
          local gate=package.loadlib('gate')()
          gate.build_rng=function() return 1 end
          gate.build_rng_status=function() return 'installed=1 keyed=2 rows=2 overflow=0' end
          gate.build_rng_row=function(index)
            if index<2 then return 'index='..index..' phase=2' end
          end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines = list(self.lua.globals().logs.values())
        rows = [line.split('BUILD_RNG_ROW ')[1] for line in lines if 'BUILD_RNG_ROW ' in line]
        self.assertEqual(rows, ['index=0 phase=2', 'index=1 phase=2'])
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_supply_rows_arm_and_drain_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_supply_rows=true
          local gate=package.loadlib('gate')();arms=0
          gate.supply_rows=function(...) assert(select('#',...)==0);arms=arms+1;return 1 end
          gate.supply_rows_status=function() return 'installed=1 posts=1' end
          gate.supply_row=function(i) if i<1 then return 'index=0 tick=1 class=saved key=00000000000340cf due=4038f33333333333 thread=ui chain=0042cb19' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().arms,1);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('SUPPLY_ROWS_ARMED' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE SUPPLY_POST_ROW index=0 tick=1' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_supply_rows=true",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_supply_rows=1",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_supply_rows=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.supply_rows=function() return native or 1 end
              gate.supply_rows_status=function() return 'stage=pins' end
              gate.supply_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('supply rows refused' in line for line in self.lua.globals().logs.values()),config)

    def test_ui_lazy_rows_window_is_passed_to_the_arm(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_ui_lazy='observe'
          X4LAN_CONFIG.native_gate_ui_lazy_rows={150,200}
          local gate=package.loadlib('gate')();args={}
          gate.ui_lazy=function(...) args={...};return 1 end
          gate.ui_lazy_status=function() return 'installed=1 mode=observe' end
          gate.ui_lazy_row=function() end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),['observe',150,200]);self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('UI_LAZY_ARMED mode=observe rows=150-200' in line for line in self.lua.globals().logs.values()))
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_ui_lazy='observe'
          X4LAN_CONFIG.native_gate_ui_lazy_rows=150
          local gate=package.loadlib('gate')()
          gate.ui_lazy=function() return 1 end
          gate.ui_lazy_status=function() return 'x' end
          gate.ui_lazy_row=function() end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('ui lazy refused' in line for line in self.lua.globals().logs.values()))

    def test_loadout_order_arms_with_or_without_rows_and_drains_them(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_loadout_order='observe'
          X4LAN_CONFIG.native_gate_loadout_order_rows={150,200}
          local gate=package.loadlib('gate')();args={}
          gate.loadout_order=function(...) args={...};return 1 end
          gate.loadout_order_status=function() return 'installed=1 mode=observe' end
          gate.loadout_order_row=function(i) if i<1 then return 'index=0 tick=187 kind=out site=unit class=saved key=000000000003bccb count=2 todo=0 rem=0 moved=0 macros=a:1/1@10,b:2/3@20' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),['observe',150,200]);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('LOADOUT_ORDER_ARMED mode=observe rows=150-200' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE LOADOUT_ROW index=0 tick=187 kind=out site=unit' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        # No window: one argument, no world identities needed.
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_loadout_order='canonical'
          local gate=package.loadlib('gate')();args={}
          gate.loadout_order=function(...) args={...};return 1 end
          gate.loadout_order_status=function() return 'installed=1 mode=canonical' end
          gate.loadout_order_row=function() end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),['canonical']);self.assertEqual(self.lua.globals().loads,1)
        self.assertTrue(any('LOADOUT_ORDER_ARMED mode=canonical' in line for line in self.lua.globals().logs.values()))
        for config,why in (("X4LAN_CONFIG.native_gate_loadout_order='sort'",'loadout order refused'),
                           ("X4LAN_CONFIG.native_gate_loadout_order='observe';X4LAN_CONFIG.native_gate_loadout_order_rows={150,200}",'loadout order refused (rows)'),
                           ("X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_loadout_order='observe';X4LAN_CONFIG.native_gate_loadout_order_rows=150",'loadout order refused (rows)'),
                           ("X4LAN_CONFIG.native_gate_loadout_order='canonical';native=0",'loadout order refused stage=pins')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.loadout_order=function() return native or 1 end
              gate.loadout_order_status=function() return 'stage=pins' end
              gate.loadout_order_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),config)

    def test_event_and_ui_lazy_rows_go_out_at_once(self):
        text=SOURCE.replace(chr(13),'')
        self.assertIn("ticklog.write('UI_LAZY_ROW '..row)",text)
        self.assertIn("ticklog.write('EVENT_RNG_ROW '..row)",text)
        self.assertNotIn("log('UI_LAZY_ROW '..row)",text.replace("ticklog.write('UI_LAZY_ROW '..row)",''))
        self.assertNotIn("log('EVENT_RNG_ROW '..row)",text.replace("ticklog.write('EVENT_RNG_ROW '..row)",''))

    def test_build_rows_arm_and_go_out_at_once(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_build_rows=true
          X4LAN_CONFIG.native_gate_status_stride=3600
          local gate=package.loadlib('gate')();calls=0
          gate.build_rows=function() calls=calls+1;return 1 end
          gate.build_rows_status=function() return 'installed=1' end
          gate.build_rows_row=function(i) if i<2 then return 'index='..i..' tick=16127 kind=add task=55 ship=1010 rng=0' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertGreaterEqual(self.lua.globals().calls,1)
        self.lua.execute('state.boot_phase=3;state.issued=70;is_menu=false')
        self.lua.execute('update();update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('BUILD_ROWS_ARMED' in line for line in lines))
        # On a tick the status stride holds: still written, and each row once.
        self.assertEqual(sum('NATIVE_GATE BUILD_ROW index=' in line for line in lines),2)
        for config in ("X4LAN_CONFIG.native_gate_build_rows=1","X4LAN_CONFIG.native_gate_build_rows=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.build_rows=function() return native or 1 end
              gate.build_rows_status=function() return 'stage=pins' end
              gate.build_rows_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('build rows refused' in line for line in self.lua.globals().logs.values()),config)

    def test_flight_fault_rows_are_drained_and_named_at_the_stop(self):
        text=SOURCE.replace(chr(13),'')
        self.assertIn("log('FLIGHT_FAULT_ROW '..row)",text)
        self.assertIn('drain_shape_lifetimes();drain_flight_faults()',text)
        self.assertIn("log('FLIGHT_FAULTS_STOP '..tostring(gate.flight_faults()))",text)
        self.lua.execute('''
          local gate=package.loadlib('gate')();asked=0
          gate.flight_fault_row=function(i) asked=asked+1;if i<2 then return 'index='..i..' tick=642 site=stale_agent actor=7 other=0000000000000384 fatal=0' end end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update()')
        lines=list(self.lua.globals().logs.values())
        self.assertEqual(sum('NATIVE_GATE FLIGHT_FAULT_ROW index=' in line for line in lines),2)

    def test_play_mode_arms_and_skips_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_play_mode=true
          local gate=package.loadlib('gate')();calls=0
          gate.play_mode=function() calls=calls+1;return 1 end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertGreaterEqual(self.lua.globals().calls,1)
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('PLAY_MODE_ARMED' in line for line in lines))
        self.setUp()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_play_mode=true
          local gate=package.loadlib('gate')()
          gate.play_mode=nil
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,0)
        self.assertTrue(any('REFUSED play_mode' in line for line in self.lua.globals().logs.values()))

    def test_macro_arena_arms_and_drains_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_macro_arena=true
          local gate=package.loadlib('gate')();calls=0
          gate.macro_arena=function() calls=calls+1;return 1 end
          gate.macro_arena_status=function() return 'installed=1 created=0' end
          gate.macro_arena_row=function(i) if i<1 then return 'index=0 tick=3 kind=duplicate id=0000000012345678 slot=12345679 other=0000000012345678' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.assertGreaterEqual(self.lua.globals().calls,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('MACRO_ARENA_ARMED' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE MACRO_ARENA_ROW index=0 tick=3 kind=duplicate' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_macro_arena=1","X4LAN_CONFIG.native_gate_macro_arena=true;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.macro_arena=function() return native or 1 end
              gate.macro_arena_status=function() return 'stage=pins' end
              gate.macro_arena_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('macro arena refused' in line for line in self.lua.globals().logs.values()),config)

    def test_pick_order_arms_and_drains_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_pick_order='observe'
          X4LAN_CONFIG.native_gate_pick_order_rows={150,200}
          local gate=package.loadlib('gate')();args={}
          gate.pick_order=function(...) args={...};return 1 end
          gate.pick_order_status=function() return 'installed=1 mode=observe' end
          gate.pick_order_row=function(i) if i<1 then return 'index=0 tick=187 fn=476cf0 caller=c7d3f6 size=3 mode=4 total=7 draw=2 native=2 canon=0 moved=1' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),['observe',150,200]);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('PICK_ORDER_ARMED mode=observe rows=150-200' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE PICK_ORDER_ROW index=0 tick=187 fn=476cf0' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_pick_order='sort'",'pick order refused'),
                           ("X4LAN_CONFIG.native_gate_pick_order='observe';X4LAN_CONFIG.native_gate_pick_order_rows=150",'pick order refused (rows)'),
                           ("X4LAN_CONFIG.native_gate_pick_order='canonical';native=0",'pick order refused stage=pins')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.pick_order=function() return native or 1 end
              gate.pick_order_status=function() return 'stage=pins' end
              gate.pick_order_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),config)

    def test_order_canon_arms_and_drains_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_order_canon='observe'
          X4LAN_CONFIG.native_gate_order_canon_rows={150,200}
          local gate=package.loadlib('gate')();args={}
          gate.order_canon=function(...) args={...};return 1 end
          gate.order_canon_status=function() return 'installed=1 mode=observe' end
          gate.order_canon_row=function(i) if i<1 then return 'index=0 tick=187 site=5065fe count=2 moved=1 macros=a@10,b@20' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),['observe',150,200]);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('ORDER_CANON_ARMED mode=observe rows=150-200' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE ORDER_CANON_ROW index=0 tick=187 site=5065fe' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for config,why in (("X4LAN_CONFIG.native_gate_order_canon='sort'",'order canon refused'),
                           ("X4LAN_CONFIG.native_gate_order_canon='observe';X4LAN_CONFIG.native_gate_order_canon_rows=150",'order canon refused (rows)'),
                           ("X4LAN_CONFIG.native_gate_order_canon='canonical';native=0",'order canon refused stage=pins')):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.order_canon=function() return native or 1 end
              gate.order_canon_status=function() return 'stage=pins' end
              gate.order_canon_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any(why in line for line in self.lua.globals().logs.values()),config)

    def test_address_order_arms_with_a_tick_and_drains_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_address_order=150
          local gate=package.loadlib('gate')();args={}
          gate.address_order=function(...) args={...};return 1 end
          gate.address_order_status=function() return 'armed=1 tick=150' end
          gate.address_order_row=function(i) if i<1 then return 'index=0 when=arm kind=macro total=1 part=0 partial=0 ids=0000aaaa' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),[150]);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('ADDRESS_ORDER_ARMED tick=150' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE ADDRESS_ORDER_ROW index=0 when=arm kind=macro' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_address_order='soon'","X4LAN_CONFIG.native_gate_address_order=150;native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.address_order=function() return native or 1 end
              gate.address_order_status=function() return 'stage=tick' end
              gate.address_order_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('address order refused' in line for line in self.lua.globals().logs.values()),config)

    def test_supply_wants_arms_with_its_window_and_drains_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_supply_wants={150,200}
          local gate=package.loadlib('gate')();args={}
          gate.supply_wants=function(...) args={...};return 1 end
          gate.supply_wants_status=function() return 'installed=1 calls=0' end
          gate.supply_wants_row=function(i) if i<1 then return 'index=0 tick=187 site=trade class=saved key=000000000003bccb a3=0 a4=1 count=1 wants=x:1,-:0,-:0' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().args.values()),[150,200]);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('SUPPLY_WANTS_ARMED rows=150-200' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE SUPPLY_WANTS_ROW index=0 tick=187 site=trade' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for config in ("X4LAN_CONFIG.native_gate_supply_wants={150,200}",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_supply_wants=150",
                       "X4LAN_CONFIG.native_gate_world_identities=true;X4LAN_CONFIG.native_gate_supply_wants={150,200};native=0"):
            self.setUp()
            self.lua.execute(config+'''
              local gate=package.loadlib('gate')()
              gate.supply_wants=function() return native or 1 end
              gate.supply_wants_status=function() return 'stage=pins' end
              gate.supply_wants_row=function() end
            ''')
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('supply wants refused' in line for line in self.lua.globals().logs.values()),config)

    def test_ui_lazy_arms_logs_status_and_drains_rows(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_ui_lazy='observe'
          local gate=package.loadlib('gate')();modes={}
          gate.ui_lazy=function(mode) modes[#modes+1]=mode;return 1 end
          gate.ui_lazy_status=function() return 'installed=1 mode=observe frame=1 lua=1/0/2' end
          gate.ui_lazy_row=function(i) if i<1 then return 'index=0 tick=1 target=units class=saved key=00000000000340cf blocked=0 chain=0028c24b' end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().modes.values()),['observe']);self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('UI_LAZY_ARMED mode=observe' in line for line in lines))
        self.assertTrue(any('UI_LAZY tick=1 installed=1 mode=observe' in line for line in lines))
        self.assertTrue(any('NATIVE_GATE UI_LAZY_ROW index=0 tick=1 target=units' in line for line in lines))
        self.assertFalse(any('ERROR' in line for line in lines))
        for mode,identities,native in (("'nope'",'true',1),("'block'",'false',1),('true','true',1),("'block'",'true',0)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=%s
              X4LAN_CONFIG.native_gate_ui_lazy=%s
              local gate=package.loadlib('gate')()
              gate.ui_lazy=function() return %d end
              gate.ui_lazy_status=function() return 'stage=pins' end
              gate.ui_lazy_row=function() end
            ''' % (identities,mode,native))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertEqual(self.lua.globals().loads,0,(mode,identities,native))
            self.assertTrue(any('ui lazy refused' in line for line in self.lua.globals().logs.values()),(mode,identities,native))

    def test_event_rows_arm_after_event_order_and_drain_one_row_per_line(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_world_identities=true
          X4LAN_CONFIG.native_gate_event_order=true
          X4LAN_CONFIG.native_gate_event_rows=3
          local gate=package.loadlib('gate')();order_calls=0;row_arms={}
          gate.event_order=function() order_calls=order_calls+1;return 1 end
          gate.event_rows=function(ticks) assert(order_calls>#row_arms);row_arms[#row_arms+1]=ticks;return 1 end
          gate.event_order_status=function() return 'armed=1 installed=1 rows=3' end
          gate.event_order_row=function(i) if i<3 then return 'index='..i..' pass=1 phase=2 tick=0 slot='..i end end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(list(self.lua.globals().row_arms.values()),[3])
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertEqual(list(self.lua.globals().row_arms.values()),[3,3])
        self.assertTrue(any('EVENT_ROWS_ARMED ticks=3' in line for line in lines))
        rows=[line for line in lines if 'NATIVE_GATE EVENT_ROW ' in line]
        self.assertEqual([row.split('EVENT_ROW ')[1].split(' ')[0] for row in rows],['index=0','index=1','index=2'])
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_event_rows_require_event_order_and_a_bounded_tick_count(self):
        for rows,order in (('3','false'),('-1','true'),('601','true'),('1.5','true'),("'3'",'true')):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_world_identities=true
              X4LAN_CONFIG.native_gate_event_order=%s
              X4LAN_CONFIG.native_gate_event_rows=%s
              local gate=package.loadlib('gate')()
              gate.event_order=function() return 1 end
              gate.event_rows=function() row_arms=(row_arms or 0)+1;return 1 end
            ''' % (order,rows))
            self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
            self.assertIsNone(self.lua.globals().row_arms);self.assertEqual(self.lua.globals().loads,0)
            self.assertTrue(any('event rows refused' in line for line in self.lua.globals().logs.values()))

    def test_speech_observer_is_independent_and_both_npc_masks_are_exact(self):
        for scoped,deadline in ((False,False),(True,False),(False,True),(True,True)):
            self.setUp()
            self.lua.execute('''
              X4LAN_CONFIG.native_gate_npc_diag=true
              X4LAN_CONFIG.native_gate_npc_finish=true
              X4LAN_CONFIG.native_gate_npc_trigger=true
              X4LAN_CONFIG.native_gate_npc_provenance=true
              X4LAN_CONFIG.native_gate_interrupt_diag=true
              local gate=package.loadlib('gate')()
              gate.interrupt=function() return 0 end;gate.interrupt_clear=function() return 1 end
              gate.interrupt_step=function() return 0 end;gate.interrupt_step_clear=function() return 1 end
              gate.boot=function(a,b,c,d,e,options) captured_options=options;return 0 end
              gate.npc_speak=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
              gate.npc_speak_clear=function() speech_cleared=true;return 1 end
              gate.npc_enqueue=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
              gate.npc_enqueue_clear=function() enqueue_cleared=true;return 1 end
              gate.npc_finish=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
              gate.npc_finish_clear=function() finish_cleared=true;return 1 end
              gate.npc_ready=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
              gate.npc_ready_clear=function() ready_cleared=true;return 1 end
              state.npc_ready_calls=1;state.npc_ready_restored=1;state.npc_ready_seen=1
              gate.npc_deadline=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
              gate.npc_deadline_clear=function() deadline_cleared=true;return 1 end
              state.npc_deadline_calls=1;state.npc_deadline_restored=1;state.npc_deadline_seen=1
              gate.npc_cause=function(i) if i==0 then return 1 end return 'tick=10 irq=1' end
              gate.npc_trigger=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
              gate.npc_provenance=function(i) assert(not trigger_cleared);if i==0 then return 1 end return 'tick=10 trigger=1' end
              gate.npc_trigger_clear=function() trigger_cleared=true;return 1 end
              state.npc_trigger_calls=1;state.npc_cause_calls=1;state.npc_trigger_seen=1
              state.npc_provenance_calls=1
              gate.npc_exec=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
              gate.npc_exec_clear=function() execution_cleared=true;return 1 end
              state.active=0;state.boot_phase=3;state.completed=10;is_menu=false
              state.npc_speak_calls=1;state.npc_speak_restored=1
              state.npc_enqueue_calls=1;state.npc_enqueue_restored=1;state.npc_speak_seen=1
              state.npc_finish_calls=1;state.npc_finish_restored=1;state.npc_finish_seen=1
              state.npc_exec_calls=1;state.npc_exec_restored=1;state.interrupt_failures=0
              setmetatable(state,{__index=function() return 0 end})
            ''')
            self.lua.globals().X4LAN_CONFIG.native_gate_npc_rng=scoped
            self.lua.globals().X4LAN_CONFIG.native_gate_npc_deadline=deadline
            self.lua.globals().X4LAN_CONFIG.native_gate_npc_provenance_origin=deadline
            self.lua.execute(SOURCE);self.lua.execute('update();update()')
            self.assertEqual(self.lua.globals().captured_options,281474976710656+2199023255552+(140737488355328 if scoped else 0)+(562949953421312 if deadline else 0))
            lines=list(self.lua.globals().logs.values())
            event=next(i for i,line in enumerate(lines) if 'NPC_SPEAK tick=10' in line)
            stop=next(i for i,line in enumerate(lines) if 'NPC_SPEAK_STOP calls=1 restored=1 failures=0' in line)
            self.assertLess(event,stop);self.assertTrue(self.lua.globals().speech_cleared)
            self.assertTrue(self.lua.globals().enqueue_cleared)
            self.assertTrue(self.lua.globals().finish_cleared)
            self.assertTrue(self.lua.globals().trigger_cleared)
            self.assertTrue(any('identity=fixture_trigger_v1' in line for line in lines))
            provenance=next(i for i,line in enumerate(lines) if 'NPC_PROVENANCE tick=10 trigger=1' in line)
            provenance_version=2 if deadline else 1
            provenance_stop=next(i for i,line in enumerate(lines) if f'NPC_PROVENANCE_STOP calls=1 restored=1 failures=0 overflows=0 scope=windows_local_observation_v{provenance_version}' in line)
            self.assertLess(provenance,provenance_stop)
            self.assertEqual(bool(self.lua.globals().deadline_cleared),deadline)
            self.assertEqual(bool(self.lua.globals().ready_cleared),deadline)
            self.assertEqual(any('NPC_DEADLINE_STOP calls=1 restored=1 failures=0' in line for line in lines),deadline)
            self.assertTrue(any('NPC_SPEAK_COVERAGE seen=1 foreign_thread=0 unowned=0' in line for line in lines))
            self.assertEqual(any('NPC_EXEC tick=10' in line for line in lines),scoped)
            self.assertEqual(any('identity=ordered_invocation_v1' in line for line in lines),scoped)
            self.assertFalse(any('ERROR' in line for line in lines))

    def test_unknown_radar_object_metadata_preserves_64_bit_identity_and_reads_once(self):
        lua=LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          local native=require('ffi');native.cdef('typedef uint64_t UniverseID;')
          local wanted=native.new('uint64_t',0xffffffff)*4294967296+0xfffffffe
          ffi={new=native.new,string=function(s) return s end,C={GetPlayerContainerID=function() return wanted end,
            GetPlayerOccupiedShipID=function() return wanted end,GetPlayerControlledShipID=function() return 0 end,
            GetObjectIDCode=function(object) assert(object==wanted);return 'TST-001' end}}
          cfg={};logs={};reads=0
          log=function(s) logs[#logs+1]=s end
          ConvertStringToLuaID=function(...)
            assert(select('#',...)==1);local text=...
            assert(text=='18446744073709551614');return 'lua:'..text
          end
          GetComponentData=function(object,a,b)
            assert(object=='lua:18446744073709551614' and a=='macro' and b=='owner')
            reads=reads+1;return 'fixture_macro','argon pilot'
          end
        ''')
        helper=SOURCE[SOURCE.index('local radar_objects={}'):SOURCE.index('local function registered_ships(')]
        lua.execute(helper+'''
          trace_radar_objects('ids=fffffffffffffffe/0,0000000000000001/1',22)
          trace_radar_objects('ids=fffffffffffffffe/0',23)
        ''')
        self.assertEqual(lua.globals().reads,1)
        self.assertEqual(list(lua.globals().logs.values()),[
            'RADAR_OBJECT tick=22 id=fffffffffffffffe macro=fixture_macro owner=argon_pilot player=3 code=TST-001'])
        lua.execute('''
          cfg.native_gate_world_identities=true
          gate={saved_identity=function(...)
            assert(select('#',...)==1 and (...)=='18446744073709551614')
            return '123456789abcdef0'
          end}
        ''')
        lua.execute(helper+"trace_radar_objects('ids=fffffffffffffffe/0',24)")
        self.assertTrue(lua.globals().logs[2].endswith(' saved=123456789abcdef0'))

    def setUp(self):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute('''
          X4LAN_CONFIG={native_gate_defaults=false,native_gate_test=true,test_profile='45841',slot='p1',
            native_gate_hash='clock',native_gate_snapshot_sha=string.rep('a',64),
            port=12345,token=string.rep('c',32)}
          X4LAN_SHA256={digest=function() return string.rep('b',64) end}
          logs={};loads=0;reports=0;boots=0;is_menu=true;poll_missing=false
          state={active=1,boot_phase=0,issued=0,report_tick=0,rng='0'}
          local gate={boot=function() boots=boots+1;return 0 end,
            poll=function() if not poll_missing then return state end end,
            load_requested=function() state.boot_phase=1;return 1 end,
            report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end,
            stop=function() state.active=0;return 1 end}
          package.loadlib=function(path) assert(not path:find('fixedtick'));return function() return gate end end
          local ffi={cdef=function() end,typeof=function() return true end,string=function(s) return s end,
            C={GetSaveFolderPath=function() return 'fake/45841/save' end,
              GetCurrentGameTime=function() return 7 end,IsStartmenu=function() return is_menu end,
              ReloadSaveList=function() end,IsSaveListLoadingComplete=function() return true end}}
          require=function(name) assert(name=='ffi');return ffi end
          DebugError=function(s) logs[#logs+1]=s end
          RegisterEvent=function() end
          SetScript=function(name,fn) update=fn end
          GetSaveList=function() return {{filename='save_009'}} end
          LoadGame=function(slot) assert(slot=='save_009');loads=loads+1 end
        ''')

    def test_step_driver_shadow_still_reports_once_per_admission(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_step_driver='shadow'
          observed={}
          package.loadlib('gate')().step_driver=function(mode)
            assert(mode==1)
            observed[#observed+1]=state.issued
            return 0
          end
        """)
        self.run_admitted([1,2,3])
        self.assertEqual(list(self.lua.globals().observed.values())[-3:],[1,2,3])
        self.assertEqual(self.lua.globals().reports,3)

    def test_step_driver_deferred_and_fallback_rows_and_hashes_match(self):
        baseline=None
        for mode in ('nil',"'shadow'","'drive'"):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_step_driver=%s
              local gate=package.loadlib('gate')()
              hashes={};late=0
              X4LAN_SHA256.digest=function(data) hashes[#hashes+1]=data;return string.rep('b',64) end
              gate.step_driver=function(kind,handler)
                if kind==2 and state.issued>0 and state.issued%%3~=0 then pending=handler;return 1 end
                return 0
              end
            """ % mode)
            self.lua.execute(SOURCE)
            self.lua.execute('update();update();update();state.boot_phase=3;is_menu=false')
            self.lua.execute(SOURCE)
            self.lua.execute("""
              for i=1,48 do
                state.issued=i
                update()
                if pending then
                  assert(reports==i-1)
                  local step=pending;pending=nil;late=late+1;step()
                end
                assert(reports==i)
              end
            """)
            self.assertEqual(self.lua.globals().late,32 if mode=="'drive'" else 0)
            result=[list(self.lua.globals()[name].values()) for name in ('logs','hashes')]
            if mode=='nil': baseline=result
            else: self.assertEqual(result,baseline)

    def test_step_driver_decline_exception_and_coroutine_keep_the_original_step(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_step_driver='drive'
          requested=0
          package.loadlib('gate')().step_driver=function()
            if state.issued>0 then
              requested=requested+1
              if state.issued==1 then error('cannot retain this callback') end
            end
            return 0
          end
        """)
        self.run_admitted([1,2])
        self.lua.execute('state.issued=3;coroutine.wrap(update)()')
        self.assertEqual((self.lua.globals().requested,self.lua.globals().reports),(2,3))

    def test_step_driver_offers_the_step_from_x4s_main_lua_state(self):
        """X4's LuaJIT has Lua 5.2's coroutine.running: the main thread and true, not nil."""
        for running, asked in (('return "main thread",true', 2), ('return "a coroutine",false', 0), ('return nil', 2)):
            self.setUp()
            self.lua.execute("""
              X4LAN_CONFIG.native_gate_step_driver='drive'
              requested=0
              package.loadlib('gate')().step_driver=function()
                if state.issued>0 then requested=requested+1 end
                return 0
              end
              coroutine.running=function() %s end
            """ % running)
            self.run_admitted([1, 2])
            self.assertEqual((self.lua.globals().requested, self.lua.globals().reports), (asked, 2), running)

    def test_ui_cap_requires_the_driver_and_a_bounded_integer_rate(self):
        for config in ('native_gate_ui_cap=30', "native_gate_step_driver='bad'",
                       *("native_gate_step_driver='drive';X4LAN_CONFIG.native_gate_ui_cap="+v
                         for v in ('0','121','0.5',"'30'",'true'))):
            self.setUp()
            self.lua.execute("package.loadlib('gate')().step_driver=function() return 0 end;X4LAN_CONFIG."+config)
            with self.assertRaises(LuaError):
                self.lua.execute(SOURCE)
        self.setUp()
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_step_driver='drive'
          X4LAN_CONFIG.native_gate_ui_cap=30
          package.loadlib('gate')().step_driver=function(mode,step,hz)
            cap=hz;driver=mode;keep=step;return 0
          end
        """)
        self.run_admitted([1])
        self.assertEqual((self.lua.globals().cap,self.lua.globals().driver),(30,2))
        # Mock a skipped presentation. The retained step still has exactly one report.
        self.lua.execute('state.issued=2;keep()')
        self.assertEqual(self.lua.globals().reports,2)

    def test_finished_copy_releases_at_the_menu_before_the_new_copy_takes_its_image(self):
        # Disposable Lua gate copies only. The native release test covers the thread and image guards.
        for option, menu, spent, expected in (
            ('nil', True, 0, 'unhook,values,release,reset,take'),
            ('false', True, 0, 'unhook,values,reset,take'),
            ('true', False, 2, 'take'),
            ('nil', False, 1, 'take'),  # UI reload after the chosen copy took its image at the menu
        ):
            with self.subTest(option=option, menu=menu, spent=spent):
                self.setUp()
                self.lua.globals().is_menu = menu
                self.lua.globals().copy_state = spent
                self.lua.execute('X4LAN_CONFIG.native_gate_again_release=' + option)
                self.lua.execute('''
                  package.config=string.char(92);jit.os='Windows'
                  X4LAN_CONFIG.native_gate_again=1
                  require('ffi').C.GetGameStartName=function() return is_menu and 'startmenu' or 'game' end
                  local next_gate=package.loadlib('gate')()
                  local events={}
                  local function record(name)
                    events[#events+1]=name
                    sequence=table.concat(events,',')
                  end
                  local finished={
                    spent=function() return 1 end,
                    unhook=function() record('unhook');return 0 end,
                    again_values=function() record('values');return 'ok' end,
                    release=function() record('release');return 'release=1' end}
                  next_gate.spent=function() return copy_state end
                  next_gate.again_clock_reset=function() record('reset');return 0 end
                  next_gate.arm_early=function(path,limit)
                    arm_path=path
                    arm_limit=limit
                    return offered_second
                  end
                  next_gate.image_take=function() record('take');return 1 end
                  next_gate.image_status=function() return 'image=taken' end
                  package.loadlib=function(path)
                    return function() return path:find('_2.dll',1,true) and next_gate or finished end
                  end
                ''')
                self.lua.execute(SOURCE)
                self.assertEqual(self.lua.globals().sequence, expected)
                self.assertEqual(self.lua.globals().X4LAN_AGAIN_COPY, 2)
                # no second in the file: X4 at its start menu waits; the loaded game's interface goes on (its second is over,
                # the launcher took the file away once the game played)
                self.assertTrue(self.lua.eval('X4LAN_AGAIN_ARM_AT()==' + ('math.huge' if menu else '0')))
                self.assertTrue(self.lua.globals().arm_path.endswith('/x4lan-arm-again.txt'))
                self.assertEqual(self.lua.globals().arm_limit, 4000000000)
                self.lua.globals().offered_second = 1234
                self.assertEqual(self.lua.eval('X4LAN_AGAIN_ARM_AT()'), 1234)

    def test_the_ended_rounds_interface_at_the_start_menu_loads_itself_again_and_starts_nothing(self):
        """24 Dec, two players' reports: the player left the game by X4's own exit and pressed Restart at the start menu.
        That interface has the ended round's settings: it took the next round's second and the gate refused its start.
        Now the launcher's menu word makes it load X4's interface again, once, and it takes no second any more."""
        self.lua.execute('''
          package.config=string.char(92);jit.os='Windows'
          X4LAN_CONFIG.native_gate_again=1
          require('ffi').C.GetGameStartName=function() return 'startmenu' end
          local next_gate=package.loadlib('gate')()
          local finished={spent=function() return 1 end,unhook=function() return 0 end}
          words={};reloads=0
          ScheduleReloadUI=function() reloads=reloads+1 end
          next_gate.spent=function() return 0 end
          next_gate.arm_early=function(path,limit) return words[path:match('[^/]+$')] end
          next_gate.image_take=function() return 1 end
          next_gate.image_status=function() return 'image=taken' end
          package.loadlib=function(path) return function() return path:find('_2.dll',1,true) and next_gate or finished end end
        ''')
        self.lua.execute(SOURCE)
        ask = "X4LAN_AGAIN_ARM_AT()"
        self.lua.execute("words['x4lan-menu-now.txt']=1700000000")
        self.assertTrue(self.lua.eval(ask + '==math.huge'))
        self.assertEqual(self.lua.globals().reloads, 0)   # no lobby session's interface (a test rig): the word is not for it
        self.lua.execute("X4LAN_LOBBY_AFTER_LOAD=true;words={['x4lan-arm-again.txt']=1234}")
        self.assertEqual(self.lua.eval(ask), 1234)        # its own round's second still counts
        self.lua.execute("words={['x4lan-menu-now.txt']=1700000000,['x4lan-arm-again.txt']=1234}")
        for _ in range(3):
            self.assertTrue(self.lua.eval(ask + '==math.huge'))
        self.assertEqual(self.lua.globals().reloads, 1)
        self.lua.execute("words={['x4lan-arm-again.txt']=1234}")   # the word is gone, the next round's second is there
        self.assertTrue(self.lua.eval(ask + '==math.huge'))
        self.assertEqual(self.lua.globals().reloads, 1)

    def test_ui_reload_reports_first_admitted_frame_and_loads_only_once(self):
        self.lua.execute(SOURCE)
        self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads, 1)
        self.assertEqual(self.lua.globals().reports, 0)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE)  # New UI state reloads the extension.
        self.lua.execute('update();update()')
        self.assertEqual(self.lua.globals().loads, 1)
        self.assertEqual(self.lua.globals().reports, 1)
        self.assertEqual(self.lua.globals().boots, 2)

    def test_loading_ui_cannot_report_for_simulation_owner(self):
        self.lua.execute(SOURCE)
        self.lua.execute('update();update();poll_missing=true;update();update()')
        self.assertEqual(self.lua.globals().reports, 0)
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def test_snapshot_manifest_precedes_load_and_md_enrollment_is_checked(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_hash='battle'
          X4LAN_CONFIG.native_gate_snapshot_fixture={}
          for i=1,12 do X4LAN_CONFIG.native_gate_snapshot_fixture[i]=string.format('%016x',i) end
          events={};RegisterEvent=function(name,callback) events[name]=callback end
          ConvertIDTo64Bit=function(object) return object end
          AddUITriggeredEvent=function(screen,control) assert(control=='RestoreActors');restore_queued=true end
          local gate=package.loadlib('gate')()
          gate.snapshot_fixture=function(manifest)
            assert(#manifest==203);manifest_calls=(manifest_calls or 0)+1;return 1
          end
          local load=LoadGame;LoadGame=function(slot) assert(manifest_calls==1);load(slot) end
          gate.snapshot_actor=function(i) assert(state.issued==1);return 'id='..i end
          gate.snapshot_enroll=function(i,runtime)
            assert(runtime==tostring(100+i));enrolled=(enrolled or 0)+1;return reject_enrollment and 0 or 1
          end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.assertEqual(self.lua.globals().loads,1)
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false')
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().reports,1);self.assertTrue(self.lua.globals().restore_queued)
        self.lua.execute("events['X4LAN_NativeGate.Actor1'](nil,101)")
        self.assertEqual(self.lua.globals().enrolled,1)
        self.lua.execute("reject_enrollment=true;enrollment_ok=pcall(events['X4LAN_NativeGate.Actor2'],nil,102)")
        self.assertFalse(self.lua.globals().enrollment_ok)
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def test_snapshot_actor_callbacks_after_native_stop_are_outside_session(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_hash='battle'
          X4LAN_CONFIG.native_gate_snapshot_fixture={}
          events={};RegisterEvent=function(name,callback) events[name]=callback end
          ConvertIDTo64Bit=function() error('stopped event must not resolve object') end
          local gate=package.loadlib('gate')()
          gate.snapshot_enroll=function() error('stopped event must not enroll') end
          state.active=0;state.reason=1;state.issued=1
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('''
          for i=1,12 do events['X4LAN_NativeGate.Actor'..i](nil,'queued') end
          events['X4LAN_NativeGate.Ready'](nil,12)
        ''')
        logs=list(self.lua.globals().logs.values())
        self.assertEqual(sum('ACTOR_OUTSIDE_SESSION' in line for line in logs),12)
        self.assertTrue(any('READY_OUTSIDE_SESSION' in line for line in logs))
        self.lua.execute("state.active=1;still_guarded=not pcall(events['X4LAN_NativeGate.Actor1'],nil,'bad')")
        self.assertTrue(self.lua.globals().still_guarded)

    def test_pre_arm_fixture_callbacks_are_accepted_before_native_gate_starts(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_hash='battle'
          events={};RegisterEvent=function(name,callback) events[name]=callback end
          resolved=0;ConvertIDTo64Bit=function(object) resolved=resolved+1;return object end
          state.active=0;state.issued=0;state.reason=0
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('''
          for i=1,12 do events['X4LAN_NativeGate.Actor'..i](nil,100+i) end
          events['X4LAN_NativeGate.Ready'](nil,12)
          bad_count_rejected=not pcall(events['X4LAN_NativeGate.Ready'],nil,11)
        ''')
        self.assertEqual(self.lua.globals().resolved,12)
        self.assertTrue(self.lua.globals().bad_count_rejected)
        self.assertFalse(any('OUTSIDE_SESSION' in line for line in self.lua.globals().logs.values()))

    def pilot_watch_roundtrip(self, origin):
        self.lua.execute('X4LAN_CONFIG.native_gate_npc_pilot_origin='+('true' if origin else 'false'))
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_npc_pilot=620203
          local gate=package.loadlib('gate')()
          watches=0;pilot_clears=0;pending={}
          gate.npc_pilot_watch=function(saved) assert(saved==620203);assert(boots>0);assert(watches>0 or state.boot_phase==0);watches=watches+1;return 1 end
          gate.npc_pilot=function(i) if i==0 then return #pending end return pending[i] end
          gate.npc_pilot_clear=function() pending={};pilot_clears=pilot_clears+1;return 1 end
          setmetatable(state,{__index=function() return 0 end})
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update()')
        self.assertEqual(self.lua.globals().watches,1)
        self.lua.execute("state.boot_phase=3;state.issued=1;state.input1='00000000';state.input2='00000000';is_menu=false")
        self.lua.execute(SOURCE);self.lua.execute('update()')
        self.assertEqual(self.lua.globals().watches,2)
        self.lua.execute("pending={'tick=1 ordinal=1'};state.active=0;state.completed=1;state.npc_pilot_calls=1;state.interrupt_restored=1;update()")
        lines=list(self.lua.globals().logs.values())
        row=next(i for i,line in enumerate(lines) if 'NPC_PILOT tick=1 ordinal=1' in line)
        version=2 if origin else 1
        stop=next(i for i,line in enumerate(lines) if f'NPC_PILOT_STOP calls=1 restored=1 failures=0 overflows=0 scope=selected_saved_pilot_v{version}' in line)
        self.assertLess(row,stop);self.assertFalse(any('ERROR' in line for line in lines))

    def test_pilot_watch_arms_before_loading_and_survives_ui_reload(self):
        self.pilot_watch_roundtrip(False)

    def test_pilot_origin_stop_uses_explicit_v2(self):
        self.pilot_watch_roundtrip(True)

    def test_interrupt_trace_drains_before_final_stop(self):
        self.lua.execute("""
          X4LAN_CONFIG.native_gate_interrupt_diag=true
          state.active=0;state.boot_phase=3;state.completed=10;is_menu=false
          state.interrupt_calls=1;state.interrupt_restored=1;state.interrupt_failures=0
          state.interrupt_step_calls=1;state.interrupt_step_restored=1
          setmetatable(state,{__index=function() return 0 end})
          local gate=package.loadlib('gate')()
          gate.interrupt=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1' end
          gate.interrupt_clear=function() cleared=true;return 1 end
          gate.interrupt_step=function(i) if i==0 then return 1 end return 'tick=10 ordinal=1 parent=1' end
          gate.interrupt_step_clear=function() steps_cleared=true;return 1 end
        """)
        self.lua.execute(SOURCE);self.lua.execute('update();update()')
        lines=list(self.lua.globals().logs.values())
        event=next(i for i,line in enumerate(lines) if 'INTERRUPT tick=10' in line)
        stop=next(i for i,line in enumerate(lines) if 'INTERRUPT_STOP calls=1 restored=1 failures=0' in line)
        self.assertLess(event,stop);self.assertTrue(self.lua.globals().cleared)
        step=next(i for i,line in enumerate(lines) if 'INTERRUPT_STEP tick=10' in line)
        step_stop=next(i for i,line in enumerate(lines) if 'INTERRUPT_STEP_STOP calls=1 restored=1 failures=0' in line)
        self.assertLess(step,step_stop);self.assertTrue(self.lua.globals().steps_cleared)
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_final_spline_trace_is_drained_after_owned_restoration(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_spline_diag=true
          state.active=0;state.boot_phase=3;state.completed=100;is_menu=false
          setmetatable(state,{__index=function() return 0 end})
          package.loadlib('gate')().spline=function(actor) return 'tick=100 calls=1 model=fixture' end
        ''')
        self.lua.execute(SOURCE);self.lua.execute('update();update()')
        rows=[line for line in self.lua.globals().logs.values() if ' final=1 ' in line]
        self.assertEqual(len(rows),12)
        self.assertTrue(all('tick=100' in row for row in rows))
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def test_mismatched_native_rng_schema_cannot_report(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_rng_schema=2
          state.rng_schema=1;state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('update()')
        self.assertEqual(self.lua.globals().reports, 0)
        self.assertEqual(self.lua.globals().state.active, 0)

    def test_bullet_trace_drains_events_after_report_without_reporting_twice(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_bullet_diag=true
          local gate=package.loadlib('gate')()
          pending={};clears=0
          gate.bullet=function(i) if i==0 then return #pending end;return pending[i] end
          gate.bullet_clear=function() pending={};clears=clears+1;return 1 end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute("update();pending={'id=2 slot=1 tick=1 spawn=1 call=1 created=0'};update();update()")
        self.assertEqual(self.lua.globals().reports, 1)
        self.assertEqual(self.lua.globals().clears, 3)
        rows = [line for line in self.lua.globals().logs.values() if 'BULLET id=' in line]
        self.assertEqual(len(rows), 1)
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def _run_weapon_fixture(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_hash='battle'
          X4LAN_CONFIG.native_gate_actor_diag=true
          X4LAN_CONFIG.native_gate_weapon_diag=true
          local gate=package.loadlib('gate')()
          registrations={};events={}
          RegisterEvent=function(name,fn) events[name]=fn end
          ConvertIDTo64Bit=function(id) return id end
          ConvertStringToLuaID=function(id) return tonumber(id) end
          GetComponentData=function(id,key)
            if key=='macro' then return 'fixture_gun' end
            return 100,100
          end
          local C=require('ffi').C
          C.IsComponentOperational=function() return true end
          C.GetObjectPositionInSector=function() return {x=0,y=0,z=0,yaw=0,pitch=0,roll=0} end
          C.GetNumUpgradeSlots=function() return 4 end
          C.GetUpgradeSlotCurrentComponent=function(id,kind,slot)
            assert(kind=='weapon');if slot%2==0 then return id*100+slot end;return 0
          end
          gate.actor=function() return 'fixture' end
          gate.register_weapon=function(id,actor,slot)
            assert(id==actor*100+slot and (slot==2 or slot==4))
            registrations[#registrations+1]={actor,slot};return 1
          end
          gate.weapon=function() return 'fixture' end
          state.boot_phase=3;state.issued=2;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('''
          for i=1,12 do events['X4LAN_NativeGate.Actor'..i](nil,i) end
          events['X4LAN_NativeGate.Ready'](nil,12)
          update();state.issued=3;update()
        ''')
        self.assertEqual(len(self.lua.globals().registrations), 24)
        self.assertEqual(self.lua.globals().reports, 2)
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def test_weapon_registration_preserves_empty_physical_slots(self):
        self._run_weapon_fixture()

    def test_trace_window_includes_boundaries_without_dropping_state_reports(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          logs={};X4LAN_CONFIG.native_gate_trace_stride=30
          X4LAN_CONFIG.native_gate_trace_window={5,6}
          for tick=4,7 do state.issued=tick;update() end
        ''')
        logs=list(self.lua.globals().logs.values())
        self.assertEqual(sum('WEAPON id=' in line for line in logs),48)
        self.assertEqual(sum('STATE tick=' in line for line in logs),4)
        self.assertEqual(self.lua.globals().reports,6)
        self.assertFalse(any('ERROR' in line for line in logs))

    def test_held_state_rows_are_written_only_with_a_flush(self):
        self.lua.execute('X4LAN_CONFIG.native_gate_status_stride=4')
        self._run_weapon_fixture()  # ticks 2 and 3: among the first four, written
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_strict_state=true
          X4LAN_CONFIG.native_gate_strict_physics=true
          local gate=package.loadlib('gate')()
          gate.actor=function()
            local vectors=string.rep('3f8000004000000040400000deadbeef',6)
            return 'attention=9;current='..vectors..';previous='..vectors..';hull_bits=4004000000000000;shield=none'
          end
          gate.body=function() return 'none' end
          X4LAN_SHA256.digest=function(data) hashed=data;return string.rep('b',64) end
          for tick=4,7 do state.issued=tick;update() end
        ''')
        lines=[line for call in self.lua.globals().logs.values() for line in call.split('\n')]
        self.assertEqual(sum('STATE_ROW tick=4 ' in line for line in lines),12)
        self.assertFalse(any('STATE_ROW tick=5 ' in line or 'STATE_END tick=7 ' in line for line in lines))
        self.assertEqual(self.lua.globals().hashed.count('/raw:'),12)  # held ticks are sampled and hashed as before
        self.lua.execute("state.active=0;"+STOP_FIELDS+"setmetatable(state,{__index=function() return 0 end});update()")
        lines=[line for call in self.lua.globals().logs.values() for line in call.split('\n')]
        held=next(i for i,line in enumerate(lines) if 'STATUS_HELD first=5 last=7 ticks=3 stride=4' in line)
        for tick in (5,6,7):
            rows=[line.split(' data=',1)[1] for line in lines[held:] if f'STATE_ROW tick={tick} ' in line]
            self.assertEqual(len(rows),12)
            self.assertTrue(rows[0].startswith('1/'))
            self.assertTrue(any(f'STATE_END tick={tick} entities=12 scope=BATTLE_SUBSET_3' in line for line in lines[held:]))
        self.assertFalse(any('ERROR' in line for line in lines))

    def test_spline_speed_limit_changes_hash_before_pose_changes(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_strict_state=true
          X4LAN_CONFIG.native_gate_strict_physics=true
          X4LAN_CONFIG.native_gate_steering_schema=2
          X4LAN_CONFIG.native_gate_order_state=true
          X4LAN_CONFIG.native_gate_spline_state=true
          X4LAN_NATIVE_ORDERS=function() return 'ORDERS_1;0;0;default,none' end
          spline_bits=string.rep('3f800000',4)
          local gate=package.loadlib('gate')()
          gate.actor=function()
            local vectors=string.rep('3f800000400000004040000000000000',6)
            return 'attention=9;current='..vectors..';previous='..vectors..
              ';hull_bits=4004000000000000;shield=none;steering=spline:0;spline_state='..spline_bits
          end
          gate.body=function() return 'none' end
          X4LAN_SHA256.digest=function(data) hashed=data;return string.rep('b',64) end
          state.issued=4;update()
        ''')
        first=self.lua.globals().hashed
        self.assertTrue(first.startswith('BATTLE_SUBSET_6|'))
        self.lua.execute("spline_bits=string.rep('3f800000',3)..'3f4f262e';state.issued=5;update()")
        self.assertNotEqual(first,self.lua.globals().hashed)
        self.lua.execute("spline_bits='unavailable';state.issued=6;update()")
        self.assertEqual(self.lua.globals().state.active,0)
        self.assertEqual(self.lua.globals().reports,4)

    def test_docking_and_anchor_changes_enter_hash_even_when_anchor_leader_is_dead(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_docking_state=true
          dock='DOCK_1;0;0;0;0';anchor='ANCHOR_1;1;station;argon;100;0;0,0,0,0,0,0;0;none'
          X4LAN_NATIVE_DOCKING=function()
            local ships={};for i=1,12 do ships[i]=dock end
            return ships,{anchor,anchor}
          end
          X4LAN_SHA256.digest=function(data) hashed=data;return string.rep('b',64) end
          AddUITriggeredEvent=function() end
          state.issued=4;update()
        ''')
        first=self.lua.globals().hashed
        self.assertTrue(first.startswith('BATTLE_SUBSET_8|'))
        self.assertEqual(first.count('/dock:'),12);self.assertEqual(first.count('/anchor:'),2)
        self.lua.execute("dock='DOCK_1;1;0;0;1';state.issued=5;update()")
        self.assertNotEqual(first,self.lua.globals().hashed)
        self.lua.execute("require('ffi').C.IsComponentOperational=function(id) return id~=1 end;state.issued=6;update()")
        before=self.lua.globals().hashed
        self.assertIn('1/dead/dock:',before)
        self.lua.execute("anchor=anchor:gsub(';100;',';99;');state.issued=7;update()")
        self.assertNotEqual(before,self.lua.globals().hashed)
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def test_dock_controller_inputs_replace_absent_navigation_buffers_and_change_hash(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_strict_state=true
          X4LAN_CONFIG.native_gate_docking_state=true
          phase='00000001';undocking=false
          package.loadlib('gate')().actor=function()
            return 'attention=9;hull_bits=4004000000000000;shield=none;controller=dock;dock_state='..
              (undocking and 'UNDOCKCTL_1:' or 'DOCKCTL_1:')..
              string.rep('0',16)..':'..phase..(undocking and ':01:' or ':0101:')..string.rep('0',undocking and 192 or 336)
          end
          X4LAN_NATIVE_DOCKING=function()
            local ships={};for i=1,12 do ships[i]='DOCK_1;0;1;0;0' end
            return ships,{'pending','pending'}
          end
          AddUITriggeredEvent=function() end
          X4LAN_SHA256.digest=function(data) hashed=data;return string.rep('b',64) end
          state.issued=4;update()
        ''')
        before=self.lua.globals().hashed
        self.assertEqual(before.count(':dockctl=DOCKCTL_1:'),12)
        self.lua.execute("phase='00000002';state.issued=5;update()")
        self.assertNotEqual(before,self.lua.globals().hashed)
        self.lua.execute('undocking=true;state.issued=6;update()')
        self.assertEqual(self.lua.globals().hashed.count(':dockctl=UNDOCKCTL_1:'),12)
        # A play session (no docking fixture): the players' fleet ships dock where they dock (the showcase take of
        # 26 Nov 16:35, fixture actors 1..4 among them). The same exact dock state is sampled, nothing stops.
        self.lua.execute('X4LAN_CONFIG.native_gate_docking_state=false;undocking=false;state.issued=7;update()')
        self.assertEqual(self.lua.globals().state.active,1)
        hashed=self.lua.globals().hashed
        self.assertFalse(hashed.startswith('BATTLE_SUBSET_8|'))
        self.assertEqual(hashed.count(':dockctl=DOCKCTL_1:'),12)
        self.assertNotIn('/dock:',hashed)
        self.lua.execute('undocking=true;state.issued=8;update()')
        self.assertEqual((self.lua.globals().state.active,self.lua.globals().hashed.count(':dockctl=UNDOCKCTL_1:')),(1,12))
        self.assertFalse(any('ERROR' in line for line in self.lua.globals().logs.values()))

    def test_a_controller_without_a_reader_or_an_unknown_flight_model_is_a_value_never_a_stop(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_strict_state=true
          X4LAN_CONFIG.native_gate_strict_physics=true
          X4LAN_CONFIG.native_gate_steering_schema=2
          X4LAN_CONFIG.native_gate_spline_state=true
          form='other'
          package.loadlib('gate')().actor=function(id,actor)
            if actor==3 and form=='other' then return nil,'stage=controller_type detail_rva=2c4e100' end
            if actor==4 and form=='other' then return nil,'stage=controller_read detail_rva=0' end
            local vectors=string.rep('3f800000400000004040000000000000',6)
            local steering=(actor==5 and form=='model') and 'unsupported:2c4f700' or 'spline:0'
            return 'attention=9;current='..vectors..';previous='..vectors..
              ';hull_bits=4004000000000000;shield=none;steering='..steering..';spline_state=none'
          end
          -- actor 6: a docked live ship without a physics body (one X4 keeps in a dock's storage)
          package.loadlib('gate')().body=function(actor) if actor==6 then return nil end return 'none' end
          local data=GetComponentData
          GetComponentData=function(id,key,...) if key=='isdocked' then return id==6 end return data(id,key,...) end
          X4LAN_SHA256.digest=function(data) hashed=data;return string.rep('b',64) end
          state.issued=4;update();state.issued=5;update()
        ''')
        g=self.lua.globals()
        self.assertEqual(g.state.active,1)
        self.assertIn('/body0:absent/body1:absent',g.hashed)
        self.assertEqual(sum('ACTOR_BODY_ABSENT tick=4 id=6 ' in line for line in g.logs.values()),2)   # which=0 and 1, once
        self.assertIn('3/0/0/0/0/0/0/100/100/raw:controller=other/',g.hashed)
        self.assertIn('4/0/0/0/0/0/0/100/100/raw:controller=none/',g.hashed)
        rows=[line for line in g.logs.values() if 'ACTOR_CONTROLLER_OTHER' in line]
        self.assertEqual(len(rows),1)   # once per actor
        self.assertIn('id=3 stage=controller_type detail_rva=2c4e100',rows[0])
        self.assertEqual(sum('ACTOR_CONTROLLER_NONE tick=4 id=4 ' in line for line in g.logs.values()),1)
        self.lua.execute("form='model';state.issued=6;update()")
        self.assertEqual(g.state.active,1)
        self.assertIn(':steering=unsupported:2c4f700:',g.hashed)
        self.assertFalse(any('ERROR' in line for line in g.logs.values()))

    def test_the_stop_test_ends_the_session_on_its_client_as_a_probe_error_does(self):
        for slot, ends in (("'p2'", False), ('nil', True)):   # this client is p1 (the harness's slot)
            with self.subTest(slot=slot):
                self.setUp()
                self.lua.execute('X4LAN_CONFIG.native_gate_stop_test={tick=5,slot=' + slot + '}')
                self._run_weapon_fixture()
                self.lua.execute('for tick=4,6 do state.issued=tick;update() end')
                g = self.lua.globals()
                logs = list(g.logs.values())
                self.assertEqual(any('STOP_TEST tick=5 kind=error' in line for line in logs), ends)
                self.assertEqual(any('ERROR stop test at tick 5 (native_gate_stop_test)' in line for line in logs), ends)
                self.assertEqual(any('SESSION_ENDED slot=' in line and ' cause=error reason=0 ' in line for line in logs), ends, logs[-6:])
                self.assertEqual(g.reports, 3 if ends else 5)   # ticks 2 and 3, then 4 (and 5, 6 when it goes on)

    def test_order_queue_state_enters_canonical_hash(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_order_state=true
          order_state='ORDERS_1;1;1;1,MoveWait,active,4,1,0,0,0,0,0;default,none'
          X4LAN_NATIVE_ORDERS=function() return order_state end
          X4LAN_SHA256.digest=function(data) hashed=data;return string.rep('b',64) end
          state.issued=4;update()
        ''')
        first=self.lua.globals().hashed
        self.assertTrue(first.startswith('BATTLE_SUBSET_5|'))
        self.assertEqual(first.count('/orders:ORDERS_1;'),12)
        self.lua.execute("order_state=order_state:gsub('MoveWait','ProtectShip');state.issued=5;update()")
        self.assertNotEqual(first,self.lua.globals().hashed)

    def test_shield_refresh_is_explicit_and_requested_for_every_actor_sample(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          refresh_flags={};package.loadlib('gate')().actor=function(object,actor,refresh)
            refresh_flags[#refresh_flags+1]=refresh;return 'fixture'
          end
          state.issued=4;update()
          X4LAN_CONFIG.native_gate_shield_refresh=true;state.issued=5;update()
        ''')
        self.assertEqual(list(self.lua.globals().refresh_flags.values()), [0]*12+[1]*12)

    def test_admitted_commands_enter_state_hash_and_next_proposal(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_command_test='pvp'
          state.wire_version=2;state.input1='02010000';state.input2='00000000'
          state.issued=60
          applied={};AddUITriggeredEvent=function(screen,control,action) applied[#applied+1]=action end
          X4LAN_SHA256.digest=function(data) hashed=data;return string.rep('b',64) end
          package.loadlib('gate')().report=function(tick,hash,command)
            submitted=command;state.report_tick=tick;reports=reports+1;return 1
          end
        ''')
        commands = (Path(__file__).resolve().parents[1]/'tools/dev/native_gate_commands.lua').read_text()
        self.lua.execute(commands)
        self.lua.execute('update();update()')
        self.assertEqual(len(self.lua.globals().applied), 1)
        self.assertEqual(self.lua.globals().submitted, '02010000')
        self.assertTrue(self.lua.globals().hashed.endswith('|INPUTS_1:pvp:02010000:00000000'))
        self.assertEqual(self.lua.globals().reports, 3)

    def test_strict_physics_includes_wreck_motion_but_excludes_storage_padding(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_strict_state=true
          X4LAN_CONFIG.native_gate_strict_physics=true
          local gate=package.loadlib('gate')()
          local C=require('ffi').C
          C.IsComponentOperational=function(id) return id~=8 end
          gate.actor=function()
            local vectors=string.rep('3f8000004000000040400000deadbeef',6)
            return 'attention=9;current='..vectors..';previous='..vectors..';hull_bits=4004000000000000;shield=none'
          end
          padding='deadbeef';wreck_velocity='3f800000'
          gate.body=function(actor,which)
            if which==1 then return 'none' end
            local pose='3f8000004000000040400000'..padding..string.rep('3f800000',4)
            local motion={}
            for i=0,31 do motion[i+1]=padding end
            for _,i in ipairs({0,1,2,4,5,6,8,9,10,12,13,14,15,22}) do motion[i+1]='3f800000' end
            motion[31]='ab3fcd00'
            if actor==8 then motion[1]=wreck_velocity end
            local vectors=string.rep('3f8000004000000040400000'..padding,2)
            return 'pose='..pose..' motion='..table.concat(motion)..' pre='..vectors..' delta='..vectors
          end
          state.issued=4;update();padding='feedface';X4LAN_CONFIG.native_gate_trace_stride=30;state.issued=5;update()
          wreck_velocity='40000000';state.issued=6;update()
        ''')
        states = []
        for tick in (4, 5, 6):
            rows = [line.split(' data=', 1)[1] for line in self.lua.globals().logs.values()
                    if 'STATE_ROW tick='+str(tick)+' ' in line]
            self.assertEqual(len(rows), 12)
            states.append('BATTLE_SUBSET_3|'+'|'.join(rows))
        self.assertEqual(len(states), 3)
        self.assertEqual(states[0], states[1])
        self.assertNotEqual(states[1], states[2])
        self.assertIn('BATTLE_SUBSET_3|', states[0])
        self.assertIn('|8/dead/body0:', states[0])
        self.assertIn('/body1:none', states[0])
        self.assertNotIn('deadbeef', states[0])
        self.assertNotIn('feedface', states[1])
        self.lua.execute('''
          package.loadlib('gate')().body=function() return nil end
          state.issued=7;update()
        ''')
        self.assertEqual(self.lua.globals().reports, 5)
        self.assertEqual(self.lua.globals().state.active, 0)

    def test_strict_state_includes_native_velocity_and_health_without_vector_padding(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_strict_state=true
          local gate=package.loadlib('gate')()
          gate.actor=function()
            local vectors=string.rep('3f8000004000000040400000deadbeef',6)
            return ';current='..vectors..';previous='..vectors..';hull_bits=4004000000000000;shield=none'
          end
          state.issued=4;update()
        ''')
        states=[line for line in self.lua.globals().logs.values() if 'STATE tick=4 ' in line]
        self.assertEqual(len(states), 1)
        self.assertIn('data=BATTLE_SUBSET_2|', states[0])
        self.assertIn('/raw:4004000000000000:none:3f8000004000000040400000:', states[0])
        self.assertNotIn('deadbeef', states[0])
        self.assertEqual(self.lua.globals().reports, 3)
        self.lua.execute('''
          local gate=package.loadlib('gate')()
          gate.actor=function() return ';hull_bits=4004000000000000;shield=unavailable' end
          state.issued=5;update()
        ''')
        self.assertEqual(self.lua.globals().reports, 3)
        self.assertEqual(self.lua.globals().state.active, 0)

    def test_steering_lifetimes_are_hashed_an_unknown_model_by_class_and_a_missing_one_is_refused(self):
        self._run_weapon_fixture()
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_strict_state=true
          X4LAN_CONFIG.native_gate_strict_physics=true
          X4LAN_CONFIG.native_gate_steering_schema=2
          local gate=package.loadlib('gate')()
          steering='spline:0';hashed={}
          gate.actor=function()
            local vectors=string.rep('3f800000400000004040000000000000',6)
            return 'attention=9;current='..vectors..';previous='..vectors..';hull_bits=4004000000000000;shield=none;steering='..steering
          end
          gate.body=function() return 'none' end
          X4LAN_SHA256.digest=function(data) hashed[#hashed+1]=data;return string.rep('b',64) end
          state.issued=4;update()
          steering='1:3f800000:40000000';state.issued=5;update()
          steering='2:3f800000:40000000';state.issued=6;update()
          steering='slot:0:2c4f610';state.issued=7;update()
          steering='unsupported:123';state.issued=8;update()
        ''')
        hashes=list(self.lua.globals().hashed.values())
        self.assertEqual(len(hashes), 5)
        self.assertIn(':steering=slot:0:2c4f610',hashes[3])
        # a flight control model the gate has no reader for (an order may give a fixture ship any of X4's): its class
        self.assertIn(':steering=unsupported:123',hashes[4])
        self.assertTrue(hashes[0].startswith('BATTLE_SUBSET_4|'))
        self.assertIn(':steering=spline:0',hashes[0])
        self.assertNotEqual(hashes[1], hashes[2])
        self.assertEqual(self.lua.globals().state.active, 1)
        self.lua.execute("steering='';state.issued=9;update()")   # no steering lifetime at all: refused
        self.assertEqual(self.lua.globals().state.active, 0)


class StatusStrideTests(unittest.TestCase):
    """native_gate_status_stride: held ticks change the log only, never the sample, digest or report."""
    setUp = SnapshotProbeTests.setUp
    MODULES = '''
      X4LAN_CONFIG.native_gate_serial_pathing=true
      X4LAN_CONFIG.native_gate_path_determinism=3
      X4LAN_CONFIG.native_gate_bullet_diag=true
      X4LAN_CONFIG.native_gate_frame_timing=true
      local gate=package.loadlib('gate')();clears=0;hashes={};digests={};status_calls=0
      gate.path_determinism=function() return 1 end
      gate.path_determinism_status=function() status_calls=status_calls+1;return 'armed=1 frames='..state.issued end
      gate.bullet=function(i) if i==0 then return 1 end return 'id=1 slot=1 tick='..state.issued end
      gate.bullet_clear=function() clears=clears+1;return 1 end
      gate.frame_timing=function() return 'frames='..state.issued end
      gate.qpc_us=function() return 0 end
      gate.report=function(tick,hash)
        if tick==fail_at then return 0 end
        reports=reports+1;state.report_tick=tick;digests[#digests+1]=tick..':'..hash;return 1
      end
      X4LAN_SHA256.digest=function(data) hashes[#hashes+1]=data;return string.rep('b',64) end
    '''

    def run_ticks(self, last, extra=''):
        self.lua.execute(self.MODULES+extra)
        self.lua.execute(SOURCE);self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=0;is_menu=false')
        self.lua.execute(SOURCE)  # the loading UI reload arms with the first admitted tick
        self.lua.execute(f'for tick=1,{last} do state.issued=tick;update() end')
        return self.lines()

    def lines(self):
        """Every logged line; a written tick's lines arrive in multi-line DebugError calls."""
        return [line for call in self.lua.globals().logs.values() for line in call.split('\n')]

    def stop(self):
        self.lua.execute('state.active=0;'+STOP_FIELDS+'setmetatable(state,{__index=function() return 0 end});update()')
        return self.lines()

    @staticmethod
    def ticks(lines, prefix):
        head, _, last = prefix.rpartition(' ')   # the row name (the last word) is whole: BREAKUP_RNG is no RNG row
        row = re.compile(re.escape(head+' ' if head else '')+r'(?<!\w)'+re.escape(last)+r' tick=(\d+)')
        return [int(m.group(1)) for m in map(row.search, lines) if m]

    HOSTED="X4LAN_CONFIG.native_gate_status_stride=60;X4LAN_CONFIG.native_gate_log_rows='hosted';"

    def test_a_hosted_games_statuses_are_written_every_240th_tick_and_the_rest_before_a_stop(self):
        full=self.ticks(self.run_ticks(620,'X4LAN_CONFIG.native_gate_status_stride=60'),'PATH_DETERMINISM')
        state=[list(self.lua.globals()[name].values()) for name in ('hashes','digests')]
        self.assertEqual(full,list(range(1,61))+list(range(120,601,60)))
        self.setUp()
        lines=self.run_ticks(620,self.HOSTED)
        self.assertEqual([list(self.lua.globals()[name].values()) for name in ('hashes','digests')],state)  # only the log differs
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM'),list(range(1,61))+[240,480])
        self.assertEqual(self.ticks(lines,'RNG'),full)                         # the ticks' other rows as ever
        lines=self.stop()
        kept=next(i for i,line in enumerate(lines) if 'STATUS_ROWS why=stop first=120 last=600 ticks=7' in line)
        stop=next(i for i,line in enumerate(lines) if 'NATIVE_GATE STOP slot=p1' in line)
        self.assertEqual(self.ticks(lines[kept:stop],'PATH_DETERMINISM'),[120,180,300,360,420,540,600])
        self.assertEqual(sorted(self.ticks(lines,'PATH_DETERMINISM')),full)    # every row of the full log

    def test_a_hosted_game_writes_the_kept_statuses_at_a_desync_and_every_one_after_it(self):
        self.run_ticks(330,self.HOSTED)
        self.lua.execute("X4LAN_STATUS_ROWS('desync')")
        lines=self.lines()
        self.assertTrue(any('STATUS_ROWS why=desync first=120 last=300 ticks=3' in line for line in lines))
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM')[-3:],[120,180,300])
        self.lua.execute('for tick=331,2400 do state.issued=tick;update() end')
        after=[t for t in self.ticks(self.lines(),'PATH_DETERMINISM') if t>300]
        self.assertEqual(after,list(range(360,2101,60))+[2160,2400])           # 330+1800 on: thin again
        self.lua.execute("X4LAN_STATUS_ROWS('drop')")
        self.assertTrue(any('STATUS_ROWS why=drop first=2220 last=2340 ticks=3' in line for line in self.lines()))

    def test_a_hosted_game_keeps_only_the_newest_statuses_and_a_failure_writes_them(self):
        lines=self.run_ticks(1500,self.HOSTED+'fail_at=1500;')
        kept=next(line for line in lines if 'STATUS_ROWS why=stop' in line)
        self.assertIn('first=900 last=1500 ticks=8',kept)
        self.assertLess(lines.index(kept),next(i for i,line in enumerate(lines) if 'ERROR' in line))

    CUTS="gate.path_parallel_status=function(kind) if kind=='rows' then asked=(asked or 0)+1;return cut end return 'row' end;cut=1;"

    @staticmethod
    def distance(name):
        """ticklog.later_add's: how many ticks behind its status tick a row is made."""
        places=[d for d in range(2,60,2) if d not in (30,40)]
        value=5381
        for byte in name.encode(): value=(value*33+byte)%65521
        return places[value%len(places)]

    def test_the_status_rows_one_after_another(self):
        stride=self.HOSTED
        full=self.run_ticks(620,stride)
        state=[list(self.lua.globals()[name].values()) for name in ('hashes','digests')]
        calls=self.lua.globals().status_calls
        self.setUp()
        lines=self.run_ticks(620,stride+self.CUTS)
        self.assertEqual([list(self.lua.globals()[name].values()) for name in ('hashes','digests')],state)  # only the log differs
        self.assertEqual(self.lua.globals().asked,9)                           # 120 180 ... 600: no other tick asks
        first,due=list(range(1,61)),[240,480]                                  # a hosted game writes every fourth status tick
        names={m.group(1) for m in (re.search(r'NATIVE_GATE (\w+) tick=240 ',line) for line in full) if m}
        later={name for name in names if self.ticks(lines,name)!=self.ticks(full,name)}
        self.assertIn('PATH_DETERMINISM',later)
        for name in later:                                                     # each row once a status tick, at its own distance
            self.assertEqual(self.ticks(full,name),first+due)
            self.assertEqual(self.ticks(lines,name),[t for t in first+[t+self.distance(name) for t in due] if t<=620])
        self.assertEqual(self.lua.globals().status_calls,calls-(self.distance('PATH_DETERMINISM')>20))
        self.assertEqual(self.ticks(lines,'RNG'),self.ticks(full,'RNG'))       # the ticks' other rows as ever
        self.assertTrue(all('frames=%d'%t in line for line in lines for t in self.ticks([line],'PATH_DETERMINISM')))   # made then, not kept
        # a desync: what still waits comes at once, then every status tick has its rows itself for 1,800 ticks
        self.lua.execute("for tick=621,661 do state.issued=tick;update() end;X4LAN_STATUS_ROWS('desync');for tick=662,840 do state.issued=tick;update() end")
        self.assertEqual(self.ticks(self.lines(),'PATH_DETERMINISM')[-4:],[661,720,780,840])
        self.assertFalse(any('ERROR' in line for line in self.lines()))
        self.setUp()   # the comparison's off half
        self.assertEqual(self.ticks(self.run_ticks(620,stride+self.CUTS+'cut=0;'),'PATH_DETERMINISM'),first+due)
        self.setUp()   # another stride than 60: as ever
        self.assertEqual(self.ticks(self.run_ticks(130,stride+'X4LAN_CONFIG.native_gate_status_stride=50;'+self.CUTS),'PATH_DETERMINISM'),list(range(1,51))+[100])
        self.setUp()   # a test's full log: every row on its status tick, and the gate is not asked
        lines=self.run_ticks(200,'X4LAN_CONFIG.native_gate_status_stride=60;'+self.CUTS)
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM'),first+[120,180])
        self.assertIsNone(self.lua.globals().asked)

    OWN_ROWS=('BACKGROUND','PERF_ENGINE','PERF_REST','PERF_MODULES','PERF_MORE','PERF_NEWER','PERF_LAST','PERF_NEAR','PERF_HANDS','PERF_UNLIKE',
              'PERF_LATEST','PERF_NEWEST','PERF_YOUNG','PERF_FRESH','PERF_SINCE','PERF_NOW','PERF_NEXT','PLAYER_LISTS')
    OWN="""
      heads={background='bg=on',perf='pe=on sown_mode=1',rest='pr=1',modules='pq=1',more='pm=1',newer='pw=1',last='pl=1',near='pn=1',hands='ph=1',
        unlike='pu=1',latest='pt=1',newest='px=1',young='py=1',fresh='pz=1',since='pv=1',now='pk=1',next='pj=1',lists='lists=1'}
      kinds={}
      gate.path_parallel_status=function(kind) if kind=='rows' then return cut end
        if state.issued==240 or state.issued>240 and state.issued<300 then kinds[#kinds+1]=tostring(kind) end;return heads[kind] end
    """

    def test_our_own_longest_rows_are_spread_too(self):
        """The background's and the performance rows: each asked once, on a tick of its own; no answer, no row."""
        at_once=self.run_ticks(299,self.HOSTED+self.OWN+'cut=0;')
        for name in self.OWN_ROWS: self.assertEqual(self.ticks(at_once,name),list(range(1,61))+[240],name)
        asked=sorted(self.lua.globals().kinds.values())
        order=[name for line in at_once for name in self.OWN_ROWS if 'NATIVE_GATE %s tick=240 '%name in line]
        self.assertEqual(order,list(self.OWN_ROWS))
        self.setUp()
        lines=self.run_ticks(299,self.HOSTED+self.OWN+'cut=1;')
        for name in self.OWN_ROWS: self.assertEqual(self.ticks(lines,name),list(range(1,61))+[240+self.distance(name)],name)
        self.assertEqual(sorted(self.lua.globals().kinds.values()),asked)      # as many questions as ever
        body=lambda rows,name:[line.split(' tick=')[1].split(' ',1)[1] for line in rows if 'NATIVE_GATE %s tick='%name in line][-1]
        for name in self.OWN_ROWS: self.assertEqual(body(lines,name),body(at_once,name))
        self.assertLessEqual(max(sum(self.distance(name)==d for name in self.OWN_ROWS) for d in range(60)),4)
        self.setUp()   # a gate that has no answer to two of them: no row, no error, at once and later
        for cut in ('cut=0;','cut=1;'):
            self.setUp();lines=self.run_ticks(299,self.HOSTED+self.OWN+"heads.now=nil;heads.lists='-';"+cut)
            self.assertEqual((self.ticks(lines,'PERF_NOW'),self.ticks(lines,'PLAYER_LISTS')),([],[]))
            self.assertFalse(any('ERROR' in line for line in lines))
        self.setUp()   # no sector has an owner: their rows are not there
        lines=self.run_ticks(299,self.HOSTED+self.OWN+"heads.perf='pe=on';cut=1;")
        self.assertEqual((self.ticks(lines,'PERF_REST'),self.ticks(lines,'PERF_NEXT')),([],[]))
        self.assertEqual(self.ticks(lines,'PERF_ENGINE')[-1],240+self.distance('PERF_ENGINE'))

    def test_the_status_rows_one_after_another_when_most_are_kept(self):
        """'hosted': a row made later goes to the kept statuses of its status tick; a getter that fails is a line, a stop asks none."""
        self.run_ticks(300,self.HOSTED+self.CUTS)
        at=self.distance('PATH_DETERMINISM')
        self.assertEqual(self.ticks(self.lines(),'PATH_DETERMINISM'),list(range(1,61))+[240+at][:240+at<=300])
        self.lua.execute("X4LAN_STATUS_ROWS('desync')")
        kept=self.lines()
        self.assertTrue(any('STATUS_ROWS why=desync first=120 last=300' in line for line in kept))
        self.assertEqual(self.ticks(kept,'PATH_DETERMINISM')[-3:],[120+at,180+at,300])
        self.setUp();self.run_ticks(230,self.HOSTED+self.CUTS)
        self.lua.execute("package.loadlib('gate')().path_determinism_status=function() error('gone') end")
        self.lua.execute('for tick=231,299 do state.issued=tick;update() end')
        self.assertTrue(any(re.search(r'PATH_DETERMINISM tick=%d ERROR .*gone'%(240+at),line) for line in self.lines()))
        self.assertEqual(self.lua.globals().state.active,1)
        self.setUp();self.run_ticks(121,self.HOSTED+self.CUTS)
        self.assertEqual(self.ticks(self.stop(),'PATH_DETERMINISM'),list(range(1,61)))
        self.assertTrue(any('PATH_DETERMINISM_STOP' in line for line in self.lines()))

    def test_the_rows_places_are_spread(self):
        names=set(re.findall(r"ticklog\.status\('([A-Z0-9_]+)'",SOURCE))
        self.assertGreater(len(names),150)
        places=[self.distance(name) for name in names]
        self.assertLessEqual(max(places.count(p) for p in places),len(names)//10)   # no tick has a tenth of them

    def test_the_log_key_is_checked_and_full_is_todays_log(self):
        lines=self.run_ticks(130,"X4LAN_CONFIG.native_gate_status_stride=60;X4LAN_CONFIG.native_gate_log_rows='full'")
        self.lua.execute("X4LAN_STATUS_ROWS('desync')")
        self.assertEqual(self.ticks(self.lines(),'PATH_DETERMINISM'),list(range(1,61))+[120])
        self.assertFalse(any('STATUS_ROWS' in line for line in self.lines()))
        self.setUp();self.lua.execute("X4LAN_CONFIG.native_gate_log_rows='less'")
        with self.assertRaisesRegex(Exception,'native_gate_log_rows'): self.lua.execute(SOURCE)

    def test_first_and_every_nth_tick_are_written_and_reports_are_unchanged(self):
        plain=self.run_ticks(8)
        plain_state=[list(self.lua.globals()[name].values()) for name in ('hashes','digests')]
        plain_clears=self.lua.globals().clears
        self.assertEqual(self.lua.globals().status_calls,8)
        self.setUp()
        lines=self.run_ticks(8,'X4LAN_CONFIG.native_gate_status_stride=3')
        self.assertEqual([list(self.lua.globals()[name].values()) for name in ('hashes','digests')],plain_state)
        self.assertEqual(self.lua.globals().reports,8)
        self.assertEqual(self.lua.globals().clears,plain_clears)  # trace buffers are emptied on held ticks too
        self.assertEqual(self.ticks(plain,'RNG'),list(range(1,9)))
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,6])
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM'),[1,2,3,6])
        self.assertEqual(self.lua.globals().status_calls,4)  # module statuses are built on written ticks only
        self.assertEqual([line for line in lines if 'BULLET id=' in line and not line.endswith(' tick=0')],
                         ['[X4LAN] NATIVE_GATE BULLET id=1 slot=1 tick=%d' % t for t in (1,2,3,6)])
        self.assertEqual(self.ticks(lines,'FRAME_TIMING'),list(range(1,9)))  # always written
        self.assertFalse(any('STATUS_HELD' in line or 'ERROR' in line for line in lines))
        # A stop writes the ticks held since the last written one, in order, before its STOP lines;
        # they keep their rows and RNG/INPUTS lines, the module statuses come from the STOP lines.
        lines=self.stop()
        held=next(i for i,line in enumerate(lines) if 'STATUS_HELD first=7 last=8 ticks=2 stride=3' in line)
        stop=next(i for i,line in enumerate(lines) if 'NATIVE_GATE STOP slot=p1' in line)
        self.assertEqual(self.ticks(lines[held:],'RNG'),[7,8])
        self.assertIn('[X4LAN] NATIVE_GATE BULLET id=1 slot=1 tick=8',lines[held:stop])
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM'),[1,2,3,6])
        self.assertTrue(any('PATH_DETERMINISM_STOP armed=1 frames=8' in line for line in lines[stop:]))
        self.assertLess(held,stop)
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,6,7,8])  # 4 and 5 preceded the written tick 6

    def test_path_transform_observer_receipts_survive_status_thinning(self):
        lines = self.run_ticks(5, """
          X4LAN_CONFIG.native_gate_status_stride=100
          X4LAN_CONFIG.native_gate_travel_determinism=true
          X4LAN_CONFIG.native_gate_path_transform_observe={1,5}
          local gate=package.loadlib('gate')()
          gate.travel_determinism=function() return 1 end
          gate.travel_determinism_status=function() return 'armed=1' end
          gate.path_transform_observe=function() return 1 end
          gate.path_transform_observe_status=function() return 'installed=1 compared=2 rows=2 dropped=0 failures=0' end
          gate.path_transform_observe_row=function(index)
            if index==0 then return 'tick=4 site=1' end
            if index==1 then return 'tick=5 site=2' end
            return nil
          end
        """)
        self.assertTrue(any('PATH_TRANSFORM_OBSERVE_ARMED' in line for line in lines))
        lines = self.stop()
        self.assertEqual(sum('PATH_TRANSFORM_OBSERVE_STOP' in line for line in lines), 1)
        self.assertEqual([line.split('PATH_TRANSFORM_OBSERVE_ROW ')[1] for line in lines
                          if 'PATH_TRANSFORM_OBSERVE_ROW ' in line], ['tick=4 site=1', 'tick=5 site=2'])
        self.assertNotIn("log('PATH_TRANSFORM_OBSERVE_", SOURCE)

    def test_probe_strings_replays_recorded_gate_rows_byte_for_byte(self):
        # Record the unmodified mock gate's answers, including a held tick flushed at stop.
        # Compare whole DebugError calls (including their boundaries) and every digest input.
        self.lua.execute('recorded={}')
        self.run_ticks(64, '''
          X4LAN_CONFIG.native_gate_status_stride=3
          local gate=package.loadlib('gate')()
          local old=gate.bullet
          gate.bullet=function(i)
            local value=old(i)
            if i>0 and state.issued>0 then recorded[#recorded+1]=value end
            return value
          end
        ''')
        recorded=list(self.lua.globals().recorded.values())
        self.assertEqual(len(recorded),64)
        rng=random.Random(409)
        rows=[[row]+[rng.randbytes(rng.randrange(1,1200)).hex() for _ in range(rng.randrange(2,15))]
              for row in recorded]
        baseline=None
        for mode in ('nil',"'verify'","'fast'"):
            self.setUp()
            self.lua.globals().recorded=self.lua.table_from(rows,recursive=True)
            self.run_ticks(64, '''
              X4LAN_CONFIG.native_gate_status_stride=3
              X4LAN_CONFIG.native_gate_row_detail='release'
              X4LAN_CONFIG.native_gate_probe_strings=%s
              local gate=package.loadlib('gate')()
              local old=gate.bullet
              gate.bullet=function(i)
                if state.issued==0 then return old(i) end
                local rows=recorded[state.issued]
                if i==0 then return #rows end
                return rows[i]
              end
            ''' % mode)
            self.stop()
            calls=list(self.lua.globals().logs.values())
            stats=[s for s in calls if 'NATIVE_GATE PROBE_STRINGS ' in s]
            result=([s.encode() for s in calls if s not in stats],list(self.lua.globals().hashes.values()))
            self.assertEqual(self.lua.globals().reports,64)
            self.assertGreaterEqual(len(result[1]),64)  # includes boot hashes
            self.assertIn('BULLET '+recorded[-1],'\n'.join(calls))
            if mode=='nil':
                self.assertFalse(stats)
                baseline=result
            else:
                self.assertEqual(result,baseline)
                self.assertEqual(len(stats),1)
                self.assertIn('mismatch=0',stats[0])
                self.assertRegex(stats[0],r'candidate_bytes=[1-9]\d*')
                if mode=="'verify'": self.assertRegex(stats[0],r'compared=[1-9]\d*')

    def test_probe_strings_exact_split_lazy_rows_and_receipts(self):
        # Expose the local emitter only to this test. Lazy entries can have side effects.
        source=SOURCE.replace('function ticklog.open(tick)','emitter=ticklog\nfunction ticklog.open(tick)')
        baseline=None
        for mode in ('nil',"'verify'","'fast'"):
            self.setUp()
            self.lua.execute('X4LAN_CONFIG.native_gate_probe_strings='+mode)
            self.lua.execute(source)
            self.lua.execute(r'''
              logs={};reads=0
              local prefix='[X4LAN] NATIVE_GATE '
              local function rows()
                reads=reads+1
                return {string.rep('x',6000-2*#prefix-1),'','\0utf8 \195\169','a\nb',string.rep('y',6001)}
              end
              emitter.emit({rows,'end'})
              assert(#logs[1]==6000 and reads==1)
            ''')
            calls=[s.encode() for s in self.lua.globals().logs.values()]
            if mode=='nil':
                baseline=calls
                continue
            self.assertEqual(calls,baseline)
            stats=self.lua.globals().emitter.strings
            rng=random.Random(17)
            for mask in range(32):
                parts=['PILOT_1']+[rng.randbytes(rng.randrange(128)).hex() if mask & (1<<i) else None for i in range(5)]
                self.assertEqual(stats.receipt(*parts),'|'.join(s for s in parts if s is not None))
            self.assertEqual(stats.mismatch,0)
            if stats.verify:
                self.assertEqual(stats.compared,32+len(calls))
                # Deliberately break both candidates. The old bytes must still be the ones used.
                self.lua.execute('''
                  local concat=table.concat
                  table.concat=function(t,sep,...)
                    if sep=='' or sep=='|' then return 'wrong' end
                    return concat(t,sep,...)
                  end
                  emitter.emit({'original'})
                ''')
                self.assertEqual(stats.receipt('pilot','stock'),'pilot|stock')
                self.assertEqual(list(self.lua.globals().logs.values())[-1],'[X4LAN] NATIVE_GATE original')
                self.assertEqual(stats.mismatch,2)

    def test_written_ticks_are_batched_in_bounded_calls(self):
        self.run_ticks(3,'''
          X4LAN_CONFIG.native_gate_status_stride=3
          local gate=package.loadlib('gate')()
          gate.bullet=function(i) if i==0 then return 40 end return 'id=1 slot=1 tick='..state.issued..' row='..i..' '..string.rep('f',200) end
        ''')
        calls=list(self.lua.globals().logs.values())
        self.assertEqual(sum('NATIVE_GATE RNG tick=3 ' in call for call in calls),1)
        chunk=[call for call in calls if 'tick=3 row=' in call]
        self.assertGreater(len(chunk),1)
        self.assertTrue(all(len(call)<=6100 for call in chunk))
        self.assertTrue(all(line.startswith('[X4LAN] NATIVE_GATE ') for call in chunk for line in call.split('\n')))
        self.assertEqual(sum(call.count(' row=') for call in chunk),40)
        self.assertLess(len(chunk),40)

    def test_failure_writes_the_held_ticks_and_the_failing_tick_before_the_error(self):
        lines=self.run_ticks(5,'X4LAN_CONFIG.native_gate_status_stride=3;fail_at=5')
        self.assertEqual(self.lua.globals().reports,4)
        held=next(i for i,line in enumerate(lines) if 'STATUS_HELD first=4 last=5 ticks=2 stride=3' in line)
        error=next(i for i,line in enumerate(lines) if 'NATIVE_GATE ERROR' in line)
        self.assertIn('native report rejected',lines[error])
        self.assertLess(held,error)
        self.assertEqual(self.ticks(lines[held:error],'RNG'),[4,5])
        self.assertIn('[X4LAN] NATIVE_GATE BULLET id=1 slot=1 tick=5',lines[held:error])
        self.assertTrue(any('ABORT stopped=1' in line for line in lines[error:]))

    def test_only_the_last_held_ticks_are_kept(self):
        self.run_ticks(130,'X4LAN_CONFIG.native_gate_status_stride=100')
        lines=self.stop()
        self.assertTrue(any('STATUS_HELD first=115 last=130 ticks=16 stride=100' in line for line in lines))
        self.assertEqual(self.ticks(lines,'RNG'),list(range(1,101))+list(range(115,131)))
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM'),list(range(1,101)))

    def test_world_capture_ticks_are_written_with_their_pages_in_order(self):
        lines=self.run_ticks(9,'''
          X4LAN_CONFIG.native_gate_status_stride=3;X4LAN_CONFIG.native_gate_world_hash_stride=4
          local gate=package.loadlib('gate')()
          gate.world_capture=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick end
          gate.world_banks=function() return 'tick='..state.issued end
          gate.world_page=function(n) if n==0 then return 1 end return '[X4LAN] NATIVE_GATE WORLD_OBJECT tick='..state.issued..' id=1'..string.char(10) end
          gate.world_detail=function(n) assert(n==0);return 0 end
        ''')
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,4,6,8,9])
        self.assertEqual([line.split('WORLD_HASH ')[1] for line in lines if 'WORLD_HASH ' in line],
                         ['tick=%d state=WORLD_IMPORTED_1:%d' % (t,t) for t in (1,4,8)])
        for tick in (4,8):
            kinds=[line.split('NATIVE_GATE ')[1].split()[0] for line in lines
                   if f'WORLD_BANKS tick={tick}' in line or f'WORLD_OBJECT tick={tick} ' in line or f'WORLD_HASH tick={tick} ' in line]
            self.assertEqual(kinds,['WORLD_BANKS','WORLD_OBJECT','WORLD_HASH'])
        self.assertEqual(sum('|WORLD_IMPORTED_1:' in data for data in self.lua.globals().hashes.values()),9)

    def test_status_phase_puts_the_statuses_and_the_tables_off_the_census_ticks(self):
        # Stride 6, a census every 12 ticks: the statuses at 2 past (the first six ticks, then 8, 14, 20, 26), the
        # 300-tick tables at 5 past 300, the census ticks 12 and 24 written for their rows without any status.
        lines=self.run_ticks(26,'''
          X4LAN_CONFIG.native_gate_status_stride=6;X4LAN_CONFIG.native_gate_world_hash_stride=12
          X4LAN_CONFIG.native_gate_status_phase=true
          local gate=package.loadlib('gate')()
          gate.world_capture=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick end
          gate.world_banks=function() return 'tick='..state.issued end
          gate.world_page=function(n) if n==0 then return 1 end return '[X4LAN] NATIVE_GATE WORLD_OBJECT tick='..state.issued..' id=1'..string.char(10) end
          gate.world_detail=function(n) assert(n==0);return 0 end
        ''')
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM'),[1,2,3,4,5,6,8,14,20,26])
        self.assertEqual(self.lua.globals().status_calls,10)
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,4,5,6,8,12,14,20,24,26])
        self.assertEqual([line.split('WORLD_HASH ')[1] for line in lines if 'WORLD_HASH ' in line],
                         ['tick=%d state=WORLD_IMPORTED_1:%d' % (t,t) for t in (1,12,24)])
        self.assertEqual(self.ticks(lines,'FRAME_TIMING'),list(range(1,27)))  # always written
        self.assertEqual(self.lua.globals().reports,26)
        text=SOURCE.replace(chr(13),'')
        self.assertIn("ticklog.phase=ticklog.phased and math.floor(ticklog.stride/3) or 0",text)
        self.assertIn("ticklog.slow=ticklog.phased and ticklog.stride<300 and (ticklog.phase+math.floor(ticklog.stride/2))%300 or 0",text)
        # the 300-tick tables go out at once: their tick emits no held lines
        self.assertIn("later=status and not asked and ticklog.rows_later(tick),write=status or (world~=nil and tick%world==0)}",text)
        self.assertIn("if every then ticklog.write(marker) else ticklog.slow_log(marker) end",text)

    def test_status_phase_is_a_boolean(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_status_stride=60;X4LAN_CONFIG.native_gate_status_phase='yes'")
        with self.assertRaises(Exception) as caught: self.lua.execute(SOURCE)
        self.assertIn('native_gate_status_phase must be true or false',str(caught.exception))

    def test_probe_profile_reports_sections_every_60_ticks(self):
        lines=self.run_ticks(125,'''
          X4LAN_CONFIG.native_gate_status_stride=60;X4LAN_CONFIG.native_gate_probe_profile=true
          local clock=0;package.loadlib('gate')().qpc_us=function() clock=clock+1;return clock end
        ''')
        rows=[line.split('PROBE_PROFILE ')[1] for line in lines if 'PROBE_PROFILE ' in line]
        self.assertEqual([row.split()[0] for row in rows],['tick=60','tick=120'])
        fields=dict(item.split('=') for item in rows[1].split()[1:])
        self.assertEqual(list(fields),['ticks']+[f'{name}_us' for name in ('drains','inputs','pilot','modules','sample','capture',
                         'digest','log','actor','health','orders','fleet','bodies',
                         'world_scan','world_output','record','callers','m_view','m_region','m_ids','m_trace','m_watch','m_map','m_contact','m_body',
                         'm_players','m_render','m_speech','m_period','m_grav','m_stat','m_saves','m_rng','p_rows','p_mpp','p_plots','p_death','p_tele','p_apply','p_kits','p_capture','p_native','p_predict','p_solver',
                         'p_sinp','p_ship_pose','p_ship_data','p_sconv','p_status','p_inputs','p_stock','u_apply','u_talk','u_script','u_watch','u_guard','u_gate','u_x1','u_x2','u_x3','u_x4','u_miss','p_ui','p_ships','p_fire','c_rid','c_satt','c_motion','c_nav',
                         'c_world','c_rest','d_hash','d_parts','d_propose','d_report','total')]+['max_total_us','alloc_bytes']+
                         ['alloc_'+name for name in ('drains','inputs','pilot','modules','sample','capture','digest','log')])
        self.assertEqual(fields['ticks'],'60')
        self.assertTrue(all(value.isdigit() for value in fields.values()))
        self.assertGreater(int(fields['total_us']),0)
        self.assertFalse(any('PROBE_SLOW ' in line for line in lines))   # every tick well under 4 ms
        self.setUp()
        self.assertFalse(any('PROBE_PROFILE' in line for line in self.run_ticks(61)))

    def test_probe_profile_writes_a_row_for_a_slow_tick(self):
        lines=self.run_ticks(65,'''
          X4LAN_CONFIG.native_gate_status_stride=60;X4LAN_CONFIG.native_gate_probe_profile=true
          local clock=0;local gate=package.loadlib('gate')()
          gate.qpc_us=function() clock=clock+((state.issued==50) and 2000 or 1);return clock end
        ''')
        rows=[line.split('PROBE_SLOW ')[1] for line in lines if 'PROBE_SLOW ' in line]
        self.assertEqual([row.split()[0] for row in rows],['tick=50'])
        fields=dict(item.split('=') for item in rows[0].split()[1:])
        self.assertGreater(int(fields['total_us']),4000)
        self.assertIn('drains_us',fields)
        self.assertTrue(all(value.isdigit() for value in fields.values()))
        for value in ('1',"'on'"):
            self.setUp();self.lua.execute('X4LAN_CONFIG.native_gate_probe_profile='+value)
            with self.assertRaises(LuaError):self.lua.execute(SOURCE)

    MOTION = '''
      X4LAN_CONFIG.native_gate_motion_watch={'0000000000176c95'}
      X4LAN_CONFIG.native_gate_motion_watch_orders=true
      local gate=package.loadlib('gate')();local rows,targets={},{}
      gate.motion_watch=function(id) return 1 end
      gate.motion_watch_frame=function(t)
        rows[#rows+1]='index='..#rows..' tick='..t..' saved=0000000000176c95 attention=2 model=02c4f610'
        if t%2==1 then targets[#targets+1]='index='..#targets..' tick='..t..' saved=0000000000176c95 model=02c4f610' end
        return 1
      end
      gate.motion_watch_row=function(i) return rows[i+1] end
      gate.motion_watch_status=function() return 'watched=1 rows='..#rows end
      gate.motion_watch_orders=function() return 1 end
      gate.motion_watch_order_row=function() return nil end
      gate.motion_watch_target_row=function(i) return targets[i+1] end
      gate.motion_watch_event_row=function() return nil end
      gate.motion_watch_refresh_row=function() return nil end
    '''

    def test_trace_window_ticks_are_written_with_their_drained_rows(self):
        lines=self.run_ticks(9,self.MOTION+'X4LAN_CONFIG.native_gate_status_stride=3;X4LAN_CONFIG.native_gate_trace_window={4,5}')
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,4,5,6,9])
        self.assertEqual(self.ticks(lines,'PATH_DETERMINISM'),[1,2,3,4,5,6,9])  # statuses too
        self.assertEqual(self.ticks(lines,'MOTION_WATCH index=3'),[4])
        self.assertEqual([int(line.split(' tick=')[1].split()[0]) for line in lines if 'NATIVE_GATE MOTION_WATCH ' in line],[1,2,3,4,5,6,9])
        self.assertEqual([int(line.split(' tick=')[1].split()[0]) for line in lines if 'NATIVE_GATE MOTION_TARGET ' in line],[1,3,5,9])
        self.assertEqual(self.lua.globals().reports,9)
        self.assertFalse(any('ERROR' in line for line in lines))
        # Without the window the same run holds 4 and 5 (and drops them at 6), as before.
        self.setUp()
        lines=self.run_ticks(9,self.MOTION+'X4LAN_CONFIG.native_gate_status_stride=3')
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,6,9])
        self.assertEqual([int(line.split(' tick=')[1].split()[0]) for line in lines if 'NATIVE_GATE MOTION_WATCH ' in line],[1,2,3,6,9])
        # Without a stride every tick is written; the window changes nothing.
        self.setUp()
        lines=self.run_ticks(5,self.MOTION+'X4LAN_CONFIG.native_gate_trace_window={4,5}')
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,4,5])

    def test_invalid_trace_window_fails_before_loading_or_booting(self):
        for value in ('true','4','{4}','{5,4}','{0,4}','{4.5,6}',"{'4','5'}",'{4,5,6}'):
            with self.subTest(value=value):
                self.setUp();self.lua.execute('X4LAN_CONFIG.native_gate_trace_window='+value)
                with self.assertRaises(LuaError):self.lua.execute(SOURCE)
                self.assertEqual(self.lua.globals().loads,0);self.assertEqual(self.lua.globals().boots,0)

    def test_memory_rows_every_n_ticks_with_lua_and_gate_memory(self):
        """MEMORY rows (diagnostics/mem_count.h): every native_gate_memory_rows ticks (one game minute when absent), written at
        once also on held ticks, with the UI Lua state's memory and the gate's status; none with false or an older gate."""
        extra='gate.memory_status=function() return "private=7 ws=6 heap=5 tick="..state.issued end;'
        lines=self.run_ticks(9,extra+'X4LAN_CONFIG.native_gate_memory_rows=4;X4LAN_CONFIG.native_gate_status_stride=60')
        rows=[line for line in lines if 'NATIVE_GATE MEMORY ' in line]
        self.assertEqual(self.ticks(rows,'MEMORY'),[4,8])
        self.assertRegex(rows[0],r'MEMORY tick=4 lua_kb=\d+ private=7 ws=6 heap=5 tick=4$')
        self.setUp()
        self.assertEqual(self.ticks(self.run_ticks(9,extra),'MEMORY'),[])   # absent: every 1800 ticks
        self.setUp()
        self.assertEqual(self.ticks(self.run_ticks(3,extra+'X4LAN_CONFIG.native_gate_memory_rows=false'),'MEMORY'),[])
        self.setUp()
        self.assertEqual(self.ticks(self.run_ticks(8,'X4LAN_CONFIG.native_gate_memory_rows=4'),'MEMORY'),[])   # no memory_status

    def test_stride_one_writes_every_tick_and_off_is_the_default(self):
        lines=self.run_ticks(4,'X4LAN_CONFIG.native_gate_status_stride=1')
        self.assertEqual(self.ticks(lines,'RNG'),[1,2,3,4])
        self.assertFalse(any('STATUS_HELD' in line for line in self.stop()))

    def test_invalid_stride_fails_before_loading_or_booting(self):
        for value in ('0','-1','1.5','3601','true',"'60'",'0/0','{60}'):
            with self.subTest(value=value):
                self.setUp();self.lua.execute('X4LAN_CONFIG.native_gate_status_stride='+value)
                with self.assertRaises(LuaError):self.lua.execute(SOURCE)
                self.assertEqual(self.lua.globals().loads,0);self.assertEqual(self.lua.globals().boots,0)


class NativeDigestTests(unittest.TestCase):
    """gate.sha256: the per-tick digest in the gate when it has one, checked against X4LAN_SHA256 at arm."""
    setUp = SnapshotProbeTests.setUp
    MODULES = StatusStrideTests.MODULES
    run_ticks = StatusStrideTests.run_ticks
    lines = StatusStrideTests.lines

    def test_native_digest_is_checked_at_arm_and_hashes_every_tick(self):
        digest='''
          local function sum(s) local h=7;for i=1,#s do h=(h*31+s:byte(i))%4294967296 end;return string.format('%064x',h) end
          lua_calls,native_calls=0,0
          X4LAN_SHA256.digest=function(data) lua_calls=lua_calls+1;hashes[#hashes+1]=data;return sum(data) end
          package.loadlib('gate')().sha256=function(data) native_calls=native_calls+1;return (skew or '')..sum(data) end
        '''
        lines=self.run_ticks(3,digest)
        reported=list(self.lua.globals().digests.values())
        self.assertEqual(self.lua.globals().lua_calls,2)      # the boot digest of each arm (initial and loading UI)
        self.assertEqual(self.lua.globals().native_calls,2+3) # its arm check, then every admitted tick
        self.assertEqual(len(reported),3)
        self.assertEqual(sum('LUA_RUNTIME jit=on digest=native' in line for line in lines),2)
        self.setUp();self.run_ticks(3,digest+'package.loadlib("gate")().sha256=nil')
        self.assertEqual(list(self.lua.globals().digests.values()),reported)  # the same SHA-256 either way
        self.assertTrue(any('digest=lua' in line for line in self.lua.globals().logs.values()))
        # A native digest that differs from X4LAN_SHA256 is refused before the boot.
        self.setUp();self.lua.execute(self.MODULES+digest+"skew='f'")
        self.lua.execute(SOURCE);self.lua.execute('update()')
        lines=list(self.lua.globals().logs.values())
        self.assertTrue(any('native SHA-256 differs from X4LAN_SHA256' in line for line in lines))
        self.assertEqual(self.lua.globals().boots,0);self.assertEqual(self.lua.globals().reports,0)

class SplitAttentionIssue34Tests(unittest.TestCase):
    """Issue #34 & #28: X4MP_SPLIT_ATTENTION=2 must keep nav deterministic, never mask same-sector
    desyncs, keep UI_REF_SPLIT=in_sync while unsplit, and surface mission/UI refusals when split."""
    setUp = SnapshotProbeTests.setUp

    def test_nav_octree_stays_agreed_and_nav_mesh_is_agreed_for_players_apart_under_satt_2(self):
        self.arm_navigation()
        oct_armed = dict(self.lua.globals().oct_armed.items())
        mesh_armed = dict(self.lua.globals().mesh_armed.items())
        # Agreed, not a fixed delay: 30 steps stood still at every start, with 3600 nobody landed in the first minute.
        self.assertEqual(oct_armed, {'mode': 'agreed', 'delay': 0, 'snap': 1})
        self.assertEqual(mesh_armed['mode'], 'async')
        self.assertEqual(mesh_armed['pose'], 'sim')
        self.assertEqual(mesh_armed['release'], 'apart')   # 'model' let a step stand until the slowest PC had its plan
        self.lua.execute('save_at(2, 500, 1)')
        self.assertEqual(self.lua.globals().mesh_win, 500)
        logs = list(self.lua.globals().logs.values())
        self.assertTrue(any('SPLIT_ATTENTION_NAV_LOCAL what=octree from=agreed to=agreed until the players part' in l for l in logs))
        self.assertTrue(any('INPUT_SECTION ARMED section=octree' in l for l in logs))
        self.assertTrue(any('INPUT_SECTION ARMED section=navmesh' in l for l in logs))
        self.assertTrue(any('SPLIT_ATTENTION_NAV_LOCAL what=navmesh from=async/agreed to=async/apart' in l for l in logs))

    def test_a_nav_octree_delay_set_by_hand_still_counts_under_satt_2(self):
        self.arm_navigation('X4LAN_CONFIG.native_gate_nav_octree_delay=300')
        self.assertEqual(dict(self.lua.globals().oct_armed.items()), {'mode': 'deadline', 'delay': 300, 'snap': 1})
        self.assertFalse(any('INPUT_SECTION ARMED section=octree' in l for l in self.lua.globals().logs.values()))

    def arm_navigation(self, more=''):
        self.lua.execute(MUX)
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_clients=2
          X4LAN_CONFIG.native_gate_nav_octree='agreed'
          X4LAN_CONFIG.native_gate_nav_octree_snapshot=true
          X4LAN_CONFIG.native_gate_nav_mesh='async'
          X4LAN_CONFIG.native_gate_nav_mesh_pose='sim'
          X4LAN_CONFIG.native_gate_nav_mesh_release='agreed'
          X4LAN_CONFIG.native_gate_join=true
          local gate=package.loadlib('gate')()
          gate.wire=function() return 1 end
          gate.propose=function() return 1 end
          state.wire_version=3;state.clients=2;state.inputs={'',''}
          gate.split_attention_state=function() return 2,0,1 end
          gate.nav_octree=function(mode,delay,snap) oct_armed={mode=mode,delay=delay,snap=snap};return 1 end
          gate.nav_octree_status=function() return 'mode='..tostring(oct_armed and oct_armed.mode) end
          gate.nav_octree_row=function() return nil end
          gate.nav_octree_report=function() return nil end
          gate.nav_octree_agree=function(tick) return 'OCT_1|'..tick end
          gate.nav_mesh=function(mode,model,pose,release) mesh_armed={mode=mode,model=model,pose=pose,release=release};return 1 end
          gate.nav_mesh_status=function() return 'mode='..tostring(mesh_armed and mesh_armed.mode) end
          gate.nav_mesh_row=function() return nil end
          gate.nav_mesh_frame=function() return 'NMESH_A1:ok' end
          gate.nav_mesh_window=function(t) mesh_win=t;return 1 end
          gate.nav_mesh_report=function() return nil end
          gate.nav_mesh_agree=function() return 'NMA_1' end
          gate.join_arm=true;gate.join_result=true;gate.join_load=true;gate.join_handover=true;gate.join_lua=true
          X4LAN_JOIN_CORE={provide=function() end,client=function(j)
            save_at=j.save_at
            return {sample=function() return '' end,apply=function() end}
          end}
          state.boot_phase=3;state.issued=1;is_menu=false
        '''+more)
        self.lua.execute(SOURCE)
        self.lua.execute('update()')

    def test_same_sector_satt_2_uses_full_lockstep_digest_and_in_sync_ui_ref_split(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_runtime_ids_barrier=true
          X4LAN_CONFIG.native_gate_world_hash_stride=1
          X4LAN_CONFIG.native_gate_nav_mesh='async'
          X4LAN_CONFIG.native_gate_nav_mesh_pose='sim'
          X4LAN_CONFIG.native_gate_nav_mesh_release='model'   -- no protocol 3 wire in this session: 'agreed' has nothing to ride on
          X4LAN_CONFIG.native_gate_motion_digest=true
          local gate=package.loadlib('gate')()
          satt_split=0;satt_bubbles=1;rid_word='0000000000010000';split_calls={}
          gate.split_attention_state=function() return 2,satt_split,satt_bubbles end
          gate.runtime_ids_word=function() return rid_word end
          gate.motion_digest=function(t) return 'MOTION_1:'..t end
          gate.motion_digest_status=function() return 'ok' end
          gate.nav_mesh=function() return 1 end
          gate.nav_mesh_status=function() return 'mode=async free_builds=0' end
          gate.nav_mesh_row=function() return nil end
          gate.nav_mesh_frame=function() return 'NMESH_A1:same' end
          gate.nav_mesh_window=function() return 1 end
          gate.world_capture=function(t) return 'tick='..t..' state=WORLD_IMPORTED_1:'..t end
          gate.world_banks=function() return 'ok' end
          gate.world_page=function() return 0 end
          gate.world_detail=function() return 0 end
          gate.ui_replay_split=function(st) if st then split_calls[#split_calls+1]=st end return 'apart=0 sections=0 refs=0 last=0:0:-' end
          hashed={}
          X4LAN_SHA256.digest=function(d) hashed[#hashed+1]=d;return string.format('%064x',#d) end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('update()')
        logs = list(self.lua.globals().logs.values())
        hashed = list(self.lua.globals().hashed.values())
        # Same sector (ssplit=0): full lockstep digest active, NOT SPLIT_ATTENTION_1, UI_REF_SPLIT=in_sync!
        self.assertFalse(any('SPLIT_ATTENTION_DIGEST_ACTIVE' in l for l in logs))
        self.assertTrue(any('UI_REF_SPLIT state=in_sync satt=2' in l for l in logs))
        self.assertFalse(any('UI_REF_SPLIT state=apart' in l for l in logs))
        self.assertIn('RUNTIME_IDS_1|0000000000010000', hashed[-1])
        self.assertIn('MOTION_1:1', hashed[-1])
        self.assertIn('NMESH_A1:same', hashed[-1])
        self.assertIn('WORLD_IMPORTED_1:1', hashed[-1])
        self.assertNotIn('SPLIT_ATTENTION_1', hashed[-1])
        # Genuine cross-sector split (ssplit=1): activates SPLIT_ATTENTION_1 and transitions UI_REF_SPLIT to apart.
        self.lua.execute('satt_split=1;satt_bubbles=2;state.issued=2;update()')
        logs = list(self.lua.globals().logs.values())
        hashed = list(self.lua.globals().hashed.values())
        self.assertTrue(any('SPLIT_ATTENTION_DIGEST_ACTIVE tick=2 split=1 bubbles=2' in l for l in logs))
        self.assertTrue(any('UI_REF_SPLIT state=apart satt=2' in l for l in logs))
        self.assertTrue(hashed[-1].startswith('SPLIT_ATTENTION_1|'))

    def test_the_row_of_the_first_parting_is_written_on_a_step_whose_rows_are_held(self):
        """24 Dec: five games whose players parted at step 268 did not say so. The step's rows are held and dropped unless it
        is a status step, and every reader took these games for games with the players together."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_status_stride=1
          satt_split=0
          package.loadlib('gate')().split_attention_state=function() return 2,satt_split,satt_split+1 end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        source = SOURCE.replace('local status=asked or ticklog.due(tick,ticklog.stride)', 'local status=tick==1')
        self.assertNotEqual(source, SOURCE)
        self.lua.execute(source)
        self.lua.execute('update()')
        self.lua.execute('satt_split=1;state.issued=2;update()')
        logs = list(self.lua.globals().logs.values())
        self.assertFalse(any('NATIVE_GATE RNG tick=2 ' in l for l in logs))
        self.assertEqual(sum('SPLIT_ATTENTION_DIGEST_ACTIVE tick=2 split=1 bubbles=2' in l for l in logs), 1)

    def test_split_digest_holds_the_calls_every_pc_was_given_not_what_x4_answered(self):
        """A menu call on a thing one PC alone has (an offer, a person, a crate) is done there and 'gone' on the others: that
        parted the check for one step and ended a session (24 Dec, step 1,698: an offer accepted). Which calls came is
        the same on every PC and stays in."""
        self.lua.execute(SnapshotProbeTests.PILOT_PREREQUISITES + '''
          X4LAN_CONFIG.native_gate_pilot_source='script'
          X4LAN_CONFIG.native_gate_pilot_window={30,600}
          local gate=package.loadlib('gate')()
          gate.pilot_inputs=function() return 1 end
          gate.split_attention_state=function() return 2,1,2 end
          ui_res='aaaa1111';mis_offers=5;money=1000000;soft_tgt='1001';ui_calls='1:deadbeef'
          gate.pilot_inputs_frame=function()
            return 'PILOT_1|PUIREP_1:'..state.issued..':'..ui_calls..':'..ui_res..'|0/'..soft_tgt..'|UIMIS_1:o'..mis_offers..'/c1.0|UITRADE_1:'..money
          end
          gate.pilot_inputs_status=function() return 'ok' end
          hashed={}
          X4LAN_SHA256.digest=function(d) hashed[#hashed+1]=d;return string.format('%064x',#d) end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('update()')
        # Per-bubble soft target after '|' in PUIREP_1 is excluded from the split digest (no false positive).
        self.lua.execute('soft_tgt="9999";state.issued=2;update()')
        h_tgt = list(self.lua.globals().hashed.values())[-1]
        self.assertNotIn('9999', h_tgt)
        self.assertIn('PUIREP_1:2:1:deadbeef;', h_tgt)
        self.assertIn(';UITRADE_1:;', h_tgt)
        # Applied here, 'gone' there: the results differ, the check does not.
        self.lua.execute('state.issued=3;update()')
        applied = list(self.lua.globals().hashed.values())[-1]
        self.lua.execute('ui_res="bbbb2222";mis_offers=4;state.issued=4;update()')
        gone = list(self.lua.globals().hashed.values())[-1]
        self.assertIn('PUIREP_1:4:1:deadbeef;', gone)
        self.assertEqual(applied.replace('PUIREP_1:3:', 'PUIREP_1:4:'), gone)
        # Another call on one PC than on the other still parts it.
        self.lua.execute('ui_calls="1:0badcafe";state.issued=5;update()')
        self.assertIn('PUIREP_1:5:1:0badcafe;', list(self.lua.globals().hashed.values())[-1])

    def test_split_digest_lets_a_reward_be_paid_on_one_pc_first(self):
        """Sector loading on, players apart: 30,000 credits for a defended station stood on one PC only (24 Dec, step 16,918)
        and ended the session. The balances are not compared then; the players' ships' trade settings behind them are."""
        self.lua.execute(SnapshotProbeTests.PILOT_PREREQUISITES + '''
          X4LAN_CONFIG.native_gate_pilot_source='script'
          X4LAN_CONFIG.native_gate_pilot_window={30,600}
          local gate=package.loadlib('gate')()
          split=1
          gate.pilot_inputs=function() return 1 end
          gate.split_attention_state=function() return 2,split,2 end
          trade='2656824500,436851900;0;0'
          gate.pilot_inputs_frame=function()
            return 'PILOT_1|PUIREP_1:1:1:deadbeef:aaaa1111|0/1001|UIMIS_1:o9/c1.0|UITRADE_1:'..trade..'|UIFAC_1:b1.1'
          end
          gate.pilot_inputs_status=function() return 'ok' end
          hashed={}
          X4LAN_SHA256.digest=function(d) hashed[#hashed+1]=d;return string.format('%064x',#d) end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        texts = []
        for step, trade in enumerate(('2656824500,436851900;0;0', '2659824500,436851900;0;0', '-5,n;0;0',
                                      '2656824500,436851900;0;1'), 1):
            self.lua.execute(f'trade="{trade}";state.issued={step};update()')
            texts.append(list(self.lua.globals().hashed.values())[-1])
        self.assertTrue(all(text.startswith('SPLIT_ATTENTION_1|') for text in texts))
        self.assertEqual(texts[0], texts[1])
        self.assertEqual(texts[0], texts[2])
        self.assertIn('UITRADE_1:;0;0', texts[0])
        self.assertNotEqual(texts[0], texts[3])

    def test_split_digest_lets_somebody_speak_to_one_player_only(self):
        """Sector loading on, players apart: the offers and X4's one conversation are what each
        PC's own player has around it. Somebody spoke to player 1 for 76 steps (24 Dec, step 14,836: state 3 on PC 1, 1 on
        PC 2) and the session ended. Together, before the first split, a conversation on one PC still parts the check."""
        self.lua.execute(SnapshotProbeTests.PILOT_PREREQUISITES + '''
          X4LAN_CONFIG.native_gate_pilot_source='script'
          X4LAN_CONFIG.native_gate_pilot_window={30,600}
          local gate=package.loadlib('gate')()
          gate.pilot_inputs=function() return 1 end
          split=0
          gate.split_attention_state=function() return 2,split,2 end
          mis_receipt='UIMIS_1:o99/c1.0'
          gate.pilot_inputs_frame=function()
            return 'PILOT_1|PUIREP_1:1:1:deadbeef:aaaa1111|0/1001|'..mis_receipt..'|UITRADE_1:1000000'
          end
          gate.pilot_inputs_status=function() return 'ok' end
          hashed={};digests={}
          X4LAN_SHA256.digest=function(d)
            hashed[#hashed+1]=d
            local h=0
            for i=1,#d do h=(h*131+d:byte(i))%4294967296 end
            local out=string.format('%064x',h)
            digests[#digests+1]=out
            return out
          end
          state.boot_phase=3;state.issued=1;is_menu=false
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('mis_receipt="UIMIS_1:o99/c3.1";state.issued=1;update()')
        self.assertIn('UIMIS_1:o99/c3.1', list(self.lua.globals().hashed.values())[-1])
        self.lua.execute('split=1')
        for step, own in enumerate(('o99/c1.0', 'o92/c1.0', 'o99/c3.1', 'o99/c4.1'), 2):
            self.lua.execute(f'mis_receipt="UIMIS_1:{own}";state.issued={step};update()')
        hashed = list(self.lua.globals().hashed.values())[-4:]
        self.assertTrue(all(text.startswith('SPLIT_ATTENTION_1|') for text in hashed))
        self.assertEqual(hashed, hashed[:1] * 4)
        self.assertEqual(len(set(list(self.lua.globals().digests.values())[-4:])), 1)


class TraceRowsTests(unittest.TestCase):
    def test_trace_rows_are_written_at_once_not_held_by_the_status_stride(self):
        # s2-victim6: 3116 NPC actions recorded, none in the log (held with ticks the stride does not print).
        body = SOURCE.split('local function drain_interrupts()', 1)[1].split('local function drain_damage()', 1)[0]
        self.assertNotIn(" log('", body)
        for name in ('NPC_ACTION', 'NPC_TRIGGER', 'NPC_CAUSE', 'NPC_PROVENANCE', 'NPC_EXEC', 'NPC_SPEAK', 'NESTED_ACTION', 'INTERRUPT '):
            self.assertIn("ticklog.write('" + name, body)


class MixedPlatformFpRedirectTests(unittest.TestCase):
    """Cross-OS Windows <-> Native Linux fp_redirect exports and probe arming/stop handling."""
    setUp = SnapshotProbeTests.setUp
    MODULES = StatusStrideTests.MODULES
    run_ticks = StatusStrideTests.run_ticks
    lines = StatusStrideTests.lines

    def test_windows_gate_exports_all_fp_redirect_methods(self):
        root = Path(__file__).resolve().parents[1]
        gate_c = (root / 'src/native/engine/core/gate.c').read_text(encoding='utf-8')
        methods_h = (root / 'src/native/engine/core/gate/methods.h').read_text(encoding='utf-8')
        methods_rs = (root / 'src/native/rust/engine/core/gate/luaopen/methods.rs').read_text(encoding='utf-8')
        self.assertIn('#include "determinism/float/fp_redirect_win.h"', gate_c)
        self.assertIn('#include "determinism/float/lua/fp_redirect_lua.h"', gate_c)
        for name in ('fp_redirect', 'fp_redirect_watch', 'fp_redirect_status', 'fp_redirect_row',
                     'fp_redirect_solver', 'fp_redirect_drones',
                     'fp_attack', 'fp_attack_watch', 'fp_attack_status', 'fp_attack_row'):
            self.assertIn(f'METHOD({name});', methods_h)
            self.assertIn(f'c"{name}"', methods_rs)

    def test_mixed_platform_fp_redirect_arms_drains_and_stops_cleanly(self):
        extra = '''
          X4LAN_CONFIG.native_gate_fp_redirect='redirect'
          X4LAN_CONFIG.native_gate_fp_redirect_ticks=3
          X4LAN_CONFIG.native_gate_fp_redirect_solver='redirect'
          X4LAN_CONFIG.native_gate_fp_redirect_drones='redirect'
          local gate=package.loadlib('gate')()
          fp_calls={}
          gate.fp_redirect=function(mode,ticks) fp_calls.main=mode..':'..ticks; return 1 end
          gate.fp_redirect_watch=function(id) return 1 end
          gate.fp_redirect_solver=function(mode) fp_calls.solver=mode; return 1 end
          gate.fp_redirect_drones=function(mode) fp_calls.drones=mode; return 1 end
          gate.fp_redirect_status=function() return 'mode=redirect armed=1' end
          gate.fp_redirect_row=function(i) return i==0 and 'tick=1 diff=0' or nil end
        '''
        lines = self.run_ticks(2, extra)
        self.assertEqual(self.lua.globals().fp_calls.main, 'redirect:3')
        self.assertEqual(self.lua.globals().fp_calls.solver, 'redirect')
        self.assertEqual(self.lua.globals().fp_calls.drones, 'redirect')
        self.assertTrue(any('FP_REDIRECT_ARMED mode=redirect watched=0 ticks=3' in l for l in lines))
        self.assertTrue(any('FP_REDIRECT_SOLVER_ARMED mode=redirect' in l for l in lines))
        self.assertTrue(any('FP_REDIRECT_DRONES_ARMED mode=redirect' in l for l in lines))
        self.assertTrue(any('FP_REDIRECT_ROW tick=1 diff=0' in l for l in lines))
        # Also verify stop cleanup logs FP_REDIRECT_STOP without error
        self.lua.execute('state.active=0;state.reason=1;' + STOP_FIELDS + 'update()')
        all_logs = list(self.lua.globals().logs.values())
        self.assertTrue(any('FP_REDIRECT_STOP mode=redirect armed=1' in l for l in all_logs))
        self.assertFalse(any('STOP_ROW_FAILED' in l for l in all_logs))

    def test_missing_fp_redirect_export_does_not_cascade_stop_row_failed(self):
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_fp_redirect='redirect'
          X4LAN_CONFIG.native_gate_fp_redirect_ticks=3
          state.boot_phase=0;is_menu=true
        ''')
        self.lua.execute(SOURCE)
        self.lua.execute('update()')
        all_logs = list(self.lua.globals().logs.values())
        self.assertTrue(any('fp redirect refused' in l for l in all_logs))
        self.assertFalse(any('STOP_ROW_FAILED' in l for l in all_logs))


if __name__ == '__main__':
    unittest.main()
