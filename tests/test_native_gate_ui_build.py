"""UI replay families 'build' and 'assets' (presentation/ui/menus/ui_build.h, native_gate_ui_build_core.lua, default off).

Covers the mirrors (family bits, the part op, the Lua records) in C, both Lua cores and the Python tools; the claims against
the guard's inventory and, with x4-re at hand, against the stock prototypes (every argument's letter, the check-only flag,
the hidden struct pointer, the return kind) and the stock struct layouts under LuaJIT's ffi; the Lua core (SetComponentName,
the commit scopes and the money and repair records inside them, the apply of a whole batch through the real replay core,
the receipt, refusal rows and the info line, the script ops); the real probe arming the families on the mocked gate; the
option checker and the overlay builder. The native half (claims through the guard's hook, batches, parts, two clients, slot
rules, references) is tested in C: src/native/engine/presentation/ui/menus/tests/test_ui_build.h."""
import contextlib
import io
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest

from native_text import code, module  # noqa: E402

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tests'))
sys.path.insert(0, str(ROOT/'tools/dev'))
import test_native_gate_ui_replay as uirep  # noqa: E402
import ui_guard_inventory as inv  # noqa: E402

DEV = ROOT/'tools/dev'
ENGINE = ROOT/'src/native/engine'
BUILD_CORE = (DEV/'native_gate_ui_build_core.lua').read_text(encoding='utf-8')
BUILD_H = module(ENGINE/'presentation/ui/menus/ui_build.h')
REPLAY_H = (ENGINE/'presentation/ui/replay/ui_replay/types.h').read_text(encoding='utf-8')
INPUTS_H = (ENGINE/'players/input/pilot_inputs/shared.h').read_text(encoding='utf-8')
X4RE = Path(os.environ.get('X4LAN_X4RE', ROOT.parent/'x4-re'))
FFI_H = X4RE/'data/x4_ffi.h'
CLAIM = re.compile(r'\{"(\w+)",UIREP_FAMILY_(BUILD|ASSETS),"(\w+)",UIBUILD_RET_(\w+),UIBUILD_PRED_(\w+),UIBUILD_SLOTS_(\w+),(\d+),(NULL|"\w+")\}')


def claims():
    return [dict(name=m[0], family=m[1].lower(), spec=m[2], ret=m[3], pred=m[4], slots=m[5], arg=int(m[6]), after=m[7].strip('"'))
            for m in CLAIM.findall(code(BUILD_H, True))]


def lua_client():
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(uirep.CORE)
    lua.execute(BUILD_CORE)
    lua.execute(uirep.HARNESS)
    lua.execute(r'''
      build_added={};flushes=0;lua_done={};notices={}
      gate.ui_replay_local=function() return LOCAL or 1 end
      gate.ui_build_add=function(id,hex) build_added[#build_added+1]=id..':'..hex;return BUILD_ADD or 1,BUILD_WHY end
      gate.ui_build_flush=function() flushes=flushes+1;return 1 end
      gate.ui_build_part=function(slot,hex) local r=PARTS and PARTS[hex];if r=='drop' then return nil,'torn' end;return r end
      gate.ui_build_step=function(slot,tick) return unpack(table.remove(STEPS,1)) end
      gate.ui_build_lua_done=function(slot,ok) lua_done[#lua_done+1]=slot..':'..ok;return 1 end
      gate.ui_build_frame=function(t) return 'UIBUILD_1:'..t..':0:0' end
      gate.ui_build_refusals=function() local r=BUILD_ROWS;BUILD_ROWS=nil;return r end
      gate.ui_build_status=function() return 'ui_build=armed' end
      env.TransferPlayerMoneyTo=function(a,id) stock_calls[#stock_calls+1]='TransferPlayerMoneyTo:'..a..':'..tostring(id) end
      env.TransferMoneyToPlayer=function(a,id,e) stock_calls[#stock_calls+1]='TransferMoneyToPlayer:'..a..':'..tostring(id)..':'..tostring(e) end
      env.SetComponentName=function(id,name) stock_calls[#stock_calls+1]='SetComponentName:'..tostring(ids[id])..'/'..name end
      env.SignalObject=function(id,signal) stock_calls[#stock_calls+1]='SignalObject:'..tostring(id)..'/'..signal end
      env.GetPlayerMoney=function() return MONEY or 10000 end
      MENUS={}
      function new_build(extra)
        R=new_session({mask=(extra and extra.mask) or 4096+8192+4})
        return X4LAN_UI_BUILD_CORE.session{gate=gate,C=C,env=env,log=log,mask=(extra and extra.mask) or 4096+8192+4,replay=R,own_slot=1,
          notify=function(text) notices[#notices+1]=text end,local_mark=extra and extra.local_mark,script=extra and extra.script,fund=extra and extra.fund,
          slot_ships=extra and extra.slot_ships,menus=function() return MENUS end}
      end
    ''')
    return lua, lua.globals()


class MirrorTests(unittest.TestCase):
    def test_family_bits_ops_and_lua_records_agree(self):
        lua, _ = lua_client()
        enum = dict(re.findall(r'UIREP_FAMILY_(BUILD|ASSETS)=(\d+)', code(INPUTS_H, True)))
        self.assertEqual({k.lower(): int(v) for k, v in enum.items()}, {'build': 4096, 'assets': 8192})
        families = sum(int(v) for v in re.search(r'UIREP_FAMILIES=([\d|]+)', code(INPUTS_H, True)).group(1).split('|'))
        self.assertEqual(families & 12288, 12288)   # implemented (bits: docs/LOCKSTEP-REGISTRY.txt)
        for core in ('X4LAN_UI_BUILD_CORE', 'X4LAN_UI_REPLAY_CORE'):
            self.assertEqual(lua.eval(f'{core}.FAMILY.build'), 4096)
            self.assertEqual(lua.eval(f'{core}.FAMILY.assets'), 8192)
        self.assertEqual(lua.eval("X4LAN_UI_REPLAY_CORE.families({'build','assets'})"), 12288)
        bits = list(lua.eval('X4LAN_UI_REPLAY_CORE.FAMILY').values())   # every family its own bit
        self.assertEqual(len(set(bits)), len(bits))
        self.assertTrue(all(b > 0 and b & (b - 1) == 0 for b in bits))
        self.assertIn('build', uirep.options.UI_REPLAY_FAMILIES)
        self.assertIn('assets', uirep.players.UI_REPLAY_FAMILIES)
        self.assertEqual(uirep.options.UI_REPLAY_FAMILIES, uirep.players.UI_REPLAY_FAMILIES)
        self.assertIn('#define UIBUILD_OP_PART 0x50u', REPLAY_H)
        self.assertEqual(lua.eval('X4LAN_UI_BUILD_CORE.OP_PART'), 0x50)
        self.assertEqual(lua.eval('X4LAN_UI_REPLAY_CORE.OP_LUA_GLOBAL'), 0x47)   # the replay's own ops end below
        native = re.search(r'uibuild_lua_family\[UIBUILD_LUA_MAX\+1\]=\{0,(.*?)\};', code(BUILD_H, True)).group(1).split(',')
        self.assertEqual([n.replace('UIREP_FAMILY_', '').lower() for n in native], list(lua.eval('X4LAN_UI_BUILD_CORE.LUA_FAMILY').values()))
        self.assertEqual(int(re.search(r'#define UIBUILD_LUA_MAX (\d+)u', BUILD_H).group(1)), len(list(lua.eval('X4LAN_UI_BUILD_CORE.LUA').values())))
        self.assertIn('ui/native_gate_ui_build_core.lua', uirep.players.UI_REPLAY_FILES)


class ClaimTests(unittest.TestCase):
    def test_every_claim_is_an_inventoried_ffi_entry_no_other_family_covers(self):
        rows = claims()
        self.assertEqual(len(rows), int(len(re.findall(r'\{"\w+",UIREP_FAMILY_', code(BUILD_H, True)))))
        # 29 + the station plan commit and CancelConstruction (test_native_gate_ui_construct.py) + 7 boarding + SetPaintModLocked + SetFleetUnitLoadout
        self.assertEqual(len(rows), 40)
        for c in rows:
            entry = inv.INVENTORY.get(('ffi', c['name']))
            self.assertIsNotNone(entry, c['name'])
            more = ('conflict',) if 'Boarding' in c['name'] else ('fleet',) if 'FleetUnit' in c['name'] else ()
            self.assertIn(entry[1], ('build', 'assets', 'trade') + more, c['name'])
            self.assertEqual(entry[2], 0, c['name'])
        names = {c['name'] for c in rows}
        # Stay refused (report: the new NPC is read at once; the build method is the trade family's; a delivery's trade deal ID).
        for name in ('CreateNPCFromPerson', 'SetContainerBuildMethod', 'CancelPlayerInvolvedTradeDeal'):
            self.assertNotIn(name, names)
        self.assertEqual({c['name'] for c in rows if c['slots'].startswith('INVENTORY')},
                         {n for n in names if n.startswith(('Install', 'Dismantle'))})
        bt6 = next(c for c in rows if c['name'] == 'AddBuildTask6')
        self.assertEqual((bt6['slots'], bt6['arg']), ('TASK6_PAINT', 8))
        lock = next(c for c in rows if c['name'] == 'SetPaintModLocked')
        self.assertEqual((lock['family'], lock['spec'], lock['ret'], lock['pred'], lock['slots']),
                         ('assets', 'Ib', 'VOID', 'VOID', 'ANY'))

    def test_ship_configuration_menu_refreshes_inside_presentation_on_paint_mod_apply(self):
        lua, g = lua_client()
        lua.execute(r'''
          events={}
          shipcfg={name='ShipConfigurationMenu',shown=true,upgradeplan='planA',crew='crewA',
            prepareModWares=function() events[#events+1]='prepare' end,
            getDataAndDisplay=function(plan,crew,a,b,keep) events[#events+1]='display:'..tostring(plan)..':'..tostring(crew)..':'..tostring(keep) end}
          MENUS={shipcfg}
          local present_open=false
          local p={env=env,own_slot=2,menus=function() return MENUS end,
            present=function(on)
              events[#events+1]=on and 'present_on' or 'present_off'
              present_open=on
              return true
            end}
          X4LAN_UI_BUILD_CORE.applied({},p,2,{'InstallPaintMod=1'})
          X4LAN_UI_BUILD_CORE.applied({},p,2,{'SetPaintModLocked'})
          -- skipped records must not trigger a redraw
          X4LAN_UI_BUILD_CORE.applied({},p,2,{'InstallPaintMod skipped=inventory'})
        ''')
        self.assertEqual(uirep.values(g.events), [
            'present_on', 'prepare', 'display:planA:crewA:true', 'present_off',
            'present_on', 'prepare', 'display:planA:crewA:true', 'present_off',
        ])

    @unittest.skipUnless(FFI_H.is_file(), 'x4-re data/x4_ffi.h not at hand')
    def test_every_spec_matches_the_stock_prototype(self):
        text = FFI_H.read_text(encoding='utf-8', errors='replace')
        letters = {'UniverseID': 'IiBQ', 'BuildTaskID': 'tuK', 'FleetUnitID': 'U', 'NPCSeed': 'u', 'int64_t': 'u', 'bool': 'bk', 'const char*': 'sz',
                   'UIPosRot': 'P', 'Coord3D': 'C', 'UILoadout2': 'L', 'CrewTransferInfo2': 'T', 'AddBuildTask6Container*': 'X',
                   'GenericActor': 'G', 'NPCSeed*': 'N', 'CrewTransferContainer*': 'R', 'uint32_t': 'nu',
                   'uint32_t*': 'W', 'int32_t*': 'w'}
        returns = {'void': 'VOID', 'bool': 'BOOL', 'BuildTaskID': 'U64', 'UniverseID': 'U64', 'const char*': 'REASON',
                   'UICrewExchangeResult': 'STRUCT_REASON'}
        for c in claims():
            m = re.search(r'^(\w[\w\s\*]*?)\s*\b' + c['name'] + r'\((.*?)\);', text, re.M)
            self.assertIsNotNone(m, c['name'])
            ret = m.group(1).replace(' *', '*').strip()
            self.assertEqual(returns[ret], c['ret'], c['name'])
            params = [p.strip() for p in m.group(2).split(',')]
            spec = c['spec']
            if c['ret'] == 'STRUCT_REASON':
                self.assertEqual(spec[0], 'h', c['name'])   # the hidden struct pointer is argument 0
                spec = spec[1:]
            self.assertEqual(len(spec), len(params), c['name'])
            for i, (letter, param) in enumerate(zip(spec, params)):
                ptype, pname = param.rsplit(' ', 1)
                ptype = (ptype + '*' * pname.count('*')).replace(' *', '*').strip()
                pname = pname.strip('*')
                if ptype == 'float':
                    self.assertEqual(letter, 'f' if i + (c['ret'] == 'STRUCT_REASON') < 4 else 'F', c['name'])
                    continue
                self.assertIn(letter, letters[ptype], f"{c['name']} {param}")
                self.assertEqual(letter == 'k', pname == 'checkonly', f"{c['name']} {param}")
                if letter == 'n':   # the count right after its array, or after the 32-bit arrays that share it
                    self.assertTrue(spec[i-1] in 'NR' or spec[i-1] in 'Ww' and pname.startswith('num'), c['name'])
                if letter in 'Ww':
                    self.assertIn('n', spec[i:], c['name'])
            if c['pred'] == 'CHECK':
                self.assertIn('k', spec, c['name'])

    @unittest.skipUnless(FFI_H.is_file(), 'x4-re data/x4_ffi.h not at hand')
    def test_the_layouts_match_the_stock_cdefs_under_luajit(self):
        text = FFI_H.read_text(encoding='utf-8', errors='replace')
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(BUILD_CORE)
        names = [list(t.values())[0] for t in lua.eval('X4LAN_UI_BUILD_CORE.LAYOUTS').values()]
        typedefs = []
        for line in text.splitlines():
            m = re.match(r'typedef (?:struct \{.*\}|[\w ]+) (\w+);$', line.strip())
            if m and (m.group(1) in names or m.group(1) in ('UniverseID', 'NPCSeed', 'BlacklistID', 'FightRuleID', 'BuildTaskID')):
                typedefs.append(line.strip())
        cdef = '\n'.join(typedefs)   # read from x4-re at test time only; nothing of it is kept here
        lua.globals().CDEF = cdef
        ok, missing = lua.eval('(function() local ffi=require("ffi");ffi.cdef(CDEF);return X4LAN_UI_BUILD_CORE.check_layouts(ffi) end)()')
        self.assertTrue(ok, missing)
        self.assertEqual(list(missing.values()), [])
        # A layout that differs refuses (another Lua state: a type of our own under a stock name).
        other = LuaRuntime(unpack_returned_tuples=True)
        other.execute(BUILD_CORE)
        ok, why = other.eval('(function() local ffi=require("ffi");ffi.cdef("typedef struct {float x; double y; float z;} Coord3D;");'
                             'return X4LAN_UI_BUILD_CORE.check_layouts(ffi) end)()')
        self.assertIsNone(ok)
        self.assertIn('Coord3D', why)


class NumberTests(unittest.TestCase):
    def test_money_a_name_and_a_repair_travel_with_the_things_key(self):
        # X4's menus pass a station or a ship as a plain number, each PC's own when sectors have owners.
        lua, g = lua_client()
        lua.execute('''
          B=new_build()
          B.with_scope('StationConfigurationMenu.buttonConfirmMoney',function()
            env.TransferPlayerMoneyTo(5000,300);env.TransferMoneyToPlayer(300,300);env.SignalObject(300,'repairs_initiate',make_id('100'),{100,{}}) end)
          env.SetComponentName(300,'Mine')''')
        added = dict(row.split(':') for row in uirep.values(g.build_added))
        self.assertEqual(set(added), {'1', '2', '3', '4'}, uirep.values(g.logs))
        for number, sent in added.items():
            with self.subTest(call=number):
                self.assertEqual(sent.count(g.gate.ui_replay_ref('300')), 1)
        lua.execute(f"money=X4LAN_UI_REPLAY_CORE.decode_call('{added['2']}',R.ctx)")
        self.assertEqual((lua.eval('money[1]'), lua.eval('tostring(money[2])')), (300, '300ULL'))   # the amount stays a number


class CoreTests(unittest.TestCase):
    def test_a_rename_is_a_record_of_the_batch_and_runs_nowhere_before_the_apply(self):
        lua, g = lua_client()
        lua.execute("B=new_build();env.SetComponentName(make_id('100'),'Probe One')")
        added = uirep.values(g.build_added)
        self.assertEqual(len(added), 1)
        self.assertTrue(added[0].startswith('3:'))
        self.assertEqual(uirep.values(g.stock_calls), [])
        lua.execute("LOCAL=0;env.SetComponentName(make_id('100'),'Sim');LOCAL=nil")
        self.assertEqual(uirep.values(g.stock_calls), ['SetComponentName:100/Sim'])
        lua.execute("BUILD_ADD=0;BUILD_WHY='factions';env.SetComponentName(make_id('100'),'Two');BUILD_ADD=nil")
        self.assertTrue(any('UI_BUILD_REFUSED tick=- op=SetComponentName why=factions' in line for line in uirep.values(g.logs)))
        self.assertEqual(len(uirep.values(g.notices)), 1)

    def test_another_players_ship_is_never_renamed(self):
        """Slot 2's ship (300) on slot 1's client: the rename is refused at capture (a row and the info line, nothing in the
        batch); a record that names it in slot 1's batch anyway is skipped at the apply, slot 2's own rename of it runs.
        presentation/ui/menus/ui_build.h uibuild_other_ship does the same for the claimed calls (presentation/ui/menus/tests/test_ui_build.h)."""
        lua, g = lua_client()
        lua.execute("B=new_build{slot_ships=function() return {['200']=1,['300']=2} end}")
        lua.execute("env.SetComponentName(make_id('300'),'Mine now');env.SetComponentName(make_id('100'),'Fleet')")
        self.assertEqual(len(uirep.values(g.build_added)), 1)   # the fleet ship's only
        self.assertFalse(lua.eval("X4LAN_UI_BUILD_CORE.other_ship({env=env,slot_ships=function() return {['5001']=1} end},make_id('5001'),1)"))   # the own one
        self.assertTrue(any('op=SetComponentName why=other_slot_ship' in line for line in uirep.values(g.logs)))
        self.assertEqual(uirep.values(g.notices), ["Multiplayer: that ship is another player's, or another player is at its controls - nothing happened."])
        lua.execute(r'''
          hex=assert(X4LAN_UI_REPLAY_CORE.encode_call({make_id('300'),'Renamed'},2,R.ctx))
          PARTS={aa=1}
          STEPS={{'lua',3,hex},{'done','batch seq=0 records=1'}}
          DUE={[60]='1:80:aa'}
          R.apply(60)
          STEPS={{'lua',3,hex},{'done','batch seq=1 records=1'}}
          DUE={[61]='2:80:aa'}
          R.apply(61)
        ''')
        self.assertEqual(uirep.values(g.lua_done), ['1:0', '2:1'])
        self.assertEqual(uirep.values(g.stock_calls), ['SetComponentName:300/Renamed'])
        self.assertTrue(any('skipped=other_slot_ship' in line for line in uirep.values(g.logs)))
        self.assertFalse(lua.eval("X4LAN_UI_BUILD_CORE.other_ship({},make_id('300'),1)"))   # without the slots: no ship

    def test_a_commit_scope_wraps_the_stock_menus_and_restores_the_globals(self):
        lua, g = lua_client()
        lua.execute(r'''
          B=new_build()
          shipyard=make_id('200')
          -- the stock menus call their globals; in the harness that table is env
          menu={name='ShipConfigurationMenu'}
          function menu.buttonConfirm(a)
            env.TransferPlayerMoneyTo(500,shipyard)
            env.SignalObject(shipyard,'repairs_initiate',make_id('100'),{100,{}})
            return 'r1',a
          end
          function menu.buttonInstallMod() env.TransferPlayerMoneyTo(1,shipyard);error('boom') end
          MENUS={menu,{name='MapMenu',contextMenuData={totalprice=70,shipyard=shipyard,ships={{make_id('100'),{}}}},
            buttonSellShips=function() env.TransferMoneyToPlayer(70,shipyard,'sellship') end},{name='OtherMenu',buttonConfirm=function() end}}
          before_money=env.TransferPlayerMoneyTo
          B.frame(40);B.frame(41)
        ''')
        logs = uirep.values(g.logs)
        self.assertEqual(sum('UI_BUILD_SCOPES menu=ShipConfigurationMenu functions=2' in line for line in logs), 1)   # once
        self.assertTrue(any('UI_BUILD_SCOPES menu=MapMenu functions=1' in line for line in logs))
        self.assertFalse(any('OtherMenu' in line for line in logs))
        flushes = g.flushes
        lua.execute("r1,r2=menu.buttonConfirm('x');MENUS[2].buttonSellShips()")
        self.assertEqual((g.r1, g.r2), ('r1', 'x'))
        self.assertEqual(g.flushes, flushes + 2)
        self.assertEqual([a.split(':')[0] for a in uirep.values(g.build_added)], ['1', '4', '2'])
        self.assertEqual(uirep.values(g.stock_calls), [])
        self.assertTrue(lua.eval('env.TransferPlayerMoneyTo==before_money'))
        ok, err = lua.eval('pcall(menu.buttonInstallMod)')
        self.assertFalse(ok)
        self.assertIn('boom', err)
        self.assertTrue(lua.eval('env.TransferPlayerMoneyTo==before_money'))
        self.assertIsNone(lua.eval('B.scope'))
        # Outside a local phase (simulation, the probe) a scope is no scope: the menu's calls go on as they are.
        lua.execute("LOCAL=0;menu.buttonConfirm('y');LOCAL=nil")
        self.assertEqual(len(uirep.values(g.stock_calls)), 2)

    def test_scoped_records_in_call_order_with_the_menus_globals(self):
        lua, g = lua_client()
        lua.execute(r'''
          B=new_build()
          shipyard=make_id('200')
          -- the stock menus call the globals; here env is that table
          local fn=function()
            env.TransferPlayerMoneyTo(500,shipyard)
            env.SignalObject(shipyard,'repairs_initiate',make_id('100'))
            env.SignalObject(shipyard,'other')
            env.SetComponentName(make_id('100'),'Renamed')
          end
          B.with_scope('test.confirm',fn)
          env.TransferPlayerMoneyTo(9,shipyard)   -- outside a scope: left to the next handler
        ''')
        added = [a.split(':')[0] for a in uirep.values(g.build_added)]
        self.assertEqual(added, ['1', '4', '3'])
        shipyard = lua.eval('tostring(shipyard)')
        self.assertEqual(uirep.values(g.stock_calls), [f'SignalObject:{shipyard}/other', f'TransferPlayerMoneyTo:9:{shipyard}'])

    def test_a_whole_batch_runs_its_lua_records_through_the_stock_functions_at_the_apply(self):
        lua, g = lua_client()
        lua.execute(r'''
          B=new_build()
          hex=assert(X4LAN_UI_REPLAY_CORE.encode_call({500,make_id('200')},2,R.ctx))
          PARTS={aa=0,bb=1,cc='drop'}
          STEPS={{'ran','AddBuildTask6=16962'},{'lua',1,hex},{'ran','SetBuildTaskTransferredMoney'},{'done','batch seq=0 records=3'}}
          DUE={[50]='1:80:aa;1:80:bb;2:80:cc'}
          R.apply(50)
        ''')
        calls = uirep.values(g.stock_calls)
        self.assertEqual(len(calls), 1)
        self.assertTrue(calls[0].startswith('TransferPlayerMoneyTo:500:'))
        self.assertEqual(uirep.values(g.lua_done), ['1:1'])
        logs = uirep.values(g.logs)
        self.assertTrue(any('UI_REPLAY_APPLIED tick=50 slot=1 op=80 result=applied what=part' in line for line in logs))
        self.assertTrue(any('UI_REPLAY_APPLIED tick=50 slot=1 op=80 result=applied what=batch seq=0 records=3' in line for line in logs))
        self.assertTrue(any('UI_BUILD_APPLIED tick=50 slot=1 what=AddBuildTask6=16962' in line for line in logs))
        self.assertTrue(any('UI_BUILD_APPLIED tick=50 slot=1 what=TransferPlayerMoneyTo(500,' in line for line in logs))
        self.assertTrue(any('UI_BUILD_DROPPED tick=50 slot=2 why=torn' in line for line in logs))
        self.assertTrue(any('UI_REPLAY_APPLIED tick=50 slot=2 op=80 result=refused' in line for line in logs))
        self.assertEqual(g.BYPASS, 0)
        self.assertFalse(lua.eval('B.applying'))

    def test_four_value_build_step_only_keeps_the_native_linux_payment_path(self):
        for platform, expected in (('linux', 1), ('windows', 0)):
            with self.subTest(platform=platform):
                lua, g = lua_client()
                g.host_os = platform
                lua.execute(r'''
                  gate.platform=function() return host_os end
                  B=new_build()
                  local pay=X4LAN_UI_REPLAY_CORE.encode_call
                  local offer=assert(pay({500,make_id('200'),'sellship'},3,R.ctx))
                  PARTS={aa=1}
                  STEPS={{'lua',2,offer,0},{'done','batch seq=0 records=1'}}
                  DUE={[50]='1:80:aa'}
                  R.apply(50)
                ''')
                self.assertEqual(len(uirep.values(g.stock_calls)), expected)

    def test_sale_requires_both_replay_families_before_the_menu_or_script_can_pay(self):
        for mask, missing in ((4096, 'assets'), (8192, 'build'), (8192 + 1024, 'build')):
            with self.subTest(mask=mask):
                lua, g = lua_client()
                g.mask = mask
                lua.execute(r'''
                  calls=0
                  local yard=make_id('200')
                  local function confirm()
                   calls=calls+1
                   env.TransferMoneyToPlayer(70,yard,'sellship')
                  end
                  MENUS={{name='MapMenu',buttonSellShips=confirm,
                    contextMenuData={totalprice=70,shipyard=yard,ships={{make_id('100'),{}}}}}}
                  B=new_build({mask=mask})
                  B.frame(40)
                  MENUS[1].buttonSellShips()
                  B.with_scope('script.sell',confirm)
                ''')
                self.assertEqual(g.calls, 0)
                self.assertFalse(uirep.values(g.stock_calls))
                self.assertFalse(uirep.values(g.build_added))
                for name in ('MapMenu.buttonSellShips', 'script.sell'):
                    self.assertTrue(any(f'op={name} why=needs_{missing}' in s for s in uirep.values(g.logs)))

    def test_only_the_native_linux_gate_still_captures_sales_without_a_native_selection(self):
        both = 4096 + 8192
        for platform, mask, expected in (('linux', 4096, [3]), ('linux', both, [3]), ('windows', both, [])):
            with self.subTest(platform=platform, mask=mask):
                lua, g = lua_client()
                g.host_os = platform
                g.mask = mask
                lua.execute(r'''
                  calls={}
                  gate.platform=function() return host_os end
                  gate.ui_build_add=function(...) calls[#calls+1]=select('#',...);return 1 end
                  MENUS={{name='MapMenu',buttonSellShips=function()
                   env.TransferMoneyToPlayer(70,make_id('200'),'sellship')
                  end}}
                  B=new_build({mask=mask})
                  B.frame(40)
                  MENUS[1].buttonSellShips()
                ''')
                self.assertEqual(uirep.values(g.calls), expected)

    def test_sale_accepts_exact_numeric_ids_and_encodes_the_yard_as_a_component(self):
        lua, g = lua_client()
        lua.execute(r'''
          local ffi=require('ffi')
          local q={totalprice=70,shipyard=200,ships={{100,{}}}}
          local menu={name='MapMenu',contextMenuData=q}
          function menu.buttonSellShips() env.TransferMoneyToPlayer(q.totalprice,q.shipyard,'sellship') end
          MENUS={menu}
          B=new_build()
          local add=gate.ui_build_add
          selections={}
          gate.ui_build_add=function(id,hex,scope,manifest)
           if manifest then
            assert(#manifest==16 and scope==1 and id==2)
            local words=ffi.new('uint64_t[2]')
            ffi.copy(words,manifest,16)
            selections[#selections+1]=tostring(words[0])..'/'..tostring(words[1])
           end
           return add(id,hex)
          end
          B.frame(40)
          price=X4LAN_UI_REPLAY_CORE.encode_call({70,200ULL,'sellship'},3,R.ctx)
          menu.buttonSellShips()
          env.ConvertIDTo64Bit=function(u) return tonumber(ids[u]) end
          q.ships[1][1]=make_id('100')
          menu.buttonSellShips()
          for _,bad in ipairs({0,-1,1.25,2^53,math.huge,0/0}) do
           q.ships[1][1]=bad
           menu.buttonSellShips()
          end
          q.ships[1][1]=100
          q.shipyard=2^53
          menu.buttonSellShips()
        ''')
        self.assertEqual(uirep.values(g.selections), ['200ULL/100ULL'] * 2)
        self.assertEqual(uirep.values(g.build_added), ['2:' + g.price] * 2)
        self.assertEqual(sum('why=incomplete_sale' in s for s in uirep.values(g.logs)), 7)

    def test_sale_capture_binds_the_exact_yard_and_all_eligible_hulls_without_changing_the_payment(self):
        lua, g = lua_client()
        lua.execute(r'''
          local ffi=require('ffi')
          local yard=make_id('200')
          local high=9007199254740993ULL
          -- The game requires a char pointer even when ffi.string gets an explicit size.
          local original_string=ffi.string
          ffi.string=function(p,n)
            assert(not ffi.istype('uint64_t[?]',p),'X4 requires a char pointer')
            return original_string(p,n)
          end
          local function row(id) return {id,{}} end
          local quoted={{100ULL,{'Equip'}},row(high),row(high+1ULL)}
          local menu={name='MapMenu',contextMenuData={totalprice=70,shipyard=yard,ships=quoted}}
          function menu.buttonSellShips() env.TransferMoneyToPlayer(70,yard,'sellship') end
          MENUS={menu}
          B=new_build()
          local add=gate.ui_build_add
          manifests={}
          gate.ui_build_add=function(id,hex,scope,manifest)
           if manifest then
            assert(id==2 and scope==1)
            local words=ffi.new('uint64_t[?]',#manifest/8)
            ffi.copy(words,manifest,#manifest)
            manifests[#manifests+1]={#manifest/8,tostring(words[0]),tostring(words[1]),tostring(words[2])}
           end
           return add(id,hex)
          end
          B.frame(40)
          price=X4LAN_UI_REPLAY_CORE.encode_call({70,yard,'sellship'},3,R.ctx)
          menu.buttonSellShips()
          local q=menu.contextMenuData
          q.shipyard=make_id('100');menu.buttonSellShips()
          q.shipyard=yard;q.ships=nil;menu.buttonSellShips()
          q.ships={{100ULL,{'Equip'}}};menu.buttonSellShips()
          q.ships={}
          for i=1,254 do q.ships[i]=row(high+i) end
          menu.buttonSellShips()
          q.ships[255]=row(high+255);menu.buttonSellShips()
          B.with_scope('script.buy',function() env.TransferMoneyToPlayer(7,yard,'refund') end)
        ''')
        self.assertEqual(len(uirep.values(g.manifests)), 2)
        self.assertEqual(uirep.values(g.manifests[1]), [3, '200ULL', '9007199254740993ULL', '9007199254740994ULL'])
        self.assertEqual(g.manifests[2][1], 255)
        self.assertEqual(uirep.values(g.build_added)[:2], ['2:' + g.price] * 2)
        self.assertEqual(len(uirep.values(g.build_added)), 3)  # two sale quotes plus the independent refund
        self.assertEqual(sum('why=incomplete_sale' in s for s in uirep.values(g.logs)), 4)
        self.assertEqual(uirep.values(g.notices), [g.X4LAN_UI_BUILD_CORE.SALE_INCOMPLETE])

    def test_script_sale_supplies_the_same_quote_for_one_hull(self):
        lua, g = lua_client()
        lua.execute(r'''
          local ffi=require('ffi')
          local high=9007199254740993ULL
          local convert=env.ConvertStringTo64Bit
          env.ConvertStringTo64Bit=function(v) return v=='9007199254740993' and high or convert(v) end
          local tools={gate=gate,C=C,env=env,ffi=ffi,slot_id=function(i) return i==1 and 100ULL or high end,
            saved_id=function(s) return s=='yard' and 200ULL or 300ULL end}
          C.SellPlayerShip=function(ship,yard) assert(yard==200ULL and (ship==100ULL or ship==300ULL or ship==high)) end
          env.GetTotalValue=function() return 500 end
          quotes={}
          gate.ui_build_add=function(id,hex,scope,list)
           assert(id==2 and scope==1 and #list==16)
           local ids=ffi.new('uint64_t[2]');ffi.copy(ids,list,#list)
           quotes[#quotes+1]=tostring(ids[0])..'/'..tostring(ids[1])
           return 1
          end
          local plan={{0,'sell','yard',1},{1,'sell','yard','ship'},{2,'sell','yard',2}}
          B=new_build({script=X4LAN_UI_BUILD_CORE.script(plan,40,tools)})
          B.frame(40);B.frame(41);B.frame(42)
        ''')
        self.assertEqual(uirep.values(g.quotes), ['200ULL/100ULL', '200ULL/300ULL', '200ULL/9007199254740993ULL'])
        self.assertIsNone(g.B.sale_ship)

    def test_sale_payment_needs_the_native_selection_and_other_payments_are_independent(self):
        lua, g = lua_client()
        lua.execute(r'''
          B=new_build()
          local pay=X4LAN_UI_REPLAY_CORE.encode_call
          local offer=assert(pay({500,make_id('200'),'sellship'},3,R.ctx))
          local other=assert(pay({500,make_id('200')},2,R.ctx))
          PARTS={aa=1,bb=1,cc=1,dd=1}
          STEPS={{'lua',2,offer,0,1},{'ran','SellPlayerShip'},{'done','batch seq=0 records=2'},
                 {'ran','SellPlayerShip skipped=already_sold'},{'done','batch seq=1 records=2'},
                 {'lua',2,offer,0,0},{'done','batch seq=2 records=1'},
                 {'lua',2,other,0,0},{'done','batch seq=3 records=1'}}
          DUE={[50]='1:80:aa;2:80:bb',[51]='1:80:cc',[52]='1:80:dd'}
          R.apply(50);R.apply(51);R.apply(52)
        ''')
        self.assertEqual(uirep.values(g.lua_done), ['1:1', '1:0', '1:1'])
        self.assertEqual(len(uirep.values(g.stock_calls)), 2)
        self.assertIn('sellship', uirep.values(g.stock_calls)[0])
        self.assertNotIn('sellship', uirep.values(g.stock_calls)[1])
        # Only the local unpaired quote gets a notice. The rejected second player has their own screen.
        self.assertEqual(uirep.values(g.notices), [g.X4LAN_UI_BUILD_CORE.SALE_REFUSED])

    def yard_of(self, lua, owner, money):
        """The yard 200 belongs to OWNER and its account holds MONEY credits (None: X4 says nothing)."""
        lua.globals().OWNER, lua.globals().HAS = owner, money
        lua.execute(r'''
          asked={}
          env.GetComponentData=function(id,key)
            if id==nil then return end   -- X4: 'Component 0 does not exist any more', and no answer
            assert(ids[id]=='200','not the yard: '..tostring(ids[id]))
            asked[#asked+1]=key
            if key=='owner' then return OWNER elseif key=='money' then return HAS end
            error('not asked: '..tostring(key))
          end
        ''')

    def test_a_sale_another_players_yard_cannot_pay_is_not_sent(self):
        # a yard of each name a player's company can have: in a friend's own view player 1's company has another one
        for owner in ('player', 'x4lan_player2'):
            for money, sent in ((0, 0), (69, 0), (None, 0), (70, 1), (5000, 1)):
                with self.subTest(owner=owner, money=money):
                    lua, g = lua_client()
                    self.yard_of(lua, owner, money)
                    lua.execute(r'''
                      yard=make_id('200')
                      MENUS={{name='MapMenu',contextMenuData={totalprice=70,shipyard=yard,ships={{make_id('100'),{}}}},
                        buttonSellShips=function() env.TransferMoneyToPlayer(70,yard,'sellship') end}}
                      B=new_build()
                      B.frame(40)
                      MENUS[1].buttonSellShips()
                      -- the ships behind it, as the gate tells them in the next frame
                      if #build_added==0 then BUILD_ROWS='40:SellPlayerShip:unquoted_ship\n40:SellPlayerShip:unquoted_ship' end
                      B.frame(41)
                    ''')
                    self.assertEqual(len(uirep.values(g.build_added)), sent)
                    self.assertEqual(uirep.values(g.stock_calls), [])
                    self.assertEqual(uirep.values(g.notices), [] if sent else [g.X4LAN_UI_BUILD_CORE.SALE_YARD_SHORT])
                    self.assertEqual(sum('SALE_YARD_SHORT tick=40 slot=1 at=click count=1 ' in s for s in uirep.values(g.logs)), 1 - sent)

    def test_the_seller_reads_why_a_yard_without_money_buys_nothing_and_no_other_line(self):
        # on, as it ships: this line alone, at the click and at the apply; off: the older lines of a sale that was not sent. The gate's word for the ships is its own (sale530-0595w16s-c read 'unquoted_ship').
        self.assertIn('uibuild_note(c->name, "unquoted_ship")', (ENGINE/'presentation/ui/menus/ui_build/decide.h').read_text(encoding='utf-8'))
        core = lua_client()[1].X4LAN_UI_BUILD_CORE
        self.assertIs(core.SALE_YARD_SHORT_SAID, True)
        # the owner's words; the chat takes 'Multiplayer: ' off and begins with a capital (the replay core's S.say)
        words = ('That yard belongs to another player and does not have enough money for this sale. Nothing was sold. '
                 'Its owner can raise the money the station keeps.')
        self.assertEqual(core.SALE_YARD_SHORT, 'Multiplayer: t' + words[1:])
        for said in (False, True):
            with self.subTest(said=said):
                lua, g = lua_client()
                self.yard_of(lua, 'x4lan_player2', 0)
                g.SAID = said
                lua.execute(r'''
                  X4LAN_UI_BUILD_CORE.SALE_YARD_SHORT_SAID=SAID
                  yard=make_id('200');chat={}
                  MENUS={{name='MapMenu',contextMenuData={totalprice=70,shipyard=yard,ships={{make_id('100'),{}}}},
                    buttonSellShips=function() env.TransferMoneyToPlayer(70,yard,'sellship') end}}
                  B=new_build()
                  R.say=function(text) chat[#chat+1]=text end
                  B.frame(40);MENUS[1].buttonSellShips()
                  BUILD_ROWS='40:SellPlayerShip:unquoted_ship';B.frame(41)
                  clicks=#chat
                  PARTS={aa=1}
                  STEPS={{'lua',2,assert(X4LAN_UI_REPLAY_CORE.encode_call({70,yard,'sellship'},3,R.ctx)),0,1},{'ran','SellPlayerShip skipped=unpaid'},{'done','batch'}}
                  DUE={[60]='1:80:aa'};R.apply(60)
                ''')
                core = g.X4LAN_UI_BUILD_CORE
                self.assertEqual(g.clicks, 1)
                self.assertEqual(uirep.values(g.chat), [core.SALE_YARD_SHORT] * 2 if said else [core.SALE_INCOMPLETE, core.SALE_REFUSED])
                self.assertEqual(uirep.values(g.stock_calls), [])

    def test_a_yard_of_x4s_own_companies_is_not_asked_for_its_money(self):
        for owner in ('argon', 'x4lan_players', None):
            with self.subTest(owner=owner):
                lua, g = lua_client()
                self.yard_of(lua, owner, 0)
                lua.execute(r'''
                  B=new_build()
                  local offer=assert(X4LAN_UI_REPLAY_CORE.encode_call({500,make_id('200'),'sellship'},3,R.ctx))
                  PARTS={aa=1}
                  STEPS={{'lua',2,offer,0,1},{'ran','SellPlayerShip'},{'done','batch seq=0 records=2'}}
                  DUE={[50]='1:80:aa'}
                  R.apply(50)
                ''')
                self.assertEqual(len(uirep.values(g.stock_calls)), 1)
                self.assertEqual(uirep.values(g.asked), ['owner', 'money'])
                rows = [s for s in uirep.values(g.logs) if 'SALE_YARD' in s]
                self.assertEqual(rows, [] if owner else ['SALE_YARD tick=50 slot=1 at=apply owner=unread why=nil answer=sold'])

    def test_the_yards_money_is_read_again_at_the_apply_for_every_player(self):
        # two players sell there in one step: the yard has enough for the first alone
        lua, g = lua_client()
        self.yard_of(lua, 'x4lan_player3', 900)
        lua.execute(r'''
          env.TransferMoneyToPlayer=function(a,id,why) stock_calls[#stock_calls+1]=a;HAS=HAS-a end
          B=new_build()
          local offer=assert(X4LAN_UI_REPLAY_CORE.encode_call({500,make_id('200'),'sellship'},3,R.ctx))
          PARTS={aa=1,bb=1,cc=1}
          local function short() return {'lua',2,offer,0,1} end
          STEPS={short(),{'ran','SellPlayerShip'},{'done','batch seq=0 records=2'},
                 short(),{'ran','SellPlayerShip skipped=unpaid'},{'done','batch seq=0 records=2'},
                 short(),{'ran','SellPlayerShip skipped=unpaid'},{'ran','SellPlayerShip skipped=unpaid'},{'done','batch seq=1 records=3'}}
          DUE={[50]='1:80:aa;2:80:bb',[51]='1:80:cc'}
          R.apply(50);told=#notices;R.apply(51)
        ''')
        self.assertEqual(uirep.values(g.stock_calls), [500])
        self.assertEqual(uirep.values(g.lua_done), ['1:1', '2:0', '1:0'])
        self.assertEqual(g.told, 0)   # the second player has their own screen
        self.assertEqual(uirep.values(g.notices), [g.X4LAN_UI_BUILD_CORE.SALE_YARD_SHORT])   # one line, not one a ship
        self.assertEqual(uirep.values(g.x4_errors), [])
        self.assertEqual([s for s in uirep.values(g.logs) if 'SALE_YARD ' in s], [
            'SALE_YARD tick=50 slot=1 at=apply owner=x4lan_player3 price=500 has=900 answer=sold',
            'SALE_YARD tick=50 slot=2 at=apply owner=x4lan_player3 price=500 has=400 answer=refused',
            'SALE_YARD tick=51 slot=1 at=apply owner=x4lan_player3 price=500 has=400 answer=refused'])
        rows = [s for s in uirep.values(g.logs) if 'SALE_YARD_SHORT' in s and 'text=' not in s]
        self.assertEqual(rows, [
            'SALE_YARD_SHORT tick=50 slot=2 at=apply count=1 insufficient_funds source=station requested=500 available=400',
            'SALE_YARD_SHORT tick=51 slot=1 at=apply count=2 insufficient_funds source=station requested=500 available=400'])

    def test_explicitly_declined_sale_payment_stops_handover_and_a_new_attempt_can_succeed(self):
        lua, g = lua_client()
        lua.execute(r'''
          local calls=0
          env.TransferMoneyToPlayer=function(a,id,why)
           assert(why=='sellship')
           calls=calls+1
           if calls==1 then return false end
          end
          B=new_build()
          local offer=assert(X4LAN_UI_REPLAY_CORE.encode_call({500,make_id('200'),'sellship'},3,R.ctx))
          PARTS={aa=1,bb=1}
          STEPS={{'lua',2,offer,0,1},{'ran','SellPlayerShip skipped=unpaid'},
                 {'ran','SellPlayerShip skipped=unpaid'},{'done','batch seq=0 records=3'},
                 {'lua',2,offer,0,1},{'ran','SellPlayerShip'},{'done','batch seq=0 records=2'}}
          DUE={[50]='1:80:aa;2:80:bb'}
          R.apply(50)
        ''')
        self.assertEqual(uirep.values(g.lua_done), ['1:0', '2:1'])
        self.assertTrue(any('TransferMoneyToPlayer skipped=payment_refused' in s for s in uirep.values(g.logs)))
        self.assertEqual(uirep.values(g.notices), [g.X4LAN_UI_BUILD_CORE.SALE_REFUSED])

    def test_the_receipt_joins_the_replays_and_carries_the_wallet(self):
        lua, g = lua_client()
        lua.execute("B=new_build();MONEY=12345;receipt=R.frame(60)")
        self.assertTrue(g.receipt.endswith('|UIBUILD_1:60:0:0:M12345'), g.receipt)
        lua.execute("BUILD_ROWS='61:InstallWeaponMod:inventory,62:batch:queue_full';R.frame(62);BUILD_ROWS='63:RemoveBuildStorage:factions';R.frame(63)")
        logs = uirep.values(g.logs)
        self.assertTrue(any('UI_BUILD_REFUSED tick=61 op=InstallWeaponMod why=inventory' in line for line in logs))
        self.assertTrue(any('UI_BUILD_REFUSED tick=62 op=batch why=queue_full' in line for line in logs))
        self.assertTrue(any('UI_BUILD_REFUSED tick=63 op=RemoveBuildStorage why=factions' in line for line in logs))
        self.assertEqual(uirep.values(g.notices), ['Multiplayer: InstallWeaponMod is not shared for your slot yet - nothing happened.'])
        lua.execute("R.frame(120)")
        self.assertTrue(any('UI_BUILD_STATUS tick=120 ui_build=armed' in line for line in uirep.values(g.logs)))

    def test_the_script_ops_call_the_stock_entries_in_a_commit_scope(self):
        lua, g = lua_client()
        lua.execute(r'''
          ffi=require('ffi')
          C.AddBuildTask6=function(station,def,macro,loadout,price,crew,immediate,name,info)
            stock_calls[#stock_calls+1]='AddBuildTask6:'..tostring(station)..'/'..macro..'/'..price..'/'..name;return BT6 or 0x58ULL end
          C.SetBuildTaskTransferredMoney=function(id,v) stock_calls[#stock_calls+1]='SetBuildTaskTransferredMoney:'..tostring(id)..'/'..v end
          C.ReserveBuildPlot=function(sector,faction,set,pos,x,y,z) stock_calls[#stock_calls+1]='ReserveBuildPlot:'..faction..'/'..set..'/'..x;return 0 end
          C.DismantleShipMod=function(id) stock_calls[#stock_calls+1]='DismantleShipMod:'..tostring(id) end
          C.AddPlayerMoney=function(n) stock_calls[#stock_calls+1]='AddPlayerMoney:'..n end
          tools={gate=gate,C=C,env=env,ffi={new=function(t,v) return {type=t,v=v} end,string=function(s) return s end},
            saved_id=function(s) return 'station:'..s end,slot_id=function(s) return 'ship:'..s end,slot_lua=function(s) return make_id(tostring(100*s)) end,
            loadout=function(station,macro) return 'loadout' end}
          plan={{0,'buy','000000000001b5af','ship_arg_s_scout_01_a_macro',90000,'Bought'},{1,'rename',2,'Two'},{2,'plot','0000000000000729',0,0,-150000,4},
            {3,'dismantle',1}}
          marks={}
          B=new_build({script=X4LAN_UI_BUILD_CORE.script(plan,40,tools),fund={tick=36,amount=2000000},local_mark=function(on) marks[#marks+1]=on end})
          for t=36,44 do R.frame(t) end
        ''')
        self.assertEqual(uirep.values(g.stock_calls), ['AddPlayerMoney:2000000', 'AddBuildTask6:station:000000000001b5af/ship_arg_s_scout_01_a_macro/90000/Bought',
                                                       'SetBuildTaskTransferredMoney:88ULL/90000', 'ReserveBuildPlot:player/factory/4000',
                                                       'DismantleShipMod:ship:1'])
        added = [a.split(':')[0] for a in uirep.values(g.build_added)]
        self.assertEqual(added, ['1', '3'])                    # the money inside the buy's scope, then the rename
        self.assertEqual(uirep.values(g.marks), [0, 1] * 4)
        logs = uirep.values(g.logs)
        self.assertTrue(any('UI_BUILD_FUND tick=36 amount=2000000 money=10000' in line for line in logs))
        self.assertTrue(any('UI_BUILD_SCRIPT tick=40 op=buy ok=true result=88ULL' in line for line in logs))
        with self.assertRaises(Exception):
            lua.eval("X4LAN_UI_BUILD_CORE.script({{0,'no_such_op'}},40,{})")
        # the sale (18 Nov): an op of this family, one commit scope as the map's "Sell ships" confirm is
        self.assertTrue(lua.eval("type(X4LAN_UI_BUILD_CORE.script({{0,'sell','st','sh'}},40,{})[40][1].call)=='function'"))
        # ...and the repair of a docked ship: the price, then the station's signal, in one scope
        self.assertTrue(lua.eval("type(X4LAN_UI_BUILD_CORE.script({{0,'repair','st','sh'}},40,{})[40][1].call)=='function'"))
        core = (ROOT/'tools/dev/native_gate_ui_build_core.lua').read_text(encoding='utf-8')
        repair = core[core.index("elseif op=='repair' then"):core.index("elseif op=='plot' then")]
        self.assertIn("S.with_scope('script.repair'", repair)
        self.assertLess(repair.index('TransferPlayerMoneyTo(price,station)'), repair.index("SignalObject(station,'repairs_initiate',lua,{100,{}})"))


PROBE_BUILD = r'''
  gate.ui_guard_pins=function() return 1 end
  gate.ui_guard=function(mask) ui_calls[#ui_calls+1]='guard:'..mask;return 1,280 end
  gate.ui_guard_refusals=function() return nil end
  gate.ui_guard_status=function() return 'ui_guard=live' end
  gate.runtime_ids_probe=function(on) ui_calls[#ui_calls+1]='mark:'..on end
  gate.ui_replay_push=function(op,hex) return 1 end
  gate.ui_replay_local=function() return 1 end
  gate.ui_replay_saved=function() return nil end
  gate.ui_build=function(factions) ui_calls[#ui_calls+1]='build:'..factions;if BARM then return 0,BARM end;return 1 end
  gate.ui_build_flush=function() return 0 end
  gate.ui_build_refusals=function() return nil end
  gate.ui_build_status=function() return 'ui_build=armed' end
  gate.ui_build_frame=function(t) return 'UIBUILD_1:'..t..':0:0' end
  GetPlayerMoney=function() return 10000 end
  local f=require('ffi')
  f.sizeof=function(name) return LAYOUT_SIZE and LAYOUT_SIZE[name] end
  f.offsetof=function(name,field) return LAYOUT_OFFSET and LAYOUT_OFFSET[name..'.'..field] end
  LAYOUT_SIZE={};LAYOUT_OFFSET={}
  for _,e in ipairs(X4LAN_UI_BUILD_CORE.LAYOUTS) do
    LAYOUT_SIZE[e[1]]=e[2]
    for field,at in pairs(e[3]) do LAYOUT_OFFSET[e[1]..'.'..field]=at end
  end
'''


class StationMenuTests(unittest.TestCase):
    """Display and order-block parts of the station menus (18 Nov): synthetic, no X4."""

    def test_plot_resize_warns_other_players_once_after_a_paid_plot_becomes_unpaid(self):
        lua, g = lua_client()
        lua.execute('''
          local K=X4LAN_UI_BUILD_CORE
          local size=2
          env.ConvertStringTo64Bit=tonumber
          env.ConvertIDTo64Bit=tonumber
          env.GetContainedStationsByOwner=function() return {100} end
          env.GetComponentData=function(id) if id==100 then return 200,'Depot' end return 'argon' end
          C.GetBuildPlotSize=function() return {x=size,y=1,z=1} end
          C.GetPaidBuildPlotSize=function() return {x=2,y=1,z=1} end
          C.GetBuildPlotPayment=function() return 200 end
          C.GetObjectPositionInSector=function() return {} end
          C.GetBuildPlotPrice=function() return size*100 end
          env.X4LAN_CHAT={notice=function(line) notices[#notices+1]=line end}
          local p={env=env,C=C,own_slot=1,log=log,menus=function() return {} end}
          local S={tick=10}
          assert(K.plot_paid_check(S,p,10)==0)
          K.applied(S,p,2,{'ExtendBuildPlot=1'})
          assert(S.plot_paid_at==25 and S.plot_resizer==2)
          size=3
          assert(K.plot_paid_check(S,p,25)==1)
          assert(K.plot_paid_check(S,p,40)==0)
          size=2
          assert(K.plot_paid_check(S,p,55)==0)
          size=3
          K.applied(S,p,1,{'ExtendBuildPlot=1'})
          assert(K.plot_paid_check(S,p,70)==1)
        ''')
        self.assertEqual(list(g.notices.values()), ['Player 2 enlarged the plot of Depot: 100 Cr of it is not bought yet.'])

    def test_a_plot_check_asks_for_ffi_no_second_time(self):
        """X4 lays one more check round every engine call of the script state at each require('ffi')."""
        for kept in (True, False):
            lua, g = lua_client()
            lua.globals().KEPT = kept
            again = lua.execute('''
              local K=X4LAN_UI_BUILD_CORE
              local lib,stock,asked=require('ffi'),require,0
              require=function(name,...) if name=='ffi' then asked=asked+1 end return stock(name,...) end
              K.ffi,K.ffi_kept,K.ffi_again=KEPT and lib or nil,0,0
              env.ConvertStringTo64Bit=tonumber
              env.ConvertIDTo64Bit=tonumber
              env.GetContainedStationsByOwner=function() return {100,101} end
              env.GetComponentData=function(id) if id<200 then return 200,'Depot' end return 'argon' end
              C.GetBuildPlotSize=function() return {x=2,y=1,z=1} end
              C.GetPaidBuildPlotSize=function() return {x=2,y=1,z=1} end
              C.GetBuildPlotPayment=function() return 200 end
              C.GetObjectPositionInSector=function() return {} end
              C.GetBuildPlotPrice=function() return 200 end
              local out=K.plot_paid_scan({env=env,C=C})
              K.plot_paid_scan({env=env,C=C})
              require=stock
              assert(out['100'].fully and out['101'].fully)
              assert(K.ffi_again==asked and K.ffi_kept+K.ffi_again==2*(#K.PLOT_PAID_CDEFS+2))
              return asked
            ''')
            self.assertEqual(again, 0 if kept else 18)

    def test_plot_pick_distinguishes_local_failure_from_finishing_placement(self):
        lua, g = lua_client()
        lua.execute("""
          picks=0
          map={name='MapMenu',shown=true,mode='selectbuildlocation',plotData={active=true,sector=5001},holomap=99}
          C.IsCurrentBuildMapPlotValid=function(h) assert(h==99);return false end
          map.onRenderTargetSelect=function(kind)
            picks=picks+1
            if kind=='error' then error('pick failed') end
            if kind=='placed' then map.plotData.active=nil end
            return kind,nil,3
          end
          MENUS={map};B=new_build();B.frame(31);B.frame(32)
        """)
        self.assertEqual(lua.eval("map.onRenderTargetSelect('invalid')"), ('invalid', None, 3))
        self.assertFalse(lua.eval("pcall(map.onRenderTargetSelect,'error')")[0])
        self.assertEqual(lua.eval("map.onRenderTargetSelect('placed')"), ('placed', None, 3))
        lua.execute("map.onRenderTargetSelect('other')")
        self.assertEqual(g.picks, 4)
        rows = [s for s in uirep.values(g.logs) if s.startswith('UI_BUILD_PLOT_PICK ')]
        self.assertEqual([r.split('status=')[1].split()[0] for r in rows], ['invalid_location', 'error', 'placement_ended'])
        self.assertIn('pick failed', rows[1])

    def test_the_station_page_shows_a_builder_when_x4_has_noted_it(self):
        """A player's game, 28 Dec: the page opened again in the click and was drawn at the order's landing; the ship became the
        station's builder a turn of its script later, the page said 'none', and a second one was hired for the fee once more."""
        lua, g = lua_client()
        lua.execute("""
          local now,num=100,0
          env.getElapsedTime=function() return now end
          C.GetNumAssignedConstructionVessels=function(id) assert(id==77);return num end
          local page={name='StationConfigurationMenu',shown=true,buildstorage=77,constructionvessels={}}
          MENUS={page};B=new_build();drawn={}
          -- the stock page's own onUpdate: a redraw counts the builders
          local function step(tick)
            now=now+0.02;B.frame(tick)
            if page.refresh and page.refresh<now and not page.noupdate then
              page.refresh=nil;page.constructionvessels={}
              for i=1,num do page.constructionvessels[i]=i end
              drawn[#drawn+1]=tick..':'..num
            end
          end
          step(40)
          page.refresh=now-1;step(41)                   -- the order landed: the menus' catch-up draws the page at once
          step(42);num=1;page.noupdate=true;step(43)    -- the ship is noted now; the player holds a slider
          page.noupdate=false;step(44);step(45);step(46)
          page.contextMode={};num=0;step(47);page.contextMode=nil;step(48);step(49)
          page.activatemap=true;num=2;step(50);page.activatemap=false;page.shown=false;step(51)
          page.shown=true;page.constructionvessels={1};num=3
          local stock=page;stock.buildstorage=0;step(52)   -- a plot without a build storage is not asked
          text=table.concat(drawn,' ')
        """)
        self.assertEqual(g.text, '41:0 44:1 48:0')
        rows = [r for r in uirep.values(g.logs) if 'BUILDERS' in r or 'MENU_ERROR' in r]
        self.assertEqual(rows, ['UI_BUILD_BUILDERS tick=44 shown=0 now=1', 'UI_BUILD_BUILDERS tick=48 shown=1 now=0'])

    def test_the_menus_read_a_plot_with_the_size_that_is_on_its_way(self):
        """Players' games, 29 Dec: the slider jumped back to the size from before, the growth was drawn and added again, and past
        20 km X4 throws the station's build menu away for good."""
        lua, g = lua_client()
        lua.execute("""
          env.ConvertStringTo64Bit=function(s) return s end
          env.GetComponentData=function(id,what) assert(id=='77' and what=='owner');return 'x4lan_player2' end
          C.GetMinimumBuildPlotSize=function(id) return {x=1000,y=9000,z=0} end
          C.GetMinimumBuildPlotCenterOffset=function(id) return {x=0,y=500,z=0} end
          C.GetBuildPlotPayment=function(id) return 100 end
          C.GetBuildPlotPrice=function(sector,position,x,y,z,owner) assert(sector==5 and owner=='x4lan_player2');return (x+y+z)/10 end
          local function stock(station,plots,map)
            read=(read or 0)+1;with=tostring(plots)..'/'..tostring(map)
            return {sector=5,position={},isinownedspace=true,fullypaid=true,price=0,affordable=true,size={x=4,y=4,z=4},
                    dimensions={posX=2,negX=2,posY=2,negY=2,posZ=2,negZ=2},minimumdimensions={posX=1}}
          end
          env.Helper={getPlotData=stock}
          local function look()
            local d=env.Helper.getPlotData('77',nil,9)
            local o=d.dimensions
            return table.concat({o.posX,o.negX,o.posY,o.negY,o.posZ,o.negZ,d.size.x,d.size.y,d.size.z,d.price,tostring(d.affordable),tostring(d.fullypaid),d.minimumdimensions.posX},' ')
          end
          B=new_build();B.frame(40)
          before=look()                                  -- a gate without the method: the stock record
          gate.ui_build_plot=function(id,...) asked=id..' '..table.concat({...},' ');return unpack(PLOT) end
          PLOT={0,2000,2000,2000,2000,2000,2000};B.frame(41);B.frame(42);stands=look()
          PLOT={1,2000,12000,2500,2000,2000,2500};MONEY=1000;way=look()
          PLOT={2,2000,18000,2000,2000,2000,2000};cut=look()
          PLOT={nil};off=look()
          first=env.Helper.getPlotData;B.frame(43);same=env.Helper.getPlotData==first
          B=new_build();B.frame(44);read=0;PLOT={1,2000,12000,2500,2000,2000,2500};MONEY=1000;again=look();once=read
          env.Helper.getPlotData=function(...) mod=true;return stock(...) end;B.frame(45);after_mod=look()
        """)
        stock = '2 2 2 2 2 2 4 4 4 0 true true 1'
        self.assertEqual((g.before, g.stands, g.off), (stock, stock, stock))
        self.assertEqual(g.way, '2 2 12 2 3 2 4 14 5 2200 false false 1')
        self.assertEqual((g.again, g.once, g.after_mod, g.mod), (g.way, 1, g.way, True))
        self.assertEqual(g.cut, '2 2 18 2 2 2 4 20 4 2700 false false 1')
        self.assertEqual((g.asked, g['with'], g.same), ('77 1000 5000 0 500 4000 0', 'nil/9', True))
        self.assertEqual([r for r in uirep.values(g.logs) if 'MENU_ERROR' in r], [])

    def test_a_page_that_does_not_count_again_is_drawn_once(self):
        lua, g = lua_client()
        lua.execute("""
          env.getElapsedTime=function() return 5 end
          C.GetNumAssignedConstructionVessels=function() return 1 end
          local page={name='StationConfigurationMenu',shown=true,buildstorage=77,constructionvessels={}}
          MENUS={page};B=new_build();asked=0
          for tick=1,20 do B.frame(tick);if page.refresh then asked=asked+1;page.refresh=nil end end
        """)
        self.assertEqual(g.asked, 1)

    def test_the_box_of_a_plot_follows_every_change_that_lands_while_a_person_drags(self):
        lua, g = lua_client()
        lua.execute("""
          K=X4LAN_UI_BUILD_CORE;now=0;boxes,records=0,0
          env.getElapsedTime=function() return now end
          C.UpdateConstructionMapBuildPlot=function(id) assert(id==31);boxes=boxes+1 end
          page={name='StationConfigurationMenu',shown=true,holomap=31,plotData={component=4242ULL},updatePlotData=function() records=records+1 end}
          MENUS={page};B=new_build({local_mark=function() end})
          p={env=env,gate=gate,own_slot=1,C=C,log=log,menus=function() return MENUS end}
          seen={}
          for tick=1,5 do   -- five steps of a slider, 0.3 s apart: the box each time, the page's own record not yet
            now=now+0.3;K.applied(B,p,1,{'ExtendBuildPlot=1'});B.frame(tick);seen[#seen+1]=boxes..'/'..records
          end
          B.frame(6);seen[#seen+1]=boxes..'/'..records          -- nothing landed: nothing drawn
          now=now+0.5;B.frame(7);seen[#seen+1]=boxes..'/'..records
          page.holomap=0;K.applied(B,p,1,{'ExtendBuildPlot=1'});B.frame(8);seen[#seen+1]=boxes..'/'..records   -- no picture open
          seen=table.concat(seen,' ')
        """)
        self.assertEqual(g.seen, '1/0 2/0 3/0 4/0 5/0 5/0 5/1 5/1')
        self.assertEqual([r for r in uirep.values(g.logs) if 'plot_box' in r], [])

    def test_failed_guest_scope_never_pays_a_plot_as_the_host(self):
        lua, g = lua_client()
        lua.execute("""
          local K=X4LAN_UI_BUILD_CORE
          paid=false
          local p={own_slot=2,env=env,gate=gate,local_mark=function(v) mark=v end,present=function() return false end}
          ok,why=K.as_click(p,function() paid=true end)
          env.getElapsedTime=function() return 1 end
          B=new_build({local_mark=p.local_mark});B.plot_settle=0.1;LOCAL=0;B.frame(40)
        """)
        self.assertEqual((g.ok, g.why, g.paid, g.mark), (False, 'no_player_scope', False, 1))
        self.assertIn('UI_BUILD_MENU_ERROR tick=40 plot why=not_local', uirep.values(g.logs))

    def test_new_plot_waits_for_a_shared_identity_before_the_maps_automatic_payment(self):
        lua, g = lua_client()
        lua.execute("""
          K=X4LAN_UI_BUILD_CORE;S={};paid=0;scope=false
          map={name='MapMenu',shown=true,mode='selectbuildlocation',plotData={}}
          map.updatePlotData=function(id) assert(scope and id==4242ULL);paid=paid+1 end
          p={env=env,gate=gate,own_slot=2,log=log,menus=function() return {map} end,
             local_mark=function() end,present=function(on) scope=on;return true end}
          gate.ui_replay_ref=function(id) assert(id=='4242');return '9210000000000000'..check end
          function reserve()
            check='00000000';K.applied(S,p,2,{'ReserveBuildPlot=4242'});K.plot_select(S,p)
          end
          reserve()
        """)
        self.assertEqual(g.paid, 0)
        lua.execute("check='01000000';K.plot_select(S,p);K.plot_select(S,p)")
        self.assertEqual((g.paid, g.scope), (1, False))
        lua.execute("reserve();map.plotData={};check='01000000';K.plot_select(S,p)")
        self.assertIn('how=selection_changed', uirep.values(g.logs)[-1])
        lua.execute("reserve();for i=1,10 do K.plot_select(S,p) end")
        self.assertIsNone(g.S.plot_select)
        self.assertIn('how=unmapped', uirep.values(g.logs)[-1])
        self.assertEqual(g.paid, 1)

    def test_the_overview_draws_again_when_its_own_call_landed_after_a_draw(self):
        lua, _ = lua_client()
        out = lua.eval(r'''(function()
          local K=X4LAN_UI_BUILD_CORE
          local now=10
          local drawn,setup={},0
          local menu={name='StationOverviewMenu',shown=true,updateExpandedNode=function() drawn[#drawn+1]='node' end,
            display=function() drawn[#drawn+1]='whole' end,setupFlowchartData=function() setup=setup+1 end}
          local p={menus=function() return {menu} end,env={getElapsedTime=function() return now end}}
          local S,R={},{}
          K.overview_frame(S,p,R,now)                       -- the menu's draw functions are noted from here on
          menu.updateExpandedNode();R.applied_station=1      -- a ticked box: the menu drew its node, the call landed 0.2 s later
          now=10.2;K.overview_frame(S,p,R,now)
          local first=tostring(menu.refreshnode)..'/'..tostring(menu.refresh)
          menu.refreshnode=nil;now=20;R.applied_station=2    -- a slider's step long after any draw: no draw is asked for
          K.overview_frame(S,p,R,now)
          local second=tostring(menu.refreshnode)..'/'..tostring(menu.refresh)
          menu.display();now=20.1;R.applied_station=3        -- the trade wares' Confirm drew the whole chart
          K.overview_frame(S,p,R,now)
          local third=tostring(menu.refreshnode)..'/'..tostring(menu.refresh)..'/'..setup
          menu.shown=false;R.applied_station=4;K.overview_frame(S,p,R,now)
          return first..' '..second..' '..third..' '..table.concat(drawn,',')
        end)()''')
        self.assertEqual(out, '10.2/nil nil/nil nil/true/1 node,whole')

    # A station page whose calls run DELAY steps after they were made, as in a session. The page of a product that is bought too
    # writes its buy limit while it draws (as X4's does); a call that has run makes K.overview_frame draw it again.
    OVERVIEW_WORLD = r'''
      K=X4LAN_UI_BUILD_CORE;now=10;step=0;queue={};calls=0;world={buy=300,sell=900,stock=1000,price=50,on=true};draws=0;said={}
      local function order(name,f) calls=calls+1;queue[#queue+1]={at=step+DELAY,f=f} end
      Cw={GetContainerBuyLimit=function() return math.min(world.buy or 200,world.cap or 1000) end,GetContainerSellLimit=function() return world.sell end,
        HasContainerBuyLimitOverride=function() return world.buy~=nil end,HasContainerSellLimitOverride=function() return true end,
        GetContainerWareIsBuyable=function() return world.on end,GetContainerWareIsSellable=function() return true end}
      node={properties={slider1=300,slider2=900,max=1000},customdata={nodedata={ware='w'}}}
      function node:updateSlider1(v) self.properties.slider1=v end
      function node:updateSlider2(v) self.properties.slider2=v end
      H={}
      local function cell(start) return {type='slidercell',id=1,properties={min=0,max=1000,start=start}} end
      function H.setBuyLimit(m,c,w,v) order('buy',function() world.buy=v;world.on=true end);node:updateSlider1(world.buy) end
      function H.setSellLimit(m,c,w,v) order('sell',function() world.sell=v end);node:updateSlider2(world.sell) end
      function H.clearBuyLimit() order('clear',function() world.buy=nil end) end
      function H.clearSellLimit() end
      function H.slidercellBuyLimitOverride(m,c,w,v) H.setBuyLimit(m,c,w,v) end
      function H.slidercellStorageLevelOverride(m,c,w,v) order('stock',function() world.stock=v;world.sell=math.min(world.sell,v) end) end
      function H.slidercellStorageWarePriceOverride(c,w,b,v) order('price',function() world.price=v end) end
      function H.checkboxStorageLevelOverride() end
      function H.checkboxStorageWarePriceOverride() end
      function H.onSliderChangedLSOStorageNode(c,n,d,i,v) order('drag',function() world.buy=v end) end
      function H.updateLSOStorageNode(m,n,c,w) n:updateSlider1(world.buy);n:updateSlider2(world.sell) end
      function H.onExpandLSOStorageNode(m,c,_,t,_,d)
        draws=draws+1;t.button=world.on and 'remove' or 'create'
        if world.on then H.setBuyLimit(m,c,d.ware,math.max(1,Cw.GetContainerBuyLimit())) end
        H.LSOStorageNodeBuySlider={ware=d.ware,widget=cell(world.buy)};H.LSOStorageNodeSellSlider={ware=d.ware,widget=cell(world.sell)}
        t.rows={{rowdata='autostorageslider',cell(world.stock)},{rowdata='autobuylimitslider',H.LSOStorageNodeBuySlider.widget},
          {rowdata='autoselllimitslider',H.LSOStorageNodeSellSlider.widget},{rowdata='autobuypriceslider',cell(world.price)}}
      end
      function H.buttonStorageBuyProductWare(m,c,w)      -- the page's 'remove buy offer': its two calls, then it is drawn at once
        H.clearBuyLimit(m,c,w);order('off',function() world.on=false end);m.updateExpandedNode()
      end
      page={name='StationOverviewMenu',shown=true,expandedNode=node,table={},updateExpandedNode=function()
        H.onExpandLSOStorageNode(page,7,nil,page.table,nil,node.customdata.nodedata) end,display=function() end}
      told={}
      p={C=Cw,log=function(t) said[#said+1]=t end,menus=function() return {page} end,env={Helper=H,getElapsedTime=function() return now end,GetCurRealTime=function() return now end,
        GetWareProductionLimit=function() return 1000 end,SetSliderCellValue=function(id,v) told[#told+1]=v end}}
      S,R={},{applied_station=0}
      function run(steps)
        for _=1,steps do
          step=step+1;now=now+0.05
          while queue[1] and queue[1].at<=step do table.remove(queue,1).f();R.applied_station=R.applied_station+1 end
          K.overview_frame(S,p,R,now,step)
          H.updateLSOStorageNode(page,node,7,'w')
          if page.refreshnode and page.refreshnode<now then page.refreshnode=nil;page.updateExpandedNode() end
        end
      end
      run(1);page.updateExpandedNode()
    '''

    # The research page's tab (row 413). X4's own two functions in short: the top bar's condition and the station pages'
    # side bar, both asking X4's one player. books: the slots whose player's book holds the value of the story.
    RESEARCH_WORLD = r'''
      K=X4LAN_UI_BUILD_CORE
      K.research_tab={asked=0,book=0,refused=0};books={};answer1=false;here={[1]=true,[2]=true,[3]=true}
      H={rightSideBar={{mode='logical'},{mode='research',canresearch=true},{mode='terraforming',canterraform=true}}}
      Cr={CanResearch=function() return answer1 end,IsHQ=function(id) return id==7 end}
      function H.checkTopLevelConditions(entry)
        if entry.demo~=nil then return false end
        if entry.canresearch~=nil and entry.canresearch~=Cr.CanResearch() then return false end
        return true
      end
      function H.createRightSideBar(menu,frame,container,condition)
        if condition=='broken' then error('the page broke',0) end
        local shown={}
        for _,entry in ipairs(H.rightSideBar) do
          local display=true
          if entry.canresearch~=nil then display=container==7 and Cr.CanResearch() end
          if display then shown[#shown+1]=entry.mode end
        end
        return table.concat(shown,','),condition
      end
      stock_list=H.rightSideBar
      function arm(slot,companies)
        S,p={},{own_slot=slot,companies=companies,C=Cr,log=function() end,
          gate={ui_inventory_player=function(k) return here[k] and '90'..k or nil end},
          env={Helper=H,ConvertStringToLuaID=function(id) return 'lua'..id end,GetComponentData=function(id) return id==7 or id==8 end,
            GetNPCBlackboard=function(who,key)
              assert(key=='$x4ep1_hq_research_unlocked',key)
              return books[tonumber(who:match('^lua90(%d)$'))]
            end}}
        K.research_arm(S,p)
      end
      tab={id='research',canresearch=true}
      function bar(id,condition) return (H.createRightSideBar({},{},id,condition)) end
    '''

    def research(self, slot, companies, books=(), player1=False):
        lua, g = lua_client()
        lua.execute(self.RESEARCH_WORLD)
        for k in books:
            g.books[k] = 1
        g.answer1 = player1
        lua.execute('arm(%d,{%s})' % (slot, ','.join("'%s'" % c for c in companies)))
        self.assertTrue(g.S.research_armed)
        return lua, g

    def test_the_research_tab_asks_the_books_of_this_players_company(self):
        own, shared = ('player', 'x4lan_player2', 'x4lan_player3'), ('player',) * 3
        group = ('player', 'x4lan_player2', 'x4lan_player2')
        for slot, companies, books, player1, offered in (
                (2, own, (2,), False, True),        # the owner's case: their own story done, player 1 the server
                (3, own, (2,), False, False),       # another company's story is not this player's
                (1, own, (2,), False, False),
                (2, own, (), False, False),
                (2, own, (), True, True),           # what X4 offers stays
                (3, group, (2,), False, True),      # two players, one company
                (1, shared, (3,), False, True), (2, shared, (3,), False, True), (2, shared, (), False, False)):
            with self.subTest(slot=slot, companies=companies, books=books, player1=player1):
                lua, g = self.research(slot, companies, books, player1)
                self.assertEqual(lua.eval('H.checkTopLevelConditions(tab)'), offered)
                self.assertEqual(lua.eval("bar(7,true)"), 'logical,research,terraforming' if offered else 'logical,terraforming')
                by_book = offered and bool(books)
                self.assertEqual(tuple(g.K.research_tab[n] for n in ('asked', 'book', 'refused')),
                                 (2, 2 if by_book else 0, 2 if by_book and not player1 else 0))

    def test_the_research_tab_leaves_every_other_answer_to_x4(self):
        lua, g = self.research(2, ('player', 'x4lan_player2'), (2,))
        self.assertFalse(lua.eval('H.checkTopLevelConditions({canresearch=true,demo=true})'))   # its other conditions stand
        self.assertTrue(lua.eval("H.checkTopLevelConditions({id='map'})"))
        self.assertEqual(lua.eval('bar(8,true)'), 'logical,terraforming')       # a station of ours, no headquarters
        self.assertEqual(lua.eval('bar(9,true)'), 'logical,terraforming')       # somebody else's station
        self.assertTrue(lua.eval('tab.canresearch and stock_list[2].canresearch and H.rightSideBar==stock_list'))
        self.assertEqual(lua.eval("select(2,pcall(bar,7,'broken'))"), 'the page broke')
        self.assertTrue(lua.eval('H.rightSideBar==stock_list'))                 # also behind an error
        lua.execute('here={}')                                                  # no player there (a session that ended)
        self.assertFalse(lua.eval('H.checkTopLevelConditions(tab)'))
        lua.execute('S,p={},{env={Helper={}},C={},gate={}};K.research_arm(S,p)')   # a part of X4 missing: as before
        self.assertFalse(g.S.research_armed)

    def test_the_station_page_does_not_answer_its_own_draw_with_another_one(self):
        for delay in (1, 3, 8):
            with self.subTest(delay=delay):
                lua, g = lua_client()
                g.DELAY = delay
                lua.execute(self.OVERVIEW_WORLD)
                lua.execute('run(400)')
                self.assertEqual((g.draws, g.calls), (1, 0))   # the limit stood already: nothing sent, nothing drawn again
                self.assertEqual(g.said[1], 'UI_OVERVIEW_LIMITS on=true')

    def test_a_chosen_limit_stays_and_is_shown_while_its_call_is_on_the_way(self):
        lua, g = lua_client()
        g.DELAY = 6
        lua.execute(self.OVERVIEW_WORLD)
        lua.execute('''
          seen={}
          H.slidercellBuyLimitOverride(page,7,'w',650);page.updateExpandedNode()     -- drawn before the call has run
          first=H.LSOStorageNodeBuySlider.widget.properties.start
          for _=1,60 do run(1);seen[#seen+1]=node.properties.slider1 end
          wrong=0;for _,v in ipairs(seen) do if v~=650 then wrong=wrong+1 end end
        ''')
        self.assertEqual((g.first, g.wrong, g.world.buy, g.calls), (650, 0, 650, 1))

    def test_the_storage_and_price_sliders_and_the_nodes_own_mark_show_the_value_asked_last(self):
        lua, g = lua_client()
        g.DELAY = 6
        lua.execute(self.OVERVIEW_WORLD)
        lua.execute('''
          world.on=false
          H.slidercellStorageLevelOverride(page,7,'w',420);H.slidercellStorageWarePriceOverride(7,'w',true,61)
          H.onSliderChangedLSOStorageNode(7,node,{ware='w'},1,0);page.updateExpandedNode();run(1)
          a,b,c=page.table.rows[1][1].properties.start,page.table.rows[4][1].properties.start,node.properties.slider1
        ''')
        self.assertEqual((g.a, g.b, g.c), (420, 61, 1))

    def test_a_removed_buy_offer_stays_away(self):
        # The page is drawn right after the click, while its two calls are on their way and the world still buys the product:
        # what it writes then would bring the offer back (a player's note on 0.29.5.6, player 2). X4 writes at least 1, so
        # a limit of 0 in the world, set just now or held there by the storage, is never the value it writes.
        for delay in (1, 3, 8):
            for name, before in (('a limit', 'world.buy=300'), ('a limit of 0 set just now', 'world.buy=0'), ('no room', 'world.cap=0;page.updateExpandedNode();run(100)')):
                with self.subTest(delay=delay, world=name):
                    lua, g = lua_client()
                    g.DELAY = delay
                    lua.execute(self.OVERVIEW_WORLD)
                    lua.execute(before + ";was=calls;H.buttonStorageBuyProductWare(page,7,'w');run(200)")
                    self.assertEqual((g.world.on, g.world.buy, g.calls - g.was), (False, None, 2))
                    lua.execute("H.setBuyLimit(page,7,'w',250);H.buttonStorageBuyProductWare(page,7,'w');H.setBuyLimit(page,7,'w',40);run(200)")
                    self.assertEqual((g.world.on, g.world.buy), (True, 40))     # what the player asks for himself always goes out

    def test_the_page_is_drawn_again_however_late_its_call_lands(self):
        # An autosave stops the steps for seconds, a slow line takes more of them: the button kept its old word, and the
        # next click made the offer again instead of taking it away (rbo-green-0296f12-one, 29 Dec: a save of 4.2 s).
        for delay, held in ((6, 0), (26, 0), (6, 4.2), (1, 9)):
            with self.subTest(delay=delay, held=held):
                lua, g = lua_client()
                g.DELAY = delay
                lua.execute(self.OVERVIEW_WORLD)
                lua.execute(f"H.buttonStorageBuyProductWare(page,7,'w');now=now+{held};run(500);first=page.table.button..tostring(world.on);n=draws")
                self.assertEqual(g.first, 'createfalse')
                lua.execute("run(100);H.slidercellStorageWarePriceOverride(7,'w',true,61);run(500)")
                self.assertEqual(g.draws, g.n)                 # a slider's step long after it is no reason to draw

    def test_a_limit_the_world_refused_shows_the_worlds_value_again(self):
        lua, g = lua_client()
        g.DELAY = 6
        lua.execute(self.OVERVIEW_WORLD)
        lua.execute("world.on=false;H.setBuyLimit(page,7,'w',777);queue={};run(5);a=node.properties.slider1;run(60);b=node.properties.slider1;left=next(S.limits.asked)")
        self.assertEqual((g.a, g.b, g.left), (777, 300, None))
        lua.execute("back=0;for _,v in ipairs(told) do if v==300 then back=back+1 end end")
        self.assertEqual(g.back, 1)                            # the slider of the open table too

    def test_a_storage_level_that_has_run_moves_the_open_tables_other_sliders(self):
        lua, g = lua_client()
        g.DELAY = 3
        lua.execute(self.OVERVIEW_WORLD)
        lua.execute("world.on=false;run(100);H.slidercellStorageLevelOverride(page,7,'w',500);run(10);low=0;for _,v in ipairs(told) do if v==500 then low=low+1 end end")
        self.assertEqual((g.world.sell, g.low, g.draws), (500, 1, 1))   # without a draw

    def test_a_page_without_x4s_functions_is_left_alone(self):
        lua, g = lua_client()
        g.DELAY = 1
        lua.execute(self.OVERVIEW_WORLD)
        lua.execute("S={};said={};p.env.Helper.updateLSOStorageNode=nil;K.overview_frame(S,p,R,now)")
        self.assertIsNone(g.S.limits)
        self.assertEqual(g.said[1], 'UI_OVERVIEW_LIMITS on=false missing=updateLSOStorageNode')

    def test_the_own_new_plot_row_names_every_input_of_the_buy_licence_button(self):
        # When a second player cannot buy a plot licence, the clicking client logs the
        # menu's plot record after its own ReserveBuildPlot landed; another slot's plot logs nothing; slots 2, 3 and 8
        lua, _ = lua_client()
        out = lua.eval(r'''(function()
          local K=X4LAN_UI_BUILD_CORE
          local rows,lines={},{}
          local function client(own,mode)
            local map={name='MapMenu',shown=true,mode=mode,infoTableMode='plots',plotData={placed=false}}
            map.updatePlotData=function(id,_) map.plotData={component=id,placed=true,fullypaid=false,isinownedspace=true,affordable=false,price=52000} end
            map.refreshInfoFrame=function() end
            local env={getElapsedTime=function() return 1 end,ConvertStringTo64Bit=function(s) return 'id'..s end,GetPlayerMoney=function() return 40000 end}
            return {menus=function() return {map} end,env=env,own_slot=own,log=function(r) rows[#rows+1]=r end,
                    gate={ui_replay_local=function() return 1 end},local_mark=function() end,present=function() return true end},map
          end
          local function applied(p,slot,seen) local S={};K.applied(S,p,slot,seen);K.plot_select(S,p) end
          for _,own in ipairs({2,3,8}) do
            local p=client(own,'selectbuildlocation')
            applied(p,own,{'ReserveBuildPlot=1813990'})
            applied(p,1,{'ReserveBuildPlot=1813991'})               -- another player's plot: no row on this client
            p=client(own,nil)                                       -- the map left plot placement: said, nothing selected
            applied(p,own,{'ReserveBuildPlot=1813992'})
            p=client(own,'selectbuildlocation')                     -- X4 answered 0 at the apply
            applied(p,own,{'ReserveBuildPlot=0'})
          end
          return table.concat(rows,'\n')
        end)()''')
        rows = out.split('\n')
        self.assertEqual(len(rows), 9, out)
        for i, own in enumerate((2, 3, 8)):
            self.assertEqual(rows[3*i], f'UI_BUILD_PLOT slot={own} plot=1813990 how=selected component=id1813990 placed=true '
                             'fullypaid=false owned_space=true affordable=false price=52000 money=40000')
            self.assertIn(f'slot={own} plot=1813992 how=mode_nil component=nil placed=false', rows[3*i+1])
            self.assertIn(f'slot={own} plot=0 how=no_plot ', rows[3*i+2])

    def test_the_stock_plot_records_own_payment_is_this_players_captured_click(self):
        # 12 Dec 2026, the owner's game: player 2 placed a station plot in space nobody owns and its game stopped (161):
        # the stock Helper.getPlotData pays such a plot by itself (C.PayBuildPlotSize), and the plot's selection after
        # the apply ran it from the probe's frame on the clicking client alone. In the real order: the batch applies
        # (the apply's bypass: nothing captured), the families' frame selects the plot as the player's click: the
        # payment is captured (one record, sent to every client), never X4's own call; the menus' re-read the same;
        # not capturable: nothing runs. Slots 1, 2, 3 and 8.
        lua, _ = lua_client()
        out = lua.eval(r'''(function()
          local K=X4LAN_UI_BUILD_CORE
          local result={}
          local function client(own,capturable)
            local seen={}
            local mark,bypass,presented=1,true,false
            local gate={ui_replay_local=function() return (capturable and mark==0 and not bypass) and 1 or 0 end}
            local function pay(id)   -- the guard's hook as the native half answers: captured in a local phase, else X4's own call
              seen[#seen+1]=(gate.ui_replay_local()==1 and 'captured:' or 'native:')..tostring(id)..(presented and '/scope' or '')
            end
            local map={name='MapMenu',shown=true,mode='selectbuildlocation',infoTableMode='plots',plotData={placed=false},holomap=7}
            map.updatePlotData=function(id,_)   -- the stock record: space nobody owns, more than bought: it pays
              pay(id);map.plotData={component=id,placed=true,fullypaid=true,isinownedspace=false,affordable=true,price=0}
            end
            map.refreshInfoFrame=function() seen[#seen+1]='drawn' end
            local env={getElapsedTime=function() return 1 end,ConvertStringTo64Bit=function(s) return 'id'..s end,GetPlayerMoney=function() return 1 end}
            local p={menus=function() return {map} end,env=env,own_slot=own,log=function(r) seen[#seen+1]=r:match('how=(%S+)') end,gate=gate,
                     local_mark=function(on) mark=on end,present=own>1 and function(on) presented=on;return true end or nil,
                     C={UpdateMapBuildPlot=function() end}}
            local S={}
            K.applied(S,p,own,{'ReserveBuildPlot=4242'})          -- inside the apply: nothing of the menu runs
            seen[#seen+1]='applied'
            bypass=false                                           -- the apply is over: the families' part of the frame
            K.plot_select(S,p)
            K.plot_select(S,p)                                     -- once
            S.plot_settle=nil;K.as_click(p,K.plot_settled,S,p,2)  -- the menus read the plot again after a pay landed
            seen[#seen+1]='mark='..mark..(presented and '/open' or '')
            return table.concat(seen,',')
          end
          for _,own in ipairs({1,2,3,8}) do result[#result+1]=client(own,true) end
          result[#result+1]=client(2,false)
          return table.concat(result,' | ')
        end)()''')
        rows = out.split(' | ')
        self.assertEqual(rows[0], 'applied,captured:id4242,drawn,selected,captured:id4242,drawn,mark=1')
        for row in rows[1:4]:
            self.assertEqual(row, 'applied,captured:id4242/scope,drawn,selected,captured:id4242/scope,drawn,mark=1')
        self.assertEqual(rows[4], 'applied,unselected_not_local,mark=1')
        self.assertNotIn('native:', out)

    def test_a_station_call_is_named_by_what_it_changes(self):
        lua, _ = lua_client()
        K = lua.eval('X4LAN_UI_REPLAY_CORE')
        for what in ('SetContainerWarePriceOverride', 'AddTradeWare', 'SetMaxBudget', 'TransferPlayerMoneyTo(5,7)', 'UpdateSupplyOverrides',
                     'PauseProductionModule', 'SetContainerTradeRule'):
            self.assertTrue(K.station_call(what), what)
        for what in ('AddUITriggeredEvent(MapMenu,x)', 'CreateOrder3=1/1', 'SetOrderParam@1', 'clear', 'part', None):
            self.assertFalse(K.station_call(what), what)

    def test_assigning_and_removing_a_subordinate_are_open_when_their_calls_are_shared(self):
        lua, _ = lua_client()
        K = lua.eval('X4LAN_UI_BUILD_CORE')
        orders, queue, faction = 4, 128, 32768
        check = lua.eval('function(K,e,m) return (K.has_all(m,K.UNBLOCK[e])) end')
        for entry in ('InteractMenu.buttonAssignCommander', 'InteractMenu.orderAssignCommander'):
            self.assertTrue(check(K, entry, orders + queue), entry)
            self.assertFalse(check(K, entry, orders), entry)
        for entry in ('InteractMenu.buttonRemoveAssignment', 'MapMenu.buttonRemoveAssignment',
                      'InteractMenu.buttonAssignFleetUnitCommander', 'InteractMenu.buttonChangeFleetUnitAssignment'):
            self.assertTrue(check(K, entry, orders + queue + faction), entry)
            self.assertFalse(check(K, entry, orders + queue), entry)
        guard = K.GUARDS.InteractMenu.buttonAssignCommander
        table = lua.eval('function(f,v) return {fleetunit=f,x=v} end')
        self.assertEqual(guard(table(1, 0), 'trade'), 'fleet_unit')
        self.assertEqual(guard(table(None, 0), 'positiondefence'), 'position_defence')
        self.assertIsNone(guard(table(None, 0), 'trade'))
        # "Change assignment": open with the faction family; a fleet unit anywhere in it, the position defence and a
        # commander that cannot be read are refused
        entry = 'InteractMenu.buttonChangeAssignment'
        self.assertTrue(check(K, entry, orders + queue + faction), entry)
        self.assertFalse(check(K, entry, orders + queue), entry)
        guard = K.GUARDS.InteractMenu.buttonChangeAssignment
        menu = lua.eval('function(unit,ships,group) return {fleetunit=unit,shipswithcurrentcommander=ships,groupShips=group,componentSlot={component=7}} end')
        ships = lua.eval('{11,12}')
        self.assertEqual(guard(menu(1, ships, None), 'attack'), 'fleet_unit')
        self.assertEqual(guard(menu(None, ships, None), 'positiondefence'), 'position_defence')
        self.assertIsNone(guard(menu(None, ships, None), 'attack'))
        self.assertIsNone(guard(menu(None, None, lua.eval('{{component=11},{component=12}}')), 'attack'))
        self.assertEqual(guard(menu(None, None, lua.eval('{{component=11},{fleetunit=3}}')), 'attack'), 'fleet_unit')
        self.assertEqual(guard(menu(None, None, None), 'attack'), 'fleet_unit')          # no GetCommander to read here
        # a lost ship that waits to be built again and the position defence: refused where the gate does not claim their
        # calls, else X4's own way
        entries = [K.GUARDS.InteractMenu[name] for name in ('buttonAssignCommander', 'buttonChangeAssignment',
                                                            'buttonAssignFleetUnitCommander', 'buttonChangeFleetUnitAssignment')]
        unit = menu(1, ships, lua.eval('{{component=11},{fleetunit=3}}'))
        self.assertEqual({guard(unit, 'attack') for guard in entries}, {'fleet_unit'})
        self.assertEqual({guard(unit, 'positiondefence') for guard in entries}, {'position_defence'})
        lua.execute('X4LAN_UI_FACTION=X4LAN_UI_FACTION or {};X4LAN_UI_FACTION.whole=true')
        self.assertEqual({guard(unit, 'attack') for guard in entries}, {None})
        self.assertIsNone(entries[1](menu(None, None, None), 'attack'))
        self.assertEqual({guard(shown, 'positiondefence') for guard in entries for shown in (unit, menu(None, ships, None))}, {None})

    def test_a_formation_is_open_where_the_gate_claims_it(self):
        lua, _ = lua_client()
        K = lua.eval('X4LAN_UI_BUILD_CORE')
        guards = K.GUARDS.InteractMenu.buttonFormationShape, K.GUARDS.MapMenu.dropdownBehaviourFormation
        self.assertEqual([list(K.UNBLOCK[entry].values()) for entry in ('InteractMenu.buttonFormationShape', 'MapMenu.dropdownBehaviourFormation')],
                         [['faction'], ['faction']])
        self.assertEqual([guard(None, 'delta') for guard in guards], ['formation', 'formation'])
        lua.execute('X4LAN_UI_FACTION=X4LAN_UI_FACTION or {};X4LAN_UI_FACTION.whole=true')
        self.assertEqual([guard(None, 'delta') for guard in guards], [None, None])


class LongTransferTests(unittest.TestCase):
    """Long transfers (lockstep_ui_build.h uibuild_long, native_gate_ui_build_long; owner's game of 14 Dec 2026): the
    sender is told its plan is on the way and how far, that it was lost when the parts did not all arrive (the check, the
    stall sweep), and in long mode a change over the memory bounds names the numbers. The native half (sizes at and far
    over the old limit, a lost part, a byte changed, two players at once, the sweep, the join's wait) is tested in C:
    src/native/engine/test_lockstep_ui_construct.h test_ui_construct_long."""

    def session(self, extra='', own=1, long=None):
        lua, g = lua_client()
        if long is not None:
            lua.execute('LONG=%s' % ('true' if long else 'false'))
        lua.execute(r'''
          SENT=nil;SWEPT=0;TRANSFER=nil
          gate.ui_build_sent=function() local s=SENT;SENT=nil;if s then return s[1],s[2],s[3] end;return nil end
          gate.ui_build_sweep=function(t) local s=SWEPT;SWEPT=0;return s end
          gate.ui_build_transfer=function(slot) if TRANSFER then return TRANSFER[1],TRANSFER[2] end;return nil end
          R=new_session({mask=4096+8192+4})
          B=X4LAN_UI_BUILD_CORE.session{gate=gate,C=C,env=env,log=log,mask=4096+8192+4,replay=R,own_slot=%d,long=LONG,'''
                    .replace('own_slot=%d', 'own_slot=%d' % own) + r'''
            notify=function(text) notices[#notices+1]=text end,menus=function() return MENUS end}
        ''' + extra)
        return lua, g

    def test_a_plan_on_its_way_is_silent(self):
        # the owner's report of 19 Dec (player 2): 'there shouldn't be a banner when i send a station plan it should
        # just work': no line on the screen while a plan of any size is sent; rows only
        lua, g = self.session()
        lua.execute("SENT={420,7};B.frame(100)")
        lua.execute("TRANSFER={150,420};B.frame(300)")
        self.assertEqual(lua.eval('#notices'), 0)
        logs = uirep.values(g.logs)
        self.assertTrue(any('UI_BUILD_SENDING tick=' in x and 'parts=420' in x for x in logs), logs)
        self.assertTrue(any('UI_BUILD_SENDING_PART tick=300 arrived=150 parts=420' in x for x in logs), logs)
        lua.execute("PARTS={aa=1};STEPS={{'done','batch seq=7 records=1'}};B.apply_part(1,'aa',540)")
        self.assertIsNone(lua.eval('B.sending'))
        self.assertEqual(lua.eval('#notices'), 0)

    def test_the_sender_sees_its_plan_on_the_way_and_its_end(self):
        # the old lines, kept behind K.SEND_NOTICES (tests only)
        lua, g = self.session()
        lua.execute("X4LAN_UI_BUILD_CORE.SEND_NOTICES=true")
        lua.execute("SENT={420,7};B.frame(100)")
        self.assertEqual(lua.eval('notices[#notices]'), lua.eval("X4LAN_UI_BUILD_CORE.sending_text(0,420)"))
        self.assertIn('420 parts', lua.eval('notices[#notices]'))
        lua.execute("TRANSFER={150,420};B.frame(300)")   # every K.SEND_NOTICE_TICKS steps: how far
        self.assertIn('part 150 of 420', lua.eval('notices[#notices]'))
        lua.execute("PARTS={aa=1};STEPS={{'done','batch seq=7 records=1'}};B.apply_part(1,'aa',540)")
        self.assertIsNone(lua.eval('B.sending'))
        n = lua.eval('#notices')
        lua.execute("TRANSFER={200,420};B.frame(600)")
        self.assertEqual(lua.eval('#notices'), n)          # done: no more progress lines
        lua.execute("SENT={3,8};B.frame(601)")             # a short batch: no line
        self.assertEqual(lua.eval('#notices'), n)

    def test_a_lost_transfer_tells_its_sender(self):
        for how in ('drop', 'sweep'):
            with self.subTest(how=how):
                lua, g = self.session()
                lua.execute("SENT={300,2};B.frame(100)")
                if how == 'drop':
                    lua.execute("PARTS={bb='drop'};B.apply_part(1,'bb',250)")
                else:
                    lua.execute("SWEPT=1;B.frame(1200)")
                self.assertEqual(lua.eval('notices[#notices]'), lua.eval('X4LAN_UI_BUILD_CORE.SEND_LOST'))
                self.assertIsNone(lua.eval('B.sending'))
                lua.execute("SENT={300,3};B.frame(1300);SWEPT=2;B.frame(1301)")   # another slot's batch swept: not this sender's
                self.assertIsNotNone(lua.eval('B.sending'))

    def confirm_session(self):
        # player 2 at its station menu; every press of Confirm is the stock function (counted with its plan's size)
        lua, g = lua_client()
        lua.execute(r'''
          SENT=nil;SWEPT=0;confirms={};MARKS={}
          gate.ui_build_sent=function() local s=SENT;SENT=nil;if s then return s[1],s[2] end;return nil end
          gate.ui_build_sweep=function(t) local s=SWEPT;SWEPT=0;return s end
          station=make_id('5001')
          SM={name='StationConfigurationMenu',shown=true,container=station,constructionplan={}}
          function SM.buttonConfirm() confirms[#confirms+1]=#SM.constructionplan end
          closed=0
          function SM.cleanup() closed=closed+1;SM.shown=false end
          function module(i,macro,yaw)
            return {idx=i,macro=macro,connection='connectionsnap001',predecessoridx=i-1,predecessorconnection='connectionsnap002',
              offset={x=i*100,y=0,z=-i*50.5,yaw=yaw or 0,pitch=0,roll=0},isfixed=false,
              loadout={turrets={{macro='turret_arg_m_laser_01_mk1_macro',count=2}}}}
          end
          function plan(n) local t={};for i=1,n do t[i]=module(i,i%3==0 and 'struct_arg_cross_01_macro' or 'prod_gen_energycells_macro') end;return t end
          MENUS={SM}
          R=new_session({mask=4096+8192+4})
          B=X4LAN_UI_BUILD_CORE.session{gate=gate,C=C,env=env,log=log,mask=4096+8192+4,replay=R,own_slot=2,
            notify=function(text) notices[#notices+1]=text end,menus=function() return MENUS end,
            local_mark=function(on) MARKS[#MARKS+1]=on end,present=function(on) return true end}
          B.frame(10)
        ''')
        return lua, g

    # A receiver with the native rules (ui_build/apply.h uibuild_part, long heads): a batch's parts by index, any size,
    # whole at its count; a part out of order or of another batch tears it, the same on every client.
    RECEIVER = r'''
      RX={};JOINED=nil
      gate.ui_build_part=function(slot,hex)
        local seq,index=X4LAN_UI_BUILD_CORE.part_head(hex,true)
        local count=tonumber(hex:sub(7,8),16)+256*tonumber(hex:sub(9,10),16)
        local x=RX[slot]
        if index==0 then x={seq=seq,count=count,next=0,data=''};RX[slot]=x
        elseif not x or x.seq~=seq or x.next~=index or x.count~=count then RX[slot]=nil;return nil,'torn' end
        x.data=x.data..hex:sub(11);x.next=x.next+1
        if x.next<x.count then return 0 end
        RX[slot]=nil;JOINED=x.data;return 1,seq
      end
    '''

    @staticmethod
    def parts(stream, cuts, seq=7):
        """The long parts of `stream` (hex) cut into `cuts` data sizes: the head seq, index u16, count u16."""
        out, at = [], 0
        for index, n in enumerate(cuts):
            out.append('%02x%02x%02x%02x%02x' % (seq, index & 255, index >> 8, len(cuts) & 255, len(cuts) >> 8)
                       + stream[2 * at:2 * (at + n)])
            at += n
        assert 2 * at == len(stream)
        return out

    def test_parts_cut_where_the_room_falls_join_whole_with_rows_of_bytes_parts_and_steps(self):
        # 1400 bytes: 10 parts as before (155 each, then 5); the take cut them at 195 seven times, then 33, 1 and 1,
        # and carried three in its last step: whole 7 steps after the first part instead of 9 (the cuts are the
        # sender's; count, indices and joined bytes are the same as before)
        stream = ''.join('%02x' % (i * 7 & 255) for i in range(1400))
        parts = self.parts(stream, [195] * 7 + [33, 1, 1])
        steps = [500, 501, 502, 503, 504, 505, 506, 507, 507, 507]
        lua, g = self.session(self.RECEIVER, long=True)
        lua.execute("SENT={10,7,1400};B.frame(499);STEPS={{'done','batch seq=7 records=1'}}")
        for tick, hex in zip(steps, parts):
            lua.execute("B.apply_part(1,'%s',%d)" % (hex, tick))
        self.assertEqual(lua.eval('JOINED'), stream)
        logs = uirep.values(g.logs)
        self.assertIn('UI_BUILD_SENDING tick=499 parts=10 seq=7 bytes=1400', logs)
        self.assertIn('UI_BUILD_WHOLE tick=507 slot=1 seq=7 parts=10 bytes=1400 first=500 steps=7', logs)
        self.assertIn('UI_BUILD_SENT tick=507 parts=10 seq=7 bytes=1400 first=500 steps=7', logs)
        self.assertFalse(any('UI_BUILD_DROPPED' in x for x in logs), logs)

    def test_a_lost_duplicated_or_reordered_part_is_refused_alike_with_one_row_and_one_line(self):
        stream = ''.join('%02x' % (i * 3 & 255) for i in range(1400))
        parts = self.parts(stream, [195] * 7 + [33, 1, 1])
        cases = {'lost': parts[:3] + parts[4:], 'duplicated': parts[:4] + parts[3:],
                 'reordered': parts[:3] + [parts[4], parts[3]] + parts[5:]}
        for how, wire in cases.items():
            with self.subTest(how=how):
                rows = []
                for own in (1, 2):   # the sender (slot 1) and another player
                    lua, g = self.session(self.RECEIVER, own=own, long=True)
                    if own == 1:
                        lua.execute("SENT={10,7,1400};B.frame(499)")
                    for tick, hex in enumerate(wire, 500):
                        lua.execute("B.apply_part(1,'%s',%d)" % (hex, tick))
                    logs = uirep.values(g.logs)
                    dropped = [x for x in logs if x.startswith('UI_BUILD_DROPPED')]
                    self.assertEqual(len(dropped), 1, logs)   # one row per lost batch, not one per later part
                    self.assertFalse(any('UI_BUILD_WHOLE' in x for x in logs), logs)
                    self.assertIsNone(lua.eval('JOINED'))
                    notices = list(g.notices.values())
                    # the sender's one line says what to do; nobody else gets a line
                    self.assertEqual(notices, [lua.eval('X4LAN_UI_BUILD_CORE.SEND_LOST')] if own == 1 else [])
                    self.assertIn('Confirm it again', lua.eval('X4LAN_UI_BUILD_CORE.SEND_LOST'))
                    rows.append(dropped)
                self.assertEqual(rows[0], rows[1])   # alike on every client
                self.assertIn('why=torn seq=7 index=', rows[0][0])

    def test_confirm_presses_while_a_plan_is_on_its_way_are_coalesced(self):
        # the owner's game of 19 Dec (player 2): 13 presses of the same 129-module plan were 13 whole sends of 118
        # parts, one after another; the published build sends every press (5 here), this one 2: the first and the latest
        lua, g = self.confirm_session()
        lua.execute("SM.constructionplan=plan(129);SENT={118,5};SM.buttonConfirm();B.frame(11)")
        self.assertEqual(list(uirep.values(g.confirms)), [129])
        self.assertIsNotNone(lua.eval('B.sending'))
        lua.execute("SM.buttonConfirm();SM.buttonConfirm()")                 # the same plan: nothing goes out
        lua.execute("SM.constructionplan=plan(130);SM.buttonConfirm()")       # another plan: held
        lua.execute("SM.constructionplan=plan(132);SM.buttonConfirm()")       # and another: the latest wins
        lua.execute("B.frame(60);B.frame(61)")                                # still on its way: still held
        self.assertEqual(list(uirep.values(g.confirms)), [129])
        logs = uirep.values(g.logs)
        self.assertEqual(sum('UI_BUILD_CONFIRM_SAME' in x for x in logs), 2, logs)
        self.assertEqual(sum('UI_BUILD_CONFIRM_HELD' in x for x in logs), 2, logs)
        lua.execute("PARTS={aa=1};STEPS={{'done','batch seq=5 records=1'}};B.apply_part(2,'aa',130)")
        self.assertIsNone(lua.eval('B.sending'))
        lua.execute("B.frame(130)")                                           # landed: the held press goes out now
        self.assertEqual(list(uirep.values(g.confirms)), [129, 132])
        self.assertTrue(any('UI_BUILD_CONFIRM_SENT' in x and 'how=landed ok=true' in x for x in uirep.values(g.logs)))
        self.assertEqual(list(uirep.values(g.MARKS)), [0, 1])                 # as this player's click
        self.assertEqual(lua.eval('#notices'), 0)                              # no line on the screen
        lua.execute("B.frame(131)")
        self.assertEqual(list(uirep.values(g.confirms)), [129, 132])          # once

    def test_a_press_back_to_the_plan_on_its_way_drops_the_held_one(self):
        lua, g = self.confirm_session()
        lua.execute("SM.constructionplan=plan(20);SENT={9,3};SM.buttonConfirm()")
        lua.execute("SM.constructionplan=plan(23);SM.buttonConfirm()")
        lua.execute("SM.constructionplan=plan(20);SM.buttonConfirm()")        # undone: the one on its way is the latest
        lua.execute("PARTS={aa=1};STEPS={{'done','batch seq=3 records=1'}};B.apply_part(2,'aa',40);B.frame(40)")
        self.assertEqual(list(uirep.values(g.confirms)), [20])

    def test_a_held_press_goes_out_when_the_menu_closes_or_is_told_lost(self):
        lua, g = self.confirm_session()
        lua.execute("SM.constructionplan=plan(20);SENT={9,3};SM.buttonConfirm();SM.constructionplan=plan(23);SM.buttonConfirm()")
        lua.execute("SM.cleanup()")
        self.assertEqual(list(uirep.values(g.confirms)), [20, 23])            # before the stock close, behind the first
        self.assertEqual(g.closed, 1)
        lua.execute("PARTS={aa=1};STEPS={{'done','batch seq=3 records=1'}};B.apply_part(2,'aa',40);B.frame(40)")
        self.assertEqual(list(uirep.values(g.confirms)), [20, 23])
        # the menu gone another way (no close seen): the held press cannot go out; the player is told
        lua, g = self.confirm_session()
        lua.execute("SM.constructionplan=plan(20);SENT={9,3};SM.buttonConfirm();SM.constructionplan=plan(23);SM.buttonConfirm()")
        lua.execute("SM.shown=false;PARTS={aa=1};STEPS={{'done','batch seq=3 records=1'}};B.apply_part(2,'aa',40);B.frame(40)")
        self.assertEqual(list(uirep.values(g.confirms)), [20])
        self.assertEqual(lua.eval('notices[#notices]'), lua.eval('X4LAN_UI_BUILD_CORE.CONFIRM_LOST'))

    def test_a_short_plan_and_a_lost_plan(self):
        # a plan of a few parts is never held (nothing long on its way); a lost one lets the held press out
        lua, g = self.confirm_session()
        lua.execute("SM.constructionplan=plan(3);SENT={2,1};SM.buttonConfirm();SM.buttonConfirm()")
        self.assertEqual(list(uirep.values(g.confirms)), [3, 3])
        lua.execute("SM.constructionplan=plan(40);SENT={30,2};SM.buttonConfirm();SM.constructionplan=plan(41);SM.buttonConfirm()")
        lua.execute("PARTS={bb='drop'};B.apply_part(2,'bb',90);B.frame(90)")
        self.assertEqual(list(uirep.values(g.confirms)), [3, 3, 40, 41])

    def test_the_plan_text_is_canonical(self):
        lua, g = lua_client()
        K = 'X4LAN_UI_BUILD_CORE'
        lua.execute(r'''
          a={constructionplan={{macro='m',offset={x=1,y=2.5}},{macro='n',isfixed=true}}}
          b={constructionplan={{offset={y=2.5,x=1},macro='m'},{isfixed=true,macro='n'}}}
          c={constructionplan={{macro='m',offset={x=1,y=2.5000001}},{macro='n',isfixed=true}}}
          d={constructionplan={{macro='m',f=function() end}}}
          e={}
        ''')
        self.assertEqual(lua.eval(K + '.plan_text(a)'), lua.eval(K + '.plan_text(b)'))
        self.assertNotEqual(lua.eval(K + '.plan_text(a)'), lua.eval(K + '.plan_text(c)'))
        self.assertIsNone(lua.eval(K + '.plan_text(d)')[0])
        self.assertIsNone(lua.eval(K + '.plan_text(e)')[0])

    def test_long_mode_names_its_bounds_and_short_mode_the_old_line(self):
        for long_mode in (True, False):
            with self.subTest(long=long_mode):
                lua, g = lua_client()
                lua.execute(f'''LONG={'true' if long_mode else 'nil'}
                  R=new_session({{mask=4096+8192+4}})
                  B=X4LAN_UI_BUILD_CORE.session{{gate=gate,C=C,env=env,log=log,mask=4096+8192+4,replay=R,own_slot=1,long=LONG,
                    notify=function(text) notices[#notices+1]=text end,menus=function() return MENUS end}}
                  BUILD_ROWS='90:SetConstructionSequenceFromConstructionMap:too_long';B.frame(91)''')
                text = lua.eval('notices[#notices]') or ''
                if long_mode:
                    self.assertEqual(text, lua.eval('X4LAN_UI_BUILD_CORE.LONG_TOO_LARGE'))
                    self.assertIn('8192 modules', text)
                else:
                    self.assertNotIn('8192', text)
        lua, _ = lua_client()
        for why in ('entries', 'strings'):
            self.assertTrue(lua.eval(f"X4LAN_UI_REPLAY_CORE.LENGTH_WHY['{why}']"))


class ProbeTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        import test_native_gate_pilot_stock as stock
        cls.stock = stock

    def client(self, slot=1, prelude='', **extra):
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=['travel', 'build', 'assets'],
                   native_gate_ui_guard='all', native_gate_player_identity_plan={'mode': 'coop'})
        cfg.update(extra)
        return self.stock.StockClient(slot, slots_all=True, prelude=uirep.PROBE_MOCK + BUILD_CORE + PROBE_BUILD + prelude, **cfg)

    def test_the_families_arm_after_the_guard_and_join_the_receipt(self):
        clients = [self.client(k) for k in (1, 2)]
        self.stock.run(clients, 12)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            calls = c.values('ui_calls')
            self.assertIn('arm:12289', calls)
            self.assertLess(calls.index('guard:65535'), calls.index('build:0'))
            logs = c.values('logs')
            self.assertTrue(any(f'UI_BUILD_ARMED slot={c.slot} families=12289 coop=true missing= script=0' in line for line in logs), logs[-5:])
            self.assertTrue(any('UIBUILD_1:12:0:0:M10000' in data for data in c.values('hashes')))

    def test_factions_mode_arms_slot_1_only_and_the_refusals(self):
        c = self.client(native_gate_player_identity_plan={'mode': 'factions'})
        self.assertIn('build:1', c.values('ui_calls'))
        c = self.client(native_gate_player_identity_plan=None)
        self.assertIn('build:1', c.values('ui_calls'))        # no plan: not known to be coop
        for extra, prelude, why in ((dict(native_gate_ui_guard=None), '', 'ui build refused: needs native_gate_ui_guard'),
                                    (dict(), "BARM='claim:AddBuildTask6'", 'ui build refused: claim:AddBuildTask6'),
                                    (dict(), "LAYOUT_SIZE.Coord3D=16", 'ui build refused: stock layout Coord3D size 16'),
                                    (dict(native_gate_ui_build_fund=-5), '', 'native_gate_ui_build_fund is whole credits'),
                                    (dict(native_gate_ui_build_script='x'), '', 'invalid native_gate_ui_build_script')):
            with self.subTest(why=why):
                c = self.client(prelude=prelude, **extra)
                self.assertTrue(any(why in line for line in c.errors()), c.values('logs')[-3:])

    def test_without_the_families_nothing_arms(self):
        clients = [self.client(k, native_gate_ui_replay=['travel']) for k in (1, 2)]
        self.stock.run(clients, 12)
        c = clients[0]
        self.assertEqual(c.errors(), [])
        self.assertFalse([call for call in c.values('ui_calls') if call.startswith('build:')])
        self.assertFalse(any('UIBUILD_1' in data for data in c.values('hashes')))


class OptionTests(unittest.TestCase):
    def test_rules(self):
        failures, config = uirep.failures, uirep.stock_config
        self.assertEqual(failures(config(native_gate_ui_replay="{'travel','build','assets'}", native_gate_ui_guard="'all'",
                                         native_gate_ui_build_fund='2000000', native_gate_ui_build_script='{{},{}}')), [])
        for rule, override in (
                ('native_gate_ui_replay build/assets need native_gate_ui_guard', dict(native_gate_ui_replay="{'build'}")),
                ('native_gate_ui_replay build/assets need native_gate_ui_guard', dict(native_gate_ui_replay="{'assets'}")),
                ('native_gate_ui_build_script needs native_gate_ui_replay build or assets', dict(native_gate_ui_replay="{'travel'}", native_gate_ui_build_script='{}')),
                ('native_gate_ui_build_fund needs native_gate_ui_replay build or assets', dict(native_gate_ui_build_fund='5')),
                ('native_gate_ui_build_fund must be whole credits 1..1e9', dict(native_gate_ui_replay="{'build'}", native_gate_ui_guard="'all'", native_gate_ui_build_fund='0')),
                ('native_gate_ui_build_fund must be whole credits 1..1e9', dict(native_gate_ui_replay="{'build'}", native_gate_ui_guard="'all'", native_gate_ui_build_fund='1.5'))):
            self.assertIn(rule, failures(config(**override)), override)


class BuilderTests(unittest.TestCase):
    def test_the_families_need_the_guard_and_the_overlay_brings_the_core(self):
        lines = builder_lines
        self.assertIn("X4LAN_CONFIG.native_gate_ui_replay = {'travel','build','assets'}", lines('--ui-replay', 'travel,build,assets', '--ui-guard'))
        with self.assertRaises(ValueError):
            lines('--ui-replay', 'build')
        with tempfile.TemporaryDirectory() as d:
            out = uirep.BuilderTests.overlay(uirep.BuilderTests(), Path(d), 'b', '', '--ui-replay', 'travel,build', '--ui-guard')
            files = (out/'ui.xml.files').read_text().split()
            self.assertLess(files.index('ui/native_gate_ui_build_core.lua'), files.index('ui/native_gate_probe.lua'))
            self.assertEqual((out/'ui/native_gate_ui_build_core.lua').read_text(encoding='utf-8'), BUILD_CORE)


def builder_lines(*extra):
    players = uirep.players
    args = players.defaults(players.build_parser().parse_args(['config', '--players', '2', '--mode', 'coop', '--source', 'stock', '--present', *extra]))
    return players.config_block(args)[0]


if __name__ == '__main__':
    unittest.main()
