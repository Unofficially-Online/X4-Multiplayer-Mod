"""UI replay, inventory family, kind 15: the embassy's page (tools/dev/native_gate_ui_inventory_core.lua, 'diplomacy').

X4's five calls (an agent's ship, a start, an abort, an event's agent and answer) change the player faction's own agents and
operations. Covered with a mocked world: a click is one event and nothing runs at the capture; every client then makes X4's
call, or none does (busy, hurt or shipless agent, wait, influence, money, wares); the wares of players 2..8 reach the store X4's script
takes them from; an event is named by what every PC sees, not by its number; own companies; the page's redraw.
It says nothing about X4's own functions and scripts, which the live runs check."""
import unittest

import test_native_gate_ui_inventory as inv

values, click, apply = inv.values, inv.click, inv.apply

WORLD = r"""
  gate.ui_inventory_kinds=function() return 15 end
  AGENTS={700,701,702};SHIPS={['700']=800,['701']=801};HURT={};GAME_TIME=5000
  INFLUENCE=10;RUNNING={};WAIT=-1;CAN=true;STARTED=1ULL;SHIP_OK=true
  -- the events: {event, start, agent, option}; their numbers are this client's own (EVENT_BASE)
  EVENTS={{'riot',100.25,0,''},{'riot',100.25,0,''},{'fair',90.5,701,''}};EVENT_BASE=5000
  for _,id in ipairs({700,701,702,800,801,802,900}) do KNOWN[tostring(id)]='0a0b'..id..'0' end
  INV['900']={}
  local function dec(id) if type(id)=='userdata' then return ids[id] end return (tostring(id):gsub('U?LL$','')) end
  local function fill(rows,put) return function(buf) for i,r in ipairs(rows()) do put(buf,i-1,r) end return #rows() end end
  calls={}
  local function call(name,...)
    local out={name}
    for _,v in ipairs({...}) do out[#out+1]=(type(v)=='cdata' or type(v)=='userdata') and dec(v) or tostring(v) end
    if recording then recording[#recording+1]=table.concat(out,'\t'):gsub('\ttrue','\t1'):gsub('\tfalse','\t0')..'\n';return end
    calls[#calls+1]=table.concat(out,':')
    return true
  end
  C.GetNumDiplomacyAgents=function() return #AGENTS end
  C.GetDiplomacyAgents=fill(function() return AGENTS end,function(buf,i,a) buf[i]=a end)
  C.GetAgentDiplomacyShip=function(id) return ffi.new('uint64_t',SHIPS[dec(id)] or 0) end
  C.GetCurrentGameTime=function() return GAME_TIME end
  C.GetPlayerInfluence=function() return INFLUENCE end
  env.GetNPCBlackboard=function(id,name) return name=='$diplomacy_injury_endtime' and HURT[dec(id)] or nil end
  -- the actions: a talk without wares, a bribe of two wares, an embargo whose price goes by the ware
  ACTIONS={{'talk',4,100,{}},{'bribe',5,200,{{'scrap',6},{'chip',1}}},{'embargo',1,0,{},price_by=1},{'raid',1,0,{},faction_of=2},{'secret',1,0,{},hidden=true}}
  C.GetNumDiplomacyActions=function() return #ACTIONS end
  C.GetDiplomacyActions=fill(function() return ACTIONS end,function(buf,i,a)
    buf[i].id=a[1];buf[i].influencerequirement=a[2];buf[i].price=a[3];buf[i].numwarerequirements=#a[4]
    buf[i].exclusivefactionparamidx=a.faction_of or 0;buf[i].warecostscaleparamidx=a.price_by or 0;buf[i].hidden=a.hidden==true end)
  local function wares_of(list) return function(buf) for i,w in ipairs(list) do buf[i-1].wareid=w[1];buf[i-1].amount=w[2] end return #list end end
  C.GetDiplomacyActionWares=function(buf,n,id) for _,a in ipairs(ACTIONS) do if a[1]==id then return wares_of(a[4])(buf) end end return 0 end
  C.GetDiplomacyActionMoneyCost=function(id,ware) return ware=='gold' and 999999 or 10 end
  C.GetDiplomacyActionCooldownEndTime=function(id,faction,all) COOLDOWN_ASKED=id..'/'..faction;return WAIT end
  C.CanStartDiplomacyAction=function(id,faction) return CAN end
  TARGETS={talk={{name='faction',type='faction'}},bribe={{name='faction',type='faction'}},embargo={{name='ware',type='ware'}},
    raid={{name='faction',type='faction'},{name='target',type='object'}}}
  env.GetDiplomaticActionTargetParameters=function(id) return TARGETS[id] end
  C.GetNumDiplomacyActionOperations=function(active) return active and #RUNNING or 9 end
  C.GetDiplomacyActionOperations=fill(function() return RUNNING end,function(buf,i,o) buf[i].actionid=o[1];buf[i].agentid=o[2] end)
  C.GetNumDiplomacyEventOperations=function(active) return active and #EVENTS or 9 end
  C.GetDiplomacyEventOperations=fill(function() return EVENTS end,function(buf,i,e)
    buf[i].id=EVENT_BASE+i;buf[i].eventid=e[1];buf[i].starttime=e[2];buf[i].agentid=e[3];buf[i].option=e[4] end)
  C.GetNumDiplomacyEvents=function() return 2 end
  C.GetDiplomacyEvents=fill(function() return {{'fair',1},{'riot',2}} end,function(buf,i,e) buf[i].id=e[1];buf[i].numoptions=e[2] end)
  OPTIONS={riot={{'calm',2,50,{{'chip',2}}},{'watch',0,0,{}}},fair={{'visit',0,0,{}}}}
  C.GetDiplomacyEventOptions=function(buf,n,event) for i,o in ipairs(OPTIONS[event]) do
    buf[i-1].id=o[1];buf[i-1].influencerequirement=o[2];buf[i-1].price=o[3];buf[i-1].numwarerequirements=#o[4] end return #OPTIONS[event] end
  C.GetDiplomacyEventOptionWares=function(buf,n,event,option) for _,o in ipairs(OPTIONS[event]) do if o[1]==option then return wares_of(o[4])(buf) end end return 0 end
  C.SetAgentDiplomacyShip=function(agent,ship,check) if check then return SHIP_OK end return call('ship',agent,ship,false) end
  local ship=C.SetAgentDiplomacyShip
  C.SetAgentDiplomacyShip=function(agent,s,check)
    if recording and not check then recording[#recording+1]='SetAgentDiplomacyShip\t'..dec(agent)..'\t'..dec(s)..'\t0\n';return true end
    return ship(agent,s,check) end
  local function plain(name,short) C[name]=function(a,b)
    if recording then recording[#recording+1]=name..'\t'..dec(a)..(b~=nil and '\t'..dec(b) or '')..'\n';return end
    calls[#calls+1]=short..':'..dec(a)..(b~=nil and ':'..dec(b) or '')
  end end
  plain('AbortActiveDiplomacyActionOperation','abort');plain('SetDiplomacyEventOperationAgent','agent');plain('SetDiplomacyEventOperationOption','option')
  env.StartDiplomacyActionOperation=function(action,agent,params,gift)
    local out={}
    for name,v in pairs(params) do out[#out+1]=name..'='..(type(v)=='userdata' and 'id'..dec(v) or tostring(v)) end
    table.sort(out)
    calls[#calls+1]='start:'..action..':'..dec(agent)..':'..table.concat(out,',')..':'..gift..'@'..PLAYER
    return STARTED
  end
  local data=env.GetComponentData
  env.GetComponentData=function(id,key)
    if key=='defencenpc' then return STORE~=false and make_id('900') or nil end
    if key=='owner' and dec(id)=='500' then return 'argon' end
    return data(id,key) end
  env.GetInventory=function(entity) local d=dec(entity);local out={}
    for ware,amount in pairs(INV[({['4301']='p1',['4302']='p2'})[d] or d] or {}) do if amount>0 then out[ware]={amount=amount} end end return out end
  env.RemoveInventory=function(entity,ware,amount) local who=entity~=nil and dec(entity) or PLAYER
    stock_calls[#stock_calls+1]='remove:'..who..':'..ware..':'..amount;INV[who][ware]=INV[who][ware]-amount end
  NOW=10;env.getElapsedTime=function() return NOW end
  drawn=0;updated=0
  local page
  page={name='DiplomacyMenu',
    buttonStartAction=function(checked) if not checked then return end
      if RELEASE then C.SetDiplomacyEventOperationAgent(EVENT_BASE+RELEASE,0ULL) end
      START_ANSWER=env.StartDiplomacyActionOperation(CLICK[1],make_id(CLICK[2]),CLICK[3],CLICK[4] or '') end,
    buttonAbortAction=function(agent,confirmed) if confirmed then C.AbortActiveDiplomacyActionOperation(agent) end end,
    buttonSetEventOption=function() C.SetDiplomacyEventOperationOption(CLICK[1],CLICK[2]) end,
    dropdownAssignEventAgent=function(event,agent) if RELEASE then C.SetDiplomacyEventOperationAgent(EVENT_BASE+RELEASE,0ULL) end
      C.SetDiplomacyEventOperationAgent(event,agent) end,
    getDiplomacyInventory=function() page.hqs={};env.Helper.ffiVLA(page.hqs,'UniverseID',C.GetNumHQs,C.GetHQs,'player') end,
    createAgentDetailsContext=function(frame) page.hqs={};env.Helper.ffiVLA(page.hqs,'UniverseID',C.GetNumHQs,C.GetHQs,'player')
      local cell={handlers={}};frame.content[1]={rows={{{},{}},{cell}}};page.cell=cell
      cell.handlers.onDropDownConfirmed=function(_,id) page.chosen=id;C.SetAgentDiplomacyShip(CLICK[1],id,false) end end,
    getData=function() end,refreshContextFrame=function() drawn=drawn+1 end,onUpdate=function() updated=updated+1;return 'stock' end}
  env.Helper.ffiVLA=function(result,t,sizefn,listfn,...) for i,v in ipairs(HQS) do result[i]=v end return #HQS end
  Menus[#Menus+1]=page
  OPEN={};gate.mpp_generate=function(k) OPEN[#OPEN+1]=k..'@'..PLAYER;return GENERATE or 1 end
  -- each company's influence and agents, once a test sets them; X4 asks its player of the scope it runs in
  OWN=nil
  local influence,number,list=C.GetPlayerInfluence,C.GetNumDiplomacyAgents,C.GetDiplomacyAgents
  C.GetPlayerInfluence=function() return OWN and OWN[PLAYER].influence or influence() end
  C.GetNumDiplomacyAgents=function() if OWN then AGENTS=OWN[PLAYER].agents end return number() end
  C.GetDiplomacyAgents=function(...) if OWN then AGENTS=OWN[PLAYER].agents end return list(...) end
  HQ_OF={};C.GetHQs=function(buf,n,faction) HQ_OF[#HQ_OF+1]=faction;for i,v in ipairs(HQS) do buf[i-1]=v end return #HQS end
"""


def client(factions=False):
    lua, g = inv.client(factions=factions)
    lua.execute(WORLD)
    if factions:   # in a slot's scope the player's money is its own company's
        lua.execute('''MONEY.x4lan_player2=700;local into,out=gate.mpp_scope,gate.mpp_unscope
          gate.mpp_scope=function(k) local r=into(k);if r==1 then WALLET='x4lan_player'..k end return r end
          gate.mpp_unscope=function(k) WALLET='player';return out(k) end''')
    return lua, g


PAGE = "menu('DiplomacyMenu')."
START = "CLICK={%s};" + PAGE + "buttonStartAction(true)"


def amounts(g, who):
    return {ware: amount for ware, amount in dict(g.INV[who]).items() if amount}


class CaptureTests(unittest.TestCase):
    def test_each_click_is_one_event_and_nothing_runs(self):
        for slot in (1, 2):
            for code, verb in ((START % "'talk','700',{faction='argon'}", 'start'), (PAGE + 'buttonAbortAction(700ULL,true)', 'abort'),
                               ("CLICK={701ULL,'visit'};" + PAGE + 'buttonSetEventOption()', 'option'),
                               (PAGE + 'dropdownAssignEventAgent(EVENT_BASE,700ULL)', 'agent')):
                lua, g = client()
                events = click(lua, g, slot, code)
                self.assertEqual([(op, hex_[:2]) for op, hex_ in events], [(0x90, '0f')], verb)
                self.assertEqual(values(g.calls), [])
                self.assertTrue(any(f'UI_INVENTORY_CAPTURED kind=diplomacy what=diplomacy {verb}' in row for row in values(g.logs)), verb)

    def test_a_question_before_the_click_is_no_event(self):
        lua, g = client()
        self.assertEqual(click(lua, g, 1, PAGE + 'buttonStartAction()'), [])
        self.assertEqual(values(g.notices), [])

    def test_an_older_gate_refuses_the_click(self):
        lua, g = client()
        lua.execute('gate.ui_inventory_kinds=function() return 14 end')
        self.assertEqual(click(lua, g, 1, START % "'talk','700',{faction='argon'}"), [])
        self.assertTrue(any('why=needs_gate_kinds' in row for row in values(g.logs)))

    def test_own_companies_each_has_an_embassy(self):
        """The start runs in the clicking player's own scope with the generation open: the script's step is that player's."""
        for slot, opened in ((1, []), (2, ['2@p2', '0@p2'])):
            lua, g = client(factions=True)
            events = click(lua, g, slot, START % "'talk','700',{faction='argon'}", factions=True, trade=True)
            self.assertEqual(len(events), 1)
            for own in (1, 2):
                lua.execute('EVENTS={};OPEN={};calls={};HQ_OF={};GAME_TIME=GAME_TIME+1')
                self.assertIn(f'{slot}:diplomacy:ran:start talk agent=1', apply(lua, g, slot, events, own=own, factions=True, trade=True))
                self.assertEqual(values(g.calls), [f'start:talk:700:faction=argon:@p{slot}'])
                self.assertEqual((values(g.OPEN), g.PLAYER), (opened, 'p1'))
                self.assertEqual(set(values(g.HQ_OF)), {'player' if slot == 1 else 'x4lan_player2'})

    def test_own_companies_without_missions_per_player_start_nothing(self):
        lua, g = client(factions=True)
        events = click(lua, g, 2, START % "'talk','700',{faction='argon'}", factions=True, trade=True)
        for change, why in (('gate.mpp_generate=nil', 'needs_missions_per_player'), ('GENERATE=0', 'scope')):
            lua, g = client(factions=True)
            lua.execute(change)
            self.assertIn('skipped:' + why, apply(lua, g, 2, events, factions=True, trade=True))
            self.assertEqual((values(g.calls), g.PLAYER), ([], 'p1'))

    def test_a_long_start_travels_in_parts(self):
        lua, g = client()
        lua.execute("TARGETS.talk={};LONG={};for i=1,6 do TARGETS.talk[i]={name='parameter_with_a_long_name_'..i,type='faction'};LONG['parameter_with_a_long_name_'..i]='faction_'..i end")
        events = click(lua, g, 2, START % "'talk','700',LONG")
        self.assertGreater(len(events), 1)
        self.assertTrue(all(len(hex_) // 2 <= 160 for _, hex_ in events))
        self.assertIn('2:diplomacy:ran:start talk agent=1', apply(lua, g, 2, events))
        self.assertIn('parameter_with_a_long_name_6=faction_6', values(g.calls)[0])


class StartTests(unittest.TestCase):
    BRIBE = START % "'bribe','701',{faction='argon'},'scrap'"

    def test_every_client_starts_it_and_the_clicking_players_wares_reach_the_store(self):
        """X4's script takes from the headquarters' store first and the rest from player 1: player 2 brings what is missing."""
        lua, g = client()
        events = click(lua, g, 2, self.BRIBE)
        for own in (1, 2):
            lua.execute("GAME_TIME=GAME_TIME+1;EVENTS={};INV={p1={scrap=50,chip=50},p2={scrap=9,chip=3},['900']={scrap=2}};calls={};stock_calls={}")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertEqual(values(g.calls), ['start:bribe:701:faction=argon:scrap@p1'])
            self.assertIn('|UIINV_1:2:diplomacy:ran:start bribe agent=2', receipt)
            self.assertEqual((amounts(g, 'p1'), amounts(g, 'p2'), amounts(g, '900')),
                             ({'scrap': 50, 'chip': 50}, {'scrap': 4, 'chip': 2}, {'scrap': 7, 'chip': 1}))   # six and the gift
        self.assertEqual(g.PLAYER, 'p1')

    def test_player_1s_wares_are_left_to_x4s_script(self):
        lua, g = client()
        lua.execute("EVENTS={};INV={p1={scrap=7,chip=1},p2={},['900']={}}")
        events = click(lua, g, 1, self.BRIBE)
        self.assertIn('1:diplomacy:ran:start bribe', apply(lua, g, 1, events))
        self.assertEqual((amounts(g, 'p1'), values(g.stock_calls)), ({'scrap': 7, 'chip': 1}, []))

    def test_own_companies_the_script_takes_the_wares_from_whose_step_it_is(self):
        lua, g = client(factions=True)
        events = click(lua, g, 2, self.BRIBE, factions=True, trade=True)
        for pocket, why in (("{scrap=5,chip=1}", None), ("{scrap=4,chip=1}", 'wares')):
            lua.execute("GAME_TIME=GAME_TIME+1;EVENTS={};calls={};stock_calls={};INV={p1={scrap=50,chip=50},p2=%s,['900']={scrap=2}}" % pocket)
            receipt = apply(lua, g, 2, events, factions=True, trade=True)
            self.assertIn('2:diplomacy:' + ('skipped:' + why if why else 'ran:start bribe'), receipt)
            self.assertEqual((values(g.stock_calls), len(values(g.calls))), ([], 0 if why else 1))

    def test_own_companies_pay_from_two_purses(self):
        """Two clicks of one step, one of each company: neither pays for the other."""
        lua, g = client(factions=True)
        due = [click(lua, g, slot, self.BRIBE, factions=True, trade=True)[0] for slot in (1, 2)]
        lua.execute("EVENTS={};INFLUENCE=9;INV={p1={scrap=7,chip=1},p2={scrap=7,chip=1},['900']={}}")
        rows = ["%d:%d:%s" % (slot, op, hex_) for slot, (op, hex_) in zip((1, 2), due)]
        lua.execute(f"inv_session(1,{{factions=true,trade=true}});DUE={{[50]='{rows[0]}',[51]='{rows[1]}'}};A=S.frame(50);B=S.frame(51)")
        self.assertIn(':ran:', g.A)
        self.assertIn(':ran:', g.B)
        self.assertEqual([c[-3:] for c in values(g.calls)], ['@p1', '@p2'])

    def test_two_clicks_of_one_step_are_paid_from_one_purse(self):
        """X4's script takes the price behind the step: the second click of a step sees what the first one costs."""
        for world, why in (("INFLUENCE=9", 'influence'), ("INV.p1={scrap=9,chip=2};INV.p2={scrap=5,chip=9}", 'wares'), ("INFLUENCE=10", None),
                           ("INFLUENCE=9;LATER=1", None)):
            lua, g = client()
            first, second = click(lua, g, 1, self.BRIBE) and click(lua, g, 2, START % "'bribe','700',{faction='argon'}")
            due = ["%d:%d:%s" % (slot, op, hex_) for slot, (op, hex_) in ((1, first), (2, second))]
            lua.execute("EVENTS={};INV={p1={scrap=50,chip=50},p2={scrap=50,chip=50},['900']={scrap=2}};" + world)
            lua.execute(f"inv_session(1,{{}});DUE={{[50]='{due[0]}',[51]='{due[1]}'}};S.frame(50);GAME_TIME=GAME_TIME+(LATER or 0);RECEIPT=S.frame(51)")
            self.assertIn('skipped:' + why if why else ':ran:', g.RECEIPT, world)
            self.assertEqual(len(values(g.calls)), 1 if why else 2, world)

    def test_what_the_page_would_not_offer_any_more_runs_nowhere(self):
        for change, why in (("RUNNING={{'talk',701}}", 'busy'), ("EVENTS[3][4]='visit'", 'busy'), ('EVENTS={};HURT={["701"]=6000}', 'injured'),
                            ('EVENTS={};SHIPS={}', 'no_ship'), ('EVENTS={};AGENTS={700}', 'no_agent'), ('EVENTS={};INFLUENCE=4', 'influence'),
                            ('EVENTS={};MONEY.player=199', 'money'), ('EVENTS={};INV.p2.chip=0', 'wares'), ('EVENTS={};WAIT=6000', 'cooldown'),
                            ('EVENTS={};CAN=false', 'not_now')):
            lua, g = client()
            events = click(lua, g, 2, self.BRIBE)
            lua.execute("INV={p1={scrap=50,chip=50},p2={scrap=9,chip=3},['900']={scrap=2}};" + change)
            self.assertIn('2:diplomacy:skipped:' + why, apply(lua, g, 2, events, own=2), why)
            self.assertEqual((values(g.calls), values(g.stock_calls), len(values(g.notices))), ([], [], 1), why)
            lua.execute('notices={}')
            apply(lua, g, 2, events, own=1)                        # the other player hears nothing of it
            self.assertEqual(values(g.notices), [])

    def test_an_event_that_waits_holds_its_agent_until_the_page_takes_it_off(self):
        """The page takes the agent off first: two events of one click, in that order."""
        lua, g = client()
        events = click(lua, g, 2, 'RELEASE=2;' + START % "'talk','701',{faction='argon'}")
        self.assertEqual(len(events), 2)
        self.assertIn('diplomacy:skipped:busy', apply(lua, g, 2, events[1:]))
        lua.execute("calls={};local set=C.SetDiplomacyEventOperationAgent;C.SetDiplomacyEventOperationAgent=function(e,a) set(e,a);EVENTS[tonumber(e)-EVENT_BASE+1][3]=tonumber(a) end")
        apply(lua, g, 2, events)
        self.assertEqual(values(g.calls), ['agent:5002:0', 'start:talk:701:faction=argon:@p1'])

    def test_a_start_x4_refuses_gives_the_wares_back(self):
        lua, g = client()
        events = click(lua, g, 2, self.BRIBE)
        lua.execute("EVENTS={};STARTED=nil;INV={p1={},p2={scrap=9,chip=3},['900']={scrap=2}}")
        self.assertIn('diplomacy:skipped:x4_refused', apply(lua, g, 2, events))
        self.assertEqual((amounts(g, 'p2'), amounts(g, '900')), ({'scrap': 9, 'chip': 3}, {'scrap': 2}))

    def test_without_a_store_the_wares_go_to_the_one_player_the_script_knows(self):
        lua, g = client()
        events = click(lua, g, 2, self.BRIBE)
        lua.execute("EVENTS={};STORE=false;INV={p1={},p2={scrap=9,chip=3}}")
        self.assertIn('diplomacy:ran:start bribe', apply(lua, g, 2, events))
        self.assertEqual((amounts(g, 'p1'), amounts(g, 'p2')), ({'scrap': 7, 'chip': 1}, {'scrap': 2, 'chip': 2}))

    def test_the_price_by_ware_the_target_and_a_hidden_action(self):
        lua, g = client()
        events = click(lua, g, 1, START % "'embargo','700',{ware='gold'}")
        self.assertIn('diplomacy:skipped:money', apply(lua, g, 1, events))
        events = click(lua, g, 1, START % "'raid','700',{faction='argon',target=make_id('500')}")[-1:]
        self.assertIn('diplomacy:ran:start raid', apply(lua, g, 1, events))
        self.assertEqual((g.COOLDOWN_ASKED, values(g.calls)[-1]), ('raid/argon', 'start:raid:700:faction=argon,target=id500:@p1'))
        for args, why in (("'secret','700',{}", 'no_action'), ("'nothing','700',{}", 'no_action'), ("'talk','700',{}", 'arguments')):
            self.assertIn('diplomacy:skipped:' + why, apply(lua, g, 1, click(lua, g, 1, START % args)[-1:]))


class AgentAndEventTests(unittest.TestCase):
    def test_a_ship_for_an_agent_from_the_drop_down(self):
        lua, g = client()
        events = click(lua, g, 2, "CLICK={702ULL};" + PAGE + 'createAgentDetailsContext({content={}});'
                       + PAGE + "cell.handlers.onDropDownConfirmed(nil,802ULL)")
        self.assertEqual((len(events), values(g.calls)), (1, []))
        self.assertEqual(lua.eval('tostring(' + PAGE + 'chosen)'), '802ULL')           # the page shows the choice at once
        self.assertIn('2:diplomacy:ran:ship given agent=3', apply(lua, g, 2, events))
        self.assertEqual(values(g.calls), ['ship:702:802:false'])
        for change, why in (("SLOT_SHIPS={['802']=1}", 'players_ship'), ("SHIP_OK=false", 'x4_refused'), ("RUNNING={{'talk',702}}", 'busy')):
            lua.execute('calls={};SLOT_SHIPS={};SHIP_OK=true;RUNNING={};' + change)
            self.assertIn('diplomacy:skipped:' + why, apply(lua, g, 2, events), why)
            self.assertEqual(values(g.calls), [], why)

    def test_an_agent_gives_the_ship_back(self):
        lua, g = client()
        events = click(lua, g, 1, "CLICK={700ULL};" + PAGE + 'createAgentDetailsContext({content={}});'
                       + PAGE + "cell.handlers.onDropDownConfirmed(nil,0ULL)")
        self.assertIn('1:diplomacy:ran:ship none agent=1', apply(lua, g, 1, events))
        self.assertEqual(values(g.calls), ['ship:700:0:false'])

    def test_an_event_goes_by_what_every_pc_sees_of_it(self):
        """Two riots of the same moment: the second one's number is 5001 here and 9001 on the other PC."""
        lua, g = client()
        events = click(lua, g, 2, PAGE + 'dropdownAssignEventAgent(5001ULL,700ULL)')
        lua.execute('EVENT_BASE=9000')
        self.assertIn('2:diplomacy:ran:agent riot agent=1', apply(lua, g, 2, events))
        self.assertEqual(values(g.calls), ['agent:9001:700'])
        lua.execute("calls={};EVENTS[2][4]='calm'")
        self.assertIn('diplomacy:skipped:event_gone', apply(lua, g, 2, events))
        lua.execute('EVENTS={EVENTS[1],EVENTS[3]}')
        self.assertIn('diplomacy:skipped:event_gone', apply(lua, g, 2, events))
        self.assertEqual(values(g.calls), [])

    def test_an_answer_costs_the_clicking_player(self):
        lua, g = client()
        lua.execute('EVENTS[1][3]=700')
        events = click(lua, g, 2, "CLICK={700ULL,'calm'};" + PAGE + 'buttonSetEventOption()')
        lua.execute("INV={p1={},p2={chip=1},['900']={}}")
        self.assertIn('diplomacy:skipped:wares', apply(lua, g, 2, events))
        lua.execute("INV={p1={},p2={chip=3},['900']={}}")
        self.assertIn('2:diplomacy:ran:option riot=calm agent=1', apply(lua, g, 2, events))
        self.assertEqual((values(g.calls), amounts(g, 'p2'), amounts(g, '900')), (['option:700:calm'], {'chip': 1}, {'chip': 2}))
        lua.execute("INFLUENCE=1")
        self.assertIn('diplomacy:skipped:influence', apply(lua, g, 2, events))
        lua.execute("EVENTS[1][4]='calm'")                            # another player answered first
        self.assertIn('diplomacy:skipped:event_gone', apply(lua, g, 2, events))

    def test_an_operation_given_up(self):
        lua, g = client()
        events = click(lua, g, 2, PAGE + 'buttonAbortAction(701ULL,true)')
        self.assertIn('diplomacy:skipped:no_operation', apply(lua, g, 2, events))
        lua.execute("RUNNING={{'bribe',701}}")
        self.assertIn('2:diplomacy:ran:abort bribe agent=2', apply(lua, g, 2, events))
        self.assertEqual(values(g.calls), ['abort:701'])

    def test_bad_arguments(self):
        lua, g = client()
        lua.execute("K=X4LAN_UI_REPLAY_CORE;function ev(...) return '0f'..assert(K.encode_call({...},select('#',...),{})) end")
        for args in ("", "1", "'nothing'", "'start','talk'", "'abort'", "'ship',1", "'agent',nil,1", "'option',1,2"):
            self.assertRegex(apply(lua, g, 1, [(0x90, lua.eval(f'ev({args})'))]), 'diplomacy:skipped:(arguments|no_agent)', args)
        self.assertEqual((values(g.calls), g.FAILED), ([], None))


class PageTests(unittest.TestCase):
    def test_the_page_lists_x4s_first_headquarters_first(self):
        """X4's diplomacy knows the company's first headquarters alone; the research page still begins at the player's own."""
        for name in ('getDiplomacyInventory()', 'createAgentDetailsContext({content={}})'):
            lua, g = client()
            lua.execute("HQS={400ULL,500ULL};local bb=env.GetNPCBlackboard;env.GetNPCBlackboard=function(id,n) if n=='$X4LAN_HQ' then return make_id('500') end return bb(id,n) end")
            click(lua, g, 2, PAGE + name + ";OTHER={};env.Helper.ffiVLA(OTHER,'UniverseID',C.GetNumHQs,C.GetHQs,'player')")
            self.assertEqual(lua.eval('tostring(' + PAGE + 'hqs[1])..tostring(OTHER[1])'), '400ULL500ULL')

    def test_a_company_without_a_headquarters_has_its_pocket_alone(self):
        lua, g = client(factions=True)
        lua.execute(PAGE + "getDiplomacyInventory=function() READ_STORE=true end")
        click(lua, g, 2, "HQS={};SHOWN=" + PAGE + "getDiplomacyInventory()", factions=True, trade=True)
        self.assertEqual((g.READ_STORE, lua.eval('type(SHOWN)')), (None, 'table'))
        click(lua, g, 2, "HQS={400ULL};" + PAGE + "getDiplomacyInventory()", factions=True, trade=True)
        self.assertTrue(g.READ_STORE)

    def test_a_company_of_its_own_sees_the_wares_in_its_headquarters(self):
        """As X4 lists them: only for the company in the player's place, which a page's scope names "player" (dip-ownev-b-0297e3)."""
        for scope in (1, 0):
            for hqs, seen in (("{x4lan_player2={400ULL}}", 'string'), ("{player={500ULL},x4lan_player2={400ULL}}", 'string'),
                              ("{player={500ULL}}", 'table')):   # the pocket's own list
                lua, g = client(factions=True)
                lua.execute(PAGE + "getDiplomacyInventory=function() return 'store and pocket' end")
                lua.execute(f"""SCOPE={scope};VIEW=0;OF={hqs}
                  gate.faction_present_open=function() return SCOPE end
                  gate.ui_faction_view=function(on) VIEW=on;return 1 end
                  local function listed(name)
                    if SCOPE==1 then name=({{player='x4lan_player2',x4lan_player2='player'}})[name] or name end
                    local now=(SCOPE==1 or VIEW==1) and 'x4lan_player2' or 'player'
                    return name==now and OF[name] or {{}} end
                  C.GetNumHQs=function(faction) return #listed(faction) end
                  C.GetHQs=function(buf,n,faction) for i,v in ipairs(listed(faction)) do buf[i-1]=v end return #listed(faction) end""")
                click(lua, g, 2, "SHOWN=" + PAGE + "getDiplomacyInventory()", factions=True, trade=True)
                self.assertEqual((lua.eval('type(SHOWN)'), g.VIEW), (seen, 0), (scope, hqs))

    def test_an_open_page_is_read_again_after_any_players_click(self):
        lua, g = client()
        events = click(lua, g, 2, START % "'talk','700',{faction='argon'}")
        for own, slot, mode, drawn in ((2, 2, 'nil', 0), (2, 2, "'agentdetails'", 1), (1, 2, "'agentdetails'", 0), (2, 2, "'event'", 1)):
            lua.execute(f"drawn=0;updated=0;local m=menu('DiplomacyMenu');m.updateData=nil;m.contextMenuMode={mode};m.contextMenuData={{id=1}};m.agents={{{{}}}};m.eventoperationsByID={{['1']={{}}}}")
            apply(lua, g, slot, events, own=own)
            self.assertEqual(lua.eval(PAGE + 'onUpdate()'), 'stock')
            self.assertEqual((lua.eval(PAGE + 'updateData'), g.drawn, g.updated), (9, drawn, 1), (own, mode))
            lua.execute(PAGE + 'updateData=nil;' + PAGE + 'onUpdate()')
            self.assertEqual((lua.eval(PAGE + 'updateData'), g.drawn), (None, drawn))      # once


class ScriptTests(unittest.TestCase):
    def test_the_scripted_clicks_are_the_same_events(self):
        for step, want in (("'start','talk',1,{faction='argon'}", 'start:talk:700:faction=argon:@p1'), ("'abort',1", 'abort:700'),
                           ("'start','raid',1,{faction='argon',target={'hq','argon'}}", 'start:raid:700:faction=argon,target=id500:@p1'),
                           ("'ship',3,802", 'ship:702:802:false'), ("'ship',1", 'ship:700:0:false'), ("'agent',2,1", 'agent:5001:700'),
                           ("'agent',1", 'agent:5000:0'), ("'option',2,'visit'", 'option:701:visit')):
            lua, g = client()
            lua.execute(f"inv_session(2,{{}});S.frame(41);LOCAL=1;X4LAN_UI_INVENTORY_CORE.script_call({{50,'diplomacy',{step}}},"
                        "{env=env,C=C,ffi=ffi,ship_id=function(v) return v end,saved_id=function(v) return v end})(S);LOCAL=0")
            events = [(int(e[1]), e[2]) for e in values(g.pushed)]
            self.assertEqual((len(events), values(g.calls)), (1, []), step)
            if "'abort'" in step:
                lua.execute("RUNNING={{'talk',700}}")
            self.assertIn(':ran:', apply(lua, g, 2, events), step)
            self.assertEqual(values(g.calls), [want])

    def test_the_look(self):
        lua, g = client()
        lua.execute("RUNNING={{'talk',700}};INV['900']={scrap=2};inv_session(1,{});LOOK=X4LAN_UI_INVENTORY_CORE.script_call({50,'diplomacy_look'},{})(S)")
        self.assertEqual(g.LOOK, 'diplomacy agents=1:ship,2:ship,3:no_ship running=talk@1 events=riot@0=-,riot@0=-,fair@2=- influence=10 store=scrap*2 money=1000')


class CompareTests(unittest.TestCase):
    """Influence, agents, their ships and what is under way stand in the receipt every 60 steps: every PC's is compared."""

    def receipt(self, tick, world='', **extra):
        lua, g = client(factions=extra.get('factions', False))
        lua.execute(world)
        apply(lua, g, 1, [], tick=tick, **extra)
        self.assertEqual(g.PLAYER, 'p1')
        return g.RECEIPT, values(g.logs)

    def test_one_company_is_one_row(self):
        text, _ = self.receipt(120)
        self.assertTrue(text.endswith('|DIPLO_1:1:10/3/2/0/3'), text)
        self.assertNotIn('DIPLO_1', self.receipt(121)[0])

    def test_each_company_has_its_own(self):
        text, _ = self.receipt(120, "OWN={p1={influence=4,agents={700}},p2={influence=9,agents={701,702}}}", factions=True, trade=True)
        self.assertTrue(text.endswith('|DIPLO_1:1:4/1/1/0/3;2:9/2/1/0/3'), text)

    def test_nobody_has_any_and_an_older_gate(self):
        self.assertNotIn('DIPLO_1', self.receipt(120, 'INFLUENCE=0;AGENTS={}')[0])
        self.assertNotIn('DIPLO_1', self.receipt(120, 'gate.ui_inventory_kinds=function() return 14 end')[0])

    def test_a_row_in_the_log_every_600_steps(self):
        self.assertTrue(any('DIPLOMACY_STATUS tick=600 DIPLO_1:1:10/3/2/0/3' in row for row in self.receipt(600)[1]))
        self.assertTrue(any('DIPLOMACY_STATUS tick=600 none' in row for row in self.receipt(600, 'INFLUENCE=0;AGENTS={}')[1]))

    def test_own_companies_every_client_looks_for_every_player(self):
        """A look on one PC alone opened player 2's scope there alone, and the PCs' counters of the scopes ran apart."""
        world = "OWN={p1={influence=4,agents={700}},p2={influence=9,agents={701,702}}};INV['900']={}"
        entered = []
        for own, want in ((1, 'agents=1:ship running= events=riot@0=-,riot@0=-,fair@0=- influence=4 store= money=1000'),
                          (2, 'agents=1:ship,2:no_ship running= events=riot@0=-,riot@0=-,fair@1=- influence=9 store= money=700 as_of=40')):
            lua, g = client(factions=True)
            lua.execute(world + f";inv_session({own},{{factions=true,trade=true,glance=true}})")
            look = "X4LAN_UI_INVENTORY_CORE.script_call({50,'diplomacy_look'},{})(S)"
            if own == 2:
                self.assertEqual(lua.eval(look), 'diplomacy not_looked_yet')
            lua.execute('S.frame(40);S.frame(41)')
            self.assertEqual(lua.eval(look), 'diplomacy ' + want)
            entered.append(values(g.entered))
        self.assertEqual(entered, [[2], [2]])

    def test_a_player_who_does_not_stand_yet_stops_nobody(self):
        """A continued game's step 20 comes before player 2 stands: the look's scope found nobody and the session stopped
        on every PC (dip-opsa-0297d7). A reading passes over him, in the look and in the receipt; a click still stops."""
        lua, g = client(factions=True)
        lua.execute("OWN={p1={influence=4,agents={700}},p2={influence=9,agents={701,702}}};INV['900']={};MPP_SCOPE=0;"
                    'inv_session(2,{factions=true,trade=true,glance=true});S.frame(20);RECEIPT=S.frame(60)')
        self.assertIsNone(g.FAILED)
        self.assertEqual(g.PLAYER, 'p1')
        self.assertTrue(g.RECEIPT.endswith('|DIPLO_1:1:4/1/1/0/3;2:away'), g.RECEIPT)
        look = "X4LAN_UI_INVENTORY_CORE.script_call({50,'diplomacy_look'},{})(S)"
        self.assertEqual(lua.eval(look), 'diplomacy not_looked_yet')
        lua.execute('MPP_SCOPE=nil;RECEIPT=S.frame(120)')
        self.assertTrue(g.RECEIPT.endswith('|DIPLO_1:1:4/1/1/0/3;2:9/2/1/0/3'), g.RECEIPT)
        self.assertIn('influence=9', lua.eval(look))


if __name__ == '__main__':
    unittest.main()
