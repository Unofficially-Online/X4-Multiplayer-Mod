"""Offers per player (#57, tools/dev/native_gate_ui_replay_core.lua K.session): with missions per player a client's offer
lists hold its own slot's offers and nobody's, never another slot's. Mocked: the session runs under LuaJIT with stand-ins
for the map's list reader (Helper.ffiVLA over C.GetNumCurrentMissionOffers/C.GetCurrentMissionOffers) and the target
monitor's GetMissionOfferAtConnection (tests/mission_bot_harness.py); not evidence of the game's own lists."""
import sys
import unittest

from mission_bot_harness import ROOT, base

sys.path.insert(0, str(ROOT / 'tools/dev'))
import mission_sweep  # noqa: E402

# X4's offers: OFFERS (decimal IDs) as the map's list gives them; the gate's owner table is OWNERS (0: nobody's).
WORLD = r'''
  OFFERS={101,102,103,104};OWNERS={['102']=2,['103']=1,['104']=3}
  C.GetNumCurrentMissionOffers=function(bbs) return #OFFERS end
  C.GetCurrentMissionOffers=function(buf,n,bbs) return n end
  MAP_MISSIONS={201,202,203,204}
  C.GetNumMapComponentMissions=function(holomap,comp) return #MAP_MISSIONS end
  C.GetMapComponentMissions=function(buf,n,holomap,comp) return n end
  C.GetNumOther=function() return 2 end
  C.GetOther=function() return 2 end
  env.Helper={ffiVLA=function(result,kind,size_fn,fn,...)
    local n=size_fn(...)
    if fn==C.GetCurrentMissionOffers then for i=1,n do result[#result+1]=OFFERS[i] end
    elseif fn==C.GetMapComponentMissions then for i=1,n do result[#result+1]=MAP_MISSIONS[i] end
    else for i=1,n do result[#result+1]=900+i end end
    return 'answered'
  end}
  env.GetMissionOfferAtConnection=function(component,connection)
    return 'name','desc','faction','type',1,500,'reward','opp','licence',nil,OFFERS[connection]
  end
  gate.mpp_owner=function(id) return OWNERS[id] or 0 end
'''


def session(own_slot, mpp=True):
    lua, g = base.lua_client()
    lua.execute(WORLD)
    lua.execute('''
      S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
        mpp=%s,own_slot=%d,galaxy=function() return 'galaxy' end})
    ''' % ('true' if mpp else 'false', own_slot))
    return lua


def listed(lua, before='{}'):
    lua.execute('L=%s;A=env.Helper.ffiVLA(L,"uint64_t",C.GetNumCurrentMissionOffers,C.GetCurrentMissionOffers,true)' % before)
    return [int(v) for v in base.values(lua.eval('L'))], lua.eval('A')


class OfferListTests(unittest.TestCase):
    def test_each_client_lists_its_own_slots_offers_and_nobodys(self):
        self.assertEqual(listed(session(1)), ([101, 103], 'answered'))
        self.assertEqual(listed(session(2)), ([101, 102], 'answered'))
        self.assertEqual(listed(session(3)), ([101, 104], 'answered'))

    def test_what_the_list_held_before_stays_and_other_lists_pass_unchanged(self):
        lua = session(1)
        self.assertEqual(listed(lua, '{7}'), ([7, 101, 103], 'answered'))
        lua.execute('O={};env.Helper.ffiVLA(O,"uint64_t",C.GetNumOther,C.GetOther)')
        self.assertEqual([int(v) for v in base.values(lua.eval('O'))], [901, 902])
        self.assertEqual(lua.eval('S.offers_hidden'), 2)

    def test_a_stations_offer_of_another_slot_is_not_shown(self):
        lua = session(2)
        self.assertEqual(lua.eval('select(11,env.GetMissionOfferAtConnection(0,2))'), 102)   # its own
        self.assertEqual(lua.eval('select(11,env.GetMissionOfferAtConnection(0,1))'), 101)   # nobody's
        self.assertEqual(lua.eval('select("#",env.GetMissionOfferAtConnection(0,3))'), 0)   # slot 1's: hidden
        self.assertEqual(lua.eval('select(1,env.GetMissionOfferAtConnection(0,4))'), None)  # slot 3's: hidden

    def test_without_missions_per_player_every_offer_is_listed(self):
        self.assertEqual(listed(session(2, mpp=False)), ([101, 102, 103, 104], 'answered'))

    def test_the_offers_shown_op_reads_the_list_as_the_map_does(self):
        lua = session(2)
        lua.execute('''
          tools={gate=gate,C=C,env=env,session=S}
          by=X4LAN_UI_REPLAY_CORE.script({{0,'offers_shown'}},0,tools)
        ''')
        self.assertEqual(lua.eval('by[0][1].call()'), 'n=2 all=4 owners=0:1,2:1')

    def test_a_second_session_in_the_same_state_wraps_once(self):
        lua = session(2)
        lua.execute('''
          S2=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
            mpp=true,own_slot=2,galaxy=function() return 'galaxy' end})
        ''')
        self.assertEqual(listed(lua), ([101, 102], 'answered'))

    def test_map_component_missions_hide_foreign_accepted_missions(self):
        # InteractMenu componentmissions come from Helper.ffiVLA(..., C.GetMapComponentMissions, ...);
        # foreign-owned accepted missions must be filtered out while own and unowned missions remain.
        for own_slot, expected, hidden in ((1, [201, 203], 2), (2, [201, 202], 2), (3, [201, 204], 2)):
            lua = session(own_slot)
            lua.execute("OWNERS['202']=2;OWNERS['203']=1;OWNERS['204']=3")
            lua.execute('M={};A=env.Helper.ffiVLA(M,"MissionID",C.GetNumMapComponentMissions,C.GetMapComponentMissions,1,2)')
            self.assertEqual([int(v) for v in base.values(lua.eval('M'))], expected)
            self.assertEqual(lua.eval('A'), 'answered')
            self.assertEqual(lua.eval('S.map_missions_hidden'), hidden)
        # Without missions per player, GetMapComponentMissions stays unfiltered.
        lua = session(2, mpp=False)
        lua.execute("OWNERS['202']=2;OWNERS['203']=1;OWNERS['204']=3")
        lua.execute('M={};env.Helper.ffiVLA(M,"MissionID",C.GetNumMapComponentMissions,C.GetMapComponentMissions,1,2)')
        self.assertEqual([int(v) for v in base.values(lua.eval('M'))], [201, 202, 203, 204])


class ScriptedAcceptTests(unittest.TestCase):
    """The scripted accepts (offer_accept_new, chain_take, the bots' tools.missions.offers) see what this client's menus
    list: its own slot's offers and nobody's. Live r1b (4 Dec): client 3's offer_accept_new took slot 2's forced offer from
    X4's whole list. offer_accept_other tries another player's on purpose (the accept's refusal is the replay's,
    test_native_gate_ui_missions). Mocked exports; not the game's lists."""

    def script(self, own_slot, plan):
        lua = session(own_slot)
        lua.execute(r'''
          C.GetNumCurrentMissionOffers=function(bbs) return bbs and #OFFERS or 0 end
          C.GetCurrentMissionOffers=function(buf,n,bbs) for i=0,n-1 do buf[i]=OFFERS[i+1] end return n end
          env.ConvertStringToLuaID=function(s) return 'lua:'..s end
          env.GetMissionOfferDetails=function(id) local n=id:sub(5)
            return 'offer '..n,nil,nil,nil,'generic','destroy',nil,'argon',nil,nil,nil,nil,nil,nil,nil,nil,nil,nil,nil,nil,nil,'actor'..n end
          env.GetNumMissions=function() return 0 end
          signals={}
          env.SignalObject=function(actor,name,value) signals[#signals+1]=actor..':'..name..':'..value end
          tools={gate=gate,C=C,env=env,session=S,own_slot=%d,missions=X4LAN_UI_REPLAY_CORE.mission_tools(C,env)}
          tools.missions.own=S.own_offer
          by=X4LAN_UI_REPLAY_CORE.script(%s,0,tools)
        ''' % (own_slot, plan))
        return lua

    def test_a_scripted_accept_takes_this_clients_own_new_offer(self):
        for own, taken in ((3, 104), (2, 102), (1, 103)):
            lua = self.script(own, "{{0,'offers_mark'},{1,'offer_accept_new'}}")
            lua.execute("OFFERS={101};by[0][1].call();OFFERS={101,102,103,104}")
            self.assertEqual(lua.eval('by[1][1].call()'), 'accepted generic/destroy argon offer_%d' % taken)
            self.assertEqual(base.values(lua.eval('signals')), ['actor%d:accept:lua:%d' % (taken, taken)])
            self.assertEqual(len(base.values(lua.eval('tools.missions.offers()'))), 2)        # own and nobody's
            self.assertEqual(len(base.values(lua.eval('tools.missions.offers(true)'))), 4)    # X4's whole list

    def test_offer_accept_other_tries_another_players_offer(self):
        lua = self.script(3, "{{0,'offer_accept_other'}}")
        self.assertEqual(lua.eval('by[0][1].call()'), 'tried 2 generic/destroy offer_102')
        self.assertEqual(base.values(lua.eval('signals')), ['actor102:accept:lua:102'])
        lua.execute('OWNERS={}')
        self.assertEqual(lua.eval('by[0][1].call()'), 'none')


class SweepJudgeTests(unittest.TestCase):
    """tools/dev/mission_sweep.py: every client looks at its offer list OFFERS_SHOWN ticks after each ask; a slot's
    offer listed on another client fails that slot's mission (#57)."""

    def client(self, tick, owners):
        return {'ops': [(tick, 'offers_shown', 'true', 'n=3 all=5 owners=' + owners)]}

    def test_the_rows_give_the_owners(self):
        self.assertEqual(mission_sweep.shown_owners(self.client(300, '0:2,2:1'), 300), {0: 2, 2: 1})
        self.assertEqual(mission_sweep.shown_owners(self.client(300, '-'), 300), {})
        self.assertIsNone(mission_sweep.shown_owners(self.client(300, '0:2'), 301))

    def test_the_verdict_names_an_offer_listed_to_other_players(self):
        results = {('gm:X:1', 1): {'level': 'started', 'errors': 0, 'own_only': True},
                   ('gm:X:1', 2): {'level': 'started', 'errors': 0, 'own_only': True, 'offers_own': False}}
        self.assertEqual(mission_sweep.verdicts(results, 2)[('gm:X:1', 2)], 'FAIL: its offer listed to other players (#57)')
        results[('gm:X:1', 2)]['offers_own'] = True
        self.assertEqual(mission_sweep.verdicts(results, 2)[('gm:X:1', 2)], 'pass')


class MissionListTests(unittest.TestCase):
    """The mission manager reads each listed mission's objective by its list index (menu_map.lua getMissionInfoHelper:
    GetMissionObjective(i)): with the list wrapped to this client's own missions, the objective is the same mission's
    (live 1 Dec 2026: player 2's mission showed no objective and its upkeep mission showed player 1's)."""

    def test_the_objective_follows_the_wrapped_index(self):
        lua, g = base.lua_client()
        lua.execute(WORLD)
        lua.execute('''
          MIS={{id=11,o='p1 upkeep'},{id=12,o='p1 pilots'},{id=21,o='p2 upkeep'},{id=22,o='p2 pilots'}}
          OWNERS={['11']=1,['12']=1,['21']=2,['22']=2}
          env.GetNumMissions=function() return #MIS end
          env.GetMissionDetails=function(i) return MIS[i].id,'name' end
          env.GetMissionObjective=function(i) return MIS[i].o,-1 end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
            mpp=true,own_slot=2,galaxy=function() return 'galaxy' end})
        ''')
        self.assertEqual(lua.eval('env.GetNumMissions()'), 2)
        self.assertEqual([lua.eval('(env.GetMissionObjective(%d))' % i) for i in (1, 2)], ['p2 upkeep', 'p2 pilots'])
        self.assertEqual(lua.eval('select(2,env.GetMissionObjective(2))'), -1)
        self.assertIsNone(lua.eval('env.GetMissionObjective(3)'))
        self.assertEqual(lua.eval('(env.X4LAN_UI_REPLAY_STOCK.GetMissionObjective(1))'), 'p1 upkeep')   # the unwrapped reader

    def test_details_and_objective_refresh_when_missions_shift_without_get_num_missions(self):
        # If another player completes or takes a mission earlier in X4's list without this menu re-calling
        # GetNumMissions(), GetMissionDetails(i) and GetMissionObjective(i) must not serve a stale map[i].
        lua, g = base.lua_client()
        lua.execute(WORLD)
        lua.execute('''
          MIS={{id=11,o='p1 upkeep'},{id=21,o='p2 upkeep'},{id=22,o='p2 pilots'}}
          OWNERS={['11']=1,['21']=2,['22']=2}
          env.GetNumMissions=function() return #MIS end
          env.GetMissionDetails=function(i) return MIS[i].id,MIS[i].o end
          env.GetMissionObjective=function(i) return MIS[i].o,-1 end
          S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=7,slot_ships=function() return {} end,
            mpp=true,own_slot=2,galaxy=function() return 'galaxy' end})
          S.tick=100
        ''')
        self.assertEqual(lua.eval('env.GetNumMissions()'), 2)
        self.assertEqual(lua.eval('(env.GetMissionDetails(1))'), 21)
        self.assertEqual(lua.eval('(env.GetMissionObjective(1))'), 'p2 upkeep')
        # P1 finishes mission 11 (list shrinks; P2's missions shift from raw 2,3 to raw 1,2) with no GetNumMissions() call.
        lua.execute('table.remove(MIS,1)')
        self.assertEqual(lua.eval('(env.GetMissionDetails(1))'), 21)
        self.assertEqual(lua.eval('(env.GetMissionObjective(1))'), 'p2 upkeep')
        self.assertEqual(lua.eval('(env.GetMissionObjective(2))'), 'p2 pilots')
        # Same total length on the same tick, but a foreign mission moved into slot 2's cached raw index 1.
        lua.execute("MIS={{id=12,o='p1 new'},{id=21,o='p2 upkeep'}};OWNERS['12']=1")
        self.assertEqual(lua.eval('(env.GetMissionDetails(1))'), 21)
        self.assertEqual(lua.eval('(env.GetMissionObjective(1))'), 'p2 upkeep')
        self.assertIsNone(lua.eval('(env.GetMissionDetails(2))'))
        # Next tick: same total length and same owner at raw index 2, but P2's missions reordered/replaced.
        lua.execute("S.tick=101;MIS={{id=23,o='p2 new'},{id=12,o='p1 new'}};OWNERS['23']=2")
        self.assertEqual(lua.eval('(env.GetMissionDetails(1))'), 23)
        self.assertEqual(lua.eval('(env.GetMissionObjective(1))'), 'p2 new')

class OffersCheckTests(unittest.TestCase):
    """mission_sweep.py offers: X4's own selection for every player, and every client's look at its offer list."""

    def test_the_plans_generate_for_every_slot_in_every_plan_and_look_four_times(self):
        plans = mission_sweep.offers_plans(3)
        for plan in plans:
            self.assertEqual([e for e in plan if e[1] == 'offers_gen'],
                             [(600, 'offers_gen', 1), (800, 'offers_gen', 2), (1000, 'offers_gen', 3)])
            self.assertEqual([e[0] for e in plan if e[1] == 'offers_shown'], list(mission_sweep.OFFERS_LOOKS))

    def test_the_judge_fails_another_slots_offer_and_a_slot_without_its_own(self):
        def client(rows):
            return {'ops': [(t, 'offers_shown', 'true', 'n=1 all=9 owners=' + o) for t, o in rows]}
        good = [client([(300, '0:5'), (1200, '0:5,%d:3' % k), (2400, '0:5,%d:3' % k), (3600, '%d:2' % k)]) for k in (1, 2)]
        self.assertEqual(mission_sweep.offers_judge(good)[1], [])
        bad = [client([(300, '0:5'), (1200, '0:5,1:3,2:1'), (2400, '1:3'), (3600, '1:3')]), good[1]]
        failures = mission_sweep.offers_judge(bad)[1]
        self.assertEqual(failures, ['client 1 at 1200 lists offers of slot 2'])
        none = [good[0], client([(300, '0:5'), (1200, '0:5'), (2400, '0:5'), (3600, '0:5')])]
        self.assertEqual(len(mission_sweep.offers_judge(none)[1]), 3)   # slot 2 has none of its own after its generation

    def test_the_offers_gen_op_signals_the_slot_offers_cue_for_its_slot(self):
        lua, g = base.lua_client()
        lua.execute('''
          session={slot_signal=function(k,name,value) note('signal:'..k..':'..name..':'..tostring(value));return 'signalled' end}
          tools={gate=gate,C=C,env=env,session=session}
          by=X4LAN_UI_REPLAY_CORE.script({{0,'offers_gen',1},{1,'offers_gen',3}},0,tools)
        ''')
        self.assertTrue(lua.eval('by[0][1].canonical'))
        self.assertEqual(lua.eval('by[0][1].call()'), 'signalled slot=1')
        self.assertEqual(lua.eval('by[1][1].call()'), 'signalled slot=3')
        self.assertEqual(base.values(g.calls), ['signal:1:x4lan_slot_offers:1', 'signal:3:x4lan_slot_offers:3'])


if __name__ == '__main__':
    unittest.main()
