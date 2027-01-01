"""Hot join, the probe's own state (tools/dev/native_gate_probe.lua, providers of native_gate_join_core.lua) under LuaJIT:
a session's probe runs the battle fixture to its save tick T, its providers' text is what the package carries, and a joiner's
probe restored from it at T+1 must declare exactly the session's state of T+1 (J1 j1-10: the joiner stopped at its first
fixture sample, 'native health sample missing', because its actors were FFI uint64s that GetComponentData refuses).
reports/LOCKSTEP-HOTJOIN-20261101.txt 1.5. Synthetic world, no X4."""
from pathlib import Path
import re
import sys
import unittest
from lupa.luajit21 import LuaRuntime, LuaError

sys.path.insert(0, str(Path(__file__).resolve().parents[1]/'tools/dev'))
import native_gate_join as join  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
SOURCE = (ROOT/'tools/dev/native_gate_probe.lua').read_text()
MUX = (ROOT/'tools/dev/native_gate_inputs_core.lua').read_text()
JOIN = (ROOT/'tools/dev/native_gate_join_core.lua').read_text()
SAVED = [f'{0x176a13 + 0x61*i:016x}' for i in range(12)]
T, DIES = 12, 7          # the save tick; actor 8 dies (is a wreck from) this tick on

# The engine and the world, the same for the session and the joiner except the runtime IDs (the joiner's load numbers
# its objects anew: base 200 against the session's 100) and what the test changes. A component ID is a Lua number, as
# ConvertIDTo64Bit gives it; ConvertStringToLuaID gives a LuaID (a table here); GetComponentData answers both and refuses
# anything else as X4 does ('got cdata, expected component ID'), returning nothing.
ENV = r'''
X4LAN_SHA256={digest=function(data) return string.rep('b',64) end}
logs={};reports=0;boots=0;is_menu=false;hashed={};registered={};refusals={}
state={active=1,boot_phase=3,issued=1,report_tick=0,rng='0',wire_version=3,clients=3,inputs={'','',''}}
world={tick=1,base=RUNTIME_BASE,wreck_from=DIES,wreck_live=false,wreck_guns=true}
local function actor_of(id)
 local n=tonumber(id)
 if n and n>world.base and n<=world.base+12 then return n-world.base end
end
local function gun_of(id)   -- a gun: base*100 + actor*10 + slot
 local n=tonumber(id)
 if n and n>=world.base*100 then local rest=n-world.base*100;return math.floor(rest/10),rest%10 end
end
local function alive(i) return i~=8 or world.tick<world.wreck_from or world.wreck_live end
local LUAID={}
ConvertStringToLuaID=function(decimal) assert(type(decimal)=='string' and decimal:match('^%d+$'),'luaid '..tostring(decimal));return setmetatable({id=decimal},LUAID) end
ConvertIDTo64Bit=function(luaid) assert(getmetatable(luaid)==LUAID,'ConvertIDTo64Bit needs a LuaID');return tonumber(luaid.id) end
local function component(value)
 if type(value)=='number' then return value end
 if getmetatable(value)==LUAID then return tonumber(value.id) end
 refusals[#refusals+1]='got '..type(value);return nil
end
GetComponentData=function(value,...)
 local id=component(value)
 if not id then return nil end
 local keys={...}
 if keys[1]=='macro' then return 'weapon_gen_s_plasma_01_mk2_macro' end
 local i=assert(actor_of(id),'not an actor '..id)
 assert(keys[1]=='hullpercent' and keys[2]=='shieldpercent')
 return 100-i,90-i
end
local gate={boot=function() boots=boots+1;return 0 end,
 poll=function() return state end,
 load_requested=function() state.boot_phase=1;return 1 end,
 report=function(tick) reports=reports+1;state.report_tick=tick;return 1 end,
 stop=function() state.active=0;return 1 end,
 wire=function(version,clients) assert(version==3 and clients==3);return 1 end,
 propose=function() return 1 end,
 snapshot_fixture=function(manifest) assert(#manifest==203);return 1 end,
 snapshot_enroll=function(i,runtime) assert(runtime==tostring(world.base+i));return 1 end,
 snapshot_actor=function(i) return string.format('id=%d saved=%s runtime=%016x flight=steering bound_tick=0',i,SAVED[i],world.base+i) end,
 saved_identity=function(decimal) local i=assert(actor_of(decimal),'saved identity of '..decimal);return SAVED[i] end,
 actor=function(id,i)
  local v=string.rep('3f8000004000000040400000deadbeef',6)
  return 'attention=9;current='..v..';previous='..v..';hull_bits=4004000000000000;shield=none'
 end,
 body=function(i,which) return 'none' end,
 weapon=function(i,slot) return 'tick='..world.tick..' calls=1' end,
 register_weapon=function(id,i,slot)
  local a,s=gun_of(id);assert(a==i and s==slot,'gun '..tostring(id)..' is not actor '..i..' slot '..slot)
  if world.refuse_guns_of==i then return 0 end
  registered[#registered+1]=i..':'..slot;return 1
 end,
 world_capture=function(tick) return 'tick='..tick..' objects=12 state=WORLD_IMPORTED_1:'..tick..':12:'..string.rep('ab',32)..':'..string.rep('cd',32)..':'..string.rep('ef',32)..':'..string.rep('01',32) end,
 world_banks=function() return 'read=0 write=1' end,
 world_page=function(n) assert(n==0);return 0 end,
 world_detail=function(n) assert(n==0);return 0 end,
 world_watch=function(saved) watched=(watched or '')..saved..',';return 1 end,
 join_arm=function() return 1 end,join_result=function() return nil end,join_handover=function() return 1 end,
 join_load=function() return 1 end,join_lua=function() return 1 end,join_status=function() return 'state=idle' end,
 join_base=function() return JOIN_BASE end,join_lua_state=function() return JOIN_TEXT end,join_unpaired=function() return nil end}
package.loadlib=function(path) assert(not path:find('fixedtick'));return function() return gate end end
-- FFI calls take a number or an FFI uint64 (cdata), as LuaJIT converts both to UniverseID.
local real=require('ffi');pcall(real.cdef,'typedef uint64_t UniverseID;')
local ffi={cdef=function() end,typeof=function() return true end,string=function(s) return s end,new=real.new,
 C={GetSaveFolderPath=function() return 'fake/45841/save' end,GetCurrentGameTime=function() return 7 end,
  IsStartmenu=function() return is_menu end,ReloadSaveList=function() end,IsSaveListLoadingComplete=function() return true end,
  IsComponentOperational=function(id)
   id=tonumber(id)
   local i=actor_of(id);if i then return alive(i) end
   return gun_of(id)~=nil
  end,
  GetObjectPositionInSector=function(id)
   local i=assert(actor_of(tonumber(id)));return {x=i*100+world.tick,y=100000,z=-i,yaw=0.25*i,pitch=0,roll=0}
  end,
  GetNumUpgradeSlots=function() return 4 end,
  GetUpgradeSlotCurrentComponent=function(id,kind,slot)
   local i=assert(actor_of(tonumber(id)));assert(kind=='weapon')
   if slot>3 or (i==8 and not alive(8) and not world.wreck_guns) then return 0 end
   return world.base*100+i*10+slot
  end}}
require=function(name) assert(name=='ffi');return ffi end
DebugError=function(s) logs[#logs+1]=s end
events={};RegisterEvent=function(name,fn) events[name]=fn end
SetScript=function(name,fn) update=fn end
raised={};AddUITriggeredEvent=function(screen,control) raised[#raised+1]=control..'@'..state.issued end
GetSaveList=function() return {{filename='save_009'}} end
LoadGame=function() error('no load in this test') end
'''


def config(slot, join, extra=''):
    saved = ','.join(f"'{s}'" for s in SAVED)
    return f'''
X4LAN_CONFIG={{native_gate_defaults=false,native_gate_test=true,test_profile='45841',slot='{slot}',
  native_gate_hash='battle',native_gate_snapshot_sha=string.rep('a',64),port=12345,token=string.rep('c',32),
  native_gate_clients=3,native_gate_join={join},native_gate_world_identities=true,native_gate_world_hash_stride=5,
  native_gate_world_hash_watch={{'{SAVED[0]}'}},
  native_gate_actor_diag=true,native_gate_weapon_diag=true,native_gate_strict_state=true,native_gate_strict_physics=true,
  native_gate_snapshot_fixture={{{saved}}}}}
{extra}'''


def lua_list(values):
    return '{' + ','.join(f"'{v}'" for v in values) + '}'


class JoinProbeState(unittest.TestCase):
    def runtime(self, slot, join, base, extra='', join_base='nil', text='nil'):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(f'SAVED={lua_list(SAVED)};RUNTIME_BASE={base};DIES={DIES};JOIN_BASE={join_base};JOIN_TEXT={text}')
        lua.execute(ENV)
        # The digest preimage of each tick (X4LAN_SHA256 sees what gate.report gets the hash of).
        lua.execute("X4LAN_SHA256.digest=function(data) hashed[state.issued]=data;return string.rep('b',64) end")
        lua.execute(config(slot, join, extra))
        lua.execute(MUX);lua.execute(JOIN);lua.execute(SOURCE)
        return lua

    def session(self, extra='', last=T+1, inputs=None, slot='p1', loaded=''):
        """Slot 1 of a running session: ticks 1..last (the fixture enrolled at tick 1); returns it and its providers' text at T.
        inputs: {tick: (slot, blob)} admitted at that tick (a relay record in an absent slot's stand-in blob).
        loaded: Lua run once the probe is loaded, before its first tick."""
        lua = self.runtime(slot, "{save='report',absent={3}}", 100, extra)
        lua.execute(loaded)
        lua.execute('update()')
        lua.execute('''for i=1,12 do events['X4LAN_NativeGate.Actor'..i](nil,ConvertStringToLuaID(tostring(100+i))) end
                       events['X4LAN_NativeGate.Ready'](nil,12)''')
        text = None
        for tick in range(2, last+1):
            blobs = ['', '', '']
            if inputs and tick in inputs:
                blobs[inputs[tick][0]-1] = inputs[tick][1]
            lua.execute("state.inputs={" + ','.join(f"'{b}'" for b in blobs) + "}")
            lua.execute(f'world.tick={tick};state.issued={tick};update()')
            if tick == T: text = lua.eval('X4LAN_JOIN_CORE.state_text()')
        self.assertEqual(lua.eval('reports'), last)
        return lua, text

    def joiner(self, text, extra='', before=''):
        lua = self.runtime('p3', "{joiner={package='./extensions/x4_lan_lab/native/join.x4join',sha=string.rep('d',64),mode='report'},absent={3}}",
                           200, extra, join_base=str(T), text=_lua_string(text))
        lua.execute(f'world.tick={T+1};state.issued={T+1};state.report_tick={T};{before}')
        lua.execute('update()')
        return lua

    @staticmethod
    def lines(lua):
        return [line for call in lua.globals().logs.values() for line in str(call).split('\n')]

    def refused(self, lua, pattern):
        """The probe's frame turns a failed assertion into an ERROR line and stops the gate: no report of T+1."""
        errors = [l for l in self.lines(lua) if 'NATIVE_GATE ERROR' in l]
        self.assertTrue(any(re.search(pattern, l) for l in errors), errors)
        self.assertEqual(lua.eval('reports'), 0)
        self.assertEqual(lua.eval('state.active'), 0)

    def test_a_used_ready_file_starts_nothing_at_the_start_menu(self):
        """An early joiner waits for its ready file. The file of a join that played (`used`, the launcher's mark) is taken by
        the loaded game's interface and by none at the start menu: that one is of a player who left by X4's own exit (24 Dec:
        it would load the left game again)."""
        join_text = ("{joiner={package='./extensions/x4_lan_lab/native/join.x4join',sha='early',"
                     "ready='./extensions/x4_lan_lab/native/join-ready.lua',mode='report'},absent={3}}")
        for menu, mark, taken in ((True, '', True), (True, ',used=true', False), (False, ',used=true', True), (True, None, False)):
            with self.subTest(menu=menu, mark=mark):
                lua = self.runtime('p3', join_text, 200, f"""
is_menu={'true' if menu else 'false'}
loadfile=function(path)
 if path~='./extensions/x4_lan_lab/native/join-ready.lua' then return nil end
 {'return nil' if mark is None else f"return function() return {{save=string.rep('1',64),package=string.rep('2',64){mark}}} end"}
end
""", join_base=str(T))
                asked = []
                lua.globals().asked = lambda: asked.append(1)
                lua.execute('local own=X4LAN_AGAIN_ARM_AT;X4LAN_AGAIN_ARM_AT=function() asked();return own() end')
                lua.execute('update();update()')
                rows = self.lines(lua)
                self.assertTrue(any('JOIN_EARLY_WAIT' in line for line in rows))
                self.assertEqual(any('JOIN_EARLY_READY save=' + '1' * 64 in line for line in rows), taken, rows[-5:])
                self.assertEqual(sum('JOIN_EARLY_USED' in line for line in rows), int(menu and mark == ',used=true'))
                self.assertEqual(bool(asked), menu and mark == ',used=true')   # the launcher's menu word is asked for

    def test_collide_busy_needs_a_matching_gate(self):
        for option, expected in [('nil', None), ('false', None), ('true', 1)]:
            with self.subTest(option=option):
                extra = f"""
X4LAN_CONFIG.native_gate_join_collide_busy={option}
local g=package.loadlib('gate')()
g.join_collide_busy=function(v) collide_busy=v;return v end
"""
                host, text = self.session(extra)
                guest = self.joiner(text, extra)
                self.assertEqual(host.eval('collide_busy'), expected)
                self.assertEqual(guest.eval('collide_busy'), expected)
        for option in ('true', "'unknown'"):
            with self.subTest(option=option), self.assertRaisesRegex(LuaError, 'join collide busy refused'):
                self.session(f'X4LAN_CONFIG.native_gate_join_collide_busy={option}')

    def test_a_joiner_writes_its_first_hit_rows_at_once(self):
        """A joiner that parts stops within a few steps: rows held for the 20th step were lost in every red join (24 Dec)."""
        extra = f"""
X4LAN_CONFIG.native_gate_serial_pathing=true;X4LAN_CONFIG.native_gate_pilot_inputs=true
X4LAN_CONFIG.native_gate_pilot_slots={{'{SAVED[0]}','{SAVED[1]}','{SAVED[2]}'}}
X4LAN_CONFIG.native_gate_pilot_source='wire';X4LAN_CONFIG.native_gate_pilot_delay=3
X4LAN_CONFIG.native_gate_bullet_rng=true;X4LAN_CONFIG.native_gate_bullet_cadence='every';X4LAN_CONFIG.native_gate_hit_claims=true
local g=package.loadlib('gate')();hit_rows={{}}
g.pilot_inputs=function() return 1 end
g.pilot_inputs_status=function() return 'armed=1 source=wire failures=0' end
g.pilot_inputs_frame=function() return 'PILOT_1:1:0:0000000000000000' end
g.pilot_absent=function() return 1 end
g.pilot_absent_state=function() return '4:0' end
g.pilot_absent_restore=function() return 1 end
g.pilot_apply=function() return 1 end
g.pilot_capture=function() return '01'..string.rep('1',54) end
g.bullet_cadence=function() return 1 end
g.bullet_cadence_status=function() return 'mode=every' end
g.hit_claims=function() return 1 end
g.hit_claims_admit=function() return 1 end
g.hit_claims_resolve=function(tick) return 'HITS_1:'..tick..':0:0000000000000000' end
g.hit_claims_proposal=function() return nil end
g.hit_claims_status=function(what)
 if what~='rows' then return 'armed=1 policy=shooter' end
 return table.remove(hit_rows,1)
end
"""
        _, text = self.session(extra)
        guest = self.joiner(text, extra, before=f"hit_rows={{'shot step={T+1} key=aa\\nhit step={T+1} key=bb'}}")
        rows = [l for l in self.lines(guest) if 'HIT_LOG ' in l]
        self.assertEqual([l[l.index('HIT_LOG '):] for l in rows], [f'HIT_LOG shot step={T+1} key=aa', f'HIT_LOG hit step={T+1} key=bb'])

    def test_a_joiner_checks_as_much_as_a_session_whose_players_were_apart_before(self):
        """Sector loading on, nobody apart now: the session's short step check stays short, so the joiner's is short from its first step."""
        for apart in (' apart=1', ''):
            with self.subTest(apart=apart):
                extra = f"""
X4LAN_CONFIG.native_gate_nav_octree='agreed'
local g=package.loadlib('gate')();payloads={{}}
g.split_attention_state=function() return 2,0,1 end
g.nav_octree=function() return 1 end
g.nav_octree_status=function() return 'mode=agreed view_ask=1{apart}' end
g.nav_octree_row=function() return nil end
g.nav_octree_report=function() return nil end
g.nav_octree_agree=function(tick,n,text) payloads[#payloads+1]=text;return 'OCT_1|'..tick end
"""
                _, text = self.session(extra.replace(' apart=1', ''))
                guest = self.joiner(text, extra)
                self.assertEqual([l for l in self.lines(guest) if 'NATIVE_GATE ERROR' in l], [])
                self.assertEqual(any('SPLIT_ATTENTION_DIGEST_ACTIVE' in l and l.endswith('from=join') for l in self.lines(guest)), bool(apart))
                self.assertEqual(guest.eval(f'hashed[{T+1}]').startswith('SPLIT_ATTENTION_1|'), bool(apart))
                guest.execute(f"state.inputs={{'','',''}};world.tick={T+2};state.issued={T+2};update()")
                self.assertEqual(guest.eval('payloads[#payloads]'), 'apart' if apart else ',,')

    def test_fence_tick_replay_requires_anit_and_a_matching_gate(self):
        for option, expected in [('nil', None), ('false', None), ('true', 1)]:
            with self.subTest(option=option):
                extra = f"""
X4LAN_CONFIG.native_gate_join_fence_ticks={option}
X4LAN_CONFIG.native_gate_join_anit=true
local g=package.loadlib('gate')()
g.join_anit=function(v) return v end
g.join_fence_ticks=function(v) fence_ticks=v;return v end
"""
                host, text = self.session(extra)
                guest = self.joiner(text, extra)
                self.assertEqual(host.eval('fence_ticks'), expected)
                self.assertEqual(guest.eval('fence_ticks'), expected)
        for option in ('true', "'unknown'"):
            with self.subTest(option=option), self.assertRaisesRegex(LuaError, 'join fence ticks refused'):
                self.session(f'X4LAN_CONFIG.native_gate_join_anit=true; X4LAN_CONFIG.native_gate_join_fence_ticks={option}')
        with self.assertRaisesRegex(LuaError, 'join fence ticks refused'):
            self.session("""
X4LAN_CONFIG.native_gate_join_anit=false
X4LAN_CONFIG.native_gate_join_fence_ticks=true
local g=package.loadlib('gate')()
g.join_fence_ticks=function(v) return v end
""")

    def test_storage_ticks_require_anit_and_a_matching_gate(self):
        for option, expected in [('nil', None), ('false', None), ('true', 1)]:
            with self.subTest(option=option):
                extra = f"""
X4LAN_CONFIG.native_gate_join_storage_ticks={option}
X4LAN_CONFIG.native_gate_join_anit=true
local g=package.loadlib('gate')()
g.join_anit=function(v) return v end
g.join_storage_ticks=function(v) storage_ticks=v;return v end
"""
                host, text = self.session(extra)
                guest = self.joiner(text, extra)
                self.assertEqual(host.eval('storage_ticks'), expected)
                self.assertEqual(guest.eval('storage_ticks'), expected)
        for option in ('true', "'unknown'"):
            with self.subTest(option=option), self.assertRaisesRegex(LuaError, 'join storage ticks refused'):
                self.session(f'X4LAN_CONFIG.native_gate_join_anit=true; X4LAN_CONFIG.native_gate_join_storage_ticks={option}')
        with self.assertRaisesRegex(LuaError, 'join storage ticks refused'):
            self.session("""
X4LAN_CONFIG.native_gate_join_anit=false
X4LAN_CONFIG.native_gate_join_storage_ticks=true
local g=package.loadlib('gate')()
g.join_storage_ticks=function(v) return v end
""")

    def test_waiting_dock_trace_needs_a_matching_gate(self):
        host, text = self.session()
        self.joiner(text)
        with self.assertRaisesRegex(LuaError, 'join dock queues refused'):
            self.session('X4LAN_CONFIG.native_gate_join_dock_queues=true')
        extra = """
X4LAN_CONFIG.native_gate_join_dock_queues=true
local g=package.loadlib('gate')()
g.join_dock_queues=function(v) observed_queues=v;return v end
"""
        host, text = self.session(extra)
        guest = self.joiner(text, extra)
        self.assertEqual(host.eval('observed_queues'), 1)
        self.assertEqual(guest.eval('observed_queues'), 1)

    def test_forced_navigation_reference_is_opt_in_on_both_sides(self):
        for option, expected in [('nil', None), ('false', None), ('true', 1)]:
            with self.subTest(option=option):
                extra = f"""
X4LAN_CONFIG.native_gate_join_forced_ref={option}
local g=package.loadlib('gate')()
g.join_forced_ref=function(v) forced=v;return v end
"""
                host, text = self.session(extra)
                guest = self.joiner(text, extra)
                self.assertEqual(host.eval('forced'), expected)
                self.assertEqual(guest.eval('forced'), expected)
        for option in ('true', "'unknown'"):
            with self.subTest(option=option), self.assertRaisesRegex(LuaError, 'join forced reference refused'):
                self.session(f'X4LAN_CONFIG.native_gate_join_forced_ref={option}')

    def test_the_joiner_declares_the_session_state_of_t_plus_1_wreck_included(self):
        session, text = self.session()
        self.assertTrue(text.startswith('fixture=v2|'+','.join(SAVED)+'|000000010000|1.2.3/1.2.3/'), text)
        self.assertIn('\nworld_hash=WORLD_IMPORTED_1:10:12:', text)       # the last capture before T (stride 5)
        joiner = self.joiner(text)
        self.assertEqual(joiner.eval('reports'), 1)
        mine, theirs = joiner.eval(f'hashed[{T+1}]'), session.eval(f'hashed[{T+1}]')
        self.assertEqual(mine, theirs)                                     # the whole declared state of T+1
        self.assertIn('|8/dead/body0:none/body1:none|', mine)              # the wreck's row, as the session's
        self.assertIn(f'|1/{100+T+1}/100000/-1/0.25/0/0/99/89/raw:', mine)  # actor 1 sampled through GetComponentData
        self.assertIn('WORLD_IMPORTED_1:10:12:', mine)                     # the session's world state until the joiner's own capture
        self.assertEqual(len(joiner.globals().refusals), 0)
        lines = self.lines(joiner)
        self.assertFalse([l for l in lines if 'ERROR' in l], lines)
        self.assertEqual(sum('SNAPSHOT_JOIN_ACTOR id=' in l for l in lines), 12)
        self.assertTrue(any('SNAPSHOT_JOIN_ACTOR id=8 ' in l and l.endswith(' session=dead joiner=dead') for l in lines))
        # The session's guns, registered at the restore (the wreck's too: they are still on it), none by the sample.
        self.assertEqual(sorted(joiner.globals().registered.values()), sorted(session.globals().registered.values()))
        self.assertEqual(len(joiner.globals().registered), 36)
        self.assertIn('JOIN_FIXTURE_GUNS id=8 session=1.2.3 registered=1.2.3 absent=- refused=-', '\n'.join(lines))
        self.assertEqual(joiner.eval('watched'), SAVED[0]+',')            # the world watch, armed before the joiner's capture
        # The next ticks go on from the restored state: the joiner's own capture at the stride tick.
        for tick in (T+2, T+3):
            joiner.execute(f'world.tick={tick};state.issued={tick};update()')
            session.execute(f'world.tick={tick};state.issued={tick};update()')
            self.assertEqual(joiner.eval(f'hashed[{tick}]'), session.eval(f'hashed[{tick}]'))
        self.assertIn(f'WORLD_IMPORTED_1:{T+3}:12:', joiner.eval(f'hashed[{T+3}]'))

    CENSUS = 'X4LAN_CONFIG.native_gate_world_hash_join=true\nX4LAN_CONFIG.native_gate_status_stride=5\n'

    MOTION = """
X4LAN_CONFIG.native_gate_motion_digest=true
local g=package.loadlib('gate')()
g.motion_digest=function(t) return 'digest'..t end
g.motion_digest_status=function() return 'ok' end
captures={}
g.motion_digest_rows=function(t,b,c,d,e,f)
 assert(t==b and t==c and t==d and t==e and t==f)
 captures[#captures+1]=t
 if #captures==2 then return nil end
 return 'MOTION_STEP tick='..t..'\\nMOTION_SHIP tick='..t..' key=1\\n'
end
"""

    def test_join_motion_log_is_bounded_and_does_not_change_the_digest(self):
        save_at = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=3, nonce=7)))}
        extra = self.MOTION + 'X4LAN_CONFIG.native_gate_join_motion_steps=2'
        baseline, _ = self.session(self.MOTION, last=T+3, inputs=save_at)
        self.assertEqual(len(baseline.globals().captures), 0)
        host, text = self.session(extra, last=T+3, inputs=save_at)
        guest = self.joiner(text, extra)
        for tick in (T+2, T+3):
            guest.execute(f'world.tick={tick};state.issued={tick};update()')
        for lua in (host, guest):
            self.assertEqual(list(lua.globals().captures.values()), [T+1, T+2])
            lines = '\n'.join(self.lines(lua))
            self.assertIn(f'MOTION_SHIP tick={T+1} key=1', lines)
            self.assertIn(f'JOIN_MOTION_MISSING tick={T+2}', lines)
            for tick in range(T+1, T+4):
                self.assertEqual(lua.globals().hashed[tick], baseline.globals().hashed[tick])

    def test_join_event_filter_starts_at_save_and_reads_new_ring_rows_once(self):
        save_at = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=3, nonce=7)))}
        extra = self.MOTION + """
X4LAN_CONFIG.native_gate_join_motion_steps=2
X4LAN_CONFIG.native_gate_join_event_types={10,12}
X4LAN_CONFIG.native_gate_desync_rings=true
X4LAN_CONFIG.native_gate_event_order=true
g.event_order=function() return 1 end
g.event_rows_ring=function() return 1 end
g.rows_dump=function() error('must not drain the desync ring') end
g.event_order_status=function() return 'armed=1 rows='..(state.issued+1)..' row_overwritten=0' end
g.event_order_row=function(i)
 local kind=(i==13 and 'b') or (i==14 and 'c') or 'a'
 return 'index='..i..' tick='..i..' etype='..kind
end
"""
        host, text = self.session(extra, last=T+3, inputs=save_at)
        guest = self.joiner(text, extra)
        for tick in (T+2, T+3):
            guest.execute(f'world.tick={tick};state.issued={tick};update()')
        for lua in (host, guest):
            rows = [line.split('JOIN_EVENT ')[1] for line in self.lines(lua) if 'JOIN_EVENT ' in line]
            self.assertEqual(rows, [f'index={T} tick={T} etype=a', f'index={T+2} tick={T+2} etype=c'])
        for bad in ('{}', '{0}', '{1.5}', '{4294967295}', 'true'):
            with self.subTest(bad=bad), self.assertRaisesRegex(LuaError, 'native_gate_join_event_types'):
                self.session(extra + f'X4LAN_CONFIG.native_gate_join_event_types={bad}')
        with self.assertRaisesRegex(LuaError, 'native_gate_join_event_types'):
            self.session(extra + 'X4LAN_CONFIG.native_gate_event_rows=1')

        # A delayed event may need a longer window than the ship dump.
        # Compare both clients' digests to the original, shorter recording.
        for steps in (1, 3):
            cfg = extra + f'X4LAN_CONFIG.native_gate_join_event_steps={steps}'
            session, text = self.session(cfg, last=T+4, inputs=save_at)
            joiner = self.joiner(text, cfg)
            for tick in range(T+2, T+5):
                joiner.execute(f'world.tick={tick};state.issued={tick};update()')
            for lua in (session, joiner):
                events = [line.split('JOIN_EVENT ')[1] for line in self.lines(lua) if 'JOIN_EVENT ' in line]
                expected = [f'index={T} tick={T} etype=a']
                if steps == 3:
                    expected += [f'index={T+2} tick={T+2} etype=c', f'index={T+3} tick={T+3} etype=a']
                self.assertEqual(events, expected)
                self.assertEqual(list(lua.globals().captures.values()), [T+1, T+2])
                for tick in range(T+1, T+4):
                    self.assertEqual(lua.globals().hashed[tick], host.globals().hashed[tick])
        for bad in ('0', '2049', '1.5', 'true', 'false'):
            with self.subTest(bad=bad), self.assertRaisesRegex(LuaError, 'native_gate_join_event_steps'):
                self.session(extra + f'X4LAN_CONFIG.native_gate_join_event_steps={bad}')
        with self.assertRaisesRegex(LuaError, 'native_gate_join_event_steps'):
            self.session(self.MOTION + 'X4LAN_CONFIG.native_gate_join_event_steps=2')

    def test_join_motion_log_refuses_an_invalid_window_or_missing_digest(self):
        idle, _ = self.session(self.MOTION + 'X4LAN_CONFIG.native_gate_join_motion_steps=512')
        self.assertEqual(len(idle.globals().captures), 0)
        for value in ('0', '513', '1.5', 'true'):
            with self.subTest(value=value), self.assertRaisesRegex(LuaError, 'native_gate_join_motion_steps'):
                self.session(self.MOTION + f'X4LAN_CONFIG.native_gate_join_motion_steps={value}')
        with self.assertRaisesRegex(LuaError, 'native_gate_join_motion_steps'):
            self.session('X4LAN_CONFIG.native_gate_join_motion_steps=1')

    def test_join_motion_window_can_start_later(self):
        save_at = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=3, nonce=7)))}
        extra = self.MOTION + 'X4LAN_CONFIG.native_gate_join_motion_steps=1; X4LAN_CONFIG.native_gate_join_motion_from=1'
        baseline, _ = self.session(self.MOTION, last=T+3, inputs=save_at)
        host, text = self.session(extra, last=T+3, inputs=save_at)
        guest = self.joiner(text, extra)
        for tick in (T+2, T+3):
            guest.execute(f'world.tick={tick};state.issued={tick};update()')
        for lua in (host, guest):
            self.assertEqual(list(lua.globals().captures.values()), [T+2])
            for tick in range(T+1, T+4):
                self.assertEqual(lua.globals().hashed[tick], baseline.globals().hashed[tick])
        for value in ('-1', '4097', '1.5', "'x'"):
            with self.subTest(value=value), self.assertRaisesRegex(LuaError, 'native_gate_join_motion_from'):
                self.session(self.MOTION + f'X4LAN_CONFIG.native_gate_join_motion_steps=1; X4LAN_CONFIG.native_gate_join_motion_from={value}')
        with self.assertRaisesRegex(LuaError, 'native_gate_join_motion_from'):
            self.session(self.MOTION + 'X4LAN_CONFIG.native_gate_join_motion_from=1')

    def test_plot_watch_pulse_only_at_the_join_boundary(self):
        save_at = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=3, nonce=7)))}
        for enabled in (False, True):
            extra = f'X4LAN_CONFIG.native_gate_join_plot_watch={str(enabled).lower()}'
            extra += """
local g=package.loadlib('gate')()
g.ui_inventory_player=function(k) if k~=2 then return tostring(100+k) end end
local record=AddUITriggeredEvent
AddUITriggeredEvent=function(screen,control,players)
 record(screen,control)
 if control=='JoinPlotWatch' then named=players[1].id..','..players[2].id..','..players[3].id end
end
"""
            host, text = self.session(extra, inputs=save_at)
            guest = self.joiner(text, extra)
            for lua in (host, guest):
                rows = [r for r in lua.eval('raised').values() if r.startswith('JoinPlotWatch@')]
                self.assertEqual(rows, [f'JoinPlotWatch@{T+1}'] if enabled else [])
                self.assertEqual(lua.eval('named'), '101,0,103' if enabled else None)

    def test_the_waiting_steps_are_tied_anew_at_t_plus_1_on_every_client(self):
        # native_gate_own_ties: only the guest's X4 loaded and tied every step to player 1; so every client ties them anew
        save_at = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=3, nonce=7)))}
        for enabled in (False, True):
            extra = f'X4LAN_CONFIG.native_gate_own_ties={str(enabled).lower()}'
            extra += """
tie_calls=0
package.loadlib('gate')().mpp_ties=function() tie_calls=tie_calls+1;return 3 end
"""
            host, text = self.session(extra, inputs=save_at)
            for lua in (host, self.joiner(text, extra)):
                self.assertEqual(lua.eval('tie_calls'), int(enabled))
                rows = [r for call in lua.globals().logs.values() for r in str(call).splitlines() if 'MPP_TIES' in r]
                self.assertEqual(len(rows), int(enabled))
                self.assertTrue(all(f'MPP_TIES tick={T+1} why=join tied=3' in r for r in rows), rows)

    def test_the_join_census_captures_the_world_at_t_plus_1_on_the_session_and_the_joiner(self):
        # native_gate_world_hash_join (1.6): a session client that applied the SAVE_AT of T captures its world at T+1 (in the
        # mask or not), the joiner at its tick base + 1; both declare that capture from T+1 on, the strides stay. T+1 is a
        # written tick (status stride 5: 13 is none), so its WORLD_HASH line is in the log.
        save_at = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=3, nonce=7)))}
        session, text = self.session(extra=self.CENSUS, inputs=save_at)
        self.assertIn(f'WORLD_IMPORTED_1:{T+1}:12:', session.eval(f'hashed[{T+1}]'))
        self.assertIn('WORLD_IMPORTED_1:10:12:', session.eval(f'hashed[{T}]'))
        self.assertIn(f'NATIVE_GATE WORLD_HASH tick={T+1} objects=12', '\n'.join(self.lines(session)))
        self.assertIn('NATIVE_GATE WORLD_HASH_JOIN_ARMED slot=1 joiner=0', '\n'.join(self.lines(session)))
        self.assertIn('NATIVE_GATE JOIN_ARMED slot=1 save=report joiner=0 absent=', '\n'.join(self.lines(session)))   # the J1 --expect
        joiner = self.joiner(text, extra=self.CENSUS)
        self.assertEqual(joiner.eval(f'hashed[{T+1}]'), session.eval(f'hashed[{T+1}]'))
        lines = '\n'.join(self.lines(joiner))
        self.assertIn(f'NATIVE_GATE WORLD_HASH tick={T+1} objects=12', lines)
        self.assertNotIn('ERROR', lines)
        # A joiner's first frame is a written tick with or without the census (J1 j1-11's joiner held tick 634 and lost its
        # JOIN_ADMITTED line and JOIN_UNPAIRED rows).
        held = self.joiner(text, extra='X4LAN_CONFIG.native_gate_status_stride=5')
        self.assertTrue(any(l.startswith('[X4LAN] NATIVE_GATE JOIN_ADMITTED base=12 ') for l in self.lines(held)), self.lines(held)[-5:])
        # A client outside the saver mask captures too (every client applies the SAVE_AT); without one, nothing extra.
        other = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=2, nonce=7)))}
        outside, _ = self.session(extra=self.CENSUS, inputs=other)
        self.assertEqual(outside.eval(f'hashed[{T+1}]'), session.eval(f'hashed[{T+1}]'))
        plain, _ = self.session(extra=self.CENSUS)
        self.assertIn('WORLD_IMPORTED_1:10:12:', plain.eval(f'hashed[{T+1}]'))
        # The key needs the join and the stride; only true.
        with self.assertRaisesRegex(LuaError, 'native_gate_world_hash_join needs native_gate_join'):
            self.runtime('p1', 'nil', 100, extra=self.CENSUS)
        with self.assertRaisesRegex(LuaError, 'native_gate_world_hash_join must be true'):
            self.runtime('p1', "{save='report',absent={3}}", 100, extra="X4LAN_CONFIG.native_gate_world_hash_join='yes'")

    # The spread census beside the join census (a play session with an open slot): full and spread calls are recorded.
    SPREAD = """
local g=package.loadlib('gate')()
full_calls={};spread_calls={}
local capture=g.world_capture
g.world_capture=function(tick) full_calls[#full_calls+1]=tick;return capture(tick) end
g.world_capture_spread=function(tick,first,publish,finish,schema)
 spread_calls[#spread_calls+1]=table.concat({tick,first,publish,finish},',')
 if finish==1 or tick==publish then return capture(tick) end
 return 0
end
g.world_spread_status=function() return 'cycles=1' end
X4LAN_CONFIG.native_gate_world_hash_spread=%d
"""

    def test_the_spread_census_runs_beside_the_join_census_and_t_plus_1_stays_one_full_capture(self):
        # Stride 5, save tick T=12. K=4: the cycle 12..15 is open at T and published there (early), T+1 a full capture on
        # both, nothing more until the cycle 17..20. K=3: T+1=13 is the first tick of the cycle 13..15, which neither side
        # opens (the full capture of 13 stands until 20). K=2: T is before the cycle 14..15, which both read in parts.
        save_at = {4: (3, join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=T, mask=3, nonce=7)))}
        for k, session_parts, joiner_parts in (
                (4, ['7,7,10,0', '8,7,10,0', '9,7,10,0', '10,7,10,0', '12,12,15,1', '17,17,20,0', '18,17,20,0', '19,17,20,0', '20,17,20,0'],
                 ['17,17,20,0', '18,17,20,0', '19,17,20,0', '20,17,20,0']),
                (3, ['8,8,10,0', '9,8,10,0', '10,8,10,0', '18,18,20,0', '19,18,20,0', '20,18,20,0'],
                 ['18,18,20,0', '19,18,20,0', '20,18,20,0']),
                (2, ['9,9,10,0', '10,9,10,0', '14,14,15,0', '15,14,15,0', '19,19,20,0', '20,19,20,0'],
                 ['14,14,15,0', '15,14,15,0', '19,19,20,0', '20,19,20,0'])):
            with self.subTest(k=k):
                extra = self.CENSUS + self.SPREAD % k
                session, text = self.session(extra=extra, inputs=save_at)
                joiner = self.joiner(text, extra=extra)
                for tick in range(T+2, 21):
                    joiner.execute(f'world.tick={tick};state.issued={tick};update()')
                    session.execute(f'world.tick={tick};state.issued={tick};update()')
                for tick in range(T+1, 21):
                    self.assertEqual(joiner.eval(f'hashed[{tick}]'), session.eval(f'hashed[{tick}]'), tick)
                self.assertIn(f'WORLD_IMPORTED_1:{T+1}:12:', session.eval(f'hashed[{T+1}]'))
                self.assertIn('WORLD_IMPORTED_1:20:12:', session.eval('hashed[20]'))
                first = max(2, 5 - k + 1)   # the first cycle, 2..5 at most
                self.assertEqual(list(session.globals().spread_calls.values()), [f'{t},{first},5,0' for t in range(first, 6)] + session_parts)
                self.assertEqual(list(joiner.globals().spread_calls.values()), joiner_parts)
                self.assertEqual(list(session.globals().full_calls.values()), [1, T+1])
                self.assertEqual(list(joiner.globals().full_calls.values()), [T+1])
                for lua in (session, joiner):
                    self.assertFalse([l for l in self.lines(lua) if 'ERROR' in l])

    def test_a_wreck_without_its_guns_is_logged_and_a_live_actor_without_one_refused(self):
        _, text = self.session()
        joiner = self.joiner(text, before='world.wreck_guns=false')
        self.assertIn('JOIN_FIXTURE_GUNS id=8 session=1.2.3 registered=- absent=1.2.3 refused=-', '\n'.join(self.lines(joiner)))
        self.assertEqual(len(joiner.globals().registered), 33)
        self.assertEqual(joiner.eval('reports'), 1)
        joiner = self.joiner(text, before='world.refuse_guns_of=8')       # the gate refuses the wreck's guns: logged
        self.assertIn('JOIN_FIXTURE_GUNS id=8 session=1.2.3 registered=- absent=- refused=1.2.3', '\n'.join(self.lines(joiner)))
        self.assertEqual(joiner.eval('reports'), 1)
        changed = text.replace('1.2.3/1.2.3/', '1.2.4/1.2.3/', 1)          # actor 1: a slot this world has no gun in
        self.refused(self.joiner(changed), r'fixture actor 1 \(live at T\) has no gun in slot 4')
        self.refused(self.joiner(text, before='world.refuse_guns_of=2'), 'fixture gun registration refused actor=2 slot=1')

    def test_a_wreck_of_the_session_operational_on_the_joiner_is_refused(self):
        _, text = self.session()
        self.refused(self.joiner(text, before='world.wreck_live=true'),
                     'fixture actor 8 was a wreck in the session at T .* operational component on this joiner')

    def test_a_fixture_state_of_an_older_saver_or_another_fixture_is_refused(self):
        _, text = self.session()
        older = text.split('\n')
        older[0] = 'fixture=v1|' + ','.join(SAVED)
        self.refused(self.joiner('\n'.join(older)), r'v2\|ids\|dead\|guns')
        other = text.replace(SAVED[3], f'{1:016x}', 1)
        self.refused(self.joiner(other), 'is not this client fixture')

    def test_the_world_state_without_a_capture_is_refused(self):
        _, text = self.session()
        lines = [l if not l.startswith('world_hash=') else 'world_hash=-' for l in text.split('\n')]
        self.refused(self.joiner('\n'.join(lines)), 'session world hash state - is no WORLD_IMPORTED_1 state')

    def test_the_session_dead_digits_follow_the_samples(self):
        _, early = self.session(last=T)
        lua, _ = self.session(extra='', last=DIES-1)
        self.assertIn('|000000000000|', lua.eval('X4LAN_JOIN_CORE.state_text()'))
        self.assertIn('|000000010000|', early)

    PILOT = '''
      X4LAN_CONFIG.native_gate_serial_pathing=true
      X4LAN_CONFIG.native_gate_pilot_inputs=true
      X4LAN_CONFIG.native_gate_pilot_slots={SAVED[1],SAVED[2],SAVED[3]}
      X4LAN_CONFIG.native_gate_pilot_source='script'
      X4LAN_CONFIG.native_gate_pilot_window={%d,%d}
      local gate=package.loadlib('gate')()
      gate.pilot_inputs=function() return 1 end
      gate.pilot_inputs_status=function() return 'armed=1' end
      gate.pilot_inputs_frame=function() return 'PILOT_1:0' end
      gate.pilot_absent=function(mask) assert(mask==4);return 1 end
      gate.pilot_absent_state=function() return 'v1|absent=4' end
      gate.pilot_absent_restore=function(text) assert(text=='v1|absent=4');return 1 end
    '''

    def test_the_pilot_window_state_joins_only_before_take_2(self):
        # The session's window and its take-2 (start - 5) after T+1: the window's Lua state is still unset on the session.
        session, text = self.session(extra=self.PILOT % (T+6, 600))
        self.assertIn(f'\npilot_window=v1|{T+6},600\n', text)
        self.assertIn('\npilot_absent=v1|absent=4\n', text)
        joiner = self.joiner(text, extra=self.PILOT % (T+6, 600))
        self.assertEqual(joiner.eval(f'hashed[{T+1}]'), session.eval(f'hashed[{T+1}]'))
        self.assertFalse([l for l in self.lines(joiner) if 'ERROR' in l])
        # A session at or past take-2 (inside the window, or after it) and a joiner with another window are refused.
        for window in ((T+5, 600), (2, 5)):
            _, text = self.session(extra=self.PILOT % window)
            self.refused(self.joiner(text, extra=self.PILOT % window), f'session tick T={T} is past the pilot window take-2')
        _, text = self.session(extra=self.PILOT % (T+6, 600))
        self.refused(self.joiner(text, extra=self.PILOT % (T+7, 600)), f'session pilot window v1\\|{T+6},600 is not this client window')

    # Slot 3 (absent at the start) with a start kit: the gate's handover and abort, slot 3's scope and X4's inventory.
    GRANTS = '''
      gate.pilot_handover=function(k,h) return 1 end
      gate.pilot_abort=function(k) return 1 end
      gate.mpp_scope=function(k) scoped=k;return 1 end
      gate.mpp_unscope=function(k) scoped=nil;return 1 end
      added={};held={}
      AddInventory=function(_,ware,amount) added[#added+1]=scoped..':'..ware..'='..amount;held[ware]=(held[ware] or 0)+amount end
      GetPlayerInventory=function() local out={};for w,n in pairs(held) do out[w]={amount=n} end;return out end
      X4LAN_CONFIG.native_gate_player_identity_plan={mode='coop',kits={{slot=3,inventory={{ware='inv_tst',amount=2}}}}}
    '''

    @staticmethod
    def record(op, tick, **kw):
        return (3, join.record_blob(join.encode_record(op=op, slot=3, tick=tick, **kw)))

    def test_a_rejoin_in_the_running_session_is_not_given_its_start_inventory_again(self):
        # Issue 9: slot 3 hands over (its kit at H+12), drops (ABORT), joins again: its player kept the wares in the
        # world, so the second handover adds nothing. Every client decides it from the session's record (slot_given).
        dropped = join.REASON_CODES['dropped']
        inputs = {20: self.record(join.OP_HANDOVER, 40), 60: self.record(join.OP_ABORT, 59, reason=dropped),
                  70: self.record(join.OP_HANDOVER, 90)}
        extra = self.PILOT % (T+6, 600) + self.GRANTS
        session, _ = self.session(extra=extra, last=103, inputs=inputs)
        self.assertEqual(list(session.globals().added.values()), ['3:inv_tst=2'])            # once, not twice
        lines = self.lines(session)
        self.assertTrue([l for l in lines if 'KIT_INVENTORY tick=52 slot=3 why=handover wares=1 applied=1' in l], lines[-40:])
        self.assertTrue([l for l in lines if 'KIT_INVENTORY tick=102 slot=3 why=handover wares=1 applied=0 given_before=1' in l])
        self.assertIn('\ngrants=v1|3:kit\n', '\n' + session.eval('X4LAN_JOIN_CORE.state_text()') + '\n')

    def test_a_first_handover_still_gives_and_a_joiner_takes_the_record_from_the_package(self):
        # A fresh session's first handover gives the kit (and the package says so); a client that joined between the two
        # handovers holds the record from the package and decides the second one as the session does (no add): without it,
        # it would add the kit alone = a desync.
        extra = self.PILOT % (T+6, 600) + self.GRANTS
        before, text = self.session(extra=extra, last=T+1)
        self.assertIn('\ngrants=v1|-\n', '\n' + text + '\n')                                 # nothing given yet at T
        first, _ = self.session(extra=extra, last=53, inputs={20: self.record(join.OP_HANDOVER, 40)})
        self.assertEqual(list(first.globals().added.values()), ['3:inv_tst=2'])
        package = first.eval('X4LAN_JOIN_CORE.state_text()')
        grants = [l for l in package.split('\n') if l.startswith('grants=')]
        self.assertEqual(grants, ['grants=v1|3:kit'])
        again = {70: self.record(join.OP_HANDOVER, 90)}
        restore = "X4LAN_JOIN_CORE.providers.grants.restore('%s')" % grants[0][len('grants='):]
        joined, _ = self.session(extra=extra, last=103, inputs=again, slot='p2', loaded=restore)
        self.assertEqual(list(joined.globals().added.values()), [])                           # as the session: nothing again
        self.assertTrue([l for l in self.lines(joined) if 'KIT_INVENTORY tick=102 slot=3 why=handover wares=1 applied=0 given_before=1' in l])
        unaware, _ = self.session(extra=extra, last=103, inputs=again, slot='p2')               # without the record: it would add
        self.assertEqual(list(unaware.globals().added.values()), ['3:inv_tst=2'])
        with self.assertRaises(LuaError):
            before.execute("X4LAN_JOIN_CORE.providers.grants.restore('3:kit')")              # another form

    # A session's saves (autosave, a person's save) and a join. Their preparation takes runtime IDs, so a joiner makes the
    # saves the session makes, at the same ticks.
    SAVES = """
X4LAN_CONFIG.native_gate_milestones={save=true,watch={}};X4LAN_CONFIG.native_gate_save_every=%s
local g=package.loadlib('gate')();arms={};notices={}
require('ffi').C.GetCurrentGameTime=function() return 7+(state.issued-1)/60 end
g.save_arm=function(at) arms[#arms+1]=at..'@'..state.issued;armed_at=at;return 1 end
g.save_result=function(at) return 'done|'..(at or armed_at)..'|1234|'..string.rep('ab',32)..'|2500|-' end
"""

    def saves(self, J, last, every='nil', joiner_every='nil', acts=None, announce=35):
        """A session that saves for a joiner at step J and that joiner, both up to step `last`: their armings after J
        ('T@tick') and the session. acts: {tick: Lua run before that tick's frame, on every client that runs it}."""
        acts = acts or {}
        at = {J-announce: join.record_blob(join.encode_record(op=join.OP_SAVE_AT, slot=3, tick=J, mask=3, nonce=7))}

        def run(lua, first, end, state=None):
            for tick in range(first, end+1):
                lua.execute(f"world.tick={tick};state.issued={tick};state.inputs={{'','','{at.get(tick, '')}'}};{acts.get(tick, '')}")
                lua.execute('update()')
                if tick == J: state = lua.eval('X4LAN_JOIN_CORE.state_text()')
            self.assertEqual([l for l in self.lines(lua) if 'NATIVE_GATE ERROR' in l], [])
            return state
        session, _ = self.session(self.SAVES % every, last=T+1,
                                  loaded='X4LAN_NATIVE_GATE_DEFAULTS={pending={},notice=function(text) notices[#notices+1]=text end}')
        text = run(session, T+2, last)
        joiner = self.runtime('p3', "{joiner={package='./extensions/x4_lan_lab/native/join.x4join',sha=string.rep('d',64),mode='report'},absent={3}}",
                              200, self.SAVES % joiner_every, join_base=str(J), text=_lua_string(text))
        joiner.execute(f'state.report_tick={J}')
        run(joiner, J+1, last)
        self.joined = joiner
        after = [a for a in session.globals().arms.values() if int(a.split('@')[1]) > J]
        self.assertEqual(list(joiner.globals().arms.values()), after)
        return after, session, text

    @staticmethod
    def asks(file, name, at):
        """A request as X4 gives it: the script ran at step `at`, its time is player.age, whole seconds (7 s at step 1)."""
        return (f"events['X4LAN_Saves.Request'](nil,'1|{file}|{name}');"
                f"events['X4LAN_Saves.RequestTime'](nil,{7+(at-1)//60})")

    def test_a_joiner_saves_at_the_autosave_interval_of_now(self):
        # Somebody turned the autosave on after the start (off in a game with open slots): a joiner's settings know nothing of it.
        after, _, text = self.saves(200, 640, every=300)
        self.assertEqual(after, ['300@270', '600@570'])
        self.assertIn('|300|-|0|0|0\n', text[text.index('\nperiodic_save='):])
        after, _, _ = self.saves(200, 640, every='nil', joiner_every=300)       # ...or off
        self.assertEqual(after, [])

    def test_a_joiner_knows_how_many_autosaves_have_met_a_call(self):
        # the last number of the row (calls=, PERIODIC_SAVE_RETRY); the retry under way and its tries stand before it
        _, _, text = self.saves(200, 210, every=300)
        at = text.index('\nperiodic_save=')
        end = text.index('\n', at+1)
        self.assertEqual(text[end-len('|300|-|0|0|0'):end], '|300|-|0|0|0')
        told = text[at:end-len('|-|0|0|0')] + '|500|2|0|4'
        joiner = self.runtime('p3', "{joiner={package='./extensions/x4_lan_lab/native/join.x4join',sha=string.rep('d',64),mode='report'},absent={3}}",
                              200, self.SAVES % 'nil', join_base='200', text=_lua_string(text[:at]+told+text[end:]))
        joiner.execute("world.tick=201;state.issued=201;state.report_tick=200;state.inputs={'','',''};update()")
        self.assertIn(told+'\n', joiner.eval('X4LAN_JOIN_CORE.state_text()'))

    def test_a_change_of_the_autosave_that_is_due_reaches_a_joiner(self):
        # asked at 90 (its time names step 61), due 2 s and 60 steps later, at 241; the save of the joiner at 200
        after, session, _ = self.saves(200, 420, every=300, joiner_every=300, acts={90: self.asks('autosave', 'off', 90)})
        self.assertEqual(after, [])
        self.assertTrue([l for l in self.lines(session) if 'PERIODIC_SAVE every=off at=241' in l])

    def test_an_autosave_at_a_joins_save_is_made_behind_it(self):
        for J in (270, 298, 300, 302):
            with self.subTest(J=J):
                after, session, _ = self.saves(J, 640, every=300)
                self.assertEqual(after, [f'{J+32}@{J+2}', '600@570'])
                self.assertEqual(len(session.globals().arms), 2)
        after, session, _ = self.saves(303, 640, every=300)                       # done before the join's save: nothing moves
        self.assertEqual(after, ['600@570'])
        self.assertEqual(list(session.globals().arms.values()), ['300@270', '600@570'])

    # Sectors have owners, and nobody owns one since the join was asked for (JOIN_WAITS): `whole` is 1, but for the steps
    # behind the join's save until everybody has said it anew (settled.rs), here up to `again`.
    OWNED = '''
      X4LAN_CONFIG.native_gate_sector_owner={every=600,spread=true,lane=true}
      shut={}
      package.loadlib('gate')().own_snap=function(op,tick,text)
       if op==19 then return 'role=share sectors=149 owned=0 far=1' end
       if op==22 then if text:match('^save:') then shut[#shut+1]=text..'@'..state.issued end;return 'role=joins' end
       if op==23 and text:match('^words:') then return '' end
       if op==23 then
        local whole=(state.issued>=%d and state.issued<=%d or state.issued>=%d) and 1 or 0
        return 'role=whole whole='..whole..' left=0 joins=4.4.77.0120 far=1'
       end
       return op==8 and 'role=scope sectors=0 found=1' or op==20 and 'role=pieces' or op==15 and 'done=0' or ''
      end
      X4LAN_CONFIG.native_gate_sector_saves=%s
    '''

    def owned(self, J, last, every, again, way, acts=None, whole=0):
        """`saves` with owners: the armings behind J. What the owners' part hears of saves is the same on both, too, but for the
        joiner's first step, in which it takes up what it loaded."""
        every = f'{every};' + self.OWNED % (whole, J, again, way)
        after, session, _ = self.saves(J, last, every=every, joiner_every=every, acts=acts)
        shut, own = ([a for a in lua.globals().shut.values() if int(a.split('@')[1]) > J+1] for lua in (session, self.joined))
        self.assertEqual(own, shut)
        return after, shut, list(self.joined.globals().shut.values())[:1]

    def test_an_autosave_that_waits_for_the_owners_when_somebody_joins_is_the_joiners_too(self):
        # Due at 300, asked for at 270; the last sector is nobody's at 285, so the join's save is 320, and the autosave is made
        # behind it, at 352. Whoever joins has to know that all is told.
        for way in ('nil', "'round'"):
            for again in (321, 360):
                with self.subTest(way=way, again=again):
                    after, shut, first = self.owned(320, 560, 300, again, way, whole=285)
                    self.assertEqual((after[0], first), ('352@322', ['save:3@321']))
                    self.assertEqual(shut[0], 'save:0@354')              # over right behind the save

    def test_sectors_that_are_shut_for_a_save_are_shut_on_a_joiner_too(self):
        # The old way: made at 301, and nobody gets a sector back for 900 steps. A joiner without it would own some alone.
        self.assertEqual(self.owned(320, 1200, 300, 0, "'home'")[2], ['save:1@321'])

    def test_a_persons_save_the_owners_have_yet_to_tell_for_is_the_joiners_too(self):
        # Asked at 100, due at 241: the owners tell from 216 on, behind the join's save (200).
        after, shut, first = self.owned(200, 400, 'nil', 0, 'nil', acts={100: self.asks('save', 'Mine', 100)})
        self.assertEqual((len(after), first, shut[0]), (1, ['save:3@216'], 'save:3@216'))

    def test_a_persons_save_on_its_way_is_made_by_a_joiner_too(self):
        # asked at 100, its time names step 61: 2 s and 60 steps later T = 241, prepared from 216 on
        for J, made in ((140, '241@216'), (200, '241@216'), (214, '241@216'), (215, '242@217'), (230, '257@232'), (243, '270@245')):
            with self.subTest(J=J):
                after, session, _ = self.saves(J, 340, acts={100: self.asks('save', 'Mine', 100)})
                self.assertEqual(after, [made])
                self.assertEqual(len(session.globals().arms), 1)

    def test_a_save_asked_around_a_joins_save_is_asked_again_behind_it(self):
        # The script that tells the Lua ran at step `ran`, heard at `heard`; J = 200. A joiner hears it only when it ran after J.
        # Its time names step 181 for all of them, so the session and the joiner decide alike, whoever hears it when.
        again = []
        for ran, heard in ((185, 187), (199, 201), (200, 200), (200, 201), (205, 207), (240, 242)):
            with self.subTest(ran=ran, heard=heard):
                here = 'true' if ran > 200 else 'JOIN_BASE==nil'
                after, session, _ = self.saves(200, 340, acts={heard: f"if {here} then {self.asks('save', 'Mine', ran)} end"})
                self.assertEqual(after, [])
                rows = [l for l in self.lines(session) if 'PLAYER_SAVE dropped name=Mine slot=1 why=join save_tick=200' in l]
                self.assertEqual(len(rows), 1)
                again.append([l for l in self.lines(session) if 'PLAYER_SAVE again asked slot=1' in l])
        self.assertEqual([len(x) for x in again], [1]*6)                        # and the client that asked asks again, by itself
        self.assertIn('at=272', again[0][0])
        # Its time names a step before the last second, or one after J: a save like any other.
        after, _, _ = self.saves(200, 340, acts={150: self.asks('save', 'Mine', 119)})
        self.assertEqual(after, ['241@216'])
        after, _, _ = self.saves(200, 440, acts={243: self.asks('save', 'Mine', 241)})
        self.assertEqual(after, ['421@396'])

    def test_a_save_heard_before_the_join_was_announced_counts_for_nobody_either(self):
        # J = 220 is announced at 185. A client that hears the request before that and one that hears it after: both drop it.
        for heard in (183, 187):
            with self.subTest(heard=heard):
                after, session, _ = self.saves(220, 360, acts={heard: "if JOIN_BASE==nil then "+self.asks('save', 'Mine', 182)+" end"})
                self.assertEqual(after, [])
                self.assertEqual(list(session.globals().arms.values()), [])

    OWNERS = '''
      X4LAN_CONFIG.native_gate_sector_owner={every=600,spread=true,lane=true}
      local gate=package.loadlib('gate')()
      joins,whole=0,0
      gate.own_snap=function(op,tick,text)
       if op==19 then return 'role=share sectors=149 owned=0 far=1' end
       if op==22 then
        if text:match('^at:') then saved=text;return 'role=joins' end
        if text:match('^words:') then words=text;return 'role=joins same=1' end
        if text=='points' then points=(words or 'none')..' '..tick;return 'role=joins' end
        local slot,on=text:match('^(%d):([01])$')
        joins=slot and joins-joins%2^slot+joins%2^(slot-1)+on*2^(slot-1) or tonumber(text:match('^=(%d+)%.'))
        told=not slot and text or told
        return 'role=joins joins='..joins
       end
       local from=op==23 and tonumber(text:match('^words:(%d+)$'))
       if from then return ({[0]='1f.0.',[2]='38001.'})[from] or '' end
       if op==23 then return string.format('role=whole whole=%d joins=%d.%d.77.0120 far=1',whole,joins,joins) end
       return op==8 and 'role=scope sectors=0 found=1' or op==20 and 'role=pieces' or op==15 and 'done=0' or ''
      end
    '''

    def test_nobody_owns_a_sector_while_somebody_joins_nor_on_the_joiner(self):
        # engine/perf/sector_owner/travel.rs: the session's clients hear at the SAVE_AT that slot 3 joins, and save nothing
        # while a sector has an owner; the joiner takes it from the package; an ABORT ends it.
        ask = {5: self.record(join.OP_SAVE_AT, 9, mask=1, nonce=7)}
        session, text = self.session(extra=self.OWNERS, inputs=ask)
        lines = self.lines(session)
        self.assertTrue([l for l in lines if 'JOIN_WAITS tick=5 k=3 save_tick=9' in l], lines[-20:])
        self.assertIn('\nsector_joins=v2|4.4.77.0120\n', '\n' + text + '\n')
        joined = self.joiner(text, extra=self.OWNERS)
        self.assertEqual((joined.eval('joins'), joined.eval('reports')), (4, 1))
        self.assertEqual(joined.eval('told'), '=4.4.77.0120')         # which sectors the step's check leaves out goes with it, unread
        ask[8] = self.record(join.OP_ABORT, 7, reason=join.REASON_CODES['timeout'])
        given_up, text = self.session(extra=self.OWNERS, inputs=ask)
        self.assertIn('\nsector_joins=v2|0.0.77.0120\n', '\n' + text + '\n')

    def test_what_the_owners_need_alike_goes_along_with_a_join(self):
        # engine/perf/sector_owner/joiners.rs: every client hears which step the save stands behind, as soon as one is made;
        # the words of the saving client go into the package in parts, and the joiner gives them to its gate in one.
        ask = {5: self.record(join.OP_SAVE_AT, 9, mask=1, nonce=7)}
        waits, _ = self.session(extra=self.OWNERS, inputs=ask)
        self.assertIsNone(waits.eval('saved'))                        # some sector still has an owner: no save
        session, text = self.session(extra=self.OWNERS + 'whole=1;', inputs=ask)
        self.assertEqual(session.eval('saved'), 'at:9')
        self.assertIn('\nsector_words=v1|1f.0.38001.\n', '\n' + text + '\n')
        joined = self.joiner(text, extra=self.OWNERS)
        self.assertEqual(joined.eval('words'), 'words:1f.0.38001.')
        self.assertTrue([l for l in self.lines(joined) if 'SECTOR_WORDS letters=11 role=joins same=1' in l])
        self.assertIsNone(joined.eval('points'))

    def test_who_joins_has_the_coordination_points_open_before_the_first_step(self):
        # Row 489: a click of the others in that step is done on the joiner, too (engine/perf/sector_owner/released.rs)
        points = self.OWNERS + 'X4LAN_CONFIG.native_gate_sector_points=true;'
        _, text = self.session(extra=points + 'whole=1;', inputs={5: self.record(join.OP_SAVE_AT, 9, mask=1, nonce=7)})
        seen = self.joiner(text, extra=points + 'seen=gate.own_snap;gate.own_snap=function(op,tick,text) if text=="points" then first=first or tick end return seen(op,tick,text) end;')
        self.assertEqual(seen.eval('first'), 0)

    def test_adapters_without_a_provider_are_refused(self):
        stub = 'X4LAN_NATIVE_PLAYER_ORDERS={bind=function() end,apply=function() end,proposal=function() end};'
        for key in ('native_gate_hybrid', 'native_gate_player_orders'):
            with self.assertRaisesRegex(LuaError, 'hot join: '+key+' keeps Lua state across ticks'):
                self.runtime('p1', "{save='report'}", 100, extra=stub+f'X4LAN_CONFIG.{key}=true')


def _lua_string(text):
    return '[==[' + text + ']==]'


if __name__ == '__main__':
    unittest.main()
