"""The probe's milestone saves and a continued session's restore (native_gate_milestones, native_gate_continue;
tools/dev/native_gate_probe.lua). Synthetic: LuaJIT with a stand-in gate, X4 and MD events; no X4."""
from pathlib import Path
import re
import sys
import unittest

from lupa.luajit21 import LuaRuntime, LuaError

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
from lockstep.launcher import rejoin  # noqa: E402

SOURCE = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_probe.lua').read_text()
DONE = "|1234|" + 'ab' * 32 + "|2500|-"
MUX = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_inputs_core.lua').read_text()
# The probe's hex_number (its main chunk), for the slices of the probe run alone below.
HEX_NUMBER = SOURCE[SOURCE.index('local HEX_HALF_DIGITS'):SOURCE.index("if not pcall(ffi.typeof,'UIPosRot')")]


# The probe's own asks go out as a click of the UI replay, which needs a session: here a click runs at once.
CLICK = 'function M.raise(params,from)\n  local S=pilot_view.ui_replay\n'
assert SOURCE.count(CLICK) == 1
CLICKS = SOURCE.replace(CLICK, CLICK.replace('pilot_view.ui_replay', 'pilot_view.ui_replay or {click=function(run) return true,run() end}'))


class MilestoneProbeTests(unittest.TestCase):
    def setUp(self):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute('''
          X4LAN_CONFIG={native_gate_defaults=false,native_gate_test=true,test_profile='45841',slot='p1',
            native_gate_hash='clock',native_gate_snapshot_sha=string.rep('a',64),
            port=12345,token=string.rep('c',32)}
          X4LAN_SHA256={digest=function() return string.rep('b',64) end}
          logs={};loads=0;reports=0;boots=0;is_menu=true;game_time=7
          state={active=1,boot_phase=0,issued=0,report_tick=0,rng='0'}
          local gate={boot=function() boots=boots+1;return 0 end,
            poll=function() return state end,
            load_requested=function() state.boot_phase=1;return 1 end,
            report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end,
            stop=function() state.active=0;return 1 end}
          package.loadlib=function(path) assert(not path:find('fixedtick'));return function() return gate end end
          local ffi={cdef=function() end,typeof=function() return true end,string=function(s) return s end,
            C={GetSaveFolderPath=function() return 'fake/45841/save' end,
              GetCurrentGameTime=function() return game_time end,IsStartmenu=function() return is_menu end,
              ReloadSaveList=function() end,IsSaveListLoadingComplete=function() return true end}}
          require=function(name) assert(name=='ffi');return ffi end
          DebugError=function(s) logs[#logs+1]=s end
          events={};RegisterEvent=function(name,callback) events[name]=callback end
          SetScript=function(name,fn) update=fn end
          GetSaveList=function() return {{filename='save_009'}} end
          LoadGame=function(slot) assert(slot=='save_009');loads=loads+1 end
          ConvertIDTo64Bit=function(v) return v end
          ConvertStringToLuaID=function(text) return 'ID:'..text end
          -- the stand-in gate's milestone side
          calls={};save_text='idle|0|0|-|0|-';walking={};claims={};scopes={}
          gate.save_arm=function(tick,folder,drop) calls[#calls+1]=table.concat({tick,folder,drop},',');save_text='armed|'..tick..'|0|-|0|-';return 1 end
          gate.save_result=function() return save_text end
          gate.pilot_ship=function(k) return 1000+k,string.format('%016x',k) end
          gate.ui_inventory_player=function(k) return tostring(500+k) end
          gate.pilot_foot_walking=function(k) return walking[k] and 1 or 0 end
          gate.mpp_scope=function(k) scopes[#scopes+1]=k;return 1 end
          gate.mpp_unscope=function(k) return 1 end
          gate.mpp_claim=function(k,id) claims[#claims+1]=k..':'..id;return 1 end
          gate.mpp_status=function() return 'armed=1 owners=3 hash=00000000000000aa claims=3 gone=0' end
          gate.mpp_state=function() return mpp_state_text end   -- the gate's table line: claims | slots 2..N's active missions
          stand_in=gate   -- tests add to it
          inventory={software_scannerobjectmk3={amount=1},weapon_gen_spacesuit_repairlaser_01_mk1={amount=1}}
          GetPlayerInventory=function() return inventory end
          added={};AddInventory=function(_,ware,n) added[#added+1]=ware..'='..n;inventory[ware]={amount=n} end
        ''')

    def start(self, owners=False):
        self.lua.execute(SOURCE)
        self.lua.execute('update();update();update()')
        self.lua.execute('state.boot_phase=3;state.issued=1;is_menu=false;X4LAN_RESYNC_UI=nil')   # (a game's UI state is a new one)
        self.lua.execute(CLICKS)
        if owners:   # from the first step on: the step's own part of them runs, too (ticklog.sector_owner)
            self.owners()
        self.lua.execute('update()')

    def to(self, tick):
        """Every tick up to this one, each with its game time (60 Hz: the probe's default tick rate)."""
        self.lua.execute(f'for t=state.issued+1,{tick} do state.issued=t;game_time=7+(t-1)/60;update() end')

    def rows(self, text):
        return [line for line in self.lua.globals().logs.values() if text in line]

    def test_a_milestone_saves_at_a_tick_from_its_game_time_and_says_so(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2},{'terran_cadet',2,2}}}")
        # slot 2's active mission is the gate's (0xc = 12): the second of the list, a plot mission
        self.lua.execute("mpp_state_text='v2|2:5|2:c';GetNumMissions=function() return 2 end;"
                         "GetMissionDetails=function(i) return 10+i,'m','',0,'',({'upkeep','plot'})[i] end")
        self.start()
        self.assertTrue(self.rows('MILESTONE_CLOCK first=1 time=7 hz=60 save=true'))
        # MD: the chapter is over at game time 10; the probe hears it at tick 300 (any tick before T-25 gives the same T)
        self.to(300)
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        self.to(301)
        self.assertTrue(self.rows('MILESTONE reached name=terran_cadet-M1-slot2 age=10 due=481 save=541 at=301'), self.rows('MILESTONE'))
        self.to(515)
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.to(516)   # T-25: the slots, the owners, the arming
        self.assertEqual(list(self.lua.globals().calls.values()), ['541,fake/45841/save,0'])
        slot2 = self.rows('SAVE_SLOT name=terran_cadet-M1-slot2 tick=541 slot=2')
        self.assertEqual(len(slot2), 1)
        self.assertIn('player=502 ship=1002 walking=0 inventory=software_scannerobjectmk3:1,weapon_gen_spacesuit_repairlaser_01_mk1:1', slot2[0])
        self.assertIn(' active=2:plot chat=- post=- aboard=- at=516', slot2[0])   # chat: no chat in this probe (no name to keep)
        self.assertTrue(self.rows('SAVE_SLOT name=terran_cadet-M1-slot2 tick=541 slot=1 player=501 ship=1001 walking=0 inventory=- '))
        self.assertTrue(self.rows('SAVE_SLOT name=terran_cadet-M1-slot2 tick=541 slot=1')[0].endswith('active=- chat=- post=- aboard=- at=516'))
        self.assertTrue(self.rows('SAVE_OWNERS name=terran_cadet-M1-slot2 tick=541 kept=unavailable'))   # no UI replay here
        self.assertTrue(self.rows('MILESTONE_SAVE armed name=terran_cadet-M1-slot2 tick=541 at=516'))
        self.to(541)
        self.lua.execute(f"save_text='done|541{DONE}'")
        self.to(542)
        self.assertTrue(self.rows('MILESTONE_SAVE saved name=terran_cadet-M1-slot2 tick=541 file=mpsave/s541.xml.gz bytes=1234 sha256=' + 'ab' * 32 +
                                  ' ms=2500 at=542'))
        self.assertFalse(self.rows('ERROR'))

    def test_a_player_in_the_spacesuit_has_the_ship_they_left_in_their_row(self):
        # 27 Dec: X4's save does not say it for a slot 2..N, so no player 2 had a way home behind a load
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}};"
                         "stand_in.pilot_death_home=function(k) assert(k>=2);return 249361 end")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        self.to(516)
        self.assertTrue(self.rows('SAVE_SLOT name=terran_cadet-M1-slot2 tick=541 slot=2')[0].endswith(' aboard=- left=249361 at=516'))
        self.assertTrue(self.rows('SAVE_SLOT name=terran_cadet-M1-slot2 tick=541 slot=1')[0].endswith(' aboard=- at=516'))

    def test_an_inventory_read_that_gives_nothing_is_an_error_not_none(self):
        # an outside reading, 16 Dec: a read that gave no table was written 'none' (empty) and Continue gave nothing back
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}}")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        self.lua.execute('GetPlayerInventory=function() return nil end')
        self.to(516)
        slot2 = self.rows('SAVE_SLOT name=terran_cadet-M1-slot2 tick=541 slot=2')
        self.assertEqual(len(slot2), 1)
        self.assertIn(' inventory=error ', slot2[0])

    def test_the_inventories_are_read_again_right_after_the_save(self):
        # an outside reading, 16 Dec: the rows are read at T-25; what changed before the save's step must reach the sidecar
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}}")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        self.to(516)
        self.assertIn(' inventory=software_scannerobjectmk3:1,weapon_gen_spacesuit_repairlaser_01_mk1:1 ',
                      self.rows('SAVE_SLOT name=terran_cadet-M1-slot2 tick=541 slot=2')[0])
        self.lua.execute('inventory.software_scannerobjectmk3=nil')   # spent at step 530, before the save
        self.to(541)
        self.lua.execute(f"save_text='done|541{DONE}'")
        self.to(542)
        lines = list(self.lua.globals().logs.values())
        after = [i for i, x in enumerate(lines) if 'SAVE_SLOT_AFTER name=terran_cadet-M1-slot2 tick=541 slot=2 '
                 'inventory=weapon_gen_spacesuit_repairlaser_01_mk1:1 throttle=- at=542' in x]
        saved = [i for i, x in enumerate(lines) if 'MILESTONE_SAVE saved name=terran_cadet-M1-slot2 tick=541' in x]
        self.assertEqual(len(after), 1, self.rows('SAVE_SLOT_AFTER'))
        self.assertLess(after[0], saved[0])   # before the save's row: the collector has it when it writes the sidecar
        self.assertFalse(self.rows('SAVE_SLOT_AFTER name=terran_cadet-M1-slot2 tick=541 slot=1'))   # slot 1: the save itself

    def test_a_refused_save_is_tried_again_and_a_walking_player_1_postpones_it(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,1}}}")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        self.to(2)
        self.lua.execute('walking[1]=true')
        self.to(516)
        self.assertTrue(self.rows('MILESTONE_SAVE postponed name=terran_cadet-M1-slot1 tick=541 why=walking slots=1 retry=841 walks=1 at=516'))
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.lua.execute('walking[1]=false')
        self.to(816)
        self.assertEqual(list(self.lua.globals().calls.values()), ['841,fake/45841/save,0'])
        self.lua.execute("save_text='failed|841|0|-|0|is_saving_possible'")
        self.to(842)   # X4 refused it (a call of the simulation): 300 ticks on
        self.assertTrue(self.rows('ERROR MILESTONE_SAVE_FAILED name=terran_cadet-M1-slot1 tick=841 state=failed why=is_saving_possible retry=1141 tries=1 at=842'))
        self.to(1116)
        self.assertEqual(list(self.lua.globals().calls.values())[-1], '1141,fake/45841/save,0')

    def _two_clients(self):
        """The probe with the input wire of two clients: the 'save' section's reports are the test's to apply."""
        self.lua.execute('''
          X4LAN_CONFIG.native_gate_clients=2;X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,1}}}
          stand_in.wire=function(version,clients) return (version==3 and clients==2) and 1 or 0 end
          blobs={};stand_in.propose=function(tick,blob) if blob~='' then blobs[#blobs+1]=blob end return 1 end
          stand_in.save_arm=function(tick) calls[#calls+1]=tick;save_text=made_here and 'done|'..tick..'|1234|'..string.rep('ab',32)..'|2500|-'
            or 'failed|'..tick..'|0|-|0|is_saving_possible_9';return 1 end
          providers={};X4LAN_JOIN_CORE={provide=function(name,save,restore) providers[name]={save=save,restore=restore} end}
        ''')
        self.lua.execute(MUX);self.lua.execute(SOURCE)
        self.lua.execute("save=X4LAN_NATIVE_INPUTS.sections.save.adapter")
        self.lua.execute('update();update();update()')
        self.lua.execute("state.boot_phase=3;state.issued=1;is_menu=false;state.wire_version=3;state.clients=2;state.inputs={'',''};update()")

    def test_a_refused_milestone_save_is_tried_again_by_every_client_or_by_none(self):
        # 26 Dec: the client X4 refused moved its save on alone and prepared it in the world alone. The reports decide,
        # which every client applies at one tick: 0xfe...... refused, 0xfd000000 made.
        def report(tick, number):
            return '01' + tick.to_bytes(4, 'little').hex() + number.to_bytes(4, 'little').hex()
        refused, made = report(541, 0xfe000009), report(541, 0xfd000000)
        for reports, want in (((refused, made), [541]), ((made, refused), [541]), ((refused, refused), [541, 841]), (('', ''), [541])):
            states = []
            for made_here in ('true', 'false'):
                self.setUp()
                self.lua.execute(f'made_here={made_here}')
                self._two_clients()
                self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
                self.to(545)
                self.assertEqual(list(self.lua.globals().blobs.values()), ['4d01' + '5609' + (made if made_here == 'true' else refused)])
                self.lua.execute(f"save.apply(545,{{'{reports[0]}','{reports[1]}'}},2,1)")
                states.append(self.lua.eval('providers.saves_due.save()').split('|')[2:4])
                self.to(1100)
                self.assertEqual(list(self.lua.globals().calls.values()), want, (reports, made_here))
                self.assertFalse(self.rows('GAVE_UP'))
            # what a joiner would get is the same from either client, but for the client's own 'failed' mark
            for state in states:
                state[1] = re.sub(r':[01](:\d+:[01])$', r':x\1', state[1])
            self.assertEqual(states[0], states[1], reports)
            self.assertEqual(states[0][0], '541' if made in reports else '-', reports)
        self.assertEqual(states[0][1], 'milestone:terran_cadet-M1-slot1:-:1:541:0:0:20:1:0:x:0:1')   # its reports are due

    def test_the_person_whose_own_pc_alone_could_not_save_is_told(self):
        self.lua.execute('made_here=false;said={}')
        self._two_clients()
        self.lua.execute("X4LAN_CHAT={urgent=function(key,text) said[#said+1]=key..'|'..text end,notice=function() end}")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|save|mine');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(400)
        T = list(self.lua.globals().calls.values())[0]
        number = lambda n: '01' + T.to_bytes(4, 'little').hex() + n.to_bytes(4, 'little').hex()
        self.lua.execute(f"save.apply(400,{{'{number(0xfe000009)}','{number(0xfd000000)}'}},2,1)")
        self.to(1000)
        self.assertEqual(len(self.lua.globals().calls), 1)
        self.assertTrue(self.rows(f'SAVE_AGAIN name=mine tick={T} to={T + 300} for=refused slot=1 why=is_saving_possible_9 tries=1 at=400'))
        self.assertTrue(self.rows(f'SAVE_AGAIN name=mine tick={T} to=0 for=made slot=2 why=- tries=1 at=400'))
        self.assertTrue(self.rows("Your PC could not save the game (a cutscene or a menu's 3D view was open)."))
        self.assertFalse([line for line in self.rows('Your PC could not save') if 'is_saving_possible' in line])

    def test_a_save_x4_keeps_refusing_has_one_error_row_and_one_when_it_gives_up(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',3,2}}}")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        for i in range(91):   # every try refused (the overnight run, 25 Nov): X4 answers each armed save so
            T = 541 + 300 * i
            self.to(T)
            self.lua.execute(f"save_text='failed|{T}|0|-|0|is_saving_possible'")
            self.to(T + 1)
        self.to(541 + 300 * 92)
        self.assertEqual(len(self.rows('ERROR MILESTONE_SAVE_FAILED')), 1)
        self.assertTrue(self.rows('ERROR MILESTONE_SAVE_FAILED name=terran_cadet-M3-slot2 tick=541 state=failed why=is_saving_possible retry=841 tries=1'))
        self.assertEqual(len(self.rows('NATIVE_GATE WARN MILESTONE_SAVE_RETRY')), 89)
        self.assertTrue(self.rows('WARN MILESTONE_SAVE_RETRY name=terran_cadet-M3-slot2 tick=841 state=failed why=is_saving_possible retry=1141 tries=2'))
        gave_up = self.rows('ERROR MILESTONE_SAVE_GAVE_UP')
        self.assertEqual(len(gave_up), 1)
        self.assertIn('name=terran_cadet-M3-slot2 tick=27541 state=failed why=is_saving_possible retry=0 tries=90', gave_up[0])
        self.assertEqual(len(self.lua.globals().calls), 91)   # the first try and 90 more, then no more

    def test_a_periodic_save_near_a_milestone_save_is_left_out(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}};"
                         "X4LAN_CONFIG.native_gate_save_every=300")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")   # T=541: the periodic 600 is 59 ticks away
        self.to(299)
        self.lua.execute(f"save_text='done|300{DONE}'")
        self.to(541)
        self.lua.execute(f"save_text='done|541{DONE}'")
        self.to(899)
        self.assertEqual([c.split(',')[0] for c in self.lua.globals().calls.values()], ['300', '541', '900'])
        self.assertTrue(self.rows('PERIODIC_SAVE skipped tick=600 for=milestone at=570'))
        self.assertEqual(len(self.rows('PERIODIC_SAVE skipped')), 1)

    def test_without_saves_the_rows_stay_and_a_late_one_is_said(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=false,watch={{'terran_cadet',1,2}}}")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        self.to(600)
        self.assertTrue(self.rows('MILESTONE reached name=terran_cadet-M1-slot2 age=10 due=481 save=off'))
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}}")
        self.start()
        self.to(530)
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")   # T-25 = 516 has gone by: no client could agree now
        self.to(531)
        self.assertTrue(self.rows('ERROR MILESTONE_LATE name=terran_cadet-M1-slot2 due=481 tick=541 at=531'))
        self.assertEqual(list(self.lua.globals().calls.values()), [])

    def test_a_periodic_save_is_prepared_as_a_milestone_save(self):
        """Every periodic save of a session gets the slots' rows and the owner snapshot when it arms (x4ls continue --save)."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300")
        self.start()
        self.to(270)
        self.assertEqual(list(self.lua.globals().calls.values()), ['300,fake/45841/save,0'])
        self.assertEqual(len(self.rows('SAVE_SLOT name=periodic-t300 tick=300 slot=')), 2)
        self.assertTrue(self.rows('SAVE_OWNERS name=periodic-t300 tick=300 kept=unavailable at=270'))
        self.to(271)
        self.assertEqual(len(self.rows('SAVE_SLOT name=periodic-t300')), 2)   # once per save

    def player_session(self, save='true', owners=False):
        self.lua.execute(f"X4LAN_CONFIG.native_gate_milestones={{save={save},watch={{}}}};X4LAN_CONFIG.native_gate_ui_lua='block';"
                         "X4LAN_CONFIG.native_gate_ui_lua_names={'SaveGame','LoadGame'};X4LAN_CONFIG.slot='p2'")
        self.lua.execute("""
          raised={};native_saves=0;notices={}
          SaveGame=function() native_saves=native_saves+1 end
          LoadGame=function() native_loads=(native_loads or 0)+1 end
          AddUITriggeredEvent=function(screen,control,param) raised[#raised+1]=screen..'/'..control..'/'..param.slot..'/'..param.file..'/'..param.name end
          local gate=package.loadlib('gate')()
          gate.ui_replay_local=function() return 1 end
          -- the Lua guard arms with the world hash's per-tick step (a play session has one)
          X4LAN_CONFIG.native_gate_world_hash_stride=100000
          gate.world_capture=function(tick) return 'tick='..tick..' state=WORLD_IMPORTED_1:'..tick end
          gate.world_banks=function() return 'test' end
          gate.world_page=function() return 0 end
          gate.world_detail=function() return 0 end
        """)
        self.start(owners)
        # the info line (after the load: a defaults table there would be the defaults module's)
        self.lua.execute("X4LAN_NATIVE_GATE_DEFAULTS={pending={},notice=function(text) notices[#notices+1]=text end}")

    def test_a_raw_persons_save_is_armed_raw_and_named_as_the_gate_wrote_it(self):
        """native_gate_save_raw: the person's save is armed with X4's compression off (save_arm's fourth argument 1) and
        its PLAYER_SAVE row names the gate's file, s<T>.xml (synthetic: a stand-in gate)."""
        self.player_session()
        self.lua.execute("""X4LAN_CONFIG.native_gate_save_raw=true;local gate=package.loadlib('gate')()
          gate.save_arm=function(tick,folder,drop,raw) calls[#calls+1]=table.concat({tick,folder,drop,raw},',');save_text='armed|'..tick..'|0|-|0|-';return 1 end
          gate.save_file=function() return 'mpsave/s361.xml' end""")
        self.to(100)
        self.lua.execute("SaveGame('save_003','My save #3')")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|save_003|My_save__3');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.assertEqual(list(self.lua.globals().calls.values()), ['361,fake/45841/save,0,1'])
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=My_save__3-t361 tick=361 file=mpsave/s361.xml bytes=1234 sha256=' + 'ab' * 32))

    def test_a_persons_save_row_waits_for_the_hash_on_the_gates_thread(self):
        """A gate that hashes the file on a job thread: the arming says 'saved' at T+1 and the save leaves the queue there
        (the same tick on every client); the PLAYER_SAVE row, the notice and the page's 'saved' wait for
        gate.save_result(T) to say done (synthetic: a stand-in gate)."""
        self.player_session()
        self.lua.execute("""local gate=package.loadlib('gate')();jobs={}
          gate.save_result=function(T) if T then return jobs[T] or ('idle|'..T..'|0|-|0|-') end return save_text end
          gate.save_file=function(T) return T==361 and 'mpsave/s361.xml' or nil end""")
        self.to(100)
        self.lua.execute("X4LAN_MP_SAVES.mp_save({100,'mp_save','Before the gate'})")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|save|Before_the_gate');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='saved|361|0|-|2500|-';jobs[361]='hashing|361|0|-|2500|-'")
        self.to(400)
        self.assertFalse(self.rows('PLAYER_SAVE saved'))
        self.assertFalse(self.rows('ERROR'))
        self.assertEqual(self.lua.eval("X4LAN_MP_SAVES.mp_save_look()"), 'can=true autosave=off mine=Before_the_gate:saving')
        self.lua.execute("jobs[361]='done|361" + DONE + "'")
        self.to(401)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=Before_the_gate-t361 tick=361 file=mpsave/s361.xml bytes=1234 sha256=' + 'ab' * 32 +
                                  ' ms=2500 slot=2 save=save at=401'), self.rows('PLAYER_SAVE'))
        self.assertEqual(len(self.rows('PLAYER_SAVE saved')), 1)
        self.assertEqual(self.lua.eval("X4LAN_MP_SAVES.mp_save_look()"), 'can=true autosave=off mine=Before_the_gate:saved')
        self.assertFalse(self.rows('ERROR'))

    def test_a_save_that_waits_for_another_players_cutscene_says_whose(self):
        """X4 refuses every client's save while any cutscene is in its list (reason 9), also one shown on another player's
        client alone: the person who asked is told once whose scene the save waits for (gate.md_fullscreen_owner), and the
        save is retried as before (synthetic: a stand-in gate)."""
        self.player_session()
        self.lua.execute("local gate=package.loadlib('gate')();scene=1;gate.md_fullscreen_owner=function() return scene end")
        self.to(100)
        self.lua.execute("SaveGame('save_003','My save #3')")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|save_003|My_save__3');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='failed|361|0|-|0|is_saving_possible_9'")
        self.to(362)
        self.to(661)
        self.lua.execute("save_text='failed|661|0|-|0|is_saving_possible_9'")
        self.to(662)
        g = self.lua.globals()
        said = [n for n in g.notices.values() if 'waits for' in n]
        self.assertEqual(said, ["the save waits for player 1's cutscene"])   # once a save
        self.assertEqual(len(self.rows('PLAYER_SAVE_WAITS name=My_save__3-t361 scene_slot=1')), 1, self.rows('PLAYER_SAVE'))
        self.assertTrue(self.rows('WARN PLAYER_SAVE_RETRY name=My_save__3-t661'), self.rows('PLAYER_SAVE'))
        self.to(961)
        self.lua.execute("save_text='done|961" + DONE + "'")
        self.to(962)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=My_save__3-t961 tick=961'), self.rows('PLAYER_SAVE'))

    def test_a_live_stream_is_closed_for_a_save_the_others_wait_for(self):
        """A live stream is a cutscene of every client's world, and X4 saves nothing during one. For a Resync's save the
        streamer's own client (here client 2) presses X4's stop key at each refused try; another player's stream is
        only named in the row, a scene that is no stream and a person's own save wait as before (synthetic: a stand-in gate)."""
        def session(stream, file, name):
            self.setUp()
            self.player_session()
            self.lua.execute(f"""local gate=package.loadlib('gate')();pressed={{}}
              gate.md_fullscreen_owner=function(...) if select('#',...)==0 then return {stream or 1} end;assert(...==1);return {stream} end
              gate.pilot_stock_local=function(kind,id,value) pressed[#pressed+1]=kind..':'..id..':'..value;return 1 end""")
            self.to(100)
            self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'{1 if file == 'desync' else 2}|{file}|{name}');events['X4LAN_Saves.RequestTime'](nil,10)")
            self.to(361)
            self.lua.execute("save_text='failed|361|0|-|0|is_saving_possible_9'")
            self.to(362)
            return list(self.lua.globals().pressed.values()), [n for n in self.lua.globals().notices.values() if 'waits for' in n]
        self.assertEqual(session(2, 'desync', 'desync'), (['action:165:0'], []))
        self.assertTrue(self.rows('STREAM_CLOSE why=desync save=361 slot=2 pressed=1 at=362'), self.rows('STREAM_CLOSE'))
        for tick in range(381, 482, 20):   # it stays: pressed again at each try, and said once from the sixth on
            self.to(tick)
            self.lua.execute(f"save_text='failed|{tick}|0|-|0|is_saving_possible_9'")
            self.to(tick+1)
        self.assertEqual(len(self.rows('STREAM_CLOSE')), 7)
        self.assertEqual(len([n for n in self.lua.globals().notices.values() if 'waits for' in n]), 1)
        self.assertEqual(session(1, 'desync', 'desync'), ([], []))
        self.assertTrue(self.rows('STREAM_CLOSE why=desync save=361 slot=1 pressed=- at=362'), self.rows('STREAM_CLOSE'))
        pressed, said = session(0, 'desync', 'desync')   # a call: it is waited for, and said
        self.assertEqual((pressed, len(said), self.rows('STREAM_CLOSE')), ([], 1, []))
        pressed, said = session(1, 'save_003', 'My_save')   # a person's own save closes nobody's stream
        self.assertEqual((pressed, len(said), self.rows('STREAM_CLOSE')), ([], 1, []))

    def test_a_resyncs_save_ends_the_calls_and_scenes_it_waits_for(self):
        """26 Dec: a player's Resync was given up after 152 s, his calls had followed each other. Its save ends the calls
        three steps before the fourth try and every later one, the scenes a player could end from the sixteenth, all from
        the sixty-first; behind another refusal, and for a person's own save, nothing is ended (synthetic: a stand-in gate)."""
        def session(file, name, why, tries):
            self.setUp()
            self.player_session()
            self.lua.execute("""local gate=package.loadlib('gate')();ends={}
              gate.md_media_frame=function(how) if how then ends[#ends+1]=how end;return 1,2 end""")
            self.to(100)
            self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'{1 if file == 'desync' else 2}|{file}|{name}');events['X4LAN_Saves.RequestTime'](nil,10)")
            for i in range(tries):
                tick = 361 + i*(20 if file == 'desync' else 300)
                self.to(tick)
                self.lua.execute(f"save_text='failed|{tick}|0|-|0|{why}'")
                self.to(tick+1)
            return list(self.lua.globals().ends.values())
        self.assertEqual(session('desync', 'desync', 'is_saving_possible_9', 63), [1]*12 + [2]*45 + [3]*3)
        rows = self.rows('SAVE_ENDS_SCENES')
        self.assertIn('SAVE_ENDS_SCENES name=desync-t421 tick=421 how=1 ended=2 tries=3 at=418', rows[0])
        self.assertIn('tick=661 how=2 ended=2 tries=15 at=658', rows[12])
        self.assertIn('tick=1561 how=3 ended=2 tries=60 at=1558', rows[57])
        self.assertEqual(session('desync', 'desync', 'is_saving_possible_6', 20), [])
        self.assertEqual(session('save_003', 'My_save', 'is_saving_possible_9', 5), [])

    def test_a_live_stream_is_closed_before_a_joiners_save(self):
        """From the save's order to its step T each step looks: a stream that shows up between (one of its shots had just
        ended) is closed too, at most every tenth step; behind T nothing is pressed (synthetic)."""
        self.player_session()
        self.lua.execute("""local gate=package.loadlib('gate')();pressed={};stream=0
          gate.md_fullscreen_owner=function(which) return which==1 and stream or 0 end
          gate.pilot_stock_local=function(kind,id,value) pressed[#pressed+1]=at;return 1 end
          X4LAN_STREAM.save=140
          for t=100,160 do at=t;if t==103 then stream=2 elseif t==115 then stream=0 elseif t==150 then stream=2 end;X4LAN_STREAM.look(t) end""")
        self.assertEqual(list(self.lua.globals().pressed.values()), [103, 113])
        self.assertEqual(self.lua.eval('X4LAN_STREAM.save'), None)
        self.assertEqual(len(self.rows('STREAM_CLOSE why=join save=140 slot=2 pressed=1')), 2, self.rows('STREAM_CLOSE'))

    def waits_for_a_conversation(self, owner, request, steps):
        """26 Dec: X4 has one conversation for the whole game and saves only while nobody is in it (its reason 6): a session of
        client 2 whose save is refused for owner's at both steps. Returns its first row, its log's notices, its chat lines."""
        self.player_session()
        self.lua.execute(f"local gate=package.loadlib('gate')();gate.conversation_owner_status=function() return "
                         f"'armed=1 why=- owner={owner} since=77 manager=5.1' end")
        self.lua.execute("chat={};X4LAN_CHAT={section={names={},name_of=function(k) return 'Some Name '..k end},"
                         "urgent=function(kind,text,color,logged) chat[#chat+1]=kind..': '..text..' | '..tostring(logged) end}")
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'{request}');events['X4LAN_Saves.RequestTime'](nil,10)")
        for tick in steps:
            self.to(tick)
            self.lua.execute(f"save_text='failed|{tick}|0|-|0|is_saving_possible_6'")
            self.to(tick + 1)
        rows = self.rows('PLAYER_SAVE_FAILED')
        self.assertEqual(len(rows), 1, rows)
        said = [n for n in self.lua.globals().notices.values() if 'waits for' in n]
        self.assertEqual(len(said), 1, said)                                    # once a save, not at every try
        self.assertNotIn('Some Name', ' '.join([*rows, *said]))                 # the log goes along with a report
        return rows[0].rstrip(), said[0], list(self.lua.globals().chat.values())

    def test_a_resync_that_waits_for_another_players_conversation(self):
        row, said, chat = self.waits_for_a_conversation(1, '1|desync|desync', (361, 381))
        self.assertTrue(row.endswith(' talk=1'), row)
        self.assertIn("Resync: the save waits for player 1's conversation to end", said)
        self.assertEqual(chat, [])                                              # neither asked for it nor talks: nothing to do

    def test_a_resync_that_waits_for_the_own_conversation_says_what_to_do(self):
        row, said, chat = self.waits_for_a_conversation(2, '1|desync|desync', (361, 381))
        self.assertTrue(row.endswith(' talk=own'), row)
        self.assertEqual(len(chat), 1, chat)
        self.assertIn('Resync: the save waits for your conversation to end', chat[0])
        self.assertIn('End your conversation to go on.', chat[0])

    def test_a_save_asked_for_names_whose_conversation_it_waits_for(self):
        row, said, chat = self.waits_for_a_conversation(1, '2|save_003|My_save__3', (361, 661))
        self.assertTrue(row.endswith(' talk=1'), row)
        self.assertEqual(len(chat), 1, chat)
        shown, logged = chat[0].split(' | ')
        self.assertIn("The save of the game waits for Some Name 1's conversation to end", shown)
        self.assertEqual(logged, said)

    def test_a_save_that_waits_for_a_conversation_of_nobody_known(self):
        row, said, chat = self.waits_for_a_conversation(0, '1|desync|desync', (361, 381))
        self.assertNotIn(' talk=', row)
        self.assertIn('waits for a conversation to end', said)

    def talk(self, slot=2, taken=True, own=True):
        """The UI replay's side of an open conversation: every end asked of it, at which step."""
        self.lua.execute(f'talk={slot};ends={{}};X4LAN_TALK.replay={{talk_open=function() return talk~=nil end,end_talk=function() '
                         f'ends[#ends+1]=state.issued;return talk,{str(taken).lower()},{str(own).lower()} end}}')

    def ask(self, text):
        self.to(100)
        self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'{text}');events['X4LAN_Saves.RequestTime'](nil,10)")

    def ends(self):
        return list(self.lua.globals().ends.values())

    def told_of_an_end(self):
        return [n for n in self.lua.globals().notices.values() if 'conversation was ended' in n]

    def test_a_resync_ends_the_open_conversation_before_its_save(self):
        """26 Dec: a conversation somebody had walked away from held every save of the game, a resync too. The restart's save
        ends it where its rows are taken (T-25, the same step on every client). The player it was gets one line."""
        self.player_session()
        self.talk()
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.ask('1|desync|desync')
        self.to(335)
        self.assertEqual(self.ends(), [])
        self.to(361)
        self.assertEqual(self.ends(), [336])
        self.assertTrue(self.rows('CONVERSATION_ENDED tick=336 slot=2 save=desync-t361 taken=1'), self.rows('CONVERSATION'))
        self.lua.execute("save_text='failed|361|0|-|0|is_saving_possible_6'")   # its last words are still spoken
        self.to(380)
        self.lua.execute('talk=nil')
        self.lua.execute("save_text='done|381" + DONE + "'")
        self.to(382)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=desync-t381 tick=381'), self.rows('PLAYER_SAVE'))
        self.to(800)
        self.assertEqual(self.ends(), [336])
        self.assertEqual(self.told_of_an_end(), ['Your conversation was ended for a resync: X4 cannot save during one.'])
        self.assertFalse([n for n in self.lua.globals().notices.values() if 'save waits' in n])   # nothing for anybody to do

    def test_when_a_conversation_ends_never_depends_on_this_clients_own_save(self):
        """Read by another lane, 26 Dec: engine_save_pending is one client's own (its disk still writes the save before), so an
        end counted in refusals came at one step here and at another there. The save's own step decides, the same everywhere."""
        for asked, expected in (('1|quick|quick', [5736]), ('1|desync|desync', [336, 396, 456, 516, 576, 636])):
            for answer in ("failed|361|0|-|0|is_saving_possible_6", "failed|361|0|-|0|engine_save_pending", 'done|361' + DONE):
                with self.subTest(asked=asked, answer=answer):
                    self.setUp()
                    self.player_session()
                    self.talk()
                    self.ask(asked)
                    self.to(361)
                    self.lua.execute(f"save_text='{answer}'")
                    self.to(5800)
                    self.assertEqual(self.ends(), expected)

    def test_the_wait_for_a_talk_is_counted_in_seconds(self):
        """Players' games ran at 20 to 80 steps a second (reports of 26 Dec): a number of steps would cut a talk after 11 s at 80."""
        for hz in (20, 45, 80):
            with self.subTest(hz=hz):
                self.setUp()
                self.player_session()
                self.lua.execute(f'X4LAN_CONFIG.native_gate_tick_hz={hz}')
                self.talk()
                self.ask('1|quick|quick')
                self.to(500)   # (the save's own step lies further ahead at more steps a second)
                self.lua.execute("save_text='failed|500|0|-|0|is_saving_possible_6'")
                at, till = self.lua.eval('X4LAN_TALK.plan[1].at'), self.lua.eval('X4LAN_TALK.plan[1].till')
                self.assertEqual(till - at, 90 * hz)
                self.to(8000)
                self.assertEqual(self.ends(), [till])

    def test_every_answer_of_the_player_begins_the_wait_anew(self):
        """The save a player asks for. The replay core says each click of the talk's own player (said), at its step; three minutes behind the save at the most."""
        self.player_session()
        self.talk()
        self.ask('1|quick|quick')
        self.lua.execute('X4LAN_TALK.said(200)')                                # before the save's step: nothing waits yet
        self.to(340)
        self.assertEqual(self.lua.eval('X4LAN_TALK.plan[1].till'), 5736)
        self.to(3000)
        self.lua.execute('X4LAN_TALK.said(3000)')
        self.assertEqual(self.lua.eval('X4LAN_TALK.plan[1].till'), 8400)
        text = self.lua.eval('X4LAN_TALK.state()')                              # a joiner takes the moved step along
        self.assertEqual(text, 'v2|0|0|0|0|0|336:8400:5400:0:quick:quick-t361:10')
        self.lua.execute(f"X4LAN_TALK.plan={{}};X4LAN_TALK.restore('{text}')")
        self.to(8000)
        self.assertEqual(self.ends(), [])
        self.lua.execute('X4LAN_TALK.said(8000)')
        self.assertEqual(self.lua.eval('X4LAN_TALK.plan[1].till'), 11136)       # 336 + 2 * 5400, not 13400
        self.to(11200)
        self.assertEqual(self.ends(), [11136])

    def test_a_talk_that_holds_another_players_ends_after_three_minutes(self):
        """The Oberth story by two players, 30 Dec: player 1's story talk stood 4,900 steps behind a talk player 2 had left open."""
        self.player_session()
        self.talk()
        behind = lambda tick, waits: self.lua.eval(f'X4LAN_TALK.behind({tick},2,{waits})')
        self.assertEqual(behind(100, 0), 2)
        self.assertIsNone(self.lua.eval('X4LAN_TALK.plan[1]'))
        self.assertEqual(behind(200, 1), 2)
        self.assertEqual(self.lua.eval('X4LAN_TALK.state()'), 'v2|0|0|0|0|0|200:11000:10800:0:waits:talk-of-1-behind-2:0')
        behind(201, 1)                                                          # one plan, not one a step
        self.assertIsNone(self.lua.eval('X4LAN_TALK.plan[2]'))
        self.lua.execute('X4LAN_TALK.said(5000)')                               # an answer: the player is there
        self.assertEqual(self.lua.eval('X4LAN_TALK.plan[1].till'), 15800)
        self.lua.execute('for tick=5001,15800 do X4LAN_TALK.frame(tick) end')
        self.assertEqual(len(self.ends()), 1)
        self.assertIsNone(self.lua.eval('X4LAN_TALK.plan[1]'))
        behind(15801, 1)                                                        # X4 did not let its player leave: asked again
        self.assertEqual(self.lua.eval('X4LAN_TALK.plan[1].till'), 26601)
        self.assertEqual(self.lua.eval('X4LAN_TALK.behind(15850,3,1)'), 3)      # player 2's is over, player 3's came straight behind it
        self.assertEqual(self.lua.eval('X4LAN_TALK.state()'), 'v2|0|0|0|0|0|15850:26650:10800:0:waits:talk-of-1-behind-3:0')
        behind(15900, 0)                                                        # nobody waits any more
        self.assertIsNone(self.lua.eval('X4LAN_TALK.plan[1]'))
        self.lua.execute('X4LAN_CONFIG.native_gate_conversation_waits_end=false')
        behind(16000, 1)
        self.assertIsNone(self.lua.eval('X4LAN_TALK.plan[1]'))

    def autosaves(self):
        """A session that saves every 1,200 steps, player 2 in a talk: X4 refuses while it stands and for 40 steps behind its end."""
        self.lua.execute('X4LAN_CONFIG.native_gate_save_every=1200')
        self.player_session()
        self.talk()
        self.lua.execute("""closing=0
          X4LAN_TALK.replay.end_talk=function() ends[#ends+1]=state.issued;local k=talk;talk=nil;closing=state.issued+40;return k,true,true end
          stand_in.save_result=function(T) local t=T or tonumber((calls[#calls] or '0'):match('^%%d+'))
            if t==0 or state.issued<=t then return 'idle|0|0|-|0|-' end
            if not T and (talk or state.issued<closing) then return 'failed|'..t..'|0|-|0|is_saving_possible_6' end
            return 'done|'..t..'%s' end""" % DONE)

    def tries(self):
        return [int(c.split(',')[0]) for c in self.lua.globals().calls.values()]

    def test_an_autosave_in_a_talk_is_left_out_and_the_next_one_is_made(self):
        """A test game of 26 Dec: a partner's long line, then four seconds to read the choices, and the autosave had ended the talk."""
        self.autosaves()
        self.to(2000)
        self.assertEqual((self.tries(), self.ends()), ([1200], []))              # asked once, no second try, nobody's talk ended
        self.assertEqual(len(self.rows('PERIODIC_SAVE left_out')), 1)
        self.assertTrue(self.rows('PERIODIC_SAVE left_out tick=1200 for=talk count=1 slot=1 why=is_saving_possible_6 at=1201'))
        self.assertEqual((self.rows('PERIODIC_SAVE_FAILED'), self.rows('PERIODIC_SAVE_RETRY')), ([], []))
        self.lua.execute('talk=nil')
        self.to(2500)
        self.assertEqual((self.tries(), self.ends()), ([1200, 2400], []))
        self.assertTrue(self.rows('PERIODIC_SAVE saved tick=2400 '), self.rows('PERIODIC_SAVE'))
        self.assertEqual(self.told_of_an_end(), [])

    def test_a_talk_nobody_clicked_in_between_two_autosaves_is_ended_by_the_second(self):
        self.autosaves()
        self.to(2000)
        self.lua.execute('X4LAN_TALK.said(2000)')                                # somebody sits there: left out again
        self.to(3000)
        self.assertEqual((self.tries(), self.ends()), ([1200, 2400], []))
        self.assertTrue(self.rows('PERIODIC_SAVE left_out tick=2400 for=talk count=2 '))
        text = self.lua.eval('X4LAN_TALK.state()')                               # a joiner ends it at the same step
        self.assertEqual(text, 'v2|2400|1|0|2400|2|-')
        self.lua.execute(f"X4LAN_TALK.stands,X4LAN_TALK.out,X4LAN_TALK.count,X4LAN_TALK.multiple=nil,0,0,0;X4LAN_TALK.restore('{text}')")
        self.assertEqual(self.lua.eval('X4LAN_TALK.state()'), text)
        self.to(4000)
        self.assertEqual(self.ends(), [3570])                                    # before the save's preparation at the latest
        self.assertTrue(self.rows('CONVERSATION_ENDED tick=3570 slot=2 save=periodic-t3600 taken=1'))
        self.assertTrue(self.rows('PERIODIC_SAVE_RETRY tick=3600 to=3900 slot=1 why=is_saving_possible_6 tries=0 '))   # its last words
        self.assertEqual(self.tries(), [1200, 2400, 3600, 3900])
        self.assertTrue(self.rows('PERIODIC_SAVE saved tick=3900 '))
        self.assertEqual(len(self.rows('PERIODIC_SAVE left_out')), 2)
        self.assertEqual(self.told_of_an_end(), ['Your conversation was ended for the autosave: X4 cannot save during one.'])

    def test_another_talk_at_the_next_autosave_is_not_the_same_one(self):
        self.autosaves()
        self.to(1500)
        self.lua.execute('talk=nil')
        self.to(1510)
        self.lua.execute('talk=1')
        self.to(2500)
        self.assertEqual(self.ends(), [])
        self.assertTrue(self.rows('PERIODIC_SAVE left_out tick=2400 for=talk count=2 '))

    def test_an_answer_does_not_hold_a_resync(self):
        self.player_session()
        self.talk()
        self.ask('1|desync|desync')
        self.to(335)
        self.lua.execute('X4LAN_TALK.said(335)')
        self.to(361)
        self.assertEqual(self.ends(), [336])

    def test_a_players_save_leaves_a_conversation_that_ends_by_itself(self):
        self.player_session()
        self.talk()
        self.ask('1|quick|quick')
        self.to(900)
        self.lua.execute('talk=nil')
        self.to(910)
        self.lua.execute('talk=2')   # another one since: not the one the save met
        self.to(5800)
        self.assertEqual(self.ends(), [])

    def test_a_joiner_ends_it_at_the_same_step(self):
        self.player_session()
        self.talk()
        self.ask('1|quick|quick')
        self.to(500)
        text = self.lua.eval('X4LAN_TALK.state()')
        self.assertEqual(text, 'v2|0|0|0|0|0|336:5736:5400:0:quick:quick-t361:10')
        self.lua.execute(f"X4LAN_TALK.plan={{}};X4LAN_TALK.restore('{text}')")
        self.assertEqual(self.lua.eval('X4LAN_TALK.state()'), text)
        self.to(5800)
        self.assertEqual(self.ends(), [5736])
        self.assertEqual(self.told_of_an_end(), ['Your conversation was ended for a save of the game: X4 cannot save during one.'])

    def test_a_conversation_x4_keeps_open_is_not_said_to_be_ended(self):
        self.player_session()
        self.talk(taken=False)
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.assertTrue(self.rows('CONVERSATION_ENDED tick=336 slot=2 save=desync-t361 taken=0'), self.rows('CONVERSATION'))
        self.assertEqual(self.told_of_an_end(), [])

    def test_the_end_of_another_players_conversation_says_nothing_here(self):
        self.player_session()
        self.talk(slot=1, own=False)
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.assertEqual(self.ends(), [336])   # ended here as on every client
        self.assertEqual(self.told_of_an_end(), [])

    def test_the_desync_save_is_tried_again_every_20_steps_and_said_on_every_client(self):
        """9 Dec: the restart's save after a desync met a spoken comm line (X4's reason 9) at every try 300 steps apart and
        waited 2,700 steps. It is tried again AGAIN_DESYNC (20) steps on, and every client whose X4 refuses it tells its
        player at once what the save waits for (here client 2, the save asked by slot 1). A person's save keeps 300."""
        self.player_session()
        self.lua.execute("local gate=package.loadlib('gate')();gate.md_fullscreen_owner=function() return 0 end")
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")   # the host's launcher restarts the game (the relay's word)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='failed|361|0|-|0|is_saving_possible_9'")
        self.to(362)
        self.assertTrue(self.rows('PLAYER_SAVE_FAILED name=desync-t361 tick=361 state=failed why=is_saving_possible_9 retry=381 tries=1'),
                        self.rows('PLAYER_SAVE'))
        self.assertEqual(len(self.rows('PLAYER_SAVE_WAITS name=desync-t361 scene_slot=0 why=is_saving_possible_9')), 1)
        said = [n for n in self.lua.globals().notices.values() if 'restart save waits' in n]
        self.assertEqual(len(said), 1)
        self.assertIn('the call or cutscene playing', said[0])
        self.to(380)
        self.assertTrue(self.rows('PLAYER_SAVE armed name=desync-t381 tick=381'), self.rows('PLAYER_SAVE'))
        self.lua.execute("save_text='failed|381|0|-|0|is_saving_possible_9'")
        self.to(382)
        self.assertTrue(self.rows('WARN PLAYER_SAVE_RETRY name=desync-t381 tick=381 state=failed why=is_saving_possible_9 retry=401 tries=2'))
        self.to(401)
        self.lua.execute("save_text='done|401" + DONE + "'")
        self.to(402)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=desync-t401 tick=401'), self.rows('PLAYER_SAVE'))
        self.assertEqual(len([n for n in self.lua.globals().notices.values() if 'restart save waits' in n]), 1)   # once a save

    def suit(self, on):
        """Player 1's hull (the stand-in's pilot_ship(1) = 1001) a spacesuit (on) or its ship."""
        self.lua.execute("local f=require('ffi');f.new=function(_,v) return v end;"
                         f"f.C.IsComponentClass=function(id,c) return c=='spacesuit' and id==1001 and {str(on).lower()} end")

    def home(self, alive, number=4242):
        """The ship player 1 left for its suit (X4's own record of it): alive, or a wreck."""
        self.lua.execute("respawns={};local gate=package.loadlib('gate')();"
                         "gate.pilot_death_respawn=function(slot,at) respawns[#respawns+1]=slot..'@'..at;return 1 end;"
                         f"local f=require('ffi');f.C.GetLastPlayerControlledShipID=function() return {number} end;"
                         f"f.C.IsComponentOperational=function(id) return id=={number} and {str(alive).lower()} end")

    def test_the_resync_does_not_wait_for_a_ship_that_is_gone(self):
        """24 Dec (ssg1): player 1's ship was shot to a wreck while it was outside: no way home, the resync waited for ever.
        After 8 looks (5 s) every client ends the suit as /respawn does, at the same step; the save follows."""
        self.player_session()
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.suit(True)
        self.home(True)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(900)
        self.assertEqual(list(self.lua.globals().respawns.values()), [])    # the ship is there: its player flies home
        self.home(False)
        self.to(1100)
        ends = self.rows('PLAYER_SAVE suit_ends name=desync')
        self.assertTrue(ends, self.rows('PLAYER_SAVE'))
        self.assertIn('why=ship_gone ship=gone home=4242 suit=1001 accepted=1', ends[0])
        looks, at = int(ends[0].split('looks=')[1].split()[0]), int(ends[0].split(' at=')[1])
        self.assertEqual(looks % 8, 0)
        self.assertLessEqual(at, 900 + 8 * 20)                              # within 8 looks of the loss
        self.assertEqual(list(self.lua.globals().respawns.values())[0], f'1@{at + 1}')
        self.suit(False)                                                    # in the new ship
        self.to(1145)
        self.assertEqual(len(self.rows('PLAYER_SAVE armed name=desync')), 1, self.rows('PLAYER_SAVE'))

    def test_the_notice_says_the_new_ship_when_there_is_none_to_go_back_to(self):
        self.player_session()
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.suit(True)
        self.home(False)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(700)
        self.assertEqual(self.rows('PLAYER_SAVE suit_ends')[0].split('looks=')[1].split()[0], '8')
        said = [n for n in self.lua.globals().notices.values() if 'lost their ship' in n]
        self.assertEqual(said, ['Player 1 lost their ship: they get a new one now, then the game is saved.'])

    def test_after_a_minute_the_resync_gives_a_new_ship_whatever_the_record_says(self):
        """24 Dec (v3-slots' read): X4 may write the suit itself into the record, or nothing: that is not known, never 'gone'.
        And a ship that stands may be out of reach. After 90 looks (60 s) the resync comes in every case."""
        for alive, number in ((True, 4242), (False, 1001), (False, 0)):     # it stands; the suit itself (pilot_ship(1)); none
            with self.subTest(record=number):
                self.setUp()
                self.player_session()
                self.to(100)
                self.lua.execute("X4LAN_RESYNC_WORD='1'")
                self.suit(True)
                self.home(alive, number)
                self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
                self.to(400)
                first = self.rows('PLAYER_SAVE postponed name=desync')[0]
                self.assertIn(f'why=player1_in_suit home={number} suit=1001 ', first)
                due = int(first.split(' at=')[1]) + 89 * 20                 # the 90th look, 20 steps apart
                self.to(due - 1)
                self.assertEqual(list(self.lua.globals().respawns.values()), [])
                self.to(due + 1)
                ends = self.rows('PLAYER_SAVE suit_ends')
                self.assertIn(f'why=waited ship=not_gone home={number} suit=1001 accepted=1 looks=90 at={due}', ends[0])
                self.assertEqual(list(self.lua.globals().respawns.values()), [f'1@{due + 1}'])
                self.suit(False)                                            # in the new ship
                self.to(due + 60)
                self.assertEqual(len(self.rows('PLAYER_SAVE armed name=desync')), 1, self.rows('PLAYER_SAVE'))

    def test_the_save_of_those_still_here_does_not_wait_for_a_player_1_who_left_in_the_suit(self):
        """24 Dec (ssg1): the host left while player 1 was in its suit, its ship there: player 2's save waited for it until the
        game ended with 'Your game could not be saved before it ended'."""
        self.player_session()
        self.lua.execute("local gate=package.loadlib('gate')();gate.pilot_inputs_status=function() return 'on=1 drop1=90 x=1' end")
        self.to(100)
        self.suit(True)
        self.home(True)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|hostleft|hostleft');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(700)
        ends = self.rows('PLAYER_SAVE suit_ends name=hostleft')
        self.assertTrue(ends, self.rows('PLAYER_SAVE'))
        self.assertIn('why=player_left ship=not_gone', ends[0])

    def test_the_resyncs_save_waits_while_player_1_is_in_its_spacesuit(self):
        """17 Dec (soak B): the host's Resync saved player 1 in its spacesuit; the continued game stopped at tick 37 on
        both clients (reason 155 authority_lost). The save now waits until player 1 is back in a ship, and says so."""
        self.player_session()
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.suit(True)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(900)
        self.assertFalse(self.rows('PLAYER_SAVE armed name=desync'), self.rows('PLAYER_SAVE'))
        self.assertEqual(len(self.rows('why=player1_in_suit')), 1, self.rows('PLAYER_SAVE'))
        said = [n for n in self.lua.globals().notices.values() if 'spacesuit' in n]
        # (this client is slot 2: player 1 has no chat name here)
        self.assertEqual(said, ['Resync: player 1 is in a spacesuit: the resync starts when they are back in a ship. '
                                'At the latest in one minute, in a new one.'])
        # the host's launcher reads these very rows (24 Dec: it did not know them and let the press go after 30 s)
        self.to(3400)
        put_off = self.rows('why=player1_in_suit')
        self.assertEqual(len(put_off), 2, put_off)   # said again after 150 looks
        for row in put_off:
            self.assertEqual(rejoin.SAVE_PUT_OFF.search(row).group(1), 'player1_in_suit', row)
        self.suit(False)
        self.to(3425)   # (looked at again every 20 steps: armed 25 before its tick, within the next 45)
        armed = self.rows('PLAYER_SAVE armed name=desync')
        self.assertEqual(len(armed), 1, self.rows('PLAYER_SAVE'))
        self.assertTrue(rejoin.SAVE_ARMED.search(armed[0]), armed)
        self.assertFalse(rejoin.SAVE_PUT_OFF.search(armed[0]), armed)
        T = int(armed[0].split('tick=')[1].split()[0])
        self.assertGreater(T, 3425)
        self.to(T)
        self.lua.execute(f"save_text='done|{T}" + DONE + "'")
        self.to(T + 1)
        self.assertTrue(self.rows(f'PLAYER_SAVE saved name=desync-t{T} tick={T}'), '\n'.join(self.rows('PLAYER_SAVE')+self.rows('SAVE_')))

    def dead(self, on, respawn=300):
        self.lua.execute(f"X4LAN_CONFIG.native_gate_pilot_respawn={respawn};package.loadlib('gate')().pilot_death_status="
                         f"function() return 'death=live death_why=- dead={on} delay=300 suit=5' end")

    def test_the_resyncs_save_waits_until_a_dead_player_1_has_a_new_ship(self):
        """25 Dec: killed in the spacesuit player 1 has no ship for 15 s; a save made then was refused by the launcher ('has no
        ship there') and the press was lost. Another player's death (bit 1 of the mask) holds nothing."""
        self.player_session()
        self.to(100)
        self.dead('3')
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(900)
        self.assertFalse(self.rows('PLAYER_SAVE armed name=desync'), self.rows('PLAYER_SAVE'))
        put_off = self.rows('PLAYER_SAVE postponed name=desync')
        self.assertEqual(len(put_off), 1, put_off)   # said once
        self.assertEqual(rejoin.SAVE_PUT_OFF.search(put_off[0]).group(1), 'player1_dead')
        self.assertIn('new ship', rejoin.save_put_off('player1_dead')[1])
        self.dead('2')
        self.to(945)
        self.assertEqual(len(self.rows('PLAYER_SAVE armed name=desync')), 1, self.rows('PLAYER_SAVE'))

    def test_no_save_waits_for_a_dead_player_1_who_gets_no_new_ship(self):
        self.player_session()
        self.to(100)
        self.dead('1', respawn='nil')
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(900)
        self.assertEqual(len(self.rows('PLAYER_SAVE armed name=desync')), 1, self.rows('PLAYER_SAVE'))

    def test_a_save_comes_when_no_new_ship_does(self):
        """Were player 1's new ship never to come, no resync would hold any more: after 90 looks the save is made as it is."""
        self.player_session()
        self.to(100)
        self.dead('1')
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(2100)   # the first look at 336, one in 20 steps, so the 90th at 2,116
        self.assertFalse(self.rows('PLAYER_SAVE armed name=desync'), self.rows('PLAYER_SAVE'))
        self.to(2180)
        self.assertEqual(len(self.rows('WARN PLAYER_SAVE name=desync')), 1, self.rows('PLAYER_SAVE'))
        self.assertEqual(len(self.rows('PLAYER_SAVE armed name=desync')), 1, self.rows('PLAYER_SAVE'))

    def test_a_periodic_save_is_left_out_while_player_1_is_dead(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300")
        self.start()
        self.dead('1')
        self.to(285)
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.assertEqual(len(self.rows('PERIODIC_SAVE waits tick=300 for=player1_dead at=270')), 1)
        self.dead('0')
        self.to(286)
        self.assertEqual(list(self.lua.globals().calls.values()), ['300,fake/45841/save,0'])

    def test_periodic_saves_wait_while_player_1_is_in_its_spacesuit(self):
        """A periodic save of player 1 in its suit could not be continued (nor taken as a resync's earlier save)."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300")
        self.start()
        self.lua.execute("notices={};X4LAN_NATIVE_GATE_DEFAULTS={pending={},notice=function(text) notices[#notices+1]=text end}")
        self.suit(True)
        self.to(285)
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.assertEqual(len(self.rows('PERIODIC_SAVE waits tick=300 for=player1_in_suit at=270')), 1)   # said once
        self.assertEqual(sum('back in a ship from the spacesuit' in n for n in self.lua.globals().notices.values()), 1)
        self.suit(False)
        self.to(286)
        self.assertEqual(list(self.lua.globals().calls.values()), ['300,fake/45841/save,0'])

    def test_the_resyncs_save_waiting_for_a_question_says_what_ends_it(self):
        """17 Dec (main): a put-off resync save tells the player what to do so the save can go on."""
        self.player_session()
        self.lua.execute("local gate=package.loadlib('gate')();gate.md_fullscreen_owner=function() return 0 end")
        self.to(100)
        self.lua.execute("X4LAN_RESYNC_WORD='1'")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='failed|361|0|-|0|is_saving_possible_10'")
        self.to(362)
        said = [n for n in self.lua.globals().notices.values() if 'restart save waits' in n]
        self.assertEqual(len(said), 1, said)
        self.assertIn('waits for the question on your monitor to end', said[0])
        self.assertIn('Answer it or let it pass to go on.', said[0])

    def owners(self, whole='0', joins='0.0.0.'):
        """Sectors with an owner from now on (their records need more than one client's wire, so not from the start): a
        stand-in for their doors (op 22 'save:..', op 23 whole=)."""
        self.lua.execute("local gate=package.loadlib('gate')();whole='" + whole + """';left=139;shut={};wakes={};last={};lost=''
          X4LAN_CONFIG.native_gate_sector_owner={every=600,spread=true,lane=true}
          gate.own_snap=function(op,tick,text)
            if op==22 and text=='save:last' then last[#last+1]=tick;return 'role=joins' end
            if op==22 then shut[#shut+1]=text..'@'..state.issued;return 'role=joins' end
            if op==23 and text=='begun' then return 'people=812 us=40100' end
            if op==23 and text=='wakes' then wakes[#wakes+1]=tick;return 'role=wakes tick='..tick end
            if op==23 then return 'role=whole tick='..tick..' whole='..whole..' left='..left..' joins=""" + joins + """ far=1 took=812 full=5/4/3/2/1 longest=97' end
            if op==19 then return 'role=share sectors=0 far=1' end
            if op==8 then return 'role=scope sectors=0 found=1' end
            if op==14 and text=='refused' then refused=tick end
            if op==26 then return lost end
            return op==21 and '' or 'role=ok' end""")

    def shut(self):
        return list(self.lua.globals().shut.values())

    def test_a_save_waits_until_every_sector_is_handed_over(self):
        """24 Dec: a turn tells no orders, so a resync's save took the ships of player 2's sectors back to old ones."""
        self.player_session()
        self.owners()
        self.to(100)
        self.assertEqual(self.shut(), [])
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(700)   # due at 361 without owners; every client has heard it at 301
        self.assertEqual(self.shut(), ['save:2@301'])
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        waits = [row for row in self.rows('PLAYER_SAVE') if ' why=sectors ' in row]   # said once: the launcher waits then
        self.assertEqual(len(waits), 1, waits)
        self.assertTrue(rejoin.SAVE_PUT_OFF.search(waits[0]), waits)
        self.lua.execute("whole='1'")
        self.to(706)
        self.assertTrue(self.rows('SECTOR_SAVES whole=1 steps=400 at=701'), self.rows('SECTOR_SAVES'))
        armed = list(self.lua.globals().calls.values())
        self.assertEqual(len(armed), 1)
        T = int(armed[0].split(',')[0])
        self.assertTrue(701 < T <= 701 + 5 + 8, armed)
        self.lua.execute(f"save_text='done|{T}{DONE}'")
        self.to(1600)
        self.assertTrue(self.rows(f'PLAYER_SAVE saved name=desync-t{T} tick={T}'), '\n'.join(self.rows('PLAYER_SAVE')+self.rows('SAVE_')))
        self.assertEqual(self.shut(), ['save:2@301'])
        self.to(1601)   # the owners come back
        self.assertEqual(self.shut(), ['save:2@301', 'save:0@1601'])

    def test_a_resync_is_not_dropped_for_a_players_save_that_waits(self):
        """31 Dec, a test game: a player's save waited for the sectors, the Resync pressed meanwhile was dropped as
        one_on_its_way, and no save named desync ever came. Now it waits as well; a second press is still served by the first."""
        self.player_session()
        self.owners()
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|quicksave|mine');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(500)
        self.assertEqual(self.shut(), ['save:3@336'])
        for age in (17, 18):
            self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,{age})")
            self.to(self.lua.eval("state.issued") + 40)
        self.to(1000)
        # The launcher lets a press go 30 s behind its step without a row of a save named desync: here is one, before that step.
        said = [row for row in self.rows('PLAYER_SAVE') if rejoin.SAVE_PUT_OFF.search(row)]
        due, _ = map(int, rejoin.SAVE_AGREED.search('\n'.join(self.rows('PLAYER_SAVE reached name=desync'))).groups())
        self.assertEqual([rejoin.SAVE_PUT_OFF.search(row).group(1) for row in said], ['sectors'], self.rows('PLAYER_SAVE'))
        self.assertLess(int(said[0].split(' at=')[1]), due)
        dropped = self.rows('PLAYER_SAVE dropped')
        self.assertEqual((len(dropped), ' name=desync ' in dropped[0]), (1, True), self.rows('PLAYER_SAVE'))   # the second press
        self.assertEqual([one.split('@')[0] for one in self.shut()], ['save:3', 'save:2'], self.shut())
        self.assertFalse(any(rejoin.SAVE_ARMED.search(row) for row in self.rows('PLAYER_SAVE')))
        self.lua.execute("whole='1'")
        made = set()
        for tick in range(1001, 1500):
            self.to(tick)
            for call in list(self.lua.globals().calls.values()):
                T = int(call.split(',')[0])
                if T == tick and T not in made:
                    made.add(T)
                    self.lua.execute(f"save_text='done|{T}{DONE}'")
        saved = self.rows('PLAYER_SAVE saved name=')
        self.assertEqual(sorted(row.split(' name=')[1].split('-t')[0] for row in saved), ['desync', 'mine'], self.rows('PLAYER_SAVE'))
        self.assertFalse(self.rows('GAVE_UP'))

    def test_a_resync_behind_a_players_save_says_that_it_waits_for_player_1(self):
        """The same with player 1 out in the suit, or dead: the player's save is looked at every 300 steps, or stays the first."""
        for why in ('player1_in_suit', 'player1_dead'):
            with self.subTest(why):
                self.setUp()
                self.player_session()
                self.to(100)
                if why == 'player1_dead':
                    self.dead('3')
                else:
                    self.suit(True)
                self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|quicksave|mine');events['X4LAN_Saves.RequestTime'](nil,10)")
                self.to(500)
                self.assertTrue(self.rows('PLAYER_SAVE postponed name=mine'), self.rows('PLAYER_SAVE'))
                self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,17)")
                self.to(1300)
                due, _ = map(int, rejoin.SAVE_AGREED.search('\n'.join(self.rows('PLAYER_SAVE reached name=desync'))).groups())
                said = [row for row in self.rows('PLAYER_SAVE') if rejoin.SAVE_PUT_OFF.search(row)]
                self.assertTrue(said, self.rows('PLAYER_SAVE'))
                self.assertEqual({rejoin.SAVE_PUT_OFF.search(row).group(1) for row in said}, {why})
                self.assertLess(int(said[0].split(' at=')[1]), due)
                self.assertFalse(self.rows('PLAYER_SAVE armed name=desync'))

    def test_a_resyncs_save_comes_later_when_nobody_can_say_that_all_is_done(self):
        """Somebody joined since the start: steps are waited for, and as many as before are left behind them."""
        self.player_session()
        self.owners(joins='2.0.77.ab')
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(700)
        self.lua.execute("whole='1'")
        self.to(720)
        armed = list(self.lua.globals().calls.values())
        self.assertEqual(len(armed), 1)
        self.assertGreaterEqual(int(armed[0].split(',')[0]), 701 + 25)

    def test_the_save_of_those_whose_host_left_takes_the_place_of_one_that_waits(self):
        """25 Dec: the split's save waited for the sectors, so the one asked for when the host went was refused
        (one_on_its_way), and the play since the last save was lost."""
        self.player_session()
        self.owners()
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(700)
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|hostleft|host-left');events['X4LAN_Saves.RequestTime'](nil,18.8)")
        self.to(870)
        said = '\n'.join(self.rows('PLAYER_SAVE'))
        self.assertIn('PLAYER_SAVE dropped name=desync slot=2 why=host_left at=', said)
        self.assertNotIn('one_on_its_way', said)
        armed = list(self.lua.globals().calls.values())
        self.assertEqual(len(armed), 1, said)   # and not when the sectors are handed over
        T = int(armed[0].split(',')[0])
        self.assertLess(T, 700 + 200)
        # It waited for no sectors, so the gate is told in time to bring back the wakes it put off (sector_owner/hold.rs).
        wakes = list(self.lua.globals().wakes.values())
        self.assertEqual(len(wakes), 1, wakes)
        self.assertTrue(700 < wakes[0] < T, (wakes, T))
        # Nobody plays on behind it: whoever has no script yet is to begin right before it (sector_owner/last_save.rs).
        self.assertEqual(list(self.lua.globals().last.values()), wakes)
        self.to(T)
        self.lua.execute(f"save_text='done|{T}{DONE}'")
        self.to(T + 1)
        self.assertTrue(self.rows(f'PLAYER_SAVE saved name=host-left-t{T} tick={T}'), said)
        self.assertTrue(self.rows(f'SECTOR_SAVES last name=host-left-t{T} people=812 us=40100 at='), self.rows('SECTOR_SAVES'))

    def test_only_a_save_nobody_plays_on_behind_is_a_last_one(self):
        """31 Dec (row 482): a Resync's is; a person's, the autosave's and the one a split makes by itself are not."""
        for asked, last in (('desync|desync', 1), ('desync|desync-apart', 1), ('desync|desync-split', 0), ('quicksave|mine', 0)):
            with self.subTest(asked=asked):
                self.setUp()
                self.player_session()
                self.owners(whole='1')
                self.to(100)
                self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'1|{asked}');events['X4LAN_Saves.RequestTime'](nil,10)")
                self.to(500)
                self.assertEqual(len(list(self.lua.globals().wakes.values())), 1, asked)
                self.assertEqual(len(list(self.lua.globals().last.values())), last, asked)

    def test_every_save_but_the_splits_own_ends_the_way_back_of_a_split(self):
        """31 Dec: a split told as out of sync may be told as in sync again (native_gate_syncview.lua), but not over a save:
        what the PCs were then goes on from there. The one a split makes by itself on every PC would end each of them."""
        for asked, ends in (('desync|desync-split', []), ('quicksave|mine', ['save']), ('desync|desync-apart', ['save'])):
            with self.subTest(asked=asked):
                self.setUp()
                self.player_session()
                self.owners(whole='1')
                self.to(100)
                self.lua.execute("ended = {}; X4LAN_SPLIT_ENDS = function(why) ended[#ended + 1] = why end")
                self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'1|{asked}');events['X4LAN_Saves.RequestTime'](nil,10)")
                self.to(500)
                self.assertEqual(list(self.lua.globals().ended.values()), ends)

    def test_a_save_x4_makes_already_is_made_before_the_one_of_those_whose_host_left(self):
        self.player_session()
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|save|mine');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(360)   # armed for 361
        self.assertEqual(len(list(self.lua.globals().calls.values())), 1)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|hostleft|host-left');events['X4LAN_Saves.RequestTime'](nil,12.9)")
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(1300)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=mine-t361'), self.rows('PLAYER_SAVE'))
        self.assertEqual(self.rows(' dropped '), [])
        self.assertEqual(len(list(self.lua.globals().calls.values())), 2, self.rows('PLAYER_SAVE'))

    def test_a_lost_change_puts_the_game_out_of_step_and_ends_nothing(self):
        """25 Dec: this guard ended the host's session while its resync waited. The word of every step is another one than
        any other client's from the first loss on, so the relay says the game is out of step."""
        self.player_session(owners=True)
        self.lua.execute("words={};X4LAN_SHA256.digest=function(data) words[state.issued]=data;return string.rep('b',64) end")
        word = lambda tick: self.lua.eval(f"words[{tick}]")
        self.to(200)
        self.assertNotIn('SECTOR_LOST', word(200))
        self.lua.execute("lost='lost rec=0 lv=0 bu=1 with=79:7fbfb@199/1'")
        self.to(205)
        self.assertTrue(all('|SECTOR_LOST_1:p2' in word(tick) for tick in range(201, 206)))
        self.assertEqual(len(self.rows('WARN SECTOR_LOST first tick=201 lost rec=0 lv=0 bu=1 with=79:7fbfb@199/1')), 1)
        self.lua.execute("lost='lost rec=0 lv=0 bu=2 with=79:7fbfb@199/1'")
        self.to(300)
        self.assertEqual(len(self.rows('SECTOR_LOST')), 2, self.rows('SECTOR_LOST'))
        self.assertEqual(self.lua.eval('state.active'), 1)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,13);whole='1'")
        self.to(900)   # and a resync finds its save
        self.assertEqual(len(list(self.lua.globals().calls.values())), 1, self.rows('PLAYER_SAVE'))

    def test_what_one_clients_x4_refuses_changes_nothing_about_the_owners(self):
        """Who owns a sector decides what every client works out: a client whose X4 refuses the save shuts and opens with the others."""
        shut = []
        for refuses in (False, True):
            self.setUp()
            self.player_session()
            self.owners('1')
            self.to(100)
            self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
            self.to(365)
            T = int(list(self.lua.globals().calls.values())[0].split(',')[0])
            self.to(T)
            self.lua.execute(f"save_text='failed|{T}|0|-|0|is_saving_possible_9'" if refuses else f"save_text='done|{T}{DONE}'")
            self.to(1400)
            shut.append(self.shut())
        self.assertEqual(shut[0], ['save:2@301', 'save:0@1201'])
        self.assertEqual(shut[1], shut[0])

    def test_a_save_does_not_wait_for_ever_and_an_autosave_waits_too(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=3000")
        self.start()
        self.owners()
        self.to(2970)
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.assertEqual(self.rows('PERIODIC_SAVE moved')[0][-29:], 'tick=3000 for=sectors at=2970')
        self.to(2971 + 5999)
        self.assertEqual((self.shut(), list(self.lua.globals().calls.values())), (['save:3@2971'], []))
        self.to(2971 + 6010)
        self.assertTrue(self.rows('WARN SECTOR_SAVES not_whole steps=6000'))
        self.assertEqual(len(list(self.lua.globals().calls.values())), 1)

    def test_only_a_resyncs_save_takes_all_sectors_at_once(self):
        """It ends the session, so its hand-over may take long steps; an autosave's may not. One that comes while an autosave
        waits makes it so from the step it is due on, the same on every client, not from the step it was heard in."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=3000")
        self.player_session()
        self.owners()
        self.to(3000)
        self.assertEqual(self.shut(), ['save:3@2971'])
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,60)")
        self.to(3002)
        self.assertEqual(self.shut(), ['save:3@2971'])
        self.to(3400)
        self.assertEqual([one.split('@')[0] for one in self.shut()], ['save:3', 'save:2'], self.shut())
        self.assertEqual(len(self.rows(' at_once=1')), 1)

    def short(self, *steps):
        """For each step: was its check the short one?"""
        return [self.lua.eval(f'(checked[{step}] or error("no check at {step}")):sub(1,18)') == 'SPLIT_ATTENTION_1|' for step in steps]

    def test_the_steps_between_the_shut_and_the_load_have_the_short_check(self):
        """main, 25 Dec: a resync's last turns are brief ones, so the worlds are a little unlike until the host's is loaded.
        That is no desync: no word on the page, no report. Whatever becomes of the save, the whole check comes back."""
        def pressed(name):
            self.setUp()
            self.lua.execute("checked={};X4LAN_SHA256.digest=function(d) checked[state.issued]=d;return string.rep('b',64) end")
            self.player_session()
            self.owners()
            self.to(100)
            self.lua.execute(f"events['X4LAN_Saves.Request'](nil,'1|desync|{name}');events['X4LAN_Saves.RequestTime'](nil,10)")
        pressed('desync')
        self.to(1501)
        shut = int(self.shut()[0].split('@')[1])
        self.assertEqual(len(self.rows(f'SECTOR_SAVES shut at={shut} at_once=1 check=short')), 1, self.rows('SECTOR_SAVES'))
        self.to(1600)   # called off: none was handed over, so nothing is unlike
        off = int(self.shut()[1].split('@')[1])
        self.assertEqual(self.short(shut-1, shut, shut+1, off-1, off, off+1), [False, True, True, True, False, False], (shut, off))
        pressed('desync')
        self.to(400)
        self.lua.execute("whole='1'")
        self.to(1400)
        opened = int(self.shut()[1].split('@')[1])
        self.assertTrue(self.rows(f'SECTOR_SAVES open at={opened}'))
        self.assertEqual(self.short(opened-1, opened, 1400), [True, False, False])
        pressed('desync-apart')   # the relay would call a game healed that is not
        self.to(700)
        self.assertEqual(len(self.rows(' at_once=1')), 1)
        self.assertFalse(self.rows('check=short'))
        self.assertEqual(self.short(shut, shut+1, 700), [False, False, False])

    def test_an_autosave_keeps_the_whole_check(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=3000")
        self.lua.execute("checked={};X4LAN_SHA256.digest=function(d) checked[state.issued]=d;return string.rep('b',64) end")
        self.player_session()
        self.owners()
        self.to(3100)
        self.assertEqual(self.shut(), ['save:3@2971'])
        self.assertEqual(self.short(2970, 2971, 2972, 3100), [False]*4)

    def test_a_resyncs_save_waits_as_long_as_sectors_are_handed_over(self):
        """After a split the hand-over may never end: the save is made after 1,200 steps, also when none was handed over."""
        self.player_session()
        self.owners()
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync-apart');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(301 + 1199)
        self.assertEqual((list(self.lua.globals().calls.values()), self.rows('SECTOR_SAVES not_whole')), ([], []))
        self.to(301 + 1210)
        self.assertTrue(self.rows('WARN SECTOR_SAVES not_whole steps=1200 '), self.rows('SECTOR_SAVES'))
        self.assertFalse(self.rows('SECTOR_SAVES called_off'))
        self.assertEqual(len(list(self.lua.globals().calls.values())), 1)

    def test_a_resync_that_has_begun_to_hand_over_is_not_called_off(self):
        """A sector that goes at once is told once: it is the same everywhere only behind the load. MEASURED in s70-new: 1,010
        steps for all, the first one after some 550."""
        self.player_session()
        self.owners()
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(301 + 900)   # none for longer than the 600 steps of before
        self.assertFalse(self.rows('WARN SECTOR_SAVES'))
        self.lua.execute("left=3")
        self.to(301 + 1210)
        self.assertTrue(self.rows('WARN SECTOR_SAVES not_whole steps=1200 left=3 '), self.rows('SECTOR_SAVES'))
        self.assertFalse(self.rows('SECTOR_SAVES called_off'))
        self.assertEqual(len(list(self.lua.globals().calls.values())), 1)

    def test_the_split_or_not_goes_with_the_request(self):
        """What becomes of a resync whose sectors do not come together is the same on every client, so all hear it."""
        start = SOURCE.index(' function ticklog.desync_save(')
        names = LuaRuntime().execute(
                            "local ticklog,M={},{spec={save=true},save_asks={}}\n" + SOURCE[start:SOURCE.index('\n end\n', start) + 5] +
                            "\nticklog.desync_save(90,100,'apart');ticklog.desync_save(100,100,'resync');ticklog.desync_save(90,100)\n"
                            "local names={};for i,a in ipairs(M.save_asks) do names[i]=a.file..' '..a.name..' '..tostring(a.press) end\n"
                            "return table.concat(names,'|')")
        self.assertEqual(names, 'desync desync-apart 100|desync desync 100|desync desync-split nil')

    def press(self, possible='true', word="'1'"):
        """The host's Resync on the page of this client (the host here), in a game with sectors shared out."""
        self.lua.execute("X4LAN_CONFIG.lobby={};X4LAN_CONFIG.native_gate_host_slot=2;X4LAN_RESYNC_WORD=nil;"
                         f"possible={possible};IsSavingPossible=function() return possible end")
        self.to(100)
        self.assertTrue(self.lua.eval('X4LAN_RESYNC_UI.start()'), self.rows('RESYNC'))
        self.lua.execute(f'X4LAN_RESYNC_WORD={word}')

    def raised(self):
        return [one for one in self.lua.globals().raised.values() if one.startswith('X4LAN_Saves/Request/')]

    def test_a_press_while_x4_cannot_save_touches_no_sector_until_it_can(self):
        """s73-new, 25 Dec: a call kept X4 from saving for 2,200 steps BEHIND the collecting, where only a load helps."""
        self.player_session()
        self.owners()
        self.press(possible='false')
        self.to(900)
        self.assertEqual((self.raised(), self.shut(), self.rows('DESYNC_SAVE asked')), ([], [], []))
        put_off = self.rows('PLAYER_SAVE postponed')
        self.assertEqual(len(put_off), 2, put_off)          # said again after 600 steps
        self.assertEqual({rejoin.SAVE_PUT_OFF.search(row).group(1) for row in put_off}, {'call'})
        self.assertIn('once it is over', rejoin.save_put_off('call'))
        self.lua.execute('possible=true')
        self.to(901)
        self.assertEqual(self.raised(), ['X4LAN_Saves/Request/2/desync/desync'])
        asked = self.rows('DESYNC_SAVE asked')
        self.assertTrue(len(asked) == 1 and rejoin.SECTORS_ASKED.search(asked[0]) and rejoin.SAVE_ASKED.search(asked[0]), asked)
        self.to(1000)
        self.assertEqual(len(self.raised()), 1)

    def test_a_press_that_is_cancelled_or_unheard_takes_no_sectors(self):
        """Nobody would load its save, and behind the quick collecting the worlds are the same again only with a load."""
        self.player_session()
        self.owners()
        self.press(possible='false')
        self.to(150)
        self.lua.execute('X4LAN_RESYNC_WORD=nil;possible=true')
        self.to(1200)
        self.assertEqual((self.raised(), len(self.rows('PLAYER_SAVE dropped name=desync-t100 slot=2 why=cancelled'))), ([], 1))
        self.setUp()
        self.player_session()
        self.owners()
        self.press(word='nil')          # the launcher's word never comes
        self.to(990)
        self.assertEqual((self.raised(), self.rows('PLAYER_SAVE dropped')), ([], []))
        self.to(1010)
        self.assertEqual((self.raised(), len(self.rows('PLAYER_SAVE dropped name=desync-t100 slot=2 why=no_word'))), ([], 1))
        self.setUp()
        self.player_session()           # no sectors shared out: as ever, at once
        self.press(possible='false', word='nil')
        self.to(101)
        self.assertEqual(len(self.raised()), 1)
        self.assertNotIn('sectors=1', self.rows('DESYNC_SAVE asked')[0])

    def test_the_splits_own_save_takes_the_sectors_the_proved_way(self):
        """main, 25 Dec: nobody loads it at once, and the quick way parts a game that had only a false alarm."""
        self.player_session()
        self.owners()
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|desync|desync-split');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(700)
        self.assertEqual([one.split('@')[0] for one in self.shut()], ['save:3'])
        self.assertFalse(self.rows('check=short'))
        self.assertTrue(self.rows('PLAYER_SAVE reached name=desync slot=2 file=desync'))
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|desync|desync-apart');events['X4LAN_Saves.RequestTime'](nil,20)")
        self.to(1100)                   # the host's press behind it: quickly from there on
        self.assertEqual([one.split('@')[0] for one in self.shut()], ['save:3', 'save:2'])

    def test_the_sectors_stay_together_as_long_as_the_hosts_save_is_tried(self):
        """s73-new, 25 Dec: they went back to their owners 900 steps on while X4 still refused the save. Made then, it holds old
        orders for the ships of every shared sector."""
        self.player_session()
        self.owners()
        self.press()
        # X4 refuses every try; the click of a hold comes back to every client, as the wire does it
        self.lua.execute("""refuses=true
          stand_in.save_result=function() local t=save_text:match('^armed|(%d+)')
            if not t or tonumber(t)>=state.issued then return save_text end
            return refuses and 'failed|'..t..'|0|-|0|is_saving_possible_9' or 'done|'..t..'""" + DONE + """' end
          local raise=AddUITriggeredEvent
          AddUITriggeredEvent=function(screen,control,param) raise(screen,control,param)
            if type(param)=='table' and param.name=='desync-hold' then
              events['X4LAN_Saves.Request'](nil,param.slot..'|'..param.file..'|'..param.name)
              events['X4LAN_Saves.RequestTime'](nil,game_time) end end""")
        self.to(101)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(400)
        self.lua.execute("whole='1'")
        self.to(3000)
        self.assertGreater(len(self.rows('PLAYER_SAVE_RETRY')), 100)
        self.assertEqual((self.shut(), self.rows('SECTOR_SAVES open')), (['save:2@301'], []))
        held = len(self.rows('SECTOR_SAVES held'))
        self.assertGreaterEqual(held, 3)
        self.lua.execute('refuses=false')
        self.to(4300)                   # made: the owners come back 900 steps behind the last hold, and nobody asks again
        self.assertEqual(len(self.rows('PLAYER_SAVE saved name=desync-t')), 1)
        self.assertEqual(len(self.rows('SECTOR_SAVES open')), 1)
        self.assertLessEqual(len(self.rows('SECTOR_SAVES held')), held + 1)

    def test_no_other_client_than_the_host_keeps_the_sectors_together(self):
        self.player_session()
        self.owners()
        self.lua.execute("X4LAN_CONFIG.native_gate_host_slot=1;whole='1'")
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10);"
                         "stand_in.save_result=function() local t=save_text:match('^armed|(%d+)');"
                         "return t and tonumber(t)<state.issued and 'failed|'..t..'|0|-|0|is_saving_possible_9' or save_text end")
        self.to(1400)
        self.assertEqual((self.raised(), len(self.rows('SECTOR_SAVES open'))), ([], 1))


    def test_a_resync_of_a_game_in_sync_is_called_off_after_a_minute(self):
        """main, 25 Dec: not done after 60 s, it is called off with one chat line, and the game goes on. The launcher lets the
        press go by the save's row; its word is what says the line."""
        self.player_session()
        self.lua.execute("local gate=package.loadlib('gate')();said={};gate.sync_view=function() return view end")
        self.owners()
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(301 + 1199)
        self.assertEqual((self.shut(), self.rows('SECTOR_SAVES called_off')), (['save:2@301'], []))
        self.to(301 + 1201)
        self.assertEqual(len(self.rows('WARN SECTOR_SAVES called_off steps=1200 left=139 at=1501 took=812 full=5/4/3/2/1 longest=97')), 1,
                         self.rows('SECTOR_SAVES'))
        self.assertEqual(self.shut(), ['save:2@301', 'save:0@1501'])
        row = [row for row in self.rows('PLAYER_SAVE_FAILED') if ' why=sectors ' in row]
        self.assertEqual(len(row), 1, self.rows('PLAYER_SAVE'))
        self.assertEqual(rejoin.SAVE_TROUBLE.search(row[0]).group(1, 3), ('FAILED', 'sectors'))
        self.assertIn('within a minute', self.lua.globals().X4LAN_RESYNC_OFF)
        self.assertFalse([n for n in self.lua.globals().notices.values() if 'could not be saved' in n])
        self.to(4000)   # nothing is saved, and nothing waits
        self.assertEqual((list(self.lua.globals().calls.values()), len(self.shut())), ([], 2))
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,75)")
        self.lua.execute("whole='1'")
        self.to(4600)   # the next press works
        self.assertEqual((self.shut()[2].split('@')[0], len(list(self.lua.globals().calls.values()))), ('save:2', 1), self.shut())

    def test_a_test_game_has_its_first_resync_called_off_early_and_the_next_one_not(self):
        """native_gate_sector_saves_quick: 48 steps behind the shut every sector is told and none handed over (MEASURED in
        s82c-busy), which no player's slow PC would show us in a test game."""
        self.lua.execute('X4LAN_CONFIG.native_gate_sector_saves_quick=48')
        self.player_session()
        self.owners()
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(301 + 47)
        self.assertFalse(self.rows('WARN SECTOR_SAVES'))
        self.to(301 + 50)
        self.assertEqual(len(self.rows('WARN SECTOR_SAVES called_off steps=48 left=139 at=349 ')), 1, self.rows('SECTOR_SAVES'))
        self.assertEqual(self.shut(), ['save:2@301', 'save:0@349'])
        self.to(3000)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,60)")
        self.to(3000 + 900)   # the second one has the time of any resync
        self.assertEqual((len(self.shut()), len(self.rows('WARN SECTOR_SAVES'))), (3, 1), self.rows('SECTOR_SAVES'))
        self.lua.execute("whole='1'")
        self.to(3000 + 960)
        self.assertEqual(len(list(self.lua.globals().calls.values())), 1, self.rows('SECTOR_SAVES'))

    def test_an_autosave_that_waits_beside_a_resync_called_off_waits_on(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=3000")
        self.player_session()
        self.owners()
        self.to(3000)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,60)")
        self.to(4900)
        self.assertEqual([one.split('@')[0] for one in self.shut()], ['save:3', 'save:2', 'save:3'], self.shut())
        self.assertEqual(len(self.rows('WARN SECTOR_SAVES called_off')), 1)
        self.assertFalse(self.rows('WARN SECTOR_SAVES not_whole'))
        self.lua.execute("whole='1'")
        self.to(5100)   # no word that it was made: it is over all the same
        self.assertEqual(self.shut()[3:], ['save:0@5001'], self.rows('SECTOR_SAVES'))

    def autosave(self, whole):
        """A session with owners at step 2,980, its autosave (3,000) waits since 2,971. X4 makes a save when it is due, unless
        `refuses`. `whole`: all have told all."""
        self.lua.execute("X4LAN_CONFIG.native_gate_save_every=3000")
        self.player_session()
        self.owners(whole)
        self.lua.execute("""refuses=false
          package.loadlib('gate')().save_result=function() local t=save_text:match('^armed|(%d+)')
            if not t or tonumber(t)>=state.issued then return save_text end
            return refuses and 'failed|'..t..'|0|-|0|is_saving_possible_9' or 'done|'..t..'""" + DONE + "' end")
        self.to(2980)

    def test_what_is_told_for_an_autosave_is_over_right_behind_it(self):
        """No sector's people may end what they do for a hand-over while the save is near, so that must not last."""
        self.autosave('0')
        self.to(3700)
        self.assertEqual((self.shut(), self.rows('PERIODIC_SAVE armed')), (['save:3@2971'], []))
        self.lua.execute("whole='1'")
        self.to(3760)
        saved = self.rows('PERIODIC_SAVE saved tick=')
        self.assertEqual(len(saved), 1, self.rows('PERIODIC_SAVE'))
        opened = int(self.shut()[1].split('@')[1])
        self.assertTrue(self.shut()[1].startswith('save:0@') and 0 < opened - int(saved[0].split('tick=')[1].split()[0]) <= 4,
                        (self.shut(), saved))
        self.to(4600)
        self.assertEqual(len(self.shut()), 2, self.shut())

    def test_a_save_that_comes_late_has_all_told_anew(self):
        """v3-scripts, 25 Dec: what was told for it grows old, for the owners go on. Player 1 is in the suit when all is told."""
        self.autosave('0')
        self.suit(True)
        self.lua.execute("whole='1'")
        self.to(3300)
        self.assertEqual([one.split('@')[0] for one in self.shut()], ['save:3', 'save:0'])
        self.assertEqual(self.rows('PERIODIC_SAVE armed'), [])
        self.lua.execute("whole='0'")
        self.suit(False)
        self.to(6200)
        self.assertEqual([one.split('@')[0] for one in self.shut()], ['save:3', 'save:0', 'save:3'], self.rows('PERIODIC_SAVE'))
        self.assertEqual(self.rows('PERIODIC_SAVE armed'), [])
        self.lua.execute("whole='1'")
        self.to(6260)
        self.assertEqual(len(self.rows('PERIODIC_SAVE saved tick=')), 1, self.rows('PERIODIC_SAVE'))

    def test_a_splits_save_that_x4_refuses_is_told_anew_in_a_hurry(self):
        """It is tried every 20 steps; what it waits for must not take 700 steps each time."""
        self.autosave('1')
        self.to(3200)
        first = len(self.shut())
        self.lua.execute("refuses=true;events['X4LAN_Saves.Request'](nil,'2|desync|desync-split')"
                         ";events['X4LAN_Saves.RequestTime'](nil,62)")
        self.to(4200)
        own = [one.split('@')[0] for one in self.shut()[first:]]
        self.assertEqual((own[0], set(own[1:]) - {'save:0'}), ('save:3', {'save:4'}), own)
        tries = len(self.rows('PLAYER_SAVE_RETRY'))
        self.assertGreater(tries, 2 * own.count('save:4'), own)
        self.lua.execute("refuses=false")
        self.to(4500)
        self.assertEqual(len(self.rows('PLAYER_SAVE saved name=')), 1, self.rows('PLAYER_SAVE'))

    def test_a_resync_behind_a_told_autosave_waits_for_its_own_hand_over(self):
        """All was told for the autosave; that is no hand-over, and a resync's save made on it had old orders in it."""
        self.autosave('1')
        self.lua.execute("refuses=true;events['X4LAN_Saves.Request'](nil,'1|desync|desync')"
                         ";events['X4LAN_Saves.RequestTime'](nil,56.5)")
        self.to(2985)
        self.lua.execute("whole='0'")
        self.to(3700)
        self.assertEqual([one.split('@')[0] for one in self.shut()][-1], 'save:2', self.shut())
        self.assertFalse(self.rows('PLAYER_SAVE armed'), self.rows('PLAYER_SAVE'))
        self.lua.execute("whole='1';refuses=false")
        self.to(3800)
        self.assertEqual(len(self.rows('PLAYER_SAVE saved name=')), 1, self.rows('PLAYER_SAVE'))

    def test_a_save_is_waited_for_in_the_old_way_or_the_new_one(self):
        """An autosave's sectors stay where they are (save:3), a resync's are handed over (save:2). 'home': both are handed
        over; 'round': both stay."""
        for way, own in (('home', ['save:1', 'save:2']), ('round', ['save:3', 'save:4'])):
            with self.subTest(way):
                self.setUp()
                self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}}"
                                 f";X4LAN_CONFIG.native_gate_save_every=3000;X4LAN_CONFIG.native_gate_sector_saves='{way}'")
                self.player_session()
                self.owners()
                self.to(3000)
                self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync')"
                                 ";events['X4LAN_Saves.RequestTime'](nil,60)")
                self.to(3400)
                self.assertEqual([one.split('@')[0] for one in self.shut()], own, self.shut())

    def test_without_owners_or_switched_off_nothing_waits(self):
        for off in ('native_gate_sector_owner=nil', 'native_gate_sector_saves=false'):
            with self.subTest(off):
                self.setUp()
                self.player_session()
                self.owners()
                self.lua.execute('X4LAN_CONFIG.' + off)
                self.to(100)
                self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');"
                                 "events['X4LAN_Saves.RequestTime'](nil,10)")
                self.to(361)
                self.assertEqual((self.shut(), len(list(self.lua.globals().calls.values()))), ([], 1))

    def test_the_splits_save_waiting_says_so_without_a_restart(self):
        """9 Dec: nothing restarts by itself any more; the save asked at the split, refused during a call, says what it
        waits for without speaking of a restart or of play being lost."""
        self.player_session()
        self.lua.execute("local gate=package.loadlib('gate')();gate.md_fullscreen_owner=function() return 0 end")
        self.to(100)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='failed|361|0|-|0|is_saving_possible_9'")
        self.to(362)
        said = [n for n in self.lua.globals().notices.values() if 'save of the game waits' in n]
        self.assertEqual(len(said), 1)
        self.assertIn('the call or cutscene playing', said[0])
        self.assertNotIn('not kept', said[0])

    def test_a_persons_save_from_the_menu_is_a_save_of_the_session(self):
        self.player_session()
        self.to(100)
        self.lua.execute("SaveGame('save_003','My save #3')")   # the menu's callbackSave: held by the Lua guard
        g = self.lua.globals()
        self.assertEqual(g.native_saves, 0)
        self.assertEqual(list(g.raised.values()), ['X4LAN_Saves/Request/2/save_003/My_save__3'])
        self.assertTrue(self.rows('PLAYER_SAVE asked from=menu file=save_003 name=My_save__3 slot=2 ok=true at=100'))
        self.lua.execute("SaveGame('save_004','again')")       # one at a time
        self.assertEqual(len(g.raised), 1)
        # every client's MD answers at the apply tick: the request, then its game time
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|save_003|My_save__3');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(101)
        self.assertTrue(self.rows('PLAYER_SAVE reached name=My_save__3 slot=2 file=save_003 age=10 due=301 save=361 at=101'),
                        self.rows('PLAYER_SAVE'))
        self.to(336)
        self.assertEqual(list(g.calls.values()), ['361,fake/45841/save,0'])
        self.assertEqual(len(self.rows('SAVE_SLOT name=My_save__3-t361 tick=361')), 2)
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=My_save__3-t361 tick=361 file=mpsave/s361.xml.gz bytes=1234 sha256=' + 'ab' * 32 +
                                  ' ms=2500 slot=2 save=save_003 at=362'))
        # on the client of the person who asked: kept for everyone, and where (saves-1)
        self.assertIn('Saved for everyone: My_save__3 (Multiplayer page, Continue a game)', list(g.notices.values()))
        self.assertFalse(self.rows('ERROR'))

    def test_the_host_left_save_is_not_held_back_by_the_host_who_quit_on_foot(self):
        """7 Dec playtest: the host-left save (native_gate_host_left) is a person's save, and a person's save waits while
        player 1 walks (with native_gate_save_p1_foot=false, the rule before 677524bda; by default a save no longer waits for
        player 1 on foot). Player 1 who was dropped by the relay (quit, left) holds nothing back; one who still plays does."""
        self.player_session()
        self.lua.execute("X4LAN_CONFIG.native_gate_save_p1_foot=false")
        g = self.lua.globals()
        self.lua.execute("walking[1]=true;status_text='armed=1 dropped=1 drop1=200';"
                         "stand_in.pilot_inputs_status=function() return status_text end")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|hostleft|host-left');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(336)
        self.assertEqual(list(g.calls.values()), ['361,fake/45841/save,0'])
        self.assertFalse(self.rows('postponed'))
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=host-left-t361 tick=361 file=mpsave/s361.xml.gz'))
        # dropped only from a later tick: player 1 still walks at this save's tick, so it waits as before
        self.lua.execute("status_text='armed=1 dropped=1 drop1=5000'")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|save|later');events['X4LAN_Saves.RequestTime'](nil,20)")
        self.to(1000)
        self.assertTrue(self.rows('PLAYER_SAVE postponed name=later-t'))

    def test_the_whole_probe_sees_the_host_leave_and_asks_for_the_save(self):
        """The host-left watch in the whole probe (its onUpdate), not the menu block alone: the gate's drop mask names
        slot 1 and player 2 (the lowest still there) asks for the host-left save as a click."""
        self.player_session()
        g = self.lua.globals()
        self.lua.execute("state.dropped=0;X4LAN_CONFIG.native_gate_clients=2")
        self.to(50)
        self.assertFalse(self.rows('HOST_LEFT_SEEN'))
        self.lua.execute('state.dropped=1')
        self.to(60)
        self.assertTrue(self.rows('HOST_LEFT_SEEN slot=2 mask=1 lowest=2'), [r for r in g.logs.values() if 'MP_MENU' in r or 'HOST' in r][:5])
        self.assertTrue(self.rows('HOST_LEFT_SAVE asked slot=2'))

    def test_a_save_asked_before_the_controls_first_step_is_asked_behind_it(self):
        """srv-new-3, 28 Dec: the friends' reload was pressed at step 25 of a session whose clicks count from step 40 on. The
        save's click was refused, its row said ok=true, and the launcher gave the reload up 30 s later."""
        self.player_session()
        self.lua.execute("state.dropped=0;X4LAN_CONFIG.native_gate_clients=2;X4LAN_CONFIG.native_gate_pilot_window={40,9000}")
        self.to(20)
        self.lua.execute('state.dropped=1')
        self.to(40)
        self.assertTrue(self.rows('HOST_LEFT_SEEN slot=2'))
        self.assertFalse(self.rows('HOST_LEFT_SAVE asked'))
        self.to(41)
        self.assertEqual(len(self.rows('HOST_LEFT_SAVE asked slot=2')), 1)
        self.to(80)
        self.assertEqual(len(self.rows('HOST_LEFT_SAVE asked slot=2')), 1)

    def test_another_players_save_is_said_here_with_who_saved_it_and_load_stays_off(self):
        """saves-1 (11 Dec, 0.26.5.5: "when they save the game it doesn't show up"): a save another player asked for is
        made here too and this player is told who saved it, its name and where it is kept."""
        self.player_session()
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|quicksave|quicksave');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        g = self.lua.globals()
        self.assertTrue(self.rows('PLAYER_SAVE saved name=quicksave-t361'))
        notices = list(g.notices.values())
        self.assertNotIn('Saved for everyone: quicksave (Multiplayer page, Continue a game)', notices)   # player 1's own line
        self.assertIn('Player 1 saved the game for everyone: quicksave (Multiplayer page, Continue a game)', notices)
        loads = g.native_loads   # the probe's own load of the session save at the boot
        self.lua.execute("LoadGame('save_003');LoadGame('save_003')")
        self.assertEqual(g.native_loads, loads)
        said = [n for n in g.notices.values() if 'loading a saved game is off' in n]
        self.assertEqual(said, ['loading a saved game is off during a multiplayer game: its saves are on the Multiplayer page '
                                '(Continue a game)'])

    def test_a_third_players_typed_save_is_said_by_its_chat_name_on_every_other_client(self):
        """Slot 3 saves from the menu with a typed name: slot 2 (this client) makes the same save under the same name and
        names slot 3 by its chat name."""
        self.player_session()
        self.lua.execute("X4LAN_CHAT={name='Ana',section={names={[3]='Cleo'},name_of=function(k) return k==3 and 'Cleo' or 'Player '..k end}}")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'3|save_002|Our_base');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        g = self.lua.globals()
        self.assertTrue(self.rows('PLAYER_SAVE saved name=Our_base-t361 tick=361 file=mpsave/s361.xml.gz'))
        self.assertTrue(self.rows(' slot=3 save=save_002 at=362'))
        self.assertIn('Cleo saved the game for everyone: Our_base (Multiplayer page, Continue a game)', list(g.notices.values()))

    def test_a_save_asked_while_another_is_on_its_way_is_told_when_that_one_is_kept(self):
        """Two players press Save close together: one save of the game is made (one person's save at a time); the second
        asker is told that the save made is theirs too, not left at "saving..."."""
        self.player_session()
        self.to(100)
        self.lua.execute("SaveGame('save_003','mine')")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|quicksave|quicksave');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|save_003|mine');events['X4LAN_Saves.RequestTime'](nil,10.5)")
        self.to(101)
        self.assertTrue(self.rows('PLAYER_SAVE dropped name=mine slot=2 why=one_on_its_way'), self.rows('PLAYER_SAVE'))
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        g = self.lua.globals()
        self.assertIn('Player 1 saved the game for everyone: quicksave (your save is this one) (Multiplayer page, Continue a game)',
                      list(g.notices.values()))

    def test_the_games_own_saves_are_not_said_as_a_players_save(self):
        """The split's save (and the host-left and long-game saves) have their own lines: no "saved the game" line for
        the other players."""
        self.player_session()
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|desync|desync');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=desync-t361'))
        self.assertFalse([n for n in self.lua.globals().notices.values() if 'saved the game' in n])

    def test_a_save_after_the_sessions_end_is_guarded_before_x4_writes_it(self):
        """The session has ended: X4 writes the save by itself, past the session's own way. gate.save_ready comes first (a
        number that is none would end X4); a gate without it, or one where it fails, still saves."""
        self.player_session()
        self.lua.execute("""order={};X4LAN_ENDED_SAVE=function() return 'over' end
          package.loadlib('gate')().save_ready=function() order[#order+1]='ready' return 69 end""")
        self.to(100)
        for ready, guarded in (('', 69), ("package.loadlib('gate')().save_ready=nil", 0)):
            self.lua.execute(ready)
            self.lua.execute("SaveGame('save_003','mine')")
            self.assertTrue(self.rows('LOCAL_SAVE written name=mine-t100')[-1].endswith(f' ok=true at=100 guarded={guarded}'),
                            self.rows('LOCAL_SAVE'))
        g = self.lua.globals()
        self.assertEqual((g.native_saves, list(g.order.values())), (2, ['ready']))

    def test_a_question_on_the_monitor_does_not_cost_the_save_after_the_sessions_end(self):
        """X4 allows no save while a message with a question stands on this monitor: gate.save_ready takes it out of X4's
        word, and X4 is asked once more. Whatever else X4 says no for still says no."""
        self.player_session()
        self.lua.execute("""order={};X4LAN_ENDED_SAVE=function() return 'over' end
          IsSavingPossible=function() return order[1]~=nil and not talk end
          package.loadlib('gate')().save_ready=function() order[#order+1]='ready' return 69 end""")
        self.to(100)
        self.lua.execute("SaveGame('save_003','mine')")
        self.assertIn(' ok=true at=100 ', self.rows('LOCAL_SAVE written name=mine-t100')[-1])
        self.lua.execute("talk=true;SaveGame('save_003','mine')")
        self.assertIn(' ok=false why=not_possible at=100 ', self.rows('LOCAL_SAVE written name=mine-t100')[-1])
        self.assertEqual(self.lua.globals().native_saves, 1)

    def test_without_saves_a_person_is_told(self):
        self.player_session('false')
        self.to(100)
        self.lua.execute("SaveGame('save_003','x')")
        g = self.lua.globals()
        self.assertEqual((g.native_saves, len(g.raised)), (0, 0))
        self.assertTrue(self.rows('PLAYER_SAVE refused why=off from=menu at=100'))
        self.assertIn('saving is off in this game (a Linux PC)', list(g.notices.values()))

    def test_the_session_pages_save_game_is_a_save_of_the_session_and_says_saved(self):
        """Save game on the Multiplayer session page (X4LAN_MP_SAVES.mp_save, the button's own call): the person's save
        path, and the page's status line follows it (saving, then saved with its name)."""
        self.player_session()
        self.to(100)
        g = self.lua.globals()
        self.assertEqual(self.lua.eval("X4LAN_MP_SAVES.mp_save_look()"), 'can=true autosave=off mine=-')
        self.lua.execute("X4LAN_MP_SAVES.mp_save({100,'mp_save','Before the gate'})")
        self.assertEqual(list(g.raised.values()), ['X4LAN_Saves/Request/2/save/Before_the_gate'])
        self.assertTrue(self.rows('PLAYER_SAVE asked from=page file=save name=Before_the_gate slot=2 ok=true at=100'))
        self.assertEqual(self.lua.eval("X4LAN_MP_SAVES.mp_save_look()"), 'can=true autosave=off mine=Before_the_gate:saving')
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|save|Before_the_gate');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(361)
        self.lua.execute("save_text='done|361" + DONE + "'")
        self.to(362)
        self.assertTrue(self.rows('PLAYER_SAVE saved name=Before_the_gate-t361 tick=361'))
        self.assertEqual(self.lua.eval("X4LAN_MP_SAVES.mp_save_look()"), 'can=true autosave=off mine=Before_the_gate:saved')
        self.assertTrue(self.rows('MP_MENU_SAVE name=Before_the_gate ok=true'))

    def test_the_autosave_interval_changes_for_every_client_at_one_tick(self):
        """Autosave on the page: the request goes the person's save path (file 'autosave'); every client hears it in the
        same frame and changes the interval at one tick from its game time; no save is made for it; Off stops them."""
        self.lua.execute("X4LAN_CONFIG.native_gate_save_every=300")
        self.player_session()
        self.to(100)
        g = self.lua.globals()
        self.assertEqual(self.lua.eval("X4LAN_MP_SAVES.mp_save_look()"), 'can=true autosave=0.083333333333333 mine=-')
        self.lua.execute("X4LAN_MP_SAVES.mp_autosave({100,'mp_autosave','m10'})")
        self.assertEqual(list(g.raised.values()), ['X4LAN_Saves/Request/2/autosave/m10'])
        self.assertTrue(self.rows('AUTOSAVE asked from=page every=m10 slot=2 ok=true at=100'))
        self.lua.execute("X4LAN_MP_SAVES.mp_autosave({100,'mp_autosave','m7'})")   # not a choice of the page
        self.assertEqual(len(g.raised), 1)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'2|autosave|m10');events['X4LAN_Saves.RequestTime'](nil,10)")
        self.to(101)
        self.assertTrue(self.rows('AUTOSAVE reached every=m10 slot=2 due=361 at=101'), self.rows('AUTOSAVE'))
        self.to(360)
        self.assertEqual(len(self.rows('PERIODIC_SAVE every=')), 0)
        self.to(361)
        self.assertTrue(self.rows('PERIODIC_SAVE every=36000 at=361'))
        self.assertIn('Autosave every 10 minutes (Player 2)', list(g.notices.values()))
        self.assertEqual(self.lua.eval("X4LAN_MP_SAVES.mp_save_look()"), 'can=true autosave=10 mine=-')
        self.assertFalse(self.rows('PLAYER_SAVE reached'))   # a setting, not a save
        arms = len(g.calls)
        self.lua.execute("events['X4LAN_Saves.Request'](nil,'1|autosave|off');events['X4LAN_Saves.RequestTime'](nil,15)")
        self.to(800)
        self.assertTrue(self.rows('PERIODIC_SAVE every=off'))
        self.to(36030)
        self.assertEqual(len(g.calls), arms)   # off: no save armed any more
        self.assertFalse(self.rows('AUTOSAVE_FAILED'))

    def test_a_saves_slot_rows_name_each_players_chat_name(self):
        """SAVE_SLOT chat=: the chat section's name of each slot (percent-encoded), '-' for none or the default name."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300")
        self.lua.execute("X4LAN_CHAT={name='Ana',section={names={[1]='Ana',[2]='Tobi Kurz',[3]='Player 3'}}};"
                         "X4LAN_CHAT_CORE={default_name=function(k) return 'Player '..k end,"
                         "pct=function(s) return (s:gsub('[^%w%._~%-]',function(c) return string.format('%%%02X',c:byte()) end)) end}")
        self.start()
        self.to(270)
        rows = self.rows('SAVE_SLOT name=periodic-t300 tick=300')
        self.assertTrue(any(' slot=1 ' in r and ' chat=Ana post=- aboard=- at=' in r for r in rows), rows)
        self.assertTrue(any(' slot=2 ' in r and ' chat=Tobi%20Kurz post=- aboard=- at=' in r for r in rows), rows)

    def test_a_saves_slot_rows_name_a_slots_post(self):
        """SAVE_SLOT post=: the secondary control post a slot 2..N sits at (gate.pilot_slot_post), '-' for none; slot 1's
        is X4's own player's, in the save itself."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300;"
                         "stand_in.pilot_slot_post=function(k) assert(k>=2);if k==2 then return 'gunnercontrol' end end")
        self.start()
        self.to(270)
        rows = self.rows('SAVE_SLOT name=periodic-t300 tick=300')
        self.assertTrue(any(' slot=1 ' in r and ' post=- aboard=- at=' in r for r in rows), rows)
        self.assertTrue(any(' slot=2 ' in r and ' post=gunnercontrol aboard=- at=' in r for r in rows), rows)

    def test_a_saves_rows_name_the_blueprints_of_a_slots_own_library(self):
        """Own companies, 25 Dec: a save made while anybody is on foot has no player object of the slots 2..N, so their
        blueprints stand in rows behind the slot's own, 50 in each."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300;"
                         "LONG=string.rep('x',47);stand_in.research_list=function(k,what) assert(k>=2);if what~=1 then return '',0 end;"
                         "local t={};for i=1,119 do t[i]='bp_'..i end;t[120]=LONG;return table.concat(t,','),COUNT or 120,'blueprints' end")
        self.start()
        self.to(270)
        rows = self.rows('SAVE_SLOT_BLUEPRINTS name=periodic-t300 tick=300')
        self.assertEqual([re.search(r' slot=(\d) part=(\S+) of=(\d+) ', r).groups() for r in rows], [('2', f'{i}/3', '119') for i in (1, 2, 3)])
        self.assertIn(' wares=bp_1,bp_2,', rows[0])
        self.assertTrue(re.search(r',bp_119 at=\d+$', rows[2]), rows[2])
        at = [i for i, x in enumerate(self.lua.globals().logs.values()) if 'SAVE_SLOT name=periodic-t300 tick=300 slot=2' in x or 'SAVE_SLOT_BLUEPRINTS' in x]
        self.assertEqual(len(at), 4)
        self.assertIn('SAVE_SLOT name=', list(self.lua.globals().logs.values())[at[0]])   # the slot's row first

    def test_blueprints_that_were_not_all_read_are_an_error_and_an_older_gate_writes_none(self):
        for answer, want in (("'bp_1,bp_2',3,'blueprints'", ' part=1/1 of=2 wares=error '), ("'research_x',7", None), ("'',0,'blueprints'", None), ("nil", None)):
            with self.subTest(answer):
                self.setUp()
                self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300;"
                                 "stand_in.research_list=function(k,what) return %s end" % answer)
                self.start()
                self.to(270)
                rows = self.rows('SAVE_SLOT_BLUEPRINTS')
                self.assertEqual(len(rows), 1 if want else 0, rows)
                if want:
                    self.assertIn(want, rows[0])

    def test_a_saves_rows_name_the_stations_a_company_remembers(self):
        """Own companies, row 544: X4 gives player 1 alone this list back behind a load. Rows of 100; none remembered is said, too."""
        for count, want in ((250, [('2', f'{i}/3', '250') for i in (1, 2, 3)]), (0, [('2', '1/1', '0')])):
            with self.subTest(count):
                self.setUp()
                self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300;"
                                 "X4LAN_CONFIG.native_gate_player_identity_plan=X4LAN_CONFIG.native_gate_player_identity_plan or {};"
                                 "X4LAN_CONFIG.native_gate_player_identity_plan.mode='factions';"
                                 "stand_in.company_prices=function(k,part) local t={};for i=(part-1)*100+1,math.min(part*100,%d) do "
                                 "t[#t+1]=string.format('%%x:40e8fac78f4aef16',i) end;return table.concat(t,' '),%d end" % (count, count))
                self.start()
                self.to(270)
                rows = self.rows('SAVE_SLOT_PRICES name=periodic-t300 tick=300')
                self.assertEqual([re.search(r' slot=(\d) part=(\S+) of=(\d+) ', r).groups() for r in rows], want)
                self.assertIn(' prices=1:40e8fac78f4aef16,2:40e8fac78f4aef16,' if count else ' prices=none at=', rows[0])

    def test_bad_config_is_refused_at_load(self):
        for value in ("{save=true}", "{save=1,watch={{'a',1,2}}}", "{save=true,watch={{'a b',1,2}}}", "{save=true,watch={{'a',1,9}}}"):
            self.setUp()
            self.lua.execute('X4LAN_CONFIG.native_gate_milestones=' + value)
            with self.assertRaisesRegex(LuaError, 'native_gate_milestones'):
                self.lua.execute(SOURCE)
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='x',slots={[2]={inventory={{'a b',1}}}}}")
        with self.assertRaisesRegex(LuaError, 'native_gate_continue'):
            self.lua.execute(SOURCE)

    def test_a_continued_session_claims_the_saved_owners_and_gives_the_inventory(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='terran_cadet-M1-slot2',slots={[2]={inventory={{'weapon_x',2}}}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.start()
        self.to(2)
        self.assertTrue(self.rows('SAVE_OWNERS dump name=terran_cadet-M1-slot2 no_ui_replay at=2'))
        # what the MD dump sends: the saved table (a cue instance as its text, its runtime ID in hex), then the count
        self.lua.execute("events['X4LAN_Milestones.Owner2'](nil,1615001);events['X4LAN_Milestones.Owner2'](nil,'ID: 1615002');"
                         "events['X4LAN_Milestones.Owner1'](nil,77);events['X4LAN_Milestones.Owner2'](nil,'Ch2_Escort<inst:18a6b2>');"
                         "events['X4LAN_Milestones.OwnersEnd'](nil,4)")
        self.to(31)
        self.assertEqual(list(self.lua.globals().claims.values()), [])
        self.to(32)
        self.assertEqual(list(self.lua.globals().claims.values()), ['2:1615001', '2:1615002', '1:77', '2:1615538'])
        self.assertTrue(self.rows('SAVE_OWNERS restored name=terran_cadet-M1-slot2 heard=4 of=4 claimed=4 refused=0 unreadable=0 missions=0/0 '
                                  'ask_failed=0 mission_claimed=0 mission_refused=0 mission_unowned=0 at=32 armed=1 owners=3'))
        self.to(48)
        self.assertEqual(list(self.lua.globals().added.values()), ['weapon_x=2'])
        self.assertTrue(self.rows('CONTINUE_INVENTORY name=terran_cadet-M1-slot2 tick=48 slot=2 wares=1 applied=1 now=weapon_x=2'))
        self.assertFalse(self.rows('ERROR'))

    DIPLOMACY = ("X4LAN_CONFIG.native_gate_diplomacy_company=true;signals={};whose=1;INFLUENCE={[1]=5,[2]=7};AGENTS={[1]=1,[2]=0};"
                 "local C=require('ffi').C;C.GetPlayerInfluence=function() return INFLUENCE[whose] end;"
                 "C.GetNumDiplomacyAgents=function() return AGENTS[whose] end;"
                 "stand_in.mpp_scope=function(k) whose=k;return 1 end;stand_in.mpp_unscope=function() whose=1;return 1 end;")

    def test_influence_is_written_down_before_a_save_with_own_companies(self):
        for mode, kept in (('factions', True), ('coop', False)):
            self.setUp()
            self.lua.execute(self.DIPLOMACY + "X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300")
            self.start()
            self.lua.execute("X4LAN_CONFIG.native_gate_player_identity_plan={mode='%s'}" % mode)
            self.to(270)
            rows = self.rows('SAVE_DIPLOMACY')
            self.assertEqual(len(rows), 1 if kept else 0, rows)
            if kept:   # no UI replay here: the signal has no galaxy, and the row says so
                self.assertTrue(rows[0].endswith('SAVE_DIPLOMACY name=periodic-t300 tick=300 influence=2:failed at=270'), rows)
            self.assertEqual(self.lua.globals().whose, 1)

    def test_a_continued_game_asks_for_each_players_diplomacy(self):
        for mode, slots in (('factions', '1:unread:had=5/1,2:unread:had=7/0'), ('coop', '1:unread:had=5/1')):
            self.setUp()
            self.lua.execute(self.DIPLOMACY + "X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={}};X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
            self.start()
            self.lua.execute("X4LAN_CONFIG.native_gate_player_identity_plan={mode='%s'}" % mode)
            self.to(60)
            rows = self.rows('CONTINUE_DIPLOMACY')
            self.assertEqual(len(rows), 1, rows)
            self.assertTrue(rows[0].endswith('tick=50 slots=' + slots), rows)

    def test_the_players_parked_for_the_session_are_named_to_the_md_once(self):
        """hostslot (7 Dec): a continued game started without some saved players (the relay's stand-ins from tick 0: the
        gate's drop<k>=0, the same on every client) asks the MD at the window's tick 12 to keep their ships whole where
        they are; a later drop (a player who left) is no parked player of the start."""
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000};drops='source=wire dropped=3 drop_skips=9 drop1=0 drop2=700';"
                         "stand_in.pilot_inputs_status=function() return drops end")
        self.start()
        self.to(51)
        self.assertFalse(self.rows('PARKED'))
        self.to(60)
        rows = self.rows('PARKED')
        self.assertEqual(len(rows), 1, rows)
        self.assertTrue(rows[0].endswith('PARKED name=c1-t3600 tick=52 reset=no_ui_replay slots=1:no_ui_replay'), rows)
        # a session without stand-ins: the reset alone (the ships an earlier session parked are the game's again)
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c2-t9000',slots={}};X4LAN_CONFIG.native_gate_pilot_window={40,4000};"
                         "stand_in.pilot_inputs_status=function() return 'source=wire' end")
        self.start()
        self.to(60)
        self.assertTrue(self.rows('PARKED name=c2-t9000 tick=52 reset=no_ui_replay slots=-'), self.rows('PARKED'))

    def test_a_continued_slot_saved_at_a_post_takes_its_first_seat_there(self):
        self.lua.execute("starts={};stand_in.pilot_slot_start_post=function(k,name) starts[#starts+1]=k..':'..name;return 1 end;"
                         "X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={post='gunnercontrol'}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.lua.execute(SOURCE)   # the load: checked, not handed yet (no gate thread then)
        self.assertEqual(list(self.lua.globals().starts.values()), [])
        self.start()               # the first tick
        self.assertEqual(list(self.lua.globals().starts.values()), ['2:gunnercontrol'])
        self.assertTrue(self.rows('CONTINUE_POST slot=2 post=gunnercontrol given=1 at=1'))
        self.to(40)
        self.assertEqual(len(self.lua.globals().starts), 1)   # once
        self.assertFalse(self.rows('ERROR CONTINUE_POST'))
        for refused in ("post='Gunner'", "post=3", "post='a b'", "post='1st'"):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={" + refused + "}}}")
            with self.assertRaisesRegex(LuaError, 'native_gate_continue: the post of slot 2'):
                self.lua.execute(SOURCE)
        self.setUp()   # the gate refuses (its slot already seated, a build without it): loud
        self.lua.execute("stand_in.pilot_slot_start_post=function() return 0 end;"
                         "X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={post='gunnercontrol'}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.start()
        self.assertTrue(self.rows('ERROR CONTINUE_POST refused slot=2 post=gunnercontrol at=1'))

    def test_a_walkers_own_room_and_place_go_into_the_row_behind_the_save(self):
        # The save holds the room of a walker's figure only, which can be another than its player's (25 Dec)
        for place, said in (("return 1.5,-0.25,2,0,1,583382", 'stands=583382:1.5,-0.25,2,0,1'), ('return nil', 'stands=none')):
            with self.subTest(said=said):
                self.setUp()
                self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}};"
                                 "stand_in.pilot_foot_walking=function() return 0 end;"
                                 "stand_in.pilot_foot_place=function(k,where) assert(k==2 and where==0) " + place + " end")
                self.start()
                self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
                self.to(520)   # armed; it stands up before the save's step (a milestone waits for a walker, other saves do not)
                self.lua.execute('stand_in.pilot_foot_walking=function(k) return k==2 and 1 or 0 end')
                self.to(541)
                self.lua.execute(f"save_text='done|541{DONE}'")
                self.to(542)
                rows = self.rows('SAVE_SLOT_AFTER')
                self.assertTrue([x for x in rows if ' slot=2 ' in x and x.endswith(' at=542 ' + said)], rows)

    def test_a_player_the_launcher_left_out_of_a_strangers_ship_has_a_row(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={put_back='stranger'},[3]={}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.start()
        self.to(40)
        self.assertEqual(len(self.rows('PLAYER_PUT ')), 1, self.rows('PLAYER_PUT'))
        self.assertTrue(self.rows('PLAYER_PUT slot=2 way=own_seat why=stranger at=1'))

    def test_a_slots_throttle_goes_into_the_save_and_back_to_its_first_seat(self):
        # X4 writes only its own player's throttle: behind a Resync player 2's ship stood still, player 1's flew on (25 Dec)
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={{'terran_cadet',1,2}}};"
                         "stand_in.pilot_slot_throttle=function(k) if k==2 then return 0.30000001192092896 end end")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Reached1'](nil,10)")
        self.to(541)
        self.lua.execute(f"save_text='done|541{DONE}'")
        self.to(542)
        self.assertTrue(self.rows(' throttle=0.300000012 at=542'), self.rows('SAVE_SLOT_AFTER'))   # nine digits: the same float again
        self.setUp()
        self.lua.execute("starts={};stand_in.pilot_slot_start_throttle=function(k,v,t) starts[#starts+1]=k..':'..v..':'..t;return 1 end;"
                         "X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={throttle=0.25},[3]={}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.start()
        self.assertEqual(list(self.lua.globals().starts.values()), ['2:0.25:0'])
        self.assertTrue(self.rows('CONTINUE_THROTTLE slot=2 open=0.25 given=1 at=1'))
        self.to(40)
        self.assertEqual(len(self.lua.globals().starts), 1)   # once
        self.setUp()   # in travel mode at the save
        self.lua.execute("starts={};stand_in.pilot_slot_start_throttle=function(k,v,t) starts[#starts+1]=k..':'..v..':'..t;return 1 end;"
                         "X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={throttle=1,travel=true},[3]={}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.start()
        self.assertEqual(list(self.lua.globals().starts.values()), ['2:1:1'])
        self.assertTrue(self.rows('CONTINUE_THROTTLE slot=2 open=1 given=1 travel=1 at=1'))
        self.setUp()   # a library without it: said, and the ship waits for its player's hand
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={throttle=1}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.start()
        self.assertTrue(self.rows('CONTINUE_THROTTLE slot=2 open=1 given=0 at=1'))
        for refused in ('1.5', "'1'"):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={throttle=" + refused + "}}}")
            with self.assertRaisesRegex(LuaError, 'native_gate_continue: the throttle of slot 2'):
                self.lua.execute(SOURCE)
        for refused in ('travel=true', 'throttle=1,travel=1'):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={" + refused + "}}}")
            with self.assertRaisesRegex(LuaError, 'native_gate_continue: the travel mode of slot 2'):
                self.lua.execute(SOURCE)

    def test_a_saves_slot_rows_name_a_post_aboard_another_ship(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300;"
                         "stand_in.pilot_slot_aboard=function(k) if k==2 then return 'gunnercontrol',256679 end end")
        self.start()
        self.to(270)
        rows = self.rows('SAVE_SLOT name=periodic-t300 tick=300')
        self.assertTrue(any(' slot=2 ' in r and ' post=- aboard=gunnercontrol:256679 at=270' in r for r in rows), rows)
        self.assertTrue(any(' slot=1 ' in r and ' aboard=- at=270' in r for r in rows), rows)

    def test_a_periodic_save_is_made_while_player_1_is_on_foot(self):
        # 7 Dec: a session starts from such a save with player 1 walking (the gate's pfoot_walking_start)
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300;"
                         "stand_in.pilot_foot_walking=function(k) return k==1 and 1 or 0 end")
        self.start()
        self.to(286)
        self.assertEqual(list(self.lua.globals().calls.values()), ['300,fake/45841/save,0'])
        self.assertFalse(self.rows('PERIODIC_SAVE waits tick=300'))

    def test_a_periodic_save_waits_while_player_1_is_on_foot(self):
        # the rule before 7 Dec (native_gate_save_p1_foot=false): no session starts from a save with player 1 on foot:
        # inside the save's 30 ticks it waits, all of them: it is left out
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300;"
                         "X4LAN_CONFIG.native_gate_save_p1_foot=false;"
                         "walks=true;stand_in.pilot_foot_walking=function(k) return k==1 and walks and 1 or 0 end")
        self.start()
        self.lua.execute("notices={};X4LAN_NATIVE_GATE_DEFAULTS={pending={},notice=function(text) notices[#notices+1]=text end}")
        self.to(285)
        self.assertEqual(list(self.lua.globals().calls.values()), [])
        self.assertEqual(len(self.rows('PERIODIC_SAVE waits tick=300 for=player1_on_foot at=270')), 1)   # said once
        self.assertEqual(sum('autosave waits until player 1 sits' in n for n in self.lua.globals().notices.values()), 1)   # and shown
        self.assertFalse(self.rows('SAVE_SLOT name=periodic-t300'))
        self.lua.execute('walks=false')
        self.to(286)
        self.assertEqual(list(self.lua.globals().calls.values()), ['300,fake/45841/save,0'])

    def test_a_continued_slot_saved_on_foot_or_in_its_suit_starts_there(self):
        config = ("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={foot={room='000000000003eaa7',x=1.5,y=0.25,z=-2.0,fx=1.0,fz=0.0}},"
                  "[3]={suit='000000000003ce11'},[4]={suit=''}}};X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.lua.execute("starts={};stand_in.pilot_slot_start_foot=function(...) starts[#starts+1]='foot:'..table.concat({...},':');return 1 end;"
                         "stand_in.pilot_slot_start_suit=function(k,home) starts[#starts+1]='suit:'..k..':'..home;return 1 end;" + config)
        self.start()
        self.assertEqual(sorted(self.lua.globals().starts.values()),
                         ['foot:2:000000000003eaa7:1.5:0.25:-2:1:0:', 'suit:3:000000000003ce11', 'suit:4:'])
        self.assertTrue(self.rows('CONTINUE_PLACE slot=2 foot room=000000000003eaa7 given=1 at=1'))
        self.assertTrue(self.rows('CONTINUE_PLACE slot=4 suit home=- given=1 at=1'))
        self.to(40)
        self.assertEqual(len(self.lua.globals().starts), 3)   # once
        self.assertFalse(self.rows('ERROR CONTINUE_PLACE'))
        for refused in ("foot={room='x',x=1,y=1,z=1,fx=1,fz=0}", "foot={room='000000000003eaa7',x=1}", "foot=3", "suit='x'", "suit=3",
                        "foot={room='000000000003eaa7',x=1,y=1,z=1,fx=1,fz=0,post='a b'}"):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={" + refused + "}}}")
            with self.assertRaisesRegex(LuaError, 'native_gate_continue: the (place|suit) of slot 2'):
                self.lua.execute(SOURCE)
        self.setUp()   # a gate that refuses, or one without it: loud
        self.lua.execute("stand_in.pilot_slot_start_foot=function() return 0 end;" + config)
        self.start()
        self.assertTrue(self.rows('ERROR CONTINUE_PLACE refused slot=2 foot room=000000000003eaa7 at=1'))

    def test_an_open_slots_saved_inventory_waits_for_its_handover(self):
        """A continued game with slot 2 open (hot join): no player of its own at the window's tick 8, so its saved inventory
        goes to it twelve ticks after its handover (every client), not refused at 48."""
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',slots={[2]={inventory={{'weapon_x',2}}},[3]={inventory={{'weapon_y',1}}}}};"
                         "X4LAN_CONFIG.native_gate_pilot_window={40,4000}")
        self.start()
        self.lua.execute('X4LAN_CONFIG.native_gate_join={absent={2}}')   # (after the load: this stand-in has no join core)
        self.to(48)
        self.assertEqual(list(self.lua.globals().added.values()), ['weapon_y=1'])   # slot 3 there from the start; slot 2 open
        self.assertFalse(self.rows('CONTINUE_INVENTORY_REFUSED'))
        self.lua.execute('X4LAN_CONTINUE_HANDOVER(2,300)')
        self.to(311)
        self.assertEqual(len(self.lua.globals().added), 1)
        self.to(312)
        self.assertEqual(list(self.lua.globals().added.values()), ['weapon_y=1', 'weapon_x=2'])
        self.assertTrue(self.rows('CONTINUE_INVENTORY name=c1-t3600 tick=312 slot=2 wares=1 applied=1'))
        self.lua.execute('X4LAN_CONTINUE_HANDOVER(3,400)')   # a slot not open at the start (a rejoin): nothing again
        self.to(420)
        self.assertEqual(len(self.lua.globals().added), 2)
        # Issue 9: slot 2 drops and joins again in this running session: its player kept the wares, none are added again.
        self.lua.execute('X4LAN_CONTINUE_HANDOVER(2,500)')
        self.to(520)
        self.assertEqual(list(self.lua.globals().added.values()), ['weapon_y=1', 'weapon_x=2'])
        self.assertTrue(self.rows('CONTINUE_INVENTORY name=c1-t3600 tick=512 slot=2 wares=1 applied=0 given_before=1'))

    def test_a_cue_without_an_id_is_counted_not_loud(self):
        # what X4 sends for a cue (live, 24 Nov): nil, or its bare name; neither can be claimed
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'}")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Owner2'](nil,nil);events['X4LAN_Milestones.Owner2'](nil,'SelectMission');"
                         "events['X4LAN_Milestones.Owner2'](nil,1615001);events['X4LAN_Milestones.OwnersEnd'](nil,3)")
        self.to(32)
        self.assertEqual(list(self.lua.globals().claims.values()), ['2:1615001'])
        self.assertTrue(self.rows('SAVE_OWNERS restored name=c1-t3600 heard=3 of=3 claimed=1 refused=0 unreadable=2 missions=0/0'))
        self.assertFalse(self.rows('ERROR'))

    def test_the_missions_of_the_list_are_matched_by_the_md_and_claimed_for_their_saved_owners(self):
        # 3 Dec, 0.25.2: both continues of the user's three-player game claimed none of the saved owners (every saved cue
        # reached Lua as its bare name); the missions players 2..N had taken from the shared scripts were nobody's. The
        # probe asks the MD for each mission of the list by its ID; the MD answers with the slot of the saved cue (or its
        # nearest saved ancestor), and the mission is claimed for that slot at tick 32 with the other claims.
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t36000'};"
                         "GetNumMissions=function() return 4 end;"
                         "GetMissionDetails=function(i) return ({734453,707152,734984,0})[i],'m','',0,'',({'plot','upkeep_hirenpc','plot','plot'})[i] end")
        self.start()
        self.to(2)
        # the asks (no UI replay in this stand-in: each signal is said as failed, the IDs are kept for the answers)
        self.assertTrue(self.rows('SAVE_OWNERS match name=c1-t36000 asked=3 failed=3 at=2'))
        self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0);"
                         "events['X4LAN_Milestones.Match'](nil,'3:2');events['X4LAN_Milestones.Match'](nil,'1:0');"
                         "events['X4LAN_Milestones.Match'](nil,'2:3')")
        self.to(31)
        self.assertEqual(list(self.lua.globals().claims.values()), [])
        self.to(32)
        # in the order of the asks; slot 0 (no saved owner: player 1's own plot) is left as it is
        self.assertEqual(list(self.lua.globals().claims.values()), ['3:707152', '2:734984'])
        [row] = self.rows('SAVE_OWNERS_FAILED restored name=c1-t36000')
        self.assertIn('missions=3/3 ask_failed=3 mission_claimed=2 mission_refused=0 mission_unowned=1 at=32', row)
        self.assertIn('missions_first=2:3:707152:1,3:2:734984:1', row)
        # a claim the gate refuses, or an answer missing, is loud too
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t36000'};GetNumMissions=function() return 1 end;"
                         "GetMissionDetails=function(i) return 734984,'m','',0,'','plot' end")
        self.start()
        self.to(2)
        self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0)")
        self.to(32)
        self.assertTrue(self.rows('ERROR SAVE_OWNERS_FAILED restored name=c1-t36000 heard=0 of=0 claimed=0 refused=0 unreadable=0 '
                                  'missions=1/0 ask_failed=1'))

    def test_a_saved_course_is_given_back_to_nobody(self):
        # The owner's continued game (r1204-held, 19 Dec, game p4b): the host's course was in the save, and its saved
        # table named md.Guidance's GuidanceMission as slot 1's. Claimed for slot 1 at the load, it made every course
        # player 2 plotted afterwards another player's mission (the gate refused it: guidance=0/4): player 2's map showed
        # no course and Shift+A flew to player 2's other mission. A course (main type 'guidance') is its own client's:
        # neither the MD's match, the static owners nor the saved list give it to a slot; the other missions are claimed.
        def go(gate=''):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t53234',missions={1,2,1}};"
                             "owners={};stand_in.mpp_owner=function(id) return owners[id] or 0 end;"
                             "stand_in.mpp_claim=function(k,id) claims[#claims+1]=k..':'..id;owners[id]=k;return 1 end;"
                             "GetNumMissions=function() return 3 end;"
                             "GetMissionDetails=function(i) return 20+i,'m','',0,'',({'fight','plot','guidance'})[i] end;" + gate)
            self.start()
            self.to(2)
            self.lua.execute("events['X4LAN_Milestones.Owner1'](nil,23);events['X4LAN_Milestones.OwnersEnd'](nil,1);"
                             "for _,m in ipairs({'1:1','2:2','3:1'}) do events['X4LAN_Milestones.Match'](nil,m) end")
            self.to(32)
            return list(self.lua.globals().claims.values())

        self.assertEqual(go(), ['1:21', '2:22'])
        [row] = self.rows('restored name=c1-t53234')   # loud in this stand-in only: its asks reach no MD (ask_failed)
        self.assertIn('claimed=0 refused=0', row)
        self.assertIn('mission_claimed=2 mission_refused=0', row)
        self.assertIn('missions_first=1:1:21:1,2:2:22:1 ', row)
        self.assertTrue(row.endswith(' courses_left=2 back=0'), row)
        self.assertTrue(self.rows('CONTINUE_MISSIONS name=c1-t53234 tick=32 saved=3 found=3 right=3 given=0 wrong=-'))
        self.assertFalse(self.rows('CONTINUE_MISSIONS_FAILED'))
        # the same table without a course: every mission claimed, the third too (by the static owner and by the match)
        self.assertEqual(go("GetMissionDetails=function(i) return 20+i,'m','',0,'',({'fight','plot','plot'})[i] end"),
                         ['1:23', '1:21', '2:22', '1:23'])

    # The owner's continued game (r1204-held, 19 Dec; games p4b / p4c): the 13 missions X4 lists after the load, the course
    # last, and whose each was in the save (x4ls continue, read with the thread's sub-mission counted once).
    HIS = [('plot', "The Queen's Herald", 0), ('plot', 'Debriefing', 0), ('upkeep_subordinates', 'Restock Cargo Drones', 0),
           ('board', 'Boarding Now', 1), ('board', 'Ship Seizure', 1), ('upkeep_subordinates', 'Restock Cargo Drones', 1),
           ('talkto', 'Promotion to: Friend of the Godrealm', 0), ('build', 'Pre-emptive Defences', 1),
           ('plot', 'Cease and Desist', 0), ('upkeep_credits', 'Transfer credits to Boso Ga', 0), ('fight', 'Terran Vs. Xenon', 1),
           ('plot', 'Hyperion Sightings', 2), ('guidance', 'Guidance', 0)]

    def continued(self, listed, saved, keys=True, owners='', md=None):
        """A continue whose save held SAVED [(type, name, owner)] and whose load lists LISTED [(type, name, ...)] (IDs 21..):
        the MD's match gives each listed one MD[j] (default: nobody's, as when the saved table names none); returns the
        claims of tick 32 (the MD's match first, then the check's)."""
        import sys
        sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools/dev'))
        import native_gate_milestones as milestones
        block = {'format': milestones.CONTINUE_FORMAT, 'name': 'c1-t53234', 'slots': {},
                 'missions': [k for _, _, k in saved]}
        if keys:
            block['mission_keys'] = [[kind, name] for kind, name, _ in saved]
        [line] = milestones.continue_lines({'continue': block})
        self.setUp()
        self.lua.execute(line + ';notices={};owners={%s};'
                         'stand_in.mpp_owner=function(id) return owners[id] or 0 end;'
                         'stand_in.mpp_claim=function(k,id) claims[#claims+1]=k..":"..id;owners[id]=k;return 1 end;'
                         'LIST={%s};GetNumMissions=function() return #LIST end;'
                         'GetMissionDetails=function(i) return 20+i,LIST[i][2],"",0,"",LIST[i][1] end'
                         % (owners, ','.join('{%s,%s}' % (milestones.lua_text(x[0]), milestones.lua_text(x[1])) for x in listed)))
        self.start()
        self.to(2)
        self.lua.execute("MD={%s};events['X4LAN_Milestones.OwnersEnd'](nil,0);"
                         "for j=1,%d do events['X4LAN_Milestones.Match'](nil,j..':'..(MD[j] or 0)) end"
                         % (','.join(map(str, md or [])), len(listed)))
        self.to(32)
        return list(self.lua.globals().claims.values())

    def test_the_saved_missions_are_paired_with_the_load_by_key_with_the_course_listed(self):
        # His load, course present: each saved mission finds its own entry; the course is listed and stays nobody's
        self.assertEqual(self.continued(self.HIS, self.HIS), ['1:24', '1:25', '1:26', '1:28', '1:31', '2:32'])
        self.assertTrue(self.rows('CONTINUE_MISSIONS name=c1-t53234 tick=32 saved=13 found=13 right=7 given=6 wrong=- '
                                  'paired=key by_type=0 extra=0'))
        self.assertFalse(self.rows('CONTINUE_MISSIONS_FAILED'))
        # the save says the course was player 1's (its owner table did): still never claimed, with keys or by place
        his = self.HIS[:-1] + [('guidance', 'Guidance', 1)]
        for keys in (True, False):
            self.assertNotIn('1:33', self.continued(self.HIS, his, keys))
            self.assertFalse(self.rows('CONTINUE_MISSIONS_FAILED'))

    def test_the_saved_missions_are_paired_with_the_load_by_key_with_the_course_absent(self):
        # no course in the save nor in the list: the same claims, 12 of 12
        self.assertEqual(self.continued(self.HIS[:-1], self.HIS[:-1]), ['1:24', '1:25', '1:26', '1:28', '1:31', '2:32'])
        self.assertTrue(self.rows('saved=12 found=12 right=6 given=6 wrong=- paired=key by_type=0 extra=0'))
        self.assertFalse(self.rows('CONTINUE_MISSIONS_FAILED'))
        # the saved course not listed after the load (no client plots it again): nothing lost, nothing given
        self.assertEqual(self.continued(self.HIS[:-1], self.HIS), ['1:24', '1:25', '1:26', '1:28', '1:31', '2:32'])
        self.assertTrue(self.rows('saved=13 found=12 right=7 given=6 wrong=- paired=key by_type=0 extra=0'))
        self.assertFalse(self.rows('CONTINUE_MISSIONS_FAILED'))
        # a course listed that the save did not hold (one plotted since the load): an extra, nobody's, quiet
        self.assertEqual(self.continued(self.HIS, self.HIS[:-1]), ['1:24', '1:25', '1:26', '1:28', '1:31', '2:32'])
        self.assertTrue(self.rows('saved=12 found=13 right=6 given=6 wrong=- paired=key by_type=0 extra=1'))
        self.assertFalse(self.rows('CONTINUE_MISSIONS_FAILED'))

    def test_by_place_one_more_saved_entry_shifts_the_owners_and_by_key_it_does_not(self):
        # The MD's match as in his games (the saved owner table: 4, 5, 6, 8, 11 player 1's, 12 player 2's, the course 1's)
        md = [0, 0, 0, 1, 1, 1, 0, 1, 0, 0, 1, 2, 1]
        mine = ['1:24', '1:25', '1:26', '1:28', '1:31', '2:32']   # the course (33) never
        # The saved list as Q's continue wrote it (the thread's sub-mission twice, the course kept): p4c's very row, by place
        # two nobody's missions given to player 1 (7: Promotion, 9: Cease and Desist) and the error on screen
        q = self.HIS[:2] + [('plot', 'Debriefing', 0)] + self.HIS[2:-1] + [('guidance', 'Guidance', 1)]
        self.assertEqual(self.continued(self.HIS, q, keys=False, md=md), mine + ['1:27', '1:29'])
        [row] = self.rows('ERROR CONTINUE_MISSIONS_FAILED')
        self.assertIn('saved=14 found=13 right=10 given=2 wrong=12:1:2,14:1:nil paired=place', row)
        # ...and as P5's continue writes it at a resync (the course left out, df234f398): the counts equal, the owners still
        # one place off
        self.assertEqual(self.continued(self.HIS, q[:-1], keys=False, md=md), mine + ['1:27', '1:29'])
        [row] = self.rows('ERROR CONTINUE_MISSIONS_FAILED')
        self.assertIn('saved=13 found=13 right=10 given=2 wrong=12:1:2 paired=place', row)
        # by key (this continue's list): nothing given, nothing wrong; the two 'Restock Cargo Drones' in their order
        self.assertEqual(self.continued(self.HIS, self.HIS, md=md), mine)
        self.assertTrue(self.rows('saved=13 found=13 right=13 given=0 wrong=- paired=key by_type=0 extra=0'))
        self.assertFalse(self.rows('CONTINUE_MISSIONS_FAILED'))

    def test_a_saved_mission_named_otherwise_after_the_load_is_paired_by_its_type_and_one_lost_is_said(self):
        renamed = list(self.HIS)
        renamed[11] = ('plot', 'Hyperion Sightings (2)', 2)   # the name as the save wrote it differs from the list's
        self.assertEqual(self.continued(self.HIS, renamed), ['1:24', '1:25', '1:26', '1:28', '1:31', '2:32'])
        self.assertTrue(self.rows('saved=13 found=13 right=7 given=6 wrong=- paired=key by_type=1 extra=0'))
        # a saved mission that is not in the list at all, by name or by type: lost, on screen
        lost = self.HIS[:4] + [('escort', 'Gone', 2)] + self.HIS[4:]
        self.continued(self.HIS, lost)
        [row] = self.rows('ERROR CONTINUE_MISSIONS_FAILED')
        self.assertIn('saved=14 found=13 right=7 given=6 wrong=5:2:nil paired=key by_type=0 extra=0', row)
        # player 2's mission held by player 1 after the load: said, not taken from it
        self.continued(self.HIS, self.HIS, owners="['32']=1")
        [row] = self.rows('ERROR CONTINUE_MISSIONS_FAILED')
        self.assertIn('wrong=12:2:1 paired=key', row)

    def test_the_saved_missions_are_checked_at_the_load_and_a_loss_is_said(self):
        # What X4 really answers (save 001-t72920, live 6 Dec): an ended cue comes back as 0 or '<invalid>', a living one as
        # its bare name, never as an ID; so the MD's table alone claims nothing. x4ls continue says whose each saved mission is.
        # Missions 21 (player 1's), 22 (player 2's), 23 (player 8's), 24 (nobody's); owners: what the gate answers by then.
        def go(owners, missions='1,2,8,0', count=4, refuse=False):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',missions={%s}};notices={};"
                             "GetNumMissions=function() return %d end;GetMissionDetails=function(i) return 20+i,'m','',0,'','plot' end;"
                             "owners={%s};stand_in.mpp_owner=function(id) return owners[id] or 0 end;"
                             "stand_in.mpp_claim=function(k,id) claims[#claims+1]=k..':'..id;owners[id]=k;return %d end"
                             % (missions, count, owners, 0 if refuse else 1))
            self.start()
            self.to(2)
            self.lua.execute("for _,v in ipairs({0,'<invalid>','Avatar'}) do events['X4LAN_Milestones.Owner2'](nil,v) end;"
                             "events['X4LAN_Milestones.OwnersEnd'](nil,3);for j=1,%d do events['X4LAN_Milestones.Match'](nil,j..':0') end" % count)
            self.to(32)
            return list(self.lua.globals().claims.values())

        right = "['21']=1,['22']=2,['23']=8"
        self.assertEqual(go(right), [])
        self.assertTrue(self.rows('CONTINUE_MISSIONS name=c1-t3600 tick=32 saved=4 found=4 right=4 given=0 wrong=-'))
        self.assertTrue(any('heard=3 of=3 claimed=0 refused=0 unreadable=1' in row and 'ended=2' in row for row in self.rows('restored')))
        # left nobody's by the load: each its player's again, also player 8's
        self.assertEqual(go("['21']=1"), ['2:22', '8:23'])
        self.assertTrue(self.rows('CONTINUE_MISSIONS name=c1-t3600 tick=32 saved=4 found=4 right=2 given=2 wrong=-'))
        # loud: refused, another player's, and a mission that the load lost
        for case, why in (((right.replace(",['22']=2", ''), '1,2,8,0', 4, True), 'given=0 wrong=2:2:0'),
                          ((right.replace("['22']=2", "['22']=1"),), 'right=3 given=0 wrong=2:2:1'),
                          ((right, '1,2,8,0', 3), 'saved=4 found=3 right=3 given=0 wrong=4:0:nil')):
            go(*case)
            [row] = self.rows('ERROR CONTINUE_MISSIONS_FAILED name=c1-t3600')
            self.assertIn(why, row)
        # a session made before x4ls continue told it: no check
        go(right, missions='').clear()
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'}")
        self.start()
        self.to(33)
        self.assertFalse(self.rows('CONTINUE_MISSIONS'))

    def test_the_offers_are_asked_too_and_claimed_for_their_players(self):
        # save Working_Save-t14545: four of player 2's offers were nobody's after the load (no mission of the list names them)
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 1 end;"
                         "GetMissionDetails=function() return 21,'m','',0,'','plot' end;"
                         "local f=require('ffi');f.new=function() return {} end;"
                         "f.C.GetNumCurrentMissionOffers=function(board) return board and 2 or 3 end;"
                         "f.C.GetCurrentMissionOffers=function(list,n,board) local ids=board and {'31ULL','32ULL'} or {'31ULL','32ULL','33ULL'};"
                         "for i,id in ipairs(ids) do list[i-1]=id end return #ids end")
        self.start()
        self.to(2)
        self.assertTrue(any('asked=4' in row and 'offers=3' in row for row in self.rows('SAVE_OWNERS match')))
        self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0);for _,m in ipairs({'1:0','1001:0','1002:2','1003:8'}) do "
                         "events['X4LAN_Milestones.Match'](nil,m) end")
        self.to(32)
        self.assertEqual(list(self.lua.globals().claims.values()), ['2:32', '8:33'])
        self.assertTrue(any('mission_unowned=1' in row and 'offers=3 offer_claimed=2' in row for row in self.rows('restored')))

    def test_an_offer_that_ran_out_before_its_claim_is_no_refusal(self):
        # 24 Dec, the fourth resync of a game: 88 offers at the ask (step 2), 87 at step 8; its claim at step 32 found no
        # cue (gone rose) and both logs said 'the missions of the continued game could not all be given back'. Only an
        # offer, only with the gate's own word that it is gone: a mission of a player, or a full table, stays a refusal.
        for raises, asks, want in ((1, ('1:3', '1001:2', '1002:2'), 'mission_claimed=1 mission_refused=0'),
                                   (0, ('1:3', '1001:2', '1002:2'), 'mission_claimed=1 mission_refused=1')):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 1 end;"
                             "GetMissionDetails=function() return 21,'m','',0,'','plot' end;"
                             "local f=require('ffi');f.new=function() return {} end;f.C.GetNumCurrentMissionOffers=function(board) return 2 end;"
                             "f.C.GetCurrentMissionOffers=function(list,n,board) list[0]='31ULL';list[1]='32ULL' return 2 end;"
                             f"lost=0;stand_in.mpp_claim=function(k,id) if id=='32' or id==32 then lost=lost+{raises} return 0 end return 1 end;"
                             "stand_in.mpp_status=function() return 'armed=1 owners=3 hash=00000000000000aa claims=3 gone='..lost end")
            self.start()
            self.to(2)
            self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0);for _,m in ipairs({" + ','.join(f"'{m}'" for m in asks) + "}) do "
                             "events['X4LAN_Milestones.Match'](nil,m) end")
            self.to(32)
            [row] = [row for row in self.rows('restored') if 'mission_claimed' in row]
            self.assertIn(want, row)
            self.assertIn(f'offer_claimed=1 offer_over={raises}', row)
        # a mission of a player that is gone is said
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 1 end;"
                         "GetMissionDetails=function() return 21,'m','',0,'','plot' end;lost=0;"
                         "stand_in.mpp_claim=function() lost=lost+1 return 0 end;"
                         "stand_in.mpp_status=function() return 'armed=1 owners=3 hash=00000000000000aa claims=3 gone='..lost end")
        self.start()
        self.to(2)
        self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0);events['X4LAN_Milestones.Match'](nil,'1:2')")
        self.to(32)
        self.assertTrue(any('mission_claimed=0 mission_refused=1' in row and 'offer_over=0' in row for row in self.rows('SAVE_OWNERS_FAILED restored')))

    def test_an_upkeep_task_that_x4_ended_since_the_load_is_no_loss(self):
        # 25 Dec, a game of the busy save, each Resync: its three missions were 'Acquire Captain' (main type
        # 'upkeep_hirenpc'), and X4 ends such a task as soon as somebody sits at that ship's helm. Three claims of cues
        # that are gone, and 'the missions are not as they were saved' on every player's screen. Only an upkeep task, and
        # only with the gate's own word that its cue is gone.
        for kind, raises, loud in (('upkeep_hirenpc', 1, False), ('upkeep_hirenpc', 0, True), ('fight', 1, True)):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600',missions={1,2}};notices={};"
                             "GetNumMissions=function() return 2 end;"
                             f"GetMissionDetails=function(i) return 20+i,'m','',0,'',i==1 and 'plot' or '{kind}' end;"
                             "owners={['21']=1};lost=0;stand_in.mpp_owner=function(id) return owners[tostring(id)] or 0 end;"
                             f"stand_in.mpp_claim=function(k,id) if tostring(id)=='22' then lost=lost+{raises} return 0 end return 1 end;"
                             "stand_in.mpp_status=function() return 'armed=1 owners=3 hash=00000000000000aa claims=3 gone='..lost end")
            self.start()
            self.to(2)
            self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0);for _,m in ipairs({'1:1','2:2'}) do "
                             "events['X4LAN_Milestones.Match'](nil,m) end")
            self.to(32)
            [row] = [row for row in self.rows('restored') if 'mission_claimed' in row]
            self.assertIn(f'mission_claimed=1 mission_refused={int(loud)}', row)
            self.assertIn(f'mission_over={int(not loud)}', row)
            [row] = self.rows('CONTINUE_MISSIONS')
            self.assertEqual('CONTINUE_MISSIONS_FAILED' in row, loud)
            self.assertIn('wrong=2:2:0' if loud else 'right=1 given=0 wrong=-', row)
            self.assertTrue(row.endswith(f'over={int(not loud)}'), row)

    def test_raw_mission_offers_recovers_p2_offers_hidden_from_p1_at_continue_tick_2(self):
        # Finding #6: at continue tick 2 (before P_2..N exist), GetCurrentMissionOffers is filtered to P_1
        # by offer_discovery; gate.raw_mission_offers reads UIMIS_MISSION_MANAGER + UIMIS_OFFERS directly so
        # P_2+'s unaccepted offers in other sectors are still matched and claimed instead of reverting to owner 0.
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 1 end;"
                         "GetMissionDetails=function() return 21,'m','',0,'','plot' end;"
                         "local f=require('ffi');f.new=function() return {} end;"
                         "f.C.GetNumCurrentMissionOffers=function(board) return 1 end;"
                         "f.C.GetCurrentMissionOffers=function(list,n,board) list[0]='31ULL'; return 1 end;"
                         "stand_in.raw_mission_offers=function() return {'31','32','44','0','32'} end")
        self.start()
        self.to(2)
        self.assertTrue(any('asked=4' in row and 'offers=3' in row for row in self.rows('SAVE_OWNERS match')))
        self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0);for _,m in ipairs({'1:0','1001:0','1002:2','1003:2'}) do "
                         "events['X4LAN_Milestones.Match'](nil,m) end")
        self.to(32)
        self.assertEqual(list(self.lua.globals().claims.values()), ['2:32', '2:44'])
        self.assertTrue(any('offers=3 offer_claimed=2' in row for row in self.rows('restored')))
        # When gate.raw_mission_offers returns nil (unreadable manager), fall back to GetCurrentMissionOffers.
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 0 end;"
                         "local f=require('ffi');f.new=function() return {} end;"
                         "f.C.GetNumCurrentMissionOffers=function(board) return 1 end;"
                         "f.C.GetCurrentMissionOffers=function(list,n,board) list[0]='99ULL'; return 1 end;"
                         "stand_in.raw_mission_offers=function() return nil end")
        self.start()
        self.to(2)
        self.assertTrue(any('asked=1' in row and 'offers=1' in row for row in self.rows('SAVE_OWNERS match')))
        # When gate.raw_mission_offers returns {} (valid empty world), do not fall back to filtered FFI.
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 0 end;"
                         "local f=require('ffi');f.new=function() return {} end;"
                         "f.C.GetNumCurrentMissionOffers=function(board) return 1 end;"
                         "f.C.GetCurrentMissionOffers=function(list,n,board) list[0]='99ULL'; return 1 end;"
                         "stand_in.raw_mission_offers=function() return {} end")
        self.start()
        self.to(2)
        self.assertTrue(any('asked=0' in row and 'offers=0' in row for row in self.rows('SAVE_OWNERS match')))

    def test_a_continued_games_mission_asks_are_not_the_save_asks(self):
        """hs3 (7 Dec): the host-left and desync save queue was M.asks, the name of these mission asks; in a continued
        game with missions every frame after the asks failed (a mission ID has no row) and the session stopped at tick 3."""
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 1 end;"
                         "GetMissionDetails=function() return 21,'m','',0,'','plot' end;"
                         "local f=require('ffi');f.new=function() return {} end;"
                         "f.C.GetNumCurrentMissionOffers=function(board) return 0 end;"
                         "f.C.GetCurrentMissionOffers=function(list,n,board) return 0 end")
        self.start()
        self.to(40)
        logs = list(self.lua.globals().logs.values())
        self.assertTrue(self.rows('SAVE_OWNERS match'))
        self.assertFalse([row for row in logs if 'attempt to' in row], [r for r in logs if 'ERROR' in r][:3])   # no Lua error

    def test_a_mission_whose_saved_owner_is_its_root_claims_the_root(self):
        # the MD says how many parents up the saved cue is: the gate claims that one (its whole tree); a gate without
        # it, or one that refuses, the mission's own cue as before
        for gate, want in (("stand_in.mpp_claim_up=function(k,id,up) claims[#claims+1]='up:'..k..':'..id..':'..up;return 1 end", ['up:2:22:4', '8:23']),
                           ("stand_in.mpp_claim_up=function() return 0 end", ['2:22', '8:23']), ('', ['2:22', '8:23'])):
            self.setUp()
            self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t3600'};GetNumMissions=function() return 3 end;"
                             "GetMissionDetails=function(i) return 20+i,'m','',0,'','plot' end;" + gate)
            self.start()
            self.to(2)
            self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0);for _,m in ipairs({'1:0:0','2:2:4','3:8:0'}) do "
                             "events['X4LAN_Milestones.Match'](nil,m) end")
            self.to(32)
            self.assertEqual(list(self.lua.globals().claims.values()), want)
            self.assertTrue(any('mission_claimed=2 mission_refused=0' in row and '2:2:22:1:up4,3:8:23:1' in row for row in self.rows('restored')))

    def test_a_save_leaves_the_owners_of_ended_cues_out(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300")
        self.start()
        source = SOURCE[SOURCE.index(' function M.snapshot('):SOURCE.index(" -- The preparation of every save")]
        self.lua.execute("sent={};told={};local M={signal=function(name,id) sent[#sent+1]=name..':'..tostring(id);return 'signalled' end};"
                         "local ticklog={write=function(t) told[#told+1]=t end,loud=function(k,t) told[#told+1]='ERROR '..t end};"
                         "local pilot_view={ui_replay={galaxy_signal=true}};"
                         "local gate={mpp_state=function() return 'v2|2:20,2:21,8:22|' end,ui_missions_cue_ref=function(id,own) return own==1 and id~='33' and 'ref' or nil end};"
                         + HEX_NUMBER + source + " M.snapshot('a',300,270)")
        self.assertEqual(list(self.lua.globals().sent.values()), ['x4lan_owners_reset:nil', 'x4lan_owner_2:ID:32', 'x4lan_owner_8:ID:34'])
        self.assertEqual(list(self.lua.globals().told.values()), ['SAVE_OWNERS name=a tick=300 reset=signalled kept=2 failed=0 ended=1 at=270'])

    def test_a_save_strips_slot_once_from_place_claims_and_flags_bad_slots(self):
        # MPP_SLOT_ONCE (0x10) encodes static place/approach claims as 17..24 in mpp_state(); md/x4lan_milestones
        # listens only on x4lan_owner_1..8, so saving raw 17..24 silently dropped them before continue.
        self.lua.execute("X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=300")
        self.start()
        source = SOURCE[SOURCE.index(' function M.snapshot('):SOURCE.index(" -- The preparation of every save")]
        self.lua.execute("sent={};told={};local M={signal=function(name,id,once) sent[#sent+1]=name..':'..tostring(id)..(once and ':once='..once or '');return 'signalled' end};"
                         "local ticklog={write=function(t) told[#told+1]=t end,loud=function(k,t) told[#told+1]='ERROR '..t end};"
                         "local pilot_view={ui_replay={galaxy_signal=true}};"
                         "local gate={mpp_state=function() return 'v2|17:20,18:21,24:22,9:23,25:24,3:26|' end,"
                         "ui_missions_cue_ref=function() return 'ref' end};"
                         + HEX_NUMBER + source + " M.snapshot('once',300,270)")
        self.assertEqual(list(self.lua.globals().sent.values()),
                         ['x4lan_owners_reset:nil', 'x4lan_owner_1:ID:32:once=1', 'x4lan_owner_2:ID:33:once=1', 'x4lan_owner_8:ID:34:once=1',
                          'x4lan_owner_3:ID:38'])   # said with it: such a claim holds only until the cue waits again
        self.assertEqual(list(self.lua.globals().told.values()),
                         ['ERROR name=once tick=300 reset=signalled kept=4 failed=2 ended=0 at=270'])

    def given_back(self, cues, slots, more=''):
        """The claims of step 1 of a continue whose save has these two lists on player 1's entity."""
        self.setUp()
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='c1-t53234'};"
                         "GetNPCBlackboard=function(who,name) asked=(asked or '')..who..name..';';"
                         f"return ({{['$X4LAN_OwnersBack']={cues},['$X4LAN_OwnersBackSlots']={slots}}})[name] end;" + more)
        self.start()
        self.to(1)
        return list(self.lua.globals().claims.values())

    def test_every_owned_part_comes_back_in_the_first_step(self):
        # in the save's order, a mission of the list or not (none is listed here); read from player 1's own entity
        self.assertEqual(self.given_back('{1615001,77,1615002}', '{2,1,3}'), ['2:1615001', '1:77', '3:1615002'])
        self.assertEqual(self.lua.globals().asked, 'ID:501$X4LAN_OwnersBack;ID:501$X4LAN_OwnersBackSlots;')
        self.assertTrue(self.rows('SAVE_OWNERS back=3 name=c1-t53234 list=1 of=3 held=0 once=0 gone=0 refused=0 courses_left=0 at=1'))
        self.lua.execute("events['X4LAN_Milestones.OwnersEnd'](nil,0)")
        self.to(40)   # once only, and the later way does not take them again
        self.assertEqual(list(self.lua.globals().claims.values()), ['2:1615001', '1:77', '3:1615002'])
        self.assertTrue(self.rows('SAVE_OWNERS restored name=c1-t53234'))
        self.assertTrue(any(' back=3' in row for row in self.rows('SAVE_OWNERS restored')))

    def test_what_is_not_given_back_is_counted(self):
        # a part that ended since (no value in X4's list), a course, one held already; a first player's static cue (17..24)
        # comes back as that
        course = ("GetNumMissions=function() return 1 end;GetMissionDetails=function() return 50,'m','',0,'','guidance' end;"
                  "mpp_state_text='v2|4:3c|'")   # 0x3c = 60
        self.assertEqual(self.given_back('{[2]=20,[3]=30,[4]=50,[5]=60}', '{2,2,18,2,2}', course), ['2:20', '18:30'])
        self.assertTrue(self.rows('SAVE_OWNERS back=2 name=c1-t53234 list=1 of=5 held=1 once=1 gone=1 refused=0 courses_left=1 at=1'))
        self.assertFalse(self.rows('SAVE_OWNERS_FAILED back='))

    def test_a_part_the_gate_does_not_take_is_said(self):
        self.assertEqual(self.given_back('{20,21}', '{2,9}', "stand_in.mpp_claim=function() return 0 end"), [])
        self.assertTrue(self.rows('ERROR SAVE_OWNERS_FAILED back=0 name=c1-t53234 list=1 of=2 held=0 once=0 gone=0 refused=2'))

    def test_a_part_whose_script_this_game_does_not_have_is_over(self):
        # a start its player gave up at a join (their copies have other names now), a mod taken out: nothing to give back
        no_cue = ("living='%s';lost=0;stand_in.mpp_claim=function(k,id) if tostring(id)==living then claims[#claims+1]=k..':'..id;return 1 end;"
                  "lost=lost+1;return 0 end;"
                  "stand_in.mpp_status=function() return 'armed=1 owners=3 hash=00000000000000aa claims=3 gone='..lost end")
        self.given_back('{20,21,22}', '{2,2,2}', no_cue % 20)
        self.assertTrue(self.rows('SAVE_OWNERS back=1 name=c1-t53234 list=1 of=3 held=0 once=0 gone=0 refused=0 courses_left=0 over=2 at=1'))
        self.assertFalse(self.rows('SAVE_OWNERS_FAILED back='))
        self.given_back('{20,21,22}', '{2,2,2}', no_cue % 9)   # not one of them lives: the IDs are wrong, and that is said
        self.assertTrue(self.rows('ERROR SAVE_OWNERS_FAILED back=0 name=c1-t53234 list=1 of=3 held=0 once=0 gone=0 refused=3'))

    def test_a_continued_world_holds_the_players_parts_until_they_sit(self):
        # gate.mpp_sched gets the last step of the hold: the pilots' first step + 8; a new game and a joiner have none
        probe = SOURCE[SOURCE.index("  if gate.mpp_sched then\n"):]
        chunk = probe[:probe.index("\n  end\n") + len("\n  end\n")]
        for settings, joiner, hold in (('native_gate_continue={name="a"},native_gate_pilot_window={40,99}', 'nil', 48),
                                       ('native_gate_continue={name="a"},native_gate_pilot_window={40,99}', '{}', 0),
                                       ('native_gate_continue={name="a"}', 'nil', 0),
                                       ('native_gate_pilot_window={40,99}', 'nil', 0)):
            lua = LuaRuntime(unpack_returned_tuples=True)
            lua.execute(f"local cfg,join_joiner={{{settings}}},{joiner};local gate={{mpp_sched=function(n) asked=n;return 3 end,"
                        "mpp_status=function() return 'armed=1 hold='..asked..'/0/0' end};"
                        "local function log(text) said=text end\n" + chunk)
            self.assertEqual((lua.globals().asked, lua.globals().said), (hold, f'MPP_SCHED sites=3 hold={hold} set={hold}'))

    def test_a_continued_world_ties_the_waiting_steps_anew_once_the_players_sit(self):
        # native_gate_own_ties: at the pilots' first step + 92 (the players' names are given at + 90), once; not in a new game
        for settings, tied, rows in (("X4LAN_CONFIG.native_gate_continue={name='a'};", 1, ['MPP_TIES tick=132 why=load tied=7']),
                                     ("X4LAN_CONFIG.native_gate_continue={name='a'};refuse=true;", 1,
                                      ['MPP_TIES tick=132 why=load tied=-1', 'ERROR MPP_TIES_FAILED tick=132']),
                                     ('', 0, [])):
            self.setUp()
            self.lua.execute(settings + 'X4LAN_CONFIG.native_gate_own_ties=true;X4LAN_CONFIG.native_gate_pilot_window={40,99};'
                             'tie_calls=0;stand_in.mpp_ties=function() tie_calls=tie_calls+1;return refuse and -1 or 7 end')
            self.start()
            self.to(140)
            self.assertEqual(self.lua.globals().tie_calls, tied)
            self.assertEqual([r for r in rows if not self.rows(r)], [])
            self.assertEqual(len(self.rows('MPP_TIES')), len(rows))

    def test_a_save_from_before_the_list_goes_the_old_way(self):
        self.assertEqual(self.given_back('nil', 'nil'), [])
        self.assertTrue(self.rows('SAVE_OWNERS back=0 name=c1-t53234 list=0 of=0'))
        self.lua.execute("events['X4LAN_Milestones.Owner2'](nil,1615001);events['X4LAN_Milestones.OwnersEnd'](nil,1)")
        self.to(32)
        self.assertEqual(list(self.lua.globals().claims.values()), ['2:1615001'])

    def test_a_continued_session_says_when_owners_are_missing(self):
        self.lua.execute("X4LAN_CONFIG.native_gate_continue={name='terran_cadet-M1-slot2'}")
        self.start()
        self.lua.execute("events['X4LAN_Milestones.Owner2'](nil,1615001);events['X4LAN_Milestones.OwnersEnd'](nil,2)")
        self.to(32)
        self.assertTrue(self.rows('ERROR SAVE_OWNERS_FAILED restored name=terran_cadet-M1-slot2 heard=1 of=2 claimed=1'))


if __name__ == '__main__':
    unittest.main()
