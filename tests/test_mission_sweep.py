"""The mission sweep (tools/dev/mission_sweep.py, tools/dev/mission_catalog.py) and its Lua half (gm_force, offers_mark,
offer_accept_new, the mission bot, god in tools/dev/native_gate_ui_replay_core.lua).

Mocked: the Lua tests run the core under LuaJIT with a mocked gate and mocked X4 exports (the order of the calls and the
rows, not the game); the plan, row, verdict and ledger tests run on made-up logs; the catalogue test reads made-up
game data. None of it is evidence of the game's behaviour: the sweep's own runs are. RealLedgerTests carry a copy of the
real ledger in a temporary folder (X4LAN_LEDGER=.../.local/mission-sweep/ledger.json; skipped without it).
"""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import tempfile
import unittest
import xml.etree.ElementTree as ElementTree

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
CORE = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
# The mission bot: its module and its rule files, loaded after the core as the overlays load them.
BOT = (DEV / 'native_gate_mission_bot.lua').read_text(encoding='utf-8')
RULES = [path.read_text(encoding='utf-8') for path in sorted(DEV.glob('native_gate_bot_*.lua'))]


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, ROOT / path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


sweep = load('mission_sweep_t', 'tools/dev/mission_sweep.py')
catalog = load('mission_catalog_t', 'tools/dev/mission_catalog.py')

HARNESS = r'''
  ffi=require('ffi')
  logs={};calls={}
  function log(s) logs[#logs+1]=s end
  ids={}
  function make_id(decimal) local u=newproxy(true);ids[u]=decimal;return u end
  function note(s) calls[#calls+1]=s end
  env={ConvertStringToLuaID=function(d) return make_id(d) end,ConvertStringTo64Bit=function(d) return tonumber(d)+0ULL end,
       SignalObject=function(o,name,a,b) note('signal:'..tostring(ids[o] or o)..':'..name..':'..tostring(a)..':'..(type(b)=='table' and b[1]..'/'..b[2] or tostring(b))) end,
       AddUITriggeredEvent=function(screen,control,value) note('ui:'..screen..'/'..control) end,
       StartAutoPilot=function(t) note('autopilot:'..tostring(ids[t]));AP=true end,
       StopAutoPilot=function() note('autopilot_stop');AP=false end}
  gate={ui_replay_bypass=function(on) note('bypass:'..on) end,ui_replay_fail=function(why) note('fail:'..why) end,
        mpp_scope=function(k) note('scope:'..k);return 1 end,mpp_unscope=function(k) note('unscope:'..k);return 1 end,
        mpp_generate=function(k) note('generate:'..k);return 1 end,
        pilot_aim_script=function(mode,a,b,c,trigger) note('aim:'..mode..':'..trigger);return 1 end,
        pilot_stock_inject=function(kind,id,value) note('key:'..id..':'..value);return 1 end,
        scan_start=function() note('scan_start');return 1 end}
  C={}
'''


def lua_client():
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(CORE)
    lua.execute(BOT)
    for rule in RULES:
        lua.execute(rule)
    lua.execute(HARNESS)
    return lua, lua.globals()


def values(table):
    return list(table.values())


class SlotSignalTests(unittest.TestCase):
    """S.slot_signal: the probe's own signal on the galaxy inside slot k's scope with the generation open (slot 1: none)."""

    def session(self, **extra):
        lua, g = lua_client()
        lua.execute('''
          function sweep_session(mpp)
            return X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
              mpp=mpp,galaxy=function() return 'galaxy' end})
          end''')
        lua.execute('S=sweep_session(%s)' % ('true' if extra.get('mpp', True) else 'nil'))
        lua.execute('calls={}')
        return lua, g

    def test_slot_two_signals_inside_its_scope(self):
        lua, g = self.session()
        self.assertEqual(lua.eval("S.slot_signal(2,'x4lan_gm_force',2,{'GM_Scan',1})"), 'signalled')
        self.assertEqual(values(g.calls), ['scope:2', 'bypass:1', 'generate:2', 'signal:galaxy:x4lan_gm_force:2:GM_Scan/1',
                                           'generate:0', 'bypass:0', 'unscope:2'])

    def test_slot_one_needs_no_scope_and_two_needs_missions_per_player(self):
        lua, g = self.session()
        self.assertEqual(lua.eval("S.slot_signal(1,'x4lan_gm_force',1,{'GM_Scan',1})"), 'signalled')
        self.assertEqual(values(g.calls), ['bypass:1', 'signal:galaxy:x4lan_gm_force:1:GM_Scan/1', 'bypass:0'])
        lua, g = self.session(mpp=False)
        self.assertEqual(lua.eval("S.slot_signal(2,'x4lan_gm_force',2,{'GM_Scan',1})"), 'no_missions_per_player')
        self.assertEqual(values(g.calls), [])


class ScriptOpTests(unittest.TestCase):
    def compile(self, plan, own=2):
        lua, g = lua_client()
        lua.execute('''
          OFFERS={};MISSIONS={}
          missions={offers=function() return OFFERS end,missions_now=function() return MISSIONS end}
          session={slot_signal=function(k,name,value,extra) note('slot_signal:'..k..':'..name..':'..extra[1]..':'..extra[2]..':'..tostring(ids[extra[3]]));return 'signalled' end}
          tools={gate=gate,C=C,env=env,own_slot=%d,missions=missions,session=session,
            slot_lua=function(s) return make_id(tostring(s+1000)) end,
            saved_lua=function(s) return make_id('saved '..s) end}
          by=X4LAN_UI_REPLAY_CORE.script(%s,0,tools)
          function run(t) local out={};for _,e in ipairs(by[t] or {}) do out[#out+1]=tostring(e.call()) end;return table.concat(out,'|') end
        ''' % (own, plan))
        return lua, g

    def test_gm_force_asks_at_the_stations_near_another_ship(self):
        lua, g = self.compile("{{1,'gm_force','GM_LargeSupply',1,2,'000000000001e9c2'}}")
        self.assertEqual(lua.eval('run(1)'), 'signalled GM_LargeSupply:1 slot=2')
        self.assertEqual(values(g.calls), ['slot_signal:2:x4lan_gm_force:GM_LargeSupply:1:saved 000000000001e9c2'])

    def test_gm_force_and_god_are_canonical_and_gm_force_asks_in_the_slots_scope(self):
        lua, g = self.compile("{{1,'gm_force','GM_Destroy_Objects',3,2},{2,'god',1}}")
        self.assertTrue(lua.eval('by[1][1].canonical'))
        self.assertTrue(lua.eval('by[2][1].canonical'))
        self.assertEqual(lua.eval('run(1)'), 'signalled GM_Destroy_Objects:3 slot=2')
        self.assertEqual(lua.eval('run(2)'), 'lua')
        self.assertEqual(values(g.calls), ['slot_signal:2:x4lan_gm_force:GM_Destroy_Objects:3:1002', 'ui:X4LAN_UiReplay/God'])

    def test_own_look_is_scoped_and_its_row_is_what_the_start_judge_reads(self):
        lua, g = self.compile("{{1,'own_look'}}")
        self.assertTrue(lua.eval('by[1][1].scoped'))          # the runner opens this client's presentation scope for it
        lua.execute('''
          gate.pilot_ship=function(slot)
            if slot==2 then
              return 2002,'00000000001720ad'
            end
            return 1001,'00000000000ada19'
          end
          SHIP=2002ULL
          C.GetPlayerOccupiedShipID=function() return SHIP end
          env.GetComponentData=function(id,...)
            local what=ids[id]
            if what=='2002' then return 'ship_arg_s_scout_01_a_macro','Sacred Relic',make_id('23') end
            if what=='1001' then return 'ship_par_s_fighter_01_a_macro','Trinity Sanctum VII',make_id('47') end
            return 'cluster_'..what..'_sector001_macro'
          end
          env.GetPlayerMoney=function() return 5000 end
          MISSIONS={{id='9',name='Acquire Captain',maintype='upkeep'},{id='10',name='Find the Signal',maintype='plot'}}
        ''')
        own = lua.eval('run(1)')
        self.assertEqual(own, 'ship=ship_arg_s_scout_01_a_macro sector=Sacred_Relic money=5000 missions=2 Acquire_Captain '
                              'Find_the_Signal sectormacro=cluster_23_sector001_macro types=upkeep,plot own=1')
        lua.execute('SHIP=1001ULL')      # X4's player outside client 2's scope: slot 1's fighter, not this client's own
        canonical = lua.eval('run(1)')
        self.assertTrue(canonical.endswith('sectormacro=cluster_47_sector001_macro types=upkeep,plot own=0'), canonical)
        lua.execute("SHIP=0ULL\nMISSIONS={{id='9',name='',maintype='upkeep'}}")
        self.assertEqual(lua.eval('run(1)'), 'ship=none sector=none money=5000 missions=1 - sectormacro=none types=upkeep own=0')
        # the runner's scope note on the end, as the probe writes the row: the judge takes the scoped look as player 2's
        row = {'id': 'x4ep1_gamestart_discover', 'story': None, 'ship': 'ship_arg_s_scout_01_a_macro', 'sector': 'cluster_23_sector001_macro'}
        client = {'ops': [(300, 'own_look', 'true', own + ' scope=1'), (3990, 'own_look', 'true', own + ' scope=1')], 'bot': []}
        state, level, notes = sweep.judge_start(row, 2, client, 3600)
        self.assertEqual((state, level), ('pass', 'started'))
        self.assertEqual(notes[1:], ['not its chain: Acquire_Captain (upkeep)', 'chain: Find_the_Signal'])
        client['ops'] = [(t, op, ok, canonical + ' scope=0') for t, op, ok, _ in client['ops']]
        state, level, notes = sweep.judge_start(row, 2, client, 3600)
        self.assertTrue(state.startswith('FAIL: the look shows player 1, not player 2'), state)

    def test_the_missions_menus_list_come_with_their_main_types(self):
        lua, g = lua_client()
        lua.execute('''
          env.GetNumMissions=function() return 2 end
          env.GetMissionDetails=function(i)
            if i==1 then return 9,'Acquire Captain',nil,nil,nil,'upkeep','upkeep_hirenpc' end
            return 10,'The Hyperion',nil,nil,nil,'plot','plot'
          end
          listed=X4LAN_UI_REPLAY_CORE.mission_tools(C,env).missions_now()
        ''')
        self.assertEqual([(m.id, m.name, m.maintype) for m in values(lua.eval('listed'))],
                         [('9', 'Acquire Captain', 'upkeep'), ('10', 'The Hyperion', 'plot')])

    def test_offer_accept_new_takes_the_first_offer_that_was_not_there_at_the_mark(self):
        lua, g = self.compile("{{1,'offers_mark'},{2,'offer_accept_new'},{3,'offer_accept_new'}}")
        lua.execute("OFFERS={{id='5',name='Old one',kind='fight/x',faction='argon',actor=make_id('50')}}")
        self.assertEqual(lua.eval('run(1)'), 'n=1')
        lua.execute('''OFFERS={{id='5',name='Old one',kind='fight/x',faction='argon',actor=make_id('50')},
                               {id='6',name='Tutorial',kind='tutorial/x',faction='argon',actor=make_id('60')},
                               {id='7',name='Scan this',kind='other/scan',faction='teladi',actor=make_id('70')}}''')
        self.assertEqual(lua.eval('run(2)'), 'accepted other/scan teladi Scan_this')
        self.assertEqual(len(values(g.calls)), 1)
        self.assertTrue(values(g.calls)[0].startswith('signal:70:accept:'))   # the offer's client, as the menus signal it
        lua.execute("OFFERS={{id='5',name='Old one',kind='fight/x',faction='argon',actor=make_id('50')}}")
        self.assertEqual(lua.eval('run(3)'), 'none')


    def test_mis_unmark_makes_a_mission_held_before_new_again_for_the_bot(self):
        # the proof of a continue (4 Dec): the bot plays a generic mission the player took before the save
        lua, g = self.compile("{{1,'offers_mark'},{2,'mis_unmark','Deploy'},{3,'mis_new'},{4,'mis_unmark','Deploy'}}")
        lua.execute('''OFFERS={}
                       MISSIONS={{id='10',name='Essential Work',maintype='plot'},{id='11',name='Deploy Satellites',maintype='generic'}}''')
        self.assertEqual(lua.eval('run(1)'), 'n=0')
        self.assertEqual(lua.eval('run(2)'), 'unmarked=1 11:Deploy_Satellites')
        self.assertEqual(lua.eval('run(3)'), 'new=1 Deploy_Satellites')
        self.assertEqual(lua.eval('run(4)'), 'unmarked=0 ')


class BotTests(unittest.TestCase):
    """The mission bot's answers to what the mission asks, with mocked exports (one reading every 10 ticks). WORLD is
    the mocked game: the mission's types, its objective, its target (id 777), the player's ship (id 555)."""

    WORLD = r'''
      MISSIONS={{id='900',name='Test mission'}}
      missions={missions_now=function() return MISSIONS end,before={}}
      W={maintype='generic',subtype='destroy',text='Destroy the targets',cur=0,max=3,target=777,class='ship',
         sector='s1',own_sector='s1',enemy=false,dist=9000.0,docked=false,delivery={},refs={},options={},trade={},npcs={}}
      AP=false
      C.SetActiveMission=function(m) note('active:'..tostring(m));return true end
      C.GetMissionIDObjective2=function(m)
        return {objectiveText=W.text,curProgress=W.cur,maxProgress=W.max,numTargets=W.target==0 and 0 or 1}
      end
      C.GetMissionIDObjectiveTarget=function(m,i)
        if i==1 then
          return W.target+0ULL
        end
        return 0ULL
      end
      C.GetNumMissionDeliveryWares=function(m) return #W.delivery end
      C.GetMissionDeliveryWares=function(info,m)
        for i,d in ipairs(W.delivery) do
          info[0].wares[i-1].wareid=d[1]
          info[0].wares[i-1].amount=d[2]
        end
      end
      C.GetPlayerOccupiedShipID=function() return 555ULL end
      C.GetPlayerID=function() return 1ULL end
      C.IsComponentClass=function(id,c) return tonumber(id)==W.target and c==W.class end
      C.GetDistanceBetween=function(a,b) return W.dist end
      C.IsAutoPilotActive=function() return AP==true end
      C.ToggleAutoPilot=function(c) note('toggle:'..tostring(c));AP=true;return true end
      C.SetSofttarget=function(id,c) note('target:'..tostring(id));return true end
      C.StartPlayerActivity=function(a) note('activity:'..a) end
      C.RequestDockAt=function(id,c) note('dock:'..tostring(id));return true end
      C.UndockPlayerShip=function(c) note('undock');return 'granted' end
      for _,name in ipairs({'LaunchSatellite','LaunchNavBeacon','LaunchResourceProbe','LaunchMine','LaunchLaserTower'}) do
        C[name]=function(ship,macro) note(name..':'..macro) end
      end
      -- X4 answers by the mission's place in the list only (live, 23 Nov: an ID gave nothing)
      env.GetNumMissions=function() return #MISSIONS end
      env.GetMissionDetails=function(i) if type(i)~='number' or not MISSIONS[i] then return nil end;return MISSIONS[i].id,'Test mission','',1,'',W.maintype,W.subtype end
      env.GetMissionObjectiveEncyclopediaReference=function(m,step)
        local ref=W.refs[step]
        if ref then
          return ref[1],ref[2]
        end
        return nil
      end
      env.GetWareData=function(ware,key)
        if key=='transport' then
          return ware:find('^inv_') and 'inventory' or 'container'
        end
        return 'Ware '..ware
      end
      env.GetComponentData=function(id,a,b)
        if a=='isdocked' then
          return W.docked
        end
        if a=='sectorid' then
          return ids[id]=='777' and W.sector or W.own_sector
        end
        if ids[id]=='777' then
          return W.sector,W.enemy
        end
        return W.own_sector
      end
      env.ConvertIDTo64Bit=function(u) return ids[u] and (ids[u]..'ULL') or tostring(u) end
      env.AddUITriggeredEvent=function(screen,control,v)
        note('ui:'..control..(v and v.ware and ':'..v.ware..'='..v.amount..(v.inventory and ':item' or ':cargo') or '')..
          (v and v.macro and ':'..v.macro or ''))
      end
      env.GetTradeList=function(station) return W.trade end
      env.AddTradeToShipQueue=function(offer,ship,amount,now) note('trade:'..tostring(offer)..':'..amount..':'..tostring(now)) end
      env.SignalObject=function(o,name) note('signal:'..name) end
      env.ReadText=function(page,id) return 'Deliver...' end
      env.GetDialogOption=function(i) local o=W.options[i];if o then return o,true end;return '',false end
      env.SelectDialogOption=function(i) note('choose:'..i) end
      env.StartConversationFromMenu=function(kind,npc) note('talk:'..tostring(ids[npc])) end
      env.CancelConversation=function() note('cancel') end
      env.GetNPCs=function(station) return W.npcs end
      tools={gate=gate,C=C,env=env,missions=missions,assigned_dock=function() return DOCK end}
      B=X4LAN_UI_REPLAY_CORE.mission_bot(tools,10)
      function reading(t) return B.step(t) end
    '''

    def bot(self, **world):
        lua, g = lua_client()
        lua.execute(self.WORLD)
        for key, value in world.items():
            key = key.rstrip('_')                                   # class_: the Lua field class
            if isinstance(value, (list, tuple)):
                lua.execute('W.%s=%s' % (key, to_lua(value)))
            else:
                g.W[key] = value
        return lua, g

    def calls(self, g, prefix=''):
        return [c for c in values(g.calls) if c.startswith(prefix)]

    def test_far_from_the_target_the_autopilot_flies_there_once(self):
        lua, g = self.bot()
        self.assertIsNone(lua.eval('B.step(5)'))
        row = lua.eval('B.step(10)')
        self.assertIn('action=autopilot', row)
        self.assertIn('progress=0/3 target=777/ship', row)
        self.assertIsNone(lua.eval('B.step(20)'))                   # nothing new: no row, no second autopilot call
        self.assertEqual(values(g.calls)[0], 'active:900ULL')       # the mission became the active one first
        self.assertEqual(self.calls(g, 'autopilot'), ['autopilot:777'])

    def test_near_a_fight_target_it_targets_and_fires_and_lets_go_at_the_end(self):
        lua, g = self.bot(dist=800.0)
        self.assertRegex(lua.eval('B.step(10)'), r'action=\S*fire')
        self.assertIn('target:777ULL', values(g.calls))
        self.assertIn('aim:2:1', values(g.calls))
        lua.execute('B.stop()')
        self.assertEqual(values(g.calls)[-2:], ['aim:0:0', 'key:13:0'])   # guns off, the held throttle tap let go

    def test_inside_fight_range_the_throttle_keys_take_the_ship_in_and_back_out(self):
        lua, g = self.bot(dist=1500.0)
        self.assertIn('action=close_in_taps=1_fire', lua.eval('B.step(10)'))
        self.assertEqual(self.calls(g, 'key'), ['key:13:1'])
        lua.eval('B.step(16)')                                      # the tap is let go after K.BOT_TAP ticks
        self.assertEqual(self.calls(g, 'key'), ['key:13:1', 'key:13:0'])
        g.W.dist = 300.0
        self.assertIn('action=brake_taps=0_fire', lua.eval('B.step(20)'))
        self.assertEqual(self.calls(g, 'key')[-1], 'key:14:1')
        g.W.dist = 2000.0                                           # passed it: the autopilot turns the ship back
        self.assertIn('action=turn_back', lua.eval('B.step(30)'))
        self.assertEqual(self.calls(g, 'autopilot')[-1], 'autopilot:777')
        lua.execute('B.stop()')
        self.assertEqual(self.calls(g, 'key')[-1], 'key:14:0')

    def test_mission_list_ids_are_read_by_their_digits(self):
        lua, g = self.bot()
        lua.execute("MISSIONS={{id='ID: 900',name='Test mission'}}")
        row = lua.eval('B.step(10)')
        self.assertIn('MT_BOT mission=900 ', row)
        self.assertEqual(values(g.calls)[0], 'active:900ULL')

    def test_a_new_upkeep_mission_is_not_played_before_the_mission_under_test(self):
        # live 1 Dec 2026 (GM_GetExactCrew:1): player 2's Acquire Captain came between the mark and the accept
        lua, g = self.bot()
        lua.execute("MISSIONS={{id='ID: 901',name='Acquire Captain',maintype='upkeep'},{id='ID: 900',name='Pilots Wanted',maintype='generic'}}")
        self.assertIn('MT_BOT mission=900 ', lua.eval('B.step(10)'))
        lua, g = self.bot()
        lua.execute("MISSIONS={{id='ID: 901',name='Acquire Captain',maintype='upkeep'}}")
        self.assertIn('MT_BOT mission=901 ', lua.eval('B.step(10)'))      # an upkeep mission alone is still played

    def test_an_intelligence_mission_scans_its_ship_and_keeps_following_it(self):
        lua, g = self.bot(dist=600.0, subtype='intelligence')
        lua.execute('AP=true')                                      # the autopilot is on it: it stays on (tracking)
        self.assertIn('action=scan', lua.eval('B.step(10)'))
        self.assertEqual(self.calls(g, 'activity') + self.calls(g, 'scan'), ['activity:scan', 'scan_start'])
        self.assertNotIn('autopilot_stop', values(g.calls))

    def test_an_escort_keeps_the_autopilot_on_its_ship(self):
        lua, g = self.bot(dist=300.0, subtype='escort')
        self.assertIn('action=follow', lua.eval('B.step(10)'))
        self.assertEqual(self.calls(g, 'autopilot'), ['autopilot:777'])
        self.assertNotIn('aim:2:1', values(g.calls))

    def test_another_sector_is_far_and_the_end_of_the_mission_is_a_row(self):
        lua, g = self.bot(sector='s2', dist=10.0)
        self.assertIn('action=autopilot', lua.eval('B.step(10)'))
        lua.execute('MISSIONS={}')
        self.assertEqual(lua.eval('B.step(20)'), 'MT_BOT ended mission=900')

    def test_a_place_objective_flies_the_guidance_and_asks_again_when_it_stands(self):
        lua, g = self.bot(target=0, subtype='patrol', max=0)
        self.assertIn('action=guidance_autopilot', lua.eval('B.step(10)'))
        self.assertEqual(self.calls(g, 'toggle'), ['toggle:false'])
        lua.execute('AP=false')                                     # it stopped; the objective did not move on
        for t in range(20, 80, 10):
            lua.eval('B.step(%d)' % t)
        self.assertEqual(self.calls(g, 'toggle'), ['toggle:false', 'toggle:false'])

    def test_a_deploy_mission_stocks_then_launches_kind_after_kind_until_the_progress_moves(self):
        lua, g = self.bot(target=0, subtype='drop', class_='sector', cur=0, max=2)
        lua.eval('B.step(10)')                                      # the guidance autopilot
        lua.execute('AP=false')
        self.assertIn('stock', lua.eval('B.step(20)'))              # arrived: the deployables cheat first
        self.assertEqual(len(self.calls(g, 'ui:Stock')), 9)
        self.assertIn('launch_satellite_eq_arg_satellite_01_macro', lua.eval('B.step(30)').replace(' ', '_'))
        for t in (40, 50, 60):
            lua.eval('B.step(%d)' % t)                              # three readings, no progress: the next kind
        self.assertEqual(self.calls(g, 'Launch'), ['LaunchSatellite:eq_arg_satellite_01_macro', 'LaunchSatellite:eq_arg_satellite_02_macro'])
        g.W.cur = 1                                                 # that one counted: the same kind again
        lua.eval('B.step(70)')
        self.assertEqual(self.calls(g, 'Launch')[-1], 'LaunchSatellite:eq_arg_satellite_02_macro')

    def test_a_find_mission_launches_probes_first(self):
        lua, g = self.bot(target=0, subtype='find', max=1)
        for t in (10, 20, 30):
            lua.execute('AP=false') if t > 10 else None
            lua.eval('B.step(%d)' % t)
        self.assertEqual(self.calls(g, 'Launch'), ['LaunchResourceProbe:eq_arg_resourceprobe_01_macro'])

    def test_a_restock_mission_gives_the_wares_docks_and_sells_them_to_the_station(self):
        lua, g = self.bot(subtype='restock', class_='station', dist=5000.0, cur=0, max=0,
                          delivery=[['energycells', 40]])
        lua.execute("W.trade={{id=61,ware='energycells',isbuyoffer=true},{id=62,ware='energycells',isbuyoffer=true,ismissionoffer=true}}")
        row = lua.eval('B.step(10)')
        self.assertIn('give_energycells=42_cargo', row)
        self.assertEqual(self.calls(g, 'ui:BotGive'), ['ui:BotGive:energycells=42:cargo'])
        self.assertIn('dock_start_autopilot', row)
        self.assertEqual(self.calls(g, 'ui:DockKit'), ['ui:DockKit'])
        lua.execute('DOCK=true')
        for t in range(11, 100):                                    # the docking flight steps every tick: asked, granted
            lua.eval('B.step(%d)' % t)
        self.assertEqual(self.calls(g, 'dock:'), ['dock:777ULL'])
        g.W.docked = True
        lua.eval('B.step(100)')                                     # the flight sees the ship docked
        row = lua.eval('B.step(110)')
        self.assertIn('sell_energycells_offer=61', row)
        self.assertEqual(self.calls(g, 'trade'), ['trade:61:42:true'])
        self.assertEqual(self.calls(g, 'signal'), ['signal:docked_player_trade_added'])

    def test_items_for_a_person_are_given_and_handed_over_in_the_conversations_choice(self):
        lua, g = self.bot(subtype='deliver', class_='npc', dist=50.0, cur=1, max=3, refs=[['inventory_wares', 'inv_spaceweed']])
        lua.execute("W.options={'Leave','Give 2x Ware inv_spaceweed'}")
        row = lua.eval('B.step(10)')
        self.assertEqual(self.calls(g, 'ui:BotGive'), ['ui:BotGive:inv_spaceweed=4:item'])
        self.assertIn('talk_start_npc=777', row)
        row = lua.eval('B.step(20)')
        self.assertIn('talk_choice=2', row)
        self.assertEqual(self.calls(g, 'choose'), ['choose:2'])

    def test_at_a_station_the_people_are_asked_in_turn_and_the_list_choice_is_taken(self):
        lua, g = self.bot(subtype='deliver', class_='station', dist=500.0, docked=True, refs=[['inventory_wares', 'inv_spaceweed']])
        lua.execute("W.npcs={make_id('41'),make_id('42')}")
        lua.execute("B=X4LAN_UI_REPLAY_CORE.mission_bot(tools,10)")
        lua.eval('B.step(10)')                                      # docking starts (the flight sees it docked at once)
        lua.eval('B.step(11)')
        self.assertIn('talk_start_npc=41', lua.eval('B.step(20)'))
        for t in (30, 40, 50):
            lua.eval('B.step(%d)' % t)                              # nobody offers it: the talk ends, the next person
        self.assertEqual(self.calls(g, 'cancel'), ['cancel'])
        self.assertEqual(self.calls(g, 'talk:'), ['talk:41', 'talk:42'])
        lua.execute("W.options={'Deliver...'}")
        self.assertIn('talk_choice=1_list', lua.eval('B.step(60)'))

    def test_docked_where_the_mission_no_longer_is_the_ship_undocks(self):
        lua, g = self.bot(subtype='transport', class_='station', dist=500.0)
        lua.eval('B.step(10)')
        g.W.docked = True
        lua.eval('B.step(11)')                                      # docked at 777
        g.W.target = 778                                            # the passengers' next station
        lua.execute("C.IsComponentClass=function(id,c) return c=='station' end")
        self.assertIn('action=undock_granted', lua.eval('B.step(20)'))
        self.assertEqual(self.calls(g, 'undock'), ['undock'])

    def test_a_patrol_or_rescue_fires_only_at_hostiles_and_mines(self):
        lua, g = self.bot(dist=800.0, subtype='rescue')             # the ship to rescue: not shot
        self.assertNotIn('action=fire', lua.eval('B.step(10)'))
        self.assertNotIn('aim:2:1', values(g.calls))
        lua, g = self.bot(dist=800.0, subtype='rescue', class_='mine')
        self.assertRegex(lua.eval('B.step(10)'), r'action=\S*fire')
        lua, g = self.bot(dist=800.0, subtype='patrol', class_='station')
        self.assertNotIn('action=fire', lua.eval('B.step(10)'))
        lua, g = self.bot(dist=800.0, subtype='patrol', enemy=True)
        self.assertRegex(lua.eval('B.step(10)'), r'action=\S*fire')

    def test_type_words(self):
        lua, g = lua_client()
        words = lua.eval("X4LAN_UI_REPLAY_CORE.bot_type_words('generic','deliver')")
        self.assertEqual(sorted(words.keys()), ['deliver', 'generic'])


def to_lua(value):
    if isinstance(value, (list, tuple)):
        return '{' + ','.join(to_lua(v) for v in value) + '}'
    if isinstance(value, str):
        return repr(value)
    return str(value)


LOG = '''\
[X4LAN] MT_GM_ASK gen=GM_Scan variant=1 slot=1 player=0x11 ship=0x21 sector=Grand Exchange I stations=8 time=10
UI_REPLAY_SCRIPT tick=110 op=offers_mark ok=true result=n=3
UI_REPLAY_SCRIPT tick=120 op=gm_force ok=true result=signalled GM_Scan:1 slot=1
[X4LAN] MT_GM result=generated gen=GM_Scan variant=1 slot=1 player=0x11 station=0x31 owner=argon sector=Grand Exchange I tried=1 reward=1000 name=Scan the Station time=12
UI_REPLAY_SCRIPT tick=270 op=offer_accept_new ok=true result=accepted other/scan argon Scan_the_Station
UI_REPLAY_SCRIPT tick=315 op=mis_new ok=true result=new=1 Scan_the_Station
UI_REPLAY_SCRIPT tick=330 op=mis_list ok=true result=n=1 Scan_the_Station
UI_REPLAY_SCRIPT tick=420 op=bot ok=true result=MT_BOT mission=900 type=other/scan progress=0/1 target=777/station enemy=false distance=9000 action=autopilot objective=Scan_the_station
Error in MD cue md.GM_Scan.Something
UI_REPLAY_SCRIPT tick=900 op=bot ok=true result=MT_BOT mission=900 type=other/scan progress=1/1 target=777/station enemy=false distance=200 action=scan objective=Scan_the_station
[X4LAN] MT_REAL end=completed name=Scan the Station reward=1000 player=0x11 money=5 time=40
[X4LAN] MT_GM_END gen=GM_Scan variant=1 slot=1 player=0x11 value=1 money=5 time=41
UI_REPLAY_SCRIPT tick=530 op=mis_list ok=true result=n=1 Scan_the_Station
'''
LOG2 = '''\
UI_REPLAY_SCRIPT tick=120 op=gm_force ok=true result=signalled GM_Scan:1 slot=1
UI_REPLAY_SCRIPT tick=330 op=mis_list ok=true result=n=0
[X4LAN] MT_GM_ASK gen=GM_Scan variant=1 slot=2 player=0x12 ship=0x22 sector=Argon Prime stations=8 time=13
[X4LAN] MT_GM result=no_variant gen=GM_Scan variant=1 slot=2 player=0x12 tried=8 time=15
UI_REPLAY_SCRIPT tick=470 op=offer_accept_new ok=true result=none
UI_REPLAY_SCRIPT tick=530 op=mis_list ok=true result=n=0
'''


class PlanRowLedgerTests(unittest.TestCase):
    def test_the_schedule_staggers_the_players_and_every_plan_holds_the_canonical_ops(self):
        tests, end = sweep.schedule(['gm:GM_Scan:1', 'gm:GM_Patrol:2'], 2, 600)
        self.assertEqual([(t.mission, t.slot, t.ask) for t in tests][:2], [('gm:GM_Scan:1', 1, 120), ('gm:GM_Scan:1', 2, 320)])
        self.assertGreater(tests[2].ask, tests[1].until)
        plans = sweep.plans(tests, 2, 600)
        for plan in plans:
            self.assertEqual([e for e in plan if e[1] == 'gm_force'], [(t.ask, 'gm_force', t.gen, t.variant, t.slot) for t in tests])
            self.assertIn((31, 'god', 1), plan)
            self.assertIn((32, 'god', 2), plan)
        self.assertEqual([e[0] for e in plans[1] if e[1] == 'offer_accept_new'], [tests[1].accept, tests[3].accept])
        self.assertEqual([e[1] for e in plans[0] if e[1] == 'bot'], ['bot', 'bot'])

    def test_rows_make_levels_and_player_one_is_the_reference(self):
        with tempfile.TemporaryDirectory() as d:
            a, b = Path(d) / 'c1.log', Path(d) / 'c2.log'
            a.write_text(LOG, encoding='utf-8')
            b.write_text(LOG2, encoding='utf-8')
            tests, _ = sweep.schedule(['gm:GM_Scan:1'], 2, 600)
            results = sweep.judge(tests, [sweep.read_client(a), sweep.read_client(b)])
        one, two = results[('gm:GM_Scan:1', 1)], results[('gm:GM_Scan:1', 2)]
        self.assertEqual(one['level'], 'completed')
        self.assertTrue(one['own_only'])
        self.assertEqual(one['errors'], 1)
        self.assertEqual(two['level'], 'no_variant')
        verdict = sweep.verdicts(results, 2)
        self.assertEqual(verdict[('gm:GM_Scan:1', 1)], 'reference')
        self.assertTrue(verdict[('gm:GM_Scan:1', 2)].startswith('FAIL: reached no_variant, player 1 completed'))

    def test_solo_is_player_one_alone_and_its_score_is_open_until_completed(self):
        tests, _ = sweep.schedule(['gm:GM_Scan:1', 'gm:GM_Patrol:1'], 2, 600, solo=True)
        self.assertEqual([t.slot for t in tests], [1, 1])
        plans = sweep.plans(tests, 2, 600)
        self.assertEqual([e[1] for e in plans[1] if e[1] not in ('gm_force', 'mis_list', 'god', 'wallet', 'offers_shown')], [])   # the watcher only
        results = {('gm:GM_Scan:1', 1): {'level': 'objective', 'notes': [], 'errors': 0, 'own_only': True, 'name': 'x'},
                   ('gm:GM_Patrol:1', 1): {'level': 'completed', 'notes': [], 'errors': 0, 'own_only': True, 'name': 'y'}}
        verdict = sweep.verdicts(results, 2, solo=True)
        self.assertEqual(verdict, {('gm:GM_Scan:1', 1): 'open: reached objective', ('gm:GM_Patrol:1', 1): 'pass'})
        ledger = sweep.record({'missions': {}, 'starts': {}}, 'discover', 'r1', results, verdict, False, solo=True)
        self.assertEqual(ledger['missions']['gm:GM_Patrol:1']['sp']['best'], 'completed')
        self.assertNotIn('1', ledger['missions']['gm:GM_Patrol:1'])

    def test_a_mismatch_that_heals_is_a_note_and_one_that_does_not_is_a_split(self):
        with tempfile.TemporaryDirectory() as d:
            Path(d, 'desyncs.log').write_text(''.join(line + chr(10) for line in (
                '18:37:36 NATIVE_GATE DESYNC tick=40107 slots=2 first=40107 mismatches=1',
                '18:37:36 NATIVE_GATE RESYNC tick=40108 mismatches=1')))
            self.assertEqual(sweep.split_state(d), ([], [(40107, 40108)]))
            Path(d, 'desyncs.log').write_text(''.join(line + chr(10) for line in (
                '17:13:20 NATIVE_GATE STALL slot=1 tick=9714 waited_ms=1013',
                '17:20:00 NATIVE_GATE DESYNC tick=29918 slots=2 first=29918 mismatches=1')))
            split, healed = sweep.split_state(d)
            self.assertEqual(healed, [])
            self.assertIn('DESYNC tick=29918', split[0])
        self.assertEqual(sweep.split_state(None), ([], []))

    def test_each_mission_gets_the_drive_window_of_its_playbook(self):
        with tempfile.TemporaryDirectory() as d:
            Path(d, 'gm_GM_Scan_1.json').write_text(json.dumps({'id': 'gm:GM_Scan:1', 'minutes': 10}), encoding='utf-8')
            Path(d, 'gm_GM_BuildStation_3.json').write_text(json.dumps({'id': 'gm:GM_BuildStation:3', 'minutes': 90}), encoding='utf-8')
            Path(d, 'gm_GM_BringItems_1.json').write_text(json.dumps({'id': 'gm:GM_BringItems:1', 'minutes': 2}), encoding='utf-8')
            window = sweep.drive_windows(d)
        self.assertEqual(window('gm:GM_Scan:1'), 15 * 60 * 30)                 # 1.5 times a person's play-through
        self.assertEqual(window('gm:GM_BuildStation:3'), int(sweep.DRIVE_MAX * 60 * 30))
        self.assertEqual(window('gm:GM_BringItems:1'), int(sweep.DRIVE_MIN * 60 * 30))
        self.assertEqual(window('gm:GM_Unknown:1'), int(sweep.DRIVE_DEFAULT * 60 * 30))
        tests, _ = sweep.schedule(['gm:GM_Scan:1', 'gm:GM_BringItems:1'], 2, window, solo=True)
        self.assertEqual([t.drive for t in tests], [15 * 60 * 30, int(sweep.DRIVE_MIN * 60 * 30)])
        self.assertGreater(tests[1].ask, tests[0].abort)
        bots = [e for e in sweep.plans(tests, 2, window)[0] if e[1] == 'bot']
        self.assertEqual([e[2] for e in bots], [t.drive for t in tests])

    def test_the_ledger_keeps_the_best_level_and_every_run(self):
        ledger = {'missions': {}, 'starts': {}}
        results = {('gm:GM_Scan:1', 1): {'level': 'started', 'notes': [], 'errors': 0, 'own_only': True, 'name': 'x'}}
        sweep.record(ledger, 'discover', 'r1', results, {('gm:GM_Scan:1', 1): 'reference'}, False)
        results[('gm:GM_Scan:1', 1)]['level'] = 'generated'
        sweep.record(ledger, 'fight', 'r2', results, {('gm:GM_Scan:1', 1): 'reference'}, False)
        row = ledger['missions']['gm:GM_Scan:1']['1']
        self.assertEqual(row['best'], 'started')
        self.assertEqual([r['world'] for r in row['runs']], ['discover', 'fight'])
        results[('gm:GM_Scan:1', 1)]['level'] = 'completed'
        sweep.record(ledger, 'fight', 'r3', results, {('gm:GM_Scan:1', 1): 'reference'}, True)     # a split never counts
        self.assertEqual(row['best'], 'started')
        with tempfile.TemporaryDirectory() as d:
            sweep.save(ledger, Path(d) / 'l.json')
            self.assertEqual(sweep.load(Path(d) / 'l.json'), json.loads(json.dumps(ledger)))


RUN = {'when': '2026-11-23 17:37', 'world': 'discover', 'run': 'r1', 'level': 'started', 'verdict': 'reference',
       'errors': 0, 'notes': []}
HQ_PLOT_ID = 'plot:x4ep1_mentor_subscription'


def renamed_ledger():
    """A ledger kept before the catalogue's renames (the shape of .local/mission-sweep/ledger.json): rows of the HQ plot
    under its old guild id and under its new one, rows of the phantom generic variant renamed to none, a current id."""
    later = dict(RUN, when='2026-11-24 09:00', run='r2', level='generated')
    return {'missions': {
        'guild:x4ep1_mentor_subscription': {'1': {'best': 'started', 'runs': [dict(RUN)]}},
        HQ_PLOT_ID: {'1': {'best': 'generated', 'runs': [later]}},
        'gm:GM_AchieveCoverage:1': {'sp': {'best': 'none', 'runs': [dict(RUN, level='no_variant',
                                                                         verdict='FAIL: the clients split')]}},
        'gm:GM_Scan:1': {'sp': {'best': 'completed', 'runs': [dict(RUN, level='completed', verdict='pass')]}}},
        'starts': {}}


def run_count(missions):
    """Every run row of a ledger's missions (or its excluded ids)."""
    return sum(len(row.get('runs', [])) for columns in missions.values() for row in columns.values())


class RenamedLedgerTests(unittest.TestCase):
    """Ledger rows and playbooks kept under an id the catalogue renamed (mission_catalog.RENAMED) are its first new id's;
    an id renamed to none is no mission: its rows are kept apart, counted nowhere and named as excluded."""

    def test_the_first_new_id_takes_the_old_ids_rows_and_one_renamed_to_none_is_kept_apart(self):
        ledger = renamed_ledger()
        carried = sweep.carry(ledger)
        self.assertNotIn('guild:x4ep1_mentor_subscription', carried['missions'])
        plot = carried['missions'][HQ_PLOT_ID]['1']
        self.assertEqual([run['run'] for run in plot['runs']], ['r1', 'r2'])           # both, in time order
        self.assertEqual(plot['runs'][0]['was'], 'guild:x4ep1_mentor_subscription')
        self.assertNotIn('was', plot['runs'][1])
        self.assertEqual(plot['best'], 'started')                                       # the better one (a chain's levels)
        for inside in catalog.RENAMED['guild:x4ep1_mentor_subscription'][1:]:
            self.assertNotIn(inside, carried['missions'])                   # the research missions were inside it
        self.assertNotIn('gm:GM_AchieveCoverage:1', carried['missions'])
        self.assertEqual(carried['excluded']['gm:GM_AchieveCoverage:1'], ledger['missions']['gm:GM_AchieveCoverage:1'])
        self.assertEqual(carried['missions']['gm:GM_Scan:1'], ledger['missions']['gm:GM_Scan:1'])
        self.assertEqual(run_count(carried['missions']) + run_count(carried['excluded']), run_count(ledger['missions']))
        self.assertIn('guild:x4ep1_mentor_subscription', ledger['missions'])            # the ledger given is unchanged
        self.assertEqual(sweep.carry(carried), carried)                                 # carried once stays carried
        self.assertEqual(sweep.levels_of(HQ_PLOT_ID), sweep.levels_of('guild:x'))
        self.assertEqual(sweep.levels_of('gm:GM_Scan:1'), sweep.LEVELS)

    def test_a_loaded_ledger_is_carried_and_new_runs_go_to_the_new_id(self):
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 'ledger.json'
            path.write_text(json.dumps(renamed_ledger()), encoding='utf-8')
            ledger = sweep.load(path)
            self.assertEqual(ledger, sweep.carry(renamed_ledger()))
            results = {(HQ_PLOT_ID, 1): {'level': 'progress', 'end': None, 'notes': [], 'errors': 0}}
            sweep.record(ledger, 'w', 'r3', results, {(HQ_PLOT_ID, 1): 'reference'}, False,
                         levels=sweep.levels_of(HQ_PLOT_ID))
            sweep.save(ledger, path)
            again = sweep.load(path)
        row = again['missions'][HQ_PLOT_ID]['1']
        self.assertEqual(([run['run'] for run in row['runs']], row['best']), (['r1', 'r2', 'r3'], 'progress'))
        self.assertNotIn('guild:x4ep1_mentor_subscription', again['missions'])
        self.assertIn('gm:GM_AchieveCoverage:1', again['excluded'])

    def test_a_playbook_of_a_renamed_id_is_its_new_ids_and_one_renamed_to_none_is_no_ones(self):
        default = int(sweep.DRIVE_DEFAULT * 60 * 30)
        with tempfile.TemporaryDirectory() as d:
            Path(d, 'guild_x4ep1_mentor_subscription.json').write_text(
                json.dumps({'id': 'guild:x4ep1_mentor_subscription', 'minutes': 20}), encoding='utf-8')
            Path(d, 'gm_GM_AchieveCoverage_1.json').write_text(
                json.dumps({'id': 'gm:GM_AchieveCoverage:1', 'minutes': 30}), encoding='utf-8')
            window = sweep.drive_windows(d)
            self.assertEqual(window(HQ_PLOT_ID), 30 * 60 * 30)                         # 1.5 times its 20 minutes
            self.assertEqual(window(HQ_PLOT_ID + ':RM_EngineMod'), default)            # the others were inside it
            self.assertEqual(window('gm:GM_AchieveCoverage:1'), default)               # no mission
            # a playbook of the new id itself wins over a carried one
            Path(d, 'plot_x4ep1_mentor_subscription.json').write_text(
                json.dumps({'id': HQ_PLOT_ID, 'minutes': 10}), encoding='utf-8')
            self.assertEqual(sweep.drive_windows(d)(HQ_PLOT_ID), 15 * 60 * 30)
        self.assertEqual(sweep.carried_id('gm:GM_Scan:1'), 'gm:GM_Scan:1')
        self.assertEqual(sweep.carried_id('guild:x4ep1_mentor_subscription'), HQ_PLOT_ID)
        self.assertIsNone(sweep.carried_id('emergent:showcases'))

    def test_the_report_counts_carried_rows_names_the_excluded_and_counts_excluded_per_kind(self):
        missions = [{'id': HQ_PLOT_ID, 'family': 'plot', 'scope': 'faction'},
                    {'id': 'gm:GM_Scan:1', 'family': 'generic', 'scope': 'individual'}]
        excluded = [{'id': 'gm:GM_AchieveCoverage', 'files': [], 'why': 'its generator has no variant cue',
                     'was': ['gm:GM_AchieveCoverage:1']},
                    {'id': 'emergent:showcases', 'files': [], 'why': 'developer showcases', 'was': ['emergent:showcases']},
                    {'id': 'start:test_battle', 'files': [], 'why': 'debug start'}]
        lines = []
        sweep.report(renamed_ledger(), missions, out=lines.append, excluded=excluded)
        text = '\n'.join(lines)
        plot = next(line for line in lines if line.startswith(HQ_PLOT_ID))
        self.assertIn('p1 started', plot)                                               # the old id's rows, carried
        self.assertRegex(text, r'plot\s+1 missions,\s+1 played at least once')
        self.assertRegex(text, r'generic\s+1 missions,\s+1 played at least once')      # the dropped id counts nowhere
        self.assertIn('single player: the bot completed 1 of 2 missions', text)
        self.assertIn('gm:GM_AchieveCoverage:1: 1 run; EXCLUDED as gm:GM_AchieveCoverage: its generator has no variant '
                      'cue', text)
        self.assertIn('3 left out (EXCLUDED): emergent 1, gm 1, start 1', text)
        self.assertIn('mission_catalog.py --json', lines[-1])
        self.assertFalse(any('guild:x4ep1_mentor_subscription' in line for line in lines))
        plain = []
        sweep.report({'missions': {}, 'starts': {}}, missions, out=plain.append)       # no EXCLUDED rows given: no count
        self.assertFalse(any('EXCLUDED' in line or 'excluded' in line for line in plain))


@unittest.skipUnless(os.environ.get('X4LAN_LEDGER'), 'the real ledger: X4LAN_LEDGER=.../.local/mission-sweep/ledger.json '
                                                     '(read only: a copy of it is carried in a temporary folder)')
class RealLedgerTests(unittest.TestCase):
    def test_a_copy_of_the_real_ledger_is_carried_and_the_real_one_stays_as_it_is(self):
        real = Path(os.environ['X4LAN_LEDGER'])
        before = real.read_bytes()
        raw = json.loads(before)
        with tempfile.TemporaryDirectory() as d:
            copy = Path(d) / 'ledger.json'
            copy.write_bytes(before)
            sweep.save(sweep.load(copy), copy)
            again = sweep.load(copy)
        self.assertEqual(real.read_bytes(), before)
        for old in catalog.RENAMED:
            self.assertNotIn(old, again['missions'])
        for old in raw['missions']:
            if catalog.RENAMED.get(old) == ():
                self.assertIn(old, again['excluded'])
        kept = run_count(again['missions']) + run_count(again.get('excluded', {}))
        self.assertEqual(kept, run_count(raw['missions']) + run_count(raw.get('excluded', {})))   # no run lost


class GmForceOffersTests(unittest.TestCase):
    """GmForce turns the stock offers off while it runs; every way a force ends gives its hold back, and the last one
    restores the manager's flag as it was (left off, it stopped the signal leaks, the NPC location missions and the
    sweep's SlotOffers for the rest of the session)."""

    def setUp(self):
        text = (ROOT / 'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        start = text.index('<cue name="GmForce" instantiate="true"')
        self.force = text[start:text.index('<cue name="MtRealCompleted"', start)]
        self.text = text

    def test_every_end_releases_the_hold_first(self):
        lines = [line.strip() for line in self.force.splitlines() if line.strip()]
        ends = [i for i, line in enumerate(lines) if line == '<cancel_cue cue="GmForce"/>']
        self.assertEqual(len(ends), 4)   # unknown generator, no variant, the mission's end, the time limit
        for i in ends:
            self.assertEqual(lines[i - 1], '<include_actions ref="X4LAN_GmForceRelease"/>')

    def library(self, name):
        text = self.text[self.text.index('<library name="%s" purpose="include_actions">' % name):]
        return text[:text.index('</library>')]

    def test_the_hold_is_counted_and_the_flag_restored(self):
        self.assertIn('<cue name="GmForceState">', self.text)
        # the force takes the hold before it removes the standing offers
        self.assertLess(self.force.index('<include_actions ref="X4LAN_GmForceTake"/>'),
                        self.force.index('<signal_cue cue="md.GenericMissions.RemoveAllOffers" check="false"/>'))
        self.assertNotIn('$Disabled" exact="true"', self.force)   # only through the take
        # both libraries name the state cue in full: the bot's op scripts include them too
        take = self.library('X4LAN_GmForceTake')
        self.assertLess(take.index('<set_value name="md.X4LAN_UiReplay.GmForceState.$live" operation="add"/>'),
                        take.index('<set_value name="md.GenericMissions.Manager.$Disabled" exact="true"/>'))
        self.assertIn('<set_value name="$Held" exact="true"/>', take)
        release = self.library('X4LAN_GmForceRelease')
        self.assertIn('<set_value name="md.X4LAN_UiReplay.GmForceState.$live" operation="subtract"/>', release)
        self.assertIn('<set_value name="md.GenericMissions.Manager.$Disabled" exact="md.X4LAN_UiReplay.GmForceState.$was"/>', release)
        self.assertIn('@$Held', release)   # a force gives its hold back once
        self.assertNotIn(' GmForceState.', release.replace('md.X4LAN_UiReplay.GmForceState.', ''))

    def test_md_signal_coverage_shares_the_hold(self):
        """md_signal's coverage turns the stock offers off as GmForce does: through the same take, and every way its
        instance ends gives the hold back."""
        text = (ROOT / 'tools/dev/native_gate_bot_op_md_signal.xml').read_text(encoding='utf-8')
        self.assertNotIn('$Disabled" exact="true"', text)
        self.assertEqual(text.count('<include_actions ref="md.X4LAN_UiReplay.X4LAN_GmForceTake"/>'), 1)
        lines = [line.strip() for line in text.splitlines() if line.strip()]
        ends = [i for i, line in enumerate(lines) if line == '<cancel_cue cue="MdSignal"/>']
        self.assertEqual(len(ends), 3)   # distress end, coverage end, the time limit
        for i in ends:
            self.assertEqual(lines[i - 1], '<include_actions ref="md.X4LAN_UiReplay.X4LAN_GmForceRelease"/>')


def one_thread(guild_cue, thread_cue, register_cue, submission_lines, situations=''):
    """A guild thread as a subscription file defines it: its register cue sets $ThreadID and $Thread, its library sets
    the submissions (the shape of x4ep1_*_subscriptions.xml, made-up names)."""
    library = thread_cue + '_Get_Submissions'
    return ('<cue name="%s"><cues><cue name="%s"><actions>'
            '<set_value name="$ThreadID" exact="\'$%s\'"/>'
            '<set_value name="$Thread" exact="table[$ID = $ThreadID, $ThreadConditionLibs = [%s], '
            '$MissionType = missiontype.trade, $SubMissionLib = %s]"/>'
            '</actions></cue><library name="%s"><actions><set_value name="$Submissions" exact="table[]"/>%s'
            '</actions></library></cues></cue>' % (thread_cue, register_cue, thread_cue.lower(), situations, library,
                                                   library, submission_lines))


def submission_line(key, script, cue):
    return '<set_value name="$Submissions.$%s" exact="table[$Cue = md.%s.%s, $MissionType = missiontype.find]"/>' % (key, script, cue)


def guild_file(script, guild_cue, threads, submission_cues=''):
    return ('<mdscript name="%s"><cues><cue name="Start"><cues><cue name="%s"><cues>%s</cues></cue></cues></cue>%s'
            '</cues></mdscript>' % (script, guild_cue, ''.join(threads), submission_cues))


def submission_cue(name, library):
    """A submission cue: instantiated, run by its own signal (the thread manager's), it starts a generic library."""
    return ('<cue name="%s" instantiate="true"><conditions><event_cue_signalled/></conditions>'
            '<cues><cue name="%s_Ref" ref="md.%s.Start"/></cues></cue>' % (name, name, library))


WAR = guild_file('X4Ep1_War_Subscriptions', 'ARG_VS_XENON', [
    one_thread('ARG_VS_XENON', 'ARG_VS_XENON_Reinforce_Defence', 'ARG_VS_XENON_Reinforce_Defence_Register',
               submission_line('coverage', 'X4Ep1_War_Subscriptions', 'Coverage__Standard'),
               'Situation__Cold_War, Situation__Contention'),
    one_thread('ARG_VS_XENON', 'ARG_VS_XENON_Gather_Intel', 'ARG_VS_XENON_Preemptive_Gather_Intel',
               submission_line('scan', 'X4Ep1_War_Subscriptions', 'Scan__Standard')),
    one_thread('ARG_VS_XENON', 'ARG_VS_XENON_Support_Invasion', 'ARG_VS_XENON_Preemptive_Support_Invasion',
               '<!--' + submission_line('invasion', 'X4Ep1_War_Subscriptions', 'Invasion__Standard') + '-->')],
    submission_cue('Coverage__Standard', 'GM_E') + submission_cue('Scan__Standard', 'GM_Scan')
    + submission_cue('Invasion__Standard', 'GM_Dead_Invasion'))
# A DLC's guild in a file not named *subscription*, drawing a base file's submission cue (as the Segaris Pioneers do)
PIONEERS = guild_file('X4Ep1_Trade_Terran', 'PIONEERS_GUILD', [
    one_thread('PIONEERS_GUILD', 'PIONEERS_GUILD_Danger_Area', 'PIONEERS_GUILD_Danger_Area_Register',
               submission_line('scan', 'X4Ep1_War_Subscriptions', 'Scan__Standard'),
               'md.X4Ep1_War_Subscriptions.Situation__Always')])
LIBRARY_ONLY = '<mdscript name="%s"><cues><library name="Start"/></cues></mdscript>'

MENTOR = '''<mdscript name="X4Ep1_Mentor_Subscriptions"><cues>
 <cue name="Skipped_Warp_Research_1"><conditions><event_cue_signalled cue="md.Setup.Start"/>
  <check_value value="player.module == 'custom_creative'"/></conditions></cue>
 <cue name="Start" namespace="this"><conditions><event_cue_signalled cue="md.Setup.Start"/></conditions><cues>
  <cue name="UnlockResearch"><conditions><event_cue_signalled/></conditions></cue>
  <cue name="Phase_SignalLeak"><conditions><event_cue_signalled/></conditions>
   <actions><create_mission cue="$MissionCue" name="{1,1}" type="missiontype.plot"/></actions></cue>
  <cue name="Phases"><actions><signal_cue cue="UnlockResearch"/><signal_cue cue="Phase_SignalLeak"/></actions></cue>
  <cue name="RM_EngineMod" namespace="this"><conditions><event_cue_completed cue="UnlockResearch"/></conditions>
   <actions><set_value name="$ResearchWare" exact="ware.research_mod_engine_mk1"/></actions><cues>
   <cue name="RM_EngineMod_StartMission"><conditions><event_cue_signalled/></conditions>
    <actions><create_mission cue="$MissionCue" name="{1,2}" type="missiontype.plot"/></actions></cue>
   <cue name="RM_EngineMod_Go"><actions><signal_cue cue="RM_EngineMod_StartMission"/></actions></cue>
   <cue name="RM_EngineMod_ProductionAborted"><actions><remove_mission cue="$MissionCue" type="aborted"/></actions></cue>
   <cue name="RM_EngineMod_Delivered"><actions><remove_mission cue="$MissionCue" type="completed"/></actions></cue>
  </cues></cue>
  <cue name="RM_ShipMod" namespace="this"><conditions><event_cue_completed cue="UnlockResearch"/></conditions>
   <actions><set_value name="$ResearchWare" exact="ware.research_mod_ship_mk1"/></actions><cues>
   <cue name="RM_ShipMod_Mission"><cues>
    <cue name="RM_ShipMod_StartMission" instantiate="true"><conditions><event_cue_signalled/></conditions>
     <actions><create_mission cue="$MissionCue" name="{1,4}" type="missiontype.plot"/></actions></cue>
    <cue name="RM_ShipMod_Delivered"><conditions><event_cue_signalled/></conditions>
     <actions><remove_mission cue="$MissionCue" type="completed"/><cancel_cue cue="RM_ShipMod_Mission"/></actions></cue>
   </cues></cue>
  </cues></cue>
  <cue name="RM_Venture" namespace="this"><conditions><event_cue_signalled/></conditions><cues>
   <cue name="RM_Venture_StartMission_V2"><actions><create_mission cue="$MissionCue" name="{1,3}" type="missiontype.plot"/></actions></cue>
   <cue name="RM_Venture_Finish"><conditions><event_cue_signalled/></conditions><actions><cancel_cue cue="RM_Venture"/></actions></cue>
  </cues></cue>
 </cues></cue>
</cues></mdscript>'''

NPC_MISSIONS = '''<mdscript name="NPC_Missions"><cues><cue name="Manager"><cues>
 <cue name="SelectMission" instantiate="true"><conditions><event_cue_signalled/></conditions><cues>
  <cue name="SelectMission_Signal_GM"><actions><do_any>
   <set_value name="$Cue" exact="md.GM_A.GenerateNPCMission"/>
   <!--<set_value name="$Cue" exact="md.GM_T.GenerateNPCMission"/>-->
  </do_any><signal_cue_instantly cue="$Cue"/></actions></cue>
 </cues></cue>
</cues></cue></cues></mdscript>'''

# What a game never runs: a debug cue, a debug check, a cue nothing signals, a commented-out cue; and one that runs.
STORY_SHORTCUTS = '''<mdscript name="Story_P"><cues><cue name="Start"><conditions><event_cue_signalled cue="md.Setup.Start"/></conditions><cues>
 <cue name="Debug_Relations"><actions><set_faction_relation faction="faction.argon" otherfaction="faction.teladi" value="0"/></actions></cue>
 <cue name="Cheat"><conditions><check_value value="player.debug"/></conditions><actions><set_faction_active faction="faction.xenon" active="false"/></actions></cue>
 <cue name="Never"><conditions><event_cue_signalled/></conditions><actions><create_station name="$S" macro="macro.x_macro" sector="player.sector"/></actions></cue>
 <cue name="Stopped"><actions><cancel_cue cue="Never"/></actions></cue>
 <!--<cue name="Ch2_Old"><actions><set_faction_relation faction="faction.argon" otherfaction="faction.paranid" value="0"/></actions></cue>-->
 <cue name="Ch1_Begin"><actions><create_mission cue="this" name="{1,1}"/></actions></cue>
 <cue name="Ch1_Debug_Guidance"><actions><create_mission cue="this" name="'guidance'"/></actions></cue>
</cues></cue></cues></mdscript>'''
STORY_WAR = '''<mdscript name="Story_Q"><cues><cue name="Start"><cues>
 <cue name="Ch1_War"><conditions><event_cue_signalled/></conditions>
  <actions><set_faction_relation faction="faction.argon" otherfaction="faction.xenon" value="-1"/></actions></cue>
 <cue name="Go"><actions><signal_cue cue="Ch1_War"/></actions></cue>
</cues></cue></cues></mdscript>'''
MADSCIENTIST = '''<mdscript name="GMC_MadScientist"><cues>
 <cue name="StartInstances"><conditions><event_cue_signalled cue="md.Setup.Start"/></conditions>
  <cues><cue name="GMC_MadScientist_Ref" ref="md.GMC_MadScientist.Start"/></cues></cue>
 <library name="Start"><cues>
  <cue name="TriggerMission"><conditions><event_cue_signalled/></conditions><cues><cue name="MadScientist_Ref" ref="md.GM_BringItems.Start"/></cues></cue>
  <cue name="TriggerPeriodicCheck" checkinterval="1500s" instantiate="true"><actions><signal_cue cue="TriggerMission"/></actions></cue>
 </cues></library>
</cues></mdscript>'''
SHOWCASES = '''<mdscript name="Showcases"><cues><cue name="SC1" instantiate="true"><conditions><event_cue_signalled/></conditions>
 <actions><create_mission cue="this" name="'showcase'"/></actions><force name="Showcase 1"/></cue></cues></mdscript>'''
SETUP_DEBUG = '''<mdscript name="Setup"><cues><cue name="Debug_Setup_SkipperShip"><conditions><check_value value="player.debug"/></conditions>
 <cues><cue name="Debug_Setup_SkipperShip_Guidance"><actions><create_mission cue="$M" name="'debug'"/></actions></cue></cues></cue></cues></mdscript>'''
ODD_SOURCE = '''<mdscript name="Odd_Source"><cues><cue name="Start"><conditions><event_cue_signalled cue="md.Setup.Start"/></conditions>
 <actions><create_mission cue="this" name="{1,1}"/></actions></cue></cues></mdscript>'''


def write_tree(root, files):
    """Writes made-up game files ({'base/md/x.xml': text}) under root."""
    for name, text in files.items():
        path = Path(root) / name
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(text, encoding='utf-8')
    return Path(root)


def md_tree(root, files):
    return catalog.scripts(write_tree(root, {'base/md/' + name: text for name, text in files.items()}))


# An NPC location mission (gmnpc:GM_Scan:1) for both players: player 1's client logs its offer, the bot's take, the MD's
# accept, the list that holds it and the end; player 2's NpcForce placed no client at any station.
NPC_LOG = '''\
[X4LAN] MT_NPC_ASK gen=GM_Scan variant=1 slot=1 player=0x11 ship=0x21 sector=Argon Prime stations=6 time=5
UI_REPLAY_SCRIPT tick=110 op=offers_mark ok=true result=n=0
UI_REPLAY_SCRIPT tick=120 op=npc_force ok=true result=signalled GM_Scan:1 slot=1
[X4LAN] MT_NPC_WAIT gen=GM_Scan variant=1 slot=1 player=0x11 station=0x31 owner=argon sector=Argon Prime tried=6 time=6
UI_REPLAY_SCRIPT tick=330 op=bot ok=true result=MT_BOT take=npc action=npc_dock_start_autopilot_station=49_flight=1
UI_REPLAY_SCRIPT tick=870 op=mis_list ok=true result=n=0
[X4LAN] MT_NPC result=generated gen=GM_Scan variant=1 slot=1 player=0x11 station=0x31 owner=argon sector=Argon Prime tried=6 asks=1 client=0x41 reward=20000 name=Inspect the Freighter time=60
UI_REPLAY_SCRIPT tick=2400 op=bot ok=true result=MT_BOT take=npc action=npc_talk_start_client=65_talk=1
UI_REPLAY_SCRIPT tick=2460 op=bot ok=true result=MT_BOT take=npc action=npc_ask_choice=2
UI_REPLAY_SCRIPT tick=2520 op=bot ok=true result=MT_BOT take=npc action=npc_accept_menu
[X4LAN] MT_NPC_ACCEPTED gen=GM_Scan variant=1 slot=1 player=0x11 client=0x41 time=90
UI_REPLAY_SCRIPT tick=2670 op=mis_list ok=true result=n=1 Inspect_the_Freighter
UI_REPLAY_SCRIPT tick=2700 op=bot ok=true result=MT_BOT mission=901 type=other/scan progress=0/1 target=777/ship enemy=false distance=9000 action=npc_leave_undock_granted objective=Scan_the_freighter
UI_REPLAY_SCRIPT tick=5000 op=bot ok=true result=MT_BOT mission=901 type=other/scan progress=1/1 target=777/ship enemy=false distance=200 action=scan objective=Scan_the_freighter
[X4LAN] MT_REAL end=completed name=Inspect the Freighter reward=20000 player=0x11 money=5 time=200
[X4LAN] MT_NPC_END gen=GM_Scan variant=1 slot=1 player=0x11 value=1 money=5 time=201
[X4LAN] MT_NPC_ASK gen=GM_Scan variant=1 slot=2 player=0x12 ship=0x22 sector=Argon Prime stations=4 time=10
[X4LAN] MT_NPC result=no_scene gen=GM_Scan variant=1 slot=2 player=0x12 tried=4 scenes=4 asks=2 time=11
UI_REPLAY_SCRIPT tick=9900 op=mis_abort_new ok=true result=aborted=0
'''
NPC_LOG2 = '''\
UI_REPLAY_SCRIPT tick=120 op=npc_force ok=true result=signalled GM_Scan:1 slot=1
[X4LAN] MT_NPC result=generated gen=GM_Scan variant=1 slot=1 player=0x11 station=0x31 owner=argon sector=Argon Prime tried=6 asks=1 client=0x41 reward=20000 name=Inspect the Freighter time=60
UI_REPLAY_SCRIPT tick=2670 op=mis_list ok=true result=n=0
[X4LAN] MT_NPC_ASK gen=GM_Scan variant=1 slot=2 player=0x12 ship=0x22 sector=Argon Prime stations=4 time=10
[X4LAN] MT_NPC result=no_scene gen=GM_Scan variant=1 slot=2 player=0x12 tried=4 scenes=4 asks=2 time=11
UI_REPLAY_SCRIPT tick=10100 op=mis_abort_new ok=true result=aborted=0
'''


class NpcSweepTests(unittest.TestCase):
    """The NPC location missions in the sweep: gmnpc ids from the stock scripts, planned with npc_force in place of
    gm_force (the bot takes the offer itself), their rows read into the same levels."""

    def test_npc_missions_are_forced_by_npc_force_and_the_bot_takes_them(self):
        tests, _ = sweep.schedule(['gmnpc:GM_Scan:1', 'gm:GM_Scan:1'], 2, 600)
        npc = [t for t in tests if t.npc]
        self.assertEqual([t.slot for t in npc], [1, 2])
        for t in npc:
            self.assertEqual(t.bot, t.accept)                         # no accept op: the bot takes it in person
            self.assertEqual(t.drive, 600 + sweep.NPC_TAKE)
        self.assertGreater(tests[2].ask, npc[1].until)
        plans = sweep.plans(tests, 2, 600)
        for plan in plans:
            self.assertEqual([e for e in plan if e[1] == 'npc_force'], [(t.ask, 'npc_force', 'GM_Scan', 1, t.slot) for t in npc])
            self.assertEqual([e[0] for e in plan if e[1] == 'gm_force'], [t.ask for t in tests if not t.npc])
            self.assertEqual([e for e in plan if e[1] == 'every'],
                             [(t.bot, 'every', sweep.NPC_LIST_EVERY, t.abort - 30, [['mis_list']]) for t in npc])
        own = plans[0]
        self.assertIn((npc[0].bot, 'bot', npc[0].drive), own)
        self.assertIn((npc[0].ask - 10, 'offers_mark'), own)
        self.assertIn((npc[0].abort, 'mis_abort_new'), own)
        accepts = [e[0] for e in own if e[1] == 'offer_accept_new']
        self.assertEqual(accepts, [tests[2].accept])                  # the generic mission's only
        self.assertIn("'npc_force','GM_Scan',1,1", sweep.mission_matrix.lua(plans))

    def test_npc_rows_make_the_same_levels_and_player_one_is_the_reference(self):
        with tempfile.TemporaryDirectory() as d:
            a, b = Path(d) / 'c1.log', Path(d) / 'c2.log'
            a.write_text(NPC_LOG, encoding='utf-8')
            b.write_text(NPC_LOG2, encoding='utf-8')
            tests, _ = sweep.schedule(['gmnpc:GM_Scan:1'], 2, 600)
            clients = [sweep.read_client(a), sweep.read_client(b)]
            results = sweep.judge(tests, clients)
        self.assertEqual(clients[0]['take'][0], (330, 'npc', 'npc_dock_start_autopilot_station=49_flight=1'))
        one, two = results[('gmnpc:GM_Scan:1', 1)], results[('gmnpc:GM_Scan:1', 2)]
        self.assertEqual(one['level'], 'completed')
        self.assertEqual(one['name'], 'Inspect_the_Freighter')
        self.assertTrue(one['own_only'])
        self.assertIn('take: npc_dock, npc_talk, npc_ask, npc_accept; last: npc_accept_menu', one['notes'])
        self.assertIn('end value 1', one['notes'])
        self.assertEqual(two['level'], 'no_variant')
        self.assertIn('no offer: no_scene tried=4 scenes=4 asks=2', two['notes'])
        self.assertIn('waited at 0x31 for the player (no client placed before)', one['notes'])
        verdict = sweep.verdicts(results, 2)
        self.assertEqual(verdict[('gmnpc:GM_Scan:1', 1)], 'reference')
        self.assertTrue(verdict[('gmnpc:GM_Scan:1', 2)].startswith('FAIL: reached no_variant, player 1 completed'))

    def test_an_offer_taken_but_not_listed_is_accepted_and_one_in_both_lists_is_not_own_only(self):
        text = NPC_LOG.replace('UI_REPLAY_SCRIPT tick=2670 op=mis_list ok=true result=n=1 Inspect_the_Freighter\n', '')
        with tempfile.TemporaryDirectory() as d:
            a, b = Path(d) / 'c1.log', Path(d) / 'c2.log'
            a.write_text(text, encoding='utf-8')
            b.write_text(NPC_LOG2, encoding='utf-8')
            tests, _ = sweep.schedule(['gmnpc:GM_Scan:1'], 2, 600)
            results = sweep.judge(tests, [sweep.read_client(a), sweep.read_client(b)])
            self.assertEqual(results[('gmnpc:GM_Scan:1', 1)]['level'], 'accepted')   # the MD's accept, no list holds it
            b.write_text(NPC_LOG2.replace('tick=2670 op=mis_list ok=true result=n=0',
                                          'tick=2670 op=mis_list ok=true result=n=1 Inspect_the_Freighter'), encoding='utf-8')
            a.write_text(NPC_LOG, encoding='utf-8')
            results = sweep.judge(tests, [sweep.read_client(a), sweep.read_client(b)])
        one = results[('gmnpc:GM_Scan:1', 1)]
        self.assertFalse(one['own_only'])
        self.assertIn('client 2 has it in its list', one['notes'])
        self.assertEqual(sweep.verdicts(results, 2)[('gmnpc:GM_Scan:1', 1)], 'FAIL: not in its own list only')

    def test_two_players_missions_of_one_name_are_each_in_its_own_list(self):
        """Live 30 Nov (Barter wares): player 1's and player 2's missions had the same name; client 1's list held its own
        one only, and the judge took it for player 2's."""
        tests, _ = sweep.schedule(['gm:GM_BarterWares:1'], 2, 600)
        one, two = tests

        def client(slot, lists):
            gm = [('generated', 'GM_BarterWares', '1', str(t.slot), 'p%d' % t.slot, ' name=Barter wares', '1') for t in tests]
            ops = [(t.accept, 'offer_accept_new', 'true', 'accepted generic/restock paranid Barter_wares') for t in tests if t.slot == slot]
            ops += [(t.accept + 45, 'mis_new', 'true', 'new=1 Barter_wares') for t in tests if t.slot == slot]
            ops += [(tick, 'mis_list', 'true', text) for tick, text in lists]
            return {'gm': gm, 'ask': [], 'end': [], 'real': [], 'ops': sorted(ops), 'bot': [], 'errors': []}
        c1 = client(1, [(one.listed, 'n=1 Barter_wares'), (two.listed, 'n=1 Barter_wares')])
        c2 = client(2, [(one.listed, 'n=0'), (two.listed, 'n=1 Barter_wares')])
        results = sweep.judge(tests, [c1, c2])
        self.assertTrue(results[('gm:GM_BarterWares:1', 1)]['own_only'])
        self.assertTrue(results[('gm:GM_BarterWares:1', 2)]['own_only'])
        c1 = client(1, [(one.listed, 'n=1 Barter_wares'), (two.listed, 'n=2 Barter_wares Barter_wares')])
        results = sweep.judge(tests, [c1, c2])
        self.assertFalse(results[('gm:GM_BarterWares:1', 2)]['own_only'])
        self.assertIn('client 1 has it in its list', results[('gm:GM_BarterWares:1', 2)]['notes'])

    def test_the_npc_missions_come_from_the_stock_scripts(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            md = root / 'base/md'
            md.mkdir(parents=True)
            (md / 'npc_missions.xml').write_text(
                '<mdscript name="NPC_Missions"><cues><cue name="Manager"><cues>'
                '<cue name="SelectMission"><cues><cue name="SelectMission_Signal_GM"><actions><do_any>'
                '<set_value name="$Cue" exact="md.GM_A.GenerateNPCMission"/>'
                '<!--<set_value name="$Cue" exact="md.GM_C.GenerateNPCMission"/>-->'
                '<set_value name="$Cue" exact="md.GM_B.GenerateNPCMission"/>'
                '</do_any></actions></cue></cues></cue>'
                '<cue name="Elsewhere"><actions><set_value name="$X" exact="md.GM_D.GenerateNPCMission"/></actions></cue>'
                '</cues></cue></cues></mdscript>', encoding='utf-8')
            (md / 'gm_a.xml').write_text('<mdscript name="GM_A"><cue name="GenerateNPCMission"/><cue name="GenerateNPCMission_Variant_1"/>'
                                         '<cue name="GenerateNPCMission_Variant_2"/><!--<cue name="GenerateNPCMission_Variant_3"/>-->'
                                         '</mdscript>', encoding='utf-8')
            (md / 'gm_b.xml').write_text('<mdscript name="GM_B"><cue name="GenerateNPCMission"/></mdscript>', encoding='utf-8')
            (md / 'gm_c.xml').write_text('<mdscript name="GM_C"><cue name="GenerateNPCMission_Variant_1"/></mdscript>', encoding='utf-8')
            (md / 'gm_d.xml').write_text('<mdscript name="GM_D"><cue name="GenerateNPCMission_Variant_1"/></mdscript>', encoding='utf-8')
            found = sweep.npc_missions(root)
            listed = sweep.with_npc([{'id': 'gmnpc:GM_A:1', 'family': 'generic', 'test': 'force'}], root)
        # the commented-out line (GM_C), a generator without a variant (GM_B), one SelectMission never asks (GM_D): no id
        self.assertEqual([e['id'] for e in found], ['gmnpc:GM_A:1', 'gmnpc:GM_A:2'])
        self.assertEqual(found[0]['generator'], 'md.GM_A.GenerateNPCMission')
        self.assertEqual((found[0]['family'], found[0]['test'], found[0]['scope']), ('npc', 'npc_force', 'individual'))
        self.assertEqual(found[0]['files'], ['base/md/gm_a.xml'])
        # the catalogue's own entry wins; what it lacks is added
        self.assertEqual([(e['id'], e['family']) for e in listed], [('gmnpc:GM_A:1', 'generic'), ('gmnpc:GM_A:2', 'npc')])

    def test_pick_takes_the_npc_ids_and_the_npc_family(self):
        catalog = [{'id': 'gm:GM_A:1', 'family': 'generic', 'test': 'force'},
                   {'id': 'gmnpc:GM_A:1', 'family': 'npc', 'test': 'npc_force'},
                   {'id': 'gmnpc:GM_A:2', 'family': 'npc', 'test': 'npc_force'},
                   {'id': 'plot:story_x', 'family': 'plot', 'test': '-'}]
        args = argparse.Namespace(missions=None, family='npc', skip_done=False, ledger=None, solo=False, players=2)
        self.assertEqual(sweep.pick(args, catalog), ['gmnpc:GM_A:1', 'gmnpc:GM_A:2'])
        args.family = None
        self.assertEqual(sweep.pick(args, catalog), ['gm:GM_A:1'])
        args.missions = 'gmnpc:GM_A:2,gm:GM_A:1'
        self.assertEqual(sweep.pick(args, catalog), ['gmnpc:GM_A:2', 'gm:GM_A:1'])
        for unknown in ('gmnpc:GM_Z:1', 'plot:story_x'):
            args.missions = unknown
            with self.assertRaises(SystemExit):
                sweep.pick(args, catalog)


class CatalogTests(unittest.TestCase):
    def test_generators_variants_guilds_and_plot_scopes(self):
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            md = root / 'base/md'
            md.mkdir(parents=True)
            (md / 'genericmissions.xml').write_text('<mdscript name="GenericMissions"> {md.GM_A.GenerateGenericMission} = table[] </mdscript>')
            (md / 'gm_a.xml').write_text('<mdscript name="GM_A"><cue name="GenerateGenericMission"/>'
                                         '<cue name="GenerateGenericMission_Variant_1"/><cue name="GenerateGenericMission_Variant_2"/></mdscript>')
            (md / 'x4ep1_trade_subscriptions.xml').write_text(guild_file('T', 'ARG_GUILD', [
                one_thread('ARG_GUILD', 'ARG_GUILD_Help', 'ARG_GUILD_Help_Register', submission_line('find', 'T', 'Find__Standard'))]))
            (md / 'story_x.xml').write_text('<mdscript name="Story_X"><cue name="Ch1_Intro"/><set_faction_relation faction="faction.argon" otherfaction="faction.teladi"/></mdscript>')
            (md / 'story_y.xml').write_text('<mdscript name="Story_Y"><add_research ware="x"/></mdscript>')
            (md / 'story_boron.xml').write_text('<mdscript name="Story_Boron"/>')
            scripts = catalog.scripts(root)
            found = catalog.generic(scripts) + catalog.guild(scripts) + catalog.plots(scripts)
        by = {e['id']: e for e in found}
        self.assertEqual([e['id'] for e in found if e['family'] == 'generic'], ['gm:GM_A:1', 'gm:GM_A:2'])
        self.assertEqual(by['gm:GM_A:1']['offered'], 'in the weight table')
        self.assertIn('guild:x4ep1_trade_subscriptions:ARG_GUILD_Help', by)
        self.assertEqual(by['plot:story_x']['scope'], 'universal')       # NPC factions' relation
        self.assertEqual(by['plot:story_y']['scope'], 'faction')         # a research unlock
        self.assertEqual(by['plot:story_boron']['scope'], 'universal')   # the decision

    def test_comments_are_no_script_and_a_generator_without_a_variant_gets_no_id(self):
        excluded = []
        with tempfile.TemporaryDirectory() as d:
            scripts = md_tree(d, {
                'gm_b.xml': '<mdscript name="GM_B"><cues><cue name="GenerateGenericMission"><actions>'
                            '<!--<do_if value="$MissionVariant == 1"><signal_cue_instantly cue="GenerateGenericMission_Variant_1"/></do_if>-->'
                            '</actions></cue><library name="Start"/></cues></mdscript>',
                'gm_c.xml': '<mdscript name="GM_C"><cues><cue name="GenerateGenericMission"/><cue name="GenerateGenericMission_Variant_1"/>'
                            '<!--<cue name="GenerateGenericMission_Variant_2"/>--></cues></mdscript>'})
            found = catalog.generic(scripts, excluded=excluded)
        self.assertEqual([e['id'] for e in found], ['gm:GM_C:1'])       # the commented-out variant 2 is none
        self.assertEqual([e['id'] for e in excluded], ['gm:GM_B'])      # no variant: no phantom gm:GM_B:1
        self.assertIn('no variant', excluded[0]['why'])

    def test_the_offered_text_says_what_reaches_a_generator_outside_the_weight_table(self):
        with tempfile.TemporaryDirectory() as d:
            scripts = md_tree(d, {
                'x4ep1_war_subscriptions.xml': WAR,
                'gm_e.xml': '<mdscript name="GM_E"><cues><cue name="GenerateGenericMission"/><cue name="GenerateGenericMission_Variant_1"/>'
                            '<library name="Start"/></cues></mdscript>',
                'gmc_d.xml': '<mdscript name="GMC_D"><cues><cue name="Force_Generic_Var_1" instantiate="true"><conditions><event_cue_signalled/>'
                             '</conditions><actions><signal_cue_instantly cue="GenerateGenericMission"/></actions><force name="GMC_D 1"/></cue>'
                             '<cue name="GenerateGenericMission"/><cue name="GenerateGenericMission_Variant_1"/><library name="Start"/></cues></mdscript>',
                'gm_dead_invasion.xml': '<mdscript name="GM_Dead_Invasion"><cues><cue name="GenerateGenericMission"/>'
                                        '<cue name="GenerateGenericMission_Variant_1"/><library name="Start"/></cues></mdscript>'})
            by = {e['id']: e for e in catalog.generic(scripts)}
        # a pool lists the submission cue that starts GM_E: the guild reaches it
        self.assertIn('only through X4Ep1_War_Subscriptions (md.GM_E.Start)', by['gm:GM_E:1']['offered'])
        self.assertEqual(by['gm:GMC_D:1']['offered'],
                         'outside the weight table and reached by no stock script: force only (its own debug cue Force_Generic_Var_1)')
        # its only submission line is commented out: nothing reaches it
        self.assertTrue(by['gm:GM_Dead_Invasion:1']['offered'].startswith('outside the weight table and reached by no stock script'))

    def test_npc_location_variants_of_the_generators_select_mission_asks(self):
        excluded = []
        with tempfile.TemporaryDirectory() as d:
            scripts = md_tree(d, {
                'npc_missions.xml': NPC_MISSIONS,
                'gm_a.xml': '<mdscript name="GM_A"><cues><cue name="GenerateNPCMission"/><cue name="GenerateNPCMission_Variant_1"/></cues></mdscript>',
                'gm_t.xml': '<mdscript name="GM_T"><cues><cue name="GenerateNPCMission"/><cue name="GenerateNPCMission_Variant_1"/>'
                            '<cue name="GenerateNPCMission_Variant_2"/></cues></mdscript>'})
            found = catalog.npc(scripts, excluded=excluded)
        self.assertEqual([(e['id'], e['family'], e['scope'], e['test']) for e in found],
                         [('gmnpc:GM_A:1', 'npc', 'individual', '-')])
        self.assertIn('offers it in a talk', found[0]['offered'])
        self.assertEqual(found[0]['needs'], 'the checks of its cue GenerateNPCMission_Variant_1')
        self.assertEqual([e['id'] for e in excluded], ['gmnpc:GM_T:1', 'gmnpc:GM_T:2'])
        self.assertIn('commented out', excluded[0]['why'])

    def test_guild_threads_are_their_definitions_with_their_submission_pools(self):
        excluded = []
        chains = load('mission_chains_catalog_t', 'tools/dev/mission_chains.py')
        with tempfile.TemporaryDirectory() as d:
            scripts = md_tree(d, {'x4ep1_war_subscriptions.xml': WAR, 'x4ep1_trade_terran.xml': PIONEERS,
                                  'x4ep1_mentor_subscription.xml': MENTOR})
            by = {e['id']: e for e in catalog.guild(scripts, excluded=excluded)}
            chains.annotate(list(by.values()), Path(d))
        # the chain watch finds a thread that registers in a Preemptive cue by the catalogue's register name
        self.assertIn('ARG_VS_XENON_Preemptive_Gather_Intel', by['guild:x4ep1_war_subscriptions:ARG_VS_XENON_Gather_Intel']['watch'])
        self.assertEqual(sorted(by), ['guild:x4ep1_trade_terran:PIONEERS_GUILD_Danger_Area',
                                      'guild:x4ep1_war_subscriptions:ARG_VS_XENON_Gather_Intel',
                                      'guild:x4ep1_war_subscriptions:ARG_VS_XENON_Reinforce_Defence'])   # no mentor: no thread
        intel = by['guild:x4ep1_war_subscriptions:ARG_VS_XENON_Gather_Intel']
        self.assertEqual((intel['part'], intel['register']), ('ARG_VS_XENON / Gather_Intel', 'ARG_VS_XENON_Preemptive_Gather_Intel'))
        self.assertEqual(intel['submissions'], [{'key': 'scan', 'cue': 'X4Ep1_War_Subscriptions.Scan__Standard', 'type': 'find',
                                                 'library': 'GM_Scan'}])
        defence = by['guild:x4ep1_war_subscriptions:ARG_VS_XENON_Reinforce_Defence']
        self.assertEqual((defence['pool'], defence['when']), (['GM_E'], ['Cold_War', 'Contention']))
        pioneers = by['guild:x4ep1_trade_terran:PIONEERS_GUILD_Danger_Area']
        self.assertEqual((pioneers['pool'], pioneers['when']), (['GM_Scan'], ['Always']))   # another script's submission
        self.assertEqual([e['id'] for e in excluded], ['guild:x4ep1_war_subscriptions:ARG_VS_XENON_Support_Invasion'])
        self.assertIn('every submission commented out', excluded[0]['why'])

    def test_the_headquarters_plot_is_a_plot_and_each_research_mission_an_entry(self):
        excluded = []
        with tempfile.TemporaryDirectory() as d:
            scripts = md_tree(d, {'x4ep1_mentor_subscription.xml': MENTOR})
            reach = catalog.Reach(scripts)
            plot = {e['id']: e for e in catalog.plots(scripts, reach)}['plot:x4ep1_mentor_subscription']
            research = catalog.hq_missions(scripts, reach, excluded)
        self.assertEqual((plot['family'], plot['scope'], plot['root']), ('plot', 'faction', 'Start'))   # not the side cue
        self.assertIn('1 phases', plot['part'])
        self.assertEqual([e['id'] for e in research], ['plot:x4ep1_mentor_subscription:RM_EngineMod',
                                                       'plot:x4ep1_mentor_subscription:RM_ShipMod'])
        engine = research[0]
        self.assertEqual((engine['research'], engine['scope'], engine['test']), ('research_mod_engine_mk1', 'faction', 'watch'))
        self.assertIn('UnlockResearch', engine['trigger'])
        self.assertEqual(engine['watch'], ['RM_EngineMod', 'RM_EngineMod_StartMission', 'RM_EngineMod_Delivered'])
        self.assertEqual(engine['end_cue'], 'RM_EngineMod_Delivered')             # removed as completed, not aborted
        # its mission cue is instantiated (its state cannot be read from outside): the watch names the static cue above
        ship = research[1]
        self.assertEqual(ship['watch'], ['RM_ShipMod', 'RM_ShipMod_Mission', 'RM_ShipMod_Delivered'])
        self.assertIn('RM_ShipMod_StartMission', ship['trigger'])                # the text names the cue that makes it
        self.assertEqual([e['id'] for e in excluded], ['plot:x4ep1_mentor_subscription:RM_Venture'])   # only cancelled
        self.assertEqual(catalog.RENAMED['guild:x4ep1_mentor_subscription'][0], 'plot:x4ep1_mentor_subscription')
        self.assertIn('plot:x4ep1_mentor_subscription:RM_EngineMod', catalog.RENAMED['guild:x4ep1_mentor_subscription'])

    def test_the_readable_cue_is_the_one_above_the_highest_instance_or_library(self):
        research = ElementTree.fromstring(
            '<cue name="RM_X"><cues><cue name="RM_X_Mission"><cues>'
            '<cue name="RM_X_Start" instantiate="true"><cues><cue name="RM_X_Inner"/></cues></cue>'
            '<library name="RM_X_Lib"><cues><cue name="RM_X_Copy"/></cues></library>'
            '<cue name="RM_X_End"/></cues></cue></cues></cue>')
        cues = {node.get('name'): node for node in research.iter() if node.get('name')}
        self.assertEqual(catalog.readable_cue(research, cues['RM_X_End']), 'RM_X_End')
        self.assertEqual(catalog.readable_cue(research, cues['RM_X_Start']), 'RM_X_Mission')
        self.assertEqual(catalog.readable_cue(research, cues['RM_X_Inner']), 'RM_X_Mission')
        self.assertEqual(catalog.readable_cue(research, cues['RM_X_Copy']), 'RM_X_Mission')
        self.assertEqual(catalog.readable_cue(research, research), 'RM_X')
        hidden = ElementTree.fromstring('<cue name="RM_Y" instantiate="true"><cues><cue name="RM_Y_End"/></cues></cue>')
        self.assertIsNone(catalog.readable_cue(hidden, hidden.find('cues/cue')))

    def test_evidence_counts_no_debug_or_unreached_action(self):
        with tempfile.TemporaryDirectory() as d:
            scripts = md_tree(d, {'story_p.xml': STORY_SHORTCUTS, 'story_q.xml': STORY_WAR})
            by = {e['id']: e for e in catalog.plots(scripts)}
        shortcuts = by['plot:story_p']
        self.assertEqual(shortcuts['evidence'], {'create_mission': 1})      # Ch1_Begin only
        self.assertEqual(shortcuts['scope'], 'individual')                  # the NPC relation and the faction switch are debug
        self.assertEqual(shortcuts['part'], '1 chapters, 0 parts')          # the commented-out Ch2_Old is none
        self.assertEqual(by['plot:story_q']['scope'], 'universal')          # its war cue is signalled by name

    def test_the_mad_scientist_is_a_source_and_the_left_out_ones_are_excluded(self):
        with tempfile.TemporaryDirectory() as d:
            root = write_tree(d, {'base/md/gmc_madscientist.xml': MADSCIENTIST, 'base/md/showcases.xml': SHOWCASES,
                                  'base/md/tutorial_global.xml': '<mdscript name="Tutorial_global"/>',
                                  'base/md/tutorial_flight.xml': '<mdscript name="Tutorial_Flight"/>',
                                  'base/md/setup.xml': SETUP_DEBUG,
                                  'base/md/gm_unused.xml': LIBRARY_ONLY % 'GM_Unused'})
            scripts = catalog.scripts(root)
            reach = catalog.Reach(scripts)
            found = catalog.emergent(scripts, reach) + catalog.tutorials(scripts)
            excluded = catalog.left_out(root, scripts, reach, found, [])
        by = {e['id']: e for e in found}
        self.assertEqual(sorted(by), ['emergent:gmc_madscientist', 'tutorial:tutorial_flight'])
        self.assertEqual(by['emergent:gmc_madscientist']['pool'], ['GM_BringItems'])   # not its own Start
        why = {e['id']: e['why'] for e in excluded}
        self.assertEqual(sorted(why), ['debug:setup', 'emergent:showcases', 'script:GM_Unused', 'tutorial:tutorial_global'])
        self.assertIn('Debug_Setup_SkipperShip_Guidance', why['debug:setup'])
        self.assertIn('no stock script names it', why['script:GM_Unused'])

    def test_dead_libraries_and_a_mission_source_the_catalogue_misses(self):
        with tempfile.TemporaryDirectory() as d:
            root = write_tree(d, {'base/md/x4ep1_war_subscriptions.xml': WAR, 'base/md/odd_source.xml': ODD_SOURCE,
                                  'base/md/gm_dead_invasion.xml': LIBRARY_ONLY % 'GM_Dead_Invasion',
                                  'base/md/gm_e.xml': LIBRARY_ONLY % 'GM_E'})
            scripts = catalog.scripts(root)
            reach = catalog.Reach(scripts)
            found = catalog.guild(scripts, reach)
            excluded = catalog.left_out(root, scripts, reach, found, [])
            missing = catalog.unlisted(scripts, reach, found, excluded)
        why = {e['id']: e['why'] for e in excluded}
        self.assertEqual(sorted(why), ['script:GM_Dead_Invasion'])          # GM_E runs from a listed submission
        self.assertIn('cue Invasion__Standard waits for a signal no stock script sends', why['script:GM_Dead_Invasion'])
        self.assertEqual([row['script'] for row in missing], ['odd_source'])

    def test_the_dlc_stories_of_every_other_start_are_universal(self):
        for name, words in (('story_hyperion', "every start but the Hyperion start"), ('story_unbihexium', 'every main-galaxy start')):
            scope, why = catalog.DECISIONS[name]
            self.assertEqual(scope, 'universal')
            self.assertIn(words, why)


# Made-up gamestarts (the shape of libraries/gamestarts.xml): a main-galaxy start with its own gs_ script, a menu
# tutorial (tutorial nosave) run by the tutorials' scenario script, a tutorial in a galaxy of its own without the nosave
# tag, and a debug start.
GAMESTARTS = '''<?xml version="1.0" encoding="utf-8"?>
<gamestarts>
 <gamestart id="x4ep1_gamestart_discover">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_01_sector001_macro"><position x="0" y="0" z="0"/></location>
  <player macro="character_tst_macro" money="1000"><ship macro="ship_tst_s_scout_01_a_macro"/></player>
 </gamestart>
 <gamestart id="tutorial_flight" tags="tutorial nosave">
  <location galaxy="tutorial_tst_galaxy_macro" sector="tutorial_tst_cluster_001_sector_001_macro"/>
  <player macro="character_tst_macro" money="0"><ship macro="ship_tst_s_fighter_01_a_macro"/></player>
 </gamestart>
 <gamestart id="x4ep1_gamestart_tutorial1" tags="tutorial">
  <location galaxy="demo_universe_macro" sector="demo_cluster_40_sector001_macro"><position x="1" y="0" z="1"/></location>
  <player macro="character_tst_macro" money="5000"><ship macro="ship_tst_s_fighter_01_a_macro"/></player>
 </gamestart>
 <gamestart id="test_battle" debug="true">
  <location galaxy="xu_ep2_universe_macro" zone="zone001_cluster_01_sector001_macro"/>
  <player macro="character_tst_macro" money="0"/>
 </gamestart>
</gamestarts>
'''
START_SCRIPTS = {
    'base/md/gs_discover.xml': '<mdscript name="GS_Discover"><cues><cue name="Start" module="x4ep1_gamestart_discover">'
                               '<conditions><event_cue_signalled cue="md.Setup.GameStart"/></conditions></cue></cues></mdscript>',
    'base/md/scenario_tutorials.xml': '<mdscript name="Scenario_Tutorials"><cues><cue name="GameStart_Tutorial"><cues>'
                                      '<cue name="Tutorial_Init"><conditions><check_value value="player.module == \'tutorial_flight\'"/>'
                                      '</conditions></cue></cues></cue></cues></mdscript>',
    'base/md/scenario_combat.xml': '<mdscript name="Scenario_combat"><cues><cue name="X4ep1_Gamestart_Tutorial1" '
                                   'module="x4ep1_gamestart_tutorial1"><conditions><event_cue_signalled cue="md.Setup.GameStart"/>'
                                   '</conditions></cue></cues></mdscript>',
}


def start_tree(root):
    return write_tree(root, dict(START_SCRIPTS, **{'base/libraries/gamestarts.xml': GAMESTARTS}))


class StartTests(unittest.TestCase):
    ROWS = [{'id': 'x4ep1_gamestart_terran1', 'tutorial': False, 'as_player1': 'yes', 'why_not_1': '', 'as_player2': 'ship+story',
             'why_not_2': '', 'story': 'GS_Terran1', 'ship': 'ship_ter_s_fighter_01_a_macro'},
            {'id': 'x4ep1_gamestart_boso', 'tutorial': False, 'as_player1': 'no', 'why_not_1': 'on foot', 'as_player2': 'no',
             'why_not_2': 'on foot', 'story': 'GS_Boso', 'ship': None},
            {'id': 'tutorial_flight', 'tutorial': True, 'as_player1': 'no', 'why_not_1': '', 'as_player2': 'no', 'why_not_2': '',
             'story': None, 'ship': None}]

    def test_each_start_by_each_player_or_why_not(self):
        cases = sweep.start_cases(self.ROWS)
        self.assertEqual([(r['id'], k, bool(f), why) for r, k, f, why in cases],
                         [('x4ep1_gamestart_terran1', 1, True, ''), ('x4ep1_gamestart_terran1', 2, True, ''),
                          ('x4ep1_gamestart_boso', 1, False, 'on foot'), ('x4ep1_gamestart_boso', 2, False, 'on foot')])
        two = sweep.capture_command(cases[1][2], 'OUT', 'DLL')
        self.assertEqual(two[two.index('--base-start') + 1], 'x4ep1_gamestart_discover')
        for part in (['--start', '2=x4ep1_gamestart_terran1'], ['--omit', '2=world'], ['--story', '2']):
            self.assertEqual(two[two.index(part[0]):two.index(part[0]) + 2], part)
        one = sweep.capture_command(cases[0][2], 'OUT', 'DLL')
        self.assertNotIn('--start', one)
        self.assertEqual(one[one.index('--base-start') + 1], 'x4ep1_gamestart_terran1')

    def test_a_start_is_judged_by_its_sector_too(self):
        row = dict(self.ROWS[0], sector='cluster_101_sector001_macro')
        good = {'ops': [(300, 'own_look', 'true', 'ship=ship_ter_s_fighter_01_a_macro sector=Mars money=5 missions=1 Cadet sectormacro=cluster_101_sector001_macro'),
                        (3990, 'own_look', 'true', 'ship=ship_ter_s_fighter_01_a_macro sector=Mars money=5 missions=1 Cadet sectormacro=cluster_101_sector001_macro')],
                'bot': []}
        state, level, notes = sweep.judge_start(row, 1, good, 3600)
        self.assertEqual(state, 'pass')
        self.assertIn('sector cluster_101_sector001_macro as the start gives', notes)
        bad = {'ops': [(300, 'own_look', 'true', 'ship=ship_ter_s_fighter_01_a_macro sector=X money=5 missions=1 Cadet sectormacro=cluster_14_sector001_macro'),
                       (3990, 'own_look', 'true', 'ship=ship_ter_s_fighter_01_a_macro sector=X money=5 missions=1 Cadet sectormacro=cluster_14_sector001_macro')],
               'bot': []}
        state, level, notes = sweep.judge_start(row, 1, bad, 3600)
        self.assertTrue(state.startswith('FAIL'))
        self.assertIn('is in sector cluster_14_sector001_macro, the start gives cluster_101_sector001_macro', state)

    def test_a_start_passes_with_its_ship_and_its_chain(self):
        client = {'ops': [(300, 'own_look', 'true', 'ship=ship_ter_s_fighter_01_a_macro sector=Mars missions=1 money=5 missions=1 Cadet scope=1'),
                          (300, 'own_look', 'true', 'ship=ship_ter_s_fighter_01_a_macro sector=Mars money=5 missions=1 Cadet scope=1'),
                          (3990, 'own_look', 'true', 'ship=ship_ter_s_fighter_01_a_macro sector=Mars money=5 missions=1 Cadet scope=1')],
                  'bot': [(400, '1', 'plot/x', '0', '1', 'target=none', 'wait', 'Fly_to_the_satellite'),
                          (900, '1', 'plot/x', '1', '1', 'target=none', 'wait', 'Repair_the_satellite')]}
        client['ops'] = client['ops'][1:]
        state, level, notes = sweep.judge_start(self.ROWS[0], 2, client, 3600)
        self.assertEqual((state, level), ('pass', 'progress'))
        client['ops'] = [(300, 'own_look', 'true', 'ship=ship_arg_s_scout_01_a_macro sector=X money=5 missions=0 scope=1')]
        state, level, notes = sweep.judge_start(self.ROWS[0], 2, client, 3600)
        self.assertTrue(state.startswith('FAIL: sits in ship_arg_s_scout_01_a_macro'))
        self.assertIn('the session ended before the plan did', notes)

    # x4ep1_gamestart_discover as player 2 on a fight base (live, 23 Nov, run 20261123-232957): client 2's own_look ran in
    # the probe's canonical frame and read player 1's fighter and sector, while slot 2 sat in its scout in Sacred Relic
    # (its client presented it: present=presenting, X4's own GetPlayerOccupiedShipID in the scope answered the scout).
    DISCOVER_2 = {'id': 'x4ep1_gamestart_discover', 'story': None, 'ship': 'ship_arg_s_scout_01_a_macro',
                  'sector': 'cluster_23_sector001_macro'}
    LIVE_LOOK = 'ship=ship_par_s_fighter_01_a_macro sector=Trinity_Sanctum_VII money=50010000 missions=1 Acquire_Captain sectormacro=cluster_47_sector001_macro'
    OWN_LOOK = ('ship=ship_arg_s_scout_01_a_macro sector=Sacred_Relic money=50010000 missions=1 Acquire_Captain '
                'sectormacro=cluster_23_sector001_macro types=upkeep own=1 scope=1')

    def looks(self, *results):
        return {'ops': [(300, 'own_look', 'true', results[0]), (3990, 'own_look', 'true', results[-1])], 'bot': []}

    def test_a_player_2_look_outside_its_presentation_scope_is_no_look_at_it(self):
        for look in (self.LIVE_LOOK, self.LIVE_LOOK + ' types=upkeep own=0 scope=0'):
            state, level, notes = sweep.judge_start(self.DISCOVER_2, 2, self.looks(look), 3600)
            self.assertEqual(state, "FAIL: the look shows player 1, not player 2: it ran outside client 2's presentation scope "
                                    '(scope=%s)' % ('0' if 'scope=0' in look else 'none'))
            self.assertEqual((level, len(notes)), ('generated', 1))     # nothing about the ship or sector player 1 is in
        # player 1's own look is the canonical one: no scope needed
        base = dict(self.DISCOVER_2, id='x4ep1_gamestart_fight', ship='ship_par_s_fighter_01_a_macro', sector='cluster_47_sector001_macro')
        state, level, notes = sweep.judge_start(base, 1, self.looks(self.LIVE_LOOK + ' types=upkeep own=1 scope=0'), 3600)
        self.assertEqual(state, 'pass')

    def test_player_2_passes_in_its_own_start_ship_seen_in_its_scope(self):
        state, level, notes = sweep.judge_start(self.DISCOVER_2, 2, self.looks(self.OWN_LOOK), 3600)
        self.assertEqual((state, level), ('pass', 'generated'))
        self.assertEqual(notes, ['sector cluster_23_sector001_macro as the start gives', 'not its chain: Acquire_Captain (upkeep)',
                                 'no mission, as the start gives none'])

    def test_player_2_in_no_ship_of_its_own_fails_in_its_scope_too(self):
        other = self.OWN_LOOK.replace('own=1', 'own=0')     # the start's macro and sector, but not slot 2's own ship
        state, level, notes = sweep.judge_start(self.DISCOVER_2, 2, self.looks(other), 3600)
        self.assertEqual(state, "FAIL: sits in a ship that is not its own (not slot 2's ship); sector cluster_23_sector001_macro as "
                                'the start gives; not its chain: Acquire_Captain (upkeep); no mission, as the start gives none')
        none = 'ship=none sector=none money=5 missions=0 sectormacro=none types=- own=0 scope=1'
        state, level, notes = sweep.judge_start(self.DISCOVER_2, 2, self.looks(none), 3600)
        self.assertTrue(state.startswith('FAIL: sits in no ship, the start gives ship_arg_s_scout_01_a_macro'), state)
        state, level, notes = sweep.judge_start(dict(self.DISCOVER_2, ship=None), 2, self.looks(none), 3600)
        self.assertTrue(state.startswith('FAIL: sits in no ship'), state)

    def test_an_upkeep_mission_is_not_the_starts_chain(self):
        # a start whose chain gives a mission (START_EXPECTS 'mission'): the unowned upkeep mission is not that mission
        terran1 = {'id': 'x4ep1_gamestart_terran1', 'story': 'GS_Terran1', 'ship': 'ship_ter_s_fighter_01_a_macro'}
        upkeep = 'ship=ship_ter_s_fighter_01_a_macro sector=X money=5 missions=1 Acquire_Captain sectormacro=s types=upkeep own=1 scope=1'
        state, level, notes = sweep.judge_start(terran1, 2, self.looks(upkeep), 3600)
        self.assertEqual((state, level), ('FAIL: not its chain: Acquire_Captain (upkeep); the start has its own chain (GS_Terran1) '
                                          'and the player has no mission', 'generated'))
        both = upkeep.replace('missions=1 Acquire_Captain', 'missions=2 Acquire_Captain Cadet').replace('types=upkeep', 'types=upkeep,plot')
        state, level, notes = sweep.judge_start(terran1, 2, self.looks(both), 3600)
        self.assertEqual((state, level), ('pass', 'started'))
        self.assertIn('chain: Cadet', notes)
        # a row without types (before 24 Nov) counts every listed mission, as it did
        state, level, notes = sweep.judge_start(terran1, 1, self.looks(upkeep.split(' types=')[0]), 3600)
        self.assertEqual((state, level), ('pass', 'started'))
        # hyperion's chain gives no mission (START_EXPECTS 'none'): only the upkeep mission listed passes
        hyperion = {'id': 'x4ep1_gamestart_hyperion', 'story': 'GS_Hyperion', 'ship': 'ship_par_l_expeditionary_01_a_macro'}
        look = upkeep.replace('ship_ter_s_fighter_01_a_macro', 'ship_par_l_expeditionary_01_a_macro')
        state, level, notes = sweep.judge_start(hyperion, 2, self.looks(look), 3600)
        self.assertEqual(state, 'pass')
        self.assertIn('not its chain: Acquire_Captain (upkeep)', notes)

    def test_a_look_is_read_with_or_without_its_end_fields(self):
        old = sweep.parse_look('ship=ship_ter_s_fighter_01_a_macro sector=Mars money=5 missions=1 Cadet')
        self.assertEqual((old['names'], old['types'], old['sectormacro'], old['own'], old['scope']), (['Cadet'], [], None, None, None))
        live = sweep.parse_look(self.LIVE_LOOK)
        self.assertEqual((live['ship'], live['names'], live['sectormacro']),
                         ('ship_par_s_fighter_01_a_macro', ['Acquire_Captain'], 'cluster_47_sector001_macro'))
        new = sweep.parse_look(self.OWN_LOOK)
        self.assertEqual((new['sector'], new['money'], new['missions'], new['names'], new['types'], new['sectormacro'], new['own'], new['scope']),
                         ('Sacred_Relic', '50010000', 1, ['Acquire_Captain'], ['upkeep'], 'cluster_23_sector001_macro', '1', '1'))
        none = sweep.parse_look('ship=none sector=none money=0 missions=0 sectormacro=none types=- own=- scope=0')
        self.assertEqual((none['names'], none['types'], none['own']), ([], [], '-'))
        self.assertIsNone(sweep.parse_look('MT_BOT stop'))

    def test_every_start_names_its_script_and_the_tutorials_are_single_player(self):
        excluded = []
        with tempfile.TemporaryDirectory() as d:
            rows = {row['id']: row for row in catalog.starts(start_tree(d), excluded=excluded)}
        discover = rows['x4ep1_gamestart_discover']
        # its own script although it is no class b start (Catalog.rows names the story of class b starts only)
        self.assertEqual((discover['class'], discover['script'], discover['files']), ('a', 'GS_Discover', ['base/md/gs_discover.xml']))
        flight = rows['tutorial_flight']
        self.assertEqual((flight['script'], flight['files']), ('Scenario_Tutorials', ['base/md/scenario_tutorials.xml']))
        self.assertEqual((flight['single_player'], flight['saves'], flight['as_player1'], flight['as_player2']), (True, False, 'no', 'no'))
        self.assertIn('nosave', flight['why_not_1'])
        self.assertIn('single player only', flight['why_not_2'])
        combat = rows['x4ep1_gamestart_tutorial1']
        self.assertEqual((combat['script'], combat['saves']), ('Scenario_combat', True))     # no nosave tag
        self.assertIn('demo_universe_macro', combat['why_not_1'])
        self.assertEqual([e['id'] for e in excluded], ['start:test_battle'])
        self.assertIn('debug start', excluded[0]['why'])
        entries = {e['id']: e for e in catalog.start_entries(rows.values())}
        self.assertEqual(entries['start:tutorial_flight']['test'], '-')                    # no session can hold it
        self.assertEqual(entries['start:x4ep1_gamestart_discover']['test'], 'start')
        self.assertEqual(entries['start:x4ep1_gamestart_discover']['script'], 'GS_Discover')
        self.assertEqual(sweep.start_cases([rows['tutorial_flight']]), [])                 # the sweep's start test skips it

    def test_the_json_lists_what_is_left_out_and_the_text_counts_it(self):
        import contextlib
        import io
        printed = io.StringIO()
        with tempfile.TemporaryDirectory() as d:
            root = start_tree(d)
            write_tree(root, {'base/md/showcases.xml': SHOWCASES, 'base/md/x4ep1_mentor_subscription.xml': MENTOR,
                              'base/md/odd_source.xml': ODD_SOURCE})
            with contextlib.redirect_stdout(printed):
                catalog.main(['--gamedata', str(root), '--json', str(Path(d) / 'catalog.json')])
            written = json.loads((Path(d) / 'catalog.json').read_text(encoding='utf-8'))
        self.assertEqual(sorted(written), ['excluded', 'missions', 'renamed', 'unlisted'])
        left = {e['id'] for e in written['excluded']}
        self.assertTrue({'emergent:showcases', 'start:test_battle', 'plot:x4ep1_mentor_subscription:RM_Venture'} <= left)
        self.assertIn('%d left out (EXCLUDED): ' % len(left), printed.getvalue())
        showcases = [e for e in written['excluded'] if e['id'] == 'emergent:showcases'][0]
        self.assertEqual(showcases['was'], ['emergent:showcases'])          # the dropped catalogue id it answers for
        self.assertEqual([row['script'] for row in written['unlisted']], ['odd_source'])
        self.assertEqual(written['renamed']['gm:GM_AchieveCoverage:1'], [])
        ids = {e['id'] for e in written['missions']}
        self.assertTrue({'plot:x4ep1_mentor_subscription', 'plot:x4ep1_mentor_subscription:RM_EngineMod',
                         'start:tutorial_flight', 'start:x4ep1_gamestart_tutorial1'} <= ids)


class StartExpectsTests(unittest.TestCase):
    """A start is judged by what its chain gives in its first minutes (START_EXPECTS, from the playbooks)."""

    def client(self, missions):
        look = 'ship=ship_gen_s_fighter_01_a_macro sector=HQ money=5 missions=%d%s' % (missions, ' Mission' if missions else '')
        return {'ops': [(300, 'own_look', 'true', look), (3990, 'own_look', 'true', look)], 'bot': []}

    def row(self, start, story):
        return {'id': start, 'story': story, 'ship': 'ship_gen_s_fighter_01_a_macro'}

    def test_a_start_whose_chain_gives_no_mission_passes_without_one(self):
        state, level, notes = sweep.judge_start(self.row('x4ep1_gamestart_scientist', 'GS_Scientist'), 1, self.client(0), 3600)
        self.assertEqual(state, 'pass')
        self.assertIn('no mission, as the start gives none', notes)

    def test_a_start_that_makes_an_offer_is_open_without_a_mission(self):
        state, level, notes = sweep.judge_start(self.row('x4ep1_gamestart_intro', 'GS_Intro'), 1, self.client(0), 3600)
        self.assertTrue(state.startswith('open: '), state)
        state, level, notes = sweep.judge_start(self.row('x4ep1_gamestart_intro', 'GS_Intro'), 1, self.client(1), 3600)
        self.assertEqual((state, level), ('pass', 'started'))

    def test_a_mission_start_and_an_unlisted_chain_still_need_a_mission(self):
        for start in ('x4ep1_gamestart_terran2', 'x4ep1_gamestart_unlisted'):
            state, level, notes = sweep.judge_start(self.row(start, 'GS_X'), 1, self.client(0), 3600)
            self.assertTrue(state.startswith('FAIL'), (start, state))
        state, level, notes = sweep.judge_start(self.row('x4ep1_gamestart_unlisted', None), 1, self.client(0), 3600)
        self.assertEqual(state, 'pass')   # no chain, no mission wanted

    def test_a_split_or_a_wrong_ship_fails_whatever_the_start_gives(self):
        bad = self.client(0)
        bad['ops'] = bad['ops'][:1]
        state, level, notes = sweep.judge_start(self.row('x4ep1_gamestart_scientist', 'GS_Scientist'), 1, bad, 3600)
        self.assertTrue(state.startswith('FAIL'))
        self.assertIn('the session ended before the plan did', notes)


class BotRuleTests(unittest.TestCase):
    """The bot's rules (tools/dev/native_gate_mission_bot.lua): registered by name, asked by order then name, the first
    that holds answers; a behaviour's own file reaches the overlays by itself."""

    BUILT_IN = ('place', 'undock', 'approach', 'fight', 'scan', 'npc', 'station', 'near')

    def test_the_built_in_rules_keep_the_old_order(self):
        # the built-ins only: rule files of their own (tools/dev/native_gate_bot_*.lua) come and go without touching
        # this. Two names are rule files' since the behaviours were merged, replaced by name at the same order (the
        # next test): place is wrapped by native_gate_bot_deploy.lua, undock is native_gate_bot_dock.lua's (see
        # docs/MISSION-BOT-RULES.md)
        lua, _ = lua_client()
        names = lua.eval("(function() local out={} for _,r in ipairs(X4LAN_MISSION_BOT.ordered()) do out[#out+1]=r.name..'='..r.order end "
                         "return table.concat(out,' ') end)()")
        built_in = ' '.join(n for n in names.split() if n.split('=')[0] in self.BUILT_IN)
        self.assertEqual(built_in, 'place=100 undock=200 approach=300 fight=400 scan=500 npc=600 station=700 near=900')

    def test_rule_files_replace_only_place_and_undock_of_the_built_ins(self):
        # the module alone, its built-ins noted, then every rule file: the built-ins whose rule changed keep their order
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CORE)
        lua.execute(BOT)
        lua.execute('''
          BUILT_IN={}
          for _,r in ipairs(X4LAN_MISSION_BOT.rules) do
            BUILT_IN[r.name]={when=r.when,act=r.act}
          end''')
        for rule in RULES:
            lua.execute(rule)
        replaced = lua.eval('''(function()
          local out={}
          for _,r in ipairs(X4LAN_MISSION_BOT.ordered()) do
            local old=BUILT_IN[r.name]
            if old and (old.when~=r.when or old.act~=r.act) then
              out[#out+1]=r.name..'='..r.order
            end
          end
          return table.concat(out,' ')
        end)()''')
        self.assertEqual(replaced, 'place=100 undock=200')

    def test_rules_run_by_order_then_name_and_the_first_that_holds_answers(self):
        lua, _ = lua_client()
        lua.execute('''
          local M=X4LAN_MISSION_BOT
          M.rule{name='b_late',order=50,when=function(ctx) return ctx.go end,act=function(ctx) return 'b' end}
          M.rule{name='a_early',order=50,when=function(ctx) return ctx.go end,act=function(ctx) return 'a' end}
          M.rule{name='never',order=10,when=function(ctx) return false end,act=function(ctx) return 'never' end}
        ''')
        self.assertEqual(lua.eval("X4LAN_MISSION_BOT.choose({go=true}).name"), 'a_early')    # same order: by name
        # an object in reach that no other rule wants (as a reading builds it): the last built-in answers
        self.assertEqual(lua.eval("X4LAN_MISSION_BOT.choose({go=false,kind='object',state={},near=true,words={},class='gate',"
                                  "fight=false,wares={}}).name"), 'near')
        self.assertIsNone(lua.eval("X4LAN_MISSION_BOT.choose({go=false,kind='none'})"))      # no ship: no rule, 'wait'

    def test_a_rule_of_the_same_name_replaces_the_earlier_one(self):
        lua, _ = lua_client()
        count = lua.eval('#X4LAN_MISSION_BOT.rules')
        lua.execute("X4LAN_MISSION_BOT.rule{name='near',order=950,when=function(ctx) return true end,act=function(ctx) return 'mine' end}")
        self.assertEqual(lua.eval('#X4LAN_MISSION_BOT.rules'), count)
        self.assertEqual(lua.eval("X4LAN_MISSION_BOT.choose({kind='none'}).act({})"), 'mine')
        with self.assertRaises(Exception):
            lua.execute("X4LAN_MISSION_BOT.rule{name='bad',when=function() end,act=function() end}")   # no order

    def test_a_new_rule_changes_what_the_bot_does_from_its_next_reading(self):
        lua, g = BotTests().bot(dist=9000.0)
        lua.execute("X4LAN_MISSION_BOT.rule{name='hold_back',order=250,when=function(ctx) return ctx.kind=='object' end,"
                    "act=function(ctx) return 'held '..ctx.target_id..' '..ctx.class end}")
        row = lua.eval('B.step(10)')
        self.assertIn('action=held_777_ship', row)
        self.assertEqual([c for c in values(g.calls) if c.startswith('autopilot')], [])     # the approach rule never ran

    def test_the_settings_keep_their_core_names(self):
        lua, _ = lua_client()
        self.assertEqual(lua.eval('X4LAN_UI_REPLAY_CORE.BOT_FIGHT_RANGE'), lua.eval('X4LAN_MISSION_BOT.BOT_FIGHT_RANGE'))
        self.assertEqual(lua.eval("X4LAN_UI_REPLAY_CORE.bot_type_words('generic','deliver').deliver"), True)

    def test_the_core_says_so_when_the_module_is_missing(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CORE)
        with self.assertRaises(Exception) as caught:
            lua.execute('X4LAN_UI_REPLAY_CORE.mission_bot({},10)')
        self.assertIn('native_gate_mission_bot.lua', str(caught.exception))

    def test_a_rule_file_reaches_the_overlay_by_itself(self):
        defaults = load('native_gate_defaults_bot_t', 'tools/dev/native_gate_defaults.py')
        with tempfile.TemporaryDirectory() as folder:
            for name in ('native_gate_bot_zeta.lua', 'native_gate_bot_alpha.lua', 'native_gate_other.lua'):
                (Path(folder) / name).write_text('-- rule', encoding='utf-8')
            self.assertEqual(defaults.bot_files(folder), ('ui/native_gate_mission_bot.lua', 'ui/native_gate_bot_alpha.lua',
                                                           'ui/native_gate_bot_zeta.lua'))
        files = list(defaults.UI_FILES)
        self.assertLess(files.index('ui/native_gate_ui_replay_core.lua'), files.index('ui/native_gate_mission_bot.lua'))
        self.assertLess(files.index('ui/native_gate_mission_bot.lua'), files.index('ui/native_gate_ui_build_core.lua'))
        players = load('native_gate_players_bot_t', 'tools/dev/native_gate_players.py')
        self.assertIn('ui/native_gate_mission_bot.lua', players.UI_REPLAY_FILES)
        # A rule file put into tools/dev ships with the next overlay: the module first, the rule after it, the probe last.
        rule = DEV / 'native_gate_bot_zz_registry_test.lua'
        rule.write_text("X4LAN_MISSION_BOT.rule{name='zz_registry_test',order=999,when=function() return false end,"
                        "act=function() return '' end}\n", encoding='utf-8')
        try:
            fresh = load('native_gate_defaults_bot_t2', 'tools/dev/native_gate_defaults.py')
            self.assertIn('ui/native_gate_bot_zz_registry_test.lua', fresh.UI_FILES)
            with tempfile.TemporaryDirectory() as out:
                order = fresh.ship_files(Path(out), ['ui/native_gate_probe.lua'])
                self.assertTrue((Path(out) / 'ui/native_gate_bot_zz_registry_test.lua').is_file())
                self.assertLess(order.index('ui/native_gate_mission_bot.lua'), order.index('ui/native_gate_bot_zz_registry_test.lua'))
                self.assertEqual(order[-1], 'ui/native_gate_probe.lua')
        finally:
            rule.unlink()

    def test_a_rules_md_file_reaches_the_overlay_by_itself(self):
        defaults = load('native_gate_defaults_bot_md_t', 'tools/dev/native_gate_defaults.py')
        with tempfile.TemporaryDirectory() as folder:
            for name in ('native_gate_bot_zeta.xml', 'native_gate_bot_alpha.xml', 'native_gate_bot_alpha.lua', 'native_gate_other.xml'):
                (Path(folder) / name).write_text('<mdscript/>', encoding='utf-8')
            self.assertEqual(defaults.bot_md_files(folder), ('md/native_gate_bot_alpha.xml', 'md/native_gate_bot_zeta.xml'))
        # A rule's MD put into tools/dev ships with the next session overlay (the default stack's MD files)
        md = DEV / 'native_gate_bot_zz_registry_test.xml'
        md.write_text('<?xml version="1.0" encoding="utf-8"?>\n<mdscript name="X4LAN_BotZzTest"><cues/></mdscript>\n', encoding='utf-8')
        try:
            fresh = load('native_gate_defaults_bot_md_t2', 'tools/dev/native_gate_defaults.py')
            self.assertIn('md/native_gate_bot_zz_registry_test.xml', fresh.MD_FILES)
            with tempfile.TemporaryDirectory() as out:
                fresh.ship_files(Path(out), ['ui/native_gate_probe.lua'])
                self.assertTrue((Path(out) / 'md/native_gate_bot_zz_registry_test.xml').is_file())
        finally:
            md.unlink()


class ModeOptionTests(unittest.TestCase):
    def test_cli_accepts_mode_coop_and_factions(self):
        from unittest import mock
        for sub in ('run', 'starts', 'chains', 'offers'):
            base = [sub, '--gate-dll', 'g.dll']
            if sub != 'starts':
                base += ['--snapshot', 's.xml.gz', '--session', 's.json']
            for expected, extra in (('coop', []), ('factions', ['--mode', 'factions'])):
                captured = {}

                def fake_handler(args):
                    captured['mode'] = args.mode
                    return 0

                with mock.patch.object(sweep, sub, side_effect=fake_handler):
                    self.assertEqual(sweep.main(base + extra), 0)
                self.assertEqual(captured['mode'], expected, sub)


if __name__ == '__main__':
    unittest.main()
