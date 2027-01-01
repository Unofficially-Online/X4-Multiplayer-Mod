"""UI replay, inventory family (tools/dev/native_gate_ui_inventory_core.lua; presentation/ui/replay/ui_replay.h UIINV_OP_CLICK, bit 524288).

The Lua half under LuaJIT with a mocked gate and world: two player entities with an inventory each (the mocked slot scope
makes slot k's the player, as the real one does), a recipe, an NPC trader. Covered: a click on a stock button is one event
and nothing runs at the capture; the apply runs it whole in the slot's scope on the player it belongs to, or not at all
(resources gone, the trader's stock gone, no money, wrong arguments); a trader's price in the slot's faction scope; the
refusals before a click runs; the receipt; the scripted ops; the mirrors (bit, op, kinds, file lists, session defaults).
This is a mocked test: it says nothing about X4's own functions, which the live runs check."""
from pathlib import Path
import re
import sys
import unittest
from native_text import code, module  # noqa: E402

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'tests'))
sys.path.insert(0, str(ROOT/'tools/dev'))
import test_native_gate_ui_replay as uirep  # noqa: E402

DEV = ROOT/'tools/dev'
ENGINE = ROOT/'src/native/engine'
CORE = (DEV/'native_gate_ui_inventory_core.lua').read_text(encoding='utf-8')
REPLAY_H = (ENGINE/'presentation/ui/replay/ui_replay/types.h').read_text(encoding='utf-8')
INPUTS_H = (ENGINE/'players/input/pilot_inputs/shared.h').read_text(encoding='utf-8')
INVENTORY_H = module(ENGINE/'players/inventory/ui_inventory.h')

# Players p1 and p2 (slots 1 and 2), trader 300 on station 400. The slot scope sets PLAYER; the faction scope WALLET.
WORLD = r'''
  KNOWN['400']='99887766'
  PLAYER='p1';WALLET='player';entered={};left={};marks={}
  INV={p1={scrap=10,chip=1},p2={scrap=4},['300']={medkit=5,scrap=0}}
  MONEY={player=1000,x4lan_player2=50,station=0}
  RECIPES={gadget={{ware='scrap',amount=2},{ware='chip',amount=1}},bundle={{ware='scrap',amount=1}}}
  FACTION={[1]='player',[2]='player'}
  local function dec(id)
    if type(id)=='cdata' then return (tostring(id):gsub('ULL$','')) end
    return ids[id]
  end
  local function table_of(who)
    local out={}
    for ware,amount in pairs(INV[who] or {}) do if amount>0 then out[ware]={amount=amount,name=ware} end end
    return out
  end
  local function add(who,ware,amount) INV[who]=INV[who] or {};INV[who][ware]=(INV[who][ware] or 0)+amount end
  env.GetPlayerInventory=function() return table_of(PLAYER) end
  PLAYER_IDS={['4301']='p1',['4302']='p2'}
  env.GetInventory=function(entity) local d=dec(entity);return table_of(PLAYER_IDS[d] or d) end
  gate.ui_inventory_player=function(slot) if NO_PLAYER then return nil end;return slot==1 and '4301' or '4302' end
  env.AddInventory=function(entity,ware,amount)
    local who=entity~=nil and (PLAYER_IDS[dec(entity)] or dec(entity)) or PLAYER
    stock_calls[#stock_calls+1]='add:'..who..':'..ware..':'..amount;add(who,ware,amount) end
  env.RemoveInventory=function(entity,ware,amount) stock_calls[#stock_calls+1]='remove:'..PLAYER..':'..ware..':'..amount;add(PLAYER,ware,-amount) end
  env.TransferInventoryToPlayer=function(ware,amount,trader) stock_calls[#stock_calls+1]='take:'..PLAYER..':'..ware..':'..amount;add(dec(trader),ware,-amount);add(PLAYER,ware,amount) end
  env.TransferPlayerInventoryTo=function(ware,amount,trader) stock_calls[#stock_calls+1]='give:'..PLAYER..':'..ware..':'..amount;add(PLAYER,ware,-amount);add(dec(trader),ware,amount) end
  env.TransferPlayerMoneyTo=function(amount,container) stock_calls[#stock_calls+1]='pay:'..WALLET..':'..amount;MONEY[WALLET]=MONEY[WALLET]-amount;MONEY.station=MONEY.station+amount end
  env.TransferMoneyToPlayer=function(amount,container) stock_calls[#stock_calls+1]='paid:'..WALLET..':'..amount;MONEY[WALLET]=MONEY[WALLET]+amount;MONEY.station=MONEY.station-amount end
  env.SetNPCBlackboard=function(entity,name,value) marks[#marks+1]=dec(entity)..':'..name..':'..tostring(value)..'@'..PLAYER end
  env.GetPlayerMoney=function() return MONEY[WALLET] end
  env.GetWareData=function(ware,...)
    local out={}
    for i,key in ipairs({...}) do
      if key=='resources' then out[i]=RECIPES[ware] or {}
      elseif key=='isunbundleammo' then out[i]=ware=='bundle'
      elseif key=='component' then out[i]='ammo_macro'
      else out[i]=false end
    end
    return unpack(out,1,select('#',...))
  end
  env.HasAllResourcesToCraft=function(entity,ware,amount)
    for _,r in ipairs(RECIPES[ware] or {}) do if ((INV[PLAYER] or {})[r.ware] or 0)<r.amount*amount then return false end end
    return true
  end
  cargo_calls={}
  env.AddAmmo=function(ship,component,amount,checkonly,virtual)
    cargo_calls[#cargo_calls+1]='AddAmmo:'..tostring(amount)..':'..tostring(checkonly)..':'..tostring(virtual)..':bypass='..tostring(BYPASS)
    return AMMO_ROOM or amount end
  for _,name in ipairs({'AddCargo','RemoveCargo','RemoveAmmo'}) do env[name]=function(ship,ware,amount,a4,a5)
    cargo_calls[#cargo_calls+1]=name..':'..tostring(amount)..':'..tostring(a4)..':'..tostring(a5)..':bypass='..tostring(BYPASS)
    if GUARD and BYPASS~=1 then return end                       -- the UI guard: a refused Lua function answers nothing
    return math.min(amount,CARGO_ROOM or amount) end end
  env.GetComponentData=function(id,key) if key=='isplayerowned' then return OWN_STATION or dec(id)=='500' end
    if key=='owner' then return dec(id)=='500' and 'x4lan_player2' or 'npc' end end   -- factions mode: 500 is slot 2's company's
  env.GetContextByClass=function(id,class) return 400ULL end
  C.GetPlayerOccupiedShipID=function() return SHIP or 0 end
  C.GetPlayerID=function() return PLAYER=='p2' and 4302ULL or 4301ULL end
  pcall(ffi.cdef,'typedef struct { const char* wareid; int32_t amount; } UIWareAmount;')
  drops={}
  C.DropInventory=function(entity,lockbox,wares,count)
    local out={}
    for i=0,count-1 do local ware,amount=ffi.string(wares[i].wareid),tonumber(wares[i].amount);out[#out+1]=ware..':'..amount;add(PLAYER,ware,-amount) end
    drops[#drops+1]=(tostring(entity):gsub('ULL$',''))..'@'..PLAYER..':'..tostring(lockbox)..':'..table.concat(out,',')
    return DROP_ANSWER~=false end
  gate.ui_replay_local=function() return LOCAL or 0 end
  gate.mpp_scope=function(slot) if MPP_SCOPE==0 then return 0 end;entered[#entered+1]=slot;PLAYER='p'..slot;return 1 end
  gate.mpp_unscope=function(slot) left[#left+1]=slot;PLAYER='p1';return MPP_LEAVE or 1 end
  gate.ui_trade_scope=function(slot)
    local f=FACTION[slot]
    if not f then return -1 end
    if f=='player' then return 0 end
    WALLET=f;return 1
  end
  gate.ui_trade_scope_end=function() WALLET='player';return 1 end
  gate.ui_replay_saved=function(saved) return saved end
  -- the native recorder: while a scope is open the exports below are rows, not calls (EXPORT_LOST: a row did not fit)
  recording=nil;exports={};learned={};licences={}
  gate.ui_inventory_scope=function(on)
    if on==1 then recording={};return 1 end
    local rows=table.concat(recording or {});recording=nil
    if EXPORT_LOST then return nil,'lost' end
    return rows end
  local function export(name,run) C[name]=function(...)
    local out={name}
    for _,v in ipairs({...}) do out[#out+1]=type(v)=='cdata' and (tostring(v):gsub('U?LL$','')) or tostring(v) end
    if recording then recording[#recording+1]=table.concat(out,'\t')..'\n';return end
    exports[#exports+1]=table.concat(out,':')..'@'..WALLET
    if run then run(...) end
  end end
  export('AddPlayerMoney',function(cents) MONEY[WALLET]=MONEY[WALLET]+tonumber(cents)/100 end)
  local library={}
  export('LearnBlueprint',function(ware) learned[#learned+1]=ware;library[#learned]=WALLET end)
  local function blueprints(out)
    local n=0
    for i,ware in ipairs(learned) do
      if library[i]==WALLET then
        if out then out[n].ware=ware end
        n=n+1
      end
    end
    return n
  end
  C.GetNumBlueprints=function() return blueprints() end
  C.GetBlueprints=function(out) return blueprints(out) end
  -- the company's headquarters {station={room,...}} in their order, and what it knows
  HQS={500};ROOMS={['500']={500}};RESEARCHED={}
  C.HasResearched=function(ware) return RESEARCHED[ware]==true end
  C.GetNumHQs=function(faction) HQ_ASKED=faction;return #HQS end
  C.GetHQs=function(buf,n) for i,id in ipairs(HQS) do buf[i-1]=id end return #HQS end
  C.GetNumResearchModules=function(station) return #(ROOMS[dec(station)] or {}) end
  C.GetResearchModules=function(buf,n,station) local r=ROOMS[dec(station)] or {};for i,id in ipairs(r) do buf[i-1]=id end return #r end
  export('StartResearch');export('ClearProductionItems');export('StartTerraformingProject');export('AbortActiveTerraformingProject')
  -- a station's ware reservations: {reserver, ware, amount, buy, deal, supply}; the deal IDs are this client's own (DEAL_BASE)
  pcall(ffi.cdef,[[typedef uint64_t UniverseID;typedef uint64_t TradeID;typedef uint64_t MissionID;
    typedef struct { UniverseID reserverid; const char* ware; uint32_t amount; bool isbuyreservation; double eta; TradeID tradedealid;
      MissionID missionid; bool isvirtual; bool issupply; } WareReservationInfo2;]])
  RESERVATIONS={{100,'ore',40,true,1,false},{200,'ore',40,true,2,false},{200,'energycells',5,false,3,false},{200,'water',9,true,4,true}}
  DEAL_BASE=7000;cancelled={};held={}
  C.GetNumContainerWareReservations2=function(container) return dec(container)=='500' and #RESERVATIONS or 0 end
  C.GetContainerWareReservations2=function(buf,n,container)
    if dec(container)~='500' then return 0 end
    for i,r in ipairs(RESERVATIONS) do
      held[i]=r[2]
      buf[i-1].reserverid=r[1];buf[i-1].ware=held[i];buf[i-1].amount=r[3];buf[i-1].isbuyreservation=r[4];buf[i-1].tradedealid=DEAL_BASE+r[5];buf[i-1].issupply=r[6]
    end
    return #RESERVATIONS end
  C.CancelPlayerInvolvedTradeDeal=function(container,deal,checkonly)
    local id=tonumber(deal)
    if recording then recording[#recording+1]='CancelPlayerInvolvedTradeDeal\t'..dec(container)..'\t'..string.format('%d',id)..'\t'..(checkonly and 1 or 0)..'\n';return true end
    cancelled[#cancelled+1]=dec(container)..':'..string.format('%d',id-DEAL_BASE)
    return CANCEL_ANSWER~=false end
  env.Helper={buttonCancelTrade=function(menu,container,deal) if C.CancelPlayerInvolvedTradeDeal(container,deal,false) then DIRTY=tostring(deal) end end}
  C.CanStartTerraformingProject=function() return CAN_START~=false end
  C.CanAbortActiveTerraformingProject=function() return CAN_ABORT~=false end
  known_items={}
  env.AddKnownItem=function(library,item) known_items[#known_items+1]=library..'/'..item end
  env.AddLicence=function(holder,kind,faction) licences[#licences+1]=holder..':'..kind..':'..faction..'@'..WALLET end
  env.HasLicence=function(holder,kind,faction)
    for _,held in ipairs(licences) do if held==holder..':'..kind..':'..faction..'@'..WALLET then return true end end
    return false
  end
  KNOWN['500']='0a0b0c0d';KNOWN['600']='01020304'
  Menus={
    {name='PlayerInfoMenu',buttonInventoryCraft=function()
       for _,r in ipairs(RECIPES[CRAFT[1]] or {}) do env.RemoveInventory(nil,r.ware,CRAFT[2]*r.amount) end
       if CRAFT[2]>0 then env.AddInventory(nil,CRAFT[1],CRAFT[2],true) end
       return 'crafted' end},
    {name='InventoryTraderMenu',islockbox=false,tradecontainer=400ULL,buttonConfirm=function()
       if TRADE.money>0 then env.TransferPlayerMoneyTo(TRADE.money,400ULL) elseif TRADE.money<0 then env.TransferMoneyToPlayer(-TRADE.money,400ULL) end
       for i=1,#TRADE.wares,2 do
         if TRADE.wares[i+1]>0 then env.TransferInventoryToPlayer(TRADE.wares[i],TRADE.wares[i+1],300ULL)
         else env.TransferPlayerInventoryTo(TRADE.wares[i],-TRADE.wares[i+1],300ULL) end
       end
       env.SetNPCBlackboard(300ULL,'$TradeDone',true) end},
    {name='OtherMenu',buttonInventoryCraft=function() return 'other' end},
    {name='BlueprintOrLicenceTraderMenu',buttonConfirm=function()
       if env.GetPlayerMoney()>=BUY.price then
         for _,l in ipairs(BUY.licences or {}) do env.AddLicence('player',l[1],l[2]) end
         for _,ware in ipairs(BUY.blueprints or {}) do C.LearnBlueprint(ware) end
         if BUY.own then C.AddPlayerMoney(-BUY.price*100) else env.TransferPlayerMoneyTo(BUY.price,400ULL) end
       end end},
    {name='ResearchMenu',buttonStartResearch=function(tech) C.StartResearch(tech,500ULL) end,
       buttonCancelResearch=function(tech) C.ClearProductionItems(500ULL) end},
    {name='StationConfigurationMenu',buttonCancelTrade=function(deal) return C.CancelPlayerInvolvedTradeDeal(500ULL,deal,false) end},
    {name='TerraformingMenu',buttonStartProject=function(project) C.StartTerraformingProject(600ULL,project) end,
       buttonAbortProject=function() C.AbortActiveTerraformingProject(600ULL) end},
  }
  SAID={}
  function inv_session(slot,extra)
    extra=extra or {}
    S=X4LAN_UI_REPLAY_CORE.session({gate=gate,C=C,env=env,log=log,mask=extra.mask or 524288,slot_ships=function() return SLOT_SHIPS end,
      own_slot=slot,slots=extra.slots or 2,script=extra.script,say=extra.say or function(kind,text) SAID[#SAID+1]=kind..'/'..text end})
    I=X4LAN_UI_INVENTORY_CORE.session({gate=gate,C=C,ffi=ffi,env=env,log=log,replay=S,own_slot=slot,slots=extra.slots or 2,glance=extra.glance,factions=extra.factions,trade=extra.trade,apart=extra.apart and function() return true end,
      mpp=extra.mpp~=false,research_own=extra.research_own,notify=function(text) notices[#notices+1]=text end,menus=function() return Menus end})
    S.inventory=I
    return S
  end
  notices={}
  function menu(name) for _,m in ipairs(Menus) do if m.name==name then return m end end end
'''


def client(factions=False):
    lua, g = uirep.client()
    lua.execute(CORE)
    lua.execute(WORLD)
    if factions:
        lua.execute("FACTION[2]='x4lan_player2'")
    return lua, g


def values(table):
    return list(table.values()) if table is not None else []


def click(lua, g, slot, code, tick=41, **extra):
    """Client `slot`: its session, one frame (the buttons are wrapped there), then `code` in its UI; the events it pushed."""
    options = ','.join(f'{k}={str(v).lower()}' for k, v in extra.items())
    lua.execute(f'inv_session({slot},{{{options}}});S.frame({tick});LOCAL=1;{code};LOCAL=0')
    return [(int(e[1]), e[2]) for e in values(g.pushed)]


def apply(lua, g, slot, events, tick=50, own=1, **extra):
    """Every client's apply of `events` (slot's), on a fresh session of client `own`: ok rows, the frame's receipt."""
    options = ','.join(f'{k}={str(v).lower()}' for k, v in extra.items())
    due = ';'.join(f'{slot}:{op}:{hex_}' for op, hex_ in events)
    lua.execute(f"inv_session({own},{{{options}}});DUE={{[{tick}]='{due}'}};RECEIPT=S.frame({tick})")
    return g.RECEIPT


def amounts(g, who):
    return {k: v for k, v in dict(g.INV[who]).items() if v}


class NumberTests(unittest.TestCase):
    """X4's menus and ConvertStringTo64Bit give a thing as a plain number, each PC's own when sectors have owners. The world above
    gives a 64-bit value: a click has to send the same for both."""
    TRADER = '''menu('InventoryTraderMenu').buttonConfirm=function() env.TransferPlayerMoneyTo(60,400ULL)
      env.TransferInventoryToPlayer('medkit',1,300ULL);env.SetNPCBlackboard(300ULL,'$TradeDone',true) end;'''
    LICENCES = '''menu('BlueprintOrLicenceTraderMenu').buttonConfirm=function()
      env.AddLicence('player','police','argon');env.TransferPlayerMoneyTo(50,400ULL) end;'''
    CLICKS = ((TRADER, "menu('InventoryTraderMenu').buttonConfirm()", '400', '300'),
              (LICENCES, "menu('BlueprintOrLicenceTraderMenu').buttonConfirm()", '400'),
              ('', "menu('ResearchMenu').buttonStartResearch('tech')", '500'),
              ('', "menu('ResearchMenu').buttonCancelResearch('tech')", '500'),
              ('', "menu('TerraformingMenu').buttonStartProject('project')", '600'),
              ('', "menu('TerraformingMenu').buttonAbortProject()", '600'),
              ('', "env.Helper.buttonCancelTrade(nil,500ULL,7002ULL)", '500', '200'))

    def test_a_click_sends_the_things_key_whatever_the_menu_has_for_it(self):
        for menus, code_, *things in self.CLICKS:
            with self.subTest(click=code_):
                sent = []
                for number in (False, True):
                    lua, g = client()
                    lua.execute(menus.replace('ULL', '') if number else menus)
                    if number:
                        lua.execute('env.ConvertStringTo64Bit=function(d) return tonumber(d) end')
                    sent.append(click(lua, g, 1, code_))
                self.assertEqual(len(sent[0]), 1, values(g.logs))
                self.assertEqual(sent[0], sent[1])
                for thing in things:
                    self.assertIn(g.gate.ui_replay_ref(thing), sent[1][0][1])


class MirrorTests(unittest.TestCase):
    def test_bit_op_and_kinds(self):
        lua, _ = client()
        k = lua.eval('X4LAN_UI_INVENTORY_CORE')
        self.assertEqual(k.FAMILY, int(re.search(r'UIREP_FAMILY_INVENTORY=(\d+)', code(INPUTS_H, True)).group(1)))
        self.assertEqual(k.FAMILY, lua.eval('X4LAN_UI_REPLAY_CORE.FAMILY.inventory'))
        self.assertEqual(k.OP, int(re.search(r'#define UIINV_OP_CLICK (0x[0-9a-f]+)u', REPLAY_H).group(1), 16))
        self.assertEqual(len(values(k.KIND_NAME)), int(re.search(r'#define UIINV_KINDS (\d+)u', REPLAY_H).group(1)))
        self.assertEqual(k.KIND.drop, int(re.search(r'#define UIINV_KIND_DROP (\d+)u', INVENTORY_H).group(1)))
        self.assertEqual({name: number for name, number in k.KIND.items()}, {name: i + 1 for i, name in enumerate(values(k.KIND_NAME))})
        self.assertEqual(lua.eval("X4LAN_UI_REPLAY_CORE.families({'inventory'})"), 524288)

    def test_the_core_file_ships_and_the_family_is_a_session_default(self):
        defaults = uirep.load('native_gate_defaults_inv', 'tools/dev/native_gate_defaults.py')
        self.assertIn('ui/native_gate_ui_inventory_core.lua', uirep.players.UI_REPLAY_FILES)
        self.assertIn('ui/native_gate_ui_inventory_core.lua', defaults.UI_FILES)
        self.assertLess(defaults.UI_FILES.index('ui/native_gate_ui_replay_core.lua'), defaults.UI_FILES.index('ui/native_gate_ui_inventory_core.lua'))
        self.assertIn('inventory', defaults.TABLE['families'])
        self.assertIn('inventory', uirep.players.UI_REPLAY_FAMILIES)
        self.assertIn('inventory', uirep.options.UI_REPLAY_FAMILIES)

    def test_the_native_section_rule(self):
        # the click's own case (the other one only names it: case UIINV_OP_CLICK: return "...";)
        text = code((ENGINE/'presentation/ui/replay/ui_replay/section.h').read_text(encoding='utf-8'))
        head = code('case UIINV_OP_CLICK:')
        at = next(i for i in range(len(text)) if text.startswith(head, i) and not text.startswith('return "', i + len(head)))
        rule = text[at:]
        rule = rule[:rule.index('return 1;')]
        for part in ('UIREP_FAMILY_INVENTORY', '(slot!=1 && !mpp_armed)', 'data[0]>UIINV_KINDS', '"ui_inventory"'):
            self.assertIn(code(part), rule)
        push = (ENGINE/'presentation/ui/replay/ui_replay/ui_replay_kept_lua.h').read_text(encoding='utf-8')
        self.assertIn(code('op==UIINV_OP_CLICK && (uirep_families&UIREP_FAMILY_INVENTORY) && (pstk_capture_slot==1 || mpp_armed)'), code(push))


class CraftTests(unittest.TestCase):
    def test_a_craft_click_is_one_event_and_nothing_runs(self):
        lua, g = client()
        events = click(lua, g, 2, "CRAFT={'gadget',2};RESULT=menu('PlayerInfoMenu').buttonInventoryCraft()")
        self.assertEqual(g.RESULT, 'crafted')                       # the stock function ran to its end
        self.assertEqual([op for op, _ in events], [0x90])
        self.assertTrue(events[0][1].startswith('01'))
        self.assertEqual(values(g.stock_calls), [])                 # no inventory call reached X4
        self.assertEqual(amounts(g, 'p1'), {'scrap': 10, 'chip': 1})
        self.assertEqual(amounts(g, 'p2'), {'scrap': 4})
        self.assertTrue(any('UI_INVENTORY_CAPTURED kind=craft what=craft gadget x2' in row for row in values(g.logs)))
        self.assertTrue(lua.eval('env.AddInventory==env.X4LAN_UI_INVENTORY_STOCK.AddInventory'))   # the globals are back

    def test_the_mode_click_of_the_same_button_is_no_event(self):
        lua, g = client()
        self.assertEqual(click(lua, g, 1, "CRAFT={'gadget',0};menu('PlayerInfoMenu').buttonInventoryCraft()"), [])

    def test_the_apply_crafts_on_the_slots_own_player(self):
        lua, g = client()
        events = click(lua, g, 1, "CRAFT={'gadget',3};menu('PlayerInfoMenu').buttonInventoryCraft()")
        for own in (1, 2):                                          # each client runs the same calls
            lua.execute("INV.p1={scrap=10,chip=3};INV.p2={scrap=10,chip=3};stock_calls={};entered={};left={}")
            receipt = apply(lua, g, 1, events, own=own)
            self.assertEqual(values(g.stock_calls), ['remove:p1:scrap:6', 'remove:p1:chip:3', 'add:p1:gadget:3'])
            self.assertEqual(values(g.entered), [])                 # slot 1: the canonical player
            self.assertEqual(amounts(g, 'p1'), {'scrap': 4, 'gadget': 3})
            self.assertEqual(amounts(g, 'p2'), {'scrap': 10, 'chip': 3})
            self.assertIn('|UIINV_1:1:craft:ran:gadget=3', receipt)

    def test_slot_2_crafts_from_its_own_inventory_in_its_scope(self):
        lua, g = client()
        lua.execute("INV.p2={scrap=5,chip=2}")
        events = click(lua, g, 2, "CRAFT={'gadget',2};menu('PlayerInfoMenu').buttonInventoryCraft()")
        for own in (1, 2):
            lua.execute("INV.p1={scrap=10,chip=1};INV.p2={scrap=5,chip=2};stock_calls={};entered={};left={}")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertEqual(values(g.stock_calls), ['remove:p2:scrap:4', 'remove:p2:chip:2', 'add:p2:gadget:2'])
            self.assertEqual((values(g.entered), values(g.left)), ([2], [2]))
            self.assertEqual(g.PLAYER, 'p1')
            self.assertEqual(amounts(g, 'p1'), {'scrap': 10, 'chip': 1})
            self.assertEqual(amounts(g, 'p2'), {'scrap': 1, 'gadget': 2})
            self.assertIn('|UIINV_1:2:craft:ran:gadget=2', receipt)
        self.assertIsNone(g.FAILED)

    def test_resources_gone_by_the_apply_tick_nothing_runs(self):
        lua, g = client()
        lua.execute("INV.p2={scrap=5,chip=2}")
        events = click(lua, g, 2, "CRAFT={'gadget',2};menu('PlayerInfoMenu').buttonInventoryCraft()")
        lua.execute("INV.p2={scrap=3,chip=2}")
        receipt = apply(lua, g, 2, events)
        self.assertEqual(values(g.stock_calls), [])
        self.assertEqual(amounts(g, 'p2'), {'scrap': 3, 'chip': 2})
        self.assertIn('|UIINV_1:2:craft:skipped:resources', receipt)
        self.assertEqual(values(g.results), ['50:0'])

    def test_a_ware_without_a_recipe_and_bad_arguments(self):
        lua, g = client()
        lua.execute('''K=X4LAN_UI_REPLAY_CORE
          function ev(...) return '01'..assert(K.encode_call({...},select('#',...),{})) end
          E={ev('medkit',1),ev('gadget',0),ev('gadget',1.5),ev('gadget',1,2),ev(5,1),ev('gadget',1e9)}''')
        for hex_, why in zip(values(g.E), ('no_recipe', 'arguments', 'arguments', 'arguments', 'arguments', 'arguments')):
            lua.execute('stock_calls={}')
            receipt = apply(lua, g, 1, [(0x90, hex_)])
            self.assertIn('craft:skipped:' + why, receipt)
            self.assertEqual(values(g.stock_calls), [])
        lua.execute('FAILED=nil')
        apply(lua, g, 1, [(0x90, '1f' + values(g.E)[0][2:])])
        self.assertEqual(g.FAILED, 'ui_inventory_op')               # a kind nobody sends

    def test_bundled_ammunition_needs_room_in_the_ship(self):
        lua, g = client()
        events = click(lua, g, 1, "CRAFT={'bundle',2};menu('PlayerInfoMenu').buttonInventoryCraft()")
        lua.execute('SHIP=77ULL;AMMO_ROOM=1;stock_calls={}')
        self.assertIn('craft:skipped:ammo_space', apply(lua, g, 1, events))
        self.assertEqual(values(g.stock_calls), [])
        lua.execute('AMMO_ROOM=nil')
        self.assertIn('craft:ran:bundle=2', apply(lua, g, 1, events))

    def test_a_scope_that_cannot_be_entered_or_left_stops_the_replay(self):
        lua, g = client()
        lua.execute("INV.p2={scrap=5,chip=2}")
        events = click(lua, g, 2, "CRAFT={'gadget',1};menu('PlayerInfoMenu').buttonInventoryCraft()")
        lua.execute('MPP_SCOPE=0;stock_calls={}')
        apply(lua, g, 2, events)
        self.assertEqual((g.FAILED, values(g.stock_calls)), ('inventory_scope', []))
        lua.execute('MPP_SCOPE=nil;MPP_LEAVE=0;FAILED=nil')
        apply(lua, g, 2, events)
        self.assertEqual(g.FAILED, 'inventory_leave')

    def test_slot_2_without_its_scope_is_refused_before_the_click_runs(self):
        lua, g = client()
        events = click(lua, g, 2, "CRAFT={'gadget',1};RESULT=menu('PlayerInfoMenu').buttonInventoryCraft()", mpp=False)
        self.assertEqual(events, [])
        self.assertIsNone(g.RESULT)
        self.assertEqual(values(g.stock_calls), [])
        self.assertTrue(any('needs_missions_per_player' in row for row in values(g.logs)))
        self.assertEqual(len(values(g.notices)), 1)

    def test_outside_a_local_phase_the_button_is_the_stock_one(self):
        lua, g = client()
        lua.execute("inv_session(1);S.frame(41);CRAFT={'gadget',1};menu('PlayerInfoMenu').buttonInventoryCraft()")
        self.assertEqual(values(g.pushed), [])
        self.assertEqual(values(g.stock_calls), ['remove:p1:scrap:2', 'remove:p1:chip:1', 'add:p1:gadget:1'])

    def test_only_the_listed_buttons_are_wrapped_once(self):
        lua, g = client()
        lua.execute("other=menu('OtherMenu').buttonInventoryCraft;inv_session(1);S.frame(41);first=menu('PlayerInfoMenu').buttonInventoryCraft;S.frame(42)")
        self.assertTrue(lua.eval("menu('OtherMenu').buttonInventoryCraft==other"))
        self.assertTrue(lua.eval("menu('PlayerInfoMenu').buttonInventoryCraft==first"))
        self.assertEqual(sum('UI_INVENTORY_SCOPES menu=' in row for row in values(g.logs)), 8)   # + the alert buttons' row


class TradeTests(unittest.TestCase):
    BUY = "TRADE={money=120,wares={'medkit',2,'scrap',-3}};menu('InventoryTraderMenu').buttonConfirm()"

    def test_a_trader_click_is_one_event_and_nothing_runs(self):
        lua, g = client()
        events = click(lua, g, 2, self.BUY)
        self.assertEqual([op for op, _ in events], [0x90])
        self.assertTrue(events[0][1].startswith('02'))
        self.assertEqual((values(g.stock_calls), values(g.marks)), ([], []))
        self.assertEqual(dict(g.MONEY), {'player': 1000, 'x4lan_player2': 50, 'station': 0})
        self.assertLessEqual(len(events[0][1])/2, 200)

    def test_coop_the_shared_wallet_pays_and_the_wares_are_the_slots(self):
        lua, g = client()
        events = click(lua, g, 2, self.BUY)
        for own in (1, 2):
            lua.execute("INV.p1={scrap=10};INV.p2={scrap=4};INV['300']={medkit=5};MONEY={player=1000,x4lan_player2=50,station=0};stock_calls={};marks={};entered={}")
            receipt = apply(lua, g, 2, events, own=own, trade=True)
            self.assertEqual(values(g.stock_calls), ['pay:player:120', 'take:p2:medkit:2', 'give:p2:scrap:3'])
            self.assertEqual(values(g.marks), ['300:$TradeDone:true@p2'])
            self.assertEqual(amounts(g, 'p2'), {'scrap': 1, 'medkit': 2})
            self.assertEqual(amounts(g, 'p1'), {'scrap': 10})
            self.assertEqual(amounts(g, '300'), {'medkit': 3, 'scrap': 3})
            self.assertEqual(dict(g.MONEY)['player'], 880)
            self.assertEqual(values(g.entered), [2, 2])             # the check, then the wares; the money between them
            self.assertIn('|UIINV_1:2:trade:ran:medkit=2,scrap=1', receipt)

    def test_factions_the_slots_own_account_pays(self):
        lua, g = client(factions=True)
        events = click(lua, g, 2, "TRADE={money=40,wares={'medkit',1}};menu('InventoryTraderMenu').buttonConfirm()", factions=True, trade=True)
        receipt = apply(lua, g, 2, events, factions=True, trade=True)
        self.assertEqual(values(g.stock_calls), ['pay:x4lan_player2:40', 'take:p2:medkit:1'])
        self.assertEqual((dict(g.MONEY)['x4lan_player2'], dict(g.MONEY)['player'], g.WALLET), (10, 1000, 'player'))
        self.assertIn('trade:ran:medkit=1', receipt)

    def test_selling_pays_the_player(self):
        lua, g = client()
        events = click(lua, g, 1, "TRADE={money=-30,wares={'scrap',-5}};menu('InventoryTraderMenu').buttonConfirm()")
        apply(lua, g, 1, events, trade=True)
        self.assertEqual(values(g.stock_calls), ['paid:player:30', 'give:p1:scrap:5'])
        self.assertEqual(dict(g.MONEY)['player'], 1030)

    def test_nothing_runs_when_the_wares_or_the_money_are_gone(self):
        lua, g = client()
        events = click(lua, g, 2, self.BUY)
        for change, why in (("INV['300'].medkit=1", 'trader_stock'), ("INV.p2.scrap=2", 'player_stock'), ("MONEY.player=100", 'money')):
            lua.execute("INV.p2={scrap=4};INV['300']={medkit=5};MONEY={player=1000,x4lan_player2=50,station=0};stock_calls={};marks={};" + change)
            receipt = apply(lua, g, 2, events, trade=True)
            self.assertIn('trade:skipped:' + why, receipt)
            self.assertEqual((values(g.stock_calls), values(g.marks)), ([], []))

    def test_what_is_not_shared_yet_is_refused_before_the_click_runs(self):
        lua, g = client()
        self.assertEqual(click(lua, g, 2, self.BUY, factions=True), [])        # factions mode without the trade family
        self.assertTrue(any('why=needs_trade_family' in row for row in values(g.logs)))
        self.assertEqual(values(g.stock_calls), [])
        self.assertEqual(len(click(lua, g, 1, self.BUY, factions=True)), 1)    # slot 1 is `player`: its wallet as it is

    def test_a_push_the_gate_refuses_is_a_refused_click(self):
        lua, g = client()
        lua.execute("PUSH_RESULT=0")
        self.assertEqual(len(click(lua, g, 1, self.BUY)), 1)                   # the mocked gate saw the push and refused it
        self.assertTrue(any('UI_INVENTORY_REFUSED' in row and 'why=native' in row for row in values(g.logs)))
        self.assertEqual(values(g.stock_calls), [])

    MANY = "TRADE={money=-70,wares={'w01',-1,'w02',-1,'w03',-1,'w04',-1,'w05',-1,'w06',-1,'w07',-1,'w08',-1,'w09',-1,'w10',-1,'w11',-1,'w12',-1}};menu('InventoryTraderMenu').buttonConfirm()"
    STOCK = "INV.p2={};for i=1,12 do INV.p2[string.format('w%02d',i)]=1 end;INV['300']={};MONEY={player=1000,x4lan_player2=50,station=500};stock_calls={};marks={}"

    def test_a_trade_of_many_wares_goes_as_parts_and_runs_whole(self):
        lua, g = client()
        lua.execute(self.STOCK)
        events = click(lua, g, 2, self.MANY)
        self.assertEqual([hex_[:2] for _, hex_ in events], ['09', '09', '02'])  # 5 + 2 wares ahead, 5 with the trade
        self.assertTrue(all(len(hex_)/2 <= g.X4LAN_UI_REPLAY_CORE.EVENT_FIT for _, hex_ in events))
        self.assertEqual(values(g.stock_calls), [])
        for own in (1, 2):
            lua.execute(self.STOCK)
            receipt = apply(lua, g, 2, events, own=own, trade=True)
            calls = values(g.stock_calls)
            self.assertEqual(calls[0], 'paid:player:70')
            self.assertEqual(sorted(calls[1:]), sorted('give:p2:w%02d:1' % i for i in range(1, 13)))
            self.assertEqual(amounts(g, 'p2'), {})
            self.assertIn('2:trade_part:ran:staged=5;2:trade_part:ran:staged=7;2:trade:ran:', receipt)
            self.assertIsNone(g.FAILED)

    def test_trader_corner_basket_fits_the_native_limit_with_real_ware_names(self):
        lua, g = client()
        wares = ['inv_securecontainer', 'inv_interfaceunit', 'engine_gen_spacesuit_01_mk2', 'inv_capacitor',
                 'inv_snailshells', 'inv_seminar_management_1', 'inv_rapidsandfilter', 'inv_seminar_piloting_1']
        want = dict(zip(wares, [2, 4, 1, 1, 1, 1, 1, 1]))
        stock = "INV['300']={%s};INV.p2={};MONEY.player=1000;stock_calls={};marks={}" % ','.join(f'{w}={n}' for w, n in want.items())
        lua.execute(stock)
        events = click(lua, g, 2, "TRADE={money=120,wares={%s}};menu('InventoryTraderMenu').buttonConfirm()"
                       % ','.join(f"'{w}',{n}" for w, n in want.items()))
        self.assertEqual(events[-1][1][:2], '02')
        self.assertTrue(all(len(hex_)/2 <= g.X4LAN_UI_REPLAY_CORE.EVENT_FIT for _, hex_ in events),
                        [len(hex_)//2 for _, hex_ in events])
        for own in (1, 2):
            lua.execute(stock)
            apply(lua, g, 2, events, own=own, trade=True)
            self.assertIsNone(g.FAILED)
            self.assertEqual(amounts(g, 'p2'), want)
            self.assertEqual(values(g.stock_calls), ['pay:player:120'] + [f'take:p2:{w}:{n}' for w, n in want.items()])
            self.assertEqual(dict(g.MONEY)['player'], 880)

    def test_largest_allowed_ware_names_are_split_even_in_the_staged_parts(self):
        lua, g = client()
        wares = ['w%063d' % i for i in range(60)]
        lua.execute("INV.p2={%s};INV['300']={}" % ','.join(w + '=1' for w in wares))
        events = click(lua, g, 2, "TRADE={money=-85,wares={%s}};menu('InventoryTraderMenu').buttonConfirm()"
                       % ','.join("'%s',-1" % w for w in wares))
        self.assertTrue(all(len(hex_)/2 <= g.X4LAN_UI_REPLAY_CORE.EVENT_FIT for _, hex_ in events))
        apply(lua, g, 2, events, trade=True)
        self.assertIsNone(g.FAILED)
        self.assertEqual(amounts(g, '300'), dict.fromkeys(wares, 1))
        self.assertEqual(dict(g.MONEY)['player'], 1085)

    def test_unencodable_trade_leaves_no_parts_waiting(self):
        lua, g = client()
        events = click(lua, g, 2, self.MANY.replace("'w12'", "string.rep('w',300)"))
        self.assertEqual(events, [])
        self.assertTrue(any('UI_INVENTORY_REFUSED' in row and 'why=string' in row for row in values(g.logs)))

    def test_abandoned_parts_do_not_break_the_next_single_event_trade(self):
        lua, g = client()
        part = click(lua, g, 2, self.MANY)[:1]
        lua.execute('pushed={}')
        one = click(lua, g, 2, self.BUY)
        apply(lua, g, 2, part + one, trade=True)
        self.assertIsNone(g.FAILED)
        self.assertEqual(amounts(g, 'p2'), {'medkit': 2, 'scrap': 1})

    def test_nothing_of_a_large_trade_runs_when_one_ware_is_gone(self):
        lua, g = client()
        lua.execute(self.STOCK)
        events = click(lua, g, 2, self.MANY)
        lua.execute(self.STOCK + ";INV.p2.w02=0")                              # one of the wares that went ahead
        receipt = apply(lua, g, 2, events, trade=True)
        self.assertIn('2:trade:skipped:player_stock', receipt)
        self.assertEqual((values(g.stock_calls), dict(g.MONEY)['player']), ([], 1000))

    def test_a_trade_without_all_its_parts_stops_the_replay(self):
        lua, g = client()
        lua.execute(self.STOCK)
        events = click(lua, g, 2, self.MANY)
        lua.execute(self.STOCK)
        apply(lua, g, 2, events[1:], trade=True)                               # a client that missed the first part
        self.assertEqual((g.FAILED, values(g.stock_calls)), ('inventory_trade_parts', []))
        # an unfinished click's parts do not leak into the next trade: its first part empties them
        lua.execute(self.STOCK + ";FAILED=nil")
        apply(lua, g, 2, events[:1] + events, trade=True)
        self.assertIsNone(g.FAILED)
        self.assertEqual(len(values(g.stock_calls)), 13)

    def test_too_many_wares_in_one_click_are_refused(self):
        lua, g = client()
        wares = ','.join("'w%03d',-1" % i for i in range(61))
        self.assertEqual(click(lua, g, 1, "TRADE={money=0,wares={%s}};menu('InventoryTraderMenu').buttonConfirm()" % wares), [])
        self.assertTrue(any('why=too_many_wares' in row for row in values(g.logs)))


class ReadTests(unittest.TestCase):
    """Client k's menus read slot k's own inventory (the presentation scope keeps slot 1's player entity)."""
    def test_slot_2s_menus_read_its_own_inventory_and_the_apply_reads_the_stock_function(self):
        lua, g = client()
        lua.execute("INV.p1={scrap=10,chip=1};INV.p2={scrap=4};inv_session(2);S.frame(41)")
        lua.execute("LOCAL=1;A=env.GetPlayerInventory().scrap.amount;B=env.HasAllResourcesToCraft(nil,'gadget',1);C1=env.HasAllResourcesToCraft(nil,'bundle',4);LOCAL=0")
        self.assertEqual((g.A, g.B, g.C1), (4, False, True))          # slot 1 could craft the gadget, slot 2 cannot: its own answer
        lua.execute("D=env.GetPlayerInventory().scrap.amount;E=env.HasAllResourcesToCraft(nil,'gadget',1)")
        self.assertEqual((g.D, g.E), (10, True))                      # not a person's UI (the probe, an apply): X4's own answer
        self.assertEqual(lua.eval('I.reads'), 3)

    def test_slot_1_keeps_the_stock_readers(self):
        lua, _ = client()
        lua.execute("inv_session(2);inv_session(1)")                  # a later session of the same Lua state as slot 1
        self.assertTrue(lua.eval('env.GetPlayerInventory==env.X4LAN_UI_INVENTORY_STOCK.GetPlayerInventory'))
        self.assertTrue(lua.eval('env.HasAllResourcesToCraft==env.X4LAN_UI_INVENTORY_STOCK.HasAllResourcesToCraft'))

    def test_a_read_x4_refuses_falls_back_to_its_own_answer(self):
        lua, g = client()
        lua.execute("inv_session(2);local real=env.X4LAN_UI_INVENTORY_STOCK.GetInventory;"
                    "env.X4LAN_UI_INVENTORY_STOCK.GetInventory=function() error('no such entity') end;"
                    "LOCAL=1;A=env.GetPlayerInventory().scrap.amount;B=env.HasAllResourcesToCraft(nil,'gadget',1);LOCAL=0;"
                    "env.X4LAN_UI_INVENTORY_STOCK.GetInventory=real")
        self.assertEqual((g.A, g.B, lua.eval('I.read_failures')), (10, True, 2))

    def test_without_the_slots_player_the_stock_answer_stands(self):
        lua, g = client()
        lua.execute("NO_PLAYER=true;inv_session(2);LOCAL=1;A=env.GetPlayerInventory().scrap.amount;LOCAL=0")
        self.assertEqual(g.A, 10)

    def test_the_craft_click_of_slot_2_is_judged_on_its_own_inventory(self):
        lua, g = client()
        lua.execute('''INV.p1={scrap=0};INV.p2={scrap=5,chip=2}
          menu('PlayerInfoMenu').buttonInventoryCraft=function()
            if env.HasAllResourcesToCraft(nil,CRAFT[1],CRAFT[2]) then
              for _,r in ipairs(RECIPES[CRAFT[1]]) do env.RemoveInventory(nil,r.ware,CRAFT[2]*r.amount) end
              env.AddInventory(nil,CRAFT[1],CRAFT[2],true)
            end end''')
        events = click(lua, g, 2, "CRAFT={'gadget',2};menu('PlayerInfoMenu').buttonInventoryCraft()")
        self.assertEqual(len(events), 1)                              # slot 1 has nothing; slot 2's own resources allow it
        self.assertIn('craft:ran:gadget=2', apply(lua, g, 2, events, own=1))


class DealTests(unittest.TestCase):
    """A station's ware reservation cancelled: the deal's ID is each client's own, the event names what both see."""
    def test_the_cancel_button_is_one_event_that_names_the_reservation(self):
        lua, g = client()
        events = click(lua, g, 2, "env.Helper.buttonCancelTrade(nil,500ULL,7002ULL)")
        self.assertEqual([(op, hex_[:2]) for op, hex_ in events], [(0x90, '0b')])
        self.assertEqual((values(g.cancelled), g.DIRTY), ([], '7002ULL'))          # nothing ran; the menu was answered true
        self.assertTrue(any('UI_INVENTORY_CAPTURED kind=cancel_deal what=cancel deal ore x40' in row for row in values(g.logs)))
        # every client finds the reservation under its own ID: the second ore row (ship 200), not the first (ship 100)
        for own, base in ((1, 7000), (2, 91000)):
            lua.execute(f"DEAL_BASE={base};cancelled={{}}")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertEqual(values(g.cancelled), ['500:2'])
            self.assertIn('|UIINV_1:2:cancel_deal:ran:ore x40', receipt)

    def test_the_station_configurations_own_button_too(self):
        lua, g = client()
        events = click(lua, g, 1, "menu('StationConfigurationMenu').buttonCancelTrade(7003ULL)")
        self.assertEqual(len(events), 1)
        apply(lua, g, 1, events)
        self.assertEqual(values(g.cancelled), ['500:3'])

    def test_a_reservation_that_is_gone_a_foreign_station_and_x4s_refusal(self):
        lua, g = client()
        events = click(lua, g, 1, "env.Helper.buttonCancelTrade(nil,500ULL,7002ULL)")
        lua.execute("SAVED=RESERVATIONS;RESERVATIONS={RESERVATIONS[1]}")
        self.assertIn('cancel_deal:skipped:deal_gone', apply(lua, g, 1, events))
        lua.execute("RESERVATIONS=SAVED;CANCEL_ANSWER=false")
        self.assertIn('cancel_deal:skipped:x4_refused:ore x40', apply(lua, g, 1, events))
        lua.execute("CANCEL_ANSWER=nil;cancelled={};pushed={};logs={}")
        self.assertEqual(click(lua, g, 1, "env.Helper.buttonCancelTrade(nil,500ULL,7999ULL)"), [])   # a deal this client does not list
        self.assertTrue(any('why=deal_gone' in row for row in values(g.logs)))
        lua.execute('''K=X4LAN_UI_REPLAY_CORE;ctx={ref=function(u) return gate.ui_replay_ref((tostring(u):gsub('ULL$',''))) end}
          E='0b'..assert(K.encode_call({300ULL,200ULL,'ore',40,true},5,ctx))''')
        self.assertIn('cancel_deal:skipped:not_owner', apply(lua, g, 1, [(0x90, g.E)]))
        self.assertEqual(values(g.cancelled), [])

    def test_a_supply_reservation_is_not_offered_and_factions_mode_allows_own_company_with_trade(self):
        lua, g = client()
        self.assertEqual(click(lua, g, 1, "env.Helper.buttonCancelTrade(nil,500ULL,7004ULL)"), [])   # the supply row
        lua2, g2 = client(factions=True)
        # without the trade family there is no faction scope: refused before the click runs
        self.assertEqual(click(lua2, g2, 2, "env.Helper.buttonCancelTrade(nil,500ULL,7002ULL)", factions=True), [])
        self.assertTrue(any('Helper.buttonCancelTrade why=needs_trade_family' in row for row in values(g2.logs)))
        # with the trade family, slot 2 cancels reservations on its own company's station (500) in its faction scope
        lua3, g3 = client(factions=True)
        events = click(lua3, g3, 2, "env.Helper.buttonCancelTrade(nil,500ULL,7002ULL)", factions=True, trade=True)
        self.assertEqual(len(events), 1)
        receipt = apply(lua3, g3, 2, events, factions=True, trade=True)
        self.assertIn('2:cancel_deal:ran:ore x40', receipt)
        self.assertEqual(values(g3.cancelled), ['500:2'])
        # another company's station (300) is skipped as not_owner
        lua3.execute('''K=X4LAN_UI_REPLAY_CORE;ctx={ref=function(u) return gate.ui_replay_ref((tostring(u):gsub('ULL$',''))) end}
          E='0b'..assert(K.encode_call({300ULL,200ULL,'ore',40,true},5,ctx))''')
        self.assertIn('cancel_deal:skipped:not_owner', apply(lua3, g3, 2, [(0x90, g3.E)], factions=True, trade=True))


class SliderTests(unittest.TestCase):
    """The trade menu's sliders: virtual cargo and ammunition calls answer at once on the client that asks."""
    def test_a_virtual_call_runs_here_with_the_guard_bypassed_and_answers(self):
        lua, g = client()
        lua.execute("GUARD=true;CARGO_ROOM=7;inv_session(2);LOCAL=1;"
                    "A=env.AddCargo(4302ULL,'ore',10,true);B=env.RemoveCargo(4302ULL,'ore',3,true);"
                    "C1=env.AddAmmo(4302ULL,'missile_macro',2,false,true);D=env.RemoveAmmo(4302ULL,'missile_macro',1,false,true);LOCAL=0")
        self.assertEqual((g.A, g.B, g.C1, g.D), (7, 3, 2, 1))
        self.assertEqual(values(g.cargo_calls), ['AddCargo:10:true:nil:bypass=1', 'RemoveCargo:3:true:nil:bypass=1',
                                                 'AddAmmo:2:false:true:bypass=1', 'RemoveAmmo:1:false:true:bypass=1'])
        self.assertEqual((g.BYPASS, values(g.pushed), lua.eval('I.virtual')), (0, [], 4))   # the bypass is closed again; no event

    def test_a_real_cargo_change_of_a_menu_stays_the_guards(self):
        lua, g = client()
        lua.execute("GUARD=true;inv_session(1);LOCAL=1;A=env.AddCargo(4301ULL,'ore',10);B=env.RemoveCargo(4301ULL,'ore',3,false);"
                    "C1=env.RemoveAmmo(4301ULL,'m',1,false,false);LOCAL=0")
        self.assertEqual((g.A, g.B, g.C1), (None, None, None))         # refused: nothing answered, as before
        self.assertTrue(all(call.endswith('bypass=nil') or call.endswith('bypass=0') for call in values(g.cargo_calls)))

    def test_the_craft_buttons_room_check_answers(self):
        lua, g = client()
        lua.execute("inv_session(1);LOCAL=1;A=env.AddAmmo(4301ULL,'missile_macro',3,true);LOCAL=0")
        self.assertEqual((g.A, values(g.cargo_calls)), (3, ['AddAmmo:3:true:nil:bypass=1']))

    def test_outside_a_persons_ui_nothing_changes(self):
        lua, g = client()
        lua.execute("inv_session(1);A=env.AddCargo(4301ULL,'ore',10,true)")
        self.assertEqual((g.A, lua.eval('I.virtual')), (10, 0))
        self.assertFalse(values(g.cargo_calls)[0].endswith('bypass=1'))

    def test_an_error_in_x4s_function_closes_the_bypass(self):
        lua, g = client()
        lua.execute("inv_session(1);env.X4LAN_UI_INVENTORY_STOCK.AddCargo=function() error('boom') end;LOCAL=1;OK=pcall(env.AddCargo,1,'ore',1,true);LOCAL=0")
        self.assertEqual((g.OK, g.BYPASS), (False, 0))


class LicenceTests(unittest.TestCase):
    """Row 334: at another player's wharf nothing is locked for want of a licence that no player's company gives."""
    ASKED = ("table.concat({tostring(env.HasLicence('player','generaluseship','x4lan_player2')),"
             "tostring(env.HasLicence('x4lan_player3','militaryship','player')),"
             "tostring(env.HasLicence('player','generaluseship','argon')),"
             "tostring(env.HasLicence('argon','generaluseship','player'))},' ')")

    def test_between_the_players_companies_it_counts_as_held(self):
        lua, _ = client(factions=True)
        lua.execute('inv_session(2,{factions=true})')
        self.assertEqual(lua.eval(self.ASKED), 'true true false false')

    def test_one_shared_company_asks_x4_alone(self):
        lua, _ = client()
        lua.execute('inv_session(2)')
        self.assertEqual(lua.eval(self.ASKED), 'false false false false')


class KnownTests(unittest.TestCase):
    """The encyclopedia: what one player has seen is an event once and known to all."""
    def test_a_new_entry_is_one_event_once_and_nothing_runs_here(self):
        lua, g = client()
        events = click(lua, g, 2, "env.AddKnownItem('wares','energycells');env.AddKnownItem('wares','energycells');env.AddKnownItem('shiptypes_s','ship_x_macro')")
        self.assertEqual([hex_[:2] for _, hex_ in events], ['0a', '0a'])
        self.assertEqual((values(g.known_items), values(g.notices)), ([], []))
        for own in (1, 2):
            lua.execute('known_items={}')
            receipt = apply(lua, g, 2, events, own=own)
            self.assertEqual(values(g.known_items), ['wares/energycells', 'shiptypes_s/ship_x_macro'])
            self.assertNotIn('UIINV_1', receipt)                     # no receipt row and no log row per entry
        self.assertFalse(any('UI_INVENTORY_APPLIED' in row for row in values(g.logs)))

    def test_outside_a_persons_ui_the_stock_function_runs(self):
        lua, g = client()
        lua.execute("inv_session(1);env.AddKnownItem('wares','ore')")
        self.assertEqual((values(g.known_items), values(g.pushed)), (['wares/ore'], []))

    def test_a_refused_push_is_quiet_and_tried_again(self):
        lua, g = client()
        lua.execute("PUSH_RESULT=0")
        click(lua, g, 1, "env.AddKnownItem('wares','ore')")
        self.assertEqual((values(g.notices), lua.eval('I.known')), ([], 0))
        lua.execute("PUSH_RESULT=1;pushed={};LOCAL=1;env.AddKnownItem('wares','ore');env.AddKnownItem('wares','ore');LOCAL=0")
        self.assertEqual((len(values(g.pushed)), lua.eval('I.known')), (1, 1))

    def test_odd_calls_and_a_slot_without_its_scope_send_nothing(self):
        lua, g = client()
        self.assertEqual(click(lua, g, 1, "env.AddKnownItem('wares');env.AddKnownItem(1,2);env.AddKnownItem('a','b','c')"), [])
        self.assertEqual(click(lua, g, 2, "env.AddKnownItem('wares','ore')", mpp=False), [])
        self.assertEqual(values(g.notices), [])
        lua.execute("E='0a'..assert(X4LAN_UI_REPLAY_CORE.encode_call({'wares',5},2,{}))")
        self.assertIn('known:skipped:arguments', apply(lua, g, 1, [(0x90, g.E)]))


class JoinTests(unittest.TestCase):
    """The gate's own player entities are in no save: their inventories ride the join package."""
    def test_the_savers_state_lists_slots_2_up_sorted_and_only_what_they_hold(self):
        lua, g = client()
        lua.execute("INV.p1={scrap=10};INV.p2={scrap=4,chip=2,gone=0};inv_session(1);T=I.join_state(2);INV.p2={};E=I.join_state(2)")
        self.assertEqual((g.T, g.E), ('2:chip*2,scrap*4', ''))
        self.assertEqual(values(g.stock_calls), [])                    # read only

    def test_the_joiner_gives_its_new_entities_what_the_session_holds(self):
        lua, g = client()
        lua.execute("INV.p2={};inv_session(3);I.join_restore('2:chip*2,scrap*4')")
        self.assertEqual(amounts(g, 'p2'), {'chip': 2, 'scrap': 4})
        self.assertEqual(sorted(values(g.stock_calls)), ['add:p2:chip:2', 'add:p2:scrap:4'])
        self.assertTrue(any('UI_INVENTORY_JOIN_GIVEN tick=0 slot=2 wares=2 given=2' in row for row in values(g.logs)))
        lua.execute("stock_calls={};I.join_give();S.frame(41)")         # once
        self.assertEqual(values(g.stock_calls), [])

    def test_a_player_entity_that_is_not_there_yet_gets_it_before_the_first_event(self):
        lua, g = client()
        lua.execute("INV.p2={scrap=5,chip=2}")
        events = click(lua, g, 2, "CRAFT={'gadget',1};menu('PlayerInfoMenu').buttonInventoryCraft()")
        lua.execute("INV.p2={};NO_PLAYER=true;stock_calls={};inv_session(3);I.join_restore('2:chip*2,scrap*5')")
        self.assertEqual(values(g.stock_calls), [])                    # the joiner has no entity of slot 2 yet
        lua.execute("NO_PLAYER=nil;DUE={[50]='2:144:%s'};RECEIPT=S.frame(50)" % events[0][1])
        self.assertEqual(values(g.stock_calls)[:2] if values(g.stock_calls)[0].startswith('add:p2:chip') else values(g.stock_calls)[:2][::-1],
                         ['add:p2:chip:2', 'add:p2:scrap:5'])
        self.assertIn('2:craft:ran:gadget=1', g.RECEIPT)                # the craft found the caught-up inventory
        self.assertEqual(amounts(g, 'p2'), {'scrap': 3, 'chip': 1, 'gadget': 1})

    def test_an_empty_state_and_what_the_entity_already_holds(self):
        lua, g = client()
        lua.execute("inv_session(3);I.join_restore('');INV.p2={scrap=1};I.join_restore('2:scrap*4')")
        self.assertEqual((amounts(g, 'p2'), values(g.stock_calls)), ({'scrap': 4}, ['add:p2:scrap:3']))

    def test_a_failing_catch_up_is_a_row_and_does_not_break_the_frame(self):
        lua, g = client()
        lua.execute("inv_session(3);env.X4LAN_UI_INVENTORY_STOCK.AddInventory=function() error('refused entity') end;"
                    "OK=pcall(I.join_restore,'2:chip*2');S.frame(41)")
        self.assertTrue(g.OK)
        self.assertTrue(any('UI_INVENTORY_JOIN_GIVEN' in row and 'error=' in row for row in values(g.logs)))

    def test_the_test_ops_show_the_state_and_run_the_catch_up_on_every_client(self):
        lua, g = client()
        lua.execute('''INV.p2={scrap=4};tools={gate=gate,C=C,env=env,own_slot=1}
          plan=X4LAN_UI_REPLAY_CORE.script({{5,'inv_join_state',2},{6,'inv_join_give','2:chip*2,scrap*6'},{7,'inv_join_state',2}},40,tools)
          inv_session(1,{script=plan});S.frame(45);S.frame(46);S.frame(47)''')
        rows = [row for row in values(g.logs) if 'UI_REPLAY_SCRIPT' in row]
        self.assertIn('state=2:scrap*4', rows[0])
        self.assertIn('state=2:chip*2,scrap*6', rows[2])
        self.assertEqual(values(g.pushed), [])
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.CANONICAL.inv_join_give and X4LAN_UI_REPLAY_CORE.CANONICAL.inv_join_state'))

    LIBRARY = """LIB={[2]={'module_b,module_a','research_x'},[3]={'',''}};given={};SCOPES=9
      gate.research_list=function(slot,what)
        local l=LIB[slot] or {'',''}
        local _,n=l[1]:gsub('[^,]+','')
        if what==1 then return l[1],n,'blueprints' end
        return l[2],n end
      function library_session(slot,extra)
        extra=extra or {};extra.factions=extra.factions~=false;extra.research_own=true
        inv_session(slot,extra)
        S.slot_library=function(tick,k,why,kit)
          if SCOPES<1 then SCOPES=SCOPES+1;return 'no_scope' end
          given[#given+1]=tick..':'..k..':'..why..':'..table.concat(kit.blueprints,'+')..':'..table.concat(kit.research,'+');return GIVEN or 'given' end
        S.slot_known=function(tick,k,why,research) given[#given+1]='known:'..k..':'..why..':'..table.concat(research,'+');return 'given' end
      end;"""

    def test_a_companys_library_rides_the_join_in_its_own_order(self):
        lua, g = client()
        lua.execute(self.LIBRARY + "library_session(1);T=I.library_state(3);LIB={};E=I.library_state(3);LIB={[2]={'','research_x'}};R=I.library_state(2)")
        self.assertEqual((g.T, g.E, g.R), ('2:module_b,module_a|research_x', '', '2:|research_x'))
        lua.execute("LIB={[2]={'module_a',''}};library_session(1,{factions=false});C1=I.library_state(3)")
        self.assertEqual(g.C1, '')                                     # coop: the one library is in the save

    def test_the_joiner_gives_the_library_once_to_who_was_there(self):
        lua, g = client()
        lua.execute(self.LIBRARY + "library_session(3);I.library_restore('2:module_b,module_a|research_x');S.frame(41);S.frame(42)")
        self.assertEqual(values(g.given), ['0:2:join:module_b+module_a:research_x', 'known:2:join:research_x'])
        lua.execute("given={};I.library_restore('');S.frame(43)")
        self.assertEqual(values(g.given), [])

    def test_the_stations_a_company_remembers_ride_the_join_beside_the_library(self):
        lua, g = client()
        lua.execute(self.LIBRARY + """
          gate.company_prices=function(slot,part,by) assert(by==1);if slot~=2 then return '',0 end
            return part==1 and 'd6024:40e8fac78f4aef16 b3825:40e8fac78f4aef16' or '7:bff0000000000000',101 end
          gate.company_remembers=function(slot,list) given[#given+1]='prices:'..slot..':'..list;return 3 end
          library_session(1);T=I.library_state(3)""")
        self.assertEqual(g.T, '2:module_b,module_a|research_x|d6024:40e8fac78f4aef16 b3825:40e8fac78f4aef16 7:bff0000000000000')
        lua.execute("given={};library_session(3);I.library_restore(T);S.frame(41)")
        self.assertEqual(values(g.given), ['0:2:join:module_b+module_a:research_x',
                                           'prices:2:d6024:40e8fac78f4aef16 b3825:40e8fac78f4aef16 7:bff0000000000000', 'known:2:join:research_x'])

    def test_a_library_waits_for_the_entity_and_for_the_scope(self):
        lua, g = client()
        lua.execute(self.LIBRARY + "library_session(3);NO_PLAYER=true;I.library_restore('2:module_a|')")
        self.assertEqual(values(g.given), [])
        lua.execute("NO_PLAYER=nil;SCOPES=0;S.frame(41)")               # the scope refuses this once
        self.assertEqual(values(g.given), [])
        lua.execute("S.frame(42);S.frame(43)")
        self.assertEqual(values(g.given), ['42:2:join:module_a:', 'known:2:join:'])
        lua.execute("given={};GIVEN='error:x';I.library_restore('2:module_a|');S.frame(44)")
        self.assertEqual(values(g.given), ['43:2:join:module_a:'])      # an error is not tried again

    def test_the_probe_registers_the_join_state(self):
        probe = (DEV/'native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn("X4LAN_JOIN_CORE.provide('inventory',function() return S.inventory.join_state(#cfg.native_gate_pilot_slots) end,", probe)
        self.assertIn("X4LAN_JOIN_CORE.provide('library',function() return S.inventory.library_state(#cfg.native_gate_pilot_slots) end,", probe)


class ExportTests(unittest.TestCase):
    """The stock buttons whose changes are FFI exports: the native half records them while the click's scope is open."""
    def test_a_trader_on_the_players_own_station_takes_the_price_from_the_account(self):
        lua, g = client()
        lua.execute('''menu('InventoryTraderMenu').buttonConfirm=function()
            C.AddPlayerMoney(-120*100)
            env.TransferInventoryToPlayer('medkit',2,300ULL);env.SetNPCBlackboard(300ULL,'$TradeDone',true) end''')
        events = click(lua, g, 2, "menu('InventoryTraderMenu').buttonConfirm()")
        self.assertEqual(([op for op, _ in events], values(g.exports), values(g.stock_calls)), ([0x90], [], []))
        apply(lua, g, 2, events, trade=True)
        self.assertEqual(values(g.exports), ['AddPlayerMoney:-12000@player'])
        self.assertEqual(values(g.stock_calls), ['take:p2:medkit:2'])
        self.assertEqual(dict(g.MONEY)['player'], 880)

    def test_blueprints_are_one_event_checked_and_run_whole(self):
        lua, g = client()
        events = click(lua, g, 2, "BUY={price=300,blueprints={'ship_a','module_b'}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()")
        self.assertEqual([(op, hex_[:2]) for op, hex_ in events], [(0x90, '04')])
        self.assertEqual((values(g.learned), values(g.stock_calls), dict(g.MONEY)['player']), ([], [], 1000))
        for own in (1, 2):
            lua.execute("learned={};stock_calls={};MONEY.player=1000;MONEY.station=0")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertEqual((values(g.learned), values(g.stock_calls)), (['ship_a', 'module_b'], ['pay:player:300']))
            self.assertIn('|UIINV_1:2:purchase:ran:blueprints=2 money=300', receipt)
            self.assertEqual(values(g.entered), [])                  # the player faction's library: no slot scope
        lua.execute("learned={};stock_calls={};MONEY.player=299")
        self.assertIn('purchase:skipped:money', apply(lua, g, 2, events))
        self.assertEqual((values(g.learned), values(g.stock_calls)), ([], []))

    def test_licences_and_the_own_station_price(self):
        lua, g = client()
        events = click(lua, g, 1, "BUY={price=50,own=true,licences={{'police','argon'},{'capitalship','argon'}}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()")
        self.assertEqual(len(events), 1)
        receipt = apply(lua, g, 1, events)
        self.assertEqual(values(g.licences), ['player:police:argon@player', 'player:capitalship:argon@player'])
        self.assertEqual((values(g.exports), dict(g.MONEY)['player']), (['AddPlayerMoney:-5000@player'], 950))
        self.assertIn('purchase:ran:licences=2 money=50', receipt)

    # Seven blueprints of real ware-name length in one Confirm: one event would be about 230 bytes (13 Dec: refused as
    # too_long, nothing bought); three fit one event as before.
    SEVEN = ['ship_arg_m_miner_solid_01_a', 'ship_arg_m_miner_liquid_01_a', 'ship_arg_m_trans_container_01_a',
             'engine_arg_m_travel_01_mk1', 'shield_arg_m_standard_02_mk1', 'weapon_gen_m_mining_01_mk2',
             'thruster_gen_m_allround_01_mk1']

    def buy(self, wares, price=700):
        return "BUY={price=%d,blueprints={%s}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()" % (
            price, ','.join("'%s'" % w for w in wares))

    def confirmation(self, slot, code, **options):
        # Each pilot's click was made on a client that did not yet know the result of the others.
        events = click(*client(factions=options.get('factions', False)), slot, code, slots=8, **options)
        self.assertTrue(events)
        return ';'.join(f'{slot}:{op}:{hex_}' for op, hex_ in events)

    def test_an_overlapping_blueprint_cart_is_refused_whole_and_a_different_purchase_still_runs(self):
        first = self.confirmation(1, self.buy([self.SEVEN[0]], 300))
        stale = self.confirmation(2, self.buy(self.SEVEN, 300))
        fresh = self.confirmation(8, self.buy([self.SEVEN[1]], 300))
        self.assertIn(';', stale)  # includes separate staged items before the final payment
        for delay in (0, 1, 30):
            for own in (1, 2, 8):
                with self.subTest(delay=delay, own=own):
                    lua, g = client()
                    due = f"[50]='{first};{stale}'" if not delay else f"[50]='{first}',[{50+delay}]='{stale}'"
                    lua.execute(f"inv_session({own},{{slots=8}});DUE={{{due},[81]='{fresh}'}};r=S.frame(50)")
                    if delay:
                        lua.execute(f"r=r..S.frame({50+delay})")
                    self.assertIn('2:purchase:skipped:known_blueprint', g.r)
                    self.assertEqual((values(g.learned), g.MONEY.player, g.MONEY.station), (self.SEVEN[:1], 700, 300))
                    self.assertEqual(values(g.SAID), [self.words(lua, 'known_blueprint')] if own == 2 else [])
                    self.assertEqual(values(g.notices), [])          # told once, by the one line of every refused order
                    lua.execute('S.frame(81)')
                    self.assertEqual((values(g.learned), g.MONEY.player, g.MONEY.station), (self.SEVEN[:2], 400, 600))

    def test_a_licence_is_unique_per_issuer_and_can_be_reacquired_after_loss(self):
        code = "BUY={price=300,own=true,licences={{'police','argon'}}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()"
        a = self.confirmation(1, code)
        b = self.confirmation(2, code)
        other = self.confirmation(2, code.replace('argon', 'teladi'))
        for late, due in ((2, f"[50]='{a};{b};{other}'"), (1, f"[50]='{b}',[51]='{a};{other}'")):
            with self.subTest(late=late):
                lua, g = client()
                lua.execute(f"inv_session({late});DUE={{{due},[52]='{a}'}};r=S.frame(50)..S.frame(51)")
                self.assertIn(f'{late}:purchase:skipped:known_licence', g.r)
                self.assertEqual(values(g.licences), ['player:police:argon@player', 'player:police:teladi@player'])
                self.assertEqual((g.MONEY.player, g.MONEY.station), (400, 0))
                self.assertEqual(values(g.SAID), [self.words(lua, 'known_licence')])
                lua.execute("table.remove(licences,1);r=S.frame(52)")
                self.assertIn('1:purchase:ran:licences=1 money=300', g.r)
                self.assertEqual(g.MONEY.player, 100)

    def test_duplicated_items_or_unavailable_ownership_never_partially_charge_a_cart(self):
        for code, setup, reason in [
                (self.buy(['ship_a', 'ship_a']), '', 'duplicate_item'),
                (self.buy(['ship_a']), 'C.GetNumBlueprints=function() return 1 end', 'library_unavailable'),
                ("BUY={price=10,licences={{'police','argon'},{'police','argon'}}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()",
                 '', 'duplicate_item'),
                ("BUY={price=10,licences={{'police','argon'}}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()",
                 'env.HasLicence=nil', 'library_unavailable')]:
            with self.subTest(code=code, reason=reason):
                lua, g = client()
                events = click(lua, g, 1, code)
                lua.execute(setup)
                self.assertIn('purchase:skipped:' + reason, apply(lua, g, 1, events))
                self.assertEqual((values(g.learned), values(g.licences), g.MONEY.player, g.MONEY.station), ([], [], 1000, 0))

    def test_incomplete_blueprint_rows_refuse_only_the_affected_purchase(self):
        clicks = [self.confirmation(k, self.buy([ware], cost)) for k, ware, cost in
                  ((1, 'ship_a', 300), (2, 'ship_b', 300), (8, 'ship_c', 200))]
        for partial in ('return n-1', 'return n', "out[0].ware='';return n", "error('read failed')"):
            with self.subTest(partial=partial):
                lua, g = client()
                lua.execute(f'''
                  inv_session(2,{{slots=8}})
                  local read=C.GetBlueprints
                  C.GetBlueprints=function(out,n)
                   C.GetBlueprints=read
                   {partial}
                  end
                  DUE={{[50]='{';'.join(clicks)}'}}
                  r=S.frame(50)
                ''')
                self.assertIn('2:purchase:skipped:library_unavailable', g.r)
                self.assertIn('8:purchase:ran:blueprints=1 money=200', g.r)
                self.assertEqual((values(g.learned), g.MONEY.player, g.MONEY.station), (['ship_a', 'ship_c'], 500, 500))
                self.assertEqual(values(g.SAID), [self.words(lua, 'library_unavailable')])

    def test_separate_companies_can_buy_the_same_rights(self):
        bp = self.buy(['ship_a'], 300)
        lic = "BUY={price=100,licences={{'police','argon'}}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()"
        own = dict(factions=True, trade=True, research_own=True)
        due = ';'.join(self.confirmation(slot, code, **own) for slot in (1, 2) for code in (bp, lic))
        lua, g = client(factions=True)
        lua.execute("MONEY.x4lan_player2=1000;inv_session(2,{factions=true,trade=true,research_own=true})")
        lua.execute(f"DUE={{[50]='{due}',[51]='{due}'}};S.frame(50);r=S.frame(51)")
        for slot in (1, 2):
            self.assertIn(f'{slot}:purchase:skipped:known_blueprint', g.r)
            self.assertIn(f'{slot}:purchase:skipped:known_licence', g.r)
        self.assertEqual((g.MONEY.player, g.MONEY.x4lan_player2, g.MONEY.station), (600, 600, 800))
        self.assertEqual((len(values(g.learned)), len(values(g.licences))), (2, 2))
        self.assertEqual(values(g.exports), ['LearnBlueprint:ship_a@player', 'LearnBlueprint:ship_a@x4lan_player2'])
        self.assertEqual(values(g.licences), ['player:police:argon@player', 'x4lan_player2:police:argon@x4lan_player2'])
        self.assertEqual(g.WALLET, 'player')

    def test_a_repeated_confirmation_and_an_existing_licence_are_checked_before_the_first_grant(self):
        buy = self.confirmation(1, self.buy(['ship_a'], 300))
        stale = self.confirmation(2, "BUY={price=100,licences={{'capitalship','argon'},{'police','argon'}}};"
                                     "menu('BlueprintOrLicenceTraderMenu').buttonConfirm()")
        lua, g = client()
        lua.execute("env.AddLicence('player','police','argon');inv_session(2)")
        lua.execute(f"DUE={{[50]='{buy};{buy};{stale}'}};r=S.frame(50)")
        self.assertIn('1:purchase:skipped:known_blueprint', g.r)
        self.assertIn('2:purchase:skipped:known_licence', g.r)
        self.assertEqual((values(g.learned), values(g.stock_calls)), (['ship_a'], ['pay:player:300']))
        self.assertEqual(values(g.licences), ['player:police:argon@player'])
        self.assertEqual(values(g.SAID), [self.words(lua, 'known_licence')])
        self.assertEqual((g.MONEY.player, g.MONEY.station), (700, 300))

    def words(self, lua, why):
        return 'order_refused/' + lua.eval(f"X4LAN_UI_REPLAY_CORE.skipped_words(0x90,'purchase {why}')")

    def test_apart_the_pcs_charge_alike_whatever_each_knows(self):
        """Dynamic Sector Loading, the players far from each other: one PC has heard of a licence or a blueprint, the other not
        yet. What a purchase does there must not hang on it, or the money parts; a click with a double is refused on both."""
        bp = self.confirmation(2, self.buy(['ship_a'], 300))
        lic = self.confirmation(1, "BUY={price=100,licences={{'police','argon'}}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()")
        double = self.confirmation(2, self.buy(['ship_b', 'ship_b'], 50))
        for apart, money in (('true', [600, 600]), ('nil', [600, 1000])):
            seen = []
            for knows in ('', "C.LearnBlueprint('ship_a');env.AddLicence('player','police','argon');"):
                lua, g = client()
                lua.execute(f"inv_session(1,{{apart={apart}}});{knows}DUE={{[50]='{bp};{lic};{double}'}};r=S.frame(50)")
                self.assertIn('2:purchase:skipped:duplicate_item', g.r)
                seen.append(g.MONEY.player)
            self.assertEqual(seen, money)

    def test_three_blueprints_stay_one_event(self):
        lua, g = client()
        events = click(lua, g, 2, self.buy(self.SEVEN[:3]))
        self.assertEqual([(op, hex_[:2]) for op, hex_ in events], [(0x90, '04')])
        self.assertLessEqual(len(events[0][1])/2, g.X4LAN_UI_REPLAY_CORE.EVENT_FIT)
        self.assertIn('purchase:ran:blueprints=3 money=700', apply(lua, g, 2, events))
        self.assertEqual(values(g.learned), self.SEVEN[:3])

    def test_many_blueprints_go_as_parts_and_run_whole(self):
        lua, g = client()
        events = click(lua, g, 2, self.buy(self.SEVEN))
        self.assertGreater(len(events), 1)
        self.assertTrue(all(op == 0x90 and hex_[:2] == '04' for op, hex_ in events))
        self.assertTrue(all(len(hex_)/2 <= g.X4LAN_UI_REPLAY_CORE.EVENT_FIT for _, hex_ in events),
                        [len(hex_)//2 for _, hex_ in events])
        self.assertEqual((values(g.learned), values(g.stock_calls), dict(g.MONEY)['player']), ([], [], 1000))
        self.assertFalse(any('UI_INVENTORY_REFUSED' in row for row in values(g.logs)))
        for own in (1, 2):
            lua.execute("learned={};stock_calls={};MONEY.player=1000;MONEY.station=0")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertEqual((values(g.learned), values(g.stock_calls)), (self.SEVEN, ['pay:player:700']))
            self.assertIn('purchase:ran:blueprints=7 money=700', receipt)
            self.assertIsNone(g.FAILED)

    def test_nothing_of_many_blueprints_runs_without_the_money(self):
        lua, g = client()
        events = click(lua, g, 2, self.buy(self.SEVEN))
        lua.execute("learned={};stock_calls={};MONEY.player=699")
        self.assertIn('purchase:skipped:money', apply(lua, g, 2, events))
        self.assertEqual((values(g.learned), values(g.stock_calls), g.FAILED), ([], [], None))

    def test_many_blueprints_without_all_their_parts_stop_the_replay(self):
        lua, g = client()
        events = click(lua, g, 2, self.buy(self.SEVEN))
        apply(lua, g, 2, events[1:])                                     # a client that missed the first part
        self.assertEqual((g.FAILED, values(g.learned), values(g.stock_calls)), ('inventory_purchase_parts', [], []))

    def test_abandoned_purchase_parts_do_not_leak_into_the_next_purchase(self):
        lua, g = client()
        part = click(lua, g, 2, self.buy(self.SEVEN))[:1]
        lua.execute('pushed={}')
        one = click(lua, g, 2, self.buy(['ship_a'], 300))
        self.assertIn('purchase:ran:blueprints=1 money=300', apply(lua, g, 2, part + one))
        self.assertEqual((values(g.learned), g.FAILED), (['ship_a'], None))

    def test_many_licences_keep_their_pairs(self):
        lua, g = client()
        factions = ['argon', 'antigone', 'hatikvah', 'teladi', 'ministry', 'paranid', 'holyorder', 'split']
        pairs = [(kind, f) for f in factions for kind in ('capitalship', 'police')]
        code = "BUY={price=50,licences={%s}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()" % ','.join(
            "{'%s','%s'}" % pair for pair in pairs)
        events = click(lua, g, 1, code)
        self.assertGreater(len(events), 1)
        self.assertTrue(all(len(hex_)/2 <= g.X4LAN_UI_REPLAY_CORE.EVENT_FIT for _, hex_ in events))
        self.assertIn('purchase:ran:licences=16 money=50', apply(lua, g, 1, events))
        self.assertEqual(values(g.licences), ['player:%s:%s@player' % pair for pair in pairs])

    def test_too_many_blueprints_in_one_click_are_refused(self):
        lua, g = client()
        self.assertEqual(click(lua, g, 1, self.buy(['b%03d' % i for i in range(241)])), [])
        self.assertTrue(any('why=too_many' in row for row in values(g.logs)))

    def test_a_click_without_the_money_is_no_event(self):
        lua, g = client()
        self.assertEqual(click(lua, g, 1, "BUY={price=5000,blueprints={'ship_a'}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()"), [])

    def test_research_and_terraforming_are_the_recorded_export(self):
        lua, g = client()
        cases = (("menu('ResearchMenu').buttonStartResearch('research_x')", '05', 'StartResearch:research_x:500@player', 'research:ran:research_x'),
                 ("menu('ResearchMenu').buttonCancelResearch('research_x')", '06', 'ClearProductionItems:500@player', 'research_cancel:ran:cancelled'),
                 ("menu('TerraformingMenu').buttonStartProject('project_y')", '07', 'StartTerraformingProject:600:project_y@player', 'terraform:ran:project_y'),
                 ("menu('TerraformingMenu').buttonAbortProject()", '08', 'AbortActiveTerraformingProject:600@player', 'terraform_abort:ran:aborted'))
        for code, kind, call, row in cases:
            lua.execute('pushed={};exports={}')
            events = click(lua, g, 2, code)
            self.assertEqual(([(op, hex_[:2]) for op, hex_ in events], values(g.exports)), ([(0x90, kind)], []), code)
            receipt = apply(lua, g, 2, events)
            self.assertEqual(values(g.exports), [call])
            self.assertIn('|UIINV_1:2:' + row, receipt)

    def test_the_checks_at_the_apply(self):
        lua, g = client()
        events = click(lua, g, 1, "menu('TerraformingMenu').buttonStartProject('project_y')")
        lua.execute('CAN_START=false;exports={}')
        self.assertIn('terraform:skipped:cannot_start', apply(lua, g, 1, events))
        lua.execute('pushed={};CAN_START=nil')
        events = click(lua, g, 1, "menu('TerraformingMenu').buttonAbortProject()")
        lua.execute('CAN_ABORT=false')
        self.assertIn('terraform_abort:skipped:cannot_abort', apply(lua, g, 1, events))
        # a research module that is not the player's
        lua.execute('''pushed={};K=X4LAN_UI_REPLAY_CORE
          ctx={ref=function(u) return gate.ui_replay_ref((tostring(u):gsub('ULL$',''))) end}
          E='05'..assert(K.encode_call({'research_x',300ULL},2,ctx))''')
        self.assertIn('research:skipped:not_owner', apply(lua, g, 1, [(0x90, g.E)]))
        self.assertEqual(values(g.exports), [])

    def test_factions_mode_keeps_them_for_slot_1(self):
        lua, g = client(factions=True)
        self.assertEqual(click(lua, g, 2, "menu('ResearchMenu').buttonStartResearch('research_x')", factions=True, trade=True), [])
        self.assertTrue(any('ResearchMenu.buttonStartResearch why=factions' in row for row in values(g.logs)))
        events = click(lua, g, 1, "menu('ResearchMenu').buttonStartResearch('research_x')", factions=True, trade=True)
        self.assertEqual(len(events), 1)
        self.assertIn('research:skipped:factions', apply(lua, g, 2, events, factions=True, trade=True))   # sent as slot 2's anyway
        self.assertIn('research:ran:research_x', apply(lua, g, 1, events, factions=True, trade=True))

    def test_only_successfully_replayed_research_marks_the_acting_slot(self):
        own = dict(factions=True, trade=True, research_own=True)
        lua, g = client(factions=True)
        lua.execute("actors={};gate.mpp_actor=function(k,kind) actors[#actors+1]=k..':'..kind end")
        for button in ('buttonStartResearch', 'buttonCancelResearch'):
            events = click(lua, g, 2, "menu('ResearchMenu')." + button + "('research_x')", **own)[-1:]
            self.assertIn(':skipped:factions', apply(lua, g, 2, events, factions=True, trade=True))
            self.assertIn(':ran:', apply(lua, g, 2, events, **own))
        self.assertEqual(values(g.actors), ['2:research', '2:research_cancel'])

    def test_a_faction_of_its_own_researches_for_itself_when_research_belongs_to_a_faction(self):
        """native_gate_research_per_faction (research_own): slot 2, with its own faction, starts and cancels research at
        its faction's module in its faction scope; the other player-faction kinds stay slot 1's."""
        own = dict(factions=True, trade=True, research_own=True)
        lua, g = client(factions=True)
        events = click(lua, g, 2, "menu('ResearchMenu').buttonStartResearch('research_x')", **own)
        self.assertEqual(len(events), 1)
        self.assertEqual(values(g.exports), [])                                   # the click itself ran nothing
        self.assertIn('research:ran:research_x', apply(lua, g, 2, events, **own))
        self.assertEqual(values(g.exports), ['StartResearch:research_x:500@x4lan_player2'])   # in slot 2's faction scope
        cancel = click(lua, g, 2, "menu('ResearchMenu').buttonCancelResearch('research_x')", **own)
        self.assertIn('research_cancel:ran:cancelled', apply(lua, g, 2, cancel, **own))
        # terraforming runs in the slot's own faction scope when the trade family is armed (refused without trade)
        lua, g = client(factions=True)
        tf_events = click(lua, g, 2, "menu('TerraformingMenu').buttonStartProject('p')", factions=True, trade=True)
        self.assertEqual(len(tf_events), 1)
        self.assertIn('terraform:ran:p', apply(lua, g, 2, tf_events, factions=True, trade=True))
        self.assertEqual(values(g.exports), ['StartTerraformingProject:600:p@x4lan_player2'])
        lua.execute('pushed={};exports={}')
        abort_events = click(lua, g, 2, "menu('TerraformingMenu').buttonAbortProject()", factions=True, trade=True)
        self.assertEqual(len(abort_events), 1)
        self.assertIn('terraform_abort:ran:aborted', apply(lua, g, 2, abort_events, factions=True, trade=True))
        self.assertEqual(values(g.exports), ['AbortActiveTerraformingProject:600@x4lan_player2'])
        lua, g = client(factions=True)
        self.assertEqual(click(lua, g, 2, "menu('TerraformingMenu').buttonStartProject('p')", factions=True), [])
        self.assertTrue(any('why=needs_trade_family' in row for row in values(g.logs)))
        self.assertIn('terraform:skipped:factions', apply(lua, g, 2, tf_events, factions=True))
        # without the trade family there is no faction scope: refused before the click runs, skipped by an apply
        lua, g = client(factions=True)
        self.assertEqual(click(lua, g, 2, "menu('ResearchMenu').buttonStartResearch('research_x')", factions=True, research_own=True), [])
        self.assertTrue(any('why=needs_trade_family' in row for row in values(g.logs)))
        self.assertIn('research:skipped:factions', apply(lua, g, 2, events, factions=True, research_own=True))

    def test_an_own_company_buys_blueprints_and_licences_for_itself(self):
        """Own companies (factions mode, a library per faction): slot 2's blueprint and licence trader's Confirm runs in its
        faction scope (its library, its account) and the licences go to its own faction, not to the player faction."""
        own = dict(factions=True, trade=True, research_own=True)
        lua, g = client(factions=True)
        events = click(lua, g, 2, "BUY={price=300,blueprints={'ship_a'}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()", **own)
        self.assertEqual(len(events), 1)
        self.assertIn('purchase:skipped:money', apply(lua, g, 2, events, **own))   # its own account holds 50, not 300
        lua.execute("MONEY.x4lan_player2=1000")
        self.assertIn('purchase:ran:blueprints=1 money=300', apply(lua, g, 2, events, **own))
        self.assertEqual(values(g.learned), ['ship_a'])
        self.assertEqual((dict(g.MONEY)['player'], dict(g.MONEY)['x4lan_player2']), (1000, 700))   # paid from its own account
        events = click(lua, g, 2, "BUY={price=50,licences={{'police','argon'}}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()", **own)
        self.assertIn('purchase:ran:licences=1 money=50', apply(lua, g, 2, events, **own))
        self.assertEqual(values(g.licences), ['x4lan_player2:police:argon@x4lan_player2'])
        # without a library per faction the trader stays slot 1's in factions mode
        lua, g = client(factions=True)
        self.assertEqual(click(lua, g, 2, "BUY={price=300,blueprints={'ship_a'}};menu('BlueprintOrLicenceTraderMenu').buttonConfirm()",
                               factions=True, trade=True), [])

    def test_the_research_lists_join_the_receipt_once_the_gate_has_a_part(self):
        lua, g = client(factions=True)
        lua.execute("inv_session(1,{factions=true,trade=true,research_own=true});RECEIPT=S.frame(50)")
        self.assertNotIn('RSCH_1', g.RECEIPT)                                     # a gate without a part: nothing
        lua.execute("gate.research_receipt=function() return 'RSCH_1:1=2.aa;2=1.bb' end;RECEIPT=S.frame(51)")
        self.assertIn('|RSCH_1:1=2.aa;2=1.bb', g.RECEIPT)
        lua.execute("inv_session(1,{factions=true,trade=true});RECEIPT=S.frame(52)")
        self.assertNotIn('RSCH_1', g.RECEIPT)                                     # the feature off: never asked

    def test_the_scripts_hq_names_the_own_factions_first_research_module(self):
        lua, g = client(factions=True)
        lua.execute('''
          C.GetNumHQs=function(f) return ffi.string(f)=='x4lan_player2' and 1 or 0 end
          C.GetHQs=function(buf,n,f) buf[0]=900ULL;return 1 end
          C.GetNumResearchModules=function(hq) return tonumber(hq)==900 and MODULES or 0 end
          C.GetResearchModules=function(buf,n,hq) buf[0]=901ULL;return 1 end
          local tools={ffi=ffi,C=C}
          MODULES=1;FOUND=tostring(X4LAN_UI_INVENTORY_CORE.hq_research_module(tools,'x4lan_player2'))
          local m,why=X4LAN_UI_INVENTORY_CORE.hq_research_module(tools,'player');NO_HQ=tostring(m)..':'..tostring(why)
          MODULES=0;m,why=X4LAN_UI_INVENTORY_CORE.hq_research_module(tools,'x4lan_player2');NO_MODULE=tostring(m)..':'..tostring(why)
          inv_session(2,{factions=true,trade=true});OWN2=I.own_faction()
          inv_session(1,{factions=true,trade=true});OWN1=I.own_faction()''')
        self.assertEqual((g.FOUND, g.NO_HQ, g.NO_MODULE), ('901ULL', 'nil:no_headquarters', 'nil:no_research_module'))
        self.assertEqual((g.OWN2, g.OWN1), ('x4lan_player2', 'player'))

    def test_the_research_menu_of_a_faction_of_its_own_lists_its_own_headquarters(self):
        """The stock menu asks Helper.ffiVLA(list, type, C.GetNumHQs, C.GetHQs, "player"): client 2, with its own faction and
        research per faction, gets its own faction's, asked inside its faction view; other lists and other clients as stock."""
        setup = '''
          VIEWS=0;gate.ui_faction_view=function(on) if on==1 then VIEWS=VIEWS+1;return 1 end;return 1 end
          C.GetNumHQs=function(f) return 1 end;C.GetHQs=function() return 1 end;C.GetNumOther=function() return 1 end
          ASKED={}
          env.Helper.ffiVLA=function(result,t,sizefn,listfn,...) ASKED[#ASKED+1]=tostring(select(select('#',...),...))..'/'..VIEWS end
        '''
        lua, g = client(factions=True)
        lua.execute(setup + """inv_session(2,{factions=true,trade=true,research_own=true});S.frame(41);LOCAL=1
          env.Helper.ffiVLA({},'UniverseID',C.GetNumHQs,C.GetHQs,'player')
          env.Helper.ffiVLA({},'UniverseID',C.GetNumOther,C.GetHQs,'player')
          env.Helper.ffiVLA({},'UniverseID',C.GetNumHQs,C.GetHQs,'argon')
          LOCAL=0;env.Helper.ffiVLA({},'UniverseID',C.GetNumHQs,C.GetHQs,'player')""")
        self.assertEqual(values(g.ASKED), ['x4lan_player2/1', 'player/1', 'argon/1', 'player/1'])   # only the first: own faction, in the view
        for options in ('{factions=true,trade=true}', '{trade=true,research_own=true}'):   # the feature off; coop
            lua, g = client(factions='factions' in options)
            lua.execute(setup + f"inv_session(2,{options});S.frame(41);LOCAL=1;env.Helper.ffiVLA({{}},'UniverseID',C.GetNumHQs,C.GetHQs,'player')")
            self.assertEqual(values(g.ASKED), ['player/0'])
        lua, g = client(factions=True)                                                     # slot 1 is the player faction
        lua.execute(setup + "inv_session(1,{factions=true,trade=true,research_own=true});S.frame(41);LOCAL=1;env.Helper.ffiVLA({},'UniverseID',C.GetNumHQs,C.GetHQs,'player')")
        self.assertEqual(values(g.ASKED), ['player/0'])

    def test_the_list_of_headquarters_is_known_without_a_compare_of_c_functions(self):
        """X4's LuaJIT ends X4 when two C functions are compared by == at the moment its table of C types is full (each gets a
        pointer type of its own in the compare). So the list's question is told by its words: real C functions leave no new type."""
        lua, g = client(factions=True)
        lua.execute('''
          ffi.cdef[[size_t strlen(const char* s);int toupper(int c);]]
          gate.ui_faction_view=function() return 1 end
          C.GetHQs=function() return 1 end
          ASKED={}
          env.Helper.ffiVLA=function(result,t,sizefn,listfn,...) ASKED[#ASKED+1]=(select(select('#',...),...)) end
          inv_session(2,{factions=true,trade=true,research_own=true});S.frame(41);LOCAL=1
          C.GetNumHQs=function() return 1 end
          env.Helper.ffiVLA({},'UniverseID',C.GetNumHQs,C.GetHQs,'player')   -- everything else of the way is warm
          C.GetNumHQs=ffi.C.strlen
          local function top() return tonumber(ffi.typeof('struct {}')) end
          local before=top()
          env.Helper.ffiVLA({},'UniverseID',ffi.C.toupper,C.GetHQs,'player')
          env.Helper.ffiVLA({},'UniverseID',ffi.C.strlen,C.GetHQs,'player')
          NEW=top()-before-1''')
        self.assertEqual(values(g.ASKED), ['x4lan_player2', 'player', 'x4lan_player2'])
        self.assertEqual(g.NEW, 0)

    def test_the_own_station_is_first_on_the_page_of_one_company(self):
        """Three headquarters of one company: each client's menu gets the company's list with its own player's station first (the
        menu starts a research in the first free room); one station, or none known as the player's: X4's order."""
        setup = '''
          C.GetNumHQs=function(f) return 3 end;C.GetHQs=function() return 3 end;C.GetNumOther=function() return 3 end
          STATIONS={['1']=400ULL,['2']=500ULL,['3']=600ULL}
          gate.ui_inventory_player=function(slot) return tostring(slot) end
          env.ConvertStringToLuaID=function(text) return 'lua:'..text end
          env.GetNPCBlackboard=function(player,name) return name=='$X4LAN_HQ' and STATIONS[player:sub(5)] or nil end
          env.ConvertIDTo64Bit=function(id) return id end
          env.Helper.ffiVLA=function(result,t,sizefn,listfn,...) for i,v in ipairs(LIST) do result[i]=v end return #LIST end
          function page(sizefn) local r={};env.Helper.ffiVLA(r,'UniverseID',sizefn or C.GetNumHQs,C.GetHQs,'player')
            local out={};for i,v in ipairs(r) do out[i]=(tostring(v):gsub('ULL$','')) end return table.concat(out,',') end
        '''
        for slot, order in ((1, '400,500,600'), (2, '500,400,600'), (3, '600,400,500'), (4, '400,500,600')):
            lua, g = client()
            lua.execute(setup + f'LIST={{400ULL,500ULL,600ULL}};inv_session({slot},{{}});S.frame(41);LOCAL=1;FIRST=page();OTHER=page(C.GetNumOther)')
            self.assertEqual((g.FIRST, g.OTHER), (order, '400,500,600'))
            lua.execute('LIST={400ULL};FIRST=page()')
            self.assertEqual(g.FIRST, '400')

    RESEARCH_MENU = r'''
      NOW=100;env.getElapsedTime=function() return NOW end
      MODULE_STATE={}
      env.GetProductionModuleData=function(id) return {state=MODULE_STATE[(tostring(id):gsub('U?LL$',''))] or 'empty'} end
      updates=0
      local m=menu('ResearchMenu')
      m.onUpdate=function() updates=updates+1 end
      m.frame={};m.researchmodules={500ULL}
      m.expandedNode={customdata={data={techdata={tech='research_seen'}}}}
    '''

    def research_menu(self, slot, **extra):
        lua, g = client(factions=extra.get('factions', False))
        lua.execute(self.RESEARCH_MENU)
        options = ','.join(f'{k}={str(v).lower()}' for k, v in extra.items())
        lua.execute(f'inv_session({slot},{{{options}}});S.frame(41)')
        return lua, g

    def test_the_research_menu_waits_for_its_own_click_and_redraws_at_the_apply(self):
        """The owner's "research complete" flash (two-PC game of 10 Dec): the stock Start marks the module, X4's
        StartResearch runs only at the apply a few steps later, and the menu's onUpdate meanwhile read the module as
        "empty", which it takes for a research that has ended. The wrapped onUpdate waits while this client's own click
        is on its way and the apply asks the menu for its redraw from the world. Players 1, 3 and 8 alike."""
        for slot in (1, 3, 8):
            lua, g = self.research_menu(slot)
            lua.execute("LOCAL=1;menu('ResearchMenu').buttonStartResearch('research_x');LOCAL=0")
            events = [(int(e[1]), e[2]) for e in values(g.pushed)]
            self.assertEqual([(op, hex_[:2]) for op, hex_ in events], [(0x90, '05')], slot)
            lua.execute("NOW=100.1;menu('ResearchMenu').onUpdate();NOW=100.4;menu('ResearchMenu').onUpdate()")
            self.assertEqual((g.updates, lua.eval("menu('ResearchMenu').refresh")), (0, None), slot)   # held: nothing redrawn from the old state
            due = ';'.join(f'{slot}:{op}:{hex_}' for op, hex_ in events)
            lua.execute(f"NOW=100.5;DUE={{[50]='{due}'}};RECEIPT=S.frame(50)")
            self.assertIn(f'|UIINV_1:{slot}:research:ran:research_x', g.RECEIPT)
            self.assertEqual(values(g.exports), ['StartResearch:research_x:500@player'])
            self.assertEqual(lua.eval("menu('ResearchMenu').refresh"), 100.5)                # the stock redraw, from the world
            self.assertEqual(lua.eval("menu('ResearchMenu').restoreNodeTech"), 'research_seen')
            lua.execute("NOW=100.6;menu('ResearchMenu').onUpdate()")
            self.assertEqual((g.updates, lua.eval('I.research_held')), (1, 0), slot)

    def test_a_cancel_waits_the_same_and_a_lost_apply_ends_the_wait_after_five_seconds(self):
        lua, g = self.research_menu(2)
        lua.execute("LOCAL=1;menu('ResearchMenu').buttonCancelResearch('research_x');LOCAL=0")
        self.assertEqual([e[2][:2] for e in values(g.pushed)], ['06'])
        lua.execute("NOW=104.9;menu('ResearchMenu').onUpdate()")
        self.assertEqual(g.updates, 0)
        lua.execute("NOW=105.0;menu('ResearchMenu').onUpdate()")          # K.RESEARCH_HOLD: the menu goes on by itself
        self.assertEqual((g.updates, lua.eval("menu('ResearchMenu').refresh")), (1, 105.0))
        self.assertTrue(any(row.startswith('UI_INVENTORY_RESEARCH_HOLD ') and 'released=cap held=1' in row for row in values(g.logs)))

    def test_a_click_that_sends_nothing_does_not_hold_the_menu(self):
        lua, g = self.research_menu(2, factions=True, trade=True)          # factions mode without research per faction: refused
        lua.execute("LOCAL=1;menu('ResearchMenu').buttonStartResearch('research_x');LOCAL=0;NOW=100.1;menu('ResearchMenu').onUpdate()")
        self.assertEqual((values(g.pushed), g.updates), ([], 1))

    def test_another_players_apply_does_not_end_this_clients_wait(self):
        lua, g = client()
        lua.execute(self.RESEARCH_MENU)
        other = click(lua, g, 8, "menu('ResearchMenu').buttonStartResearch('research_z')")   # player 8's click, on its client
        lua.execute('pushed={};MODULE_STATE={}')
        lua.execute("inv_session(1,{});S.frame(41);LOCAL=1;menu('ResearchMenu').buttonStartResearch('research_x');LOCAL=0")
        mine = [(int(e[1]), e[2]) for e in values(g.pushed)]
        lua.execute("C.StartResearch=function(ware,module) exports[#exports+1]='StartResearch:'..ware end")
        lua.execute(f"NOW=100.2;DUE={{[50]='8:{other[0][0]}:{other[0][1]}'}};S.frame(50);menu('ResearchMenu').onUpdate()")
        self.assertEqual((g.updates, lua.eval('I.research_held')), (0, 1))     # player 8's research ran; ours is still on its way
        lua.execute(f"NOW=100.3;DUE={{[51]='1:{mine[0][0]}:{mine[0][1]}'}};S.frame(51);menu('ResearchMenu').onUpdate()")
        self.assertEqual((g.updates, lua.eval('I.research_held')), (1, 0))
        self.assertEqual(values(g.exports), ['StartResearch:research_z', 'StartResearch:research_x'])

    def test_every_open_research_menu_is_redrawn_when_any_player_starts_research(self):
        """Player 2 (or 3, or 8) starts a research at the shared headquarters: player 1's open menu is drawn again at that
        apply (its free module is taken, the research runs), not at its next reopen; a closed menu is left alone."""
        for slot in (2, 3, 8):
            lua, g = client()
            lua.execute(self.RESEARCH_MENU)
            events = click(lua, g, slot, "menu('ResearchMenu').buttonStartResearch('research_x')")
            lua.execute("menu('ResearchMenu').refresh=nil;menu('ResearchMenu').restoreNodeTech=nil;NOW=200")
            receipt = apply(lua, g, slot, events, own=1)
            self.assertIn(f'{slot}:research:ran:research_x', receipt)
            self.assertEqual((lua.eval("menu('ResearchMenu').refresh"), lua.eval("menu('ResearchMenu').restoreNodeTech")), (200, 'research_seen'))
            self.assertEqual(lua.eval('S.inventory.research_held'), 0)          # client 1 held nothing of its own
            lua.execute("menu('ResearchMenu').refresh=nil;menu('ResearchMenu').frame=nil")   # closed (the stock cleanup)
            apply(lua, g, slot, events, own=1, tick=51)
            self.assertIsNone(lua.eval("menu('ResearchMenu').refresh"))

    def test_a_start_on_a_module_that_is_no_longer_free_is_skipped_everywhere(self):
        """Two players' menus offer the shared headquarters' one free module; both press Start in the same second. X4's
        StartResearch puts the ware on the module whatever it holds (it would end the first one's research), so the second
        start is skipped at the apply, by the world every client has at that tick."""
        lua, g = client()
        lua.execute(self.RESEARCH_MENU)
        first = click(lua, g, 1, "menu('ResearchMenu').buttonStartResearch('research_x')")
        lua.execute('pushed={}')
        second = click(lua, g, 2, "menu('ResearchMenu').buttonStartResearch('research_y')")
        due = ';'.join([f'1:{op}:{hex_}' for op, hex_ in first] + [f'2:{op}:{hex_}' for op, hex_ in second])
        lua.execute('''C.StartResearch=function(ware,module) exports[#exports+1]='StartResearch:'..ware;MODULE_STATE['500']='producing' end''')
        lua.execute(f"inv_session(1,{{}});DUE={{[50]='{due}'}};RECEIPT=S.frame(50)")
        self.assertIn('1:research:ran:research_x', g.RECEIPT)
        self.assertIn('2:research:skipped:busy_producing', g.RECEIPT)
        self.assertEqual(values(g.exports), ['StartResearch:research_x'])
        lua.execute("MODULE_STATE['500']='waitingforresources';exports={}")
        self.assertIn('research:skipped:busy_waitingforresources', apply(lua, g, 3, second, tick=60))
        self.assertEqual(values(g.exports), [])

    def test_two_headquarters_do_not_research_the_same_thing_twice(self):
        """Two stations of one company, each with a free room: both players press Start on the same thing in the same second.
        The first one runs, the second is skipped on every client; two different things run at the same time."""
        two = """HQS={400,500};ROOMS={['400']={401},['500']={500}};MODULE_WARE={};KNOWN['401']='0d0c0b0a'
          env.ConvertStringTo64Bit=function(text) return tonumber((tostring(text):gsub('U?LL$','')))+0ULL end   -- as X4's own does
          env.GetProductionModuleData=function(id) local k=(tostring(id):gsub('U?LL$',''))
            return {state=MODULE_STATE[k] or 'empty',blueprintware=MODULE_WARE[k]} end
          C.StartResearch=function(ware,module) local k=(tostring(module):gsub('U?LL$',''))
            exports[#exports+1]=ware..'@'..k;MODULE_STATE[k]='waitingforresources';MODULE_WARE[k]=ware end"""
        for wares, receipt, ran in ((('research_x', 'research_x'), '2:research:skipped:runs_elsewhere', ['research_x@401']),
                                    (('research_x', 'research_y'), '2:research:ran:research_y', ['research_x@401', 'research_y@500'])):
            lua, g = client()
            lua.execute('OWN_STATION=true')
            lua.execute(self.RESEARCH_MENU + two)
            lua.execute('''K=X4LAN_UI_REPLAY_CORE
              ctx={ref=function(u) return gate.ui_replay_ref((tostring(u):gsub('ULL$',''))) end}
              function start(ware,room) return '05'..assert(K.encode_call({ware,room},2,ctx)) end''')
            starts = [lua.eval(f"start('{ware}',{room}ULL)") for ware, room in zip(wares, (401, 500))]
            due = f'1:{0x90}:{starts[0]};2:{0x90}:{starts[1]}'
            lua.execute(f"inv_session(1,{{}});DUE={{[50]='{due}'}};RECEIPT=S.frame(50)")
            self.assertIn('1:research:ran:research_x', g.RECEIPT)
            self.assertIn(receipt, g.RECEIPT)
            self.assertEqual(values(g.exports), ran)
        lua, g = client()                                     # known since the page was drawn: skipped as well
        lua.execute(self.RESEARCH_MENU + "RESEARCHED={research_x=true}")
        self.assertIn('1:research:skipped:known', apply(lua, g, 1, click(lua, g, 1, "menu('ResearchMenu').buttonStartResearch('research_x')")))
        self.assertEqual(values(g.exports), [])

    def test_a_record_the_native_half_lost_refuses_the_click(self):
        lua, g = client()
        lua.execute('EXPORT_LOST=true')
        self.assertEqual(click(lua, g, 1, "menu('ResearchMenu').buttonStartResearch('research_x')"), [])
        self.assertTrue(any('why=exports_lost' in row for row in values(g.logs)))

    def test_the_recorded_exports_mirror_the_native_table(self):
        lua, _ = client()
        calls = code(INVENTORY_H, True)
        native = dict(re.findall(r'\{"(\w+)","(\w+)"\}', calls[calls.index('uiinv_calls[UIINV_CALLS]={'):calls.index('uiinv_call_answer[UIINV_CALLS]')]))
        self.assertEqual(dict(lua.eval('X4LAN_UI_INVENTORY_CORE.FFI').items()), native)
        self.assertEqual(len(native), int(re.search(r'#define UIINV_CALLS (\d+)u', INVENTORY_H).group(1)))
        declared = (DEV/'native_gate_probe.lua').read_text(encoding='utf-8') + CORE   # the page's own: K.DIPLOMACY_CDEF
        for name in native:
            self.assertRegex(declared, r"'(void|bool) %s\(" % name)


class DropTests(unittest.TestCase):
    """Kind 3 is captured natively (the guard's hook); here its bytes as the native half writes them, and the apply."""
    @staticmethod
    def event(lua, lockbox, *wares):
        """The native half's event: kind 3, then the codec's count, lockbox (nil or a string) and ware, amount pairs."""
        args = ('nil' if lockbox is None else repr(lockbox),) + tuple(repr(w) for w in wares)
        return lua.eval(f"'03'..assert(X4LAN_UI_REPLAY_CORE.encode_call({{{','.join(args)}}},{len(args)},{{}}))")

    def test_the_native_bytes_are_the_codecs(self):
        lua, _ = client()
        hex_ = self.event(lua, None, 'scrap', 2)
        number = hex_[-16:]
        self.assertEqual(hex_, '03' + '03' + '00' + '0405' + 'scrap'.encode().hex() + '03' + number)
        self.assertEqual(number, '0000000000000040')                 # the double 2.0 as the C half writes it
        for tag, name in ((0, 'NIL'), (3, 'NUMBER'), (4, 'STRING')):
            self.assertIn(f'#define UIINV_TAG_{name} {tag}u', INVENTORY_H)
        self.assertIn('#define UIINV_WARE_MAX 64u', INVENTORY_H)

    def test_the_apply_drops_from_the_slots_own_inventory(self):
        lua, g = client()
        lua.execute("INV.p2={scrap=4,chip=2}")
        for own in (1, 2):
            lua.execute("INV.p1={scrap=10};INV.p2={scrap=4,chip=2};drops={};entered={}")
            receipt = apply(lua, g, 2, [(0x90, self.event(lua, 'lockbox_macro', 'scrap', 3, 'chip', 2))], own=own)
            self.assertEqual(values(g.drops), ['4302@p2:lockbox_macro:scrap:3,chip:2'])
            self.assertEqual((amounts(g, 'p1'), amounts(g, 'p2')), ({'scrap': 10}, {'scrap': 1}))
            self.assertIn('|UIINV_1:2:drop:ran:scrap=1,chip=0', receipt)
        lua.execute("drops={}")
        apply(lua, g, 1, [(0x90, self.event(lua, None, 'scrap', 1))])
        self.assertEqual(values(g.drops), ['4301@p1:nil:scrap:1'])

    def test_more_than_the_slot_has_and_bad_arguments_drop_nothing(self):
        lua, g = client()
        cases = ((self.event(lua, None, 'scrap', 5), 'player_stock'), (self.event(lua, None, 'scrap', 2, 'scrap', 3), 'player_stock'),
                 (self.event(lua, None, 'scrap', 0), 'arguments'), (self.event(lua, None, 'scrap'), 'arguments'),
                 (lua.eval("'03'..X4LAN_UI_REPLAY_CORE.encode_call({true,'scrap',1},3,{})"), 'arguments'), (self.event(lua, None, 'scrap', 1.5), 'arguments'),
                 (self.event(lua, 7, 'scrap', 1), 'parts'))    # a number first: the count of wares ahead, none came
        for hex_, why in cases:
            lua.execute("INV.p2={scrap=4};drops={}")
            self.assertIn('drop:skipped:' + why, apply(lua, g, 2, [(0x90, hex_)]))
            self.assertEqual(values(g.drops), [])

    def test_the_native_record_holds_the_longest_purchase_the_lua_half_sends(self):
        # 13 Dec: UIINV_RECORD_MAX was 2048 bytes (about 45 blueprints) against the Lua cap of 240: the caps must agree
        lua, _ = client()
        cap = lua.eval('X4LAN_UI_INVENTORY_CORE.PURCHASE_ITEMS_MAX')
        self.assertEqual(cap, int(re.search(r'#define UIINV_RECORD_ITEMS (\d+)u', INVENTORY_H).group(1)))
        record = int(re.search(r'#define UIINV_RECORD_MAX (\d+)u', INVENTORY_H).group(1))
        longest = len('AddPlayerMoney\t-9223372036854775808\n') + cap * len('LearnBlueprint\t' + 'w' * 64 + '\n')
        self.assertLess(longest, record)

    # 13 Dec: a Drop of many wares did not fit one event (over ~5 refused as too_long, over 15 as 'wares'), silently.
    # Now the native half sends the first wares ahead in kind 14 parts and the kind 3 event names their count.
    @staticmethod
    def part(lua, first, *wares):
        args = ('true' if first else 'false',) + tuple(repr(w) for w in wares)
        return lua.eval(f"'0e'..assert(X4LAN_UI_REPLAY_CORE.encode_call({{{','.join(args)}}},{len(args)},{{}}))")

    def final(self, lua, ahead, lockbox, *wares):
        args = (str(ahead), 'nil' if lockbox is None else repr(lockbox)) + tuple(repr(w) for w in wares)
        return lua.eval(f"'03'..assert(X4LAN_UI_REPLAY_CORE.encode_call({{{','.join(args)}}},{len(args)},{{}}))")

    def test_a_drop_in_parts_drops_every_ware_in_one_call(self):
        lua, g = client()
        wares = [('inv_ware_%02d' % i, i + 1) for i in range(8)]
        stock = ','.join('%s=%d' % (w, a + 1) for w, a in wares)
        flat = lambda ws: [x for w in ws for x in w]
        for own in (1, 2):
            lua.execute("INV.p2={%s};drops={}" % stock)
            events = [(0x90, self.part(lua, True, *flat(wares[:3]))), (0x90, self.part(lua, False, *flat(wares[3:6]))),
                      (0x90, self.final(lua, 6, 'lockbox_macro', *flat(wares[6:])))]
            receipt = apply(lua, g, 2, events, own=own)
            self.assertEqual(values(g.drops), ['4302@p2:lockbox_macro:' + ','.join('%s:%d' % w for w in wares)])
            self.assertIn('drop_part:ran:staged=3', receipt)
            self.assertIn('drop_part:ran:staged=6', receipt)
            self.assertEqual(amounts(g, 'p2'), {w: 1 for w, _ in wares})

    def test_a_drop_whose_parts_are_not_all_there_drops_nothing(self):
        lua, g = client()
        lua.execute("INV.p2={scrap=9,chip=9,gem=9};drops={}")
        cases = (([self.part(lua, True, 'scrap', 1)], self.final(lua, 2, None, 'gem', 1)),          # one ware ahead, two named
                 ([self.part(lua, False, 'scrap', 1)], self.final(lua, 1, None, 'gem', 1)),         # no first part: orphan
                 ([], self.final(lua, 1, None, 'gem', 1)))                                          # no part at all
        for parts, final in cases:
            receipt = apply(lua, g, 2, [(0x90, h) for h in parts] + [(0x90, final)])
            self.assertIn('drop:skipped:parts', receipt)
            self.assertEqual(values(g.drops), [])
        # a part left over from a Drop that never ended is dropped by the next Drop's first part or plain event
        apply(lua, g, 2, [(0x90, self.part(lua, True, 'scrap', 1))])
        apply(lua, g, 2, [(0x90, self.event(lua, None, 'chip', 2))])
        self.assertEqual(values(g.drops), ['4302@p2:nil:chip:2'])
        apply(lua, g, 2, [(0x90, self.part(lua, True, 'scrap', 1)), (0x90, self.part(lua, True, 'gem', 1)),
                          (0x90, self.final(lua, 1, None, 'chip', 1))])
        self.assertEqual(values(g.drops), ['4302@p2:nil:chip:2', '4302@p2:nil:gem:1,chip:1'])

    def test_more_wares_than_a_drop_takes_are_refused_whole(self):
        lua, g = client()
        cap = int(re.search(r'#define UIINV_DROP_WARES_MAX (\d+)u', INVENTORY_H).group(1))
        self.assertEqual(cap, lua.eval('X4LAN_UI_INVENTORY_CORE.DROP_WARES_MAX'))
        self.assertEqual(lua.eval('X4LAN_UI_INVENTORY_CORE.KIND.drop_part'), int(re.search(r'#define UIINV_KIND_DROP_PART (\d+)u', INVENTORY_H).group(1)))
        lua.execute("INV.p2={scrap=999};drops={}")
        parts = [(0x90, self.part(lua, i == 0, *(['scrap', 1] * (8 if i < 8 else 1)))) for i in range(9)]   # 65 wares ahead
        receipt = apply(lua, g, 2, parts + [(0x90, self.final(lua, 65, None, 'scrap', 1))])
        self.assertIn('drop_part:skipped:too_many', receipt)
        self.assertIn('drop:skipped:parts', receipt)
        self.assertEqual(values(g.drops), [])

    def test_x4s_own_refusal_is_the_same_row_everywhere(self):
        lua, g = client()
        lua.execute("DROP_ANSWER=false")
        self.assertIn('|UIINV_1:1:drop:skipped:x4_refused:', apply(lua, g, 1, [(0x90, self.event(lua, None, 'scrap', 1))]))

    def test_the_scripted_drop_calls_the_export_as_the_menu_does(self):
        lua, g = client()
        lua.execute('''tools={gate=gate,C=C,ffi=ffi,env=env,own_slot=1}
          plan=X4LAN_UI_REPLAY_CORE.script({{5,'inv_drop',false,{'scrap',2}}},40,tools)
          inv_session(1,{script=plan});S.frame(45)''')
        self.assertEqual(values(g.drops), ['4301@p1:nil:scrap:2'])    # the mocked export stands where the guard's hook captures
        self.assertTrue(lua.eval('X4LAN_UI_REPLAY_CORE.SCOPED.inv_drop'))


class ScriptTests(unittest.TestCase):
    def test_the_scripted_ops_capture_as_the_buttons_do(self):
        lua, g = client()
        lua.execute('''tools={gate=gate,C=C,env=env,own_slot=2,saved_id=function(s) return 300ULL end}
          plan=X4LAN_UI_REPLAY_CORE.script({{5,'inv_craft','gadget',2},{6,'inv_trade','trader',120,{'medkit',2,'scrap',-3}}},40,tools)
          inv_session(2,{script=plan});LOCAL=1;S.frame(45);S.frame(46);LOCAL=0''')
        events = [(int(e[1]), e[2]) for e in values(g.pushed)]
        self.assertEqual([(op, hex_[:2]) for op, hex_ in events], [(0x90, '01'), (0x90, '02')])
        self.assertEqual(values(g.stock_calls), [])
        lua.execute("INV.p2={scrap=8,chip=2}")
        receipt = apply(lua, g, 2, events, trade=True)
        self.assertIn('2:craft:ran:gadget=2;2:trade:ran:medkit=2,scrap=1', receipt)

    def test_the_test_fixture_ops_reach_each_players_own_inventory(self):
        lua, g = client()
        lua.execute('''tools={gate=gate,C=C,env=env,own_slot=1}
          C.GetPlayerID=function() return 4242ULL end
          plan=X4LAN_UI_REPLAY_CORE.script({{5,'inv_seed',2,'gadget',3},{6,'inv_look',1,'gadget'},{6,'inv_look',2,'gadget'}},40,tools)
          inv_session(1,{script=plan});S.frame(45);S.frame(46)''')
        rows = [row for row in values(g.logs) if 'UI_REPLAY_SCRIPT' in row]
        self.assertIn('gadget=0->3', rows[0])
        self.assertIn('slot=1', rows[1])
        self.assertIn('gadget=0', rows[1])
        self.assertIn('gadget=3', rows[2])
        self.assertEqual(amounts(g, 'p2'), {'scrap': 4, 'gadget': 3})
        self.assertEqual(values(g.pushed), [])                      # canonical: every client's plan runs it, nothing is captured


class KitInventoryTests(unittest.TestCase):
    """A start's inventory for the player who took the start (the identity plan's kit.inventory): the probe's step."""
    PROBE = (DEV/'native_gate_probe.lua').read_text(encoding='utf-8')

    def client(self):
        from lupa.luajit21 import LuaRuntime
        lua = LuaRuntime(unpack_returned_tuples=True)
        block = self.PROBE[self.PROBE.index('function pilot_view.kit_inventory(tick,slot,why)'):
                           self.PROBE.index("-- A start's story for the player who took that start")]
        lua.execute('''
          pilot_view={};logs={};loud={};PLAYER='p1';INV={p1={},p2={},p3={}};scopes={};slot_given={}
          function log(text) logs[#logs+1]=text end
          ticklog={loud=function(kind,text,notice) loud[#loud+1]=kind..' '..text..' / '..tostring(notice) end,write=function(text) logs[#logs+1]=text end}
          gate={mpp_scope=function(k) if NO_SCOPE then return 0 end;scopes[#scopes+1]='in'..k;PLAYER='p'..k;return 1 end,
                mpp_unscope=function(k) scopes[#scopes+1]='out'..k;PLAYER='p1';return 1 end}
          AddInventory=function(entity,ware,amount) assert(entity==nil);INV[PLAYER][ware]=(INV[PLAYER][ware] or 0)+amount end
          GetPlayerInventory=function() local out={};for w,n in pairs(INV[PLAYER]) do out[w]={amount=n} end;return out end
          cfg={native_gate_player_identity_plan={mode='coop',kits={
            {slot=2,gamestart='a',money=5,omitted={'reputation'},inventory={{ware='inv_tst',amount=2},{ware='weapon_tst_laser',amount=1}}},
            {slot=3,gamestart='b',money=5,omitted={'inventory'}}}}}
        ''' + block)
        return lua, lua.globals()

    def test_the_wares_go_to_the_slots_own_player_inside_its_scope(self):
        lua, g = self.client()
        lua.execute("pilot_view.kit_inventory(48,2,'window')")
        self.assertEqual(dict(g.INV.p2), {'inv_tst': 2, 'weapon_tst_laser': 1})
        self.assertEqual((dict(g.INV.p1), values(g.scopes), g.PLAYER), ({}, ['in2', 'out2'], 'p1'))
        self.assertEqual(values(g.logs), ['KIT_INVENTORY tick=48 slot=2 why=window wares=2 applied=1 now=inv_tst=2,weapon_tst_laser=1'])

    def test_a_kit_without_inventory_and_a_slot_without_a_kit_do_nothing(self):
        lua, g = self.client()
        lua.execute("pilot_view.kit_inventory(48,3,'window');pilot_view.kit_inventory(48,4,'window');cfg.native_gate_player_identity_plan=nil;pilot_view.kit_inventory(48,2,'window')")
        self.assertEqual((values(g.logs), values(g.loud), values(g.scopes)), ([], [], []))

    def test_without_the_slots_scope_nothing_is_added_and_the_row_is_loud(self):
        lua, g = self.client()
        lua.execute("NO_SCOPE=true;pilot_view.kit_inventory(660,2,'handover')")
        self.assertEqual(dict(g.INV.p2), {})
        self.assertEqual(len(values(g.loud)), 1)
        self.assertIn('KIT_INVENTORY_REFUSED KIT_INVENTORY tick=660 slot=2 why=handover wares=2 refused=no_scope', values(g.loud)[0])
        lua.execute("NO_SCOPE=false;pilot_view.kit_inventory(700,2,'handover')")   # refused is not given: a later handover gives
        self.assertEqual(dict(g.INV.p2), {'inv_tst': 2, 'weapon_tst_laser': 1})

    def test_once_per_running_session(self):
        # Issue 9: a slot that drops and joins again (a second handover, or a rejoin of a slot there from the start) kept
        # its wares in the world; the session's record (slot_given, in the join package) gives them once.
        lua, g = self.client()
        lua.execute("pilot_view.kit_inventory(48,2,'window');pilot_view.kit_inventory(660,2,'handover');pilot_view.kit_inventory(900,2,'handover')")
        self.assertEqual(dict(g.INV.p2), {'inv_tst': 2, 'weapon_tst_laser': 1})
        self.assertEqual(values(g.scopes), ['in2', 'out2'])
        self.assertEqual(values(g.logs)[1:], ['KIT_INVENTORY tick=660 slot=2 why=handover wares=2 applied=0 given_before=1',
                                              'KIT_INVENTORY tick=900 slot=2 why=handover wares=2 applied=0 given_before=1'])
        self.assertTrue(g.slot_given['2:kit'])

    def test_when_the_step_runs(self):
        self.assertIn("if type(w)=='table' and tick==w[1]+8 then", self.PROBE)                       # slots there from the start
        self.assertIn("for k=2,PILOT_SLOTS_MAX do if not open[k] then pilot_view.kit_inventory(tick,k,'window') end end", self.PROBE)
        self.assertIn('kit_inventory_at[h+12]=k', self.PROBE)                                            # a slot that joins
        self.assertIn("pilot_view.kit_inventory(tick,k,'handover')", self.PROBE)


PROBE_GUARD = uirep.PROBE_MOCK + r"""
  gate.ui_guard_pins=function() return 1 end
  gate.ui_guard=function(mask) ui_calls[#ui_calls+1]='guard:'..mask;return 1,280 end
  gate.ui_guard_refusals=function() return nil end
  gate.ui_guard_status=function() return 'ui_guard=live' end
  gate.runtime_ids_probe=function(on) end
  gate.ui_replay_push=function(op,hex) return 1 end
  gate.ui_replay_local=function() return 0 end
  gate.ui_replay_saved=function() return nil end
  gate.ui_inventory=function() ui_calls[#ui_calls+1]='inventory';if IARM then return 0,IARM end;return 1 end
  gate.ui_inventory_status=function() return 'ui_inventory=armed' end
  gate.ui_inventory_scope=function(on) return on==1 and 1 or '' end
"""
PROBE_INVENTORY = PROBE_GUARD + CORE


class KitLibraryTests(unittest.TestCase):
    """A start's blueprints and research for a player with a faction of its own (factions mode): the probe's step."""
    PROBE = KitInventoryTests.PROBE

    def client(self, mode='factions'):
        from lupa.luajit21 import LuaRuntime
        lua = LuaRuntime(unpack_returned_tuples=True)
        block = self.PROBE[self.PROBE.index('function pilot_view.kit_library(tick,slot,why)'):
                           self.PROBE.index("-- A start's story for the player who took that start")]
        lua.execute('''
          given={};loud={};logs={};slot_given={};known={}
          pilot_view={ui_replay={slot_library=function(tick,k,why,kit)
            given[#given+1]=tick..':'..k..':'..why..':'..#(kit.blueprints or {})..'/'..#(kit.research or {});return RESULT or 'given' end,
            slot_known=function(tick,k,why,research) known[#known+1]=tick..':'..k..':'..why..(research and ':'..table.concat(research,',') or '');return KNOWN or 'given' end}}
          ticklog={loud=function(kind,text,notice) loud[#loud+1]=kind..' '..text..' / '..tostring(notice) end,write=function(text) logs[#logs+1]=text end}
          cfg={native_gate_player_identity_plan={mode='%s',kits={
            {slot=2,gamestart='a',money=5,omitted={},blueprints={'module_a','module_b'},research={'research_x'}},
            {slot=3,gamestart='b',money=5,omitted={'blueprints','research'}}}}}
        ''' % mode + block)
        return lua, lua.globals()

    def test_a_factions_kit_goes_to_the_slots_own_library(self):
        lua, g = self.client()
        lua.execute("pilot_view.kit_library(50,2,'window')")
        self.assertEqual((values(g.given), values(g.loud)), (['50:2:window:2/1'], []))
        lua.execute("pilot_view.kit_library(664,2,'handover')")   # a rejoin in the running session: given once (issue 9)
        self.assertEqual(values(g.given), ['50:2:window:2/1'])
        self.assertEqual(values(g.logs), ['KIT_LIBRARY tick=664 slot=2 why=handover given_before=1'])

    def test_coop_a_kit_without_wares_and_a_slot_without_a_kit_do_nothing(self):
        lua, g = self.client()
        lua.execute("pilot_view.kit_library(50,3,'window');pilot_view.kit_library(50,4,'window')")
        self.assertEqual(values(g.given), [])
        lua, g = self.client(mode='coop')                      # coop: the identity steps gave them to the one shared library
        lua.execute("pilot_view.kit_library(50,2,'window')")
        self.assertEqual((values(g.given), values(g.loud)), ([], []))

    def test_the_researchables_go_with_or_without_a_kit_once_per_slot_of_the_session(self):
        """The owner's 19 Dec report: the joiner's research menu did not open (slot 2's own researchables list was empty). The
        list is given at the kit's moment whether the kit has wares or not (measured: a factions session without kit wares
        logged no KIT_LIBRARY row at all), once per slot, only factions mode, only slots of the session."""
        lua, g = self.client()
        lua.execute("cfg.native_gate_clients=3;pilot_view.kit_library(50,2,'window');pilot_view.kit_library(50,3,'window');"
                    "pilot_view.kit_library(50,4,'window');pilot_view.kit_library(664,2,'handover')")
        self.assertEqual(values(g.known), ['50:2:window:research_x', '50:3:window'])   # slot 3: a kit without wares; slot 4: not in the session
        self.assertEqual(values(g.given), ['50:2:window:2/1'])
        self.assertEqual(values(g.loud), [])
        lua, g = self.client(mode='coop')
        lua.execute("pilot_view.kit_library(50,2,'window')")
        self.assertEqual(values(g.known), [])
        lua, g = self.client()
        lua.execute("cfg.native_gate_player_identity_plan.kits=nil;pilot_view.kit_library(50,2,'window')")
        self.assertEqual(values(g.known), ['50:2:window'])                 # a factions plan without kits at all
        lua, g = self.client()
        lua.execute("KNOWN='no_scope';pilot_view.kit_library(50,2,'window');pilot_view.kit_library(60,2,'window')")
        self.assertEqual(values(g.known), ['50:2:window:research_x', '60:2:window:research_x'])   # refused: loud, and tried again at the next moment
        self.assertIn('KIT_KNOWN_REFUSED KIT_KNOWN tick=50 slot=2 why=window refused=no_scope', values(g.loud)[0])

    def test_the_research_sync_runs_for_the_sessions_slots_at_fixed_ticks(self):
        """During play (the owner, 19 Dec: new research when it is usually unlocked): every RESEARCH_SYNC ticks after the
        kit window, the same ticks on every client, each slot 2..N of the session; factions mode only."""
        lua, g = self.client()
        lua.execute("PILOT_SLOTS_MAX=4;cfg.native_gate_clients=3;cfg.native_gate_pilot_window={590,1200}"
                    ";for t=1,1900 do pilot_view.research_sync(t) end")
        self.assertEqual(values(g.known), ['1200:2:sync', '1200:3:sync', '1800:2:sync', '1800:3:sync'])   # not 600: the window's kit first
        lua, g = self.client(mode='coop')
        lua.execute("PILOT_SLOTS_MAX=4;cfg.native_gate_pilot_window={590,1200};for t=1,1900 do pilot_view.research_sync(t) end")
        self.assertEqual(values(g.known), [])
        self.assertIn('  pilot_view.research_sync(tick)\n', self.PROBE)

    def test_a_refusal_is_loud(self):
        lua, g = self.client()
        lua.execute("RESULT='no_library_per_faction';pilot_view.kit_library(664,2,'handover')")
        self.assertEqual(len(values(g.loud)), 1)
        self.assertIn('KIT_LIBRARY_REFUSED KIT_LIBRARY tick=664 slot=2 why=handover refused=no_library_per_faction', values(g.loud)[0])
        lua.execute("loud={};pilot_view.ui_replay=nil;pilot_view.kit_library(664,2,'handover')")
        self.assertIn('refused=no_ui_replay', values(g.loud)[0])

    def test_when_the_step_runs(self):
        self.assertIn("if type(w)=='table' and tick==w[1]+10 then", self.PROBE)                      # slots there from the start
        self.assertIn("for k=2,PILOT_SLOTS_MAX do if not open[k] then pilot_view.kit_library(tick,k,'window') end end", self.PROBE)
        self.assertIn('kit_library_at[h+14]=k', self.PROBE)                                              # a slot that joins
        self.assertIn("pilot_view.kit_library(tick,k,'handover')", self.PROBE)
        # the stock script of a plot that slots run as copies is named to the gate as player 1's own
        self.assertIn("assert(type(name)=='string' and gate.mpp_first and gate.mpp_first(name)==1,'native_gate_plot_first refused: '..tostring(name))", self.PROBE)


class ProbeTests(unittest.TestCase):
    """The real probe on the stock tests' mocked gate: the family arms with its core, and its frames run."""
    @classmethod
    def setUpClass(cls):
        import test_native_gate_pilot_stock as stock
        cls.stock = stock

    def clients(self, families, prelude=None, **extra):
        cfg = dict(native_gate_pilot_present=True, native_gate_runtime_ids=True, native_gate_ui_replay=families, native_gate_ui_guard='all')
        cfg.update(extra)
        return [self.stock.StockClient(k, slots_all=True, prelude=PROBE_INVENTORY if prelude is None else prelude, **cfg) for k in (1, 2)]

    def test_the_probe_arms_the_family_and_runs_its_frames(self):
        clients = self.clients(['travel', 'inventory'])
        self.stock.run(clients, 12)
        for c in clients:
            self.assertEqual(c.errors(), [], c.values('logs')[-3:])
            self.assertIn('arm:524289', c.values('ui_calls'))
            self.assertIn('inventory', c.values('ui_calls'))
            self.assertTrue(any(f'UI_INVENTORY_ARMED slot={c.slot} factions=false mpp=false' in line for line in c.values('logs')))

    def test_without_the_family_nothing_of_it_arms(self):
        for c in self.clients(['travel']):
            self.assertEqual(c.errors(), [])
            self.assertFalse(any('UI_INVENTORY' in line for line in c.values('logs')))

    def test_the_family_without_its_core_file_refuses(self):
        c = self.clients(['travel', 'inventory'], prelude=PROBE_GUARD)[0]
        self.assertTrue(any('ui inventory refused: core missing' in e for e in c.errors()), c.errors())

    def test_the_family_needs_the_guard_and_its_claim(self):
        c = self.clients(['travel', 'inventory'], native_gate_ui_guard=None)[0]
        self.assertTrue(any('ui inventory refused: needs native_gate_ui_guard' in e for e in c.errors()), c.errors())
        c = self.clients(['travel', 'inventory'], prelude=PROBE_INVENTORY + "IARM='ui_inventory_claim_taken'")[0]
        self.assertTrue(any('ui inventory refused: ui_inventory_claim_taken' in e for e in c.errors()), c.errors())


# X4's alert list on the universe's player (ALERTS, the same table whatever slot's scope is open: the apply never enters one),
# the stock Player Information menu's alert and personnel buttons as the stock file has them (they call X4 directly: here
# they only mark that they ran), and a crew member (seed 77) on ship 500 without a pilot.
ALERT_WORLD = r"""
  ALERTS={};alert_calls={};held_texts={}
  local function d64(v) return (tostring(v):gsub('U?LL$','')) end
  local function str(s) return s~=nil and ffi.string(s) or '' end
  local function from(a)
    local spaces={}
    for i=0,tonumber(a.numspaces)-1 do spaces[#spaces+1]=d64(a.spaceids[i]) end
    return {name=str(a.name),message=str(a.message),sound=str(a.soundid),classes=str(a.objectclass),owners=str(a.objectowner),
      purpose=str(a.objectpurpose),idcode=str(a.objectidcode),interval=tonumber(a.interval),repeats=a.repeats,muted=a.muted,spaces=table.concat(spaces,',')}
  end
  C.GetNumPlayerAlerts=function() return #ALERTS end
  C.GetPlayerAlertCounts=function(buf,n) local m=math.min(n,#ALERTS);for i=0,m-1 do buf[i].numspaces=select(2,ALERTS[i+1].spaces:gsub('%d+','')) end;return m end
  C.GetPlayerAlerts2=function(buf,n)
    local m=math.min(n,#ALERTS)
    for i=0,m-1 do held_texts[i+1]=ALERTS[i+1].name;buf[i].index=i;buf[i].name=held_texts[i+1];buf[i].muted=ALERTS[i+1].muted end
    return m end
  C.AddPlayerAlert2=function(a) alert_calls[#alert_calls+1]='add:'..str(a.name)..'@'..PLAYER;ALERTS[#ALERTS+1]=from(a) end
  C.UpdatePlayerAlert2=function(a) alert_calls[#alert_calls+1]='update:'..tonumber(a.index)..':'..str(a.name);if ALERTS[tonumber(a.index)+1] then ALERTS[tonumber(a.index)+1]=from(a) end end
  C.RemovePlayerAlert=function(i) alert_calls[#alert_calls+1]='remove:'..tonumber(i);table.remove(ALERTS,tonumber(i)+1) end
  C.MutePlayerAlert=function(i) alert_calls[#alert_calls+1]='mute:'..tonumber(i);ALERTS[tonumber(i)+1].muted=true end
  C.UnmutePlayerAlert=function(i,silent) alert_calls[#alert_calls+1]='unmute:'..tonumber(i)..':'..tostring(silent);ALERTS[tonumber(i)+1].muted=false end
  -- personnel
  crew_calls={};PILOT_POST=true
  C.CanControllableHaveControlEntity=function(ship,post) return PILOT_POST end
  C.CreateNPCFromPerson=function(seed,ship) crew_calls[#crew_calls+1]='npc:'..d64(seed)..':'..d64(ship)..'@'..WALLET;return (PERSON_GONE and 0 or 9000)+0ULL end
  C.SetEntityToPost=function(ship,npc,post) crew_calls[#crew_calls+1]='post:'..d64(ship)..':'..d64(npc)..':'..post;return true end
  env.SignalObject=function(id,signal) crew_calls[#crew_calls+1]='signal:'..d64(id)..':'..signal end
  env.getElapsedTime=function() return 100 end
  gate.ui_inventory_kinds=function() return KINDS or 13 end
  gate.player_alert_owners=function(text) OWNERS=text end
  local m=menu('PlayerInfoMenu')
  m.empireData={mode={'empire_list','playeralert',{}}};m.playeralerts={};m.infoFrame={}
  m.buttonPlayerAlertConfirm=function() STOCK='confirm' end
  m.buttonPlayerAlertRemove=function() STOCK='remove' end
  m.buttonPersonnelReplacePilot=function(ship,old,person) STOCK='assign:'..tostring(old) end
  m.closeContextMenu=function() CLOSED=true end
  m.createEmpire=function(frame)
    local t={rows={{rowdata={'empire_list','name'}}}}
    for _,e in ipairs(m.playeralerts) do
      local row={rowdata={'empire_list','playeralert',e}};row[3]={handlers={onClick=function() STOCK='mute:'..e.index end}}
      t.rows[#t.rows+1]=row
    end
    frame.content={t};return 'built' end
  function drawn() m.playeralerts={};for i,a in ipairs(ALERTS) do m.playeralerts[i]={index=i-1,name=a.name,muted=a.muted} end end
  function edit(e) m.editedPlayerAlert=e end
  function long(n) return string.rep('x',n) end
"""


def alert_client(factions=False):
    lua, g = client(factions)
    lua.execute(ALERT_WORLD)
    return lua, g


def alerts(g):
    return [dict(a) for a in values(g.ALERTS)]


NEW = ("edit({name='Pirates',message='Pirate seen',soundid='notification_alert_01',interval=600,repeats=true,muted=false,"
       "spaces={400ULL},objectclasses={'ship_s','ship_m'},objectowners={'pirate'},objectpurpose='',objectidcode=''})")


class AlertTests(unittest.TestCase):
    """Player alerts: one list for the session, changed by events at the apply on every client (kind 12)."""
    def test_a_confirm_is_one_event_and_nothing_changes_here(self):
        lua, g = alert_client()
        events = click(lua, g, 2, NEW + ";menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        self.assertEqual({(op, hex_[:2]) for op, hex_ in events}, {(0x90, '0c')})   # one change: one event, or its parts
        self.assertLessEqual(len(events), 2)
        self.assertEqual((alerts(g), values(g.alert_calls), g.STOCK), ([], [], None))   # X4's list is untouched here
        m = lua.eval("menu('PlayerInfoMenu')")
        self.assertEqual((m.editedPlayerAlert.index, m.refresh, lua.eval("menu('PlayerInfoMenu').empireData.mode[3]==menu('PlayerInfoMenu').editedPlayerAlert")), (1, 99, True))
        self.assertTrue(any('UI_INVENTORY_CAPTURED kind=alert what=alert add 0' in row for row in values(g.logs)))

    def test_every_client_makes_the_same_list_on_x4s_player(self):
        lists, owners = [], []
        for own in (1, 2, 3, 8):                                  # the clients of slots 1, 2, 3 and 8 apply slot 2's event
            lua, g = alert_client()
            events = click(lua, g, 2, NEW + ";menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
            lua.execute("pushed={}")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertIn('2:alert:ran:add 0 alerts=1', receipt)
            self.assertEqual(values(g.alert_calls), ['add:Pirates@p1'])   # canonical: no slot scope, X4's own player
            self.assertEqual(values(g.entered), [])
            lists.append(alerts(g))
            owners.append(g.OWNERS)
        self.assertEqual(lists[0], [{'name': 'Pirates', 'message': 'Pirate seen', 'sound': 'notification_alert_01', 'classes': 'ship_s ship_m',
                                     'owners': 'pirate', 'purpose': '', 'idcode': '', 'interval': 600, 'repeats': True, 'muted': False,
                                     'spaces': '400'}])
        self.assertTrue(all(x == lists[0] for x in lists))
        self.assertEqual(owners, ['2'] * 4)

    def test_a_long_alert_goes_in_parts_and_runs_whole(self):
        lua, g = alert_client()
        events = click(lua, g, 3, "edit({name=long(60),message=long(190),soundid='s',interval=60,repeats=false,muted=false,"
                                  "spaces={400ULL,500ULL,600ULL},objectclasses={'ship_l','ship_xl','station'},objectowners={'xenon','khaak'},"
                                  "objectpurpose='fight',objectidcode='AB'});menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        self.assertGreater(len(events), 1)
        self.assertTrue(all(len(h) // 2 <= 160 for _, h in events))   # each fits a tick's blob
        self.assertEqual([h[2:4] for _, h in events][0], 'f2')
        self.assertEqual([h[2:4] for _, h in events][-1], 'f1')
        lua.execute("pushed={}")
        receipt = apply(lua, g, 3, events)
        self.assertIn('3:alert:ran:add 0 alerts=1', receipt)
        a = alerts(g)[0]
        self.assertEqual((len(a['name']), len(a['message']), a['spaces'], a['owners'], a['purpose']), (60, 190, '400,500,600', 'xenon khaak', 'fight'))
        # a part whose beginning is missing runs nothing, on every client
        lua.execute("ALERTS={}")
        receipt = apply(lua, g, 3, events[1:])
        self.assertEqual(alerts(g), [])
        self.assertIn('3:alert:orphan', receipt)

    def test_too_long_texts_and_too_many_places_are_refused_before_anything_runs(self):
        lua, g = alert_client()
        click(lua, g, 2, "edit({name='a',message=long(193),soundid='',interval=1,spaces={},objectclasses={},objectowners={}});"
                         "menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        self.assertEqual((values(g.pushed), values(g.alert_calls), g.STOCK), ([], [], None))
        self.assertTrue(any('what=PlayerInfoMenu.buttonPlayerAlertConfirm why=text' in row for row in values(g.logs)))
        self.assertTrue(values(g.notices))

    def test_update_remove_mute_unmute_change_the_alert_the_player_saw(self):
        lua, g = alert_client()
        lua.execute("ALERTS={{name='A',spaces='',muted=false},{name='B',spaces='',muted=false},{name='C',spaces='',muted=true}};drawn()")
        ev = click(lua, g, 2, "edit({index=1,name='B2',message='',soundid='',interval=5,spaces={},objectclasses={},objectowners={}});"
                              "menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        ev += click(lua, g, 1, "edit({index=0});menu('PlayerInfoMenu').buttonPlayerAlertRemove()")
        ev2 = click(lua, g, 2, "edit({index=0});menu('PlayerInfoMenu').buttonPlayerAlertRemove()")   # the same stale view
        self.assertEqual(values(g.alert_calls), [])
        lua.execute("pushed={}")
        receipt = apply(lua, g, 2, ev[:1])
        self.assertIn('2:alert:ran:update 1', receipt)
        receipt = apply(lua, g, 1, ev[1:], tick=51)
        self.assertIn('1:alert:ran:remove 0 alerts=2', receipt)
        receipt = apply(lua, g, 2, ev2, tick=52)                    # 'A' is gone: index 0 is 'B2' now, nothing runs
        self.assertIn('2:alert:skipped:alert_moved', receipt)
        self.assertEqual([a['name'] for a in alerts(g)], ['B2', 'C'])
        lua.execute("drawn()")
        m = click(lua, g, 3, "menu('PlayerInfoMenu').createEmpire({});ROWS=menu('PlayerInfoMenu');"
                             "local f={};menu('PlayerInfoMenu').createEmpire(f);f.content[1].rows[2][3].handlers.onClick();"
                             "f.content[1].rows[3][3].handlers.onClick()")
        self.assertEqual(g.STOCK, None)
        lua.execute("pushed={}")
        receipt = apply(lua, g, 3, m, tick=53)
        self.assertIn('3:alert:ran:mute 0', receipt)
        self.assertIn('3:alert:ran:unmute 1', receipt)
        self.assertEqual(values(g.alert_calls)[-2:], ['mute:0', 'unmute:1:false'])
        self.assertEqual([a['muted'] for a in alerts(g)], [True, False])

    def test_outside_a_persons_ui_the_stock_buttons_run(self):
        lua, g = alert_client()
        lua.execute("drawn();inv_session(2);S.frame(41);LOCAL=0;" + NEW + ";menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        self.assertEqual((g.STOCK, values(g.pushed)), ('confirm', []))
        lua.execute("ALERTS={{name='A',spaces='',muted=false}};drawn();local f={};menu('PlayerInfoMenu').createEmpire(f);f.content[1].rows[2][3].handlers.onClick()")
        self.assertEqual((g.STOCK, values(g.pushed)), ('mute:0', []))

    def test_a_gate_without_the_kind_refuses_and_nothing_runs_anywhere(self):
        lua, g = alert_client()
        events = click(lua, g, 2, "KINDS=11;" + NEW + ";menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        self.assertEqual((events, values(g.alert_calls), g.STOCK), ([], [], None))
        self.assertTrue(any('why=needs_gate_kinds' in row for row in values(g.logs)))
        lua.execute("KINDS=nil;gate.ui_inventory_kinds=nil")
        events = click(lua, g, 1, NEW + ";menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        self.assertEqual((events, g.STOCK), ([], None))

    def test_slot_2_without_its_scope_and_bad_events(self):
        lua, g = alert_client()
        events = click(lua, g, 2, NEW + ";menu('PlayerInfoMenu').buttonPlayerAlertConfirm()", mpp=False)
        self.assertEqual(events, [])
        lua.execute("pushed={}")
        for bad in ("{'drop',0,'',nil}", "{'add',0,'',{interval=-1}}", "{'mute',-1,'A',nil}", "{'add',0.5,'',nil}"):
            lua.execute(f"inv_session(1);hex=X4LAN_UI_REPLAY_CORE.encode_call({bad},4,S.ctx)")
            receipt = apply(lua, g, 2, [(0x90, '0c' + g.hex)])
            self.assertIn('2:alert:skipped:arguments', receipt)
        self.assertEqual(values(g.alert_calls), [])

    def test_the_makers_ride_the_join_state(self):
        lua, g = alert_client()
        lua.execute("ALERTS={{name='saved',spaces='',muted=false}};drawn()")
        events = click(lua, g, 2, NEW + ";menu('PlayerInfoMenu').buttonPlayerAlertConfirm()")
        lua.execute("pushed={}")
        apply(lua, g, 2, events)
        lua.execute("INV.p2={};T=I.join_state(2)")
        self.assertEqual((g.T, g.OWNERS), ('A:0,2', '0,2'))
        lua.execute("inv_session(3);I.join_restore('2:scrap*1;A:0,2');O=table.concat(I.alert_owners,',')")
        self.assertEqual((g.O, amounts(g, 'p2')), ('0,2', {'scrap': 1}))


class AssignTests(unittest.TestCase):
    """A crew member assigned as the pilot of a ship without one (kind 13): made and posted at the apply on every client."""
    CLICK = "menu('PlayerInfoMenu').buttonPersonnelReplacePilot(500ULL,nil,77ULL)"

    def test_the_click_is_one_event_and_nothing_is_made_here(self):
        lua, g = alert_client()
        events = click(lua, g, 2, self.CLICK)
        self.assertEqual([(op, h[:2]) for op, h in events], [(0x90, '0d')])
        self.assertEqual((values(g.crew_calls), g.STOCK, g.CLOSED), ([], None, True))
        self.assertEqual(lua.eval("menu('PlayerInfoMenu').refreshdata"), 'reinitempire')

    def test_every_client_makes_the_pilot(self):
        for own in (1, 2, 3, 8):
            lua, g = alert_client()
            events = click(lua, g, 2, self.CLICK)
            lua.execute("pushed={}")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertIn('2:assign:ran:aipilot 77', receipt)
            self.assertEqual(values(g.crew_calls), ['npc:77:500@player', 'post:500:9000:aipilot', 'signal:9000:npc_state_reinit'])

    def test_a_ship_of_another_faction_a_gone_person_and_no_post(self):
        lua, g = alert_client()
        events = click(lua, g, 2, "menu('PlayerInfoMenu').buttonPersonnelReplacePilot(400ULL,nil,77ULL)")
        lua.execute("pushed={}")
        self.assertIn('2:assign:skipped:not_owner', apply(lua, g, 2, events))
        events = click(lua, g, 2, self.CLICK)
        lua.execute("pushed={};PERSON_GONE=true")
        self.assertIn('2:assign:skipped:no_person', apply(lua, g, 2, events, tick=51))
        self.assertEqual(values(g.crew_calls), ['npc:77:500@player'])
        lua.execute("PILOT_POST=false;crew_calls={};pushed={}")
        self.assertEqual(click(lua, g, 2, self.CLICK), [])               # the stock check, before anything is sent

    def test_factions_mode_assigns_in_the_slots_own_faction(self):
        lua, g = alert_client(factions=True)
        events = click(lua, g, 2, self.CLICK, factions=True, trade=True)
        lua.execute("pushed={}")
        receipt = apply(lua, g, 2, events, factions=True, trade=True)
        self.assertIn('2:assign:ran', receipt)
        self.assertEqual(values(g.crew_calls)[0], 'npc:77:500@x4lan_player2')
        lua.execute("crew_calls={}")
        self.assertIn('2:assign:skipped:factions', apply(lua, g, 2, events, tick=51, factions=True))   # no faction scope without the trade family

    def test_factions_mode_a_ship_of_the_slots_own_company(self):
        # cap2 (18 Dec): X4's isplayerowned names the player faction only; slot 2's own ship (owner x4lan_player2) was
        # skipped not_owner. Its own company's ship runs; another company's (or the player faction's) does not.
        for owner, want in (('x4lan_player2', '2:assign:ran'), ('x4lan_player3', '2:assign:skipped:not_owner'),
                            ('player', '2:assign:skipped:not_owner')):
            lua, g = alert_client(factions=True)
            events = click(lua, g, 2, self.CLICK, factions=True, trade=True)
            lua.execute(f"""pushed={{}};local get=env.GetComponentData
              env.GetComponentData=function(id,key) if key=='owner' then return '{owner}' end
                if key=='isplayerowned' then return {str(owner == 'player').lower()} end;return get(id,key) end""")
            self.assertIn(want, apply(lua, g, 2, events, factions=True, trade=True), owner)

    REPLACE = "menu('PlayerInfoMenu').buttonPersonnelReplacePilot(500ULL,9001ULL,77ULL)"
    # the old pilot's post and the ship's pilot of the apply's tick; the stock button's MD signal, recorded
    OLD_PILOT = """local get=env.GetComponentData
      env.GetComponentData=function(id,key)
        if key=='poststring' then return 'aipilot' end
        if key=='assignedaipilot' then return PILOT_NOW end
        return get(id,key) end
      PILOT_NOW=9001ULL
      local to64=env.ConvertIDTo64Bit
      env.ConvertIDTo64Bit=function(id) if type(id)=='cdata' or not to64 then return id end;return to64(id) end
      C.SignalObjectWithNPCSeed=function(id,param,seed,ship)
        local function d(v) return (tostring(v):gsub('U?LL$','')) end
        crew_calls[#crew_calls+1]='seed_signal:'..d(id)..':'..param..':'..d(seed)..':'..d(ship)..'@'..WALLET end"""

    def test_with_an_old_pilot_the_promote_is_one_event_and_nothing_runs_here(self):
        # the personnel page's "Promote to captain" on a ship with a pilot: X4's SignalObjectWithNPCSeed, refused by the
        # guard for every slot before (the 18 Dec report "i cant reasign people to other ships as captains")
        lua, g = alert_client()
        lua.execute(self.OLD_PILOT)
        events = click(lua, g, 2, self.REPLACE)
        self.assertEqual([(op, h[:2]) for op, h in events], [(0x90, '0d')])
        self.assertEqual((values(g.crew_calls), g.STOCK, g.CLOSED), ([], None, True))

    def test_with_an_old_pilot_every_client_signals_the_ships_pilot(self):
        for own in (1, 2, 3, 8):
            lua, g = alert_client()
            lua.execute(self.OLD_PILOT)
            events = click(lua, g, 2, self.REPLACE)
            lua.execute("pushed={}")
            receipt = apply(lua, g, 2, events, own=own)
            self.assertIn('2:assign:ran:replace aipilot 77', receipt)
            self.assertEqual(values(g.crew_calls), ['seed_signal:9001:npc__control_dismissed:77:500@player'])

    def test_a_seed_above_2_63_reaches_x4_whole(self):
        # cap1 (18 Dec): the promote ran on both clients but nothing changed: the seed went through ConvertStringTo64Bit,
        # a Lua number, which rounds a seed above 2^53, so MD found no such person on the ship; the seed is passed exact.
        big = '10516273305562705375'
        # X4's for a seed: lua_pushinteger, a Lua number (the mock's own answer kept for the small IDs)
        as_x4 = ("local to64=env.ConvertStringTo64Bit\n"
                 "env.ConvertStringTo64Bit=function(s) if #s>15 then return tonumber(s) end;return to64(s) end")
        lua, g = alert_client()
        lua.execute(self.OLD_PILOT + '\n' + as_x4)
        events = click(lua, g, 2, f"menu('PlayerInfoMenu').buttonPersonnelReplacePilot(500ULL,9001ULL,{big}ULL)")
        lua.execute("pushed={}")
        self.assertIn(f'2:assign:ran:replace aipilot {big}', apply(lua, g, 2, events))
        self.assertEqual(values(g.crew_calls), [f'seed_signal:9001:npc__control_dismissed:{big}:500@player'])
        lua, g = alert_client()
        lua.execute(as_x4)
        events = click(lua, g, 2, f"menu('PlayerInfoMenu').buttonPersonnelReplacePilot(500ULL,nil,{big}ULL)")
        lua.execute("pushed={}")
        self.assertIn(f'2:assign:ran:aipilot {big}', apply(lua, g, 2, events))
        self.assertEqual(values(g.crew_calls)[0], f'npc:{big}:500@player')

    def test_with_an_old_pilot_gone_or_another_factions_ship_nothing_runs(self):
        lua, g = alert_client()
        lua.execute(self.OLD_PILOT)
        events = click(lua, g, 2, self.REPLACE)
        lua.execute("pushed={};PILOT_NOW=nil")
        self.assertIn('2:assign:skipped:no_pilot', apply(lua, g, 2, events))
        events = click(lua, g, 2, "menu('PlayerInfoMenu').buttonPersonnelReplacePilot(400ULL,9001ULL,77ULL)")
        lua.execute("pushed={};PILOT_NOW=9001ULL")
        self.assertIn('2:assign:skipped:not_owner', apply(lua, g, 2, events, tick=51))
        self.assertEqual(values(g.crew_calls), [])

    def test_with_an_old_pilot_factions_mode_signals_in_the_slots_own_faction(self):
        lua, g = alert_client(factions=True)
        lua.execute(self.OLD_PILOT)
        events = click(lua, g, 2, self.REPLACE, factions=True, trade=True)
        lua.execute("pushed={}")
        self.assertIn('2:assign:ran:replace', apply(lua, g, 2, events, factions=True, trade=True))
        self.assertEqual(values(g.crew_calls), ['seed_signal:9001:npc__control_dismissed:77:500@x4lan_player2'])

    def test_the_gate_registers_the_kinds_function(self):
        gate_c = module(ENGINE/'core/gate.c')   # with its parts: the method list is core/gate/methods.h (generated)
        lua_h = (ENGINE/'players/inventory/lua/ui_inventory_lua.h').read_text(encoding='utf-8')
        self.assertIn('METHOD(ui_inventory_kinds);', gate_c)
        self.assertIn('p_lua_pushnumber(L,accept_ui()?(double)UIINV_KINDS:0.0)', code(lua_h))


class AlertScriptTests(unittest.TestCase):
    """The scripted ops of the action tests 'alerts' and 'personnel' capture as the buttons do."""
    def test_alert_ops_by_name_and_the_look(self):
        lua, g = alert_client()
        lua.execute('''local get=env.GetComponentData
          env.GetComponentData=function(id,key) if key=='macro' then return ids[id]=='400' and 'cluster_15_sector001_macro' or 'other' end;return get(id,key) end
          env.GetClusters=function() return {make_id('10')} end
          env.GetSectors=function() return {make_id('401'),make_id('400')} end
          env.GetNumLogbook=function(category) return category=='alerts' and 3 or 0 end
          tools={gate=gate,C=C,env=env,own_slot=2}
          plan=X4LAN_UI_REPLAY_CORE.script({{5,'alert_add','P2watch','cluster_15_sector001_macro','ship_s ship_m',30},{6,'alert_add','nowhere','cluster_99_macro','ship_s'}},40,tools)
          inv_session(2,{script=plan});LOCAL=1;S.frame(45);S.frame(46);LOCAL=0''')
        events = [(int(e[1]), e[2]) for e in values(g.pushed)]
        self.assertTrue(events and {h[:2] for _, h in events} == {'0c'})
        rows = [row for row in values(g.logs) if 'UI_REPLAY_SCRIPT' in row]
        self.assertTrue(any('alert_add P2watch sector=400 sent=true' in r for r in rows), rows)
        self.assertTrue(any('alert_add refused=no_sector' in r for r in rows), rows)
        lua.execute("pushed={}")
        receipt = apply(lua, g, 2, events)
        self.assertIn('2:alert:ran:add 0', receipt)
        self.assertEqual([(a['name'], a['spaces'], a['classes'], a['interval']) for a in alerts(g)], [('P2watch', '400', 'ship_s ship_m', 30)])
        lua.execute('''pushed={};plan=X4LAN_UI_REPLAY_CORE.script({{5,'alert_mute','P2watch'},{6,'alert_look'},{7,'alert_remove','none'}},40,tools)
          inv_session(2,{script=plan});LOCAL=1;S.frame(45);S.frame(46);S.frame(47);LOCAL=0''')
        rows = [row for row in values(g.logs) if 'UI_REPLAY_SCRIPT' in row]
        self.assertTrue(any('alert_mute P2watch sent=true' in r for r in rows), rows)
        self.assertTrue(any('alerts=1 list=P2watch owners=' in r and 'logbook_alerts=3' in r for r in rows), rows)
        self.assertTrue(any('alert_remove none not_found' in r for r in rows), rows)

    def test_pilot_assign_presses_the_menus_button(self):
        lua, g = alert_client()
        lua.execute('''tools={gate=gate,C=C,env=env,own_slot=2,ship_id=function() return 500ULL end,
            ship_people=function() return {{seed=77ULL,role='service'}} end,menu=function(name) return menu(name) end}
          plan=X4LAN_UI_REPLAY_CORE.script({{5,'pilot_assign',2}},40,tools)
          inv_session(2,{script=plan});S.frame(44);LOCAL=1;S.frame(45);LOCAL=0''')   # the buttons are wrapped at a frame
        events = [(int(e[1]), e[2]) for e in values(g.pushed)]
        self.assertEqual([h[:2] for _, h in events], ['0d'])
        self.assertTrue(any('pilot_assign seed=77 role=service' in row for row in values(g.logs)))
        lua.execute("pushed={}")
        self.assertIn('2:assign:ran:aipilot 77', apply(lua, g, 2, events))

if __name__ == '__main__':
    unittest.main()
