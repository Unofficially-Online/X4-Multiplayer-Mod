"""Menu latency (native_gate_ui_replay_core.lua X4LAN_UI_MENUS, native_gate_ui_menu_catchup): a player's own menu calls show
at once or the moment they have run. Under LuaJIT with stand-ins for X4's menus and the gate; display only, so nothing
here reaches a record or the receipt. Synthetic: the live measurement is tools/dev/action_tests.py menulat."""
from pathlib import Path
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
CORE = (ROOT/'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
DEFAULTS = (ROOT/'tools/dev/native_gate_defaults.lua').read_text(encoding='utf-8')

HARNESS = r'''
  logs={}
  function log(s) logs[#logs+1]=s end
  clock=100
  localphase=1
  replaying=false
  calls={}
  map={name='MapMenu',shown=true,holomap=7,noupdate=false,searchTableMode=nil,infoSubmenuObject=4242,
   infoTableData={left={}},infoTablePersistentData={left={}}}
  function map.onUpdate() calls[#calls+1]='update';if map.refreshIF and map.refreshIF<clock then map.refreshIF=nil;calls[#calls+1]='left' end end
  function map.refreshInfoFrame2() calls[#calls+1]='right' end
  function map.buttonNewOrder(orderid,default,instance) calls[#calls+1]='new:'..tostring(orderid);map.infoTablePersistentData.left.orderqueuemode=nil end
  docked={name='DockedMenu',shown=false}
  world={}   -- GetOrderParams' answer per object/order: a fresh table each call, as X4's
  env={
   GetCurRealTime=function() return clock end,
   getElapsedTime=function() return clock end,
   ConvertIDTo64Bit=function(x) return x end,
   ConvertStringTo64Bit=function(s) return tonumber(s) end,
   GetOrderParams=function(object,order)
    local w=world[tostring(object)..'/'..tostring(order)]
    if not w then return nil end
    local out={}
    for i,p in ipairs(w) do
     local v=p.value
     if type(v)=='table' then local c={};for j,x in ipairs(v) do c[j]=x end;v=c end
     out[i]={name=p.name,type=p.type,inputparams=p.inputparams,value=v}
    end
    return out
   end,
  }
  gate={ui_replay_local=function() return localphase end}
  function session(on)
   return X4LAN_UI_MENUS.session{env=env,gate=gate,log=log,own_slot=2,catchup=on,
    menus=function() return {map,docked} end,replaying=function() return replaying end}
  end
'''


class MenusTest(unittest.TestCase):
    def setUp(self):
        self.lua = LuaRuntime()
        self.lua.execute(CORE)
        self.lua.execute(HARNESS)
        self.lua.execute("world['4242/planneddefault']={{name='warebasket',type='list',inputparams={type='ware'},value={'ice'}},"
                         "{name='range',type='object',value='sector'}}")

    def run_lua(self, code):
        return self.lua.execute(code)

    def test_chosen_wares_show_at_the_click_until_their_records_run(self):
        out = self.run_lua(r'''
          local U=session(true)
          local K=X4LAN_UI_REPLAY_CORE
          -- the ware basket's Confirm: the old list removed, the new one added (menu_map.lua buttonSetOrderParam)
          U.param_sent('RemoveOrderListParam',4242,'planneddefault',1,1)
          U.param_sent('SetOrderParam',4242,'planneddefault',1,nil,'ore')
          U.param_sent('SetOrderParam',4242,'planneddefault',1,nil,'silicon')
          local p=env.GetOrderParams(4242,'planneddefault')
          local shown=table.concat(p[1].value,',')
          -- another object's, the simulation's (not a local phase) and the apply's reads see the world
          localphase=0
          local sim=table.concat(env.GetOrderParams(4242,'planneddefault')[1].value,',')
          localphase=1;replaying=true
          local applying=table.concat(env.GetOrderParams(4242,'planneddefault')[1].value,',')
          replaying=false
          -- the first two records ran here (one refused: the same, the world decides)
          U.applied(2,K.OP_QUEUE_LIST,true,'RemoveOrderListParam@planneddefault',500)
          U.applied(2,K.OP_QUEUE_PARAM,false,'gone',500)
          world['4242/planneddefault'][1].value={}
          local partly=table.concat(env.GetOrderParams(4242,'planneddefault')[1].value,',')
          U.applied(2,K.OP_QUEUE_PARAM,true,'SetOrderParam@planneddefault',501)
          local after=table.concat(env.GetOrderParams(4242,'planneddefault')[1].value,',')
          return shown..'|'..sim..'|'..applying..'|'..partly..'|'..after..'|'..#U.pending
        ''')
        self.assertEqual(out, 'ore,silicon|ice|ice|silicon||0')

    def test_a_planning_copy_of_the_queue_ops_keeps_the_chosen_values(self):
        out = self.run_lua(r'''
          local U=session(true)
          local K=X4LAN_UI_REPLAY_CORE
          U.param_sent('SetOrderParam',4242,'planneddefault',1,nil,'ore')
          U.applied(2,K.OP_QUEUE_LIST,true,'CopyDefaultOrderParamsForPlanning',600)   -- not a chosen value: kept
          local kept=#U.pending
          U.applied(2,K.OP_QUEUE_PARAM,true,'SetOrderParam@planneddefault',601)
          return kept..'|'..#U.pending
        ''')
        self.assertEqual(out, '1|0')

    def test_only_ware_parameters_are_shown_ahead_and_stale_ones_expire(self):
        out = self.run_lua(r'''
          local U=session(true)
          U.param_sent('SetOrderParam',4242,'planneddefault',2,nil,'elsewhere')   -- an object parameter: waits for its apply
          U.param_sent('SetOrderParam',4242,'planneddefault',1,nil,'ore')
          local p=env.GetOrderParams(4242,'planneddefault')
          local a=tostring(p[2].value)..'/'..table.concat(p[1].value,',')
          clock=clock+X4LAN_UI_MENUS.PARAM_KEEP+1   -- never ran here (a dropped queue): not shown for ever
          local q=env.GetOrderParams(4242,'planneddefault')
          return a..'|'..table.concat(q[1].value,',')..'|'..#U.pending..'|'..U.expired
        ''')
        self.assertEqual(out, 'sector/ice,ore|ice|0|2')

    def test_own_records_draw_the_open_map_in_its_own_update(self):
        out = self.run_lua(r'''
          local U=session(true)
          local K=X4LAN_UI_REPLAY_CORE
          U.frame(10)   -- wraps the map's onUpdate once
          map.onUpdate();local idle=table.concat(calls,',');calls={}
          U.applied(1,K.OP_QUEUE,true,'CreateOrder3=0/0',11)       -- another player's: nothing here
          U.applied(2,0x47,true,'AddUITriggeredEvent(MapMenu,x)',11) -- a UI event: nothing
          U.frame(11);map.onUpdate();local other=table.concat(calls,',');calls={}
          U.applied(2,K.OP_QUEUE,true,'CreateOrder3=0/0',12)
          map.noupdate=true;U.frame(12);map.onUpdate();local held=table.concat(calls,',');calls={}   -- a slider held: later
          map.noupdate=false;map.searchTableMode='info';map.onUpdate();local drawn=table.concat(calls,',');calls={}
          map.onUpdate();local once=table.concat(calls,',')
          return idle..'|'..other..'|'..held..'|'..drawn..'|'..once..'|'..U.draws
        ''')
        self.assertEqual(out, 'update|update|update|update,left,right|update|1')

    def test_events_are_drawn_again_after_md_had_its_turn_and_the_dock_menu_too(self):
        out = self.run_lua(r'''
          local U=session(true)
          local K=X4LAN_UI_REPLAY_CORE
          docked.shown=true
          U.applied(2,0x47,true,'SignalObject(accept)',20)
          U.frame(20);local first=tostring(map.x4lan_draw)..'/'..tostring(docked.refresh~=nil)
          map.x4lan_draw=nil;docked.refresh=nil
          U.frame(21);local between=tostring(map.x4lan_draw)
          U.frame(20+X4LAN_UI_MENUS.AGAIN);local again=tostring(map.x4lan_draw)
          return first..'|'..between..'|'..again
        ''')
        self.assertEqual(out, 'true/true|nil|true')

    def test_the_behaviour_page_keeps_its_planning_mode_when_the_planned_order_lands(self):
        out = self.run_lua(r'''
          local U=session(true)
          U.frame(30)
          map.buttonNewOrder('MiningRoutine',true,'left')   -- the stock page leaves planning mode (no planned order yet)
          local lost=tostring(map.infoTablePersistentData.left.orderqueuemode)
          U.frame(31)                                        -- not there yet
          local waiting=tostring(map.infoTablePersistentData.left.orderqueuemode)
          map.infoTableData.left.planneddefaultorder={orderdef='MiningRoutine'}   -- the page read it after the catch-up
          U.frame(32)
          local mode=map.infoTablePersistentData.left.orderqueuemode
          return lost..'|'..waiting..'|'..tostring(mode and mode.mode)..'|'..tostring(mode and mode.curobject)..'|'..U.replans..'|'..tostring(U.plan)
        ''')
        self.assertEqual(out, 'nil|nil|plandefaultorder|4242|1|nil')

    def test_the_plan_stands_aside_for_the_orders_page_module(self):
        out = self.run_lua(r'''
          local U=X4LAN_UI_MENUS.session{env=env,gate=gate,log=log,own_slot=2,catchup=true,
           menus=function() return {map,docked} end,replaying=function() return replaying end,page_owner=function() return true end}
          local new=map.buttonNewOrder
          U.frame(30)
          map.buttonNewOrder('MiningRoutine',true,'left')
          map.infoTableData.left.planneddefaultorder={orderdef='MiningRoutine'}
          U.frame(31)
          return tostring(map.buttonNewOrder==new)..'|'..U.plans..'|'..tostring(map.infoTablePersistentData.left.orderqueuemode)
        ''')
        self.assertEqual(out, 'true|0|nil')

    def test_a_page_waits_for_its_own_call_then_is_drawn_once_where_a_click_runs(self):
        out = self.run_lua(r'''
          scope={}
          local U=X4LAN_UI_MENUS.session{env=env,gate=gate,log=log,own_slot=2,catchup=false,
           menus=function() return {map,docked} end,replaying=function() return false end,
           present=function(on) scope[#scope+1]='present:'..tostring(on);return on end,
           local_mark=function(v) scope[#scope+1]='mark:'..v end}
          local seen={}
          U.frame(40)
          local w=U.wait{name='exchange',landed='^SetVirtualCargoMode',key='777',
           pending=function(on) seen[#seen+1]='pending:'..tostring(on) end,
           redraw=function() seen[#seen+1]='redraw' end}
          U.applied(2,0x58,true,'SetVirtualCargoMode(777,true)',40)   -- the click's own frame: not after it
          U.applied(2,0x58,true,'SetVirtualCargoMode(555,true)',41)   -- another container
          U.applied(1,0x58,true,'SetVirtualCargoMode(777,true)',41)   -- another player
          U.frame(41)
          local before=w.state
          U.applied(2,0x58,true,'SetVirtualCargoMode(777,true)',45)
          U.frame(45);U.frame(46)
          return before..'|'..w.state..'|'..table.concat(seen,',')..'|'..table.concat(scope,',')..'|'..#U.waits..'|'..logs[#logs]
        ''')
        before, state, seen, scope, left, row = out.split('|')
        self.assertEqual((before, state, left), ('sent', 'done', '0'))
        self.assertEqual(seen, 'pending:true,pending:false,redraw')
        # the wait's opening (inside the page's own click) as it is; its end, from the probe's frame, where a click runs
        self.assertEqual(scope, ','.join(['present:true,mark:0,mark:1,present:false'] * 2))
        self.assertIn('UI_MENUS_WAIT tick=45 name=exchange state=done ticks=5 landed=5', row)

    def test_a_wait_reads_the_world_after_its_landing_and_gives_up_in_time(self):
        out = self.run_lua(r'''
          local U=session(false)
          local drawn=0
          local ready=false
          U.frame(50)
          local w=U.wait{name='plan',landed='^SetConstructionSequence',after=function() return ready end,redraw=function() drawn=drawn+1 end,local_call=false}
          U.applied(2,0x50,true,'SetConstructionSequenceFromConstructionMap task=1',53)
          U.frame(53);U.frame(54)
          local waiting=w.state..'/'..drawn
          ready=true;U.frame(55)
          local done=w.state..'/'..drawn
          local g=U.wait{name='late',redraw='MapMenu',keep=2}
          clock=clock+3;U.frame(56)
          local c=U.wait{name='closed',redraw=function() drawn=drawn+100 end}
          c.cancel();U.frame(57)
          return waiting..'|'..done..'|'..g.state..'|'..tostring(map.x4lan_draw)..'|'..c.state..'|'..drawn..'|'..#U.waits
        ''')
        self.assertEqual(out, 'landed/0|done/1|gone|true|cancelled|1|0')

    def test_a_wait_for_any_player_takes_another_players_call(self):
        out = self.run_lua(r'''
          local U=session(false)
          U.frame(60)
          local own=U.wait{name='own',landed='^SetConstructionSequence',local_call=false,redraw=function() end}
          local any=U.wait{name='any',landed='^SetConstructionSequence',any=true,local_call=false,redraw=function() end}
          U.applied(1,0x50,true,'SetConstructionSequenceFromConstructionMap station=9',61)
          return own.state..'|'..any.state..'|'..tostring(any.slot)..'|'..U.own_applied
        ''')
        self.assertEqual(out, 'sent|drawn|1|0')

    def test_other_menus_are_drawn_by_their_own_refresh_and_never_under_the_hand(self):
        out = self.run_lua(r'''
          local info={name='PlayerInfoMenu',shown=true,noupdate=true}
          local research={name='ResearchMenu',shown=true}
          local drawn={}
          function info.onUpdate() drawn[#drawn+1]='update' end
          function info.refreshInfoFrame() drawn[#drawn+1]='info' end
          local U=X4LAN_UI_MENUS.session{env=env,gate=gate,log=log,own_slot=2,catchup=true,
           menus=function() return {map,docked,info,research} end,replaying=function() return false end}
          local K=X4LAN_UI_REPLAY_CORE
          U.applied(2,0x5a,true,'SetTradeRule',70)
          U.frame(70);info.onUpdate()                 -- a slider of it held: not yet
          local held=table.concat(drawn,',')..'/'..tostring(research.refresh~=nil)..'/'..tostring(info.refresh~=nil);drawn={}
          info.noupdate=false;U.frame(71);info.onUpdate();info.onUpdate()
          return held..'|'..table.concat(drawn,',')..'|'..tostring(info.refresh~=nil)..'|'..tostring(info.x4lan_menus)
        ''')
        # the player information is drawn by its own field too (its onUpdate takes it): a redraw called from a frame of
        # ours made X4 refuse its inventory page's OnlineGetUserItems (9 Dec), so its onUpdate is not wrapped either
        self.assertEqual(out, 'update/true/false|update,update|true|nil')

    def test_station_configuration_build_method_catches_up_and_clears_stuck_noupdate(self):
        out = self.run_lua(r'''
          local chosen={}
          local sc={name='StationConfigurationMenu',shown=true,noupdate=false}
          function sc.dropdownBuildRule(container,id) chosen[#chosen+1]='sc:'..tostring(container)..':'..tostring(id) end
          function map.dropdownBuildRule(container,id) chosen[#chosen+1]='map:'..tostring(container)..':'..tostring(id) end
          local U=X4LAN_UI_MENUS.session{env=env,gate=gate,log=log,own_slot=2,catchup=true,
           menus=function() return {map,docked,sc} end,replaying=function() return false end}
          U.frame(10)
          -- Stock onDropDownActivated sets noupdate=true and stock dropdownBuildRule never clears it.
          sc.noupdate=true
          sc.dropdownBuildRule(9001,'terran')
          local sc_after_pick=tostring(sc.noupdate)
          map.noupdate=true
          map.dropdownBuildRule(9002,'terran')
          local map_after_pick=tostring(map.noupdate)
          -- When SetContainerBuildMethod applies, StationConfigurationMenu schedules its own refresh
          -- (held while contextMode or activatemap is set) and MapMenu draws on its next onUpdate.
          sc.contextMode={mode='saveCP'}
          U.applied(2,0x59,true,'SetContainerBuildMethod',14)
          U.frame(14)
          local held_ctx=tostring(sc.refresh~=nil)
          sc.contextMode=nil;sc.activatemap=true
          U.frame(15)
          local held_act=tostring(sc.refresh~=nil)
          sc.activatemap=false
          U.frame(16)
          local sc_drawn=tostring(sc.refresh~=nil)
          calls={}
          map.onUpdate()
          local map_drawn=table.concat(calls,',')
          return sc_after_pick..'|'..map_after_pick..'|'..held_ctx..'|'..held_act..'|'..sc_drawn..'|'..map_drawn..'|'..table.concat(chosen,',')
        ''')
        self.assertEqual(out, 'false|false|false|false|true|update,left|sc:9001:terran,map:9002:terran')

    def test_a_wait_opened_at_the_apply_waits_for_its_world_read_alone(self):
        out = self.run_lua(r'''
          local U=session(false)
          local ready,drawn=false,0
          U.frame(80)
          local w=U.wait{name='other_commit',landed=false,after=function() return ready end,redraw=function() drawn=drawn+1 end,local_call=false}
          U.frame(81);local before=w.state..'/'..drawn
          ready=true;U.frame(82)
          return before..'|'..w.state..'/'..drawn
        ''')
        self.assertEqual(out, 'landed/0|done/1')

    def test_off_changes_nothing(self):
        out = self.run_lua(r'''
          local before=env.GetOrderParams
          local U=session(false)
          local K=X4LAN_UI_REPLAY_CORE
          local update=map.onUpdate
          U.param_sent('SetOrderParam',4242,'planneddefault',1,nil,'ore')
          U.applied(2,K.OP_QUEUE,true,'CreateOrder3=0/0',12)
          U.frame(12)
          return tostring(env.GetOrderParams==before)..'|'..tostring(map.onUpdate==update)..'|'..tostring(map.x4lan_draw)..'|'..U.own_applied
        ''')
        self.assertEqual(out, 'true|true|nil|1')

    def test_the_measurement_op_answers_once_with_ticks_world_and_landed(self):
        out = self.run_lua(r'''
          local M,K=X4LAN_UI_MENUS,X4LAN_UI_REPLAY_CORE
          local U=session(true)
          local S={tick=100,menus=U}
          M.LAT.probe={click=function(t,e,st) st.n=0;return 'clicked' end,
           shown=function(t,e,st) st.n=st.n+1;return st.n>=4 end,
           world=function(t,e,st) return st.n>=2 end}
          local tools={env=env}
          local by={}
          local call=M.script_call({0,'lat','probe'},tools,by,0)
          local rows={}
          local r=call(S);if r then rows[#rows+1]=r end
          for i=1,10 do
           if i==2 then U.applied(2,K.OP_QUEUE,true,'CreateOrder3=0/0',102) end
           for _,x in ipairs(by[i] or {}) do local v=x.call(S);if v then rows[#rows+1]=v end end
          end
          local c=K.chain(tools,{{'one','until','^lat=','lat','probe'}},50)
          return table.concat(rows,'#')..'|'..#by
        ''')
        rows, n = out.split('|')
        self.assertEqual(n, str(300))
        self.assertRegex(rows, r'^lat=probe shown=true ticks=3 ms=0 world=2 landed=2 clicked$')

    def test_a_menu_that_shows_at_once_still_waits_for_the_world_in_its_row(self):
        out = self.run_lua(r'''
          local M=X4LAN_UI_MENUS
          local S={tick=200,menus=session(true)}
          local n=0
          M.LAT.closes={click=function() return 'closed' end,shown=function() return true end,world=function() n=n+1;return n>=5 end}
          local by={}
          local call=M.script_call({0,'lat','closes'},{env=env},by,0)
          local rows={}
          local r=call(S);if r then rows[#rows+1]=r end
          for i=1,10 do for _,x in ipairs(by[i] or {}) do local v=x.call(S);if v then rows[#rows+1]=v end end end
          return table.concat(rows,'#')
        ''')
        self.assertRegex(out, r'^lat=closes shown=true ticks=0 ms=0 world=\d+ closed$')

    def test_the_key_is_a_default_of_the_replay(self):
        self.assertIn("{'native_gate_ui_menu_catchup',true,'native_gate_ui_replay',", DEFAULTS)


if __name__ == '__main__':
    unittest.main()
