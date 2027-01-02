"""Action tests (tools/dev/action_tests.py) and the script ops they use (native_gate_ui_replay_core.lua: chain, cargo,
wallet, trade_look).

Synthetic: the Lua runs under LuaJIT with a mocked world, the report reads made-up log rows. What the real game does
with a scenario is shown by a live run of `action_tests.py run`, not here."""
import argparse
import json
import os
import re
import sys
import tempfile
import unittest
from pathlib import Path
from unittest import mock
from types import SimpleNamespace

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tests'))
sys.path.insert(0, str(ROOT/'tools/dev'))
import test_native_gate_ui_replay as uirep  # noqa: E402
import action_tests  # noqa: E402
import station_walk_test as rig  # noqa: E402

# A world for the chain: the ship docks at the third dock_state asked, cargo is what CARGO holds, the trade list has
# one sell and one buy offer for ore, AddTradeToShipQueue moves the cargo.
WORLD = r'''
  CARGO={};ASKED=0;DOCKED=false;calls={}
  tools={gate=gate,C={},env={},own_slot=2,dock_range=9000,
    slot_id=function(s) return 'ship'..s end,slot_lua=function(s) return 'ship'..s end,
    saved_id=function(s) return 'id'..s end,saved_lua=function(s) return 'lua'..s end,
    dock_state=function() ASKED=ASKED+1;if ASKED>=3 then DOCKED=true end;return {docked=DOCKED,distance=5000} end,
    assigned_dock=function() return nil end,
    foot_where=function() return 'docked='..tostring(DOCKED) end}
  tools.C.RequestDockAt=function() return false end
  tools.C.UndockPlayerShip=function() DOCKED=false;return ffi.new('char[8]','ok') end
  tools.C.GetPlayerID=function() return 7 end
  tools.env.StartAutoPilot=function(x) calls[#calls+1]='autopilot:'..tostring(x) end
  tools.env.GetComponentData=function(ship,key) calls[#calls+1]='data:'..tostring(ship)..':'..key;return CARGO end
  tools.env.GetPlayerMoney=function() return 123 end
  tools.env.GetTradeList=function(station) return {{id='o1',ware='ore',isselloffer=true,price=50,amount=900},{id='o2',ware='ore',isbuyoffer=true,price=40,amount=10},
    {id='o3',ware='ice',isselloffer=true,price=1,amount=1}} end
  tools.env.AddTradeToShipQueue=function(offer,ship,amount,immediate) calls[#calls+1]='trade:'..offer..':'..tostring(ship)..':'..amount..':'..tostring(immediate)
    CARGO.ore=(CARGO.ore or 0)+(offer=='o1' and amount or -amount);if CARGO.ore==0 then CARGO.ore=nil end end
  tools.env.SignalObject=function(who,what,ship) calls[#calls+1]='signal:'..what..':'..tostring(ship) end
  tools.env.AddUITriggeredEvent=function(screen,control,value) calls[#calls+1]=screen..':'..control..':'..tostring(value.credits) end
  function run(plan,ticks)
    local by=X4LAN_UI_REPLAY_CORE.script(plan,0,tools)
    local rows={}
    for t=0,ticks do
      for _,e in ipairs(by[t] or {}) do
        local ok,result=pcall(e.call)
        if not (e.quiet and ok and result==nil) then rows[#rows+1]=t..' '..tostring(e.op)..' '..tostring(ok)..' '..tostring(result) end
      end
    end
    return rows
  end
'''


def values(table):
    return list(table.values()) if table is not None else []


class PassengerMatrixTests(unittest.TestCase):
    def test_story_walk_targets_the_mission_person_and_sends_the_canonical_ship(self):
        lua, g = uirep.client()
        lua.execute(WORLD)
        lua.execute(r'''
            tools.env.GetNumMissions=function() return 1 end
            tools.env.GetMissionDetails=function() return 17 end
            tools.env.ConvertStringTo64Bit=tonumber
            tools.env.ConvertStringToLuaID=function(id) return 'lua'..id end
            tools.C.GetMissionIDObjectiveTarget=function(mid,i) return 100+i end
            tools.C.GetComponentClass=function(id) return id==100 and 'ship' or 'npc' end
            tools.env.StartConversationFromMenu=function(menu,id) calls[#calls+1]=menu..':'..id end
            tools.env.AddUITriggeredEvent=function(screen,name,value)
              calls[#calls+1]=name..':'..value.ship..':'..value.slot
            end
            rows=run({{0,'hyp_bot',2},{1,'mis_talk'}},2)
        ''')
        self.assertTrue(g.X4LAN_UI_REPLAY_CORE.CANONICAL.hyp_bot)
        self.assertEqual(values(g.calls), ['HypBot:ship2:2', 'default:lua101'], values(g.rows))

    def test_elevator_crew_codes_and_carrier_height_stay_separate(self):
        lua, g = uirep.client()
        lua.execute(WORLD)
        lua.execute(r'''
            pcall(ffi.cdef,'typedef uint64_t UniverseID;')
            tools.env.AddUITriggeredEvent=function(screen,control,row)
              calls[#calls+1]=control..':'..row.slot..':'..tostring(row.up)..':'..tostring(row.crew)
            end
            rows=run({{1,'elev_ship',8,'d','carrier',300},{2,'elev_ship',4,'d','person',1},
                      {3,'elev_ship',3,'d','large',2},{4,'elev_ship',5,'d','ship'}},5)
        ''')
        self.assertEqual(values(g.calls), ['ElevShip:8:300:nil', 'ElevShip:4:nil:1', 'ElevShip:3:nil:2', 'ElevShip:5:nil:nil'])

    def test_only_the_selected_ships_bridge_is_used_and_the_meeting_tick_is_inclusive(self):
        lua, g = uirep.client()
        lua.execute(WORLD)
        lua.execute(r'''
            pcall(ffi.cdef,'typedef uint64_t UniverseID;')
            local K=X4LAN_UI_REPLAY_CORE
            tools.C.GetPlayerID=function() return 9 end
            tools.C.GetContextByClass=function(id,cls)
              if cls=='room' then return 3 end
              if id==2 then return 21 else return 14 end
            end
            tools.C.TransportPlayerToTarget=function(slot) calls[#calls+1]=ffi.string(slot.connection) end
            tools.transport_targets=function() return {
              {component=2,class='room',connection='other',name='Bridge'},
              {component=4,class='room',connection='cockpit',name='Cockpit'},
              {component=8,class='room',connection='bridge',name='Bridge'}} end
            bridge=K.hyp_bridge(tools,14,tostring)
            X4LAN_MISSION_BOT={ship_seat=function(ctx,id) return {position='pilot'} end}
            seat=K.hyp_bridge(tools,14,tostring)
            local by=K.script({{0,'tick_at',50}},0,tools)
            before=by[0][1].call({tick=49})
            after=by[0][1].call({tick=50})
        ''')
        self.assertEqual(values(g.calls), ['bridge'])
        self.assertIn('result=bridge', g.bridge)
        self.assertIn('at=seat', g.seat)
        self.assertNotIn('reached', g.before)
        self.assertTrue(g.after.endswith('reached'))

    def test_passenger_plans_and_crew_selection(self):
        import feature_matrix_scenarios
        at = SimpleNamespace(**{**vars(action_tests), 'SCENARIOS': dict(action_tests.SCENARIOS)})
        feature_matrix_scenarios.register(at)
        for name in ('apdock', 'apcrew', 'apcrewl', 'apdocked', 'apdsave', 'apdresume'):
            with self.subTest(name=name):
                scenario = at.SCENARIOS[name]
                parser = argparse.ArgumentParser()
                scenario.options(parser)
                plan = scenario.plan(parser.parse_args([]))
                self.assertEqual(len(plan), len(at.PLAYERS))
                self.assertTrue(all(any(op[1] == 'chain' for op in client) for client in plan))
                if name in ('apcrew', 'apcrewl'):
                    ships = [op for client in plan for op in client if op[1] == 'elev_ship']
                    self.assertEqual([e[2] for e in ships], list(at.PLAYERS))
                    self.assertEqual({e[5] for e in ships}, {1 if name == 'apcrew' else 2})


class BulkAssignTests(unittest.TestCase):
    def test_each_player_requests_one_station_and_one_selection(self):
        scenario = action_tests.BulkAssign
        for count in (2, 50):
            plan = action_tests.full_plan(scenario, SimpleNamespace(ships=count))
            self.assertEqual(len(plan), 2)
            for player, actions in enumerate(plan, 1):
                self.assertEqual([e[2] for e in actions if e[1] == 'sector_warp'], [1, 2])
                self.assertEqual([e[2] for e in actions if e[1] == 'station_ready'], [player])
                self.assertEqual([e[2:] for e in actions if e[1] == 'ships_ready'], [(player, count + 2)])

    def test_orders_must_be_enabled_together_on_both_clients(self):
        for first, second, expected in (((5, 5), (5, 5), True), ((5, 6), (5, 6), False),
                                        ((5, 5), (6, 6), False), ((5, 5), (5,), False), ((), (), False)):
            with self.subTest(first=first, second=second):
                clients = {}
                for player, ticks in enumerate((first, second), 1):
                    other = [(4, 1, 'EnableOrder=1'), (2, 2, 'EnableOrder=1'), (9, 2, 'EnableOrder=1')]
                    clients[player] = {'applied': other + [(t, 2, 'EnableOrder=1') for t in ticks]}
                check = mock.Mock()
                action_tests.BulkAssign.check_batch(check, clients, 2, 2, 3, 8)
                check.assert_called_once_with('batch', expected, mock.ANY)


class WindowEndTests(unittest.TestCase):
    STOPS = ['NATIVE_GATE STOP slot=p1 completed=12641 reason=1 restored=1 wait_game_delta=0',
             'NATIVE_GATE STOP_NOTICE reason=1 the relay ended the session',
             'NATIVE_GATE PILOT_STOP_WHY reason=91 pilot=live native=returning']

    def test_a_session_that_ran_its_window_closes_without_a_failure(self):
        self.assertEqual(action_tests.window_end_stops(self.STOPS, 'NATIVE_GATE tick=12640 failure=none done=True'), [])
        # 150 ms: the clients ran four released ticks past the relay's last report
        self.assertEqual(action_tests.window_end_stops(self.STOPS, 'NATIVE_GATE tick=12637 failure=none done=True'), [])

    def test_a_client_a_few_ticks_past_the_relays_last_row_at_150_ms_closes_without_a_failure(self):
        late = [self.STOPS[0].replace('completed=12641', 'completed=12644')] + self.STOPS[1:]
        self.assertEqual(action_tests.window_end_stops(late, 'NATIVE_GATE tick=12640 failure=none done=True'), [])
        far = [self.STOPS[0].replace('completed=12641', 'completed=12700')] + self.STOPS[1:]
        self.assertEqual(action_tests.window_end_stops(far, 'NATIVE_GATE tick=12640 failure=none done=True'), far)

    def test_a_stop_before_the_window_end_stays_and_so_does_a_stop_when_the_relay_did_not_finish(self):
        early = ['NATIVE_GATE STOP slot=p2 completed=700 reason=7 restored=1'] + self.STOPS
        self.assertEqual(action_tests.window_end_stops(early, 'NATIVE_GATE tick=12640 failure=none done=True'), early[:1])
        self.assertEqual(action_tests.window_end_stops(self.STOPS, 'NATIVE_GATE tick=12640 failure=none done=False'), self.STOPS)
        self.assertEqual(action_tests.window_end_stops(self.STOPS, 'NATIVE_GATE tick=9000 failure=none done=True'), self.STOPS)
        self.assertEqual(action_tests.window_end_stops(self.STOPS, 'NATIVE_GATE tick=12600 failure=none done=True'), self.STOPS)


class ChainTests(unittest.TestCase):
    def client(self):
        lua, g = uirep.client()
        lua.execute('ffi=require("ffi")')
        lua.execute(WORLD)
        return lua, g

    def test_trader_basket_confirms_once_with_distinct_stocked_wares(self):
        lua, g = self.client()
        a = SimpleNamespace(station='01', type='trader', basket=3)
        buy = next(s for s in action_tests.ItemTrader.chain(2, a) if s[0] == 'bought')
        self.assertEqual(buy[2:], ('itemtrader_buy', 1, 3))
        lua.execute('''
          tools.ffi=ffi
          tools.C.IsWillingToSellToPlayer=function(_,ware) return ware~='held' end
          tools.menu=function() return {shown=true,tradewares={{ware='c',price=3},{ware='b',price=1},{ware='a',price=1},
            {ware='empty',price=0},{ware='held',price=0}},
            traderinventory={a={amount=1},b={amount=2},c={amount=3},held={amount=4}},
            updateTradeData=function(w,n) calls[#calls+1]=w..n end,buttonConfirm=function() calls[#calls+1]='confirm' end} end
          rows=run({{0,'itemtrader_buy',1,4},{1,'itemtrader_buy',1,3}},3)''')
        self.assertIn('nothing_to_buy offers=3', values(g.rows)[0])
        self.assertEqual(values(g.calls), ['a1', 'b1', 'c1', 'confirm'])

    def test_representative_basket_selects_several_blueprints_for_one_confirm(self):
        lua, g = self.client()
        a = SimpleNamespace(faction='argon', hq='01', dock=True, players='1,2', licence=False, basket=3, control=False)
        picks = [s for s in action_tests.Reps.chain(1, a) if s[0].endswith('_bought')]
        self.assertEqual(picks, [('bp_bought', 'op', 'trader_pick', 1, 3)])
        a.control = True
        picks = [s for s in action_tests.Reps.chain(1, a) if s[0].endswith('_bought')]
        self.assertEqual(picks, [('bp_bought', 'op', 'trader_pick', 1, 1), ('bp2_bought', 'op', 'trader_pick', 1, 1)])
        lua.execute('''
          tools.ffi=ffi
          tools.env.GetPlayerMoney=function() return 1000 end
          tools.env.GetWareData=function() return 'generaluselicence' end
          tools.env.HasLicence=function() return true end
          tools.menu=function() return {shown=true,mode='blueprint',traderfaction='argon',blueprintlist={held=true},
            table_wares={ships={c=300,b=100},equipment={a=100,held=1,d=900}},
            buttonSelectBlueprint=function(w) calls[#calls+1]=w end,buttonConfirm=function() calls[#calls+1]='confirm' end,
            buttonCancel=function() calls[#calls+1]='cancel' end} end
          rows=run({{0,'trader_pick',1,3}},1)''')
        self.assertEqual(values(g.calls), ['a', 'b', 'c', 'confirm'])
        self.assertIn('bought blueprint=a+b+c count=3 price=500', values(g.rows)[0])

    def test_second_transporter_checks_the_arrival_prompt_before_another_click(self):
        a = SimpleNamespace(station='01', room='Security Office', next_room="Traders' Corner",
                            direct=False, calibrate=False, look=False, pad=action_tests.Rooms.PAD)
        chain = action_tests.Rooms.chain(2, a)
        self.assertIn(('walk', 'until', '^there', 'walk_trail', 0.5, 7600), chain)
        a.next_room = None
        self.assertIn(('walk', 'until', '^there', 'walk_trail', 0.5, 5400), action_tests.Rooms.chain(2, a))
        a.next_room = "Traders' Corner"
        at = chain.index(('prompt_room', 'op', 'crosshair_look'))
        self.assertEqual(chain[at + 1], ('travel_again', 'until', '^there', 'transporter_use', a.next_room, 900))
        # the heights from the press (a fall through the floor after the trip), then the arrival
        self.assertEqual(chain[at + 2], ('h2_0', 'op', 'body_at'))
        self.assertEqual(chain[-2:], [('room_again', 'op', 'foot_where'), ('targets_again', 'op', 'transport_list')])
        lua, g = self.client()
        lua.execute('''
          tools.env.GetActionInfo=function() return 'Use Transporter Room',false end
          tools.C.GetCurrentCrosshairMessage=function() return {messageID=10,obstructed=false} end
          tools.C.GetMessageDetails3=function() return {componentID=303ULL} end
          rows=run({{0,'crosshair_look'}},1)''')
        self.assertIn('name=Use Transporter Room comp=303 conn=? whose=- possible=false obstructed=false', values(g.rows)[0])

    def test_second_transporter_rejects_a_stale_target_or_hidden_prompt(self):
        a = SimpleNamespace(room='Security Office', next_room="Traders' Corner", direct=False)
        results = {'dock': 'docked', 'out': 'docked=false', 'found': 'points=3', 'walk': 'there', 'aim': 'aimed',
                   'targets': '1:302/room/connection/Security Office', 'targets_room': "1:303/room/connection/Traders' Corner",
                   'travel': 'menu open', 'travel_again': 'menu open', 'at_pad': 'room=301', 'room': 'room=302', 'room_again': 'room=303'}
        prompt = 'crosshair name=Use Transporter Room comp=302 conn=button possible=true obstructed=false targetable=true displayed=1'
        for label, expect in ((prompt, True), (prompt.replace('302', '301'), False), (prompt.replace('displayed=1', 'displayed=0'), False)):
            results['prompt_room'] = label
            client = {'steps': {name: [{'text': text, 'ok': True, 'tick': 50}] for name, text in results.items()}}
            with mock.patch.object(action_tests, 'PLAYERS', (2,)):
                check = mock.Mock()
                action_tests.Rooms.report(check, {2: client}, a)
            checks = {call.args[0]: call.args[1] for call in check.call_args_list}
            self.assertEqual(checks['prompt'], expect)
            self.assertTrue(checks['menu2'] and checks['travel2'])

    def test_named_research_starts_only_the_requested_available_ware(self):
        a = SimpleNamespace(players='2', hold=10, tech='research_b', complete=True)
        step = next(s for s in action_tests.Research.chain(2, a) if s[0] == 'research_go')
        self.assertEqual(step, ('research_go', 'op', 'research_start', 'tech=research_b'))
        lua, g = self.client()
        lua.execute('''
          choices={}
          menu={shown=true,availableresearchmodule=61,
                techtree={{{{tech='research_a'},{tech='research_b'},{tech='research_c',completed=true}}}},
                isResearchAvailable=function() return true end,
                buttonStartResearch=function(e) choices[#choices+1]=e.tech end}
          local function waredata(tech, resources, duration)
            assert(resources=='resources' and duration=='researchtime')
            return {}, tech=='research_b' and 600 or 300
          end
          tools={menu=function() return menu end,env={ConvertStringTo64Bit=tonumber,GetWareData=waredata},gate=gate,C=C}
          function start(tech)
           local plan={{0,'research_start',tech}}
           return X4LAN_UI_REPLAY_CORE.script(plan,40,tools)[40][1].call()
          end
        ''')
        self.assertEqual(g.start(step[-1]), 'started=research_b module=61 time=600 resources=0')
        self.assertEqual(g.start('tech=research_c'), 'none tech=research_c')
        self.assertEqual(g.start('tech=missing'), 'none tech=missing')
        lua.execute("menu.currentResearch={research_b=true}")
        self.assertEqual(g.start('tech=research_b'), 'none tech=research_b')
        self.assertIn('started=research_a', g.start(None))
        self.assertEqual([g.choices[i] for i in (1, 2)], ['research_b', 'research_a'])

    def test_steps_run_one_after_the_other_each_when_the_last_has_ended(self):
        lua, g = self.client()
        lua.execute('''rows=run({{5,'chain',400,{
          {'dock','until','^docked','dock_station','aa',300},
          {'rest','wait',3},
          {'look','op','trade_look','aa','ore'},
          {'buy','op','trade_buy','aa','ore',20,2,1},
          {'bought','poll','^amount=20 ',2,40,'cargo','ore'},
          {'undock','op','undock'},
          {'away','poll','docked=false',5,50,'foot_where'},
          {'sell','op','trade_sell','aa','ore',20,2,1},
          {'sold','poll','^amount=0 ',2,40,'cargo','ore'}}}},420)''')
        rows = values(g.rows)
        text = '\n'.join(rows)
        self.assertIn('5 chain true steps=9', rows[0])
        self.assertIn('step=dock n=1 at=1 ok=true autopilot', text)
        self.assertIn('step=dock n=1 at=4 ok=true docked after=3', text)          # the third dock_state: docked
        self.assertIn('step=look n=3 at=9 ok=true offers=2 sell=50/900 buy=40/10 money=123', text)
        self.assertIn('step=bought n=5 at=11 ok=true amount=20 ware=ore wares=1 ore=20 money=123', text)
        self.assertIn('step=sold n=9 ', text)
        self.assertIn('amount=0 ware=ore wares=0 money=123', text)
        self.assertTrue(rows[-1].endswith('chain_end ok=true steps=9/9'), rows[-1])
        calls = values(g.calls)
        self.assertIn('trade:o1:ship2:20:true', calls)                               # the station's sell offer, immediate
        self.assertIn('trade:o2:ship2:20:true', calls)
        self.assertEqual(calls.count('signal:docked_player_trade_added:ship2'), 2)
        self.assertLess(calls.index('trade:o1:ship2:20:true'), calls.index('trade:o2:ship2:20:true'))
        # ...and the report's reader takes the rows apart
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp)/'c.log'
            log.write_text('\n'.join('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%s op=%s ok=%s result=%s scope=0' % tuple(r.split(' ', 3)) for r in rows))
            c = action_tests.parse(log)
        self.assertEqual(c['end'], {'ok': True, 'done': 9, 'of': 9, 'why': None, 'tick': c['end']['tick']})
        self.assertEqual(action_tests.last_answer(c, 'dock', 'docked')['text'], 'docked after=3 asked=0')
        self.assertEqual(rig.field(action_tests.last_answer(c, 'bought')['text'], 'amount'), '20')

    def test_a_dock_approach_that_stalls_detours_to_the_docks_face(self):
        lua, g = self.client()
        world = '''DS={docked=false};GAP=3735;LEFT=5000;TOG=0;AP=0
          tools.dock_state=function() return {docked=DS.docked,distance=2400} end
          tools.C.RequestDockAt=function() return true end
          tools.assigned_dock=function() return 'dock1' end
          tools.dock_gap=function() return GAP end
          tools.dock_neighbour=function() calls[#calls+1]='detour';LEFT=1000;return 'ship9','via=9 via_dock=80 docked=3' end
          tools.detour_left=function() LEFT=LEFT-200;return LEFT end
          tools.env.StartAutoPilot=function(x) calls[#calls+1]='autopilot:'..tostring(x);if x=='ship9' then TOG=TOG+1 end;if x=='dock1' and TOG>0 then DS.docked=true end end
          '''
        lua.execute(world + "rows=run({{0,'dock_station','aa',2000}},2000)")
        text = '\n'.join(values(g.rows))
        self.assertIn('31 dock_station true granted after=31', text)
        self.assertIn('36 dock_station true approach dock=dock1 distance=2400 dock_gap=3735', text)
        # the second approach brought the ship no nearer: the autopilot to the ship docked next to the dock, then the
        # approach from beside it
        self.assertIn('636 dock_station true detour n=1 via=9 via_dock=80 docked=3 distance=2400 dock_gap=3735', text)
        # (beside it: 400 m off was still on the far side of the wharf's module, 20 Nov)
        self.assertNotIn('detour_end n=1 left=200 ', text)
        self.assertIn('641 dock_station true detour_end n=1 left=0 after=5 dock_gap=3735', text)
        self.assertIn('642 dock_station true approach dock=dock1 distance=2400 dock_gap=3735', text)
        self.assertIn('643 dock_station true docked after=643 asked=1', text)
        calls = values(g.calls)
        self.assertEqual([c for c in calls if c.startswith('detour')], ['detour'])
        self.assertLess(calls.index('autopilot:ship9'), len(calls) - 1 - calls[::-1].index('autopilot:dock1'))
        # a detour that stands still for ten seconds ends there: the approach from where it got to
        lua.execute('calls={}\n' + world + "tools.detour_left=function() return 500 end\nrows=run({{0,'dock_station','aa',1300}},1300)")
        text = '\n'.join(values(g.rows))
        self.assertIn('1236 dock_station true detour_end n=1 left=500 after=600 dock_gap=3735', text)
        self.assertIn('1237 dock_station true approach dock=dock1 distance=2400 dock_gap=3735', text)
        # stalled within a kilometre of the pad: no detour (nobody to fly beside that is nearer), the approach again
        lua.execute('calls={}\n' + world + "GAP=294\nrows=run({{0,'dock_station','aa',1300}},1300)")
        text = '\n'.join(values(g.rows))
        self.assertIn('636 dock_station true approach dock=dock1 distance=2400 dock_gap=294', text)
        self.assertNotIn('detour', text)
        # a detour of 0 metres: none, the approach goes on as before (the stranded ship of 17-19 Nov)
        lua.execute('calls={}\n' + world + "rows=run({{0,'dock_station','aa',1300,false,false,0}},1300)")
        text = '\n'.join(values(g.rows))
        self.assertIn('636 dock_station true approach dock=dock1 distance=2400 dock_gap=3735', text)
        self.assertNotIn('detour', text)
        self.assertIn('1300 dock_station true limit stage=granted distance=2400 asked=1 dock_gap=3735', text)

    def test_the_ai_dock_stops_the_autopilot_in_range_and_signals_the_galaxy_until_docked(self):
        # ai_dock_station (core K.ai_dock_fly): the autopilot to the station; within the request's range it is stopped
        # and the galaxy signalled (MD AiDock: X4's dock_player_ship_at); no dock assigned for 600 ticks: asked again
        lua, g = self.client()
        lua.execute('''N=0;DOCK=nil;SIGNALS=0
          tools.dock_state=function() N=N+1;return {docked=N>=1500,distance=N<100 and 20000 or 5000} end
          tools.assigned_dock=function() return DOCK end
          tools.galaxy_lua=function() return 'galaxy' end
          tools.env.StopAutoPilot=function() calls[#calls+1]='stop' end
          tools.env.SignalObject=function(who,what,x) SIGNALS=SIGNALS+1;calls[#calls+1]='signal:'..tostring(who)..':'..what..':'..tostring(x)
            if SIGNALS>=2 then DOCK='dock1' end end
          rows=run({{0,'ai_dock_station','aa',3000}},3000)''')
        text = '\n'.join(values(g.rows))
        self.assertIn('0 ai_dock_station true autopilot', text)
        self.assertIn('120 ai_dock_station true autopilot_stop distance=5000', text)      # in range at the next 30th tick
        self.assertIn('135 ai_dock_station true ai_dock asked=1 distance=5000', text)     # K.AI_DOCK_SETTLE later
        self.assertIn('735 ai_dock_station true ai_dock_again dock=nil distance=5000', text)
        self.assertIn('736 ai_dock_station true ai_dock asked=2 distance=5000', text)
        self.assertIn('1036 ai_dock_station true stage=ai dock=dock1 distance=5000 asked=2', text)
        self.assertIn('1500 ai_dock_station true docked after=1500 asked=2 by=ai', text)
        self.assertNotIn('1501 ai_dock_station', text)
        self.assertEqual(values(g.calls), ['autopilot:luaaa', 'stop', 'signal:galaxy:x4lan_ai_dock:luaaa', 'signal:galaxy:x4lan_ai_dock:luaaa'])
        # the op alone: one signal
        lua.execute("calls={};rows=run({{0,'ai_dock','aa'}},2)")
        self.assertEqual(values(g.rows), ['0 ai_dock true signalled'])
        self.assertEqual(values(g.calls), ['signal:galaxy:x4lan_ai_dock:luaaa'])

    def test_the_course_offers_plan_makes_both_players_offers_while_the_courses_are_on_and_after(self):
        s = action_tests.CourseOffers
        plans = s.plan(None)
        self.assertEqual(len(plans), 2)
        offers = [[e for e in plan if e[1] == 'offers_gen'] for plan in plans]
        self.assertEqual(offers[0], offers[1])                      # canonical: every client at the same ticks
        self.assertEqual(sorted(slot for _, _, slot in offers[0]), [1, 1, 1, 2, 2, 2])
        for k, plan in enumerate(plans, 1):
            start, _, _, steps = next(e for e in plan if e[1] == 'chain')
            hold = next(st[2] for st in steps if st[0] == 'hold')
            plotted_by = start + 300                                   # the plot's poll at its longest (300 ticks)
            self.assertLess(plotted_by, min(t for t, _, _ in offers[0]))   # the first offers see both courses
            self.assertLess(start + 300 + hold + 300, max(t for t, _, _ in offers[0]) - 100)   # removed before the last
            self.assertEqual([st[0] for st in steps], ['before', 'plot', 'plotted', 'hold', 'held', 'remove', 'removed'])

    def test_the_guidance_ops_plot_remove_and_read_this_clients_course(self):
        lua, g = self.client()
        lua.execute('''TARGET=nil;AP=false
          ConvertStringTo64Bit=ConvertStringTo64Bit or function(s) return s end
          tools.C.SetGuidance=function(id,offset) calls[#calls+1]='set:'..tostring(id)..':'..offset.x..'/'..offset.yaw;TARGET='st'..tostring(id) end
          tools.C.EndGuidance=function() calls[#calls+1]='end';TARGET=nil end
          tools.C.IsAutoPilotActive=function() return AP end
          tools.env.GetActiveGuidanceMissionComponent=function() return TARGET end
          tools.env.GetComponentData=function(c,key) return key=='idcode' and 'NLN-075' or nil end
          tools.dock_state=function() return {docked=false,distance=12345.6} end
          rows=run({{0,'guidance_look','aa'},{1,'guidance_set','aa'},{2,'guidance_look','aa'},{3,'guidance_end'},{4,'guidance_look'}},5)''')
        rows = values(g.rows)
        self.assertEqual(rows, ['0 guidance_look true guidance=none distance=12345 autopilot=false', '1 guidance_set true set',
                                '2 guidance_look true guidance=NLN-075/stidaa distance=12345 autopilot=false', '3 guidance_end true ffi',
                                '4 guidance_look true guidance=none autopilot=false'])
        self.assertEqual(values(g.calls), ['set:idaa:0/0', 'end'])

    def test_the_course_pos_ops_plot_a_place_by_the_interact_menu_and_read_the_course(self):
        """guidance_pos: the stock InteractMenu.plotCourse(sector, offset in the sector's frame) where a right-click on empty
        space ends (the place from the own ship, a saved object, a sector's centre, or past a gate); 'at:' the course near an
        object, SetGuidance(object, offset) as the showcase's guidance_near; course_look the target and the distance to the
        place (X4's own answer, not the menus' wrapper: K.course_stock)."""
        lua, g = self.client()
        lua.execute('''TARGET=nil;AP=true;PLOTS={};SHIP=nil
          ConvertStringTo64Bit=ConvertStringTo64Bit or function(s) return s end
          local menu={name='InteractMenu',plotCourse=function(object,offset) PLOTS[#PLOTS+1]=tostring(object)..':'..offset.x..'/'..offset.y..'/'..offset.z;TARGET=object end}
          tools.menu=function(name) if name=='InteractMenu' then return menu end end
          tools.C.GetPlayerOccupiedShipID=function() return SHIP or 'ship7' end
          tools.C.GetContextByClass=function(id,class) return id=='idsec' and 'idsec' or (id=='lua72d_dest' and 'sector9' or 'sector5') end
          tools.C.GetObjectPositionInSector=function(id) if id=='ship7' then return {x=100,y=0,z=-50} end return {x=1000,y=2000,z=3000} end
          tools.C.SetGuidance=function(id,offset) calls[#calls+1]='set:'..tostring(id)..':'..offset.x..'/'..offset.z;TARGET=id end
          tools.C.IsAutoPilotActive=function() return AP end
          tools.env.GetComponentData=function(c,key) if key=='destination' then return c..'_dest' end;if key=='macro' then return 'tempzone' end end
          tools.env.ConvertIDTo64Bit=function(c) return c end
          tools.env.IsComponentClass=function(c,class) return class=='sector' end
          tools.env.GetActiveGuidanceMissionComponent=function() return 'hidden' end
          X4LAN_UI_REPLAY_CORE.course_stock=function() return TARGET end
          rows=run({{0,'course_look'},{1,'guidance_pos','own',20000,30000,0},{2,'course_look'},{3,'guidance_pos','beyond:72d',6000,0,6000},
            {4,'guidance_pos','sector:sec',1,2,3},{5,'guidance_pos','aa',-3000,0,0},{6,'guidance_pos','at:bb',-4000,0,3000},{7,'course_look'}},8)
          X4LAN_UI_REPLAY_CORE.course_stock=nil''')
        self.assertEqual(values(g.PLOTS), ['sector5:20100/30000/-50', 'sector9:7000/2000/9000', 'idsec:1/2/3', 'sector5:-2000/2000/3000'])
        rows = values(g.rows)
        self.assertEqual(rows[0], '0 course_look true guidance=none autopilot=true')
        self.assertEqual(rows[1], '1 guidance_pos true via=menu sector=sector5 at=20100/30000/-50')
        self.assertEqual(rows[2], '2 course_look true guidance=sector5 class=sector macro=tempzone distance=36055 autopilot=true')
        self.assertEqual(rows[3], '3 guidance_pos true via=menu sector=sector9 at=7000/2000/9000')
        self.assertEqual(rows[4], '4 guidance_pos true via=menu sector=idsec at=1/2/3')
        self.assertEqual(rows[6], '6 guidance_pos true via=near sector=sector5 off=bb')
        self.assertEqual(values(g.calls), ['set:idbb:-4000/3000'])
        self.assertEqual(rows[7], '7 course_look true guidance=idbb class=sector macro=tempzone distance=7086 autopilot=true')
        # Without the interact menu: the same two calls the stock function makes (GetZoneAt, then SetGuidance on its answer)
        lua.execute('''tools.menu=function() return nil end
          tools.C.GetZoneAt=function(sector,offset) calls[#calls+1]='zoneat:'..tostring(sector)..':'..offset.x;return 'zone1' end
          calls={};rows=run({{0,'guidance_pos','own',1,2,3}},1)''')
        self.assertEqual(values(g.rows), ['0 guidance_pos true via=calls sector=sector5 at=101/2/-47'])
        self.assertEqual(values(g.calls), ['zoneat:sector5:101', 'set:zone1:101/-47'])

    def test_modes_keys_fly_a_course_in_the_pressers_own_sector(self):
        # The suite moves a player to a sector with no known route back to the starting stations.
        # Exercise the real plot/read/key chain with each mock ship in a different sector.
        parser = argparse.ArgumentParser()
        action_tests.Modes.options(parser)
        args = parser.parse_args(['--hold', '10'])
        for k, station in ((2, '0000000000044472'), (8, '000000000003c032'), (1, action_tests.Trade.SELL), (4, None)):
            with self.subTest(slot=k):
                steps = action_tests.Modes.chain(k, args)
                steps = steps[next(i for i, s in enumerate(steps) if s[0] == 'plot'):]
                lua, g = self.client()
                g.tools.own_slot = k
                g.station = station
                lua.execute('''
                  local ship,sector=100+tools.own_slot,200+tools.own_slot
                  local destination=station and 300+tools.own_slot or sector
                  local target,ap=nil,false
                  ConvertStringTo64Bit=function(s) return s end
                  tools.C.GetPlayerOccupiedShipID=function() return ship end
                  tools.C.GetContextByClass=function(id) assert(id==ship or id==destination);return sector end
                  tools.C.GetObjectPositionInSector=function(id)
                    assert(id==ship or id==destination)
                    return {x=id==ship and ship or ship+45000,y=42,z=-10}
                  end
                  tools.menu=function() return nil end
                  tools.C.GetZoneAt=function(id) assert(id==sector);return sector end
                  tools.saved_id=function(id) return id==station and destination or 999 end
                  tools.C.SetGuidance=function(id,offset)
                    if station then assert(offset.x==0 and offset.y==0 and offset.z==0) end
                    target=id
                  end
                  tools.C.EndGuidance=function() target=nil end
                  local stale=true
                  tools.env.GetActiveGuidanceMissionComponent=function()
                    if stale then stale=false;return 998 end
                    return target
                  end
                  tools.env.IsComponentClass=function(id,class) return id==sector and class=='sector' end
                  tools.env.GetComponentData=function(_,key) return key=='idcode' and 'ABC-123' or 'sector_macro' end
                  tools.dock_state=function(id) return {distance=id==station and 45000 or nil} end
                  tools.C.IsAutoPilotActive=function() return ap end
                  tools.C.IsFlightAssistActive=function() return true end
                  tools.env.GetPlayerActivity=function() return 'none' end
                  gate.pilot_stock_local=function(kind,id,value)
                    assert(kind=='action' and id==0xb3 and value==0)
                    calls[#calls+1]=target
                    ap=target==destination and not ap
                    return 1
                  end''')
                lua.execute('rows=run(%s,800)' % rig.lua([(0, 'chain', 800, steps)]))
                rows = '\n'.join(values(g.rows))
                self.assertIn('chain_end ok=true', rows)
                self.assertEqual(values(g.calls), [(300 if station else 200) + k] * 2)
                self.assertRegex(rows, r'step=plotted .* guidance=%d .* distance=%d autopilot=false' %
                                 ((300 if station else 200) + k, 45000 if station else 36055))
                self.assertRegex(rows, r'step=ap_on .* autopilot=true')
                self.assertRegex(rows, r'step=ap_held .* autopilot=true')
                self.assertRegex(rows, r'step=ap_off .* autopilot=false')

    def test_modes_all_eight_slots_have_time_to_fly_and_the_station_comparison_remains_available(self):
        parser = argparse.ArgumentParser()
        action_tests.Modes.options(parser)
        args = parser.parse_args(['--clients', '8'])
        with mock.patch.object(action_tests, 'PLAYERS', tuple(range(1, 9))):
            plans = action_tests.full_plan(action_tests.Modes, args)
            self.assertEqual(len(plans), 8)
            for plan in plans:
                start, _, limit, steps = next(e for e in plan if e[1] == 'chain')
                last = next(e[3] for e in plan if e[1] == 'every' and ('mode_look',) in e[4])
                self.assertLess(start + limit, last)
                self.assertIn(('plot', 'op', 'guidance_pos'), [s[:3] for s in steps])
        args = parser.parse_args(['--no-same-sector-course'])
        for k, station in ((1, action_tests.Trade.SELL), (2, action_tests.Trade.BUY)):
            self.assertIn(('plot', 'op', 'guidance_set', station), action_tests.Modes.chain(k, args))

    def test_the_course_pos_plan_flies_each_leg_player_2_first(self):
        a = SimpleNamespace(second=2400, legs='abcn', only=None, map_ticks=150)
        plans = action_tests.CoursePos.plan(a)
        self.assertEqual(len(plans), 2)
        starts = {k: next(e[0] for e in plans[k - 1] if e[1] == 'chain') for k in (1, 2)}
        self.assertEqual(starts, {1: 2460, 2: 60})
        steps = next(e[3] for e in plans[1] if e[1] == 'chain')
        names = [s[0] for s in steps]
        self.assertEqual(names[:13], ['before', 'plot_a', 'plotted_a', 'autopilot_a', 'flying_a', 'map_a', 'map_wait_a', 'map_seen_a',
                                      'map_close_a', 'arrived_a', 'after_a', 'stop_a', 'rest_a'])
        self.assertEqual(next(s for s in steps if s[0] == 'map_wait_a'), ('map_wait_a', 'wait', 150))
        self.assertEqual([s for s in steps if s[0].startswith('plot_')],
                         [('plot_a', 'op', 'guidance_pos', 'own', -20000, 30000, 0), ('plot_b', 'op', 'guidance_pos', action_tests.Trade.BUY, -3000, 0, 0),
                          ('plot_c', 'op', 'guidance_pos', 'beyond:000000000000072d', -6000, 30000, -6000),
                          ('plot_n', 'op', 'guidance_pos', 'at:' + action_tests.Trade.SELL, 4000, 0, 3000)])
        self.assertEqual(next(s for s in steps if s[0] == 'arrived_c')[4], 9000)
        # leg e: deep open space off the player's own ship; the default legs leave out c (an unknown sector: no autopilot)
        a = SimpleNamespace(second=2400, legs='e', only=None, map_ticks=0)
        plans = action_tests.CoursePos.plan(a)
        self.assertEqual([s for e in plans[0] if e[1] == 'chain' for s in e[3] if s[0] == 'plot_e'],
                         [('plot_e', 'op', 'guidance_pos', 'own', -50000, -40000, 60000)])
        self.assertEqual([s for e in plans[1] if e[1] == 'chain' for s in e[3] if s[0] == 'plot_e'],
                         [('plot_e', 'op', 'guidance_pos', 'own', 50000, -40000, -60000)])
        parser = argparse.ArgumentParser()
        action_tests.CoursePos.options(parser)
        self.assertEqual(parser.parse_args([]).legs, 'aebn')
        # one leg, in the order given; one player only
        a = SimpleNamespace(second=2400, legs='na', only=2, map_ticks=0)
        plans = action_tests.CoursePos.plan(a)
        self.assertEqual(plans[0], [])
        steps = next(e[3] for e in plans[1] if e[1] == 'chain')
        self.assertEqual([s[0] for s in steps if s[0].startswith('plot_')], ['plot_n', 'plot_a'])
        self.assertFalse([s for s in steps if s[0].startswith('map_')])   # --map-ticks 0: the map never opened
        # the census every 300 ticks with its records; created objects and runtime ID rows
        self.assertIn('native_gate_world_hash_stride=300', action_tests.CoursePos.sets)
        self.assertIn('native_gate_world_record=16', action_tests.CoursePos.sets)

    def test_the_ai_dock_option_swaps_every_chains_dock_station_step(self):
        plan = [[(30, 'dock_kit', 1), (60, 'chain', 100, [('dock', 'until', '^docked', 'dock_station', 'aa', 9000, False, False, True, 0),
                                                          ('rest', 'wait', 3), ('dock2', 'until', '^docked', 'dock_station', 'bb')])]]
        self.assertEqual(action_tests.ai_docks(plan), [[(30, 'dock_kit', 1), (60, 'chain', 100, [
            ('dock', 'until', '^docked', 'ai_dock_station', 'aa', 9000), ('rest', 'wait', 3), ('dock2', 'until', '^docked', 'ai_dock_station', 'bb', 3000)])]])
        import contextlib
        import io
        before = len(action_tests.PLAYERS)
        try:
            for name in action_tests.SCENARIOS:
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    action_tests.main(['plan', name, '--ai-dock'])    # sets the players to the scenario's --clients default
                self.assertNotRegex(out.getvalue(), r"'dock_station'", name)
        finally:
            action_tests.set_players(before)     # highway_laps plans 3 clients by default: not into the tests after this one

    def test_a_point_of_one_frame_is_mapped_into_a_rotated_frame(self):
        lua, g = self.client()
        lua.execute('''
          local function rot(v)    -- a rotation: 30 degrees about y, then 50 about x
            local c1,s1,c2,s2=math.cos(math.rad(30)),math.sin(math.rad(30)),math.cos(math.rad(50)),math.sin(math.rad(50))
            local x,y,z=v[1]*c1+v[3]*s1,v[2],-v[1]*s1+v[3]*c1
            return {x,y*c2-z*s2,y*s2+z*c2}
          end
          local a,b,v={17,-212,-224},{-127,-209,2822},{300,-40,-600}
          local out=X4LAN_UI_REPLAY_CORE.frame_map(a,b,rot(a),rot(b),v)
          local want=rot(v)
          MAPPED_ERROR=math.sqrt((out[1]-want[1])^2+(out[2]-want[2])^2+(out[3]-want[3])^2)
        ''')
        self.assertLess(lua.eval('MAPPED_ERROR'), 1e-6)

    def test_a_stalled_approach_near_the_dock_hops_over_by_the_flight_keys(self):
        lua, g = self.client()
        # the dock's frame is the ship's (no rotation); a ship with inertia, stepped once a tick (dock_state is read
        # first in every step): a held strafe key adds 2 m/s a tick, without one the speed falls by a tenth; the
        # forward speed follows the throttle (key ticks counted, 1 m/s each); the approach docks the ship once it has
        # hopped to the dock's far side
        world = '''DS={docked=false};POS={-17,212,224};VEL={0,0,0};HELD={};APS=0;THROTTLE=0
          gate.pilot_stock_inject=function(kind,id,on) HELD[id]=on;calls[#calls+1]='key:'..id..'='..on end
          tools.dock_state=function()
            if HELD[13]==1 then THROTTLE=THROTTLE+1 end;if HELD[14]==1 then THROTTLE=THROTTLE-1 end
            local acc={((HELD[7]==1) and 2 or 0)-((HELD[6]==1) and 2 or 0),((HELD[8]==1) and 2 or 0)-((HELD[9]==1) and 2 or 0)}
            for k=1,2 do if acc[k]~=0 then VEL[k]=VEL[k]+acc[k] else VEL[k]=VEL[k]*0.9 end end
            VEL[3]=VEL[3]+(THROTTLE-VEL[3])*0.2
            for k=1,3 do POS[k]=POS[k]+VEL[k]/30 end
            return {docked=DS.docked,distance=2800}
          end
          tools.C.RequestDockAt=function() return true end
          tools.assigned_dock=function() return 'dock1' end
          tools.dock_gap=function() return 300 end
          tools.dock_rel=function() return string.format('%.0f/%.0f/%.0f centre=0/0/3000',POS[1],POS[2],POS[3]) end
          tools.dock_frames=function()
            local p,c={POS[1],POS[2],POS[3]},{0,0,3000}
            return p,c,{-p[1],-p[2],-p[3]},{c[1]-p[1],c[2]-p[2],c[3]-p[3]}
          end
          tools.env.StopAutoPilot=function() calls[#calls+1]='stop' end
          tools.env.StartAutoPilot=function(x) calls[#calls+1]='autopilot:'..tostring(x);APS=APS+1;if POS[3]<0 then DS.docked=true end end
          '''
        lua.execute(world + "rows=run({{0,'dock_station','aa',5000}},5000)")
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'\n\d+ dock_station true hop n=1 check=none dock_seen=17/-212/-224 points=2 to=0/500/-150 dock_gap=300')
        self.assertRegex(text, r'dock_station true hop_point n=1 point=2 ')
        self.assertRegex(text, r'dock_station true hop_end n=1 ')
        self.assertRegex(text, r'dock_station true docked after=\d+ asked=1')
        self.assertNotIn('detour', text)
        self.assertNotIn('hop_stop', text)
        # it arrived without swinging past: never more than 60 m beyond the climb's height
        heights = [float(m.group(1)) for m in re.finditer(r'rel=[-\d]+/(-?\d+)/', text)]
        self.assertTrue(all(h < 560 for h in heights), heights)
        calls = values(g.calls)
        self.assertIn('stop', calls)
        self.assertLess(calls.index('stop'), calls.index('key:8=1'))                 # up first
        self.assertEqual(lua.eval('THROTTLE'), 0)                                     # the throttle back at zero
        self.assertTrue(all(lua.eval('HELD[%d]' % k) in (0, None) for k in (6, 7, 8, 9, 13, 14)))
        # a route given with the op: its points, 'here' the ship's own value; the last one reached within 12 m, then
        # three seconds, then the dock key (here it docks the ship), no approach autopilot after the route
        route = "{{'here',400,'here'},{-50,400,-60}}"
        lua.execute('calls={}\n' + world + "tools.C.QuickDock=function() calls[#calls+1]='quickdock';DS.docked=true;return true end\n"
                    "rows=run({{0,'dock_station','aa',5000,false,false,true,%s}},5000)" % route)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'hop n=1 check=none dock_seen=17/-212/-224 points=2 to=-50/400/-60 ')
        end = re.search(r'\n(\d+) dock_station true hop_end n=1 .*rel=(-?\d+)/(-?\d+)/(-?\d+)', text)
        self.assertLessEqual(abs(int(end.group(2)) + 50) + abs(int(end.group(3)) - 400) + abs(int(end.group(4)) + 60), 21, end.group(0))
        self.assertRegex(text, r'\n\d+ dock_station true quickdock=true dock=dock1 ')
        self.assertRegex(text, r'dock_station true docked after=\d+ asked=1')
        calls = values(g.calls)
        self.assertEqual(calls[calls.index('quickdock'):].count('autopilot:dock1'), 0)
        # ...and when the dock key does not dock it: the approach as before, and no second hop on a route
        lua.execute('calls={}\n' + world + "tools.C.QuickDock=function() calls[#calls+1]='quickdock';return false end\n"
                    "rows=run({{0,'dock_station','aa',5000,false,false,true,%s}},5000)" % route)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'\n\d+ dock_station true settle_end dock=dock1 ')
        self.assertEqual(text.count(' hop n='), 1)
        # no hop: the approach as before
        lua.execute('calls={}\n' + world + "rows=run({{0,'dock_station','aa',1300,false,false,true,0}},1300)")
        text = '\n'.join(values(g.rows))
        self.assertNotIn(' hop', text)
        self.assertIn('1300 dock_station true limit stage=granted distance=2800 asked=1 dock_gap=300', text)

    def test_a_route_from_x4s_landing_pose_waits_for_it_and_holds_where_it_ends(self):
        # dock_station's route of points from where X4's landing check wants the ship ({'approach',dx,dy,dz}: the MD
        # answer of the op dock_approach, tools.dock_approach[own slot]); hold=true: no dock key, no approach after it
        lua, g = self.client()
        world = '''DS={docked=false};POS={64,43,-271};VEL={0,0,0};HELD={};THROTTLE=0
          gate.pilot_stock_inject=function(kind,id,on) HELD[id]=on end
          tools.dock_state=function()
            if HELD[13]==1 then THROTTLE=THROTTLE+1 end;if HELD[14]==1 then THROTTLE=THROTTLE-1 end
            local acc={((HELD[7]==1) and 2 or 0)-((HELD[6]==1) and 2 or 0),((HELD[8]==1) and 2 or 0)-((HELD[9]==1) and 2 or 0)}
            for k=1,2 do if acc[k]~=0 then VEL[k]=VEL[k]+acc[k] else VEL[k]=VEL[k]*0.9 end end
            VEL[3]=VEL[3]+(THROTTLE-VEL[3])*0.2
            for k=1,3 do POS[k]=POS[k]+VEL[k]/30 end
            return {docked=DS.docked,distance=550}
          end
          tools.C.RequestDockAt=function() return true end
          tools.C.QuickDock=function() calls[#calls+1]='quickdock';return true end
          tools.assigned_dock=function() return 'dock1' end
          tools.dock_gap=function() return 280 end
          tools.dock_rel=function() return string.format('%.0f/%.0f/%.0f centre=393/-73/188',POS[1],POS[2],POS[3]) end
          tools.dock_frames=function()
            local p,c={POS[1],POS[2],POS[3]},{393,-73,188}
            return p,c,{-p[1],-p[2],-p[3]},{c[1]-p[1],c[2]-p[2],c[3]-p[3]}
          end
          tools.env.StopAutoPilot=function() calls[#calls+1]='stop' end
          tools.env.StartAutoPilot=function(x) calls[#calls+1]='autopilot:'..tostring(x) end
          tools.dock_approach={}
          '''
        route = "{{'approach',0,30,-200},{'approach',0,0,0},hold=true}"
        # not known yet: the approach goes on and the hop waits
        lua.execute(world + "rows=run({{0,'dock_station','aa',1900,false,false,false,%s}},1900)" % route)
        text = '\n'.join(values(g.rows))
        self.assertIn('dock_station true hop_wait why=no_approach dock_gap=280', text)
        self.assertNotIn(' hop n=', text)
        # known (slot 2's own answer): the route to 34 m over the pad, then the ship stays; no dock key, no approach
        lua.execute('calls={}\n' + world + "tools.dock_approach[2]={pos={4,34,2},rot={0,0,0},here={64,43,-271}}\n"
                    "rows=run({{0,'dock_station','aa',5000,false,false,false,%s}},5000)" % route)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'hop n=1 check=none dock_seen=-64/-43/271 points=2 to=4/34/2 ')
        self.assertRegex(text, r'\n\d+ dock_station true hold dock_gap=280 rel=')
        self.assertRegex(text, r'dock_station true stage=hold after=60 ')
        end = re.search(r'\n(\d+) dock_station true hop_end n=1 .*rel=(-?\d+)/(-?\d+)/(-?\d+)', text)
        self.assertLessEqual(abs(int(end.group(2)) - 4) + abs(int(end.group(3)) - 34) + abs(int(end.group(4)) - 2), 21, end.group(0))
        calls = values(g.calls)
        self.assertNotIn('quickdock', calls)
        self.assertEqual(calls[calls.index('stop'):].count('autopilot:dock1'), 0)
        self.assertEqual(lua.eval('THROTTLE'), 0)
        # {hold=true,after=N} without points: from step N the autopilot is stopped once and never started again
        lua.execute('calls={}\n' + world + "rows=run({{0,'dock_station','aa',3000,false,false,false,{hold=true,after=1500}}},3000)")
        text = '\n'.join(values(g.rows))
        self.assertIn('1500 dock_station true hold after=1500 dock_gap=280', text)
        self.assertNotIn(' hop', text)
        calls = values(g.calls)
        self.assertEqual(calls.count('stop'), 1)
        self.assertEqual(calls[calls.index('stop'):].count('autopilot:dock1'), 0)
        self.assertIn('3000 dock_station true limit stage=hold', text)

    def test_the_landing_pose_and_the_warp_to_the_dock_are_canonical_ui_events_for_any_slot(self):
        # dock_approach / dock_warp (MD DockApproach / DockWarp): test fixtures in every client's plan, for slot 2, 3 or 8
        lua, g = self.client()
        lua.execute('''tools.env.AddUITriggeredEvent=function(screen,control,v)
            calls[#calls+1]=screen..':'..control..':'..tostring(v.ship)..':'..tostring(v.slot)..':'..tostring(v.up)..':'..tostring(v.ahead) end
          by=X4LAN_UI_REPLAY_CORE.script({{0,'dock_approach',2},{1,'dock_warp',3},{2,'dock_warp',8,20,-10}},0,tools)
          CANON={}
          for t=0,2 do for _,e in ipairs(by[t]) do CANON[#CANON+1]=tostring(e.canonical);e.call() end end''')
        self.assertEqual(values(g.calls), ['X4LAN_UiReplay:DockApproach:ship2:2:nil:nil', 'X4LAN_UiReplay:DockWarp:ship3:3:30:0',
                                           'X4LAN_UiReplay:DockWarp:ship8:8:20:-10'])
        self.assertEqual(values(g.CANON), ['true', 'true', 'true'])
        md = (ROOT/'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        for cue, row in (('DockApproach', 'UI_REPLAY_DOCK_APPROACH'), ('DockWarp', 'UI_REPLAY_DOCK_WARP')):
            self.assertIn('<cue name="%s" instantiate="true">' % cue, md)
            self.assertIn("control=\"'%s'\"" % cue, md)
            self.assertIn(row, md)
        self.assertIn('<get_docking_approach_pos dock="$Dock" ship="$Ship" position="$Pos" rotation="$Rot"/>', md)
        self.assertIn("<raise_lua_event name=\"'X4LAN_UiReplay.DockApproach'\"", md)

    # A world for the highway legs: a route of three sectors; the autopilot to an object (StartAutoPilot) flies the ship
    # towards that object's sector while the player sits: 40 ticks, the sector's highway 60 ticks (STUCK: for ever), 40
    # more and the jump on; in the object's sector the autopilot ends 20 ticks after. StopAutoPilot stops it, the stop key
    # stops the ship, the steering states turn it, GET_UP stands the player up (on foot it does nothing), the seat's look
    # (the bot's suit_seat_look, here a stand-in that clicks at its fifth step) sits it down. Hops: H2 and B2 are in the
    # second sector, H3 in the third, B1 in the first.
    LEGS_WORLD = r'''
      ROUTE={'cluster_14_sector001_macro','cluster_29_sector001_macro','cluster_10_sector001_macro'}
      POS,GOAL,P,AP,SEATED,HW,YAW,SPEED,STEER,STUCK,KEYS,courses=1,1,0,false,true,false,0.5,300,false,false,{},{}
      gate.pilot_stock_local=function(kind,id,v) KEYS[#KEYS+1]='local:'..kind..':'..id;return 1 end
      -- PULLS: that many stop keys (a check's tick 12) start a highway's pull of PULL_TICKS ticks (the ship in a highway, the
      -- nose turning by itself: hwseat2, 5 Dec, check 2); NOSTEER: the steering states reach the bank, the nose stays
      PULLS,PULL_TICKS,PULLN,NOSTEER=0,40,nil,false
      gate.pilot_stock_inject=function(kind,id,v) KEYS[#KEYS+1]=kind..':'..id..':'..v
        if kind=='state' then STEER=(v==1) elseif id==0x7b then SPEED=0;if PULLS>0 then PULLS,PULLN=PULLS-1,PULL_TICKS end
        elseif id==0x115 then SEATED=false end;return 1 end
      gate.pilot_input_bank=function() return string.format('flight=1 ap=%d keys=%s ramp=0.000/0.000/0.000 rot=%s lock=0/0 scope=pres:2',
        AP and 1 or 0,STEER and '01000100' or '00000000',STEER and '0.200/-0.100/0.000' or '0.000/0.000/0.000') end
      X4LAN_MISSION_BOT=X4LAN_MISSION_BOT or {}
      -- the interact menu's seat action (K.seat_menu): MENU 'seat' sits the player down, 'npc' only at the second
      -- action (an NPC pilot in the chair leaves at the first), 'never' never, 'none' finds no seat (the look then)
      MENU,MENU_CALLS='seat',0
      X4LAN_MISSION_BOT.ship_seat=function(ctx,ship)
        if MENU=='none' then return nil end
        return {slot=1,id=2,connection='con_seat',position='pilot',type='sit',possible=true}
      end
      tools.C.PerformCompSlotPlayerAction=function(slot,id)
        MENU_CALLS=MENU_CALLS+1;KEYS[#KEYS+1]='menu:'..MENU_CALLS
        if MENU=='seat' or (MENU=='npc' and MENU_CALLS%2==0) then SEATED=true end
        return true
      end
      X4LAN_MISSION_BOT.suit_seat_look=function(ctx,ship,passed)
        KEYS[#KEYS+1]='look:'..ship
        local look={done=false}
        function look.step(n)
          if n>=5 and not SEATED then look.done,look.result,look.how,look.seat=true,'clicked','local',{connection='con_seat'};SEATED=true
            return 'suit_seat clicked how=local' end
        end
        function look.release() end
        return look
      end
      tools.C.GetPlayerID=function() return 1 end
      tools.C.GetContextByClass=function() return 77 end
      SECT={luaH2=2,luaH3=3,luaB2=2,luaB1=1}
      -- THROUGH: X4's autopilot to a gate flies through it and ends beyond (FAR: the sector on its other side), where the
      -- ship drifts into a highway without the autopilot (5 Dec, plain X4 too); OFFRIDE: the autopilot drops in a ride
      -- (at its tenth tick) and the ship rides on without it. A drift's highway goes when the autopilot is on again.
      -- THROUGH_ON: after the jump through the gate X4's old autopilot stays on that long (live 5 Dec: past the next hop's
      -- 600 ticks) before it ends and the ship drifts; a new StartAutoPilot takes the ship over at once.
      THROUGH,OFFRIDE,DRIFT,TARGET,BEYOND,THROUGH_ON=false,false,false,nil,nil,900
      FAR={luaH2=3,luaH3=2,luaB2=1,luaB1=2}
      tools.env.StartAutoPilot=function(x) KEYS[#KEYS+1]='ap:'..tostring(x);if SECT[x] then AP,GOAL,TARGET,BEYOND=true,SECT[x],x,nil end end
      tools.env.StopAutoPilot=function() KEYS[#KEYS+1]='ap_stop';AP=false end
      gate.highway_players_status=function() return 'installed=1 recorded=5 released=0 stale=3 live=1 entries=2/16 table_full=0 why=- check=ok' end
      tools.C.GetPlayerOccupiedShipID=function() return SEATED and 77 or 0 end
      tools.C.IsAutoPilotActive=function() return AP end
      tools.C.CanPlayerStandUp=function() return not HW end
      tools.C.GetUp=function() return false end
      tools.C.GetObjectPositionInSector=function() return {yaw=YAW,pitch=0.1} end
      tools.env.ConvertStringToLuaID=function(s) return 'ship'..s end
      tools.env.GetContextByClass=function(x,class) if class=='sector' then return SECT[x] and 'sec'..SECT[x] or 'sector' end
        return HW and 'highway' or nil end
      tools.env.GetComponentData=function(x,key) if key=='speed' then return SPEED end
        if x=='sector' then return ROUTE[POS] end;local n=tostring(x):match('^sec(%d)$');if n then return ROUTE[tonumber(n)] end
        return 'highway01_cluster_macro' end
      tools.env.GetPlayerSpeed=function() return 0.5,0.5,HW and 4200 or SPEED end
      function world()
        if PULLN then PULLN=PULLN-1;HW=PULLN>0;YAW=YAW+0.01;if PULLN<=0 then PULLN=nil end;return end
        if STEER and not NOSTEER then YAW=YAW+0.02 end
        if BEYOND then BEYOND=BEYOND-1;if BEYOND<=0 then BEYOND,AP,DRIFT=nil,false,true end;return end
        if DRIFT then if AP then DRIFT,HW=false,false else HW=true end end
        if not (AP and SEATED) then return end
        if POS==GOAL then P=P+1;if P>=20 then if THROUGH then POS,BEYOND,P=FAR[TARGET],THROUGH_ON,0 else AP,P=false,0 end end;return end
        if OFFRIDE and P==49 then AP,DRIFT,OFFRIDE=false,true,false;return end
        P=P+1;SPEED=300
        HW=P>=40 and (P<100 or STUCK)
        if HW then SPEED=4000 end
        if P>=140 and not HW then POS,P=POS+(GOAL>POS and 1 or -1),0 end
      end
      function drive(plan,ticks)
        local by=X4LAN_UI_REPLAY_CORE.script(plan,0,tools)
        local rows={}
        for t=0,ticks do
          world()
          for _,e in ipairs(by[t] or {}) do
            local ok,result=pcall(e.call)
            if not (e.quiet and ok and result==nil) then rows[#rows+1]=t..' '..tostring(e.op)..' '..tostring(ok)..' '..tostring(result) end
          end
        end
        return rows
      end
    '''

    def test_the_highway_legs_ride_check_the_controls_after_each_exit_and_turn_at_each_end(self):
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''rows=drive({{5,'chain',6000,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},
          {'B2','B1'},2,5000}}}},6000)''')
        text = '\n'.join(values(g.rows))
        self.assertIn('step=legs n=1 at=1 ok=true leg n=1 hops=2; hop n=1 h=1 to=H2 dest=cluster_29_sector001_macro', text)
        self.assertIn('hop n=1 h=2 to=H3 dest=cluster_10_sector001_macro', text)
        # a ride in every sector on the way, each to an exit, the HUD's number in it and the table's status at the exit
        self.assertEqual(len(re.findall(r'ok=true ride n=\d+ leg=\d highway=highway01_cluster_macro', text)), 4, text)
        self.assertRegex(text, r'exit n=1 leg=1 rode=\d+ hud=4200/4200 speed=4000 bad=0 hwp=1/2/0/3/5')
        # the last exit of a leg: X4's autopilot back on and at its end before the check's last reading (it counts)
        self.assertIn('check n=2 turn=0.600 drift=0.000 speed=0/0 can_stand=1 stood=1 sat=1 ap=1 seat=performed ok=true', text)
        # after each exit: the stick turned the nose (30 ticks at 0.02), stood up, sat down by the interact menu's seat
        # action, the autopilot on again
        checks = re.findall(r'check n=(\d) turn=(\S+) drift=(\S+) speed=(\S+) can_stand=1 stood=1 sat=1 ap=1 seat=performed ok=true', text)
        self.assertEqual([c[0] for c in checks], ['1', '2', '3', '4'], text)
        self.assertTrue(all(abs(float(c[1]) - 0.6) < 0.05 and float(c[2]) == 0 for c in checks), checks)
        self.assertTrue(all(c[3].split('/')[1] == '0' for c in checks), checks)          # the stop key stopped the ship
        self.assertIn('arrived n=1 rides=2 sector=cluster_10_sector001_macro; leg n=2 hops=2; hop n=2 h=1 to=B2 dest=cluster_29_sector001_macro', text)
        self.assertRegex(text, r'legs_end ok=true legs=2/2 rides=4 exits=4 checks=4/4 hwp=1/2/0/3/5')
        starts = [x for x in values(g.KEYS) if x.startswith('ap:')]
        self.assertEqual(list(dict.fromkeys(starts)), ['ap:luaH2', 'ap:luaH3', 'ap:luaB2', 'ap:luaB1'])   # the hops in order
        self.assertEqual(values(g.KEYS).count('ap_stop'), 4)        # the autopilot stopped after each exit
        keys = values(g.KEYS)
        self.assertEqual(keys.count('action:277:0'), 4)            # GET_UP: up after each of the four exits
        self.assertEqual([k for k in keys if k.startswith('menu:')], ['menu:1', 'menu:2', 'menu:3', 'menu:4'])   # down by the menu
        self.assertEqual(keys.count('look:77'), 0)                 # (the look: only when the menu finds no seat)
        self.assertEqual(keys.count('state:4:1'), 4)
        # ...and the report's reader takes the rows apart
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp)/'c.log'
            log.write_text('\n'.join('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%s op=%s ok=%s result=%s scope=1' % tuple(r.split(' ', 3)) for r in values(g.rows)))
            r = action_tests.HighwayLaps.rows(action_tests.parse(log))
        self.assertEqual((len(r['ride']), len(r['exit']), len(r['check']), len(r['arrived']), len(r['leg'])), (4, 4, 4, 1, 2))
        self.assertEqual(r['end'][1]['legs'], '2/2')

    def test_a_highway_hop_ends_when_the_autopilot_flies_through_its_gate(self):
        # X4's autopilot to a gate flies through it and the ship drifts into a highway beyond without the autopilot (the
        # 'stuck ride=2' of 5 Dec): the hop ends at the sector change, the next hop's autopilot has the ship before any
        # drift's ride, and the legs end in time; a ride whose autopilot drops gets its key again and ends in an exit
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''THROUGH=true
          rows=drive({{5,'chain',6000,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},{'B2','B1'},2,5000}}}},6000)''')
        text = '\n'.join(values(g.rows))
        self.assertNotIn('stuck', text)
        self.assertRegex(text, r'legs_end ok=true legs=2/2 rides=1 exits=1 checks=1/1 hwp=')
        self.assertIn('arrived n=1 rides=1 sector=cluster_29_sector001_macro; leg n=2 hops=2; hop n=2 h=1 to=B2', text)
        starts = [x for x in values(g.KEYS) if x.startswith('ap:')]
        self.assertEqual(list(dict.fromkeys(starts)), ['ap:luaH2', 'ap:luaH3', 'ap:luaB2', 'ap:luaB1'])
        lua.execute('''KEYS={};POS,GOAL,P,AP,SEATED,HW,DRIFT,THROUGH,OFFRIDE=1,1,0,false,true,false,false,false,true
          rows=drive({{5,'chain',6000,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},{'B2','B1'},2,5000}}}},6000)''')
        text = '\n'.join(values(g.rows))
        self.assertIn('ap_again n=1 h=1 k=1 ride=1', text)
        self.assertRegex(text, r'legs_end ok=true legs=2/2 rides=4 exits=4 checks=4/4 hwp=')

    def test_the_highway_legs_sit_down_by_the_menu_again_then_by_the_look(self):
        # an NPC pilot in the chair: the menu's seat action twice; no seat by the menu: the seat's look and click; no
        # way at all: the legs end at the sit-down with the ways tried, and the report reads it as the sit-down
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        legs = '''rows=drive({{5,'chain',1300,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},{'B2','B1'},2,1200}}}},1300)'''
        lua.execute("MENU='npc';" + legs)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'check n=1 \S+ \S+ \S+ can_stand=1 stood=1 sat=1 ap=1 seat=performed\+performed ok=true')
        self.assertEqual([k for k in values(g.KEYS) if k.startswith('menu:')][:2], ['menu:1', 'menu:2'])
        lua.execute("KEYS={};MENU='none';" + legs)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'check n=1 \S+ \S+ \S+ can_stand=1 stood=1 sat=1 ap=1 seat=none\+look ok=true')
        self.assertIn('look:77', values(g.KEYS))
        lua.execute('''KEYS={};MENU='never'
          X4LAN_MISSION_BOT.suit_seat_look=function() local l={done=false};function l.step(n) if n>=3 then l.done=true end end
            function l.release() end;return l end''' + ';' + legs)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'legs_end ok=false legs=0/2 rides=1 exits=1 checks=0/1 seat=performed\+performed why=sit_down hwp=')
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp)/'c.log'
            log.write_text('\n'.join('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%s op=%s ok=%s result=%s scope=1' % tuple(r.split(' ', 3)) for r in values(g.rows)))
            end = action_tests.HighwayLaps.rows(action_tests.parse(log))['end']
        self.assertEqual(end[2].split(' why=', 1)[1].split(' hwp=')[0], 'sit_down')   # the report's own reading
        self.assertEqual(end[1]['seat'], 'performed+performed')

    def test_a_check_is_taken_again_when_a_highway_pulls_the_ship_while_the_stick_is_measured(self):
        # hwseat2, 5 Dec, player 2's check 2: the ship in a highway during the stick's ticks, its nose turning by itself
        # (drift=0.365): not counted, the check again at once (the ship out by its end) or after that ride's exit
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        legs = '''rows=drive({{5,'chain',6000,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},{'B2','B1'},2,5000}}}},6000)'''
        lua.execute('PULLS=1;' + legs)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'redo n=1 hw=13 highway=highway01_cluster_macro turn=\S+ drift=0\.360 then=again')
        self.assertRegex(text, r'check n=1 turn=0\.600 drift=0\.000 \S+ can_stand=1 stood=1 sat=1 ap=1 seat=performed ok=true')
        self.assertRegex(text, r'legs_end ok=true legs=2/2 rides=4 exits=4 checks=4/4 hwp=')
        self.assertEqual(values(g.KEYS).count('action:277:0'), 5)   # up five times: the redone check stood up too
        lua.execute('KEYS={};POS,GOAL,P,AP,SEATED,HW,YAW=1,1,0,false,true,false,0.5;PULLS,PULL_TICKS=1,500;' + legs)
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'redo n=1 hw=13 highway=highway01_cluster_macro turn=\S+ drift=\S+ then=ride')
        self.assertRegex(text, r'ride n=2 leg=1 highway=highway01_cluster_macro')
        self.assertRegex(text, r'legs_end ok=true legs=2/2 rides=5 exits=5 checks=4/4 hwp=')
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp)/'c.log'
            log.write_text('\n'.join('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%s op=%s ok=%s result=%s scope=1' % tuple(r.split(' ', 3)) for r in values(g.rows)))
            r = action_tests.HighwayLaps.rows(action_tests.parse(log))
        self.assertEqual((len(r['exit']), len(r['check']), len(r['redo'])), (5, 4, 1))
        self.assertEqual(r['redo'][0][1]['then'], 'ride')           # the report's controls: 4 checks of 5 - 1 exits
        # a highway taken after the stick (the autopilot's own way on, after K.HWL_REDO_BEFORE) only shows in the row
        self.assertTrue(all(int(x[1].get('hw', '0')) > 100 for x in r['check'] if 'hw' in x[1]), r['check'])

    def test_the_check_traces_the_nose_and_the_flight_input_bank_tick_by_tick(self):
        # hwseat2, 5 Dec, player 2's check 6: its stick recorded at ticks 56..86, the nose still (turn=0.000). The trace
        # row tells what X4's flight control had: here the keys and the processed rotation, no autopilot, no lock
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''NOSTEER=true
          rows=drive({{5,'chain',1300,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},{'B2','B1'},2,1200}}}},1300)''')
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'check n=1 turn=0\.000 drift=0\.000 \S+ can_stand=1 stood=1 sat=1 ap=1 seat=performed ok=false')
        self.assertIn('trace n=1 k=12..100 scope=pres:2 s=12:0.5000/0.1000~f1.a0.k00000000.l00.t-~r0.000/0.000/0.000,'
                      '13:0.5000/0.1000,', text)
        self.assertIn(',55:0.5000/0.1000,56:0.5000/0.1000~f1.a0.k01000100.l00.t-~r0.200/-0.100/0.000,57:0.5000/0.1000,', text)
        self.assertIn(',86:0.5000/0.1000~f1.a0.k00000000.l00.t-~r0.000/0.000/0.000,', text)
        self.assertRegex(text, r'(?m),100:0\.5000/0\.1000$')             # the last sample ends the row
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp)/'c.log'
            log.write_text('\n'.join('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%s op=%s ok=%s result=%s scope=1' % tuple(r.split(' ', 3)) for r in values(g.rows)))
            r = action_tests.HighwayLaps.rows(action_tests.parse(log))
        self.assertEqual(len(r['trace']), len(r['check']))
        samples = action_tests.HighwayLaps.trace(r['trace'][0][2])
        self.assertEqual((samples[0][0], samples[-1][0], len(samples)), (12, 100, 89))
        self.assertEqual(samples[44][3], {'f': '1', 'a': '0', 'k': '01000100', 'l': '00', 't': '-'})   # tick 56
        self.assertEqual(action_tests.HighwayLaps.stick_summary(samples),
                         'keys 00000000/01000100 (held at ticks 56..85), flight 1, autopilot 0, locks 00, activity -, '
                         'processed yaw/pitch at most 0.200, the nose moved 0.000 rad')
        self.assertEqual(action_tests.HighwayLaps.stick_summary([]), 'no samples in ticks 55..100')

    def test_the_seat_look_sits_a_player_down_as_a_person_does_for_any_slot(self):
        # seat_look: the bot's look for the seat and its click, the same op for player 1 and players 2..8 (the get-up
        # key does nothing on foot); its end row is the chain step's answer
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''SEATED=false
          rows=drive({{5,'chain',300,{{'sit','until','^seat_look result=','seat_look',200},{'after','op','foot_where'}}}},300)''')
        text = '\n'.join(values(g.rows))
        self.assertIn('step=sit n=1 at=1 ok=true seat_look start ship=77', text)
        self.assertIn('step=sit n=1 at=6 ok=true seat_look result=clicked how=local seat=con_seat after=5 reads=none:0,other:0,not_seat:0,not_possible:0,seat:0 seen=- poses=- | suit_seat clicked how=local', text)
        self.assertIn('step=after n=2 ', text)
        self.assertIn('chain_end ok=true steps=2/2', text)
        self.assertEqual(lua.eval('SEATED'), True)
        self.assertNotIn('action:277:0', values(g.KEYS))
        # a look that never clicks ends at the op's ticks, its keys let go; no bot module: the op says so at once
        lua.execute('''X4LAN_MISSION_BOT.suit_seat_look=function() local l={done=false};function l.step() end
            function l.release() KEYS[#KEYS+1]='released' end;return l end
          rows=drive({{5,'chain',300,{{'sit','until','^seat_look result=','seat_look',50}}}},300)''')
        text = '\n'.join(values(g.rows))
        self.assertIn('seat_look result=limit how=nil seat=- after=50', text)
        self.assertIn('released', values(g.KEYS))
        lua.execute('''X4LAN_MISSION_BOT.suit_seat_look=nil
          rows=drive({{5,'seat_look',20}},30)''')
        self.assertIn('5 seat_look true seat_look result=none why=no_bot', values(g.rows))

    def test_the_highway_legs_end_at_their_time_with_the_rides_so_far(self):
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''rows=drive({{5,'chain',1300,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},
          {'B2','B1'},2,1200}}}},1300)''')
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'legs_end ok=true legs=0/2 rides=2 exits=2 checks=2/2 why=time hwp=')

    def test_a_hop_whose_autopilot_never_starts_ends_the_legs_and_names_it(self):
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''rows=drive({{5,'chain',1200,{{'legs','until','^legs_end','highway_legs',{'X9'},{'B1'},2,1100}}}},1200)''')
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'legs_end ok=false legs=0/2 rides=0 exits=0 checks=0/0 why=autopilot hop=1 to=X9 hwp=')
        self.assertEqual(values(g.KEYS).count('ap:luaX9'), 4)       # started again every 150 ticks, 600 at the most

    def test_the_op_s_end_in_a_ride_ends_the_legs_at_their_time(self):
        # hwseat3, 5 Dec: a ride that began before the deadline outlasted the op ('legs:never', no legs_end): the legs end
        # 30 ticks before the op does, the ride in progress not an exit
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''STUCK=true
          rows=drive({{5,'chain',1200,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},{'B2','B1'},2,1100}}}},1200)''')
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'legs_end ok=true legs=0/2 rides=1 exits=0 checks=0/0 why=time cut=ride hwp=')
        self.assertIn('chain_end ok=true steps=1/1', text)

    def test_a_highway_ride_that_never_ends_is_stuck(self):
        lua, g = self.client()
        lua.execute(self.LEGS_WORLD)
        lua.execute('''STUCK=true;X4LAN_UI_REPLAY_CORE.HWL_RIDE_MAX=300
          rows=drive({{5,'chain',3000,{{'legs','until','^legs_end','highway_legs',{'H2','H3'},
          {'B2','B1'},2,2500}}}},3000)''')
        text = '\n'.join(values(g.rows))
        self.assertRegex(text, r'legs_end ok=false legs=0/2 rides=1 exits=0 checks=0/0 why=stuck ride=1 rode=301 '
                               r'highway=highway01_cluster_macro sector=cluster_14_sector001_macro hwp=')
        self.assertIn('chain_end ok=true steps=1/1', text)
        lua.execute('X4LAN_UI_REPLAY_CORE.HWL_RIDE_MAX=3600')

    def test_a_step_that_never_answers_ends_the_chain_and_says_which(self):
        lua, g = self.client()
        lua.execute('''rows=run({{0,'chain',100,{{'a','op','cargo','ore'},{'never','poll','^amount=5 ',2,10,'cargo','ore'},{'b','op','cargo'}}}},120)''')
        rows = values(g.rows)
        self.assertTrue(rows[-1].endswith('chain_end ok=false steps=1/3 why=never:never'), rows[-1])
        self.assertFalse(any('step=b ' in r for r in rows))
        # ...unless the step is a `try`: then the miss is a row and the chain goes on
        lua.execute('''rows=run({{0,'chain',100,{{'never','try','^amount=5 ',2,10,'cargo','ore'},{'b','op','cargo'}}}},120)''')
        text = '\n'.join(values(g.rows))
        self.assertIn('step=never n=1 at=11 ok=true gave_up', text)
        self.assertIn('step=b n=2 ', text)
        self.assertTrue(values(g.rows)[-1].endswith('chain_end ok=true steps=2/2'), values(g.rows)[-1])
        lua.execute('''rows=run({{0,'chain',6,{{'long','wait',50},{'b','op','cargo'}}}},120)''')
        self.assertTrue(values(g.rows)[-1].endswith('chain_end ok=false steps=0/2 why=long:limit'), values(g.rows)[-1])
        lua.execute('''tools.env.GetComponentData=function() error('boom') end
          rows=run({{0,'chain',20,{{'bad','op','cargo'},{'b','op','cargo'}}}},30)''')
        self.assertIn('step=bad n=1 at=1 ok=false', values(g.rows)[-1])
        self.assertTrue(values(g.rows)[-1].endswith('chain_end ok=false steps=0/2 why=bad:error'), values(g.rows)[-1])

    def test_menus_shown_names_the_menus_on_this_screen(self):
        lua, g = self.client()
        lua.execute('''tools.env.Menus={{name='MapMenu',shown=false},{name='OptionsMenu',shown=true},{name='DockedMenu',shown=true},'x'}
          rows=run({{0,'menus_shown'}},1);tools.env.Menus={};more=run({{0,'menus_shown'}},1)''')
        self.assertEqual(values(g.rows), ['0 menus_shown true shown=OptionsMenu,DockedMenu '])
        self.assertEqual(values(g.more), ['0 menus_shown true shown=none '])

    def test_convmenu_presses_escape_twice_then_opens_the_map_and_checks_the_conversation(self):
        import argparse
        s = argparse.ArgumentParser()
        action_tests.ConvMenu.options(s)
        a = s.parse_args([])
        chain = action_tests.ConvMenu.chain(2, a)
        names = [step[0] for step in chain]
        self.assertIn(('esc', 'op', 'menu_call', 'TopLevelMenu', 'onCloseElement', 'back', 2), chain)
        self.assertIn(('esc2', 'op', 'menu_call', 'OptionsMenu', 'onCloseElement', 'back'), chain)
        self.assertLess(names.index('esc'), names.index('esc_look'))
        self.assertLess(names.index('esc2'), names.index('map'))
        self.assertIn(('map', 'op', 'menu_open', 'MapMenu'), chain)
        self.assertRegex('armed=1 why=- owner=1 since=3 left_idle=1 manager=4.1 taken=1', action_tests.ConvMenu.TALKING)
        self.assertNotRegex('armed=1 why=- owner=1 since=3 left_idle=1 manager=1.0 taken=1', action_tests.ConvMenu.TALKING)
        self.assertNotRegex('armed=1 why=- owner=0 since=3 left_idle=1 manager=4.1 taken=1', action_tests.ConvMenu.TALKING)
        self.assertFalse(hasattr(action_tests.ConvMenu, 'during'))

    def test_aim_presses_stick_then_mouse_for_the_host_then_client_2(self):
        s = argparse.ArgumentParser()
        A = action_tests.AimSource
        A.options(s)
        a = s.parse_args([])
        self.assertIs(action_tests.SCENARIOS['aim'], A)
        plan = A.plan(a)
        chains = {k: plan[k - 1][0][3] for k in action_tests.PLAYERS}
        for k, chain in chains.items():
            names = [step[0] for step in chain]
            steps = dict((step[0], step) for step in chain)
            self.assertEqual(steps['stick'], ('stick', 'op', 'input', 'state', 0x18, 1))    # FIRE_PRIMARY: a stick, pad or key
            self.assertEqual(steps['mouse'], ('mouse', 'op', 'input', 'state', 0x30, 1))    # its AT_CURSOR form: a mouse button
            self.assertEqual(steps['stick_up'][4:], (0x18, 0))
            for x, y in (('target', 'ready'), ('ready', 'cur'), ('cur', 'stick'), ('stick_up', 'stick_a'), ('stick_a', 'stick_dwell'),
                         ('stick_dwell', 'mouse'), ('mouse_up', 'mouse_a'), ('mouse_a', 'mouse_dwell'), ('mouse_dwell', 'done')):
                self.assertLess(names.index(x), names.index(y), (k, x, y))
        # client 2's phases start after the host's have ended (only one window has the focus)
        span = sum(step[2] for step in A.phases(a) if step[1] == 'wait') + len(A.phases(a))
        self.assertNotIn('turn', [step[0] for step in chains[1]])
        self.assertGreater(dict((step[0], step) for step in chains[2])['turn'][2], span + 300)
        # --actors 2: only client 2 presses
        two = A.plan(s.parse_args(['--actors', '2']))
        self.assertNotIn('stick', [step[0] for step in two[0][0][3]])
        self.assertNotIn('turn', [step[0] for step in two[1][0][3]])

        def row(samples, manual, source=None):
            return 'armed=1 samples=%d/%d/0/0 no_scope=0%s' % (samples, manual, ' source=%s' % source if source else '')
        fix = {'ready': row(10, 2, '1/1/0/0/0'), 'cur': row(100, 92, '1/1/0/0/0'), 'stick_a': row(160, 95, '1/0/1/0/3'),
               'stick_dwell': row(400, 95, '1/0/1/0/240'), 'mouse_a': row(460, 120, '1/1/1/1/240'), 'mouse_dwell': row(700, 360, '1/1/1/1/240')}
        self.assertEqual({k: v[0] for k, v in A.judge(fix, 'fix').items()}, {'focus': True, 'stick': True, 'mouse': True, 'source': True})
        bug = {'ready': row(10, 2), 'cur': row(100, 92), 'stick_a': row(160, 152), 'stick_dwell': row(400, 392),
               'mouse_a': row(460, 452), 'mouse_dwell': row(700, 692)}
        self.assertEqual({k: v[0] for k, v in A.judge(bug, 'bug').items()}, {'focus': True, 'stick': True, 'mouse': True})
        verdict = A.judge(bug, 'fix')
        self.assertFalse(verdict['stick'][0])     # the released DLL under the fix's checks: the stick still aims at the cursor
        self.assertFalse(verdict['source'][0])    # ...and no source row
        # an unfocused window takes no aim: the control says so, nothing passes for want of captures
        flat = {name: row(5, 0, '1/1/0/0/0') for name in fix}
        self.assertEqual({k: v[0] for k, v in A.judge(flat, 'fix').items()}, {'focus': False, 'stick': False, 'mouse': False, 'source': False})
        # a few captures in the stick's dwell (the window lost the focus) do not count as straight
        few = dict(fix, stick_dwell=row(163, 95, '1/0/1/0/5'))
        self.assertFalse(A.judge(few, 'fix')['stick'][0])
        # --own 01: each player's own aim assist first (host off, client 2 on), then turned over, then 'shoot at the cursor'
        own = s.parse_args(['--own', '01'])
        plan = A.plan(own)
        for k, first in ((1, 0), (2, 1)):
            chain = plan[k - 1][0][3]
            names = [step[0] for step in chain]
            steps = dict((step[0], step) for step in chain)
            self.assertEqual(steps['opt'][2:], ('aim_option', first, 0))
            self.assertEqual(steps['swap'][2:], ('aim_option', 1 - first, 0))
            self.assertEqual(steps['force'][2:], ('aim_option', 1 - first, 1))
            self.assertEqual(steps['fstick'][2:], ('input', 'state', 0x18, 1))
            for x, y in (('opt', 'ready'), ('mouse_dwell', 'swap'), ('swap', 'swap_a'), ('swap_a', 'swap_dwell'),
                         ('swap_dwell', 'force'), ('force', 'fstick'), ('fstick_a', 'fstick_dwell'), ('fstick_dwell', 'done')):
                self.assertLess(names.index(x), names.index(y), (k, x, y))
        span = sum(step[2] for step in A.phases(own, 0) if step[1] == 'wait') + len(A.phases(own, 0))
        self.assertGreater(dict((step[0], step) for step in plan[1][0][3])['turn'][2], span + 300)
        self.assertNotIn('opt', [step[0] for step in A.plan(a)[0][0][3]])     # without --own: the session's as before

        def arow(samples, manual, assist):
            return 'armed=1 samples=%d/%d/%d/0 no_scope=0' % (samples, manual, assist)
        texts = dict(fix, stick_a=arow(160, 95, 0), stick_dwell=arow(400, 95, 0), swap_a=arow(700, 360, 0),
                     swap_dwell=arow(940, 600, 240), fstick_a=arow(1100, 700, 400), fstick_dwell=arow(1340, 940, 640))
        verdict = A.judge(texts, 'fix', 0)
        self.assertEqual({k: verdict[k][0] for k in ('assist', 'swap', 'force')}, {'assist': True, 'swap': True, 'force': True})
        self.assertFalse(A.judge(texts, 'fix', 1)['assist'][0])                # an assist that ignored the player's own value
        stuck = dict(texts, fstick_dwell=arow(1340, 700, 640))                  # the stick press left the cursor: not X4's rule
        self.assertFalse(A.judge(stuck, 'fix', 0)['force'][0])
        self.assertNotIn('assist', A.judge(texts, 'fix'))

    def test_lrsfull_holds_one_charge_past_full_and_releases_the_lost_charge(self):
        s = argparse.ArgumentParser()
        action_tests.LrsFull.options(s)
        chain = action_tests.LrsFull.chain(2, s.parse_args([]))
        names = [step[0] for step in chain]
        for a, b in (('sent_h', 'charge_l'), ('charge_l', 'lost'), ('lost', 'send_l'), ('send_l', 'sent_l'), ('sent_l', 'lrs_key2')):
            self.assertLess(names.index(a), names.index(b))
        steps = dict((step[0], step) for step in chain)
        self.assertEqual(steps['charge_l'], ('charge_l', 'op', 'missile', 1))
        self.assertEqual(steps['send_l'], ('send_l', 'op', 'missile', 0))
        lua, g = self.client()
        g.pattern = steps['lost'][2]
        lua.execute('''
          hit=string.find('lrs charging=1 shown=0.0000 decided=0.0000 t=-1.000 duration=2.000 window=0.367',pattern)~=nil
          early=string.find('lrs charging=1 shown=0.0000 decided=0.0000 t=0.040 duration=2.000 window=0.367',pattern)~=nil
          full=string.find('lrs charging=1 shown=1.0000 decided=1.0000 t=2.100 duration=2.000 window=0.367',pattern)~=nil''')
        self.assertTrue(g.hit)
        self.assertFalse(g.early)
        self.assertFalse(g.full)

    def test_the_menu_ops_press_the_stock_handlers_and_meet_the_block(self):
        lua, g = self.client()
        lua.execute('''
          pressed={}
          MAP={name='MapMenu',mode='tradecontext',contextMenuMode='trade',contextMenuData={component=300,currentShip=200,immediate=true,orders={}}}
          MAP.orderAmountHelper=function(sell,buy,value) if value<0 then MAP.contextMenuData.orders[sell]=value else MAP.contextMenuData.orders[buy]=value end end
          MAP.buttonConfirmTrade=function() pressed[#pressed+1]='confirm' end
          DOCK={name='DockedMenu',shown=true,buttonTrade=function(exchange) pressed[#pressed+1]='trade:'..tostring(exchange) end,
            buttonUndock=function() return 0 end}          -- as the order block's refusal answers
          tools.menu=function(name) return ({MapMenu=MAP,DockedMenu=DOCK})[name] end
          tools.menu_entry=function(menu,name) return name=='buttonConfirmTrade' and 'blocked' or 'open why=shared' end
          tools.env.ConvertStringToLuaID=function(s) return 'lua'..s end
          rows=run({{0,'menu_entry','MapMenu','buttonConfirmTrade'},{1,'menu_look','DockedMenu'},{2,'menu_call','DockedMenu','buttonTrade',false},
            {3,'menu_look','MapMenu'},{4,'trade_menu_amount','ore',20},{5,'menu_look','MapMenu'},{6,'menu_call','MapMenu','buttonConfirmTrade'},
            {7,'trade_menu_amount','ore',-5},{8,'menu_look','MapMenu'},{9,'menu_call','DockedMenu','buttonUndock'},{10,'menu_call','NoMenu','x'},
            {11,'menu_call','MapMenu','nothing'},{12,'trade_menu_amount','ice',-1}},13)''')
        rows = values(g.rows)
        self.assertEqual(rows[0], '0 menu_entry true blocked entry=MapMenu.buttonConfirmTrade')
        self.assertEqual(rows[1], '1 menu_look true shown=true mode=nil context=nil')
        self.assertEqual(rows[2], '2 menu_call true called')
        self.assertEqual(rows[3], '3 menu_look true shown=false mode=tradecontext context=trade ship=200 immediate=true amounts=-')
        self.assertEqual(rows[5], '5 menu_look true shown=false mode=tradecontext context=trade ship=200 immediate=true amounts=-20')
        self.assertEqual(rows[6], '6 menu_call true called')
        self.assertEqual(rows[8], '8 menu_look true shown=false mode=tradecontext context=trade ship=200 immediate=true amounts=-20,5')
        self.assertEqual(rows[9], '9 menu_call true blocked answer=0')
        self.assertEqual(rows[10:], ['10 menu_call true no_menu', '11 menu_call true no_function', '12 trade_menu_amount true no_buy_offer'])
        self.assertEqual(values(g.pressed), ['trade:false', 'confirm'])
        lua.execute('''
          tools.saved_id=function(id) return 'id of '..id end
          MAP.addSelectedComponent=function(...) picked=select('#',...)..' '..tostring((...))..' '..tostring((select(2,...))) end
          run({{0,'menu_call','MapMenu','addSelectedComponent','saved:db10d',false}},1)''')
        self.assertEqual(g.picked, '2 id of db10d false')
        # the trade menu: by the dock menu's button while that menu is on screen, else opened as the button opens it
        lua.execute('''opened={}
          tools.env.OpenMenu=function(name,param) opened[#opened+1]=name..':'..tostring(param[6])..':'..tostring(param[7][1]) end
          rows=run({{0,'trade_menu_open','aa'}},1);DOCK.shown=false;more=run({{0,'trade_menu_open','aa'}},1)''')
        self.assertEqual(values(g.rows), ['0 trade_menu_open true via=dock_menu'])
        self.assertEqual(values(g.more), ['0 trade_menu_open true via=open_menu dock_menu=false'])
        self.assertEqual(values(g.opened), ['MapMenu:tradecontext:luaaa'])
        self.assertEqual(values(g.pressed)[-1], 'trade:false')
        self.assertEqual(lua.eval("MAP.contextMenuData.orders.o1"), -20)          # the station's sell offer: the ship buys
        self.assertEqual(lua.eval("MAP.contextMenuData.orders.o2"), 5)

    def test_a_pages_button_by_its_words_and_its_edit_box(self):
        lua, g = self.client()
        lua.execute('''
          pressed={}
          local function button(text,off) return {type='button',properties={active=not off,text={text=text}},handlers={onClick=function() pressed[#pressed+1]=type(text)=='function' and text() or text end}} end
          OPT={name='OptionsMenu',optionsFrame={content={{type='table',rows={{button('Copy'),button('SEND',true)},
            {{type='editbox',properties={},handlers={onTextChanged=function(_,x) pressed[#pressed+1]='text '..x end,
              onEditBoxDeactivated=function(_,x,_,yes) pressed[#pressed+1]='done '..x..' '..tostring(yes) end}},button(function() return 'Advanced stats' end)}}}}}}
          tools.menu=function(name) return name=='OptionsMenu' and OPT or nil end
          rows=run({{0,'frame_click','OptionsMenu','optionsFrame'},{1,'frame_click','OptionsMenu','optionsFrame','Advanced stats'},
            {2,'frame_click','OptionsMenu','optionsFrame','SEND'},{3,'frame_click','OptionsMenu','optionsFrame',1},
            {4,'frame_click','OptionsMenu','optionsFrame','Leave'},{5,'frame_type','OptionsMenu','optionsFrame','50000'}},6)''')
        self.assertEqual(values(g.rows), ['0 frame_click true buttons=3 1:Copy 2:off:SEND 3:Advanced_stats', '1 frame_click true clicked 3:Advanced_stats',
                                          '2 frame_click true off 2:off:SEND', '3 frame_click true clicked 1:Copy',
                                          '4 frame_click true no_button buttons=3 1:Copy 2:off:SEND 3:Advanced_stats', '5 frame_type true typed'])
        self.assertEqual(values(g.pressed), ['Advanced stats', 'Copy', 'text 50000', 'done 50000 true'])
        # a button whose state is a function (SEND is dead while the amount is more than the account holds)
        lua.execute('''
          pressed={};enough=false
          OPT.optionsFrame.content[1].rows[1][1].properties.active=function() return enough end
          local click={{0,'frame_click','OptionsMenu','optionsFrame','Copy'}}
          dead=run(click,1);enough=true;alive=run(click,1)''')
        self.assertEqual(values(g.dead), ['0 frame_click true off 1:off:Copy'])
        self.assertEqual(values(g.alive), ['0 frame_click true clicked 1:Copy'])
        self.assertEqual(values(g.pressed), ['Copy'])

    def test_the_top_level_bar_and_back_ops_press_the_helpers_routes(self):
        """interact: a click on the HUD's top level bar is Helper.scrollTopLevelInternal on the open menu with the entry's
        index (when the bar offers it); Back is Helper.closeMenu 'back'; the dock menu's reading names its ship and whether
        that is this client's slot's (own_slot 2)."""
        lua, g = self.client()
        lua.execute('''
          pressed={}
          TOP={name='TopLevelMenu',shown=true}
          MAP={name='MapMenu',shown=true,param2={'DockedMenu',{0,0},{'restore'}},cleanup=function() pressed[#pressed+1]='map_cleanup' end}
          DOCK={name='DockedMenu',shown=true,mode='cockpit',currentplayership=1002ULL}
          tools.menu=function(name) return ({TopLevelMenu=TOP,MapMenu=MAP,DockedMenu=DOCK})[name] end
          gate.pilot_ship=function(s) return 1000+s end
          tools.env.Helper={topLevelMenus={{id='options',menu='OptionsMenu'},{id='docked',menu='DockedMenu',needsdock=true},{id='cockpit',menu='DockedMenu',needsdock=false}},
            checkTopLevelConditions=function(entry) return not entry.needsdock end,
            scrollTopLevelInternal=function(menu,index,offset,noreturn) pressed[#pressed+1]=menu.name..':'..index..':'..tostring(offset)..':'..tostring(noreturn) end,
            closeMenu=function(menu,due) pressed[#pressed+1]='close:'..menu.name..':'..due end}
          rows=run({{0,'toplevel_tab','cockpit'},{1,'toplevel_tab','cockpit','MapMenu',true},{2,'toplevel_tab','docked'},{3,'toplevel_tab','nothing'},
            {4,'menu_look','DockedMenu'},{5,'menu_back','MapMenu'}},6)
          TOP.shown=false;DOCK.currentplayership=1001ULL
          more=run({{0,'toplevel_tab','cockpit'},{1,'menu_look','DockedMenu'}},2)''')
        self.assertEqual(values(g.rows), ['0 toplevel_tab true pressed opens=DockedMenu', '1 toplevel_tab true pressed opens=DockedMenu',
                                          '2 toplevel_tab true not_offered', '3 toplevel_tab true no_entry',
                                          '4 menu_look true shown=true mode=cockpit context=nil ship=1002 own=true',
                                          '5 menu_back true back to=DockedMenu'])
        self.assertEqual(values(g.pressed), ['TopLevelMenu:3:nil:nil', 'MapMenu:3:nil:true', 'close:MapMenu:back', 'map_cleanup'])
        self.assertEqual(values(g.more), ['0 toplevel_tab true not_shown', '1 menu_look true shown=true mode=cockpit context=nil ship=1001 own=false'])
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.SCOPED.toplevel_tab and X4LAN_UI_REPLAY_CORE.SCOPED.menu_back'))

    def test_the_ship_ops_make_the_crew_and_order_calls_of_the_menus(self):
        lua, g = self.client()
        lua.execute('''
          ffi.cdef('typedef uint64_t NPCSeed; typedef uint64_t UniverseID; typedef struct { UniverseID entity; UniverseID personcontrollable; NPCSeed personseed; } GenericActor;')
          made={}
          PEOPLE={{seed=11ULL,role='service'},{seed=12ULL,role='marine'}}
          tools.ship_id=function(ref) return 500ULL end
          tools.ship_people=function(ref,role) local out={};for _,x in ipairs(PEOPLE) do if not role or x.role==role then out[#out+1]=x end end;return out end
          tools.ship_look=function(ref) return 'state=ok ship='..tostring(ref) end
          tools.C.RemovePerson=function(ship,seed) made[#made+1]='remove:'..tostring(ship)..':'..tostring(seed) end
          tools.C.AssignHiredActor=function(actor,ship,post,role,check) made[#made+1]='assign:'..tostring(actor.personseed)..':'..tostring(ship)..':'..post..':'..tostring(check);return ffi.new('char[4]','') end
          tools.C.CreateOrder=function(id,def,default) made[#made+1]='order:'..tostring(id)..':'..def..':'..tostring(default);return 3 end
          tools.C.EnableOrder=function(id,idx) made[#made+1]='enable:'..idx end
          tools.C.ResetOrderLoop=function(id) made[#made+1]='resetloop' end
          tools.C.EnablePlannedDefaultOrder=function(id,check) made[#made+1]='planned:'..tostring(check);return true end
          tools.C.GetObjectPositionInSector=function(id) return {x=100,y=0,z=-50} end
          tools.env.SetOrderParam=function(ship,idx,param,_,value) made[#made+1]='param:'..tostring(idx)..':'..param..':'..tostring(value) end
          tools.env.CreateOrder=function(ship,def,params) made[#made+1]='lua:'..tostring(ship)..':'..def;return 4 end
          tools.env.GetComponentData=function(id,key) return key=='assignedpilot' and 'pilot77' or nil end
          tools.env.ConvertIDTo64Bit=function(x) return 77ULL end
          tools.env.ConvertStringTo64Bit=function(s) return s end
          tools.env.ConvertStringToLuaID=function(s) return 'lua'..s end
          tools.env.SignalObject=function(who,what) made[#made+1]='signal:'..tostring(who)..':'..what end
          rows=run({{0,'ship_look','aa'},{1,'crew_fire','aa','marine'},{2,'crew_promote','aa'},{3,'captain_fire','aa'},{4,'explore','aa','s1'},
            {5,'q_patrol','aa','s1'},{6,'behaviour','aa','Patrol','s1'},{7,'move_by','aa','s1',1000,0,500},{8,'ship_arrived','aa',2000},
            {9,'crew_fire','aa','pilot'},{10,'behaviour_confirm','aa'}},11)''')
        rows = values(g.rows)
        self.assertEqual(rows[0], '0 ship_look true state=ok ship=aa')
        self.assertEqual(rows[1], '1 crew_fire true fired=12 role=marine')
        self.assertEqual(rows[2], '2 crew_promote true promoted=11 role=service answer=-')
        self.assertEqual(rows[3], '3 captain_fire true dismissed=77')
        self.assertEqual(rows[5], '5 q_patrol true 3')
        self.assertEqual(rows[6], '6 behaviour true 3')
        self.assertEqual(rows[10], '10 behaviour_confirm true true')
        self.assertEqual(rows[7], '7 move_by true order=4 from=100/0/-50 to=1100/0/450')
        self.assertEqual(rows[8], '8 ship_arrived true near=true distance=1118')
        self.assertEqual(rows[9], '9 crew_fire true nobody')
        made = values(g.made)
        for call in ('remove:500ULL:12ULL', 'assign:11ULL:500ULL:aipilot:false', 'signal:77ULL:npc__control_dismissed', 'lua:luaaa:Explore',
                     'order:idaa:Patrol:false', 'param:3:1:luas1', 'enable:3', 'order:idaa:Patrol:true', 'param:planneddefault:1:luas1', 'resetloop',
                     'planned:false', 'lua:luaaa:MoveWait'):
            self.assertIn(call, made)

    def test_the_captain_ops_assign_promote_and_read_the_pilot(self):
        """crew_assign, personnel_promote, pilot_look (scenario captain): synthetic stand-ins, no X4."""
        lua, g = self.client()
        lua.execute('''
          ffi.cdef('typedef uint64_t NPCSeed; typedef uint64_t UniverseID; typedef struct { UniverseID entity; UniverseID personcontrollable; NPCSeed personseed; } GenericActor;')
          made={}
          PEOPLE={{seed=11ULL,role='service'},{seed=12ULL,role='marine'}}
          tools.ship_id=function(ref) return ref=='bb' and 600ULL or 500ULL end
          tools.ship_people=function(ref,role) local out={};for _,x in ipairs(PEOPLE) do if not role or x.role==role then out[#out+1]=x end end;return out end
          tools.C.GetPersonName=function(seed,ship) return ffi.new('char[16]','Ann Lee') end
          tools.C.AssignHiredActor=function(actor,ship,post,role,check) made[#made+1]='assign:'..tostring(actor.personcontrollable)..':'..tostring(actor.personseed)..':'..tostring(ship)..':'..post..':'..tostring(check);return ffi.new('char[4]','') end
          tools.env.GetComponentData=function(id,key) if key=='assignedpilot' then return id=='lua600' and 0 or 'pilot77' end;if key=='name' then return 'Old Pilot' end end
          tools.env.ConvertIDTo64Bit=function(x) return 77ULL end
          tools.env.ConvertStringToLuaID=function(s) return 'lua'..s end
          MENU={buttonPersonnelReplacePilot=function(ship,old,person) made[#made+1]='replace:'..tostring(ship)..':'..tostring(old)..':'..tostring(person);return true end}
          tools.menu=function(name) return name=='PlayerInfoMenu' and MENU or nil end
          rows=run({{0,'pilot_look','aa'},{1,'pilot_look','bb'},{2,'crew_assign','aa','bb','marine'},{3,'crew_assign','aa','bb','service',true},
            {4,'personnel_promote','aa'},{5,'personnel_promote','bb'},{6,'crew_assign','aa','bb','pilot'},{7,'pilot_look','bb',true},
            {8,'pilot_look','aa',true},{9,'crew_assign','aa','bb','*'},{10,'personnel_promote','aa','*'}},11)''')
        rows = values(g.rows)
        self.assertEqual(rows[0], '0 pilot_look true ship=500 pilot=77 name=Old_Pilot')
        self.assertEqual(rows[1], '1 pilot_look true ship=600 pilot=0 name=-')
        self.assertEqual(rows[2], '2 crew_assign true assigned=12 role=marine name=Ann_Lee answer=-')
        self.assertEqual(rows[3], '3 crew_assign true check=11 role=service name=Ann_Lee answer=-')
        self.assertEqual(rows[4], '4 personnel_promote true promoted=11 role=service name=Ann_Lee answer=true')
        self.assertEqual(rows[5], '5 personnel_promote true no_pilot')
        self.assertEqual(rows[6], '6 crew_assign true nobody')
        self.assertEqual(rows[7], '7 pilot_look true ship=600 pilot=0 name=- same=false')     # the assigned person is not there yet
        self.assertEqual(rows[8], '8 pilot_look true ship=500 pilot=77 name=Old_Pilot same=false')
        self.assertEqual(rows[9], '9 crew_assign true assigned=11 role=service name=Ann_Lee answer=-')   # '*': any role
        self.assertEqual(rows[10], '10 personnel_promote true promoted=11 role=service name=Ann_Lee answer=true')
        self.assertEqual(values(g.made), ['assign:500ULL:12ULL:600ULL:aipilot:false', 'assign:500ULL:11ULL:600ULL:aipilot:true',
                                          'replace:500ULL:77ULL:11ULL', 'assign:500ULL:11ULL:600ULL:aipilot:false',
                                          'replace:500ULL:77ULL:11ULL'])

    def test_the_captain_chain_assigns_before_the_transfer(self):
        """cap1: player 2's B was full after the transfer and X4 answered 'nofreespace' to (a): (a) runs first, the
        transfer goes B -> A (A has room after (a)), the promote takes B's first crew member of any role."""
        for mode in ('coop', 'factions'):
            for k in (1, 2):
                steps = action_tests.Captain.chain(k, SimpleNamespace(mode=mode))
                names = [s[0] for s in steps]
                self.assertLess(names.index('assign'), names.index('move'))
                self.assertLess(names.index('move'), names.index('promote'))
                a, b = action_tests.Captain.FROM[k], action_tests.Captain.TO[k]
                self.assertEqual(steps[names.index('move')][2:], ('crew_move', b, a, 'service'))
                self.assertEqual(steps[names.index('promote')][2:], ('personnel_promote', b, '*'))

    def test_the_fleet_ops_make_the_wing_sale_and_transfer_calls_of_the_menus(self):
        lua, g = self.client()
        lua.execute('''
          ffi.cdef('typedef uint64_t NPCSeed; typedef uint64_t UniverseID; typedef struct { const char* reason; NPCSeed npc; NPCSeed partnernpc; } UICrewExchangeResult;')
          made={}
          OWNER='player'
          tools.ship_id=function(ref) return 'id'..tostring(ref) end
          tools.ship_people=function(ref,role) return {{seed=11ULL,role='service'}} end
          tools.ship_look=function(ref) return OWNER and 'state=ok ship=5 owner='..OWNER..' pilot=7' or 'state=gone' end
          tools.deploy_look=function(ref) return 'deployed=0 holds=satellites:1 ref='..tostring(ref) end
          HELD=11
          tools.deploy_held=function(ref,kind) return HELD end
          tools.C.IsOrderSelectableFor=function(def,id) return true end
          tools.C.ResetOrderLoop=function(id) made[#made+1]='resetloop:'..tostring(id) end
          tools.C.CreateOrder=function(id,def,default) made[#made+1]='order:'..tostring(id)..':'..def..':'..tostring(default);return 2 end
          tools.C.EnableOrder=function(id,idx) made[#made+1]='enable:'..idx end
          tools.C.AdjustOrder=function(id,idx,to) made[#made+1]='adjust:'..idx..':'..to;return true end
          tools.C.RemoveCommander2=function(id) made[#made+1]='uncommand:'..tostring(id);return true end
          tools.C.EnablePlannedDefaultOrder=function(id,check) made[#made+1]='planned:'..tostring(check);return true end
          tools.C.SellPlayerShip=function(ship,yard) made[#made+1]='sell:'..tostring(ship)..':'..tostring(yard) end
          tools.C.CanContainerBuildShip=function(yard,ship) return true end
          tools.C.GetContextByClass=function(ship) return 'idyard' end
          tools.C.PerformCrewExchange2=function(from,to,npcs,n,back,m,c1,c2,swap,check)
            made[#made+1]='exchange:'..tostring(from)..':'..tostring(to)..':'..tostring(npcs[0])..':'..n..':'..m..':'..tostring(check)
            return {reason=ffi.new('char[4]','')} end
          tools.C.DropCargo=function(ship,ware,amount) made[#made+1]='drop:'..tostring(ship)..':'..ware..':'..amount;return true end
          tools.C.LaunchSatellite=function(ship,macro) made[#made+1]='launch:'..tostring(ship)..':'..macro end
          tools.env.SetOrderParam=function(ship,idx,param,_,value) made[#made+1]='param:'..tostring(idx)..':'..param..':'..tostring(value) end
          tools.env.GetComponentData=function(id,...) if select(1,...)=='assignedpilot' then return 'pilot77' end;return true,true end
          tools.env.GetTotalValue=function(ship,sell,yard) return 81234 end
          tools.env.TransferMoneyToPlayer=function(amount,from,why) made[#made+1]='money:'..amount..':'..tostring(from)..':'..tostring(why) end
          tools.env.SetComponentName=function(ship,name) made[#made+1]='name:'..tostring(ship)..':'..name end
          tools.env.AddUITriggeredEvent=function(screen,control,value) made[#made+1]=screen..':'..control..':'..tostring(value.ware)..':'..tostring(value.amount) end
          rows=run({{0,'assign','aa','bb','attack',2},{1,'unassign','aa'},{2,'ship_value','aa','yard'},{3,'ship_owned','aa'},{4,'ship_owned','aa'},
            {5,'crew_move','aa','bb','service',true},{6,'crew_move','aa','bb'},{7,'ship_name',2,'New Name'},{8,'deploy_look',2},{9,'hold_stock',2,'ore',50},
            {10,'launch','satellite','sat_macro'},{11,'drop_cargo','ore',20}},12)
          OWNER='argon';more=run({{0,'ship_owned','aa'}},1);OWNER=nil;gone=run({{0,'ship_owned','aa'}},1)
          counts=run({{0,'deploy_count','Satellites'}},1);HELD=10;for _,row in ipairs(run({{0,'deploy_count','Satellites'},{1,'deploy_count','Mines'}},2)) do counts[#counts+1]=row end''')
        # a ship that holds eleven satellites has launched one when it holds ten (the first asking is the count before)
        self.assertEqual(values(g.counts), ['0 deploy_count true left=11 launched=0 kind=Satellites', '0 deploy_count true left=10 launched=1 kind=Satellites',
                                            '1 deploy_count true left=10 launched=0 kind=Mines'])
        rows = values(g.rows)
        self.assertEqual(rows[0], '0 assign true order=2')
        self.assertEqual(rows[1], '1 unassign true removed=true wait=2 enabled=true')
        self.assertEqual(rows[2], '2 ship_value true price=81234 takes=true sellable=true docked=true')
        self.assertEqual(rows[4], '4 ship_owned true mine=true')
        self.assertEqual(rows[5], '5 crew_move true check=11 role=service reason=-')
        self.assertEqual(rows[6], '6 crew_move true moved=11 role=service reason=-')
        self.assertEqual(rows[7], '7 ship_name true named')
        self.assertEqual(rows[8], '8 deploy_look true deployed=0 holds=satellites:1 ref=2')
        self.assertEqual(values(g.more), ['0 ship_owned true mine=false owner=argon'])
        self.assertEqual(values(g.gone), ['0 ship_owned true mine=false state=gone'])
        made = values(g.made)
        # "Assign as subordinate": the loop's reset, the order, its seven parameters, the enable, the move to the front
        at = made.index('resetloop:idaa')
        self.assertEqual(made[at:at + 11], ['resetloop:idaa', 'order:idaa:AssignCommander:false', 'param:2:1:luabb', 'param:2:2:attack', 'param:2:3:2',
                                            'param:2:4:true', 'param:2:5:true', 'param:2:6:true', 'param:2:8:true', 'enable:2', 'adjust:2:1'])
        # "Remove assignment", the sale (the money first, as the menu), the transfer's question and its confirm
        for call in ('uncommand:idaa', 'order:idaa:Wait:true', 'planned:false', 'exchange:idaa:idbb:11ULL:1:0:true',
                     'exchange:idaa:idbb:11ULL:1:0:false', 'name:ship2:New Name', 'X4LAN_UiReplay:Hold:ore:50', 'launch:ship2:sat_macro', 'drop:ship2:ore:20'):
            self.assertIn(call, made)
        # the sale is the build family's: one commit scope with the money first, as the map's "Sell ships" confirm
        build = (ROOT/'tools/dev/native_gate_ui_build_core.lua').read_text(encoding='utf-8')
        sale = build[build.index("elseif op=='sell' then"):build.index("elseif op=='plot' then")]
        self.assertIn("S.with_scope('script.sell'", sale)
        self.assertLess(sale.index("TransferMoneyToPlayer(price,station,'sellship')"), sale.index('tools.C.SellPlayerShip(ship,station)'))
        self.assertIn("'buttonSellShips'", build[build.index('K.SCOPES={'):build.index('K.CONSTRUCTION=')])
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL.hold_stock'))
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL.hull_set'))
        cue = (ROOT/'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        self.assertIn('control="\'Hold\'"', cue)
        # an order with its parameters, as the interact menu's order entries make it
        lua.execute('''made={}
          tools.env.CreateOrder=function(ship,def,params,...) made[#made+1]={ship=ship,def=def,params=params,n=select('#',...),last=select(select('#',...),...)};return 5 end
          tools.env.GetComponentData=function() return 'pilot' end
          tools.C.RemoveAllOrders2=function(id) made[#made+1]={cleared=id} end
          tools.C.GetObjectPositionInSector=function(id) return {x=100,y=200,z=300} end
          tools.deployed=function(macro,n) return 'sat'..n end
          rows=run({{0,'order','aa','Follow',{{'target',{'id','bb'}}}},
            {1,'order','aa','CollectDropsInRadius',{{'destination',{'at','s1',2,0,50,0}}},true},
            {2,'order','aa','CollectDeployables',{{'targetlist',{'list',{'deployed','sat_macro',2}}}}},
            {3,'order','aa','Flee',{{'method','boost'},{'donotdrop',true}}},{4,'order','aa','ProtectStation',{{'station',{'pos','s1',1,2,3}}}}},5)
          tools.C.IsOrderSelectableFor=function() return false end;more=run({{0,'order','aa','Follow',{}}},1)
          tools.C.GetObjectPositionInSector=function(id) return id=='idaa' and {x=0,y=0,z=0} or {x=300,y=400,z=0} end
          gap=run({{0,'ship_gap','aa','bb'}},1)''')
        self.assertEqual(values(g.gap), ['0 ship_gap true gap=500'])
        self.assertTrue(lua.eval("('gap=1999'):find('^gap=1?%d?%d?%d$')~=nil and ('gap=2000'):find('^gap=1?%d?%d?%d$')==nil and ('gap=7'):find('^gap=1?%d?%d?%d$')~=nil"))
        self.assertEqual(values(g.rows), ['%d order true order=5' % i for i in range(5)])
        self.assertEqual(values(g.more), ['0 order true not_selectable'])
        self.assertEqual(lua.eval("made[1].ship..':'..made[1].def..':'..made[1].params.target..':'..made[1].n..':'..tostring(made[1].last)"), 'luaaa:Follow:luabb:7:true')
        self.assertEqual(lua.eval("made[2].cleared"), 'idaa')          # CLEAR: the queue's removal first
        self.assertEqual(lua.eval("made[3].params.destination[1]..':'..table.concat(made[3].params.destination[2],',')"), 'luas1:100,250,300')
        self.assertEqual(lua.eval("made[4].params.targetlist[1]"), 'sat2')
        self.assertEqual(lua.eval("made[5].params.method..':'..tostring(made[5].params.donotdrop)"), 'boost:true')
        self.assertEqual(lua.eval("made[6].params.station[1]..':'..table.concat(made[6].params.station[2],',')"), 'luas1:1,2,3')
        # the faction's rules as the menus list them
        lua.execute('''tools.rules=function() return {{kind='blacklists',id='3',name='No_Xenon',default=true},{kind='traderules',id='7',name='Allies',default=false}} end
          rows=run({{0,'rules_has','No_Xenon'},{1,'rules_has','Nobody'}},2)''')
        self.assertEqual(values(g.rows), ['0 rules_has true has=true kind=blacklists id=3', '1 rules_has true has=false'])
        # a fleet ship's hold by its saved ID
        lua.execute('''tools.env.GetComponentData=function(ship,key) return ship=='luaaa' and {ore=7} or {} end
          rows=run({{0,'cargo','ore','aa'},{1,'cargo','ore'}},2)''')
        self.assertEqual(values(g.rows), ['0 cargo true amount=7 ware=ore wares=1 ore=7 money=123', '1 cargo true amount=0 ware=ore wares=0 money=123'])

    def test_the_system_storage_claim_and_mining_ops_make_the_calls_of_the_menus(self):
        lua, g = self.client()
        lua.execute('''
          ffi.cdef('typedef uint64_t UniverseID;')
          made={}
          tools.ship_id=function(ref) return 'id'..tostring(ref) end
          SYSTEMS={id='idaa',weapons={{id='w1',groups=''},{id='w2',groups='p1'}},turrets={{id='t1',mode='defend',armed=true}},
            groups={{context='c1',path='p',group='g1',mode='defend',armed=true,operational=2}},
            drones={{kind='defence',stored=4,modes={'defend','attackenemies'},mode='defend',at=1,armed=false}}}
          tools.systems=function(ref) return SYSTEMS end
          tools.systems_look=function(ref) return 'active=1/1 weapons=2:-,p1 ref='..tostring(ref) end
          tools.pilot_look=function() return 'assist=true activity=none ' end
          tools.settings_look=function() return 'ships_wait=true ' end
          tools.storage_look=function(ref) return 'docked=true outside='..tostring(OUTSIDE)..' ' end
          tools.wreck_look=function(name) return 'state=ok owner=ownerless claimable=true name='..name end
          tools.named_ship=function(name) if name=='Wreck' then return 'luawreck','ownerless','idwreck' end end
          tools.mine_spot=function(sector,ware,ship) return SPOT end
          for _,name in ipairs({'SetAllTurretModes','SetAllTurretsArmed','SetAllDronesArmed','SetTurretGroupMode2','SetTurretGroupArmed','SetWeaponMode',
              'SetDroneMode','SetDroneTypeArmed','SetWeaponGroup','PutShipIntoStorage'}) do
            tools.C[name]=function(...) local parts={name};for i=1,select('#',...) do parts[#parts+1]=tostring((select(i,...))) end;made[#made+1]=table.concat(parts,':') end
          end
          OUTSIDE=true
          tools.C.IsShipAtExternalDock=function(id) return OUTSIDE end
          tools.C.GetContextByClass=function(id,class) return 'idcarrier' end
          ROOM=true;CAN=true;COMING=false
          tools.C.HasContainerFreeInternalShipStorage=function(container,id) return ROOM end
          tools.C.CanPutShipIntoStorage=function(container,id) return CAN end
          tools.C.IsShipBeingRetrieved=function(id) return COMING end
          tools.C.RequestShipFromInternalStorage2=function(id,fast,who) made[#made+1]='fetch:'..tostring(id)..':'..tostring(fast)..':'..tostring(who);return true end
          tools.C.ClaimShip=function(ship,wreck) made[#made+1]='claim:'..tostring(ship)..':'..tostring(wreck);return true end
          tools.C.GetDistanceBetween=function(a,b) return 1500 end
          tools.C.IsOrderSelectableFor=function(def,id) return true end
          tools.C.GetObjectPositionInSector=function(id) return {x=1,y=2,z=3} end
          MARINES=true
          tools.env.GetComponentData=function(id,...)
            local key=select(1,...)
            if key=='isdocked' then return false,MARINES,40000 end
            if key=='canbeclaimed' then return true end
            if key=='cargo' then return CARGO end
            return 'pilot' end
          tools.env.GetWareCapacity=function(ship,ware,flag) return 900 end
          tools.env.CreateOrder=function(ship,def,params) made[#made+1]={ship=ship,def=def,params=params};return 3 end
          tools.env.AddUITriggeredEvent=function(screen,control,value) made[#made+1]=screen..':'..control..':'..tostring(value.ship or value.near)..':'..tostring(value.amount or value.name or value.percent)..':'..tostring(value.metres) end
          rows=run({{0,'systems_look','aa'},{1,'turrets_mode','attackfighters','aa'},{2,'turrets_mode','defend'},{3,'turrets_armed',false,'aa'},{4,'tgroup_mode','aa',1,'missiledefence'},
            {5,'tgroup_armed','aa',1,false},{6,'turret_set','aa',1,'mining'},{7,'drone_set','aa','defence',2},{8,'drone_armed','aa','defence',true},
            {9,'weapon_group','aa',2,false,3,true},{10,'pilot_look'},{11,'settings_look'},{12,'store','bb'},{13,'storage_look','bb'},{14,'claim','aa','Wreck'},
            {15,'claim','aa','Nothing'},{16,'wreck_look','Wreck'},{17,'marines_stock','aa',2},{18,'abandon','aa','Wreck',1500},{19,'rare_box','aa',900},{20,'module_hull','aa',30}},21)
          OUTSIDE=false;inside=run({{0,'store','bb'},{1,'retrieve','bb'}},2)
          MARINES=false;nobody=run({{0,'claim','aa','Wreck'}},1)
          CARGO={ore=5};SPOT={x=10,y=20,z=30,amount=77,d=250000}
          mining=run({{0,'cargo_gain','aa'},{1,'mine_spot','s1','ore','aa'},{2,'mine','aa','ore','s1'},{3,'order','aa','DeployObjectAtPosition',{{'destination',{'spot','s1','ore','aa'}}}}},4)
          CARGO={ore=45,ice=2};SPOT=nil
          later=run({{0,'cargo_gain','aa'},{1,'mine_spot','s1','ore','aa'},{2,'mine','aa','ore','s1'},{3,'order','aa','DeployObjectAtPosition',{{'destination',{'spot','s1','ore','aa'}}}}},4)''')
        rows = values(g.rows)
        self.assertEqual(rows[0], '0 systems_look true active=1/1 weapons=2:-,p1 ref=aa')
        self.assertEqual(rows[4], '4 tgroup_mode true ffi group=g1')
        self.assertEqual(rows[7], '7 drone_set true ffi mode=attackenemies')
        self.assertEqual(rows[12:17], ['12 store true put', '13 storage_look true docked=true outside=true ', '14 claim true claimed=true gap=1500', '15 claim true no_wreck',
                                       '16 wreck_look true state=ok owner=ownerless claimable=true name=Wreck'])
        self.assertEqual(values(g.inside), ['0 store true inside', '1 retrieve true requested=true'])
        # the entry's conditions: greyed out, the op does nothing
        lua.execute('''before=#made;OUTSIDE=true;CAN=false;grey=run({{0,'store','bb'}},1);CAN=true;ROOM=false;for _,r in ipairs(run({{0,'store','bb'}},1)) do grey[#grey+1]=r end
          OUTSIDE=false;COMING=true;for _,r in ipairs(run({{0,'retrieve','bb'}},1)) do grey[#grey+1]=r end;grey_calls=#made-before''')
        self.assertEqual(values(g.grey), ['0 store true greyed cannot', '0 store true greyed no_room', '0 retrieve true greyed on_its_way'])
        self.assertEqual(g.grey_calls, 0)
        self.assertEqual(values(g.nobody), ['0 claim true no_marines'])
        made = [x for x in values(g.made) if isinstance(x, str)]
        for call in ('SetAllTurretModes:idaa:attackfighters', 'SetAllTurretModes:ship2:defend', 'SetAllTurretsArmed:idaa:false', 'SetTurretGroupMode2:idaa:c1:p:g1:missiledefence',
                     'SetTurretGroupArmed:idaa:c1:p:g1:false', 'SetWeaponMode:t1:mining', 'SetDroneMode:idaa:defence:attackenemies', 'SetDroneTypeArmed:idaa:defence:true',
                     'SetWeaponGroup:idaa:w2:false:3:true', 'PutShipIntoStorage:idcarrier:idbb', 'fetch:idbb:false:7', 'claim:idaa:idwreck',
                     'X4LAN_UiReplay:Marines:luaaa:2:nil', 'X4LAN_UiReplay:Abandoned:luaaa:Wreck:1500',
                     'X4LAN_UiReplay:Lockbox:luaaa:nil:900', 'X4LAN_UiReplay:ModuleHull:luaaa:30:nil'):
            self.assertIn(call, made)
        self.assertEqual(values(g.mining)[:3], ['0 cargo_gain true gain=0 total=5', '1 mine_spot true at=10/20/30 yield=77 away=500', '2 mine true order=3 at=10/20/30 yield=77'])
        # the hold's gain counts from the first asking; without a place that yields the ware nothing is ordered, and
        # the deploy order's place is where the ship is
        self.assertEqual(values(g.later)[:3], ['0 cargo_gain true gain=42 total=47', '1 mine_spot true no_spot yields=none', '2 mine true no_spot'])
        self.assertEqual(lua.eval("(function() for _,m in ipairs(made) do if type(m)=='table' and m.def=='MiningPlayer' then return m.ship..':'..m.params.ware..':'..m.params.destination[1]..':'..table.concat(m.params.destination[2],',') end end end)()"),
                         'luaaa:ore:luas1:10,20,30')
        self.assertEqual(lua.eval("(function() local last;for _,m in ipairs(made) do if type(m)=='table' and m.def=='DeployObjectAtPosition' then last=m end end;return table.concat(last.params.destination[2],',') end)()"), '1,2,3')
        for op in ('marines_stock', 'abandon', 'rare_box', 'module_hull'):
            self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL.%s' % op))
        # repeat orders and a loop order, as the behaviour page and the trade menu's loop Confirm make them
        lua.execute('''made={}
          for _,name in ipairs({'RemoveAllOrders','EnablePlannedDefaultOrder','SetOrderLoop','EnableOrder'}) do
            tools.C[name]=function(...) local parts={name};for i=1,select('#',...) do parts[#parts+1]=tostring((select(i,...))) end;made[#made+1]=table.concat(parts,':');return true end
          end
          tools.C.CreateOrder=function(id,def,default) made[#made+1]='CreateOrder:'..tostring(id)..':'..def..':'..tostring(default);return 3 end
          tools.env.SetOrderParam=function(ship,idx,param,index,value) made[#made+1]='param:'..tostring(ship)..':'..idx..':'..param..':'..tostring(value) end
          tools.env.GetWareData=function(ware,key) return key=='maxprice' and 300 or 100 end
          rows=run({{0,'behaviour_loop','aa'},{1,'trade_loop_order','aa','SingleBuy','st1','ore',20},{2,'trade_loop_order','aa','SingleSell','st2','ore',0,150}},3)''')
        self.assertEqual(values(g.rows), ['0 behaviour_loop true loop=true', '1 trade_loop_order true order=3 price=300', '2 trade_loop_order true order=3 price=150'])
        self.assertEqual(values(g.made)[:4], ['RemoveAllOrders:idaa', 'CreateOrder:idaa:Wait:true', 'EnablePlannedDefaultOrder:idaa:false', 'SetOrderLoop:idaa:0:false'])
        self.assertEqual(values(g.made)[4:10], ['CreateOrder:idaa:SingleBuy:false', 'param:luaaa:3:1:ore', 'param:luaaa:3:4:luast1', 'param:luaaa:3:5:20',
                                                'param:luaaa:3:7:30000', 'EnableOrder:idaa:3'])
        self.assertIn('param:luaaa:3:7:15000', values(g.made))
        self.assertTrue(lua.eval("(function() for _,e in ipairs(X4LAN_UI_REPLAY_CORE.UNBLOCKED.queue) do if e=='MapMenu.buttonConfirmTradeLoop' then return true end end end)()"))
        # a fleet ship's question: the scripted key press is the UI's call with this client's interaction ID
        lua.execute('''made={};QUESTION=0
          HERE=0;gate.md_media_question=function(here) return here==1 and HERE or QUESTION end   -- 1: this player's own monitor
          tools.env.RaisePlayerInteractionEvent=function(id) made[#made+1]='raise:'..tostring(id) end
          rows=run({{0,'question_look'},{1,'question_answer'}},2)
          QUESTION=4711;for _,r in ipairs(run({{0,'question_look'},{1,'question_answer'}},2)) do rows[#rows+1]=r end
          -- another player's question is none here (27 Dec: player 1's test answered player 2's pirates)
          for _,r in ipairs(run({{0,'question_look','here'},{1,'question_answer','here'}},2)) do rows[#rows+1]=r end
          HERE=12;for _,r in ipairs(run({{0,'question_look','here'},{1,'question_answer','here'}},2)) do rows[#rows+1]=r end''')
        self.assertEqual(values(g.rows), ['0 question_look true question=0 ', '1 question_answer true no_question', '0 question_look true question=4711 ',
                                          '1 question_answer true answered id=4711',
                                          '0 question_look true question=0 ', '1 question_answer true no_question',
                                          '0 question_look true question=12 ', '1 question_answer true answered id=12'])
        self.assertEqual(values(g.made), ['raise:4711', 'raise:12'])
        # a ware exchange between two ships of the player's: the other ship's buy offer takes what the first gives
        lua.execute('''made={}
          tools.env.GetWareExchangeTradeList=function(ship,other) made[#made+1]='list:'..tostring(ship)..':'..tostring(other)
            return {{id='x1',ware='ore',isbuyoffer=true,amount=500},{id='x2',ware='ore',isselloffer=true,amount=40},{id='x3',ware='ice',isbuyoffer=true,amount=9}} end
          tools.env.AddTradeToShipQueue=function(offer,ship,amount,immediate) made[#made+1]='queue:'..offer..':'..tostring(ship)..':'..amount..':'..tostring(immediate) end
          rows=run({{0,'exchange_look','aa','bb','ore'},{1,'trade_exchange','aa','bb','ore',30},{2,'trade_exchange','aa','bb','ore',-10},{3,'trade_exchange','aa','bb','silicon',5},
            {4,'hold_stock','aa','ore',50}},5)''')
        self.assertEqual(values(g.rows), ['0 exchange_look true offers=2 buy=500 sell=40 all=3 ', '1 trade_exchange true lua', '2 trade_exchange true lua', '3 trade_exchange true no_offer',
                                          '4 hold_stock true lua'])
        made = values(g.made)
        self.assertEqual(made[0], 'list:luaaa:luabb')
        self.assertIn('queue:x1:idaa:30:false', made)
        self.assertIn('queue:x2:idaa:10:false', made)
        self.assertEqual(sum(1 for x in made if x.startswith('queue:')), 2)
        # a launched deployable as the interact menu treats it
        lua.execute('''made={};ACTIVE=true;OWN='luamine'
          tools.deploy_mark=function(macro) return '4711' end
          tools.deploy_own=function(macro) if OWN then return OWN,'id4711' end end
          tools.env.GetComponentData=function(id,key) return ACTIVE end
          tools.C.ActivateObject=function(id,on) made[#made+1]='activate:'..tostring(id)..':'..tostring(on);ACTIVE=on end
          tools.C.SelfDestructComponent=function(id) made[#made+1]='destroy:'..tostring(id);OWN=nil end
          rows=run({{0,'deploy_mark','mine_macro'},{1,'deployable_look','mine_macro'},{2,'deployable_active','mine_macro',true},{3,'deployable_active','mine_macro',false},
            {4,'deployable_look','mine_macro'},{5,'deployable_destroy','mine_macro'},{6,'deployable_look','mine_macro'},{7,'deployable_active','mine_macro',true}},8)''')
        self.assertEqual(values(g.rows), ['0 deploy_mark true marked=4711', '1 deployable_look true state=ok active=true ', '2 deployable_active true already',
                                          '3 deployable_active true ffi', '4 deployable_look true state=ok active=false ', '5 deployable_destroy true ffi',
                                          '6 deployable_look true state=gone ', '7 deployable_active true gone'])
        self.assertEqual(values(g.made), ['activate:id4711:false', 'destroy:id4711'])
        # a wing's group settings and a fleet's name (the faction family's claims), a planned default order's parameter
        lua.execute('''made={}
          tools.wing_look=function(ref,group) return 'role=defence sight=true group='..group..' ' end
          for _,name in ipairs({'SetSubordinateGroupAssignment','SetSubordinateGroupAttackOnSight','SetSubordinateGroupDockAtCommander','SetSubordinateGroupReinforceFleet',
              'SetSubordinateGroupRespondToDistressCalls','SetSubordinateGroupResupplyAtFleet','SetFleetName'}) do
            tools.C[name]=function(...) local parts={name};for i=1,select('#',...) do parts[#parts+1]=tostring((select(i,...))) end;made[#made+1]=table.concat(parts,':') end
          end
          tools.env.SetOrderParam=function(ship,order,param,index,value) made[#made+1]='param:'..tostring(ship)..':'..order..':'..param..':'..tostring(index)..':'..tostring(value) end
          rows=run({{0,'wing_look','aa',2},{1,'wing_set','aa',1,'role','attack'},{2,'wing_set','aa',1,'sight',false},{3,'wing_set','aa',2,'dock',true},
            {4,'wing_set','aa',1,'reinforce',true},{5,'wing_set','aa',1,'distress',false},{6,'wing_set','aa',1,'resupply',true},{7,'fleet_name','aa','Home Fleet'},
            {8,'behaviour_param','aa',1,'ore'},{9,'behaviour_param','aa',2,{'id','s1'}},{10,'behaviour_param','aa',4,0},{11,'wing_set','aa',1,'colour','red'}},12)''')
        self.assertEqual(values(g.rows)[0], '0 wing_look true role=defence sight=true group=2 ')
        self.assertIn('wing_set colour', values(g.rows)[11])          # an unknown setting is the script's mistake
        self.assertEqual([x for x in values(g.made) if isinstance(x, str)], [
            'SetSubordinateGroupAssignment:idaa:1:attack', 'SetSubordinateGroupAttackOnSight:idaa:1:false', 'SetSubordinateGroupDockAtCommander:idaa:2:true',
            'SetSubordinateGroupReinforceFleet:idaa:1:true', 'SetSubordinateGroupRespondToDistressCalls:idaa:1:false', 'SetSubordinateGroupResupplyAtFleet:idaa:1:true',
            'SetFleetName:idaa:Home Fleet', 'param:luaaa:planneddefault:1:nil:ore', 'param:luaaa:planneddefault:2:nil:luas1', 'param:luaaa:planneddefault:4:nil:0'])
        cue = (ROOT/'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        for control in ('Marines', 'Abandoned', 'Lockbox', 'ModuleHull'):
            self.assertIn('control="\'%s\'"' % control, cue)

    def test_every_scenario_has_a_plan_for_both_clients_with_the_same_fixtures(self):
        import argparse
        lua, g = self.client()
        # the chat's ops (perfchat's lines) are the chat file's, as in a session overlay
        lua.execute((Path(__file__).resolve().parents[1] / 'tools' / 'dev' / 'native_gate_chat.lua').read_text(encoding='utf-8'))
        # ...and the inventory family's (alerts' and personnel's ops), as in a session overlay
        lua.execute((Path(__file__).resolve().parents[1] / 'tools' / 'dev' / 'native_gate_ui_inventory_core.lua').read_text(encoding='utf-8'))
        for name, scenario in action_tests.SCENARIOS.items():
            s = argparse.ArgumentParser()
            scenario.options(s)
            args = s.parse_args([])
            plans = action_tests.full_plan(scenario, args)
            self.assertEqual(len(plans), 2, name)
            fixtures = [[e for e in plan if lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL[%r]' % e[1])] for plan in plans]
            self.assertEqual(fixtures[0], fixtures[1], name)          # a fixture runs on every client at the same tick
            for plan in plans:
                chains = [e for e in plan if e[1] == 'chain']
                # one chain a client; apsteer: one a round, each at its own tick (the rounds line up on every client);
                # mapsway: one a phase step (a stand-up, a sit-down, the map), at the phases' ticks on every client
                self.assertEqual(len(chains), 1, name) if name not in ('apsteer', 'mapsway') else self.assertGreater(len(chains), 1, name)
                names = [step[0] for chain in chains for step in chain[3]]
                self.assertEqual(len(names), len(set(names)), '%s: a step name twice' % name)
                for chain in chains:
                    self.assertLessEqual(chain[0] + chain[2], (scenario.minutes * 60 + 420) * 30, name)
                # the plan is one the core takes: every op known, no fixture inside a chain
                lua.execute('X4LAN_UI_REPLAY_CORE.script(%s,0,tools)' % rig.lua(plan))

    def test_regular_readings_are_one_plan_entry(self):
        lua, g = self.client()
        lua.execute('''CARGO={ore=4}
          rows=run({{3,'every',5,14,{{'cargo','ore'},{'foot_where'}}},{8,'cargo'}},20)''')
        self.assertEqual(sorted(values(g.rows)), sorted([
            '3 every true readings=6', '3 cargo true amount=4 ware=ore wares=1 ore=4 money=123', '3 foot_where true docked=false',
            '8 cargo true wares=1 ore=4 money=123', '8 cargo true amount=4 ware=ore wares=1 ore=4 money=123', '8 foot_where true docked=false',
            '13 cargo true amount=4 ware=ore wares=1 ore=4 money=123', '13 foot_where true docked=false']))
        self.assertEqual(action_tests.watch_rows([('cargo', 'ore', 1)], 1), [(300, 'every', 300, 1649, [('cargo', 'ore', 1)])])
        self.assertEqual(action_tests.watch_rows([], 1), [])
        # the longest plan fits a Windows command line with room to spare
        import argparse
        for name, scenario in action_tests.SCENARIOS.items():
            s = argparse.ArgumentParser()
            scenario.options(s)
            self.assertLess(len(rig.lua(action_tests.full_plan(scenario, s.parse_args([])))), 20000, name)

    def test_a_fixture_is_no_step_and_the_wallet_is_a_fixture(self):
        lua, g = self.client()
        with self.assertRaises(Exception):
            lua.execute('''run({{0,'chain',10,{{'kit','op','dock_kit',1}}}},5)''')
        with self.assertRaises(Exception):
            lua.execute('''run({{0,'chain',10,{{'x','sometimes','cargo'}}}},5)''')
        lua.execute('''rows=run({{3,'wallet',50000}},5)''')
        self.assertEqual(values(g.calls)[-1], 'X4LAN_UiReplay:Wallet:50000')
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL.wallet'))
        cue = (ROOT/'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        self.assertIn('control="\'Wallet\'"', cue)
        self.assertIn('<reward_player money="(event.param3.$credits)Cr"/>', cue)

    # Own companies (--mode factions): the fleet fixture hands its ships to `player`, slot 1's company there, so player 2's
    # fleettrade freighter was player 1's and its trade order was refused not_owner on both clients (run ftr2, 10 Dec).
    def factions(self, scenario, mode='factions', **more):
        s = argparse.ArgumentParser()
        scenario.options(s)
        args = s.parse_args([])
        args.mode = mode
        for key, value in more.items():
            setattr(args, key, value)
        return action_tests.full_plan(scenario, args)

    def test_factions_hands_each_players_fleet_ship_to_its_own_company(self):
        ft = action_tests.FleetTrade
        plans = self.factions(ft)
        own = [[e for e in plan if e[1] == 'own_slot'] for plan in plans]
        self.assertEqual(own, [[(20, 'own_slot', ft.SHIPS[2], 2)]] * 2)            # every client's plan, the same tick
        chains = [e[0] for plan in plans for e in plan if e[1] == 'chain']
        self.assertLess(20, min(chains))                                          # before any chain step
        self.assertEqual([e for plan in self.factions(ft, 'coop') for e in plan if e[1] == 'own_slot'], [])   # one company: none
        # a caller's --set of the fleet replaces the scenario's: only the ships it lists
        self.assertEqual([e for plan in self.factions(ft, set=["native_gate_ui_replay_fleet={'%s'}" % ft.SHIPS[1]]) for e in plan
                          if e[1] == 'own_slot'], [])
        # the other scenarios with fleet ships of player 2 (orders, exchange, the trade loop...) as well
        for name in ('orders', 'exchange', 'tradeloop', 'storage', 'wing', 'crew', 'personnel'):
            rows = [e for e in self.factions(action_tests.SCENARIOS[name])[0] if e[1] == 'own_slot']
            self.assertTrue(rows and all(e[3] == 2 for e in rows), name)

    def test_factions_own_fleet_ships_for_slots_3_and_8(self):
        class Fleet:
            name = 'fleet8'
            SHIPS = {1: '00000000000000a1', 2: '00000000000000a2', 3: '00000000000000a3', 8: '00000000000000a8'}
            OTHER = {3: '00000000000000ff'}                   # not in the fleet: not the fixture's to hand over
            sets = ("native_gate_ui_replay_fleet={'%s'}" % "','".join(SHIPS.values()),)

            @staticmethod
            def options(s):
                pass

            @staticmethod
            def watch(a):
                return []

            @staticmethod
            def plan(a):
                return [[(60, 'chain', 100, [])] for k in action_tests.PLAYERS]
        try:
            action_tests.set_players(8)
            plans = self.factions(Fleet, minutes=1)
        finally:
            action_tests.set_players(2)
        rows = [e for e in plans[0] if e[1] == 'own_slot']
        self.assertEqual(rows, [(20, 'own_slot', Fleet.SHIPS[k], k) for k in (2, 3, 8)])
        self.assertTrue(all([e for e in plan if e[1] == 'own_slot'] == rows for plan in plans))

    def test_the_own_slot_fixture_hands_a_saved_ship_to_the_company_of_a_slots_ship(self):
        lua, g = self.client()
        lua.execute('''tools.env.AddUITriggeredEvent=function(screen,control,v) calls[#calls+1]=screen..':'..control..':'..tostring(v.ship)..':'..tostring(v.like) end
          rows=run({{20,'own_slot','00000000000a16fe',2},{21,'own_slot','00000000000a16fe',8},{22,'own_slot','00000000000a16fe','000000000002e020'}},25)''')
        self.assertEqual(values(g.calls), ['X4LAN_UiReplay:OwnLike:lua00000000000a16fe:ship2', 'X4LAN_UiReplay:OwnLike:lua00000000000a16fe:ship8',
                                           'X4LAN_UiReplay:OwnLike:lua00000000000a16fe:lua000000000002e020'])   # a saved ship as the pattern: its faction
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL.own_slot'))
        cue = (ROOT/'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        self.assertIn('control="\'OwnLike\'"', cue)
        self.assertIn('<set_owner object="$ship" faction="$like.owner" overridenpc="true"/>', cue)
        # as X4's boarding and its missions do it: the people aboard keep their company; the ship may be a slot's own
        lua.execute('''calls={};rows=run({{20,'own_given','00000000000a16fe','000000000002e020'},{21,'own_given',1,'000000000002e020'}},25)''')
        self.assertEqual(values(g.calls), ['X4LAN_UiReplay:OwnGiven:lua00000000000a16fe:lua000000000002e020',
                                           'X4LAN_UiReplay:OwnGiven:ship1:lua000000000002e020'])
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL.own_given'))
        self.assertIn('<set_owner object="$ship" faction="$like.owner"/>', cue)
        # every scenario's factions plan is one the core takes, its fixtures the same in every client's plan
        lua.execute((ROOT/'tools/dev/native_gate_chat.lua').read_text(encoding='utf-8'))
        lua.execute((ROOT/'tools/dev/native_gate_ui_inventory_core.lua').read_text(encoding='utf-8'))
        for name, scenario in action_tests.SCENARIOS.items():
            plans = self.factions(scenario)
            fixtures = [[e for e in plan if lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL[%r]' % e[1])] for plan in plans]
            self.assertEqual(fixtures[0], fixtures[1], name)
            if any(e[1] == 'own_slot' for e in plans[0]):
                lua.execute('X4LAN_UI_REPLAY_CORE.script(%s,0,tools)' % rig.lua(plans[0]))

    def test_map_budget_opens_only_one_map_and_compares_sorted_station_storage(self):
        a = SimpleNamespace(ticks=501)
        scenario = action_tests.SCENARIOS['mapbudget']
        self.assertEqual(scenario.watch(a), [('stations_cargo',)])
        self.assertEqual([s[2] for s in scenario.chain(1, a) if s[0].startswith('held') and s[1] == 'wait'], [250, 251])
        self.assertEqual([s[1] for s in scenario.chain(2, a)], ['wait'])
        lua, g = self.client()
        lua.execute('''
          local core=X4LAN_UI_REPLAY_CORE
          local map={holomap=31}
          map.buttonToggleObjectList=function(tab) map.infoTableMode=tab end
          core.own_station=function() return 'Z1' end
          local env={ConvertIDTo64Bit=function() return 71 end,
                     GetContainedStationsByOwner=function() return {'Z1','A2'} end,
                     GetComponentData=function(s,k)
                       if k=='idcode' then return s end
                       if s=='Z1' then return {ore=7,energycells=3} end
                     end}
          local c={SetFocusMapComponent=function(m,id,p) assert(m==31 and id==71 and p) end,
                   SetMapTargetDistance=function(m,d) assert(m==31 and d==8000) end,
                   SetSelectedMapComponent=function(m,id) assert(m==31 and id==71) end}
          local tools={menu=function() return map end,env=env,C=c,gate=gate}
          local ops=core.script({{0,'map_station',8000},{1,'stations_cargo'}},40,tools)
          station_result=ops[40][1].call()
          inventory_result=ops[41][1].call()
        ''')
        self.assertEqual(g.station_result, 'station=Z1 distance=8000 tab=propertyowned selected=true')
        self.assertEqual(g.inventory_result, 'stations=2 A2/empty Z1/energycells=3,ore=7')

    def test_lift_group_shows_both_lists_and_keeps_the_control_switches_independent(self):
        lua, g = self.client()
        lua.execute('''
          tools.elev_ships={[2]='741'}
          tools.env.ConvertStringTo64Bit=tonumber
          tools.env.GetComponentData=function() return true end
          gate.ui_compslot_part=function(id,name)
            assert(id==741 and name=='platform')
            return 'p1=3 s2=4'
          end
          gate.ui_compslot_group=function(id,name)
            assert(id==741 and name=='platform')
            return 'g=7 p1:A00001000=3/0/1/0 s2:B00001001=4/0/0/0'
          end
          gate.ui_compslot_group_rest=function(a,b) return a..':'..b end
          rows=run({{0,'part_look','elev:2',1,'platform'},{1,'group_rest',0,1},
                    {2,'group_rest',1,0},{3,'group_rest'}},3)
        ''')
        rows = values(g.rows)
        self.assertIn('platform p1=3 s2=4 grp=[g=7 p1:A00001000=3/0/1/0 s2:B00001001=4/0/0/0]', rows[0])
        self.assertEqual([row.split('result=')[-1] for row in rows[1:]], ['0:1', '1:0', '1:1'])

    def test_a_walker_goes_back_to_its_own_ship_on_the_other_clients_only(self):
        lua, g = self.client()
        lua.execute('''
          asked={}
          gate.ui_compslot_walk_back=function(slot) asked[#asked+1]=slot;return (slot==2 and '1' or '0')..' 3/2/0' end
          tools.own_slot=1
          rows=run({{0,'walk_back',2},{1,'seat_walked'}},1)
          tools.own_slot=2
          own=run({{0,'walk_back',2}},0)
        ''')
        self.assertEqual(values(g.rows), ['0 walk_back true walk_back moved=1', '1 seat_walked true seat_walked=3/2/0'])
        self.assertEqual(values(g.own), ['0 walk_back true walk_back own'])
        self.assertEqual(values(g.asked), [2, 0])


class SeatWalkedTests(unittest.TestCase):
    def report(self, far, near, ships=('11', '22')):
        """The scenario's checks that failed; far, near: the counters of player 1's and player 2's client."""
        def client(counts, moved, last):
            looks = [(500, True, 'state=ok ship=11 owner=player'), (9000, True, 'state=ok ship=%s owner=player' % last)]
            return {'steps': {name: [{'tick': 1, 'n': 1, 'at': 1, 'ok': True, 'text': text}] for name, text in (
                        ('dock', 'docked'), ('goto', 'goto_ship result=sent'), ('undocked', 'docked=false'))},
                    'ops': {'walk_back': [(600, True, moved)], 'seat_walked': [(9000, True, 'seat_walked=' + counts)], 'ship_look': looks}}
        failed = []
        check = lambda name, ok, detail: None if ok else failed.append(name)
        action_tests.SeatWalked.report(check, {1: client(far, 'walk_back moved=1', ships[0]),
                                               2: client(near, 'walk_back own', ships[1])}, None)
        return failed

    def test_the_report_wants_both_clients_to_seat_the_player_in_the_second_ship(self):
        self.assertEqual(self.report('2/1/0', '2/0/0', ('22', '22')), [])
        self.assertEqual(self.report('0/0/0', '0/0/0', ('11', '22')), ['clicks', 'brought', 'same_ship'])
        self.assertEqual(self.report('2/1/1', '2/0/0', ('22', '22')), ['clicks'])


STOCK_UI = ROOT.parent/'x4-re/gamelua/08/ui/addons'
MENU_FILES = {'InteractMenu': 'ego_interactmenu/menu_interactmenu.lua', 'MapMenu': 'ego_detailmonitor/menu_map.lua'}


class HandFlownTests(unittest.TestCase):
    """The op hand_at: a ship flown by hand at a gate, by the stick's two axes alone."""
    # One sector with a gate 9 km ahead and 1 km up, another behind it. The ship flies 300 m/s, turns 1 radian a second at a full
    # stick, six ticks late as over a line; TURNS says which way an axis turns it. SHIP: place, yaw, pitch.
    WORLD = r'''
      TURNS,STICK,LATER,TIME,DT,HIGHWAY,HERE={1,1},{0,0},{},0,0.05,nil,'one'
      SHIP={0,0,0,0,0};GATE={0,1000,9000}
      gate.pilot_stock_inject=function(kind,id,v) INJECTED=(INJECTED or 0)+1;LATER[#LATER+1]={TIME+6*DT,id,v};return 1 end
      tools.saved_id=function(s) return s end
      tools.saved_lua=function(s) return s end
      tools.C.GetPlayerOccupiedShipID=function() return 77 end
      tools.C.GetCurrentGameTime=function() return TIME end
      tools.C.GetObjectPositionInSector=function() return {x=SHIP[1],y=SHIP[2],z=SHIP[3]} end
      tools.C.GetPositionalOffset=function()
        local x,y,z,a,b=GATE[1]-SHIP[1],GATE[2]-SHIP[2],GATE[3]-SHIP[3],SHIP[4],SHIP[5]
        x,z=x*math.cos(a)-z*math.sin(a),x*math.sin(a)+z*math.cos(a)
        return {x=x,y=y*math.cos(b)-z*math.sin(b),z=y*math.sin(b)+z*math.cos(b)}
      end
      tools.env.ConvertStringToLuaID=function(s) return 'ship' end
      tools.env.GetContextByClass=function(x,class) if class=='highway' then return x=='ship' and HIGHWAY or nil end;return x=='ship' and HERE or 'one' end
      tools.env.GetComponentData=function(x) return x end
      function world()
        TIME=TIME+DT
        while LATER[1] and LATER[1][1]<=TIME+1e-6 do local l=table.remove(LATER,1);STICK[l[2]]=l[3] end
        SHIP[4],SHIP[5]=SHIP[4]+STICK[1]*TURNS[1]*DT,math.max(-1.5,math.min(1.5,SHIP[5]+STICK[2]*TURNS[2]*DT))
        local v,c=300*DT,math.cos(SHIP[5])
        SHIP[1],SHIP[2],SHIP[3]=SHIP[1]+v*c*math.sin(SHIP[4]),SHIP[2]+v*math.sin(SHIP[5]),SHIP[3]+v*c*math.cos(SHIP[4])
        if HERE=='one' and math.abs(SHIP[3]-GATE[3])<v and math.abs(SHIP[1]-GATE[1])<300 and math.abs(SHIP[2]-GATE[2])<300 then HERE='two' end
      end
      function fly(steps,ticks)
        local by=X4LAN_UI_REPLAY_CORE.script({{0,'chain',ticks,steps}},0,tools)
        local rows={}
        for t=0,ticks do
          world()
          for _,e in ipairs(by[t] or {}) do
            local ok,result=pcall(e.call)
            if not ok or result~=nil then rows[#rows+1]=t..' '..tostring(ok)..' '..tostring(result) end
          end
        end
        return rows
      end
    '''

    def fly(self, before, steps, ticks=6000):
        lua, g = ChainTests.client(self)
        lua.execute(self.WORLD + before)
        lua.execute('rows=fly({%s},%d)' % (steps, ticks))
        return g, '\n'.join(values(g.rows))

    def test_the_stick_brings_the_ship_through_the_gate_whichever_way_the_axes_turn_it(self):
        for turns in ('{1,1}', '{1,-1}', '{-1,1}', '{-1,-1}'):
            with self.subTest(turns=turns):
                g, text = self.fly('TURNS=%s SHIP[4]=0.9 ' % turns, "{'in','try','^there',1,3000,'hand_at','gate',{}}")
                self.assertRegex(text, r'step=in n=1 at=\d+ ok=true there through t=[\d.]+ sector=two v=\d+')
                self.assertIn('chain_end ok=true', text)
                self.assertLess(g.INJECTED, 400)           # the stick, not a stream: a person's record

    def test_it_turns_away_before_the_gate_flies_off_and_comes_back(self):
        loop = ("{'at1','try','^there',1,3000,'hand_at','gate',{within=1500}},{'off1','try','^there',1,3000,'hand_at','gate',{to='off',sec=25}},"
                "{'at2','try','^there',1,3000,'hand_at','gate',{sec=5}}")
        g, text = self.fly('TURNS={1,-1} ', loop)
        self.assertRegex(text, r'step=at1 n=1 at=\d+ ok=true there near .* d=1[45]\d\d ')
        self.assertRegex(text, r'step=off1 n=2 at=\d+ ok=true there far .* d=7[56]\d\d ')
        self.assertRegex(text, r'step=at2 n=3 at=\d+ ok=true there near .* d=1[45]\d\d ')
        self.assertNotIn('through', text)
        self.assertEqual(values(g.STICK), [0, 0])          # let go at the end of each: it flies straight on

    def test_it_misses_the_gate_by_as_much_as_it_is_told(self):
        g, text = self.fly('', "{'by','try','^there',1,3000,'hand_at','gate',{side=2000}}")
        miss = re.search(r'there past .* d=(\d+) ', text)
        self.assertGreater(int(miss.group(1)), 900, text)
        self.assertEqual(g.HERE, 'one')

    def test_looking_on_and_riding_a_highway_touch_no_stick(self):
        g, text = self.fly('SHIP[5]=0.1 ', "{'see','try','^there',1,3000,'hand_at','gate',{to='see',within=3000}}")
        self.assertRegex(text, r'step=see n=1 at=\d+ ok=true there near ')
        self.assertIsNone(g.INJECTED)
        g, text = self.fly("HIGHWAY='hw' local w=world world=function() w();if TIME>5 then HIGHWAY=nil end end ",
                           "{'in','try','^there',1,30,'hand_at','gate',{}},{'ride','try','^there',1,3000,'hand_at','gate',{to='ride'}}")
        self.assertRegex(text, r'step=in n=1 at=1 ok=true there through .* highway=hw')
        self.assertRegex(text, r'step=ride n=2 at=9\d|step=ride n=2 at=10\d')
        self.assertIsNone(g.INJECTED)


class ElevatorTests(unittest.TestCase):
    def options(self, *args):
        parser = argparse.ArgumentParser()
        action_tests.Elevator.options(parser)
        return parser.parse_args(args)

    def test_both_clients_use_the_same_control_setting_and_only_the_rider_walks_back(self):
        opts = ('--alone', '--rider', '2', '--back', '--walkoff', '-0.67', '-0.19', '--wait-on', '240')
        for control in (False, True):
            a = self.options(*opts, *(['--control'] if control else []))
            first, second = action_tests.Elevator.plan(a)
            for plan in (first, second):
                self.assertEqual([step for step in plan if step[1] == 'group_rest'],
                                 [(35, 'group_rest', 0, 0)] if control else [])
                self.assertTrue(any(step[1] == 'every' and ('foot_where',) in step[4] for step in plan))
            self.assertEqual(first[-1][-1], [('idle', 'wait', 60)])
            ride = second[-1][-1]
            self.assertIn(('reon_rest1', 'wait', 240), ride)
            self.assertEqual([step[0] for step in ride if step[1:3] == ('op', 'part_press')], ['down1', 'up1'])

    def test_guest_return_ride_requires_two_metres_of_rise_from_the_press(self):
        a = self.options('--alone', '--rider', '2', '--back')
        client = {'ops': {'foot_where': [(990, True, 'where room=cockpit room_attn=3')]},
                  'steps': {'down1': [{'ok': True, 'at': 100, 'tick': 100, 'text': 'result=sent'}],
                            'up1': [{'ok': True, 'at': 1000, 'tick': 1000, 'text': 'result=sent'}]}}
        for final, expected in [(2.0, True), (1.99, False), (-3.0, False)]:
            with self.subTest(final=final):
                check = mock.Mock()
                readings = {t: 'part_look ship=741 s2=0/%s/1' % y
                            for t, y in [(90, 3), (300, 0), (990, 0), (1200, final), (1620, 4)]}
                action_tests.Elevator.report_back(check, {2: client}, a, readings, re, [2])
                results = {name: ok for name, ok, _ in (call.args for call in check.call_args_list)}
                self.assertTrue(results['pressed_down'] and results['carried_down'])
                self.assertEqual(results['carried_up_2m'], expected)


class OpenEntryTests(unittest.TestCase):
    """The stock menu entries a session leaves open to a person (K.UNBLOCKED): read against the stock menus."""

    @unittest.skipUnless(STOCK_UI.is_dir(), 'x4-re stock UI scripts not at hand')
    def test_every_open_order_entry_makes_only_calls_the_replay_captures(self):
        lua, _ = uirep.client()
        entries = [e for family in lua.eval('X4LAN_UI_REPLAY_CORE.UNBLOCKED').values() for e in family.values()]
        # what an order entry may call: reads, and the calls the orders family captures
        allowed = {'IsOrderSelectableFor', 'IsComponentClass', 'GetWareCapacity', 'RemoveAllOrders2', 'CreateOrder'}
        seen = 0
        for entry in entries:
            menu, name = entry.split('.')
            if menu not in MENU_FILES:
                continue          # a hotkey
            text = (STOCK_UI/MENU_FILES[menu]).read_text(encoding='utf-8', errors='replace')
            body = re.search(r'\nfunction menu\.' + name + r'\((.*?)\)\n(.*?)\nend\n', text, re.S)
            self.assertIsNotNone(body, entry)
            if not name.startswith('order'):
                continue          # the queue editor's rows and the trade Confirm: their own families' tests
            calls = set(re.findall(r'\bC\.(\w+)\(', body.group(2))) | set(re.findall(r'(?<![\w.:])(CreateOrder\d?|SetOrderParam|AddTradeToShipQueue|SignalObject)\(', body.group(2)))
            self.assertLessEqual(calls, allowed, entry)
            seen += 1
        self.assertGreaterEqual(seen, 28)
        # the two functions named order... that order nothing are never blocked (the probe's ORDER_LOCAL)
        probe = (ROOT/'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn("local ORDER_LOCAL={MapMenu={orderAmountHelper=true},InteractMenu={orderIconText=true}}", probe)
        for menu, name in (('MapMenu', 'orderAmountHelper'), ('InteractMenu', 'orderIconText')):
            text = (STOCK_UI/MENU_FILES[menu]).read_text(encoding='utf-8', errors='replace')
            body = re.search(r'\nfunction menu\.' + name + r'\((.*?)\)\n(.*?)\nend\n', text, re.S).group(2)
            self.assertEqual(re.findall(r'\bC\.(\w+)\(', body), [], name)          # no engine call at all



def rows_of(steps, slot):
    """Log rows of a finished trade chain."""
    out, n = [], 0
    for name, text in steps:
        n += 1
        out.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s scope=1' % (100 + n * 10 + slot, name, n, n * 10, text))
    out.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=chain_end ok=true steps=19/19 scope=1' % (400 + slot))
    return out


class ReportTests(unittest.TestCase):
    STEPS = [('dock_buy', 'docked after=1900 asked=1'), ('at_buy', 'player=1 station=500 docked=true'),
             ('entry_trade', 'open why=shared entry=MapMenu.buttonConfirmTrade'), ('offer_buy', 'offers=1 sell=19.78/22280 money=60000'),
             ('cargo_before', 'amount=0 ware=foodrations wares=0 money=60000'), ('buy', 'lua'),
             ('bought', 'amount=20 ware=foodrations wares=1 foodrations=20 money=59604.4'), ('undock', 'ok'), ('undocked', 'player=1 station=0 docked=false'),
             ('dock_sell', 'docked after=800 asked=1'), ('at_sell', 'player=1 station=600 docked=true'), ('offer_sell', 'offers=1 buy=18.69/2562 money=59208.8'),
             ('sell', 'lua'), ('sold', 'amount=0 ware=foodrations wares=0 money=59582.6')]
    MONEY = ['UI_TRADE_MONEY tick=1 UITRADE_1:1000000,n;0;0', 'UI_TRADE_MONEY tick=21 UITRADE_1:1000000,1000000;0;0', 'UI_TRADE_MONEY tick=45 UITRADE_1:6000000,6000000;0;0',
             'UI_TRADE_MONEY tick=2100 UITRADE_1:5960440,5960440;0;0', 'UI_TRADE_MONEY tick=2130 UITRADE_1:5920880,5920880;0;0',
             'UI_TRADE_MONEY tick=3300 UITRADE_1:5958260,5958260;0;0', 'UI_TRADE_MONEY tick=3330 UITRADE_1:5995640,5995640;0;0']
    APPLIED = ['UI_REPLAY_APPLIED tick=%d slot=%d op=88 result=applied what=AddTradeToShipQueue' % x for x in ((2100, 1), (2130, 2), (3300, 1), (3330, 2))]

    def logs(self, tmp, change=None):
        paths = []
        for k in (1, 2):
            lines = rows_of(self.STEPS, k) + ['[X4LAN] NATIVE_GATE ' + x for x in self.MONEY + self.APPLIED]
            lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 3, 1799, 1800)]          # to the first capture of the world
            # the watch: both players' holds read on this client at the same ticks (not in the presentation scope)
            lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=cargo ok=true result=amount=%d ware=foodrations wares=0 money=60000' % (t, n)
                      for t in (340, 640) for n in (0, 20)]
            if change:
                lines = change(k, lines)
            path = Path(tmp)/('c%d.log' % k)
            path.write_text('\n'.join(lines), encoding='utf-8')
            paths.append(path)
        return paths

    def args(self):
        t = action_tests.Trade
        return SimpleNamespace(buy_station=t.BUY, sell_station=t.SELL, ware=t.WARE, amount=t.AMOUNT, credits=t.CREDITS, by='calls')

    def failed(self, change=None):
        import contextlib
        import io
        with tempfile.TemporaryDirectory() as tmp:
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                n = action_tests.report(action_tests.Trade, self.logs(tmp, change), None, self.args())
            return n, out.getvalue()

    def test_a_clean_trade_run_passes_every_check(self):
        n, text = self.failed()
        self.assertEqual(n, 0, text)
        self.assertIn('the fixture paid 50000 Cr at tick 45; then -395.60 Cr at tick 2100, -395.60 Cr at tick 2130, +373.80 Cr at tick 3300, +373.80 Cr at tick 3330', text)
        self.assertIn('the 4 trade calls ran on both clients at the same ticks', text)

    def test_the_research_report_wants_no_notice_no_flash_the_shared_list_and_the_end_on_every_client(self):
        """research (10 Dec, the owner's two-PC game): player 1 then player 2 at the shared headquarters. Fails on a
        guard refusal that tells the player (UpdateProduction without quiet=1), on a menu that lost the research from
        its running list right after Start (the "research complete" flash), on a later player's menu without the
        earlier research, and on research counts that differ between the clients or did not grow by the starts."""
        import contextlib
        import io
        def steps(k, ware, flash=False, earlier=''):
            look = 'modules=2 free=true running=%s done=3/20 first=research_a listed=%s'
            return [('research_begin', 'researched=5 running=0 hqs=1'),
                    ('research', look % (earlier + ':producing,-:empty' if earlier else '-:empty,-:empty', earlier or '-')),
                    ('research_go', 'started=%s module=77 time=600 resources=0' % ware),
                    ('research_now', look % (ware + ':producing', '-' if flash else ware)),
                    ('research_after', look % (ware + ':producing', ware)), ('research_give', 'wares=' + ware),
                    ('research_closed', 'shown=false'), ('research_end', 'researched=7 running=0 hqs=1')]

        def run(change=None, notice=False):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    s = steps(k, 'research_%s' % 'xy'[k - 1], earlier='research_x' if k == 2 else '')
                    lines = rows_of(change(k, s) if change else s, k)
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    lines += ['[X4LAN] NATIVE_GATE UI_GUARD_REFUSED tick=520 op=UpdateProduction group=build' + ('' if notice and k == 1 else ' quiet=1')]
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(action_tests.Research, paths, None, SimpleNamespace(players='1,2', complete=True, mode='coop'))
                return n, out.getvalue()
        n, text = run()
        self.assertEqual(n, 0, text)
        self.assertIn("research count per client (before, after; 2 started): {1: (5, 7), 2: (5, 7)}", text)
        n, text = run(notice=True)
        self.assertEqual(n, 1, text)
        self.assertIn("no_notice FAIL player 1's guard refusals that tell the player: {'UpdateProduction (build)': 1}", text)
        n, text = run(lambda k, s: [(a, b.replace('listed=research_y', 'listed=-')) if a == 'research_now' else (a, b) for a, b in s])
        self.assertEqual(n, 1, text)
        self.assertIn("no_flash  FAIL player 2's menu lists research_y as running 10 ticks after Start", text)
        n, text = run(lambda k, s: [(a, b.replace('research_x:producing,', '')) if a == 'research' else (a, b) for a, b in s])
        self.assertEqual(n, 1, text)
        self.assertIn("shared    FAIL player 2's menu before its own Start", text)
        n, text = run(lambda k, s: [(a, b.replace('researched=7', 'researched=6')) if a == 'research_end' and k == 2 else (a, b) for a, b in s])
        self.assertEqual(n, 1, text)
        self.assertIn('completed FAIL research count per client (before, after; 2 started): {1: (5, 7), 2: (5, 6)}', text)

    def test_a_refused_apply_is_no_replayed_call(self):
        # run ftr2 (10 Dec): slot 2's trade orders refused not_owner on both clients read as replayed calls
        def refused(k, lines):
            return [x.replace('slot=2 op=88 result=applied what=AddTradeToShipQueue', 'slot=2 op=88 result=refused what=AddTradeToShipQueue not_owner')
                    for x in lines]
        n, text = self.failed(refused)
        self.assertGreater(n, 0, text)
        self.assertNotIn('the 4 trade calls ran on both clients at the same ticks', text)
        with tempfile.TemporaryDirectory() as tmp:
            c = action_tests.parse(self.logs(tmp, refused)[1])
        self.assertEqual(c['applied'], [(2100, 1, 'AddTradeToShipQueue'), (3300, 1, 'AddTradeToShipQueue')])
        self.assertEqual(c['unapplied'], [(2130, 2, 'AddTradeToShipQueue', 'not_owner'), (3330, 2, 'AddTradeToShipQueue', 'not_owner')])

    def test_the_interact_report_reads_each_players_own_menu(self):
        import contextlib
        import io
        own = 'shown=true mode=cockpit context=nil ship=%d own=true'
        steps = {k: [('tab', 'pressed opens=DockedMenu'), ('open', own % (1000 + k)), ('assist_off', 'assist=false'),
                     ('maptab', 'pressed opens=DockedMenu'), ('open2', own % (1000 + k)), ('back', 'back to=DockedMenu'),
                     ('open3', own % (1000 + k)), ('assist_on', 'assist=true'), ('other', 'gave_up')] for k in (1, 2)}

        def run(change=None):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    lines = rows_of(change(k, steps[k]) if change else steps[k], k)
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    lines += ['[X4LAN] NATIVE_GATE UI_DOCKED_MENU kept=0 passed=0 person=1 via=tab'] if k == 2 else []
                    lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=ship_look ok=true result=ship=%d at=1/2/3' % (t, s) for t in (340, 640) for s in (1, 2)]
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(action_tests.Interact, paths, None, SimpleNamespace())
                return n, out.getvalue()
        n, text = run()
        self.assertEqual(n, 0, text)
        self.assertIn('client 2: UI_DOCKED_MENU kept=0 passed=0 person=1 via=tab', text)
        # the menu was slot 1's ship on client 2, or client 1 showed a dock menu while player 2 used its own
        n, text = run(lambda k, s: [(a, b.replace('own=true', 'own=false') if a == 'open2' and k == 2 else b) for a, b in s])
        self.assertEqual(n, 1, text)
        self.assertIn("opened    FAIL player 2: Ship Interactions for its own ship from the map's tabs", text)
        n, text = run(lambda k, s: s[:-1] + [('other', 'shown=true mode=cockpit context=nil ship=1002 own=false')] if k == 1 else s)
        self.assertEqual(n, 1, text)
        self.assertIn("own       FAIL player 1's client kept its dock menu closed while the other player used its own (shown=true", text)
        self.assertIn("own       ok   player 2's client kept its dock menu closed while the other player used its own (watched 1200 ticks)", text)

    def test_the_getupkey_report_wants_the_key_on_foot_to_do_nothing_for_every_player(self):
        import contextlib
        import io

        def where(k, occupied):
            return 'player=%d container=%d occupied=%d controlled=%d room=9' % (k, 500 + k, occupied, occupied)

        def steps(k, toggled):
            ship, suit = 500 + k, 700 + k
            return [('up', where(k, 0)), ('still_up', where(k, ship if toggled else 0)),
                    ('sit_down', 'seat_look result=clicked how=local seat=con_seat after=40 | suit_seat clicked how=local'
                     if k != 3 else 'seat_look result=no_seat how=nil seat=- after=1328'),
                    ('sit_menu', 'seat_menu result=performed answer=true ship=%d connection=connection19' % ship if k == 3 else 'seat_menu result=seated'),
                    ('sit_menu2', 'seat_menu result=performed answer=true ship=%d connection=connection19' % ship if k == 3 else 'seat_menu result=seated'),
                    ('sit_menu3', 'seat_menu result=seated'),
                    ('seated', where(k, ship)), ('up2', where(k, 0)), ('suit', 'zone=1'), ('in_suit', where(k, suit)),
                    ('back', where(k, ship))]

        def run(toggled=(), keys=4, banner=()):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2, 3):
                    lines = rows_of(steps(k, k in toggled), k)
                    lines.append('[X4LAN] NATIVE_GATE PILOT_STOCK_STATUS stock=replay foot_slots=walking stand_seed=1/0/0/1/1 seat_clicks=2 walk_keys=%d' % keys)
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_STATUS tick=2400 ui_replay=live length_refused=orders:0 seat_banner=%d' % (k in banner))
                    if k in banner:
                        lines.append('[X4LAN] NATIVE_GATE UI_SEAT_HINT tick=2310 slot=%d' % k)
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                clients = {k: action_tests.parse(path) for k, path in zip((1, 2, 3), paths)}
                check = action_tests.Checks()
                out = io.StringIO()
                action_tests.set_players(3)
                try:
                    with contextlib.redirect_stdout(out):
                        action_tests.GetUpKey.report(check, clients, SimpleNamespace(clients=3))
                        action_tests.GetUpKey.logs_report(check, paths, SimpleNamespace(clients=3))
                finally:
                    action_tests.set_players(2)
                return check.failed, out.getvalue()

        n, text = run()
        self.assertEqual(n, 0, text)
        self.assertIn('key_on_foot ok   player 3: the key again while standing, still on foot: occupied=0', text)
        self.assertIn('suit      ok   player 2: out in its suit (occupied=702', text)
        self.assertIn('sat       ok   player 3: sat down by the seat (menu x2)', text)   # an NPC pilot in the chair: two clicks
        self.assertIn('walk_keys ok   every client the same: 4 presses of players 2..N on foot ignored and at least 2 seat clicks', text)
        self.assertIn('sat       ok   player 2: sat down by the seat (click)', text)
        n, text = run(toggled=(2, 3), keys=2)      # the trigger audit of 4 Dec: the key sat players 2 and 3 down
        self.assertEqual(n, 3, text)
        self.assertIn('key_on_foot FAIL player 2: the key again while standing, still on foot: occupied=502', text)
        self.assertIn('key_on_foot ok   player 1:', text)
        n, text = run(banner=(2,))      # 0.27.2 live (owner 18 Dec): our chair info line instead of X4's own label
        self.assertEqual(n, 1, text)
        self.assertIn('no_banner FAIL player 2: no chair info line of ours (1 UI_SEAT_HINT rows from tick 2310; status seat_banner=1)', text)
        self.assertIn('no_banner ok   player 3:', text)

    def test_suit_floor_checks_both_fighters_even_when_only_the_host_leaves(self):
        scenario = action_tests.SCENARIOS['suitfloor']
        args = SimpleNamespace(who='1', apart=False)
        plans = scenario.plan(args)
        self.assertEqual([sum(op[1] == 'suit_home' for op in plan) for plan in plans], [2, 0])
        with tempfile.TemporaryDirectory() as tmp:
            paths = []
            for k in (1, 2):
                steps = []
                for _, name in scenario.LOOKS:
                    suit = k == 1 and name.startswith('away')
                    container = 10 if suit else k
                    seat = container if suit or name in ('seat', 'sat', 'sat2') else 0
                    steps.append((name, 'container=%d occupied=%d controlled=%d room=%d' % (container, seat, seat, container + 20)))
                path = Path(tmp) / ('p%d.log' % k)
                foot = ['NATIVE_GATE RENDER_FOOT_ROW tick=%d kind=step m=carry j%d=0:1' % (t, 3-k) for t in range(140, 223)]
                path.write_text('\n'.join(rows_of(steps, k) + foot + ['NATIVE_GATE RENDER_DISPLAY tick=3600 walk=1/1750/2900/0/0/0']))
                paths.append(path)

            def failures():
                checks = action_tests.Checks()
                clients = {k: action_tests.parse(path) for k, path in enumerate(paths, 1)}
                with mock.patch('builtins.print'):
                    scenario.report(checks, clients, args)
                    scenario.logs_report(checks, paths, args)
                return checks.failed

            self.assertEqual(failures(), 0)
            paths[1].write_text(paths[1].read_text().replace('2900/0/0/0', '2900/0/63/0'))
            self.assertEqual(failures(), 1)  # the other player's floor disappeared
            paths[0].write_text(paths[0].read_text().replace('container=10', 'container=1'))
            self.assertEqual(failures(), 3)  # neither suit trip happened
            paths[0].write_text(paths[0].read_text().replace('j2=0:1', 'j2=0:0'))
            self.assertEqual(failures(), 6)  # all three on-foot observations failed for player 2

    def test_the_apart_report_wants_the_hull_and_the_floor_for_each_player(self):
        import contextlib
        import io

        def steps(k, through=False):
            out = ([('arrived', 'sector=cluster_08_sector001 zone=z pos=1,2,3 speed=0')] if k == 1 else [('here', 'sector=cluster_14_sector001')])
            ds = (700, 650, 500, 300, 120, 90, 200, 600) if through else (700, 650, 500, 420, 400, 405, 402, 401)
            out += [('ram_d0', 'd=700 speed=0 hull=100 shield=100')]
            out += [('ram', 'd=%d speed=%d hull=100 shield=100' % (d, 0 if i == 0 else 90)) for i, d in enumerate(ds)]
            out += [('ram_end', 'd=%d speed=0 hull=100 shield=90' % ds[-1]), ('dock', 'docked after=900'),
                    ('seat', 'player=%d room=%d station=0 docked=true' % (k, 0x3d730 + k)),
                    ('out', 'player=%d room=%d station=4321 docked=true' % (k, 0x6dce4)),
                    ('still', 'player=%d room=%d station=4321 docked=true' % (k, 0x6dce4))]
            return out

        def figures(k, fall=False):
            rows = ['[Scripts] 1.0 *** Context:md.X4LAN_UiReplay.AvatarStep<inst:1>: [X4LAN] FOOT_AVATAR_AT slot=%d room=0x%x at=position.[0.1m, 0.5m, -0.8m] '
                    'yaw=0 body_room=0x1 steps=1 time=1 body_at=position.[0m, 0m, 0m] body_yaw=0 apart=1.5 placed=1 walked=1' % (k, 0x3d730 + k)]
            for i in range(20):
                y = -0.66 - (i * i * 2.0 if fall else 0.01 * (i % 3))
                rows.append('[Scripts] %d.0 *** Context:md.X4LAN_UiReplay.AvatarStep<inst:1>: [X4LAN] FOOT_AVATAR_AT slot=%d room=0x6dce4 '
                            'at=position.[17.2m, %.3fm, 19.6m] yaw=0 body_room=0x6dce4 steps=%d time=%d.0 body_at=position.[0m, 0m, 0m] body_yaw=0 apart=1 placed=2 walked=1' % (
                                i + 2, k, y, 30 * (i + 2), i + 2))
            return rows

        def run(fall=0, through=0):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    lines = rows_of(steps(k, through == k), k) + figures(k, fall == k)
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(action_tests.Apart, paths, None, SimpleNamespace(swap=False, no_ram=False, home=action_tests.Apart.HOME,
                                                                                               away=action_tests.Apart.AWAY))
                return n, out.getvalue()
        n, text = run()
        self.assertEqual(n, 0, text)
        self.assertIn('hull      ok   player 2 (stayed in the start sector): flown at the station from 700 m, nearest 400 m to its centre: stopped at the hull', text)
        self.assertIn('floor     ok   player 2 on the station (20 figure rows in room 0x6dce4)', text)
        n, text = run(fall=2)          # the live fault of 3 Dec: player 2 steps onto the dock and falls
        self.assertEqual(n, 1, text)
        self.assertIn('FELL THROUGH THE FLOOR', text)
        n, text = run(through=2)       # ... and flies through the hull
        self.assertEqual(n, 1, text)
        self.assertIn('nearest 90 m to its centre: THROUGH THE STATION', text)

    def test_the_apxtalk_report_reads_the_holders_slot_its_screen_and_its_sounds(self):
        """0.25.1 two-PC game of 3 Dec: player 1's autopilot 'breaks' player 2's, player 2's travel has no orange tint."""
        import contextlib
        import io
        look = 'activity=%s autopilot=%s assist=true tint_skipped=0 sound_skipped=0 note_skipped=%d tint=%d rgb=%s'
        orange, none = '0.702/0.380/0.000', '0.000/0.000/0.000'

        def actor(half, base):
            p = half + '_'
            return [(p + 'combat', base + 50, 'done'), (p + 'combat_end1', base + 250, 'done'),
                    (p + 'ap_on', base + 10, look % ('none', 'true', 0, 0, none)), (p + 'ap_off', base + 260, look % ('none', 'false', 0, 0, none)),
                    (p + 'bad', base + 400, 'true'), (p + 'bad_on', base + 410, look % ('none', 'true', 0, 0, none)),
                    (p + 'bad_end', base + 600, look % ('none', 'false', 0, 0, none)),
                    (p + 'travel_on', base + 700, look % ('travel', 'false', 0, 1, orange)),
                    (p + 'travel_tint', base + 940, look % ('travel', 'false', 0, 1, orange)), (p + 'travel_key2', base + 950, '1'),
                    (p + 'lrs_on', base + 1100, look % ('scan_longrange', 'false', 0, 1, '0.302/0.988/1.000')),
                    (p + 'lrs_off', base + 1400, look % ('none', 'false', 0, 0, none))]

        def holder(half, base, end):
            p = half + '_h_'
            return [(p + 'ap_on', base, look % ('none', 'true', 0, 0, none)), (p + 'ap_key2', end, '1'),
                    (p + 'ap_off', end + 10, look % ('none', 'false', 0, 0, none))]

        def chain(k):   # client 1: actor (ticks 500..2000), then holder (2100..5600); client 2: holder (100..2800), then actor (3500..)
            return actor('A', 500) + holder('B', 2100, 5600) if k == 1 else holder('A', 100, 2800) + actor('B', 3500)

        # the slot column (both clients): player 2 holds from 100 to 2800, player 1 from 2100 to 5600
        def slots(cross):
            rows = [(60, '0/0/0', '0/0/0'), (100, '0/0/0', '1/0/1'), (510, '0/0/1', '1/0/1'), (760, '0/0/0', '0/0/1' if cross else '1/0/1'),
                    (900, '0/0/1', '1/0/1'), (1100, '0/0/0', '1/0/1'), (2100, '1/0/1', '1/0/1'), (2800, '1/0/1', '0/0/0'),
                    (3510, '1/0/1', '0/0/1'), (3760, '1/0/1', '0/0/0'), (3900, '1/0/1', '0/0/1'), (4100, '1/0/1', '0/0/0'), (5600, '0/0/0', '0/0/0')]
            return ['[X4LAN] NATIVE_GATE UI_REPLAY_SLOTS tick=%d %s/0.0/f1.111,%s/0.0/f1.111' % r for r in rows]

        def own(k, t, leak):
            """this client's own reading at t: its own activity and tint; the notices of the other's autopilot it left out"""
            mine = [(500 + 700, 500 + 950)] if k == 1 else [(3500 + 700, 3500 + 950)]
            travel = any(a <= t <= b for a, b in mine)
            skipped = (t >= 3500 + 600) if k == 1 else (t >= 500 + 600)
            tinted = travel or (leak and k == 1 and 3500 + 720 <= t <= 3500 + 940)
            return look % ('travel' if travel else 'none', 'false', 1 if skipped else 0, 1 if tinted else 0, orange if tinted else none)

        def run(cross=False, leak=False, sound=False, near=False, shield=False, bar=(1, 3, 3, 4)):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    lines = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s scope=1' %
                             (t, name, n, t, text) for n, (name, t, text) in enumerate(chain(k), 1)]
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=6000 op=chain ok=true result=chain_end ok=true steps=9/9 scope=1')
                    lines += ['[=ERROR=] %.2f [X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=mode_look ok=true result=%s scope=1' % (
                              t / 30.0, t, own(k, t, leak)) for t in range(100, 6000, 10)]
                    # MD's watch of player 2's holder target (half A): 9 km away at tick 760 when near, else 60 km
                    lines += ['[Scripts] %.2f *** Context:md.X4LAN_UiReplay.FriendlyWatch<inst:1>: [X4LAN] FRIENDLY_WATCH name=HOLDA 2 '
                              'time=%.3f hull=1 shield=1 hull_percent=100 owner=terran attacks=0 distance=%d enemy=1 hostile=0' % (
                                  t / 30.0, t / 30.0, (9000 + (780 - t) * 10) if near else 60000) for t in range(120, 2800, 30)]
                    lines += slots(cross)
                    if shield:
                        lines.append('[X4LAN] NATIVE_GATE MPP_NOTICE tick=758 slot=1 scope=0 keyword=49d cue=NPC_UseCases.Triggers.PlayerShipShieldDown')
                    actor_k = 1 if k == 1 else 2
                    base = 500 if k == 1 else 3500
                    lines.append('[X4LAN] NATIVE_GATE SPEECH_REQUEST tick=%d speaker=3d70e line=10002:925 count=1 owner=%d scope=0' % (base + 590, actor_k))
                    lines.append('[X4LAN] NATIVE_GATE SOUND_WATCH tick=%d start=ui_modes_scan_long_on emitter=0 n=1' % (base + 1100))
                    if sound and k == 2:
                        lines.append('[X4LAN] NATIVE_GATE SOUND_WATCH tick=%d start=ui_modes_scan_long_on emitter=0 n=2' % (500 + 1100))
                    lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=ship_look ok=true result=ship=%d at=1/2/3' % (t, s) for t in (340, 640) for s in (1, 2)]
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    if bar:    # the autopilot bar: installed, shown, hidden, the other player's left out
                        lines.append('[X4LAN] NATIVE_GATE PLAYER_SOUND tick=5990 why=- installed=1 computer=1/1/4/2/0/111/0/0 bar=%d/%d/%d/%d' % bar)
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(action_tests.ApXTalk, paths, None, SimpleNamespace(metres=2500, halves='AB'))
                return n, out.getvalue()

        n, text = run()
        self.assertEqual(n, 0, text)
        self.assertIn("crosstalk ok   half A: player 1's autopilot on at tick 510; player 2's activity/autopilot 1/1 -> 1/1", text)
        self.assertIn("notice    ok   half A: player 1's autopilot notice (10002:925 at tick 1090): client 2 left out 1 notifications, client 1 0", text)
        self.assertIn("tint_own  ok   half B: player 2's travel drive: its own cockpit orange at tick 4440", text)
        self.assertIn("combat_travel ok   half A: player 2's travel drive at player 1's combat start (tick 550): on", text)
        self.assertIn("combat    ok   half A: player 1 in combat (ticks 550..750): player 2's activity/autopilot unchanged", text)
        self.assertIn("bar       ok   client 2's autopilot bar: installed, shown 3, hidden 3, the other player's left out 4", text)
        # every player's autopilot start and stop on every screen, leaving nothing out
        n, text = run(bar=(1, 7, 7, 0))
        self.assertEqual(n, 2, text)
        self.assertIn("bar       FAIL client 1's autopilot bar: installed, shown 7, hidden 7, the other player's left out 0", text)
        n, text = run(bar=None)
        self.assertEqual(n, 0, text)
        self.assertIn("bar       note client 1's autopilot bar: no status row", text)
        # player 1's autopilot start took player 2's travel down (the report), during player 1's combat too
        n, text = run(cross=True)
        self.assertEqual(n, 3, text)          # its travel down at the stop and back at the next start; the combat
        self.assertIn("crosstalk FAIL half A: player 1's autopilot on at tick 900; player 2's activity/autopilot 0/1 -> 1/1", text)
        self.assertIn("crosstalk FAIL half A: player 1's autopilot off at tick 760; player 2's activity/autopilot 1/1 -> 0/1", text)
        self.assertIn("combat    FAIL half A: player 1 in combat (ticks 550..750): player 2's activity/autopilot changed at tick 760 to 0/1", text)
        # the same drop 9 km before player 2's own target: its course's approach (X4 ends the travel drive there), not a fail
        n, text = run(cross=True, near=True)
        self.assertEqual(n, 1, text)          # only travel back on at 900 is nobody's approach
        self.assertIn("crosstalk note half A: player 1's autopilot off at tick 760; player 2's activity/autopilot 1/1 -> 0/1: its own "
                      "course (tick 760, its target 9300 m away)", text)
        self.assertIn("combat    note half A: player 2's activity/autopilot 0/1 at tick 760 near its target (9300 m): its own course", text)
        # ... unless player 1's ship lost its shield then (run 20261203-162448: player 2's hits ended player 1's travel)
        n, text = run(cross=True, near=True, shield=True)
        self.assertEqual(n, 3, text)
        self.assertIn("combat    FAIL half A: player 1 in combat (ticks 550..750): player 2's activity/autopilot changed at tick 760 to 0/1", text)
        # player 2's travel tinted player 1's cockpit (the travel effect on the wrong screen)
        n, text = run(leak=True)
        self.assertEqual(n, 1, text)
        self.assertIn("tint_other FAIL client 1's cockpit: tinted with no own mode at tick 4220", text)
        # player 1's long-range scan sound on player 2's client
        n, text = run(sound=True)
        self.assertEqual(n, 1, text)
        self.assertIn("lrs_sound FAIL half A: player 1's long-range scan (ticks 1570..1960): client 2 started ui_modes_scan_long_on@1600", text)

    def test_the_apxtalk_plan_with_three_players_lets_players_3_and_2_act_while_the_other_two_hold(self):
        """0.25.2 three-player game of 3 Dec: player 3's autopilot bar came and went with player 2's starts and stops."""
        S = action_tests.ApXTalk
        try:
            action_tests.set_players(3)
            a = SimpleNamespace(halves='ABCD', metres=20000, clients=3, minutes=None)
            self.assertEqual(S.length(a), 12)
            self.assertEqual(S.watch(a), [('ship_look', 1), ('ship_look', 2), ('ship_look', 3)])
            chains = {k: [e for e in client if e[1] == 'chain'][0] for k, client in zip((1, 2, 3), S.plan(a))}
            self.assertEqual({k: c[2] for k, c in chains.items()}, {1: 21440, 2: 21440, 3: 21440})
            names = {k: [s[0] for s in c[3]] for k, c in chains.items()}
            for k in (1, 2, 3):
                self.assertEqual(len(names[k]), len(set(names[k])), k)
            self.assertEqual([n for n in names[1] if n.endswith('_h_meet')], ['A_h_meet', 'B_h_meet', 'C_h_meet', 'D_h_meet'])
            self.assertNotIn('A_ap_key2', names[1])
            self.assertIn('A_ap_key2', names[3])
            self.assertIn('C_warp', names[3])
            self.assertIn('D_warp', names[2])
            steps = {s[0]: s for s in chains[2][3]}
            self.assertEqual(steps['B_holder_travel3'][2], '^slots=[^,]*,[^,]*,1/[^/]*/1/')
            self.assertEqual(steps['B_holder_travel1'][2], '^slots=1/[^/]*/1/')
            self.assertEqual(steps['D_hold_fixture3'][3:5], (3, 'HOLDD 3'))
            action_tests.set_players(2)
            b = SimpleNamespace(halves='ABCD', metres=20000, clients=2, minutes=None)
            self.assertEqual(S.length(b), 10)
            steps = {s[0]: s for s in [e for e in S.plan(b)[0] if e[1] == 'chain'][0][3]}
            self.assertEqual(steps['A_holder_travel'][2], '^slots=[^,]*,1/[^/]*/1/')
        finally:
            action_tests.set_players(2)

    def test_the_apsteer_plan_has_each_player_press_while_the_others_fly_by_hand_near_and_far(self):
        """4 Dec, the three-player games reopened: another player's autopilot took the local player's flight input (its
        mouse steering). Each round one player presses Shift+A (its own dispatch) on a plotted course, the others hold a
        steering axis; three rounds side by side, the warp, three rounds far apart; every client reads its own steering."""
        S = action_tests.ApSteer
        try:
            action_tests.set_players(3)
            a = SimpleNamespace(rounds='S2,S3,S1,F2,F3,F1', clients=3, minutes=None)
            self.assertEqual(S.rounds(a), [('S', 2, 300), ('S', 3, 1200), ('S', 1, 2100), ('F', 2, 3150), ('F', 3, 4050), ('F', 1, 4950)])
            self.assertEqual(S.warp_tick(a), 3000)
            self.assertEqual(S.length(a), 6)
            plan = S.plan(a)
            self.assertEqual(len(plan), 3)
            for k, client in zip((1, 2, 3), plan):
                self.assertEqual(client[0], (100, 'every', 5, 10640, [('steer_look',)]))
                chains = [e for e in client if e[1] == 'chain']
                warps = [c for c in chains if c[3][0][0] == 'warp']
                self.assertEqual(len(warps), 0 if k == 1 else 1, k)
                if warps:
                    self.assertEqual((warps[0][0], warps[0][3][0][3], warps[0][3][0][10]), (3000, k, S.WARPS[k]))
                rounds = [c for c in chains if c[3][0][0] != 'warp']
                self.assertEqual([c[0] for c in rounds], [300, 1200, 2100, 3150, 4050, 4950])
                for c, (phase, presser, _) in zip(rounds, S.rounds(a)):
                    steps = {x[0]: x for x in c[3]}
                    p = '%s%d_' % (phase, presser)
                    self.assertEqual(steps[p + 'steer'][2:], ('steer_set', 1))
                    if k == presser:
                        self.assertEqual(steps[p + 'ap'][2:], ('input_local', 'action', 0xb3, 0))
                        self.assertEqual(steps[p + 'ap_key2'][2:], ('input_local', 'action', 0xb3, 0))
                        self.assertEqual(steps[p + 'plot'][3], S.TARGETS[k])
                        self.assertNotIn(p + 'hand', steps)
                    else:
                        self.assertEqual(steps[p + 'hand'][2:], ('input', 'range', 1, S.YAW))
                        self.assertNotIn(p + 'ap', steps)
            b = SimpleNamespace(rounds='F3', clients=3, minutes=None)
            self.assertEqual(S.rounds(b), [('F', 3, 450)])
            self.assertEqual(S.warp_tick(b), 300)
        finally:
            action_tests.set_players(2)

    def test_the_apsteer_report_fails_a_client_whose_own_mouse_steering_another_players_autopilot_took(self):
        """The report reads each client's own steer_look rows around the presser's start and stop (the slot column)."""
        import contextlib
        import io
        S = action_tests.ApSteer
        try:
            action_tests.set_players(3)
            a = SimpleNamespace(rounds='S2', clients=3, minutes=None)
            # the slot column: player 2's autopilot on at 500, off at 800 (slot k: activity/target/autopilot/...)
            col = lambda ap2: 'none/0/0/0.0/f1.111,none/0/%s/0.0/f1.111,none/0/0/0.0/f1.111' % ap2
            slot_rows = [(310, col(0)), (500, col(1)), (800, col(0))]
            def looks(k, lose):
                out = []
                for t in range(400, 1000, 5):
                    own_ap = k == 2 and 500 <= t < 800
                    off = own_ap or (lose and 500 <= t < 800)
                    out.append((t, True, 'steer=%s autopilot=%s assist=true activity=none input=1.1.0.0.0.%d.1 hold=1/2/4/0 ' % (
                        'false' if off else 'true', 'true' if own_ap else 'false', 0 if off else 1)))
                return out
            def client(k, lose):
                steps = {'S2_where': [{'tick': 300, 'ok': True, 'text': 'sector=cluster_14_sector001_macro zone=z'}]}
                if k == 2:
                    steps['S2_ap_on'] = [{'tick': 498, 'ok': True, 'text': 'steer=false autopilot=true '}]
                    steps['S2_ap_off'] = [{'tick': 798, 'ok': True, 'text': 'steer=true autopilot=false '}]
                return {'steps': steps, 'ops': {'steer_look': looks(k, lose)}, 'slot_rows': slot_rows, 'hold': (1, 2, 4, 0)}
            for lose, fails in ((False, 0), (True, 1)):
                clients = {k: client(k, lose and k == 3) for k in (1, 2, 3)}
                check = action_tests.Checks()
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    S.report(check, clients, a)
                self.assertEqual(check.failed, fails, out.getvalue())
                if lose:
                    self.assertIn("own_steer FAIL round S2: client 3's own mouse steering", out.getvalue())
                self.assertIn('own       ok   round S2: client 2 (the presser)', out.getvalue())
        finally:
            action_tests.set_players(2)

    def test_the_aptargets_plan_has_each_player_press_shift_a_on_every_kind_of_target_far_apart(self):
        """4 Dec, the user's hand test: Shift+A on a course to a temporary zone without a portable ID did nothing. Each
        player plots a course to each kind of target and presses Shift+A through its own dispatch; player 1 then warps to
        the Asteroid Belt (a temporary zone of its own, an asteroid), player 2 is in cluster_31 the whole time."""
        S = action_tests.ApTargets
        a = SimpleNamespace(legs='st,sh,gt,hw,ms,op,tz,as', minutes=None)
        plans = S.plan(a)
        self.assertEqual(len(plans), 2)
        for k, plan in zip((1, 2), plans):
            finds = [e for e in plan if e[1] == 'asteroid_find']
            self.assertEqual([e[0] for e in finds], list(S.FIND))       # every client's plan, the same ticks
            self.assertTrue(all(e[2:] == (1, 30000) for e in finds))
            chain = [e for e in plan if e[1] == 'chain']
            self.assertEqual(len(chain), 1)
            self.assertEqual(chain[0][0], S.START[k])
            steps = chain[0][3]
            names = [x[0] for x in steps]
            legs = [x[0][:-3] for x in steps if x[0].endswith('_ap')]
            self.assertEqual(legs, ['st', 'sh', 'gt', 'hw', 'ms', 'op', 'tz', 'as'] if k == 1 else ['tz', 'op'])
            for leg in legs:
                by = {x[0]: x for x in steps}
                self.assertEqual(by[leg + '_ap'][2:], ('input_local', 'action', 0xb3, 0))
                self.assertEqual(by[leg + '_ap2'][2:], ('input_local', 'action', 0xb3, 0))
                self.assertLess(names.index(leg + '_plot'), names.index(leg + '_ap'))
            warp = steps[names.index('warp')]
            self.assertEqual((warp[3], warp[10]), (k, S.WARPS[k]))
            # player 1 warps after its Argon Prime legs, before the temporary zone and the asteroid; player 2 first
            self.assertLess(names.index('warp'), names.index('tz_plot'))
            if k == 1:
                self.assertLess(names.index('op_rest'), names.index('warp'))
                self.assertEqual(steps[names.index('as_plot')][2:], ('guidance_asteroid',))
                self.assertEqual(steps[names.index('st_plot')][2:], ('guidance_set', action_tests.Trade.SELL))
        b = SimpleNamespace(legs='tz', minutes=None)
        self.assertEqual([x[0][:-3] for x in S.chain(1, b) if x[0].endswith('_ap')], ['tz'])

    def test_the_aptargets_report_reads_each_start_the_slot_column_and_the_refusals(self):
        import contextlib
        import io
        S = action_tests.ApTargets
        a = SimpleNamespace(legs='st,tz', minutes=None)
        def client(k, started):
            steps = {}
            for n, leg in enumerate(('st', 'tz') if k == 1 else ('tz',)):
                t = 400 + 600 * n
                cls = 'object macro=station_gen_factory_base_01_macro' if leg == 'st' else 'zone macro=tempzone'
                steps[leg + '_plotted'] = [{'tick': t, 'ok': True, 'text': 'guidance=%d class=%s autopilot=false' % (1000 + n, cls)}]
                on = started or leg == 'st'
                steps[leg + '_on'] = [{'tick': t + 40, 'ok': True, 'text': 'guidance=1 autopilot=true' if on else 'gave_up'}]
            return {'steps': steps, 'ops': {}, 'slot_rows': [(300, 'none/0/0,none/0/0'), (441, 'none/0/1,none/0/0'), (560, 'none/0/0,none/0/0'),
                                                            (1041, 'none/0/1,none/0/0'), (1160, 'none/0/0,none/0/0')]}
        for started, fails in ((True, 0), (False, 1)):
            clients = {1: client(1, started), 2: client(2, True)}
            clients[2]['steps'] = {}   # player 2's legs not run here: the slot column alone
            check = action_tests.Checks()
            with contextlib.redirect_stdout(io.StringIO()) as out:
                S.report(check, clients, SimpleNamespace(legs='st,tz', minutes=None) if started else a)
            text = out.getvalue()
            self.assertEqual(check.failed, fails + 1, text)          # player 2's own plot is missing in this fake: one failure
            self.assertIn("player 1 st: its autopilot on in client 2's slot column", text)
            if not started:
                self.assertIn('started   FAIL player 1 tz (place in its own temporary zone, guidance=1001 class=zone macro=tempzone): Shift+A started nothing', text)
        # the refusal rows: the reason and the target after it; a temporary zone unmapped fails, a null target does not
        with tempfile.TemporaryDirectory() as tmp:
            logs = []
            plot = '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s_plot n=17 at=367 ok=true via=menu sector=230972 at=%s scope=1'
            for k, rows in ((1, ['[X4LAN] NATIVE_GATE UI_REPLAY_REFUSED_NATIVE tick=12410 12409:AutopilotStart:unmapped:no_portable/id=1a2b/'
                                 'class=zone/macro=tempzone/sector=none,12409:RequestDockAt:unmapped:gone/id=9',
                                 plot % (12200, 'tz', '1/2/53'),
                                 '[X4LAN] NATIVE_GATE UI_REPLAY_STATUS tick=12480 ui_replay=1 ap_place=3/0/1 last_ap=12300:no_portable/id=1a2c/class=zone/'
                                 'macro=tempzone/sector=729/at=1/2/3 queue=0']),
                            (2, ['[X4LAN] NATIVE_GATE UI_REPLAY_REFUSED_NATIVE tick=500 499:AutopilotStart:unmapped:null',
                                 '[X4LAN] UI_REPLAY_NEAR_ASTEROID slot=1 ship=ABC-123 sector=cluster_100_sector001_macro found=4',
                                 plot % (540, 'op', '81169/30043/-55928'),
                                 # the 17:37 run: the zone's own place missing (GetObjectPositionInSector answered 0 for it)
                                 '[X4LAN] NATIVE_GATE UI_REPLAY_STATUS tick=600 ui_replay=1 ap_place=1/0/0 last_ap=561:no_portable/id=16323d/class=zone/'
                                 'macro=tempzone/sector=3863c/at=-14831/-1957/8072 queue=0'])):
                path = Path(tmp) / ('c%d.log' % k)
                path.write_text('\n'.join(rows) + '\n', encoding='utf-8')
                logs.append(str(path))
            self.assertEqual(S.refusals(logs[0]), [(12409, 'AutopilotStart', 'unmapped', 'no_portable/id=1a2b/class=zone/macro=tempzone/sector=none'),
                                                   (12409, 'RequestDockAt', 'unmapped', 'gone/id=9')])
            check = action_tests.Checks()
            with contextlib.redirect_stdout(io.StringIO()) as out:
                S.logs_report(check, logs, a)
            text = out.getvalue()
            self.assertEqual(check.failed, 2, text)
            self.assertIn('unmapped  FAIL client 1: 1 AutopilotStart refusal(s), 1 unmapped', text)
            self.assertIn('client 1: ap_place (placed/rotated/unnamed) 3/0/1, last 12300:no_portable/id=1a2c', text)
            self.assertIn('place     ok   client 1 tick 12300: tz sent as its sector and place 1/2/3, plotted 1/2/53 (50 m apart)', text)
            self.assertIn('place     FAIL client 2 tick 561: op sent as its sector and place -14831/-1957/8072, plotted 81169/30043/-55928 '
                          '(119733 m apart)', text)
            self.assertIn('client 2: slot=1 ship=ABC-123 sector=cluster_100_sector001_macro found=4', text)

    def test_the_modes_report_reads_each_players_own_hud_and_the_others_screen(self):
        import contextlib
        import io
        look = 'activity=%s autopilot=%s assist=true tint_skipped=%d sound_skipped=%d'

        def chain(k, lost):
            base = 100 + (k - 1) * 3300
            rows, t = [], base
            for mode, word in (('travel', 'travel'), ('scan', 'scan'), ('lrs', 'scan_longrange'), ('seta', 'seta')):
                rows += [(mode, t, '1'), (mode + '_on', t + 10, look % (word, 'false', 0, 0)),
                         (mode + '_key2', t + 160, '1'), (mode + '_off', t + 170, look % ('none', 'false', 0, 0))]
                if mode == 'seta':
                    rows.append(('seta_speed', t + 20, 'activity=seta speed=1.0000 engaged=0 present=3 requests=%d veto=0' % k))
                t += 300
            rows += [('plotted', t + 100, 'guidance=NLN-075/stidaa distance=9000 autopilot=false'), ('ap', t + 110, '1'),
                     ('ap_on', t + 120, look % ('none', 'true', 0, 0)),
                     ('ap_held', t + 269, 'guidance=123 class=object distance=8500 autopilot=' + ('false' if lost else 'true')),
                     ('ap_key2', t + 270, '1'), ('ap_off', t + 280, look % ('none', 'false', 0, 0))]
            return rows

        def run(other_look, lost=None, players=(1, 2)):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in players:
                    lines = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s scope=1' %
                             (t, name, n, t, text) for n, (name, t, text) in enumerate(chain(k, k == lost), 1)]
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=chain_end ok=true steps=9/9 scope=1' % (3300 * k))
                    lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=mode_look ok=true result=%s scope=1' % (t, other_look(k, t))
                              for t in range(100, 3300 * players[-1] + 200, 10)]
                    lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=ship_look ok=true result=ship=%d at=1/2/3' % (t, s) for t in (340, 640) for s in (1, 2)]
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out), mock.patch.object(action_tests, 'PLAYERS', players):
                    n = action_tests.report(action_tests.Modes, paths, None, SimpleNamespace(hold=150))
                return n, out.getvalue()

        # fixed: client 2 leaves out player 1's tints (one more after each of player 1's modes), nobody reads the other's modes
        def quiet(k, t):
            return look % ('none', 'false', sum(t >= end for end in (270, 570, 870, 1170)) if k != 1 else 0, 0)
        n, text = run(quiet)
        self.assertEqual(n, 0, text)
        self.assertIn("crosstalk ok   player 1's travel (ticks 100..270): player 2's own HUD reading stayed off", text)
        self.assertIn("tint      ok   player 1's scan: client 2 left out 1 cockpit tints", text)
        self.assertIn("crosstalk ok   player 1's seta (ticks 1000..1170): player 2's own HUD reading stayed off", text)
        self.assertIn('seta      ok   player 2: asked SETA alone, the session kept speed 1 (waiting for the other)', text)
        # A false reading immediately after key 2 proves nothing when the autopilot was already off.
        for lost in (2, 8):
            n, text = run(quiet, lost=lost, players=(1, lost))
            self.assertEqual(n, 1, text)
            self.assertIn('autopilot FAIL player %d' % lost, text)
            self.assertNotIn('autopilot ok   player %d: autopilot off by its key' % lost, text)
        # 0.23.0: player 1's tint ran on client 2, and client 2's HUD read travel while player 1 had it on
        n, text = run(lambda k, t: look % ('travel' if k == 2 and 110 <= t <= 260 else 'none', 'false', 0, 0))
        self.assertIn("crosstalk FAIL player 1's travel (ticks 100..270): player 2's client read activity=travel", text)
        self.assertIn("tint      FAIL player 1's travel: client 2 left out 0 cockpit tints", text)
        self.assertEqual(n, 5, text)   # crosstalk, and the tint of each of player 1's four modes

    def test_the_seta_report_wants_the_rule_the_keys_the_speed_and_six_times_the_game_time(self):
        """lockstep_seta.h: SETA runs exactly while every present player asks (the gate's masks at each reading), each key
        is answered, 6.0 once the ramp is done, 6/30 s of game time a tick there and 1/30 s at rest, the same reading on
        every client, each phase at 6x (the autopilot's with every autopilot on, far apart in the other clusters), each
        player's own HUD activity following its own request, and the HUD lines said."""
        import contextlib
        import io
        S = action_tests.Seta

        def model(alone=None, bad=None, players=(1, 2)):
            a = SimpleNamespace(alone=alone, clients=len(players))
            action_tests.set_players(len(players))
            keys = S.keys(a)
            asking, rows, game, speed, engaged, since, start = set(), {}, 100.0, 1.0, 0, 0, 1.0
            for t in range(1, S.END + 1):
                for at, who, want in keys:
                    if at + 8 == t:
                        if want:
                            asking = asking | {who}
                        elif engaged and who in asking:   # a vote taken back while SETA runs: a cancel, every vote ends
                            asking = set()
                        else:
                            asking = asking - {who}
                want = asking == set(players)
                if bad == 'early' and 700 <= t < 720:
                    want = True
                if bad == 'travel' and any(t == on + 50 for _, _, on in S.COURSES):
                    asking = set()                      # X4's autopilot took its travel drive: the activities ended
                    want = False
                if want != bool(engaged):
                    engaged, since, start = int(want), t, speed
                n = S.UP if engaged else S.DOWN
                x = min(1.0, (t - since + 1) / n) if since else 1.0
                target = S.FACTOR if engaged else 1.0
                speed = target if x >= 1.0 else start + (target - start) * x * x * (3 - 2 * x)
                game += speed / 30
                if t % 10 == 0:
                    rows[t] = (speed, engaged, sorted(asking), game)
            return a, rows

        def run(alone=None, bad=None, players=(1, 2)):
            a, rows = model(alone, bad, players)
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in players:
                    legs = [on for _, _, on in S.COURSES]
                    lines = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=seta_look ok=true result=activity=%s speed=%.4f engaged=%d '
                             'present=%d requests=%d veto=0 last=0:0@0 game=%.6f fast=0.000 sector=%s autopilot=%s scope=1' %
                             (t, 'travel' if bad == 'travel' and any(on + 50 <= t <= on + 250 for on in legs) else 'seta' if k in asking else 'none',
                              speed, engaged, 2 ** len(players) - 1, sum(2 ** (j - 1) for j in asking), game,
                              S.APART[k][0] if k in S.APART and t >= S.APART_AT + 10 else 'cluster_14_sector001_macro',
                              ('true' if any(on + 40 <= t <= on + 300 for on in legs) else 'false') if bad == 'travel' else
                              'true' if S.COURSES[0][2] + 30 <= t <= S.COURSE_END else 'false')
                             for t, (speed, engaged, asking, game) in sorted(rows.items())]
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=10700 op=chain ok=true result=chain_end ok=true steps=3/3 scope=1')
                    lines += ['[X4LAN] NATIVE_GATE SETA_NOTICE tick=%d text=%s' % (t, text) for t, text in
                              ((310, 'SETA: 1 of 2 voted, all needed - waiting for Tobi'), (910, 'SETA 6x (all voted)'),
                               (2410, 'SETA stopped: Tobi turned it off - every vote cleared'))]
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 1800, 3600)]
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text(chr(10).join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(S, paths, None, a)
                action_tests.set_players(2)
                return n, out.getvalue()

        n, text = run()
        self.assertEqual(n, 0, text)
        self.assertIn('same      ok   all 2 clients read the same SETA and game time at all 1070 readings (to tick 10700)', text)
        self.assertIn('rule      ok   at all 1070 readings SETA ran exactly while the votes met the rule all', text)
        self.assertIn('keys      ok   all %d SETA keys answered within 90 ticks' % len(S.KEYS), text)
        self.assertIn('cancel    ok   ', text)
        self.assertRegex(text, r'factor    ok   game time per tick: \d+ spans at 6x \([\d.]+ game s in [\d.]+ s of steps: factor 6\.0000\)')
        for phase in ('quiet', 'autopilot', 'apart'):
            self.assertRegex(text, r'%s +ok   SETA at 6x in the %s phase' % (phase, phase))
        self.assertIn("apart     ok   player 2's ship in cluster_01_sector001_macro from tick 8100", text)
        self.assertIn("activity  ok   player 2's own HUD read the SETA activity exactly while its request was on", text)
        n, text = run(bad='travel')      # X4's autopilot takes its travel drive, whose activity ends SETA (X4's rule)
        self.assertEqual(n, 0, text)
        self.assertIn('autopilot ok   the 6000 m leg: SETA ran at 6x when every autopilot was on (tick 5640), a travel drive took over within 60 ticks', text)
        self.assertIn('autopilot ok   the 1500 m leg: SETA ran at 6x when every autopilot was on (tick 6520)', text)
        self.assertRegex(text, r'autopilot ok   X4 ends SETA for a travel drive: off for everybody at all \d+ readings a travel drive held')
        n, text = run(bad='early')       # running while only player 1 asked
        self.assertIn('rule      FAIL 2 readings against the rule, the first at tick 700', text)
        n, text = run(alone=1)
        self.assertEqual(n, 0, text)
        self.assertIn('alone     ok   player 1 voted alone: the session never ran SETA, speed 1 at all 1070 readings', text)
        n, text = run(players=(1, 2, 3))
        self.assertEqual(n, 0, text)
        self.assertIn('same      ok   all 3 clients read the same SETA', text)
        self.assertIn('keys      ok   all %d SETA keys answered' % len(S.KEYS3), text)

    def test_the_provoke_report_wants_hostility_fire_back_bail_and_claim_for_each_player(self):
        import contextlib
        import io

        def run(hostile_p2):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    name = 'PV %d' % k
                    steps = [('look_start', 200, 'owner=terran hostile=false enemy=false hull=100 shield=0 pilot=true'),
                             ('hostile', 900, 'owner=terran hostile=%s enemy=true hull=80 shield=0 pilot=true' % ('true' if k == 1 or hostile_p2 else 'false')),
                             ('bailed', 4000, 'owner=ownerless hostile=false enemy=false hull=15 shield=0 pilot=false'),
                             ('claimed', 6000, 'owner=player hostile=false enemy=false hull=15 shield=0 pilot=false')]
                    lines = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s scope=1' %
                             (t, step, n, t, text) for n, (step, t, text) in enumerate(steps, 1)]
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=7000 op=chain ok=true result=chain_end ok=true steps=4/4 scope=1')
                    for j in (1, 2):
                        if j == 1 or hostile_p2:
                            lines.append('[Scripts] 40.0 *** [X4LAN] FRIENDLY_FIRES_BACK name=PV %d n=1 target=AB hostile=true relation=-0.5 time=40' % j)
                        lines.append('[Scripts] 41.0 *** [X4LAN] FRIENDLY_WATCH name=PV %d time=41 hull=1 owner=terran' % j)
                    lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=friendly_look ok=true result=owner=terran hostile=false scope=1' % t for t in (300, 600)]
                    lines.append('[X4LAN] NATIVE_GATE PILOT_FIRE_STATUS fire=1 attacks=armed own=0 group=3 told=9 boosts=0/9/9')
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(action_tests.Provoke, paths, None, SimpleNamespace(hold=150, no_claim=False, metres=450, faction='terran', response='auto', armed=True, hull=70, floor=15, near=None, police=None))
                return n, out.getvalue()

        n, text = run(True)
        self.assertEqual(n, 0, text)
        self.assertIn('hostile   ok   player 2: the ship turned hostile at tick 900', text)
        self.assertIn('claimed   ok   player 2: claimed by tick 6000', text)
        self.assertIn('attacks=armed own=0 group=3 told=9 boosts=0/9/9', text)
        # 0.24.0: player 2's target never turned hostile and never fired back
        n, text = run(False)
        self.assertIn('hostile   FAIL player 2: never hostile', text)
        self.assertIn('fires     FAIL player 2: its target never fired at its ship', text)
        self.assertEqual(n, 2, text)

    def test_the_highway_report_reads_each_players_own_view(self):
        import contextlib
        import io

        def run(still, jumps):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    steps = [('before', 100, 'sector=cluster_104_sector00%d zone=z highway=nil pos=0,0,0 speed=0' % k),
                             ('inside', 400, 'sector=cluster_104_sector00%d zone=z highway=superhighway01_cluster104_macro speed=9000' % k),
                             ('riding', 560, 'highway=superhighway01_cluster104_macro'), ('out', 900, 'sector=cluster_104_sector00%d highway=nil' % k)]
                    lines = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s scope=1' %
                             (t, name, n, t, text) for n, (name, t, text) in enumerate(steps, 1)]
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=1000 op=chain ok=true result=chain_end ok=true steps=10/10 scope=1')
                    lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=ship_look ok=true result=ship=%d at=1/2/3' % (t, s) for t in (340, 640) for s in (1, 2)]
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    other = 2 if k == 1 else 1
                    lines.append('[X4LAN] NATIVE_GATE OWN_PREDICT_STATUS tick=1200 mode=present s%d: own=1 samples=1200 stale=40 frame_steps=2400/%d/180/400 '
                                 'resets=read:0,parent:2,jump:%d,ship:0,dead:0 ready=0000 s%d: own=0 samples=1200 stale=0 resets=read:0,parent:0,jump:600,ship:0,dead:0'
                                 % (k, still, jumps, other))
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(action_tests.Highway, paths, None, SimpleNamespace())
                return n, out.getvalue()

        n, text = run(still=10, jumps=1)          # fixed: the own slot's rows, not the other slot's (jump:600 there)
        self.assertEqual(n, 0, text)
        self.assertIn('own_view  note client 2: own slot jump resets 1, stale samples 40, frame steps n/still/mean/max 2400/10/180/400', text)
        self.assertIn('inside    ok   player 2: in the highway: at tick 400', text)
        n, text = run(still=1100, jumps=560)       # 0.24: a reset every second tick, half the frames standing still
        self.assertIn('smooth    FAIL client 1: frames whose drawn own ship stood still at speed: 1100 of 2400', text)
        self.assertIn('no_reset  FAIL client 2: own-ship jump resets 560', text)
        self.assertEqual(n, 4, text)

    def test_the_highway_laps_report_wants_every_exit_the_controls_a_sane_hud_the_table_and_no_stall(self):
        """Three clients: players 2 and 3 ride, player 1 waits far away. Each rider's legs step: rides, exits, the checks
        after them, the HUD's speed and the highway players' table at each exit, the laps; the stop rows; the relay's
        stall rows and the clients' long steps."""
        import contextlib
        import io

        def legs_rows(k, rides, bad=None):
            rows, t = [(150, 'leg n=1 to=0000000000000879 dest=cluster_10_sector001_macro')], 200
            for n in range(1, rides + 1):
                hud = '0/0' if bad == 'hud' and n == 3 else '3900/5200'
                hwp = '1/2/1/%d/%d' % (n, 2 * n) if bad == 'full' and n == 5 else '1/2/0/%d/%d' % (n, 2 * n)
                rows += [(t, 'ride n=%d leg=1 highway=highway01_cluster_10_sector001_macro sector=cluster_10_sector001_macro' % n),
                         (t + 600, 'exit n=%d leg=1 rode=600 hud=%s speed=5100 bad=0 hwp=%s' % (n, hud, hwp))]
                if bad == 'stuck' and n == rides:
                    rows[-1] = (t + 3700, 'legs_end ok=false legs=1/8 rides=%d exits=%d checks=%d/%d why=stuck ride=%d rode=3601 '
                                'highway=highway01_cluster_10_sector001_macro sector=cluster_10_sector001_macro hwp=1/3/0/1/9' % (n, n - 1, n - 1, n - 1, n))
                    return rows
                if bad == 'cut' and n == rides:   # hwseat3, 5 Dec: the op's end in a long ride (was 'legs:never')
                    rows[-1] = (t + 900, 'legs_end ok=true legs=1/8 rides=%d exits=%d checks=%d/%d why=time cut=ride hwp=1/3/0/1/9' % (
                        n, n - 1, n - 1, n - 1))
                    return rows
                ok = 'false' if bad == 'stand' and n == 2 else 'true'
                rows.append((t + 1020, 'check n=%d turn=0.840 drift=0.002 speed=410/12 can_stand=1 stood=%d sat=1 ap=1 ok=%s' % (
                    n, 0 if ok == 'false' else 1, ok)))
                if n == rides // 2:
                    rows.append((t + 1100, 'arrived n=1 rides=%d sector=cluster_10_sector001_macro; leg n=2 to=0000000000000733 dest=cluster_14_sector001_macro' % n))
                t += 1200
            rows.append((t, 'legs_end ok=true legs=2/2 rides=%d exits=%d checks=%d/%d hwp=0/3/0/9/%d' % (rides, rides, rides, rides, 2 * rides)))
            return rows

        def run(bad=None, stall=None):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2, 3):
                    steps = ([('away', 90, 'sector=cluster_01_sector001_macro zone=z highway=nil pos=12000,2000,12000 speed=0')] if k == 1 else
                             [('placed', 140, 'sector=cluster_14_sector001_macro zone=z highway=nil pos=0,0,0 speed=0')] +
                             [('legs', t, text) for t, text in legs_rows(k, 10 if k == 2 else 8, bad if k == 3 else None)])
                    lines = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s scope=1' %
                             (t, name, n, t, text) for n, (name, t, text) in enumerate(steps, 1)]
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=20000 op=chain ok=true result=chain_end ok=true steps=5/5 scope=1')
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    lines.append('[X4LAN] NATIVE_GATE SAMPLE_SPIKE_ARMED ms=1000')
                    lines.append('[X4LAN] NATIVE_GATE HIGHWAY_PLAYERS_STOP installed=1 calls=9/9/9 follow=0 players=40 ids=40 recorded=18 '
                                 'released=0 stale=16 live=0 entries=3/16 table_full=%d no_highway=0 why=- check=ok' % (1 if bad == 'full' else 0))
                    if stall == 'spike' and k == 2:
                        lines.append('[X4LAN] NATIVE_GATE SAMPLE_SPIKE tick=5400 dur_us=1350000 samples=135 lost=0 marks=')
                    if stall in ('census', 'spread'):       # hwseat1, 5 Dec: every client 1.1-1.3 s at each census tick
                        for t in (1800, 3600):
                            lines.append('[X4LAN] NATIVE_GATE WORLD_HASH tick=%d objects=528456 present=433097 changed=39063' % t)
                            if stall == 'spread' and t == 3600:
                                lines.append('[X4LAN] NATIVE_GATE WORLD_HASH_SPREAD tick=3600 spread=900 parts=900')
                            lines.append('[X4LAN] NATIVE_GATE SAMPLE_SPIKE tick=%d dur_us=1131040 samples=112 lost=0 marks=ui_move:109' % t)
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                (Path(tmp)/'relay.log').write_text('NATIVE_GATE STALL slot=2 tick=0 waited_ms=1001\n' +
                                                   ('NATIVE_GATE STALL slot=3 tick=6120 waited_ms=1240\n' if stall == 'relay' else '') +
                                                   'NATIVE_GATE tick=20000 failure=none done=False\n', encoding='utf-8')
                out = io.StringIO()
                action_tests.set_players(3)
                try:
                    with contextlib.redirect_stdout(out):
                        n = action_tests.report(action_tests.HighwayLaps, paths, Path(tmp), SimpleNamespace(clients=3, laps=4))
                finally:
                    action_tests.set_players(2)
                return n, out.getvalue()

        n, text = run()
        self.assertEqual(n, 0, text)
        self.assertIn('apart     ok   player 1 away from the chain: sector=cluster_01_sector001_macro', text)
        self.assertIn('exits     ok   player 3: 8 rides, 8 exits', text)
        self.assertIn('laps      ok   player 2: 1 laps (2 legs)', text)
        self.assertIn("hud       ok   player 2: the HUD's speed in every ride a number between 100 m/s and 100 km/s (highest 5200)", text)
        self.assertIn('rides     note rides of all players: 18 (more than', text)
        self.assertIn('no_stall  ok   no client a second behind the others and no step of a second or more after tick 60', text)
        n, text = run(bad='stuck')          # the 3 Dec failure: a ride without an exit
        self.assertIn('exits     FAIL player 3: 8 rides, 7 exits: stuck ride=8 rode=3601', text)
        self.assertIn('laps      FAIL player 3: 0 laps (1 legs)', text)
        n, text = run(bad='cut')
        self.assertIn('exits     ok   player 3: 8 rides, 7 exits (the last cut by the time)', text)
        self.assertIn('laps      ok   player 3: 0 laps (1 legs)', text)
        n, text = run(bad='full')
        self.assertIn("table     FAIL player 3: the highway players' table at every exit", text)
        self.assertIn("table_end FAIL client 1: the highway players' stop row", text)
        n, text = run(bad='hud')
        self.assertIn("hud       FAIL player 3: the HUD's speed in every ride a number between 100 m/s and 100 km/s (first not: exit n=3", text)
        n, text = run(bad='stand')
        self.assertIn('controls  FAIL player 3: after 7 of 8 exits', text)
        n, text = run(stall='relay')
        self.assertIn('no_stall  FAIL 1 relay rows, 0 steps of 1 s or more; first: NATIVE_GATE STALL slot=3 tick=6120 waited_ms=1240', text)
        n, text = run(stall='spike')
        self.assertIn('no_stall  FAIL 0 relay rows, 1 steps of 1 s or more; first: client 2 tick 5400 1.4 s', text)
        self.assertEqual(n, 1, text)
        # A step that read the whole world census (the pages window turns the spread census off) is the rig's: a note.
        n, text = run(stall='census')
        self.assertEqual(n, 0, text)
        self.assertIn('no_stall  ok   no client a second behind the others and no step of a second or more after tick 60', text)
        self.assertIn('census_steps note 6 steps of 1 s or more at ticks whose whole world census was read in that step', text)
        self.assertIn('client 1 tick 1800 1.1 s, client 1 tick 3600 1.1 s, client 2 tick 1800 1.1 s, client 2 tick 3600 1.1 s, ...', text)
        # A census read in parts (WORLD_HASH_SPREAD at its tick) costs no second: a step there is a stall.
        n, text = run(stall='spread')
        self.assertIn('no_stall  FAIL 0 relay rows, 3 steps of 1 s or more; first: client 1 tick 3600 1.1 s', text)
        self.assertIn('census_steps note 3 steps', text)
        self.assertEqual(n, 1, text)

    def test_the_highway_laps_reference_puts_x4s_own_player_on_player_2s_route(self):
        """--p1-rides: player 1 starts at player 2's gate and rides its hops, player 2 player 3's; nobody is sent away."""
        L = action_tests.HighwayLaps
        a = SimpleNamespace(minutes=20, laps=1, p1_rides=True)
        action_tests.set_players(2)
        plans = L.plan(a)
        self.assertFalse([e for plan in plans for e in plan if e[1] == 'sector_warp'], plans)
        for k, route in ((1, 2), (2, 3)):
            steps = dict((s[0], s) for s in plans[k - 1][0][3])
            self.assertEqual(steps['to_start'][3], L.ROUTES[route][0])
            self.assertEqual(steps['legs'][4:6], (L.ROUTES[route][2], L.ROUTES[route][3]))
        a.p1_rides = False            # the default: player 1 away, player 2 on its own route
        plans = L.plan(a)
        self.assertEqual(plans[0][0][1:3], ('sector_warp', 1))
        self.assertEqual(plans[0][1][3][0][0], 'away')
        self.assertEqual(dict((s[0], s) for s in plans[1][1][3])['to_start'][3], L.ROUTES[2][0])

    def test_the_highway_laps_route_is_made_known_before_the_first_hop(self):
        """Snapshot 005's player knows one sector, and X4's autopilot from the map plans over known gates only (plain X4,
        5 Dec: no path, no ride): every gate of a rider's route goes through known_obj before the ship is placed."""
        L = action_tests.HighwayLaps
        a = SimpleNamespace(minutes=20, laps=1, p1_rides=False)
        for route in (2, 3):
            chain = L.chain(route, a)
            names = [s[0] for s in chain]
            start, _, out, back = L.ROUTES[route]
            first = names.index('to_start')
            known = chain[:first]
            self.assertTrue(known and all(s[1:3] == ('op', 'known_obj') for s in known), known)
            self.assertEqual([s[3] for s in known], list(dict.fromkeys([start] + out + back)))
            self.assertEqual(len(set(names)), len(names))
            self.assertLess(first, names.index('legs'))
        legs = dict((s[0], s) for s in L.chain(2, a))['legs']
        self.assertEqual(len(legs), 8)                           # the laps scenario tries the controls after every exit
        a.rides_only = True                                      # the benchmark (perfhw's default): the riders ride on
        self.assertEqual(dict((s[0], s) for s in L.chain(2, a))['legs'][8], True)
        import argparse
        s = argparse.ArgumentParser()
        action_tests.SCENARIOS['perfhw'].options(s)
        self.assertTrue(s.parse_args([]).rides_only)
        s = argparse.ArgumentParser()
        L.options(s)
        self.assertFalse(s.parse_args([]).rides_only)
        core = (action_tests.ROOT / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        md = (action_tests.ROOT / 'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        self.assertIn("elseif op=='known_obj' then", core)
        self.assertIn("'x4lan_known',tools.saved_lua(e[3])", core)
        self.assertIn('<cue name="MtKnown"', md)
        self.assertIn("x4lan_known", md)

    def test_the_hudboxes_report_wants_the_events_deferred_no_rescans_and_the_boxes_kept(self):
        import contextlib
        import io

        def run(fixed):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    lines = []
                    for t, rescans, deferred, links in ((900, 3, 0, (100, 90, 5)), (3000, 6 if fixed else 300, 40, (160, 120, 7) if fixed else (400, 398, 200))):
                        events = ' hud_events=1/2/%d/%d/0/%d/0' % (deferred, deferred, deferred // 40) if fixed else ''
                        lines.append('[X4LAN] NATIVE_GATE PILOT_INPUTS tick=%d armed=1 present=presenting hud_zone=%d/%d/%d/3/0/0/0/3e71c>1c7bb%s sound=1'
                                     % (t, 1 if k > 1 else 0, t, rescans if k > 1 else 0, events))
                        lines.append('[X4LAN] NATIVE_GATE HUD_BOXES tick=%d armed=1 off=0 calls=9 links=%d/%d/%d' % ((t,) + links))
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                check = action_tests.Checks()
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    action_tests.HudBoxes.logs_report(check, paths, SimpleNamespace())
                return check.failed, out.getvalue()

        action_tests.set_players(2)
        failed, text = run(fixed=True)
        self.assertEqual(failed, 0, text)
        self.assertIn('client 2, ticks 900..3000: rescans 3, events zone 0, section 40, deferred 40, skipped 0, forced 1, rng 0, '
                      'target elements got/lost/back 60/30/2, present at the end 40', text)
        failed, text = run(fixed=False)            # 0.25.2: no hud_events, a rescan per section, the elements made again
        self.assertIn('events_deferred FAIL client 2', text)
        self.assertIn('no_churn  FAIL client 2: the zone scanners rescanned 297 times', text)
        self.assertIn('boxes_kept FAIL client 2: target elements lost and back within 60 calls 195', text)
        self.assertEqual(failed, 3, text)

    def test_the_map_travel_report_wants_travel_and_speed_kept_through_the_map(self):
        import contextlib
        import io
        look = 'activity=%s autopilot=false assist=true tint_skipped=0 sound_skipped=0'
        place = 'sector=x zone=y highway=nil pos=0,0,%d speed=-1 activity=%s ai=nil/nil'

        def chain(map_speed, map_activity):
            rows, t = [('travel_on', 10, look % 'travel')], 500
            for name, v, act in (('fast', 2400, 'travel'), ('in_map', map_speed, map_activity), ('in_map2', map_speed, map_activity),
                                 ('after', 2400, 'travel')):
                rows += [(name, t, place % (t * 100, act)), (name + '_b', t + 30, place % (t * 100 + v, act)),
                         (name + '_mode', t + 31, look % act)]
                t += 200
            return rows + [('travel_off', t, look % 'none')]

        def run(p2_speed, p2_activity):
            with tempfile.TemporaryDirectory() as tmp:
                paths = []
                for k in (1, 2):
                    steps = chain(2400, 'travel') if k == 1 else chain(p2_speed, p2_activity)
                    lines = ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s scope=1' %
                             (t + 3000 * (k - 1), name, n, t, text) for n, (name, t, text) in enumerate(steps, 1)]
                    lines.append('[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=chain_end ok=true steps=9/9 scope=1' % (3000 * k))
                    lines += ['[X4LAN] NATIVE_GATE DIGEST_PARTS tick=%d hash=%d world=aa records=bb inputs=cc rid=dd' % (t, t) for t in (1, 2, 1799, 1800)]
                    lines += ['[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=ship_look ok=true result=ship=%d at=1/2/3' % (t, s) for t in (340, 640) for s in (1, 2)]
                    path = Path(tmp)/('c%d.log' % k)
                    path.write_text('\n'.join(lines), encoding='utf-8')
                    paths.append(path)
                out = io.StringIO()
                with contextlib.redirect_stdout(out):
                    n = action_tests.report(action_tests.MapTravel, paths, None, SimpleNamespace(open_ticks=450, menu='MapMenu'))
                return n, out.getvalue()
        n, text = run(2400, 'travel')
        self.assertEqual(n, 0, text)
        self.assertIn('fast      ok   player 2: 2400 m/s in travel before the map', text)
        # 0.24: player 2's travel went off with the map, or the ship was held at its normal top speed
        n, text = run(0, 'none')
        self.assertEqual(n, 4, text)
        self.assertIn('activity  FAIL player 2: travel just after the map opened (activity=none', text)
        n, text = run(157, 'travel')
        self.assertEqual(n, 2, text)
        self.assertIn('speed     FAIL player 2: 157 m/s with the map open (2400 before the map', text)

    def test_what_went_wrong_is_named(self):
        def unsold(k, lines):
            return [x for x in lines if 'step=sold ' not in x] if k == 2 else lines
        n, text = self.failed(unsold)
        self.assertEqual(n, 1, text)
        self.assertIn('sold      FAIL player 2', text)

        def account(k, lines):
            return [x.replace('5958260,5958260', '5958261,5958261') for x in lines] if k == 2 else lines
        n, text = self.failed(account)
        self.assertEqual(n, 1, text)
        self.assertIn('account   FAIL', text)

        def blocked(k, lines):          # the calls trade, but a person's click on Confirm would be refused
            return [x.replace('ok=true open why=shared entry=', 'ok=true blocked entry=') for x in lines]
        n, text = self.failed(blocked)
        self.assertEqual(n, 2, text)
        import contextlib
        import io
        printed = io.StringIO()
        with contextlib.redirect_stdout(printed):
            self.assertEqual(action_tests.main(['plan', 'trade']), 0)
        self.assertIn("'trade_menu_open'", printed.getvalue())          # the default is the menu-driven run
        self.assertIn('offered   FAIL player 1: the trade menu', text)
        self.assertIn('REFUSED to a person in this session (blocked entry=MapMenu.buttonConfirmTrade)', text)

        def refused(k, lines):          # what a client was refused is named (a note: the checks say what it cost)
            return lines + ['[X4LAN] NATIVE_GATE UI_REPLAY_REFUSED what=MapMenu.buttonHire why=slot'] * 2 if k == 2 else lines
        n, text = self.failed(refused)
        self.assertEqual(n, 0, text)
        self.assertIn("refused   note player 2's client was refused: MapMenu.buttonHire (slot) x2", text)

        def reading(k, lines):
            return [x.replace('tick=640 op=cargo ok=true result=amount=20', 'tick=640 op=cargo ok=true result=amount=19') for x in lines] if k == 2 else lines
        n, text = self.failed(reading)
        self.assertEqual(n, 1, text)
        self.assertIn('readings  FAIL 2 readings differ, the first at tick 640', text)

        def world(k, lines):
            return [x.replace('tick=1800 hash=1800 world=aa', 'tick=1800 hash=1800 world=ab') for x in lines] if k == 2 else lines
        n, text = self.failed(world)
        self.assertEqual(n, 1, text)
        self.assertIn('in sync   FAIL world differs at 1 ticks from tick 1800', text)

        def short(k, lines):          # a run that ends before the first capture of the world has compared no world
            return [x for x in lines if 'DIGEST_PARTS tick=1799' not in x and 'DIGEST_PARTS tick=1800' not in x]
        n, text = self.failed(short)
        self.assertEqual(n, 1, text)
        self.assertIn('in sync   FAIL the run ended before the first capture of the whole world (tick 1800)', text)

        def stopped(k, lines):
            return lines[:5] + ['[X4LAN] NATIVE_GATE STOP reason=3'] if k == 1 else lines
        n, text = self.failed(stopped)
        self.assertGreaterEqual(n, 3, text)
        self.assertIn('running   FAIL', text)
        self.assertIn('chain     FAIL player 1: no end row', text)

    def test_the_plan_is_a_chain_per_player_with_the_fixtures_first(self):
        plan = action_tests.Trade.plan(self.args())
        self.assertEqual(len(plan), 2)
        for k, client in enumerate(plan, 1):
            self.assertEqual(client[:3], [(30, 'dock_kit', 1), (30, 'dock_kit', 2), (40, 'wallet', 50000)])
            tick, op, limit, steps = client[3]
            self.assertEqual((tick, op), (60 + 30 * (k - 1), 'chain'))
            names = [s[0] for s in steps]
            self.assertEqual(len(names), len(set(names)))
            self.assertIn(('buy', 'op', 'trade_buy', action_tests.Trade.BUY, 'foodrations', 20, k, 1), steps)
            self.assertIn(('sell', 'op', 'trade_sell', action_tests.Trade.SELL, 'foodrations', 20, k, 1), steps)
        by_menu = self.args()
        by_menu.by = 'menu'
        steps = action_tests.Trade.plan(by_menu)[1][3][3]          # player 2's chain: the stock menus' own handlers
        for step in (('open_buy', 'op', 'trade_menu_open', action_tests.Trade.BUY), ('amount_buy', 'op', 'trade_menu_amount', 'foodrations', 20),
                     ('buy', 'op', 'menu_call', 'MapMenu', 'buttonConfirmTrade'), ('amount_sell', 'op', 'trade_menu_amount', 'foodrations', -20),
                     ('sell', 'op', 'menu_call', 'MapMenu', 'buttonConfirmTrade')):
            self.assertIn(step, steps)
        self.assertFalse(any(s[2] in ('trade_buy', 'trade_sell') for s in steps if len(s) > 2))
        full = action_tests.full_plan(action_tests.Trade, self.args())
        for client in full:          # the watch: the same readings at the same ticks in both plans; each client's top bar
            self.assertEqual([x for x in client if x[1] == 'every'], [(60, 'every', action_tests.DUE_EVERY, 14249, [('trade_due',)]),
                                                                      (300, 'every', 300, 14249, [('cargo', 'foodrations', 1), ('cargo', 'foodrations', 2)])])
        lua, _ = uirep.client()
        self.assertEqual(lua.eval('#' + rig.lua(full)), 2)          # the plan's text is Lua



class DueReportTests(unittest.TestCase):
    """The top bar's due from trades after each trade order (fleettrade strict, trade a note), from made-up rows."""
    @staticmethod
    def clients(late=0, stale_on=None):
        # player k's purchase Confirm at 1000 + 2000 * (k - 1), its sale 500 ticks later; each applied 4 ticks after
        out = {n: {'steps': {}, 'ops': {'trade_due': []}, 'applied': []} for n in (1, 2)}
        for k in (1, 2):
            for i, name in enumerate(('buy', 'sell')):
                click = 1000 + 2000 * (k - 1) + 500 * i
                out[k]['steps'][name] = [{'tick': click, 'ok': True, 'text': 'lua', 'n': 1, 'at': click}]
                for n in (1, 2):
                    out[n]['applied'].append((click + 4, k, 'AddTradeToShipQueue'))
                    state = 'stale' if stale_on == (n, k, name) else ('shown' if name == 'sell' else 'zero')
                    out[n]['ops']['trade_due'].append((click + 4 + 2 + late, True, 'due=%s real=0 display=0' % state))
                    out[n]['ops']['trade_due'].append((click - 2, True, 'due=zero real=0 display=0'))
        return out

    def run_check(self, clients, strict=True):
        import contextlib
        import io
        action_tests.set_players(2)
        check = action_tests.Checks()
        with contextlib.redirect_stdout(io.StringIO()) as out:
            action_tests.due_check(check, clients, SimpleNamespace(), ('buy', 'sell'), strict)
        return check.failed, out.getvalue()

    def test_the_first_reading_after_each_apply_on_every_client(self):
        failed, text = self.run_check(self.clients())
        self.assertEqual(failed, 0, text)
        self.assertIn('player 2, sell: Confirm at tick 3500, applied at 3504 (4 ticks); the top bar: client 1 2 ticks after the apply: due=shown', text)
        failed, text = self.run_check(self.clients(late=40))          # the 5-second cache: the display came 42 ticks late
        self.assertEqual(failed, 4, text)
        failed, text = self.run_check(self.clients(stale_on=(2, 1, 'sell')))   # client 2 still showed the old sum
        self.assertEqual(failed, 1, text)
        self.assertIn('due       FAIL player 1, sell', text)
        failed, text = self.run_check(self.clients(late=40), strict=False)
        self.assertEqual(failed, 0, text)

    def test_a_confirm_without_an_apply_is_named(self):
        clients = self.clients()
        for n in (1, 2):
            clients[n]['applied'] = [x for x in clients[n]['applied'] if x[1] != 2]
        failed, text = self.run_check(clients)
        self.assertEqual(failed, 2, text)
        self.assertIn('player 2, buy: no trade order applied after the Confirm (tick 3000)', text)

    def test_a_refused_apply_fails_the_premise_and_is_named(self):
        # run ftr2 (10 Dec): player 2's orders refused not_owner on both clients counted as "applied at 507", and the
        # purchase's due=zero (X4 shows no purchase) then read as a pass
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp)/'c.log'
            path.write_text('[=ERROR=] 26.04 [X4LAN] NATIVE_GATE UI_REPLAY_APPLIED tick=3004 slot=2 op=88 result=refused what=AddTradeToShipQueue not_owner\n'
                            '[X4LAN] NATIVE_GATE UI_REPLAY_APPLIED tick=3504 slot=2 op=88 result=refused what=AddTradeToShipQueue not_owner\n', encoding='utf-8')
            parsed = action_tests.parse(path)
        self.assertEqual(parsed['applied'], [])
        clients = self.clients()
        for n in (1, 2):
            clients[n]['applied'] = [x for x in clients[n]['applied'] if x[1] != 2]
            clients[n]['unapplied'] = parsed['unapplied']
        failed, text = self.run_check(clients)
        self.assertEqual(failed, 2, text)
        self.assertIn('player 2, buy: no trade order applied after the Confirm (tick 3000; refused at tick 3004: not_owner)', text)
        self.assertIn('player 2, sell: no trade order applied after the Confirm (tick 3500; refused at tick 3504: not_owner)', text)

    def test_the_fleettrade_plan_reads_the_top_bar_on_both_clients(self):
        plan = action_tests.FleetTrade.plan(SimpleNamespace(credits=50000, ware='foodrations', amount=20, buy_station='a', sell_station='b'))
        for client in plan:
            self.assertIn((action_tests.DUE_FROM, 'every', action_tests.DUE_EVERY, 12 * 60 * 30 - 151, [('trade_due',)]), client)

    def test_the_readings_begin_before_any_confirm(self):
        # fleettrade live (10 Dec): the purchases applied at ticks 187 and 217, before readings that began at 300
        a = SimpleNamespace(credits=50000, ware='foodrations', amount=20, buy_station='a', sell_station='b')
        for plan in (action_tests.FleetTrade.plan(a),):          # (trade's plan takes the same due_reads)
            for client in plan:
                start = min(e[0] for e in client if e[1] == 'chain')
                reads = [e[0] for e in client if e[1] == 'every' and e[4] == [('trade_due',)]]
                self.assertEqual(len(reads), 1)
                self.assertLessEqual(reads[0], start)          # no Confirm of a chain can come before its start
        self.assertLess(action_tests.DUE_FROM + action_tests.DUE_EVERY, 187)

    def test_an_apply_before_the_readings_is_named(self):
        clients = self.clients()
        for n in (1, 2):
            clients[n]['steps'] = {name: [dict(r, tick=r['tick'] - 1000 + 20) for r in rows] for name, rows in clients[n]['steps'].items()}
            clients[n]['applied'] = [(t - 1000 + 20 if k == 1 else t, k, w) for t, k, w in clients[n]['applied']]
        failed, text = self.run_check(clients)
        self.assertIn('(the readings begin at tick %d, after this apply)' % action_tests.DUE_FROM, text)


class AlertsReportTests(unittest.TestCase):
    """The alerts and personnel scenarios' reports, from made-up rows."""
    @staticmethod
    def client(logbook_after, end='alerts=0 list= owners= logbook_alerts=2'):
        def row(tick, text):
            return [{'tick': tick, 'ok': True, 'text': text}]
        return {'steps': {'seen': row(320, 'alerts=1 list=X4LAN_P2_Alert owners=2 logbook_alerts=0'),
                          'look_start': row(300, 'alerts=0 list= owners= logbook_alerts=0'),
                          'look_fired': row(2400, 'alerts=1 list=X4LAN_P2_Alert owners=2 logbook_alerts=%d' % logbook_after),
                          'unmuted': row(2600, 'alerts=1 list=X4LAN_P2_Alert owners=2 logbook_alerts=2'),
                          'gone': row(3000, 'alerts=0 list= owners= logbook_alerts=2'), 'look_end': row(3200, end),
                          'add': row(300, 'alert_add X4LAN_P2_Alert sector=1 sent=true')}, 'ops': {}}

    def run_report(self, scenario, clients):
        import contextlib
        import io
        check = action_tests.Checks()
        with contextlib.redirect_stdout(io.StringIO()) as out:
            scenario.report(check, clients, SimpleNamespace())
        return check.failed, out.getvalue()

    def test_a_match_on_every_client_alike_passes(self):
        failed, text = self.run_report(action_tests.Alerts, {1: self.client(2), 2: self.client(2)})
        self.assertEqual(failed, 0, text)

    def test_no_match_or_a_client_apart_fails(self):
        failed, text = self.run_report(action_tests.Alerts, {1: self.client(0), 2: self.client(0)})
        self.assertEqual(failed, 2, text)                                 # no logbook entry on either client
        failed, text = self.run_report(action_tests.Alerts, {1: self.client(2), 2: self.client(3)})
        self.assertEqual(failed, 1, text)                                 # the clients differ
        self.assertIn('same', text)

    def test_personnel(self):
        def client(pilot):
            return {'steps': {'no_captain': [{'tick': 200, 'ok': True, 'text': 'owner=player pilot=0 people=2/3'}],
                              'captain': [{'tick': 400, 'ok': True, 'text': 'owner=player pilot=%d people=1/3' % pilot}] if pilot else [],
                              'assign': [{'tick': 300, 'ok': True, 'text': 'pilot_assign seed=77 role=service answer=nil'}]}, 'ops': {}}
        self.assertEqual(self.run_report(action_tests.Personnel, {1: client(9000), 2: client(9001)})[0], 0)
        self.assertEqual(self.run_report(action_tests.Personnel, {1: client(9000), 2: client(0)})[0], 1)

class SpeechLanguageTests(unittest.TestCase):
    """With speechlang, client 2 runs X4 in German, both players dock in two clusters; the
    report compares every client's line ends and asks for table hits."""
    def test_the_plan_and_the_language(self):
        plan = action_tests.SpeechLanguage.plan(SimpleNamespace())
        self.assertEqual(len(plan), 2)
        warps = [f for f in plan[0] if f[1] == 'sector_warp']
        self.assertEqual(sorted(w[2] for w in warps), [1, 2])
        self.assertNotEqual(action_tests.DockFeed.PLACES[1][0], action_tests.DockFeed.PLACES[2][0])   # players apart
        chains = [step for step in plan[1] if step[1] == 'chain']
        self.assertEqual(chains[0][3][0][3], 'dock_station')
        self.assertEqual(action_tests.SpeechLanguage.env, {'X4LS_CLIENT_LANGUAGE': '2:49'})
        self.assertIn(action_tests.SpeechLanguage, action_tests.SCENARIOS.values())

    def report(self, rows1, rows2):
        with tempfile.TemporaryDirectory() as tmp:
            logs = [Path(tmp) / 'c1.log', Path(tmp) / 'c2.log']
            logs[0].write_text('\n'.join(rows1) + '\n', encoding='utf-8')
            logs[1].write_text('\n'.join(rows2) + '\n', encoding='utf-8')
            check, notes = action_tests.Checks(), []
            check.note = lambda name, detail: notes.append((name, detail))
            action_tests.SpeechLanguage.logs_report(check, logs, SimpleNamespace())
            return check.failed

    END = ('[X4LAN] NATIVE_GATE SPEECH_END tick=%d speaker=15e29e owner=1 scope=0 caller=0 interrupted=0 state=4 line=1/1 '
           'clock=0 start=0 duration=%s')
    STATUS = '[X4LAN] NATIVE_GATE SPEECH_LANGUAGE tick=600 installed=1 on=1 entries=150000 hits=%d misses=0 x4=0 why=-'

    def test_equal_ends_pass(self):
        rows = [self.END % (700, '3ff8000000000000'), self.STATUS % 3]
        self.assertFalse(self.report(rows, rows))

    def test_a_german_end_fails(self):
        self.assertTrue(self.report([self.END % (700, '3ff8000000000000'), self.STATUS % 3],
                                    [self.END % (712, '4000cccccccccccd'), self.STATUS % 3]))

    def test_no_table_hits_fail(self):
        rows = [self.END % (700, '3ff8000000000000'), self.STATUS % 0]
        self.assertTrue(self.report(rows, rows))


class TargetReadoutTests(unittest.TestCase):
    """Compare target-name requests when only one player steers by mouse."""

    def test_the_plan(self):
        plan = action_tests.TargetReadout.plan(SimpleNamespace())
        self.assertEqual(len(plan), 2)
        one, two = plan[0][0][3], plan[1][0][3]
        self.assertNotIn('steer', [s[0] for s in one])                     # player 1 leaves its mouse steering off
        self.assertEqual(two[0], ('steer', 'op', 'steer_set', 1))
        clicks = [s for s in two if s[0].startswith('target') and s[1] == 'op']
        self.assertEqual([s[3] for s in clicks], list(action_tests.TargetReadout.TARGETS[2]))
        gaps = [s for s in two if s[0].startswith('gap')]
        self.assertTrue(all(s[2] == 10 for s in gaps))
        self.assertIn(action_tests.TargetReadout, action_tests.SCENARIOS.values())

    def report(self, rows1, rows2):
        with tempfile.TemporaryDirectory() as tmp:
            logs = [Path(tmp) / 'c1.log', Path(tmp) / 'c2.log']
            logs[0].write_text('\n'.join(rows1) + '\n', encoding='utf-8')
            logs[1].write_text('\n'.join(rows2) + '\n', encoding='utf-8')
            check, notes = action_tests.Checks(), []
            check.note = lambda name, detail: notes.append((name, detail))
            action_tests.TargetReadout.logs_report(check, logs, SimpleNamespace())
            return check.failed, notes

    def test_one_clients_readouts_fail(self):
        readout = ('[X4LAN] NATIVE_GATE SPEECH_REQUEST tick=200 speaker=42 line=20102:1131 count=1 owner=2 scope=2 '
                   'state=0/4 result=1 cue=-')
        docking = ('[X4LAN] NATIVE_GATE SPEECH_REQUEST tick=240 speaker=42 line=10002:555 count=1 owner=2 scope=2 '
                   'state=0/4 result=1 cue=-')
        failed, notes = self.report([docking], [readout, docking])
        self.assertEqual(failed, 1)
        self.assertIn('client 2: 1 target name requests', notes[1][1])
        self.assertIn('no field (older gate)', notes[1][1])

    def test_none_with_the_readout_off_pass(self):
        status = '[X4LAN] NATIVE_GATE SPEECH_LOCAL tick=%d armed=1 muted=0 convs=0 readout=0/%d/%d'
        failed, notes = self.report([status % (600, 0, 0)], [status % (600, 3, 3)])
        self.assertEqual(failed, 0)
        self.assertIn('readout=0/3/3', notes[1][1])


class MapDragTests(unittest.TestCase):
    """mapdrag (native_gate_ui_frames' A/B): the map's client opens the map, the wheel steps by the map's own handlers come in
    pairs while it is open, then the information menu; the report reads that client's UI_FRAMES rows."""
    def args(self, **more):
        values = dict(who=2, ticks=18000, info_ticks=2700, zoom_every=120, no_drag=False)
        values.update(more)
        return SimpleNamespace(**values)

    def test_the_plan(self):
        a = self.args()
        plan = action_tests.MapDrag.plan(a)
        self.assertEqual(len(plan), 2)
        self.assertEqual([e[1] for e in plan[0]], ['chain'])                       # the other player only waits
        chain = plan[1][0][3]
        names = [s[0] for s in chain]
        self.assertEqual(names[:4], ['before', 'open', 'open_wait', 'open_look'])
        self.assertIn(('info', 'op', 'menu_open', 'PlayerInfoMenu'), chain)
        open_at = 90 + 600
        close_at = open_at + 90 + 18000
        zoom = [e for e in plan[1] if e[1] == 'every']
        self.assertEqual([(e[0], e[2], e[4][0][2]) for e in zoom], [(open_at + 120, 240, 'onRenderTargetCombinedScrollDown'),
                                                                    (open_at + 240, 240, 'onRenderTargetCombinedScrollUp')])
        self.assertTrue(all(open_at + 90 < e[0] and e[3] < close_at for e in zoom))   # only while the map is shown
        self.assertEqual([e for e in action_tests.MapDrag.plan(self.args(who=1))[1] if e[1] == 'every'], [])

    def test_the_report_reads_the_ui_frames_rows(self):
        rows = ['[X4LAN] NATIVE_GATE UI_FRAMES tick=%d mode=on stage=running passes=%d ui_mean_us=900 maps=%d map=10/20/30 moved=9/19/29 '
                'age_us=20000/1/2 win_moved=%d map_fps_x10=%d ui_fps_x10=%d win_age_us=%d' % (t, t, t, moved, fps, ui, age)
                for t, moved, fps, ui, age in ((300, 0, 0, 0, 0), (600, 100, 580, 590, 2500), (900, 120, 600, 600, 2000), (1200, 90, 560, 0, 3000))]
        with tempfile.TemporaryDirectory() as tmp:
            logs = [Path(tmp) / 'c1.log', Path(tmp) / 'c2.log']
            logs[0].write_text('', encoding='utf-8')
            logs[1].write_text('\n'.join(rows) + '\n', encoding='utf-8')
            out = []
            check = action_tests.Checks()
            check.note = lambda name, detail: out.append((name, detail))
            action_tests.MapDrag.logs_report(check, logs, self.args())
            self.assertEqual(len(out), 1)
            self.assertIn('3 status windows with the map moving: its picture changed 58.0 times a second (median; max 60.0), 2.5 ms old', out[0][1])
            self.assertIn('UI updates 60.0 a second (median of 2 windows', out[0][1])
            out.clear()
            action_tests.MapDrag.logs_report(check, logs, self.args(who=1))
            self.assertIn('no UI_FRAMES row', out[0][1])

    def test_the_leave_report_reads_the_state_end_and_the_teardown_give(self):
        rows = ['[Init   ] 0.00 Entering startmenu in 9.00 (611726)',
                '[=ERROR=] 9.0 [X4LAN] NATIVE_GATE HUD_BOXES tick=1500 armed=1 injected=1 calls=900 closed=0 gone=0',
                '[Init   ] 0.00 Entering startmenu in 9.00 (611726)',
                '[=ERROR=] 0.1 [X4LAN] NATIVE_GATE HUD_BOXES_EARLIER armed=1 injected=1 calls=901 closed=1 gone=0 notes=0',
                '[=ERROR=] 0.1 [X4LAN] NATIVE_GATE MASS_TRAFFIC_EARLIER mode=sync armed=0 failures=0 stride=2 stride_skips=776 teardown_gives=1']
        with tempfile.TemporaryDirectory() as tmp:
            logs = [Path(tmp) / 'c1' / 'x4.log', Path(tmp) / 'c2' / 'x4.log']
            for log in logs:
                log.parent.mkdir()
            logs[0].write_text('', encoding='utf-8')
            logs[1].write_text('\n'.join(rows) + '\n', encoding='utf-8')
            results, notes = {}, {}

            class Record(action_tests.Checks):
                def __call__(self, name, ok, detail):
                    results[name] = (ok, detail)
                def note(self, name, detail):
                    notes[name] = detail
            action_tests.Leave.run_report(Record(), logs, None, self.args())
            self.assertTrue(results['boxes_2'][0] and results['no_crash_2'][0] and results['menu_up_2'][0] and results['state_end_2'][0])
            self.assertEqual(notes['teardown_2'], "player 2's exit met a held pass: stride=2 stride_skips=776 teardown_gives=1")
            # a teardown on a frame without a held pass: no row, no note
            logs[1].write_text('\n'.join(rows[:-1]) + '\n', encoding='utf-8')
            results.clear();notes.clear()
            action_tests.Leave.run_report(Record(), logs, None, self.args())
            self.assertTrue(results['state_end_2'][0])
            self.assertNotIn('teardown_2', notes)
            # the gate's stop dropped the boxes' state before X4 closed that Lua state (armed=0, neither counter: 5 Dec)
            dropped = rows[:3] + ['[=ERROR=] 0.1 [X4LAN] NATIVE_GATE HUD_BOXES_EARLIER armed=0 off=0 why=- injected=1 calls=901 closed=0 gone=0']
            logs[1].write_text('\n'.join(dropped) + '\n', encoding='utf-8')
            results.clear()
            action_tests.Leave.run_report(Record(), logs, None, self.args())
            self.assertTrue(results['state_end_2'][0])
            # still armed with its state kept: a failure
            kept = rows[:3] + ['[=ERROR=] 0.1 [X4LAN] NATIVE_GATE HUD_BOXES_EARLIER armed=1 off=0 why=- injected=1 calls=901 closed=0 gone=0']
            logs[1].write_text('\n'.join(kept) + '\n', encoding='utf-8')
            results.clear()
            action_tests.Leave.run_report(Record(), logs, None, self.args())
            self.assertFalse(results['state_end_2'][0])


class SuitKitTests(unittest.TestCase):
    """action_tests.py suitkit: each player's suit made of its own inventory. Synthetic: the plan's ticks, the verdict on
    made-up step rows, and the suit_kit / inv_kit ops under LuaJIT on a mocked suit (no X4; the live run shows the game)."""
    L = 'weapon_gen_spacesuit_demolition_01_mk1'
    INV = {1: 'inv=bomb_player_limpet_emp_01_mk1:6,weapon_gen_spacesuit_demolition_01_mk1:1,weapon_gen_spacesuit_laser_02_mk1:1',
           2: 'inv=engine_gen_spacesuit_01_mk2:1,weapon_gen_spacesuit_repairlaser_01_mk1:1',
           3: 'inv=bomb_player_limpet_mine_01_mk1:4,weapon_gen_spacesuit_demolition_01_mk1:1'}
    KIT = {1: 'suit=spacesuit_gen_01_macro weapons=spacesuit_gen_bomblauncher_01_macro,spacesuit_gen_laser_02_macro '
              'engines=engine_gen_spacesuit_01_mk1_macro ammo=bomb_player_limpet_emp_01_mk1_macro ',
           2: 'suit=spacesuit_gen_01_macro weapons=spacesuit_gen_repairweapon_01_macro engines=engine_gen_spacesuit_01_mk2_macro ammo=- ',
           3: 'suit=spacesuit_gen_01_macro weapons=spacesuit_gen_bomblauncher_01_macro engines=engine_gen_spacesuit_01_mk1_macro '
              'ammo=bomb_player_limpet_mine_01_mk1_macro '}
    LATER = {1: ',engine_gen_spacesuit_01_mk2:1', 2: ',bomb_player_limpet_emp_01_mk1:5,weapon_gen_spacesuit_laser_02_mk1:1', 3: ''}

    class Check:
        def __init__(self):
            self.results, self.notes = [], []

        def __call__(self, mark, ok, text):
            self.results.append((mark, ok, text))

        def note(self, mark, text):
            self.notes.append((mark, text))

    def clients(self, kit=None, inv=None):
        kit, inv = {**self.KIT, **(kit or {})}, {**self.INV, **(inv or {})}

        def step(tick, text):
            return [{'tick': tick, 'n': 1, 'at': 1, 'ok': True, 'text': text}]
        out = {}
        for k in (1, 2, 3):
            eject = 1790 if k == 3 else 660
            out[k] = {'steps': {'inv0': step(150 + 30 * (k - 1), self.INV[k]), 'inv': step(eject, inv[k]), 'kit': step(eject + 300, kit[k] + inv[k]),
                                'kit_after': step(2300, kit[k] + inv[k] + self.LATER[k])}}
        return out

    def verdict(self, clients):
        action_tests.set_players(3)
        check = self.Check()
        action_tests.SuitKit.report(check, clients, SimpleNamespace(clients=3))
        return check

    def test_three_inventories_three_suits_pass(self):
        check = self.verdict(self.clients())
        self.assertTrue(all(ok for _, ok, _ in check.results), check.results)
        marks = [m for m, _, _ in check.results]
        self.assertEqual(marks.count('weapons'), 3)
        self.assertIn('different', marks)
        self.assertEqual([m for m in marks if m in ('own', 'later')], ['later', 'later', 'own'])
        self.assertIn(action_tests.SuitKit, action_tests.SCENARIOS.values())

    def test_a_suit_of_another_players_wares_fails(self):
        # player 2's suit with player 1's launcher and laser: a shared inventory (the bug the test is for)
        check = self.verdict(self.clients(kit={2: self.KIT[1]}))
        failed = [m for m, ok, _ in check.results if not ok]
        self.assertEqual(failed, ['weapons', 'engine', 'ammo', 'different'])
        # player 3's inventory at its eject holding player 2's later bombs: another player's change reached it
        inv3 = self.INV[3].replace('inv=', 'inv=bomb_player_limpet_emp_01_mk1:5,')
        check = self.verdict(self.clients(inv={3: inv3}))
        self.assertEqual([m for m, ok, _ in check.results if not ok], ['own'])
        # a suit rebuilt from the later wares (player 1's engine): not what X4 does
        clients = self.clients()
        clients[1]['steps']['kit_after'][0]['text'] = self.KIT[1].replace('engine_gen_spacesuit_01_mk1_macro', 'engine_gen_spacesuit_01_mk2_macro') + self.INV[1] + self.LATER[1]
        self.assertEqual([m for m, ok, _ in self.verdict(clients).results if not ok], ['kept'])

    def test_the_plan_seeds_every_client_alike_and_player_3_goes_out_after_the_later_wares(self):
        action_tests.set_players(3)
        S = action_tests.SuitKit
        plans = S.plan(SimpleNamespace(clients=3))
        seeds = [[e for e in plan if e[1] == 'inv_seed'] for plan in plans]
        self.assertEqual(seeds[0], seeds[1])
        self.assertEqual(seeds[0], seeds[2])                                  # canonical: every client seeds every player
        self.assertEqual(sorted((e[2], e[3]) for e in seeds[0] if e[0] == S.KIT_AT),
                         sorted((k, w) for k, kit in S.KITS.items() for w, _ in kit))
        warps = [e for e in plans[0] if e[1] == 'sector_warp']
        self.assertEqual(sorted(e[2] for e in warps), [2, 3])                 # players apart

        def at(k):
            chain = [e for e in plans[k - 1] if e[1] == 'chain'][0]
            tick, out = chain[0], {}
            for step in chain[3]:
                out[step[0]] = tick
                tick += step[2] if step[1] == 'wait' else 1
            return out, tick
        for k in (1, 2, 3):
            ticks, end = at(k)
            self.assertLess(ticks['inv0'], S.LATER_AT)
            self.assertLess(end + 60, S.minutes * 60 * 30)                     # inside the window
            self.assertEqual((ticks['suit'] > S.LATER_AT), k == 3)             # players 1, 2 out before; player 3 after

    def test_the_suit_kit_op_reads_the_suit_and_the_inventory(self):
        lua, g = uirep.client()
        lua.execute('ffi=require("ffi")')
        lua.execute(WORLD)
        lua.execute(r"""
          MACROS={['101']='spacesuit_gen_01_macro',['201']='spacesuit_gen_laser_02_macro',['202']='spacesuit_gen_bomblauncher_01_macro',
                  ['301']='engine_gen_spacesuit_01_mk1_macro'}
          SUIT=101
          tools.C.GetPlayerOccupiedShipID=function() return ffi.new('uint64_t',SUIT) end
          tools.C.GetNumUpgradeSlots=function(id,macro,kind) return kind=='weapon' and 3 or kind=='engine' and 1 or 0 end
          tools.C.GetUpgradeSlotCurrentComponent=function(id,kind,i)
            local ids={weapon={202,0,201},engine={301}}
            return ffi.new('uint64_t',ids[kind][i]) end
          tools.C.IsComponentClass=function(id,class) return class=='bomblauncher' and tonumber(id)==202 end
          tools.C.GetCurrentAmmoOfWeapon=function(id) return 'bomb_player_limpet_emp_01_mk1_macro' end
          tools.env.ConvertStringToLuaID=function(s) return 'L'..s end
          tools.env.GetComponentData=function(id,key) assert(key=='macro');return MACROS[id:sub(2)] end
          tools.env.GetPlayerInventory=function() return {weapon_gen_spacesuit_laser_02_mk1={amount=1},bomb_player_limpet_emp_01_mk1={amount=6},
            software_hackerspacesuitmk1={amount=1},inv_food={amount=3},engine_gen_spacesuit_01_mk2={amount=0}} end
          rows=run({{5,'suit_kit'},{6,'inv_kit'}},8)
          SUIT=0
          rows2=run({{5,'suit_kit'}},6)""")
        rows = values(g.rows)
        self.assertEqual(rows[0], '5 suit_kit true suit=spacesuit_gen_01_macro weapons=spacesuit_gen_bomblauncher_01_macro,'
                                  'spacesuit_gen_laser_02_macro engines=engine_gen_spacesuit_01_mk1_macro '
                                  'ammo=bomb_player_limpet_emp_01_mk1_macro inv=bomb_player_limpet_emp_01_mk1:6,weapon_gen_spacesuit_laser_02_mk1:1')
        self.assertEqual(rows[1], '6 inv_kit true inv=bomb_player_limpet_emp_01_mk1:6,weapon_gen_spacesuit_laser_02_mk1:1')
        self.assertEqual(values(g.rows2)[0], '5 suit_kit true no_suit inv=bomb_player_limpet_emp_01_mk1:6,weapon_gen_spacesuit_laser_02_mk1:1')
        kit = action_tests.SuitKit.read(rows[0].split(' ', 3)[3])
        self.assertEqual(kit['ammo'], ['bomb_player_limpet_emp_01_mk1_macro'])
        self.assertEqual(kit['inv'], {'bomb_player_limpet_emp_01_mk1': 6, 'weapon_gen_spacesuit_laser_02_mk1': 1})



class BombThrowTests(unittest.TestCase):
    """action_tests.py bombthrow: the plan's ticks and the verdict on made-up rows (no X4; the live run shows the game)."""

    class Check:
        def __init__(self):
            self.results = []

        def __call__(self, mark, ok, text):
            self.results.append((mark, ok, text))

        def note(self, mark, text):
            pass

    def test_the_target_goes_in_front_of_the_suit_after_it_is_out_in_every_plan(self):
        action_tests.set_players(3)
        B = action_tests.BombThrow
        plans = B.plan(SimpleNamespace(players='', metres=20, clients=3))
        fixtures = [[e for e in plan if e[1] == 'friendly'] for plan in plans]
        self.assertEqual(fixtures[0], fixtures[1])
        self.assertEqual(fixtures[0], fixtures[2])                                    # canonical
        self.assertEqual([e[2] for e in fixtures[0]], [1, 2, 3])
        self.assertTrue(all(e[6] == 20 for e in fixtures[0]))
        for k in (1, 2, 3):
            chain = [e for e in plans[k - 1] if e[1] == 'chain'][0]
            tick, at = chain[0], {}
            for step in chain[3]:
                at[step[0]] = tick
                tick += step[2] if step[1] == 'wait' else 1
            fixture = [e[0] for e in fixtures[0] if e[2] == k][0]
            self.assertLess(at['suit'], fixture)
            self.assertLess(fixture, at['launch1'])
            self.assertLess(tick + 60, B.minutes * 60 * 30)
        self.assertEqual(sorted(e[2] for e in plans[0] if e[1] == 'sector_warp'), [2, 3])   # players apart
        solo = B.plan(SimpleNamespace(players='1', metres=20, clients=3))               # --solo 1: player 1 alone throws
        self.assertEqual([e[2] for e in solo[0] if e[1] in ('friendly', 'inv_seed')], [1, 1, 1])
        self.assertIn(action_tests.BombThrow, action_tests.SCENARIOS.values())

    def test_the_verdict_wants_bombs_out_near_the_suit_and_fewer_after_the_secondary_trigger(self):
        def step(text):
            return [{'tick': 1, 'n': 1, 'at': 1, 'ok': True, 'text': text}]

        def client(after='5', placed=3, detonated=0):
            return {'steps': {'suited': step('launcher=7 group=4 set=true ammo=bomb_player_limpet_emp_01_mk1_macro held=6'),
                              'held_before': step('player=7 bomb_player_limpet_emp_01_mk1=6'),
                              'held_after': step('player=7 bomb_player_limpet_emp_01_mk1=' + after),
                              'bombs_before': step('bombs=0 nearest=- player=0'), 'placed': step('bombs=%d nearest=12 player=%d' % (placed, placed)),
                              'detonated': step('bombs=%d nearest=- player=%d' % (detonated, detonated))}}
        action_tests.set_players(2)
        check = self.Check()
        action_tests.BombThrow.report(check, {1: client(), 2: client()}, SimpleNamespace(players=''))
        self.assertTrue(all(ok for _, ok, _ in check.results), check.results)
        check = self.Check()
        action_tests.BombThrow.report(check, {1: client(after='6', placed=0), 2: client(detonated=3)}, SimpleNamespace(players=''))
        self.assertEqual([m for m, ok, _ in check.results if not ok], ['launched', 'detonated', 'detonated'])

    def test_the_gate_row_wants_each_acting_slot_moved_and_triggered(self):
        row = ('[X4LAN] NATIVE_GATE PILOT_BOMB_STOP installed=1 why=armed check=- moves=900 elsewhere=0 other=0 refused=0 leave_fails=0 '
               'classes=0/900/0/0 capture=3/0/0/0 from=3/0 pick_lost=0 last=1200:1 slots=%s')
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'c1.log'
            action_tests.set_players(2)
            path.write_text(row % '450/60/8/3,0/0/0/0,0/0/0/0', encoding='utf-8')
            check = self.Check()
            action_tests.BombThrow.logs_report(check, [path], SimpleNamespace(players='1'))
            self.assertEqual([ok for _, ok, _ in check.results], [True])
            check = self.Check()
            action_tests.BombThrow.logs_report(check, [path], SimpleNamespace(players=''))   # slot 2 acted too but never moved
            self.assertEqual([ok for _, ok, _ in check.results], [False])



class SuitRepairTests(unittest.TestCase):
    """action_tests.py suitrepair: the plan's ticks and the verdict on made-up rows (no X4; the live run shows the game)."""

    class Check:
        def __init__(self):
            self.results = []

        def __call__(self, mark, ok, text):
            self.results.append((mark, ok, text))

        def note(self, mark, text):
            pass

    def test_holds_one_player_at_a_time_inside_the_window_and_fixtures_in_every_plan(self):
        action_tests.set_players(3)
        S = action_tests.SuitRepair
        a = SimpleNamespace(players='', clients=3)
        plans = S.plan(a)
        events = [[e for e in plan if e[1] == 'repair'] for plan in plans]
        self.assertTrue(events[0] and not events[1] and not events[2])          # UI events: client 1's plan alone (relayed to all)
        direct = [[e for e in plan if e[1] in ('sector_warp', 'inv_seed')] for plan in plans]
        self.assertEqual(direct[0], direct[1])
        self.assertEqual(direct[0], direct[2])                                   # direct calls: every plan
        holds = sorted(w for k in (1, 2, 3) for w in S.windows(k, a))
        for (a0, a1), (b0, b1) in zip(holds, holds[1:]):
            self.assertLessEqual(a1, b0)                                          # never two holders at once
        for k in (1, 2, 3):
            chain = [e for e in plans[k - 1] if e[1] == 'chain'][0]
            tick, at = chain[0], {}
            for step in chain[3]:
                at[step[0]] = tick
                tick += step[2] if step[1] == 'wait' else 1
            ship, module, leak = S.windows(k, a)
            self.assertEqual((at['ship_hold'], at['ship_off']), ship)
            self.assertEqual((at['module_hold'], at['module_off']), module)
            self.assertEqual((at['leak_hold'], at['leak_off']), leak)
            self.assertLess(at['weapon'], S.T_SHIP)
            self.assertLess(tick + 60, S.minutes * 1800)
        self.assertIn(action_tests.SuitRepair, action_tests.SCENARIOS.values())

    def logs(self, tmp, bad=None):
        """Client logs of a good run (player 1 alone, 2 clients): the drone and the module rise in player 1's holds."""
        S = action_tests.SuitRepair
        action_tests.set_players(2)
        a = SimpleNamespace(players='1', clients=2)
        (s0, s1), (m0, m1), (l0, l1) = S.windows(1, a)
        rows = ['[X4LAN] REPAIR_FIX step=ship k=1 suit=AAA-001 ship=BBB-002 hull=423 max=523 time=1',
                '[X4LAN] REPAIR_FIX step=station k=1 suit=AAA-001 station=CCC-003 modules=5 module=mod_a hull=9900 max=10000 near=x distance=10 time=2',
                '[X4LAN] REPAIR_FIX step=leak k=1 suit=AAA-001 station=CCC-003 leak=0x9 hull=38 max=40 near=y distance=8 time=3']
        for t in S.probes(a):
            ship = 423 + min(100, max(0, (t - s0) // 2)) if t > s0 else 423
            module = 9900 + min(100, max(0, (t - m0) // 2)) if t > m0 else 9900
            leak = 40 if t > l0 else 38
            if bad == 'over' and t > s1:
                ship = 600
            rows.append('[X4LAN] REPAIR_PROBE k=1 ship=%s module=%s leak=%s leak_exists=1 time=%d' % (ship, module, leak, t))
        if bad != 'no_leak':
            rows.append('[X4LAN] REPAIR_EVENT name=event_player_repaired_signal_leak player=P1 suit=AAA-001 param=null param2=CCC-003 time=99')
        paths = []
        for n in (1, 2):
            path = Path(tmp) / ('c%d.log' % n)
            text = rows if not (bad == 'split' and n == 2) else rows[:-3]
            path.write_text('\n'.join(text), encoding='utf-8')
            paths.append(path)
        return paths, a

    def test_the_verdict_on_a_good_run_and_on_what_must_fail(self):
        with tempfile.TemporaryDirectory() as tmp:
            for bad, failed in ((None, []), ('over', ['ship_repair']), ('no_leak', ['leak']), ('split', ['same'])):
                paths, a = self.logs(tmp, bad)
                check = self.Check()
                action_tests.SuitRepair.logs_report(check, paths, a)
                self.assertEqual([m for m, ok, _ in check.results if not ok], failed, (bad, check.results))


class SuitDeathTests(unittest.TestCase):
    """action_tests.py suitdeath: the actor's repair laser in every plan (slot 2..N only) and the death suit's kit row."""

    def test_the_actor_gets_the_repair_laser_in_every_plan_player_1_too(self):
        action_tests.set_players(2)
        S = action_tests.SuitDeath
        for k, want in ((2, [(45, 'inv_seed', 2, S.REPAIR, 1)]), (1, [(45, 'inv_seed', 1, S.REPAIR, 1)])):
            plans = S.plan(SimpleNamespace(actor=k, way='aboard', metres=300, mode='coop'))
            seeds = [[e for e in plan if e[1] == 'inv_seed'] for plan in plans]
            self.assertEqual(seeds, [want, want])
            self.assertTrue(all(e[0] < S.KILL_AT['aboard'] for e in want))
            chain = [e for e in plans[k - 1] if e[1] == 'chain'][0][3]
            names = [step[0] for step in chain]
            self.assertLess(names.index('weapon'), names.index('repair'))     # the repair laser in hand before the beam
            self.assertEqual(chain[names.index('weapon')][2:], ('suit_weapon', S.LASER, 1))

    def test_a_death_by_weapons_waits_for_the_suit_and_sends_the_attackers_away(self):
        action_tests.set_players(2)
        S = action_tests.SuitDeath
        a = SimpleNamespace(actor=1, way='aboard', metres=300, mode='coop', kill='weapons')
        plans = S.plan(a)
        for plan in plans:   # canonical: the same fixtures and looks in every plan
            self.assertIn((S.WEAPONS_AT - 150, 'hull_set', 1, S.WEAPONS_HULL), plan)
            self.assertIn((S.KILL_BACKSTOP, 'slot_kill', 1, 'marked'), plan)
            looks = [e[0] for e in plan if e[1] == 'where_look']
            self.assertEqual(looks[1] - looks[0], 60)
            self.assertGreaterEqual(looks[-1], S.KILL_BACKSTOP + 900)
        steps = [e for e in plans[0] if e[1] == 'chain'][0][3]
        names = [step[0] for step in steps]
        fixture = steps[names.index('fixture')]
        self.assertEqual(fixture[2:5], ('friendly', 1, S.ATTACKER % 1))
        self.assertEqual(fixture[-1], 'attack')                                # armed (no UNARMED flag): it fights back
        self.assertLess(names.index('target'), names.index('fight'))
        self.assertLess(names.index('fight'), names.index('insuit'))
        self.assertLess(names.index('insuit'), names.index('cease'))          # the guns stay on until the suit is there
        self.assertLess(names.index('cease'), names.index('end1'))            # then the attacker leaves the world
        self.assertLess(names.index('end1'), names.index('leak'))
        self.assertEqual(steps[names.index('end1')][2:], ('destroy_named', S.ATTACKER % 1, 'terran'))
        self.assertEqual(steps[names.index('settle')][2], 1)
        self.assertEqual(S.length(a), 10)
        with self.assertRaises(SystemExit):
            S.plan(SimpleNamespace(actor=1, way='suit', metres=300, mode='coop', kill='weapons'))

        def run(die):
            rows = []
            clients = {n: {'death_kinds': [(die, 1, 'die'), (die + 25, 1, 'suit')], 'ops': {}, 'steps': {}} for n in action_tests.PLAYERS}
            check = lambda mark, ok, text: rows.append((mark, ok))
            check.note = lambda *x: None
            S.report(check, clients, a)
            return dict(rows)
        self.assertTrue(run(1500)['weapons'])
        self.assertFalse(run(S.KILL_BACKSTOP)['weapons'])

    def test_the_bailed_target_bails_before_the_death_and_claims_after_it(self):
        action_tests.set_players(2)
        S = action_tests.SuitDeath
        plans = S.plan(SimpleNamespace(actor=2, way='aboard', metres=300, mode='coop', target='bailed'))
        self.assertFalse([e for plan in plans for e in plan if e[1] == 'abandon'])
        self.assertEqual([e for e in plans[0] if e[1] == 'slot_kill'], [(S.KILL_BAILED, 'slot_kill', 2, 'marked')])
        chains = [e for e in plans[1] if e[1] == 'chain']
        self.assertEqual(len(chains), 1)                                      # one chain: a second one ends the run early
        steps = chains[0][3]
        names = [step[0] for step in steps]
        self.assertEqual(steps[0][2:5], ('friendly', 2, S.NAME % 2))
        self.assertLess(names.index('bailed'), names.index('insuit'))
        self.assertLess(names.index('insuit'), names.index('leak'))          # the claim waits for the death suit
        self.assertLess(steps[names.index('bailed')][4], S.KILL_BAILED - 120) # the guns stop before the death
        self.assertIn(('boarded', 'try', 'vehicle=' + action_tests.Provoke.MACRO), [step[:3] for step in steps])
        self.assertEqual(S.length(SimpleNamespace(target='bailed')), 11)
        f = lambda at, zone='tempzone': {'sector': 's', 'zone': zone, 'at': at}
        self.assertLess(S.moved(f('0/100122/-1434'), f('0/100222/-1451')), 120)  # sd3pb: the suit ~100 m from the spot
        self.assertEqual(S.moved(f('0/0/0'), f('0/0/0', 'other')), float('inf'))
        with self.assertRaises(SystemExit):
            S.plan(SimpleNamespace(actor=2, way='suit', metres=300, mode='coop', target='bailed'))

    def test_the_kit_row_is_read_and_counts_the_death_suits_weapons(self):
        rows = ['[X4LAN] PILOT_RESPAWN_SUIT_EQUIP slot=2 wares=1/1 loadout=loadout weapons=0 macros= engine=e range=0 time=1',
                '[X4LAN] PILOT_RESPAWN_SUIT_EQUIP slot=2 wares=2/2 loadout=loadout weapons=1 '
                'macros=spacesuit_gen_repairweapon_01_macro engine=e range=9 time=2']
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp)/'c.log'
            log.write_text('\n'.join(rows))
            c = action_tests.parse(log)
        self.assertEqual(c['suit_equip'], [(2, '1/1', 0, ''), (2, '2/2', 1, 'spacesuit_gen_repairweapon_01_macro')])


class SyncVerdictTests(unittest.TestCase):
    """The rig's own verdicts: readings of clients in two languages (speechlang), and the 'in sync' row against the relay's."""
    class Check:
        def __init__(self):
            self.results, self.notes = [], []

        def __call__(self, mark, ok, text):
            self.results.append((mark, ok, text))

        def note(self, mark, text):
            self.notes.append((mark, text))

    def readings(self, language):
        action_tests.set_players(2)
        clients = {1: {'ops': {'target_look': [(300, True, 'id=7 name=Frachter speed=0')]}},
                   2: {'ops': {'target_look': [(300, True, 'id=7 name=Freighter speed=0')]}}}
        check = self.Check()
        env = {k: v for k, v in os.environ.items() if k != 'X4LS_CLIENT_LANGUAGE'}
        with mock.patch.dict(os.environ, dict(env, **({'X4LS_CLIENT_LANGUAGE': language} if language else {})), clear=True):
            action_tests.watch_check(check, clients, [('target_look',)])
        return check.results

    def test_a_name_reading_is_each_clients_own_translation_only_with_two_languages(self):
        self.assertEqual([(m, ok) for m, ok, _ in self.readings('2:49')], [('readings', True)])
        self.assertEqual([(m, ok) for m, ok, _ in self.readings(None)], [('readings', False)])

    def test_own_companies_compare_a_map_reading_without_what_is_live(self):
        # mv5b: player 2's map has IZ4 live (its own ship there), player 1's not: company vision, not a desync
        action_tests.set_players(2)
        row = 'slot=0 sector=cluster_15_sector001_macro known=true stations=14/1/%s ships=117/21/%s other2_live=%s live_by=%s'
        clients = {1: {'ops': {'mapvis_secsim': [(340, True, row % ('0/0', '0/0', 'false', ''))]}},
                   2: {'ops': {'mapvis_secsim': [(340, True, row % ('1/1', '20/20', 'true', 'teladi:20'))]}}}
        for mode, ok in (('factions', True), ('coop', False)):
            check = self.Check()
            action_tests.watch_check(check, clients, [('mapvis_secsim',)], mode)
            self.assertEqual([(m, o) for m, o, _ in check.results], [('readings', ok)])
        known = {k: {'ops': {'mapvis_secsim': [(340, True, row.replace('known=true', 'known=%s' % ('true' if k == 1 else 'false'))
                                                         % ('0/0', '0/0', 'false', ''))]}} for k in (1, 2)}
        check = self.Check()
        action_tests.watch_check(check, known, [('mapvis_secsim',)], 'factions')
        self.assertEqual([(m, o) for m, o, _ in check.results], [('readings', False)])   # what is known stays compared

    def test_the_open_maps_stations_are_counted_out_of_x4s_own_list(self):
        lua, g = ChainTests.client(self)
        lua.execute('''
          MAP={name='MapMenu',shown=true,holomap=5,renderedComponents={{id=1,name='Wharf'},{id=2,name='Unknown Station'},{id=3,name='Scout'}}}
          tools.menu=function(name) return name=='MapMenu' and MAP or nil end
          tools.env.ReadText=function(page,line) return page==20109 and line==5201 and 'Unknown Station' end
          tools.C=setmetatable({IsComponentClass=function(id,class) return class=='station' and id<3 end},{__index=tools.C})
          rows=run({{0,'map_stations'}},1);MAP.shown=false;closed=run({{0,'map_stations'}},1)''')
        self.assertEqual(values(g.rows), ['0 map_stations true drawn=2 unnamed=1 objects=3'])
        self.assertEqual(values(g.closed), ['0 map_stations true no_map'])

    def station_names(self, finder, above, among, swap=False):
        """The marks that failed, for what the two maps said (drawn, unnamed) in the two looks."""
        action_tests.set_players(2)
        line = lambda pair: [{'tick': 9, 'ok': True, 'text': 'drawn=%d unnamed=%d objects=40' % pair}]
        mine, others = {'steps': {'above_map': line(finder)}}, {'steps': {'above_map': line(above), 'among_map': line(among)}}
        check = self.Check()
        action_tests.StationNames.report(check, {1: others, 2: mine} if swap else {1: mine, 2: others}, SimpleNamespace(swap=swap))
        return [mark for mark, ok, _ in check.results if not ok]

    def test_a_station_of_another_company_alone_is_not_on_the_map_without_its_name(self):
        for swap in (False, True):
            self.assertEqual(self.station_names((7, 0), (0, 0), (5, 0), swap), [])
            self.assertEqual(self.station_names((7, 0), (7, 7), (7, 2), swap), ['above_named', 'among_named'])   # the owner's map
            self.assertEqual(self.station_names((0, 0), (0, 0), (0, 0), swap), ['found', 'among_drawn'])         # no scene at all

    def test_the_finder_is_gone_before_the_other_player_looks(self):
        for swap in (False, True):
            a = SimpleNamespace(swap=swap)
            warps = [e for e in action_tests.StationNames.plan(a)[0] if e[1] == 'sector_warp']
            finder = 2 if swap else 1
            self.assertEqual([e[2] for e in warps], [finder] * 5 + [3 - finder] * 2)
            self.assertEqual(warps[4][3], action_tests.StationNames.AWAY)
            self.assertEqual([e[0] for e in warps], sorted(e[0] for e in warps))
            self.assertGreaterEqual(warps[5][5], 80000)      # above the middle, beyond a ship's radar

    def test_mapvis_the_player_factions_scout_has_its_way_known_before_its_order(self):
        # mv5b: player 1's company is X4's player faction (autopilot over known gates only): the scout never left
        action_tests.set_players(2)
        for mode, made in (('coop', (1, 2)), ('factions', (1,))):   # coop: player 2's scout is the player faction's too
            for k in (1, 2):
                chain = action_tests.MapVis.chain(k, mock.Mock(mode=mode))
                names = [s[0] for s in chain]
                way = [s for s in chain if s[0] == 'scout_way']
                self.assertEqual(way, [('scout_way', 'op', 'known_obj', action_tests.MapVis.GATES[k])] if k in made else [])
                if way:
                    self.assertEqual(names.index('scout_way') + 1, names.index('scout'))

    def sync(self, tmp, relay_row, rid_apart=()):
        logs = []
        for k in (1, 2):
            path = Path(tmp) / ('client%d.log' % k)
            path.write_text(''.join('NATIVE_GATE DIGEST_PARTS tick=%d world=a records=b inputs=c rid=%s\n' % (
                t, 'x%d' % k if t in rid_apart else 'r') for t in range(1800, 3601, 300)), encoding='latin1')
            logs.append(path)
        (Path(tmp) / 'relay.log').write_text('NATIVE_GATE tick=3600 failure=none%s\n' % relay_row, encoding='latin1')
        check = self.Check()
        action_tests.sync_check(check, logs, tmp, need_capture=True)
        return [(m, ok, text) for m, ok, text in check.results if m == 'in sync']

    def test_a_split_the_relay_saw_fails_in_sync_even_when_it_healed(self):
        with tempfile.TemporaryDirectory() as tmp:
            (row,) = self.sync(tmp, '')
            self.assertTrue(row[1], row)
            (row,) = self.sync(tmp, ' first_mismatch=2100 mismatches=77', rid_apart=(2100, 2400))
            self.assertFalse(row[1], row)
            self.assertIn('77 mismatching steps from step 2100 (part rid)', row[2])
            (row,) = self.sync(tmp, ' first_mismatch=2000 mismatches=3', rid_apart=(2400,))
            self.assertFalse(row[1], row)
            self.assertIn('from step 2000 (part rid (first logged at 2400))', row[2])


class ChainPatternTests(unittest.TestCase):
    """A chain step's PATTERN is a Lua pattern (string.find in the chain, native_gate_ui_replay_core.lua): no alternation.
    The walk-up talk's wait was '^talk_(result|failed)': it never matched, so a good talk ran out as 'talk:never' and
    its conversation was never read (feature matrix, 13 Dec)."""

    def find(self, lua, pattern, text):
        return lua.eval('function(p, s) return string.find(s, p) ~= nil end')(pattern, text)

    def test_talk_wait_sees_the_talks_end(self):
        lua, _ = uirep.client()
        for aim, ends, not_ends in (
                (False, ['talk_result clicked=local at_click=-', 'talk_failed out_of_time phase=click'],
                 ['talk_target people=23 near=1', 'talk_aimed down=2 id=1', 'talk_click local', 'talk_faces x', 'talk_steps_back d=1']),
                (True, ['talk_aimed down=2 id=1', 'talk_failed swept=60 seen=0'],
                 ['talk_target people=23 near=1', 'talk_faces x', 'talk_steps_back d=1'])):
            a = SimpleNamespace(station='x', room='Trader', metres=15.0, aim_only=aim, players='1,2', apart=False)
            step = next(s for s in action_tests.OnFootTalk.chain(1, a) if s[0] == 'talk')
            self.assertEqual(step[1], 'until')
            for text in ends:
                self.assertTrue(self.find(lua, step[2], text), (aim, step[2], text))
            for text in not_ends:
                self.assertFalse(self.find(lua, step[2], text), (aim, step[2], text))

    def test_no_alternation_in_chain_patterns(self):
        source = (ROOT / 'tools/dev/action_tests.py').read_text(encoding='utf-8')
        bad = re.findall(r"'(?:until|poll|try)', '([^']*\|[^']*)'", source)
        self.assertEqual(bad, [], 'Lua patterns have no alternation')


if __name__ == '__main__':
    unittest.main()


class OtherShipMenusReportTests(unittest.TestCase):
    """action_tests.py other_ship_menus: the verdict on synthetic step rows (no X4; the live run is owed)."""

    @staticmethod
    def client(other_rows, own_rows='rows=4 greyed=0 main/info:open,selected_orders/follow:open', commander='gave_up'):
        def step(text, ok=True):
            return {'tick': 100, 'n': 1, 'at': 1, 'ok': ok, 'text': text}
        return {'steps': {'rows_other': [step(other_rows)], 'rows_selected': [step(other_rows)], 'rows_own': [step(own_rows)],
                          'commander': [step('state=ok commander=0 '), step(commander)], 'click_assign': [step('clicked active=false')],
                          'look_end': [step('state=ok commander=0')]}}

    def verdict(self, clients):
        results = []
        action_tests.OtherShipMenus.report(lambda mark, ok, text: results.append((mark, ok)), clients, None)
        return results

    def test_greyed_entries_pass_and_an_open_assign_fails(self):
        good = 'rows=5 greyed=3 guidance/guidance:open,main/info:open,main_assignments_defence/assign:grey,interaction/rename:grey,main_orders/removeallorders:grey'
        self.assertTrue(all(ok for _, ok in self.verdict({1: self.client(good), 2: self.client(good)})))
        self.assertEqual(action_tests.OtherShipMenus.verdicts(good)[2], ('main_assignments_defence/assign', 'grey'))
        bad = good.replace('main_assignments_defence/assign:grey', 'main_assignments_defence/assign:open').replace('greyed=3', 'greyed=2')
        failed = [mark for mark, ok in self.verdict({1: self.client(bad), 2: self.client(good)}) if not ok]
        self.assertEqual(failed, ['greyed', 'selected'])
        failed = [mark for mark, ok in self.verdict({1: self.client(good, commander='state=ok commander=5'), 2: self.client(good,
                  own_rows='rows=2 greyed=1 main/info:grey')}) if not ok]
        self.assertEqual(failed, ['unchanged', 'own'])
        self.assertIn(action_tests.OtherShipMenus, action_tests.SCENARIOS.values())


class StreamBarReportTests(unittest.TestCase):
    """action_tests.py streambar: the verdicts on synthetic logs, as a run writes them (no X4; the live run is owed)."""
    BAR = 'open=TopLevelMenu docked=false top=true talks=false full=false scene=0 cancel=-'
    GONE = 'open=- docked=false top=false talks=false full=false scene=0 cancel=-'
    SCENE = 'open=- docked=false top=false talks=false full=true scene=%d cancel=-'

    @staticmethod
    def args(*extra):
        import argparse
        s = argparse.ArgumentParser()
        action_tests.StreamBar.options(s)
        return s.parse_args(list(extra))

    def verdict(self, a, after, seat=None, other=None, closed=False):
        """The names of the checks that failed."""
        import contextlib
        import io
        p = a.presser

        def row(tick, n, step, text):
            return '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=chain ok=true result=step=%s n=%d at=%d ok=true %s' % (tick, step, n, tick, text)

        def state(at, text):
            return '[X4LAN] NATIVE_GATE MENU_STATE at=%s %s' % (at, text)

        opened = '[X4LAN] NATIVE_GATE UI_REPLAY_LOCAL what=AddUITriggeredEvent args=TopLevelMenu/ why=ui_only'
        close = '[X4LAN] NATIVE_GATE UI_REPLAY_APPLIED tick=%d slot=%d op=71 result=applied what=AddUITriggeredEvent(TopLevelMenu,menu_close)'
        during = self.SCENE % p
        mine = [state('before', self.BAR), row(400, 1, 'before', self.BAR), close % (560, p), row(620, 2, 'stream', 'opened rows=9 livestream:open clicked'), opened]
        mine += [close % (630, p)] if closed else []
        mine += [state('during', during), row(680, 3, 'during', during)]
        mine += ['[X4LAN] NATIVE_GATE ' + seat] if seat else []
        mine += [state('after', after), row(1080, 4, 'after', after), state('end', after), row(1380, 5, 'end', after)]
        seen = [row(400 + 150 * i, i + 1, 'o%d' % i if i else 'before', text) for i, text in enumerate([self.BAR, self.BAR.replace('full=false', 'full=true')] + (other or [self.BAR]))]
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(action_tests, 'PLAYERS', (1, 2)):
            logs = [Path(tmp) / 'one.log', Path(tmp) / 'two.log']
            logs[p - 1].write_text('\n'.join(mine), encoding='utf-8')
            logs[2 - p].write_text('\n'.join(seen), encoding='utf-8')
            check = action_tests.Checks()
            with contextlib.redirect_stdout(io.StringIO()) as out:
                clients = {k: action_tests.parse(path) for k, path in zip((1, 2), logs)}
                action_tests.StreamBar.report(check, clients, a)
                action_tests.StreamBar.logs_report(check, logs, a)
        failed = [line.split()[0] for line in out.getvalue().splitlines() if line.split()[1] == 'FAIL']
        self.assertEqual(len(failed), check.failed)
        return failed

    def test_the_bar_back_passes_and_a_bar_that_stays_away_fails(self):
        for p in (1, 2):
            a = self.args('--presser', str(p))
            seat = 'UI_REPLAY_SEAT tick=1005 slot=%d at=scene opened:TopLevelMenu' % p
            self.assertEqual(self.verdict(a, self.BAR, seat), [])
            self.assertEqual(self.verdict(a, self.GONE), ['after', 'end', 'asked', 'opened'])
            self.assertEqual(self.verdict(a, self.BAR, seat, other=[self.GONE]), ['other'])       # the other player's own menus changed
            self.assertEqual(self.verdict(a, self.BAR, seat.replace('opened:', 'menu:')), ['opened'])   # the bar had never gone

    def test_the_red_twin_wants_the_fault_and_what_took_the_bar(self):
        a = self.args('--cure', 'off')
        self.assertEqual(action_tests.StreamBar.more_sets(a), ['native_gate_scene_bar=false'])
        self.assertEqual(action_tests.StreamBar.more_sets(self.args()), [])
        self.assertEqual(self.verdict(a, self.GONE), [])
        self.assertEqual(self.verdict(a, self.BAR), ['red', 'red'])                 # the page of 31 Dec is wrong then
        self.assertEqual(self.verdict(a, self.GONE, closed=True), ['took'])         # an ordinary close, not the stream's

    def test_the_plan_is_a_persons_way(self):
        for p in (1, 2):
            a = self.args('--presser', str(p))
            plans = action_tests.full_plan(action_tests.StreamBar, a)
            steps = [s[2:] for s in next(e for e in plans[p - 1] if e[1] == 'chain')[3] if s[1] in ('op', 'poll')]
            order = [next(i for i, s in enumerate(steps) if s[:len(want)] == want) for want in (
                ('menu_state', 'before'), ('menu_open', 'MapMenu'), ('interact_do', p, 'livestream'), ('menu_state', 'during'),
                ('input_local', 'action', 0xa5, 0), ('menu_state', 'after'))]
            self.assertEqual(order, sorted(order))
            self.assertTrue(all((100, 'sector_warp', 3 - p) + action_tests.LiveStream.APART in plan for plan in plans))
        self.assertIn(action_tests.StreamBar, action_tests.SCENARIOS.values())


class ScanHudReportTests(unittest.TestCase):
    def test_scan_events_stay_on_the_scanning_players_screen(self):
        import contextlib
        import io

        def row(tick, kept=0, scans=0):
            return (f'NATIVE_GATE SCAN_MODE tick={tick} armed=1 hud=1/1/{kept}/{scans}:{scans}:0/{scans}/0 '
                    f'hud_why=ok levels=1/{scans * 4}/{scans}')

        windows = {1: ([{'tick': 10}], {'tick': 50}), 2: ([{'tick': 110}], {'tick': 150})}
        with tempfile.TemporaryDirectory() as tmp, mock.patch.object(action_tests, 'PLAYERS', (1, 2)), \
                mock.patch.object(action_tests.ScanMenu, 'windows', windows, create=True), \
                mock.patch.object(action_tests.ScanMenu, 'logs_report'):
            first, second = Path(tmp)/'one.log', Path(tmp)/'two.log'
            second.write_text('\n'.join([row(10), row(80, 1), row(110, 1), row(180, 1, 1)]), encoding='utf-8')
            for leaked in (0, 1):
                first.write_text('\n'.join([row(10), row(80), row(110), row(180, 0, leaked)]), encoding='utf-8')
                check = action_tests.Checks()
                with contextlib.redirect_stdout(io.StringIO()) as out:
                    action_tests.ScanHud.logs_report(check, [first, second], SimpleNamespace())
                self.assertEqual(check.failed, leaked, out.getvalue())
                self.assertIn('presentation 4 times, 1 raised', out.getvalue())
                if leaked:
                    self.assertIn('hud_other FAIL client 1', out.getvalue())


class OnFootTalkTests(unittest.TestCase):
    """Scenario onfoottalk and the core ops person_look / person_talk (9 Dec: player 1 could not talk to a story person
    by a click). Synthetic: a walking player in a station's frame, a person 5 m ahead, the walk and look keys moving the
    player and its view, a crosshair that names the person when the view is on its chest."""
    WORLD = r'''
      pcall(ffi.cdef,'typedef uint64_t UniverseID;')
      ME={x=0,y=1.7,z=0,yaw=0,pitch=0};HELD={};INJECTED={};CLICKS={};ids={}
      PERSON={id='1005',x=0,y=0,z=5}
      local function luaid(d) local u=newproxy(true);ids[u]=d;return u end
      NPC,FIG=luaid('1005'),luaid('2001')
      gate={person_look=function(id) return 'npc=1 attention=11 body=1 flags=0x0 nobody_flag=0 anim=1 id='..tostring(id) end}
      function gate.pilot_stock_inject(kind,id,value)
        INJECTED[#INJECTED+1]=kind..':'..id..':'..tostring(value)
        if kind=='state' then HELD[id]=value==1;if id==0x82 and value==1 then CLICKS[#CLICKS+1]='record' end
        elseif id==0xd then ME.yaw=ME.yaw+value*(YAW_RATE or 0.016) elseif id==0xe then ME.pitch=ME.pitch+value*0.014 end
        return 1
      end
      function gate.pilot_stock_local(kind,id,value) if id==0x82 and value==1 then CLICKS[#CLICKS+1]='local' end;return 1 end
      tools={gate=gate,own_slot=1,foot_figures={[1]=2001ULL},C={},env={}}
      tools.foot_frame=function(id) return 900ULL end
      tools.foot_pose=function(k) return {x=ME.x,y=ME.y,z=ME.z} end
      tools.foot_facing=function() return ME.yaw,{x=ME.x,y=ME.y,z=ME.z} end
      tools.env.ConvertStringTo64Bit=function(d) return tonumber((tostring(d):gsub('ULL$','')))+0ULL end   -- X4's takes '2001ULL' too
      tools.env.ConvertIDTo64Bit=function(u) return ids[u]..'ULL' end
      tools.env.GetNPCs=function(station) return {FIG,NPC} end
      tools.env.GetComponentData=function(u,key) return ids[u]=='1005' and 'Clerk' or 'Player 1' end
      tools.env.GetActionInfo=function(id) return 'Talk',true end
      tools.C.GetPositionalOffset=function(id,station)
        if tostring(id)=='1005ULL' then return {x=PERSON.x,y=PERSON.y,z=PERSON.z} end
        return {x=ME.x,y=0,z=ME.z-0.5}
      end
      tools.C.CanPlayerCommTarget=function(id) return true end
      -- the view on the person's chest names it
      function aimed()
        local dx,dz=PERSON.x-ME.x,PERSON.z-ME.z
        local flat=math.sqrt(dx*dx+dz*dz)
        return math.abs(math.atan2(dx,dz)-ME.yaw)<0.1 and math.abs(ME.pitch-math.atan2(ME.y-(PERSON.y+1.0),flat))<0.03
      end
      tools.C.GetCurrentCrosshairMessage=function() return {messageID=aimed() and 77 or 0,obstructed=false} end
      tools.C.GetMessageDetails3=function(id) return {componentID=1005ULL,messageType=nil,isMissionTarget=true} end
      -- a tick of the world: the walk keys move the player along its heading, the turn keys turn it
      function sim()
        if HELD[26] then ME.x=ME.x+0.1*math.sin(ME.yaw);ME.z=ME.z+0.1*math.cos(ME.yaw) end
        if HELD[29] then ME.yaw=ME.yaw+0.2333 end
        if HELD[28] then ME.yaw=ME.yaw-0.2333 end
      end
      function run(plan,ticks)
        local by=X4LAN_UI_REPLAY_CORE.script(plan,0,tools)
        local rows={}
        for t=0,ticks do
          for _,e in ipairs(by[t] or {}) do
            local ok,result=pcall(e.call)
            if not (e.quiet and ok and result==nil) then rows[#rows+1]=t..' '..tostring(e.op)..' '..tostring(ok)..' '..tostring(result) end
          end
          sim()
        end
        return rows
      end
    '''

    def client(self):
        lua, g = uirep.client()
        lua.execute('ffi=require("ffi")')
        lua.execute(self.WORLD)
        return lua, g

    def test_the_nearest_person_is_walked_to_looked_at_and_clicked(self):
        lua, g = self.client()
        lua.execute("rows=run({{0,'person_look',8},{5,'person_talk',8,3000}},3000)")
        rows = values(g.rows)
        text = '\n'.join(rows)
        # the read: the person, not the player's own figure, with X4's comm test and the gate's view; the crosshair on nothing
        self.assertIn('0 person_look true persons people=2 near=1 | Clerk id=1005 d=5.0 at=0.0/0.0/5.0 comm=true npc=1 attention=11 body=1', text)
        self.assertIn('| crosshair none', text)
        self.assertNotIn('2001', ' '.join(r for r in rows if 'person_look' in r))
        self.assertIn('talk_target people=2 near=1 | Clerk id=1005', text)
        self.assertRegex(text, r'there after=\d+ distance=1\.\d')                       # the walk ends 1.2 m from the person or nearer
        self.assertIn('talk_faces Clerk', text)
        aimed = [r for r in rows if 'talk_aimed' in r]
        self.assertEqual(len(aimed), 1, text[-2000:])
        self.assertIn('id=77 name=Talk possible=true comp=1005 type=? mission=true obstructed=false', aimed[0])
        self.assertIn('talk_click local', text)
        result = [r for r in rows if 'talk_result' in r]
        self.assertEqual(len(result), 1, text[-2000:])
        self.assertIn('clicked=local at_click=id=77 name=Talk', result[0])
        self.assertIn('after=Clerk id=1005', result[0])
        self.assertEqual(values(g.CLICKS), ['local'])
        # only walking inputs: forward, the turn keys, the two FP axes; every key let go
        injected = values(g.INJECTED)
        self.assertTrue(all(i.split(':')[1] in ('26', '28', '29', '13', '14') for i in injected), injected[:20])
        self.assertTrue(all(not v for v in dict(g.HELD).values()))

    def test_a_person_a_little_to_the_side_is_faced_whatever_a_fine_turn_is_worth(self):
        # on foot one fine turn was 0.0709 rad: 0.179 beside the person, 40 of them swung past it and back (md-0295r-oberth-3s)
        import math
        import re
        for rate in (0.016, 0.0709):
            for side in (-0.9, -0.3, -0.179, 0.05, 0.179, 0.6):
                with self.subTest(rate=rate, side=side):
                    lua, g = self.client()
                    # already near enough, so that no walk turns him first; the turn keys worth what a tap was (0.037)
                    lua.execute('YAW_RATE=%r;PERSON.x=%r;PERSON.z=%r' % (rate, 1.1 * math.sin(side), 1.1 * math.cos(side)))
                    lua.execute("sim=function() if HELD[29] then ME.yaw=ME.yaw+0.037 end if HELD[28] then ME.yaw=ME.yaw-0.037 end end")
                    lua.execute("rows=run({{0,'person_talk',8,3000}},3000)")
                    text = '\n'.join(values(g.rows))
                    faced = re.search(r'talk_faces Clerk distance=\S+ error=(\S+) turns=\d+ fines=(\d+)', text)
                    self.assertTrue(faced, text[-2000:])
                    self.assertLess(abs(float(faced.group(1))), 0.045, text[-2000:])
                    self.assertLess(int(faced.group(2)), 20)
                    self.assertIn('talk_result clicked=local', text)

    def station(self):
        lua, g = self.client()
        lua.execute("""
            tools.own_slot=2;tools.foot_figures[2]=tools.foot_figures[1]
            gate.pilot_foot_walking=function(slot) return slot==2 and 1 or 0 end
            tools.C.GetPlayerID=function() return 77ULL end
            tools.C.GetContextByClass=function(id,cls) return cls=='station' and 900ULL or 80ULL end
            gate.pilot_foot_floor=function() return 'pad' end
            gate.ui_compslot_part=function(id,name)
             assert(id==80 and name=='pad')
             return 'class=2b458c8 p1=1 s2=4'
            end
            tools.transport_targets=function() return {{component=80ULL,connection='pad',class='room'}} end
            tools.env.ConvertStringToLuaID=function(id) assert(id=='80');return 'this_room' end
            tools.env.OpenMenu=function(name,param)
             assert(name=='TransporterMenu' and param[3]=='this_room' and param[4]=='pad');OPENED=true
            end
            PERSON.z=1.5
            gate.person_look=function() return 'npc=1 attention=11 body=1 same_parent=1 foot=1' end
            tools.env.StartConversationFromMenu=function(key,npc)
             assert(key=='default' and npc==NPC);ASKED=true
            end
            function station(action) return X4LAN_UI_REPLAY_CORE.station_action(tools,action) end
        """)
        return lua, g

    def test_station_commands_use_only_the_current_pad_or_a_nearby_person(self):
        lua, g = self.station()
        lua.execute("station('talk');station('transporter')")
        self.assertTrue(g.ASKED and g.OPENED)
        for action, change in (
            ('talk', 'PERSON.y=8'), ('talk', 'PERSON.z=4.1'),
            ('talk', "gate.person_look=function() return 'npc=1 body=1 same_parent=0 foot=1' end"),
            ('talk', "gate.person_look=function() return 'npc=1 body=0 same_parent=1 foot=1' end"),
            ('talk', "tools.env.GetComponentData=function() return 'x4lan_figure_2' end"),
            ('talk', 'tools.C.CanPlayerCommTarget=function() return false end'),
            ('talk', 'gate.pilot_foot_walking=function() return 0 end'),
            ('transporter', "gate.pilot_foot_floor=function() return 'other' end"),
            ('transporter', "gate.ui_compslot_part=function() return 'p1=4 s2=1' end"),
            ('transporter', 'gate.ui_compslot_part=function() end'),
            ('transporter', "tools.C.GetContextByClass=function() return 81ULL end"),
            ('transporter', 'gate.pilot_foot_walking=function() return 0 end'),
        ):
            with self.subTest(change=change):
                lua, g = self.station()
                lua.execute(change)
                self.assertIsInstance(g.station(action), str)
                self.assertFalse(g.ASKED or g.OPENED)

    def test_offices_can_overlap_in_the_station_frame(self):
        # A closer person in an adjacent office was selected ahead of the representative.
        # Both can be in comm range. Preserve the distance order in the diagnostic.
        lua, g = self.client()
        lua.execute("""
            local other=newproxy(true);ids[other]='1006'
            tools.env.GetNPCs=function() return {FIG,other,NPC} end
            tools.env.GetComponentData=function(u) return u==other and 'Manager' or 'Clerk' end
            gate.person_look=function(id) return id==1005 and 'same_parent=1' or 'same_parent=0' end
            rows=run({{0,'person_look',8},{5,'person_talk',8,3000}},3000)
        """)
        text = '\n'.join(values(g.rows))
        self.assertIn('persons people=3 near=2 | Manager id=1006', text)
        self.assertIn('talk_faces Clerk', text)
        self.assertIn('talk_result clicked=local', text)
        self.assertEqual(values(g.CLICKS), ['local'])

    def test_the_click_follows_the_person_the_crosshair_offers_a_talk_on(self):
        # the crosshair names another person (1006) with X4's first-person talk offered: that one is clicked, and the
        # result row follows it, not the person picked first
        lua, g = self.client()
        lua.execute("tools.C.GetMessageDetails3=function(id) return {componentID=1006ULL,messageType='firstperson',isMissionTarget=false} end")
        lua.execute("rows=run({{0,'person_talk',8,3000}},3000)")
        text = '\n'.join(values(g.rows))
        self.assertIn('talk_aimed', text)
        self.assertIn('id=77 name=Talk possible=true comp=1006 type=firstperson', text)
        result = [r for r in values(g.rows) if 'talk_result' in r]
        self.assertEqual(len(result), 1, text[-2000:])
        self.assertIn('comp=1006', result[0])
        self.assertIn('after=-', result[0])            # 1006 is not among the people read near: not the first pick's row
        self.assertEqual(values(g.CLICKS), ['local'])
        # another component without a first-person talk is not taken: the sweep ends, named
        lua, g = self.client()
        lua.execute("tools.C.GetMessageDetails3=function(id) return {componentID=1006ULL,messageType=nil,isMissionTarget=false} end")
        lua.execute("rows=run({{0,'person_talk',8,3000}},3000)")
        text = '\n'.join(values(g.rows))
        self.assertIn('talk_failed swept=60', text)
        self.assertEqual(values(g.CLICKS), [])

    def test_aim_only_ends_without_a_click_and_a_person_out_of_sight_fails_named(self):
        lua, g = self.client()
        lua.execute("rows=run({{0,'person_talk',8,3000,'aim'}},3000)")
        text = '\n'.join(values(g.rows))
        self.assertIn('talk_aimed', text)
        self.assertNotIn('talk_click', text)
        self.assertEqual(values(g.CLICKS), [])
        # nothing ever names the person (no pick body: X4's crosshair passes through it): the sweep ends, named
        lua, g = self.client()
        lua.execute("tools.C.GetCurrentCrosshairMessage=function() return {messageID=0,obstructed=false} end")
        lua.execute("rows=run({{0,'person_talk',8,3000}},3000)")
        text = '\n'.join(values(g.rows))
        self.assertIn('talk_failed swept=60 seen=0 (the crosshair never named 1005) Clerk id=1005', text)
        self.assertEqual(values(g.CLICKS), [])
        # nobody near: the op waits and says so
        lua, g = self.client()
        lua.execute("PERSON.x=30;PERSON.z=30")
        lua.execute("rows=run({{0,'person_look',8},{1,'person_talk',8,400}},402)")
        text = '\n'.join(values(g.rows))
        self.assertIn('persons people=2 near=0 | nearest from=0.0/1.7/0.0 Clerk id=1005 d=42.4 ', text)   # who is where when nobody is near
        self.assertIn(' | crosshair none', text)
        self.assertIn('talk waits: nobody near (people=2)', text)
        self.assertIn('talk_failed out_of_time phase=pick', text)

    def test_the_report_reads_the_talk_and_the_judge(self):
        def row(tick, op, result):
            return '[X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=%s ok=true result=%s scope=0' % (tick, op, result)
        a = SimpleNamespace(players='1', aim_only=False, metres=10.0, apart=True, room='Security', station=action_tests.OnFootTalk.STATION)
        steps = [('dock', 'docked after=3'), ('out', 'docked=false room=x'),
                 ('walk', 'there after=400 d=0.31 at=1.00/0.00/2.00 yaw=0.10 legs=1'), ('arrive', 'room_changed from=436868 to=1536776'),
                 ('room', 'room=office'),
                 ('near', 'persons people=3 near=1 | Clerk id=1005 d=2.0 comm=true npc=1 attention=11 body=1'),
                 ('talk', 'talk_target people=3 near=1 | Clerk id=1005'), ('talk', 'talk_aimed down=12 id=77 name=Talk comp=1005'),
                 ('talk', 'talk_result clicked=local at_click=id=77 after=-'), ('talked', 'owner=1 since=100 manager=2.0')]
        with tempfile.TemporaryDirectory() as tmp:
            clients = {}
            for k in action_tests.PLAYERS:
                lines = ['[X4LAN] NATIVE_GATE HEAD_OWN tick=900 installed=1 on=1 mode=on head=1 own=%d why=- judge=1/%d/0 judge_why=-' % (k, 40 * k)]
                if k == 1:
                    lines += [row(100 + n, 'chain', 'step=%s n=%d at=%d ok=true %s' % (name, n + 1, 100 + n, text)) for n, (name, text) in enumerate(steps)]
                    lines.append('[X4LAN] UI_TALK tick=140 person=1005 result=asked')
                log = Path(tmp)/('c%d.log' % k)
                log.write_text('\n'.join(lines))
                clients[k] = action_tests.parse(log)
            self.assertEqual(clients[2]['judge'], (1, 80, 0))
            self.assertEqual(clients[1]['talks'], ['UI_TALK tick=140 person=1005 result=asked'])
            check = action_tests.Checks()
            import io
            import contextlib
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                action_tests.OnFootTalk.report(check, clients, a)
            self.assertEqual(check.failed, 0, out.getvalue())
            for name in ('judge', 'docked', 'out', 'at_pad', 'travelled', 'near', 'aimed', 'clicked', 'talk', 'talked'):
                self.assertRegex(out.getvalue(), r'(?m)^%s\s+ok ' % name)
            # no person's PerformAction: the talk check fails and says why
            clients[1]['talks'] = []
            with contextlib.redirect_stdout(io.StringIO()) as out2:
                check2 = action_tests.Checks()
                action_tests.OnFootTalk.report(check2, clients, a)
            self.assertEqual(check2.failed, 1)
            self.assertIn('no UI_TALK row (no PerformAction for a person)', out2.getvalue())

    def test_the_talker_walks_onto_the_pad_and_checks_the_room_changed(self):
        # talk5g (9 Dec): the travel from the dock floor moved nobody; X4 carries only who stands on the source pad
        a = SimpleNamespace(players='1', aim_only=False, metres=10.0, apart=True, room='Security', station=action_tests.OnFootTalk.STATION)
        names = [s[0] for s in action_tests.OnFootTalk.chain(1, a)]
        for before, after in (('out', 'guide'), ('guide', 'walk'), ('walk', 'at_pad'), ('mark', 'travel'), ('travel', 'arrive'), ('arrive', 'near')):
            self.assertLess(names.index(before), names.index(after))
        walk = dict((s[0], s) for s in action_tests.OnFootTalk.chain(1, a))
        self.assertEqual(walk['walk'][2:4], ('^there', 'walk_trail'))
        self.assertEqual(walk['arrive'][1:3], ('poll', '^room_changed'))
        finds = [e for e in action_tests.OnFootTalk.plan(a)[0] if e[1] == 'transporter_find']
        self.assertTrue(finds and all(e[2] == 1 for e in finds))
        a.room = ''
        self.assertNotIn('walk', [s[0] for s in action_tests.OnFootTalk.chain(1, a)])


class CloseTests(unittest.TestCase):
    """action_tests.py close: the plan, and the verdict on a synthetic close.json and crash notes (no X4; the live run is
    the proof)."""

    @staticmethod
    def args(**more):
        values = dict(how='syscommand', after=6.0, first=2, station='00000000000434b1', minutes=None)
        values.update(more)
        return SimpleNamespace(**values)

    def test_the_plan_puts_player_1_away_and_player_2_on_foot_with_its_views(self):
        plan = action_tests.Close.plan(self.args())
        self.assertEqual(len(plan), 2)
        self.assertEqual(plan[0][:3], plan[1][:3])      # fixtures and the warp: canonical, in every plan
        warp = [e for e in plan[0] if e[1] == 'sector_warp']
        self.assertEqual([(e[0], e[2], e[3]) for e in warp], [(300, 1, 'cluster_15_sector001_macro')])
        chain = plan[1][-1][3]
        names = [s[0] for s in chain]
        self.assertEqual(names[:8], ['dock', 'settle', 'up', 'up_wait', 'back_on', 'back', 'back_off', 'out'])
        self.assertEqual(names.count('info_up_1') + names.count('trade_up_3'), 2)
        self.assertNotIn('trade_close_3', names)        # the last trade view stays open at the close
        self.assertEqual(names[-1], 'end_look')

    def test_the_report_wants_both_x4_gone_in_time_and_no_crash_line(self):
        with tempfile.TemporaryDirectory() as tmp:
            run = Path(tmp)
            logs = [run / 'c1' / 'x4.log', run / 'c2' / 'x4.log']
            for log in logs:
                log.parent.mkdir()
                log.write_text('[=ERROR=] 9.0 [X4LAN] NATIVE_GATE STOP slot=1 completed=7000 reason=6 x\n', encoding='utf-8')
            (logs[1].parent / 'x4lan-crash.txt').write_text(
                '[X4LAN] NATIVE_GATE EXIT_NOTE what=player_gone tick=7002 site=727533 objects=3 skipped=1 thread=42\r\n', encoding='utf-8')
            close = {'how': 'syscommand', 'after': 6.0, 'order': [2, 1],
                     'clients': {'2': {'pid': 1, 'posted': 1.0, 'relay_tick': 7000, 'ended': 3.5, 'code': 0, 'seconds': 2.5},
                                 '1': {'pid': 2, 'posted': 7.0, 'relay_tick': 7004, 'ended': 9.0, 'code': 0, 'seconds': 2.0}}}
            (run / 'close.json').write_text(json.dumps(close), encoding='utf-8')
            results, notes = {}, {}

            class Record(action_tests.Checks):
                def __call__(self, name, ok, detail):
                    results[name] = (ok, detail)

                def note(self, name, detail):
                    notes[name] = detail
            action_tests.Close.run_report(Record(), logs, run, self.args())
            self.assertTrue(all(results[k][0] for k in ('exit_1', 'exit_2', 'no_crash_1', 'no_crash_2')), results)
            self.assertIn('what=player_gone', notes['exit_notes_2'])
            self.assertIn('reason=6', notes['stop_1'])
            # an X4 still alive (its minidump), one that ended with an access violation, and a crash line
            close['clients']['1'] = {'pid': 2, 'posted': 7.0, 'relay_tick': 7004, 'dump': 'written', 'ended': None}
            close['clients']['2'].update(code=0xC0000005)
            (run / 'close.json').write_text(json.dumps(close), encoding='utf-8')
            (logs[0].parent / 'x4lan-crash.txt').write_text('[X4LAN] NATIVE_GATE CRASH tick=7004 code=c0000005 at=X4.exe+719f77\r\n',
                                                          encoding='utf-8')
            results.clear()
            action_tests.Close.run_report(Record(), logs, run, self.args())
            self.assertFalse(results['exit_1'][0] or results['exit_2'][0] or results['no_crash_1'][0])
            self.assertIn('minidump written', results['exit_1'][1])
            self.assertIn('0xc0000005', results['exit_2'][1])
            (run / 'close.json').unlink()
            results.clear()
            action_tests.Close.run_report(Record(), logs, run, self.args())
            self.assertFalse(results['closed'][0])

    def test_stops_the_closes_make_are_expected_and_others_are_not(self):
        stops = ['NATIVE_GATE STOP slot=1 completed=7000 reason=6 x', 'NATIVE_GATE STOP slot=1 completed=500 reason=3 x']
        kept = [x for x in stops if not any(re.search(p, x) for p in action_tests.Close.EXPECTED_STOPS)]
        self.assertEqual(kept, stops[1:])


class CarrierFixtureTests(unittest.TestCase):
    """The carrier tests' fixture (13 Dec, door-3): MD ElevUndock got no ship for a carrier elev_ship made (b1 at tick 440,
    k1 at 940 and 1300), so the carrier is made out of its dock by ElevShip itself (its sixth entry UP)."""

    def plans(self, name, *argv):
        scenario = action_tests.SCENARIOS[name]
        parser = argparse.ArgumentParser()
        scenario.options(parser)
        return scenario.plan(parser.parse_args(list(argv)))

    def test_the_carrier_is_made_out_of_its_dock_and_never_undocked_by_id(self):
        for name in ('carrierboard', 'carrierdock'):
            plans = self.plans(name)
            first = [e for e in plans[0] if e[1] == 'elev_ship']
            self.assertEqual([(e[2], e[5]) for e in first], [(8, 300)], name)
            self.assertFalse([e for plan in plans for e in plan if e[1] == 'elev_undock'], name)
            self.assertFalse([e for e in plans[1] if e[1] == 'elev_ship'], name)   # made once, by client 1's plan

    def test_the_lua_op_and_the_md_cue_carry_up(self):
        core = (ROOT / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        self.assertIn("{slot=e[3],station=station,on=on,macro=e[5],up=e[6]}", core)
        md = (ROOT / 'tools/dev/native_gate_ui_replay.xml').read_text(encoding='utf-8')
        cue = md[md.index('<cue name="ElevShip"'):]
        cue = cue[:cue.index('</cue>')]
        self.assertIn('@event.param3.$up gt 0', cue)
        self.assertIn('<warp object="$Ship" zone="$Station.zone">', cue)
        self.assertIn('UI_REPLAY_ELEV_SHIP_OUT', cue)
        # a ship made ON a ship this cue made (--on-carrier): MD takes it from its own table, set where the ship is made
        self.assertIn('<set_value name="$Station" exact="@global.$X4LAN_ElevMade.{event.param3.$on}"/>', cue)
        self.assertIn('<set_value name="global.$X4LAN_ElevMade.{$Slot}" exact="$Ship"/>', cue)
        self.assertNotIn('$Ship.isdocked', cue)
        self.assertIn('@$Ship.dock.object == $Station', cue)

    def test_carrier_report_checks_each_teleport_and_ride_on_its_own_ship_at_the_log_tick(self):
        import contextlib
        import io
        parser = argparse.ArgumentParser()
        action_tests.Elevator.options(parser)
        args = parser.parse_args(['--back', '--on-carrier', '--apart'])

        def step(text, tick):
            return [{'ok': True, 'text': text, 'tick': tick, 'at': tick - 900}]

        def client(k):
            steps = {'found': step('part_find result=found ship=10%d' % k, 1040),
                     'aboard': step('player=%d container=10%d' % (k, k), 1020),
                     'down1': step('part_press result=sent', 1100)}
            looks = [(t, True, 'part_look ship=10%d s%d=0/%d/0 docked=true' % (j, j, y))
                     for t, y in [(1000, 4), (1100, 4), (1200, 1)] for j in (1, 2)]
            return {'steps': steps, 'ops': {'part_look': looks}}

        clients = {k: client(k) for k in (1, 2)}
        def report():
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                action_tests.Elevator.report(action_tests.Checks(), clients, args)
            return out.getvalue()
        good = report()
        self.assertNotIn('FAIL', good)
        self.assertEqual(good.count('carried_down ok'), 2)
        clients[2]['steps']['aboard'] = step('player=2 container=101', 1020)
        clients[2]['ops']['part_look'][0] = (1000, True, 'part_look ship=101 docked=false')
        bad = report()
        self.assertIn('aboard    FAIL player 2', bad)
        self.assertIn('same_reads FAIL', bad)

    def test_hyperion_uses_separate_carriers_and_the_picker_before_the_two_lifts(self):
        plans = self.plans('hyperion')
        stations = []
        for k, plan in enumerate(plans, 1):
            carrier, fighter = [e for e in plan if e[1] == 'elev_ship']
            stations.append(carrier[3])
            self.assertEqual((fighter[2], fighter[3]), (k, 'elev:%d' % carrier[2]))
            steps, = [e[3] for e in plan if e[1] == 'chain']
            named = {step[0]: step for step in steps}
            self.assertEqual(named['bridge_why'][-1], fighter[3])
            self.assertEqual(named['pick'][-2:], ('picker_pick', 'elev:%d' % k))
            self.assertEqual(named['arr_press'][-1], action_tests.CarrierDoor.CONNECTION)
            self.assertEqual(named['hangar_press'][-2], 'room:bridge')
            order = ['bridge', 'pick', 'arrival', 'on_arr', 'arr_press', 'off_arr', 'deck', 'on_hangar',
                     'hangar_press', 'back_press', 'to_pad', 'transport', 'returned', 'exit_out', 'outside']
            self.assertEqual([step[0] for step in steps if step[0] in order], order)
        self.assertEqual(len(set(stations)), 2)

    def test_hyperion_requires_motion_and_the_right_rooms_even_when_the_presses_were_sent(self):
        import contextlib
        import io
        def client(k):
            def pose(y, x=0, z=0):
                return 'part_look ship=10%d s2=4 s%d=%d/%d/%d docked=false' % (k, k, x, y, z)
            text = {'bridge': 'player=1 container=10%d room=11' % k, 'bridge_at': pose(20),
                    'fighter_parts': 'part_find ship=20%d' % k, 'arrival': 'player=1 container=20%d room=12' % k,
                    'deck': 'player=1 container=10%d room=13' % k, 'arr_at': pose(4), 'arr_end': pose(0),
                    'hangar_at': pose(0), 'hangar_end': pose(20), 'back_end': pose(0),
                    'pad': 'room=13', 'returned': 'player=1 container=10%d room=11' % k,
                    'outside': pose(20, -7, 33)}
            for tag in ('arr', 'hangar', 'back'):
                text[tag + '_press'] = 'part_press result=sent'
            return {'steps': {n: [{'ok': True, 'text': v}] for n, v in text.items()},
                    'ops': {'part_look': [(15, True, 'part_look ship=101 s1=0/0/0'),
                                          (15, True, 'part_look ship=102 s2=4 s2=0/0/0')]}}
        clients = {k: client(k) for k in (1, 2)}
        def report():
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                action_tests.Hyperion.report(action_tests.Checks(), clients, SimpleNamespace())
            return out.getvalue()
        self.assertNotIn('FAIL', report())
        steps = clients[2]['steps']
        steps['hangar_end'] = steps['hangar_at']
        steps['returned'] = steps['pad']
        steps['outside'] = steps['bridge_at']
        bad = report()
        for name in ('hangar', 'transporter', 'exit'):
            self.assertIn('%-9s FAIL player 2' % name, bad)
        self.assertNotIn('FAIL player 1', bad)

    def test_both_players_board_and_walk_the_owners_way_out_and_back(self):
        plans = self.plans('carrierboard')
        chains = [e for plan in plans for e in plan if e[1] == 'chain']
        self.assertEqual(len(chains), 2)
        for chain in chains:
            names = [s[0] for s in chain[3]]
            self.assertLess(names.index('near'), names.index('ask'))
            walks = [s for s in chain[3] if s[2] == 'walk_ship']
            self.assertEqual([(s[4], s[5]) for s in walks], [(x, z) for _, x, z in action_tests.CarrierBoard.ROUTE])
        self.assertEqual(chains[1][3][0], ('turn_wait', 'wait', action_tests.CarrierBoard.TURN))

class BigPlanReportTests(unittest.TestCase):
    """Scenario bigplan's commit check reads the whole UI_BUILD_APPLIED row (task=, plan=, base=, station=), not only the
    call's name (live run plbig2 of 14 Dec: both commits on both clients at the same ticks, the check said FAIL)."""

    def test_the_commit_rows_keep_their_answer_and_fingerprints(self):
        row = '[=ERROR=] 33.96 [X4LAN] NATIVE_GATE UI_BUILD_APPLIED tick=%d slot=%d what=SetConstructionSequenceFromConstructionMap task=1 plan=%s base=4e4f504c414e3031 station=1472207\n'
        with tempfile.TemporaryDirectory() as tmp:
            log = Path(tmp)/'c.log'
            log.write_text(row % (598, 1, '4e4f504c414e3031') + row % (674, 1, '28cb0eb2c14f5133'))
            c = action_tests.parse(log)
        self.assertEqual([x[2] for x in c['built']], ['SetConstructionSequenceFromConstructionMap'] * 2)   # the name, as before
        self.assertEqual([(t, s) for t, s, _ in c['built_rows']], [(598, 1), (674, 1)])
        self.assertTrue(all('task=1 ' in x[2] and x[2].endswith('station=1472207') for x in c['built_rows']))
        self.assertIn('plan=28cb0eb2c14f5133', c['built_rows'][1][2])


class BoardMissionReportTests(unittest.TestCase):
    """Scenario boardmission (two-player game of 9 Dec: player 2's boarding mission became player 1's active mission):
    each player's boarding mission is its own active mission on its own client, and on the other client neither listed
    nor active; client 1's active mission stays as it was through player 2's boarding."""

    @staticmethod
    def clients(then1='n=1 active=100 ids=100', started2='n=2 active=250 ids=200,250'):
        B = action_tests.BoardMission

        def step(text):
            return [{'tick': 0, 'n': 1, 'at': 0, 'ok': True, 'text': text}]
        return {
            1: {'steps': {'mine_before': step('n=1 active=100 ids=100'), 'mine_started': step('n=2 active=300 ids=100,300')},
                'ops': {'mis_mine': [(100, True, 'n=1 active=100 ids=100'), (B.THEN, True, then1),
                                     (B.LATE, True, 'n=2 active=300 ids=100,300')]}},
            2: {'steps': {'mine_before': step('n=1 active=200 ids=200'), 'mine_started': step(started2)},
                'ops': {'mis_mine': [(100, True, 'n=1 active=200 ids=200'), (B.THEN, True, 'n=2 active=250 ids=200,250'),
                                     (B.LATE, True, 'n=2 active=250 ids=200,250')]}},
        }

    def results(self, clients):
        out = []
        action_tests.BoardMission.missions(lambda name, ok, detail: out.append((name, ok, detail)), clients, SimpleNamespace(elsewhere=None))
        return out

    def test_each_players_boarding_mission_is_its_own_alone(self):
        out = self.results(self.clients())
        self.assertEqual([(n, ok) for n, ok, _ in out], [('own', True), ('own', True), ('other', True), ('other', True)], out)
        self.assertIn("player 2's boarding mission 250 on client 1 at tick %d: not listed, not active (its active mission 100 as before)"
                      % action_tests.BoardMission.THEN, out[3][2])

    def test_the_fault_of_9_dec_fails_player_2s_mission_on_client_1(self):
        out = self.results(self.clients(then1='n=2 active=250 ids=100,250'))   # listed and active on client 1
        self.assertEqual([(n, ok) for n, ok, _ in out], [('own', True), ('own', True), ('other', True), ('other', False)], out)
        out = self.results(self.clients(then1='n=1 active=0 ids=100'))         # client 1's active mission moved
        self.assertFalse(out[3][1], out)

    def test_a_boarding_mission_that_did_not_become_its_players_active_one_fails(self):
        out = self.results(self.clients(started2='n=2 active=200 ids=200,250'))
        self.assertEqual([(n, ok) for n, ok, _ in out], [('own', True), ('own', False), ('other', True)], out)   # player 1's alone checked on client 2

    def test_the_plan_looks_before_and_after_each_boarding_and_between_them(self):
        import argparse
        s = argparse.ArgumentParser()
        action_tests.BoardMission.options(s)
        plans = action_tests.full_plan(action_tests.BoardMission, s.parse_args([]))
        B = action_tests.BoardMission
        for k, plan in zip((1, 2), plans):
            looks = sorted(e[0] for e in plan if e[1] == 'mis_mine')
            self.assertEqual(looks, [100, B.THEN, B.LATE])
            chain = [e for e in plan if e[1] == 'chain'][0]
            names = [step[0] for step in chain[3]]
            self.assertLess(names.index('mine_before'), names.index('board'))
            self.assertEqual(names[names.index('started') + 1:names.index('started') + 3], ['mine_wait', 'mine_started'])
            first = chain[0]
            self.assertTrue((B.THEN > first) if k == 2 else (B.THEN < first < B.LATE))   # THEN: player 2's has started, player 1's not


class CommCancelTests(unittest.TestCase):
    """commcancel (the owner's desyncs of 10 Dec: the interact menu during an NPC's answer): the plan's chains, the two
    ops it adds (interact_enter, interact_look), and the report on made-up rows: the fix's case passes, the split fails."""
    def args(self, *argv):
        s = argparse.ArgumentParser()
        action_tests.CommCancel.options(s)
        return s.parse_args(list(argv))

    def names(self, k, a):
        return [step[0] for step in action_tests.CommCancel.chain(k, a)]

    def test_each_variant_is_its_owners_conversation_and_the_others_watch(self):
        C = action_tests.CommCancel
        self.assertIn(C, action_tests.SCENARIOS.values())
        a = self.args()
        one, two = action_tests.CommCancel.chain(1, a), action_tests.CommCancel.chain(2, a)
        n1, n2 = self.names(1, a), self.names(2, a)
        # a: player 1 comms the wharf, asks the way, waits --cut, then the interact menu on its soft target
        for step in [('a_talk', 'op', 'comm_object', C.STATION), ('a_choice', 'op', 'dialog', 4), ('a_cut', 'wait', 40),
                     ('a_target', 'op', 'target_named', 'CC1', 'xenon'), ('a_press', 'op', 'interact_enter')]:
            self.assertIn(step, one)
        self.assertEqual(n1[n1.index('a_choice'):n1.index('a_press') + 1],
                         ['a_choice', 'a_sub_wait', 'a_way', 'a_cut', 'a_before', 'a_target', 'a_press'])
        self.assertLess(n1.index('a_press'), n1.index('a_after'))
        self.assertLess(n1.index('a_after'), n1.index('a_held'))
        self.assertEqual(n2[:6], ['settle', 'fixture', 'fixture_wait', 'aimed', 'a_seen', 'a_end'])
        self.assertIn(('a_end', 'poll', C.FREE, 1, 3000, 'conversation_look'), two)
        # b: player 2's own, player 1 watches
        self.assertIn(('b_press', 'op', 'interact_enter'), two)
        self.assertIn(('b_target', 'op', 'target_named', 'CC2', 'xenon'), two)
        self.assertLess(n1.index('b_seen'), n1.index('b_end'))
        # c: player 1 holds its conversation, player 2 presses the interact menu and its map key inside the hold
        self.assertIn(('c_hold', 'wait', 700), one)
        self.assertIn(('c_map', 'op', 'input_local', 'action', 0x71, 0), two)
        for x, y in (('c_seen', 'c_press'), ('c_press', 'c_conv1'), ('c_map', 'c_conv2'), ('c_conv3', 'c_end'), ('c_end', 'd_seen')):
            self.assertLess(n2.index(x), n2.index(y))
        # d: the map key, e: Escape, both player 1's during its own answer
        self.assertIn(('d_press', 'op', 'input_local', 'action', 0x71, 0), one)
        self.assertIn(('e_press', 'op', 'menu_call', 'TopLevelMenu', 'onCloseElement', 'back', 2), one)
        self.assertIn(('e_close', 'op', 'menu_call', 'OptionsMenu', 'onCloseElement', 'back'), one)
        self.assertEqual([x for x in n2 if x.endswith('_seen')], ['a_seen', 'c_seen', 'd_seen', 'e_seen'])
        # players apart unless --near
        plan = C.plan(a)
        self.assertEqual([e[1:3] for e in plan[0] if e[1] == 'sector_warp'], [('sector_warp', 2)])
        self.assertEqual([e for e in C.plan(self.args('--near'))[0] if e[1] == 'sector_warp'], [])

    def test_the_way_is_asked_in_the_sub_menu_and_an_owner_waits_after_the_others_variant(self):
        C = action_tests.CommCancel
        a = self.args()
        one, two = C.chain(1, a), C.chain(2, a)
        n1, n2 = self.names(1, a), self.names(2, a)
        # "ask the way" opens a sub-menu: the second choice, 90 ticks after the first, starts the answer
        for k, steps, names in ((1, one, n1), (2, two, n2)):
            v = 'a' if k == 1 else 'b'
            self.assertIn((v + '_sub_wait', 'wait', 90), steps)
            self.assertIn((v + '_way', 'op', 'dialog', C.WAY), steps)
            self.assertEqual(names.index(v + '_way'), names.index(v + '_choice') + 2)
        for v in ('d', 'e'):
            self.assertEqual(n1.index(v + '_way'), n1.index(v + '_choice') + 2)
        # player 2's own variant b comes after watching player 1's a: it waits LEAD ticks first; no other wait of the kind
        self.assertIn(('b_lead', 'wait', C.LEAD), two)
        self.assertEqual(n2[n2.index('a_end') + 1], 'b_lead')
        self.assertEqual(n2[n2.index('b_lead') + 1], 'b_free')
        self.assertEqual([x for x in n1 + n2 if x.endswith('_lead')], ['b_lead'])
        # the first variant of a run and an owner's variant after its own: no wait
        self.assertEqual([x for x in self.names(2, self.args('--variants', 'b')) if x.endswith('_lead')], [])
        self.assertEqual([x for x in self.names(1, self.args('--variants', 'a,d')) if x.endswith('_lead')], [])
        # c and g (player 1 holds a conversation / a hire) never get one, after b neither
        self.assertEqual([x for x in self.names(1, self.args('--variants', 'b,c')) if x.endswith('_lead')], [])
        self.assertEqual([x for x in self.names(1, self.args('--variants', 'b,d')) if x.endswith('_lead')], ['d_lead'])

    def test_the_control_is_variant_a_alone(self):
        a = self.args('--variants', 'a')
        self.assertEqual([x for x in self.names(1, a) if x.startswith(('b_', 'c_', 'd_', 'e_'))], [])
        self.assertEqual(self.names(2, a)[-2:], ['a_seen', 'a_end'])
        self.assertEqual(action_tests.CommCancel.variants(self.args('--variants', 'e,a')), ['a', 'e'])
        with self.assertRaises(ValueError):
            action_tests.CommCancel.variants(self.args('--variants', 'a,x'))

    def test_variant_f_hires_and_opens_another_menu_over_the_conversations_menu(self):
        C = action_tests.CommCancel
        self.assertEqual(C.variants(self.args()), ['a', 'b', 'c', 'd', 'e'])          # f only when asked
        a = self.args('--variants', 'f')
        one, n1 = C.chain(1, a), self.names(1, a)
        self.assertIn(('f_dock', 'until', '^docked', 'dock_station', action_tests.Crew.WHARF, 9000), one)
        self.assertIn(('f_choice', 'op', 'dialog', 1), one)
        self.assertIn(('f_press', 'op', 'menu_open', 'PlayerInfoMenu'), one)
        for x, y in (('f_talk', 'f_choice'), ('f_choice', 'f_hire'), ('f_hire', 'f_press'), ('f_press', 'f_after'), ('f_after', 'f_held')):
            self.assertLess(n1.index(x), n1.index(y))
        self.assertEqual(self.names(2, a)[-2:], ['f_seen', 'f_end'])
        plan = C.plan(a)
        self.assertEqual([e for e in plan[0] if e[1] in ('dock_kit', 'wallet')], [(30, 'dock_kit', 1), (40, 'wallet', C.CREDITS)])
        self.assertEqual([e for e in plan[0] if e[1] in ('dock_kit', 'wallet')], [e for e in plan[1] if e[1] in ('dock_kit', 'wallet')])
        self.assertEqual([e[2] for e in plan[0] if e[1] == 'chain'], [C.LIMIT + 9000])
        self.assertEqual(C.length(a), C.minutes + 4)
        self.assertEqual([e for e in C.plan(self.args())[0] if e[1] in ('dock_kit', 'wallet')], [])

    def test_variant_g_keeps_player_2s_map_through_player_1s_hire_conversation_end(self):
        C = action_tests.CommCancel
        a = self.args('--variants', 'g')
        n1, n2 = self.names(1, a), self.names(2, a)
        self.assertEqual(n1[n1.index('g_dock'):n1.index('g_hire') + 1][:2], ['g_dock', 'g_settle'])   # docks when f did not
        self.assertLess(n1.index('g_hire'), n1.index('g_bye'))
        self.assertIn(('g_press', 'op', 'menu_open', 'MapMenu'), C.chain(2, a))
        for x, y in (('g_seen', 'g_press'), ('g_press', 'g_open'), ('g_open', 'g_end'), ('g_end', 'g_held')):
            self.assertLess(n2.index(x), n2.index(y))
        both = self.args('--variants', 'f,g')
        self.assertNotIn('g_dock', self.names(1, both))                                     # f docked already
        self.assertEqual(C.hires(both), ['f', 'g'])
        self.assertEqual([e[2] for e in C.plan(both)[0] if e[1] == 'chain'], [C.LIMIT + 9000])

    def test_the_cancel_counts(self):
        C = action_tests.CommCancel
        self.assertEqual(C.cancel_counts('owner=1 manager=4.1 cancel=1/2/0/7/3:- ends=1'),
                         {'installed': 1, 'kept': 2, 'refused': 0, 'passed': 7, 'sent': 3})
        self.assertIsNone(C.cancel_counts('owner=1 manager=4.1 cancel=1/0/0/0:- ends=1')['sent'])     # a build without the send
        self.assertIsNone(C.cancel_counts('none'))

    def test_the_interact_ops(self):
        lua, g = ChainTests.client(self)
        lua.execute('''pressed=0
          tools.C.EnterInteractMenu=function() pressed=pressed+1 end
          tools.C.GetSofttarget2=function() return {softtargetID=4242} end
          MENU={name='InteractMenu'}
          tools.menu=function(name) return name=='InteractMenu' and MENU or nil end
          tools.env.Helper={interactMenuActive=false}
          rows=run({{0,'interact_look'},{1,'interact_enter'},{2,'interact_look'}},3)
          MENU.shown=true;MENU.componentSlot={component=99}
          more=run({{0,'interact_look'}},1)
          MENU.shown=false;tools.env.Helper.interactMenuActive=true
          last=run({{0,'interact_look'}},1)''')
        self.assertEqual(values(g.rows), ['0 interact_look true shown=false component=none', '1 interact_enter true pressed target=4242',
                                          '2 interact_look true shown=false component=none'])
        self.assertEqual(lua.eval('pressed'), 1)
        self.assertEqual(values(g.more), ['0 interact_look true shown=true component=99'])
        self.assertEqual(values(g.last), ['0 interact_look true shown=true component=99'])   # opened from another menu

    STATE = '[X4LAN] NATIVE_GATE UI_MISSIONS_STATE tick=%d missions=8 offers=66 conversation=%s active=1'
    START = '[X4LAN] NATIVE_GATE SPEECH_START tick=%d speaker=15ed5 owner=%d scope=0 muted=0 state=1 after=4'
    END = ('[X4LAN] NATIVE_GATE SPEECH_END tick=%d speaker=15ed5 owner=%d scope=0 caller=0 interrupted=%d state=4 line=0/1 '
           'chain=%s')

    def run_report(self, fixed, pad=''):
        """Variant a on made-up rows: pressed at 1000; fixed: both clients end the line and the conversation at 1006 and
        the cancel was sent; else (the owner's split): client 1 at 1000 (X4's own cancel), client 2 when the line ran
        out, no send on the build."""
        C = action_tests.CommCancel
        a = self.args('--variants', 'a')

        def look(text, tick):
            return {'tick': tick, 'n': 1, 'at': 0, 'ok': True, 'text': text}
        cancel = ('1/0/0/4/0', '1/0/0/4/1') if fixed else ('1/0/0/4', '1/0/0/4')
        steps1 = {'a_press': [look('pressed target=4242', 1000)], 'a_open': [look('shown=true component=4242', 1003)],
                  'a_before': [look('armed=1 owner=1 manager=4.1 cancel=%s:-' % cancel[0], 999)],
                  'a_held': [look('shown=true component=4242', 1093)],
                  'a_conv': [look('armed=1 owner=0 since=0 %smanager=1.0 cancel=%s:-' % (pad, cancel[1]), 1093)]}
        steps2 = {'a_end': [look('armed=1 owner=0 since=0 manager=1.0 cancel=1/0/0/0:-', 1006 if fixed else 1013)]}
        clients = {1: {'steps': steps1}, 2: {'steps': steps2}}
        at1, at2 = (1006, 1006) if fixed else (1000, 1013)
        rows = [[self.START % (960, 1), self.END % (at, 1, cut, chain), self.STATE % (at, '1.0')]
                for at, cut, chain in ((at1, 1, '1179c55/2d1a/0' if fixed else '55ca1f/1179c55/af3f3d'),
                                       (at2, 1 if fixed else 0, '1179c55/2d1a/0' if fixed else '564119/14d284a'))]
        with tempfile.TemporaryDirectory() as tmp:
            logs = [Path(tmp) / 'c1.log', Path(tmp) / 'c2.log']
            for path, lines in zip(logs, rows):
                path.write_text('\n'.join(lines) + '\n', encoding='utf-8')
            check, failed = action_tests.Checks(), []
            real = check.__call__

            def record(name, ok, detail):
                if not ok:
                    failed.append(name)
                real(name, ok, detail)
            import contextlib
            import io
            with contextlib.redirect_stdout(io.StringIO()):
                C.report(record, clients, a)
                C.logs_report(record, logs, a)
            return failed

    def test_the_fix_passes_and_the_split_fails(self):
        self.assertEqual(self.run_report(True), [])
        self.assertEqual(sorted(self.run_report(False)), ['a_cut', 'a_sent', 'a_state'])

    def test_the_conversation_reading_is_judged_whole(self):
        # a reading whose manager= comes after the report line's 170 characters: still read as ended
        self.assertEqual(self.run_report(True, 'x=' + 'y' * 300 + ' '), [])


class VelMarkTests(unittest.TestCase):
    """velmark: the flight marker's rows (native_gate_ui_replay_core.lua's hud_boxes chunk, VELOCITY_MARK) read back."""

    @staticmethod
    def row(f, new, i, g, out, err=None):
        return ('[=ERROR=] 1.00 [X4LAN] VELOCITY_MARK f=%d new=%d i=%d n=4 x4=%d,0 g=%s,0 out=%s,0 err=%s'
                % (f, new, i, g, g, out, '-' if err is None else '%s,0' % err))

    def test_rows_and_measure(self):
        self.assertIn(action_tests.VelMark, action_tests.SCENARIOS.values())
        self.assertIn('native_gate_hud_marker_rows=60000', action_tests.VelMark.sets)
        # lead: a step moves 20, the frames between carry it on; the next step's place is met exactly
        lead = [self.row(1, 1, 0, 100, 100), self.row(2, 0, 1, 100, 100), self.row(3, 1, 0, 120, 120, 20)]
        lead += [self.row(4, 0, 1, 120, 125), self.row(5, 0, 2, 120, 130), self.row(6, 0, 3, 120, 135), self.row(7, 1, 0, 140, 140, 5)]
        lead += [self.row(8, 0, 1, 140, 145)]
        between, moved, steps, err, jump = action_tests.VelMark.measure(action_tests.VelMark.rows(lead))
        self.assertEqual((between, moved, steps, err, jump), (4, 4, 2, [20.0, 5.0], [20.0, 20.0]))
        # step (0.26.5): the same frames repeat the step's place
        step = [self.row(1, 1, 0, 100, 100), self.row(2, 1, 0, 120, 120, 20), self.row(3, 0, 1, 120, 120), self.row(4, 0, 2, 120, 120)]
        self.assertEqual(action_tests.VelMark.measure(action_tests.VelMark.rows(step))[:2], (2, 0))
        # a gap in the frames (the marker off): the next row starts afresh
        gap = [self.row(1, 1, 0, 100, 100), self.row(5, 1, 0, 300, 300, 200), self.row(6, 0, 1, 300, 300)]
        self.assertEqual(action_tests.VelMark.measure(action_tests.VelMark.rows(gap))[:3], (0, 0, 0))
class RoomsStayTests(unittest.TestCase):
    def test_the_staying_player_steps_off_and_the_others_repeat(self):
        a = SimpleNamespace(station='01', room='Security Office', next_room=None, direct=False, calibrate=False, look=False,
                            pad=action_tests.Rooms.PAD, repeat=3, stay=1)
        one, two = action_tests.Rooms.chain(1, a), action_tests.Rooms.chain(2, a)
        self.assertEqual(one[-len(action_tests.Rooms.STEP_OFF):], action_tests.Rooms.STEP_OFF)
        self.assertFalse([st for st in one if st[0].startswith('rp')])
        self.assertNotIn('wait_for_pad', [st[0] for st in one])
        self.assertLess([st[0] for st in two].index('wait_for_pad'), [st[0] for st in two].index('travel'))
        self.assertEqual(len([st for st in two if st[0].endswith('_trip')]), 3)
        self.assertIn(('off_on', 'op', 'input', 'state', action_tests.Rooms.BACK, 1), one)
        a.stay = 0
        self.assertNotIn('wait_for_pad', [st[0] for st in action_tests.Rooms.chain(2, a)])
        self.assertEqual(len([st for st in action_tests.Rooms.chain(1, a) if st[0].endswith('_trip')]), 3)

    def test_staying_player_is_scored_on_its_room_instead_of_more_trips(self):
        a = SimpleNamespace(room='Security Office', next_room=None, direct=False, repeat=3, stay=2)
        for ending, expected in (('room=302', True), ('room=303', False), ('', False)):
            rows = {'at_pad': 'room=301', 'room': 'room=302', 'stayed': 'room=302',
                    'targets': '1:302/room/connection/Security Office', 'still_here': ending}
            client = {'steps': {name: [{'text': text, 'ok': True, 'tick': 50}] for name, text in rows.items() if text}}
            check = mock.Mock()
            with mock.patch.object(action_tests, 'PLAYERS', (2,)):
                action_tests.Rooms.report(check, {2: client}, a)
            verdicts = {call.args[0]: call.args[1] for call in check.call_args_list}
            self.assertTrue(verdicts['stayed'])
            self.assertEqual(verdicts['still_here'], expected)
            self.assertNotIn('trip2', verdicts)


class TeleportMoreReportTests(unittest.TestCase):
    """teleport2's report (synthetic rows, the shape of a suite run of 14 Dec): the hop 'aboard_other' goes to
    'start:K', the ship player K flew at its own chain's start, so the wanted ship is that one, not the ship player K
    flies when the other player's chain starts (player 1 sat in its fleet capital ship by then)."""

    def test_aboard_other_wants_the_other_players_start_ship(self):
        import contextlib
        import io
        own = {1: '444197', 2: '142286'}
        host = {1: '437710', 2: '438847'}

        def client(k, other_now, landed):
            row = lambda text: [{'ok': True, 'text': text, 'tick': 1}]
            steps = {'own_start': row('state=ok ship=%s' % own[k]), 'other_start': row('state=ok ship=%s' % other_now),
                     'host_start': row('state=ok ship=%s' % host[k]), 'station_start': row('station=x id=1447472'),
                     'aboard_other': row('player=444202 container=%s occupied=0' % landed)}
            return {'steps': steps}
        # player 2's chain starts while player 1 sits in its capital ship: other_start reads 437710; the hop lands on 444197
        clients = {1: client(1, own[2], own[2]), 2: client(2, host[1], own[1])}
        out = io.StringIO()
        check = action_tests.Checks()
        with contextlib.redirect_stdout(out):
            action_tests.TeleportMore.report(check, clients, SimpleNamespace())
        text = out.getvalue()
        self.assertIn("aboard_other ok   player 2 teleported onto player 1's ship", text)
        self.assertIn("aboard_other ok   player 1 teleported onto player 2's ship", text)
        # a landing anywhere else still fails
        clients[2] = client(2, host[1], host[1])
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            action_tests.TeleportMore.report(action_tests.Checks(), clients, SimpleNamespace())
        self.assertIn("aboard_other FAIL player 2 teleported onto player 1's ship", out.getvalue())

class BenchRoomTests(unittest.TestCase):
    def test_each_player_rides_to_its_own_corner(self):
        a = argparse.Namespace(station=action_tests.Bench.STATION, room="Traders' Corner|Ship Dealership", benches='craft',
                               players='1,2', others='dock')
        self.assertEqual(action_tests.Bench.room(1, a), "Traders' Corner")
        self.assertEqual(action_tests.Bench.room(2, a), 'Ship Dealership')
        self.assertEqual(action_tests.Bench.room(3, a), 'Ship Dealership')
        travel = {k: [st for st in action_tests.Bench.chain(k, a) if st[0] == 'travel'] for k in (1, 2)}
        self.assertEqual(travel[1][0][3], "Traders' Corner")
        self.assertEqual(travel[2][0][3], 'Ship Dealership')

    def test_one_room_for_everyone(self):
        a = argparse.Namespace(room='Ship Dealership')
        self.assertEqual([action_tests.Bench.room(k, a) for k in (1, 2, 3)], ['Ship Dealership'] * 3)


class OfferAcceptTest(unittest.TestCase):
    """The offeraccept scenario (owner's report of 17 Dec: accepted generic offers missing from the list): its plan and
    its verdict on rows (a synthetic test: the game itself is not run here)."""

    def test_plan_accepts_by_both_menus_and_fresh_offers_are_canonical(self):
        plans = action_tests.OfferAccept.plan(SimpleNamespace(fresh=True))
        self.assertEqual(plans[0][:3], plans[1][:3])        # offers_mark + one generation per slot, every client alike
        self.assertEqual([e[1] for e in plans[0][:3]], ['offers_mark', 'offers_gen', 'offers_gen'])
        for plan in plans:
            steps = plan[-1][3]
            accepts = [s[3:] for s in steps if s[0].startswith('acc_') and s[1] == 'op']
            self.assertEqual(accepts, [('map', 'new'), ('briefing', 'new')])
            self.assertLess([s[0] for s in steps].index('mm0_map'), [s[0] for s in steps].index('acc_map'))
        self.assertEqual(len(action_tests.OfferAccept.plan(None)[0]), 1)

    def test_plan_talk_three_players_and_view_break(self):
        a = SimpleNamespace(talk=True, viewbreak=True, station='00000000000434b1', clients=3)
        action_tests.set_players(3)
        try:
            plans = action_tests.OfferAccept.plan(a)
        finally:
            action_tests.set_players(2)
        self.assertEqual(len(plans), 3)
        chains = [p[-1][3] for p in plans]
        for steps in chains:
            names = [s[0] for s in steps]
            # the conversation's offer first, then the briefing's accept; the offers each list shows, read
            self.assertLess(names.index('talk'), names.index('acc_talk'))
            self.assertLess(names.index('acc_talk'), names.index('acc_brief'))
            self.assertIn('shown0', names)
        rest = [dict((s[0], s[2]) for s in steps if s[1] == 'wait')['rest'] for steps in chains]
        self.assertLess(rest[0], rest[2])                     # player 1 waits for players 2 and 3 before its last look
        self.assertIn('sat', [s[0] for s in chains[1]])       # only player 2 breaks its view first
        self.assertNotIn('sat', [s[0] for s in chains[2]])
        self.assertEqual(len({p[-1][2] for p in plans}), 1)   # one chain window for every client

    def rows(self, k, lists):
        own = lambda names: 'slot=%d listed=%d[] own=[%s] menus=-' % (k, len(names), ','.join(names))
        steps = {'acc_map': 'accepted generic/deliver a A by=map', 'acc_brief': 'accepted generic/destroy b B by=briefing',
                 'new_map': 'new=1 A', 'new_brief': 'new=2 A B', 'abort': 'aborted=2'}
        steps.update({name: own(names) for name, names in lists.items()})
        return {'steps': {name: [{'ok': True, 'text': text}] for name, text in steps.items()}}

    def verdict(self, clients):
        check = action_tests.Checks()
        with mock.patch('builtins.print'):
            action_tests.OfferAccept.report(check, clients, None)
        return check.failed

    def test_each_accept_in_its_own_list_only(self):
        p1 = {'look_first': [], 'look0': [], 'look_map': ['A'], 'look_brief': ['A', 'B'], 'look_after': ['A', 'B'], 'look_end': []}
        p2 = {'look_first': [], 'look0': [], 'look_map': ['C'], 'look_brief': ['C', 'D'], 'look_after': ['C', 'D'], 'look_end': []}
        self.assertEqual(self.verdict({1: self.rows(1, p1), 2: self.rows(2, p2)}), 0)
        # the owner's report: accepted, but the accepter's own list stays empty
        lost = dict(p2, look_map=[], look_brief=[])
        self.assertGreater(self.verdict({1: self.rows(1, p1), 2: self.rows(2, lost)}), 0)
        # player 1's accepts landing in player 2's list
        crossed = dict(p2, look0=['A'])
        self.assertGreater(self.verdict({1: self.rows(1, p1), 2: self.rows(2, crossed)}), 0)

    def test_logs_need_every_accept_replayed_and_claimed_on_every_client(self):
        good = ['[X4LAN] NATIVE_GATE UI_REPLAY_APPLIED tick=%d slot=%d op=71 result=applied what=SignalObject(ID: 40%d,accept) claim=true'
                % (t, k, t) for t, k in ((1044, 1), (1323, 1), (2246, 2), (2524, 2))]
        with tempfile.TemporaryDirectory() as d:
            paths = []
            for n, lines in enumerate((good, good[:3] + [good[3].replace('claim=true', 'claim=false')]), 1):
                p = Path(d) / ('c%d.log' % n)
                p.write_text('\n'.join(lines) + '\n', encoding='utf-8')
                paths.append(p)
            check = action_tests.Checks()
            with mock.patch('builtins.print'):
                action_tests.OfferAccept.logs_report(check, paths[:1], None)
            self.assertEqual(check.failed, 0)
            check = action_tests.Checks()
            with mock.patch('builtins.print'):
                action_tests.OfferAccept.logs_report(check, paths[1:], None)
            self.assertEqual(check.failed, 1)

    def test_click_plan_opens_the_offer_tab_and_context_then_reads_the_offer_after_each_click(self):
        a = SimpleNamespace(fresh=False, click=True)
        for plan in action_tests.OfferAccept.plan(a):
            names = [s[0] for s in plan[-1][3]]
            for earlier, later in (('mm0_map', 'tab_click'), ('tab_click', 'ctx_click'), ('ctx_click', 'st1'), ('st2', 'st3'),
                                   ('st3', 'new_map'), ('new_map', 'acc_brief')):
                self.assertLess(names.index(earlier), names.index(later))
            self.assertNotIn('acc_map', names)                     # the map's Accept is the click, not the handler

    def test_rowclick_opens_the_context_by_the_offer_row_then_clicks_accept(self):
        a = SimpleNamespace(fresh=False, click=True, rowclick=True)
        for plan in action_tests.OfferAccept.plan(a):
            steps = {s[0]: s for s in plan[-1][3]}
            names = [s[0] for s in plan[-1][3]]
            self.assertEqual(steps['row_click'][2], 'offer_row')
            self.assertEqual(steps['ctx_click'][2], 'offer_row_state')    # the context the row's click opened
            for earlier, later in (('tab_click', 'row_click'), ('row_click', 'ctx_click'), ('ctx_click', 'st1')):
                self.assertLess(names.index(earlier), names.index(later))
        plain = SimpleNamespace(fresh=False, click=True)
        for plan in action_tests.OfferAccept.plan(plain):
            self.assertNotIn('row_click', [s[0] for s in plan[-1][3]])

    def test_rowclick_clicks_the_rows_middle_once(self):
        acts = []
        fake = SimpleNamespace(act=lambda pid, what: acts.append((pid, what)) or 'clicked')
        clients = {1: {'steps': {'row_click': [{'text': 'row=4 top=1 id=7 kind=generic/x rx=200.0 ry=300.0 vw=1280.0 vh=720.0'}]}},
                   2: {'steps': {}}}
        a = SimpleNamespace(click=True)
        with tempfile.TemporaryDirectory() as d, mock.patch.dict(sys.modules, {'ui_window_input': fake}):
            action_tests.OfferAccept.state = {}
            for _ in range(2):
                action_tests.OfferAccept.during(a, [11, 12], clients, Path(d))
            self.assertIn('row_click', (Path(d) / 'clicks.txt').read_text(encoding='utf-8'))
        action_tests.OfferAccept.state = {}
        self.assertEqual(acts, [(11, ('click', 200.0 / 1280.0, 300.0 / 720.0))])

    def test_accept_point_is_the_left_button_of_the_last_bottom_line(self):
        row = 'ctx id=5 mode=mission offer=true vw=1280.0 vh=720.0 x=400.0 y=100.0 w=400.0 h=300.0 fx=-1.0 fy=100.0 by=200.0 bh=100.0 bl=4'
        x, y, vw, vh = action_tests.OfferAccept.accept_point(row, 0)
        self.assertEqual((x, y, vw, vh), (500.0, 387.5, 1280.0, 720.0))
        self.assertLess(action_tests.OfferAccept.accept_point(row, 1)[1], y)
        self.assertGreater(action_tests.OfferAccept.accept_point(row, 2)[1], y)
        self.assertIsNone(action_tests.OfferAccept.accept_point('map_closed', 0))

    def test_the_accept_button_is_found_in_the_picture(self):
        import struct
        width, height = 40, 100
        rows = []
        for y in range(height):                     # top-down rows: the button's blue from row 60 to 79 at every x
            pixel = bytes((240, 160, 20, 0)) if 60 <= y < 80 else bytes((30, 30, 30, 0))
            rows.append(pixel * width)
        header = struct.pack('<IiiHHIIiiII', 40, width, -height, 1, 32, 0, 0, 0, 0, 0, 0)
        raw = b''.join(rows)
        with tempfile.TemporaryDirectory() as d:
            path = Path(d) / 'shot.bmp'
            path.write_bytes(b'BM' + struct.pack('<IHHI', 54 + len(raw), 0, 0, 54) + header + raw)
            self.assertAlmostEqual(action_tests.OfferAccept.button_in_picture(path, 0.5, 0.2), 69.5 / 100)
            self.assertIsNone(action_tests.OfferAccept.button_in_picture(path, 0.5, 0.85))

    def test_click_verdict_needs_the_offer_taken_and_the_buttons_own_event(self):
        a = SimpleNamespace(click=True)
        p = {'look_first': [], 'look0': [], 'look_brief': ['A', 'B'], 'look_after': ['A', 'B'], 'look_end': []}
        clients = {}
        for k in PLAYERS_OF_TEST:
            c = self.rows(k, p)
            c['steps'].update({'st1': [{'ok': True, 'text': 'state=gone missions=3->4'}]})
            clients[k] = c
        check = action_tests.Checks()
        with mock.patch('builtins.print'):
            action_tests.OfferAccept.report(check, clients, a)
        self.assertEqual(check.failed, 0)
        clients[2]['steps']['st1'] = [{'ok': True, 'text': 'state=open missions=3->3 id=5'}]   # clicked, nothing taken
        check = action_tests.Checks()
        with mock.patch('builtins.print'):
            action_tests.OfferAccept.report(check, clients, a)
        self.assertEqual(check.failed, 1)
        row = '[X4LAN] NATIVE_GATE UI_REPLAY_APPLIED tick=%d slot=%d op=71 result=applied what=%s'
        good = [row % (t, k, w) for t, k in ((1044, 1), (2246, 2)) for w in
                ('AddUITriggeredEvent(MapMenu,missionofferaccept)', 'SignalObject(ID: 401,accept) claim=true',
                 'SignalObject(ID: 402,accept) claim=true')]
        with tempfile.TemporaryDirectory() as d:
            for lines, failed in ((good, 0), ([x for x in good if 'missionofferaccept' not in x or 'slot=2' not in x], 1)):
                path = Path(d) / 'c1.log'
                path.write_text('\n'.join(lines) + '\n', encoding='utf-8')
                check = action_tests.Checks()
                with mock.patch('builtins.print'):
                    action_tests.OfferAccept.logs_report(check, [path], a)
                self.assertEqual(check.failed, failed)


PLAYERS_OF_TEST = (1, 2)


class ShiftDRoundsTests(unittest.TestCase):
    """shiftd --rounds (bug-getup-2, 19 Dec g33 'fast travel gets a player stuck in the ship'): both players dock seated
    and press the docked menu's Get Up (the control), then N fast travels into the own docked ship, each followed by the
    docked menu's Get Up (getup_menu: claimed or refused by the UI guard), every Nth round also sitting down again."""

    class Check:
        def __init__(self):
            self.results, self.notes = [], []

        def __call__(self, mark, ok, text):
            self.results.append((mark, ok, text))

        def note(self, mark, text):
            self.notes.append((mark, text))

    def args(self, *more):
        s = argparse.ArgumentParser()
        action_tests.ShiftD.options(s)
        return s.parse_args(list(more))

    def test_chain_and_plan(self):
        a = self.args('--rounds', '4', '--resit-every', '2')
        for k in (1, 2):
            chain = action_tests.ShiftD.chain(k, a)
            names = [step[0] for step in chain]
            self.assertEqual(len(names), len(set(names)))
            self.assertIn(('gu0', 'op', 'getup_menu', k), chain)
            for before, after in (('dock', 'gu0'), ('gu0', 'out'), ('out', 'r01key'), ('r01key', 'r01post'), ('r01post', 'r01gu'),
                                  ('r01gu', 'r01out'), ('r02gu', 'r02sat'), ('r02sat', 'r02gu2'), ('r02gu2', 'r02out'), ('r04out', 'end')):
                self.assertLess(names.index(before), names.index(after))
            self.assertNotIn('r01gu2', names)
            self.assertNotIn('r01gu_fk', names)
            self.assertIn(('r03key', 'op', 'input', 'action', action_tests.ShiftD.UNDOCK, 0), chain)
        menu = action_tests.ShiftD.chain(1, self.args('--rounds', '1', '--way', 'menu', '--fallback', 'on'))
        self.assertIn(('r01key', 'op', 'goto_ship', 1), menu)
        self.assertIn('r01gu_fk', [step[0] for step in menu])
        plan = action_tests.ShiftD.plan(self.args('--rounds', '20'))
        self.assertEqual([e[2] for e in plan[0] if e[1] == 'chain'], [34000])
        self.assertIn('sat', [step[0] for step in action_tests.ShiftD.chain(2, self.args())])

    def clients(self, results):
        def row(text):
            return [{'ok': True, 'text': text, 'tick': 1}]
        seated, standing = 'player=9 container=500 occupied=500', 'player=9 container=500 occupied=0'
        out = {}
        for k in (1, 2):
            steps = {'own_a': row('state=ok ship=500'), 'gu0': row('getup_menu result=claimed dock=shown ' + seated),
                     'gu0_at': row(standing)}
            for r, result in enumerate(results[k], 1):
                steps['r%02dgu' % r] = row('getup_menu result=%s dock=shown %s' % (result, seated))
                steps['r%02dgu_at' % r] = row(standing if result == 'claimed' else seated)
            out[k] = {'steps': steps}
        return out

    def test_report(self):
        a = self.args('--rounds', '3')
        check = self.Check()
        action_tests.ShiftD.report(check, self.clients({1: ['claimed', 'refused', 'refused'], 2: ['claimed'] * 3}), a)
        by = {(m, t.split(':')[0]): ok for m, ok, t in check.results}
        self.assertEqual(by[('control', "player 1 docked seated, the docked menu's Get Up")], True)
        self.assertEqual(by[('travels', 'player 1')], True)
        self.assertEqual(by[('getup', 'player 1')], False)
        self.assertEqual(by[('getup', 'player 2')], True)
        self.assertIn('stood up 1 of 3 (refused 2)', [t for m, ok, t in check.results if m == 'getup'][0])
        self.assertNotIn('gap', [m for m, ok, t in check.results])

    def test_gap(self):
        a = self.args('--rounds', '1', '--gap', '2')
        g = action_tests.ShiftD.GAP_SHIP
        self.assertEqual(action_tests.ShiftD.more_sets(a), ["native_gate_ui_replay_fleet={'%s'}" % g])
        self.assertEqual(action_tests.ShiftD.more_sets(self.args()), [])
        one, two = action_tests.ShiftD.chain(1, a), action_tests.ShiftD.chain(2, a)
        self.assertIn(('gdock', 'op', 'dock', g, action_tests.ShiftD.STATION), one)
        self.assertIn(('g02key', 'op', 'goto_ship', g), one)
        self.assertNotIn('gdock', [s[0] for s in two])
        clients = self.clients({1: ['claimed'], 2: ['claimed']})
        steps = clients[1]['steps']
        steps['gdocked'] = [{'ok': True, 'text': 'state=ok ship=700 docked=true', 'tick': 1}]
        steps['g01gu'] = [{'ok': True, 'text': 'getup_menu result=refused player=9 container=700 occupied=700', 'tick': 1}]
        steps['g01gu_at'] = [{'ok': True, 'text': 'player=9 container=700 occupied=700', 'tick': 1}]
        check = self.Check()
        action_tests.ShiftD.report(check, clients, a)
        gap = [(ok, t) for m, ok, t in check.results if m == 'gap']
        self.assertEqual(gap[0][0], False)
        self.assertIn('ship 700', gap[0][1])
        self.assertIn('aboard/refused/seated', gap[0][1])

    def test_getup_menu_op(self):
        from lupa.luajit21 import LuaRuntime
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(uirep.CORE)
        lua.execute(r'''
          ffi=require('ffi')
          local K=X4LAN_UI_REPLAY_CORE
          ANSWER=false
          local tools={env={},menu=function(name) return name=='DockedMenu' and {shown=true} or nil end,
            foot_where=function() return 'player=9 occupied=500' end,
            C={GetUp=function() return ANSWER end,CanPlayerStandUp=function() return true end},
            gate={pilot_foot_walking=function(slot) return slot==1 and 1 or 0 end}}
          local by=K.script({{0,'getup_menu',1},{1,'getup_menu',2}},0,tools)
          A=by[0][1].call({})
          ANSWER=true
          B=by[1][1].call({})
          SCOPED=K.SCOPED.getup_menu
          SAVED=K.ship_digits({saved_id=function(id) return id=='00000000000a5722' and 678 or 0 end},'00000000000a5722')''')
        g = lua.globals()
        self.assertEqual(g.A, 'getup_menu result=refused dock=shown can=true walking=1 player=9 occupied=500')
        self.assertEqual(g.B, 'getup_menu result=claimed dock=shown can=true walking=0 player=9 occupied=500')
        self.assertTrue(g.SCOPED)
        self.assertEqual(g.SAVED, '678')


class ShiftDTransporterTests(unittest.TestCase):
    """shiftd --then transporter (bug-view-9, 18 Dec): after the presser's Shift+D return aboard, its chain walks to the
    dock's transporter and waits for the run loop's window clicks (open, row, travel button) by polls of the read-only
    transporter_menu op; the plan has the MD's transporter finds for the presser."""

    def args(self, *more):
        s = argparse.ArgumentParser()
        action_tests.ShiftD.options(s)
        return s.parse_args(list(more))

    def test_chain_and_plan(self):
        a = self.args('--then', 'transporter')
        chain = action_tests.ShiftD.chain(2, a)
        names = [step[0] for step in chain]
        for before, after in (('post', 'walk'), ('walk', 'tm_aim'), ('tm_aim', 'tm_open'), ('tm_open', 'tm_open2'),
                              ('tm_open2', 'tm_sel'), ('tm_sel', 'tm_trip'), ('tm_trip', 'arrive'), ('arrive', 'talk')):
            self.assertLess(names.index(before), names.index(after))
        self.assertNotIn('sat', names)
        self.assertIn(('tm_open2', 'try', '^open', 10, 300, 'transporter_menu', 'Security', 'press'), chain)
        self.assertIn(('tm_sel', 'try', 'sel=[^ ]*Security', 10, 600, 'transporter_menu', 'Security'), chain)
        plan = action_tests.ShiftD.plan(a)
        finds = [e for e in plan[0] if e[1] == 'transporter_find']
        self.assertTrue(finds and all(e[2] == 2 for e in finds))
        self.assertEqual([e[2] for e in plan[1] if e[1] == 'chain'], [action_tests.ShiftD.TM_LIMIT])
        self.assertIn('sat', [step[0] for step in action_tests.ShiftD.chain(2, self.args())])

    def test_menu_op_gives_the_row_and_the_button_in_view_pixels(self):
        from lupa.luajit21 import LuaRuntime
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(uirep.CORE)
        lua.execute(r'''
          ffi=require('ffi')
          local K=X4LAN_UI_REPLAY_CORE
          local function row(h,cells) cells=cells or {};cells.properties={};cells.getHeight=function() return h end;return cells end
          local m={name='TransporterMenu',shown=false,defaulttable='t1',
            rowDataMap={t1={[2]={target={name='Dock Area'}},[3]={target={name='Security Office'}}}},
            currentselection={target={name='Dock Area'}}}
          m.frame={properties={x=100,y=50},content={
            {type='table',id='t1',properties={x=0,y=10,width=400},rows={row(20),row(20),row(20)}},
            {type='table',id='t2',properties={x=0,y=200,width=200},rows={row(20,{{type='button',text={text='Travel to'}}})}}}}
          PRESSES={}
          local tools={env={Menus={m},Helper={viewWidth=1600,viewHeight=900,borderSize=2,standardContainerOffset=0}},
            C={GetTransporterLocationName=function(t) return t.name end},
            gate={pilot_stock_local=function(kind,id,v) PRESSES[#PRESSES+1]=kind..':'..id..'='..v;return 1 end}}
          local by=K.script({{0,'transporter_menu','Security'},{1,'transporter_menu','Security','press'},
                             {2,'transporter_menu','Security','press'},{3,'transporter_menu','Security'},{4,'transporter_menu','Security'}},0,tools)
          A=by[0][1].call({});B=by[1][1].call({});C2=by[2][1].call({})
          m.shown=true
          D=by[3][1].call({})
          local f=m.frame;m.frame=nil;m.show=function() return f end
          E=by[4][1].call({})
          m.show=nil;F=by[4][1].call({})''')
        g = lua.globals()
        self.assertEqual(g.A, 'closed')
        self.assertEqual((g.B, g.C2), ('closed pressed=1 n=1', 'closed released'))
        self.assertEqual(list(g.PRESSES.values()), ['state:130=1', 'state:130=0'])
        self.assertTrue(g.D.startswith('open rows=2 sel=Dock_Area vw=1600.0 vh=900.0'), g.D)
        self.assertIn(' row=3 name=Security_Office rx=300.0 ry=114.0', g.D)
        self.assertIn(' bx=200.0 by=260.0 btext=Travel_to', g.D)
        # the frame as an upvalue of the menu's function (TransporterMenu keeps none as a field: live v1j2)
        self.assertIn(' row=3 name=Security_Office rx=300.0 ry=114.0', g.E)
        # no frame at all: the wanted row's index for the test tool's layout, and the menu's table fields
        self.assertIn(' want_row=3 norow=2:Dock_Area,3:Security_Office', g.F)
        self.assertTrue(g.F.endswith(' frames=0'), g.F)


class CompanyAiTests(unittest.TestCase):
    """Scenario company_ai (native_gate_company_ai_frames: the AI of an own company's NPC-crewed ships): its plan per
    phase, its verdicts from made-up readings, the status row, and the script ops it adds."""
    S = action_tests.CompanyAi
    PHASES = {'off': ('factions', 'off'), 'on': ('factions', 'on'), 'coop': ('coop', 'on')}
    ATTACK = 5000

    def args(self, phase='on', *more):
        s = argparse.ArgumentParser()
        self.S.options(s)
        mode, switch = self.PHASES[phase]
        a = s.parse_args(['--company-ai', switch] + list(more))
        a.mode = mode
        return a

    # -- the plan --
    def test_each_phase_is_one_command_line(self):
        self.assertEqual(self.S.more_sets(self.args('off')), [])
        for phase in ('on', 'coop'):
            self.assertEqual(self.S.more_sets(self.args(phase)), ['native_gate_company_ai_frames=true'])
        for phase, owned in (('off', 3), ('on', 3), ('coop', 0)):
            plans = action_tests.full_plan(self.S, self.args(phase))
            for plan in plans:
                own = [e for e in plan if e[1] == 'own_slot']
                self.assertEqual(len(own), owned, phase)      # player 2's three ships become its company's, never in coop
                self.assertEqual({e[2] for e in own}, {x[2] for x in (self.S.W, self.S.B, self.S.T)} if owned else set())
                self.assertTrue(all(e[0] < self.S.WARP_AT for e in own))
        self.assertIs(action_tests.SCENARIOS['company_ai'], self.S)
        self.assertEqual([self.S.expect(k, self.args(p)) for p in ('off', 'on', 'coop') for k in (1, 2)], [True, False, True, True, True, True])

    def test_both_clients_have_the_same_fixtures_and_read_every_ship_at_the_same_ticks(self):
        plans = action_tests.full_plan(self.S, self.args())
        rest = [[e for e in plan if e[1] != 'chain'] for plan in plans]
        self.assertEqual(rest[0], rest[1])
        self.assertEqual(sorted(e[2] for e in rest[0] if e[1] == 'sector_warp'), sorted([*self.S.W.values(), *self.S.B.values()]))
        read = {op[1]: e[2] for e in rest[0] if e[1] == 'every' for op in e[4]}
        self.assertEqual(read, {**{x: self.S.DENSE for x in self.S.W.values()},
                                **{x: action_tests.WATCH_EVERY for x in [*self.S.B.values(), *self.S.T.values()]}})

    def test_the_chain_gives_one_ship_the_blacklist_and_both_the_same_order(self):
        for k in (1, 2):
            chain = {step[0]: step[1:] for step in self.S.chain(k, self.args())}
            names = list(chain)
            order = ['l4_planned', 'l4_confirm', 'l1_known_way', 'l1_blacklist', 'l1_assign', 'l1_ship_wait', 'l1_base', 'l1_order', 'l1_ordered', 'l1_base_in', 'l2_response', 'l2_attack', 'l2_end', 'l3_restock']
            self.assertEqual([n for n in names if n in order], order)
            self.assertEqual(chain['l1_blacklist'][1:], ('fac_blacklist', 'X4LAN_CompanyAi_%d' % k, 'sectortravel', False, (self.S.FORBID,)))
            self.assertEqual(chain['l1_assign'][1:], ('fac_blacklist_ship', 'sectortravel', self.S.W[k]))
            self.assertEqual(chain['l1_order'][2:], (self.S.W[k],) + chain['l1_base'][3:])
            self.assertIn(('internalorder', True), chain['l1_order'][4])
            self.assertEqual(chain['l2_response'][1:], ('fac_ship_response', 'attacked', 'flee', self.S.W[k]))

    # -- the verdicts --
    def text(self, ship, sector='cluster_08_sector001_macro', orders='0', default='Wait', restock='-', missiles=8, hull=100, cargo=0,
             params='-/-/-/-', planned='-', skill=6, acct='1000/2000'):
        return ('id=%s sector=%s orders=%s default=%s io=true restock=%s bl=own:1:7/7 resp=own:1:flee loadout=1 missiles=%d hull=%d cargo=%d '
                'params=%s planned=%s skill=%s acct=%s' % (ship, sector, orders, default, restock, missiles, hull, cargo, params, planned, skill, acct))

    def clients(self, player_owned, baseline=True, sale=True):
        """Two clients' rows: player k's ships took X4's player-owned branches where player_owned[k]."""
        S, rows = self.S, []
        for k in (1, 2):
            good = player_owned[k]
            for t, way in ((600, S.PUT), (1800, S.PUT if good else S.FORBID), (3000, S.PUT if good else S.FORBID)):
                rows.append((t, True, self.text(S.W[k], way, '0' if t == 600 or good else '1,1,DockAndWait/started')))
            rows.append((5060, True, self.text(S.W[k], S.PUT, '1,1,Flee/started' if good else '1,1,Attack/started', missiles=6, hull=80)))
            rows.append((6000, True, self.text(S.W[k], S.PUT, '1,1,Repair/started' if good else '0', restock='Repair' if good else '-', missiles=6, hull=70)))
            for t, way in ((600, S.PUT), (2400, S.FORBID if baseline else S.PUT)):
                rows.append((t, True, self.text(S.B[k], way, '1,1,DockAndWait/started')))
            cut = '0/2/0/2' if good else '0/5/0/5'
            for t, cargo, gain in ((900, 0, 0), (4000, 40, 0), (8000, 0 if sale else 40, 500)):
                money = [1000, 2000]
                money[k - 1] += gain if sale else 0
                rows.append((t, True, self.text(S.T[k], default='TradeRoutine', params=cut, cargo=cargo, acct='%d/%d' % tuple(money))))

        def step(tick, text):
            return [{'tick': tick, 'n': 1, 'at': 0, 'ok': True, 'text': text}]
        return {n: {'ops': {'company_ai_look': list(rows)},
                    'steps': {'l1_ordered': step(1500, self.text(S.W[n], orders='1,1,DockAndWait/ready')), 'l2_attack': step(self.ATTACK, 'lua'), 'l4_planned': step(500, self.text(S.T[n], planned='0/5/0/5'))}} for n in (1, 2)}

    def results(self, clients, phase):
        out, notes = {}, {}

        class Check:
            def __call__(self, name, ok, detail):
                out[name] = (ok, detail)

            def note(self, name, detail):
                notes[name] = detail
        self.S.report(Check(), clients, self.args(phase))
        return out, notes

    def bad(self, clients, phase):
        return sorted(name for name, (ok, _) in self.results(clients, phase)[0].items() if not ok)

    OWNED, NPC2 = {1: True, 2: True}, {1: True, 2: False}
    P2 = ['l1_p2', 'l2_p2', 'l3_p2', 'l4_p2']

    def test_on_and_coop_want_every_check_for_both_players(self):
        for phase in ('on', 'coop'):
            out, _ = self.results(self.clients(self.OWNED), phase)
            self.assertEqual(sorted(out), sorted(['%s_p%d' % (t, k) for t in ('l1', 'l2', 'l3', 'l4', 'l4_money') for k in (1, 2)]))
            self.assertEqual([n for n, (ok, _) in out.items() if not ok], [], phase)
            self.assertEqual(self.bad(self.clients(self.NPC2), phase), self.P2, phase)      # player 2's ships still an NPC's

    def test_off_is_the_control_that_fails_for_player_2_alone(self):
        out, _ = self.results(self.clients(self.NPC2), 'off')
        self.assertEqual([n for n, (ok, _) in out.items() if not ok], [])
        for name in self.P2:
            self.assertRegex(out[name][1], r'^player 2 .*: FAIL, .*; expected FAIL \(the control')
            self.assertRegex(out[name[:-1] + '1'][1], r'^player 1 .*: PASS, .*; expected PASS')
        self.assertIn('entered the forbidden sector at tick 1800', out['l1_p2'][1])
        self.assertEqual(self.bad(self.clients(self.OWNED), 'off'), self.P2)                # the control told nothing apart
        self.assertEqual(self.bad(self.clients({1: False, 2: False}), 'off'), ['l1_p1', 'l2_p1', 'l3_p1', 'l4_p1'])

    def test_what_was_not_shown_is_void_and_never_ok(self):
        for phase, owned in (('on', self.OWNED), ('off', self.NPC2)):
            out, _ = self.results(self.clients(owned, baseline=False), phase)
            self.assertFalse(out['l1_p1'][0])
            self.assertIn('VOID, the baseline never entered', out['l1_p1'][1])
            clients = self.clients(owned)
            for c in clients.values():
                c['steps'] = {}                 # the chain never came to the attack, the page's routine was never read
            self.assertTrue({'l2_p1', 'l2_p2', 'l3_p1', 'l3_p2', 'l4_p1', 'l4_p2'} <= set(self.bad(clients, phase)))
            out, _ = self.results(clients, phase)                   # no order seen in its queue: staying shows nothing
            self.assertFalse(out['l1_p1'][0])
            self.assertIn('never had the order', out['l1_p1'][1])
        for old, new, why in (('bl=own:1:7/7', 'bl=own:0:-', 'never had the blacklist'), ('io=true', 'io=false', 'on an explicit order')):
            clients = self.clients(self.NPC2)
            for c in clients.values():
                c['ops']['company_ai_look'] = [(t, ok, x.replace(old, new)) for t, ok, x in c['ops']['company_ai_look']]
            out, _ = self.results(clients, 'off')
            self.assertFalse(out['l1_p2'][0])                       # no FAIL the control could count
            self.assertIn(why, out['l1_p2'][1])
        reads = {self.S.W[1]: [(10, self.text(self.S.W[1])), (5060, self.text(self.S.W[1]))]}
        self.assertEqual(self.S.l3(reads, 1, self.ATTACK)[0], 'void')                       # nothing lost: nothing to restock
        trader = {self.S.T[1]: [(900, self.text(self.S.T[1], default='TradeRoutine', params='0/2/0/2'))]}
        self.assertEqual(self.S.l4(trader, 1, self.text(self.S.T[1], planned='0/2/0/2'))[0], 'void')      # cut at the set already
        trader = {self.S.T[1]: [(900, self.text(self.S.T[1], default='TradeRoutine', params='0/5/0/5', skill=15))]}
        self.assertEqual(self.S.l4(trader, 1, self.text(self.S.T[1], planned='0/5/0/5'))[0], 'void')      # the pilot's range is 5

    def test_the_missile_count_coming_back_is_a_restock_too(self):
        reads = {self.S.W[2]: [(t, self.text(self.S.W[2], missiles=m, hull=90)) for t, m in ((10, 8), (5060, 3), (6000, 8))]}
        self.assertEqual(self.S.l3(reads, 2, self.ATTACK), ('pass', 'its missiles recovered 3 -> 8'))

    def test_clients_that_read_differently_fail(self):
        clients = self.clients(self.OWNED)
        clients[2] = self.clients(self.NPC2)[2]
        out, _ = self.results(clients, 'on')
        self.assertFalse(out['l1_p2'][0])
        self.assertIn('the clients read differently', out['l1_p2'][1])

    def test_the_sale_money_is_the_couriers_own_companys(self):
        clients = self.clients(self.OWNED)
        for c in clients.values():              # player 2's courier sold, player 1's account rose
            c['ops']['company_ai_look'] = [(t, ok, x.replace('acct=1000/2500', 'acct=1500/2000')) for t, ok, x in c['ops']['company_ai_look']]
        self.assertEqual(self.bad(clients, 'on'), ['l4_money_p2'])
        out, notes = self.results(self.clients(self.OWNED, sale=False), 'on')
        self.assertNotIn('l4_money_p1', out)
        self.assertIn('sold nothing', notes['l4_money_p1'])

    def test_the_status_row_tells_whether_the_switch_was_accepted_and_found_frames(self):
        def verdict(phase, *rows):
            got = []
            with tempfile.TemporaryDirectory() as folder:
                logs = [Path(folder) / ('%d.log' % k) for k in (1, 2)]
                for log in logs:
                    log.write_text('\n'.join('[X4LAN] NATIVE_GATE ' + r for r in rows), encoding='utf-8')
                self.S.logs_report(lambda name, ok, detail: got.append((name, ok)), logs, self.args(phase))
            self.assertEqual([n for n, _ in got], ['company_c1', 'company_c2', 'company_alike'])
            return [ok for _, ok in got][:2]
        row = 'MISSIONS_PER_PLAYER tick=%d armed=1 owners=2 ai=1/5/5/0/0/0/0 company=%s sched=3/3'
        self.assertEqual(verdict('on', row % (300, '1/0/0'), row % (600, '1/37/0')), [True, True])     # the last row counts
        self.assertEqual(verdict('on', row % (600, '1/0/0')), [False, False])                        # accepted, no frame found
        self.assertEqual(verdict('on', row % (600, '1/37/1')), [False, False])                     # a frame on another thread
        self.assertEqual(verdict('on', row % (600, '0/0/0')), [False, False])                        # not accepted
        self.assertEqual(verdict('coop', row % (600, '1/0/0')), [True, True])                        # a shared company: nothing found
        self.assertEqual(verdict('coop', row % (600, '1/3/0')), [False, False])
        self.assertEqual(verdict('off', row % (600, '0/0/0')), [True, True])
        self.assertEqual(verdict('off', 'nothing'), [False, False])                                # a gate without the field

    def test_the_frames_not_opened_are_alike_on_every_client(self):
        row = '[X4LAN] NATIVE_GATE MISSIONS_PER_PLAYER tick=%d armed=1 owners=2 ai=1/9/5/0/%d/%d/0 ai_scrap=0 company=1/7/0 sched=3/3'
        def verdict(*clients):
            got = {}
            with tempfile.TemporaryDirectory() as folder:
                logs = [Path(folder) / ('%d.log' % k) for k in range(1, len(clients) + 1)]
                for log, rows in zip(logs, clients):
                    log.write_text('\n'.join(row % r for r in rows), encoding='utf-8')
                self.S.logs_report(lambda name, ok, detail: got.update({name: (ok, detail)}), logs, self.args('on'))
            return got['company_alike']
        self.assertTrue(verdict([(300, 0, 1), (600, 2, 1)], [(300, 0, 1), (600, 2, 1), (900, 5, 5)])[0])   # the last row is one client's
        ok, detail = verdict([(300, 0, 1), (600, 2, 1)], [(300, 0, 1), (600, 2, 3)])
        self.assertFalse(ok)
        self.assertIn('unlike from tick 600', detail)
        self.assertFalse(verdict([(300, 0, 0)], [(600, 0, 0)])[0])                                      # nothing to compare

    # -- the script ops --
    def lua(self):
        lua, g = uirep.client()
        lua.execute('ffi=require("ffi")')
        lua.execute(WORLD)
        return lua, g

    def test_the_core_takes_the_plan_of_every_phase(self):
        lua, _ = self.lua()
        for phase in self.PHASES:
            for plan in action_tests.full_plan(self.S, self.args(phase)):
                lua.execute('X4LAN_UI_REPLAY_CORE.script(%s,0,tools)' % rig.lua(plan))

    def test_a_saved_ship_is_put_in_a_sector(self):
        lua, g = self.lua()
        lua.execute('''EVENTS={}
          tools.env.AddUITriggeredEvent=function(screen,control,v) EVENTS[#EVENTS+1]=control..':'..v.ship..'/'..v.slot..'/'..v.sector end
          rows=run({{0,'sector_warp',2,'a_macro'},{1,'sector_warp','0a56bf','b_macro',3000}},2)''')
        self.assertEqual(values(g.EVENTS), ['SectorWarp:ship2/2/a_macro', 'SectorWarp:lua0a56bf/0/b_macro'])

    def test_the_reading_of_a_ship(self):
        lua, g = self.lua()
        lua.execute(r'''
          for _,d in ipairs({'typedef struct { const char* state; const char* orderdef; } Order3;','typedef struct { const char* orderdef; } Order;',
            'typedef struct { const char* macro; const char* ware; uint32_t amount; uint32_t capacity; } AmmoData;'}) do pcall(ffi.cdef,d) end
          GONE=false
          tools.slots=2
          tools.gate={ui_replay_saved=function(s) return not GONE and '77' or nil end,ui_trade_money=function(k) return k*100000 end}
          local data={sectorid='sec',macro='cluster_08_sector001_macro',hullpercent=81,cargo={ore=3,ice=4},assignedpilot='pilot',skills={{name='piloting',value=6}}}
          tools.env={ConvertStringTo64Bit=function(s) return tonumber(s) end,ConvertStringToLuaID=function(s) return 'lua'..s end,
            GetComponentData=function(c,key) return data[key] end,
            GetOrderParams=function(c,i) if i==1 then return {{name='internalorder',value=true}} end
              return {{name='minbuy',value=0},{name='maxbuy',value=i=='default' and 2 or 5},{name='minsell',value=0},{name='maxsell',value=2.5}} end}
          tools.C={IsComponentOperational=function() return true end,GetNumOrders=function() return 2 end,GetOrderQueueCurrentIdx=function() return 1 end,
            GetOrders3=function(b,n) b[0].orderdef='DockAndWait';b[0].state='started';b[1].orderdef='Repair';b[1].state='ready';return 2 end,
            GetDefaultOrder=function(b) b.orderdef='TradeRoutine';return true end,GetPlannedDefaultOrder=function(b) return true end,
            HasControllableOwnBlacklist=function() return true end,GetControllableBlacklistID=function(id,t,group) return group=='military' and 9 or 0 end,
            GetDefaultResponseToSignalForControllable=function(sig) return sig=='attacked' and 'flee' or 'auto' end,HasControllableOwnResponse=function() return true end,
            GetDefensibleLoadoutLevel=function() error('no such call') end,GetNumAllMissiles=function() return 2 end,
            GetAllMissiles=function(b) b[0].amount=3;b[1].amount=4;return 2 end}
          rows=run({{0,'company_ai_look','0a56bf'}},0)
          tools.C.HasControllableOwnBlacklist=function() return false end
          tools.C.HasControllableOwnResponse=function() return false end
          none=run({{0,'company_ai_look','0a56bf'}},0)
          GONE=true
          gone=run({{0,'company_ai_look','0a56bf'}},0)''')
        self.assertEqual(values(g.rows), [
            '0 company_ai_look true id=0a56bf sector=cluster_08_sector001_macro orders=2,1,DockAndWait/started,Repair/ready default=TradeRoutine io=true '
            'restock=Repair bl=own:1:9/0 resp=own:1:flee loadout=err missiles=7 hull=81 cargo=7 params=0/2/0/2.50 planned=0/5/0/2.50 skill=6 acct=1000/2000'])
        self.assertIn(' bl=own:0:- resp=own:0:- ', values(g.none)[0])     # a company's default differs by its reader: not shown
        self.assertEqual(values(g.gone), ['0 company_ai_look true id=0a56bf state=gone'])
