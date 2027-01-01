-- UI replay family 'inventory', Lua half (native_gate_ui_replay lists it, bit 524288; src/native/engine/presentation/ui/replay/ui_replay.h
-- UIINV_OP; docs/LOCKSTEP-REGISTRY.txt). A player's inventory is the player entity's, and every slot has its own player
-- entity: X4's inventory functions take "the player" from the universe's player singleton (AddInventory(nil, ...) reads
-- Universe+0x230), which slot k's scope sets to slot k's player on every client (lockstep_pilot_slots.h, entered here with
-- gate.mpp_scope as the missions' calls are). So each player has an inventory of their own, and this family makes the
-- stock menus' changes of it events of the client's slot:
--   capture  a click on a stock button that changes the inventory (K.SCOPES) is a scope: the inventory and money calls
--            the stock function makes inside it are recorded, nothing runs, and the click becomes ONE event of this
--            client's slot (kind, then the codec's arguments). Outside a scope nothing changes: the UI guard refuses
--            the inventory globals in a local phase, as before.
--   apply    every client, the probe's frame of capture tick + delay, slot order and call order: the click is checked
--            again against the world of that tick (the resources are still there, the trader still has the wares, the
--            money is there) and then run whole through the stock functions inside the slot's scope, or not at all
--            (the same answer on every client: the world is the same).
--   money    a trader's price moves with the stock TransferPlayerMoneyTo / TransferMoneyToPlayer inside the slot's
--            faction scope (the trade family's gate.ui_trade_scope: the shared wallet in coop, the slot's own account
--            in factions mode), between the check and the wares.
--   exports  what a stock button calls through FFI inside a scope (AddPlayerMoney, LearnBlueprint, StartResearch,
--            ClearProductionItems, the terraforming start and abort) is recorded by the native half, which claims those
--            guard entries (players/inventory/ui_inventory.h: gate.ui_inventory_scope opens and closes the recording, the close
--            answers the calls); outside a scope the guard refuses them as before. So the blueprint and licence
--            trader's Confirm, the research menu's start and cancel and the terraforming menu's start and abort are one
--            event each; they change the player faction's library, research and money: every slot in coop, slot 1 in
--            factions mode. Research is the exception when research belongs to a faction (p.research_own:
--            players/factions/research_owner.h, native_gate_research_per_faction): a slot with its own faction starts and
--            cancels research at its own faction's research module, in its faction scope, where the gate puts that
--            faction's research list in place.
--   deals    a station's ware reservations have a Cancel button (Helper.buttonCancelTrade, the station configuration's
--            own): CancelPlayerInvolvedTradeDeal(container, deal, false). A deal's ID is this client's own, so the
--            event names the deal by what every client sees of it: the container, the ship that reserved, the ware, the
--            amount and the direction; the apply finds that reservation in its own list and cancels it (gone: skipped).
--   drop     the inventory menu's Drop is an FFI export (DropInventory): the native half claims it in the UI guard's hook
--            and makes the kind 3 event there (players/inventory/ui_inventory.h); the apply checks the amounts and calls the
--            export for the slot's player inside its scope. A Drop of more wares than one event holds sends the first
--            ones ahead in kind 14 parts (first part: true), which change nothing; the kind 3 event then names their count
--            as its first value and drops them all with its own in one call, all or nothing (K.DROP_WARES_MAX at most).
--   reads    client k's menus read "the player's" inventory in the presentation scope, whose player singleton stays slot
--            1's entity (live inv1: client 2's menu read answered slot 1's amounts). On a client of slots 2..N the two
--            Lua readers the menus use (GetPlayerInventory, HasAllResourcesToCraft for the player) answer for the slot's
--            own player entity instead (gate.ui_inventory_player), in a local phase only: the apply and the probe read
--            the stock functions. Presentation only, nothing of it reaches the simulation.
--   known    AddKnownItem (the encyclopedia entry a menu or the HUD adds for what the player has seen) was refused for
--            everyone: with the family each new entry of a client is an event (kind 10, once per entry and client in a
--            session) and every client adds it, so what one player has seen is known to all, as the one library of a
--            coop game. Quiet: no info line, a refused push is tried again with the next call.
--   join     slot k's player entity is the gate's own (lockstep_pilot_slots.h: built by X4's factory, never part of the
--            component tree), so no save holds its inventory and a joiner builds an empty one. The saver's inventories
--            of slots 2..N at its save tick ride the join package as this family's state (S.join_state, the join
--            core's provider 'inventory'); the joiner gives each of its new player entities what the session's holds as
--            soon as that entity exists, before any event of the family runs (S.join_restore, S.join_give). Slot 1's
--            is X4's own player: the save has it. A slot's blueprints and research stand in the same entity when it has a
--            faction of its own: the provider 'library' carries them (S.library_state, S.library_restore, S.library_give).
--   sliders  the trade menu's amount sliders plan on a container's VIRTUAL cargo: AddCargo / RemoveCargo with their fourth
--            argument true and AddAmmo / RemoveAmmo with their fifth (0x291e30: the flag goes to 0x3fb890 as "virtual", no
--            cargo event is raised), and the menu computes with the amount the call answers. The UI guard refused them
--            like every cargo change of a menu, so a slider answered nothing and its handler failed on the missing
--            number: nobody could set a trade amount. Those virtual calls, and AddAmmo's check-only question (the craft
--            button's "is there room"), run at once on the client that asks, as X4's own; the planning copy is this
--            client's until the menu's SetVirtualCargoMode(false) (the trade family's event) frees it everywhere. A
--            real cargo or ammunition change from a menu stays refused.
--   alerts   the player information's Alerts (kind 12). X4 keeps them on its player (Player+0x8a6b8, saved with the
--            player) and the SIMULATION matches them: an object entering or leaving the live view (Object vfunc 375-377 ->
--            0x73f360 -> 0x73e7b0) that fits an alert posts a PlayerAlertEvent at once (0x73e6c0), md/notifications.xml's
--            PlayerAlert cue (instantiate="true") hears it and its instance takes a shared runtime ID; an unmute posts the
--            same way (0x73eeb0). The menu's FFI calls (AddPlayerAlert2, UpdatePlayerAlert2, RemovePlayerAlert,
--            MutePlayerAlert, UnmutePlayerAlert) changed the list of the client that clicked only, so its first match split
--            the games. Now each change is one event of the clicking slot and every client makes it on X4's own list
--            (the universe's player, no slot scope): one list for the session, saved with the player as before, matched
--            alike on every client. The capture wraps the menu's Confirm and Remove buttons and its mute icons (the alert
--            rows of createEmpire), never X4's calls; the apply checks that the alert at the index is still the one the
--            player saw (its name) and does nothing otherwise, on every client alike. Every player sees and edits the
--            session's alerts; a match notifies on every client (the notice frame is nobody's) until the owner's-client
--            notice (state/alerts-1.md, engine plan). S.alert_owners keeps which slot made each alert, the same on every
--            client (join state part 'A:'; gate.player_alert_owners when the gate has it). Needs the gate's kinds 12/13
--            (gate.ui_inventory_kinds): without them a change is refused here and nothing runs anywhere.
--   assign   the personnel page's "assign as pilot" of a crew member on a ship without a pilot (kind 13):
--            menu.buttonPersonnelReplacePilot's CreateNPCFromPerson + SetEntityToPost + SignalObject('npc_state_reinit')
--            are one event (ship, the person's seed, the post); every client makes the NPC and sets it to the post at the
--            apply, in the slot's faction scope, on a ship of the slot's faction only. With an old pilot ("Promote to
--            captain" of a crew member of a ship that has one) the stock button's SignalObjectWithNPCSeed(old pilot,
--            'npc__control_dismissed', seed, ship), which no family captured (the guard refused it for every slot), is
--            the same event with a fourth field K.ASSIGN_REPLACE: every client signals the ship's pilot of the apply's
--            tick in the slot's scope and MD makes the swap. The seed reaches X4 as the exact 64-bit value (seed64):
--            ConvertStringTo64Bit gives a Lua number, which drops the low bits of a seed above 2^53, so MD found no
--            such person on the ship and nothing changed (cap1, 18 Dec: the promote ran on both clients, no swap).
--   diplomacy the embassy's page (kind 15): give an agent a ship, start a diplomatic action, abort it, give an event an agent and
--            an answer. The five calls are X4's own for its one player (the operations, the agents and the influence are the
--            player faction's); the guard refused them for every player. Each click is one event (the operation's number stays
--            at home: D.events); every client asks again what the page asks (the agent is free, fit and has a ship, the
--            wait is over, influence, money and wares are there) and makes X4's call in the slot's faction scope. X4's own
--            scripts then run the operation, alike everywhere. They take the wares from the headquarters' store first and the
--            rest from X4's own player, so for players 2..N what the store lacks goes there first from the player who
--            clicked (D.wares). One company: every player, one set of agents. Own companies: each its own agents, influence, purse and
--            store; X4's call is made in the player's own scope, so the script's step it makes is that player's (run_diplomacy).
--   receipt  on a tick with an apply: slot, kind, result and the amounts the click left behind, read in the slot's scope.
-- Pure Lua; the engine is injected.
X4LAN_UI_INVENTORY_CORE={}
local K=X4LAN_UI_INVENTORY_CORE
local function pack(...) return {n=select('#',...),...} end   -- LuaJIT without the 5.2 extensions has no table.pack
K.FAMILY=524288   -- lockstep_pilot_inputs.h UIREP_FAMILY_INVENTORY
K.OP=0x90         -- presentation/ui/replay/ui_replay.h UIINV_OP: one click of this family
K.KIND={craft=1,trade=2,drop=3,purchase=4,research=5,research_cancel=6,terraform=7,terraform_abort=8,trade_part=9,known=10,cancel_deal=11,
 alert=12,assign=13,drop_part=14,diplomacy=15}   -- the event's first byte
K.KIND_NAME={'craft','trade','drop','purchase','research','research_cancel','terraform','terraform_abort','trade_part','known','cancel_deal',
 'alert','assign','drop_part','diplomacy'}   -- (UIINV_KINDS; 3 and 14 are captured natively)
-- Player alerts and personnel (above). An alert event that is longer than one goes in parts: kind, part head
-- (X4LAN_UI_REPLAY_CORE.PART_FIRST / PART_MORE / PART_LAST), at most ALERT_PART bytes of the call (kind + head + 158 = 160,
-- the longest event a client queues). Texts travel as pieces of at most 64 characters (the codec's string), ALERT_TEXT
-- characters in all per field; ALERT_SPACES places.
K.ALERT_PART,K.ALERT_TEXT,K.ALERT_SPACES,K.ALERT_INTERVAL_MAX=158,192,16,86400
K.ALERT_ACTIONS={add=true,update=true,remove=true,mute=true,unmute=true}
-- The event's fields (one letter each: the event is short): i interval (s), r repeats, m muted, s the places (IDs), and
-- the texts as pieces: X4's field of each.
K.ALERT_FIELD={c='objectclass',o='objectowner',p='objectpurpose',d='objectidcode',n='name',t='message',u='soundid'}
K.ALERT_TEXTS={'c','o','p','d','n','t','u'}
K.ALERT_MENU='PlayerInfoMenu'
K.ALERT_BUTTONS={buttonPlayerAlertConfirm='confirm',buttonPlayerAlertRemove='remove',createEmpire='rows',buttonPersonnelReplacePilot='assign'}
-- The stock declarations these calls need (the same text again is no error; the menu's own cdef comes first in a game).
K.ALERT_CDEF={'typedef uint64_t UniverseID;','typedef uint64_t NPCSeed;','typedef struct { uint32_t numspaces; } PlayerAlertCounts;',
 [[typedef struct { size_t index; double interval; bool repeats; bool muted; uint32_t numspaces; UniverseID* spaceids;
 const char* objectclass; const char* objectpurpose; const char* objectidcode; const char* objectowner; const char* name;
 const char* message; const char* soundid; } PlayerAlertInfo2;]],
 'void AddPlayerAlert2(PlayerAlertInfo2 alert);','void UpdatePlayerAlert2(PlayerAlertInfo2 uialert);','void RemovePlayerAlert(size_t index);',
 'void MutePlayerAlert(size_t index);','void UnmutePlayerAlert(size_t index, bool silent);','uint32_t GetNumPlayerAlerts(void);',
 'uint32_t GetPlayerAlertCounts(PlayerAlertCounts* result, uint32_t resultlen);','uint32_t GetPlayerAlerts2(PlayerAlertInfo2* result, uint32_t resultlen);',
 'UniverseID CreateNPCFromPerson(NPCSeed person, UniverseID controllableid);','bool SetEntityToPost(UniverseID controllableid, UniverseID entityid, const char* postid);',
 'bool CanControllableHaveControlEntity(UniverseID controllableid, const char* postid);',
 'void SignalObjectWithNPCSeed(UniverseID objecttosignalid, const char* param, NPCSeed person, UniverseID controllableid);'}
K.ASSIGN_POST='aipilot'   -- the stock button's post for a ship without a pilot
K.ASSIGN_REPLACE='replace'   -- the assign event's fourth field: the ship has a pilot, MD swaps it for the person
K.KNOWN_MAX=5000         -- encyclopedia entries one client sends in a session
-- A trade of many different wares may not fit one event: the wares beyond the final event's byte budget travel ahead in
-- trade_part events, which change nothing: every client keeps them for the slot until the trade event that names their
-- count runs them with its own, all or nothing. A trade whose parts are not all there stops the replay.
K.TRADE_WARES=5          -- at most this many different wares in one event
K.TRADE_WARES_MAX=60     -- in one click
-- A faction representative's Confirm of many blueprints or licences goes the same way: purchase events in mode
-- 'blueprint_part' / 'licence_part' (first part: true) stage the items for the slot and change nothing; the final purchase
-- event names their count after its mode and runs them with its own, all or nothing, the price checked once.
K.PURCHASE_ITEMS_MAX=240 -- blueprints, or licence kind + faction strings, in one click
K.DROP_WARES_MAX=64      -- wares in one Drop (players/inventory/ui_inventory.h UIINV_DROP_WARES_MAX)
-- The stock buttons that change the inventory: menu name -> function -> kind.
K.SCOPES={
 PlayerInfoMenu={buttonInventoryCraft='craft'},        -- the inventory page's Craft
 CraftingMenu={buttonInventoryCraft='craft'},          -- a crafting bench
 InventoryTraderMenu={buttonConfirm='trade'},          -- an NPC trader's (or a lockbox's) wares
 BlueprintOrLicenceTraderMenu={buttonConfirm='purchase'},   -- blueprints or licences from a faction representative
 ResearchMenu={buttonStartResearch='research',buttonCancelResearch='research_cancel'},
 TerraformingMenu={buttonStartProject='terraform',buttonAbortProject='terraform_abort'},
 StationConfigurationMenu={buttonCancelTrade='cancel_deal'},   -- a ware reservation's Cancel
 DiplomacyMenu={buttonStartAction='diplomacy',buttonAbortAction='diplomacy',buttonSetEventOption='diplomacy',dropdownAssignEventAgent='diplomacy'},
}
-- The embassy's page (kind 15). Its drop-down of an agent's ship is a closure of one of its functions; two functions list
-- the company's headquarters and mean X4's own order (its diplomacy knows the first one alone, whoever has another).
K.DIPLOMACY_MENU='DiplomacyMenu'
K.DIPLOMACY_SHIP='createAgentDetailsContext'
K.DIPLOMACY_HQ={'getDiplomacyInventory','createAgentDetailsContext'}
-- What the player who clicked reads when the world of the apply no longer allows it.
K.DIPLOMACY_WHY={busy='that agent is busy',injured='that agent is still hurt',no_ship='that agent has no ship',wares='the wares are not all there',
 money='there is not enough money',influence='there is not enough influence',players_ship="that ship is a player's own",
 event_gone='that event has ended',cooldown='it is too soon for that again',factions='with own companies only player 1 has an embassy yet'}
-- The stock declarations its apply needs (as K.ALERT_CDEF).
K.DIPLOMACY_CDEF={'typedef uint64_t UniverseID;','typedef uint64_t OperationID;','typedef struct { const char* wareid; uint32_t amount; } UIWareAmount;',
 [[typedef struct { const char* id; const char* category; const char* paramtype; const char* name; const char* desc; const char* shortdesc;
 const char* iconid; const char* imageid; const char* rewardtext; const char* successtext; const char* failuretext; const char* agenttype;
 const char* agentexpname; const char* agentrisk; const char* giftwaretags; double duration; double cooldown; int32_t agentexp;
 int32_t successchance; int64_t price; int32_t influencerequirement; uint32_t exclusivefactionparamidx; uint32_t warecostscaleparamidx;
 uint32_t targetobjectparamidx; uint32_t numwarerequirements; bool unique; bool hidden; bool eventtrigger; } DiplomacyActionInfo;]],
 [[typedef struct { OperationID id; const char* actionid; UniverseID agentid; const char* agentname; const char* agentimageid;
 const char* agentresultstate; int32_t agentexp_negotiation; int32_t agentexp_espionage; const char* giftwareid; double starttime;
 double endtime; bool read; bool successful; } DiplomacyActionOperation;]],
 [[typedef struct { const char* id; const char* name; const char* desc; const char* shortdesc; const char* iconid; const char* imageid;
 double duration; uint32_t numoptions; } DiplomacyEventInfo;]],
 [[typedef struct { OperationID id; OperationID sourceactionoperationid; const char* eventid; UniverseID agentid; const char* agentname;
 const char* agentimageid; const char* agentresultstate; int32_t agentexp_negotiation; int32_t agentexp_espionage; const char* faction;
 const char* otherfaction; const char* option; const char* outcome; double starttime; bool read; int32_t startrelation; } DiplomacyEventOperation;]],
 [[typedef struct { const char* id; const char* name; const char* desc; const char* result; const char* conclusion; const char* agentrisk;
 int32_t successchance; float relationchange; int64_t price; int32_t influencerequirement; int32_t menuposition;
 uint32_t numwarerequirements; } DiplomacyEventOptionInfo;]],
 'uint32_t GetNumHQs(const char* factionid);','uint32_t GetHQs(UniverseID* result, uint32_t resultlen, const char* factionid);',
 'uint32_t GetNumDiplomacyAgents();','uint32_t GetDiplomacyAgents(UniverseID* result, uint32_t resultlen);','UniverseID GetAgentDiplomacyShip(UniverseID npcid);',
 'uint32_t GetNumDiplomacyActions();','uint32_t GetDiplomacyActions(DiplomacyActionInfo* result, uint32_t resultlen);',
 'uint32_t GetDiplomacyActionWares(UIWareAmount* result, uint32_t resultlen, const char* actionid);',
 'int64_t GetDiplomacyActionMoneyCost(const char* actionid, const char* wareid);','int32_t GetPlayerInfluence();',
 'bool CanStartDiplomacyAction(const char* actionid, const char* targetfactionid);',
 'double GetDiplomacyActionCooldownEndTime(const char* actionid, const char* targetfactionid, bool checkalltargetfactions);',
 'uint32_t GetNumDiplomacyActionOperations(bool active);','uint32_t GetDiplomacyActionOperations(DiplomacyActionOperation* result, uint32_t resultlen, bool active);',
 'uint32_t GetNumDiplomacyEvents();','uint32_t GetDiplomacyEvents(DiplomacyEventInfo* result, uint32_t resultlen);',
 'uint32_t GetDiplomacyEventOptions(DiplomacyEventOptionInfo* result, uint32_t resultlen, const char* eventid);',
 'uint32_t GetDiplomacyEventOptionWares(UIWareAmount* result, uint32_t resultlen, const char* eventid, const char* optionid);',
 'uint32_t GetNumDiplomacyEventOperations(bool active);','uint32_t GetDiplomacyEventOperations(DiplomacyEventOperation* result, uint32_t resultlen, bool active);',
 'bool SetAgentDiplomacyShip(UniverseID npcid, UniverseID shipid, bool checkonly);','void AbortActiveDiplomacyActionOperation(UniverseID entityid);',
 'void SetDiplomacyEventOperationAgent(OperationID eventoperationid, UniverseID newentityid);',
 'void SetDiplomacyEventOperationOption(UniverseID entityid, const char* optionid);'}
-- The research menu while this client's own Start or Cancel is on its way (captured, not applied yet): the stock click
-- marks the module itself and asks for a redraw, but X4's StartResearch / ClearProductionItems run only at the apply, a
-- few steps later. In between the menu's onUpdate (every 0.1 s) read the module as it still was: after a Start "empty",
-- which it takes for a research that has ended (the tech drops out of its running list, its node shows 100 % until its
-- redraw 2 s later: the owner's "research complete" flash, two-PC game of 10 Dec); after a Cancel "producing" (the
-- research back on). So that menu's onUpdate waits while such a click is on its way (K.RESEARCH_HOLD seconds at most) and
-- redraws from the world once it ran: the click's own picture stays until then, as in single player.
K.RESEARCH_MENU='ResearchMenu'
K.RESEARCH_HOLD=5
-- The menus whose redraw (refreshInfoFrame) a scope leaves to their own onUpdate (their 'refresh' field, as the stock does
-- after a slider): the player information's inventory page reads OnlineGetUserItems, which X4 refuses under a frame of ours.
K.DEFER_REDRAW={PlayerInfoMenu=true}
-- The same for functions of the stock Helper table (the station overview and the map call its Cancel).
K.HELPER_SCOPES={buttonCancelTrade='cancel_deal'}
-- These change a faction's own state (the blueprint library, licences, research, terraforming, station ware reservations):
-- in factions mode slots 2+ need the trade family's faction scope (p.trade). The library/research kinds (K.RESEARCH)
-- additionally require per-faction libraries (p.research_own); cancel_deal and terraforming work in the slot's own
-- faction scope directly (K.OWN_FACTION).
K.PLAYER_FACTION={purchase=true,research=true,research_cancel=true,terraform=true,terraform_abort=true,cancel_deal=true,diplomacy=true}
K.OWN_FACTION={cancel_deal=true,terraform=true,terraform_abort=true,diplomacy=true}
-- ...except these when research belongs to a faction (p.research_own): each player faction has its own library (its
-- research and blueprints: players/factions/research_owner.h) and its own account, and holds its own licences. So in factions mode
-- a slot buys blueprints and licences for its own company (the purchase runs in its faction scope, the licences are
-- added to its own faction), starts and cancels its own research.
K.RESEARCH={research=true,research_cancel=true,purchase=true}
-- The FFI exports the native half records inside a scope, with their arguments (players/inventory/ui_inventory.h uiinv_calls: I a
-- UniverseID, s a string, q an int64, Q a 64-bit ID that is no component (kept as its decimal text), b a bool).
K.FFI={AddPlayerMoney='q',LearnBlueprint='s',StartResearch='sI',ClearProductionItems='I',StartTerraformingProject='Is',
 AbortActiveTerraformingProject='I',CancelPlayerInvolvedTradeDeal='IQb',SetAgentDiplomacyShip='IIb',AbortActiveDiplomacyActionOperation='I',
 SetDiplomacyEventOperationAgent='QI',SetDiplomacyEventOperationOption='Is'}
-- The Lua globals a scope records instead of running (the globals are exchanged for the length of the stock function and
-- put back). Outside a scope they are whoever's they were: the UI guard refuses the inventory ones in a local phase, the
-- trade family takes the money ones. SetNPCBlackboard: the trader menu's SetNPCBlackboard(trader, '$TradeDone', true).
K.RECORDED={'AddInventory','RemoveInventory','TransferInventoryToPlayer','TransferPlayerInventoryTo','TransferPlayerMoneyTo','TransferMoneyToPlayer',
 'SetNPCBlackboard','AddLicence','StartDiplomacyActionOperation'}
K.READS={'GetPlayerInventory','HasAllResourcesToCraft','GetInventory'}   -- kept as they are for the apply; the first two answer per slot
-- Cargo and ammunition functions of the menus: the argument that says "virtual" (the trade menu's planning copy), and
-- AddAmmo's check-only argument. With one of them true the call runs here at once; without, it is the guard's.
K.VIRTUAL={AddCargo=4,RemoveCargo=4,AddAmmo=5,RemoveAmmo=5}
K.CHECK_ONLY={AddAmmo=4}
-- The slider's change of a planning copy, taken back (the trade menu's Confirm, X4LAN_UI_TRADE.plan_undo): the call that
-- undoes it, from what the change answered. AddCargo / AddAmmo answer the amount they added; RemoveCargo / RemoveAmmo
-- answer nothing, and the menu removes only what it has (its sliders stop at the amounts it shows).
function K.virtual_undo(name,args,answer)
 local added,asked=tonumber(answer),tonumber(args[3])
 if name=='AddCargo' and added and added>0 then return 'RemoveCargo',{args[1],args[2],added,true},4 end
 if name=='RemoveCargo' and asked and asked>0 then return 'AddCargo',{args[1],args[2],asked,true},4 end
 if name=='AddAmmo' and added and added>0 then return 'RemoveAmmo',{args[1],args[2],added,args[4],true},5 end
 if name=='RemoveAmmo' and asked and asked>0 then return 'AddAmmo',{args[1],args[2],asked,args[4],true},5 end
end
-- Each slider change of this client's planning copy goes on the replay session's ledger (R.plan_ledger) with its undo; the
-- trade family empties it at every SetVirtualCargoMode the menu sends and runs it backwards at a Confirm.
function K.plan_note(R,stock,gate,name,args,answer)
 local undo,uargs,n=K.virtual_undo(name,args,answer)
 if not undo or not stock[undo] then return end
 R.plan_ledger=R.plan_ledger or {}
 R.plan_ledger[#R.plan_ledger+1]=function()
  gate.ui_replay_bypass(1)
  local ok=pcall(stock[undo],unpack(uargs,1,n))
  gate.ui_replay_bypass(0)
  return ok
 end
end
K.TRADE_DONE='$TradeDone'
K.CRAFT_MAX=100000                     -- pieces in one craft click
K.NOTICE_TICKS=90
-- p: gate, C (ffi.C), ffi, env (the Lua globals), log, replay (the replay core's session: ctx, ops, extras), own_slot,
-- factions (factions mode), trade (the trade family is armed), mpp (missions per player: the slots' scopes), notify(text)
-- or nil, menus() -> the stock menu tables.
function K.session(p)
 local gate,C,env,log,R=p.gate,p.C,p.env,p.log,p.replay
 local core=assert(X4LAN_UI_REPLAY_CORE,'ui inventory: the replay core first')
 local S={captured=0,applied=0,skipped=0,refused=0,scopes=0,wrapped={},rows={},tick=0,reads=0,read_failures=0,known=0,known_applied=0,virtual=0,
  research_held=0,research_until=0,research_waits=0,research_redraws=0}
 local own_slot=p.own_slot or 1
 -- Stock functions, once per Lua state: the replay core's when it keeps them (the trade family wraps the money globals),
 -- else the global as it is now.
 local stock=env.X4LAN_UI_INVENTORY_STOCK
 if not stock then
  stock={}
  local kept=env.X4LAN_UI_REPLAY_STOCK or {}
  for _,name in ipairs(K.RECORDED) do stock[name]=kept[name] or env[name] end
  for _,name in ipairs(K.READS) do stock[name]=env[name] end
  stock.AddKnownItem=env.AddKnownItem
  stock.HasLicence=env.HasLicence
  for name in pairs(K.VIRTUAL) do stock[name]=env[name] end
  env.X4LAN_UI_INVENTORY_STOCK=stock
 end
 S.stock=stock
 local notice_at
 local function refuse(what,why)
  S.refused=S.refused+1
  log('UI_INVENTORY_REFUSED tick='..S.tick..' what='..tostring(what)..' why='..tostring(why))
  -- too many at once (13 Dec, the owner's seven blueprints): the replay's line for length, which says what to do
  local reason=tostring(why)
  if R.tell_length and core.LENGTH_WHY[reason] then return R.tell_length('inventory',what) end
  if p.notify and (not notice_at or S.tick-notice_at>=K.NOTICE_TICKS) then
   notice_at=S.tick
   pcall(p.notify,'Multiplayer: '..tostring(what)..' ('..tostring(why)..') is not shared yet - nothing happened.')
  end
 end
 local function local_phase() return not S.applying and not R.replaying and gate.ui_replay_local()==1 end
 -- The menus' reads of the player's inventory: this client's own slot's (slot 1: the stock functions as they are).
 local function own_player()
  local id=gate.ui_inventory_player and gate.ui_inventory_player(own_slot)
  return id and env.ConvertStringToLuaID(id) or nil
 end
 if stock.GetPlayerInventory and stock.GetInventory then
  env.GetPlayerInventory=own_slot==1 and stock.GetPlayerInventory or function(...)
   local player=local_phase() and own_player()
   if not player then return stock.GetPlayerInventory(...) end
   local ok,inventory=pcall(stock.GetInventory,player)
   if not ok or type(inventory)~='table' then S.read_failures=S.read_failures+1;return stock.GetPlayerInventory(...) end   -- X4's own answer
   S.reads=S.reads+1
   return inventory
  end
 end
 if stock.HasAllResourcesToCraft and stock.GetInventory then
  env.HasAllResourcesToCraft=own_slot==1 and stock.HasAllResourcesToCraft or function(entity,ware,amount,...)
   local player=entity==nil and local_phase() and own_player()
   if not player then return stock.HasAllResourcesToCraft(entity,ware,amount,...) end
   local ok,inventory=pcall(stock.GetInventory,player)
   if not ok or type(inventory)~='table' then S.read_failures=S.read_failures+1;return stock.HasAllResourcesToCraft(entity,ware,amount,...) end
   S.reads=S.reads+1
   for _,resource in ipairs(env.GetWareData(ware,'resources') or {}) do
    local item=inventory[resource.ware]
    if not item or (tonumber(item.amount) or 0)<resource.amount*(amount or 1) then return false end
   end
   return true
  end
 end
 -- The trade menu's sliders and the craft button's room check: X4's own function, here, now (the guard lets the probe's
 -- bypass through; nothing else runs inside these calls).
 for name,index in pairs(K.VIRTUAL) do
  if stock[name] then
   env[name]=function(...)
    if not local_phase() then return stock[name](...) end
    local check=K.CHECK_ONLY[name]
    if select(index,...)~=true and not (check and select(check,...)==true) then return stock[name](...) end   -- a real change: the guard's
    gate.ui_replay_bypass(1)
    local results=pack(pcall(stock[name],...))
    gate.ui_replay_bypass(0)
    S.virtual=S.virtual+1
    if not results[1] then error(results[2],0) end
    if R and select(index,...)==true and not (check and select(check,...)==true) then K.plan_note(R,stock,gate,name,pack(...),results[2]) end
    return unpack(results,2,results.n)
   end
  end
 end
 -- ---- capture ----
 local scope   -- the open click: {kind=, calls={{name, args...}}}
 local function record(name,...)
  scope.calls[#scope.calls+1]=pack(name,...)
 end
 -- The exports the native half recorded while the scope was open: "name<tab>argument...<newline>" rows, in call order.
 local function recorded_exports(rows,calls)
  for row in tostring(rows or ''):gmatch('[^\n]+') do
   local fields={}
   for field in (row..'\t'):gmatch('(.-)\t') do fields[#fields+1]=field end
   local name=fields[1]
   local spec=K.FFI[name]
   if spec and #fields==#spec+1 then
    local call={n=#spec+1,name}
    for i=1,#spec do
     local kind,text=spec:sub(i,i),fields[i+1]
     if kind=='I' then call[i+1]=core.object(env.ConvertStringTo64Bit(text),R.ctx) elseif kind=='q' then call[i+1]=tonumber(text)
     elseif kind=='b' then call[i+1]=text=='1' else call[i+1]=text end
    end
    calls[#calls+1]=call
   else log('UI_INVENTORY_EXPORT_ROW_IGNORED row='..tostring(name)) end
  end
 end
 local function push_encoded(kind,what,quiet,hex,why)
  if hex and gate.ui_replay_push(K.OP,string.format('%02x',K.KIND[kind])..hex)==1 then
   S.captured=S.captured+1
   if not quiet then log('UI_INVENTORY_CAPTURED kind='..kind..' what='..tostring(what)) end
   return true
  end
  if not quiet then refuse(what,hex and 'native' or why) end   -- native: UI_REPLAY_REFUSED_NATIVE says why
  return false
 end
 local function push(kind,args,n,what,quiet)
  return push_encoded(kind,what,quiet,core.encode_call(args,n,R.ctx,core.EVENT_FIT-1))   -- the kind byte + at most EVENT_FIT-1
 end
 -- The encyclopedia: a new entry of this client is an event, once (the menus and the HUD ask again and again).
 local known,known_count={},0
 if stock.AddKnownItem then
  env.AddKnownItem=function(library,item,...)
   if not local_phase() then return stock.AddKnownItem(library,item,...) end
   if type(library)~='string' or type(item)~='string' or select('#',...)>0 then return end
   local key=library..'/'..item
   if known[key] or known_count>=K.KNOWN_MAX or (own_slot~=1 and not p.mpp) then return end
   if push('known',{library,item},2,key,true) then known[key]=true;known_count=known_count+1;S.known=S.known+1 end
  end
 end
 -- Between the players' companies a licence counts as held. X4 gives licences by the standing with a company of its own; a
 -- player's company gives none, so at another player's wharf every ship and every part stood locked (row 334). Only what the
 -- pages show: X4 takes the order without asking for one, and at war a yard is not open to the other player at all.
 if stock.HasLicence and p.factions then
  env.HasLicence=function(holder,licence,issuer,...)
   local has=stock.HasLicence(holder,licence,issuer,...)
   if has==false and R.companies.is_company(holder) and R.companies.is_company(issuer) then return true end
   return has
  end
 end
 -- A craft click: the stock function removed the resources and added the product; the event is the product and the amount
 -- (the resources are the ware's own, read again at the apply).
 local function finish_craft(calls)
  for _,call in ipairs(calls) do
   if call[1]=='AddInventory' then return push('craft',{call[3],call[4]},2,'craft '..tostring(call[3])..' x'..tostring(call[4])) end
  end
 end
 -- A trader click: the price (positive: the player pays the trader's container), the wares each way, the trader's mark.
 local function finish_trade(calls)
  local trader,container,money,mark=nil,nil,0,false
  local wares={}
  for _,call in ipairs(calls) do
   local name=call[1]
   if name=='TransferPlayerMoneyTo' then money,container=money+call[2],call[3]
   elseif name=='TransferMoneyToPlayer' then money,container=money-call[2],call[3]
   elseif name=='AddPlayerMoney' then money=money-call[2]/100   -- a trader on the player's own station: the account itself (cents)
   elseif name=='TransferInventoryToPlayer' then wares[#wares+1]=call[2];wares[#wares+1]=call[3];trader=trader or call[4]
   elseif name=='TransferPlayerInventoryTo' then wares[#wares+1]=call[2];wares[#wares+1]=-call[3];trader=trader or call[4]
   elseif name=='SetNPCBlackboard' and call[3]==K.TRADE_DONE then mark=true;trader=trader or call[2] end
  end
  if #wares==0 and money==0 then return end
  if not trader then return refuse('inventory trade','no_trader') end
  trader,container=core.object(trader,R.ctx),core.object(container,R.ctx)   -- the menus pass this PC's numbers
  if #wares/2>K.TRADE_WARES_MAX then return refuse('inventory trade','too_many_wares') end
  -- Real ware IDs vary in length. Fit the final event (including both component references) and all its preceding
  -- parts BEFORE pushing any, reserving a byte in each for the inventory kind. Keep whole pairs in click order.
  local function encode_wares(args,n,first,last)
   for i=first,last do args[n+i-first+1]=wares[i] end
   return core.encode_call(args,n+last-first+1,R.ctx,core.EVENT_FIT-1)
  end
  local staged=math.max(0,#wares-2*K.TRADE_WARES)
  local final,why
  while true do
   final,why=encode_wares({trader,money,container,mark,staged/2},5,staged+1,#wares)
   if final then break end
   if why~='too_long' or staged==#wares then return refuse('inventory trade',why) end
   staged=staged+2
  end
  local parts,at={},1
  while at<=staged do
   local last=math.min(at+2*K.TRADE_WARES-1,staged)
   local hex
   while true do
    hex,why=encode_wares({at==1},1,at,last)
    if hex then break end
    if why~='too_long' or last==at+1 then return refuse('inventory trade',why) end
    last=last-2
   end
   parts[#parts+1]={hex=hex,count=(last-at+1)/2}
   at=last+1
  end
  for _,part in ipairs(parts) do
   if not push_encoded('trade_part','trade part wares='..part.count,false,part.hex) then return end
  end
  push_encoded('trade','trade wares='..(#wares/2)..' money='..tostring(money),false,final)
 end
 -- Blueprints or licences from a faction representative: the price (to the container, or from the account itself on the
 -- player's own station) and what was bought. Nothing recorded: the stock function found the money missing.
 local function finish_purchase(calls)
  local money,container,licences,blueprints=0,nil,{},{}
  for _,call in ipairs(calls) do
   local name=call[1]
   if name=='TransferPlayerMoneyTo' then money,container=money+call[2],call[3]
   elseif name=='AddPlayerMoney' then money=money-call[2]/100
   elseif name=='AddLicence' then
    if call[2]~='player' then return refuse('purchase','licence_holder') end
    licences[#licences+1]=call[3];licences[#licences+1]=call[4]
   elseif name=='LearnBlueprint' then blueprints[#blueprints+1]=call[2] end
  end
  if #licences==0 and #blueprints==0 then return end
  container=core.object(container,R.ctx)   -- the menu passes this PC's number
  if #licences>0 and #blueprints>0 then return refuse('purchase','mixed') end
  local items=#licences>0 and licences or blueprints
  local mode=#licences>0 and 'licence' or 'blueprint'
  local what='purchase '..mode..'s='..(#licences>0 and #licences/2 or #blueprints)..' money='..tostring(money)
  if #items>K.PURCHASE_ITEMS_MAX then return refuse(what,'too_many') end
  -- Many blueprints (or licences) in one Confirm do not fit one event (13 Dec: seven of them were refused as too_long).
  -- The final event takes what fits beside the price; the rest go ahead in parts, whole licence pairs, each fitted
  -- BEFORE any is pushed (a client queues events up to EVENT_FIT bytes, the kind byte included).
  local unit,limit=mode=='licence' and 2 or 1,core.EVENT_FIT-1
  local function final_from(first)
   local args,n={money,container,mode},3
   if first>1 then n=4;args[4]=first-1 end   -- the count of items that went ahead
   for i=first,#items do n=n+1;args[n]=items[i] end
   return core.encode_call(args,n,R.ctx,limit)
  end
  local first,final,why=1
  while true do
   final,why=final_from(first)
   if final then break end
   if (why~='too_long' and why~='count') or first>#items then return refuse(what,why) end
   first=first+unit
  end
  local parts,at={},1
  while at<first do
   local hex,last
   for upto=at+unit-1,first-1,unit do
    local args={mode..'_part',at==1}
    for i=at,upto do args[#args+1]=items[i] end
    local h=core.encode_call(args,#args,R.ctx,limit)
    if not h then break end
    hex,last=h,upto
   end
   if not hex then return refuse(what,'too_long') end
   parts[#parts+1]=hex
   at=last+1
  end
  for _,hex in ipairs(parts) do
   if not push_encoded('purchase','purchase part',true,hex) then return refuse(what,'native') end
  end
  push_encoded('purchase',what,false,final)
 end
 -- One recorded export is the whole click: its arguments are the event's.
 local function finish_export(kind,name)
  return function(calls)
   for _,call in ipairs(calls) do
    if call[1]==name then return push(kind,{unpack(call,2,call.n)},call.n-1,kind..' '..tostring(call[2])) end
   end
  end
 end
 -- A container's ware reservations as every client sees them: the reserving ship, the ware, the amount, the direction,
 -- and this client's own ID of the deal (decimal text). Supply reservations are not the player's to cancel.
 local function decimal(id) return (tostring(id):gsub('U?LL$','')) end
 local function reservations(container)
  local out={}
  local n=tonumber(C.GetNumContainerWareReservations2(container,false,false,true)) or 0
  if n<1 then return out end
  local buf=p.ffi.new('WareReservationInfo2[?]',n)
  n=tonumber(C.GetContainerWareReservations2(buf,n,container,false,false,true)) or 0
  for i=0,n-1 do
   if not buf[i].issupply then
    out[#out+1]={reserver=decimal(buf[i].reserverid),ware=p.ffi.string(buf[i].ware),amount=tonumber(buf[i].amount),
     buy=buf[i].isbuyreservation==true,deal=decimal(buf[i].tradedealid)}
   end
  end
  return out
 end
 local function finish_cancel_deal(calls)
  for _,call in ipairs(calls) do
   if call[1]=='CancelPlayerInvolvedTradeDeal' and call[4]==false then
    local container,deal=call[2],call[3]
    for _,r in ipairs(reservations(container)) do
     if r.deal==deal then
      return push('cancel_deal',{container,core.object(env.ConvertStringTo64Bit(r.reserver),R.ctx),r.ware,r.amount,r.buy},5,
       'cancel deal '..r.ware..' x'..tostring(r.amount))
     end
    end
    return refuse('cancel trade deal','deal_gone')
   end
  end
 end
 local finish={cancel_deal=finish_cancel_deal,craft=finish_craft,trade=finish_trade,purchase=finish_purchase,research=finish_export('research','StartResearch'),
  research_cancel=finish_export('research_cancel','ClearProductionItems'),terraform=finish_export('terraform','StartTerraformingProject'),
  terraform_abort=finish_export('terraform_abort','AbortActiveTerraformingProject')}
 -- Before a trader click runs: what this family cannot share yet is refused whole (the stock function does not run).
 local function trade_refusal(menu)
  if type(menu)~='table' then return nil end
  if p.factions and own_slot~=1 and not p.trade and not menu.islockbox then return 'needs_trade_family' end
 end
 function S.with_scope(menu,kind,what,orig,...)
  if not local_phase() or scope then return orig(...) end
  if own_slot~=1 and not p.mpp then return refuse(what,'needs_missions_per_player') end   -- no scope of its own for the slot
  if kind=='trade' then
   local why=trade_refusal(menu)
   if why then return refuse(what,why) end
  end
  if K.PLAYER_FACTION[kind] and p.factions and own_slot~=1 then
   if not (K.OWN_FACTION[kind] or (p.research_own and K.RESEARCH[kind])) then return refuse(what,'factions') end
   if not p.trade then return refuse(what,'needs_trade_family') end   -- the faction scope is the trade family's
  end
  scope={kind=kind,calls={}}
  S.scopes=S.scopes+1
  local saved={}
  for _,name in ipairs(K.RECORDED) do
   if env[name] then saved[name]=env[name];env[name]=function(...) return record(name,...) end end
  end
  if gate.ui_inventory_scope then gate.ui_inventory_scope(1) end   -- the exports of this click are recorded, not run
  -- A frame of ours stays under the stock function (the scope closes after it): X4's restricted functions check every
  -- frame (X4LAN_UI_REPLAY_CORE.RESTRICTED), so they answer the cover's value inside, and a menu whose redraw reads one
  -- (the player information's inventory page: OnlineGetUserItems) is drawn again by its own onUpdate instead (K.DEFER_REDRAW).
  local inside,redraw=env.X4LAN_RESTRICTED_INSIDE,nil
  env.X4LAN_RESTRICTED_INSIDE=true
  if type(menu)=='table' and K.DEFER_REDRAW[menu.name] and type(menu.refreshInfoFrame)=='function' and env.getElapsedTime then
   redraw=menu.refreshInfoFrame
   menu.refreshInfoFrame=function(...)
    if select('#',...)>0 then menu.refreshdata={...} end
    menu.refresh=env.getElapsedTime()-1
   end
  end
  local results=pack(pcall(orig,...))
  if redraw then menu.refreshInfoFrame=redraw end
  env.X4LAN_RESTRICTED_INSIDE=inside
  for name,f in pairs(saved) do env[name]=f end
  local done=scope;scope=nil
  local lost
  if gate.ui_inventory_scope then
   local rows,why=gate.ui_inventory_scope(0)
   if rows==nil then lost=why or 'lost' else recorded_exports(rows,done.calls) end
  end
  if lost then refuse(what,'exports_'..tostring(lost))   -- a call the record could not hold: nothing of the click is sent
  elseif results[1] then
   local sent=finish[kind](done.calls)
   -- the research menu waits for its own click's apply (K.RESEARCH_HOLD)
   if sent==true and (kind=='research' or kind=='research_cancel') and type(menu)=='table' and menu.name==K.RESEARCH_MENU and env.getElapsedTime then
    S.research_held=S.research_held+1
    S.research_until=env.getElapsedTime()+K.RESEARCH_HOLD
   end
  else log('UI_INVENTORY_SCOPE_ERROR what='..what..' error='..tostring(results[2])) end
  if not results[1] then error(results[2],0) end
  return unpack(results,2,results.n)
 end
 -- ---- player alerts and personnel (kinds 12, 13): the capture ----
 -- The stock menu declared them first in a game (its file loads with the UI); a type is declared here only when it is
 -- not known yet (a typedef of a struct again would be another type), the functions again are no error.
 for _,lines in ipairs({K.ALERT_CDEF,K.DIPLOMACY_CDEF}) do
  for _,line in ipairs(lines) do
   local name=line:match('}%s*([%w_]+);%s*$') or line:match('^typedef [%w_ ]+ ([%w_]+);$')
   if not (name and pcall(p.ffi.typeof,name)) then pcall(p.ffi.cdef,line) end
  end
 end
 S.alert_owners={}   -- X4's alert index + 1 -> the slot that made it (0: from the save, nobody's), alike on every client
 local function owners_text()
  local out={}
  for i=1,#S.alert_owners do out[i]=tostring(S.alert_owners[i]) end
  return table.concat(out,',')
 end
 -- The gate takes these kinds (an older gate stops a session at an event of a kind it does not know: refuse them here).
 local function kind_known(kind)
  local n=gate.ui_inventory_kinds and tonumber(gate.ui_inventory_kinds()) or 0
  return n>=K.KIND[kind]
 end
 -- A text as it is up to 64 characters (the codec's string), else as pieces of 64; nil when it is longer than K.ALERT_TEXT.
 local function pieces(text)
  text=tostring(text or '')
  if #text>K.ALERT_TEXT then return nil end
  if #text<=64 then return text end
  local out={}
  for at=1,#text,64 do out[#out+1]=text:sub(at,at+63) end
  return out
 end
 local function joined(t)
  if type(t)=='string' then return t end
  if type(t)~='table' then return nil end
  for i=1,#t do if type(t[i])~='string' then return nil end end
  return table.concat(t)
 end
 -- The kind's event, in parts when it is longer than one (K.ALERT_PART).
 local function push_parted(kind,args,n,what)
  local hex,why=core.encode_call(args,n,R.ctx,core.PART_DATA*core.PARTS_MAX)
  if not hex then return refuse(what,why) end
  local tag=string.format('%02x',K.KIND[kind])
  if #hex/2<=K.ALERT_PART+1 then
   if gate.ui_replay_push(K.OP,tag..hex)~=1 then return refuse(what,'native') end
  else
   local size=2*K.ALERT_PART
   for at=1,#hex,size do
    local head=at+size>#hex and core.PART_LAST or at==1 and core.PART_FIRST or core.PART_MORE
    if gate.ui_replay_push(K.OP,tag..string.format('%02x',head)..hex:sub(at,at+size-1))~=1 then return refuse(what,'native') end
   end
  end
  S.captured=S.captured+1
  log('UI_INVENTORY_CAPTURED kind='..kind..' what='..tostring(what))
  return true
 end
 -- The menu's list entry at X4's index (the rows it drew), or nil.
 local function drawn_alert(menu,index)
  for _,entry in ipairs(type(menu.playeralerts)=='table' and menu.playeralerts or {}) do
   if type(entry)=='table' and entry.index~=nil and tonumber(entry.index)==tonumber(index) then return entry end
  end
 end
 -- The menu's edited alert as the event's fields; nil and why when it does not travel.
 local function alert_fields(e)
  local function words(list)
   local out={}
   for _,w in ipairs(type(list)=='table' and list or {}) do out[#out+1]=tostring(w) end
   return table.concat(out,' ')
  end
  local spaces={}
  for i,space in ipairs(type(e.spaces)=='table' and e.spaces or {}) do
   if i>K.ALERT_SPACES then return nil,'spaces' end
   spaces[i]=space
  end
  local f={i=tonumber(e.interval) or 0,r=e.repeats==true,m=e.muted==true,s=spaces,
   c=pieces(words(e.objectclasses)),o=pieces(words(e.objectowners)),p=pieces(e.objectpurpose),d=pieces(e.objectidcode),
   n=pieces(e.name),t=pieces(e.message),u=pieces(e.soundid)}
  for _,key in ipairs(K.ALERT_TEXTS) do if not f[key] then return nil,'text' end end
  return f
 end
 -- A refresh the menu makes itself (its onUpdate): X4's restricted functions under a frame of ours (K.DEFER_REDRAW).
 local function redraw_later(menu,data)
  if type(menu)~='table' or not env.getElapsedTime then return end
  menu.refreshdata=data
  menu.refresh=env.getElapsedTime()-1
 end
 local function alert_allowed(what,kind)
  if own_slot~=1 and not p.mpp then refuse(what,'needs_missions_per_player');return false end
  if not kind_known(kind) then refuse(what,'needs_gate_kinds');return false end
  return true
 end
 -- One change of the list: {action, X4's index (0 for an add), the alert's name the player saw there, fields or nil}.
 local function push_alert(menu,action,index,seen,fields)
  return push_parted('alert',{action,index,seen,fields},4,'alert '..action..' '..tostring(index))
 end
 -- Scripted changes (native_gate_ui_replay_script: alert_add, alert_mute, ...): as the buttons, without the menu. e: the
 -- menu's edited alert for an add or an update. True when sent.
 function S.alert_script(action,index,seen,e)
  local what='script.alert_'..tostring(action)
  if not alert_allowed(what,'alert') then return false end
  local fields
  if e then
   local why
   fields,why=alert_fields(e)
   if not fields then refuse(what,why);return false end
  end
  return push_alert(nil,action,index,seen,fields)==true
 end
 local alert_wrap={}
 function alert_wrap.confirm(menu,orig,...)
  local e=menu.editedPlayerAlert
  if not local_phase() or type(e)~='table' then return orig(...) end
  local what=K.ALERT_MENU..'.buttonPlayerAlertConfirm'
  if not alert_allowed(what,'alert') then return end
  local fields,why=alert_fields(e)
  if not fields then return refuse(what,why) end
  local action,index,seen='add',0,''
  if e.index~=nil then
   local entry=drawn_alert(menu,e.index)
   action,index,seen='update',tonumber(e.index),entry and tostring(entry.name) or ''
  end
  if not push_alert(menu,action,index,seen,fields) then return end
  -- what the stock button does after X4's call (the list itself changes at the apply, on every client)
  if action=='add' then e.index=#(menu.playeralerts or {})+1 end
  if type(menu.empireData)=='table' and type(menu.empireData.mode)=='table' then menu.empireData.mode[3]=e;menu.empireData.mode[4]=nil end
  redraw_later(menu)
 end
 function alert_wrap.remove(menu,orig,...)
  local e=menu.editedPlayerAlert
  if not local_phase() or type(e)~='table' or e.index==nil then return orig(...) end
  local what=K.ALERT_MENU..'.buttonPlayerAlertRemove'
  if not alert_allowed(what,'alert') then return end
  local entry=drawn_alert(menu,e.index)
  if not push_alert(menu,'remove',tonumber(e.index),entry and tostring(entry.name) or '',nil) then return end
  menu.editedPlayerAlert={}
  if type(menu.empireData)=='table' and type(menu.empireData.mode)=='table' then menu.empireData.mode[4]=nil end
  redraw_later(menu)
 end
 -- The alert rows' mute icons are closures of the page (createEmpire): after the page is made, each such row's icon
 -- handler becomes ours (the stock one stays for outside a person's UI).
 function alert_wrap.rows(menu,orig,frame,...)
  -- a frame of ours stays under the stock function: X4's restricted functions answer the cover's value (core.held)
  local held=core.held(env,orig,frame,...)
  if not held[1] then error(held[2],0) end
  local results=pack(unpack(held,2,held.n))
  if type(frame)~='table' or type(frame.content)~='table' then return unpack(results,1,results.n) end
  for _,widget in ipairs(frame.content) do
   for _,row in ipairs(type(widget)=='table' and type(widget.rows)=='table' and widget.rows or {}) do
    local data=type(row)=='table' and row.rowdata
    local entry=type(data)=='table' and data[2]=='playeralert' and type(data[3])=='table' and data[3]
    local cell=entry and entry.index~=nil and row[3]
    local stock_click=type(cell)=='table' and type(cell.handlers)=='table' and cell.handlers.onClick
    if stock_click then
     cell.handlers.onClick=function(...)
      if not local_phase() then return stock_click(...) end
      local what=K.ALERT_MENU..'.mute'
      if not alert_allowed(what,'alert') then return end
      if push_alert(menu,entry.muted and 'unmute' or 'mute',tonumber(entry.index),tostring(entry.name),nil) then redraw_later(menu) end
     end
     S.alert_icons=(S.alert_icons or 0)+1
    end
   end
  end
  return unpack(results,1,results.n)
 end
 -- "Assign as pilot" of a crew member on a ship without a pilot: one event (ship, seed, post); on a ship with a pilot
 -- ("Promote to captain"): the same with K.ASSIGN_REPLACE, the post the old pilot holds.
 function alert_wrap.assign(menu,orig,ship,oldpilot,person,...)
  if not local_phase() or ship==nil or person==nil then return orig(ship,oldpilot,person,...) end
  local what=K.ALERT_MENU..'.buttonPersonnelReplacePilot'
  if not alert_allowed(what,'assign') then return false end
  local post=K.ASSIGN_POST
  if oldpilot~=nil then
   local ok,held=pcall(env.GetComponentData,oldpilot,'poststring')
   post=ok and type(held)=='string' and held~='' and held or K.ASSIGN_POST
  end
  if not C.CanControllableHaveControlEntity(ship,post) then return false end
  local seed=decimal(person)
  if not seed:match('^%d+$') then return refuse(what,'seed') or false end
  local args={core.object(ship,R.ctx),seed,post,oldpilot~=nil and K.ASSIGN_REPLACE or nil}
  if not push_parted('assign',args,#args,(oldpilot~=nil and 'replace ' or 'assign ')..seed) then return false end
  if type(menu.empireData)=='table' then menu.empireData.init=true end
  if type(menu.closeContextMenu)=='function' then pcall(menu.closeContextMenu) end
  if env.getElapsedTime then menu.refresh=env.getElapsedTime()+2;menu.refreshdata='reinitempire' end
 end
 local function wrap_alerts(menu)
  if S.wrapped.alerts then return end
  S.wrapped.alerts=true
  local count=0
  menu.x4lan_inventory_stock=menu.x4lan_inventory_stock or {}
  for name,how in pairs(K.ALERT_BUTTONS) do
   local orig=menu.x4lan_inventory_stock[name] or menu[name]
   if type(orig)=='function' then
    menu.x4lan_inventory_stock[name]=orig
    menu[name]=function(...) return alert_wrap[how](menu,orig,...) end
    count=count+1
   end
  end
  log('UI_INVENTORY_SCOPES menu='..menu.name..' alerts='..count)
 end
 -- ---- diplomacy (kind 15): the embassy's page ----
 local D={}
 S.diplomacy=D
 function D.text(v) return v~=nil and p.ffi.string(v) or '' end
 -- An ID as its decimal text, whatever form it came in; '0' is none.
 function D.plain(v)
  if v==nil then return '0' end
  if type(v)=='userdata' then v=env.ConvertIDTo64Bit(v) end
  if type(v)=='number' then return string.format('%.0f',v) end
  return decimal(v)
 end
 -- The same as the 64-bit value the event carries by its lasting name; nil for none.
 function D.id(v)
  local text=D.plain(v)
  if text=='0' then return nil end
  return p.ffi.new('UniverseID',env.ConvertStringTo64Bit(text))
 end
 -- One of X4's lists: `row` makes each entry while the buffer stands.
 function D.list(kind,count,fill,row,...)
  local out={}
  local n=tonumber(count(...)) or 0
  if n<1 then return out end
  local buf=p.ffi.new(kind..'[?]',n)
  n=tonumber(fill(buf,n,...)) or 0
  for i=0,n-1 do out[#out+1]=row(buf[i]) end
  return out
 end
 function D.agents() return D.list('UniverseID',C.GetNumDiplomacyAgents,C.GetDiplomacyAgents,D.plain) end
 -- The operations under way: the agent of each, and the action.
 function D.actions_running()
  return D.list('DiplomacyActionOperation',C.GetNumDiplomacyActionOperations,C.GetDiplomacyActionOperations,function(o)
   return {agent=D.plain(o.agentid),action=D.text(o.actionid)}
  end,true)
 end
 -- The events that wait for an agent or for an answer. An operation's number is each PC's own, so the wire names one by what
 -- every PC sees: when it began, which event it is, and its place among those alike.
 function D.events()
  local alike={}
  return D.list('DiplomacyEventOperation',C.GetNumDiplomacyEventOperations,C.GetDiplomacyEventOperations,function(o)
   local event,start=D.text(o.eventid),tonumber(o.starttime)
   local key=event..'@'..string.format('%.17g',start)
   alike[key]=(alike[key] or 0)+1
   return {id=o.id,event=event,start=start,nth=alike[key],agent=D.plain(o.agentid),option=D.text(o.option)}
  end,true)
 end
 -- One call of a click as the event's arguments.
 function D.encode(call)
  local name=call[1]
  if name=='StartDiplomacyActionOperation' then return {'start',call[2],D.id(call[3]),call[5],call[4]},5 end   -- action, agent, gift, parameters by name
  if name=='SetAgentDiplomacyShip' and call[4]~=true then return {'ship',D.id(call[2]),D.id(call[3])},3 end
  if name=='AbortActiveDiplomacyActionOperation' then return {'abort',D.id(call[2])},2 end
  if name=='SetDiplomacyEventOperationOption' then return {'option',D.id(call[2]),call[3]},3 end
  if name=='SetDiplomacyEventOperationAgent' then
   for _,o in ipairs(D.events()) do
    if D.plain(o.id)==call[2] then return {'agent',D.id(call[3]),o.start,o.event,o.nth},5 end
   end
   return nil,'event_gone'
  end
 end
 finish.diplomacy=function(calls)
  if #calls>0 and not kind_known('diplomacy') then return refuse('diplomacy','needs_gate_kinds') end
  -- In the page's order: Start takes its agent off an event first (an export: those stand behind the globals' calls in the
  -- list, whatever came first).
  local events={}
  for start=0,1 do
   for _,call in ipairs(calls) do
    if (call[1]=='StartDiplomacyActionOperation')==(start==1) then
     local args,n=D.encode(call)
     if not args and n then return refuse('diplomacy',n) end
     if args then events[#events+1]={args,n} end
    end
   end
  end
  for _,e in ipairs(events) do if push_parted('diplomacy',e[1],e[2],'diplomacy '..e[1][1])~=true then return end end
 end
 -- The drop-down of an agent's ship: a closure the page's function has just made.
 function D.ship_choice(menu,frame)
  for _,widget in ipairs(type(frame)=='table' and type(frame.content)=='table' and frame.content or {}) do
   for _,row in ipairs(type(widget)=='table' and type(widget.rows)=='table' and widget.rows or {}) do
    local cell=type(row)=='table' and row[1]
    local handlers=type(cell)=='table' and type(cell.handlers)=='table' and cell.handlers
    local chosen=handlers and handlers.onDropDownConfirmed
    if chosen then
     handlers.onDropDownConfirmed=function(...) return S.with_scope(menu,'diplomacy',K.DIPLOMACY_MENU..'.ship',chosen,...) end
    end
   end
  end
 end
 -- The page after an operation of the family ran: X4's own way of reading its lists again (updateData), and for the player
 -- who clicked the open event or agent too, which X4 draws anew at the click itself.
 function D.page(menu)
  local own=D.redraw=='own'
  D.redraw=nil
  menu.updateData=env.getElapsedTime()-1
  local mode=menu.contextMenuMode
  if not own or menu.userQuestionMode or (mode~='event' and mode~='agentdetails') then return end
  local held=core.held(env,function()
   menu.getData()
   local data=menu.contextMenuData or {}
   if mode=='event' and not (menu.eventoperationsByID or {})[tostring(data.id)] then return end
   if mode=='agentdetails' and not (menu.agents or {})[data.id] then return end
   menu.refreshContextFrame()
  end)
  if not held[1] then log('UI_INVENTORY_DIPLOMACY_PAGE error='..tostring(held[2])) end
 end
 function D.wrap(menu)
  local kept,count=menu.x4lan_inventory_stock,0
  for _,name in ipairs(K.DIPLOMACY_HQ) do
   local orig=kept[name] or menu[name]
   if type(orig)=='function' then
    kept[name]=orig
    menu[name]=function(...)
     -- a company without a headquarters has no store: X4's page reads one that is not there. Asked inside the company's
     -- own view and by the name it has on this page (S.own_faction: a page is drawn in the presentation scope, where
     -- x4lan_playerN is player 1's company): else X4 lists none and the page has the pocket alone (Start stays grey).
     if name=='getDiplomacyInventory' and D.own(own_slot)
      and not S.own_view(function() return D.store(own_slot,S.own_faction()) end) then
      return env.GetPlayerInventory()
     end
     D.lists_hqs=true
     local held=core.held(env,orig,...)
     D.lists_hqs=nil
     if not held[1] then error(held[2],0) end
     if name==K.DIPLOMACY_SHIP then D.ship_choice(menu,(...)) end
     return unpack(held,2,held.n)
    end
    count=count+1
   end
  end
  local update=kept.onUpdate or menu.onUpdate
  if type(update)=='function' and env.getElapsedTime then
   kept.onUpdate=update
   menu.onUpdate=function(...)
    if D.redraw then D.page(menu) end
    return update(...)
   end
   count=count+1
  end
  return count
 end
 -- After the apply of any slot's: every open page of the company is read again; the player who clicked is told of a refusal.
 function D.applied(slot,ok,what)
  D.redraw=(slot==own_slot or D.redraw=='own') and 'own' or 'other'
  if not ok and slot==own_slot and p.notify then
   pcall(p.notify,'Multiplayer: '..(K.DIPLOMACY_WHY[tostring(what)] or 'the embassy could not do that')..' - nothing happened.')
  end
 end
 -- The stock menus' buttons, wrapped once each menu exists (the rows look them up when they are drawn). The stock function
 -- stays with its menu, so a later session of the same Lua state wraps it and not the earlier session's wrapper.
 local function wrap_menus()
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   if type(menu)=='table' and menu.name==K.ALERT_MENU then wrap_alerts(menu) end
  end
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   local names=type(menu)=='table' and K.SCOPES[menu.name]
   if names and not S.wrapped[menu.name] then
    S.wrapped[menu.name]=true
    local count=0
    menu.x4lan_inventory_stock=menu.x4lan_inventory_stock or {}
    for name,kind in pairs(names) do
     local orig=menu.x4lan_inventory_stock[name] or menu[name]
     if type(orig)=='function' then
      menu.x4lan_inventory_stock[name]=orig
      local what=menu.name..'.'..name
      menu[name]=function(...) return S.with_scope(menu,kind,what,orig,...) end
      count=count+1
     end
    end
    -- The research menu's onUpdate waits while this client's own Start / Cancel is on its way (K.RESEARCH_HOLD). Helper
    -- looks the field up at every call (helper.lua's update handler), so the wrapper is what runs.
    local update=menu.x4lan_inventory_stock.onUpdate or menu.onUpdate
    if menu.name==K.RESEARCH_MENU and type(update)=='function' and env.getElapsedTime then
     menu.x4lan_inventory_stock.onUpdate=update
     menu.onUpdate=function(...)
      if S.research_held>0 then
       if env.getElapsedTime()<S.research_until then S.research_waits=S.research_waits+1;return end
       log('UI_INVENTORY_RESEARCH_HOLD tick='..S.tick..' released=cap held='..S.research_held)
       S.research_held=0
       menu.refresh=env.getElapsedTime()
      end
      return update(...)
     end
     count=count+1
    end
    if menu.name==K.DIPLOMACY_MENU then count=count+S.diplomacy.wrap(menu) end
    log('UI_INVENTORY_SCOPES menu='..menu.name..' functions='..count)
   end
  end
  local helper=env.Helper
  if type(helper)=='table' and not S.wrapped.Helper then
   S.wrapped.Helper=true
   local count=0
   helper.x4lan_inventory_stock=helper.x4lan_inventory_stock or {}
   for name,kind in pairs(K.HELPER_SCOPES) do
    local orig=helper.x4lan_inventory_stock[name] or helper[name]
    if type(orig)=='function' then
     helper.x4lan_inventory_stock[name]=orig
     helper[name]=function(...) return S.with_scope(nil,kind,'Helper.'..name,orig,...) end
     count=count+1
    end
   end
   -- Research per faction: the stock research menu lists "the player's" headquarters, Helper.ffiVLA(list, type,
   -- C.GetNumHQs, C.GetHQs, "player"), and takes its research modules from them. A client with its own faction asks for
   -- its own faction's, inside its faction view (S.own_view: X4 lists a faction's headquarters of the player kind only
   -- for the player faction of the moment). Every other list of the helper is as it was.
   -- One company with several headquarters: the menu starts a research in the first free room of its list, so the station
   -- of this client's own player ($X4LAN_HQ on the player's object, native_gate_hq_usual_way.xml) comes first.
   do
    local orig=helper.x4lan_inventory_stock.ffiVLA or helper.ffiVLA
    if type(orig)=='function' then
     helper.x4lan_inventory_stock.ffiVLA=orig
     pcall(p.ffi.cdef,'uint32_t GetNumHQs(const char* factionid);')
     helper.ffiVLA=function(result,vlatype,sizefn,listfn,...)
      local n=select('#',...)
      local hqs=n>=1 and select(n,...)=='player' and local_phase()
      if hqs then
       -- Told apart by their words (type and address), never by ==: for a compare X4's LuaJIT makes a pointer type of each
       -- C function, and when its table of types is full at the second one it reads the first from the table it has just
       -- given back: X4 ends (lua51_64.dll+5c8a3).
       local ok,same=pcall(function() local asked=tostring(sizefn)
        return asked==tostring(C.GetNumHQs) or S.diplomacy.lists_hqs and asked==tostring(C.GetNumDockedShips) end)
       hqs=ok and same
      end
      if not hqs then return orig(result,vlatype,sizefn,listfn,...) end
      if not (p.research_own and p.factions and own_slot~=1) then
       local found=pack(orig(result,vlatype,sizefn,listfn,...))
       if not S.diplomacy.lists_hqs then pcall(S.own_station_first,result) end
       return unpack(found,1,found.n)
      end
      local args={...};args[n]=S.own_faction()
      S.hq_lists=S.hq_lists+1
      if S.hq_lists==1 then log('UI_INVENTORY_HQ_LIST faction='..args[n]) end
      return S.own_view(function() return orig(result,vlatype,sizefn,listfn,unpack(args,1,n)) end)
     end
     count=count+1
    end
   end
   log('UI_INVENTORY_SCOPES menu=Helper functions='..count)
  end
 end
 -- ---- apply ----
 -- fn inside slot's scope (slot 1: the canonical player as it is): ok, what. A scope that cannot be entered or left stops
 -- the replay: the call never runs as slot 1's on some clients. Only a reading of every player's (the diplomacy's part of the
 -- receipt, a test's look) may find no scope: a player who does not stand yet (the first steps of a continued game) or any
 -- more is passed over, by every client in the same step.
 local function scoped(slot,fn,reading)
  if slot~=1 and gate.mpp_scope(slot)~=1 then
   if not reading then gate.ui_replay_fail('inventory_scope') end
   return false,'scope'
  end
  local results=pack(pcall(fn))
  if slot~=1 and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('inventory_leave') end
  if not results[1] then return false,'error:'..tostring(results[2]) end
  return unpack(results,2,results.n)
 end
 local function have(inventory,ware)
  local item=type(inventory)=='table' and inventory[ware]
  return type(item)=='table' and tonumber(item.amount) or 0
 end
 local function whole(v,low,high) return type(v)=='number' and v%1==0 and v>=low and v<=high end
 -- ---- hot join ----
 local function slot_player(slot)
  local id=gate.ui_inventory_player and gate.ui_inventory_player(slot)
  return id and env.ConvertStringToLuaID(id) or nil
 end
 -- The saver, at its save tick: "slot:ware*amount,...;slot:..." for slots 2..slots that hold something (read only).
 function S.join_state(slots)
  local parts={}
  for slot=2,slots or 0 do
   local player=slot_player(slot)
   if player then
    local ok,inventory=pcall(stock.GetInventory,player)
    local wares={}
    for ware,item in pairs(ok and type(inventory)=='table' and inventory or {}) do
     local amount=type(item)=='table' and tonumber(item.amount) or 0
     if type(ware)=='string' and ware:match('^[%w_]+$') and amount>=1 then wares[#wares+1]=ware..'*'..string.format('%.0f',amount) end
    end
    table.sort(wares)
    if #wares>0 then parts[#parts+1]=slot..':'..table.concat(wares,',') end
   end
  end
  -- the alerts' makers (display only; X4's list itself is in the save)
  for _,k in ipairs(S.alert_owners or {}) do
   if k~=0 then parts[#parts+1]='A:'..owners_text();break end
  end
  return table.concat(parts,';')
 end
 -- The joiner: what each slot's player holds in the session, given as soon as this client has that player entity.
 local pending
 function S.join_give()
  if not pending then return end
  local left=false
  for slot,wares in pairs(pending) do
   local player=slot_player(slot)
   if player then
    local _,now=pcall(stock.GetInventory,player)
    local given=0
    local ok,err=pcall(function()
     for i=1,#wares,2 do
      local missing=wares[i+1]-have(now,wares[i])
      if missing>0 then stock.AddInventory(player,wares[i],missing);given=given+1 end
     end
    end)
    pending[slot]=nil
    log('UI_INVENTORY_JOIN_GIVEN tick='..S.tick..' slot='..slot..' wares='..(#wares/2)..' given='..given..(ok and '' or ' error='..tostring(err)))
    if not ok and p.loud then p.loud('UI_INVENTORY_JOIN_FAILED','slot='..slot..' error='..tostring(err)) end
   else left=true end
  end
  if not left then pending=nil end
 end
 function S.join_restore(text)
  pending={}
  local slots=0
  for slot,list in tostring(text):gmatch('(%d+):([^;]*)') do
   local wares={}
   for ware,amount in list:gmatch('([%w_]+)%*(%d+)') do wares[#wares+1]=ware;wares[#wares+1]=tonumber(amount) end
   pending[tonumber(slot)]=wares;slots=slots+1
  end
  local owners=tostring(text):match('A:([%d,]*)')
  if owners then
   S.alert_owners={}
   for k in owners:gmatch('%d+') do S.alert_owners[#S.alert_owners+1]=tonumber(k) end
  end
  log('UI_INVENTORY_JOIN_STATE slots='..slots..' text='..tostring(text):sub(1,160))
  S.join_give()
 end
 -- The library beside it, own factions: a slot's own library (blueprints, research) is given ten ticks into the pilot window
 -- or fourteen ticks after its handover, and a joiner that comes later was there for neither (slot_given travels and says it
 -- was given). Until 26 Dec a third player's world parted in its first step (RSCH_2 in the receipt).
 -- The saver: "slot:blueprint,...|research,...|station:until ...;slot:..." in the library's own order (the receipt's hash goes
 -- by it). The third: the stations whose prices the company remembers (row 544), by the keys all PCs share; X4's save has them
 -- for player 1 alone.
 local function prices_of(slot)
  if not (gate.company_prices and gate.company_remembers) then return '' end
  local text,count=gate.company_prices(slot,1,1)
  local parts={text}
  for part=2,math.ceil(count/100) do parts[part]=(gate.company_prices(slot,part,1)) end
  return table.concat(parts,' ')
 end
 function S.library_state(slots)
  if not (p.factions and p.research_own and gate.research_list) then return '' end
  local parts={}
  for slot=2,slots or 0 do
   if slot_player(slot) then
    local blueprints,_,what=gate.research_list(slot,1)
    local research=gate.research_list(slot)
    if what~='blueprints' then blueprints='' end   -- a gate without the list answers as without the 1
    blueprints,research=tostring(blueprints or ''),tostring(research or '')
    local prices=prices_of(slot)
    if blueprints..research..prices~='' then parts[#parts+1]=slot..':'..blueprints..'|'..research..(prices~='' and '|'..prices or '') end
   end
  end
  return table.concat(parts,';')
 end
 local libraries
 -- The joiner, in its first tick or as soon as it has that slot's player entity: inside slot k's scope, as the start's kit
 -- (R.slot_library). A scope that does not open yet is asked again in the same tick's frame, before the receipt.
 function S.library_give()
  if not libraries then return end
  local left=false
  for slot=2,8 do
   local kit=libraries[slot]
   if kit and slot_player(slot) then
    local done=R.slot_library and R.slot_library(S.tick,slot,'join',kit) or 'no_ui_replay'
    if done~='no_scope' then libraries[slot]=nil end
    if done=='given' then
     if kit.prices and gate.mpp_scope(slot)==1 then
      local many=gate.company_remembers(slot,kit.prices)
      if gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
      log('UI_INVENTORY_JOIN_PRICES tick='..S.tick..' slot='..slot..' stations='..many)
     end
     if R.slot_known then R.slot_known(S.tick,slot,'join',kit.research) end
    elseif p.loud and not kit.told then
     kit.told=true
     p.loud('UI_INVENTORY_JOIN_LIBRARY','slot='..slot..' refused='..tostring(done))
    end
   end
   if libraries[slot] then left=true end
  end
  if not left then libraries=nil end
 end
 function S.library_restore(text)
  local function wares(list) local out={};for ware in list:gmatch('[%w_]+') do out[#out+1]=ware end;return out end
  libraries={}
  local slots=0
  for one in tostring(text):gmatch('[^;]+') do
   local slot,blueprints,research,prices=one:match('^(%d+):([^|]*)|([^|]*)|?(.*)$')
   if slot then
    libraries[tonumber(slot)]={blueprints=wares(blueprints),research=wares(research),prices=prices~='' and prices or nil};slots=slots+1
   end
  end
  log('UI_INVENTORY_JOIN_LIBRARY slots='..slots..' bytes='..#tostring(text))
  S.library_give()
 end
 -- A receipt's text: the same characters on every client (an error's text may name an address).
 local function plain(text) return (tostring(text):gsub('0x%x+','0x'):gsub('[^%w_=,.:%- ]','?'):sub(1,120)) end
 local function run_craft(slot,args,n)
  local ware,amount=args[1],args[2]
  if n~=2 or type(ware)~='string' or not whole(amount,1,K.CRAFT_MAX) then return false,'arguments' end
  return scoped(slot,function()
   local resources=env.GetWareData(ware,'resources')
   if type(resources)~='table' or #resources==0 then return false,'no_recipe' end
   if not stock.HasAllResourcesToCraft(nil,ware,amount) then return false,'resources' end
   -- Ammunition taken out of its bundle goes to the ship the player sits in: as the stock button, nothing when it has no room.
   local unbundle,component=env.GetWareData(ware,'isunbundleammo','component')
   if unbundle then
    local ship=C.GetPlayerOccupiedShipID()
    if ship~=0 and stock.AddAmmo(env.ConvertStringToLuaID(tostring(ship)),component,amount,true)~=amount then return false,'ammo_space' end
   end
   for _,resource in ipairs(resources) do stock.RemoveInventory(nil,resource.ware,amount*resource.amount) end
   stock.AddInventory(nil,ware,amount,true)
   return true,ware..'='..have(stock.GetPlayerInventory(),ware)
  end)
 end
 -- The wares a slot's trade_part events brought ahead of its trade event (ware, signed amount, ...), per slot.
 local staged={}
 local function ware_pairs(args,from,n)
  if (n-from+1)%2~=0 then return false end
  for i=from,n,2 do
   if type(args[i])~='string' or type(args[i+1])~='number' or args[i+1]%1~=0 or args[i+1]==0 then return false end
  end
  return true
 end
 local function run_trade_part(slot,args,n)
  if n<3 or type(args[1])~='boolean' or not ware_pairs(args,2,n) then return false,'arguments' end
  if args[1] or not staged[slot] then staged[slot]={} end
  local list=staged[slot]
  if (#list+n-1)/2>K.TRADE_WARES_MAX then staged[slot]=nil;return false,'too_many_wares' end
  for i=2,n do list[#list+1]=args[i] end
  return true,'staged='..(#list/2)
 end
 local function run_trade(slot,args,n)
  local trader,money,container,mark,ahead=args[1],args[2],args[3],args[4],args[5]
  -- A full queue can leave an unfinished click's parts. A self-contained trade does not claim any of them.
  local parts=ahead~=0 and staged[slot] or {}
  staged[slot]=nil
  if n<5 or trader==nil or type(money)~='number' or type(mark)~='boolean' or not whole(ahead,0,K.TRADE_WARES_MAX) or not ware_pairs(args,6,n) then
   return false,'arguments'
  end
  -- Its parts are the events right before it: a client that does not hold them all would trade something else.
  if #parts/2~=ahead then gate.ui_replay_fail('inventory_trade_parts');return false,'parts' end
  local wares={}
  for _,v in ipairs(parts) do wares[#wares+1]=v end
  for i=6,n do wares[#wares+1]=args[i] end
  -- The wares are there, on both sides, in the world of this tick.
  local ok,why=scoped(slot,function()
   local mine,theirs=stock.GetPlayerInventory(),stock.GetInventory(trader)
   local need_mine,need_theirs={},{}
   for i=1,#wares,2 do
    local ware,amount=wares[i],wares[i+1]
    if amount>0 then need_theirs[ware]=(need_theirs[ware] or 0)+amount else need_mine[ware]=(need_mine[ware] or 0)-amount end
   end
   for ware,amount in pairs(need_theirs) do if have(theirs,ware)<amount then return false,'trader_stock' end end
   for ware,amount in pairs(need_mine) do if have(mine,ware)<amount then return false,'player_stock' end end
   return true
  end)
  if not ok then return false,why end
  -- The price: the slot's faction pays or is paid (coop: the shared wallet).
  if money~=0 then
   local opened=p.trade and gate.ui_trade_scope(slot) or 0
   if opened<0 then return false,'no_faction' end
   local paid,result=pcall(function()
    if money>0 and (tonumber(env.GetPlayerMoney()) or 0)<money then return 'money' end
    if container==nil then C.AddPlayerMoney(-money*100)   -- a trader on the player's own station: the account itself
    elseif money>0 then stock.TransferPlayerMoneyTo(money,container)
    else stock.TransferMoneyToPlayer(-money,container) end
   end)
   if opened==1 and gate.ui_trade_scope_end()~=1 then gate.ui_replay_fail('inventory_trade_scope');return false,'scope' end
   if not paid then return false,'error:'..tostring(result) end
   if result then return false,result end
  end
  return scoped(slot,function()
   local left={}
   for i=1,#wares,2 do
    local ware,amount=wares[i],wares[i+1]
    if amount>0 then stock.TransferInventoryToPlayer(ware,amount,trader) else stock.TransferPlayerInventoryTo(ware,-amount,trader) end
   end
   if mark then stock.SetNPCBlackboard(trader,K.TRADE_DONE,true) end
   local mine=stock.GetPlayerInventory()
   for i=1,#wares,2 do left[#left+1]=wares[i]..'='..have(mine,wares[i]) end
   return true,table.concat(left,','):sub(1,100)
  end)
 end
 -- Dropped wares (captured natively): the amounts are still the slot's, then X4's own DropInventory for the slot's player.
 local drop_staged={}   -- slot -> {ware, amount, ...}: the wares of a long Drop ahead of its kind 3 event
 -- A part of a long Drop (kind 14, made natively): (first, ware, amount, ...); changes nothing until its final event.
 local function run_drop_part(slot,args,n)
  if n<3 or (n-1)%2~=0 or type(args[1])~='boolean' then drop_staged[slot]=nil;return false,'arguments' end
  local list=args[1] and {} or drop_staged[slot]
  if not list then return false,'orphan' end   -- the first part never came (the same on every client): its final one is refused
  if #list+n-1>2*K.DROP_WARES_MAX then drop_staged[slot]=nil;return false,'too_many' end
  for i=2,n,2 do
   if type(args[i])~='string' or not whole(args[i+1],1,2147483647) then drop_staged[slot]=nil;return false,'arguments' end
   list[#list+1]=args[i];list[#list+1]=args[i+1]
  end
  drop_staged[slot]=list
  return true,'staged='..(#list/2)
 end
 local function run_drop(slot,args,n)
  -- (lockbox, ware, amount, ...) or, after parts, (wares ahead, lockbox, ware, amount, ...): the staged wares come first
  local staged=drop_staged[slot]
  drop_staged[slot]=nil
  if type(args[1])=='number' then
   local ahead=args[1]
   if not whole(ahead,1,K.DROP_WARES_MAX) or not staged or #staged~=2*ahead then return false,'parts' end
   if n<4 or #staged+n-2>2*K.DROP_WARES_MAX then return false,'arguments' end
   local all={}   -- explicit places: the lockbox may be nil
   all[1]=args[2]
   for i=1,#staged do all[1+i]=staged[i] end
   for i=3,n do all[#staged+i-1]=args[i] end
   args,n=all,#staged+n-1
  end
  local lockbox=args[1]
  if n<3 or (n-1)%2~=0 or (lockbox~=nil and type(lockbox)~='string') then return false,'arguments' end
  for i=2,n,2 do if type(args[i])~='string' or not whole(args[i+1],1,2147483647) then return false,'arguments' end end
  return scoped(slot,function()
   local mine,need=stock.GetPlayerInventory(),{}
   for i=2,n,2 do need[args[i]]=(need[args[i]] or 0)+args[i+1] end
   for ware,amount in pairs(need) do if have(mine,ware)<amount then return false,'player_stock' end end
   local count=(n-1)/2
   local wares=p.ffi.new('UIWareAmount[?]',count)
   for i=1,count do wares[i-1].wareid=args[2*i];wares[i-1].amount=args[2*i+1] end   -- args keeps the strings alive
   local dropped=C.DropInventory(C.GetPlayerID(),lockbox,wares,count)
   local left={}
   mine=stock.GetPlayerInventory()
   for i=2,n,2 do left[#left+1]=args[i]..'='..have(mine,args[i]) end
   return dropped==true,(dropped==true and '' or 'x4_refused:')..table.concat(left,',')
  end)
 end
 -- What follows changes the player faction's own things: canonical (no slot scope), the slot's faction scope for money.
 -- own: the call is one a slot with its own faction makes for that faction (research, p.research_own).
 local function player_faction(slot,fn,own)
  if p.factions and slot~=1 and not (own and p.trade) then return false,'factions' end
  local opened=p.trade and gate.ui_trade_scope(slot) or 0
  if opened<0 then return false,'no_faction' end
  local results=pack(pcall(fn))
  if opened==1 and gate.ui_trade_scope_end()~=1 then gate.ui_replay_fail('inventory_trade_scope');return false,'scope' end
  if not results[1] then return false,'error:'..tostring(results[2]) end
  return unpack(results,2,results.n)
 end
 local function owned(id)
  local ok,own=pcall(env.GetComponentData,id,'isplayerowned')
  return ok and own==true
 end
 -- The slot's ship or station: factions mode, slots 2+: its own company's (owner x4lan_playerN; X4's isplayerowned names
 -- only the player faction there: cap2, 18 Dec, player 2's promote on its own ship was skipped not_owner); else the player's.
 local function slot_owned(slot,id)
  if not (p.factions and slot~=1) then return owned(id) end
  local ok,owner=pcall(env.GetComponentData,id,'owner')
  return ok and owner=='x4lan_player'..slot
 end
 -- A representative quotes one total. Another pilot can buy part of the selection before
 -- this click arrives. Check the same library as the menu, in the paying faction's scope,
 -- before granting anything. There are no individual prices with which to split a cart.
 -- With Dynamic Sector Loading the PCs hear of a blueprint or a licence some steps apart once the players have parted (p.apart):
 -- one would refuse and the other charge. From then on only the click itself is checked, which is the same on every PC.
 local function purchase_issue(holder,mode,items)
  local apart=p.apart and p.apart()
  local wanted={}
  if mode=='licence' then
   for i=1,#items,2 do
    local kind,issuer=items[i],items[i+1]
    wanted[issuer]=wanted[issuer] or {}
    if wanted[issuer][kind] then return 'duplicate_item' end
    wanted[issuer][kind]=true
    if not apart then
     local has=env.HasLicence(holder,kind,issuer)
     if has==nil then return 'library_unavailable' end
     if has then return 'known_licence' end
    end
   end
   return
  end
  for _,ware in ipairs(items) do
   if wanted[ware] then return 'duplicate_item' end
   wanted[ware]=true
  end
  if apart then return end
  -- The trader may never have opened on this client.
  if not pcall(p.ffi.typeof,'UIBlueprint') then
   p.ffi.cdef('typedef struct { const char* macro; const char* ware; const char* productionmethodid; } UIBlueprint;')
  end
  pcall(p.ffi.cdef,'uint32_t GetNumBlueprints(const char* set, const char* category, const char* macroname);')
  pcall(p.ffi.cdef,'uint32_t GetBlueprints(UIBlueprint* result, uint32_t resultlen, const char* set, const char* category, const char* macroname);')
  local count=tonumber(C.GetNumBlueprints('','',''))
  if not count or count<0 then return 'library_unavailable' end
  if count==0 then return end
  local known=p.ffi.new('UIBlueprint[?]',count)
  if tonumber(C.GetBlueprints(known,count,'','',''))~=count then return 'library_unavailable' end
  for i=0,count-1 do
   if known[i].ware==nil then return 'library_unavailable' end
   local ware=p.ffi.string(known[i].ware)
   if ware=='' then return 'library_unavailable' end
   if wanted[ware] then return 'known_blueprint' end
  end
 end
 local purchase_staged={}   -- slot -> {mode=, items...}: the parts of a purchase ahead of its final event
 local function run_purchase(slot,args,n)
  local part=args[1]=='blueprint_part' and 'blueprint' or args[1]=='licence_part' and 'licence' or nil
  if part then
   if n<3 or type(args[2])~='boolean' or (part=='licence' and (n-2)%2~=0) then return false,'arguments' end
   for i=3,n do if type(args[i])~='string' then return false,'arguments' end end
   if args[2] or not purchase_staged[slot] or purchase_staged[slot].mode~=part then purchase_staged[slot]={mode=part} end
   local list=purchase_staged[slot]
   if #list+n-2>K.PURCHASE_ITEMS_MAX then purchase_staged[slot]=nil;return false,'too_many' end
   for i=3,n do list[#list+1]=args[i] end
   return true,'staged='..#list
  end
  local money,container,mode=args[1],args[2],args[3]
  local ahead,from=0,4
  if type(args[4])=='number' then ahead,from=args[4],5 end
  -- A self-contained purchase claims no parts; one that names its parts needs all of them, alike on every client.
  local staged=ahead>0 and purchase_staged[slot] or {}
  purchase_staged[slot]=nil
  if type(money)~='number' or money<0 or (mode~='licence' and mode~='blueprint') or ahead%1~=0 or ahead<0
     or ahead>K.PURCHASE_ITEMS_MAX or (ahead==0 and n<from) or (mode=='licence' and (n-from+1+ahead)%2~=0) then return false,'arguments' end
  for i=from,n do if type(args[i])~='string' then return false,'arguments' end end
  if #staged~=ahead or (ahead>0 and staged.mode~=mode) then gate.ui_replay_fail('inventory_purchase_parts');return false,'parts' end
  local items={}
  for _,v in ipairs(staged) do items[#items+1]=v end
  for i=from,n do items[#items+1]=args[i] end
  -- the licences' holder: the player faction (coop, slot 1), else the slot's own faction (its company, factions mode)
  local holder=p.factions and slot~=1 and 'x4lan_player'..slot or 'player'
  return player_faction(slot,function()
   if (tonumber(env.GetPlayerMoney()) or 0)<money then return false,'money' end
   local checked,why=pcall(purchase_issue,holder,mode,items)
   if not checked or why then return false,checked and why or 'library_unavailable' end
   if mode=='licence' then for i=1,#items,2 do stock.AddLicence(holder,items[i],items[i+1]) end
   else for i=1,#items do C.LearnBlueprint(items[i]) end end
   if money>0 then
    if container==nil then C.AddPlayerMoney(-money*100) else stock.TransferPlayerMoneyTo(money,container) end
   end
   return true,mode..'s='..(mode=='licence' and #items/2 or #items)..' money='..tostring(money)
  end,p.research_own)
 end
 -- A module's production state as every client reads it at the apply ('-' unread).
 local function module_state(id)
  local ok,data=pcall(env.GetProductionModuleData,id)
  return ok and type(data)=='table' and data.state or '-'
 end
 -- What the company knows already ('known'), or has in work in another of its research rooms ('runs_elsewhere'): with two
 -- headquarters two players' menus offer the same thing in the same second, each for its own station, and X4 would run it twice
 -- (goods and time lost; the second end adds nothing). X4's menu reads the rooms the same way. nil: neither.
 local function research_taken(slot,ware)
  pcall(p.ffi.cdef,'uint32_t GetNumHQs(const char* factionid);')
  pcall(p.ffi.cdef,'uint32_t GetHQs(uint64_t* result, uint32_t resultlen, const char* factionid);')
  pcall(p.ffi.cdef,'uint32_t GetNumResearchModules(uint64_t containerid);')
  pcall(p.ffi.cdef,'uint32_t GetResearchModules(uint64_t* result, uint32_t resultlen, uint64_t containerid);')
  pcall(p.ffi.cdef,'bool HasResearched(const char* wareid);')
  if C.HasResearched(ware) then return 'known' end
  local faction=p.factions and slot~=1 and 'x4lan_player'..slot or 'player'
  local count=tonumber(C.GetNumHQs(faction)) or 0
  if count<2 then return nil end
  local stations=p.ffi.new('uint64_t[?]',count)
  for i=0,(tonumber(C.GetHQs(stations,count,faction)) or 0)-1 do
   local n=tonumber(C.GetNumResearchModules(stations[i])) or 0
   local rooms=p.ffi.new('uint64_t[?]',math.max(n,1))
   for j=0,(n>0 and tonumber(C.GetResearchModules(rooms,n,stations[i])) or 0)-1 do
    local ok,data=pcall(env.GetProductionModuleData,env.ConvertStringTo64Bit(tostring(rooms[j])))
    if ok and type(data)=='table' and data.blueprintware==ware and (data.state=='producing' or data.state=='waitingforresources') then
     return 'runs_elsewhere'
    end
   end
  end
  return nil
 end
 local function run_research(slot,args,n)
  if n~=2 or type(args[1])~='string' or args[2]==nil then return false,'arguments' end
  return player_faction(slot,function()
   if not owned(args[2]) then return false,'not_owner' end
   -- The stock menu offers a free module only, but two players' menus offer the same one: a Start of the shared
   -- headquarters' last free module by two players in the same second. X4's StartResearch puts the ware on the module
   -- whatever it holds, so the second would end the first one's research: it is skipped instead, alike everywhere.
   local state=module_state(args[2])
   if state~='empty' and state~='-' then return false,'busy_'..tostring(state) end
   local taken=research_taken(slot,args[1])
   if taken then
    log('UI_INVENTORY_RESEARCH_REFUSED slot='..slot..' tech='..args[1]..' why='..taken)
    return false,taken
   end
   C.StartResearch(args[1],args[2])
   return true,args[1]
  end,p.research_own)
 end
 local function run_research_cancel(slot,args,n)
  if n~=1 or args[1]==nil then return false,'arguments' end
  return player_faction(slot,function()
   if not owned(args[1]) then return false,'not_owner' end
   C.ClearProductionItems(args[1])
   return true,'cancelled'
  end,p.research_own)
 end
 local function run_terraform(slot,args,n)
  if n~=2 or args[1]==nil or type(args[2])~='string' then return false,'arguments' end
  return player_faction(slot,function()
   if not C.CanStartTerraformingProject(args[1],args[2]) then return false,'cannot_start' end
   C.StartTerraformingProject(args[1],args[2])
   return true,args[2]
  end,true)
 end
 local function run_terraform_abort(slot,args,n)
  if n~=1 or args[1]==nil then return false,'arguments' end
  return player_faction(slot,function()
   if not C.CanAbortActiveTerraformingProject(args[1]) then return false,'cannot_abort' end
   C.AbortActiveTerraformingProject(args[1])
   return true,'aborted'
  end,true)
 end
 -- An encyclopedia entry: the one library, whoever saw it.
 local function run_known(slot,args,n)
  if n~=2 or type(args[1])~='string' or type(args[2])~='string' then return false,'arguments' end
  stock.AddKnownItem(args[1],args[2])
  S.known_applied=S.known_applied+1
  return true,args[1]..'/'..args[2]
 end
 -- A cancelled trade deal: the reservation every client finds under the same description (the first one, in X4's order).
 local function run_cancel_deal(slot,args,n)
  local container,reserver,ware,amount,buy=args[1],args[2],args[3],args[4],args[5]
  if n~=5 or container==nil or reserver==nil or type(ware)~='string' or not whole(amount,0,4294967295) or type(buy)~='boolean' then
   return false,'arguments'
  end
  return player_faction(slot,function()
   if not slot_owned(slot,container) then return false,'not_owner' end
   local who=decimal(type(reserver)=='cdata' and reserver or env.ConvertIDTo64Bit(reserver))
   for _,r in ipairs(reservations(container)) do
    if r.reserver==who and r.ware==ware and r.amount==amount and r.buy==buy then
     local done=C.CancelPlayerInvolvedTradeDeal(container,env.ConvertStringTo64Bit(r.deal),false)
     return done==true,(done==true and '' or 'x4_refused:')..ware..' x'..tostring(amount)
    end
   end
   return false,'deal_gone'
  end,true)
 end
 -- ---- player alerts and personnel: the apply (every client, canonical: X4's own player's list) ----
 local function owners_changed()
  if gate.player_alert_owners then pcall(gate.player_alert_owners,owners_text()) end
 end
 -- X4's list now: {index (0-based), name, muted} per alert.
 local function alert_list()
  local n=tonumber(C.GetNumPlayerAlerts()) or 0
  local out={}
  if n<1 then return out end
  local counts=p.ffi.new('PlayerAlertCounts[?]',n)
  n=tonumber(C.GetPlayerAlertCounts(counts,n)) or 0
  local buf=p.ffi.new('PlayerAlertInfo2[?]',n)
  local keep={}
  for i=0,n-1 do
   local m=tonumber(counts[i].numspaces) or 0
   keep[i+1]=p.ffi.new('UniverseID[?]',math.max(m,1))
   buf[i].numspaces=m;buf[i].spaceids=keep[i+1]
  end
  n=tonumber(C.GetPlayerAlerts2(buf,n)) or 0
  for i=0,n-1 do
   out[#out+1]={index=tonumber(buf[i].index),name=buf[i].name~=nil and p.ffi.string(buf[i].name) or '',muted=buf[i].muted==true}
  end
  return out
 end
 -- The owners follow X4's list: one per alert, the save's alerts nobody's.
 local function owners_fit(count)
  while #S.alert_owners<count do S.alert_owners[#S.alert_owners+1]=0 end
  while #S.alert_owners>count do S.alert_owners[#S.alert_owners]=nil end
 end
 local function fields_ok(f)
  if type(f)~='table' or type(f.i)~='number' or f.i<0 or f.i>K.ALERT_INTERVAL_MAX or type(f.r)~='boolean'
   or type(f.m)~='boolean' or type(f.s)~='table' or #f.s>K.ALERT_SPACES then return false end
  for _,key in ipairs(K.ALERT_TEXTS) do
   local text=joined(f[key])
   if not text or #text>K.ALERT_TEXT then return false end
  end
  return true
 end
 local function alert_struct(f,index)
  local a=p.ffi.new('PlayerAlertInfo2')
  local keep={}
  a.index=index or 0;a.interval=f.i;a.repeats=f.r;a.muted=f.m
  a.numspaces=#f.s
  keep.spaces=p.ffi.new('UniverseID[?]',math.max(#f.s,1))
  for i,space in ipairs(f.s) do keep.spaces[i-1]=type(space)=='string' and env.ConvertStringTo64Bit(space) or space end
  a.spaceids=keep.spaces
  for key,field in pairs(K.ALERT_FIELD) do
   local text=joined(f[key])
   keep[field]=p.ffi.new('char[?]',#text+1,text)
   a[field]=keep[field]
  end
  return a,keep
 end
 local function alerts_redraw()
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   if type(menu)=='table' and menu.name==K.ALERT_MENU and menu.infoFrame and not menu.refresh then redraw_later(menu,menu.refreshdata) end
  end
 end
 local function run_alert(slot,args,n)
  local action,index,seen,f=args[1],args[2],args[3],args[4]
  if n~=4 or not K.ALERT_ACTIONS[action] or type(index)~='number' or index%1~=0 or index<0 or type(seen)~='string' then return false,'arguments' end
  if (action=='add' or action=='update') and not fields_ok(f) then return false,'arguments' end
  local list=alert_list()
  owners_fit(#list)
  local entry
  if action~='add' then
   entry=list[index+1]
   -- the alert the player saw at that index: another change came first (an earlier event of any slot), nothing runs
   if not entry or entry.index~=index or entry.name~=seen then return false,'alert_moved' end
  end
  local ok,err=pcall(function()
   if action=='add' then
    local a,keep=alert_struct(f,0)
    C.AddPlayerAlert2(a);local _=keep
   elseif action=='update' then
    local a,keep=alert_struct(f,index)
    C.UpdatePlayerAlert2(a);local _=keep
   elseif action=='remove' then C.RemovePlayerAlert(index)
   elseif action=='mute' then C.MutePlayerAlert(index)
   else C.UnmutePlayerAlert(index,false) end
  end)
  if not ok then return false,'error:'..tostring(err) end
  local after=#alert_list()
  if action=='add' and after==#list+1 then S.alert_owners[after]=slot
  elseif action=='remove' and after==#list-1 then table.remove(S.alert_owners,index+1) end
  owners_fit(after)
  owners_changed()
  alerts_redraw()
  return true,action..' '..(action=='add' and after-1 or index)..' alerts='..after
 end
 -- A person's seed (decimal text) as the exact unsigned 64-bit value the stock button hands X4 (a number would round).
 local function seed64(text)
  local v=p.ffi.new('uint64_t',0)
  for digit in text:gmatch('%d') do v=v*10+tonumber(digit) end
  return v
 end
 -- A crew member made the pilot of a ship of the slot's faction (coop: the player faction; factions: its own company).
 local function run_assign(slot,args,n)
  local ship,seed,post=args[1],args[2],args[3]
  local replace=n==4 and args[4]==K.ASSIGN_REPLACE
  if (n~=3 and not replace) or ship==nil or type(seed)~='string' or not seed:match('^%d+$') or type(post)~='string' or not post:match('^[%w_]+$') then return false,'arguments' end
  return player_faction(slot,function()
   if not slot_owned(slot,ship) then return false,'not_owner' end
   if not C.CanControllableHaveControlEntity(ship,post) then return false,'no_post' end
   if replace then
    -- the ship's pilot of this tick (the same on every client); MD dismisses it and seats the person
    local ok,old=pcall(env.GetComponentData,ship,'assignedaipilot')
    if not ok or not old then return false,'no_pilot' end
    C.SignalObjectWithNPCSeed(env.ConvertIDTo64Bit(old),'npc__control_dismissed',seed64(seed),ship)
    alerts_redraw()
    return true,'replace '..post..' '..seed
   end
   local npc=C.CreateNPCFromPerson(seed64(seed),ship)
   if npc==nil or tonumber(npc)==0 then return false,'no_person' end
   if not C.SetEntityToPost(ship,npc,post) then return false,'x4_refused:'..post end
   local signal=(env.X4LAN_UI_REPLAY_STOCK or {}).SignalObject or env.SignalObject
   signal(env.ConvertStringTo64Bit(decimal(npc)),'npc_state_reinit')
   alerts_redraw()
   return true,post..' '..seed
  end,true)
 end
 -- ---- diplomacy: the apply (every client, in the slot's faction scope) ----
 -- The company's agent `v`: its ID and its place in X4's list (the same everywhere); nil when it is not the company's.
 function D.agent(v)
  local id=D.plain(v)
  for at,agent in ipairs(D.agents()) do if agent==id then return D.id(id),at end end
 end
 -- What holds an agent: 'busy' with an operation or an answered event, 'event' with one that still waits, nil free.
 function D.held_by(agent)
  local id=D.plain(agent)
  for _,o in ipairs(D.actions_running()) do if o.agent==id then return 'busy' end end
  for _,o in ipairs(D.events()) do if o.agent==id then return o.option~='' and 'busy' or 'event' end end
 end
 -- Why the page would not offer this agent (nil: it would): no ship, or hurt in an earlier operation.
 function D.unfit(agent)
  if D.plain(C.GetAgentDiplomacyShip(agent))=='0' then return 'no_ship' end
  local healed=tonumber(env.GetNPCBlackboard(env.ConvertStringToLuaID(D.plain(agent)),'$diplomacy_injury_endtime')) or -1
  if healed>=0 and healed>=C.GetCurrentGameTime() then return 'injured' end
 end
 function D.ware_list(count,fill,...)
  return D.list('UIWareAmount',function() return count end,fill,function(w) return {D.text(w.wareid),tonumber(w.amount)} end,...)
 end
 -- Slot k's own company, as X4 names it; nil: the player faction (player 1, one shared company).
 function D.own(slot) return p.factions and slot~=1 and 'x4lan_player'..slot or nil end
 -- The person who keeps the headquarters' own wares (X4's player.headquarters.defencenpc), or nil. faction: the company's
 -- name where it is asked, on a page; without it its name in a step.
 function D.store(slot,faction)
  local hq=D.list('UniverseID',C.GetNumHQs,C.GetHQs,D.plain,faction or D.own(slot) or 'player')[1]
  local ok,npc=pcall(env.GetComponentData,hq and env.ConvertStringToLuaID(hq),'defencenpc')
  return hq and ok and npc or nil
 end
 -- The wares a start or an answer costs ({ware,amount} in X4's order). X4's script takes them from the headquarters' store
 -- first and the rest from its one player, who is player 1 on every PC: so for players 2..N what the store lacks goes into
 -- it from the player who clicked, before X4's call. All or nothing: why not, or nil and what takes it back. With a company of
 -- their own the script's step is that player's and takes the rest from their pocket itself, as from player 1's.
 -- paid: what this step's earlier clicks cost, in {ware=amount} (D.cost).
 function D.wares(slot,need,paid)
  local store,moves=D.store(slot),{}
  local there=store and stock.GetInventory(store) or {}
  local itself=slot==1 or D.own(slot)~=nil
  local ok,why=(D.own(slot) and function(_,fn) return fn() end or scoped)(slot,function()   -- own: its scope is open (run_diplomacy)
   local mine=stock.GetPlayerInventory()
   for _,w in ipairs(need) do
    local left=have(there,w[1])-(paid[w[1]] or 0)   -- below 0: player 1's own pocket pays for a click before this one
    local short=w[2]-(itself and left or math.max(0,left))
    if short>0 then
     if have(mine,w[1])<short then return false,'wares' end
     moves[#moves+1]={w[1],short}
    end
   end
   return true
  end)
  if not ok then return why end
  if itself then moves={} end   -- the script takes them from the player whose step it is
  local function move(from,to)
   for _,m in ipairs(moves) do from(m[1],m[2]) end
   for _,m in ipairs(moves) do to(m[1],m[2]) end
  end
  local function of_slot(call) return function(ware,amount) scoped(slot,function() call(nil,ware,amount);return true end) end end
  if #moves>0 then move(of_slot(stock.RemoveInventory),function(ware,amount) stock.AddInventory(store,ware,amount) end) end
  return nil,function()
   if #moves>0 then move(function(ware,amount) stock.RemoveInventory(store,ware,amount) end,of_slot(stock.AddInventory)) end
  end
 end
 -- Influence and money, then the wares: as D.wares. X4's script takes the price behind this step, so what an earlier click of
 -- the same step costs is counted here: two players may click in one step.
 function D.cost(slot,influence,price,need)
  local now=C.GetCurrentGameTime()
  local purse=D.own(slot) or 'player'
  if not D.paid or D.paid.at~=now then D.paid={at=now} end
  D.paid[purse]=D.paid[purse] or {influence=0,money=0,wares={}}
  local paid=D.paid[purse]
  if (tonumber(C.GetPlayerInfluence()) or 0)-paid.influence<influence then return 'influence' end
  if (tonumber(env.GetPlayerMoney()) or 0)-paid.money<price then return 'money' end
  local why,back=D.wares(slot,need,paid.wares)
  if why then return why end
  local function book(sign)
   paid.influence,paid.money=paid.influence+sign*influence,paid.money+sign*price
   for _,w in ipairs(need) do paid.wares[w[1]]=(paid.wares[w[1]] or 0)+sign*w[2] end
  end
  book(1)
  return nil,function() book(-1);back() end
 end
 D.run={}
 -- A diplomatic action: what the page asks before it offers the button is asked again of this tick's world.
 function D.run.start(slot,args,n)
  local action,gift,params=args[2],args[4],args[5]
  if n~=5 or type(action)~='string' or type(gift)~='string' or type(params)~='table' then return false,'arguments' end
  local agent,at=D.agent(args[3])
  if not agent then return false,'no_agent' end
  local why=D.held_by(agent) and 'busy' or D.unfit(agent)
  if why then return false,why end
  local info=D.list('DiplomacyActionInfo',C.GetNumDiplomacyActions,C.GetDiplomacyActions,function(a)
   return D.text(a.id)==action and {influence=tonumber(a.influencerequirement),price=tonumber(a.price),wares=tonumber(a.numwarerequirements),
    faction_of=tonumber(a.exclusivefactionparamidx),price_by=tonumber(a.warecostscaleparamidx),hidden=a.hidden==true} or false
  end)
  local known
  for _,a in ipairs(info) do known=a or known end
  if not known or known.hidden then return false,'no_action' end
  local targets=env.GetDiplomaticActionTargetParameters(action) or {}
  for _,target in ipairs(targets) do if params[target.name]==nil then return false,'arguments' end end
  local faction,by=targets[known.faction_of],targets[known.price_by]
  faction=faction and faction.type=='object' and env.GetComponentData(params[faction.name],'owner') or ''
  if by and by.type=='ware' then known.price=tonumber(C.GetDiplomacyActionMoneyCost(action,params[by.name])) end
  if C.GetDiplomacyActionCooldownEndTime(action,faction,false)>=0 then return false,'cooldown' end
  if not C.CanStartDiplomacyAction(action,faction) then return false,'not_now' end
  local need=D.ware_list(known.wares,C.GetDiplomacyActionWares,action)
  if gift~='' then
   local same
   for _,w in ipairs(need) do if w[1]==gift then w[2]=w[2]+1;same=true end end
   if not same then need[#need+1]={gift,1} end
  end
  local back
  why,back=D.cost(slot,known.influence,known.price,need)
  if why then return false,why end
  if stock.StartDiplomacyActionOperation(action,env.ConvertStringToLuaID(D.plain(agent)),params,gift)==nil then back();return false,'x4_refused' end
  return true,'start '..action..' agent='..at
 end
 function D.run.abort(slot,args,n)
  local agent,at=D.agent(args[2])
  if n~=2 or not agent then return false,n~=2 and 'arguments' or 'no_agent' end
  local id,running=D.plain(agent)
  for _,o in ipairs(D.actions_running()) do running=running or o.agent==id and o.action end
  if not running then return false,'no_operation' end
  C.AbortActiveDiplomacyActionOperation(agent)
  return true,'abort '..running..' agent='..at
 end
 -- A ship for an agent, or none. A player's own ship stays the player's: every PC knows each player by it.
 function D.run.ship(slot,args,n)
  local agent,at=D.agent(args[2])
  if n~=3 or not agent then return false,n~=3 and 'arguments' or 'no_agent' end
  if D.held_by(agent)=='busy' then return false,'busy' end
  local ship=D.id(args[3])
  if ship then
   for k=1,8 do if R.companies and R.companies.slot_ship(k)==D.plain(ship) then return false,'players_ship' end end
  end
  if not C.SetAgentDiplomacyShip(agent,ship or 0,true) then return false,'x4_refused' end
  return C.SetAgentDiplomacyShip(agent,ship or 0,false)==true,'ship '..(ship and 'given' or 'none')..' agent='..at
 end
 -- An agent for an event that waits, or none.
 function D.run.agent(slot,args,n)
  if n~=5 or type(args[3])~='number' or type(args[4])~='string' or type(args[5])~='number' then return false,'arguments' end
  local found
  for _,o in ipairs(D.events()) do
   if o.start==args[3] and o.event==args[4] and o.nth==args[5] and o.option=='' then found=o end
  end
  if not found then return false,'event_gone' end
  local agent,at=nil,0
  if args[2]~=nil then
   agent,at=D.agent(args[2])
   if not agent then return false,'no_agent' end
   local why=found.agent~=D.plain(agent) and D.held_by(agent) and 'busy' or D.unfit(agent)
   if why then return false,why end
  end
  C.SetDiplomacyEventOperationAgent(found.id,agent or 0)
  return true,'agent '..found.event..' agent='..at
 end
 -- The answer to an event, by the agent who has it.
 function D.run.option(slot,args,n)
  local agent,at=D.agent(args[2])
  if n~=3 or type(args[3])~='string' or not agent then return false,(n~=3 or type(args[3])~='string') and 'arguments' or 'no_agent' end
  local id,event,option=D.plain(agent)
  for _,o in ipairs(D.events()) do if o.agent==id and o.option=='' then event=event or o.event end end
  if not event then return false,'event_gone' end
  local count=0
  D.list('DiplomacyEventInfo',C.GetNumDiplomacyEvents,C.GetDiplomacyEvents,function(e)
   if D.text(e.id)==event then count=tonumber(e.numoptions) end
   return true
  end)
  D.list('DiplomacyEventOptionInfo',function() return count end,C.GetDiplomacyEventOptions,function(o)
   if D.text(o.id)==args[3] then
    option={influence=tonumber(o.influencerequirement),price=tonumber(o.price),wares=tonumber(o.numwarerequirements)}
   end
   return true
  end,event)
  if not option then return false,'no_option' end
  local why=D.cost(slot,option.influence,option.price,D.ware_list(option.wares,C.GetDiplomacyEventOptionWares,event,args[3]))
  if why then return false,why end
  C.SetDiplomacyEventOperationOption(agent,args[3])
  return true,'option '..event..'='..args[3]..' agent='..at
 end
 local function run_diplomacy(slot,args,n)
  local run=type(args[1])=='string' and D.run[args[1]]
  if not run then return false,'arguments' end
  if not D.own(slot) then return player_faction(slot,function() return run(slot,args,n) end) end
  -- A company of its own: X4 tells its script of a start inside the call itself. In slot k's scope with the generation open
  -- the script's step, and all it makes later, is slot k's: company, headquarters, purse, pocket and influence are k's own.
  if not gate.mpp_generate then return false,'needs_missions_per_player' end
  return scoped(slot,function()
   if gate.mpp_generate(slot)~=1 then return false,'scope' end
   local results=pack(pcall(run,slot,args,n))
   gate.mpp_generate(0)
   if not results[1] then error(results[2],0) end
   return unpack(results,2,results.n)
  end)
 end
 -- The receipt's part, every 60 steps: each company's influence, agents and what is under way, as this client's world has it. A
 -- part only once somebody has any.
 function D.receipt(slots)
  local parts,any={},false
  local function read(slot)
   local influence,agents=tonumber(C.GetPlayerInfluence()) or 0,D.agents()
   local ships=0
   for _,id in ipairs(agents) do if D.plain(C.GetAgentDiplomacyShip(D.id(id)))~='0' then ships=ships+1 end end
   any=any or influence~=0 or #agents>0
   parts[#parts+1]=slot..':'..influence..'/'..#agents..'/'..ships..'/'..#D.actions_running()..'/'..#D.events()
   return true
  end
  read(1)
  for k=2,p.factions and slots or 1 do
   local ok,why=scoped(k,function() return read(k) end,true)
   if not ok then parts[#parts+1]=k..':'..(why=='scope' and 'away' or 'error') end
  end
  return any and '|DIPLO_1:'..table.concat(parts,';') or ''
 end
 -- Scripted clicks (K.SCRIPT_OPS 'diplomacy'): the calls the page's buttons make, inside a scope as they are.
 function D.script(e,tools)
  local verb=e[3]
  local function agent(at) return D.agents()[at] or '0' end
  local function u64(text) return D.id(text) or 0 end
  if verb=='agent' or verb=='option' or verb=='abort' or verb=='ship' or verb=='start' then
   S.script_scope('diplomacy',function()
    if verb=='start' then
     local params={}
     for name,value in pairs(e[6] or {}) do   -- an object: {its saved ID}, or {'hq', a faction}
      if type(value)=='table' then
       local object=value[1]=='hq' and D.list('UniverseID',C.GetNumHQs,C.GetHQs,D.plain,value[2])[1] or D.plain(tools.saved_id(value[1]))
       value=env.ConvertStringToLuaID(object)
      end
      params[name]=value
     end
     env.StartDiplomacyActionOperation(e[4],env.ConvertStringToLuaID(agent(e[5])),params,e[7] or '')
    elseif verb=='abort' then C.AbortActiveDiplomacyActionOperation(u64(agent(e[4])))
    elseif verb=='ship' then C.SetAgentDiplomacyShip(u64(agent(e[4])),e[5] and u64(tools.ship_id(e[5])) or 0,false)
    elseif verb=='option' then C.SetDiplomacyEventOperationOption(u64(agent(e[4])),e[5])
    else
     local o=D.events()[e[4]]
     if o then C.SetDiplomacyEventOperationAgent(o.id,e[5] and u64(agent(e[5])) or 0) end
    end
   end)
   return 'diplomacy '..verb
  end
  error('ui replay script: no such diplomacy step '..tostring(verb))
 end
 -- Read only: what the page would show of the company whose scope is open. Test runs with a company each: every client looks for
 -- every player, every 20 steps (D.glance), and tells its own player's. A look that opened player 2's scope on player 2's
 -- PC alone made the counters of the scopes differ between the PCs (dip-own-0297d4, 29 Dec).
 D.K_GLANCE=20
 function D.glance(slots,tick)
  D.seen={}
  for k=2,slots do scoped(k,function() D.seen[k]=D.shown(k)..' as_of='..tick;return true end,true) end
 end
 function D.look() return D.own(own_slot) and (D.seen and D.seen[own_slot] or 'diplomacy not_looked_yet') or D.shown(own_slot) end
 function D.shown(slot)
  local agents,place,out={},{},{}
  for at,id in ipairs(D.agents()) do place[id]=at;agents[at]=at..(D.plain(C.GetAgentDiplomacyShip(D.id(id)))=='0' and ':no_ship' or ':ship') end
  out[1]='agents='..table.concat(agents,',')
  local running,events,wares={},{},{}
  for _,o in ipairs(D.actions_running()) do running[#running+1]=o.action..'@'..tostring(place[o.agent]) end
  for _,o in ipairs(D.events()) do events[#events+1]=o.event..'@'..tostring(place[o.agent] or 0)..'='..(o.option=='' and '-' or o.option) end
  local store=D.store(slot)
  for ware,item in pairs(store and stock.GetInventory(store) or {}) do wares[#wares+1]=ware..'*'..string.format('%.0f',tonumber(item.amount) or 0) end
  table.sort(wares)
  out[2]='running='..table.concat(running,',')
  out[3]='events='..table.concat(events,',')
  out[4]='influence='..tostring(tonumber(C.GetPlayerInfluence()))..' store='..(store and table.concat(wares,',') or 'none')
  out[5]='money='..string.format('%.0f',tonumber(env.GetPlayerMoney()) or 0)
  return 'diplomacy '..table.concat(out,' ')
 end
 S.alert_list=alert_list
 local run={run_craft,run_trade,run_drop,run_purchase,run_research,run_research_cancel,run_terraform,run_terraform_abort,run_trade_part,run_known,
  run_cancel_deal,run_alert,run_assign,run_drop_part,run_diplomacy}
 local PARTED={[K.KIND.alert]=true,[K.KIND.assign]=true,[K.KIND.diplomacy]=true}   -- kinds whose events may come in parts
 local parts={}
 local QUIET_KIND={[10]=true}   -- applied without a row of its own (hundreds in a session); the status counts them
 -- A research Start / Cancel of any slot ran (or was skipped): this client's own click no longer holds its research menu,
 -- and an open research menu is drawn again from the world (its stock redraw, by its own onUpdate after this frame), so
 -- every player sees every player's research and the module it took at once; an expanded node stays expanded.
 local function research_applied(slot)
  if slot==own_slot and S.research_held>0 then S.research_held=S.research_held-1 end
  if not env.getElapsedTime then return end
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   if type(menu)=='table' and menu.name==K.RESEARCH_MENU and menu.frame and menu.researchmodules then
    local node=menu.expandedNode
    local data=type(node)=='table' and type(node.customdata)=='table' and node.customdata.data
    if not menu.restoreNodeTech and type(data)=='table' and type(data.techdata)=='table' then menu.restoreNodeTech=data.techdata.tech end
    menu.refresh=env.getElapsedTime()
    S.research_redraws=S.research_redraws+1
   end
  end
 end
 R.ops[K.OP]=function(slot,hex,tick)
  S.join_give()   -- a joiner's catch-up comes before any event of the family
  local kind=tonumber(hex:sub(1,2),16) or 0
  if not run[kind] then gate.ui_replay_fail('ui_inventory_op');return false,'kind' end
  local body=hex:sub(3)
  if PARTED[kind] then
   local whole,why=core.join_call(parts,slot,body)
   if not whole then
    if why=='part' then return true,K.KIND_NAME[kind]..' part' end
    S.skipped=S.skipped+1
    S.rows[#S.rows+1]=slot..':'..K.KIND_NAME[kind]..':'..plain(why)
    return false,K.KIND_NAME[kind]..' '..tostring(why)
   end
   body=whole
  end
  local args,n=core.decode_call(body,R.ctx)
  if not args then
   if n=='mismatch' then gate.ui_replay_fail('ui_ref_mismatch') elseif n~='gone' then gate.ui_replay_fail('ui_lua_decode') end
   S.skipped=S.skipped+1
   S.rows[#S.rows+1]=slot..':'..K.KIND_NAME[kind]..':'..plain(n)
   return false,K.KIND_NAME[kind]..' '..tostring(n)
  end
  S.applying=true
  local ok,what=run[kind](slot,args,n)
  S.applying=false
  if kind==K.KIND.research or kind==K.KIND.research_cancel then
   research_applied(slot)
   -- the slot that acted: a mission nobody owns that this starts becomes that slot's active one (lockstep_mission_owners.h)
   if ok and gate.mpp_actor then gate.mpp_actor(slot,K.KIND_NAME[kind]) end
  end
  if kind==K.KIND.diplomacy then S.diplomacy.applied(slot,ok,what) end
  if QUIET_KIND[kind] and ok then return ok,K.KIND_NAME[kind]..' '..tostring(what) end
  if ok then S.applied=S.applied+1 else S.skipped=S.skipped+1 end
  S.rows[#S.rows+1]=slot..':'..K.KIND_NAME[kind]..':'..(ok and 'ran' or 'skipped')..':'..plain(what)
  log('UI_INVENTORY_APPLIED tick='..tostring(tick)..' slot='..slot..' kind='..K.KIND_NAME[kind]..' result='..(ok and 'ran' or 'skipped')..' what='..tostring(what))
  return ok,K.KIND_NAME[kind]..' '..tostring(what)
 end
 -- The probe's frame, after the tick's applies: the menus' buttons, the status, the receipt's part (only a tick with an apply
 -- has one: it is read from the world of that tick, so a joiner has nothing to catch up with).
 R.extras[#R.extras+1]=function(tick)
  S.tick=tick
  S.join_give()
  S.library_give()
  if not R.wraps_idle then wrap_menus() end
  if tick%600==0 then
   log('UI_INVENTORY_STATUS tick='..tick..' captured='..S.captured..' applied='..S.applied..' skipped='..S.skipped..' refused='..S.refused..' scopes='..S.scopes..' reads='..S.reads..'/'..S.read_failures..' known='..S.known..'/'..S.known_applied..' virtual='..S.virtual..' research_menu='..S.research_held..'/'..S.research_waits..'/'..S.research_redraws..
    ' '..tostring(gate.ui_inventory_status and gate.ui_inventory_status() or '-'))
  end
  -- Research per faction: the lists' part, once a slot from 2 on has one (the gate answers nil before).
  local research=p.research_own and gate.research_receipt and gate.research_receipt() or nil
  if p.research_own and gate.research_status and tick%600==0 then
   local lists={}
   local blueprints={}
   for k=1,8 do
    local l,b=gate.research_list(k)
    if l then
     lists[#lists+1]=k..':'..(k==1 and select(2,l:gsub('[^,]+',''))..'_wares' or (l=='' and '-' or l))
     blueprints[#blueprints+1]=k..':'..tostring(b)
    end
   end
   log('RESEARCH_STATUS tick='..tick..' '..tostring(gate.research_status())..' lists='..table.concat(lists,' ')..
    ' blueprints='..table.concat(blueprints,' '))
  end
  local diplomacy=''
  if p.glance and p.factions and tick%S.diplomacy.K_GLANCE==0 then S.diplomacy.glance(p.slots or 1,tick) end
  if tick%60==0 and kind_known('diplomacy') then
   local ok,part=pcall(S.diplomacy.receipt,p.slots or 1)
   diplomacy=ok and part or '|DIPLO_1:error'
   if tick%600==0 then log('DIPLOMACY_STATUS tick='..tick..' '..(ok and (part=='' and 'none' or part:sub(2)) or 'error='..tostring(part))) end
  end
  if #S.rows==0 then return (research and '|'..research or '')..diplomacy end
  local text='|UIINV_1:'..table.concat(S.rows,';')..(research and '|'..research or '')..diplomacy
  S.rows={}
  return text
 end
 -- Scripted clicks for runs without people (native_gate_ui_replay_script): the same capture as a button's scope.
 function S.script_scope(kind,fn) return S.with_scope(nil,kind,'script.'..kind,fn) end
 S.hq_lists=0   -- lists of the own faction's headquarters given to this client's menus (wrap_menus)
 -- This client's own faction, as X4 names it: the player faction, or the slot's own in factions mode.
 -- Inside this client's presentation scope with its own faction in the player faction's place
 -- (players/factions/faction_present.h) that faction is the one named "player".
 function S.own_faction()
  if gate.faction_present_open and gate.faction_present_open()==1 then return 'player' end
  return p.factions and own_slot~=1 and 'x4lan_player'..own_slot or 'player'
 end
 -- The own player's station to the front of a list of the company's headquarters (this client's page alone).
 function S.own_station_first(list)
  if type(list)~='table' or #list<2 then return end
  local id=gate.ui_inventory_player and gate.ui_inventory_player(own_slot)
  local own=id and env.GetNPCBlackboard and env.GetNPCBlackboard(env.ConvertStringToLuaID(id),'$X4LAN_HQ')
  own=own and tostring(env.ConvertIDTo64Bit(own))
  for i=2,#list do
   if tostring(list[i])==own then
    table.insert(list,1,table.remove(list,i))
    return
   end
  end
 end
 -- fn inside this client's faction view (players/factions/ui_faction.h: X4's player faction is this client's own for the call, as
 -- for its wrapped menus); without the faction family, or for the player faction itself, fn as it is.
 function S.own_view(fn)
  local opened=gate.ui_faction_view and gate.ui_faction_view(1)
  local results=X4LAN_UI_REPLAY_CORE.held(env,fn)   -- a frame of ours stays under it (X4's restricted functions)
  if opened==1 then gate.ui_faction_view(0) end
  if not results[1] then error(results[2],0) end
  return unpack(results,2,results.n)
 end
 return S
end
-- Scripted use (native_gate_ui_replay_script), as the stock buttons call the globals:
--   {tick,'inv_drop',lockbox macro or false,{ware,amount,...}}  the Drop button: the export itself, captured natively (the
--                                                           op runs in the presentation scope, K.SCOPED of the replay core)
--   {tick,'inv_craft',ware,amount}                          the Craft button: the resources out, the product in
--   {tick,'inv_trade',saved trader,money,{ware,amount,...}}  a trader's Confirm: positive amounts come to the player
--   {tick,'inv_blueprints',saved representative,price,{ware,...}}  the blueprint trader's Confirm (the export, then the price)
--   {tick,'inv_research',ware,saved research module} / {tick,'inv_research_cancel',saved research module}
--                                     ('hq' for the module: the first research module of this client's own faction's
--                                     headquarters, as the research menu finds it)
--   {tick,'inv_research_seen',ware,...}  logs what this client's menus see as researched (HasResearched per ware)
--   {tick,'inv_research_hqs'}            logs the headquarters and research modules the stock research menu's list call gives
--   {tick,'vcargo',slot,ware,amount}  a trade slider's planning call on slot's ship: AddCargo(ship, ware, amount, true),
--                                     negative: RemoveCargo; answers what X4 answered (this client only)
--   {tick,'vcargo_mode',slot,on}      the trade menu's open (true) or close (false) for slot's ship: SetVirtualCargoMode, the
--                                     trade family's event
--   {tick,'inv_join_state',slots} / {tick,'inv_join_give',text}  test only, canonical (every client's plan, the same tick):
--                                     the saver's join state as it would ride a package, and a joiner's catch-up from
--                                     such a text (what the slots' players lack of it is added, on every client alike)
--   {tick,'alert_add',NAME,SECTOR,CLASSES[,INTERVAL]}  the Alerts page's Confirm of a new alert: NAME, watching SECTOR (a
--                                     sector macro, or a slot number: that slot's ship's sector now) for the classes in the
--                                     text CLASSES ('ship_s ship_m'), any owner; kind 12
--   {tick,'alert_mute',NAME} / {tick,'alert_unmute',NAME} / {tick,'alert_remove',NAME}  the alert of that name (X4's list)
--   {tick,'alert_look'}               read only, this client: X4's list (name[:muted],...), the makers, the logbook's alerts
--   {tick,'pilot_assign',SHIP[,ROLE]}  the personnel page's "assign as pilot" of SHIP's first crew member (of ROLE) on a
--                                     ship without a pilot (SHIP: a slot number or a saved ID); kind 13
--   {tick,'diplomacy','start',ACTION,AGENT,{name=value, {saved ID} or {'hq',FACTION},...}[,GIFT]}  the embassy's Start with the agent at that
--                                     place of the company's list; {...,'abort',AGENT}, {...,'ship',AGENT,SHIP or nil},
--                                     {...,'agent',EVENT,AGENT or nil} (the event at that place), {...,'option',AGENT,OPTION}; kind 15
--   {tick,'diplomacy_look'}           read only, this client: its agents, what runs, the events, influence, the store's wares
K.SCRIPT_OPS={inv_craft=true,inv_trade=true,inv_drop=true,inv_blueprints=true,inv_research=true,inv_research_cancel=true,inv_research_seen=true,inv_research_hqs=true,vcargo=true,
 vcargo_mode=true,inv_join_state=true,inv_join_give=true,alert_add=true,alert_mute=true,alert_unmute=true,alert_remove=true,alert_look=true,pilot_assign=true,
 diplomacy=true,diplomacy_look=true}
-- A sector's ID: by its macro (every cluster's sectors, as the map lists them), or a slot's ship's sector now.
function K.script_sector(tools,which)
 local env=tools.env
 local function id64(lua) return env.ConvertStringTo64Bit((tostring(env.ConvertIDTo64Bit(lua)):gsub('U?LL$',''))) end
 if type(which)=='number' then
  local ok,sector=pcall(env.GetComponentData,tools.slot_lua(which),'sectorid')
  if ok and sector then return id64(sector) end
  return nil,'no_sector'
 end
 local want=tostring(which):lower()
 local ok,found=pcall(function()
  for _,cluster in ipairs(env.GetClusters(true) or {}) do
   for _,sector in ipairs(env.GetSectors(cluster) or {}) do
    if tostring(env.GetComponentData(sector,'macro')):lower()==want then return id64(sector) end
   end
  end
 end)
 if ok and found then return found end
 return nil,ok and 'no_sector' or 'error'
end
-- The first research module of a faction's headquarters, as the stock research menu finds its own (GetHQs, then
-- GetResearchModules); nil and the reason without one. The declarations are the stock menu's (the same text again is no error).
-- [F 9.00] GetNumHQs 0x19b700 counts a faction's headquarters of the player kind only when that faction is g_PlayerFaction
-- (another faction's are of the faction kind): a slot's own faction is asked inside its faction view (S.own_view).
function K.hq_research_module(tools,faction)
 for _,line in ipairs{'uint32_t GetNumHQs(const char* factionid);','uint32_t GetHQs(UniverseID* result, uint32_t resultlen, const char* factionid);',
   'uint32_t GetNumResearchModules(UniverseID containerid);','uint32_t GetResearchModules(UniverseID* result, uint32_t resultlen, UniverseID containerid);'} do
  pcall(tools.ffi.cdef,line)
 end
 local n=tonumber(tools.C.GetNumHQs(faction)) or 0
 if n==0 then return nil,'no_headquarters' end
 local hqs=tools.ffi.new('UniverseID[?]',n)
 if (tonumber(tools.C.GetHQs(hqs,n,faction)) or 0)==0 then return nil,'no_headquarters' end
 local m=tonumber(tools.C.GetNumResearchModules(hqs[0])) or 0
 if m==0 then return nil,'no_research_module' end
 local modules=tools.ffi.new('UniverseID[?]',m)
 if (tonumber(tools.C.GetResearchModules(modules,m,hqs[0])) or 0)==0 then return nil,'no_research_module' end
 return modules[0]
end
function K.script_call(e,tools)
 local op=e[2]
 if op=='inv_craft' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   I.script_scope('craft',function()
    for _,resource in ipairs(tools.env.GetWareData(e[3],'resources') or {}) do tools.env.RemoveInventory(nil,resource.ware,e[4]*resource.amount) end
    tools.env.AddInventory(nil,e[3],e[4],true)
   end)
   return 'craft '..tostring(e[3])..' x'..tostring(e[4]) end
 end
 if op=='inv_trade' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   local trader=tools.saved_id(e[3])
   local container=tools.env.GetContextByClass(trader,'container',false)
   I.script_scope('trade',function()
    if e[4]>0 then tools.env.TransferPlayerMoneyTo(e[4],container) elseif e[4]<0 then tools.env.TransferMoneyToPlayer(-e[4],container) end
    for i=1,#e[5],2 do
     if e[5][i+1]>0 then tools.env.TransferInventoryToPlayer(e[5][i],e[5][i+1],trader) else tools.env.TransferPlayerInventoryTo(e[5][i],-e[5][i+1],trader) end
    end
    tools.env.SetNPCBlackboard(trader,K.TRADE_DONE,true)
   end)
   return 'trade wares='..(#e[5]/2)..' money='..tostring(e[4]) end
 end
 if op=='inv_join_state' then return function(S)
   return 'state='..assert(S.inventory,'ui replay script: the inventory family is off').join_state(e[3]) end
 end
 if op=='inv_join_give' then return function(S)
   assert(S.inventory,'ui replay script: the inventory family is off').join_restore(e[3])
   return 'restored '..tostring(e[3]) end
 end
 if op=='vcargo_mode' then return function()
   if e[4] then tools.env.SetVirtualCargoMode(tools.slot_lua(e[3]),true,-1) else tools.env.SetVirtualCargoMode(tools.slot_lua(e[3]),false) end
   return 'SetVirtualCargoMode '..tostring(e[4]) end
 end
 if op=='vcargo' then return function()
   local ship=tools.slot_lua(e[3])
   if e[5]>=0 then return 'AddCargo virtual answer='..tostring(tools.env.AddCargo(ship,e[4],e[5],true)) end
   local answer=tools.env.RemoveCargo(ship,e[4],-e[5],true)   -- X4's RemoveCargo answers nothing
   return 'RemoveCargo virtual answer='..tostring(answer) end
 end
 if op=='inv_blueprints' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   local container=tools.env.GetContextByClass(tools.saved_id(e[3]),'container',false)
   I.script_scope('purchase',function()
    for _,ware in ipairs(e[5]) do tools.C.LearnBlueprint(ware) end
    tools.env.TransferPlayerMoneyTo(e[4],container)
   end)
   return 'blueprints='..#e[5]..' money='..tostring(e[4]) end
 end
 if op=='inv_research' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   local module,why_not
   if e[4]=='hq' then module,why_not=I.own_view(function() return K.hq_research_module(tools,I.own_faction()) end) else module=tools.saved_id(e[4]) end
   if not module then return 'research '..tostring(e[3])..' refused='..tostring(why_not) end
   I.script_scope('research',function() tools.C.StartResearch(e[3],module) end)
   return 'research '..tostring(e[3])..' module='..tostring(module) end
 end
 if op=='inv_research_cancel' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   local module,why_not
   if e[3]=='hq' then module,why_not=I.own_view(function() return K.hq_research_module(tools,I.own_faction()) end) else module=tools.saved_id(e[3]) end
   if not module then return 'research cancel refused='..tostring(why_not) end
   I.script_scope('research_cancel',function() tools.C.ClearProductionItems(module) end)
   return 'research cancel' end
 end
 if op=='inv_drop' then return function()
   local count=#e[4]/2
   local wares=tools.ffi.new('UIWareAmount[?]',count)
   for i=1,count do wares[i-1].wareid=e[4][2*i-1];wares[i-1].amount=e[4][2*i] end
   return 'drop wares='..count..' answer='..tostring(tools.C.DropInventory(tools.C.GetPlayerID(),e[3] or nil,wares,count)) end
 end
 -- {tick,'inv_research_hqs'}: the stock research menu's own list call as this client's menus make it (Helper.ffiVLA with
 -- GetNumHQs / GetHQs and "player"), and the research modules of the first headquarters (K.SCOPED).
 if op=='inv_research_hqs' then return function()
   for _,line in ipairs{'uint32_t GetNumHQs(const char* factionid);','uint32_t GetHQs(UniverseID* result, uint32_t resultlen, const char* factionid);',
     'uint32_t GetNumResearchModules(UniverseID containerid);','uint32_t GetResearchModules(UniverseID* result, uint32_t resultlen, UniverseID containerid);'} do
    pcall(tools.ffi.cdef,line)
   end
   local hqs,modules={},{}
   tools.env.Helper.ffiVLA(hqs,'UniverseID',tools.C.GetNumHQs,tools.C.GetHQs,'player')
   if hqs[1] then tools.env.Helper.ffiVLA(modules,'UniverseID',tools.C.GetNumResearchModules,tools.C.GetResearchModules,hqs[1]) end
   return 'research_hqs hqs='..#hqs..' first='..tostring(hqs[1])..' modules='..#modules..' module='..tostring(modules[1]) end
 end
 -- {tick,'inv_research_seen',ware,...}: what this client's menus see as researched (the presentation scope: K.SCOPED).
 if op=='inv_research_seen' then return function()
   pcall(tools.ffi.cdef,'bool HasResearched(const char* wareid);')
   local out={}
   for i=3,#e do out[#out+1]=tostring(e[i])..'='..tostring(tools.C.HasResearched(e[i])) end
   return 'research_seen '..table.concat(out,' ') end
 end
 -- Player alerts and pilot assignment (kinds 12, 13), as the player information menu's buttons are pressed.
 if op=='alert_add' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   local sector,why=K.script_sector(tools,e[4])
   if not sector then return 'alert_add refused='..tostring(why) end
   local classes={}
   for class in tostring(e[5] or ''):gmatch('[%w_]+') do classes[#classes+1]=class end
   local sent=I.alert_script('add',0,'',{name=e[3],message=e[3]..' seen',soundid='',interval=e[6] or 60,repeats=true,muted=false,
    spaces={sector},objectclasses=classes,objectowners={},objectpurpose='',objectidcode=''})
   return 'alert_add '..tostring(e[3])..' sector='..(tostring(sector):gsub('ULL$',''))..' sent='..tostring(sent) end
 end
 if op=='alert_mute' or op=='alert_unmute' or op=='alert_remove' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   for _,a in ipairs(I.alert_list()) do
    if a.name==e[3] then return op..' '..e[3]..' sent='..tostring(I.alert_script(op:sub(7),a.index,a.name,nil)) end
   end
   return op..' '..tostring(e[3])..' not_found' end
 end
 if op=='alert_look' then return function(S)
   local I=assert(S.inventory,'ui replay script: the inventory family is off')
   local out={}
   for _,a in ipairs(I.alert_list()) do out[#out+1]=a.name..(a.muted and ':muted' or '') end
   local ok,logbook=pcall(tools.env.GetNumLogbook,'alerts')
   return 'alerts='..#out..' list='..table.concat(out,',')..' owners='..table.concat(I.alert_owners,',')..' logbook_alerts='..tostring(ok and logbook or '-') end
 end
 if op=='pilot_assign' then return function()
   local menu=tools.menu and tools.menu(K.ALERT_MENU)
   if not menu or type(menu.buttonPersonnelReplacePilot)~='function' then return 'pilot_assign no_menu' end
   local person=tools.ship_people(e[3],e[4])[1]
   if not person then return 'pilot_assign nobody' end
   local answer=menu.buttonPersonnelReplacePilot(tools.ship_id(e[3]),nil,person.seed)
   return 'pilot_assign seed='..(tostring(person.seed):gsub('U?LL$',''))..' role='..tostring(person.role)..' answer='..tostring(answer) end
 end
 if op=='diplomacy' then return function(S)
   return assert(S.inventory,'ui replay script: the inventory family is off').diplomacy.script(e,tools) end
 end
 if op=='diplomacy_look' then return function(S)
   return assert(S.inventory,'ui replay script: the inventory family is off').diplomacy.look() end
 end
 error('unknown ui inventory script op '..tostring(op))
end
