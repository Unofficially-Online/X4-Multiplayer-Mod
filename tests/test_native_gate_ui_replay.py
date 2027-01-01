"""UI replay (presentation/ui/replay/ui_replay.h, native_gate_ui_replay_core.lua, stop reason 164): stock UI actions as events of the
client's slot, applied on every client at the same tick.

Covers the Lua half under LuaJIT with a mocked gate: the value codec, the wrapped Lua C functions (nothing runs before
the apply, the same stock call on every client), the slot ship rule, the scripted run, the section adapter; the probe's
arming with the real probe and multiplexer; the blocked menu entries; the wire section in all three mirrors; the
builder and the option rules. The native half is tested in C: src/native/engine/presentation/ui/replay/tests/test_ui_replay.h."""
import contextlib
import importlib.util
import io
from pathlib import Path
import re
import tempfile
import unittest
from native_text import code, module  # noqa: E402

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT/'tools/dev'
CORE = (DEV/'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
MUX = (DEV/'native_gate_inputs_core.lua').read_text(encoding='utf-8')
PROBE = (DEV/'native_gate_probe.lua').read_text(encoding='utf-8')


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, ROOT/path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


ref = load('native_gate_inputs_uirep', 'tools/dev/native_gate_inputs.py')
options = load('check_gate_options_uirep', 'tools/dev/check_gate_options.py')
players = load('native_gate_players_uirep', 'tools/dev/native_gate_players.py')

# A world two clients share: runtime IDs are equal, Lua IDs are userdata in X4 and tables here.
HARNESS = r'''
  ffi=require('ffi')
  logs={};pushed={};stock_calls={};staged={};results={}
  function log(s) logs[#logs+1]=s end
  -- A Lua ID as X4 hands them out: not a number and not cdata. Userdata cannot be made from Lua, a marked table
  -- stands in; the codec is told through ctx.
  LUAIDS=setmetatable({},{__mode='k'})
  function LuaID(decimal) return newproxy and newproxy(true) end
  ids={}
  function make_id(decimal) local u=newproxy(true);ids[u]=decimal;return u end
  -- X4's converters take one argument: with another number of them they write an error and answer nothing (sale530-0595w14)
  x4_errors={}
  local function one(name,f) return function(...)
   if select('#',...)==1 then return f(...) end
   x4_errors[#x4_errors+1]=name..'(): Invalid number of arguments ('..select('#',...)..', expected 1)'
  end end
  env={
    ConvertIDTo64Bit=one('ConvertIDTo64Bit',function(u) return ids[u] and (ids[u]..'ULL') or error('not an id') end),
    ConvertStringToLuaID=one('ConvertStringToLuaID',function(d) return make_id(d) end),
    ConvertStringTo64Bit=one('ConvertStringTo64Bit',function(d) return tonumber(d)+0ULL end),
    AddUITriggeredEvent=function(screen,control,value) stock_calls[#stock_calls+1]='ui:'..screen..'/'..control end,
    RemoveSofttarget=function() stock_calls[#stock_calls+1]='remove_target' end,
  }
  local function show(v)
    if type(v)=='userdata' then return 'id:'..tostring(ids[v]) end
    if type(v)=='table' then
      local keys={};for k in pairs(v) do keys[#keys+1]=k end
      table.sort(keys,function(a,b) return tostring(a)<tostring(b) end)
      local out={};for _,k in ipairs(keys) do out[#out+1]=tostring(k)..'='..show(v[k]) end
      return '{'..table.concat(out,',')..'}'
    end
    return tostring(v)
  end
  env.CreateOrder=function(...)
    local args,n={...},select('#',...)
    local out={};for i=1,n do out[i]=show(args[i]) end
    stock_calls[#stock_calls+1]='CreateOrder('..table.concat(out,';')..')'
    return 3
  end
  env.SetOrderParam=function(...) stock_calls[#stock_calls+1]='SetOrderParam';return true end
  env.RemoveOrderListParam=function(...) stock_calls[#stock_calls+1]='RemoveOrderListParam';return true end
  KNOWN={['100']='aabbccdd',['200']='11223344',['300']='55667788'}
  SLOT_SHIPS={}
  gate={
    ui_replay_ref=function(d) local c=KNOWN[d];if not c then return nil end;return string.format('%016x',tonumber(d))..c end,
    ui_replay_resolve=function(h)
      local d=string.format('%d',tonumber(h:sub(1,16),16))
      if not KNOWN[d] then return nil,'gone' end
      if KNOWN[d]~=h:sub(17,24) then return nil,'mismatch' end
      return d end,
    ui_replay_push=function(op,hex) pushed[#pushed+1]={op,hex};return PUSH_RESULT or 1 end,
    ui_replay_lua=function(tick) local v=DUE and DUE[tick];return v end,
    ui_replay_bypass=function(on) BYPASS=on end,
    ui_replay_result=function(tick,ok) results[#results+1]=tick..':'..ok end,
    ui_replay_stage=function(slot,hex) staged[#staged+1]=slot..':'..hex;return STAGE_RESULT or 1,STAGE_WHY end,
    ui_replay_take=function(tick,budget) return 'take'..tick..'/'..budget end,
    ui_replay_refusals=function() return REFUSALS end,
    ui_replay_status=function() return 'status' end,
    ui_replay_frame=function() return 'PUIREP_1:x' end,
    ui_replay_fail=function(why) FAILED=why end,
    pilot_stock_inject=function(kind,id,value) stock_calls[#stock_calls+1]='inject:'..kind..'/'..id..'/'..value;return 1 end,
  }
  C={RemoveAllOrders=function(id) stock_calls[#stock_calls+1]='RemoveAllOrders:'..tostring(id) end,
     RemoveAllOrders2=function(id,a,b) stock_calls[#stock_calls+1]='RemoveAllOrders2:'..tostring(id)..':'..tostring(a)..':'..tostring(b) end,
     StartPlayerActivity=function(a) stock_calls[#stock_calls+1]='Start:'..a end,
     StopPlayerActivity=function(a) stock_calls[#stock_calls+1]='Stop:'..a end,
     SetSofttarget=function(id,c) stock_calls[#stock_calls+1]='SetSofttarget:'..tostring(id)..':'..c;return true end}
  function new_session(extra)
    local p={gate=gate,C=C,env=env,log=log,mask=(extra and extra.mask) or 7,slot_ships=function() return SLOT_SHIPS end,script=extra and extra.script,
      fleet=extra and extra.fleet,fleet_tick=extra and extra.fleet_tick,saved_lua=extra and extra.saved_lua,queue_of=extra and extra.queue_of,
      local_mark=extra and extra.local_mark,present=extra and extra.present,min_hull=extra and extra.min_hull,slots=extra and extra.slots,
      slot_lua=extra and extra.slot_lua,own_slot=extra and extra.own_slot,notify=extra and extra.notify,
      ship_apart=extra and extra.ship_apart}
    return X4LAN_UI_REPLAY_CORE.session(p)
  end
'''


def client(**globals_):
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(CORE)
    lua.execute(HARNESS)
    g = lua.globals()
    for name, value in globals_.items():
        g[name] = value
    return lua, g


def values(table):
    return list(table.values())


class CodecTests(unittest.TestCase):
    def test_families(self):
        lua, _ = client()
        cases = {'true': 63, "{'flight'}": 512, "{'travel'}": 1, "{'target','orders'}": 6, "{'travel','target','orders'}": 7, "{'autopilot','dock','weapons'}": 56, "{'target','missiles'}": 66, "{'orders','queue'}": 132}
        for text, mask in cases.items():
            self.assertEqual(lua.eval(f'X4LAN_UI_REPLAY_CORE.families({text})'), mask, text)
        for text in ('false', '{}', "{'seta'}", "{'travel','travel'}", "'travel'"):
            mask, why = lua.eval(f'X4LAN_UI_REPLAY_CORE.families({text})')
            self.assertIsNone(mask, text)
            self.assertTrue(why, text)

    def test_a_call_survives_the_wire_with_one_encoding(self):
        lua, g = client()
        lua.execute('''
          ctx={ref=function(u) return gate.ui_replay_ref(ids[u]) end,
               resolve=function(h,kind) local d,why=gate.ui_replay_resolve(h);if not d then return nil,why end;return kind=='luaid' and make_id(d) or d end}
          local a=make_id('100')
          call={a,'MoveWait',{destination={make_id('200'),{1.5,-2.25,1e7}},playerprecise=true,count=3},false,nil,nil,true}
          hex=assert(X4LAN_UI_REPLAY_CORE.encode_call(call,7,ctx))
          back,n=X4LAN_UI_REPLAY_CORE.decode_call(hex,ctx)
          same={back[2],back[3].playerprecise,back[3].count,back[3].destination[2][1],back[3].destination[2][2],back[3].destination[2][3],
            ids[back[1]],ids[back[3].destination[1]],back[4],back[5],back[7],n}
          -- Keys in canonical order: built the other way round, the same bytes.
          local other={count=3,playerprecise=true,destination={make_id('200'),{1.5,-2.25,1e7}}}
          hex2=assert(X4LAN_UI_REPLAY_CORE.encode_call({make_id('100'),'MoveWait',other,false,nil,nil,true},7,ctx))
        ''')
        same = g.same
        self.assertEqual([same[i] for i in range(1, 9)], ['MoveWait', True, 3, 1.5, -2.25, 1e7, '100', '200'])
        self.assertEqual(same[9], False)
        self.assertIsNone(same[10])
        self.assertEqual(same[11], True)
        self.assertEqual(same[12], 7)
        self.assertEqual(g.hex, g.hex2)
        self.assertTrue(re.fullmatch('[0-9a-f]+', g.hex))
        self.assertLessEqual(len(g.hex)/2, 200)

    def test_refusals(self):
        lua, g = client()
        lua.execute('''
          ctx={ref=function(u) return gate.ui_replay_ref(ids[u]) end,
               resolve=function(h,kind) local d,why=gate.ui_replay_resolve(h);if not d then return nil,why end;return make_id(d) end}
          K=X4LAN_UI_REPLAY_CORE
          function enc(v) return select(2,K.encode_call({v},1,ctx)) end
          deep={{{{{}}}}}
          long=string.rep('x',65)
          big={};for i=1,33 do big[i]=i end
          many={};for i=1,30 do many[i]=make_id('100') end
          r={enc(make_id('999')),enc(0/0),enc(math.huge),enc(deep),enc(long),enc(big),enc(function() end),enc(many)}
          d={select(2,K.decode_call('zz',ctx)),select(2,K.decode_call('01ff',ctx)),select(2,K.decode_call('010000',ctx))}
        ''')
        self.assertEqual([g.r[i] for i in range(1, 9)], ['unmapped', 'number', 'number', 'depth', 'string', 'table', 'type', 'too_long'])
        self.assertEqual(g.d[1], 'encoding')
        self.assertEqual(g.d[2], 'tag')
        self.assertEqual(g.d[3], 'trailing')
        self.assertEqual(lua.eval("select(2,K.decode_call('0105'..string.format('%016x',999)..'aabbccdd',ctx))"), 'gone')
        self.assertEqual(lua.eval("select(2,K.decode_call('0105'..string.format('%016x',100)..'00000000',ctx))"), 'mismatch')


class SessionTests(unittest.TestCase):
    def test_a_told_place_is_a_row_when_it_matters_and_one_line_when_the_ship_is_elsewhere(self):
        lua, g = client()
        lua.execute('''
          lines={};S=new_session({ship_apart=function(k) lines[#lines+1]=k end})
          function told(from,to,slot,did)
            local n=0
            for tick=from,to,15 do if S.place_row(tick,slot,'known Place('..tick..',9a)='..did) then n=n+1 end end
            return n
          end
        ''')
        # what changed nothing: one row in 300 steps for each player, not one for each of the 41 messages
        for slot, did in ((1, 'told'), (2, 'right'), (3, 'wrong 1200')):
            self.assertEqual(lua.eval(f"told(0,600,{slot},'{did}')"), 3)
        self.assertEqual(lua.eval("told(0,150,2,'right')"), 1)   # the steps of a new world begin at 0 again
        # a ship that was set or is not here is always a row, and so is every other event
        for did in ('moved 3', 'crossed 0', 'docked 40', 'lost 0', 'gone'):
            self.assertEqual(lua.eval(f"told(1000,1150,2,'{did}')"), 11)
        self.assertEqual(lua.eval("S.place_row(5,2,'known Health(5,bfba5)=right') and S.place_row(5,2,'order=Attack')"), True)
        self.assertEqual(values(g.lines), [])
        # twenty seconds elsewhere (pilot_places/drift.rs): the row, and the chat line of this PC
        for did in ('wrong 10200 apart', 'gone apart', 'docked 0 apart'):
            self.assertEqual(lua.eval(f"told(2000,2000,2,'{did}')"), 1)
        self.assertEqual(values(g.lines), [2, 2, 2])

    def test_nothing_runs_at_capture_and_every_client_makes_the_same_stock_call(self):
        calls = []
        for slot_client in (1, 2):
            lua, g = client()
            lua.execute('''
              S=new_session()
              ret=env.CreateOrder(make_id('100'),'Attack',{primarytarget=make_id('200')},false,true,false,nil,nil,nil,true)
              captured=#stock_calls
            ''')
            self.assertEqual(g.captured, 0)
            self.assertEqual(g.ret, 0)
            self.assertEqual(len(values(g.pushed)), 1)
            self.assertEqual(g.pushed[1][1], 0x43)
            hex_ = g.pushed[1][2]
            # The apply, on every client alike (the event arrives from the wire).
            lua.execute(f"DUE={{[50]='2:67:{hex_}'}};S.apply(50)")
            calls.append(values(g.stock_calls))
            self.assertEqual(values(g.results), ['50:1'])
            self.assertEqual(g.BYPASS, 0)
            self.assertEqual(g.S.replaying, False)
            self.assertTrue(any('UI_REPLAY_APPLIED tick=50 slot=2 op=67 result=applied what=order=Attack' in l for l in values(g.logs)))
        self.assertEqual(calls[0], calls[1])
        self.assertEqual(calls[0], ['CreateOrder(id:100;Attack;{primarytarget=id:200};false;true;false;nil;nil;nil;true)'])

    def test_an_order_longer_than_one_event_travels_in_parts(self):
        # the interact menu's "Deploy" on a place for a fleet ship: 223 bytes, refused as too_long until 19 Nov
        order = ("env.CreateOrder(make_id('100'),'DeployObjectAtPosition',{destination={make_id('200'),{12345.678,-234.5,98765.4321}},"
                 "objectstodeploy='eq_arg_resourceprobe_01_macro',amountstodeploy=1},false,false,false,nil,nil,nil,true)")
        calls = []
        for slot_client in (1, 2):
            lua, g = client()
            lua.execute('S=new_session();ret=' + order)
            parts = [values(p) for p in values(g.pushed)]
            self.assertEqual(g.ret, 0)
            self.assertEqual([p[0] for p in parts], [0x43, 0x43])
            self.assertEqual([p[1][:2] for p in parts], ['f2', 'f1'])
            self.assertTrue(all(len(p[1]) // 2 <= 160 for p in parts))
            self.assertEqual(g.S.captured, 1)
            # the parts arrive in two ticks, another slot's whole order between them
            lua.execute("pushed={};env.CreateOrder(make_id('100'),'Attack',{},false)")
            other = values(values(g.pushed)[0])[1]
            lua.execute(f"S=new_session();DUE={{[50]='2:67:{parts[0][1]};1:67:{other}',[51]='2:67:{parts[1][1]}'}};S.apply(50);first=#stock_calls;S.apply(51)")
            self.assertEqual(g.first, 1)                        # the other slot's order ran; the part ran nothing
            calls.append(values(g.stock_calls))
            self.assertTrue(any('UI_REPLAY_APPLIED tick=50 slot=2 op=67 result=applied what=part' in l for l in values(g.logs)))
            self.assertTrue(any('UI_REPLAY_APPLIED tick=51 slot=2 op=67 result=applied what=order=DeployObjectAtPosition' in l for l in values(g.logs)))
        self.assertEqual(calls[0], calls[1])
        self.assertIn('DeployObjectAtPosition', calls[0][1])
        # a whole order of the same slot after an unfinished one drops the parts; a last part without its beginning
        # runs nothing and stops nothing
        lua, g = client()
        lua.execute('S=new_session();' + order)
        parts = [values(p) for p in values(g.pushed)]
        lua.execute("pushed={};env.CreateOrder(make_id('100'),'Attack',{},false)")
        whole = values(values(g.pushed)[0])[1]
        lua.execute(f"S=new_session();DUE={{[50]='2:67:{parts[0][1]}',[51]='2:67:{whole}',[52]='2:67:{parts[1][1]}'}};S.apply(50);S.apply(51);S.apply(52)")
        self.assertEqual(len(values(g.stock_calls)), 1)
        self.assertIn('Attack', values(g.stock_calls)[0])
        self.assertIsNone(g.FAILED)
        self.assertTrue(any('UI_REPLAY_APPLIED tick=52 slot=2 op=67 result=refused what=orphan' in l for l in values(g.logs)), values(g.logs)[-3:])
        # too many parts are refused, and the split is by what one event carries
        K = lua.eval('X4LAN_UI_REPLAY_CORE')
        self.assertEqual(lua.eval("(function() local parts={};local a,b=X4LAN_UI_REPLAY_CORE.join_call(parts,1,'f2'..string.rep('00',159));"
                                  "for i=1,4 do a,b=X4LAN_UI_REPLAY_CORE.join_call(parts,1,'f0'..string.rep('00',159)) end;"
                                  "return tostring(a)..':'..tostring(b)..':'..tostring(parts[1]) end)()"), 'nil:parts:nil')
        self.assertEqual([x[:2] for x in values(K.split_call('ab' * 400))], ['f2', 'f0', 'f1'])
        self.assertEqual(K.PART_DATA * K.PARTS_MAX, 636)
        self.assertEqual(len(K.split_call('ab' * 161)), 2)
        self.assertEqual(len(K.split_call('ab' * 159)), 1)

    def test_a_slot_ship_takes_no_orders(self):
        lua, g = client()
        lua.execute("SLOT_SHIPS={['100']=2};S=new_session();env.CreateOrder(make_id('100'),'Attack',{},false)")
        self.assertEqual(values(g.pushed), [])
        self.assertTrue(any('UI_REPLAY_REFUSED what=CreateOrder why=slot_ship' in l for l in values(g.logs)))
        # Also at the apply, the same on every client: it became a slot ship after the capture.
        lua2, g2 = client()
        lua2.execute("S=new_session();env.CreateOrder(make_id('100'),'Attack',{},false)")
        hex_ = g2.pushed[1][2]
        lua2.execute(f"SLOT_SHIPS={{['100']=2}};DUE={{[50]='1:67:{hex_}'}};S.apply(50)")
        self.assertEqual(values(g2.stock_calls), [])
        self.assertEqual(values(g2.results), ['50:0'])

    def test_a_reference_gone_is_equal_everywhere_a_mismatch_stops(self):
        lua, g = client()
        lua.execute("S=new_session();env.CreateOrder(make_id('100'),'Attack',{primarytarget=make_id('200')},false)")
        hex_ = g.pushed[1][2]
        lua.execute(f"KNOWN['200']=nil;DUE={{[50]='1:67:{hex_}'}};S.apply(50)")
        self.assertEqual(values(g.stock_calls), [])
        self.assertEqual(values(g.results), ['50:0'])
        self.assertIsNone(g.FAILED)
        lua.execute(f"KNOWN['200']='deadbeef';DUE={{[51]='1:67:{hex_}'}};S.apply(51)")
        self.assertEqual(g.FAILED, 'ui_ref_mismatch')

    # (19 Dec) the owner's session stopped with 164 ui_ref_mismatch while it was out of sync: in a game known apart the
    # gate refuses a reference that differs (gate.ui_replay_split): the action applies nothing, the session runs on.
    SPLIT_GATE = '''
      SPLIT={apart=1,sections=0,refs=0,last='0:0:-'};told={}
      local resolve=gate.ui_replay_resolve
      gate.ui_replay_resolve=function(h) local d,why=resolve(h);if why=='mismatch' and SPLIT.apart==1 then SPLIT.refs=SPLIT.refs+1 end;return d,why end
      gate.ui_replay_fail=function(why) if why=='ui_ref_mismatch' and SPLIT.apart==1 then SPLIT.refs=SPLIT.refs+1 else FAILED=why end end
      gate.ui_replay_split=function() return 'apart='..SPLIT.apart..' sections='..SPLIT.sections..' refs='..SPLIT.refs..' last='..SPLIT.last end
      S=new_session({own_slot=2,notify=function(s) told[#told+1]=s end})
    '''

    def test_out_of_sync_a_reference_that_differs_refuses_the_action_and_the_session_goes_on(self):
        lua, g = client()
        lua.execute(self.SPLIT_GATE)
        lua.execute("env.CreateOrder(make_id('100'),'Attack',{primarytarget=make_id('200')},false)")
        hex_ = g.pushed[1][2]
        lua.execute(f"KNOWN['200']='deadbeef';DUE={{[50]='2:67:{hex_};2:67:{hex_};1:67:{hex_}'}};S.apply(50)")
        self.assertIsNone(g.FAILED)
        self.assertEqual(values(g.stock_calls), [])
        refused = [row for row in values(g.logs) if row.startswith('UI_REF_REFUSED')]
        self.assertEqual(refused, ['UI_REF_REFUSED tick=50 slot=2 kind=lua_op67 n=1',
                                   'UI_REF_REFUSED tick=50 slot=1 kind=lua_op67 n=2'])
        self.assertTrue(any('slot=2 op=67 result=refused what=ref_refused' in row for row in values(g.logs)))
        # the acting player's own line once per action; another player's at most every guard notice interval
        self.assertEqual(values(g.told)[0], 'This action could not be matched: the game is out of sync. Ask the host to resync.')
        self.assertEqual(len(values(g.told)), 2)
        self.assertIn('An action of player 1 could not be matched here', values(g.told)[1])
        # a native section refused in the gate's frame: told at the next apply, once
        lua.execute("SPLIT.sections=1;SPLIT.last='60:2:target_set';DUE={};S.apply(61);S.apply(62)")
        self.assertEqual([row for row in values(g.logs) if row.startswith('UI_REF_REFUSED')][-1],
                         'UI_REF_REFUSED tick=60 slot=2 kind=target_set n=3')
        self.assertEqual(len(values(g.told)), 3)

    def test_in_sync_a_reference_that_differs_still_stops(self):
        lua, g = client()
        lua.execute(self.SPLIT_GATE)
        lua.execute("SPLIT.apart=0;env.CreateOrder(make_id('100'),'Attack',{primarytarget=make_id('200')},false)")
        hex_ = g.pushed[1][2]
        lua.execute(f"KNOWN['200']='deadbeef';DUE={{[50]='2:67:{hex_}'}};S.apply(50)")
        self.assertEqual(g.FAILED, 'ui_ref_mismatch')
        self.assertFalse(any(row.startswith('UI_REF_REFUSED') for row in values(g.logs)))
        self.assertNotIn('This action could not be matched: the game is out of sync. Ask the host to resync.', values(g.told))

    def test_the_stock_function_errors_on_every_client_alike_and_the_session_goes_on(self):
        lua, g = client()
        lua.execute("S=new_session();env.CreateOrder(make_id('100'),'Attack',{},false)")
        hex_ = g.pushed[1][2]
        lua.execute(f"X4LAN_UI_REPLAY_STOCK=nil;S.stock.CreateOrder=function() error('bad order') end;DUE={{[50]='1:67:{hex_}'}};S.apply(50)")
        self.assertEqual(values(g.results), ['50:0'])
        self.assertEqual(g.BYPASS, 0)
        self.assertTrue(any('result=refused' in l and 'bad order' in l for l in values(g.logs)))

    def test_a_replayed_order_makes_the_ship_the_ordering_player_s_to_answer_on_every_client(self):
        """Order and clear calls record the acting slot on each client. A refusal records nothing."""
        for own in (1, 2):
            lua, g = client()
            lua.execute(f"NOTES={{}};gate.mpp_cmd_note=function(text,s) NOTES[#NOTES+1]=text..'/'..s;return 1 end;"
                        f"S=new_session({{own_slot={own}}});env.CreateOrder(make_id('100'),'MoveWait',{{}},false)")
            hex_ = values(g.pushed)[0][2]
            ref = '%016x' % 100 + 'aabbccdd'
            lua.execute(f"DUE={{[50]='2:67:{hex_};1:67:{hex_};2:65:{ref};1:66:{ref}01'}};S.apply(50)")
            self.assertEqual(values(g.NOTES), ['100/2', '100/1', '100/2', '100/1'], own)
            rows = [l for l in values(g.logs) if 'UI_ORDER_OWNER' in l]
            self.assertEqual(len(rows), 4)
            self.assertIn('UI_ORDER_OWNER tick=50 slot=2 ship=100 op=67 noted=1', rows[0])
            lua.execute(f"X4LAN_UI_REPLAY_STOCK=nil;S.stock.CreateOrder=function() error('bad order') end;DUE={{[60]='2:67:{hex_}'}};S.apply(60)")
            self.assertEqual(len(values(g.NOTES)), 4)       # refused at the apply: no note
        lua, g = client()
        lua.execute("gate.mpp_cmd_note=nil;S=new_session();env.CreateOrder(make_id('100'),'MoveWait',{},false)")
        hex_ = values(g.pushed)[0][2]
        lua.execute(f"DUE={{[50]='2:67:{hex_}'}};S.apply(50)")
        self.assertEqual(values(g.results), ['50:1'])
        self.assertFalse(any('UI_ORDER_OWNER' in l for l in values(g.logs)))

    def test_order_notes_preserve_large_ids_and_fail_independently_of_replay(self):
        lua, g = client()
        lua.execute("""
            NOTES={}
            gate.mpp_cmd_note=function(text,slot)
                NOTES[#NOTES+1]=text..'/'..slot
                if slot==2 then error('no owner') end
                return 0
            end
            S=new_session()
            local id='18446744073709551615'
            S.order_owner(1,make_id(id),67,49)
            S.order_owner(2,id,65,49)
            DUE={[50]='2:65:0000000000000064aabbccdd'}
            S.apply(50)
        """)
        self.assertEqual(values(g.NOTES), ['18446744073709551615/1', '18446744073709551615/2', '100/2'])
        rows = [line for line in values(g.logs) if 'UI_ORDER_OWNER' in line]
        self.assertEqual([line.split(' noted=')[-1] for line in rows], ['0', 'error', 'error'])
        self.assertEqual(values(g.results), ['50:1'])

    def test_order_clears_run_in_call_order(self):
        lua, g = client()
        hex1 = '%016x' % 100 + 'aabbccdd'
        lua.execute(f"S=new_session();DUE={{[50]='1:65:{hex1};2:66:{hex1}03;2:66:{hex1}01'}};S.apply(50)")
        self.assertEqual(values(g.stock_calls), ['RemoveAllOrders:100ULL', 'RemoveAllOrders2:100ULL:true:true', 'RemoveAllOrders2:100ULL:true:false'])
        self.assertEqual(values(g.results), ['50:1', '50:1', '50:1'])
        lua.execute(f"S=new_session();DUE={{[51]='1:99:{hex1}'}};S.apply(51)")
        self.assertEqual(g.FAILED, 'ui_lua_op')

    def test_queue_editor_parameters_are_refused_and_replays_reach_the_stock_functions(self):
        lua, g = client()
        lua.execute("S=new_session();ok=env.SetOrderParam(1,2,3);ok2=env.RemoveOrderListParam(1)")
        self.assertEqual(values(g.stock_calls), [])
        self.assertTrue(any('what=SetOrderParam why=not_replayed_yet' in l for l in values(g.logs)))
        lua.execute('S.replaying=true;env.SetOrderParam(1,2,3);env.CreateOrder(make_id("100"));S.replaying=false')
        self.assertEqual(len(values(g.stock_calls)), 2)

    def test_the_queue_family_captures_parameters_and_maps_their_index_at_apply(self):
        lua, g = client()
        lua.execute('''
          env.SetOrderParam=function(id,idx,param,list,value)
            stock_calls[#stock_calls+1]='SetOrderParam:'..tostring(ids[id])..':'..idx..':'..param..':'..tostring(list)..':'..tostring(value);return true end
          gate.ui_replay_queue_seen=function() return 2 end
          gate.ui_replay_queue_index=function(slot,ctl,idx,seen) mapped=slot..'/'..ctl..'/'..idx..'/'..seen;return idx==5 and 7 or idx end
          gate.ui_replay_queue_run=function(slot,hex) stock_calls[#stock_calls+1]='queue_run:'..slot..':'..hex;return 1,'EnableOrder=1' end
          S=new_session({mask=4+128})
          env.SetOrderParam(make_id('100'),5,1,nil,true)
          SLOT_SHIPS['200']=2;env.SetOrderParam(make_id('200'),5,1,nil,true);SLOT_SHIPS={}
        ''')
        self.assertEqual(values(g.stock_calls), [])   # nothing runs at capture
        pushed = values(g.pushed)
        self.assertEqual(len(pushed), 1)
        self.assertEqual(pushed[0][1], 0x45)
        self.assertTrue(any('what=SetOrderParam why=slot_ship' in l for l in values(g.logs)))
        lua.execute(f"DUE={{[50]='2:69:{pushed[0][2]};2:68:ab01'}};S.apply(50)")
        self.assertEqual(values(g.stock_calls), ['SetOrderParam:100:7:1:nil:true', 'queue_run:2:ab01'])
        self.assertEqual(g.mapped, '2/100/5/2')
        self.assertEqual(values(g.results), ['50:1', '50:1'])
        self.assertTrue(any('result=applied what=SetOrderParam@7' in l for l in values(g.logs)))
        self.assertTrue(any('result=applied what=EnableOrder=1' in l for l in values(g.logs)))
        self.assertIsNone(g.FAILED)
        self.assertTrue(g.S.unblocked['MapMenu.buttonNewOrder'])
        self.assertTrue(g.S.unblocked['MapMenu.buttonDefaultOrderConfirm'])   # its ResetOrderLoop is captured (17 Nov)
        # a parameter of the planned default order (the behaviour page) names its order by X4's word, not an index:
        # the word reaches the stock function as it was captured
        lua.execute('''
          env.X4LAN_UI_REPLAY_STOCK.SetOrderParam=function(id,idx,param,list,value)
            stock_calls[#stock_calls+1]='SetOrderParam:'..tostring(ids[id])..':'..tostring(idx)..':'..param..':'..tostring(list)..':'..tostring(value);return true end
          pushed={};stock_calls={};mapped=nil
          env.SetOrderParam(make_id('100'),'planneddefault',1,nil,true)
          DUE={[60]='1:69:'..pushed[1][2]};S.apply(60)''')
        self.assertEqual(values(g.stock_calls), ['SetOrderParam:100:planneddefault:1:nil:true'])
        self.assertIsNone(g.mapped)

    def test_a_parameter_goes_to_the_order_it_was_set_for_and_nowhere_when_that_is_over(self):
        # A sector has an owner: the order that stood second at the click stands first now, or has ended. The event carries
        # the order's name beside the creates seen, in one text.
        lua, g = client()
        lua.execute('''
          env.SetOrderParam=function(id,idx,param,list,value)
            stock_calls[#stock_calls+1]='SetOrderParam:'..tostring(ids[id])..':'..tostring(idx)..':'..param..':'..tostring(value);return true end
          asked={}
          gate.ui_replay_queue_seen=function(ctl,idx)
            asked[#asked+1]=tostring(ctl)..'/'..tostring(idx)
            return ctl and '3:0200000000078005' or 3 end
          PLACE=1
          gate.ui_replay_queue_index=function(slot,ctl,idx,seen,name) mapped=slot..'/'..ctl..'/'..idx..'/'..seen..'/'..tostring(name);return name and PLACE or idx end
          S=new_session({mask=4+128})
          env.SetOrderParam(make_id('100'),2,1,nil,true)
          env.SetOrderParam(make_id('100'),'default',1,nil,true)
        ''')
        self.assertEqual(values(g.asked), ['100/2', 'nil/nil'])
        pushed = values(g.pushed)
        self.assertEqual(len(pushed), 2)
        lua.execute(f"DUE={{[50]='2:69:{pushed[0][2]};2:69:{pushed[1][2]}'}};S.apply(50)")
        self.assertEqual(values(g.stock_calls), ['SetOrderParam:100:1:1:true', 'SetOrderParam:100:default:1:true'])
        self.assertEqual(g.mapped, '2/100/2/3/0200000000078005')
        lua.execute(f"stock_calls={{}};PLACE=-1;DUE={{[60]='2:69:{pushed[0][2]}'}};S.apply(60)")
        self.assertEqual(values(g.stock_calls), [])
        self.assertEqual(values(g.results), ['50:1', '50:1', '60:1'])   # the same answer as where the order still stands
        self.assertTrue(any('what=SetOrderParam order_over' in l for l in values(g.logs)))
        self.assertIsNone(g.FAILED)

    # 13 Dec (the blueprint audit): a behaviour's ware list. The stock map sets a list one entry per call (each old entry
    # removed, then each new one set), so a 12-ware list is 12 + 12 events of one ware each; every one is captured and runs
    # on every client in order, and the list is the same everywhere.
    WARES12 = ['energycells', 'hullparts', 'claytronics', 'advancedcomposites', 'engineparts', 'microchips',
               'quantumtubes', 'scanningarrays', 'smartchips', 'turretcomponents', 'weaponcomponents', 'antimattercells']

    def test_a_behaviours_ware_list_of_twelve_goes_one_ware_per_event_and_runs_in_order(self):
        lua, g = client()
        lua.execute('''
          LIST={}
          env.SetOrderParam=function(id,idx,param,list,value) LIST[#LIST+1]=value;return true end
          env.RemoveOrderListParam=function(id,idx,param,list) table.remove(LIST,list);return true end
          gate.ui_replay_queue_seen=function() return 0 end
          gate.ui_replay_queue_index=function(slot,ctl,idx,seen) return idx end
          S=new_session({mask=4+128,own_slot=2})
          stock=env.X4LAN_UI_REPLAY_STOCK
          LIST={'ore','silicon'}
          for listidx=2,1,-1 do env.RemoveOrderListParam(make_id('100'),'planneddefault',3,listidx) end''')
        for ware in self.WARES12:
            lua.execute(f"env.SetOrderParam(make_id('100'),'planneddefault',3,nil,'{ware}')")
        pushed = values(g.pushed)
        self.assertEqual([p[1] for p in pushed], [0x46] * 2 + [0x45] * 12)
        self.assertTrue(all(len(p[2]) // 2 <= 160 for p in pushed))
        self.assertEqual(values(g.LIST), ['ore', 'silicon'])           # nothing runs at the click
        due = ';'.join('2:%d:%s' % (p[1], p[2]) for p in pushed)
        lua.execute(f"DUE={{[50]='{due}'}};S.apply(50)")
        self.assertEqual(values(g.LIST), self.WARES12)                 # the same list on every client: the apply's
        self.assertEqual(g.S.params_sent, 14)
        self.assertIsNone(g.FAILED)

    def test_an_order_parameter_too_long_for_an_event_is_refused_with_the_line_for_length(self):
        lua, g = client()
        lua.execute('''
          told={}
          gate.ui_replay_queue_seen=function() return 0 end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=4+128,slot_ships=function() return {} end,own_slot=2,
            notify=function(text) told[#told+1]=text end})
          S.tick=100
          long={}
          for i=1,6 do long[i]=string.rep('w',12)..i end   -- 195 bytes: queued and refused natively, silently, before
          env.SetOrderParam(make_id('100'),'planneddefault',3,nil,long)''')
        self.assertEqual(values(g.pushed), [])                          # not sent: refused before the queue
        self.assertEqual(values(g.told), ['Multiplayer: that order is too large to share in one go - nothing happened. '
                                          'Select fewer at a time and try again.'])
        self.assertEqual(g.S.length_refused.orders, 1)
        self.assertTrue(any('what=SetOrderParam why=too_long' in l for l in values(g.logs)))

    def test_every_native_refusal_for_length_tells_its_player_once_and_counts_per_family(self):
        lua, g = client()
        lua.execute('''
          told={}
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
            notify=function(text) told[#told+1]=text end})
          REFUSALS='5:DropInventory:too_many,5:queue_param:too_long,5:plan_event:never_fits'
          S.tick=120;S.frame(120)
          REFUSALS=nil;S.tick=240;S.frame(240)
          REFUSALS='300:inventory_click:too_long';S.tick=300;S.frame(300)''')
        told = values(g.told)
        self.assertEqual(told, ['Multiplayer: dropping that many wares at once is too large to share in one go - nothing happened. '
                                'Select fewer at a time and try again.',
                                'Multiplayer: that many items at once is too large to share in one go - nothing happened. '
                                'Select fewer at a time and try again.'])
        self.assertEqual({k: g.S.length_refused[k] for k in ('orders', 'inventory', 'build', 'trade', 'faction', 'other')},
                         {'orders': 1, 'inventory': 2, 'build': 1, 'trade': 0, 'faction': 0, 'other': 0})
        self.assertTrue(any('UI_REPLAY_STATUS tick=240 ' in l and ' length_refused=orders:1,inventory:1,build:1,trade:0,faction:0,other:0' in l
                            for l in values(g.logs)))
        # another reason is no length: the order line as before
        lua.execute("told={};REFUSALS='400:SetOrderParam:slot_ship';S.tick=400;S.frame(400)")
        self.assertEqual(values(g.told), ['Multiplayer: a ship that a player flies takes no orders - nothing happened.'])

    def test_a_click_not_every_pc_can_do_is_heard(self):
        # dynamic sector loading: the question before the click came back with a no (players/missions/ui_missions asks_run)
        lua, g = client()
        lua.execute('''
          told,sounds={},{}
          env.PlaySound=function(name) sounds[#sounds+1]=name end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,own_slot=1,conv_slots=true,slot_ships=function() return {} end,
            notify=function(text) told[#told+1]=text end})
          REFUSALS='5:AbortMission:not_on_every_pc,5:mission_offer:no_answer';S.tick=5;S.frame(5)
          heard=#sounds;said=#told
          REFUSALS='900:StartConversationFromMenu:conversation_busy';S.tick=900;S.frame(900)
          REFUSALS='901:AbortMission:unmapped';S.tick=901;S.frame(901)
          gate.conversation_owner_status=function() return 'x owner=1 manager=5.7 ' end   -- its own talk: only the sound
          REFUSALS='1800:StartConversationFromMenu:conversation_busy';S.tick=1800;S.frame(1800);REFUSALS=nil''')
        self.assertEqual((g.heard, g.said), (2, 0))
        self.assertEqual(values(g.sounds), ['ui_target_set_fail'] * 4)
        self.assertEqual(values(g.told), ['Multiplayer: another player is in a conversation - nothing happened.'])
        self.assertTrue(any('UI_ASKED_IN_VAIN tick=5 what=mission_offer why=no_answer sound=true' in l for l in values(g.logs)))

    def test_a_ui_event_refused_for_length_shows_no_line_but_an_order_does(self):
        # 19 Dec, the owner's 'can't assign crew': 'Work somewhere else' opens the map; its open EVENT refused
        # natively as lua_global:too_long put the length line on his screen and he left the hire mode
        lua, g = client()
        lua.execute('''
          told={}
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7+256,own_slot=1,slot_ships=function() return {} end,
            notify=function(text) told[#told+1]=text end})
          gate.ui_replay_local=function() return 1 end
          PUSH_RESULT=0
          env.AddUITriggeredEvent('MapMenu','hire_open',{a=1})
          PUSH_RESULT=nil
          REFUSALS='120:lua_global:too_long';S.tick=120;S.frame(120)
          REFUSALS=nil''')
        self.assertEqual(values(g.told), [])
        self.assertEqual(g.S.length_refused.other, 1)
        self.assertTrue(any('what=AddUITriggeredEvent why=native' in l for l in values(g.logs)))
        self.assertTrue(any('UI_REPLAY_REFUSED_NATIVE tick=120 ' in l for l in values(g.logs)))
        # the Lua-side length refusal of the event: silent too
        lua.execute("S.tell_length('other','AddUITriggeredEvent')")
        self.assertEqual(values(g.told), [])
        self.assertEqual(g.S.length_refused.other, 2)
        # an order's length refusal keeps its line
        lua.execute("REFUSALS='600:queue_param:too_long';S.tick=600;S.frame(600);REFUSALS=nil")
        self.assertEqual(values(g.told), ['Multiplayer: that order is too large to share in one go - nothing happened. '
                                          'Select fewer at a time and try again.'])
        # a lua_global refusal with no events call refused this frame: the line as before (no silence by guess)
        lua.execute("told={};REFUSALS='900:lua_global:too_long';S.tick=900;S.frame(900);REFUSALS=nil")
        self.assertEqual(len(values(g.told)), 1)

    def test_queue_script_ops_call_the_entries_as_the_map_rows_do(self):
        lua, g = client()
        lua.execute('''
          gate.ui_replay_queue_seen=function() return 0 end
          C.CreateOrder=function(id,def,default) stock_calls[#stock_calls+1]='CreateOrder:'..tostring(id)..':'..def..':'..tostring(default);return 4 end
          C.EnableOrder=function(id,idx) stock_calls[#stock_calls+1]='EnableOrder:'..tostring(id)..':'..idx;return true end
          C.AdjustOrder=function(id,a,b,c,d,e) stock_calls[#stock_calls+1]='AdjustOrder:'..tostring(id)..':'..a..':'..b..':'..tostring(c)..':'..tostring(d)..':'..tostring(e);return true end
          C.RemoveOrder=function(id,a,b,c) stock_calls[#stock_calls+1]='RemoveOrder:'..tostring(id)..':'..a..':'..tostring(b)..':'..tostring(c);return true end
          plan={{0,'q_move','F','S',1,2,3},{1,'q_wait','F'},{2,'q_adjust','F',2,1},{3,'q_remove','F',1},{4,'q_dock','F','ST'}}
          tools={gate=gate,C=C,env=env,own_slot=1,saved_id=function(s) return 7ULL end,saved_lua=function(s) return make_id(s=='F' and '100' or '300') end}
          S=new_session({mask=4+128,script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)})
          for t=40,45 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['CreateOrder:7ULL:MoveWait:false', 'EnableOrder:7ULL:4', 'CreateOrder:7ULL:Wait:false',
                                                 'EnableOrder:7ULL:4', 'AdjustOrder:7ULL:2:1:true:false:false', 'RemoveOrder:7ULL:1:false:false',
                                                 'CreateOrder:7ULL:DockAndWait:false', 'EnableOrder:7ULL:4'])
        self.assertEqual([p[1] for p in values(g.pushed)], [0x45, 0x45])   # the parameters, through the wrapper
        self.assertTrue(any('UI_REPLAY_SCRIPT tick=40 op=q_move ok=true result=4' in l for l in values(g.logs)))

    def test_coordination_point_script_ops_call_what_the_menus_call(self):
        lua, g = client()
        lua.execute('''
          gate.ui_replay_queue_seen=function() return 0 end
          for _,name in ipairs({'SetOrderSyncPointID','RemoveOrderSyncPointID','ReleaseOrderSyncPoint','ReleaseOrderSyncPointFromOrder',
            'SetSyncPointAutoRelease','SetSyncPointAutoReleaseFromOrder'}) do
            C[name]=function(...) local t={...};for i=1,#t do t[i]=tostring(t[i]) end;stock_calls[#stock_calls+1]=name..':'..table.concat(t,':') end end
          C.GetNumObjectsWithSyncPoint=function(id,reached) return reached and 1 or 2 end
          C.GetSyncPointAutoRelease=function(id,all) return all end
          plan={{0,'sync_set','F',2,3},{1,'sync_remove','F',2},{2,'sync_release',3},{3,'sync_release_order','F',1,3},{4,'sync_auto',3,1,0},
                {5,'sync_auto_order','F',2,0,1},{6,'sync_state',4},{7,'sync_info','F',2}}
          C.GetSyncPointInfo2=function(id,place,info) info.id=3;info.reached=place==2;return true end
          tools={gate=gate,C=C,env=env,own_slot=2,saved_id=function(s) return 7ULL end,saved_lua=function(s) return make_id('100') end}
          S=new_session({mask=4+128,script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)})
          for t=40,48 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['SetOrderSyncPointID:7ULL:2:3:false', 'RemoveOrderSyncPointID:7ULL:2', 'ReleaseOrderSyncPoint:3',
                                                 'ReleaseOrderSyncPointFromOrder:7ULL:1', 'SetSyncPointAutoRelease:3:true:false',
                                                 'SetSyncPointAutoReleaseFromOrder:7ULL:2:false:true'])
        rows = [l for l in values(g.logs) if 'UI_REPLAY_SCRIPT' in l]
        self.assertTrue(any('tick=40 op=sync_set ok=true result=point=3 ships=2 waiting=1 auto=true' in l for l in rows), rows)
        self.assertTrue(any('tick=41 op=sync_remove ok=true result=done' in l for l in rows), rows)
        self.assertTrue(any('tick=46 op=sync_state ok=true result=point=4 ' in l for l in rows), rows)
        self.assertTrue(any('tick=47 op=sync_info ok=true result=known=true point=3 reached=true' in l for l in rows), rows)

    def test_order_failure_script_ops_read_and_remove_as_the_map_rows_do(self):
        """The joiner's FAILED-order row (19 Dec): q_failures reads a ship's failures as the map's order queue lists them;
        q_failure_remove is a failure row's X (RemoveOrderFailure of its ID, the first without one; 'default': the failed
        behaviour's X, RemoveDefaultOrderFailure)."""
        lua, g = client()
        lua.execute('''
          gate.ui_replay_queue_seen=function() return 0 end
          KEEP={'DockAndWait','Unable to reach destination.','Trade','x y','TradeRoutine'}
          FAILS={{5,1,2,false,false},{9,3,4,false,true}}
          C.GetNumOrderFailures=function(id,loop) return #FAILS end
          C.GetOrderFailures=function(buf,n,id,loop)
            for i,f in ipairs(FAILS) do buf[i-1].id=f[1];buf[i-1].orderdef=KEEP[f[2]];buf[i-1].message=KEEP[f[3]];buf[i-1].wasdefaultorder=f[4];buf[i-1].wasinloop=f[5] end
            return #FAILS end
          C.GetDefaultOrderFailure=function(d,id) if BEHAVIOUR then d.orderdef=KEEP[5] end;return BEHAVIOUR end
          C.HasControllableAnyOrderFailures=function(id) return #FAILS>0 or BEHAVIOUR end
          C.GetNumOrders=function(id) return 1 end
          C.RemoveOrderFailure=function(id,which) stock_calls[#stock_calls+1]='RemoveOrderFailure:'..tostring(id)..':'..which
            for i,f in ipairs(FAILS) do if f[1]==which then table.remove(FAILS,i);break end end end
          C.RemoveDefaultOrderFailure=function(id) stock_calls[#stock_calls+1]='RemoveDefaultOrderFailure:'..tostring(id);BEHAVIOUR=false end
          BEHAVIOUR=true
          plan={{0,'q_failures','F'},{1,'q_failure_remove','F'},{2,'q_failure_remove','F',9},{3,'q_failure_remove','F','default'},{4,'q_failure_remove','F'}}
          tools={gate=gate,C=C,env=env,own_slot=2,saved_id=function(s) return 7ULL end,saved_lua=function(s) return make_id('100') end}
          S=new_session({mask=4+128,script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)})
          for t=40,45 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['RemoveOrderFailure:7ULL:5', 'RemoveOrderFailure:7ULL:9', 'RemoveDefaultOrderFailure:7ULL'])
        rows = [l for l in values(g.logs) if 'UI_REPLAY_SCRIPT' in l]
        self.assertTrue(any('tick=40 op=q_failures ok=true result=failures=2 [5:DockAndWait:-:Unable_to_reach_destination. 9:Trade:l:x_y] '
                            'behaviour_failed=TradeRoutine any=true orders=1' in l for l in rows), rows)
        self.assertTrue(any('tick=41 op=q_failure_remove ok=true result=removed=5 failures=1 [9:Trade:l:x_y]' in l for l in rows), rows)
        self.assertTrue(any('tick=43 op=q_failure_remove ok=true result=removed=default failures=0 [] behaviour_failed=- any=false' in l
                            for l in rows), rows)
        self.assertTrue(any('tick=44 op=q_failure_remove ok=true result=removed=none failures=0' in l for l in rows), rows)

    def test_a_family_off_leaves_the_globals_alone(self):
        lua, g = client()
        lua.execute('before=env.CreateOrder;S=new_session({mask=3});same=before==env.CreateOrder')
        self.assertTrue(g.same)
        self.assertTrue(g.S.unblocked['InteractMenu.buttonTravelMode'])
        self.assertIsNone(g.S.unblocked['MapMenu.orderAttack'])

    def test_the_rearm_finds_the_stock_function_not_the_wrapper(self):
        lua, g = client()
        lua.execute("S=new_session();first=env.CreateOrder;S2=new_session();S2.replaying=true;env.CreateOrder(make_id('100'))")
        self.assertEqual(len(values(g.stock_calls)), 1)

    def test_section_adapter(self):
        lua, g = client()
        lua.execute("S=new_session();A=S.section();r=A.apply(10,{'','aa','bb'});p=A.proposal(9,472)")
        self.assertEqual(g.r, 'ui=2')
        self.assertEqual(values(g.staged), ['2:aa', '3:bb'])
        self.assertEqual(g.p, 'take9/236')
        lua.execute("STAGE_RESULT=0;STAGE_WHY='ui_late';ok,err=pcall(A.apply,11,{'cc'})")
        self.assertFalse(g.ok)
        self.assertIn('why=ui_late', g.err)

    def test_the_controller_flip_op_calls_the_gate(self):
        lua, g = client()
        lua.execute('''
          flips={}
          gate.pilot_ctl_flip=function(v) flips[#flips+1]=v==nil and 'none' or v;return v or 1 end
          gate.ctl_setpoint_status=function() return 'mode=on restored=1' end
          tools={gate=gate,C=C,env=env}
          sc=X4LAN_UI_REPLAY_CORE.script({{0,'ctl_flip',0},{1,'ctl_flip',1},{2,'ctl_flip'}},40,tools)
          S=new_session({script=sc,local_mark=function() end})
          for t=40,43 do S.frame(t) end
        ''')
        self.assertEqual(values(g.flips), [0, 1, 'none'])
        self.assertTrue(any('UI_REPLAY_SCRIPT tick=41 op=ctl_flip ok=true result=1 mode=on restored=1' in l for l in values(g.logs)))

    def test_frame_order_receipt_and_logs(self):
        lua, g = client()
        lua.execute('''
          plan={{0,'travel'},{0,'travel_stop'},{1,'travel_key'},{2,'match',1},{3,'target_slot',2},{4,'target_none'},{5,'clear','s1'},{6,'attack','s1','s2'},
                {7,'move','s1','sector',1,2,3},{8,'dock','s1','station'},{8,'input','state',13,1}}
          tools={gate=gate,C=C,env=env,slot_id=function(s) return s+1000ULL end,saved_id=function(s) return 7ULL end,saved_lua=function(s) return make_id('100') end}
          sc=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)
          marks={}
          S=new_session({script=sc,local_mark=function(on) marks[#marks+1]=on end})
          for t=40,48 do receipt=S.frame(t) end
          REFUSALS='40:x:y';S.frame(600)
        ''')
        self.assertEqual(g.receipt, 'PUIREP_1:x')
        self.assertEqual(values(g.marks)[:4], [0, 1, 0, 1])    # the script's UI half is this client's alone
        calls = values(g.stock_calls)
        self.assertEqual(calls[:6], ['Start:travel', 'Stop:travel', 'inject:action/303/0', 'inject:state/91/1', 'SetSofttarget:1002ULL:', 'remove_target'])
        self.assertEqual(calls[6], 'RemoveAllOrders2:7ULL:false:false')
        self.assertEqual(calls[7], 'inject:state/13/1')
        self.assertEqual(len(values(g.pushed)), 3)  # attack, move, dock: captured by the wrapper, not run
        logs = values(g.logs)
        self.assertTrue(any('UI_REPLAY_SCRIPT tick=40 op=travel ok=true' in l for l in logs))
        self.assertTrue(any('UI_REPLAY_REFUSED_NATIVE tick=600 40:x:y' in l for l in logs))
        self.assertTrue(any('UI_REPLAY_STATUS tick=600 status' in l for l in logs))
        lua.execute('S.frame(601);S.frame(720)')
        logs = values(g.logs)
        self.assertFalse(any('UI_REPLAY_STATUS tick=601' in l for l in logs))
        self.assertTrue(any('UI_REPLAY_STATUS tick=720' in l for l in logs))
        with self.assertRaises(Exception):
            lua.execute("X4LAN_UI_REPLAY_CORE.script({{1,'nope'}},40,tools)")

    def test_flight_script_ops_reach_the_stock_entries(self):
        lua, g = client()
        lua.execute('''
          C.ToggleAutoPilot=function(c) stock_calls[#stock_calls+1]='ToggleAutoPilot:'..tostring(c);return true end
          C.QuickDock=function() stock_calls[#stock_calls+1]='QuickDock';return true end
          C.RequestDockAt=function(id,c) stock_calls[#stock_calls+1]='RequestDockAt:'..tostring(id)..':'..tostring(c);return true end
          C.UndockPlayerShip=function(c) stock_calls[#stock_calls+1]='Undock:'..tostring(c);return 'granted' end
          C.SetDefensibleActiveWeaponGroup=function(id,p,n) stock_calls[#stock_calls+1]='Group:'..tostring(id)..':'..tostring(p)..':'..n end
          env.StartAutoPilot=function(target) stock_calls[#stock_calls+1]='StartAutoPilot:'..tostring(ids[target]);return true end
          env.StopAutoPilot=function() stock_calls[#stock_calls+1]='StopAutoPilot' end
          plan={{0,'ap_to',1},{1,'ap_stop'},{2,'ap_toggle'},{3,'quickdock'},{4,'dock_at','st'},{5,'undock'},{6,'wgroup',1,2},{7,'wkey',140},
                {8,'ap_obj','st'}}
          tools={gate=gate,C=C,env=env,own_slot=2,slot_id=function(s) return s+1000ULL end,slot_lua=function(s) return make_id(tostring(s+1000)) end,
            saved_id=function(s) return 7ULL end,saved_lua=function(s) return make_id('100') end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)})
          for t=40,49 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['StartAutoPilot:1001', 'StopAutoPilot', 'ToggleAutoPilot:false', 'QuickDock', 'RequestDockAt:7ULL:false',
                                                 'Undock:false', 'Group:1002ULL:true:2', 'inject:action/140/0', 'StartAutoPilot:100'])
        logs = values(g.logs)
        self.assertTrue(any('UI_REPLAY_SCRIPT tick=45 op=undock ok=true result=granted' in l for l in logs))

    def test_the_turret_fixture_ops_name_the_slot_ship(self):
        """turret_watch / turret_look (turrets per player, MD TurretWatch / TurretLook): the slot's ship, its slot and the
        watch's length, for slots 2 and 3 alike; the MD counts by target and weapon kind in lists (an MD table takes
        no free-text keys). slot_near puts a slot's ship beside another's (5 km by default), and friendly takes a
        sideways offset (x)."""
        lua, g = client()
        lua.execute('''
          sent={}
          env.AddUITriggeredEvent=function(screen,control,v)
            local keys={};for k,x in pairs(v) do keys[#keys+1]=k..'='..(type(x)=='userdata' and 'id:'..ids[x] or tostring(x)) end
            table.sort(keys);sent[#sent+1]=screen..'/'..control..':'..table.concat(keys,',')
          end
          plan={{0,'turret_watch',2,240},{1,'turret_look',3},{2,'turret_watch',3},{3,'slot_near',2,1,4000},{4,'slot_near',3,2},
                {5,'friendly',3,'TB3','xenon','ship_xen_s_fighter_02_a_macro',-900,0,nil,nil,nil,20,600}}
          tools={gate=gate,C=C,env=env,own_slot=2,slot_id=function(s) return s+1000ULL end,slot_lua=function(s) return make_id(tostring(s+1000)) end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)})
          for t=40,45 do S.frame(t) end
        ''')
        self.assertEqual(values(g.sent), ['X4LAN_UiReplay/TurretWatch:k=2,s=id:1002,t=240', 'X4LAN_UiReplay/TurretLook:k=3,s=id:1003',
                                          'X4LAN_UiReplay/TurretWatch:k=3,s=id:1003', 'X4LAN_UiReplay/SlotNear:d=4000,o=id:1001,s=id:1002',
                                          'X4LAN_UiReplay/SlotNear:d=5000,o=id:1002,s=id:1003',
                                          'X4LAN_UiReplay/Friendly:a=TB3,d=-900,f=xenon,k=20,m=ship_xen_s_fighter_02_a_macro,n=id:1003,'
                                          'p=false,s=false,w=false,x=600'])
        md = (ROOT / 'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        self.assertIn('<event_object_attacked_object object="$ship"/>', md)
        self.assertIn("(if @$weapon.isclass.turret then 'turret' else 'gun')", md)
        self.assertIn('<append_to_list name="$keys" exact="$key"/>', md)
        self.assertNotIn('$counts.{$key}', md)

    def test_the_hostile_fixture_op_sends_short_keys_that_fit_one_replay_event(self):
        """hostile (enemy AI per player, MD Hostile): the slot's ship and the name always, every other key only when it
        differs from the MD's default and macros without 'ship_', 'cluster_' and '_macro', so the UI event fits one replay event (UIREP_EVENT_FIT,
        160 bytes, the global's id byte included; a longer one is refused natively and the fixture never comes)."""
        lua, g = client()
        lua.execute('''
          sent={};sizes={}
          ctx={ref=function(u) return gate.ui_replay_ref(ids[u]) end}
          env.AddUITriggeredEvent=function(screen,control,v)
            local keys={};for k,x in pairs(v) do keys[#keys+1]=k..'='..(type(x)=='userdata' and 'id:'..ids[x] or tostring(x)) end
            table.sort(keys);sent[#sent+1]=screen..'/'..control..':'..table.concat(keys,',')
            local hex=assert(X4LAN_UI_REPLAY_CORE.encode_call({screen,control,v},3,ctx))
            sizes[#sizes+1]=1+#hex/2
          end
          plan={{0,'hostile',2,'HP'},
                {1,'hostile',1,'HS','terran','ship_ter_s_fighter_01_a_macro',3000,2,1,'cluster_101_sector001_macro',50,'recon'},
                {2,'hostile',2,'HQ','scaleplate','ship_pir_s_fighter_01_a_macro',3000,2,0},
                {3,'hostile',2,'HX','xenon','ship_xen_s_fighter_02_a_macro',3000,2,1,'cluster_101_sector001_macro',50,'patrol'}}
          tools={gate=gate,C=C,env=env,own_slot=2,slot_id=function(s) return s+1000ULL end,slot_lua=function(s) return make_id('100') end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)})
          for t=40,43 do S.frame(t) end
        ''')
        self.assertEqual(values(g.sent), ['X4LAN_UiReplay/Hostile:a=HP,n=id:100',
                                          'X4LAN_UiReplay/Hostile:a=HS,f=terran,k=50,m=ter_s_fighter_01_a,n=id:100,o=recon,u=1,w=101_sector001',
                                          'X4LAN_UiReplay/Hostile:a=HQ,f=scaleplate,m=pir_s_fighter_01_a,n=id:100',
                                          'X4LAN_UiReplay/Hostile:a=HX,k=50,n=id:100,u=1,w=101_sector001'])
        self.assertLessEqual(max(values(g.sizes)), 160, values(g.sizes))
        md = (ROOT / 'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        for key in ('$n', '$a', '$f?', '$m?', '$d?', '$c?', '$u?', '$w?', '$k?', '$o?'):
            self.assertIn('$p.' + key if key != '$n' else 'event.param3.$n', md)
        self.assertIn("macro.{'ship_' + (if $p.$m? then $p.$m else 'xen_s_fighter_02_a') + '_macro'}", md)
        self.assertIn("macro.{'cluster_' + $p.$w + '_macro'}", md)
        self.assertIn("<create_order id=\"'Patrol'\" object=\"$h\" default=\"true\">", md)
        self.assertIn("<create_order id=\"'Recon'\" object=\"$h\" default=\"true\">", md)

    def test_the_spacesuit_ops_make_the_stock_menus_calls(self):
        """suit_out: the transporter menu's TransportPlayerToTarget with its spacesuit target; dock_home: the ship menu's
        RequestDockAt on the ship left; target_home: that ship as the soft target, in the presentation scope."""
        lua, g = client()
        lua.execute('''
          C.TransportPlayerToTarget=function(t) stock_calls[#stock_calls+1]='Transport:'..tostring(t) end
          C.RequestDockAt=function(id,c) stock_calls[#stock_calls+1]='RequestDockAt:'..tostring(id)..':'..tostring(c);return true end
          C.SetSofttarget=function(id,c) stock_calls[#stock_calls+1]='SetSofttarget:'..tostring(id)..':'..c;return true end
          present=function(on) stock_calls[#stock_calls+1]=on and 'resume' or 'pause';return true end
          plan={{0,'suit_out'},{1,'target_home'},{2,'dock_home'}}
          tools={gate=gate,C=C,env=env,own_slot=2,suit_target=function() return 'zone-target',55 end,home_id=function() return 1002ULL end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools),present=present})
          for t=40,43 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['Transport:zone-target', 'resume', 'SetSofttarget:1002ULL:', 'pause', 'resume', 'RequestDockAt:1002ULL:false', 'pause'])
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=suit_out ok=true result=zone=55',
                                'UI_REPLAY_SCRIPT tick=41 op=target_home ok=true result=true scope=1',
                                'UI_REPLAY_SCRIPT tick=42 op=dock_home ok=true result=1002ULL=true scope=1'])

    def test_suit_home_asks_to_dock_and_flies_the_suit_to_its_ship(self):
        """The request, then the flight keys as states every tick from where the ship is, the throttle counted back to
        zero, every key released when the player is no longer in a suit."""
        lua, g = client()
        lua.execute('''
          C.RequestDockAt=function(id,c) stock_calls[#stock_calls+1]='RequestDockAt:'..tostring(id);return true end
          gate.pilot_stock_inject=function(kind,id,v) stock_calls[#stock_calls+1]=kind..id..'='..v;return 1 end
          DELTAS={{0,-20,10},{0,-20,10},{0,-0.5,2},{0,-0.5,2},{0,-0.5,2}}
          tools={gate=gate,C=C,env=env,own_slot=2,home_id=function() return 1002ULL end,
            suit_delta=function() N=(N or 0)+1;return DELTAS[N] end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'suit_home',20}},40,tools)})
          for t=40,48 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['RequestDockAt:1002ULL',
                                                 'state9=1', 'state13=1',      # below and ahead: down, throttle up (1)
                                                 # tick 2: the same keys stay held (throttle 2)
                                                 'state9=0', 'state13=0', 'state14=1',   # close: throttle back (1)
                                                 # tick 4: throttle back (0)
                                                 'state14=0'])                 # tick 5: throttle zero, nothing held
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=suit_home ok=true result=1002ULL=true scope=0',
                                'UI_REPLAY_SCRIPT tick=46 op=suit_fly ok=true result=home after=6'])

    def test_suit_to_flies_the_suit_to_a_named_ship_and_asks_to_dock_there(self):
        """The ship of that name and owner, looked up at the op's tick, is the request's and the flight's target; no such
        ship: no request, no keys."""
        lua, g = client()
        lua.execute('''
          C.RequestDockAt=function(id,c) stock_calls[#stock_calls+1]='RequestDockAt:'..tostring(id);return true end
          gate.pilot_stock_inject=function(kind,id,v) stock_calls[#stock_calls+1]=kind..id..'='..v;return 1 end
          env.GetContainedObjectsByOwner=function(owner) stock_calls[#stock_calls+1]='owner:'..owner;return {'a','b'} end
          env.GetComponentData=function(o,what) return o=='b' and 'FF Bail' or 'other' end
          env.ConvertIDTo64Bit=function(o) return o=='b' and 2002ULL or 2001ULL end
          DELTAS={{30,0,10},nil}
          tools={gate=gate,C=C,env=env,own_slot=2,home_id=function() return 1002ULL end,
            suit_delta=function(target) stock_calls[#stock_calls+1]='to:'..tostring(target);N=(N or 0)+1;return DELTAS[N] end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'suit_to','FF Bail','player',5},{3,'suit_to','None','player',5}},40,tools)})
          for t=40,45 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['owner:player', 'RequestDockAt:2002ULL',
                                                 'to:2002ULL', 'state7=1', 'state13=1',   # right and ahead
                                                 'to:2002ULL', 'state7=0', 'state13=0',   # aboard: every key released
                                                 'owner:player'])                        # no such ship
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=suit_to ok=true result=2002ULL=true scope=0',
                                'UI_REPLAY_SCRIPT tick=42 op=suit_fly ok=true result=home after=2',
                                'UI_REPLAY_SCRIPT tick=43 op=suit_to ok=true result=no_ship scope=0'])

    def test_the_missile_op_holds_and_releases_the_recorded_trigger(self):
        lua, g = client()
        lua.execute('''
          gate.ui_replay_missile_hold=function(v) stock_calls[#stock_calls+1]='missile:'..v;return 1 end
          plan={{0,'missile',1},{2,'missile',0}}
          tools={gate=gate,C=C,env=env,own_slot=1}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools)})
          for t=40,43 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['missile:1', 'missile:0'])

    def test_the_place_of_a_menu_entry_for_a_real_pointer(self):
        """mouse_at: the middle of the row of the open interact menu that holds the entry, rows above it scrolled away or not."""
        lua, _ = client()
        rows = lua.execute('''
          local function press() end
          local function other() end
          local function row(h,script,p) return {properties=p or {},getHeight=function() return h end,[1]={handlers={onClick=script}}} end
          local menu={name='InteractMenu',actions={main={{type='actionbutton',text='Give to Two',script=press},{type='guide',text='Guidance',script=other}}},
            frame={properties={x=100,y=50},content={{type='table',id=7,properties={x=0,y=0,width=200},
              rows={row(30,nil,{fixed=true}),row(20,other),row(20,press)}}}}}
          local top=1
          local tools={menu=function(name) return name=='InteractMenu' and menu or nil end,
            env={GetTopRow=function() return top end,Helper={viewWidth=1000,viewHeight=500,borderSize=2,standardContainerOffset=0}}}
          local at=X4LAN_UI_REPLAY_CORE.mouse_at
          local out={at(tools,'left','actionbutton','Give to'),at(tools,'left','actionbutton','Sell'),at(tools,'right',0.5,0.25)}
          menu=nil
          out[4]=at(tools,'left','actionbutton','Give to')
          return table.concat(out,'|')
        ''')
        # the row's middle: x 100+200/2 = 200; y 50 + 30+2 + 20+2 + 20/2 = 114
        self.assertEqual(rows, 'mouse=left x=0.2000 y=0.2280 row=3|mouse=none no_entry|mouse=right x=0.5000 y=0.2500 n=1|mouse=none no_menu')

    def test_the_target_ops_run_in_the_presentation_scope_as_a_click_does(self):
        """U6b: client 2's SetSofttarget(slot 1's ship) ran in the probe's canonical frame, where that ship is the player's
        own and X4 refuses it (untargetableconditions is_playercontrolled); the target ops now run in the scope."""
        lua, g = client()
        lua.execute('''
          OPEN=false
          present=function(on)
            stock_calls[#stock_calls+1]=on and 'resume' or 'pause'
            if on then OPEN=CAN_OPEN;return OPEN end
            OPEN=false;return true end
          C.SetSofttarget=function(id,c) stock_calls[#stock_calls+1]='SetSofttarget:'..tostring(OPEN);return OPEN end
          env.RemoveSofttarget=function() stock_calls[#stock_calls+1]='remove_target:'..tostring(OPEN) end
          gate.ui_replay_missile_hold=function(v) stock_calls[#stock_calls+1]='missile:'..tostring(OPEN);return 1 end
          plan={{0,'target_slot',1},{1,'missile',1},{2,'target_none'},{3,'target_slot',1}}
          tools={gate=gate,C=C,env=env,own_slot=2,slot_id=function(s) return s+1000ULL end}
          CAN_OPEN=true
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script(plan,40,tools),present=present})
          for t=40,42 do S.frame(t) end
          CAN_OPEN=false   -- slot 1's client, or no presentation: the call runs where it is
          S.frame(43)
          bare=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'target_slot',1}},50,tools)})
          bare.frame(50)
        ''')
        self.assertEqual(values(g.stock_calls), ['resume', 'SetSofttarget:true', 'pause', 'missile:false', 'resume', 'remove_target:true', 'pause',
                                                 'resume', 'SetSofttarget:false', 'SetSofttarget:false'])
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=target_slot ok=true result=true scope=1',
                                'UI_REPLAY_SCRIPT tick=41 op=missile ok=true result=1',
                                'UI_REPLAY_SCRIPT tick=42 op=target_none ok=true result=nil scope=1',
                                'UI_REPLAY_SCRIPT tick=43 op=target_slot ok=true result=false scope=0',
                                'UI_REPLAY_SCRIPT tick=50 op=target_slot ok=true result=false scope=0'])
        self.assertEqual(dict(g.X4LAN_UI_REPLAY_CORE.SCOPED), {'hand_at': True, 'obj_dist': True, 'body_look': True, 'body_here': True, 'body_tree': True, 'body_census': True, 'interact_on': True, 'interact_rows': True, 'interact_click': True, 'company_look': True, 'diplo_look': True, 'fleet_look': True, 'build_look': True, 'account': True, 'ap_toggle': True, 'seat_take': True, 'hud_weapons': True, 'target_slot': True, 'target_obj': True, 'target_none': True, 'target_home': True, 'dock_home': True, 'suit_home': True, 'suit_to': True, 'dock_named': True, 'guidance_slot': True, 'guidance_end': True, 'guidance_set': True, 'guidance_look': True, 'guidance_pos': True, 'guidance_asteroid': True, 'course_look': True, 'inv_read': True, 'inv_drop': True,
                                                                  'foot_where': True, 'transport_list': True, 'transport_to': True, 'transport_named': True, 'inv_research_seen': True, 'inv_research_hqs': True,
                                                                  # the shops' and the control panels' clicks (reps, itemtrader, hack)
                                                                  'trader_pick': True, 'trader_look': True, 'itemtrader_buy': True, 'itemtrader_sell': True, 'suit_launcher': True, 'suit_weapon': True, 'bombs_look': True, 'inv_total': True,
                                                                  'panel_find': True, 'hack_yes': True,
                                                                  # the aim HUD as this client shows it (aim_look: the assist icon, the weapon range)
                                                                  'aim_look': True,
                                                                  # what this client's crosshair names (crosshair_look: the own figure never)
                                                                  'crosshair_look': True,
                                                                  # the highway laps' legs (highway_legs: this client's own course, autopilot and controls)
                                                                  'highway_legs': True,
                                                                  # each player's suit and its suit wares (the suitkit scenario)
                                                                  'suit_kit': True, 'inv_kit': True,
                                                                  # a person's sit-down on foot (seat_look: this client's own look and click)
                                                                  'seat_look': True, 'seat_menu': True, 'transport_aboard': True, 'goto_ship': True, 'getup_menu': True,
                                                                  # the HUD's top level bar and Back (the Ship Interactions scenario)
                                                                  'toplevel_tab': True, 'menu_back': True,
                                                                  # the wingmate's test: this client's own HUD colours (escort_colour)
                                                                  'escort_colour': True, 'escort_select': True, 'escort_map': True,
                                                                  # the transit tests' reading of this client's own ship (place)
                                                                  'place': True,
                                                                  # the cover's reading and clicks of this client's own docked menu
                                                                  'cover_ui': True, 'cover_button': True, 'stance_set': True,
                                                                  # the mission sweep's look at this client's own player
                                                                  'own_look': True, 'transfer_look': True, 'mouse_at': True, 'mis_mine': True, 'mode_look': True, 'hud_look': True, 'seta_look': True, 'seta_set': True, 'ap_named': True,
                                                                  # this client's own flight input (the apsteer test)
                                                                  'steer_look': True, 'steer_set': True,
                                                                  # the own player's body in its sector (tele-4) and this client's zone and view points (view-9)
                                                                  'body_at': True, 'view_alive': True,
                                                                  # this client's own player's station and drops (action tests empire, magnet)
                                                                  'own_station': True, 'drops_look': True,
                                                                  # what this client's top bar shows of its planned trades (trade_due)
                                                                  'trade_due': True, 'offers_name': True,
                                                                  # the map's orders page by its own handlers (action test orderpage)
                                                                  'map_orders': True, 'map_page': True, 'map_behaviour': True, 'map_param': True, 'map_context': True,
                                                                  'map_context_pick': True, 'map_confirm': True, 'map_discard': True, 'map_delete_all': True,
                                                                  # the people near this client's own walking player and X4's comm test of them (on-foot talk)
                                                                  'person_look': True,
                                                                  # teleportation as this client's own player asks it (the teleport and fasttravel scenarios)
                                                                  'tp_why': True, 'picker_pick': True, 'interact_n': True, 'interact_do': True,
                                                                  # this client's own map (the mapvis scenario: the owner's map-vision reports)
                                                                  'hand_at': True,   # a ship flown by hand at a gate (test_action_tests.HandFlownTests)
                                                                  'mapvis_look': True, 'mapvis_sec': True, 'mapvis_obj': True,
                                                                  'walk_trail': True, 'part_press': True, 'walk_to': True, 'walk_route': True, 'room_mark': True, 'room_changed': True, 'dock_look': True, 'crew_board': True})

    def test_the_autopilot_toggle_runs_where_the_huds_click_runs(self):
        """rk15 (25 Nov): client 2's ap_toggle ran in the probe's canonical frame, where ToggleAutoPilot reads slot 1's
        autopilot (off) and takes its start branch for slot 1's player: player 2's autopilot stayed on. Now it is asked in
        the client's presentation scope, as the docked menu's button and the map's Shift+A ask it; slot 1's runs where it is."""
        lua, g = client()
        lua.execute('''
          OPEN=false
          present=function(on)
            stock_calls[#stock_calls+1]=on and 'resume' or 'pause'
            if on then OPEN=CAN_OPEN;return OPEN end
            OPEN=false;return true end
          C.ToggleAutoPilot=function(check) stock_calls[#stock_calls+1]='Toggle:'..tostring(check)..':'..tostring(OPEN);return OPEN end
          tools={gate=gate,C=C,env=env,own_slot=2}
          CAN_OPEN=true
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'ap_toggle'},{1,'ap_toggle'},{2,'ap_toggle'}},40,tools),present=present})
          for t=40,41 do S.frame(t) end
          CAN_OPEN=false   -- slot 1's client: the call runs where it is
          S.frame(42)
        ''')
        self.assertEqual(values(g.stock_calls), ['resume', 'Toggle:false:true', 'pause', 'resume', 'Toggle:false:true', 'pause',
                                                 'resume', 'Toggle:false:false'])
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=ap_toggle ok=true result=true scope=1',
                                'UI_REPLAY_SCRIPT tick=41 op=ap_toggle ok=true result=true scope=1',
                                'UI_REPLAY_SCRIPT tick=42 op=ap_toggle ok=true result=false scope=0'])

    def test_own_look_reads_this_clients_player_in_its_presentation_scope(self):
        """Live, 23 Nov: every start as player 2 was judged by own_look rows that ran in the probe's canonical frame, where
        X4's player is slot 1's on every client: client 2 read player 1's fighter and sector while its own slot sat in its
        scout. The look now runs in the scope, says whether the ship is this client's own slot ship (own=) and the
        mission types (types=), and the row says where it ran (scope=)."""
        lua, g = client()
        lua.execute('''
          OPEN=false
          present=function(on)
            if on then
              OPEN=CAN_OPEN
              return OPEN
            end
            OPEN=false
            return true
          end
          -- X4's player: slot 2's scout inside client 2's presentation scope, slot 1's fighter outside it
          C.GetPlayerOccupiedShipID=function()
            if OPEN then
              return 2002ULL
            end
            return 1001ULL
          end
          gate.pilot_ship=function(slot)
            if slot==2 then
              return 2002,'00000000001720ad'
            end
            return 1001,'00000000000ada19'
          end
          env.GetComponentData=function(id,...)
            local what=ids[id]
            if what=='2002' then return 'ship_arg_s_scout_01_a_macro','Sacred Relic',make_id('23') end
            if what=='1001' then return 'ship_par_s_fighter_01_a_macro','Trinity Sanctum VII',make_id('47') end
            return 'cluster_'..what..'_sector001_macro'
          end
          env.GetPlayerMoney=function() return 5000 end
          env.GetNumMissions=function() return 1 end
          env.GetMissionDetails=function(i) return 9,'Acquire Captain',nil,nil,nil,'upkeep','upkeep_hirenpc' end
          tools={gate=gate,C=C,env=env,own_slot=2,missions=X4LAN_UI_REPLAY_CORE.mission_tools(C,env)}
          CAN_OPEN=true
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'own_look'},{1,'own_look'}},40,tools),present=present})
          S.frame(40)
          CAN_OPEN=false   -- no presentation (slot 1's client, or presenting off): the look runs where it is
          S.frame(41)
        ''')
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=own_look ok=true result=ship=ship_arg_s_scout_01_a_macro sector=Sacred_Relic '
                                'money=5000 missions=1 Acquire_Captain sectormacro=cluster_23_sector001_macro types=upkeep own=1 scope=1',
                                'UI_REPLAY_SCRIPT tick=41 op=own_look ok=true result=ship=ship_par_s_fighter_01_a_macro sector=Trinity_Sanctum_VII '
                                'money=5000 missions=1 Acquire_Captain sectormacro=cluster_47_sector001_macro types=upkeep own=0 scope=0'])

    def test_mis_mine_reads_this_clients_own_missions_and_active_mission_in_its_scope(self):
        """Scenario boardmission (two-player game of 9 Dec: player 2's boarding mission became player 1's active mission):
        the look lists the IDs this client's mission menus list and the active mission its HUD shows, inside its
        presentation scope (scope=1), as numbers whatever form the stock calls give them in."""
        lua, g = client()
        lua.execute('''
          present=function(on) return true end
          C.GetActiveMissionID=function() return 1949376ULL end
          env.GetNumMissions=function() return 2 end
          env.GetMissionDetails=function(i)
            if i==1 then return 1452698,'Own Mission' end
            return 'ID: 1949376','Boarding Operation'
          end
          tools={gate=gate,C=C,env=env,own_slot=2,missions=X4LAN_UI_REPLAY_CORE.mission_tools(C,env)}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'mis_mine'}},40,tools),present=present})
          S.frame(40)
          env.GetNumMissions=function() return 0 end
          C.GetActiveMissionID=function() return 0ULL end
          S2=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'mis_mine'}},50,tools),present=present})
          S2.frame(50)
        ''')
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=mis_mine ok=true result=n=2 active=1949376 ids=1452698,1949376 scope=1',
                                'UI_REPLAY_SCRIPT tick=50 op=mis_mine ok=true result=n=0 active=0 ids=- scope=1'])

    def test_the_guidance_ops_set_and_end_it_where_the_maps_click_runs(self):
        """play39p-long: client 2's map set guidance on slot 1's ship (SetGuidance) inside its presentation scope; the ops do
        the same through the stock entries for runs without people (the guidance is the client's own: nothing is captured)."""
        lua, g = client()
        lua.execute('''
          local ffi=require('ffi')
          if not pcall(ffi.typeof,'UIPosRot') then ffi.cdef('typedef struct {float x,y,z,yaw,pitch,roll;} UIPosRot;') end
          OPEN=false
          present=function(on)
            stock_calls[#stock_calls+1]=on and 'resume' or 'pause'
            if on then OPEN=true;return true end
            OPEN=false;return true end
          C.SetGuidance=function(id,offset)
            stock_calls[#stock_calls+1]='SetGuidance:'..tostring(id)..':'..offset.x..','..offset.y..','..offset.z..','..offset.yaw..':'..tostring(OPEN) end
          C.EndGuidance=function() stock_calls[#stock_calls+1]='EndGuidance:'..tostring(OPEN) end
          tools={gate=gate,C=C,env=env,own_slot=2,slot_id=function(s) return s+1000ULL end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'guidance_slot',1},{2,'guidance_end'}},40,tools),present=present})
          for t=40,43 do S.frame(t) end
        ''')
        self.assertEqual(values(g.stock_calls), ['resume', 'SetGuidance:1001ULL:0,0,0,0:true', 'pause', 'resume', 'EndGuidance:true', 'pause'])
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(rows, ['UI_REPLAY_SCRIPT tick=40 op=guidance_slot ok=true result=ffi scope=1',
                                'UI_REPLAY_SCRIPT tick=42 op=guidance_end ok=true result=ffi scope=1'])
        self.assertEqual(g.S.captured, 0)

    def test_a_failing_scoped_op_still_pauses_the_scope(self):
        lua, g = client()
        lua.execute('''
          present=function(on) stock_calls[#stock_calls+1]=on and 'resume' or 'pause';return true end
          C.SetSofttarget=function() error('boom') end
          tools={gate=gate,C=C,env=env,own_slot=2,slot_id=function(s) return s+1000ULL end}
          S=new_session({script=X4LAN_UI_REPLAY_CORE.script({{0,'target_slot',1}},40,tools),present=present})
          S.frame(40)
        ''')
        self.assertEqual(values(g.stock_calls), ['resume', 'pause'])
        self.assertTrue(any('op=target_slot ok=false' in line and line.endswith('scope=1') for line in values(g.logs)))

    def test_the_slot_ships_get_their_minimum_hull_once_at_the_fleet_tick(self):
        lua, g = client()
        lua.execute('''
          events={}
          env.AddUITriggeredEvent=function(screen,control,value) events[#events+1]=screen..'/'..control..':'..tostring(ids[value.ship])..'/'..value.hull end
          S=new_session({min_hull=50,slots=2,fleet_tick=10,slot_lua=function(s) return make_id(tostring(1000+s)) end})
          S.frame(9);c9=#events;S.frame(10);S.frame(11);S.frame(12)
          plain=new_session({fleet_tick=10,slots=2,slot_lua=function(s) error('not asked') end})
          plain.frame(10)
        ''')
        self.assertEqual(g.c9, 0)
        self.assertEqual(values(g.events), ['X4LAN_UiReplay/MinHull:1001/50', 'X4LAN_UiReplay/MinHull:1002/50'])
        self.assertEqual([line for line in values(g.logs) if 'MIN_HULL' in line], ['UI_REPLAY_MIN_HULL tick=10 slots=2 hull=50'])

    def test_the_slot_column_is_logged_as_it_changes(self):
        lua, g = client()
        lua.execute('''
          column='0/0,0/0'
          gate.ui_replay_frame=function() return 'PUIREP_1:x|'..column end
          S=new_session()
          S.frame(1);S.frame(2);column='0/0,1/0';S.frame(3);S.frame(4);column='0/0,1/7a8fe';r=S.frame(5)
        ''')
        rows = [line for line in values(g.logs) if 'UI_REPLAY_SLOTS' in line]
        self.assertEqual(rows, ['UI_REPLAY_SLOTS tick=1 0/0,0/0', 'UI_REPLAY_SLOTS tick=3 0/0,1/0', 'UI_REPLAY_SLOTS tick=5 0/0,1/7a8fe'])
        self.assertEqual(g.r, 'PUIREP_1:x|0/0,1/7a8fe')

    def test_what_the_pcs_compare_may_be_another_row_than_the_one_shown(self):
        # Sector sharing: one PC works out player 2's place. Player 2 still sees and hears its own modes there.
        lua, g = client()
        lua.execute('''
          sounds={}
          env.PlaySound=function(name) sounds[#sounds+1]=name end
          column,compared='0/0,0/0',nil
          gate.ui_replay_frame=function() return 'PUIREP_1:x|'..column,compared end
          asked={}
          gate.ui_replay_result=function(tick,ok,slot) asked[#asked+1]=tick..':'..ok..':'..tostring(slot) end
          S=new_session({own_slot=2})
          S.frame(1);column='0/0,1/7a8';compared='PUIREP_1:x|0/0,own';r=S.frame(2)
          DUE={[3]='2:65:0100'};S.frame(3)
        ''')
        self.assertEqual(g.r, 'PUIREP_1:x|0/0,own')
        self.assertIn('UI_REPLAY_SLOTS tick=2 0/0,1/7a8', values(g.logs))
        self.assertEqual(values(g.sounds), ['ui_modes_travel_on'])
        # The gate is told whose click it was, and leaves out what X4 answered to one of a place with an owner.
        self.assertTrue(values(g.asked) and all(line.startswith('3:') and line.endswith(':2') for line in values(g.asked)), values(g.asked))

    def test_a_player_2_hears_its_own_mode_sounds_and_nobody_elses(self):
        """0.23.0 report: player 2's modes (the UI replay's adapter, no md/modes.xml) were silent on its own PC."""
        lua, g = client()
        lua.execute('''
          sounds={}
          env.PlaySound=function(name) sounds[#sounds+1]=name end
          column='0/0,0/0'
          gate.ui_replay_frame=function() return 'PUIREP_1:x|'..column end
          S=new_session({own_slot=2})
          S.frame(1);column='1/0,0/0';S.frame(2);column='1/0,1/0';S.frame(3);column='0/0,3/0';S.frame(4);column='0/0,0/0';S.frame(5)
          one=new_session({own_slot=1})
          column='0/0,0/0';one.frame(1);column='1/0,1/0';one.frame(2)
          -- slot 3: its own column only (players 1 and 2 switch, then player 3 the long-range scan)
          before=#sounds
          three=new_session({own_slot=3})
          column='0/0,0/0,0/0';three.frame(1);column='1/0,3/0,0/0';three.frame(2);column='1/0,3/0,2/0';three.frame(3)
          third={};for i=before+1,#sounds do third[#third+1]=sounds[i] end
        ''')
        self.assertEqual(values(g.third), ['ui_modes_scan_long_on'])
        lua.execute("for i=#sounds,1,-1 do if i>4 then table.remove(sounds,i) end end")
        # player 1's travel (the first slot) is not player 2's; player 2's travel on, then scan (travel off first), then off
        self.assertEqual(values(g.sounds), ['ui_modes_travel_on', 'ui_modes_travel_off', 'ui_modes_scan_on', 'ui_modes_scan_off'])
        rows = [line for line in values(g.logs) if 'UI_MODE_SOUND' in line]
        self.assertEqual(rows[0], 'UI_MODE_SOUND tick=3 slot=2 activity=0>1 sound=ui_modes_travel_on played=true')
        self.assertEqual(len(rows), 5)          # client 1 plays none: md/modes.xml plays player 1's; slot 3 one

    def test_a_player_2_tints_its_own_cockpit_for_its_own_modes_only(self):
        """0.25.1 report (3 Dec): "the orange UI effect doesn't appear for player 2 when they engage travel mode"."""
        lua, g = client()
        lua.execute('''
          tints={}
          env.PlaySound=function(name) end
          gate.mode_tint=function(a) tints[#tints+1]=a;return 1 end
          column='0/0,0/0'
          gate.ui_replay_frame=function() return 'PUIREP_1:x|'..column end
          S=new_session({own_slot=2})
          S.frame(1);column='1/0,0/0';S.frame(2);column='1/0,1/0';S.frame(3);column='0/0,3/0';S.frame(4);column='0/0,4/0';S.frame(5)
          column='0/0,0/0';S.frame(6)
          mine=#tints
          one=new_session({own_slot=1})
          column='0/0,0/0';one.frame(1);column='1/0,1/0';one.frame(2);column='0/0,0/0';one.frame(3)
        ''')
        # player 1's travel is not player 2's; player 2's travel, its scan (the colour changes), SETA (no mode: X4's reset), none
        self.assertEqual(values(g.tints), [1, 3, 0])
        self.assertEqual(g.mine, 3)             # client 1 tints nothing itself: md/modes.xml does player 1's
        rows = [line for line in values(g.logs) if 'UI_MODE_TINT' in line]
        self.assertEqual(rows[0], 'UI_MODE_TINT tick=3 slot=2 activity=0>1 tint=1 done=true')

    def test_loaded_travel_tint_belongs_to_the_owning_player(self):
        lua, g = client()
        lua.execute('''
          tints={};sounds={}
          env.PlaySound=function(s) sounds[#sounds+1]=s end
          gate.mode_tint=function(a) tints[#tints+1]=a;return 1 end
          gate.ui_replay_frame=function() return 'PUIREP_1:x|'..column end
          column='1/0,0/0,3/0'
          S=new_session({own_slot=2});S.frame(1)
          one=new_session({own_slot=1});one.frame(1)
          three=new_session({own_slot=3});three.frame(1)
          column='1/0,0/43ba2,3/0';S.frame(2);three.frame(2)
          column='0/0,0/43ba2,3/0';S.frame(3);three.frame(3)
          quiet=new_session({own_slot=2});quiet.frame(1)
        ''')
        self.assertEqual(values(g.tints), [0, 3])
        self.assertEqual(values(g.sounds), [])
        self.assertIn('UI_MODE_TINT tick=1 slot=2 activity=load>0 tint=0 done=true', values(g.logs))

    def test_the_fleet_is_owned_once_and_its_queue_joins_the_receipt(self):
        lua, g = client()
        lua.execute('''
          S=new_session({fleet={'f1','f2'},fleet_tick=10,saved_lua=function(s) return make_id('100') end,queue_of=function(s) return s=='f1' and '1/0/Wait/ready' or 'dead' end})
          r9=S.frame(9);c9=#stock_calls;r10=S.frame(10);r11=S.frame(11);c11=#stock_calls
        ''')
        self.assertEqual((g.c9, g.c11), (0, 2))
        self.assertEqual(g.r9, 'PUIREP_1:x|UIFLEET_1:f1:1/0/Wait/ready,f2:dead')
        self.assertEqual(g.r9, g.r11)


PROBE_MOCK = CORE + r"""
  ui_calls={};ui_staged={};ui_queue={}
  gate.runtime_ids=function() return 1 end
  gate.runtime_ids_status=function() return 'set' end
  gate.runtime_ids_word=function() return '0' end
  gate.runtime_ids_map_row=function() return 'map' end
  gate.runtime_ids_caller_row=function() return nil end
  gate.ui_replay_pins=function() ui_calls[#ui_calls+1]='pins';return PINS or 1,PINS and 'pins_ui_replay:1' or nil end
  gate.ui_replay=function(mask) ui_calls[#ui_calls+1]='arm:'..mask;return ARM or 1,ARM and 'needs_present' or nil end
  gate.ui_replay_take=function(tick,budget,mode)
    local h=ui_queue[tick]
    if mode==2 then return h and #h/2 or 0 end   -- the mux's first pass: the size, nothing taken
    if h then ui_queue[tick]=nil;return h end
    return nil end
  gate.ui_replay_stage=function(slot,hex) ui_staged[#ui_staged+1]=state.issued..'/'..slot..':'..hex;return 1 end
  gate.ui_replay_lua=function() return nil end
  gate.ui_replay_refusals=function() return nil end
  gate.ui_replay_status=function() return 'status' end
  gate.ui_replay_frame=function() return 'PUIREP_1:'..state.issued end
  gate.pilot_ship=function(s) return nil end
  CreateOrder=function() return 3 end;SetOrderParam=function() end;RemoveOrderListParam=function() end
  ConvertStringTo64Bit=function(d) return d end;ConvertStringToLuaID=function(d) return d end
"""


class SkippedWordsTests(unittest.TestCase):
    """29 Dec 2026: an order that every client skips tells the player who gave it, in plain words; a talk's or a menu's event does not."""
    def test_the_words(self):
        lua, _ = client()
        words = lua.eval('X4LAN_UI_REPLAY_CORE.skipped_words')
        for op, what, end in ((0x59, 'ffi no_ship', ': you have no ship right now.'), (0x58, 'SetMinBudget no_faction', ': you have no ship right now.'),
                              (0x5a, 'SetControllableBlacklist skipped=not_owner', ": that is not your company's."), (0x41, 'slot_ship', ': a player is flying that ship.'),
                              (0x50, 'CancelConstruction skipped=gone', ': what it was for is not there any more.'), (0x90, 'error', '.')):
            self.assertEqual(words(op, what), 'Your order was not carried out' + end, what)
        self.assertEqual(words(0x47, 'offer_of_slot_1 SignalObject(5,accept)'), 'That mission is not offered to you any more.')
        for op, what in ((0x47, 'AddUITriggeredEvent'), (0x48, 'not_owner'), (0x48, 'busy')):
            self.assertIsNone(words(op, what), what)

    def test_the_probe_speaks_by_one_chat_line_and_no_banner(self):
        probe = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertEqual(probe.count('say=ticklog.urgent,'), 1)


class ProbeTests(unittest.TestCase):
    """The real probe and multiplexer on the stock tests' mocked gate: arming, the section, every client alike."""
    @classmethod
    def setUpClass(cls):
        import sys
        sys.path.insert(0, str(ROOT/'tests'))
        import test_native_gate_pilot_stock as stock
        cls.stock = stock

    def clients(self, **extra):
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=True, **extra)
        return [self.stock.StockClient(k, slots_all=True, prelude=PROBE_MOCK, **cfg) for k in (1, 2)]

    def test_arming_the_section_and_the_receipt(self):
        clients = self.clients()
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            calls = c.values('ui_calls')
            self.assertEqual(calls[0], 'pins')
            self.assertIn('arm:63', calls)
            logs = c.values('logs')
            self.assertTrue(any('UI_REPLAY_ARMED' in line and 'families=63' in line for line in logs))
            self.assertTrue(any('INPUT_SECTION ARMED section=ui owner=ui' in line for line in logs))
        # Client 2's UI event rides its blob next to its stock record; every client stages it for slot 2.
        section = '01090001' + '01020100'
        clients[1].lua.execute(f"ui_queue[9]='{section}'")
        blobs = self.stock.run(clients, 12)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
        decoded = ref.decode(blobs[9][1])
        self.assertEqual(decoded['ui'], section)
        self.assertIn('stock', decoded)
        self.assertEqual(clients[0].values('ui_staged'), clients[1].values('ui_staged'))
        self.assertEqual(clients[0].values('ui_staged'), ['10/2:'+section])
        for c in clients:
            self.assertTrue(any('PUIREP_1:12' in data for data in c.values('hashes')))
        self.assertTrue(all('stock' in ref.decode(blobs[t][0]) and 'ui' not in ref.decode(blobs[t][0]) for t in range(self.stock.WINDOW[0], 12)))

    def test_the_script_is_per_client(self):
        clients = self.clients(native_gate_ui_replay_script=[[[7, 'travel_key']], []])
        self.stock.run(clients, 13)
        for c, count in zip(clients, (1, 0)):
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            self.assertTrue(any(f'script={count}' in line and 'UI_REPLAY_ARMED' in line for line in c.values('logs')))
        self.assertEqual(clients[0].values('injected'), [f'{self.stock.WINDOW[0]+7}/action/303/0'])
        self.assertEqual(clients[1].values('injected'), [])

    def test_the_script_tools_pass_one_value_to_the_stock_entries(self):
        """U6: slot_id handed assert's message to ffi.new as a second initializer, so target_slot and wgroup failed live."""
        prelude = PROBE_MOCK + '''
          gate.pilot_ship=function(s) return 1000+s end
          local ffi=require('ffi')
          ffi.new=function(t,...) assert(select('#',...)<=1,'too many initializers for '..t);return {t=t,v=...} end
          ffi.C.SetSofttarget=function(id,s) ui_calls[#ui_calls+1]='soft:'..id.t..':'..id.v;return true end
        '''
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=['target'],
                   native_gate_ui_replay_script=[[[7, 'target_slot', 2]], []])
        clients = [self.stock.StockClient(k, slots_all=True, prelude=prelude, **cfg) for k in (1, 2)]
        self.stock.run(clients, 13)
        rows = [line for line in clients[0].values('logs') if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(len(rows), 1)
        self.assertIn('op=target_slot ok=true', rows[0])
        self.assertIn('soft:UniverseID:1002', clients[0].values('ui_calls'))

    def test_client_2_targets_slot_1_in_its_presentation_scope(self):
        """U6b: the probe's frame is paused (canonical); the scripted target op opens the scope around the stock call."""
        prelude = PROBE_MOCK + '''
          gate.pilot_ship=function(s) return 1000+s end
          local ffi=require('ffi')
          ffi.new=function(t,...) return {t=t,v=...} end
          OPEN=true;PAUSED=false
          gate.pilot_present_pause=function() if not OPEN then return 0 end;OPEN=false;PAUSED=true;ui_calls[#ui_calls+1]='pause';return 1 end
          gate.pilot_present_resume=function() if not PAUSED then return 0 end;PAUSED=false;OPEN=true;ui_calls[#ui_calls+1]='resume';return 1 end
          ffi.C.SetSofttarget=function(id,s) ui_calls[#ui_calls+1]='soft:'..id.v..':'..tostring(OPEN);return OPEN end
        '''
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=['target'],
                   native_gate_ui_replay_script=[[], [[7, 'target_slot', 1]]])
        clients = [self.stock.StockClient(k, slots_all=True, prelude=prelude, **cfg) for k in (1, 2)]
        self.stock.run(clients, 13)
        self.assertEqual(clients[1].errors(), [], clients[1].values('logs')[-3:])
        calls = clients[1].values('ui_calls')
        at = calls.index('soft:1001:true')
        self.assertEqual(calls[at-2:at+3], ['pause', 'resume', 'soft:1001:true', 'pause', 'resume'])   # frame, click, frame
        rows = [line for line in clients[1].values('logs') if 'UI_REPLAY_SCRIPT' in line]
        self.assertEqual(len(rows), 1)
        self.assertTrue(rows[0].endswith(f'UI_REPLAY_SCRIPT tick={self.stock.WINDOW[0]+7} op=target_slot ok=true result=true scope=1'), rows)

    def test_the_people_families_arm_and_client_2_sets_guidance_in_its_scope(self):
        """overlay-Play40PS: every family but missiles (no pilot fire in the play bases); client 2 sets guidance on slot 1's ship
        and ends it inside its presentation scope, as play39p-long's map did; client 1 sets it on slot 2's ship."""
        prelude = PROBE_MOCK + '''
          gate.pilot_ship=function(s) return 1000+s end
          local ffi=require('ffi')
          ffi.new=function(t,...) return {t=t,v=...} end
          OPEN=true;PAUSED=false
          gate.pilot_present_pause=function() if not OPEN then return 0 end;OPEN=false;PAUSED=true;return 1 end
          gate.pilot_present_resume=function() if not PAUSED then return 0 end;PAUSED=false;OPEN=true;return 1 end
          ffi.C.SetGuidance=function(id,offset) ui_calls[#ui_calls+1]='guidance:'..id.v..':'..offset.t..':'..tostring(OPEN) end
          ffi.C.EndGuidance=function() ui_calls[#ui_calls+1]='end_guidance:'..tostring(OPEN) end
        '''
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True,
                   native_gate_ui_replay=['travel', 'target', 'orders', 'autopilot', 'dock', 'weapons', 'queue'],
                   native_gate_ui_replay_script=[[[7, 'guidance_slot', 2]], [[7, 'guidance_slot', 1], [8, 'guidance_end']]])
        clients = [self.stock.StockClient(k, slots_all=True, prelude=prelude, **cfg) for k in (1, 2)]
        self.stock.run(clients, 13)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            self.assertTrue(any('UI_REPLAY_ARMED' in line and 'families=191' in line for line in c.values('logs')))
        self.assertIn('guidance:1001:UIPosRot:true', clients[1].values('ui_calls'))
        self.assertIn('end_guidance:true', clients[1].values('ui_calls'))
        rows = [line[line.index('UI_REPLAY_SCRIPT'):] for line in clients[1].values('logs') if 'UI_REPLAY_SCRIPT' in line]
        start = self.stock.WINDOW[0]
        self.assertEqual(rows, [f'UI_REPLAY_SCRIPT tick={start+7} op=guidance_slot ok=true result=ffi scope=1',
                                f'UI_REPLAY_SCRIPT tick={start+8} op=guidance_end ok=true result=ffi scope=1'])
        self.assertTrue(any(c.startswith('guidance:1002:UIPosRot:') for c in clients[0].values('ui_calls')))

    def test_ship_interactions_opens_for_a_click_on_every_slot_2_to_8(self):
        """The real probe arms the dock menu's filter on clients of slots 2..8 (not on slot 1, X4's own player): the HUD
        bar's click opens Ship Interactions in flight, X4's automatic open in flight stays out."""
        prelude = PROBE_MOCK + '''
          opened={}
          OpenMenu=function(name) opened[#opened+1]=name end
          Helper={closeMenuAndOpenNewMenu=function(menu,newname,param) OpenMenu(newname,param,{menu.name}) end,
            closeMenu=function(menu,due) if due=='back' and menu.param2 then OpenMenu(menu.param2[1]) end end}
          require('ffi').C.GetPlayerCurrentControlGroup=function() return 'pilotcontrol' end
          gate.pilot_slots_max=function() return 8 end
          local data=GetComponentData
          GetComponentData=function(id,key,...) if key=='isdocked' then return DOCKED end;return data(id,key,...) end
        '''
        ships = [self.stock.S1, self.stock.S2] + ['00000000001760%02x' % k for k in range(3, 9)]
        for slot in (1, 2, 3, 8):
            with self.subTest(slot=slot):
                c = self.stock.StockClient(slot, slots_all=True, prelude=prelude, native_gate_clients=8, native_gate_pilot_slots=ships,
                                           native_gate_pilot_capture_source=['stock'] * 8, native_gate_pilot_device=[False] * 8,
                                           native_gate_pilot_pad=[0] * 8, native_gate_pilot_present=True, native_gate_runtime_ids=True,
                                           native_gate_ui_replay=True)
                self.assertEqual(c.errors(), [], c.values('logs')[-3:])
                armed = [line for line in c.values('logs') if 'UI_DOCKED_MENU_ARMED' in line]
                c.lua.execute("Helper.closeMenuAndOpenNewMenu({name='TopLevelMenu'},'DockedMenu',{0,0},nil);OpenMenu('DockedMenu',{0,0},nil)")
                if slot == 1:
                    self.assertEqual(armed, [])
                    self.assertEqual(c.values('opened'), ['DockedMenu', 'DockedMenu'])        # stock: no filter
                    continue
                self.assertTrue(armed and armed[0].endswith(f'UI_DOCKED_MENU_ARMED slot={slot} helper=true'), armed)
                self.assertEqual(c.values('opened'), ['DockedMenu'])
                rows = [line.split('NATIVE_GATE ')[-1] for line in c.values('logs') if 'UI_DOCKED_MENU ' in line]
                self.assertEqual(rows, ['UI_DOCKED_MENU kept=0 passed=0 person=1 via=tab', 'UI_DOCKED_MENU kept=1 passed=0 person=1 scope=false'])
                c.lua.execute("DOCKED=true;OpenMenu('DockedMenu',{0,0},nil)")       # its own ship docked: X4's automatic open
                self.assertEqual(c.values('opened'), ['DockedMenu', 'DockedMenu'])

    def test_the_minimum_hull_reaches_md_for_every_slot_ship(self):
        prelude = PROBE_MOCK + '''
          gate.pilot_ship=function(s) return 1000+s end
          AddUITriggeredEvent=function(screen,control,v) ui_calls[#ui_calls+1]=screen..'/'..control..':'..tostring(v.ship)..'/'..v.hull end
        '''
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=['target'], native_gate_ui_replay_min_hull=50)
        clients = [self.stock.StockClient(k, slots_all=True, prelude=prelude, **cfg) for k in (1, 2)]
        self.stock.run(clients, 13)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            self.assertEqual([v for v in c.values('ui_calls') if 'MinHull' in v], ['X4LAN_UiReplay/MinHull:1001/50', 'X4LAN_UiReplay/MinHull:1002/50'])
        bad = [self.stock.StockClient(1, slots_all=True, prelude=prelude, **dict(cfg, native_gate_ui_replay_min_hull=0))]
        self.stock.run(bad, 13)
        self.assertTrue(any('native_gate_ui_replay_min_hull' in e for e in bad[0].errors()), bad[0].errors())

    def test_the_wingmate_ops_look_target_and_read_the_hud_colour(self):
        """The wingmate's test ops (mocks, not the game): escort_look hands every slot's ship to MD (canonical), escort_target
        signals the galaxy as a person's click (default a Xenon scout 500 m ahead), escort_colour reads X4's relation status
        of each slot's ship and of the protectors MD left on the slot's player entity, inside this client's scope."""
        prelude = PROBE_MOCK + '''
          gate.pilot_ship=function(s) return 1000+s end
          gate.ui_inventory_player=function(k) return 'P'..k end
          local ffi=require('ffi')
          ffi.new=function(t,...) return {t=t,v=...} end
          ffi.string=function(s) return s end
          ffi.C.GetPlayerGalaxyID=function() return 77 end
          ffi.C.GetRelationStatus4=function(id,conn)
            local v=type(id)=='table' and id.v or id   -- the harness's ffi.new: {t=type, v=value}
            ui_calls[#ui_calls+1]='rel:'..tostring(v)..':'..conn
            local own=tonumber(v)==1001 or tonumber(v)==1002
            return {relationStatus=own and 5 or 3,owningFactionID=own and 'player' or 'terran'}
          end
          GetNPCBlackboard=function(entity,key) ui_calls[#ui_calls+1]='bb:'..entity..':'..key;return entity=='P2' and {'5005'} or {} end
          GetComponentData=function(id,...) return false,false,false,false end
          ffi.C.GetConfigSetting=function(name) return name=='factioncolortargetsystem' and 0 or -1 end
          ffi.C.SetSofttarget=function(id,s) ui_calls[#ui_calls+1]='soft:'..tostring(id);return true end
          AddUITriggeredEvent=function(screen,control,v)
            if control=='EscortLook' then ui_calls[#ui_calls+1]=screen..'/'..control..':'..tostring(v[1])..','..tostring(v[2]) end
            if control=='EscortFront' then ui_calls[#ui_calls+1]=screen..'/'..control..':'..tostring(v) end
          end
          SignalObject=function(o,signal,a,b) ui_calls[#ui_calls+1]='signal:'..tostring(o)..':'..signal..':'..tostring(a)..':'..tostring(b) end
          local azure,green={r=64,g=176,b=240},{r=0,g=200,b=0}
          Menus={{name='MapMenu',contextMenuMode='userquestion',holomapcolor={playercolor=green,friendcolor=azure,missioncolor=azure},
            closeContextMenu=function() ui_calls[#ui_calls+1]='map_context_closed' end,
            getContainerNameAndColors=function(c) return 'Velvet',{r=255,g=255,b=255} end,getObjectColor=function(id) return {r=255,g=255,b=255} end}}
        '''
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=['target'],
                   native_gate_ui_replay_script=[[], [[7, 'escort_look'], [8, 'escort_target'], [9, 'escort_target', 'ship_xen_m_miner_solid_01_a_macro', 700],
                                                      [10, 'escort_colour'], [11, 'escort_front'], [12, 'escort_select'], [13, 'escort_map']]])
        clients = [self.stock.StockClient(k, slots_all=True, prelude=prelude, **cfg) for k in (1, 2)]
        self.stock.run(clients, 19)
        c = clients[1]
        self.assertEqual(c.errors(), [], c.values('logs')[-3:])
        calls = c.values('ui_calls')
        self.assertIn('X4LAN_UiReplay/EscortLook:1001,1002', calls)
        self.assertIn('signal:77:x4lan_escort_target:ship_xen_s_scout_01_a_macro:500', calls)
        self.assertIn('signal:77:x4lan_escort_target:ship_xen_m_miner_solid_01_a_macro:700', calls)
        rows = {line.split(' op=')[1].split(' ')[0]: line for line in c.values('logs') if 'UI_REPLAY_SCRIPT' in line}
        self.assertIn('result=factioncolour=0 slot1=5/player slot2=5/player,guard:5005=3/terran/own=false/mission=false/enemy=false/hostile=false scope=',
                      rows['escort_colour'])   # scoped (this mock opens none)
        self.assertIn('X4LAN_UiReplay/EscortFront:1002', calls)   # this client's own ship by default
        self.assertIn('soft:5005', calls)
        self.assertIn('result=true 5005 scope=', rows['escort_select'])
        self.assertNotIn('scope=', rows['escort_front'])   # canonical
        self.assertIn('map_context_closed', calls)
        self.assertIn('result=list=255,255,255 info=255,255,255 player=0,200,0 friend=64,176,240 mission=64,176,240 scope=', rows['escort_map'])
        self.assertNotIn('scope=', rows['escort_look'])   # canonical: the probe's own frame
        self.assertNotIn('scope=', rows['escort_target'])   # a person's click: the signal is captured and replayed in its scope

    def test_its_rows_are_written_on_ticks_the_status_stride_holds(self):
        clients = self.clients(native_gate_status_stride=1000, native_gate_ui_replay_script=[[[7, 'travel_key']], []])
        self.stock.run(clients, 13)
        self.assertEqual(clients[0].errors(), [], clients[0].values('logs')[-3:])
        self.assertTrue(any(f'UI_REPLAY_SCRIPT tick={self.stock.WINDOW[0]+7} op=travel_key' in line for line in clients[0].values('logs')))

    def test_off_nothing_changes(self):
        c = self.stock.StockClient(1, slots_all=True, prelude=PROBE_MOCK, native_gate_pilot_present=True)
        self.assertEqual(c.values('ui_calls'), [])
        self.assertFalse(any('UI_REPLAY' in line for line in c.values('logs')))

    def test_refusals(self):
        for extra, prelude, why in ((dict(native_gate_ui_replay=['seta']), '', 'unknown family seta'),
                                    (dict(native_gate_ui_replay=True, native_gate_pilot_present=None), '', 'needs native_gate_pilot_present'),
                                    (dict(native_gate_ui_replay=True, native_gate_runtime_ids=None), '', 'needs native_gate_runtime_ids'),
                                    (dict(native_gate_ui_replay=True), 'PINS=0', 'pins_ui_replay:1'),
                                    (dict(native_gate_ui_replay=True), 'ARM=0', 'needs_present')):
            with self.subTest(why=why):
                cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True)
                cfg.update(extra)
                c = self.stock.StockClient(1, slots_all=True, prelude=PROBE_MOCK+prelude, **cfg)
                self.assertTrue(any(why in line for line in c.errors()), c.values('logs')[-3:])


class BlockedMenuTests(unittest.TestCase):
    def test_probe_block_leaves_what_the_replay_captures_open(self):
        """The real block_orders on a stand-in: the menus' entries and hotkey, with and without the replay."""
        source = PROBE[PROBE.index('-- Sandbox order block (native_gate_pilot_block_orders)'):PROBE.index('-- The pilot section of the input multiplexer')]
        for open_entries, expect in ((None, []), ({'InteractMenu.buttonTravelMode': True, 'MapMenu.orderAttack': True, 'hotkey.INPUT_ACTION_ADDON_DETAILMONITOR_TRAVELMODE': True},
                                                  ['buttonTravelMode', 'map.orderAttack', 'hotkey:INPUT_ACTION_ADDON_DETAILMONITOR_TRAVELMODE'])):
            lua = LuaRuntime(unpack_returned_tuples=True)
            lua.execute('stock={};logs={};function log(s) logs[#logs+1]=s end;pilot_view={}')
            if open_entries:
                lua.execute('pilot_view.ui_replay={unblocked={' + ','.join(f"['{k}']=true" for k in open_entries) + '}}')
            lua.execute(source + '''
              function run_block() block_orders() end
              local function entry(name) return function() stock[#stock+1]=name;return 1 end end
              Menus={{name='InteractMenu',buttonTravelMode=entry('buttonTravelMode'),orderAttack=entry('orderAttack')},
                     {name='MapMenu',orderAttack=entry('map.orderAttack'),buttonNewOrder=entry('buttonNewOrder'),hotkey=function(a) stock[#stock+1]='hotkey:'..a end}}
              run_block()
              Menus[1].buttonTravelMode();Menus[1].orderAttack();Menus[2].orderAttack();Menus[2].buttonNewOrder()
              Menus[2].hotkey('INPUT_ACTION_ADDON_DETAILMONITOR_TRAVELMODE');Menus[2].hotkey('INPUT_ACTION_ADDON_DETAILMONITOR_SETA')
            ''')
            self.assertEqual(values(lua.globals().stock), expect, open_entries)


    BLOCKED = {'InteractMenu': (), 'MapMenu': ()}   # rows 310 to 316 and 317 opened the last ones

    def test_a_blocked_entry_tells_the_player_once_a_second(self):
        source = PROBE[PROBE.index('-- Sandbox order block (native_gate_pilot_block_orders)'):PROBE.index('-- The pilot section of the input multiplexer')]
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''logs={};told={};NOW=10;pilot_view={};function log(s) logs[#logs+1]=s end
          function GetCurRealTime() return NOW end
          ticklog={notice=function(text) told[#told+1]=text end}   -- the probe's log-only notice (NO BANNERS)
          ffi={cdef=function() end,C={ShowInfoLine=function(text) error('on the screen: '..text) end}}''' + '\n' + source + '''
          local function entry() return 1 end
          Menus={{name='InteractMenu',buttonFormationShape=entry,orderNew=entry},{name='MapMenu',hotkey=entry}}
          block_orders()
          for _=1,5 do Menus[1].buttonFormationShape() end
          NOW=11.5;Menus[1].orderNew();NOW=20;Menus[2].hotkey('INPUT_ACTION_ADDON_DETAILMONITOR_SETA')
        ''')
        self.assertEqual(values(lua.globals().told), ['The formation shape is not shared between the players yet - nothing happened.',
                                                      'This is not shared between the players yet - nothing happened.',
                                                      'This is not shared between the players yet - nothing happened.'])
        self.assertEqual(sum('PILOT_ORDER_BLOCKED' in l for l in values(lua.globals().logs)), 7)

    @unittest.skipUnless((ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_interactmenu/menu_interactmenu.lua').is_file(), 'x4-re stock UI scripts not at hand')
    def test_every_order_entry_of_the_stock_menus_is_open_or_a_known_block(self):
        """With the session's families, against X4's own scripts: an entry the block would refuse is open, or one of BLOCKED."""
        lua, g = client()
        names = [k for k in lua.eval('X4LAN_UI_REPLAY_CORE.FAMILY').keys()]
        mask = sum(lua.eval('X4LAN_UI_REPLAY_CORE.FAMILY')[k] for k in names)
        opened = set(lua.eval('X4LAN_UI_REPLAY_CORE.unblocked')(mask).keys())
        build = (ROOT/'tools/dev/native_gate_ui_build_core.lua').read_text(encoding='utf-8')
        opened |= set(re.findall(r"\['((?:Interact|Map)Menu\.\w+)'\]=\{", build[build.index('K.UNBLOCK={'):build.index('K.GUARDS={')]))
        block = PROBE[PROBE.index('local ORDER_BLOCK={'):PROBE.index('local ORDER_LOCAL=')]
        harmless = {'MapMenu.orderAmountHelper', 'InteractMenu.orderIconText'}
        for menu, path in (('InteractMenu', 'ego_interactmenu/menu_interactmenu.lua'), ('MapMenu', 'ego_detailmonitor/menu_map.lua')):
            text = (ROOT.parent/'x4-re/gamelua/08/ui/addons'/path).read_text(encoding='utf-8', errors='replace')
            functions = set(re.findall(r'^function menu\.(\w+)\(', text, re.M))
            listed = set(re.findall(r"'(\w+)'", re.search(menu + r'=\{(.*?)\}', block, re.S).group(1)))
            refused = {n for n in functions if (n in listed or re.match('order[A-Z]', n)) and menu + '.' + n not in opened | harmless}
            self.assertEqual(refused, set(self.BLOCKED[menu]))

    def test_the_entries_of_several_families_open_with_all_of_them(self):
        lua, g = client()
        K = lua.eval('X4LAN_UI_REPLAY_CORE')
        orders, queue, faction = 4, 128, 32768
        for entry in ('InteractMenu.buttonRemoveAllOrders', 'InteractMenu.orderRemove'):
            self.assertTrue(K.unblocked(orders + queue + faction)[entry])
            for mask in (orders + queue, orders + faction, queue + faction, 0):
                self.assertIsNone(K.unblocked(mask)[entry], (entry, mask))
        self.assertTrue(K.unblocked(queue)['MapMenu.buttonDeleteAllOrders'])
        self.assertTrue(K.unblocked(1)['InteractMenu.buttonTravelMode'])

    def test_the_coordination_points_open_with_the_queue_family(self):
        """Row 317: X4's four entries that set, remove and release a coordination point were refused for every player."""
        lua, g = client()
        K = lua.eval('X4LAN_UI_REPLAY_CORE')
        for entry in ('InteractMenu.buttonTriggerSyncPoint', 'MapMenu.buttonReleaseSyncPoint', 'MapMenu.dropdownNewSyncPoint'):
            self.assertTrue(K.unblocked(128)[entry], entry)
            self.assertIsNone(K.unblocked(4)[entry], entry)
        for call in ('SetOrderSyncPointID', 'RemoveOrderSyncPointID', 'ReleaseOrderSyncPoint', 'ReleaseOrderSyncPointFromOrder',
                     'SetSyncPointAutoRelease', 'SetSyncPointAutoReleaseFromOrder'):
            self.assertTrue(K.ORDER_CALLS[call], call)   # a refusal of one of them has words for the player
        self.assertIn('no company to use a coordination point for', K.order_refusal('own_points'))
        self.assertIn('no company to use a coordination point for', K.skipped_words(0x43, 'SetOrderSyncPointID own_points'))
        self.assertIn('the order it was for is over', K.skipped_words(0x43, 'RemoveOrderSyncPointID order_gone'))


class OrderTests(unittest.TestCase):
    """"Remove All Orders" for many ships (S.spread_orders) and the info line of an order that did nothing. Mocked calls."""

    def session(self, own_slot):
        lua, g = client()
        lua.execute('''
          calls={};told={};QUEUED=0;SCOPE=false;MARK=1
          gate.ui_replay_status=function() return 'ui_replay=live waits=0 queued='..QUEUED..' staged=0' end
          C.GetNumOrders=function(ship) return ship=='big' and 60 or 4 end
          IM={name='InteractMenu',selectedplayerships={}}
          -- X4's shape: the target, then every selected ship (menu_interactmenu.lua buttonRemoveAllOrders)
          function IM.orderRemove(ship,default,assignment,dock)
            if ship=='bad' then error('no ship') end
            QUEUED=QUEUED+10;calls[#calls+1]=ship..':'..tostring(default)..':'..tostring(assignment)..':'..tostring(dock)..':'..tostring(SCOPE)..':'..MARK end
          function IM.buttonRemoveAllOrders(...) IM.orderRemove(IM.target,...);for _,s in ipairs(IM.selectedplayerships) do IM.orderRemove(s,...) end end
          function make(own_slot)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=4+128+(FACTION and 32768 or 0),slot_ships=function() return {} end,own_slot=own_slot,
              present=function(on) SCOPE=on;return true end,local_mark=function(on) MARK=on end,
              menus=function() return {IM} end,notify=function(text) told[#told+1]=text end})
          end
        ''')
        lua.execute('S=make(%d);S.unblocked["InteractMenu.orderRemove"]=true;S.wrap_order_remove();S.wrap_order_remove()' % own_slot)
        return lua, g

    def test_one_ship_goes_at_the_click(self):
        for slot in (1, 2, 3, 8):
            lua, g = self.session(slot)
            lua.execute("IM.target='s1';IM.buttonRemoveAllOrders(true,true);S.spread_orders(1)")
            self.assertEqual(values(g.calls), ['s1:true:true:nil:false:1'])

    def test_many_ships_go_in_order_as_the_queue_empties_and_none_is_lost(self):
        for slot in (1, 2, 3, 8):
            lua, g = self.session(slot)
            lua.execute('''IM.target='s1';for i=2,12 do IM.selectedplayerships[#IM.selectedplayerships+1]='s'..i end
              IM.buttonRemoveAllOrders(true,true,nil);at_click=#calls
              worst=QUEUED;for t=1,60 do QUEUED=math.max(0,QUEUED-10);S.spread_orders(t);worst=math.max(worst,QUEUED) end''')
            self.assertEqual(g.at_click, 4)
            self.assertEqual([c.split(':')[0] for c in values(g.calls)], ['s%d' % i for i in range(1, 13)])
            self.assertLessEqual(g.worst, 64)
            # the later ones run as a click does: a slot 2..N's in its presentation scope, all outside the probe's mark
            self.assertEqual(values(g.calls)[-1], 's12:true:true:nil:%s:0' % ('true' if slot >= 2 else 'false'))
            self.assertEqual((g.SCOPE, g.MARK), (False, 1))
            self.assertEqual([l for l in values(g.logs) if 'SPREAD' in l], ['UI_REPLAY_SPREAD tick=%d ships=8' % int([l for l in values(g.logs) if 'SPREAD' in l][0].split('tick=')[1].split()[0])])

    def test_a_ship_with_more_orders_than_room_and_one_that_fails_hold_up_nothing(self):
        lua, g = self.session(2)
        lua.execute('''IM.target='s1';IM.selectedplayerships={'big','bad','s2'};IM.buttonRemoveAllOrders(true,true)
          for t=1,30 do QUEUED=math.max(0,QUEUED-10);S.spread_orders(t) end''')
        self.assertEqual([c.split(':')[0] for c in values(g.calls)], ['s1', 'big', 's2'])
        self.assertEqual((g.SCOPE, g.MARK), (False, 1))

    # A whole selection's order in one click (playtest of 11 Dec: seven ships assigned to a commander said "too many
    # orders", six got it, the seventh a half-made one). The client's queue of calls to send as the native half has it:
    # 64 places, a push that finds it full is refused (lockstep_ui_replay.h uirep_push), some calls leave every step.
    # X4's shapes (menu_interactmenu.lua buttonAssignCommander: the ship's loop reset, then orderAssignCommander:
    # CreateOrder, seven SetOrderParam, EnableOrder; buttonFollow / orderFollow; menu_map.lua's right click: orderFollow
    # per selected ship). What leaves the queue is the stream every client replays.
    BATCH = r'''
      QUEUE={};SENT={};REFUSED={};told={}
      local function push(op,what,ship)
        if #QUEUE>=64 then REFUSED[#REFUSED+1]={op=op,what=what,ship=ship};return 0 end
        QUEUE[#QUEUE+1]={op=op,what=what,ship=ship};return 1
      end
      gate.ui_replay_status=function() return 'ui_replay=live waits=0 queued='..#QUEUE..' staged=0' end
      C.ResetOrderLoop=function(ship) push('queue','Reset',ship) end
      C.GetNumOrders=function() return 0 end
      IM={name='InteractMenu',selectedplayerships={}}
      function IM.cleanup() IM.clearOtherOrders=nil;IM.priorityOrderMode=nil;IM.componentSlot=nil end
      function IM.open(target) IM.componentSlot={component=target};IM.clearOtherOrders=true;IM.priorityOrderMode=false
        push('lua_global','event:'..target,target) end
      function IM.orderAssignCommander(ship,commander,assignment,group)
        push('queue','Create:'..tostring(commander)..':'..tostring(assignment),ship)
        for i=1,7 do push('queue_param','Param'..i,ship) end
        push('queue','Enable',ship)
      end
      function IM.buttonAssignCommander(assignment,group)
        for _,ship in ipairs(IM.selectedplayerships) do
          if ship~=IM.componentSlot.component then C.ResetOrderLoop(ship);IM.orderAssignCommander(ship,IM.componentSlot.component,assignment,group) end
        end
        IM.cleanup()
      end
      function IM.orderFollow(ship,target,clear)
        if clear or IM.clearOtherOrders then push('queue','RemoveAll:'..tostring(IM.priorityOrderMode),ship) end
        push('lua_call','Follow:'..tostring(target),ship)
      end
      function IM.buttonFollow(clear)
        for _,ship in ipairs(IM.selectedplayerships) do IM.orderFollow(ship,IM.componentSlot.component,clear) end
        IM.cleanup()
      end
      function IM.orderRemove(ship) for i=1,3 do push('queue','Remove'..i,ship) end end
      function IM.buttonRemoveAllOrders() for _,ship in ipairs(IM.selectedplayerships) do IM.orderRemove(ship) end IM.cleanup() end
      C.RemoveCommander2=function(ship) push('faction_part','Uncommand',ship) end
      C.CreateOrder=function(ship,id,default) push('queue','Default:'..id,ship);return 1 end
      C.EnablePlannedDefaultOrder=function(ship) push('queue','EnableDefault',ship) end
      C.SetAllTurretsArmed=function(ship,armed) push('queue','Arm:'..tostring(armed),ship) end
      function IM.buttonRemoveAssignment(removeall)
        C.RemoveCommander2(IM.componentSlot.component);C.CreateOrder(IM.componentSlot.component,'Wait',true);C.EnablePlannedDefaultOrder(IM.componentSlot.component,false)
        if removeall then for _,ship in ipairs(IM.selectedplayerships) do C.RemoveCommander2(ship);C.CreateOrder(ship,'Wait',true);C.EnablePlannedDefaultOrder(ship,false) end end
        IM.cleanup();IM.selectedplayerships={}
      end
      function IM.buttonArmTurrets(armed)
        C.SetAllTurretsArmed(IM.componentSlot.component,armed)
        for _,ship in ipairs(IM.selectedplayerships) do C.SetAllTurretsArmed(ship,armed) end
        IM.cleanup();IM.selectedplayerships={}
      end
      MAP={name='MapMenu'}
      function MAP.orderFollow(ship,target,clear,modified) push('queue','RemoveAll:map',ship);push('lua_call','Follow:'..tostring(target),ship) end
      function MAP.rightclick(target,ships) push('lua_global','map:'..target,target);for _,ship in ipairs(ships) do MAP.orderFollow(ship,target,true,nil) end end
      function make(own_slot)
        return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=4+128,slot_ships=function() return {} end,own_slot=own_slot,
          present=function(on) return true end,local_mark=function(on) end,menus=function() return {IM,MAP} end,
          notify=function(text) told[#told+1]=text end})
      end
      -- the steps after the click: the native half sends some calls a step; refusals reach the frame as S.frame reads them
      function steps(n,per)
        for t=1,n do
          for i=1,per do if #QUEUE>0 then SENT[#SENT+1]=table.remove(QUEUE,1) end end
          S.tick=t;S.spread_orders(t)
          for _,r in ipairs(REFUSED) do if not r.seen then r.seen=true;if not S.spread_quiet(r.op,'queue_full') then S.tell_order('queue_full') end end end
          S.spread_settle()
          if #QUEUE==0 and S.spread_waiting()==0 then return t end
        end
      end
      function ships(n) local out={};for i=1,n do out[i]='s'..i end;return out end
    '''

    def batch(self, own_slot):
        lua, g = client()
        lua.execute(self.BATCH)
        lua.execute('S=make(%d);S.unblocked["InteractMenu.orderAssignCommander"]=true;S.unblocked["InteractMenu.buttonAssignCommander"]=true;'
                    'S.unblocked["InteractMenu.orderRemove"]=true;S.wrap_spread();S.wrap_spread()' % own_slot)
        return lua, g

    @staticmethod
    def stream(g):
        return [(e.ship, e.op, e.what) for e in values(g.SENT)]

    @staticmethod
    def replay(stream):
        """A receiver's world from the stream alone: every ship's orders, each with its parameters and whether enabled."""
        world = {}
        for ship, _, what in stream:
            orders = world.setdefault(ship, [])
            if what.startswith(('Create', 'Follow')):
                orders.append({'what': what, 'params': 0, 'enabled': what.startswith('Follow')})
            elif what.startswith('Param'):
                orders[-1]['params'] += 1
            elif what == 'Enable':
                orders[-1]['enabled'] = True
        return world

    def test_a_whole_selection_assigned_in_one_click_arrives_whole_and_in_order(self):
        for n in (7, 60, 200):
            for slot in (1, 2, 8):
                lua, g = self.batch(slot)
                lua.execute("IM.selectedplayerships=ships(%d);IM.open('T');IM.buttonAssignCommander('defence',1);AT=S.spread_waiting();done=steps(5000,5)" % n)
                self.assertIsNotNone(g.done, (n, slot))
                stream = self.stream(g)
                creates = [s for s, _, w in stream if w.startswith('Create')]
                self.assertEqual(creates, ['s%d' % i for i in range(1, n + 1)])      # every ship, once, in the order given
                for i, (ship, _, what) in enumerate(stream):
                    if what.startswith('Create'):                                  # one order's calls go together
                        self.assertEqual(stream[i + 1:i + 9], [(ship, 'queue_param', 'Param%d' % k) for k in range(1, 8)] + [(ship, 'queue', 'Enable')])
                        self.assertEqual(stream[i - 1], (ship, 'queue', 'Reset'))     # its loop reset right before it
                        self.assertEqual(what, 'Create:T:defence')
                # what was refused is only the click's own loop resets of ships whose waiting order repeats them
                self.assertTrue(all(r.what == 'Reset' and r.op == 'queue' for r in values(g.REFUSED)))
                if n == 7:
                    self.assertEqual(values(g.REFUSED), [])
                world_a, world_b = self.replay(stream), self.replay(list(stream))
                self.assertEqual(world_a, world_b)
                self.assertEqual(sorted(world_a), sorted(['T'] + ['s%d' % i for i in range(1, n + 1)]))
                for i in range(1, n + 1):
                    self.assertEqual(world_a['s%d' % i], [{'what': 'Create:T:defence', 'params': 7, 'enabled': True}])
                told = values(g.told)
                self.assertNotIn('Multiplayer: too many orders at once, some were not sent - give them again for the rest.', told)
                self.assertEqual(told, [])   # no notice on screen for a batch of any size
                self.assertLessEqual(max(int(l.split('ships=')[1]) for l in values(g.logs) if 'UI_REPLAY_SPREAD' in l and 'ships=' in l), n)

    def test_a_whole_selection_follows_in_one_click_from_the_menu_and_from_the_map(self):
        for n in (7, 60, 200):
            for slot in (1, 2, 8):
                for how in ("IM.open('T');IM.buttonFollow(false)", "MAP.rightclick('T',IM.selectedplayerships)"):
                    lua, g = self.batch(slot)
                    lua.execute("IM.selectedplayerships=ships(%d);%s;AT=S.spread_waiting();done=steps(5000,5)" % (n, how))
                    self.assertIsNotNone(g.done)
                    stream = self.stream(g)
                    self.assertEqual([s for s, _, w in stream if w.startswith('Follow')], ['s%d' % i for i in range(1, n + 1)])
                    for i, (ship, _, what) in enumerate(stream):
                        if what.startswith('Follow'):
                            self.assertEqual(what, 'Follow:T')
                            self.assertEqual(stream[i - 1][0], ship)               # its queue's clear right before it
                    # a waiting order keeps the menu's switches of its click (the menu forgot them at its close)
                    self.assertTrue(all(w in ('RemoveAll:false', 'RemoveAll:map') for _, _, w in stream if w.startswith('RemoveAll')))
                    self.assertEqual(len([1 for _, _, w in stream if w.startswith('RemoveAll')]), n)
                    self.assertEqual(values(g.REFUSED), [])
                    self.assertEqual(values(g.told), [], (n, how))
                    self.assertEqual((g.IM.clearOtherOrders, g.IM.priorityOrderMode, g.IM.componentSlot), (None, None, None))

    def test_follow_then_attack_then_remove_all_keep_their_order_per_ship(self):
        lua, g = self.batch(2)
        lua.execute('''IM.selectedplayerships=ships(60);IM.open('T');IM.buttonFollow(false)
          IM.selectedplayerships=ships(60);MAP.rightclick('E',IM.selectedplayerships)
          IM.selectedplayerships=ships(60);IM.open('T');IM.buttonRemoveAllOrders();done=steps(5000,5)''')
        stream = self.stream(g)
        for i in range(1, 61):
            mine = [w for s, _, w in stream if s == 's%d' % i]
            self.assertEqual(mine, ['RemoveAll:false', 'Follow:T', 'RemoveAll:map', 'Follow:E', 'Remove1', 'Remove2', 'Remove3'])
        self.assertEqual(values(g.REFUSED), [])

    def test_remove_assignment_and_arm_turrets_of_a_whole_selection(self):
        for n in (7, 60, 200):
            lua, g = self.batch(2)
            lua.execute("S.unblocked['InteractMenu.buttonRemoveAssignment']=true;S.wrap_spread()"
                        "IM.selectedplayerships=ships(%d);IM.open('T');IM.buttonRemoveAssignment(true)"
                        "IM.selectedplayerships=ships(%d);IM.open('T');IM.buttonArmTurrets(false);done=steps(5000,5)" % (n, n))
            stream = self.stream(g)
            self.assertEqual(values(g.REFUSED), [])
            for ship in ['T'] + ['s%d' % i for i in range(1, n + 1)]:
                mine = [w for s, _, w in stream if s == ship and not w.startswith('event')]
                self.assertEqual(mine, ['Uncommand', 'Default:Wait', 'EnableDefault', 'Arm:false'], ship)
            self.assertEqual(len(values(g.IM.selectedplayerships)), 0)   # the closed menu keeps its own empty list
            self.assertNotIn('Multiplayer: too many orders at once, some were not sent - give them again for the rest.', values(g.told))

    def test_more_than_the_waiting_list_holds_says_so_once(self):

        lua, g = self.batch(1)
        lua.execute("X4LAN_UI_REPLAY_CORE.SPREAD_MAX=50;IM.selectedplayerships=ships(80);IM.open('T');IM.buttonFollow(false);done=steps(5000,5)")
        follows = [s for s, _, w in self.stream(g) if w.startswith('Follow')]
        self.assertEqual(len(follows), 68)                # 18 at the click, then 50 waiting
        self.assertEqual(values(g.told).count('Multiplayer: too many orders at once, some were not sent - give them again for the rest.'), 1)
        lua.execute('X4LAN_UI_REPLAY_CORE.SPREAD_MAX=4096')

    def test_an_entry_the_guard_blocks_is_not_wrapped(self):
        lua, g = self.batch(2)
        lua.execute("blocked=function() return 0 end;IM2={name='InteractMenu',orderSalvageDeliver=blocked,orderFollow=function() end};"
                    "S.unblocked['InteractMenu.orderSalvageDeliver']=nil;S.spread_wrapped[IM2]=nil;"
                    "make2=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=4+128,slot_ships=function() return {} end,own_slot=2,"
                    "menus=function() return {IM2} end});make2.wrap_spread()")
        self.assertEqual(lua.eval('IM2.orderSalvageDeliver==blocked'), True)
        self.assertEqual(lua.eval('IM2.x4lan_spread_stock.orderFollow~=nil'), True)

    def test_an_order_that_did_nothing_says_so(self):
        for slot in (1, 2, 3, 8):
            lua, g = self.session(slot)
            lua.execute('''
              S.tick=100;S.tell_order('slot_ship');S.tell_order('slot_ship');S.tick=250;S.tell_order('queue_full');S.tick=400;S.tell_order('EnableOrder gone')
              S.tick=600;S.tell_order('unmapped');DUE={[700]='%d:68:ab01;%d:68:ab02',[900]='%d:68:ab03'}
              gate.ui_replay_queue_run=function(s,hex) return 0,'EnableOrder slot_ship' end
              S.tick=700;S.apply(700);own=#told;S.tick=900;S.apply(900)''' % (slot, slot, slot % 8 + 1))
            self.assertEqual(values(g.told), ['Multiplayer: a ship that a player flies takes no orders - nothing happened.',
                                              'Multiplayer: too many orders at once, some were not sent - give them again for the rest.',
                                              'Multiplayer: that ship is gone - nothing happened.',
                                              'Multiplayer: this order could not be sent (unmapped).',
                                              'Multiplayer: a ship that a player flies takes no orders - nothing happened.'])
            self.assertEqual(g.own, 5)          # this player's own refused order, once; another player's: nothing here


class NumberTests(unittest.TestCase):
    """X4's map and menus pass a ship as a plain number, and that number is each PC's own when sectors have owners."""
    # On the other PC ship 100 is 101 and ship 200 is 201, under the same keys.
    ELSEWHERE = '''
      for own,there in pairs({['100']='101',['200']='201'}) do KNOWN[there]=KNOWN[own];KNOWN[own]=nil end
      gate.ui_replay_resolve=function(h) for d,key in pairs(KNOWN) do if key==h:sub(17,24) then return d end end;return nil,'gone' end'''
    MOCK = '''
      gate.ui_replay_queue_seen=function() return 2 end
      gate.ui_replay_queue_index=function(slot,ctl,idx,seen) return idx end
      for _,name in ipairs({'SetOrderParam','RemoveOrderListParam','CopyDefaultOrderParamsForPlanning'}) do
        env[name]=function(ship,...)
          local out={tostring(ship)};for i=1,select('#',...) do out[i+1]=tostring((select(i,...))) end
          stock_calls[#stock_calls+1]=name..'('..table.concat(out,';')..')' end end
      env.SignalObject=function(object,what,value) stock_calls[#stock_calls+1]='SignalObject('..tostring(object)..';'..what..';'..tostring(value)..')' end
      gate.ui_replay_local=function() return LOCAL or 0 end'''
    APART = 'gate.split_attention_state=function() return 2,7 end'
    CALLS = (("env.CreateOrder(100,'Attack',{primarytarget=make_id('200')},false)", 'CreateOrder(101ULL;Attack;{primarytarget=id:201};false)'),
             ("env.SetOrderParam(100,5,1,nil,true)", 'SetOrderParam(101ULL;5;1;nil;true)'),
             ("env.SetOrderParam(100,'planneddefault',1,nil,true)", 'SetOrderParam(101ULL;planneddefault;1;nil;true)'),
             ("env.RemoveOrderListParam(100,5,1,2)", 'RemoveOrderListParam(101ULL;5;1;2)'),
             ("env.CopyDefaultOrderParamsForPlanning(100)", 'CopyDefaultOrderParamsForPlanning(101ULL)'),
             ("env.SignalObject(100,'playerownedship_proceed')", 'SignalObject(101ULL;playerownedship_proceed;nil)'))

    def pushed(self, call, apart=True):
        lua, g = client()
        lua.execute(f"{self.MOCK};{self.APART if apart else 'LOCAL=0'};S=new_session({{mask=4+128+256,own_slot=1}});LOCAL=1;{call};LOCAL=0")
        return values(g.pushed), values(g.logs)

    def test_an_order_on_the_map_is_for_the_same_ship_on_every_pc(self):
        for call, there in self.CALLS:
            with self.subTest(call=call):
                pushed, logs = self.pushed(call)
                self.assertEqual(len(pushed), 1, logs)
                other, h = client()
                other.execute(f"{self.MOCK};{self.ELSEWHERE};S=new_session({{mask=4+128+256,own_slot=2}});"
                              f"DUE={{[50]='1:{pushed[0][1]}:{pushed[0][2]}'}};S.apply(50)")
                self.assertEqual(values(h.stock_calls), [there], values(h.logs))

    def test_a_ship_that_is_not_there_gets_no_order_while_sectors_are_apart(self):
        call = "env.CreateOrder(31337,'Attack',{},false)"
        pushed, logs = self.pushed(call)
        self.assertEqual(pushed, [])
        self.assertTrue(any('what=CreateOrder why=unmapped' in line for line in logs), logs)
        # in every other game a number is the same on all PCs, and goes out as it is
        pushed, logs = self.pushed(call, apart=False)
        self.assertEqual(len(pushed), 1, logs)
        for number, _ in self.CALLS:   # and what has a key travels the same way in both
            (one,), (other,) = self.pushed(number, apart=False)[0], self.pushed(number)[0]
            self.assertEqual((one[1], one[2]), (other[1], other[2]))

    def test_only_a_whole_number_is_taken_for_a_thing(self):
        lua, _ = client()
        lua.execute('S=new_session()')
        for value in ('0', '-1', '1.5', "'100'", 'true', 'nil'):
            self.assertTrue(lua.eval(f'X4LAN_UI_REPLAY_CORE.object({value},S.ctx)=={value}'), value)
        self.assertEqual(lua.eval("tostring(X4LAN_UI_REPLAY_CORE.object(100,S.ctx))..type(X4LAN_UI_REPLAY_CORE.object(100,S.ctx))"), '100ULLcdata')


class OrderPageTests(unittest.TestCase):
    """The map's orders page across the input delay (K.order_page, playtest of 7 Dec: the anchor mining button worked only in part).
    The map in X4's shape (menu_map.lua: createOrderQueue's planning rule, buttonNewOrder, copyDefaultOrderForPlanning,
    buttonSetOrderParam's read of the planned order's parameters), its calls captured and landing when the test says.
    Mocked: what the page holds, not what it draws."""

    def session(self, own_slot, off=False):
        lua, g = client()
        lua.execute('''
          NOW=0;env.getElapsedTime=function() return NOW end
          PLANNED=nil;DEFAULT={orderdef='MiningRoutine_Basic',state='critical'};CAPTURED={};COPIES={}
          PARAMS_DEFAULT={{name='warebasket',type='ware',value='ore'},{name='range',type='sector',value='S1'}}
          C.GetPlannedDefaultOrder=function(buf,id) return PLANNED~=nil end
          env.GetOrderParams=function(id,which) if which=='default' then return PARAMS_DEFAULT end return PLANNED and PLANNED.params or {} end
          env.CopyDefaultOrderParamsForPlanning=function(id) COPIES[#COPIES+1]=tostring(ids[id] or id) end
          gate.ui_replay_queue_seen=function() return 0 end
          MAP={name='MapMenu',shown=true,infoTableMode='info',infoMode={left='orderqueue',right='objectinfo'},searchTableMode='objectlist',
               infoSubmenuObject=500,infoTableData={left={},right={}},infoTablePersistentData={left={},right={}},refreshes=0}
          -- X4's data part of the page (menu_map.lua createOrderQueue): no planned order leaves the planning page
          function MAP.createOrderQueue(frame,mode,instance)
            local d,p=MAP.infoTableData[instance],MAP.infoTablePersistentData[instance]
            d.defaultorder={orderdef=DEFAULT.orderdef,state=DEFAULT.state}
            d.planneddefaultorder={}
            if PLANNED then d.planneddefaultorder={orderdef=PLANNED.orderdef}
            elseif (not p.planneddefaultorderloop) and p.orderqueuemode and p.orderqueuemode.mode=='plandefaultorder' then
              p.planneddefaultorderiscopy=nil;p.orderqueuemode=nil end
            if p.orderqueuemode and p.orderqueuemode.mode=='plandefaultorder' and next(d.planneddefaultorder) then
              d.planneddefaultorder.params=env.GetOrderParams(MAP.infoSubmenuObject,'planneddefault') end
            DRAWN=p.orderqueuemode and 'plan' or 'default'
          end
          function MAP.refreshInfoFrame() MAP.refreshes=MAP.refreshes+1;MAP.createOrderQueue(nil,'orderqueue','left') end
          function MAP.buttonNewOrder(orderid,default,instance)   -- the create is captured: it lands later
            CAPTURED[#CAPTURED+1]='CreateOrder:'..orderid
            if default then MAP.infoTablePersistentData[instance].orderqueuemode={mode='plandefaultorder',curobject=MAP.infoSubmenuObject} end
            MAP.refreshInfoFrame()
          end
          function MAP.copyDefaultOrderForPlanning(instance)
            CAPTURED[#CAPTURED+1]='CreateOrder:'..MAP.infoTableData[instance].defaultorder.orderdef
            if PLANNED then MAP.infoTablePersistentData[instance].planneddefaultorderiscopy=true end
            MAP.infoTablePersistentData[instance].orderqueuemode={mode='plandefaultorder',curobject=MAP.infoSubmenuObject}
            env.CopyDefaultOrderParamsForPlanning(make_id('100'))
            MAP.refreshInfoFrame()
          end
          function MAP.buttonSetOrderParam(order,param,index,value,instance)
            local paramdata
            if order=='default' then MAP.copyDefaultOrderForPlanning(instance);paramdata=MAP.infoTableData[instance].planneddefaultorder.params[param]
            else paramdata=MAP.infoTableData[instance].planneddefaultorder.params[param] end
            OPENED=paramdata.type
          end
          function MAP.buttonDefaultOrderConfirm(instance) CAPTURED[#CAPTURED+1]='Confirm';MAP.infoTablePersistentData[instance].orderqueuemode=nil;MAP.refreshInfoFrame() end
          function MAP.buttonDefaultOrderDiscard(instance) CAPTURED[#CAPTURED+1]='Discard';MAP.infoTablePersistentData[instance].orderqueuemode=nil;MAP.refreshInfoFrame() end
          function land(def,params) PLANNED={orderdef=def,params=params} end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=4+128,slot_ships=function() return SLOT_SHIPS end,own_slot=OWN,
            menus=function() return {MAP} end})
          P=S.order_page;P.wrap();MAP.refreshInfoFrame()
        '''.replace('OWN', str(own_slot)))
        if off:
            lua.execute("S.order_page_off=true;P.off=true")
        return lua, g

    def test_a_new_behaviour_keeps_its_planning_page_until_it_lands(self):
        for slot in (1, 2, 3, 8):
            lua, g = self.session(slot)
            lua.execute("MAP.buttonNewOrder('MiningRoutine_Basic',true,'left');mode_at=MAP.infoTablePersistentData.left.orderqueuemode")
            self.assertEqual(g.mode_at.mode, 'plandefaultorder')     # kept: no planned order yet
            self.assertEqual(g.DRAWN, 'default')                     # drawn as before until it lands
            # the shared wait (S.menus.wait) for this player's own order call: drawn again once it has run here
            lua.execute("w=MAP.infoTablePersistentData and P.holds.left.wait;state0=w.state;land('MiningRoutine_Basic',{{name='warebasket',type='ware'}})"
                        ";S.menus.applied(%d,0x44,true,'CreateOrder3=0/0',(S.menus.tick or 0)+1);state1=w.state;MAP.refreshInfoFrame()" % slot)
            self.assertEqual((g.state0, g.state1, g.P.waits), ('sent', 'drawn', 1))
            self.assertEqual(g.DRAWN, 'plan')
            self.assertEqual(g.MAP.infoTableData.left.planneddefaultorder.orderdef, 'MiningRoutine_Basic')
            self.assertEqual(values(g.CAPTURED), ['CreateOrder:MiningRoutine_Basic'])   # one click: one create

    def test_before_the_fix_the_page_lost_the_new_behaviour(self):
        """The playtest's page (op order_page 0): the planning page left at once, not drawn again at the landing."""
        lua, g = self.session(2, off=True)
        lua.execute("MAP.buttonNewOrder('MiningRoutine_Basic',true,'left');mode_at=MAP.infoTablePersistentData.left.orderqueuemode or false")
        self.assertEqual(g.mode_at, False)
        lua.execute("land('MiningRoutine_Basic',{});MAP.refreshInfoFrame()")
        self.assertEqual((g.P.waits, g.DRAWN), (0, 'default'))     # the routine planned, the page showing the old behaviour

    def test_a_change_to_the_running_behaviour_reads_the_copy_on_its_way(self):
        for slot in (1, 2, 3, 8):
            lua, g = self.session(slot)
            lua.execute("ok,why=pcall(MAP.buttonSetOrderParam,'default',2,nil,nil,'left');persistent=MAP.infoTablePersistentData.left")
            self.assertTrue(g.ok, g.why)
            self.assertEqual(g.OPENED, 'sector')                     # the anchor space's list opens with the running value's data
            self.assertEqual((g.persistent.orderqueuemode.mode, g.persistent.planneddefaultorderiscopy), ('plandefaultorder', True))
            self.assertEqual(g.MAP.infoTableData.left.planneddefaultorder.params[2].value, 'S1')
            self.assertEqual(values(g.COPIES), [])                   # the copy's parameters: captured, nothing ran
            pushed = values(g.pushed)
            self.assertEqual([p[1] for p in pushed], [0x46])
            lua.execute(f"DUE={{[40]='{slot}:70:{pushed[0][2]}'}};S.apply(40)")
            self.assertEqual(values(g.COPIES), ['100'])             # at the apply, on every client: X4's own copy
            self.assertTrue(any('result=applied what=CopyDefaultOrderParamsForPlanning' in l for l in values(g.logs)))
            self.assertIsNone(g.FAILED)

    def test_before_the_fix_a_change_to_the_running_behaviour_stopped_with_an_error(self):
        lua, g = self.session(2, off=True)
        lua.execute("ok,why=pcall(MAP.buttonSetOrderParam,'default',2,nil,nil,'left')")
        self.assertFalse(g.ok)
        self.assertEqual(values(g.pushed), [])
        self.assertTrue(any('what=CopyDefaultOrderParamsForPlanning why=order_page_off' in l for l in values(g.logs)))

    def test_a_hold_ends_with_its_time_another_ship_or_the_page_s_own_buttons(self):
        for case in ("NOW=6", "MAP.infoSubmenuObject=501", "MAP.buttonDefaultOrderConfirm('left')", "MAP.buttonDefaultOrderDiscard('left')"):
            lua, g = self.session(3)
            lua.execute("MAP.buttonNewOrder('MiningRoutine_Basic',true,'left');" + case +
                        ";MAP.infoTablePersistentData.left.orderqueuemode={mode='plandefaultorder'};MAP.refreshInfoFrame()"
                        ";mode=MAP.infoTablePersistentData.left.orderqueuemode or false")
            self.assertEqual(g.mode, False, case)

    def test_a_player_s_own_ship_takes_orders_while_it_holds_no_post_on_it(self):
        """Playtest of 7 Dec: player 1 on foot, its own ship's "Remove all orders and assignments" and "Dock at" refused
        (slot_ship). The rule now is the gate's (gate.ui_replay_ship_refused, asked with the acting slot): another player's
        ship never; its own while it holds a post on it. Mocked gate: the Lua side asks with the right slot."""
        for slot in (1, 2, 3, 8):
            other = slot % 8 + 1
            lua, g = client()
            lua.execute(f'''
              SLOT_SHIPS={{['100']={slot},['200']={other}}};OCC={{}}
              -- the gate's rule (uirep_slot_ship_for): another player's ship, or one a player holds a post on (OCC[k]: slot k on its own)
              gate.ui_replay_ship_refused=function(text,s)
                local owner=SLOT_SHIPS[text];ASKED=(ASKED or '')..text..'/'..s..' '
                return ((owner and owner~=s) or (owner and OCC[owner])) and 1 or 0 end
              S=new_session({{mask=4+128,own_slot={slot}}})
              env.CreateOrder(make_id('100'),'MoveWait',{{}});own=#pushed
              env.CreateOrder(make_id('200'),'MoveWait',{{}});other=#pushed
              OCC[{slot}]=true;env.CreateOrder(make_id('100'),'MoveWait',{{}});seated=#pushed
              OCC={{}};S.order_page_off=true;env.CreateOrder(make_id('100'),'MoveWait',{{}});before=#pushed;S.order_page_off=nil''')
            self.assertEqual((g.own, g.other, g.seated, g.before), (1, 1, 1, 1), slot)
            self.assertEqual(sum('what=CreateOrder why=slot_ship' in l for l in values(g.logs)), 3)
            # at the apply, the event's slot decides, on every client alike: on foot it runs, seated it does not
            hex1 = values(g.pushed)[0][2]
            lua.execute(f"DUE={{[50]='{slot}:67:{hex1}',[60]='{slot}:67:{hex1}',[70]='{other}:67:{hex1}'}};S.apply(50);OCC[{slot}]=true;S.apply(60);OCC={{}};S.apply(70)")
            self.assertEqual([c for c in values(g.stock_calls) if c.startswith('CreateOrder')], ['CreateOrder(id:100;MoveWait;{})'])
            self.assertEqual([l.split(' what=')[1] for l in values(g.logs) if 'UI_REPLAY_APPLIED' in l], ['order=MoveWait', 'slot_ship', 'slot_ship'])
            self.assertIn('100/%d ' % other, g.ASKED)          # another slot's event: asked with its slot

    def test_no_order_changes_a_ship_of_another_player_s_company(self):
        """30 Dec, Mimic Repeat Orders: a mod's look through all ships, answered by player 1's PC, cleared player 2's ship's
        orders. Mocked gate; the four kinds of order calls that run in Lua, at the apply, each asked with the event's slot."""
        lua, g = client()
        lua.execute('''
          COMPANY={['100']=1,['200']=2}
          gate.ui_replay_ship_refused=function(text,s,apply) return apply==1 and COMPANY[text] and COMPANY[text]~=s and 2 or 0 end
          gate.ui_replay_queue_seen=function() return 0 end;gate.ui_replay_queue_index=function(slot,ctl,idx) return idx end
          env.SetOrderParam=function(id) stock_calls[#stock_calls+1]='SetOrderParam:'..ids[id];return true end
          told={};ship=gate.ui_replay_ref('200')
          S=new_session({mask=4+128,own_slot=1,notify=function(t) told[#told+1]=t end})
          env.CreateOrder(make_id('200'),'MoveWait',{});env.SetOrderParam(make_id('200'),1,1,nil,true)''')
        pushed = values(g.pushed)
        self.assertEqual([p[1] for p in pushed], [0x43, 0x45])   # both go out: the answer is given at the apply, everywhere
        events = [f'67:{pushed[0][2]}', f'69:{pushed[1][2]}', f'65:{g.ship}', f'66:{g.ship}00']
        for slot, runs in ((1, 0), (2, len(events))):
            lua.execute("stock_calls={};DUE={[50]='" + ';'.join(f'{slot}:{e}' for e in events) + "'};S.apply(50)")
            self.assertEqual(len(values(g.stock_calls)), runs, (slot, values(g.stock_calls)))
        self.assertEqual(sum('result=refused what=friends_ship' in l for l in values(g.logs)), len(events))
        self.assertEqual(values(g.told), [])   # a mod's doing: X4's menus never offer it, nobody is told

    def test_only_this_player_s_landed_order_calls_end_its_wait_and_the_page_s_buttons_cancel_it(self):
        for slot in (1, 2, 8):
            other = slot % 8 + 1
            lua, g = self.session(slot)
            lua.execute(f'''S.menus.frame(5);MAP.buttonNewOrder('MiningRoutine_Basic',true,'left');w=P.holds.left.wait
              S.menus.applied({other},0x44,true,'CreateOrder3=0/0',6);a=w.state
              S.menus.applied({slot},0x47,true,'AddUITriggeredEvent(MapMenu,x)',6);b=w.state
              S.menus.applied({slot},0x44,true,'CreateOrder3=0/0',6);c=w.state
              MAP.buttonNewOrder('MiningRoutine_Basic',true,'left');w2=P.holds.left.wait;MAP.buttonDefaultOrderConfirm('left');d=w2.state''')
            self.assertEqual((g.a, g.b, g.c, g.d), ('sent', 'sent', 'drawn', 'cancelled'))


class OrderDragTests(unittest.TestCase):
    """Dragging an order on the map (K.order_drag): X4's menu in stock's shape (its drag branch writes every frame), the map's
    position and the ships' queues given by the test. Mocked: the calls that go out, not what the map shows."""

    def session(self, own_slot=2):
        lua, g = client()
        lua.execute('''
          calls={};NOW=0;MOUSE={0,0};AT={77,10,0,10};QUEUES={[500]={'MoveWait','Attack','MoveWait'}};LOOP={false,1};PILOT=true;OWN=1;LATE=0
          env.getElapsedTime=function() return NOW end;env.GetCurRealTime=function() return NOW end
          env.GetLocalMousePosition=function() return MOUSE[1],MOUSE[2] end
          env.Helper={comparePositions=function(a,b,d) return (a[1]-b[1])^2+(a[2]-b[2])^2>d*d end}
          env.ConvertStringTo64Bit=function(s) return s end;env.ConvertStringToLuaID=function(s) return 'L'..s end
          env.ConvertIDTo64Bit=function(id) return tonumber((tostring(id):gsub('L',''))) end
          env.GetComponentData=function(id,what) return PILOT end
          env.GetOrderParams=function(id,idx) return {{type='position',value={'L70',{1,2,3}}}} end
          local function show(v) if type(v)=='table' then return v[1]..'@'..table.concat(v[2],',') end return tostring(v) end
          env.SetOrderParam=function(id,idx,param,list,value) calls[#calls+1]='param:'..id..':'..tostring(idx)..':'..param..':'..show(value) end
          C.GetPlayerOccupiedShipID=function() return OWN end
          C.IsOrderSelectableFor=function(def,ship) return SELECTABLE~=false end
          C.CreateOrder=function(ship,def,default) calls[#calls+1]='create:'..ship..':'..def;return #QUEUES[ship]+1 end   -- what the replay predicts
          C.AdjustOrder=function(ship,a,b,enabled) calls[#calls+1]='adjust:'..ship..':'..a..'>'..b..':'..tostring(enabled);return true end
          C.SetCurrentLoopOrder=function(ship,i) calls[#calls+1]='loop:'..ship..':'..i end
          natives={position=function(map,adaptive,sector,at) asked=tostring(adaptive)..':'..tostring(sector)..':'..table.concat(at,',');if AT then return unpack(AT) end end,
            queue=function(ship) return QUEUES[ship] end,loop=function() return unpack(LOOP) end}
          MAP={name='MapMenu',holomap=9,orderdefbyid={MoveWait={loopable=true}}}
          function MAP.onUpdate()
            frames=(frames or 0)+1
            if MAP.orderdrag then calls[#calls+1]='STOCK' end
            if MAP.intersectordrag and not MAP.intersectordrag.isclick then calls[#calls+1]='DEFENCE' end
            if CLOSE then CLOSE=nil;MAP.cleanup() end
            if FAIL then error('stock failed') end
          end
          function MAP.onRenderTargetMouseUp(modified)
            if MAP.orderdrag then if not MAP.orderdrag.isclick then calls[#calls+1]='STOCKUP' end;MAP.orderdrag=nil
            elseif MAP.intersectordrag then if not MAP.intersectordrag.isclick then calls[#calls+1]='DEFENCE' end;MAP.intersectordrag=nil
            else calls[#calls+1]='UP' end
          end
          function MAP.cleanup() MAP.orderdrag=nil;MAP.intersectordrag=nil;MAP.holomap=0;calls[#calls+1]='CLEANUP' end
          function MAP.slidercellStorageWarePriceOverride(container,ware,side,value) calls[#calls+1]='price:'..container..':'..ware..':'..tostring(side)..':'..value end
          function down(index,bend,def)
            MAP.leftdown={time=NOW,position={MOUSE[1],MOUSE[2]}}
            MAP.orderdrag={component=500,order={queueidx=index,enabled=true},orderdefid=bend and 'MoveWait' or def or 'MoveWait',isintermediate=bend or false,isclick=true}
          end
          -- one frame, 25 ms on, the mouse (and the map's place under it) at x; x nil: where it is; false: off the map
          function frame(x)
            NOW=NOW+0.025
            if x then MOUSE={x,0};AT={77,x,0,10} elseif x==false then AT=nil end
            MAP.onUpdate()
          end
          function up() MAP.onRenderTargetMouseUp() end
          function make(own_slot)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=3,slot_ships=function() return {} end,own_slot=own_slot})
          end
          D=X4LAN_UI_REPLAY_CORE.order_drag({env=env,C=C,menus=function() return {{name='x'},MAP} end,log=log,natives=natives})
          D.wrap();D.wrap()
        ''')
        return lua, g

    def rows(self, g):
        return [l for l in values(g.logs) if l.startswith('UI_ORDER_DRAG ')]

    def test_the_place_goes_out_a_few_times_a_second_and_once_at_the_end(self):
        lua, g = self.session()
        lua.execute('down(1);frame(0);frame(0);for x=1,80 do frame(x*10) end;before=#calls;up();after=calls[#calls];frame();frame()')
        calls = values(g.calls)
        self.assertNotIn('STOCK', calls)
        self.assertNotIn('STOCKUP', calls)
        self.assertTrue(all(c.startswith('param:L500:1:1:L77@') for c in calls), calls)
        self.assertLessEqual(len(calls), 12)                # 80 frames, 2 s: X4 alone writes 80
        self.assertGreaterEqual(len(calls), 9)
        self.assertEqual(g.after, 'param:L500:1:1:L77@800,0,10')
        self.assertEqual(calls[-1], g.after)                # nothing after the release
        self.assertIsNone(lua.eval('MAP.orderdrag'))
        self.assertEqual(self.rows(g), ['UI_ORDER_DRAG order=MoveWait end=released number=1 placed=true'])
        self.assertEqual(lua.eval('frames'), 84)            # X4's own frame ran every time

    def test_a_click_and_a_drag_that_does_not_move_write_nothing(self):
        lua, g = self.session()
        lua.execute('down(1);frame(0);frame(2);up();frame()')
        self.assertEqual((values(g.calls), self.rows(g)), ([], []))
        lua.execute('down(1);for i=1,40 do frame(2) end;up()')      # held half a second and let go where it was
        self.assertEqual(values(g.calls), [])
        lua.execute('up()')                                          # no drag: X4's own
        self.assertEqual(values(g.calls), ['UP'])

    def test_its_own_order_whatever_the_mouse_passes_and_as_the_queue_moves_on(self):
        lua, g = self.session()
        # number 3 of three; while it is held, X4 would go on with the marker under the mouse (number 1); two orders end
        lua.execute('''down(3);frame(0);frame(20);frame(40);MAP.orderdrag.order.queueidx=1;for x=3,12 do frame(x*20) end
          QUEUES[500]={'Attack','MoveWait'};for x=13,22 do frame(x*20) end
          QUEUES[500]={'MoveWait'};for x=23,40 do frame(x*20) end;up()''')
        numbers = [c.split(':')[2] for c in values(g.calls)]
        self.assertEqual(sorted(set(numbers)), ['1', '2', '3'])
        self.assertEqual(numbers, sorted(numbers, reverse=True))
        self.assertEqual(values(g.calls)[-1], 'param:L500:1:1:L77@800,0,10')

    def test_the_order_ends_or_the_ship_goes_while_it_is_dragged(self):
        for change, why in (("QUEUES[500]={'Attack','MoveWait'}", 'order_ended'), ('QUEUES[500]={}', 'order_ended'), ('QUEUES[500]=nil', 'gone')):
            lua, g = self.session()
            lua.execute('down(1);frame(0);for x=1,10 do frame(x*20) end;n=#calls;' + change + ';for x=11,30 do frame(x*20) end;up()')
            self.assertEqual(len(values(g.calls)), g.n, change)
            self.assertEqual(self.rows(g), ['UI_ORDER_DRAG order=MoveWait end=released number=1 stopped=' + why])

    def test_let_go_off_the_map_and_the_map_closed(self):
        lua, g = self.session()
        lua.execute('down(1);frame(0);for x=1,9 do frame(x*20) end;for i=1,5 do frame(false) end;up()')
        self.assertEqual(values(g.calls)[-1], 'param:L500:1:1:L77@180,0,10')     # the last place on the map
        lua, g = self.session()
        lua.execute('down(1);frame(0);for x=1,9 do frame(x*20) end;MAP.cleanup()')
        self.assertEqual(values(g.calls)[-2:], ['param:L500:1:1:L77@180,0,10', 'CLEANUP'])
        self.assertEqual(self.rows(g)[0].split()[2], 'end=closed')
        # closed inside X4's own frame: not brought back
        lua, g = self.session()
        lua.execute('down(1);frame(0);frame(20);CLOSE=true;frame(40);n=#calls;frame(60);frame(80)')
        self.assertIsNone(lua.eval('MAP.orderdrag'))
        self.assertEqual(len(values(g.calls)), g.n)

    def test_the_own_ship_and_one_without_a_pilot_stay(self):
        for setup in ('OWN=500', 'PILOT=nil'):
            lua, g = self.session()
            lua.execute(setup + ';down(1);frame(0);for x=1,20 do frame(x*20) end;up()')
            self.assertEqual(values(g.calls), [], setup)

    def test_bending_the_line_makes_one_order_and_moves_that_one(self):
        lua, g = self.session()
        lua.execute('down(2,true);frame(0);frame(20);made=#calls;for x=2,11 do frame(x*20) end')     # the replay has not made it yet
        self.assertEqual(values(g.calls)[:4], ['create:500:MoveWait', 'param:L500:4:1:L77@20,0,10', 'param:L500:4:5:true', 'adjust:500:4>2:true'])
        self.assertEqual(g.made, 4)
        lua.execute("QUEUES[500]={'MoveWait','MoveWait','Attack','MoveWait'};for x=12,30 do frame(x*20) end;up()")
        calls = values(g.calls)
        self.assertEqual(sum(c.startswith('create') for c in calls), 1)
        self.assertTrue(all(c.startswith('param:L500:2:1:') for c in calls[4:]), calls)
        self.assertEqual(calls[-1], 'param:L500:2:1:L77@600,0,10')
        # in front of a default order with nothing queued: the new order, never the default one
        lua, g = self.session()
        lua.execute('QUEUES[500]={};down(0,true);frame(0);for x=1,20 do frame(x*20) end;up()')
        calls = values(g.calls)
        self.assertEqual(calls[3], 'adjust:500:1>1:true')
        self.assertTrue(all(c.startswith('param:L500:1:') for c in calls if c.startswith('param')), calls)
        # no place under the mouse yet, then one; a ship that takes no such order; a looped queue
        lua, g = self.session()
        lua.execute('down(1,true);frame(0);MOUSE={50,0};AT=nil;MAP.onUpdate();n=#calls;frame(60);up()')
        self.assertEqual((g.n, values(g.calls)[0]), (0, 'create:500:MoveWait'))
        lua, g = self.session()
        lua.execute('SELECTABLE=false;down(1,true);frame(0);for x=1,9 do frame(x*20) end;up()')
        self.assertEqual(values(g.calls), [])
        lua, g = self.session()
        lua.execute('LOOP={true,2};down(2,true);frame(0);frame(20);up()')
        self.assertIn('loop:500:2', values(g.calls))

    def test_a_default_orders_place(self):
        lua, g = self.session()
        lua.execute("down(0,false,'ProtectPosition');frame(0);for x=1,9 do frame(x*20) end;up()")
        self.assertEqual(values(g.calls)[-1], 'param:L500:default:1:L77@180,0,10')

    MARKER = '''shown={};cleared=0;SENT=0;DONE=0;TAKEN=1
      local set=env.SetOrderParam
      env.SetOrderParam=function(...) SENT=SENT+1;return set(...) end
      DGATE={order_drag_arm=function() return 1,'-' end,order_drag=function(ship,number,at,x,y,z)
        if not ship then cleared=cleared+1;shown[#shown+1]='-';return 0,0 end
        shown[#shown+1]=ship..':'..number..':'..at..':'..x..','..y..','..z;return TAKEN,0 end}
      D=X4LAN_UI_REPLAY_CORE.order_drag({env=env,C=C,menus=function() return {MAP} end,log=log,natives=natives,gate=DGATE,params=function() return SENT,DONE end})
      D.wrap()'''

    def test_the_marker_follows_the_mouse_here_and_one_place_is_sent(self):
        lua, g = self.session()
        lua.execute(self.MARKER + '''
          down(1);frame(0);frame(0);for x=1,80 do frame(x*10) end;n=#calls;frames_shown=#shown;up();after=#shown
          for i=1,10 do frame() end;flying=#shown
          DONE=1;frame();frame();once=cleared;for i=1,10 do frame() end''')
        self.assertEqual((g.n, values(g.calls)), (0, ['param:L500:1:1:L77@800,0,10']))      # nothing on the way
        shown = values(g.shown)
        self.assertGreaterEqual(g.frames_shown, 75)                                         # every frame
        self.assertEqual(shown[g.frames_shown - 1], '500:1:77:800,0,10')
        self.assertEqual(g.flying, g.after)                                                 # held there while it is on its way
        self.assertEqual(g.once, 0)                                                         # ...and a moment after it arrived
        self.assertEqual((g.cleared, shown[-1]), (1, '-'))
        self.assertIn('UI_ORDER_DRAG_ARMED marker=own', values(g.logs))

    def test_the_marker_goes_back_to_x4_whenever_the_drag_ends_otherwise(self):
        for end in ('for i=1,100 do frame() end', 'MAP.cleanup()', 'down(2);frame(900);frame(950)'):      # never applied (2 s); closed; the next drag
            lua, g = self.session()
            lua.execute(self.MARKER + ';down(1);frame(0);for x=1,20 do frame(x*20) end;up();frame();before=cleared;' + end)
            self.assertEqual((g.before, g.cleared), (0, 1), end)
        for change in ('QUEUES[500]=nil', "QUEUES[500]={'Attack','MoveWait'}"):              # the ship or the order gone: nothing held
            lua, g = self.session()
            lua.execute(self.MARKER + ';down(1);frame(0);for x=1,20 do frame(x*20) end;' + change + ';for x=21,30 do frame(x*20) end;up()')
            self.assertEqual((g.cleared, values(g.calls)), (1, []), change)
        lua, g = self.session()                                                             # closed in the middle: the last place, then X4's
        lua.execute(self.MARKER + ';down(1);frame(0);for x=1,20 do frame(x*20) end;MAP.cleanup()')
        self.assertEqual((values(g.calls), g.cleared), (['param:L500:1:1:L77@400,0,10', 'CLEANUP'], 1))
        lua, g = self.session()                                                             # a click: never drawn, nothing to take back
        lua.execute(self.MARKER + ';down(1);frame(0);frame(2);up();frame()')
        self.assertEqual((values(g.shown), g.cleared), ([], 0))

    def test_a_marker_x4_does_not_draw_goes_out_on_the_way_as_before(self):
        lua, g = self.session()
        lua.execute(self.MARKER + ';TAKEN=0;down(1);frame(0);for x=1,40 do frame(x*20) end;n=#calls;up()')
        self.assertGreaterEqual(g.n, 4)
        self.assertEqual(g.cleared, 0)
        # the line bent: the order is made at once, drawn when the queue has it, its place sent at the end
        lua, g = self.session()
        lua.execute(self.MARKER + ''';down(2,true);frame(0);frame(20);made=#calls;early=#shown
          QUEUES[500]={'MoveWait','MoveWait','Attack','MoveWait'};for x=2,30 do frame(x*20) end;n=#calls;up()''')
        self.assertEqual((g.made, g.early, g.n), (4, 0, 4))
        self.assertEqual(values(g.calls)[-1], 'param:L500:2:1:L77@600,0,10')
        self.assertTrue(values(g.shown)[-1].startswith('500:2:77:600'))
        # moved while the new order was still on its way, then held still: the place it has is sent
        lua, g = self.session()
        lua.execute(self.MARKER + ''';down(2,true);frame(0);frame(20);frame(300);QUEUES[500]={'MoveWait','MoveWait','Attack','MoveWait'};for i=1,9 do frame() end;up()''')
        self.assertEqual(values(g.calls)[-1], 'param:L500:2:1:L77@300,0,10')

    def test_the_session_counts_its_own_parameters(self):
        lua, g = client()
        lua.execute('''gate.ui_replay_queue_seen=function() return 0 end;gate.ui_replay_queue_index=function(slot,ctl,idx) return idx end
          S=new_session({mask=4+128,own_slot=2});env.SetOrderParam(make_id('100'),1,1,nil,true);sent=S.params_sent
          hex=pushed[1][2] or pushed[1][3];DUE={[50]='2:69:'..pushed[1][2]..';1:69:'..pushed[1][2]};S.apply(50)''')
        self.assertEqual((g.sent, lua.eval('S.params_applied')), (1, 1))         # another player's is none of this client's

    def test_a_position_defence_asks_once_and_a_price_slider_rests_first(self):
        lua, g = self.session()
        lua.execute("MAP.leftdown={time=NOW,position={0,0}};MAP.intersectordrag={component=500,group=1,isclick=true};for x=1,20 do frame(x*20) end;n=#calls;up()")
        self.assertEqual((g.n, values(g.calls)), (0, ['DEFENCE']))
        lua, g = self.session()
        lua.execute("for v=1,20 do MAP.slidercellStorageWarePriceOverride('st','ore',true,v);frame() end;n=#calls;for i=1,12 do frame() end")
        self.assertEqual((g.n, values(g.calls)), (0, ['price:st:ore:true:20']))
        lua.execute("MAP.slidercellStorageWarePriceOverride('st','ice',false,7);MAP.cleanup()")
        self.assertEqual(values(g.calls)[1:], ['price:st:ice:false:7', 'CLEANUP'])

    def test_an_error_of_the_stock_frame_goes_on_and_the_drag_with_it(self):
        lua, g = self.session()
        lua.execute("down(1);frame(0);frame(20);FAIL=true;OK,WHY=pcall(frame,40);FAIL=nil;held=MAP.orderdrag~=nil;for x=3,9 do frame(x*20) end;up()")
        self.assertFalse(g.OK)
        self.assertIn('stock failed', str(g.WHY))
        self.assertTrue(g.held)
        self.assertEqual(values(g.calls)[-1], 'param:L500:1:1:L77@180,0,10')

    def test_the_order_is_found_again_in_a_changed_queue(self):
        lua, g = self.session()
        follow = lua.eval('function(old,new,i) local function list(s) local t={};for w in s:gmatch("%S+") do t[#t+1]=w end return t end return X4LAN_UI_REPLAY_CORE.drag_follow(list(old),list(new),i) end')
        for old, new, index, want in (('m m m', 'm m m', 2, 2), ('m m m', 'm m', 1, None), ('m m m', 'm m', 3, 2), ('m a m', 'a m', 3, 2), ('m a m', 'm', 2, None),
                                      ('m a', 'm a x', 2, 2), ('m a', 'f m a', 2, 3), ('m a', 'm x', 2, None), ('m', '', 1, None), ('m m', 'm m m', 2, 2)):
            self.assertEqual(follow(old, new, index), want, (old, new, index))

    def test_every_slot_with_the_queue_family_and_x4s_own_without_the_exports(self):
        for slot in (1, 2, 3, 8):
            lua, g = client()
            lua.execute('''K=X4LAN_UI_REPLAY_CORE;function make(natives)
              return K.session({gate=gate,C=C,env=env,log=log,mask=4+128,slot_ships=function() return {} end,own_slot=%d,menus=function() return {} end,drag_natives=natives}) end
              A=make({});K.drag_natives=function() return nil,'restricted' end;B=make(nil)''' % slot)
            self.assertTrue(lua.eval('A.order_drag~=nil and B.order_drag==nil'))
            self.assertIn('UI_ORDER_DRAG_OFF why=restricted', values(g.logs))

    @unittest.skipUnless((ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_detailmonitor/menu_map.lua').is_file(), 'x4-re stock UI scripts not at hand')
    def test_the_stock_drag_is_the_one_taken_over(self):
        """Read against X4's map: the drag's record is used by its frame, its mouse button and its cleanup only, and the orders
        it can drag are the ones listed here."""
        text = (ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_detailmonitor/menu_map.lua').read_text(encoding='utf-8', errors='replace')
        functions = re.findall(r'^function menu\.(\w+)\((?:.*?)^end', text, re.S | re.M)
        bodies = {m.group(1): m.group(0) for m in re.finditer(r'^function menu\.(\w+)\(.*?^end', text, re.S | re.M)}
        self.assertEqual({n for n, b in bodies.items() if 'menu.orderdrag' in b}, {'onUpdate', 'onRenderTargetMouseDown', 'onRenderTargetMouseUp', 'cleanup'})
        self.assertEqual({n for n, b in bodies.items() if 'menu.intersectordrag' in b}, {'onUpdate', 'onRenderTargetMouseDown', 'onRenderTargetMouseUp', 'cleanup'})
        block = re.search(r'orderDragSupport = \{(.*?)\n\t\},', text, re.S).group(1)
        lua, g = client()
        self.assertEqual({k: int(v) for k, v in re.findall(r'\["(\w+)"\]\s*= (\d+)', block)}, dict(lua.eval('X4LAN_UI_REPLAY_CORE.DRAG_PARAM').items()))


class WireTests(unittest.TestCase):
    SECTION = '01640001' + '01020100'

    def test_python_reference(self):
        blob = ref.encode({'ui': self.SECTION})
        self.assertEqual(blob, '4d01' + '55' + '08' + self.SECTION)
        self.assertEqual(ref.decode(blob), {'ui': self.SECTION})
        stock = '05' + '01' + '0201' + '00' * 38 + '00'
        both = ref.encode({'stock': stock, 'ui': self.SECTION})
        self.assertEqual(ref.decode(both), {'stock': stock, 'ui': self.SECTION})
        self.assertTrue(both.startswith('4d0153'))     # ascending kinds: stock before ui
        with self.assertRaises(ref.Refused):
            ref.encode({'ui': '02' + self.SECTION[2:]})
        with self.assertRaises(ref.Refused):
            ref.decode('4d01' + '55' + '08' + '02' + self.SECTION[2:])

    def test_lua_mirror(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(MUX)
        K = lua.globals().X4LAN_INPUT_MUX_CORE
        self.assertEqual(K.encode(lua.table(ui=self.SECTION)), ref.encode({'ui': self.SECTION}))
        self.assertEqual(K.decode(ref.encode({'ui': self.SECTION})).ui, self.SECTION)
        result = K.decode('4d01' + '55' + '08' + '02' + self.SECTION[2:])
        self.assertEqual(result, (None, 'ui_version'))
        self.assertEqual(list(K.PRIORITY.values()), list(ref.PRIORITY))
        self.assertEqual(list(K.SECTIONS.values()), list(ref.SECTIONS))
        # The stock record keeps its room: the ui section gets what is left, and waits when nothing is.
        lua.execute('''
          M=X4LAN_INPUT_MUX_CORE.mux(function() end)
          budget=nil
          M.register('stock','stock',{proposal=function() return '05'..string.rep('00',228) end})
          M.register('ui','ui',{proposal=function(tick,b) budget=b;return nil end})
          blob=M.proposal(1)
        ''')
        self.assertEqual(lua.globals().budget, 2*(240-2-2-229-2))

    def test_native_header_knows_the_kind(self):
        text = module(ROOT/'src/native/engine/determinism/physics/hit_claims.h')
        self.assertIn('#define INPUT_KIND_UI 0x55u', text)
        self.assertIn(code('out->ui=b+at;out->ui_len=length'), code(text))


def stock_config(**override):
    base = dict(native_gate_world_identities='true', native_gate_agent_rng='true', native_gate_ship_rng='true',
                native_gate_bullet_rng='true', native_gate_nav_rng='true', native_gate_serial_pathing='true', native_gate_render_rng_split='true',
                native_gate_pilot_inputs='true', native_gate_pilot_suppress_local='true', native_gate_pilot_slots="{'a','b'}",
                native_gate_pilot_source="'wire'", native_gate_pilot_stock='true', native_gate_pilot_stock_slots="'all'",
                native_gate_pilot_capture_source="{'stock','stock'}", native_gate_pilot_device='{false,false}',
                native_gate_pilot_present='true', native_gate_runtime_ids='true', native_gate_snapshot_sha='"'+'a'*64+'"')
    base.update(override)
    return '\n'.join(f'X4LAN_CONFIG.{k} = {v}' for k, v in base.items() if v is not None) + '\n'


def failures(text):
    return [f['rule'] for f in options.ui_replay_rules(text, set(re.findall(r'X4LAN_CONFIG\.(native_gate_\w+)\s*=\s*true\b', text)))]


class SlotLibraryTests(unittest.TestCase):
    """A start's blueprints and research for a slot with a faction of its own (S.slot_library): inside the slot's scope,
    X4's own calls. Mocked gate and exports: the order of the calls and the row, not the game."""

    def session(self, library=True):
        lua, g = client()
        lua.execute('''
          calls={}
          gate.mpp_scope=function(k) calls[#calls+1]='scope:'..k;return NO_SCOPE and 0 or 1 end
          gate.mpp_unscope=function(k) calls[#calls+1]='unscope:'..k;return 1 end
          gate.ui_replay_bypass=function(on) calls[#calls+1]='bypass:'..on end
          gate.research_list=function(k) return 'research_x,research_y',3 end
          C.LearnBlueprint=function(w) if BAD then error('boom') end;calls[#calls+1]='blueprint:'..w end
          C.AddResearch=function(w) calls[#calls+1]='research:'..w end
          function library_session(library)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,mpp=true,library=library})
          end
          KIT={blueprints={'module_a','module_b'},research={'research_x'}}
        ''')
        lua.execute('S=library_session(%s)' % ('true' if library else 'nil'))
        return lua, g

    def test_the_wares_are_given_inside_the_slots_scope(self):
        lua, g = self.session()
        self.assertEqual(lua.eval("S.slot_library(70,2,'window',KIT)"), 'given')
        self.assertEqual(values(g.calls), ['scope:2', 'bypass:1', 'blueprint:module_a', 'blueprint:module_b', 'research:research_x', 'bypass:0', 'unscope:2'])
        self.assertEqual(values(g.logs)[-1], 'KIT_LIBRARY tick=70 slot=2 why=window blueprints=2 research=1 given now=blueprints:3 research:2')

    def test_a_joiner_is_given_them_without_the_news(self):
        lua, g = self.session()
        lua.execute("gate.library_quiet=function(on) calls[#calls+1]='quiet:'..on;return on,'sites=2/2 blueprints=2 research=1 why=-' end")
        self.assertEqual(lua.eval("S.slot_library(70,2,'window',KIT)"), 'given')
        self.assertNotIn('quiet:1', values(g.calls))
        lua.execute('calls={}')
        self.assertEqual(lua.eval("S.slot_library(71,2,'join',KIT)"), 'given')
        self.assertEqual(values(g.calls), ['scope:2', 'bypass:1', 'quiet:1', 'blueprint:module_a', 'blueprint:module_b', 'research:research_x', 'quiet:0', 'bypass:0',
                                           'unscope:2'])
        self.assertTrue(values(g.logs)[-1].endswith(' research:2 quiet sites=2/2 blueprints=2 research=1 why=-'))
        lua.execute('calls={};BAD=true')   # an error half way leaves nothing quiet behind
        self.assertIn('boom', lua.eval("S.slot_library(72,2,'join',KIT)"))
        self.assertEqual(values(g.calls), ['scope:2', 'bypass:1', 'quiet:1', 'quiet:0', 'bypass:0', 'unscope:2'])

    def test_without_the_scope_or_the_library_nothing_is_given(self):
        lua, g = self.session()
        g.NO_SCOPE = True
        self.assertEqual(lua.eval("S.slot_library(70,2,'window',KIT)"), 'no_scope')
        self.assertEqual(values(g.calls), ['scope:2'])
        lua, g = self.session(library=False)                         # a session without a library per faction: player 1's is not touched
        self.assertEqual(lua.eval("S.slot_library(70,2,'handover',KIT)"), 'no_library_per_faction')
        self.assertEqual(values(g.calls), [])

    def test_an_error_closes_the_scope_and_is_named(self):
        lua, g = self.session()
        g.BAD = True
        self.assertTrue(lua.eval("S.slot_library(70,2,'window',KIT)").startswith('error:'))
        self.assertEqual(values(g.calls)[-2:], ['bypass:0', 'unscope:2'])


class EndTalkTests(unittest.TestCase):
    """A save that must be made ends the open conversation (S.end_talk): X4's own cancel in its owner's scope, on every client
    alike. Mocked gate and global: the order of the calls and the answer, not the game."""

    def session(self, status, own=2, answer='true'):
        lua, g = client()
        lua.execute(f'''
          calls={{}}
          gate.mpp_scope=function(k) calls[#calls+1]='scope:'..k;return 1 end
          gate.mpp_unscope=function(k) calls[#calls+1]='unscope:'..k;return 1 end
          gate.ui_replay_bypass=function(on) calls[#calls+1]='bypass:'..on end
          gate.conversation_owner_status=function() return '{status}' end
          env.CancelConversation=function(...) assert(select('#',...)==0);calls[#calls+1]='cancel';return {answer} end
          S=X4LAN_UI_REPLAY_CORE.session({{gate=gate,C=C,env=env,log=log,mask=7,own_slot={own},conv_slots=true,mpp=true,
            slot_ships=function() return {{}} end}})
          slot,taken,mine=S.end_talk()''')
        return (g.slot, g.taken, g.mine), values(g.calls)

    def test_the_owners_conversation_ends_in_its_scope(self):
        cancel = ['bypass:1', 'cancel', 'bypass:0']
        self.assertEqual(self.session('armed=1 owner=2 since=7 manager=5.1 '), ((2, True, True), ['scope:2'] + cancel + ['unscope:2']))
        self.assertEqual(self.session('armed=1 owner=2 since=7 manager=5.1 ', own=1)[0], (2, True, False))
        self.assertEqual(self.session('armed=1 owner=1 since=7 manager=5.1 ', own=1), ((1, True, True), cancel))
        self.assertEqual(self.session('armed=1 owner=0 since=0 manager=3.1 ', own=1), ((1, True, True), cancel))   # nobody's: player 1's

    def test_no_conversation_calls_nothing_and_one_x4_keeps_open_is_said(self):
        self.assertEqual(self.session('armed=1 owner=0 since=0 manager=1.0 '), ((None, None, None), []))
        self.assertEqual(self.session('armed=1 owner=2 since=7 manager=5.1 ', answer='false')[0], (2, False, True))
        self.assertEqual(self.session('armed=1 owner=2 since=7 manager=5.1 ', answer="error('gone')")[0], (2, False, True))


class SlotKnownTests(unittest.TestCase):
    """The owner's 19 Dec report (joiner, own companies): the research menu did not open. X4's menu lists a research only
    when it is a known researchable; with native_gate_research_known slot 2's company reads its own list, which nothing
    filled (measured: player 1's menu 22 techs, player 2's 0, X4's view error 'number of rows is 0'). S.slot_known adds the
    researchables X4's player knows (read outside the scope) inside slot k's scope. Mocked gate and exports."""

    def session(self, known='on', library=True):
        lua, g = client()
        lua.execute('''
          calls={}
          NO_SCOPE=false
          SCOPED=false
          gate.research_status=function() return 'research=armed why=- sites=10 private=0 known=%s open=0' end
          gate.mpp_scope=function(k) calls[#calls+1]='scope:'..k;if NO_SCOPE then return 0 end;SCOPED=true;return 1 end
          gate.mpp_unscope=function(k) calls[#calls+1]='unscope:'..k;SCOPED=false;return 1 end
          gate.ui_replay_bypass=function(on) calls[#calls+1]='bypass:'..on end
          WARES={'research_c','research_a','research_b'}
          KEEP={}
          C.GetNumWares=function(tags,research,owner,exclusion) calls[#calls+1]='wares:'..exclusion;return #WARES end
          C.GetWares=function(out,n,tags,research,owner,exclusion)
            for i,w in ipairs(WARES) do local s=ffi.new('char[?]',#w+1,w);KEEP[#KEEP+1]=s;out[i-1]=s end
            return #WARES
          end
          PLAYER1={research_a=true,research_c=true};SLOT2={research_c=true}
          env.IsKnownItem=function(library,ware) assert(library=='researchables');return (SCOPED and SLOT2 or PLAYER1)[ware]==true end
          env.AddKnownItem=function(library,ware)
            assert(SCOPED,'added outside the scope');calls[#calls+1]='known:'..library..':'..ware;SLOT2[ware]=true
          end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,mpp=true,library=%s})
        ''' % (known, 'true' if library else 'nil'))
        return lua, g

    def test_x4s_players_researchables_go_to_the_slots_own_list(self):
        lua, g = self.session()
        self.assertEqual(lua.eval("S.slot_known(70,2,'window')"), 'given')
        self.assertEqual(values(g.calls), ['wares:hidden', 'scope:2', 'bypass:1', 'known:researchables:research_a', 'bypass:0', 'unscope:2'])
        self.assertTrue(lua.eval("SLOT2.research_a and SLOT2.research_c and not SLOT2.research_b"))
        self.assertEqual(values(g.logs)[-1], 'KIT_KNOWN tick=70 slot=2 why=window researchables=2 earned_kept=0 added=1 given')
        self.assertEqual(lua.eval("S.slot_known(80,2,'handover')"), 'given')   # nothing missing: nothing added again
        self.assertEqual(values(g.logs)[-1], 'KIT_KNOWN tick=80 slot=2 why=handover researchables=2 earned_kept=0 added=0 given')

    def test_what_player_1_earned_is_not_copied_and_a_world_research_is(self):
        """The owner, 19 Dec: research comes when it is usually unlocked. X4's player's list holds player 1's own (its
        headquarters' embassy research, its claimed Timelines ship): not slot 2's. A research the game unhides for X4's
        player that nobody earns (the Xenon crisis) is every company's. The kit's own research is known to the slot."""
        lua, g = self.session()
        lua.execute("WARES={'research_a','research_diplomacy_network','research_ship_ter_m_corvette_01','research_xenon_crisis_01','research_warp_hq_01'};"
                    "PLAYER1={research_a=true,research_diplomacy_network=true,research_ship_ter_m_corvette_01=true,research_xenon_crisis_01=true};SLOT2={}")
        self.assertEqual(lua.eval("S.slot_known(70,2,'window',{'research_warp_hq_01'})"), 'given')
        known = [c for c in values(g.calls) if c.startswith('known:')]
        self.assertEqual(known, ['known:researchables:research_a', 'known:researchables:research_warp_hq_01',
                                 'known:researchables:research_xenon_crisis_01'])
        self.assertEqual(values(g.logs)[-1], 'KIT_KNOWN tick=70 slot=2 why=window researchables=3 earned_kept=2 added=3 given')
        for ware in ('research_diplomacy_network', 'research_ship_ter_m_corvette_01', 'research_equipment_xenon',
                     'research_ship_gen_m_corvette_02', 'research_warp_hq_01', 'research_warp_hq_02'):
            self.assertTrue(lua.eval("S.EARNED_RESEARCH['%s']" % ware), ware)
        for ware in ('research_xenon_crisis_01', 'research_xenon_crisis_02', 'research_a', 'research_mod_engine_mk1',
                     'research_seta', 'research_seta_pre'):   # a new game's list (634655 discover start's save)
            self.assertFalse(lua.eval("S.EARNED_RESEARCH['%s']" % ware), ware)

    def test_the_sync_is_quiet_until_the_game_unhides_one(self):
        lua, g = self.session()
        self.assertEqual(lua.eval("S.slot_known(70,2,'window')"), 'given')
        n = len(values(g.logs))
        self.assertEqual(lua.eval("S.slot_known(670,2,'sync')"), 'given')          # nothing new: no row
        self.assertEqual(len(values(g.logs)), n)
        lua.execute("WARES={'research_c','research_a','research_b'};PLAYER1.research_b=true")
        self.assertEqual(lua.eval("S.slot_known(1270,2,'sync')"), 'given')
        self.assertEqual(values(g.logs)[-1], 'KIT_KNOWN tick=1270 slot=2 why=sync researchables=3 earned_kept=0 added=1 given')
        g.NO_SCOPE = True                                                       # a slot not in the game (yet): quiet
        n = len(values(g.logs))
        self.assertEqual(lua.eval("S.slot_known(1870,3,'sync')"), 'no_scope')
        self.assertEqual(len(values(g.logs)), n)

    def test_without_the_switch_or_the_library_nothing_happens(self):
        lua, g = self.session(known='off')
        self.assertEqual(lua.eval("S.slot_known(70,2,'window')"), 'off')
        self.assertEqual(values(g.calls), [])
        lua, g = self.session(library=False)
        self.assertEqual(lua.eval("S.slot_known(70,2,'window')"), 'no_library_per_faction')
        self.assertEqual(values(g.calls), [])

    def test_without_the_scope_nothing_is_added(self):
        lua, g = self.session()
        g.NO_SCOPE = True
        self.assertEqual(lua.eval("S.slot_known(70,2,'window')"), 'no_scope')
        self.assertFalse(any(c.startswith('known:') for c in values(g.calls)))
        self.assertTrue(lua.eval("SLOT2.research_c and not SLOT2.research_a"))

    def test_an_error_closes_the_scope_and_is_named(self):
        lua, g = self.session()
        lua.execute("env.AddKnownItem=function() error('boom') end")
        self.assertTrue(lua.eval("S.slot_known(70,2,'window')").startswith('error:'))
        self.assertEqual(values(g.calls)[-2:], ['bypass:0', 'unscope:2'])


class PlotSignalTests(unittest.TestCase):
    """The two signals to the session's story MD (S.plot_debug, S.plot_ready): outside any scope, with the bypass.
    Mocked gate and exports."""

    def test_the_galaxy_is_signalled_with_the_code(self):
        lua, g = client()
        lua.execute('''
          calls={}
          gate.ui_replay_bypass=function(on) calls[#calls+1]='bypass:'..on end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
            galaxy=function() return 77 end})
          S.stock.SignalObject=function(o,name,code) calls[#calls+1]='signal:'..o..':'..name..':'..code end
        ''')
        self.assertEqual(lua.eval('S.plot_ready(140,1)'), 'signalled')
        self.assertEqual(lua.eval('S.plot_debug(600,101)'), 'signalled')
        self.assertEqual(values(g.calls), ['bypass:1', 'signal:77:x4lan_plot_ready:1', 'bypass:0',
                                           'bypass:1', 'signal:77:x4lan_plot_debug:101', 'bypass:0'])
        self.assertEqual(values(g.logs)[-2:], ['PLOT_READY tick=140 code=1 signalled', 'PLOT_DEBUG tick=600 code=101 signalled'])


class EscortPresentTests(unittest.TestCase):
    """The ships that protect this client's own player's ship drawn in the player's colour on this client only
    (S.escort; native_gate_escort_present, presentation/render/escort_present.h): the list on the player's entity, the ships of it
    that exist, handed to the gate when it changes; the map's two colour functions give them the player's colour.
    Mocked gate and exports: the calls and the rows, not the game."""

    def session(self, slot=2):
        lua, g = client()
        lua.execute(f'''
          calls={{}}
          LIST={{'5005','5006','4004'}}
          gate.escort_present_set=function(text) calls[#calls+1]='set:'..text;return 1 end
          env.GetNPCBlackboard=function(entity,key) calls[#calls+1]='bb:'..tostring(entity)..':'..key;return LIST end
          env.IsValidComponent=function(c) return c~='4004' end
          env.ConvertStringTo64Bit=function(s) return s end
          local white,green,azure={{r=255,g=255,b=255}},{{r=77,g=255,b=77}},{{r=0,g=149,b=255}}
          MAP={{name='MapMenu',holomapcolor={{playercolor=green}},
            getContainerNameAndColors=function(c) return 'name '..tostring(c),white,azure,'font' end,
            getObjectColor=function(c) return white end}}
          env.Menus={{MAP}}
          S=X4LAN_UI_REPLAY_CORE.session({{gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {{}} end,own_slot={slot},
            escort={{first=100,every=15,player=function() return 'P{slot}' end}}}})
        ''')
        return lua, g

    def test_the_protectors_that_exist_go_to_the_gate_and_take_the_maps_player_colour(self):
        lua, g = self.session()
        lua.execute('S.escort(99) S.escort(101)')   # before the first tick and between two: nothing asked
        self.assertEqual(values(g.calls), [])
        lua.execute('S.escort(100)')
        self.assertEqual(values(g.calls), ['bb:P2:$X4LAN_Escorts', 'set:5005,5006'])   # the gone ship left out
        self.assertEqual(values(g.logs)[-1], 'ESCORT_PRESENT_SET tick=100 slot=2 ships=5005,5006 set=1')
        # the map: its list row and info colour are the player's for a protector, X4's for anything else; the other
        # values of the list function are kept
        name, colour, background, font = lua.eval("MAP.getContainerNameAndColors('5005')")
        self.assertEqual((name, colour.g, background.b, font), ('name 5005', 255, 255, 'font'))
        self.assertEqual(colour.r, 77)
        self.assertEqual(lua.eval("MAP.getContainerNameAndColors('7007')")[1].r, 255)
        self.assertEqual(lua.eval("MAP.getObjectColor('5006').r"), 77)
        self.assertEqual(lua.eval("MAP.getObjectColor('7007').r"), 255)
        # the same list: no new call to the gate; a changed one replaces it; an empty one clears it
        lua.execute('S.escort(115)')
        self.assertEqual(values(g.calls)[-1], 'bb:P2:$X4LAN_Escorts')
        lua.execute("LIST={'5006'} S.escort(130) LIST={} S.escort(145)")
        self.assertEqual([c for c in values(g.calls) if c.startswith('set:')], ['set:5005,5006', 'set:5006', 'set:'])
        self.assertEqual(lua.eval("MAP.getObjectColor('5006').r"), 255)
        self.assertEqual(values(g.logs)[-1], 'ESCORT_PRESENT_SET tick=145 slot=2 ships=- set=1')
        lua.execute('S.escort(160)')   # wrapped once
        self.assertEqual(lua.eval("MAP.x4lan_escort_wrapped"), True)

    def test_slot_1_and_slot_3_ask_their_own_player(self):
        for slot in (1, 3):
            lua, g = self.session(slot)
            lua.execute('S.escort(100)')
            self.assertEqual(values(g.calls), [f'bb:P{slot}:$X4LAN_Escorts', 'set:5005,5006'], slot)
            self.assertEqual(values(g.logs)[-1], f'ESCORT_PRESENT_SET tick=100 slot={slot} ships=5005,5006 set=1')

    def test_a_refused_set_is_asked_again(self):
        lua, g = self.session()
        lua.execute("gate.escort_present_set=function(text) calls[#calls+1]='refused:'..text;return 0 end S.escort(100) S.escort(115)")
        self.assertEqual([c for c in values(g.calls) if c.startswith('refused:')], ['refused:5005,5006'] * 2)
        self.assertEqual(lua.eval("MAP.getObjectColor('5005').r"), 255)   # nothing taken: X4's colour


class PlayerColoursTests(unittest.TestCase):
    """Every other player in its own colour on this client (S.player_colours and K.player_colour_*; native_gate_player_colours,
    players/player_colours.h): the players' palette (colours X4 does not use) and its fleet tints, the chunk the gate
    runs in the target system's own Lua (run here under LuaJIT on a stand-in of its config), the set of every other slot's
    objects and fleets, the map's two colour functions. Mocked gate and exports: the calls and the rows, not the game."""

    COLOR = ''
    PALETTE = [(190, 245, 0), (165, 85, 235), (255, 60, 135), (90, 235, 170), (195, 170, 255), (0, 160, 120), (95, 100, 255), (200, 40, 110),
               (190, 110, 40), (135, 135, 180), (185, 185, 130), (235, 110, 215)]   # the last four for /color only
    # X4 9.00's own colours on the HUD, radar and map (libraries/colors.xml): own property and the player green, friend
    # and neutral azure, cyan, hostile and enemy red, mission amber, orange, guidance yellow, the factions' magentas, white
    X4 = [(0, 255, 0), (77, 255, 77), (153, 255, 153), (204, 255, 204), (77, 181, 255), (0, 149, 255), (153, 213, 255), (0, 249, 255),
          (0, 175, 179), (255, 0, 0), (255, 77, 77), (255, 153, 153), (255, 191, 0), (255, 229, 153), (255, 139, 0), (255, 185, 102),
          (255, 255, 0), (179, 179, 0), (255, 255, 153), (255, 0, 255), (255, 77, 255), (255, 153, 255), (179, 0, 179), (255, 255, 255)]

    def rgb(self, lua, expression):
        return tuple(lua.eval(f'{expression}.{x}') for x in 'rgb')

    @staticmethod
    def oklab(rgb):
        def lin(c):
            c /= 255
            return c / 12.92 if c <= 0.04045 else ((c + 0.055) / 1.055) ** 2.4
        r, g, b = (lin(c) for c in rgb)
        l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b) ** (1 / 3)
        m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b) ** (1 / 3)
        s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b) ** (1 / 3)
        return (0.2104542553 * l + 0.7936177850 * m - 0.0040720468 * s, 1.9779984951 * l - 2.4285922050 * m + 0.4505937099 * s,
                0.0259040371 * l + 0.7827717662 * m - 0.8086757660 * s)

    def test_the_palette_and_its_tints(self):
        lua, g = client()
        lua.execute('LIST=X4LAN_UI_REPLAY_CORE.player_colour_list()')
        self.assertEqual([self.rgb(lua, f'LIST[{c}]') for c in range(1, 13)], self.PALETTE)
        # a fleet: 30 % of the way to white
        self.assertEqual(self.rgb(lua, 'LIST[13]'), (210, 248, 77))
        self.assertEqual(self.rgb(lua, 'LIST[14]'), (192, 136, 241))
        hexes = lua.eval('X4LAN_UI_REPLAY_CORE.player_colour_hex(LIST)').split(',')
        self.assertEqual((hexes[:3], len(hexes)), (['bef500', 'a555eb', 'ff3c87'], 24))
        # another palette may be given; a missing colour refuses
        lua.execute("L2=X4LAN_UI_REPLAY_CORE.player_colour_list({{r=1,g=2,b=3},{r=4,g=5,b=6},{r=7,g=8,b=9},{r=1,g=1,b=1},"
                    "{r=2,g=2,b=2},{r=3,g=3,b=3},{r=4,g=4,b=4},{r=5,g=5,b=5},{r=6,g=6,b=6},{r=7,g=7,b=7},{r=8,g=8,b=8},{r=9,g=9,b=9}})")
        self.assertEqual((lua.eval('L2[1].b'), lua.eval('L2[2].r'), lua.eval('L2[13].r')), (3, 4, 77))
        self.assertEqual(lua.eval("X4LAN_UI_REPLAY_CORE.player_colour_list({{r=1,g=2,b=3}})"), (None, 'no colour 2'))

    def test_the_palette_is_none_of_x4s_colours_and_its_colours_are_apart(self):
        import itertools
        import math

        def hue(p):
            return math.degrees(math.atan2(p[2], p[1])) % 360
        for c in self.PALETTE:
            p = self.oklab(c)
            for x in self.X4:
                q = self.oklab(x)
                self.assertGreaterEqual(math.dist(p, q), 0.08, (c, x))
                if c in self.PALETTE[:8] and math.hypot(q[1], q[2]) >= 0.05:   # the slots' own: a hue X4 leaves empty
                    gap = abs(hue(p) - hue(q))
                    self.assertGreaterEqual(min(gap, 360 - gap), 14, (c, x))
            self.assertGreaterEqual(p[0], 0.55, c)   # light enough on dark space
        for a, b in itertools.combinations(self.PALETTE, 2):
            self.assertGreaterEqual(math.dist(self.oklab(a), self.oklab(b)), 0.115, (a, b))
        # a fleet's tint is no other player's colour
        for a, b in itertools.permutations(self.PALETTE, 2):
            tint = tuple(int(v + (255 - v) * 0.3 + 0.5) for v in a)
            self.assertGreaterEqual(math.dist(self.oklab(tint), self.oklab(b)), 0.075, (a, b))

    def test_the_chat_names_take_the_same_palette(self):
        core = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        chat = (DEV / 'native_gate_chat.lua').read_text(encoding='utf-8')
        entry = re.compile(r"\{name='(\w+)',r=(\d+),g=(\d+),b=(\d+)\}")
        ours = [(n, (int(r), int(g), int(b))) for n, r, g, b in entry.findall(core.split('K.PLAYER_PALETTE={', 1)[1].split('}}', 1)[0] + '}')]
        theirs = [(n, (int(r), int(g), int(b))) for n, r, g, b in entry.findall(chat.split('M.SLOT_COLORS=', 1)[1].split('}}', 1)[0] + '}')]
        self.assertEqual([c for _, c in ours], self.PALETTE)
        self.assertEqual(theirs, ours)
        self.assertIn('X4LAN_UI_REPLAY_CORE.PLAYER_PALETTE', chat.split('M.SLOT_COLORS=', 1)[1].splitlines()[0])

    def test_the_boxes_chunk_moves_each_box_to_this_frames_projection(self):
        lua, g = client()
        lua.execute("""
          CHUNK=X4LAN_UI_REPLAY_CORE.hud_boxes_chunk()
          ATTR={}SETS=0
          local function el(name) local e={name=name} ATTR[e]={} return e end
          local box,icon,gone,off=el('box'),el('icon'),el('gone'),el('off')
          local rect,corners=el('rect'),{}
          -- the step put them here (screen units); this frame's projections are elsewhere
          ATTR[box]['position.x']=100 ATTR[box]['position.y']=50
          ATTR[icon]['position.x']=-10 ATTR[icon]['position.y']=0
          ATTR[gone]['position.x']=1 ATTR[off]['position.x']=2
          PROJ={[1]={130,46,true,40,30},[2]={nil,nil,false},[3]={0,0,true,10,10},[4]={0,0,false}}
          ICON={[2]={-4,0,true},[4]={-960,30,false}}
          TS={ipairs=ipairs,pairs=pairs,tostring=tostring,type=type,
            config={maxRectangleScreenSize=500,rectangleSizeCorrection=2,
              targetBracketElements={{element='ul',positionid='upperleft',xDir=-1,yDir=1},{element='lr',positionid='lowerright',xDir=1,yDir=-1}}},
            GetUIElementRectangleScreenPosition=function(pos,min,max) local p=PROJ[pos] return p[1],p[2],0.5,p[3],p[4],p[5] end,
            GetUIElementScreenPosition=function(pos,a,b) local p=ICON[pos] return p[1],p[2],0.5,p[3] end,
            getAttribute=function(e,k) return ATTR[e][k] end,
            setAttribute=function(e,k,v) ATTR[e][k]=v SETS=SETS+1 end,
            getElement=function(name,parent) assert(parent==rect) corners[name]=corners[name] or el(name) return corners[name] end,
            X4LAN_BOX_PRIVATE={reservationSize=16,useWorldSpacePositions=false,targetElements={
              {connected=true,posID=1,onScreen=true,targetSystem=box,rectangleNormalElement=rect,minRectangleSize=20,connectionName='x'},
              {connected=true,posID=2,onScreen=true,targetSystem=icon},                       -- an icon: GetUIElementScreenPosition
              {connected=false,posID=3,onScreen=true,targetSystem=gone,rectangleNormalElement=rect},   -- not connected: left alone
              {connected=true,posID=4,onScreen=true,targetSystem=off,rectangleNormalElement=rect,minRectangleSize=20,connectionName=''}}}}  -- went off screen: to the edge
          local f=assert(loadstring(CHUNK,'=x4lan_hud_boxes'))
          setfenv(f,TS) f()
          local r={TS.X4LAN_BOXES()} N,SUM,MAX,ELEMENT,EX,EY=r[1],r[2],r[3],r[10] and r[10].name,r[11],r[12]
          BOX={ATTR[box]['position.x'],ATTR[box]['position.y']}
          ICONP={ATTR[icon]['position.x'],ATTR[icon]['position.y']}
          UL={ATTR[corners.ul]['position.x'],ATTR[corners.ul]['position.y']}
          LR={ATTR[corners.lr]['position.x'],ATTR[corners.lr]['position.y']}
          KEPT={ATTR[gone]['position.x'],ATTR[off]['position.x']}
        """)
        self.assertEqual(lua.eval('TS.X4LAN_HBOX'), 1)                       # the gate's marker
        self.assertEqual(lua.eval('N'), 3)                                    # the box, the icon and the one that left the screen
        self.assertEqual(tuple(lua.eval('BOX')[i] for i in (1, 2)), (130, 46))   # the box on this frame's projection
        self.assertEqual(tuple(lua.eval('ICONP')[i] for i in (1, 2)), (-4, 0))
        self.assertEqual(tuple(lua.eval('UL')[i] for i in (1, 2)), (-21, 16))   # corners: this frame's size (40+2, 30+2)/2
        self.assertEqual(tuple(lua.eval('LR')[i] for i in (1, 2)), (21, -16))
        self.assertEqual(tuple(lua.eval('KEPT')[i] for i in (1, 2)), (1, -960))   # not connected: the step's; off screen: on the edge
        self.assertAlmostEqual(lua.eval("SUM"), (30 * 30 + 4 * 4) ** 0.5 + 6.0)
        self.assertAlmostEqual(lua.eval('MAX'), (30 * 30 + 4 * 4) ** 0.5)
        self.assertEqual((lua.eval('ELEMENT'), lua.eval('EX'), lua.eval('EY')), ('box', 130, 46))   # for the gate's measurement
        # the biggest box's screen jitter: its per-frame motion 10 then 20 (the frame before set the start)
        lua.execute("""
          PROJ[1]={140,46,true,40,30} local a={TS.X4LAN_BOXES()} J1={a[4],a[5],a[6]}
          PROJ[1]={160,46,true,40,30} local b={TS.X4LAN_BOXES()} J2={b[4],b[5],b[6]}
        """)
        self.assertEqual(tuple(lua.eval('J1')[i] for i in (1, 2, 3)), (0, 0, 0))     # one motion seen: no change yet
        self.assertEqual(tuple(lua.eval('J2')[i] for i in (1, 2, 3)), (1, 100, 10))  # 20 after 10: a jitter of 10
        # the target elements by object (a measurement of icons that pop): got, lost, and got back soon after
        lua.execute("""
          local list=TS.X4LAN_BOX_PRIVATE.targetElements
          list[1].componentID=1001 list[2].componentID=1002 list[3].componentID=1003
          local a={TS.X4LAN_BOXES()} L1={a[7],a[8],a[9]}
          list[2].connected=false local b={TS.X4LAN_BOXES()} L2={b[7],b[8],b[9]}
          list[2].connected=true local c={TS.X4LAN_BOXES()} L3={c[7],c[8],c[9]}
          local d={TS.X4LAN_BOXES()} L4={d[7],d[8],d[9]}
        """)
        self.assertEqual(tuple(lua.eval('L1')[i] for i in (1, 2, 3)), (2, 0, 0))   # 1001 and 1002 (1003 is not connected)
        self.assertEqual(tuple(lua.eval('L2')[i] for i in (1, 2, 3)), (0, 1, 0))   # 1002 lost its element
        self.assertEqual(tuple(lua.eval('L3')[i] for i in (1, 2, 3)), (1, 0, 1))   # and got it back a call later: a pop
        self.assertEqual(tuple(lua.eval('L4')[i] for i in (1, 2, 3)), (0, 0, 0))
        # the worldspace (VR) mode: nothing
        lua.execute("TS.X4LAN_BOX_PRIVATE.useWorldSpacePositions=true SETS=0 N2=TS.X4LAN_BOXES()")
        self.assertEqual((lua.eval('N2'), lua.eval('SETS')), (0, 0))

    # The flight marker's world (10 Dec): X4's update writes its place once a step (whole units); the chunk's frames between.
    MARKER = """
          function marker_env(mode,with,rows)
            local ATTR,marker={},{}
            ATTR[marker]={['position.x']=5,['position.y']=6}
            local ts={ipairs=ipairs,pairs=pairs,tostring=tostring,type=type,config={},
              GetUIElementRectangleScreenPosition=function() end,GetUIElementScreenPosition=function() end,
              getAttribute=function(e,k) return ATTR[e][k] end,setAttribute=function(e,k,v) ATTR[e][k]=v end,
              getElement=function() end,
              X4LAN_BOX_PRIVATE={reservationSize=16,useWorldSpacePositions=false,targetElements={},
                velocityIndicator={active=true,onscreen=true,element=marker,size=32,size_offscreen=24}}}
            local W={x=120.4,y=-30.6,on=true,rows={}}
            if with then
              ts.pcall=pcall
              ts.require=function(name) assert(name=='ffi') return {C={GetVelocityScreenPosition=function(a,b)
                W.asked={a,b} return {onscreen=W.on,speed=50,screenx=W.x,screeny=W.y} end}} end
              ts.DebugError=function(s) W.rows[#W.rows+1]=s end
            end
            local f=assert(loadstring(X4LAN_UI_REPLAY_CORE.hud_boxes_chunk(mode,rows),'=x4lan_hud_boxes')) setfenv(f,ts) f()
            -- X4's update in a step: its place (whole units) for the step's answer, then the step's frame
            function W.step(x,y) W.x,W.y=x,y ATTR[marker]['position.x']=math.floor(x+0.5) ATTR[marker]['position.y']=math.floor(y+0.5) return W.frame() end
            function W.frame() ts.X4LAN_BOXES() return ATTR[marker]['position.x'],ATTR[marker]['position.y'] end
            W.ts=ts
            return W
          end
    """

    def test_the_boxes_chunk_moves_the_flight_marker_where_pcall_and_require_exist(self):
        lua, g = client()
        lua.execute(self.MARKER + """
          local a,b=marker_env('step',false) WITHOUT={a.frame()}
          b=marker_env('step',true) WITH={b.frame()} ASKED=b.asked
        """)
        self.assertEqual(tuple(lua.eval('WITHOUT')[i] for i in (1, 2)), (5, 6))          # no pcall/require: X4's place stays
        self.assertEqual(tuple(lua.eval('WITH')[i] for i in (1, 2)), (120.25, -30.75))   # 'step': this frame's answer (1/4 units)
        self.assertEqual(tuple(lua.eval('ASKED')[i] for i in (1, 2)), (32, 36.0))       # the stock call's sizes

    def test_the_flight_marker_leads_along_its_last_step_motion_between_steps(self):
        lua, g = client()
        lua.execute(self.MARKER + """
          W=marker_env(nil,true) OUT={}
          local function put(x,y) OUT[#OUT+1]=x..','..y end
          -- the answer moves 20 units right a step; four frames a step (the step's own and three between)
          for k=0,3 do put(W.step(100+20*k,0)) for j=1,3 do put(W.frame()) end end
          M=W.ts.X4LAN_BOX_MARK
        """)
        out = [tuple(float(v) for v in s.split(',')) for s in lua.eval('OUT').values()]
        self.assertEqual(out[0:4], [(100, 0)] * 4)                                    # the first step: nothing to carry on
        self.assertEqual(out[4:8], [(120, 0), (125, 0), (130, 0), (135, 0)])           # its motion, a quarter a frame
        self.assertEqual(out[8:12], [(140, 0), (145, 0), (150, 0), (155, 0)])          # lands on the next step's place
        self.assertEqual(out[12], (160, 0))
        self.assertEqual(lua.eval('M.n'), 4)
        # every drawn frame moved: no frame repeats the one before
        self.assertTrue(all(a != b for a, b in zip(out[4:], out[5:])))

    def test_the_flight_marker_lead_is_bounded_and_snaps_at_a_jump(self):
        lua, g = client()
        lua.execute(self.MARKER + """
          W=marker_env('lead',true) OUT={}
          local function put(x,y) OUT[#OUT+1]=x..','..y end
          put(W.step(0,0)) put(W.frame()) put(W.step(10,0)) for j=1,6 do put(W.frame()) end   -- a late step: at most one step's worth
          put(W.step(400,0)) put(W.frame()) put(W.frame())                                    -- a view change: no lead
          W.on=false put(W.frame())                                                          -- off screen between two steps: left as it is
        """)
        out = [tuple(float(v) for v in s.split(',')) for s in lua.eval('OUT').values()]
        self.assertEqual(max(x for x, _ in out[2:9]), 20)
        self.assertEqual(out[8], (20, 0))
        self.assertEqual(out[9:12], [(400, 0)] * 3)
        self.assertEqual(out[12], (400, 0))

    def test_the_flight_marker_glides_from_where_it_was_drawn(self):
        lua, g = client()
        lua.execute(self.MARKER + """
          W=marker_env('glide',true) OUT={}
          local function put(x,y) OUT[#OUT+1]=x..','..y end
          for k=0,2 do put(W.step(100,20*k)) for j=1,3 do put(W.frame()) end end
        """)
        out = [tuple(float(v) for v in s.split(',')) for s in lua.eval('OUT').values()]
        self.assertEqual(out[4:8], [(100, 5), (100, 10), (100, 15), (100, 20)])       # one step behind, no jump
        self.assertEqual(out[8:12], [(100, 25), (100, 30), (100, 35), (100, 40)])

    def test_the_flight_marker_rows_and_modes(self):
        lua, g = client()
        lua.execute(self.MARKER + """
          W=marker_env('lead',true,3)
          W.step(100,0) W.frame() W.step(120,0) W.frame() W.step(150,0)
          ROWS=W.rows
          OFF=marker_env(false,true) OFFAT={OFF.frame()}
          MODES={X4LAN_UI_REPLAY_CORE.hud_marker_mode(nil),X4LAN_UI_REPLAY_CORE.hud_marker_mode(false),
                 X4LAN_UI_REPLAY_CORE.hud_marker_mode('glide'),tostring(X4LAN_UI_REPLAY_CORE.hud_marker_mode('fast'))}
          SIZES={#X4LAN_UI_REPLAY_CORE.hud_boxes_chunk('glide',99999),#X4LAN_UI_REPLAY_CORE.hud_boxes_chunk()}
        """)
        rows = list(lua.eval('ROWS').values())
        self.assertEqual(len(rows), 3)                                                # the first N frames only
        self.assertTrue(rows[0].startswith('[X4LAN] VELOCITY_MARK f=1 new=1 i=0 '))
        self.assertTrue(rows[1].endswith(' err=-'))                                   # a frame between two steps
        self.assertIn(' new=1 ', rows[2])
        self.assertTrue(rows[2].endswith(' err=20,0'))                                # the step's place against the drawn one
        self.assertEqual(tuple(lua.eval('OFFAT')[i] for i in (1, 2)), (5, 6))          # false: X4's place
        self.assertEqual(tuple(lua.eval('MODES')[i] for i in (1, 2, 3, 4)), ('lead', 'off', 'glide', 'nil'))
        self.assertTrue(all(n < 8192 for n in lua.eval('SIZES').values()))           # the gate's HBOX_CHUNK_MAX

    def test_the_boxes_chunk_moves_what_hangs_on_the_target_with_its_box(self):
        lua, g = client()
        lua.execute("""
          ATTR={}
          local function el(x,y) local e={} ATTR[e]={['position.x']=x,['position.y']=y} return e end
          BOX,EDGE,AIM,RING,WAY,DECOY=el(100,50),el(900,0),el(112,58),el(100,50),el(50,25),el(7,7)
          NORMAL,SOFT,MISSION={ul=el(-21,16)},{ul=el(-25,20)},{ul=el(-21,16)}   -- the target's bracket 4 further out (its animation)
          ON={[1]=true}
          TS={ipairs=ipairs,pairs=pairs,tostring=tostring,type=type,
            config={maxRectangleScreenSize=500,rectangleSizeCorrection=2,targetBracketElements={{element='ul',positionid='upperleft',xDir=-1,yDir=1}}},
            GetUIElementRectangleScreenPosition=function() return 200,100,0.5,true,44,34 end,
            GetUIElementScreenPosition=function(pos) return 880,30,0.5,ON[pos] or false end,
            getAttribute=function(e,k) return ATTR[e][k] end,
            setAttribute=function(e,k,v) ATTR[e][k]=v end,
            getElement=function(name,parent) return parent[name] end,
            X4LAN_BOX_PRIVATE={reservationSize=16,useWorldSpacePositions=false,aimTargetElementActive=true,aimTargetElementMode='inrange',
              aimElement=AIM,missileLocksEnabled=true,missileLock={{state='locking',targetElement=RING,lockElement=WAY},
                {state='locked',targetElement=DECOY,lockElement=DECOY},{state='inactive',targetElement=el(100,50),lockElement=el(0,0)}},
              targetElements={
                {connected=true,posID=1,onScreen=true,softtarget=true,targetSystem=BOX,rectangleNormalElement=NORMAL,rectangleTargetElement=SOFT,
                 rectangleMissionElement=MISSION,minRectangleSize=20,connectionName='x'},
                {connected=true,posID=2,onScreen=false,targetSystem=EDGE}}}}
          local f=assert(loadstring(X4LAN_UI_REPLAY_CORE.hud_boxes_chunk(),'=x4lan_hud_boxes'))
          setfenv(f,TS) f() N=TS.X4LAN_BOXES()
          AT=function(e) return ATTR[e]['position.x']..','..ATTR[e]['position.y'] end
        """)
        at = lambda name: lua.eval(f'AT({name})')
        self.assertEqual(lua.eval('N'), 2)
        self.assertEqual(at('BOX'), '200,100')
        self.assertEqual(at('AIM'), '212,108')                    # the lead marker keeps its place beside the box
        self.assertEqual(at('RING'), '200,100')                   # the missile lock's ring on the target
        self.assertEqual(at('WAY'), '100,50')                     # and the one half way there
        self.assertEqual(at('DECOY'), '7,7')                      # a lock on a countermeasure: the step's
        self.assertEqual((at('NORMAL.ul'), at('MISSION.ul')), ('-23,18', '-23,18'))
        self.assertEqual(at('SOFT.ul'), '-27,22')                 # the target's bracket keeps its animation's distance
        self.assertEqual(at('EDGE'), '880,30')                    # off screen: along the edge
        # it comes on screen between two steps: onto its projection in this frame (the step's own update changes its mode)
        lua.execute("ON[2]=true ATTR[EDGE]['position.x']=1 TS.X4LAN_BOXES()")
        self.assertEqual(at('EDGE'), '880,30')

    def test_the_boxes_chunk_lays_out_the_hull_bar_and_icons_with_this_frames_box(self):
        lua, g = client()
        lua.execute("""
          ATTR={}SETS=0
          local function el(x,y) local e={} ATTR[e]={['position.x']=x,['position.y']=y} return e end
          -- the step's box: 40 x 30 (+2): corners at -21,16; its bar above the corner (16 + 3) as wide as the box (42 + 2: 0.44),
          -- its icons from the corner
          BOX,BAR,ICON,CROWN,EXTRA,HIDDEN=el(100,50),el(1,19),el(-19,24),el(-19,30),el(-9,24),el(-9,24)
          ATTR[BAR]['scale.x']=0.44
          NORMAL={ul=el(-21,16),lr=el(21,-16)}
          SIZE={50,36}
          TS={ipairs=ipairs,pairs=pairs,tostring=tostring,type=type,
            config={maxRectangleScreenSize=500,rectangleSizeCorrection=2,
              targetBracketElements={{element='ul',positionid='upperleft',xDir=-1,yDir=1},{element='lr',positionid='lowerright',xDir=1,yDir=-1}}},
            GetUIElementRectangleScreenPosition=function() return 200,100,0.5,true,SIZE[1],SIZE[2] end,
            GetUIElementScreenPosition=function() return 200,100,0.5,true end,
            getAttribute=function(e,k) return ATTR[e][k] end,
            setAttribute=function(e,k,v) ATTR[e][k]=v SETS=SETS+1 end,
            getElement=function(name,parent) return parent[name] end,
            X4LAN_BOX_PRIVATE={reservationSize=16,useWorldSpacePositions=false,targetElements={
              {connected=true,posID=1,onScreen=true,targetSystem=BOX,rectangleNormalElement=NORMAL,minRectangleSize=20,connectionName='x',
               hullShieldElement=BAR,iconActive=true,mainTextureElement=ICON,commanderIconElement=CROWN,
               additionalIcons={{active=true,modelElement=EXTRA},{active=false,modelElement=HIDDEN}}}}}}
          local f=assert(loadstring(X4LAN_UI_REPLAY_CORE.hud_boxes_chunk(),'=x4lan_hud_boxes'))
          setfenv(f,TS) f() N=TS.X4LAN_BOXES()
          AT=function(e) return ATTR[e]['position.x']..','..ATTR[e]['position.y'] end
        """)
        at = lambda name: lua.eval(f'AT({name})')
        self.assertEqual(lua.eval('N'), 1)
        self.assertEqual(at('NORMAL.ul'), '-26,19')                        # this frame's box: 50 x 36 (+2)
        self.assertEqual(at('BAR'), '1,22')                                # the bar: the corner's height, its centre kept
        self.assertAlmostEqual(lua.eval("ATTR[BAR]['scale.x']"), 0.54)    # and the box's width (52 + 2)
        self.assertEqual((at('ICON'), at('CROWN'), at('EXTRA')), ('-24,27', '-24,33', '-14,27'))   # the icons with the corner
        self.assertEqual(at('HIDDEN'), '-9,24')                            # an additional icon that is not shown
        # the next frame at the same size (a whole object's box always is): nothing but the element itself
        lua.execute("SETS=0 TS.X4LAN_BOXES()")
        self.assertEqual(lua.eval('SETS'), 6)                              # position x/y of the element and of two corners
        self.assertEqual(at('BAR'), '1,22')

    def test_the_chunk_gives_the_target_system_an_entry_per_code(self):
        lua, g = client()
        lua.execute(self.COLOR + """
          LIST=X4LAN_UI_REPLAY_CORE.player_colour_list()
          CHUNK=X4LAN_UI_REPLAY_CORE.player_colour_chunk(LIST)
          -- the target system's environment: its config.relationColor as targetsystem.lua builds it (index = status + 1)
          local function c(r,g,b,glow) return {r=r,g=g,b=b,a=100,glow=glow} end
          local green,dark=c(0,255,0,0.5),c(0,64,0,0.5)
          TS={config={relationColor={}},pairs=pairs,math=math}
          for i=1,7 do TS.config.relationColor[i]={element={normal=c(77,181,255,0.5),obstructed=c(0,60,85,0.5)},text={normal=c(77,181,255,0.5),obstructed=c(77,181,255,0.5)}} end
          TS.config.relationColor[6]={element={normal=green,obstructed=dark},text={normal=green,obstructed=green}}
          local f=assert(loadstring(CHUNK,'=x4lan_player_colours'))
          setfenv(f,TS)
          f()
        """)
        rc = 'TS.config.relationColor'
        self.assertEqual(lua.eval('TS.X4LAN_PCOLOUR'), 24)   # the gate's marker
        self.assertEqual(lua.eval(f'#{rc}'), 31)             # statuses 0..6 stock, 7..30 the codes
        self.assertLess(lua.eval('#CHUNK'), 8192)            # PCOL_CHUNK_MAX, its NUL included
        # code 2 (status 8): player 2's violet; X4's alpha and glow; obstructed as much darker as X4's own (64/255)
        self.assertEqual(tuple(lua.eval(f'{rc}[9].element.normal.{x}') for x in ('r', 'g', 'b', 'a', 'glow')), (165, 85, 235, 100, 0.5))
        self.assertEqual(self.rgb(lua, f'{rc}[9].element.obstructed'), (41, 21, 59))
        self.assertEqual(self.rgb(lua, f'{rc}[9].text.normal'), (165, 85, 235))
        self.assertEqual(self.rgb(lua, f'{rc}[9].text.obstructed'), (165, 85, 235))
        # code 1 is status 7 (index 8); rose's fleet is code 15, status 21 (index 22)
        self.assertEqual(self.rgb(lua, f'{rc}[8].element.normal'), (190, 245, 0))
        self.assertEqual(self.rgb(lua, f'{rc}[22].element.normal'), self.rgb(lua, 'LIST[15]'))
        # X4's own entries are untouched, and the copies are copies (the player's own green stays)
        self.assertEqual(self.rgb(lua, f'{rc}[6].element.normal'), (0, 255, 0))
        self.assertEqual(lua.eval(f'{rc}[3].element.normal.r'), 77)

    def session(self, slot=2, slots=3):
        lua, g = client()
        lua.execute(self.COLOR + f"""
          calls={{}}
          OBJECTS={{[1]={{'1001','1101'}},[2]={{'2001'}},[3]={{'3001','3101'}}}}
          FLEET={{[1]={{'1201','3001'}},[2]={{'2201'}},[3]={{}}}}
          gate.player_colours_set=function(text) calls[#calls+1]='set:'..text;return SET_ANSWER or 1 end
          env.ConvertStringTo64Bit=function(s) return s end
          local green,azure={{r=77,g=255,b=77,a=90,glow=0.05}},{{r=0,g=149,b=255}}
          MAP={{name='MapMenu',holomapcolor={{playercolor=green}},
            getContainerNameAndColors=function(c) return 'name '..tostring(c),green,azure,'font' end,
            getObjectColor=function(c) return green end}}
          env.Menus={{MAP}}
          S=X4LAN_UI_REPLAY_CORE.session({{gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {{}} end,own_slot={slot},slots={slots},
            colours={{first=100,every=15,list=X4LAN_UI_REPLAY_CORE.player_colour_list(),
              objects=function(k) calls[#calls+1]='objects:'..k;return OBJECTS[k] end,
              fleet=function(k) calls[#calls+1]='fleet:'..k;return FLEET[k] end}}}})
        """)
        return lua, g

    def sets(self, g):
        return [c for c in values(g.calls) if c.startswith('set:')]

    def test_every_other_slots_objects_and_fleet_go_to_the_gate(self):
        lua, g = self.session()
        lua.execute('S.player_colours(99) S.player_colours(101)')   # before the first tick and between two: nothing asked
        self.assertEqual(values(g.calls), [])
        lua.execute('S.player_colours(100)')
        # slot 2's client: slots 1 and 3 with their codes, then their fleets (12 + slot); its own slot never; a fleet ship
        # that is another player's own ship keeps that player's colour
        self.assertEqual(values(g.calls), ['objects:2', 'objects:1', 'objects:3', 'fleet:1', 'fleet:3', 'set:1001:1,1101:1,3001:3,3101:3,1201:13'])
        self.assertEqual(values(g.logs)[-1], 'PLAYER_COLOURS_SET tick=100 slot=2 objects=5 codes=1=2,3=2,13=1 set=1 ids=1001:1,1101:1,3001:3,3101:3,1201:13')
        # the map: its list row and info colour in the code's colour (X4's alpha and glow of its player colour), X4's for anything else
        name, colour, background, font = lua.eval("MAP.getContainerNameAndColors('3001')")
        self.assertEqual((name, colour.r, colour.g, colour.b, colour.a, colour.glow, background.b, font), ('name 3001', 255, 60, 135, 90, 0.05, 255, 'font'))
        self.assertEqual(lua.eval("MAP.getContainerNameAndColors('2001')")[1].r, 77)   # this client's own: X4's
        self.assertEqual(self.rgb(lua, "MAP.getObjectColor('1201')"), (210, 248, 77))   # slot 1's fleet: lime's tint
        self.assertEqual(self.rgb(lua, "MAP.getObjectColor('1001')"), (190, 245, 0))
        self.assertEqual(lua.eval("MAP.getObjectColor('7007').r"), 77)
        # the same set: no new call to the gate; a changed one replaces it; an empty one clears it
        lua.execute('S.player_colours(115)')
        self.assertEqual(self.sets(g), ['set:1001:1,1101:1,3001:3,3101:3,1201:13'])
        lua.execute("OBJECTS[3]={} FLEET[1]={} S.player_colours(130)")
        self.assertEqual(self.sets(g)[-1], 'set:1001:1,1101:1')
        self.assertEqual(lua.eval("MAP.getObjectColor('3001').r"), 77)
        lua.execute("OBJECTS[1]={} S.player_colours(145)")
        self.assertEqual(self.sets(g)[-1], 'set:')
        self.assertEqual(values(g.logs)[-1], 'PLAYER_COLOURS_SET tick=145 slot=2 objects=0 codes=- set=1 ids=-')
        lua.execute('S.player_colours(160)')   # wrapped once
        self.assertEqual(lua.eval('MAP.x4lan_colours_wrapped'), True)

    def test_slot_1_and_slot_3_leave_out_their_own(self):
        lua, g = self.session(1)
        lua.execute('S.player_colours(100)')
        self.assertEqual(self.sets(g), ['set:2001:2,3001:3,3101:3,2201:14'])
        lua, g = self.session(3)
        lua.execute('S.player_colours(100)')
        self.assertEqual(self.sets(g), ['set:1001:1,1101:1,2001:2,1201:13,2201:14'])   # its own ship in player 1's fleet: X4's

    def test_a_colour_taken_in_the_chat_is_the_next_sets(self):
        lua, g = self.session()
        lua.execute('''COLOUR={1,2,3} P=X4LAN_UI_REPLAY_CORE
          S=P.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,own_slot=2,slots=3,
            colours={first=100,every=15,list=P.player_colour_list(),code=function(k) return COLOUR[k] end,
              objects=function(k) return OBJECTS[k] end,fleet=function(k) return FLEET[k] end}})
          S.player_colours(100) COLOUR={9,2,1} S.player_colours(115)''')
        self.assertEqual(self.sets(g), ['set:1001:1,1101:1,3001:3,3101:3,1201:13', 'set:1001:9,1101:9,3001:1,3101:1,1201:21'])
        self.assertEqual(self.rgb(lua, "MAP.getObjectColor('1001')"), (190, 110, 40))
        self.assertEqual(self.rgb(lua, "MAP.getObjectColor('1201')"), self.rgb(lua, 'P.player_colour_list()[21]'))
        lua.execute('COLOUR={13,2,nil} S.player_colours(130)')   # no colour of the twelve: the slot's own
        self.assertEqual(self.sets(g)[-1], 'set:1001:1,1101:1,3001:3,3101:3,1201:13')

    def test_a_refused_set_is_asked_again_and_bad_ids_are_left_out(self):
        lua, g = self.session()
        lua.execute("SET_ANSWER=0 S.player_colours(100) S.player_colours(115)")
        self.assertEqual(self.sets(g), ['set:1001:1,1101:1,3001:3,3101:3,1201:13'] * 2)
        self.assertEqual(lua.eval("MAP.getObjectColor('3001').r"), 77)   # nothing taken: X4's colour
        self.assertEqual(len([l for l in values(g.logs) if l.startswith('PLAYER_COLOURS_SET')]), 1)   # a refusal once
        lua.execute("SET_ANSWER=1 OBJECTS[1]={'0','x','1001'} FLEET[1]=nil FLEET[3]=nil OBJECTS[3]=nil S.player_colours(130)")
        self.assertEqual(self.sets(g)[-1], 'set:1001:1')

    def test_at_most_64_objects(self):
        lua, g = self.session()
        lua.execute("OBJECTS[1]={} for i=1,70 do OBJECTS[1][i]=tostring(5000+i) end S.player_colours(100)")
        self.assertEqual(len(self.sets(g)[-1][4:].split(',')), 64)


class UndockWatchTests(unittest.TestCase):
    """A slot 2..N's own playerUndocked (S.undock_watch; presentation/ui/undock_screen.h: X4 raises it for player 1's ship only):
    raised once, inside the client's presentation scope and outside the probe's mark, at the tick its own ship is no
    longer docked. Mocked exports: the calls and the row, not the game."""

    def session(self, own_slot=2, event=True):
        lua, g = client()
        lua.execute('''
          calls={};DOCKED=nil
          function make(own_slot,event)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,own_slot=own_slot,
              present=function(on) calls[#calls+1]='present:'..tostring(on);return true end,
              local_mark=function(on) calls[#calls+1]='mark:'..on end,
              own_docked=function() return DOCKED end,
              undocked_event=event and function() calls[#calls+1]='playerUndocked' end or nil})
          end
        ''')
        lua.execute('S=make(%d,%s)' % (own_slot, 'true' if event else 'false'))
        return lua, g

    def watch(self, lua, g, states):
        for tick, docked in states:
            g.DOCKED = docked
            lua.execute('S.undock_watch(%d)' % tick)

    def test_raised_once_when_the_own_ship_leaves_its_dock(self):
        lua, g = self.session()
        self.watch(lua, g, ((10, False), (11, True), (12, True), (13, False), (14, False), (15, None), (16, False)))
        calls = values(g.calls)
        self.assertEqual(calls.count('playerUndocked'), 1)
        at = calls.index('playerUndocked')
        self.assertEqual(calls[at - 2:at + 3], ['present:true', 'mark:0', 'playerUndocked', 'mark:1', 'present:false'])
        self.assertEqual(calls.count('present:true'), calls.count('present:false'))
        self.assertEqual([l for l in values(g.logs) if l.startswith('UI_REPLAY_UNDOCKED')], ['UI_REPLAY_UNDOCKED tick=13 slot=2 raised'])

    def test_slot_one_and_a_session_without_it_do_nothing(self):
        for own_slot, event in ((1, True), (2, False)):
            lua, g = self.session(own_slot, event)
            self.watch(lua, g, ((10, True), (11, False)))
            self.assertEqual(values(g.calls), [])



class HudWatchTests(unittest.TestCase):
    """A slot 2..N's own HUD told of its ship and weapons (S.hud_watch, K.hud_look; presentation/ui/hud_events.h). Mocked readers and
    gate: which event at which look, not X4's scripts."""

    def session(self, own_slot=2, extra=''):
        lua, g = client()
        lua.execute('''
          calls={};FLIGHT=true;ANSWER=1
          W={ship=700,slots=4,primary={},secondary={},turretslots=2,turrets={},group=1,group2=1,group1=1}
          M={GetPlayerOccupiedShipID=function() return W.ship end,GetNumWeaponSlots=function() return W.slots end,
            GetNumPrimaryWeapons=function() return #W.primary end,GetNumSecondaryWeapons=function() return #W.secondary end,
            GetNumTurretSlots=function() return W.turretslots end,GetNumTurrets=function() return #W.turrets end,
            GetActivePrimaryWeaponGroup=function() return W.group end,GetActiveSecondaryWeaponGroup=function() return W.group2 end,
            GetDefensibleActiveWeaponGroup=function(ship,primary) assert(ship=='one');return W.group1 end,
            GetWeaponDetails3=function(i,secondary) local n=(secondary and W.secondary or W.primary)[i];return {icon=n,usesAmmo=secondary,mode=0,maxclip=0} end,
            GetTurret=function(i) return {icon=W.turrets[i],usesAmmo=false} end}
          DECLARED=0
          function make(own_slot,look)
            gate.hud_event=function(kind) calls[#calls+1]='event:'..kind;return ANSWER end
            gate.hud_event_status=function() return 'why=ui' end
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,own_slot=own_slot,
              present=function(on) calls[#calls+1]='present:'..tostring(on);return PRESENT~=false end,
              local_mark=function(on) calls[#calls+1]='mark:'..on end,
              hud_weapons=look and {C=M,ffi={cdef=function() DECLARED=DECLARED+1;error('declared already') end,string=tostring},
                flight=function() return FLIGHT end,ship1=function() return 'one' end} or nil})
          end
          function look(tick) calls={};S.hud_watch(tick);local e={};for _,c in ipairs(calls) do if c:match('^event') then e[#e+1]=c end end;return table.concat(e,' ') end
        ''')
        lua.execute('S=make(%d,%s)' % (own_slot, 'false' if extra == 'off' else 'true'))
        return lua, g

    def rows(self, g):
        return [l for l in values(g.logs) if l.startswith('UI_HUD_EVENT')]

    def test_the_load_a_refit_groups_and_another_ship(self):
        for slot in (2, 3, 8):
            lua, g = self.session(slot)
            look = g.look
            self.assertEqual(look(10), 'event:2')                                     # the first look: the load, a join
            self.assertEqual(values(g.calls), ['present:true', 'mark:0', 'mark:1', 'present:false', 'event:2'])
            self.assertEqual([look(11), look(20)], ['', ''])                          # between two looks, and nothing new
            self.assertEqual(values(lua.eval('(function() calls={};S.hud_watch(25);return calls end)()')), [])
            lua.execute("W.primary={'beam','beam','pulse'}")
            self.assertEqual([look(30), look(40)], ['event:1', ''])                   # a refit
            lua.execute("W.primary={'beam','beam','plasma'}")
            self.assertEqual([look(50), look(60)], ['event:1', ''])                   # as many, another kind
            for change in ('W.group=4', 'W.group2=2', 'W.group1=3', "W.turrets={'flak'}", "W.secondary={'torpedo'}", 'W.primary={}'):
                lua.execute(change)
                self.assertEqual([look(70), look(80)], ['event:1', ''], change)
            lua.execute('W.ship=701')                                                 # a suit, a claimed ship, a respawn
            self.assertEqual([look(90), look(100)], ['event:2', ''])
            self.assertTrue(all(' slot=%d ' % slot in row for row in self.rows(g)))
            self.assertEqual(len(self.rows(g)), 10)
            self.assertEqual(g.DECLARED, len(values(lua.eval('X4LAN_UI_REPLAY_CORE.HUD_CDEF'))))   # once

    def test_another_ship_without_flight_control_never_takes_the_crosshair_down(self):
        lua, g = self.session()
        lua.execute('FLIGHT=false')
        self.assertEqual(g.look(10), 'event:1')
        lua.execute('W.ship=701')
        self.assertEqual(g.look(20), 'event:1')
        lua.execute('FLIGHT=true')
        self.assertEqual(g.look(30), '')

    def radar(self):
        """X4's HUD script with the radar on; RADAR is the one radar, made anew by what TAKES says."""
        lua, g = self.session()
        lua.execute('''
          RADAR='a1';TAKES=true;ON=true;GIVEN=true;local made=0;local tell=gate.hud_event
          gate.hud_event=function(kind) if kind==6 and TAKES then made=made+1;RADAR='b'..made end;return tell(kind) end
          gate.render_radar_status=function() return 'mode=rotate holomap='..RADAR..' focus=1' end
          M.IsHUDRadarActive=function() return ON end
          M.IsStoryFeatureUnlocked=function(name) assert(name=='x4ep1_gravidar');return GIVEN end
        ''')
        return lua, g, lambda: [l for l in values(g.logs) if l.startswith('UI_HUD_RADAR')]

    def test_each_new_ship_has_its_radar_made_anew(self):
        lua, g, rows = self.radar()
        lua.execute('FLIGHT=false')                                                   # the load: seated a step ago
        self.assertEqual([g.look(40), g.look(50), g.look(60)], ['event:1 event:6', '', ''])
        self.assertEqual(rows(), ['UI_HUD_RADAR tick=50 slot=2 ship=700 made_anew was=a1 is=b1 tries=1 why=ship'])
        lua.execute("W.primary={'beam'}")
        self.assertEqual([g.look(70), g.look(80)], ['event:1', ''])                   # a refit: the radar stays
        lua.execute('FLIGHT=true;W.ship=701')
        self.assertEqual([g.look(90), g.look(100), g.look(110)], ['event:2 event:6', '', ''])
        self.assertEqual(rows()[1:], ['UI_HUD_RADAR tick=100 slot=2 ship=701 made_anew was=b1 is=b2 tries=1 why=ship'])

    def test_the_radar_is_told_in_the_scope_and_outside_the_mark(self):
        lua, g, _ = self.radar()
        g.look(10)
        calls = values(g.calls)
        at = calls.index('event:6')
        self.assertEqual(calls[at - 2:at + 3], ['present:true', 'mark:0', 'event:6', 'mark:1', 'present:false'])

    def test_a_radar_that_stays_is_told_again_five_times_at_most(self):
        lua, g, rows = self.radar()
        lua.execute('TAKES=false')
        self.assertEqual([g.look(t) for t in range(10, 80, 10)], ['event:2 event:6'] + ['event:6'] * 4 + ['', ''])
        self.assertEqual(rows(), ['UI_HUD_RADAR tick=60 slot=2 ship=700 kept was=a1 is=a1 tries=5 why=ship'])

    def test_a_radar_that_went_to_another_cockpit_comes_back(self):
        lua, g, rows = self.radar()
        lua.execute('''
          IDS='0,51,2bc,9';FOUND=0
          gate.render_radar_status=function() FOUND=FOUND+(SHOWN==false and 0 or 10);return 'mode=rotate found='..FOUND..' holomap='..RADAR..' chain=1,2,3,4 ids='..IDS..' model_last=hung' end
        ''')                                                                          # 700 = 2bc
        self.assertEqual([g.look(t) for t in range(10, 60, 10)], ['event:2 event:6', '', '', '', ''])
        lua.execute("IDS='0,52,2bcd,9'")                                              # player 1 sits down in another ship: X4 hangs it there
        self.assertEqual([g.look(60), g.look(70)], ['', 'event:6'])                   # the second look in a row
        lua.execute("IDS='0,51,2bc,9'")
        self.assertEqual([g.look(t) for t in range(80, 120, 10)], [''] * 4)
        self.assertEqual(rows()[1:], ['UI_HUD_RADAR tick=80 slot=2 ship=700 made_anew was=b1 is=b2 tries=1 why=left'])
        lua.execute("IDS='0,51,2bc,77,4d2,9'")                                        # this player's ship docked in a carrier: at home
        self.assertEqual([g.look(t) for t in range(120, 160, 10)], [''] * 4)
        lua.execute("IDS='0,52,2bd,77,2bc,9'")                                        # player 1's ship docked in this player's carrier: away
        self.assertEqual([g.look(160), g.look(170)], ['', 'event:6'])
        lua.execute("IDS='0,51'")                                                     # no ship named: nothing to say
        self.assertEqual([g.look(t) for t in range(180, 220, 10)], [''] * 4)
        lua.execute("IDS='0,52,2bcd,9';SHOWN=false")                                  # no picture shows it: nothing to say
        self.assertEqual([g.look(t) for t in range(220, 260, 10)], [''] * 4)
        lua.execute('SHOWN=true;ON=false')                                            # off in X4's options: it stays off
        self.assertEqual([g.look(t) for t in range(260, 300, 10)], [''] * 4)

    def test_player_ones_radar_comes_back_without_the_scope(self):
        lua, g, rows = self.radar()
        lua.execute('''
          IDS='0,51,2bc,9';FOUND=0
          gate.render_radar_status=function() FOUND=FOUND+10;return 'mode=rotate found='..FOUND..' holomap='..RADAR..' ids='..IDS end
          function one(own) return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,own_slot=1,
            present=function() error('player 1 has no scope') end,local_mark=function(on) calls[#calls+1]='mark:'..on end,
            own_radar=own and {C=M,ffi={cdef=function() error('declared already') end}} or nil}) end
          S=one(true)
        ''')
        self.assertEqual([g.look(t) for t in range(10, 60, 10)], [''] * 5)            # the load, their own ships: X4 sees to those
        lua.execute("IDS='0,52,2bd,9'")                                               # a passenger teleported off and took it along
        self.assertEqual([g.look(60), g.look(70), g.look(75)], ['', 'event:6', ''])
        lua.execute("IDS='0,51,2bc,9'")
        self.assertEqual([g.look(80), g.look(90)], ['', ''])
        self.assertEqual(rows(), ['UI_HUD_RADAR tick=80 slot=1 ship=700 made_anew was=a1 is=b1 tries=1 why=left'])
        lua.execute("IDS='0,52,2bd,9'")
        for off in ('ON=false', 'ON=true;GIVEN=false', 'GIVEN=true;W.ship=0', 'W.ship=700;S=one(false)'):
            lua.execute(off)
            self.assertEqual([g.look(t) for t in range(100, 140, 10)], [''] * 4, off)

    def test_a_radar_that_never_comes_back_is_left_alone_until_the_next_ship(self):
        lua, g, rows = self.radar()
        lua.execute('''
          IDS='0,52,2bcd,9';FOUND=0
          gate.render_radar_status=function() FOUND=FOUND+10;return 'mode=rotate found='..FOUND..' holomap='..RADAR..' ids='..IDS end
        ''')
        said = ' '.join(g.look(t) for t in range(10, 600, 10))
        self.assertEqual(said.count('event:6'), 1 + 5)                                # the load's, and five for a radar that is away
        self.assertEqual(sum('why=left' in row for row in rows()), 5)
        lua.execute("W.ship=701;IDS='0,51,2bd,9'")
        self.assertEqual([g.look(t) for t in range(600, 640, 10)], ['event:2 event:6', '', '', ''])

    def test_a_player_without_the_radar_keeps_it_off(self):
        for off in ('ON=false', 'GIVEN=false'):
            lua, g, rows = self.radar()
            lua.execute(off)
            self.assertEqual([g.look(10), g.look(20)], ['event:2', ''], off)
            self.assertEqual(rows(), [], off)

    def test_no_ship_waits_and_a_refusal_is_told_again(self):
        lua, g = self.session()
        lua.execute('W.ship=0')
        self.assertEqual(g.look(10), '')
        lua.execute('W.ship=700;ANSWER=0')
        self.assertEqual([g.look(20), g.look(30)], ['event:2', 'event:2'])
        self.assertEqual(self.rows(g), ['UI_HUD_EVENT tick=20 slot=2 why=ship refused why=ui'])    # once
        lua.execute('ANSWER=1')
        self.assertEqual([g.look(40), g.look(50)], ['event:2', ''])

    def test_a_reader_x4_refuses_leaves_the_rest(self):
        lua, g = self.session()
        lua.execute("W.turrets=setmetatable({'a'},{__index=function() error('restricted') end})")
        lua.execute("W.primary={'beam'}")
        self.assertEqual(g.look(10), 'event:2')
        lua.execute("W.primary={'pulse'}")
        self.assertEqual(g.look(20), 'event:1')

    def test_client_one_no_scope_and_a_session_without_it_do_nothing(self):
        for slot, extra, present in ((1, '', True), (2, 'off', True), (2, '', False)):
            lua, g = self.session(slot, extra)
            g.PRESENT = present
            self.assertEqual(g.look(10), '')


class PostWatchTests(unittest.TestCase):
    """A slot 2..N at a secondary post of its ship (S.post_watch; players/on_foot/pilot_foot_slots.h): X4's docked menu opened on the
    tick its own post becomes a secondary one (gunner, engineering, ...), closed on the tick it leaves the post, both in the
    client's presentation scope outside the probe's mark; the pilot's post and no post are not secondary; slot 1 and a
    session without the read do nothing. Mocked exports: the calls and the rows, not the game."""

    def session(self, own_slot=2, read=True):
        lua, g = client()
        lua.execute('''
          calls={};POST=''
          env.OpenMenu=function(name,param,param2) calls[#calls+1]='open:'..name end
          DOCKED={name='DockedMenu',frame=true,close=function() calls[#calls+1]='close:DockedMenu' end}
          env.Menus={DOCKED}
          function make(own_slot,read)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,own_slot=own_slot,
              present=function(on) calls[#calls+1]='present:'..tostring(on);return true end,
              local_mark=function(on) calls[#calls+1]='mark:'..on end,
              own_post=read and function() return POST end or nil})
          end
        ''')
        lua.execute('S=make(%d,%s)' % (own_slot, 'true' if read else 'false'))
        return lua, g

    def watch(self, lua, g, states):
        for tick, post in states:
            g.POST = post
            lua.execute('S.post_watch(%d)' % tick)

    def test_opened_at_a_secondary_post_and_closed_when_it_leaves(self):
        lua, g = self.session()
        self.watch(lua, g, ((10, 'pilotcontrol'), (11, ''), (12, 'gunnercontrol'), (13, 'gunnercontrol'), (14, ''), (15, 'pilotcontrol'),
                            (16, 'engineeringcontrol')))
        calls = values(g.calls)
        self.assertEqual([c for c in calls if c.startswith(('open:', 'close:'))], ['open:DockedMenu', 'close:DockedMenu', 'open:DockedMenu'])
        at = calls.index('open:DockedMenu')
        self.assertEqual(calls[at - 2:at + 3], ['present:true', 'mark:0', 'open:DockedMenu', 'mark:1', 'present:false'])
        self.assertEqual(calls.count('present:true'), calls.count('present:false'))
        self.assertEqual([l for l in values(g.logs) if l.startswith('UI_REPLAY_POST')],
                         ['UI_REPLAY_POST tick=12 slot=2 post=gunnercontrol opened', 'UI_REPLAY_POST tick=14 slot=2 post= closed',
                          'UI_REPLAY_POST tick=16 slot=2 post=engineeringcontrol opened'])

    def test_slot_one_and_a_session_without_the_read_do_nothing(self):
        for own_slot, read in ((1, True), (2, False)):
            lua, g = self.session(own_slot, read)
            self.watch(lua, g, ((10, 'gunnercontrol'), (11, '')))
            self.assertEqual(values(g.calls), [])


class GetUpWatchTests(unittest.TestCase):
    """The dock menu of a slot 2..N that gets up (S.getup_watch): its own close, once per stand-up, in the client's presentation
    scope outside the probe's mark, so the helper's question is this player's and the close's event is captured; another
    slot's stand-up, slot 1, a shut menu: nothing. The menu's close here is stock's shape (helper.lua's close: the event,
    then the top level menu if the player's ship is not docked); player 1 flies throughout. Mocked: not the game."""

    def session(self, own_slot=2):
        lua, g = client()
        lua.execute('''
          calls={};SCOPE=false;MARK=1;PRESENT=true;WALKS={}
          gate.pilot_foot_walking=function(k) return WALKS[k] and 1 or 0 end
          -- the ship "the player" occupies: in the scope this slot's (none on foot), outside it player 1's, in flight
          function occupied() if not SCOPE then return 'p1' end if WALKS[OWN] then return nil end return 'own' end
          DOCK={name='DockedMenu',shown=true}
          function DOCK.close()
            calls[#calls+1]='close:'..(SCOPE and 'scope' or 'probe')..':'..MARK
            local ship=occupied()
            if ship=='p1' then calls[#calls+1]='open:TopLevelMenu' end
            DOCK.shown=nil
            if FAIL then error('no close') end
          end
          env.Menus={{name='MapMenu'},DOCK}
          function make(own_slot)
            OWN=own_slot
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,own_slot=own_slot,
              present=function(on) if on then if PRESENT then SCOPE=true end return PRESENT end SCOPE=false;return true end,
              local_mark=function(on) MARK=on end})
          end
        ''')
        lua.execute('S=make(%d)' % own_slot)
        return lua, g

    def rows(self, g):
        return [l for l in values(g.logs) if l.startswith('UI_REPLAY_GETUP')]

    def test_closed_once_per_stand_up_in_the_slots_own_scope(self):
        for slot in (2, 3, 8):
            lua, g = self.session(slot)
            lua.execute('for t=1,5 do S.getup_watch(t) end')
            self.assertEqual(values(g.calls), [])                       # seated
            lua.execute('WALKS[%d]=true;for t=6,20 do S.getup_watch(t) end' % slot)
            self.assertEqual(values(g.calls), ['close:scope:0'])        # no top level menu: its own player occupies no ship
            self.assertEqual(self.rows(g), ['UI_REPLAY_GETUP tick=6 slot=%d closed' % slot])
            self.assertEqual((g.SCOPE, g.MARK), (False, 1))
            lua.execute('DOCK.shown=true;for t=21,25 do S.getup_watch(t) end')
            self.assertEqual(len(values(g.calls)), 1)                   # walking on: a menu it opened on foot stays
            lua.execute('WALKS[%d]=nil;S.getup_watch(26);WALKS[%d]=true;S.getup_watch(27)' % (slot, slot))
            self.assertEqual(self.rows(g)[1:], ['UI_REPLAY_GETUP tick=27 slot=%d closed' % slot])

    def test_nothing_for_another_slot_slot_one_or_a_shut_menu(self):
        lua, g = self.session()
        lua.execute('WALKS[1]=true;WALKS[3]=true;S.getup_watch(1)')
        self.assertEqual(values(g.calls), [])
        lua, g = self.session(1)
        lua.execute('WALKS[1]=true;S.getup_watch(1)')
        self.assertEqual(values(g.calls), [])
        lua, g = self.session()
        lua.execute('DOCK.shown=nil;WALKS[2]=true;S.getup_watch(1)')
        self.assertEqual((values(g.calls), self.rows(g)), ([], []))

    def test_it_waits_for_the_scope_and_a_failed_close_puts_both_back(self):
        lua, g = self.session()
        lua.execute('PRESENT=false;WALKS[2]=true;S.getup_watch(1)')
        self.assertEqual(values(g.calls), [])
        lua.execute('PRESENT=true;FAIL=true;S.getup_watch(2);S.getup_watch(3)')
        self.assertEqual(values(g.calls), ['close:scope:0'])
        self.assertEqual((g.SCOPE, g.MARK), (False, 1))
        self.assertTrue(self.rows(g)[0].startswith('UI_REPLAY_GETUP tick=2 slot=2 error:'))


class SeatWatchTests(unittest.TestCase):
    """X4's menu of a seat for a slot 2..N (S.seat_watch): the dock menu in a docked ship, else the HUD's top level menu, opened
    once, 15 ticks after the ship its own player occupies changed, in the client's presentation scope outside the probe's
    mark; at the first reading only the dock menu; never on foot, at a secondary post, over a menu (the top level menu is
    none for the dock menu) or undocking; slot 1 and a session without the read do nothing. Mocked exports: the calls and
    the rows, not the game (what comes on the screen is a live question)."""

    def session(self, own_slot=2, read=True, banner=False):
        lua, g = client()
        lua.execute('''
          calls={};SHIP='100';DOCKED=false;POST=''
          env.OpenMenu=function(name,param,param2) calls[#calls+1]='open:'..name..':'..#param..':'..tostring(param2) end
          TOP={name='TopLevelMenu'};MAP={name='MapMenu'};DOCK={name='DockedMenu'};env.Menus={TOP,MAP,DOCK}
          env.Helper=env.Helper or {}
          function make(own_slot,read)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,own_slot=own_slot,
              present=function(on) calls[#calls+1]='present:'..tostring(on);return true end,
              local_mark=function(on) calls[#calls+1]='mark:'..on end,
              own_docked=function() return DOCKED end,own_post=function() return POST end,
              own_ship=read and function() if SHIP=='bad' then error('no read') end return SHIP end or nil,seat_banner=BANNER})
          end
        ''')
        lua.execute('BANNER=%s' % ('true' if banner else 'nil'))
        lua.execute('S=make(%d,%s)' % (own_slot, 'true' if read else 'false'))
        return lua, g

    def run_ticks(self, lua, g, first, last, ship):
        g.SHIP = ship
        for tick in range(first, last + 1):
            lua.execute('S.seat_watch(%d)' % tick)

    def opens(self, g):
        return [c for c in values(g.calls) if c.startswith('open:')]

    def rows(self, g):
        return [l for l in values(g.logs) if l.startswith('UI_REPLAY_SEAT')]

    def test_no_chair_banner_of_ours_by_default(self):
        """Owner 18 Dec (0.27.2 live): a player 2..N back at the captain's chair gets X4's own label and click, as
        player 1; the info line of ours never shows, whatever the pick, and the status row says seat_banner=0."""
        for slot in (2, 3, 8):
            lua, g = self.session(slot)
            lua.execute("""
              hints=0;gate.ui_compslot_seat_hint=function() return 1 end
              C.GetCurrentCrosshairMessage=function() return {messageID=0,obstructed=false} end
              env.GetActionInfo=function() return 'Sit',true,nil,nil,nil,nil,1 end
              C.ShowInfoLine=function(text,seconds) hints=hints+1 end
            """)
            self.run_ticks(lua, g, 1, 400, '0')        # walking, aimed at a valid own chair, no X4 label: the old trigger
            self.run_ticks(lua, g, 401, 440, '100')    # seated again
            self.run_ticks(lua, g, 441, 800, '0')      # up again
            self.assertEqual((g.hints, g.S.seat_banners), (0, 0))
            self.assertFalse([l for l in values(g.logs) if l.startswith('UI_SEAT_HINT')])

    def test_local_chair_hint_needs_a_fresh_valid_pick_and_no_visible_action(self):
        """Only behind the test switch native_gate_ui_seat_banner=true; a UI_SEAT_HINT row only, never on the screen (NO BANNERS)."""
        lua, g = self.session(banner=True)
        lua.execute("""
          shown=0;pick=1;msg=0;active=true;displayed=1
          gate.ui_compslot_seat_hint=function() return pick end
          C.GetCurrentCrosshairMessage=function() return {messageID=msg,obstructed=blocked} end
          env.GetActionInfo=function() return 'Sit',active,nil,nil,nil,nil,displayed end
          C.ShowInfoLine=function() shown=shown+1 end
        """)
        self.run_ticks(lua, g, 1, 120, '0')
        self.assertEqual(g.S.seat_banners, 1)
        lua.execute("pick=0;S.seat_watch(130);pick=1;msg=25;S.seat_watch(160)")
        lua.execute("displayed=0;MAP.shown=true;S.seat_watch(180);MAP.shown=false;blocked=true;S.seat_watch(200)")
        self.assertEqual(g.S.seat_banners, 1)
        lua.execute('blocked=false;S.seat_watch(220)')
        self.assertEqual(g.S.seat_banners, 2)
        self.assertEqual(g.shown, 0)
        self.assertEqual(self.opens(g), [])
        self.assertEqual(values(g.pushed), [])

    def test_the_hint_method_is_in_the_native_gate(self):
        """The test above stubs gate.ui_compslot_seat_hint; the Lua side asks for it first, so without these native
        pieces the hint never shows and the stub would still pass."""
        engine = ROOT / 'src' / 'native' / 'engine'
        rust = ROOT / 'src' / 'native' / 'rust' / 'engine'

        def text(path):
            return code(path.read_text(encoding='utf-8'), braces=True)

        self.assertIn('c"ui_compslot_seat_hint"', (rust / 'core' / 'gate' / 'luaopen' / 'methods.rs').read_text(encoding='utf-8'))
        self.assertIn('METHOD(ui_compslot_seat_hint)', text(engine / 'core' / 'gate' / 'methods.h'))
        # code() drops comments and the spaces between tokens
        binding = text(engine / 'presentation' / 'ui' / 'replay' / 'lua' / 'ui_guard_neighbours_lua.h')
        self.assertRegex(binding, r'lua_ui_compslot_seat_hint\(lua_State\*L\)\{[^}]*uics_seat_hint_take\(\)')
        self.assertIn('static void pres_pick_call(void*player){',
                      text(engine / 'players' / 'slots' / 'pilot_present' / 'entries.h'))
        self.assertIn('pres_fn.pick(player);uics_seat_hover(player);pres_click_take(player);',
                      text(engine / 'players' / 'slots' / 'pilot_present' / 'entries.h'))
        hover = text(engine / 'presentation' / 'ui' / 'menus' / 'ui_compslot' / 'chair_hover.h')
        shell = text(engine / 'presentation' / 'ui' / 'menus' / 'ui_compslot' / 'rust.h')
        for name in ('uics_seat_hover(', 'uics_seat_hint_take('):
            self.assertRegex(hover, r'static (void|int) ' + re.escape(name))
            self.assertRegex(shell, r'static inline (void|int) ' + re.escape(name))

    def test_opened_once_after_a_suit_exit_and_again_back_in_the_seat(self):
        for slot in (2, 3, 8):
            lua, g = self.session(slot)
            self.run_ticks(lua, g, 1, 40, '100')        # in its ship from the start: X4's UI is as it is
            self.run_ticks(lua, g, 41, 60, '0')         # on foot
            self.assertEqual(self.opens(g), [])
            self.run_ticks(lua, g, 61, 75, '200')       # its suit: settling
            self.assertEqual(self.opens(g), [])
            self.run_ticks(lua, g, 76, 120, '200')
            self.assertEqual(self.opens(g), ['open:TopLevelMenu:2:nil'])
            calls = values(g.calls)
            at = calls.index('open:TopLevelMenu:2:nil')
            self.assertEqual(calls[at - 2:at + 3], ['present:true', 'mark:0', 'open:TopLevelMenu:2:nil', 'mark:1', 'present:false'])
            self.run_ticks(lua, g, 121, 130, '0')
            self.run_ticks(lua, g, 131, 180, '100')
            calls = values(g.calls)
            self.assertEqual(len(self.opens(g)), 2)
            self.assertEqual(calls.count('present:true'), calls.count('present:false'))
            self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=76 slot=%d ship=200 opened:TopLevelMenu' % slot,
                                            'UI_REPLAY_SEAT tick=146 slot=%d ship=100 opened:TopLevelMenu' % slot])

    def test_the_dock_menu_at_every_sit_down_in_a_docked_ship(self):
        for slot in (2, 3, 8):
            lua, g = self.session(slot)
            self.run_ticks(lua, g, 1, 40, '100')        # flies; docks (X4 opens the menu itself); walks out and back, twice
            lua.execute('DOCKED=true')
            self.run_ticks(lua, g, 41, 80, '100')
            self.assertEqual(self.opens(g), [])
            lua.execute('DOCKED=nil')                   # on foot the read answers nil
            self.run_ticks(lua, g, 81, 100, '0')
            lua.execute('DOCKED=true;TOP.shown=true')   # the top level menu is no reason to leave it shut (X4 closes it)
            self.run_ticks(lua, g, 101, 115, '100')
            self.assertEqual(self.opens(g), [])
            self.run_ticks(lua, g, 116, 150, '100')
            self.assertEqual(self.opens(g), ['open:DockedMenu:2:nil'])
            calls = values(g.calls)
            at = calls.index('open:DockedMenu:2:nil')
            self.assertEqual(calls[at - 2:at + 3], ['present:true', 'mark:0', 'open:DockedMenu:2:nil', 'mark:1', 'present:false'])
            self.run_ticks(lua, g, 151, 160, '0')
            lua.execute('TOP.shown=nil')
            self.run_ticks(lua, g, 161, 220, '100')
            self.assertEqual(self.opens(g), ['open:DockedMenu:2:nil'] * 2)
            self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=%d slot=%d ship=100 opened:DockedMenu' % (tick, slot) for tick in (116, 176)])
            lua.execute('DOCKED=false')                 # undocks in the seat: nothing more
            self.run_ticks(lua, g, 221, 300, '100')
            self.assertEqual(len(self.opens(g)), 2)

    def test_the_dock_menu_at_a_start_or_load_in_a_docked_seat(self):
        lua, g = self.session()
        lua.execute('DOCKED=true')
        self.run_ticks(lua, g, 36, 100, '100')
        self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=51 slot=2 ship=100 opened:DockedMenu'])
        self.assertEqual(self.opens(g), ['open:DockedMenu:2:nil'])
        lua, g = self.session()                         # X4 had opened it already
        lua.execute('DOCKED=true;DOCK.shown=true')
        self.run_ticks(lua, g, 36, 100, '100')
        self.assertEqual((self.opens(g), self.rows(g)), ([], ['UI_REPLAY_SEAT tick=51 slot=2 ship=100 menu:DockedMenu']))
        lua, g = self.session()                         # in flight, with and without a menu: X4's UI is as it is
        self.run_ticks(lua, g, 36, 100, '100')
        self.assertEqual((self.opens(g), self.rows(g)), ([], []))
        lua, g = self.session()                         # on foot at the start, then its docked seat
        self.run_ticks(lua, g, 36, 100, '0')
        lua.execute('DOCKED=true')
        self.run_ticks(lua, g, 101, 130, '100')
        self.assertEqual(self.opens(g), ['open:DockedMenu:2:nil'])

    def test_no_dock_menu_at_a_post_over_a_menu_or_undocking(self):
        for setup, why in (("POST='gunnercontrol'", 'post'), ("POST='navigationcontrol'", 'post'), ('MAP.shown=true', 'menu:MapMenu'),
                           ('DOCK.shown=true', 'menu:DockedMenu'), ('env.Helper.isPlayerUndocking=true', 'undocking')):
            lua, g = self.session()
            self.run_ticks(lua, g, 1, 5, '0')
            lua.execute('DOCKED=true;' + setup)
            self.run_ticks(lua, g, 6, 60, '100')
            self.assertEqual((self.opens(g), self.rows(g)), ([], ['UI_REPLAY_SEAT tick=21 slot=2 ship=100 ' + why]), setup)
        lua, g = self.session()                         # undocked before it settled: the top level menu's question
        self.run_ticks(lua, g, 1, 5, '0')
        lua.execute('DOCKED=true')
        self.run_ticks(lua, g, 6, 15, '100')
        lua.execute('DOCKED=false')
        self.run_ticks(lua, g, 16, 60, '100')
        self.assertEqual(self.opens(g), ['open:TopLevelMenu:2:nil'])

    def test_the_dock_menus_own_question_passes_it(self):
        """Through the wrapper that keeps player 1's dock menu off this client (core.docked_menu, armed before the session):
        its question is this client's own player's, so a docked seat's open reaches X4's OpenMenu."""
        lua, g = self.session()
        lua.execute('D=X4LAN_UI_REPLAY_CORE.docked_menu(env,{present=function() return false end,log=log,own=function() return DOCKED end})')
        self.run_ticks(lua, g, 1, 5, '0')
        lua.execute('DOCKED=true')
        self.run_ticks(lua, g, 6, 60, '100')
        self.assertEqual(self.opens(g), ['open:DockedMenu:2:nil'])
        self.assertEqual(lua.eval('D.passed..":"..D.kept'), '1:0')

    def test_no_top_level_menu_unread_at_a_post_or_over_a_menu(self):
        for setup, why in (('DOCKED=nil', 'unread'), ("POST='gunnercontrol'", 'post'),
                           ('MAP.shown=true', 'menu:MapMenu'), ('TOP.shown=true', 'menu:TopLevelMenu')):
            lua, g = self.session()
            self.run_ticks(lua, g, 1, 2, '100')
            lua.execute(setup)
            self.run_ticks(lua, g, 3, 60, '200')
            self.assertEqual(self.opens(g), [], setup)
            self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=18 slot=2 ship=200 ' + why])
        lua, g = self.session()                         # a minimized menu is none, the pilot's post is none
        self.run_ticks(lua, g, 1, 2, '100')
        lua.execute("MAP.shown=true;MAP.minimized=true;POST='pilotcontrol'")
        self.run_ticks(lua, g, 3, 60, '200')
        self.assertEqual(len(self.opens(g)), 1)

    def test_a_short_stay_and_a_failed_read_open_nothing(self):
        lua, g = self.session()
        self.run_ticks(lua, g, 1, 5, '100')
        self.run_ticks(lua, g, 6, 12, '200')
        self.run_ticks(lua, g, 13, 60, '0')             # on foot again before it settled
        self.run_ticks(lua, g, 61, 70, 'bad')
        calls = values(g.calls)
        self.assertEqual((self.opens(g), self.rows(g)), ([], []))
        self.assertEqual(calls.count('present:true'), calls.count('present:false'))

    def test_slot_one_and_a_session_without_the_read_do_nothing(self):
        for own_slot, read in ((1, True), (2, False)):
            lua, g = self.session(own_slot, read)
            self.run_ticks(lua, g, 1, 5, '100')
            self.run_ticks(lua, g, 6, 60, '200')
            self.assertEqual(values(g.calls), [])


class SceneWatchTests(unittest.TestCase):
    """X4's top bar behind a full-screen scene of this client's own player (S.scene_watch, native_gate_scene_bar). The order is
    the one of a player's game of 31 Dec: the click closes the map and opens the bar, the stream call is applied some steps
    later and closes every open menu (autoclose: no word, and nothing opens after it), the scene runs, a key ends it. X4's
    menus are a model here: OpenMenu shows its menu at the UI's next move, as menu helper's show does, with the words that
    helper.lua and menu_docked.lua say then. What comes on a real screen is the live scene's question (action test streambar)."""

    def session(self, own_slot=2, cure=True, more='', talks=False):
        lua, g = client()
        lua.execute('''
          calls={};SCENE=false;DOCKED=false;POST='pilotcontrol';SHIP='100'
          TOP={name='TopLevelMenu'};MAP={name='MapMenu'};DOCK={name='DockedMenu'};env.Menus={TOP,MAP,DOCK};env.Helper={}
          env.OpenMenu=function(name) calls[#calls+1]='open:'..name;SHOW=name end
          gate.ui_replay_local=function() return 1 end
          function make(own_slot,cure,talks)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7+256+(talks and 16384 or 0),conv_slots=talks,mpp=true,slot_ships=function() return {} end,own_slot=own_slot,
              present=function(on) calls[#calls+1]='present:'..tostring(on);return true end,
              local_mark=function(on) calls[#calls+1]='mark:'..on end,
              own_docked=function() return DOCKED end,own_post=function() return POST end,
              own_ship=own_slot>=2 and function() return SHIP end or nil,own_scene=cure and function() return SCENE end or nil})
          end
          -- X4's UI between two steps: a menu asked for shows, with its own words
          function ui_move()
            local name=SHOW;SHOW=nil
            for _,menu in ipairs(env.Menus) do
              if menu.name==name and not menu.shown then
                menu.shown=true
                env.AddUITriggeredEvent(name,'',nil)
                if name=='DockedMenu' then env.AddUITriggeredEvent('MenuTabScroll',name,'enabled');env.AddUITriggeredEvent('TopLevelTabs','docked','displayed') end
              end
            end
          end
          function autoclose() for _,menu in ipairs(env.Menus) do menu.shown=nil end end
          function play(first,last) for tick=first,last do S.frame(tick);ui_move() end end
        ''')
        lua.execute(more)
        lua.execute('S=make(%d,%s,%s)' % (own_slot, 'true' if cure else 'false', 'true' if talks else 'false'))
        return lua, g

    STREAM = '''
      MAP.shown=true;play(1,30)
      MAP.shown=nil;env.OpenMenu('TopLevelMenu');play(31,35)     -- the click: the map closes, the bar opens
      BAR_AFTER_CLICK=TOP.shown
      autoclose();play(36,45);SCENE=true;calls={};play(46,200)   -- the call at its step, then the scene
      IN_SCENE=#calls;SCENE=false
    '''

    def opens(self, g):
        return [c for c in values(g.calls) if c.startswith('open:')]

    def rows(self, g):
        return [l for l in values(g.logs) if ' at=scene ' in l]

    def test_the_bar_is_back_after_a_stream_for_every_player_and_stays_away_without_the_cure(self):
        for slot in (1, 2, 3, 8):
            with self.subTest(slot=slot):
                lua, g = self.session(slot)
                lua.execute(self.STREAM)
                self.assertTrue(g.BAR_AFTER_CLICK)
                lua.execute('play(201,215)')
                self.assertEqual((self.opens(g), g.TOP.shown), ([], None))      # settling
                lua.execute('play(216,600)')
                self.assertTrue(g.TOP.shown)
                self.assertEqual(self.opens(g), ['open:TopLevelMenu'])           # once
                self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=216 slot=%d at=scene opened:TopLevelMenu' % slot])
                calls = values(g.calls)
                at = calls.index('open:TopLevelMenu')
                self.assertEqual(calls[at - 1:at + 2], ['mark:0', 'open:TopLevelMenu', 'mark:1'])
                if slot == 1:
                    self.assertEqual([c for c in calls if c.startswith('present')], [])   # X4's own player already
                else:
                    self.assertEqual((calls[at - 2], calls[at + 2]), ('present:true', 'present:false'))
                    self.assertEqual(calls.count('present:true'), calls.count('present:false'))
                self.assertEqual((values(g.pushed), values(g.stock_calls)), ([], []))     # no word to another PC or to a script
                lua, g = self.session(slot, cure=False)                          # the switch off: the report
                lua.execute(self.STREAM + 'play(201,600)')
                self.assertTrue(g.BAR_AFTER_CLICK)
                self.assertEqual((self.opens(g), self.rows(g), g.TOP.shown), ([], [], None))

    def test_nothing_while_a_menu_is_open(self):
        for menu in ('TOP', 'MAP', 'DOCK'):
            for docked in ('false', 'true'):
                with self.subTest(menu=menu, docked=docked):
                    lua, g = self.session()
                    lua.execute(self.STREAM + '%s.shown=true;DOCKED=%s;play(201,600)' % (menu, docked))
                    self.assertEqual(self.opens(g), [])
                    self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=216 slot=2 at=scene menu:' + g[menu].name])

    def test_nothing_on_foot_at_another_post_or_while_undocking(self):
        for slot in (1, 2):
            for setup, why in (("DOCKED=nil;POST='';SHIP='0'", 'unread'), ("POST='gunnercontrol'", 'post'),
                               ('DOCKED=true;env.Helper.isPlayerUndocking=true', 'undocking')):
                with self.subTest(slot=slot, why=why):
                    lua, g = self.session(slot)
                    lua.execute(setup + self.STREAM + 'play(201,600)')
                    self.assertEqual(self.opens(g), [])
                    self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=216 slot=%d at=scene %s' % (slot, why)])

    def test_the_next_shot_of_a_stream_is_no_end(self):
        lua, g = self.session()
        lua.execute(self.STREAM + 'play(201,214);SCENE=true;play(215,300);SCENE=false;play(301,315)')
        self.assertEqual(self.opens(g), [])
        lua.execute('play(316,400)')
        self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=316 slot=2 at=scene opened:TopLevelMenu'])

    # A talk beside the scene. X4's menu helper, as far as it matters here: a menu that shows while a talk runs is one of the
    # talk (conversationMenu, by X4's IsConversationActive: with talk_menus.rs no for another player's, one nobody owns is player
    # 1's); the map's opening closes the top level menu, and the close of a menu of the talk ends it (CancelConversation).
    TALK = '''
      OWNER,STATE,SENT,THEIRS=0,1,{},false
      gate.conversation_owner_status=function() return 'armed=1 why=- owner='..OWNER..' since=9 left_idle=0 manager='..STATE..'.0 taken=1' end
      gate.conversation_owner_may=function(k) return OWNER==k and 1 or 0 end
      gate.ui_missions_push=function(op,hex) SENT[#SENT+1]=op..':'..hex:sub(1,2);return 1 end
      C.IsConversationActive=function() return STATE~=1 and (OWNER==(SLOT or 1) or (OWNER==0 and (SLOT or 1)==1) or THEIRS) end
      for _,name in ipairs(X4LAN_UI_REPLAY_CORE.CONVERSATION) do env[name]=function() stock_calls[#stock_calls+1]=name end end
      env.TransferPlayerMoneyTo=function() end
      local function marks() for _,menu in ipairs(env.Menus) do
        if not menu.shown then menu.conversationMenu=nil elseif menu.conversationMenu==nil then menu.conversationMenu=C.IsConversationActive() end
      end end
      local move=ui_move
      function ui_move() move();marks() end
      function open_map()
        if TOP.shown then TOP.shown=nil;if TOP.conversationMenu then env.UnsuspendConversation();env.CancelConversation() end end
        MAP.shown=true;marks()
      end
    '''

    def talk(self, slot):
        lua, g = self.session(slot, more='SLOT=%d;%s' % (slot, self.TALK), talks=True)
        self.assertEqual(lua.eval('X4LAN_UI_REPLAY_CORE.CONVERSATION[5]'), 'CancelConversation')
        return lua, g

    def waits(self, g):
        return [l for l in values(g.logs) if 'at=scene_wait' in l]

    def test_during_the_own_players_talk_it_waits_so_the_map_ends_no_talk(self):
        for slot in (1, 2, 3, 8):
            with self.subTest(slot=slot):
                lua, g = self.talk(slot)     # the fault itself: a bar that opens in the talk, then the map
                lua.execute("OWNER=SLOT;STATE=5;env.OpenMenu('TopLevelMenu');ui_move();open_map()")
                self.assertEqual(values(g.SENT), ['73:06', '73:05'])
                lua, g = self.talk(slot)     # a call comes in during the stream and goes on after it
                lua.execute(self.STREAM + 'play(201,205);OWNER=SLOT;STATE=5;play(206,600)')
                self.assertEqual((self.opens(g), self.rows(g)), ([], []))
                self.assertEqual(self.waits(g), ['UI_REPLAY_SEAT tick=206 slot=%d at=scene_wait why=talk' % slot])
                lua.execute('open_map()')
                self.assertEqual((values(g.SENT), values(g.pushed), values(g.stock_calls)), ([], [], []))
                lua, g = self.talk(slot)     # its end brings the bar, and the next talk is safe from the map
                lua.execute(self.STREAM + 'OWNER=SLOT;STATE=5;play(201,600);OWNER=0;STATE=1;play(601,614)')
                self.assertEqual(self.opens(g), [])
                lua.execute('play(615,700)')
                self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=615 slot=%d at=scene opened:TopLevelMenu' % slot])
                lua.execute('OWNER=SLOT;STATE=5;play(701,720);open_map()')
                self.assertEqual((self.opens(g), values(g.SENT), g.TOP.shown), (['open:TopLevelMenu'], [], None))

    def test_a_talk_just_asked_for_counts_and_one_that_never_came_does_not(self):
        lua, g = self.talk(2)
        lua.execute(self.STREAM + 'OWNER=2;play(201,230)')        # its slot has it, X4 has not begun it
        self.assertEqual((self.opens(g), len(self.waits(g))), ([], 1))
        lua.execute('OWNER=0;play(231,260)')
        self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=245 slot=2 at=scene opened:TopLevelMenu'])

    def test_another_players_talk_holds_nothing_back(self):
        for slot, owner in ((1, 2), (2, 1), (3, 8)):
            with self.subTest(slot=slot, owner=owner):
                lua, g = self.talk(slot)
                lua.execute(self.STREAM + 'OWNER=%d;STATE=5;play(201,300);open_map()' % owner)
                self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=216 slot=%d at=scene opened:TopLevelMenu' % slot])
                self.assertEqual((self.waits(g), values(g.SENT)), ([], []))

    def test_a_talk_nobody_owns_is_player_1s(self):
        for slot, theirs, opened in ((1, 'false', 0), (2, 'false', 1), (2, 'true', 0)):   # true: X4's own answer (X4MP_TALK_MENUS off)
            with self.subTest(slot=slot, theirs=theirs):
                lua, g = self.talk(slot)
                lua.execute(self.STREAM + 'STATE=3;THEIRS=%s;play(201,300)' % theirs)
                self.assertEqual((len(self.opens(g)), len(self.waits(g))), (opened, 1 - opened))

    def test_without_the_owner_part_x4s_own_answer_counts(self):
        for active, opened in (('true', 0), ('false', 1)):
            with self.subTest(active=active):
                lua, g = self.talk(1)        # not armed: the row names no state of X4's (-1), which is no talk that never ends
                lua.execute('STATE=-1;C.IsConversationActive=function() return %s end;%splay(201,300)' % (active, self.STREAM))
                self.assertEqual(len(self.opens(g)), opened)

    def test_a_session_without_a_scene_asks_nothing(self):
        lua, g = self.session(1)
        lua.execute('play(1,400)')
        self.assertEqual((values(g.calls), self.rows(g)), ([], []))

    def test_a_seat_at_the_same_step_opens_it_once(self):
        lua, g = self.session()
        lua.execute(self.STREAM + "SHIP='200';play(201,600)")
        self.assertEqual(self.opens(g), ['open:TopLevelMenu'])
        self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=217 slot=2 at=scene menu:TopLevelMenu'])

    def test_docked_the_dock_menu_comes_and_its_words_stay_here(self):
        """A scene that the scripts end raises no cinematic_camera_deactivated, so X4's own way back to the dock menu is missing."""
        for slot in (1, 2, 8):
            with self.subTest(slot=slot):
                lua, g = self.session(slot)
                lua.execute('DOCKED=true;' + self.STREAM + 'pushed={};play(201,600)')
                self.assertEqual(self.opens(g), ['open:DockedMenu'])
                self.assertTrue(g.DOCK.shown)
                self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=216 slot=%d at=scene opened:DockedMenu' % slot])
                self.assertEqual((values(g.pushed), values(g.stock_calls)), ([], []))
                self.assertEqual([l.split('args=')[1] for l in values(g.logs) if l.startswith('UI_REPLAY_LOCAL') and 'why=scene' in l],
                                 ['DockedMenu/ why=scene', 'MenuTabScroll/DockedMenu why=scene', 'TopLevelTabs/docked why=scene'])
                # what the player does in it, its close and its next opening go to every PC, as before
                lua.execute("""env.AddUITriggeredEvent('DockedMenu','docked_trade');env.AddUITriggeredEvent('DockedMenu','menu_close');DOCK.shown=nil
                  env.AddUITriggeredEvent('MenuTabScroll','DockedMenu','disabled')""")
                self.assertEqual(len(values(g.pushed)), 3)
                lua.execute("env.OpenMenu('DockedMenu');ui_move()")
                self.assertEqual(len(values(g.pushed)), 6)

    def test_an_opening_that_never_came_keeps_no_later_word_back(self):
        lua, g = self.session()
        lua.execute('DOCKED=true;' + self.STREAM + "pushed={};play(201,215);S.frame(216);SHOW=nil;play(217,260);env.OpenMenu('DockedMenu');ui_move()")
        self.assertEqual(self.opens(g), ['open:DockedMenu'] * 2)
        self.assertEqual(len(values(g.pushed)), 3)

    def test_whose_scene_is_on_this_screen(self):
        lua, g = client()
        own = lua.eval("""function(active,live) return X4LAN_UI_REPLAY_CORE.own_scene(active,
          live and {md_fullscreen_status=function() return 'armed=1 installed=1/1/1/1/1 live='..live..' seen=3 owned=3 hidden=1' end} or {}) end""")
        for live, mine in (('1/1/0', True), ('1/1/1', False), ('2/2/2', False), ('2/2/1', True),   # two players' at once
                           ('1/0/0', True), ('0/0/0', True), (None, True)):    # everybody's; one it does not know (a late guest's); no such part
            self.assertEqual(own(True, live), mine, live)
            self.assertFalse(own(False, live), live)

    def test_the_probe_gives_every_slot_its_reading_unless_the_switch_is_off(self):
        from test_native_gate_pilot_stock import StockClient
        prelude = PROBE_MOCK + """
          local make=X4LAN_UI_REPLAY_CORE.session
          X4LAN_UI_REPLAY_CORE.session=function(p) GIVEN=p;return make(p) end
          require('ffi').C.IsFullscreenCutsceneActive=function() return ACTIVE end
          require('ffi').C.GetPlayerCurrentControlGroup=function() return 'pilotcontrol' end
          gate.md_fullscreen_status=function() return 'armed=1 live='..LIVE..' seen=1' end
        """
        for slot in (1, 2):
            for switch in (True, False, None):   # None: the key is not set at all (a session's defaults set it)
                with self.subTest(slot=slot, switch=switch):
                    c = StockClient(slot, slots_all=True, prelude=prelude, native_gate_pilot_present=True, native_gate_runtime_ids=True,
                                    native_gate_ui_replay=True, native_gate_scene_bar=switch)
                    self.assertEqual(c.errors(), [], c.values('logs')[-3:])
                    self.assertEqual(c.lua.eval('GIVEN.own_scene~=nil'), switch is True)
                    self.assertEqual(c.lua.eval('GIVEN.own_post()'), 'pilotcontrol')
                    if switch:
                        for active, live, mine in ((False, '0/0/0', False), (True, '1/1/0', True), (True, '1/1/1', False)):
                            c.lua.globals().ACTIVE, c.lua.globals().LIVE = active, live
                            self.assertEqual(c.lua.eval('GIVEN.own_scene()'), mine)


class LoadReshowTests(unittest.TestCase):
    """The menus X4 opened at a load for player 1's ship, asked again for slot k at its first seat of the load (S.seat_watch,
    row UI_LOAD_RESHOW): a dock menu open for another ship closes, a top level bar over an own docked ship closes, and X4's
    activation check (menu_docked.lua checkActivation, mocked with its question) opens the dock menu for the own ship.
    The four cases player 1 / player k docked or in flight, slots 2, 3 and 8. Mocked exports: the calls and the rows,
    not the game (the live check is the scenario apdresume's r_menu own=true)."""

    session, run_ticks, rows = SeatWatchTests.session, SeatWatchTests.run_ticks, SeatWatchTests.rows

    def load(self, slot, p1_docked, own_docked, own='100'):
        lua, g = self.session(slot)
        lua.execute('''
          DOCKED=%s
          DOCK.close=function() calls[#calls+1]='close:DockedMenu';DOCK.shown=false
            if not DOCKED then env.OpenMenu('TopLevelMenu',{0,0},nil);TOP.shown=true end end
          TOP.close=function() calls[#calls+1]='close:TopLevelMenu';TOP.shown=false end
          DOCK.checkActivation=function() calls[#calls+1]='check'
            if DOCKED or (POST~='' and POST~='pilotcontrol') then env.OpenMenu('DockedMenu',{0,0},nil);DOCK.shown=true end end
        ''' % ('true' if own_docked else 'false'))
        if p1_docked:                                   # X4 at the load: the dock menu for player 1's ship
            lua.execute("DOCK.shown=true;DOCK.currentplayership=900")
        else:                                           # its top level bar over player 1's ship in flight
            lua.execute('TOP.shown=true')
        self.run_ticks(lua, g, 36, 100, own)
        return lua, g

    def reshow(self, g):
        return [l for l in values(g.logs) if l.startswith('UI_LOAD_RESHOW')]

    def acts(self, g):
        return [c for c in values(g.calls) if c.startswith(('open:', 'close:')) or c == 'check']

    def test_four_cases_player1_and_player_k_docked_or_in_flight(self):
        cases = (
            (True, True, 'had=900', 'reshown', ['close:DockedMenu', 'check', 'open:DockedMenu:2:nil']),
            (True, False, 'had=900', 'closed', ['close:DockedMenu', 'open:TopLevelMenu:2:nil']),
            (False, True, 'had=top', 'opened', ['close:TopLevelMenu', 'check', 'open:DockedMenu:2:nil']),
            (False, False, 'had=top', 'kept', []),
        )
        for slot in (2, 3, 8):
            for p1_docked, own_docked, had, did, acts in cases:
                lua, g = self.load(slot, p1_docked, own_docked)
                case = (slot, p1_docked, own_docked)
                self.assertEqual(self.reshow(g), ['UI_LOAD_RESHOW tick=51 slot=%d %s own=100 did=%s' % (slot, had, did)], case)
                self.assertEqual(self.acts(g), acts, case)
                calls = values(g.calls)
                self.assertEqual(calls.count('present:true'), calls.count('present:false'), case)
                if acts:                                # in the presentation scope, outside the probe's mark
                    at = calls.index(acts[0])
                    self.assertEqual(calls[at - 2:at], ['present:true', 'mark:0'], case)
                    self.assertEqual(calls[at + len(acts):at + len(acts) + 2], ['mark:1', 'present:false'], case)
                self.assertEqual(self.rows(g), [], case)   # no second menu of the seat beside it

    def test_an_own_dock_menu_is_kept(self):
        lua, g = self.load(2, True, True, own='900')
        self.assertEqual(self.reshow(g), ['UI_LOAD_RESHOW tick=51 slot=2 had=900 own=900 did=kept'])
        self.assertEqual(self.acts(g), [])
        self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=51 slot=2 ship=900 menu:DockedMenu'])

    def test_a_secondary_post_counts_as_docked(self):
        lua, g = self.session()
        lua.execute('''
          POST='gunnercontrol';DOCK.shown=true;DOCK.currentplayership=900
          DOCK.close=function() calls[#calls+1]='close:DockedMenu';DOCK.shown=false end
          DOCK.checkActivation=function() calls[#calls+1]='check';env.OpenMenu('DockedMenu',{0,0},nil) end
        ''')
        self.run_ticks(lua, g, 36, 100, '100')
        self.assertEqual(self.reshow(g), ['UI_LOAD_RESHOW tick=51 slot=2 had=900 own=100 did=reshown'])

    def test_once_per_load_and_not_on_foot(self):
        lua, g = self.load(2, True, True)
        self.run_ticks(lua, g, 101, 120, '0')           # stands up and sits again: the seat's own menu, no second reshow
        lua.execute('DOCK.shown=false;DOCK.currentplayership=900')
        self.run_ticks(lua, g, 121, 160, '100')
        self.assertEqual(len(self.reshow(g)), 1)
        self.assertEqual(self.rows(g), ['UI_REPLAY_SEAT tick=136 slot=2 ship=100 opened:DockedMenu'])
        lua, g = self.load(2, True, True, own='0')      # on foot all along: nothing
        self.assertEqual((self.reshow(g), self.acts(g)), ([], []))

    def test_slot_one_never(self):
        lua, g = self.session(1)
        lua.execute("DOCK.shown=true;DOCK.currentplayership=900;DOCKED=true")
        self.run_ticks(lua, g, 36, 100, '100')
        self.assertEqual((self.reshow(g), values(g.calls)), ([], []))


DOCKED_MENU = r'''
  opened={};closed={};rows={}
  -- who answers "the player": 'slot' (this client's presentation scope is open: a person's click, a key, the UI's own
  -- frame), 'probe' (the probe's canonical frame, the scope paused), 'outside' (no scope at all)
  SCOPE='slot'
  OWN={slot=false,probe=true,outside=true}   -- slot k flies its ship, player 1 sits docked
  denv={}
  denv.OpenMenu=function(name,param,param2) opened[#opened+1]=name..'@'..SCOPE end
  -- the menu helper's two routes as the stock helper takes them (a stand-in, not the stock code): a navigation opens
  -- the new menu with a return record, then closes the old one; Back opens the return record; any other close may
  -- open the dock menu by itself after asking the question as whoever runs it
  denv.Helper={
    closeMenuAndOpenNewMenu=function(menu,newname,param,noreturn)
      denv.OpenMenu(newname,param,noreturn and menu.param2 or {menu.name,menu.param})
      closed[#closed+1]=menu.name
      if INNER then INNER() end
      if FAIL then error('stock failed') end
    end,
    closeMenu=function(menu,due)
      closed[#closed+1]=menu.name..':'..tostring(due)
      if due=='back' and menu.param2 and #menu.param2>0 then denv.OpenMenu(menu.param2[1],menu.param2[2],menu.param2[3]);return 'back' end
      if OWN[SCOPE] then denv.OpenMenu('DockedMenu',{0,0},nil) end
      return 'closed'
    end}
  P={present=function(on)
       if on then if SCOPE=='probe' then SCOPE='slot';return true end;return false end
       SCOPE='probe';return true end,
     own=function() if OWN_FAILS then error('no ship') end;return OWN[SCOPE] end,
     log=function(s) rows[#rows+1]=s end}
  TOP={name='TopLevelMenu'}
  MAP={name='MapMenu',param2={'DockedMenu',{0,0},{'restore'}}}
'''


class DockedMenuTests(unittest.TestCase):
    """Ship Interactions on a client of slot 2..N (K.docked_menu; the probe arms it for every slot 2..N): a person's click
    on the HUD's top level bar and Back open it as in stock, X4's automatic opens are asked again for this client's own
    player. The rk7/rk8 games of 24 Nov: player 2's click on Ship Interactions in flight was dropped (UI_DOCKED_MENU
    kept=N after each click). Mocked menu helper and scopes: the routes and the rows, not the game."""

    def arm(self, helper=True):
        lua, g = client()
        lua.execute(DOCKED_MENU)
        if not helper:
            lua.execute('denv.Helper=nil')
        lua.execute('D,WHY=X4LAN_UI_REPLAY_CORE.docked_menu(denv,P)')
        return lua, g

    def test_no_automatic_open_for_a_player_on_foot(self):
        """13 Dec (stuck-1): X4's automatic open is for its seated pilot or a secondary post; a player walking aboard its
        docked ship (no post) gets none. Before: the menu opened at the dock event for player 2, already on foot."""
        lua, g = client()
        own = lua.eval('X4LAN_UI_REPLAY_CORE.docked_menu_own')
        self.assertTrue(own(True, 'pilotcontrol', False))     # seated in its docked ship
        self.assertTrue(own(False, 'gunnercontrol', False))   # at a secondary post
        self.assertFalse(own(False, 'pilotcontrol', False))   # seated in flight
        self.assertFalse(own(True, '', True))                 # on foot aboard its docked ship
        self.assertFalse(own(True, None, True))
        self.assertTrue(own(True, '', False))                 # not walking (a transition): as before
        self.assertTrue(own(False, 'gunnercontrol', True))    # a post wins: X4 seats a walker at a console

    def test_a_click_on_ship_interactions_opens_it_in_flight(self):
        lua, g = self.arm()
        # the HUD's own bar (its return record) and the map's tabs (noreturn), both in this client's scope
        lua.execute("denv.Helper.closeMenuAndOpenNewMenu(TOP,'DockedMenu',{0,0},nil)")
        lua.execute("denv.Helper.closeMenuAndOpenNewMenu({name='MapMenu'},'DockedMenu',{0,0},true)")
        self.assertEqual(values(g.opened), ['DockedMenu@slot', 'DockedMenu@slot'])
        self.assertEqual(values(g.closed), ['TopLevelMenu', 'MapMenu'])
        self.assertEqual(values(g.rows), ['UI_DOCKED_MENU kept=0 passed=0 person=1 via=tab', 'UI_DOCKED_MENU kept=0 passed=0 person=2 via=tab'])
        self.assertTrue(lua.eval('D.helper'))
        # what the click met before: the same open without the person's mark, in flight, is kept out
        lua.execute("denv.OpenMenu('DockedMenu',{0,0},nil)")
        self.assertEqual(values(g.opened), ['DockedMenu@slot', 'DockedMenu@slot'])
        self.assertEqual(values(g.rows)[-1], 'UI_DOCKED_MENU kept=1 passed=0 person=2 scope=false')

    def test_back_from_ship_information_returns_to_it(self):
        lua, g = self.arm()
        self.assertEqual(lua.eval("denv.Helper.closeMenu(MAP,'back')"), 'back')
        self.assertEqual(values(g.opened), ['DockedMenu@slot'])
        self.assertEqual(values(g.rows), ['UI_DOCKED_MENU kept=0 passed=0 person=1 via=back'])
        # Back without a return record, or a close: no person's open; the helper's own open after it (here from the
        # probe's frame, where player 1's docked answer makes it) is asked again
        lua.execute("SCOPE='probe';denv.Helper.closeMenu({name='MapMenu'},'back');denv.Helper.closeMenu({name='MapMenu',param2={'DockedMenu'}},'close');SCOPE='slot'")
        self.assertEqual(values(g.opened), ['DockedMenu@slot'])
        self.assertEqual(values(g.rows)[1:], ['UI_DOCKED_MENU kept=1 passed=0 person=1 scope=true', 'UI_DOCKED_MENU kept=2 passed=0 person=1 scope=true'])
        # a conversation menu's Back goes to its conversation, not to a menu: not marked
        lua.execute("denv.Helper.closeMenu({name='X',conversationMenu=true,param2={'DockedMenu'}},'back')")
        self.assertEqual(values(g.rows)[-1], 'UI_DOCKED_MENU kept=3 passed=0 person=1 scope=false')

    def test_the_automatic_opens_are_asked_for_this_clients_own_player(self):
        lua, g = self.arm()
        # the probe's canonical frame (player 1 docked): asked again in the scope, slot k flies: kept, the frame paused again
        lua.execute("SCOPE='probe';denv.Helper.closeMenu({name='MapMenu'},'close')")
        self.assertEqual(values(g.opened), [])
        self.assertEqual(values(g.rows), ['UI_DOCKED_MENU kept=1 passed=0 person=0 scope=true'])
        self.assertEqual(g.SCOPE, 'probe')
        # slot k docked itself: its own dock menu opens
        lua.execute("OWN.slot=true;denv.OpenMenu('DockedMenu',{0,0},nil)")
        self.assertEqual(values(g.opened), ['DockedMenu@probe'])
        self.assertEqual((lua.eval('D.kept'), lua.eval('D.passed'), lua.eval('D.person')), (1, 1, 0))
        # outside any scope and when the question fails: as before, the open goes on
        lua.execute("SCOPE='outside';denv.OpenMenu('DockedMenu',{0,0},nil);SCOPE='slot';OWN_FAILS=true;denv.OpenMenu('DockedMenu',{0,0},nil)")
        self.assertEqual(values(g.opened), ['DockedMenu@probe', 'DockedMenu@outside', 'DockedMenu@slot'])
        self.assertEqual(lua.eval('D.passed'), 3)

    def test_other_menus_pass_and_the_mark_ends_with_its_call(self):
        lua, g = self.arm()
        lua.execute("denv.Helper.closeMenuAndOpenNewMenu(TOP,'MapMenu',{0,0,true},nil)")
        self.assertEqual(values(g.opened), ['MapMenu@slot'])
        self.assertEqual(values(g.rows), [])
        # an automatic open inside another navigation is not the person's
        lua.execute("INNER=function() denv.OpenMenu('DockedMenu',{0,0},nil) end;denv.Helper.closeMenuAndOpenNewMenu(TOP,'MapMenu',{0,0,true},nil);INNER=nil")
        self.assertEqual(values(g.rows), ['UI_DOCKED_MENU kept=1 passed=0 person=0 scope=false'])
        # a stock error goes on unchanged and leaves no mark behind
        lua.execute("FAIL=true;OK,WHY=pcall(denv.Helper.closeMenuAndOpenNewMenu,TOP,'DockedMenu',{0,0},nil);FAIL=nil")
        self.assertFalse(g.OK)
        self.assertIn('stock failed', g.WHY)
        lua.execute("denv.OpenMenu('DockedMenu',{0,0},nil)")
        self.assertEqual(values(g.rows)[-2:], ['UI_DOCKED_MENU kept=1 passed=0 person=1 via=tab', 'UI_DOCKED_MENU kept=2 passed=0 person=1 scope=false'])
        # the stock functions keep their answers
        self.assertEqual(lua.eval("denv.Helper.closeMenu(MAP,'back')"), 'back')

    def test_once_per_lua_state_and_without_the_helper(self):
        lua, g = self.arm()
        lua.execute('OPEN=denv.OpenMenu;D2,WHY2=X4LAN_UI_REPLAY_CORE.docked_menu(denv,P)')
        self.assertIsNone(g.D2)
        self.assertEqual(g.WHY2, 'armed')
        self.assertTrue(lua.eval('OPEN==denv.OpenMenu and denv.X4LAN_OPEN_MENU_STOCK~=denv.OpenMenu'))
        self.assertTrue(lua.eval('denv.X4LAN_DOCKED_NAV_STOCK.closeMenu~=denv.Helper.closeMenu'))
        lua, g = self.arm(helper=False)
        self.assertFalse(lua.eval('D.helper'))
        lua.execute("denv.OpenMenu('DockedMenu',{0,0},nil)")
        self.assertEqual(values(g.rows), ['UI_DOCKED_MENU kept=1 passed=0 person=0 scope=false'])
        lua, g = client()
        lua.execute('D,WHY=X4LAN_UI_REPLAY_CORE.docked_menu({},{})')
        self.assertEqual(g.WHY, 'no_open_menu')

    @unittest.skipUnless((ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_detailmonitorhelper/helper.lua').is_file(), 'x4-re stock UI scripts not at hand')
    def test_the_stock_routes_are_the_ones_marked(self):
        """Read against the stock helper: the bar's Ship Interactions entry opens DockedMenu, its click and scroll go through
        Helper.closeMenuAndOpenNewMenu, Back opens the return record, and the helper's own opens of DockedMenu are the
        automatic ones (asked first)."""
        text = (ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_detailmonitorhelper/helper.lua').read_text(encoding='utf-8', errors='replace')
        entry = re.search(r'\{ id = "cockpit",.*?menu = "(\w+)".*?needsdock = (\w+)', text)
        self.assertEqual(entry.groups(), ('DockedMenu', 'false'))
        body = re.search(r'\nfunction Helper\.scrollTopLevelInternal\(.*?\n(.*?)\nend\n', text, re.S).group(1)
        self.assertEqual(len(re.findall(r'Helper\.closeMenuAndOpenNewMenu\(menu, Helper\.topLevelMenus\[\w+\]\.menu', body)), 2)
        self.assertNotIn('OpenMenu(', body.replace('closeMenuAndOpenNewMenu(', ''))
        body = re.search(r'\nfunction Helper\.closeMenu\(menu, dueToClose.*?\n(.*?)\nend\n', text, re.S).group(1)
        self.assertIn('OpenMenu(menu.param2[1], menu.param2[2], menu.param2[3])', body)
        self.assertIn('if menu.conversationMenu then', body)
        autos = re.findall(r'\n([^\n]*)\n[^\n]*\n\s*OpenMenu\("DockedMenu"', text)
        self.assertEqual(len(re.findall(r'OpenMenu\("DockedMenu"', text)), 1)
        self.assertTrue(all('pilotcontrol' in line for line in autos), autos)


OTHER_SHIP = r"""
  OWN=1;SHIPS={[5001]=1,[5002]=2,[5003]=3}   -- slot ships by runtime ID; 6001 is an NPC-crewed fleet ship
  hint_calls=0
  menv={Helper={getInputMouseOverText=function(name) hint_calls=hint_calls+1
          if name=='INPUT_STATE_MATCH_SPEED' then return '(M)' elseif name=='INPUT_ACTION_INFO_ACTION' then return '(I)' end return '' end},
        GetComponentData=function(id,...) local out={};for i=1,select('#',...) do local key=select(i,...)
          if key=='isplayerowned' or key=='isreallyplayerowned' then out[i]=true else out[i]=key..':'..tostring(id) end end
          return unpack(out,1,select('#',...)) end}
  STOCK_GCD=menv.GetComponentData
  IM={name='InteractMenu',componentSlot={component=0},selectedplayerships={},rows={}}
  function IM.insertInteractionContent(section,entry) IM.rows[#IM.rows+1]={section=section,entry=entry} end
  function IM.buttonInfo() end
  function IM.prepareActions(list) IM.rows={};if list.boom then error('boom') end;for _,e in ipairs(list) do IM.insertInteractionContent(e[1],e[2]) end return 'done',nil end
  MM={name='MapMenu'}
  function MM.setupInfoSubmenuRows(mode,t,obj) SEEN={menv.GetComponentData(obj,'name','isplayerowned','classid','isreallyplayerowned')};MM.createOrderQueue(obj) end
  function MM.createOrderQueue(obj) INNER={menv.GetComponentData(obj,'isplayerowned')} end
  function MM.setupCrewInfoSubmenuRows() error('crew broke') end
  MENUS={}
  O=X4LAN_UI_REPLAY_CORE.other_ship_menus{env=menv,menus=function() return MENUS end,log=log,
    other=function(id) local s=SHIPS[tonumber(id)];if s and s~=OWN then return s end end}
  function fill(target,selected,list)
    IM.componentSlot.component=target;IM.selectedplayerships=selected
    return IM.prepareActions(list)
  end
  function verdicts() local out={};for i,r in ipairs(IM.rows) do out[i]=(r.entry.active==false and r.entry.mouseOverText==X4LAN_UI_REPLAY_CORE.OTHER_SHIP_TEXT) and 'grey' or 'open' end return table.concat(out,',') end
  function entries() return {
    {'main_assignments_defence',{type='assign',text='1',active=true}},        -- 1 the reported entry: assign it to the own squad
    {'selected_assignments_attack',{type='assign',text='1'}},                 -- 2 the own ships as its subordinates
    {'main_orders',{type='removeallorders'}},                                -- 3 its queue
    {'interaction',{type='rename'}},                                         -- 4 rename
    {'interaction',{type='teleport',active=true}},                           -- 5 transfer to it
    {'trade',{text='trade',script=function() end}},                          -- 6 X4's container trade (no type)
    {'main',{type='info'}},                                                  -- 7 looking: info
    {'main',{text='Info',script=IM.buttonInfo}},                             -- 8 X4's Info action by its handler
    {'main',{text='Match speed',mouseOverText='(M)',script=function() end}}, -- 9 match speed by its key hint
    {'guidance',{type='guidance'}},                                          -- 10 guidance section
    {'selected_orders',{type='follow',orderid='Follow'}},                    -- 11 the own ships follow it
    {'selected_orders',{type='dockat'}},                                     -- 12 the own ships dock at it
    {'playersquad_orders',{type='stopandholdfire'}},                         -- 13 the own squad's broadcast
    {'interaction',{type='crewtransfer'}},                                   -- 14 its crew
    {'main',{text='Comm',script=function() end,mouseOverText=''}},           -- 15 comm (no type, empty hint)
    {'selected_orders_all',{type='armturrets'}},                             -- 16 arms its turrets too
  } end
"""


class RoomFrameAndLiftPressTests(unittest.TestCase):
    """A named room frame and a press by connection name, with the Lua tools mocked."""

    def test_room_frame_survives_a_change_and_only_a_unique_lift_can_be_pressed(self):
        lua, _ = client()
        lua.execute("""
          local K=X4LAN_UI_REPLAY_CORE
          local room,pressed=11,{}
          local t={env={PerformAction=function(id) pressed[#pressed+1]=id end},
            foot_where=function() return 'player=1 room='..room end}
          local by=K.script({{0,'room_mark','bridge'},{1,'room_mark','deck'}},0,t)
          by[0][1].call()
          room=12
          by[1][1].call()
          assert(K.ship_digits(t,'room:bridge')=='11' and K.ship_digits(t,'room:deck')=='12')
          local parts={{id=1,name='door',class='1'},{id=2,name='Elevator_A',class='2'}}
          K.PARTS['room:bridge']=parts
          assert(K.part_press(t,'room:bridge','lift'):find('result=sent'))
          parts[3]={id=3,name='Elevator_B',class='2'}
          assert(K.part_press(t,'room:bridge','lift'):find('result=ambiguous'))
          assert(K.part_press(t,'room:bridge','Elevator_B'):find('result=sent'))
          assert(#pressed==2 and pressed[1]==2 and pressed[2]==3)
        """)

    def test_carrier_teleport_passes_only_the_made_ships_id_to_the_converter(self):
        lua, _ = client()
        lua.execute("""
          local K=X4LAN_UI_REPLAY_CORE
          local function convert(...)
            assert(select('#',...)==1, 'expected one ID')
            return tonumber(...)
          end
          local t={env={ConvertStringTo64Bit=convert},elev_ships={[1]='101',[2]='102'}}
          assert(K.tp_target(t,'elev:1')==101 and K.tp_target(t,'elev:2')==102)
          local ok,why=pcall(K.tp_target,t,'elev:7')
          assert(not ok and why:find('no elevator ship for slot 7'))
        """)


class MapTeleportTests(unittest.TestCase):
    """The stock interaction callback, with player scope and the guarded exports mocked."""

    def arm(self):
        lua, g = client()
        lua.execute(OTHER_SHIP + r"""
          MENUS={IM,MM};OWN=2;WALK=1;SCOPED=true;LOCAL=1;GRANT='granted';CAN=true;SENT=true
          checks={};sent={};notices={};stands=0;closed=0;stock=0
          gate.ui_replay_local=function() return LOCAL end
          gate.ui_replay_ref=function(id) return id..(generation or 'a') end
          gate.pilot_foot_walking=function(slot) assert(slot==OWN);return WALK end
          C.CanTeleportPlayerTo=function(id,allow,force)
            assert(in_scope and not allow and not force)
            checks[#checks+1]=tostring(id);return GRANT end
          C.CanPlayerStandUp=function() return CAN end
          C.GetUp=function() assert(in_scope);stands=stands+1;return true end
          C.TeleportPlayerTo=function(id,allow,instant,force)
            assert(in_scope and (WALK==1 or SUIT==1) and not allow and instant and not force)
            sent[#sent+1]=tostring(id);return SENT end
          IM.buttonTeleport=function() stock=stock+1 end
          IM.onCloseElement=function(reason) assert(reason=='close');closed=closed+1;IM.componentSlot.component=0 end
          S=X4LAN_UI_REPLAY_CORE.session{gate=gate,C=C,env=env,log=log,mask=7,own_slot=OWN,
            slot_ships=function() return {['5001']=1,['5002']=2} end,compslot=true,
            notify=function(text) notices[#notices+1]=text end,menus=function() return MENUS end,
            local_mark=function() end,present=function(on) in_scope=on and SCOPED;return in_scope end}
          S.tick=40;S.other_ship.wrap()
          function ask(id) IM.componentSlot.component=id;IM.buttonTeleport() end
          function step(tick) S.tick=tick;S.teleport.frame(tick) end
        """)
        return lua, g

    def test_the_probe_arms_the_map_teleport(self):
        """The core arms K.map_teleport only when its session gets compslot: the probe's own core.session{} call must pass
        it from native_gate_ui_compslot and native_gate_pilot_foot (both session defaults), or the map teleport through
        the passenger transfer never switches on in a game."""
        self.assertIn('if p.compslot and gate.pilot_foot_walking then S.teleport=K.map_teleport(p,S) end', CORE)
        start = PROBE.index('local S=core.session{')
        depth, end = 0, start
        for end in range(PROBE.index('{', start), len(PROBE)):
            depth += {'{': 1, '}': -1}.get(PROBE[end], 0)
            if depth == 0:
                break
        call = PROBE[start:end+1]
        self.assertIn('\n  compslot=cfg.native_gate_ui_compslot and cfg.native_gate_pilot_foot,\n', call)

    def test_walk_click_keeps_the_full_target_id_until_capture(self):
        lua, g = self.arm()
        lua.execute('ask(9007199254740993ULL);step(41);step(42)')
        self.assertEqual(values(g.sent), ['9007199254740993ULL'])
        self.assertEqual((g.closed, g.stock, g.stands, g.in_scope), (1, 0, 0, False))
        self.assertFalse(values(g.notices))

    def test_a_teleport_key_takes_the_maps_way(self):
        lua, g = self.arm()
        lua.execute("""
          PLACE='9007199254740993'
          gate.ui_compslot_talk=function() local place=PLACE;PLACE=nil;return nil,0,place end
          env.ConvertStringTo64Bit=function(text)
            return ffi.cast('uint64_t',tonumber(text:sub(1,8)))*100000000ULL+tonumber(text:sub(9)) end
          WALK=0;S.talk_click(41);step(41);S.talk_click(42);step(42)   -- from the helm: up first
          WALK=1;step(50);step(51)
        """)
        self.assertEqual((g.stands, values(g.sent)), (1, ['9007199254740993ULL']))
        self.assertEqual([l for l in values(g.logs) if l.startswith('UI_TELEPORT_KEY')],
                         ['UI_TELEPORT_KEY tick=41 target=9007199254740993 result=asked'])
        lua.execute("PLACE='5001';S.teleport=nil;S.talk_click(60)")
        self.assertIn('UI_TELEPORT_KEY tick=60 target=5001 result=no_teleport', values(g.logs))
        self.assertEqual(len(values(g.sent)), 1)

    def test_shift_d_fallback_opens_the_walkers_picker_only_once_in_their_scope(self):
        lua, g = self.arm()
        lua.execute("""
          requests=0;opens=0
          gate.ui_compslot_picker=function() local pending=requests;requests=0;return pending end
          env.GetPlayerContextByClass=function(cls) assert(in_scope and cls=='container');return 77 end
          env.OpenMenu=function(name,params) assert(in_scope and name=='PlatformUndockMenu' and #params==2);opens=opens+1 end
          S.fast_travel(39);requests=1;S.fast_travel(40);S.fast_travel(41)
          requests=1;MENUS[3]={name='PlatformUndockMenu',shown=true};S.fast_travel(42)
          requests=1;MENUS[3]=nil;WALK=0;S.fast_travel(43)
          requests=1;WALK=1;SCOPED=false;S.fast_travel(44)
        """)
        self.assertEqual((g.opens, g.requests, g.stands, values(g.sent)), (1, 0, 0, []))
        self.assertIn('UI_FAST_TRAVEL tick=40 slot=2 result=opened', values(g.logs))
        self.assertIn('UI_FAST_TRAVEL tick=44 slot=2 result=no_player_scope', values(g.logs))

    def test_spacesuit_sends_at_once_without_standing_up(self):
        lua, g = self.arm()
        lua.execute('SUIT=0;gate.pilot_suited=function(slot) assert(slot==OWN);return SUIT end')
        lua.execute('WALK=0;SUIT=1;ask(5001);step(41)')
        self.assertEqual((g.stands, values(g.sent), values(g.checks)), (0, ['5001'], ['5001']))
        self.assertIn('result=sent_suit', values(g.logs)[-1])
        self.assertFalse(values(g.notices))
        lua.execute("SENT=false;ask(5002);step(43)")
        self.assertIn('result=refused_suit', values(g.logs)[-1])
        lua.execute("SENT=true;GRANT='range';ask(5001);step(45)")
        self.assertEqual(values(g.sent), ['5001', '5002'])
        self.assertIn('result=denied_range', values(g.logs)[-1])
        lua.execute("GRANT='granted';SUIT=0;CAN=false;ask(5001);step(47)")
        self.assertEqual(values(g.sent), ['5001', '5002'])
        self.assertIn('result=seated', values(g.logs)[-1])

    def test_spacesuit_without_the_gates_answer_stays_seated(self):
        lua, g = self.arm()
        lua.execute('WALK=0;SUIT=1;CAN=false;ask(5001);step(41)')
        self.assertEqual((g.stands, values(g.sent)), (0, []))
        self.assertIn('result=seated', values(g.logs)[-1])

    def test_pending_stand_has_one_destination_and_rechecks_grant(self):
        lua, g = self.arm()
        lua.execute('WALK=0;ask(5001);step(41);ask(6001);step(42);WALK=1;step(52);step(53)')
        self.assertEqual((g.stands, values(g.sent), values(g.checks)), (1, ['5001'], ['5001', '5001']))
        lua.execute("WALK=0;ask(6001);step(55);WALK=1;GRANT='range';step(61)")
        self.assertEqual((g.stands, values(g.sent)), (2, ['5001']))
        self.assertIn('result=denied_range', values(g.logs)[-1])

    def test_player_1_in_a_chair_that_is_no_post_gets_up_first(self):
        """Report of 29 Dec: in the captain's quarters of a parked ship the gate says player 1 walks, and X4 refuses to
        send a player who sits. X4's own answer (can they stand up) tells the chair."""
        lua, g = self.arm()
        lua.execute("""
          OWN=1;SITS=true
          C.CanPlayerStandUp=function() return SITS end
          S=X4LAN_UI_REPLAY_CORE.session{gate=gate,C=C,env=env,log=log,mask=7,own_slot=1,
            slot_ships=function() return {['5001']=1,['5002']=2} end,compslot=true,
            notify=function(text) notices[#notices+1]=text end,menus=function() return MENUS end,
            local_mark=function() end,present=function(on) in_scope=on and SCOPED;return in_scope end}
          in_scope=true;S.tick=40;S.teleport.request(6001);step(41);step(45)
        """)
        self.assertEqual((g.stands, values(g.sent)), (1, []))
        lua.execute('SITS=false;in_scope=true;step(50);step(51)')
        self.assertEqual((g.stands, values(g.sent)), (1, ['6001']))
        lua.execute('S.teleport.request(6002);in_scope=true;step(60)')   # on foot: at once
        self.assertEqual((g.stands, values(g.sent)), (1, ['6001', '6002']))

    def test_reused_id_during_getup_is_no_longer_the_selected_target(self):
        lua, g = self.arm()
        lua.execute("WALK=0;ask(5001);step(41);generation='b';WALK=1;step(48)")
        self.assertEqual((g.stands, values(g.sent), values(g.checks)), (1, [], ['5001']))
        self.assertIn('result=changed', values(g.logs)[-1])

    def test_refusals_cannot_send_a_later_teleport(self):
        for case in ("GRANT='research'", "GRANT='instorage'", 'WALK=0;CAN=false', 'SCOPED=false',
                     'LOCAL=0', 'S.replaying=true'):
            with self.subTest(case=case):
                lua, g = self.arm()
                lua.execute(case + ";ask(5001);step(41);WALK=1;CAN=true;GRANT='granted';LOCAL=1;SCOPED=true;S.replaying=false;step(42)")
                self.assertEqual((g.stands, values(g.sent)), (0, []))
                self.assertTrue(values(g.notices))
        lua, g = self.arm()
        lua.execute('WALK=0;ask(5001);step(41);step(160);WALK=1;step(161)')
        self.assertEqual((g.stands, values(g.sent)), (1, []))
        self.assertIn('result=timeout', values(g.logs)[-1])

    def test_only_passenger_button_keeps_stock_availability(self):
        lua, g = self.arm()
        lua.execute("""function rows()
          return {{'interaction',{type='teleport',active=true,script=IM.buttonTeleport}},
                  {'interaction',{type='teleport',active=false,script=IM.buttonTeleport,mouseOverText='range'}},
                  {'interaction',{type='teleport',active=true,script=IM.buttonInfo}},entries()[1]}
          end
          fill(5001,{},rows())""")
        self.assertEqual(lua.eval('verdicts()'), 'open,open,grey,grey')
        self.assertFalse(lua.eval('IM.rows[2].entry.active'))
        self.assertEqual(lua.eval('IM.rows[2].entry.mouseOverText'), 'range')
        lua.execute("fill(6001,{5001},rows())")
        self.assertEqual(lua.eval('verdicts()'), 'grey,grey,grey,grey')
        lua.execute("IM.mode='shipconsole';ask(6001);step(41)")
        self.assertEqual((g.stock, values(g.sent)), (1, []))

    def arm_friendly(self, own_slot=2, coop=False, friendly=True):
        lua, g = client()
        lua.execute(OTHER_SHIP + f"""
          MENUS={{IM,MM}};OWN={own_slot};WALK=0;SUIT=1;SCOPED=true;LOCAL=1;GRANT='notowned';FORCE_GRANT='granted';CAN=true;SENT=true
          CLASSES={{['5001']='ship_m',['5002']='ship_l',['5003']='ship_s',['6001']='ship_m'}}
          OWNERS={{['lua:5001']='player',['lua:5002']='x4mp_p2',['lua:5003']='x4mp_p3',['lua:6001']='argon'}}
          HOSTILE={{}};ENEMY={{}};RELS={{player=0,x4mp_p2=0,x4mp_p3=0,argon=0}};RESEARCH={{research_teleportation=true}}
          checks={{}};sent={{}};forces={{}};allows={{}};notices={{}};stands=0;closed=0;stock=0
          gate.ui_replay_local=function() return LOCAL end
          gate.ui_replay_ref=function(id) return id..'a' end
          gate.pilot_foot_walking=function(slot) assert(slot==OWN);return WALK end
          gate.pilot_suited=function(slot) assert(slot==OWN);return SUIT end
          C.CanTeleportPlayerTo=function(id,allow,force)
            assert(not allow)
            checks[#checks+1]=tostring(id)..':'..tostring(force)
            return force and FORCE_GRANT or GRANT end
          C.IsComponentClass=function(id,cls)
            return CLASSES[tostring(id):gsub('ULL$','')]==cls end
          C.HasResearched=function(ware) return RESEARCH[ware]==true end
          C.CanPlayerStandUp=function() return CAN end
          C.GetUp=function() assert(in_scope);stands=stands+1;return true end
          C.TeleportPlayerTo=function(id,allow,instant,force)
            assert(in_scope and (WALK==1 or SUIT==1) and not allow and instant)
            sent[#sent+1]=tostring(id);forces[#forces+1]=force and true or false;allows[#allows+1]=allow and true or false
            return SENT end
          env.ConvertStringToLuaID=function(s) return 'lua:'..tostring(s) end
          env.GetComponentData=function(id,...)
            local out={{}}
            for i=1,select('#',...) do
              local key=select(i,...)
              if key=='ishostile' then out[i]=HOSTILE[tostring(id)]==true
              elseif key=='isenemy' then out[i]=ENEMY[tostring(id)]==true
              elseif key=='owner' then out[i]=OWNERS[tostring(id)] or ''
              else out[i]=false end
            end
            return unpack(out) end
          env.GetUIRelation=function(owner) return RELS[tostring(owner)] or 0 end
          env.ReadText=function(page,id) if page==1001 and id==7808 then return 'Teleport' end return '' end
          IM.buttonTeleport=function() stock=stock+1 end
          IM.onCloseElement=function(reason) assert(reason=='close');closed=closed+1;IM.componentSlot.component=0 end
          S=X4LAN_UI_REPLAY_CORE.session{{gate=gate,C=C,env=env,log=log,mask=7,own_slot=OWN,
            coop={'true' if coop else 'false'},friendly_passenger_teleport={'true' if friendly else 'nil'},
            slot_ships=function() return {{['5001']=1,['5002']=2,['5003']=3}} end,compslot=true,
            notify=function(text) notices[#notices+1]=text end,menus=function() return MENUS end,
            local_mark=function() end,present=function(on) in_scope=on and SCOPED;return in_scope end}}
          S.tick=40;S.other_ship.wrap()
          function ask(id) IM.componentSlot.component=id;IM.buttonTeleport() end
          function step(tick) S.tick=tick;S.teleport.frame(tick) end
        """)
        return lua, g

    def test_probe_wires_friendly_passenger_teleport_as_opt_in(self):
        start = PROBE.index('local S=core.session{')
        depth, end = 0, start
        for end in range(PROBE.index('{', start), len(PROBE)):
            depth += {'{': 1, '}': -1}.get(PROBE[end], 0)
            if depth == 0:
                break
        call = PROBE[start:end+1]
        self.assertIn('friendly_passenger_teleport=cfg.native_gate_friendly_passenger_teleport==true or nil,', call)
        self.assertIn('native_gate_friendly_passenger_teleport', options.PROBE_OPTIONS)

    def test_slot1_and_slot2_suited_teleport_to_other_player_ship_coop_and_own_companies(self):
        # Co-op: slot 1 and slot 2 in spacesuit teleport to another player's M/L/XL ship without force.
        for own, target in ((1, 5002), (2, 5001)):
            with self.subTest(mode='coop', own=own, target=target):
                lua, g = self.arm_friendly(own_slot=own, coop=True, friendly=True)
                lua.execute(f"GRANT='granted';ask({target});step(41)")
                self.assertEqual((values(g.sent), values(g.forces), values(g.allows)), ([str(target)], [False], [False]))
                self.assertIn('result=sent_suit', values(g.logs)[-1])
        # Own-companies with switch OFF: denied.
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=False)
        lua.execute("ask(5001);step(41)")
        self.assertEqual(values(g.sent), [])
        self.assertIn('result=denied_notowned', values(g.logs)[-1])
        # Own-companies with switch ON: slot 1 and slot 2 in spacesuit (and walking) teleport onto M/L/XL with force=true, allow=false.
        for own, target, cls in ((1, 5002, 'ship_l'), (2, 5001, 'ship_m'), (2, 5001, 'ship_xl')):
            with self.subTest(mode='own_companies', own=own, target=target, cls=cls):
                lua, g = self.arm_friendly(own_slot=own, coop=False, friendly=True)
                lua.execute(f"CLASSES['{target}']='{cls}';ask({target});step(41)")
                self.assertEqual((values(g.sent), values(g.forces), values(g.allows)), ([str(target)], [True], [False]))
                self.assertIn('result=sent_suit', values(g.logs)[-1])

    def test_own_companies_passenger_teleport_refuses_small_hostile_npc_and_hard_denials(self):
        # S-size player ship is refused (no walkable interior).
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
        lua.execute("ask(5003);step(41)")
        self.assertEqual(values(g.sent), [])
        self.assertIn('result=denied_size', values(g.logs)[-1])
        # Hostile/enemy flags or negative UI relation are refused.
        for setup in ("ENEMY['lua:5001']=true", "HOSTILE['lua:5001']=true", "RELS.player=-10"):
            with self.subTest(hostile=setup):
                lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
                lua.execute(setup + ";ask(5001);step(41)")
                self.assertEqual(values(g.sent), [])
                self.assertIn('result=denied_hostile', values(g.logs)[-1])
        # Missing teleportation research and forced structural denials are refused even when force=false returns notowned.
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
        lua.execute("RESEARCH.research_teleportation=false;ask(5001);step(41)")
        self.assertEqual(values(g.sent), [])
        self.assertIn('result=denied_research', values(g.logs)[-1])
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
        lua.execute("FORCE_GRANT='instorage';ask(5001);step(41)")
        self.assertEqual(values(g.sent), [])
        self.assertIn('result=denied_instorage', values(g.logs)[-1])
        # Non-player NPC M-size ship is never overridden.
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
        lua.execute("ask(6001);step(41)")
        self.assertEqual(values(g.sent), [])
        self.assertIn('result=denied_notowned', values(g.logs)[-1])
        # Hard X4 denials are never overridden even on a friendly player's M-size ship.
        for hard in ('instorage', 'malfunction', 'research', 'range', 'size', 'slot'):
            with self.subTest(hard=hard):
                lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
                lua.execute(f"GRANT='{hard}';ask(5001);step(41)")
                self.assertEqual(values(g.sent), [])
                self.assertIn(f'result=denied_{hard}', values(g.logs)[-1])

    def test_own_companies_interact_menu_surfaces_teleport_for_walkable_player_ship_only(self):
        # Switch OFF: stock InteractMenu omits Teleport on non-owned ship -> still omitted.
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=False)
        lua.execute("fill(5001,{},{{'interaction',{type='info',active=true,script=IM.buttonInfo}}})")
        self.assertEqual(lua.eval('#IM.rows'), 1)
        # Switch ON + teammate's M-size ship: InteractMenu inserts active Teleport wired to IM.buttonTeleport.
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
        lua.execute("fill(5001,{},{{'interaction',{type='info',active=true,script=IM.buttonInfo}}})")
        self.assertEqual(lua.eval('#IM.rows'), 2)
        self.assertEqual(lua.eval('IM.rows[2].section'), 'interaction')
        self.assertEqual(lua.eval('IM.rows[2].entry.type'), 'teleport')
        self.assertTrue(lua.eval('IM.rows[2].entry.active'))
        lua.execute("IM.componentSlot.component=5001;IM.rows[2].entry.script();step(41)")
        self.assertEqual((values(g.sent), values(g.forces), values(g.allows)), (['5001'], [True], [False]))
        # Switch ON + stock-inactive Teleport row: re-enabled in place without duplicating the row.
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
        lua.execute("fill(5001,{},{{'interaction',{type='teleport',active=false,script=IM.buttonTeleport,mouseOverText='Not allied'}}})")
        self.assertEqual(lua.eval('#IM.rows'), 1)
        self.assertTrue(lua.eval('IM.rows[1].entry.active'))
        # Switch ON + teammate's S-size ship: Teleport button is NOT surfaced.
        lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
        lua.execute("fill(5003,{},{{'interaction',{type='info',active=true,script=IM.buttonInfo}}})")
        self.assertEqual(lua.eval('#IM.rows'), 1)
        # Switch ON + teammate's M-size ship with hard denial, missing research, or hostile: Teleport button is NOT surfaced.
        for setup in ("GRANT='research'", "RESEARCH.research_teleportation=false", "FORCE_GRANT='instorage'",
                      "ENEMY['lua:5001']=true", "HOSTILE['lua:5001']=true", "RELS.player=-10"):
            with self.subTest(blocked_menu=setup):
                lua, g = self.arm_friendly(own_slot=2, coop=False, friendly=True)
                lua.execute(setup + ";fill(5001,{},{{'interaction',{type='info',active=true,script=IM.buttonInfo}}})")
                self.assertEqual(lua.eval('#IM.rows'), 1)


class OtherShipMenuTests(unittest.TestCase):
    """Another player's ship in the stock menus (K.other_ship_menus; manual test of 0.24.0: "shouldn't be able to add another
    player's ship to a squad"). Mocked menus with the stock functions' names and the stock entries' types and sections: the
    verdicts, the wrapping and the map's read-only view, not the game (the scenario other_ship_menus runs it live)."""

    def arm(self):
        lua, g = client()
        lua.execute(OTHER_SHIP)
        lua.execute('MENUS={IM,MM};O.wrap()')
        return lua, g

    def test_another_players_ship_as_target_greys_out_what_would_change_it(self):
        lua, g = self.arm()
        self.assertEqual(lua.eval('fill(5002,{},entries())'), ('done', None))   # the stock answers as they were, their count too
        self.assertEqual(lua.eval('verdicts()'), ','.join(['grey'] * 6 + ['open'] * 7 + ['grey'] * 3))
        self.assertEqual(lua.eval('IM.rows[1].entry.active'), False)
        self.assertEqual(lua.eval('O.greyed'), 9)
        self.assertTrue(any('OTHER_SHIP_MENU menu=InteractMenu case=target slot=2 greyed=9' in row for row in values(g.logs)))
        self.assertEqual(lua.eval('hint_calls'), 3)   # the key hints once per menu, not per entry

    def test_another_players_ship_among_the_selected_greys_out_its_orders_too(self):
        lua, g = self.arm()
        lua.execute('fill(6001,{5001,5003},entries())')   # a fleet ship as target, slot 3's ship selected with the own one
        self.assertEqual(lua.eval('verdicts()'), ','.join(['grey'] * 6 + ['open'] * 4 + ['grey'] * 2 + ['open'] + ['grey'] * 3))
        self.assertTrue(any('case=selected slot=3' in row for row in values(g.logs)))

    def test_own_ships_npc_fleet_ships_and_the_own_slot_ship_stay_as_they_are(self):
        lua, g = self.arm()
        for target, selected in (('6001', '{}'), ('5001', '{}'), ('6001', '{5001,6002}'), ('0', '{}')):
            lua.execute('fill(%s,%s,entries())' % (target, selected))
            self.assertEqual(lua.eval('verdicts()'), ','.join(['open'] * 16), (target, selected))
        self.assertEqual(lua.eval('O.greyed'), 0)
        # slot 2's client: slot 2's ship is its own, slot 1's is the other one
        lua.execute('OWN=2;fill(5002,{},entries())')
        self.assertEqual(lua.eval('O.greyed'), 0)
        lua.execute('fill(5001,{},entries())')
        self.assertEqual(lua.eval('O.greyed'), 9)

    def test_the_target_as_x4s_component_slot_struct(self):
        """X4's menu.componentSlot is an ffi UIComponentSlot (cdata), its component a 64-bit UniverseID: live run
        20261201-205038 found the target case open (the mock's table had passed)."""
        lua, g = self.arm()
        lua.execute('''local ffi=require('ffi')
          pcall(ffi.cdef,'typedef struct { uint64_t component; const char* connection; } X4LAN_TestSlot;')
          SHIPS[5002]=nil;OTHER64=5002ULL
          O2=X4LAN_UI_REPLAY_CORE.other_ship_menus{env=menv,menus=function() return {} end,
            other=function(id) if type(id)=='cdata' and id==OTHER64 then return 2 end end}
          SLOT=ffi.new('X4LAN_TestSlot');SLOT.component=5002ULL
          CASE,WHO=O2.case({componentSlot=SLOT,selectedplayerships={}})
          SLOT.component=6001ULL;CASE2=O2.case({componentSlot=SLOT,selectedplayerships={}})
          CASE3=O2.case({selectedplayerships={}})''')
        self.assertEqual((g.CASE, g.WHO), ('target', 2))
        self.assertIsNone(g.CASE2)
        self.assertIsNone(g.CASE3)

    def test_an_insert_outside_the_fill_and_an_error_inside_it(self):
        lua, g = self.arm()
        lua.execute("IM.componentSlot.component=5003;IM.selectedplayerships={};IM.rows={};IM.insertInteractionContent('main',{type='rename'})")
        self.assertEqual(lua.eval('verdicts()'), 'grey')
        lua.execute("ok,err=pcall(fill,5003,{},{boom=true})")   # the stock function's own error goes through
        self.assertEqual(lua.eval('ok'), False)
        self.assertIn('boom', lua.eval('err'))
        lua.execute("IM.componentSlot.component=6001;IM.rows={};IM.insertInteractionContent('main',{type='rename'})")
        self.assertEqual(lua.eval('verdicts()'), 'open')   # nothing of the failed fill is left behind

    def test_the_map_draws_another_players_ship_read_only(self):
        lua, g = self.arm()
        lua.execute("MM.setupInfoSubmenuRows('ship',{},5002)")
        self.assertEqual(list(lua.eval('SEEN').values()), ['name:5002', False, 'classid:5002', False])
        self.assertEqual(list(lua.eval('INNER').values()), [False])   # nested: still in the scope
        self.assertTrue(lua.eval('menv.GetComponentData==STOCK_GCD'))  # the stock function is back after the call
        for ship in ('5001', '6001'):
            lua.execute("MM.setupInfoSubmenuRows('ship',{},%s)" % ship)
            self.assertEqual(lua.eval('SEEN[2]'), True, ship)
        lua.execute("ok,err=pcall(MM.setupCrewInfoSubmenuRows)")
        self.assertEqual(lua.eval('ok'), False)
        self.assertIn('crew broke', lua.eval('err'))
        self.assertTrue(lua.eval('menv.GetComponentData==STOCK_GCD'))
        self.assertEqual(lua.eval('O.map_calls'), 7)   # three tabs with their nested queue, the crew tab
        lua.execute('MM.createOrderQueue(5003)')
        self.assertEqual(list(lua.eval('INNER').values()), [False])
        lua.execute('menv.GetComponentData(5003,"isplayerowned")')   # outside the tabs: the stock answer
        self.assertEqual(lua.eval('menv.GetComponentData(5003,"isplayerowned")'), True)

    def test_coop_the_crew_page_of_a_ship_its_player_left_is_open(self):
        """bug-captain: a player on foot holds no post on the ship it left; the crew claims' held-post rule allows a
        captain there, so the map's crew page keeps X4's own buttons; its other tabs stay read-only; a seated player's
        ship stays read-only also on the crew page."""
        lua, g = client()
        lua.execute(OTHER_SHIP)
        lua.execute('''FOOT={[2]=true}
          M3={name='MapMenu'}
          function M3.setupInfoSubmenuRows(mode,t,obj) INFO={menv.GetComponentData(obj,'isplayerowned')} end
          function M3.setupCrewInfoSubmenuRows(mode,t,obj) CREW={menv.GetComponentData(obj,'isplayerowned','isreallyplayerowned')} end
          O3=X4LAN_UI_REPLAY_CORE.other_ship_menus{env=menv,menus=function() return {M3} end,log=log,
            crew_free=function(slot) return FOOT[slot]==true end,
            other=function(id) local s=SHIPS[tonumber(id)];if s and s~=OWN then return s end end}
          O3.wrap()''')
        lua.execute("M3.setupCrewInfoSubmenuRows('ship',{},5002);M3.setupInfoSubmenuRows('ship',{},5002)")
        self.assertEqual((list(lua.eval('CREW').values()), list(lua.eval('INFO').values())), ([True, True], [False]))
        lua.execute("M3.setupCrewInfoSubmenuRows('ship',{},5003)")   # slot 3 sits at its helm
        self.assertEqual(list(lua.eval('CREW').values()), [False, False])
        lua.execute("FOOT[2]=false;M3.setupCrewInfoSubmenuRows('ship',{},5002)")
        self.assertEqual(list(lua.eval('CREW').values()), [False, False])
        self.assertTrue(lua.eval('menv.GetComponentData==STOCK_GCD'))

    def test_wrapped_once_and_without_the_menus_nothing(self):
        lua, g = client()
        lua.execute(OTHER_SHIP)
        lua.execute('O.wrap()')
        self.assertIsNone(lua.eval('O.wrapped.InteractMenu'))
        lua.execute('MENUS={IM,MM};O.wrap();FIRST=IM.insertInteractionContent;O.wrap()')
        self.assertTrue(lua.eval('FIRST==IM.insertInteractionContent'))
        self.assertEqual(sum('OTHER_SHIP_MENUS_WRAPPED' in row for row in values(g.logs)), 2)

    def test_the_session_arms_it_with_the_menus(self):
        lua, g = client()
        lua.execute("""IM={name='InteractMenu',insertInteractionContent=function() end,prepareActions=function() end}
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {['5002']=2,['5001']=1} end,own_slot=1,
            menus=function() return {IM} end})""")
        lua.execute("S.other_ship.wrap()")
        self.assertTrue(lua.eval('S.other_ship.wrapped.InteractMenu'))
        lua.execute("IM.componentSlot={component=5002ULL};IM.selectedplayerships={};CASE,SLOT=S.other_ship.case(IM)")
        self.assertEqual((g.CASE, g.SLOT), ('target', 2))
        lua.execute("IM.componentSlot={component=5001ULL};CASE,SLOT=S.other_ship.case(IM)")
        self.assertIsNone(g.CASE)
        lua.execute("S2=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end})")
        self.assertIsNone(lua.eval('S2.other_ship'))

    @unittest.skipUnless((ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_interactmenu/menu_interactmenu.lua').is_file(), 'x4-re stock UI scripts not at hand')
    def test_read_against_the_stock_menus(self):
        """Every entry of the interact menu goes in through menu.insertInteractionContent (looked up at each call), the
        allowed types and sections are stock ones, and the map's tabs read isplayerowned through GetComponentData."""
        stock = ROOT.parent/'x4-re/gamelua/08/ui/addons'
        text = (stock/'ego_interactmenu/menu_interactmenu.lua').read_text(encoding='utf-8', errors='replace')
        self.assertEqual(text.count('table.insert(menu.actions['), 1)
        self.assertIn('function menu.insertInteractionContent(section, entry)', text)
        self.assertIn('function menu.prepareActions()', text)
        self.assertIn('script = menu.buttonTeleport, active = active', text)
        self.assertIn('C.TeleportPlayerTo(menu.componentSlot.component, false, menu.mode == "shipconsole"', text)
        self.assertNotIn('local insertInteractionContent', text)
        lua, g = client()
        types = set(re.findall(r'actiontype == "(\w+)"', text)) | {'stopbehaviourinspection'}
        for name in ('OTHER_SHIP_ANY', 'OTHER_SHIP_ON_TARGET'):
            listed = set(lua.eval('X4LAN_UI_REPLAY_CORE.%s' % name).keys())
            self.assertLessEqual(listed, types, name)
        sections = set(re.findall(r'\{ id = "(\w+)"', text))
        self.assertLessEqual(set(lua.eval('X4LAN_UI_REPLAY_CORE.OTHER_SHIP_SECTIONS').keys()), sections)
        # the reported entry: "assign" inserts main_assignments_* for a player-owned target without commander
        self.assertRegex(text, r'actiontype == "assign" then\s+if \(menu\.showPlayerInteractions')
        self.assertIn('menu.insertAssignSubActions("main_assignments_defence", "defence", menu.buttonAssignCommander', text)
        mapt = (stock/'ego_detailmonitor/menu_map.lua').read_text(encoding='utf-8', errors='replace')
        for name in lua.eval('X4LAN_UI_REPLAY_CORE.OTHER_SHIP_MAP').values():
            body = re.search(r'\nfunction menu\.%s\(.*?\n(.*?)\nend\n' % name, mapt, re.S)
            self.assertIsNotNone(body, name)
            self.assertRegex(body.group(1), r'GetComponentData\([^)]*"isplayerowned"', name)
        self.assertNotIn('local GetComponentData', mapt)


COURSE_MENUS = r"""
  SEQ=0;LAST=0;ACTIVE=nil;ENDED=0
  cgate={tempzone_local_course=function() return SEQ,LAST end}
  cenv={ConvertIDTo64Bit=function(c) return c end,GetActiveGuidanceMissionComponent=function() return ACTIVE end}
  -- the stock plotCourse of both menus, as menu_interactmenu.lua / menu_map.lua have it: Remove course when the course is
  -- the object clicked, else GetZoneAt for a place in a sector (the module's answer: the sector, its count moved) and
  -- SetGuidance on what it answered
  local function plot(object,offset)
    if cenv.GetActiveGuidanceMissionComponent()==object then ACTIVE=nil;ENDED=ENDED+1;return end
    if offset and SECTORS[object] then if not ZONED then SEQ=SEQ+1;LAST=object end end
    ACTIVE=offset and SECTORS[object] and ZONED or object
  end
  SECTORS={[729]=true,[900]=true};ZONED=nil
  IMC={name='InteractMenu',plotCourse=plot};MMC={name='MapMenu',plotCourse=plot}
  CM=X4LAN_UI_REPLAY_CORE.course_menus{env=cenv,menus=function() return {IMC,MMC} end,gate=cgate,log=log}
"""


class CourseMenuTests(unittest.TestCase):
    """A course to a place in space in the stock menus (K.course_menus, native_gate_tempzone_local): a course the menus'
    plotCourse put on the sector through the module's GetZoneAt answer is never the clicked sector to them (X4 keeps such
    a course on its temporary zone), so a second Plot course in that sector moves it. Mocked menus and gate: the wrapping
    and the answers, not the game (the scenario course_pos runs it live)."""

    def arm(self):
        lua, g = client()
        lua.execute(COURSE_MENUS)
        lua.execute('CM.wrap()')
        return lua, g

    def test_a_second_place_in_the_same_sector_moves_the_course(self):
        lua, g = self.arm()
        self.assertEqual((g.CM.wrapped.InteractMenu, g.CM.wrapped.MapMenu), (True, True))
        lua.execute('IMC.plotCourse(729,{x=1})')                       # a place in sector 729: the course on the sector
        self.assertEqual((g.ACTIVE, g.SEQ, g.CM.mark, g.CM.marks), (729, 1, 729, 1))
        self.assertIsNone(lua.eval('cenv.GetActiveGuidanceMissionComponent()'))   # the menus: not the sector itself
        self.assertEqual(lua.eval('CM.stock()'), 729)                    # X4's own answer, for the core's looks
        lua.execute('MMC.plotCourse(729,{x=2})')                       # again in that sector, from the map: moved, not removed
        self.assertEqual((g.ACTIVE, g.ENDED, g.SEQ, g.CM.mark), (729, 0, 2, 729))
        self.assertTrue(any('COURSE_MENUS_WRAPPED menu=MapMenu' in row for row in values(g.logs)))

    def test_other_courses_are_x4s_answer(self):
        lua, g = self.arm()
        lua.execute('IMC.plotCourse(729,{x=1})')
        lua.execute('IMC.plotCourse(5001,nil)')                        # a station: the mark goes, the course is X4's
        self.assertEqual((g.ACTIVE, g.CM.mark), (5001, None))
        self.assertEqual(lua.eval('cenv.GetActiveGuidanceMissionComponent()'), 5001)
        lua.execute('IMC.plotCourse(5001,nil)')                        # the same station again: Remove course, as in X4
        self.assertEqual((g.ACTIVE, g.ENDED), (None, 1))
        lua.execute('IMC.plotCourse(729,{x=1});IMC.plotCourse(729,nil)')   # the sector itself after a place in it: a course to
        self.assertEqual((g.ACTIVE, g.CM.mark), (729, None))               # the sector, which is the sector to the menus
        self.assertEqual(lua.eval('cenv.GetActiveGuidanceMissionComponent()'), 729)
        lua.execute('IMC.plotCourse(729,nil)')
        self.assertEqual((g.ACTIVE, g.ENDED), (None, 2))
        lua.execute('ZONED=4444;IMC.plotCourse(900,{x=3})')              # a place inside a zone: X4's zone, nothing marked
        self.assertEqual((g.ACTIVE, g.SEQ, g.CM.mark), (4444, 2, None))
        lua.execute('ZONED=nil;IMC.plotCourse(900,{x=3});ACTIVE=nil')      # the course over: the mark goes at the next answer
        self.assertIsNone(lua.eval('cenv.GetActiveGuidanceMissionComponent()'))
        self.assertIsNone(g.CM.mark)
        self.assertEqual(g.CM.hidden, 2)   # the place courses asked about: once before the station, once before the sector

    def test_an_error_of_the_stock_function_goes_through(self):
        lua, g = self.arm()
        lua.execute("IMC2={name='InteractMenu',plotCourse=function() error('boom') end}")
        lua.execute("CM2=X4LAN_UI_REPLAY_CORE.course_menus{env={ConvertIDTo64Bit=function(c) return c end},menus=function() return {IMC2} end,gate=cgate};CM2.wrap()")
        lua.execute("ok,err=pcall(IMC2.plotCourse,729,{x=1})")
        self.assertEqual(g.ok, False)
        self.assertIn('boom', g.err)


SIGN_MENUS = r"""
  -- 7 a billboard, 8 one at a highway, 9 a ship; the player's target
  CLASSES={[7]={destructible=true,adsign=true},[8]={destructible=true,adsignobject=true},[9]={destructible=true}};TARGET=9
  genv={ConvertIDTo64Bit=function(c) return c end,GetPlayerTarget=function() return TARGET end}
  gc={IsComponentClass=function(c,class) return CLASSES[c][class]==true end}
  GMENU={name='InteractMenu',componentSlot={component=9},inserted={}}
  function GMENU.conditionAttack() return gc.IsComponentClass(GMENU.componentSlot.component,'destructible'),true end
  function GMENU.conditionTacticalAttack() return true,true,'text',{} end
  function GMENU.insertInteractionContent(section,entry) GMENU.inserted[#GMENU.inserted+1]=entry.type end
  -- the menu for a click on this object, as menu_interactmenu.lua makes it
  function GMENU.open(component)
    GMENU.componentSlot.component=component;GMENU.inserted={}
    if GMENU.conditionAttack() then GMENU.insertInteractionContent('selected_orders',{type='attack'}) end
    GMENU.insertInteractionContent('selected_orders',{type='attackmultiple'})
    GMENU.insertInteractionContent('playersquad_orders',{type='attackplayertarget'})
    if GMENU.conditionTacticalAttack() then GMENU.insertInteractionContent('selected_orders',{type='tacticalattack'}) end
    GMENU.insertInteractionContent('main',{type='info'})
    return table.concat(GMENU.inserted,' ')
  end
  GM=X4LAN_UI_REPLAY_CORE.sign_menus{env=genv,C=gc,menus=function() return {{name='MapMenu'},GMENU} end,log=log}
"""


class SignMenuTests(unittest.TestCase):
    """Where sectors have owners X4's menu offers no attack on a billboard (K.sign_menus): each PC puts up its own, so no order
    can name one. Everything else is as X4 has it. Mocked menu: the wrapping and the answers, not the game."""

    ALL = 'attack attackmultiple attackplayertarget tacticalattack info'

    def test_no_attack_is_offered_on_a_billboard(self):
        lua, g = client()
        lua.execute(SIGN_MENUS)
        self.assertEqual(lua.eval('GMENU.open(7)'), self.ALL)           # as X4 has it
        lua.execute('GM.wrap();GM.wrap()')
        self.assertTrue(g.GM.wrapped)
        for sign in (7, 8):
            self.assertEqual(lua.eval('GMENU.open(%d)' % sign), 'attackplayertarget info')
        self.assertEqual(g.GM.left_out, 6)
        self.assertEqual(lua.eval('GMENU.open(9)'), self.ALL)           # a ship
        lua.execute('TARGET=7')                                         # the wing against a billboard the player has for a target
        self.assertEqual(lua.eval('GMENU.open(9)'), 'attack attackmultiple tacticalattack info')
        lua.execute('genv.GetPlayerTarget=function() error("none") end')
        self.assertEqual(lua.eval('GMENU.open(9)'), self.ALL)

    @unittest.skipUnless((ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_interactmenu/menu_interactmenu.lua').is_file(), 'x4-re stock UI scripts not at hand')
    def test_read_against_the_stock_menu(self):
        text = (ROOT.parent/'x4-re/gamelua/08/ui/addons/ego_interactmenu/menu_interactmenu.lua').read_text(encoding='utf-8', errors='replace')
        for name in ('conditionAttack', 'conditionTacticalAttack'):
            self.assertIn('function menu.%s()' % name, text)
            self.assertGreaterEqual(text.count('= menu.%s()' % name), 2, name)
        for kind in ('attackmultiple', 'attackplayertarget'):
            self.assertIn('actiontype == "%s" then' % kind, text)


class OptionTests(unittest.TestCase):
    def test_rules(self):
        self.assertEqual(failures(stock_config()), [])
        for value in ('true', "{'travel'}", "{'target','orders'}", "{'orders','queue'}", "{'travel','flight'}"):
            self.assertEqual(failures(stock_config(native_gate_ui_replay=value)), [], value)
        for rule, override in (
                ('native_gate_ui_replay must be true or a list of travel, target, orders, autopilot, dock, weapons, missiles, queue, events, flight, trade, missions, build, assets, conversation, faction, inventory', dict(native_gate_ui_replay='1')),
                ('native_gate_ui_replay must be true or a list of travel, target, orders, autopilot, dock, weapons, missiles, queue, events, flight, trade, missions, build, assets, conversation, faction, inventory', dict(native_gate_ui_replay="{'seta'}")),
                ('native_gate_ui_replay must be true or a list of travel, target, orders, autopilot, dock, weapons, missiles, queue, events, flight, trade, missions, build, assets, conversation, faction, inventory', dict(native_gate_ui_replay="{'travel','travel'}")),
                ("native_gate_ui_replay needs native_gate_pilot_stock_slots = 'all'", dict(native_gate_ui_replay='true', native_gate_pilot_stock_slots=None)),
                ("native_gate_ui_replay needs native_gate_pilot_stock_slots = 'all'", dict(native_gate_ui_replay='true', native_gate_pilot_stock=None)),
                ('native_gate_ui_replay needs native_gate_pilot_present', dict(native_gate_ui_replay='true', native_gate_pilot_present=None)),
                ('native_gate_ui_replay needs native_gate_runtime_ids in set mode', dict(native_gate_ui_replay='true', native_gate_runtime_ids=None)),
                ('native_gate_ui_replay needs native_gate_runtime_ids in set mode', dict(native_gate_ui_replay='true', native_gate_runtime_ids="'observe'")),
                ('native_gate_ui_replay needs native_gate_world_identities', dict(native_gate_ui_replay='true', native_gate_world_identities=None)),
                ('native_gate_ui_replay_script needs native_gate_ui_replay', dict(native_gate_ui_replay_script='{}')),
                ('native_gate_ui_replay_fleet needs native_gate_ui_replay', dict(native_gate_ui_replay_fleet="{'a'}")),
                ('native_gate_ui_replay_min_hull needs native_gate_ui_replay', dict(native_gate_ui_replay_min_hull='50')),
                ('native_gate_ui_replay_min_hull must be a whole percentage 1..100', dict(native_gate_ui_replay='true', native_gate_ui_replay_min_hull='0')),
                ('native_gate_ui_replay_min_hull must be a whole percentage 1..100', dict(native_gate_ui_replay='true', native_gate_ui_replay_min_hull='50.5')),
                ('native_gate_ui_replay missiles needs the target family', dict(native_gate_ui_replay="{'missiles'}")),
                ('native_gate_ui_replay missiles needs native_gate_pilot_fire', dict(native_gate_ui_replay="{'target','missiles'}"))):
            self.assertIn(rule, failures(stock_config(**override)), override)
        self.assertIn('native_gate_ui_replay', (DEV/'check_gate_options.py').read_text(encoding='utf-8'))
        # Reached from the checker's entry point.
        self.assertTrue(any(f['rule'].startswith('native_gate_ui_replay needs') for f in options.probe_rules(
            stock_config(native_gate_ui_replay='true', native_gate_pilot_present=None), {'native_gate_world_identities'})))


class BuilderTests(unittest.TestCase):
    ARGS = ['--players', '2', '--mode', 'coop', '--source', 'stock', '--present']

    def lines(self, *extra):
        args = players.defaults(players.build_parser().parse_args(['config', *self.ARGS, *extra]))
        return players.config_block(args)[0]

    def test_off_by_default(self):
        self.assertFalse(any('ui_replay' in line for line in self.lines()))

    def test_block(self):
        lines = self.lines('--ui-replay')
        self.assertIn('X4LAN_CONFIG.native_gate_ui_replay = true', lines)
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay = {'travel','target'}", self.lines('--ui-replay', 'travel,target'))
        scripted = self.lines('--ui-replay', 'travel', '--ui-replay-script', '--window', '40', '900')
        script = next(line for line in scripted if 'native_gate_ui_replay_script' in line)
        self.assertIn("{60,'travel'}", script)
        self.assertIn("{30,'travel_key'}", script)
        self.assertIn("{330,'travel_key'}", script)
        with self.assertRaises(ValueError):
            self.lines('--ui-replay', 'travel', '--ui-replay-script', '--window', '40', '700')
        self.assertNotIn('target_slot', script)   # only the armed families
        self.assertNotIn("'input'", script)
        both = next(line for line in self.lines('--ui-replay', 'travel,target', '--ui-replay-script', '--window', '40', '900') if 'native_gate_ui_replay_script' in line)
        self.assertIn("{605,'input','state',13,1}", both)
        fleet = self.lines('--ui-replay', '--ui-replay-script', '--ui-replay-fleet', '0000000000176a13', '--ui-replay-dock', '00000000000abcde',
                           '--window', '40', '900')
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay_fleet = {'0000000000176a13'}", fleet)
        script = next(line for line in fleet if 'native_gate_ui_replay_script' in line)
        self.assertIn("'attack','0000000000176a13'", script)
        self.assertIn("'dock','0000000000176a13','00000000000abcde'", script)

    def test_flight_block(self):
        lines = self.lines('--ui-replay', 'autopilot,dock,weapons', '--ui-replay-script', '--window', '40', '900', '--ui-replay-dock', '00000000000abcde')
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay = {'autopilot','dock','weapons'}", lines)
        script = next(line for line in lines if 'native_gate_ui_replay_script' in line)
        for row in ("{60,'ap_to',2}", "{180,'ap_toggle'}", "{200,'wkey',140}", "{260,'wgroup',1,1}", "{30,'ap_to',1}", "{150,'ap_stop'}",
                    "{320,'quickdock'}", "{350,'undock'}", "{380,'dock_at','00000000000abcde'}"):
            self.assertIn(row, script)
        self.assertNotIn('travel', script)
        only = next(line for line in self.lines('--ui-replay', 'autopilot', '--ui-replay-script', '--window', '40', '900') if 'ui_replay_script' in line)
        self.assertIn("'ap_to'", only)
        self.assertNotIn("'wkey'", only)
        self.assertNotIn("'quickdock'", only)
        with self.assertRaises(ValueError):
            self.lines('--ui-replay', 'travel,autopilot', '--ui-replay-script', '--window', '40', '900')
        text = chr(10).join(lines).replace('@X4LANE_CLIENTS@', '2') + chr(10) + 'X4LAN_CONFIG.native_gate_runtime_ids = true' + chr(10) + 'X4LAN_CONFIG.native_gate_world_identities = true' + chr(10)
        self.assertEqual(failures(text), [])

    def test_missile_block(self):
        lines = self.lines('--ui-replay', 'target,missiles', '--fire', 'record', '--ui-replay-script', '--window', '40', '900')
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay = {'target','missiles'}", lines)
        script = next(line for line in lines if 'native_gate_ui_replay_script' in line)
        for row in ("{60,'target_slot',2}", "{120,'missile',1}", "{420,'missile',0}", "{90,'target_slot',1}", "{150,'missile',1}",
                    "{300,'target_none'}", "{450,'missile',0}"):
            self.assertIn(row, script)
        self.assertNotIn("'match'", script)
        for extra in (['--ui-replay', 'missiles', '--fire', 'record'], ['--ui-replay', 'target,missiles'],
                      ['--ui-replay', 'travel,target,missiles', '--fire', 'record', '--ui-replay-script', '--window', '40', '900'],
                      ['--ui-replay', 'target,missiles,weapons', '--fire', 'record', '--ui-replay-script', '--window', '40', '900']):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                self.lines(*extra)
        text = chr(10).join(lines).replace('@X4LANE_CLIENTS@', '2') + chr(10) + 'X4LAN_CONFIG.native_gate_runtime_ids = true' + chr(10) + 'X4LAN_CONFIG.native_gate_world_identities = true' + chr(10)
        self.assertFalse([f for f in failures(text) if 'ui_replay' in f['rule']])

    def test_missile_pair_and_minimum_hull(self):
        """U6c: slot 2 a fixture fighter with a torpedo launcher; MD keeps the slot ships (slot 1's is the player's) alive."""
        base = ['--ui-replay', 'target,missiles', '--fire', 'record', '--ui-replay-script', '--window', '40', '900']
        args = players.defaults(players.build_parser().parse_args(['config', *self.ARGS, *base]))
        players.config_block(args)
        self.assertTrue(any('known launcher ships' in w for w in args.sector_warnings))   # the scouts of U6b
        args = players.defaults(players.build_parser().parse_args(
            ['config', '--players', '2', '--mode', 'factions', '--relations', 'hostile', '--source', 'stock', '--present', *base,
             '--ships', '00000000000ae79c,0000000000176ad5', '--start', '2=0000000000000729@0,100000,2000/180', '--ui-replay-min-hull', '50']))
        lines = players.config_block(args)[0]
        self.assertFalse(any('launcher' in w for w in args.sector_warnings))
        self.assertIn('X4LAN_CONFIG.native_gate_ui_replay_min_hull = 50', lines)
        self.assertIn('0000000000176ad5', players.MISSILE_SHIPS)
        text = chr(10).join(lines).replace('@X4LANE_CLIENTS@', '2') + chr(10) + 'X4LAN_CONFIG.native_gate_runtime_ids = true' + chr(10) + 'X4LAN_CONFIG.native_gate_world_identities = true' + chr(10)
        self.assertFalse([f for f in failures(text) if 'ui_replay' in f['rule']])
        for extra in (['--ui-replay-min-hull', '50'], ['--ui-replay', 'target', '--ui-replay-min-hull', '0'], ['--ui-replay', 'target', '--ui-replay-min-hull', '101']):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                self.lines(*extra)
        md = (DEV/'native_gate_ui_replay.xml').read_text(encoding='utf-8')
        self.assertIn('<set_object_min_hull object="$ship" exact="event.param3.$hull"/>', md)
        self.assertIn("control=\"'MinHull'\"", md)

    def test_queue_block(self):
        lines = self.lines('--ui-replay', 'orders,queue', '--ui-replay-fleet', '0000000000176a13', '--ui-replay-script', '--window', '40', '900')
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay = {'orders','queue'}", lines)
        script = next(line for line in lines if 'native_gate_ui_replay_script' in line)
        for row in ("{500,'clear','0000000000176a13'}", "{501,'q_move','0000000000176a13','0000000000000729',3000,100000,3000}",
                    "{502,'q_wait','0000000000176a13'}", "{600,'q_adjust','0000000000176a13',2,1}", "{700,'q_remove','0000000000176a13',1}",
                    "{550,'q_wait','0000000000176a13'}", "{650,'q_remove','0000000000176a13',3}"):
            self.assertIn(row, script)
        self.assertNotIn("'attack'", script)
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay = {'queue'}", self.lines('--ui-replay', 'queue', '--ui-replay-fleet', '0000000000176a13'))
        for extra in (['--ui-replay', 'queue', '--ui-replay-script', '--window', '40', '900'],
                      ['--ui-replay', 'queue', '--ui-replay-fleet', '0000000000176a13', '--ui-replay-script', '--window', '40', '900']):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                self.lines(*extra)
        text = chr(10).join(lines).replace('@X4LANE_CLIENTS@', '2') + chr(10) + 'X4LAN_CONFIG.native_gate_runtime_ids = true' + chr(10) + 'X4LAN_CONFIG.native_gate_world_identities = true' + chr(10)
        self.assertEqual(failures(text), [])

    def test_refusals(self):
        for extra in (['--ui-replay', 'seta'], ['--ui-replay-script'], ['--ui-replay-fleet', '0000000000176a13'],
                      ['--ui-replay', 'travel', '--ui-replay-dock', '00000000000abcde'], ['--ui-replay', 'travel', '--ui-replay-fleet', '0000000000176a13']):
            with self.subTest(extra=extra), self.assertRaises(ValueError):
                self.lines(*extra)
        args = players.defaults(players.build_parser().parse_args(['config', '--players', '2', '--mode', 'factions', '--source', 'stock', '--present',
                                                                  '--ui-replay', '--ui-replay-fleet', '0000000000176a13']))
        with self.assertRaises(ValueError):
            players.config_block(args)
        args = players.defaults(players.build_parser().parse_args(['config', '--players', '2', '--source', 'stock', '--ui-replay']))
        with self.assertRaises(ValueError):
            players.config_block(args)

    BASE = '''X4LAN_CONFIG.enabled = false
X4LAN_CONFIG.native_gate_test = true
X4LAN_CONFIG.native_gate_hash = "battle"
X4LAN_CONFIG.slot = "@X4LANE_SLOT@"
X4LAN_CONFIG.native_gate_snapshot_sha = "%s"
X4LAN_CONFIG.native_gate_snapshot_fixture = {'0000000000176a13'}
X4LAN_CONFIG.native_gate_serial_pathing = true
X4LAN_CONFIG.native_gate_world_identities = true
X4LAN_CONFIG.native_gate_bullet_rng = true
X4LAN_CONFIG.native_gate_nav_rng = true
X4LAN_CONFIG.native_gate_agent_rng = true
X4LAN_CONFIG.native_gate_ship_rng = true
X4LAN_CONFIG.native_gate_clients = @X4LANE_CLIENTS@
''' % ('7' * 64)

    def overlay(self, root, name, base_extra, *extra):
        base = root/('base'+name)
        for d in ('ui', 'native', 'md'):
            (base/d).mkdir(parents=True, exist_ok=True)
        (base/'ui/config.lua.append').write_text(self.BASE + base_extra)
        (base/'ui/native_gate_probe.lua').write_text('-- probe\n')
        (base/'native/x4lan_gate_64.dll').write_bytes(b'dll')
        (base/'ui.xml.files').write_text('ui/native_gate_probe.lua\n')
        out = root/('out'+name)
        with contextlib.redirect_stdout(io.StringIO()):
            players.main(['overlay', '--base', str(base), '--out', str(out), '--probe', str(DEV/'native_gate_probe.lua'), *self.ARGS, *extra])
        return out

    def test_overlay(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            out = self.overlay(root, 'a', '', '--ui-replay', '--ui-replay-fleet', '0000000000176a13')
            files = (out/'ui.xml.files').read_text().split()
            self.assertLess(files.index('ui/native_gate_ui_replay_core.lua'), files.index('ui/native_gate_probe.lua'))
            self.assertTrue((out/'ui/native_gate_ui_replay_core.lua').is_file())
            self.assertTrue((out/'md/native_gate_ui_replay.xml').is_file())
            text = (out/'ui/config.lua.append').read_text()
            self.assertIn('X4LAN_CONFIG.native_gate_runtime_ids = true', text)   # the base had none
            # A base's own value stays; without the option nothing of it arrives.
            out = self.overlay(root, 'b', 'X4LAN_CONFIG.native_gate_runtime_ids = 70000\n', '--ui-replay', 'travel')
            text = (out/'ui/config.lua.append').read_text()
            self.assertIn('native_gate_runtime_ids = 70000', text)
            self.assertNotIn('native_gate_runtime_ids = true', text)
            self.assertFalse((out/'md/native_gate_ui_replay.xml').exists())
            out = self.overlay(root, 'd', '', '--ui-replay', 'target', '--ui-replay-min-hull', '50')
            self.assertTrue((out/'md/native_gate_ui_replay.xml').is_file())   # the MinHull cue
            self.assertIn('native_gate_ui_replay_min_hull = 50', (out/'ui/config.lua.append').read_text())
            out = self.overlay(root, 'c', '')
            self.assertNotIn('ui_replay', (out/'ui/config.lua.append').read_text())
            self.assertNotIn('ui/native_gate_ui_replay_core.lua', (out/'ui.xml.files').read_text())
            self.assertFalse((out/'ui/native_gate_ui_replay_core.lua').exists())

    def test_guidance_local(self):
        self.assertFalse(any('guidance_local' in line for line in self.lines()))
        self.assertIn('X4LAN_CONFIG.native_gate_guidance_local = true', self.lines('--ui-replay', '--guidance-local'))
        with self.assertRaises(ValueError):
            players.config_block(players.defaults(players.build_parser().parse_args(
                ['config', '--players', '2', '--mode', 'coop', '--source', 'stock', '--guidance-local'])))
        frames = ('X4LAN_CONFIG.native_gate_runtime_ids_local = true\nX4LAN_CONFIG.native_gate_script_rng = "key"\n'
                  'X4LAN_CONFIG.native_gate_md_timed_rng = true\n')
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            out = self.overlay(root, 'g', frames, '--ui-replay', '--guidance-local')
            self.assertIn('X4LAN_CONFIG.native_gate_guidance_local = true', (out/'ui/config.lua.append').read_text())
            for base in ('', frames.replace('X4LAN_CONFIG.native_gate_md_timed_rng = true\n', ''),
                         frames.replace('"key"', 'false')):
                error = io.StringIO()
                with self.assertRaises(SystemExit), contextlib.redirect_stderr(error):
                    self.overlay(root, 'h%d' % len(base), base, '--ui-replay', '--guidance-local')
                self.assertIn('--guidance-local needs a base overlay with', error.getvalue())

    def test_the_block_passes_the_checker(self):
        text = '\n'.join(self.lines('--ui-replay')) + '\nX4LAN_CONFIG.native_gate_runtime_ids = true\nX4LAN_CONFIG.native_gate_world_identities = true\n'
        text = text.replace('@X4LANE_CLIENTS@', '2')
        self.assertEqual(failures(text), [])


if __name__ == '__main__':
    unittest.main()


class GotoShipTests(unittest.TestCase):
    """K.goto_ship: the docked menu's "Go to Ship" as a person clicks it (the PlatformUndockMenu's row, then its select)."""
    MENU = r'''
      current={}
      calls={}
      menu={name='PlatformUndockMenu',shown=SHOWN,defaulttable='t1',rowDataMap={t1={[1]=111ULL,[2]=222ULL}}}
      -- Helper's row callback: the current row, then the menu's own handler
      menu.rowChanged=function(uitable,row) current[uitable]=row;menu.onRowChanged(row,menu.rowDataMap[uitable][row],uitable) end
      menu.onRowChanged=function(row,data,uitable) if uitable==menu.defaulttable then menu.destination=data end
        -- the frame update re-reads the destination from the current row (menu.updateShipStatus)
        menu.destination=menu.rowDataMap.t1[current.t1 or 1] end
      menu.teleport=function() calls[#calls+1]='teleport:'..tostring(menu.destination) end
      menu.onSelectElement=function() menu.teleport() end
      dock={name='DockedMenu',shown=DOCK,buttonGoToShip=function() calls[#calls+1]='button' end}
      tools={env={SelectRow=function(t,row) calls[#calls+1]='select:'..t..':'..row end,
                  OpenMenu=function(name) calls[#calls+1]='open:'..name end},
             gate={pilot_ship=function(slot) return slot==3 and 222 or 111 end},
             menu=function(name) if name=='PlatformUndockMenu' then return menu end;if name=='DockedMenu' then return dock end end}
    '''

    def run_op(self, shown, dock, slot):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CORE)
        lua.execute(self.MENU.replace('SHOWN', shown).replace('DOCK', dock))
        row = lua.eval('X4LAN_UI_REPLAY_CORE.goto_ship(tools,%d)' % slot)
        return row, list(lua.globals().calls.values())

    def test_the_menu_opens_by_the_docked_menus_button_else_as_that_button_opens_it(self):
        row, calls = self.run_op('false', 'true', 3)
        self.assertEqual((row, calls), ('goto_ship result=opened via=dock_menu ship=222', ['button']))
        row, calls = self.run_op('false', 'false', 3)
        self.assertEqual((row, calls), ('goto_ship result=opened via=open_menu ship=222', ['open:PlatformUndockMenu']))

    def test_the_row_is_picked_as_a_click_and_stays_picked_through_the_menus_own_reread(self):
        row, calls = self.run_op('true', 'false', 3)
        self.assertTrue(row.startswith('goto_ship result=sent ship=222 to=222 row=2'), row)
        self.assertEqual(calls, ['select:t1:2', 'teleport:222ULL'])
        row, calls = self.run_op('true', 'false', 1)
        self.assertTrue(row.startswith('goto_ship result=sent ship=111 to=111 row=1'), row)

    def test_a_ship_the_menu_does_not_list(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CORE)
        lua.execute(self.MENU.replace('SHOWN', 'true').replace('DOCK', 'false'))
        lua.execute('tools.gate.pilot_ship=function() return 333 end')
        row = lua.eval('X4LAN_UI_REPLAY_CORE.goto_ship(tools,2)')
        self.assertEqual(row, 'goto_ship result=not_listed ship=333 listed=2 rows=111,222')
