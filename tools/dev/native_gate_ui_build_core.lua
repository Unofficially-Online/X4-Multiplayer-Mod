-- UI replay families 'build' and 'assets', Lua half (native_gate_ui_replay lists them, default off; they need
-- native_gate_ui_guard; src/native/engine/presentation/ui/menus/ui_build.h, reports/LOCKSTEP-UI-BUILD-20261101.txt).
-- The native half claims the stock FFI entries (AddBuildTask6, the plots, crew, ships, mods) at the guard's hooks and
-- keeps one batch per frame of this client's slot. This half adds what is Lua: SetComponentName, and inside a commit
-- scope (a stock menu function that pays and builds in one click) the money calls and the shipyard's repair signal, as
-- records of the same batch, in call order. It runs whole batches at their apply (every client, the probe's frame), the
-- Lua records through the stock functions, and adds the families' receipt. Pure Lua; the engine is injected.
X4LAN_UI_BUILD_CORE={}
local K=X4LAN_UI_BUILD_CORE
local function pack(...) return {n=select('#',...),...} end   -- LuaJIT without the 5.2 extensions has no table.pack
K.FAMILY={build=4096,assets=8192}   -- players/input/pilot_inputs.h UIREP_FAMILY_BUILD / _ASSETS
-- LuaJIT's ffi for the calls below. X4 lays one more check round EVERY engine call of this script state at each
-- require('ffi') (and dies of about 8,000 of them, native_gate_syncview.lua M.ffi_lib), so a require in a call that comes
-- back (the plot check: seven and one a station, after every plot change) makes all menus slower for the rest of the
-- session. K.session keeps the probe's own (p.ffi, native_gate_ui_ffi_once); ffi_again counts the requires made here.
K.ffi_kept,K.ffi_again=0,0
function K.ffi_lib()
 if K.ffi then K.ffi_kept=K.ffi_kept+1;return K.ffi end
 K.ffi_again=K.ffi_again+1
 return require('ffi')
end
K.OP_PART=0x50                      -- presentation/ui/replay/ui_replay.h UIBUILD_OP_PART: a part of a batch
-- Lua records by their wire number (presentation/ui/menus/ui_build.h uibuild_lua_family) and the family each belongs to.
K.LUA={'TransferPlayerMoneyTo','TransferMoneyToPlayer','SetComponentName','SignalObject'}
K.LUA_FAMILY={'build','build','assets','build'}
-- The argument of each that names a ship or a station: X4's menus pass it as this PC's number, it travels as an object.
K.LUA_OBJECT={2,2,1,1}
K.REPAIR_SIGNAL='repairs_initiate'   -- SignalObject(shipyard, 'repairs_initiate', ship, ...): md build.shiptrader repairs
-- Commit scopes: inside these stock menu functions money moves (and the repair signal goes) as part of the batch the
-- function's build calls make. Outside them the money calls are left to whatever else handles them (the trade family,
-- else the UI guard refuses them).
K.SCOPES={
 ShipConfigurationMenu={'buttonConfirm','buttonInstallMod'},                          -- buy, upgrade, repair; a mod at a shipyard
 StationConfigurationMenu={'buttonConfirmMoney','buttonSetMoneyToEstimate','buttonBuyPlot','buttonConfirm'},   -- budget, plot, plan
 MapMenu={'buttonBuyPlot','buttonSellShips','selectCV'},                              -- the plot, selling ships, hiring a builder
 InteractMenu={'buttonDeployToStation'},                                              -- hiring a builder (or sending the own one)
}
-- Station construction (reports/LOCKSTEP-UI-CONSTRUCT-20261101.txt) and, for own companies, a ship's purchase, upgrade,
-- repair, sale and equipment/paint mods: these scopes are open to every slot in factions mode too (the native half runs
-- their records in the slot's faction scope, the trade family's; without it they are refused); every other scope stays
-- slot 1's there and refuses the click for slots 2+ before anything runs.
K.CONSTRUCTION={['ShipConfigurationMenu.buttonConfirm']=true,['ShipConfigurationMenu.buttonInstallMod']=true,['MapMenu.buttonSellShips']=true,['script.buy']=true,['script.sell']=true,['script.repair']=true,['StationConfigurationMenu.buttonConfirmMoney']=true,['StationConfigurationMenu.buttonSetMoneyToEstimate']=true,
 ['StationConfigurationMenu.buttonBuyPlot']=true,['StationConfigurationMenu.buttonConfirm']=true,['MapMenu.buttonBuyPlot']=true,
 ['MapMenu.selectCV']=true,['InteractMenu.buttonDeployToStation']=true,
 ['script.plan']=true,['script.budget']=true,['script.hire']=true,['script.cancel']=true}
-- Hiring a builder: the fee is a record of this family, the order the order families' events (the map: RemoveAllOrders,
-- CreateDeployToStationOrder, SetOrderParam, EnableOrder; the interact menu: RemoveAllOrders2, CreateOrder). Without the
-- families the order needs the click is refused whole (a fee without its order would buy nothing).
K.HIRE={['MapMenu.selectCV']={'orders','queue'},['InteractMenu.buttonDeployToStation']={'orders'},['script.hire']={'orders','queue'}}
K.ORDER_FAMILY={orders=4,queue=128,trade=1024,faction=32768}   -- players/input/pilot_inputs.h UIREP_FAMILY_ORDERS / _QUEUE / _TRADE / _FACTION
-- The order entries native_gate_pilot_block_orders would refuse, opened when their calls are all captured.
K.UNBLOCK={['MapMenu.orderDeployToStation']={'orders','queue'},['InteractMenu.orderDeployToStation']={'orders'},
 -- "Assign Role" of the interact menu (a ship becomes a station's trader, miner or defender, or a ship's wingman):
 -- ResetOrderLoop, CreateOrder "AssignCommander", its SetOrderParam calls, EnableOrder, AdjustOrder, all captured by
 -- the two order families. Until 18 Nov the entry was refused: the click on a subordinate group did nothing in a
 -- session (run mg2). The branches that make other calls stay refused (K.GUARDS).
 ['InteractMenu.buttonAssignCommander']={'orders','queue'},['InteractMenu.orderAssignCommander']={'orders','queue'},
 -- "Remove Assignment" (the interact menu's entry of an assigned ship, the map's subordinate list): RemoveCommander2 is
 -- a claim of the faction family, the default Wait order after it (CreateOrder, EnablePlannedDefaultOrder) the queue
 -- family's. Refused until 18 Nov: the click did nothing in a session.
 ['InteractMenu.buttonRemoveAssignment']={'orders','queue','faction'},['MapMenu.buttonRemoveAssignment']={'orders','queue','faction'},
 -- "Change assignment" of the interact menu (a wing's ships get another role or another group): an AssignCommander
 -- order per ship, the order families'; the group's own role (SetSubordinateGroupAssignment) is a claim of the faction
 -- family since 19 Nov, as are the group's switches and a fleet's name. Refused until then.
 ['InteractMenu.buttonChangeAssignment']={'orders','queue','faction'},
 -- The same two of a fleet unit, a lost ship that waits to be built again (lost ship replacement; refused until 30 Dec).
 ['InteractMenu.buttonAssignFleetUnitCommander']={'orders','queue','faction'},
 ['InteractMenu.buttonChangeFleetUnitAssignment']={'orders','queue','faction'},
 -- The formation of a wing, in both menus: a claim of the faction family, whose apply gives it to the wing (refused until 30 Dec).
 ['InteractMenu.buttonFormationShape']={'faction'},['MapMenu.dropdownBehaviourFormation']={'faction'}}
-- Entries opened above whose other branches make calls nothing captures: refused there, by what the menu holds at the
-- click. Where the gate has no claim of their calls (the native Linux one), the position defence assignment
-- (Helper.setIntersectorDefence: SetSubordinateGroupProtectedLocation) and a fleet unit
-- (SetFleetUnitSubordinateGroupAssignment, AddFleetUnitSubordinate, SetFleetUnitCommander, ReassignControllableToFleetUnit).
function K.fleet_units() local F=X4LAN_UI_FACTION;return type(F)=='table' and F.whole==true end
function K.fleet_unit(menu,assignment)
 if K.fleet_units() then return end
 return assignment=='positiondefence' and 'position_defence' or 'fleet_unit'
end
function K.formation() if not K.fleet_units() then return 'formation' end end
K.GUARDS={
 MapMenu={dropdownBehaviourFormation=K.formation},
 InteractMenu={buttonFormationShape=K.formation,buttonAssignFleetUnitCommander=K.fleet_unit,buttonChangeFleetUnitAssignment=K.fleet_unit,
 buttonAssignCommander=function(menu,assignment)
  if menu.fleetunit or K.fleet_units() then return K.fleet_unit(menu,assignment) end
  if assignment=='positiondefence' then return 'position_defence' end
 end,
 buttonChangeAssignment=function(menu,assignment)
  if menu.fleetunit or K.fleet_units() then return K.fleet_unit(menu,assignment) end
  if assignment=='positiondefence' then return 'position_defence' end
  if type(menu.shipswithcurrentcommander)=='table' and #menu.shipswithcurrentcommander>0 then return end
  if type(menu.groupShips)=='table' and #menu.groupShips>0 then
   for _,entry in ipairs(menu.groupShips) do if not entry.component then return 'fleet_unit' end end
   return
  end
  -- one ship: a commander that is a fleet unit takes calls nothing captures (SetFleetUnitSubordinateGroupAssignment,
  -- ReassignControllableToFleetUnit); a commander that cannot be read is refused as one
  local ok,unit=pcall(function() return tonumber(K.ffi_lib().C.GetCommander(menu.componentSlot.component,0).fleetunitid) end)
  if not ok or unit~=0 then return 'fleet_unit' end
 end},
}
K.NOTICE_TICKS=90
-- A claim that names another player's ship (why=other_slot_ship: rename, sell, store, upgrade, mod of that player's own
-- ship; a crew change on a ship another player is at the controls of, in coop only that) is refused with its own line:
-- a player's report of 18 Dec (captains could not be reassigned) saw only the general one.
K.OTHER_SHIP_REFUSED="Multiplayer: that ship is another player's, or another player is at its controls - nothing happened."
-- Long transfers (lockstep_ui_build.h uibuild_long, native_gate_ui_build_long): a batch of at least K.SEND_NOTICE_PARTS
-- parts (a large station plan: one part a step) tells its sender that it is being sent, at the start and every
-- K.SEND_NOTICE_TICKS steps with the parts arrived; a batch dropped on the way (the check, the stall sweep) tells it that
-- nothing happened. The plan's menu wait (K.plan_wait) is kept one second longer for every K.SEND_STEPS_PER_S parts.
-- The owner's report of 19 Dec (player 2): 'there shouldn't be a banner when i send a station plan it should just work':
-- X4 shows nothing while a plan is sent for player 1, so a plan on its way is silent for every player (rows only:
-- UI_BUILD_SENDING / UI_BUILD_SENDING_PART / UI_BUILD_SENT); K.SEND_NOTICES (tests only) brings the old lines back. Only a
-- plan that truly did not arrive (K.SEND_LOST) or that cannot be sent at all (K.LONG_TOO_LARGE) is told.
K.SEND_NOTICES=false
K.SEND_NOTICE_PARTS=8
K.SEND_NOTICE_TICKS=150
K.SEND_STEPS_PER_S=5
function K.sending_text(arrived,parts)
 if arrived<=0 then
  return 'Multiplayer: sending this station plan to the other players ('..parts..' parts) - it is built on every PC once all of it has arrived.'
 end
 return 'Multiplayer: sending this station plan to the other players: part '..arrived..' of '..parts..'.'
end
K.SEND_LOST='Multiplayer: the station plan did not reach the other players whole - nothing happened. Confirm it again.'
-- A part's sequence and index (lockstep_ui_build.h: seq u8, then index and count of 1 byte each, 2 when transfers
-- are long). The sender cuts a batch's parts where each step's room falls (the replay's take grows a part into the
-- room it has), so parts differ in size; their count, indices and joined bytes do not. nil for a malformed head.
function K.part_head(hex,long)
 local w=long and 2 or 1
 if type(hex)~='string' or #hex<2*(1+2*w) or not hex:match('^%x+$') then return nil end
 local index=tonumber(hex:sub(3,4),16)
 if long then index=index+256*tonumber(hex:sub(5,6),16) end
 return tonumber(hex:sub(1,2),16),index
end
-- Long transfers keep bounds for memory only (lockstep_ui_build.h UIBUILD_BATCH_CAP, UIBUILD_STRINGS_CAP, UIBUILD_RECORDS_CAP;
-- lockstep_ui_construct.h UICONS_ENTRIES_CAP), far above any station: a change over them says the numbers.
K.LONG_TOO_LARGE='Multiplayer: that station change is larger than multiplayer can send (at most 8192 modules, 16384 names, 255 calls and 512 KiB in one go) - nothing happened.'
K.SALE_REFUSED='Multiplayer: ship sale cancelled. Check the owner and selected ships.'
K.SALE_INCOMPLETE='Multiplayer: the ship sale could not be sent in full. Nothing was sold. Check the selection or sell fewer ships.'
K.SALE_YARD_SHORT='Multiplayer: that yard belongs to another player and does not have enough money for this sale. Nothing was sold. Its owner can raise the money the station keeps.'
-- The seller reads that in the chat, and no other line of a refused sale beside it (the owner's yes to these words, 1 Jan 2027).
-- false: a log row, and the chat has what any sale that was not sent says, SALE_INCOMPLETE: that nothing was sold, but not why.
K.SALE_YARD_SHORT_SAID=true
K.CANCEL_GONE='Multiplayer: the order is no longer in the queue - nothing was cancelled.'
-- Another player's ship (a slot ship of a slot other than `slot`; p.slot_ships() -> {decimal=slot}): the native half's
-- uibuild_other_ship for the Lua records. A value that is no component is no ship.
function K.other_ship(p,id,slot)
 if not p.slot_ships or id==nil then return false end
 local ok,text=pcall(function()
  local kind=type(id)
  if kind=='number' then return string.format('%.0f',id) end
  if kind~='cdata' then id=p.env.ConvertIDTo64Bit(id) end
  return (tostring(id):gsub('ULL$',''))
 end)
 local other=ok and p.slot_ships()[text]
 return other~=nil and other~=false and other~=slot
end
-- What a stock menu does right after its commit call assumes the call has happened. Here it happens a few ticks later,
-- at the apply, on every client. So the menu's own follow-up is held back at the click (K.AFTER) and made at the apply
-- on the clicking player's client (K.applied below): without this the station menu reloaded the plan 0.1 s after
-- Confirm, before the commit had landed, and showed the station without the modules just confirmed (run sb1, 17 Nov).
K.AFTER={
 -- Confirm module changes: the menu's timed reload of the station's plan waits for the apply
 ['StationConfigurationMenu.buttonConfirm']=function(menu,S) menu.updatePlan=nil;S.plan_pending=true;K.plan_wait(S,menu) end,
}
-- Confirm presses while this player's own long batch is still on its way (S.sending: a large station plan, one part a
-- step): the owner's game of 19 Dec, player 2: 13 presses of the same 129-module plan = 13 whole sends of 118 parts
-- each, one after another (about 70 s of queue). Now a press whose menu plan equals the one on its way sends nothing
-- (UI_BUILD_CONFIRM_SAME); a press with another plan is held, the latest wins, and goes out as this player's click once
-- the one on its way has landed or was lost (UI_BUILD_CONFIRM_HELD / _SENT), or at once when the menu closes. Only the
-- sender decides; what goes out is the stock Confirm's batch as before, applied at the same step on every client.
K.HOLD={['StationConfigurationMenu.buttonConfirm']=true}
K.HOLD_CLOSE={StationConfigurationMenu='cleanup'}
K.PLAN_TEXT_MAX=200000
K.CONFIRM_LOST='Multiplayer: your last change to the station plan was not sent (the station menu was closed before the plan sent before it had arrived) - open the station and press Confirm again.'
-- The menu's plan (menu.constructionplan, with its loadouts) as one canonical text; nil and why when it holds a value
-- that has no canonical text (a function, a userdata): then a press is never taken for the same plan.
function K.plan_text(menu)
 local plan=type(menu)=='table' and menu.constructionplan
 if type(plan)~='table' then return nil,'no_plan' end
 local out,n,open={},0,{}
 local function put(s) n=n+1;out[n]=s;if n>K.PLAN_TEXT_MAX then error('size',0) end end
 local function less(a,b) local ta,tb=type(a),type(b);if ta~=tb then return ta<tb end;return a<b end
 local function walk(v,depth)
  local t=type(v)
  if t=='number' then put(string.format('%.17g',v))
  elseif t=='string' then put('s'..#v..':'..v)
  elseif t=='boolean' then put(v and 'T' or 'F')
  elseif t=='table' then
   if depth>10 or open[v] then error('shape',0) end
   open[v]=true
   local keys={}
   for k in pairs(v) do
    local kt=type(k)
    if kt~='string' and kt~='number' then error('key',0) end
    keys[#keys+1]=k
   end
   table.sort(keys,less)
   put('{')
   for _,k in ipairs(keys) do walk(k,depth+1);walk(v[k],depth+1) end
   put('}')
   open[v]=nil
  else error(t,0) end
 end
 local ok,why=pcall(walk,plan,0)
 if not ok then return nil,tostring(why) end
 return table.concat(out,'|',1,n)
end
-- At a press of a held function (the wrapper, a local phase): true when the press is taken here (held or the same).
function K.confirm_hold(S,menu,scope,args)
 local p=S.p
 local station=K.menu_station(p,menu)
 local text=K.plan_text(menu)
 if S.confirm_release or not S.sending then
  S.last_plan={station=station,text=text}
  return false
 end
 local log=p.log or function() end
 if text and S.last_plan and S.last_plan.station==station and S.last_plan.text==text then
  if S.confirm_held then log('UI_BUILD_CONFIRM_UNHELD tick='..tostring(S.tick or '-')..' station='..tostring(station)) end
  S.confirm_held=nil   -- the latest press wins: the plan on its way
  log('UI_BUILD_CONFIRM_SAME tick='..tostring(S.tick or '-')..' station='..tostring(station)..' seq='..tostring(S.sending.seq))
  return true
 end
 S.confirm_held={menu=menu,scope=scope,station=station,args=args,at=S.tick}
 log('UI_BUILD_CONFIRM_HELD tick='..tostring(S.tick or '-')..' station='..tostring(station)..' seq='..tostring(S.sending.seq)..
  ' same='..(text and 'no' or 'unknown'))
 return true
end
-- The held press goes out (how: 'landed' from the frame, 'close' from the menu's close): as this player's click.
function K.confirm_release(S,how)
 local p=S.p
 local h=S.confirm_held
 S.confirm_held=nil
 if not h then return end
 local log=p.log or function() end
 local m=h.menu
 if how~='close' and (K.shown_menu(p,m.name)~=m or K.menu_station(p,m)~=h.station) then
  log('UI_BUILD_CONFIRM_DROPPED tick='..tostring(S.tick or '-')..' station='..tostring(h.station)..' why=menu_gone')
  if p.notify then pcall(p.notify,K.CONFIRM_LOST) end
  if p.replay and p.replay.say then p.replay.say(K.CONFIRM_LOST) end
  return
 end
 local fn=m[h.scope:match('%.(.+)$')]
 S.confirm_release=true
 local ok,a,b
 if how=='close' and p.gate.ui_replay_local()==1 then ok,a=pcall(fn,unpack(h.args,1,h.args.n))
 else ok,a,b=pcall(K.as_click,p,fn,unpack(h.args,1,h.args.n)) end
 S.confirm_release=nil
 log('UI_BUILD_CONFIRM_SENT tick='..tostring(S.tick or '-')..' station='..tostring(h.station)..' how='..how..
  ' ok='..tostring(ok)..(ok and a==false and (' why='..tostring(b)) or '')..(not ok and (' why='..tostring(a)) or ''))
end
-- The stock struct layouts the native half reads and builds: size and the offsets it relies on (the menus' ffi.cdef;
-- a difference refuses the arming, a type no menu declared yet is only reported).
K.LAYOUTS={
 {'UILoadout2',184,{weapons=0,numweapons=8,turrets=16,shields=32,engines=48,turretgroups=64,shieldgroups=80,ammo=96,units=112,software=128,
   numsoftware=136,thruster=144,numcrew=160,crew=168,hascrewexperience=176}},
 {'UILoadoutMacroData2',48,{macro=0,upgradetypename=8,slot=16,optional=24,weaponsetting=32}},
 {'UILoadoutGroupData2',48,{macro=0,path=8,group=16,count=24,optional=28,weaponsetting=32}},
 {'UILoadoutWeaponSetting',16,{ammomacroname=0,weaponmode=8}},
 {'UILoadoutAmmoData',16,{macro=0,amount=8,optional=12}},
 {'UILoadoutSoftwareData',8,{ware=0}},
 {'UILoadoutVirtualMacroData',16,{macro=0,optional=8}},
 {'UILoadoutCrewData',16,{roleid=0,count=8,optional=12}},
 {'CrewTransferInfo2',48,{removed=0,numremoved=8,added=16,numadded=24,transferred=32,numtransferred=40}},
 {'CrewTransferContainer2',32,{newroleid=0,seed=8,amount=16,price=24}},
 {'CrewTransferContainer',24,{newroleid=0,seed=8,amount=16}},
 {'AddBuildTask6Container',40,{blacklists=0,numblacklists=8,fightrules=16,numfightrules=24,paintmodwareid=32}},
 {'BlacklistTypeID',16,{id=0,type=8}},
 {'FightRuleTypeID',16,{id=0,type=8}},
 {'GenericActor',24,{entity=0,personcontrollable=8,personseed=16}},
 {'UICrewExchangeResult',24,{reason=0,person=8,partnerperson=16}},
 {'UIPosRot',24,{x=0,y=4,z=8,yaw=12,pitch=16,roll=20}},
 {'Coord3D',12,{x=0,y=4,z=8}},
 -- the station plan's module loadouts (presentation/ui/menus/ui_construct.h: GetConstructionMapItemLoadout2 and X4's converter)
 {'UILoadout',160,{weapons=0,numweapons=8,turrets=16,shields=32,engines=48,turretgroups=64,shieldgroups=80,ammo=96,units=112,software=128,
   numsoftware=136,thruster=144}},
 {'UILoadoutMacroData',32,{macro=0,upgradetypename=8,slot=16,optional=24}},
 {'UILoadoutGroupData',32,{macro=0,path=8,group=16,count=24,optional=28}},
 {'UILoadoutCounts',36,{numweapons=0,numturrets=4,numshields=8,numengines=12,numturretgroups=16,numshieldgroups=20,numammo=24,numunits=28,numsoftware=32}},
}
-- A stock menu function called from the probe's own frame runs where the menu's own calls run: inside this client's
-- presentation scope (p.present; the probe's frame is outside it, there X4's player and player faction are player 1's
-- on every client, and a list drawn from there would be player 1's).
function K.viewed(p,fn,...)
 local opened=p.present and p.present(true) or false
 local results=X4LAN_UI_REPLAY_CORE.held(p.env or {},fn,...)   -- a frame of ours stays under it (X4's restricted functions)
 if opened then p.present(false) end
 if not results[1] then error(results[2],0) end
 return results[2]
end
-- A stock menu function that may PAY, called from the probe's own frame, runs as this player's click (the replay core's
-- S.click form): outside the probe's frame, in this client's presentation scope, so what it allocates is this client's
-- and a claimed call in it is captured: one batch, applied on every client at the same tick, in the slot's order.
-- The stock Helper.getPlotData pays a plot in space nobody owns by itself (C.PayBuildPlotSize when the plot is bigger
-- than what was bought); run from the probe's frame it paid on the clicking client alone, inside its presentation:
-- the MD cue of the paid plot event was refused into the slot's scope and stopped that client with 161 (12 Dec, the
-- owner's game: player 2 placed a plot in space nobody owns and its game froze); for player 1 it would be a desync.
-- When the call would not be captured (no local mark, inside an apply) nothing runs: true and the results, or false, why.
function K.as_click(p,fn,...)
 local gate=p.gate
 if not p.local_mark or not gate or not gate.ui_replay_local then return false,'no_local_mark' end
 p.local_mark(0)
 local opened=p.present and p.present(true) or false
 local results
 if (p.own_slot or 1)>1 and not opened then results={n=2,false,'no_player_scope'}
 elseif gate.ui_replay_local()==1 then results=X4LAN_UI_REPLAY_CORE.held(p.env or {},fn,...)
 else results={n=2,false,'not_local'} end
 if opened then p.present(false) end
 p.local_mark(1)
 return unpack(results,1,results.n)
end
-- A stock menu's table by name, when it is on screen.
function K.shown_menu(p,name)
 for _,menu in ipairs(p.menus and p.menus() or {}) do
  if type(menu)=='table' and menu.name==name then return menu.shown and menu or nil end
 end
end
-- The builders of the open station page. The stock page counts them only while it is drawn, and it opens again in the click
-- that sends one. In a session the order lands some steps later, and X4 notes the ship as this station's builder only in the
-- first turn of its order's script, which no call tells us: the page went on saying that there is none, and the player hired
-- a second one for the fee once more (a player's game, 28 Dec: two ships, 100,000). Asked each frame, drawn once for a new
-- number: one more, one less, by whoever.
function K.builders_frame(S,p,tick)
 local m=K.shown_menu(p,'StationConfigurationMenu')
 local list=m and m.constructionvessels
 if type(list)~='table' or not m.buildstorage or m.buildstorage==0 or m.activatemap then S.builders_drawn=nil;return end
 local now=tonumber(p.C.GetNumAssignedConstructionVessels(m.buildstorage))
 if now==#list then S.builders_drawn=nil;return end
 local key=tostring(m.buildstorage)..':'..tostring(now)
 if S.builders_drawn==key or m.noupdate or m.contextMode then return end   -- a slider held, a box open: next frame again
 S.builders_drawn=key
 m.refresh=(p.env.getElapsedTime and p.env.getElapsedTime() or 0)-1
 p.log(string.format('UI_BUILD_BUILDERS tick=%s shown=%d now=%s',tostring(tick),#list,tostring(now)))
end
-- The station overview (Logical Station Overview) draws its open node, or the whole chart, right after each of its
-- calls (a ticked box, Confirm of the account, the trade wares): in a session the call lands a few ticks later, so the
-- menu drew the state from before it: "Automatic pricing" stayed ticked and no price slider came, although the
-- override was set on every client (run mg2, 18 Nov). The menu's own draw functions are noted (wrapped once); when a
-- station call of this client's own player lands shortly after such a draw, the menu draws again, by its own flags.
-- A slider's own steps make no draw in the stock menu and make none here (a draw would take the slider from the hand).
-- 'Shortly' in seconds or in steps of the game: a call lands a few steps after it was made (3 to 8, 26 seen on a slow line),
-- but an autosave stops the steps for seconds, and a page not drawn then kept a button that did the opposite (test game,
-- 29 Dec: 'create' behind a save of 4.2 s, so the next click made the offer again instead of taking it away).
K.OVERVIEW_WINDOW=0.75
K.OVERVIEW_STEPS=40
function K.overview_frame(S,p,R,now,tick)
 local menu=K.shown_menu(p,'StationOverviewMenu')
 if not menu then return end
 if not menu.x4lan_draw_noted then
  menu.x4lan_draw_noted=true
  for _,name in ipairs({'updateExpandedNode','display'}) do
   local orig=menu[name]
   if type(orig)=='function' then
    menu[name]=function(...)
     local t=p.env.getElapsedTime and p.env.getElapsedTime() or 0
     if name=='display' then S.overview_whole,S.overview_whole_at=t,S.overview_tick else S.overview_node,S.overview_node_at=t,S.overview_tick end
     return orig(...)
    end
   end
  end
 end
 S.overview_tick=tick
 K.overview_limits(S,p)
 if S.limits and K.limits_sweep(S.limits,p) then pcall(K.limits_shown,S.limits,p,menu) end
 if not R or R.applied_station==S.station_seen then return end
 S.station_seen=R.applied_station
 if S.limits then pcall(K.limits_shown,S.limits,p,menu) end
 local function shortly(drawn,at) return drawn and (now-drawn<K.OVERVIEW_WINDOW or tick and at and tick-at<=K.OVERVIEW_STEPS) end
 if shortly(S.overview_whole,S.overview_whole_at) then
  -- the chart's nodes are read by the menu's own setup, as its trade ware Confirm does before it draws
  if type(menu.setupFlowchartData)=='function' then K.viewed(p,menu.setupFlowchartData) end
  menu.refresh=true
 elseif shortly(S.overview_node,S.overview_node_at) then menu.refreshnode=now end
end
-- The limits and prices of the overview's open ware: X4's page reads them back right after its own call and once more in
-- every frame, and in two cases it also WRITES while it draws: a product that is bought too gets its buy limit set to the
-- value just read, a resource that is sold too its sell limit (Helper.onExpandLSOStorageNode). In X4 alone both are
-- without effect. In a session the call runs some ticks later, so
--  - the page's own write landed as "a call of mine", the page was drawn again (K.overview_frame) and wrote again, without
--    an end, and each round put the value from before over the one the player had chosen meanwhile (players' game on
--    0.29.5, 27 Dec: 1,187 buy limits of one player, the sliders jumped back all the time);
--  - a slider showed the old value until its call had run.
-- So, on this client's screen: a write the page makes while it draws goes out only when it changes something and no call of
-- this player for the same limit is on its way, and the value asked last is shown for K.LIMIT_KEEP seconds, by when its call has run (the world
-- holds the same value then) or was refused (the world's value shows again). Every slot's client alike.
-- A limit taken away (the page's 'remove offer') is such a call too: the page is drawn at once, still finds the offer, and
-- would write it back; X4 writes at least 1, so where the world's limit is 0 its value is never the one that stands.
K.LIMIT_KEEP=2
K.LIMITS={buy={set='setBuyLimit',clear='clearBuyLimit',get='GetContainerBuyLimit',has='HasContainerBuyLimitOverride',on='GetContainerWareIsBuyable',
  slider='slider1',show='updateSlider1',cell='LSOStorageNodeBuySlider'},
 sell={set='setSellLimit',clear='clearSellLimit',get='GetContainerSellLimit',has='HasContainerSellLimitOverride',on='GetContainerWareIsSellable',
  slider='slider2',show='updateSlider2',cell='LSOStorageNodeSellSlider'}}
K.LIMIT_ROWS={autostorageslider='stock',autobuylimitslider='buy',autoselllimitslider='sell',autobuypriceslider='buyprice',autosellpriceslider='sellprice'}
local function limit_now(p) return p.env.GetCurRealTime and p.env.GetCurRealTime() or p.env.getElapsedTime() end
local function limit_key(container,ware,kind) return tostring(container)..'|'..tostring(ware)..'|'..kind end
function K.limit_ask(L,p,container,ware,kind,value,cleared)   -- cleared: taken away, no value to show
 L.asked[limit_key(container,ware,kind)]=(value or cleared) and {value=tonumber(value),at=limit_now(p)} or nil
end
function K.limit_asked(L,container,ware,kind)
 local a=L.asked[limit_key(container,ware,kind)]
 return a and a.value
end
-- true: a value asked for is no longer kept
function K.limits_sweep(L,p)
 if not next(L.asked) then return false end
 local t,over=limit_now(p),false
 for key,a in pairs(L.asked) do if t-a.at>K.LIMIT_KEEP or t<a.at then L.asked[key]=nil;over=true end end
 return over
end
-- The page's node (its two marks) with the values asked last.
function K.limits_node(L,node,container,ware)
 if type(node)~='table' or type(node.properties)~='table' then return end
 for kind,d in pairs(K.LIMITS) do
  local value=K.limit_asked(L,container,ware,kind)
  if value and (tonumber(node.properties[d.slider]) or -1)>=0 then
   node[d.show](node,math.max(0,math.min(tonumber(node.properties.max) or value,value)))
   L.shown=L.shown+1
  end
 end
end
-- A call of this player has landed, or a value asked for is no longer kept: the two limit sliders of the open table take the
-- world's values (a new storage level moves the automatic limits; X4 caps or refuses a limit) unless one was asked for
-- since; not while the player holds a slider.
function K.limits_shown(L,p,menu)
 if menu.noupdate or not p.env.SetSliderCellValue then return end
 local node=menu.expandedNode
 local data=type(node)=='table' and node.customdata and node.customdata.nodedata
 if not data or not L.container then return end
 for kind,d in pairs(K.LIMITS) do
  local cell=p.env.Helper[d.cell]
  if type(cell)=='table' and cell.ware==data.ware and cell.widget and cell.widget.id then
   local value=K.limit_asked(L,L.container,data.ware,kind) or tonumber(p.C[d.get](L.container,data.ware))
   p.env.SetSliderCellValue(cell.widget.id,math.max(0,math.min(tonumber(cell.widget.properties.max) or value,value)))
  end
 end
end
function K.overview_limits(S,p)
 local H=p.env.Helper
 if S.limits or type(H)~='table' or not p.C then return end
 for _,name in ipairs({'onExpandLSOStorageNode','updateLSOStorageNode','onSliderChangedLSOStorageNode','setBuyLimit','setSellLimit','clearBuyLimit',
  'clearSellLimit','slidercellStorageLevelOverride','slidercellStorageWarePriceOverride','checkboxStorageLevelOverride','checkboxStorageWarePriceOverride'}) do
  if type(H[name])~='function' then
   if not S.limits_missing then S.limits_missing=true;p.log('UI_OVERVIEW_LIMITS on=false missing='..name) end
   return
  end
 end
 for _,line in ipairs({'int32_t GetContainerBuyLimit(uint64_t,const char*);','int32_t GetContainerSellLimit(uint64_t,const char*);',
  'bool HasContainerBuyLimitOverride(uint64_t,const char*);','bool HasContainerSellLimitOverride(uint64_t,const char*);',
  'bool GetContainerWareIsBuyable(uint64_t,const char*);','bool GetContainerWareIsSellable(uint64_t,const char*);'}) do pcall(K.ffi_lib().cdef,line) end
 local L={asked={},draws=0,kept=0,sent=0,shown=0}
 S.limits=L
 local held=X4LAN_UI_REPLAY_CORE.held
 for kind,d in pairs(K.LIMITS) do
  local set,clear=H[d.set],H[d.clear]
  H[d.set]=function(menu,container,ware,limit,...)
   if L.drawing then
    local C=p.C
    if L.asked[limit_key(container,ware,kind)] or (C[d.has](container,ware) and C[d.on](container,ware) and tonumber(C[d.get](container,ware))==tonumber(limit)) then
     L.kept=L.kept+1
     return
    end
    L.sent=L.sent+1
   end
   K.limit_ask(L,p,container,ware,kind,limit)
   return set(menu,container,ware,limit,...)
  end
  H[d.clear]=function(menu,container,ware,...)
   K.limit_ask(L,p,container,ware,kind,nil,true)
   return clear(menu,container,ware,...)
  end
 end
 local stock_level,stock_price=H.slidercellStorageLevelOverride,H.slidercellStorageWarePriceOverride
 H.slidercellStorageLevelOverride=function(menu,container,ware,value,...)
  if value then K.limit_ask(L,p,container,ware,'stock',value) end
  return stock_level(menu,container,ware,value,...)
 end
 H.slidercellStorageWarePriceOverride=function(container,ware,buying,value,...)
  if value then K.limit_ask(L,p,container,ware,buying and 'buyprice' or 'sellprice',value) end
  return stock_price(container,ware,buying,value,...)
 end
 local box_level,box_price=H.checkboxStorageLevelOverride,H.checkboxStorageWarePriceOverride
 H.checkboxStorageLevelOverride=function(menu,container,ware,...)
  K.limit_ask(L,p,container,ware,'stock',nil)
  return box_level(menu,container,ware,...)
 end
 H.checkboxStorageWarePriceOverride=function(menu,container,ware,row,buying,...)
  K.limit_ask(L,p,container,ware,buying and 'buyprice' or 'sellprice',nil)
  return box_price(menu,container,ware,row,buying,...)
 end
 local drag=H.onSliderChangedLSOStorageNode
 H.onSliderChangedLSOStorageNode=function(container,node,nodedata,index,value,...)
  if value and p.env.GetWareProductionLimit then   -- the value X4 sends: at least 1, at most the storage kept for the ware
   K.limit_ask(L,p,container,nodedata.ware,index==1 and 'buy' or 'sell',math.max(1,math.min(value,p.env.GetWareProductionLimit(container,nodedata.ware))))
  end
  return drag(container,node,nodedata,index,value,...)
 end
 local update=H.updateLSOStorageNode
 H.updateLSOStorageNode=function(menu,node,container,ware,...)
  if not next(L.asked) then return update(menu,node,container,ware,...) end
  local r=held(p.env,update,menu,node,container,ware,...)
  if not r[1] then error(r[2],0) end
  K.limits_node(L,node,container,ware)
  return unpack(r,2,r.n)
 end
 local expand=H.onExpandLSOStorageNode
 H.onExpandLSOStorageNode=function(menu,container,a,ftable,b,nodedata,...)
  L.draws,L.container,L.drawing=L.draws+1,container,true
  local r=held(p.env,expand,menu,container,a,ftable,b,nodedata,...)
  L.drawing=false
  if not r[1] then error(r[2],0) end
  if next(L.asked) and type(ftable)=='table' then
   for _,row in ipairs(ftable.rows or {}) do
    local kind=type(row.rowdata)=='string' and K.LIMIT_ROWS[row.rowdata]
    local value=kind and K.limit_asked(L,container,nodedata.ware,kind)
    local cell=value and row[1]
    if cell and cell.type=='slidercell' then
     cell.properties.start=math.max(tonumber(cell.properties.min) or 0,math.min(tonumber(cell.properties.max) or value,value))
     L.shown=L.shown+1
    end
   end
  end
  return unpack(r,2,r.n)
 end
 p.log('UI_OVERVIEW_LIMITS on=true')
end
-- After a batch of `slot` ran here (seen: what each record did), this client's open menus catch up; display only,
-- nothing here reaches the game. The station menu: a plan commit of this client's own player reloads the station's
-- plan (the stock menu's own timed reload, held back at the click); another player's commit does the same while this
-- player has no unconfirmed changes, and is told to this player when it has (its own Confirm would replace that plan
-- with one that does not hold the other player's modules). Money and builders: the plan side is drawn again. The
-- map's plot list: this player's new plot is selected as the stock map selects it when ReserveBuildPlot answers.
function K.applied(S,p,slot,seen)
 local own=slot==(p.own_slot or 1)
 local now=p.env.getElapsedTime and p.env.getElapsedTime() or 0
 local plan,other,plot,mod_changed=false,false,nil,false
 for _,what in ipairs(seen) do
  if what:find('^SetConstructionSequenceFromConstructionMap') or what:find('^CancelConstruction') then plan=true
  elseif what:find('^ReserveBuildPlot=') then plot=what:match('^ReserveBuildPlot=(%d+)$')
  else
   other=true
   if not what:find(' skipped=') and (what:find('^Install%a*Mod') or what:find('^Dismantle%a*Mod') or what:find('^SetPaintModLocked')) then
    mod_changed=true
   end
   -- a plot was resized, paid or removed: the open menus read the plot again once the calls have stopped coming
   -- (a person holds a size arrow: every step is its own call, applied a few ticks after its click)
   if what:find('^ExtendBuildPlot') or what:find('^PayBuildPlotSize') or what:find('^RemoveBuildPlot') then
    S.plot_settle=now+0.4
    S.plot_box=true   -- its box follows at once (K.plot_box)
    -- the paid check (K.plot_paid_check) once the burst has stopped, by ticks: every client at the same tick
    S.plot_paid_at=(S.tick or 0)+K.PLOT_PAID_TICKS
    if what:find('^ExtendBuildPlot=1') then S.plot_resizer=slot end
   end
  end
 end
 local shipcfg=K.shown_menu(p,'ShipConfigurationMenu')
 if shipcfg and mod_changed then
  pcall(K.viewed,p,function()
   if type(shipcfg.prepareModWares)=='function' then shipcfg.prepareModWares() end
   if type(shipcfg.getDataAndDisplay)=='function' then
    shipcfg.getDataAndDisplay(shipcfg.upgradeplan,shipcfg.crew,nil,nil,true)
   else
    shipcfg.refresh=true
   end
  end)
 end
 local station=K.shown_menu(p,'StationConfigurationMenu')
 if station then
  if plan then
   if own then S.plan_pending=nil end
   local id=K.plan_station(seen)
   K.plan_row(S,p,station,slot,seen)
   if id and not own and id~=K.menu_station(p,station) then   -- another player's plan of another station: this one is as it was
   elseif own and S.plan_waiting then                          -- the shared wait opened at the click reloads (K.plan_wait)
   elseif own or not station.haschanges then K.plan_settle_begin(S,p,station,slot,seen,now)
   elseif p.notify then pcall(p.notify,'Multiplayer: another player changed the plan of this station. Cancel your module changes to see it.') end
  elseif other then station.refresh=station.refresh or now end
 end
 local map=K.shown_menu(p,'MapMenu')
 if map and own and plot and plot~='0' and map.mode=='selectbuildlocation' and type(map.updatePlotData)=='function' then
  S.plot_select={slot=slot,plot=plot,menu=map,record=map.plotData}   -- selected as this player's click (K.plot_select)
 elseif map and map.infoTableMode=='plots' and (plot or other) and type(map.refreshInfoFrame)=='function' then
  map.over=true      -- the stock map's own "draw the info frame again" flag (updatePlotData sets it)
 end
 if own and plot and not (map and plot~='0' and map.mode=='selectbuildlocation') then
  K.plot_row(p,slot,plot,map,plot=='0' and 'no_plot' or not map and 'no_map' or 'mode_'..tostring(map.mode))
  if plot=='0' and p.notify then pcall(p.notify,'X4 could not reserve the new plot. Choose another location and try again.') end
 end
end
-- A placement that fails in the map can leave no event at all on the host. Record the
-- local attempt separately from the later reservation. Never retry a reservation here.
function K.watch_plot_pick(S,p,map)
 local select_target=map.onRenderTargetSelect
 if type(select_target)~='function' then return end
 map.onRenderTargetSelect=function(...)
  local d=map.plotData
  if map.mode~='selectbuildlocation' or not (d and d.active) then return select_target(...) end
  local results=X4LAN_UI_REPLAY_CORE.held(p.env,select_target,...)
  local status=not results[1] and 'error' or not d.active and 'placement_ended' or 'still_active'
  if status=='still_active' and map.holomap and map.holomap~=0 then
   local ok,valid=pcall(function() return p.C.IsCurrentBuildMapPlotValid(map.holomap) end)
   if ok and valid==false then status='invalid_location' end
  end
  p.log(string.format('UI_BUILD_PLOT_PICK tick=%s slot=%d sector=%s status=%s%s',tostring(S.tick),p.own_slot or 1,
    tostring(d.sector),status,results[1] and '' or ' why='..tostring(results[2])))
  if not results[1] then error(results[2],0) end
  return unpack(results,2,results.n)
 end
end
-- This player's new plot selected in the map, as the stock map selects it when ReserveBuildPlot answers: from the
-- families' part of the probe's frame (S.frame), right after the apply that landed it, as this player's click
-- (K.as_click: the stock plot record's own payment for space nobody owns is captured, every client pays once at its
-- apply). Not capturable: nothing selected, said in the row (the menu's own next update selects it).
function K.plot_select(S,p)
 local want=S.plot_select
 if not want then return end
 S.plot_select=nil
 local map=K.shown_menu(p,'MapMenu')
 if not (map and map.mode=='selectbuildlocation' and type(map.updatePlotData)=='function') then
  K.plot_row(p,want.slot,want.plot,map,not map and 'no_map' or 'mode_'..tostring(map.mode))
  return
 end
 -- A just-created plot can exist before it has a shared identity. X4's selection
 -- and redraw both try to pay it in unclaimed space. The build capture requires
 -- the nonzero check in the last four bytes of the reference (uirep_check_of).
 -- Wait for that check, without reserving again or replacing a newer selection.
 if want.wait and (map~=want.menu or map.plotData~=want.record or (map.plotData and map.plotData.active)) then
  K.plot_row(p,want.slot,want.plot,map,'selection_changed')
  return
 end
 if p.gate and p.gate.ui_replay_ref then
  local ref=p.gate.ui_replay_ref(want.plot)
  if not ref or ref:sub(-8)=='00000000' then
   want.wait=(want.wait or 0)+1
   if want.wait<=8 then S.plot_select=want
   else K.plot_row(p,want.slot,want.plot,map,'unmapped') end
   return
  end
 end
 local ok,why=K.as_click(p,function()
  map.updatePlotData(p.env.ConvertStringTo64Bit(want.plot),true)
  if type(map.refreshInfoFrame)=='function' then map.refreshInfoFrame() end
 end)
 K.plot_row(p,want.slot,want.plot,map,ok and 'selected' or 'unselected_'..(tostring(why):gsub('[^%w_]','_')))
end
-- The clicking client's row after its own new plot landed (a report of 12 Dec 2026: player 2 could not click the
-- Buy licence button, while the host's log held no row of that player's plot menu): every input of the stock map's
-- "Buy licence" button (menu_map.lua: active = placed and not fullypaid and isinownedspace and affordable) as this client's
-- menu holds it, and the wallet the menu compares. Log only: nothing reaches the game.
function K.plot_row(p,slot,plot,map,how)
 if not p.log then return end
 local d=map and type(map.plotData)=='table' and map.plotData or {}
 local money=p.env and p.env.GetPlayerMoney and select(2,pcall(p.env.GetPlayerMoney))
 p.log(string.format('UI_BUILD_PLOT slot=%d plot=%s how=%s component=%s placed=%s fullypaid=%s owned_space=%s affordable=%s price=%s money=%s',
  slot,tostring(plot),how,tostring(d.component),tostring(d.placed),tostring(d.fullypaid),tostring(d.isinownedspace),
  tostring(d.affordable),tostring(d.price),tostring(money)))
end
-- The station menu's reload of the plan after a commit (K.applied; the game of 7 Dec 2026: station building went wrong).
-- The stock menu reloads 0.1 s after its Confirm (menu.updatePlan: ShowConstructionMap(holomap, station, "", false), the
-- station's planned sequence into the construction map). The commit only makes the build task; the station's planned
-- sequence is the build processor's task, and X4's build storage script takes the new task over in its handler of
-- event_build_added (aiscripts/build.buildstorage.xml process_build), at its next turn in the simulation. In a session
-- the commit runs at its apply, in the probe's frame, and the reload made right there read the plan from before the
-- commit: a new station's menu went empty (the plan was "gone" and was put in again by hand), a standing station's
-- menu showed its old plan, while the confirmed plan was building on every client. Now the reload waits until the
-- station's planned sequence is no longer the base the plan was made against (gate.ui_build_planned; the apply's row
-- names the base), at most K.PLAN_SETTLE_LIMIT seconds. Display only: what reaches the game is unchanged. Both through
-- the replay core's shared menu wait (X4LAN_UI_MENUS U.wait): this client's own Confirm from the click (K.plan_wait: the
-- commit of this station lands, then the planned sequence is no longer the base read at the click), another player's
-- commit of the station this menu shows from its apply (K.plan_settle_begin, while this player has no changes).
K.PLAN_SETTLE_LIMIT=20
K.PLAN_LANDED_SETTLE=3   -- seconds after this client's own commit landed: the menu is drawn again even if the planned sequence kept its base
function K.now(p)
 local env=p and p.env
 if env and env.getElapsedTime then local ok,t=pcall(env.getElapsedTime);if ok and type(t)=='number' then return t end end
 return os.clock()
end
K.PLAN_WHAT='^SetConstructionSequenceFromConstructionMap task=(%d) plan=(%x+) base=(%x+) station=(%d+)'
-- The station of the batch's plan commit (its apply's row), or nil; the open station menu's station as decimal digits.
function K.plan_station(seen)
 local id
 for _,what in ipairs(seen) do local _,_,_,s=what:match(K.PLAN_WHAT);id=s or id end
 return id
end
function K.menu_station(p,station)
 return station and station.container and (tostring(p.env.ConvertIDTo64Bit(station.container)):gsub('ULL$','')) or nil
end
-- At the click of Confirm (K.AFTER): the shared wait for this commit (nil without the replay core's menus or a reader).
function K.plan_wait(S,menu)
 local p=S.p
 local U=p and p.replay and p.replay.menus
 local id=K.menu_station(p,menu)
 local planned=p and p.gate.ui_build_planned
 local base=id and planned and planned(id)
 if S.plan_waiting then S.plan_waiting.cancel();S.plan_waiting=nil end
 if not (U and U.wait and base) then return end
 -- the menu had unconfirmed changes at the click (the wrapper reads it before the stock Confirm; unknown: as changed)
 local changed=S.click_changes~=false
 local task,landed_at,why
 local w
 -- a plan in many parts (S.sending: the session's sent()) arrives part by part: the wait is kept that much longer
 local keep=K.PLAN_SETTLE_LIMIT+(S.sending and math.ceil(S.sending.parts/K.SEND_STEPS_PER_S) or 0)
 w=U.wait{name='station_plan',keep=keep,local_call=false,
  -- this station's commit ran (applied; or skipped, the same on every client: the menu shows what the station holds)
  landed=function(what)
   if not what:find('^SetConstructionSequenceFromConstructionMap') then return false end
   local t1,_,_,s=what:match(K.PLAN_WHAT)
   if t1 and s~=id then return false end
   task=t1 or 'skipped'
   why=not t1 and what:match('skipped=(%S+)') or nil
   landed_at=K.now(p)
   return true
  end,
  -- X4's build storage took the task over: the planned sequence is no longer the one the plan was made against; or
  -- K.PLAN_LANDED_SETTLE seconds after the landing anyway (a plan equal to the station's planned one never changes it:
  -- the owner's game of 19 Dec, player 2, nine Confirms in a row each waited the whole keep and the menu never redrew)
  after=function()
   if task~='1' or K.PLAN_SETTLE_OFF then return true end
   local fp=planned(id)
   if fp==nil or fp~=base then return true end
   return landed_at~=nil and K.now(p)-landed_at>=K.PLAN_LANDED_SETTLE
  end,
  redraw=function()
   if S.plan_waiting==w then S.plan_waiting=nil end
   local fp=planned(id)
   local taken=fp~=nil and fp~=base
   -- the stock reload (the station's planned sequence into the editor) only when it shows what the player confirmed:
   -- X4 took the plan, or the player had no changes. Else the editor keeps the player's changes and one line says why
   -- (the owner's game of 19 Dec 2026, player 2: the reload drew the station's old plan over his edits, 'reset the plan')
   if taken or not changed or K.PLAN_SETTLE_OFF then
    local m=K.shown_menu(p,'StationConfigurationMenu')
    if m and K.menu_station(p,m)==id then m.updatePlan=p.env.getElapsedTime and p.env.getElapsedTime() or 0 end
   else
    K.plan_kept(S,id,task,why)
   end
   -- X4 had not yet taken the plan over: drawn once more when it has (display only)
   if task=='1' and not taken and not K.PLAN_SETTLE_OFF then K.plan_late(p,U,id,base,planned) end
  end}
 S.plan_waiting=w
 return w
end
-- One line for an own Confirm whose plan is not the station's plan (K.plan_wait): by what its commit did on every client.
K.PLAN_SKIPPED={plan_changed='the station\'s plan changed before yours arrived',plot_changed='the plot changed before your plan arrived',
 owner='the station is not your company\'s',gone='the station is gone',plan_off='station plans are not shared in this session',
 macro='a module of it is unknown to another player\'s game',connection='a module connection of it is unknown to another player\'s game'}
function K.plan_kept_text(task,why)
 if task=='1' then
  return 'Multiplayer: your station plan reached every player, but the station has not switched to it yet. Your changes stay in the editor.'
 elseif task=='0' then
  return 'Multiplayer: your station plan was not taken - X4 made no build task from it. Your changes stay in the editor.'
 elseif task=='skipped' then
  return 'Multiplayer: your station plan was not applied - '..(K.PLAN_SKIPPED[why or ''] or tostring(why or 'refused'))..'. Your changes stay in the editor.'
 end
 return 'Multiplayer: your station plan has not arrived yet. Your changes stay in the editor; press Confirm again if it does not.'
end
function K.plan_kept(S,id,task,why)
 local p=S.p
 p.log(string.format('UI_BUILD_PLAN_KEPT tick=%s station=%s task=%s why=%s',tostring(S.tick or '-'),tostring(id),tostring(task or '-'),tostring(why or '-')))
 if p.notify then pcall(p.notify,K.plan_kept_text(task,why)) end
end
-- The second drawing of K.plan_wait: the planned sequence leaves the commit's base later than K.PLAN_LANDED_SETTLE (only
-- then: at the end of its keep without that, the editor keeps what it shows).
function K.plan_late(p,U,id,base,planned)
 U.wait{name='station_plan_late',landed=false,keep=K.PLAN_SETTLE_LIMIT,local_call=false,
  after=function() local fp=planned(id);return fp==nil or fp~=base end,
  redraw=function()
   local fp=planned(id)
   if fp~=nil and fp==base then return end
   local m=K.shown_menu(p,'StationConfigurationMenu')
   if m and K.menu_station(p,m)==id then m.updatePlan=p.env.getElapsedTime and p.env.getElapsedTime() or 0 end
  end}
end
-- The measurement at every plan apply this menu sees: its station's planned sequence then, the plan the map shows.
function K.plan_row(S,p,station,slot,seen)
 local task,base,id
 for _,what in ipairs(seen) do
  local t,_,b,s=what:match(K.PLAN_WHAT)
  if t then task,base,id=t,b,s end
 end
 if not id or not p.gate.ui_build_planned then return end
 local fp,count=p.gate.ui_build_planned(id)
 local entries=type(station.constructionplan)=='table' and #station.constructionplan or -1
 p.log(string.format('UI_BUILD_PLAN_APPLIED tick=%s slot=%d station=%s task=%s base=%s planned=%s/%s map=%d shown=%s',tostring(S.tick),slot,id,task,base,
  tostring(fp),tostring(count),entries,tostring(K.menu_station(p,station)==id)))
end
-- Another player's commit of the station this menu shows (this player has no unconfirmed changes), from its apply: the
-- shared wait opened at the apply (landed=false: the commit has run), the planned sequence no longer the commit's base.
-- Without the replay core's menus, a cancel, a plan X4 refused (no task), another station or no reader: the reload at
-- once, as before.
function K.plan_settle_begin(S,p,station,slot,seen,now)
 local task,base,id
 for _,what in ipairs(seen) do
  local t,_,b,s=what:match(K.PLAN_WHAT)
  if t then task,base,id=t,b,s end
 end
 local U=p.replay and p.replay.menus
 local planned=p.gate.ui_build_planned
 if not task or task~='1' or not planned or not (U and U.wait) or id~=K.menu_station(p,station) or K.PLAN_SETTLE_OFF then station.updatePlan=now;return end
 U.wait{name='station_plan_other',landed=false,keep=K.PLAN_SETTLE_LIMIT,local_call=false,
  after=function() local fp=planned(id);return fp==nil or fp~=base end,
  redraw=function()
   local m=K.shown_menu(p,'StationConfigurationMenu')
   if m and K.menu_station(p,m)==id then m.updatePlan=p.env.getElapsedTime and p.env.getElapsedTime() or 0 end
  end}
end
-- The research page's tab, and its button on a headquarters' own pages. X4 offers both when one value stands in the book
-- of the world's one player (CanResearch), and that is player 1 on every PC: a player with a company and a headquarters
-- of their own had done the story, the value stood in their own book, and the page the story waits for had no tab (the
-- owner, 1 Jan 2027, row 413). Here it is offered as well when the value stands in the book of a player of this
-- company: this player's own, or anybody's in one shared company, as the research itself is. Nothing X4 offers by
-- itself is taken away, and nothing but this PC's picture changes.
-- research_tab= in UI_BUILD_STATUS: how often asked, offered by a book, and how many of these X4 had refused.
K.RESEARCH_MARK='$x4ep1_hq_research_unlocked'
K.research_tab={asked=0,book=0,refused=0}
function K.research_open(p)
 local T,env=K.research_tab,p.env
 T.asked=T.asked+1
 local mine=p.companies[p.own_slot or 1]
 for k,company in ipairs(p.companies) do
  if company==mine then
   local ok,mark=pcall(function()
    local id=p.gate.ui_inventory_player(k)
    return id and env.GetNPCBlackboard(env.ConvertStringToLuaID(tostring(id)),K.RESEARCH_MARK)
   end)
   if ok and mark and mark~=0 then
    T.book=T.book+1
    local asked,x4=pcall(function() return p.C.CanResearch() end)
    if asked and x4==false then T.refused=T.refused+1 end
    return true
   end
  end
 end
 return false
end
function K.research_arm(S,p)
 local H,env=p.env.Helper,p.env
 if S.research_armed~=nil or type(H)~='table' or not p.C then return end
 S.research_armed=type(p.companies)=='table' and p.gate.ui_inventory_player~=nil and type(env.GetNPCBlackboard)=='function'
  and type(H.checkTopLevelConditions)=='function' and type(H.createRightSideBar)=='function'
 if not S.research_armed then return end
 pcall(K.ffi_lib().cdef,'bool CanResearch(void);')
 pcall(K.ffi_lib().cdef,'bool IsHQ(uint64_t);')
 local function offered(entry)   -- the same entry without its question
  local copy={}
  for key,value in pairs(entry) do copy[key]=value end
  copy.canresearch=nil
  return copy
 end
 local check,bar,held=H.checkTopLevelConditions,H.createRightSideBar,X4LAN_UI_REPLAY_CORE.held
 H.checkTopLevelConditions=function(entry,...)
  if type(entry)=='table' and entry.canresearch==true and K.research_open(p) then entry=offered(entry) end
  return check(entry,...)
 end
 H.createRightSideBar=function(menu,frame,container,...)
  local list=H.rightSideBar
  local ok,hq=pcall(function() return env.GetComponentData(container,'isplayerowned') and p.C.IsHQ(container) end)
  if not (ok and hq and type(list)=='table' and K.research_open(p)) then return bar(menu,frame,container,...) end
  local mine={}
  for i,entry in ipairs(list) do mine[i]=entry.canresearch==true and offered(entry) or entry end
  H.rightSideBar=mine
  local r=held(env,bar,menu,frame,container,...)
  H.rightSideBar=list
  if not r[1] then error(r[2],0) end
  return unpack(r,2,r.n)
 end
end
-- The green box round a plot, drawn from the size the plot has now, as X4's menus do it behind every step of a slider.
-- In the step in which a change landed, not when they have stopped coming: a person drags, each change lands 5 to 19
-- steps behind the last one and put the drawing off once more, and the box stood at the old size all the while (the
-- owner, 1 Jan 2027, row 406; MEASURED in their round, 109,452 to 109,571). X4 copies the plot's size into the map's
-- own record and no more (0x1dd4a0), so nothing of the page is made anew. plot_boxes= in UI_BUILD_STATUS: how often,
-- each PC's own, above 0 this stands.
K.plot_boxes=0
function K.plot_box(p)
 local station=K.shown_menu(p,'StationConfigurationMenu')
 if station and type(station.plotData)=='table' and station.plotData.component and station.holomap and station.holomap~=0 then
  p.C.UpdateConstructionMapBuildPlot(station.holomap);K.plot_boxes=K.plot_boxes+1
 end
 local map=K.shown_menu(p,'MapMenu')
 if map and map.infoTableMode=='plots' and type(map.plotData)=='table' and map.plotData.placed and map.plotData.component and map.holomap and map.holomap~=0 then
  p.C.UpdateMapBuildPlot(map.holomap);K.plot_boxes=K.plot_boxes+1
 end
end
-- The open menus read a plot again (K.applied's plot_settle): the stock menus do it right after ExtendBuildPlot and
-- PayBuildPlotSize answer, when in a session the plot is still the old one: the box in the picture did not grow, the
-- size and the fee stayed, "Buy" seemed to do nothing (a person's report of run t2, 17 Nov), while the calls did land
-- on every client a few ticks later. Display only: the menu's own plot record, a redraw (the box: K.plot_box).
function K.plot_settled(S,p,now)
 local station=K.shown_menu(p,'StationConfigurationMenu')
 if station and type(station.plotData)=='table' and station.plotData.component and station.holomap and station.holomap~=0 then
  station.updatePlotData(station.plotData.component)
  station.refresh=station.refresh or now
 end
 local map=K.shown_menu(p,'MapMenu')
 if map and map.infoTableMode=='plots' and type(map.plotData)=='table' and map.plotData.placed and map.plotData.component and map.holomap and map.holomap~=0 then
  map.updatePlotData(map.plotData.component,true)
  map.refreshInfoFrame()
 end
end
-- A plot's size while this player's own is on its way. The stock menus send a slider's move as an addition to the size
-- they read last, and read it again as soon as the slider is let go: in a session that was the old size still, the slider
-- jumped back, and the growth drawn once more was added once more, past X4's 20 km an axis; from then on X4 threw the
-- menu away at every opening ("Start value is bigger than max select value", players' games, 29 Dec). The gate sends the
-- size to reach (plot_size.rs) and says here what the menus are to show: the stock record with that size and its price.
-- A plot that is too long already (a save of before) is shown cut to the limit, not below what the station's modules
-- need, those of the plan on the screen and those that stand; the next size this player draws puts it right everywhere.
function K.plot_shown(p,station,data)
 local env,C=p.env,p.C
 if type(data)~='table' or type(data.dimensions)~='table' then return end
 local id=tostring(env.ConvertStringTo64Bit(tostring(station))):gsub('ULL$','')
 local need,size,off=data.minimumdimensions or {},C.GetMinimumBuildPlotSize(station),C.GetMinimumBuildPlotCenterOffset(station)
 local least={}
 for i,side in ipairs({'posX','posY','posZ','negX','negY','negZ'}) do
  local axis=side:sub(4):lower()
  least[i]=math.max((need[side] or 0)*1000,size[axis]/2+(i<4 and off[axis] or -off[axis]))
 end
 local shown,px,py,pz,nx,ny,nz=p.gate.ui_build_plot(id,unpack(least))
 if shown~=1 and shown~=2 then return end
 local up,down=function(m) return math.ceil(m/1000) end,function(m) return math.floor(m/1000) end
 data.dimensions={posX=up(px),negX=down(nx),posY=up(py),negY=down(ny),posZ=up(pz),negZ=down(nz)}
 data.size={x=(px+nx)/1000,y=(py+ny)/1000,z=(pz+nz)/1000}
 local paid=tonumber(C.GetBuildPlotPayment(station,K.ffi_lib().new('bool[1]',0))) or 0
 data.price=tonumber(C.GetBuildPlotPrice(data.sector,data.position,px+nx,py+ny,pz+nz,env.GetComponentData(env.ConvertStringTo64Bit(tostring(station)),'owner')))-paid
 data.affordable=env.GetPlayerMoney()>=data.price
 data.fullypaid=not data.isinownedspace or data.price<=0
 return shown
end
-- The stock reader of a plot (Helper.getPlotData, every menu's) with K.plot_shown behind it; looked at each frame: a UI
-- reload makes a new one, a mod may put its own there.
function K.plot_reader(S,p)
 local H=p.env.Helper
 if type(H)~='table' or type(H.getPlotData)~='function' or not p.gate.ui_build_plot then return end
 local mine=H.x4lan_plot_reader
 if mine and mine.session==S and mine.reads==H.getPlotData then return end
 local stock=mine and mine.reads==H.getPlotData and mine.stock or H.getPlotData
 mine={session=S,stock=stock}
 mine.reads=function(station,...)
  local data=stock(station,...)
  local ok,why=pcall(K.plot_shown,p,station,data)
  if not ok and not S.plot_shown_why then S.plot_shown_why=true;p.log('UI_BUILD_MENU_ERROR tick='..tostring(S.tick)..' plot_shown why='..tostring(why)) end
  return data
 end
 H.x4lan_plot_reader,H.getPlotData=mine,mine.reads
end
-- A plot that was fully paid and is not any more after another player's resize (owner's game, 13 Dec 2026: "station
-- plots are getting unbought sometimes": a player enlarged a plot the other had bought; X4 leaves the added part of a
-- plot in a faction's space unpaid until "Buy", its rule for one player too, the earlier payment kept). Every client
-- reads the player's plots with the stock menu's own test (Helper.getPlotData: the paid size covers the size, and the
-- payment the price when the station moved) at the same tick once the plot calls have stopped; a plot that went from
-- fully paid to not gets one row on every client and one chat line on the clients of the players who did not resize
-- it (they see it in their own menu). Read only, display only: nothing here reaches the game. Coop only.
K.PLOT_PAID_TICKS=15
K.PLOT_PAID_CDEFS={'typedef struct { float x; float y; float z; } Coord3D;',
 'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;',
 'Coord3D GetBuildPlotSize(UniverseID stationid);','Coord3D GetPaidBuildPlotSize(UniverseID stationid);',
 'int64_t GetBuildPlotPayment(UniverseID stationid, bool* positionchanged);','UIPosRot GetObjectPositionInSector(UniverseID objectid);',
 'int64_t GetBuildPlotPrice(UniverseID sectorid, UIPosRot location, float x, float y, float z, const char* factionid);'}
-- One plot: fully paid (true/false), the part not paid (credits), its name; nil when it is no plot in a faction's space.
function K.plot_paid_of(p,station)
 local env,C=p.env,p.C
 local id=env.ConvertStringTo64Bit(tostring(station))
 local sector,name=env.GetComponentData(id,'sectorid','name')
 if not sector then return nil end
 local owner=env.GetComponentData(sector,'owner')
 if owner=='ownerless' or owner=='xenon' then return nil end    -- the stock test: space nobody owns is always paid
 local size,paid=C.GetBuildPlotSize(id),C.GetPaidBuildPlotSize(id)
 local moved=K.ffi_lib().new('bool[1]',0)
 local payment=tonumber(C.GetBuildPlotPayment(id,moved)) or 0
 if payment<=0 and paid.x<=0 and paid.y<=0 and paid.z<=0 then return nil end   -- never bought: no paid part to lose
 local full=tonumber(C.GetBuildPlotPrice(env.ConvertIDTo64Bit(sector),C.GetObjectPositionInSector(id),size.x,size.y,size.z,'player')) or 0
 local fully=paid.x>=size.x and paid.y>=size.y and paid.z>=size.z and ((not moved[0]) or payment>=full)
 return fully,math.max(0,full-payment),tostring(name or '')
end
-- Every plot of the player's: {decimal id = {fully, missing, name}}.
function K.plot_paid_scan(p)
 for _,line in ipairs(K.PLOT_PAID_CDEFS) do pcall(K.ffi_lib().cdef,line) end
 local out={}
 if type(p.env.GetContainedStationsByOwner)~='function' then return out end
 for _,station in ipairs(p.env.GetContainedStationsByOwner('player',nil,true) or {}) do
  local key=tostring(p.env.ConvertIDTo64Bit(station)):gsub('ULL$','')
  local ok,fully,missing,name=pcall(K.plot_paid_of,p,station)
  if ok and fully~=nil then out[key]={fully=fully,missing=missing,name=name} end
 end
 return out
end
-- The check at the tick after a burst of plot calls: rows and lines for the plots that went from fully paid to not.
function K.plot_paid_check(S,p,tick)
 local now=K.plot_paid_scan(p)
 local before,resizer=S.plot_paid,S.plot_resizer
 S.plot_paid,S.plot_resizer=now,nil
 if not before or not resizer then return 0 end
 local keys={}
 for key in pairs(now) do keys[#keys+1]=key end
 table.sort(keys)
 local lines=0
 for _,key in ipairs(keys) do
  local was,is=before[key],now[key]
  if was and was.fully and not is.fully then
   lines=lines+1
   local credits=string.format('%.0f',is.missing)   -- credits (the save keeps cents)
   p.log(string.format('UI_BUILD_PLOT_UNPAID tick=%d slot=%d station=%s missing=%s',tick,resizer,key,credits))
   if resizer~=(p.own_slot or 1) then
    local chat=p.env.X4LAN_CHAT or rawget(_G,'X4LAN_CHAT')
    local who=chat and chat.section and chat.section.name_of and (chat.section.shown or chat.section.name_of)(resizer) or ('Player '..resizer)
    if chat and chat.notice then
     pcall(chat.notice,string.format('%s enlarged the plot of %s: %s Cr of it is not bought yet.',who,is.name,credits))
    end
   end
  end
 end
 return lines
end
-- Every layout that exists checked: true and the missing type names, or nil and the first difference.
function K.check_layouts(ffi_)
 local missing={}
 for _,entry in ipairs(K.LAYOUTS) do
  local name,size,fields=entry[1],entry[2],entry[3]
  if pcall(ffi_.typeof,name) then
   if ffi_.sizeof(name)~=size then return nil,name..' size '..tostring(ffi_.sizeof(name)) end
   for field,offset in pairs(fields) do
    local ok,at=pcall(ffi_.offsetof,name,field)
    if not ok or at~=offset then return nil,name..'.'..field..' '..tostring(at) end
   end
  else missing[#missing+1]=name end
 end
 table.sort(missing)
 return true,missing
end
-- The families of a replay mask: build, assets (either may be off).
function K.parts(mask)
 local function has(bit) return math.floor(mask/bit)%2==1 end
 return has(K.FAMILY.build),has(K.FAMILY.assets)
end

-- Whether a replay mask holds every family of a list (by name).
function K.has_all(mask,names)
 for _,name in ipairs(names or {}) do
  local bit=K.ORDER_FAMILY[name] or K.FAMILY[name]
  if not bit or math.floor(mask/bit)%2~=1 then return false,name end
 end
 return true
end

-- A ship sale at the yard of a player's company that cannot pay the whole price (row 530): why, or nil. X4 cuts a payment to
-- what the station's own account holds and tells nobody, and the ships change hands all the same: with an empty account the
-- seller got nothing for them (MEASURED, sale4-02993a). X4's own companies pay from nowhere and are not asked. Read at the click,
-- where nothing is sent then, and again at the apply, behind what another player's sale took in the same step.
-- Also with Dynamic Sector Loading and the players apart, unlike the transfers of money: a PC that had another sum for a moment
-- would have paid another sum before, too, so the answer can only be apart where the payment was.
-- The second answer is what was seen, for the row SALE_YARD of every such sale: nil at a yard of X4's own companies. An owner
-- X4 does not tell leaves the sale to X4, and the row says 'unread': until 1 Jan 2027, 10:20 AM, that was so for every sale and
-- nothing said it. 'assert' hands on its message too, and X4's ConvertStringToLuaID refuses a second argument (sale530-0595w14).
function K.sale_short(gate,env,slot,args)
 local T=X4LAN_UI_TRADE
 local known,owner,has=pcall(function()
  local yard=T.id_text(env,args[2])
  local id=yard and env.ConvertStringToLuaID(yard)
  if not id then return end
  local owner=env.GetComponentData(id,'owner')
  local has=env.GetComponentData(id,'money')
  return owner,has
 end)
 if not known or type(owner)~='string' then return nil,'owner=unread why='..(known and type(owner) or tostring(owner)) end
 if not (owner=='player' or owner:match('^x4lan_player%d+$')) then return nil end
 local seen='owner='..owner..' price='..tostring(args[1])..' has='..tostring(has)
 local read,why=pcall(T.check_balance,gate,env,slot,'TransferMoneyToPlayer',args)
 if not read then return 'balance_unavailable',seen end
 return why,seen
end

-- Local capture only. The map quotes the rows that have no errors. Bind the credit to exactly those
-- hulls and their yard before a hook can refuse one or split the selection. These runtime IDs never
-- enter the network payload. The gate sends the usual portable references in its native records.
local function sale_selection(S,env,price,yard)
 local ffi=K.ffi_lib()
 local function id(value)
  if type(value)=='userdata' then value=env.ConvertIDTo64Bit(value) end
  if type(value)=='string' then value=env.ConvertStringTo64Bit((value:gsub('ULL$',''))) end
  -- X4 can also supply Lua numbers. Reject any ID that may already have lost precision.
  if type(value)=='number' then
   assert(value>0 and value<2^53 and value==math.floor(value),'unsafe numeric sale ID')
   return ffi.new('uint64_t',value)
  end
  assert(type(value)=='cdata' and value~=0,'expected a component ID, got '..type(value))
  return value
 end
 local station=id(yard)
 local list={station}
 if S.scope=='script.sell' then
  list[2]=id(S.sale_ship)
 else
  local quote=S.sale_menu and S.sale_menu.contextMenuData
  assert(S.scope=='MapMenu.buttonSellShips' and quote and quote.totalprice==price and id(quote.shipyard)==list[1])
  for _,row in ipairs(quote.ships) do
   if #row[2]==0 then list[#list+1]=id(row[1]) end
  end
 end
 assert(#list>=2 and #list<=255)
 -- X4 rejects a uint64_t array in ffi.string even with an explicit size.
 -- Keep all eight bytes, including embedded zeroes, in the local gate's byte order.
 local word=ffi.new('uint64_t[1]')
 local b=ffi.cast('const uint8_t*',word)
 for i,v in ipairs(list) do
  word[0]=v
  list[i]=string.char(b[0],b[1],b[2],b[3],b[4],b[5],b[6],b[7])
 end
 return table.concat(list),station
end

-- p: gate, C (ffi.C), env (the Lua globals), log, mask, replay (the replay core's session: codec context, ops, extras),
-- own_slot, factions (factions mode) or nil, notify(text) or nil, local_mark or nil, script (by absolute tick) or nil,
-- fund {tick, amount} or nil, menus() -> the stock menu tables (Menus).
function K.session(p)
 K.ffi=p.ffi
 local gate,env,log,R=p.gate,p.env,p.log,p.replay
 local build,assets=K.parts(p.mask)
 local function native_linux() return type(gate.platform)=='function' and gate.platform()=='linux' end
 local core=assert(X4LAN_UI_REPLAY_CORE,'ui build: the replay core first')
 local S={applying=false,captured=0,refused=0,scopes=0,batches=0,wrapped={},guarded={},build=build,assets=assets,plots={},p=p}
 local function on(id) local f=K.LUA_FAMILY[id];return (f=='build' and build) or (f=='assets' and assets) end
 local own_slot=p.own_slot or 1
 -- every line this family puts on the screen is also a row (UI_BUILD_NOTICE): a proof counts them
 if p.notify and not p.notify_rows then
  local shown=p.notify
  p.notify=function(text) log('UI_BUILD_NOTICE tick='..tostring(S.tick or '-')..' text='..tostring(text));return shown(text) end
  p.notify_rows=true
 end
 -- what is refused of this player: the row, and one chat line at most a minute (the replay core's S.say)
 local function word(text)
  if p.notify then pcall(p.notify,text) end
  if R and R.say then R.say(text) end
 end
 local trade=math.floor(p.mask/K.ORDER_FAMILY.trade)%2==1
 -- The order entries a hire needs, opened in the order block when their calls are all captured.
 if build and R and R.unblocked then
  for entry,needs in pairs(K.UNBLOCK) do if K.has_all(p.mask,needs) then R.unblocked[entry]=true end end
 end
 -- Stock functions, once per Lua state: the replay core's when it keeps them, else the global as it is now.
 local stock=env.X4LAN_UI_BUILD_STOCK
 if not stock then
  stock={}
  local kept=env.X4LAN_UI_REPLAY_STOCK or {}
  for _,name in ipairs(K.LUA) do stock[name]=kept[name] or env[name] end
  env.X4LAN_UI_BUILD_STOCK=stock
 end
 S.stock=stock
 local notice_at,sale_notice_at
 -- this client's batch that went out (gate.ui_build_flush): one of many parts is being sent (K.SEND_NOTICE_PARTS)
 local function sent()
  if not gate.ui_build_sent then return end
  local parts,seq,bytes=gate.ui_build_sent()
  if not parts then return end
  if parts<K.SEND_NOTICE_PARTS then return end   -- a short batch: no notice (an earlier long one keeps its own)
  S.sending={parts=parts,seq=seq,at=S.tick or 0}
  -- bytes: the parts' data (check and batch); the step its first part arrives is in UI_BUILD_SENT / UI_BUILD_WHOLE
  log('UI_BUILD_SENDING tick='..tostring(S.tick or '-')..' parts='..parts..' seq='..tostring(seq)..' bytes='..tostring(bytes or '-'))
  if K.SEND_NOTICES and p.notify then pcall(p.notify,K.sending_text(0,parts)) end
 end
 S.sent=sent
 local function lost(tick,why)
  log('UI_BUILD_SEND_LOST tick='..tostring(tick)..' slot='..own_slot..' why='..tostring(why))
  S.sending=nil
  if S.plan_waiting then S.plan_waiting.cancel();S.plan_waiting=nil end
  word(K.SEND_LOST)
 end
 -- A sale the yard cannot pay: its row (at the apply alike on every client; count: of this PC), and this player's line.
 local function sale_short(slot,where,args,tick)
  local why,seen=K.sale_short(gate,env,slot,args)
  if seen then log('SALE_YARD tick='..tick..' slot='..slot..' at='..where..' '..seen..' answer='..(why and 'refused' or 'sold')) end
  if not why then return end
  S.sales_short=(S.sales_short or 0)+1
  log('SALE_YARD_SHORT tick='..tick..' slot='..slot..' at='..where..' count='..S.sales_short..' '..why)
  if slot==own_slot then
   S.sale_short_at=tick
   if K.SALE_YARD_SHORT_SAID then word(K.SALE_YARD_SHORT) elseif p.notify then pcall(p.notify,K.SALE_YARD_SHORT) end
  end
  return why
 end
 -- The player has just read why the yard takes none of these ships.
 local function short_said(tick) return K.SALE_YARD_SHORT_SAID and S.sale_short_at and math.abs(tick-S.sale_short_at)<=2 end
 local function refuse(what,why,tick)
  S.refused=S.refused+1
  log('UI_BUILD_REFUSED tick='..tostring(tick or '-')..' op='..what..' why='..tostring(why))
  -- the ships behind a payment that was not sent: the gate has no quote for them (uibuild_note, decide.h)
  if what=='SellPlayerShip' and (why=='unquoted_ship' or why=='incomplete_sale') and short_said(tick or S.tick or 0) then return end
  if what=='SellPlayerShip' or why=='incomplete_sale' or why=='sale_limit' then
   -- One rejected confirmation can produce a refusal for every selected ship.
   local at=tick or S.tick or 0
   if sale_notice_at~=at then
    sale_notice_at=at
    word(why=='other_slot_ship' and K.OTHER_SHIP_REFUSED or K.SALE_INCOMPLETE)
   end
   return
  end
  if p.long and X4LAN_UI_REPLAY_CORE.LENGTH_WHY[tostring(why)] then   -- long transfers: only the memory bounds, with their numbers
   word(K.LONG_TOO_LARGE)
   return
  end
  if R and R.tell_length and X4LAN_UI_REPLAY_CORE.LENGTH_WHY[tostring(why)] then return R.tell_length('build',what) end   -- too large: the line for length
  if p.notify and (not notice_at or (tick or 0)-notice_at>=K.NOTICE_TICKS) then
   notice_at=tick or 0
   local other=tostring(why)=='other_slot_ship' and K.OTHER_SHIP_REFUSED or nil
   pcall(p.notify,other or 'Multiplayer: '..what..' is not shared for your slot yet - nothing happened.')
   if R and R.say then R.say(other or 'That could not be sent to the other players: nothing happened.') end
  end
 end
 -- A Lua record into this client's open batch (the native half orders it with the claimed calls); inside a construction
 -- or ship-config scope it is marked as such (factions mode: the slot's own faction pays or signals hull repairs at apply).
 local function add(id,...)
  local args,at,selection={...},K.LUA_OBJECT[id]
  args[at]=core.object(args[at],R.ctx)
  if id==2 and select(3,...)=='sellship' and not native_linux() then
   local valid,bytes,station=pcall(sale_selection,S,env,...)
   if not valid then return refuse(K.LUA[id],'incomplete_sale',S.tick) end
   -- A plain number would travel as a scalar. Resolve this yard on each client instead.
   if type(args[2])~='userdata' then args[2]=station end
   if sale_short(own_slot,'click',args,S.tick or 0) then return end
   selection=bytes
  end
  local hex,why=core.encode_call(args,select('#',...),R.ctx)
  if not hex then return refuse(K.LUA[id],why) end
  local scope=S.scope and K.CONSTRUCTION[S.scope] and 1 or 0
  local ok,native_why
  if selection then
   ok,native_why=gate.ui_build_add(id,hex,scope,selection)
  else ok,native_why=gate.ui_build_add(id,hex,scope) end
  if ok==1 then S.captured=S.captured+1 else refuse(K.LUA[id],native_why) end
 end
 S.add=add
 -- SetComponentName (assets): any rename a person's menu makes (ships, stations, the player's own name).
 if assets and stock.SetComponentName then
  env.SetComponentName=function(...)
   if S.applying or gate.ui_replay_local()~=1 then return stock.SetComponentName(...) end
   if K.other_ship(p,(...),own_slot) then return refuse('SetComponentName','other_slot_ship',S.tick) end
   add(3,...)
  end
 end
 -- A commit scope around a stock menu function: money and the repair signal join the batch, the batch goes out at its end.
 local function capture(id,saved)
  if id==4 then
   return function(...)
    local _,signal=...
    if signal~=K.REPAIR_SIGNAL or S.applying or gate.ui_replay_local()~=1 then return saved(...) end
    add(4,...)
   end
  end
  return function(...)
   if S.applying or gate.ui_replay_local()~=1 then return saved(...) end
   add(id,...)
  end
 end
 -- Why a scope must not run at all on this client (nothing ran anywhere; a row and the info line), or nil.
 local function scope_refusal(name)
  if p.factions and own_slot>=2 then
   if not K.CONSTRUCTION[name] then return 'factions' end
   if not trade then return 'needs_trade' end
  end
  -- The credit belongs to build, SellPlayerShip to assets. With either missing the click
  -- could otherwise reach a different money handler or send just one half of the sale.
  if (name=='MapMenu.buttonSellShips' or name=='script.sell') and not native_linux() then
   if not build then return 'needs_build' end
   if not assets then return 'needs_assets' end
  end
  local ok,missing=K.has_all(p.mask,K.HIRE[name])
  if not ok then return 'needs_'..missing end
 end
 S.scope_refusal=scope_refusal
 function S.with_scope(name,fn,...)
  if S.scope or gate.ui_replay_local()~=1 then return fn(...) end
  local refused=scope_refusal(name)
  if refused then return refuse(name,refused) end
  S.scope=name;S.scopes=S.scopes+1
  local saved={}
  for id,global in ipairs(K.LUA) do
   if id~=3 and on(id) and env[global] then saved[global]=env[global];env[global]=capture(id,env[global]) end
  end
  local results=X4LAN_UI_REPLAY_CORE.held(env,fn,...)   -- a frame of ours stays under it (X4's restricted functions)
  for global,f in pairs(saved) do env[global]=f end
  S.scope,S.sale_ship=nil,nil
  gate.ui_build_flush()
  sent()
  if not results[1] then error(results[2],0) end
  return unpack(results,2,results.n)
 end
 -- The stock menus' commit functions, wrapped once each menu exists (the handlers look them up at display time).
 local function wrap_menus()
  local menus=p.menus and p.menus() or {}
  for _,menu in ipairs(menus) do
   local names=type(menu)=='table' and K.SCOPES[menu.name]
   if names and not S.wrapped[menu.name] then
    S.wrapped[menu.name]=true
    if build and menu.name=='MapMenu' then S.sale_menu=menu;K.watch_plot_pick(S,p,menu) end
    local count=0
    for _,name in ipairs(names) do
     local orig=menu[name]
     if type(orig)=='function' then
      local scope=menu.name..'.'..name
      local after=K.AFTER[scope]
      local hold=K.HOLD[scope]
      menu[name]=function(...)
       if hold and gate.ui_replay_local()==1 and K.confirm_hold(S,menu,scope,pack(...)) then return end
       if after then S.click_changes=menu.haschanges and true or false end
       local results=pack(S.with_scope(scope,orig,...))
       if after and gate.ui_replay_local()==1 then pcall(after,menu,S) end
       return unpack(results,1,results.n)
      end
      count=count+1
     end
    end
    -- the menu closes with a held Confirm: it goes out now (queued behind the plan on its way), before the stock close
    local close=K.HOLD_CLOSE[menu.name]
    local close_orig=close and menu[close]
    if type(close_orig)=='function' then
     menu[close]=function(...)
      if S.confirm_held and S.confirm_held.menu==menu then
       local ok,why=pcall(K.confirm_release,S,'close')
       if not ok then log('UI_BUILD_MENU_ERROR tick='..tostring(S.tick or '-')..' confirm why='..tostring(why)) end
      end
      return close_orig(...)
     end
    end
    log('UI_BUILD_SCOPES menu='..menu.name..' functions='..count)
   end
   local guards=type(menu)=='table' and K.GUARDS[menu.name]
   if guards and not S.guarded[menu.name] then
    S.guarded[menu.name]=true
    for name,why in pairs(guards) do
     local orig=menu[name]
     if type(orig)=='function' then
      local entry=menu.name..'.'..name
      menu[name]=function(...)
       local reason=gate.ui_replay_local()==1 and why(menu,...)
       if reason then refuse(entry,reason,S.tick);return 0 end
       return orig(...)
      end
     end
    end
   end
  end
 end
 -- A Lua record at its apply: the stock function with the decoded arguments (canonical, every client).
 local function run_lua(id,hex,slot,sale,tick)
  local name=K.LUA[id]
  local args,n=core.decode_call(hex,R.ctx)
  if not args then
   if n=='mismatch' then gate.ui_replay_fail('ui_ref_mismatch') elseif n~='gone' then gate.ui_replay_fail('ui_build_lua_decode') end
   return false,name..' '..tostring(n)
  end
  if not stock[name] then return false,name..' missing' end
  -- The gate checks the following native sale records before the stock payment.
  -- Do not pay a quote left alone when the selected ship was refused at capture.
  -- The native Linux gate only replays Lua records. Its four-value step has no
  -- native selection to pair. Windows and Proton must still supply the marker.
  local lua_only=sale==nil and native_linux()
  if id==2 and not lua_only and ((args[3]=='sellship')~=(sale==1)) then
   if slot==own_slot and args[3]=='sellship' then word(K.SALE_REFUSED) end
   return false,name..' skipped=unpaired_sale'
  end
  -- another player's ship is never this slot's to rename: refused at capture, skipped here on every client
  if name=='SetComponentName' and K.other_ship(p,args[1],slot) then return false,name..' skipped=other_slot_ship' end
  if id==2 and sale==1 then
   local short=sale_short(slot,'apply',args,tick)
   if short then return false,name..' skipped='..short end   -- the ships behind it are skipped as unpaid
  end
  local ok,result=pcall(stock[name],unpack(args,1,n))
  -- The stock credit normally returns nothing. An explicit refusal must not release the ships.
  if ok and id==2 and sale==1 and result==false then return false,name..' skipped=payment_refused' end
  return ok,ok and name..'('..tostring(args[1])..','..tostring(args[2])..')' or name..' '..tostring(result)
 end
 -- A part at its apply (the replay core's S.apply, every client, slot and call order): the batch runs when whole.
 -- A batch's parts as they arrive, per slot (every client alike): its first part's step, parts and data bytes;
 -- K.part_head: seq, index, count (3 bytes; 5 for long transfers).
 S.rx=S.rx or {}
 function S.apply_part(slot,hex,tick)
  local seq,index=K.part_head(hex,p.long)
  local rx=S.rx[slot]
  if index==0 or not rx or rx.seq~=seq then rx={seq=seq,first=tick,parts=0,bytes=0};S.rx[slot]=rx end
  rx.parts=rx.parts+1;rx.bytes=rx.bytes+math.max(#hex/2-(p.long and 5 or 3),0)
  local whole,why=gate.ui_build_part(slot,hex,tick)   -- whole: why is then the batch's sequence
  if whole==nil then
   -- one row per lost batch: the later parts of a batch already dropped are dropped silently, alike everywhere
   if not (rx.dropped and index~=0) then
    log('UI_BUILD_DROPPED tick='..tick..' slot='..slot..' why='..tostring(why)..' seq='..tostring(seq)..' index='..tostring(index))
   end
   rx.dropped=true
   if slot==own_slot and S.sending then lost(tick,why) end
   return false,'dropped '..tostring(why)
  end
  if whole==0 then return true,'part' end
  -- the batch is whole on every client at this step: its data bytes, parts and steps from its first part
  local tail=' bytes='..rx.bytes..' first='..rx.first..' steps='..(tick-rx.first)
  log('UI_BUILD_WHOLE tick='..tick..' slot='..slot..' seq='..tostring(why)..' parts='..rx.parts..tail)
  S.rx[slot]=nil
  if slot==own_slot and S.sending and (why==nil or why==S.sending.seq) then
   log('UI_BUILD_SENT tick='..tick..' parts='..S.sending.parts..' seq='..tostring(S.sending.seq)..tail)
   S.sending=nil
  end
  S.applying=true
  local summary,ok,seen=nil,true,{}
  local sale_notified=false
  while true do
   local kind,a,b,scope,sale=gate.ui_build_step(slot,tick)
   if kind=='ran' then
    log('UI_BUILD_APPLIED tick='..tick..' slot='..slot..' what='..tostring(a))
    -- a cancel whose order left the yard's queue before its step: nothing ran; the acting player is told
    if slot==own_slot and p.notify and tostring(a):find('CancelConstruction',1,true) and tostring(a):find('skipped=gone',1,true) then
     word(K.CANCEL_GONE)
    elseif slot==own_slot and not sale_notified and tostring(a):match('^SellPlayerShip skipped=') then
     sale_notified=true   -- a refused payment can skip a whole list of ships
     if not short_said(tick) then word(K.SALE_REFUSED) end
    end
    local plot=tostring(a):match('^ReserveBuildPlot=(%d+)$')   -- the slot's newest plot (every client the same)
    if plot and plot~='0' then S.plots[slot]=plot end
    seen[#seen+1]=tostring(a)
   elseif kind=='lua' then
    -- factions mode, a construction record of slot 2+: its stock call runs in the slot's faction scope (the trade family's)
    local done,what,opened=false,K.LUA[a]..' scope',nil
    if scope==1 then opened=gate.ui_trade_scope and gate.ui_trade_scope(slot) or -1 end
    if not opened or opened>=0 then done,what=run_lua(a,b,slot,sale,tick) end
    if opened and opened>=0 and gate.ui_trade_scope_end then gate.ui_trade_scope_end() end
    gate.ui_build_lua_done(slot,done and 1 or 0)
    log('UI_BUILD_APPLIED tick='..tick..' slot='..slot..' what='..tostring(what)..(opened==1 and ' scope' or '')..(done and '' or ' result=error'))
    seen[#seen+1]=tostring(what)
   elseif kind=='done' then summary=a;break
   else ok=false;summary='stop '..tostring(a);break end
  end
  S.applying=false
  S.batches=S.batches+1
  -- each call of the batch to the menus' waits (the replay core's X4LAN_UI_MENUS: a page waiting for its own call)
  if R and R.menus then for _,what in ipairs(seen) do pcall(R.menus.applied,slot,K.OP_PART,true,what,tick) end end
  local shown,why=pcall(K.applied,S,p,slot,seen)
  if not shown then log('UI_BUILD_MENU_ERROR tick='..tick..' slot='..slot..' why='..tostring(why)) end
  return ok,summary
 end
 if R then
  R.ops=R.ops or {}
  R.ops[K.OP_PART]=S.apply_part
 end
 -- Test money (native_gate_ui_build_fund): the probe's own frame, every client at the same tick.
 local funded=false
 local function fund(tick)
  if funded or not p.fund or tick<p.fund.tick then return end
  funded=true
  p.C.AddPlayerMoney(p.fund.amount)
  log('UI_BUILD_FUND tick='..tick..' amount='..p.fund.amount..' money='..tostring(env.GetPlayerMoney and env.GetPlayerMoney()))
 end
 local script=p.script or {}
 local function run_script(tick)
  for _,e in ipairs(script[tick] or {}) do
   if p.local_mark then p.local_mark(0) end   -- as a person's click: not the probe's own frame
   local ok,result=pcall(e.call,S)
   if p.local_mark then p.local_mark(1) end
   log(string.format('UI_BUILD_SCRIPT tick=%d op=%s ok=%s result=%s',tick,tostring(e.op),tostring(ok),tostring(result)))
  end
 end
 -- The families' part of the probe's frame (the replay core's S.frame, after its own): the receipt joins the pilot receipt.
 function S.frame(tick)
  S.tick=tick
  if not (R and R.wraps_idle) then wrap_menus() end
  fund(tick)
  -- an order or another replayed call landed (a builder sent to the station, a builder fired): the open station menu
  -- shows it a moment later, as it shows its own calls in the stock game
  -- this player's new plot, landed in this frame's apply: selected as its click (K.plot_select)
  local selected,swhy=pcall(K.plot_select,S,p)
  if not selected then log('UI_BUILD_MENU_ERROR tick='..tick..' plot_select why='..tostring(swhy)) end
  -- the player's plots, fully paid or not: read once at the start, then at the tick after each burst of plot calls
  if build and not p.factions and (not S.plot_paid or (S.plot_paid_at and tick>=S.plot_paid_at)) then
   S.plot_paid_at=nil
   local checked,cwhy=pcall(K.plot_paid_check,S,p,tick)
   if not checked then S.plot_paid=S.plot_paid or {};log('UI_BUILD_MENU_ERROR tick='..tick..' plot_paid why='..tostring(cwhy)) end
  end
  if S.plot_box then
   S.plot_box=nil
   local drawn,bwhy=pcall(K.plot_box,p)
   if not drawn then log('UI_BUILD_MENU_ERROR tick='..tick..' plot_box why='..tostring(bwhy)) end
  end
  -- the open menus read the plot again: as this player's click too (the stock plot record may pay: K.as_click)
  if S.plot_settle and env.getElapsedTime and env.getElapsedTime()>=S.plot_settle then
   S.plot_settle=nil
   local ok,settled,why=pcall(K.as_click,p,K.plot_settled,S,p,env.getElapsedTime())
   if not ok or not settled then log('UI_BUILD_MENU_ERROR tick='..tick..' plot why='..tostring(ok and why or settled)) end
  end
  if R and R.applied_world~=S.world_seen then
   S.world_seen=R.applied_world
   local station=K.shown_menu(p,'StationConfigurationMenu')
   if station and env.getElapsedTime then station.refresh=station.refresh or (env.getElapsedTime()+0.2) end
  end
  local read,rwhy=pcall(K.plot_reader,S,p)
  if not read then log('UI_BUILD_MENU_ERROR tick='..tick..' plot_reader why='..tostring(rwhy)) end
  local counted,bwhy=pcall(K.builders_frame,S,p,tick)
  if not counted then log('UI_BUILD_MENU_ERROR tick='..tick..' builders why='..tostring(bwhy)) end
  if S.research_armed==nil then pcall(K.research_arm,S,p) end
  local drawn,why=pcall(K.overview_frame,S,p,R,env.getElapsedTime and env.getElapsedTime() or 0,tick)
  if not drawn then log('UI_BUILD_MENU_ERROR tick='..tick..' overview why='..tostring(why)) end
  run_script(tick)
  -- a Confirm held while this player's plan was on its way: that one landed or was lost, the held one goes out now
  if S.confirm_held and not S.sending then
   local ok,cwhy=pcall(K.confirm_release,S,'landed')
   if not ok then log('UI_BUILD_MENU_ERROR tick='..tick..' confirm why='..tostring(cwhy)) end
  end
  gate.ui_build_flush()
  sent()
  -- a partial batch with no part for a long time (its player left): dropped on every client at this step
  local swept=gate.ui_build_sweep and gate.ui_build_sweep(tick) or 0
  if swept>0 then
   log('UI_BUILD_SWEPT tick='..tick..' slots='..swept)
   if S.sending and math.floor(swept/2^(own_slot-1))%2==1 then lost(tick,'stall') end
  end
  -- this player's own plan on the way: how much of it has arrived
  if S.sending and tick-S.sending.at>=K.SEND_NOTICE_TICKS and tick%K.SEND_NOTICE_TICKS==0 then
   local arrived,parts=nil,nil
   if gate.ui_build_transfer then arrived,parts=gate.ui_build_transfer(own_slot) end
   log('UI_BUILD_SENDING_PART tick='..tick..' arrived='..tostring(arrived or 0)..' parts='..tostring(parts or S.sending.parts))
   if K.SEND_NOTICES and p.notify then pcall(p.notify,K.sending_text(arrived or 0,parts or S.sending.parts)) end
  end
  local rows=gate.ui_build_refusals()
  if rows then for at,what,why in rows:gmatch('(%d+):([%w_]+):([%w_]+)') do
   refuse(what,why,tonumber(at))
   -- a Confirm refused at the click: nothing will land, the menu keeps the person's plan (no reload)
   if what=='SetConstructionSequenceFromConstructionMap' and S.plan_waiting then S.plan_waiting.cancel();S.plan_waiting=nil end
  end end
  if tick%120==0 then log('UI_BUILD_STATUS tick='..tick..' '..tostring(gate.ui_build_status())..' ffi_kept='..K.ffi_kept..' ffi_again='..K.ffi_again..' plot_boxes='..K.plot_boxes
   ..' research_tab='..K.research_tab.asked..','..K.research_tab.book..','..K.research_tab.refused) end
  if tick%600==0 and S.limits then
   local L=S.limits
   log(string.format('UI_OVERVIEW_LIMITS_STATUS tick=%d draws=%d kept=%d sent=%d shown=%d',tick,L.draws,L.kept,L.sent,L.shown))
  end
  local money=env.GetPlayerMoney and env.GetPlayerMoney() or -1
  return '|'..assert(gate.ui_build_frame(tick),'ui build receipt unavailable')..':M'..string.format('%.0f',money)
 end
 if R then
  R.extras=R.extras or {}
  R.extras[#R.extras+1]=S.frame
 end
 return S
end

-- Script ops for runs without people (native_gate_ui_build_script, ticks relative to the window start), through the same
-- stock entries a person's menu calls, inside the same commit scopes.
function K.script(plan,start,tools)
 local by={}
 -- A station: 'plot' = this slot's newest plot (the apply's ReserveBuildPlot answer), else a saved ID; a decimal runtime ID.
 local function station_of(S,ref)
  if ref=='plot' then return (assert(S.plots[tools.own_slot or 1],'ui build script: no plot reserved yet')) end
  return (tostring(tools.saved_id(ref)):gsub('ULL$',''))
 end
 for _,e in ipairs(plan or {}) do
  local at,op=start+e[1],e[2]
  local call
  if op=='rename' then call=function() tools.env.SetComponentName(tools.slot_lua(e[3]),e[4]);return 'lua' end
  -- buttonConfirm of the ship configuration at a shipyard/wharf: pay, build with the station's generated loadout, record
  -- what was paid on the build task (the token the native half answered).
  elseif op=='buy' then call=function(S)
    return S.with_scope('script.buy',function()
     local station=tools.saved_id(e[3]);local price=e[5]
     tools.env.TransferPlayerMoneyTo(price,station)
     local loadout=tools.loadout(station,e[4])
     local crew=tools.ffi.new('CrewTransferInfo2')
     local info=tools.ffi.new('AddBuildTask6Container')
     local id=tools.C.AddBuildTask6(station,0,e[4],loadout,price,crew,false,e[6] or '',info)
     if id~=0 then tools.C.SetBuildTaskTransferredMoney(id,price) end
     return tostring(id)   -- exact: the token is above 2^53
    end) end
  -- The same button for a ship that is docked at the shipyard, wharf or equipment dock ("Upgrade / repair ship"):
  -- {t,'refit',station,ship,price[,level]}: the station's generated loadout for that hull at `level` (1: the high
  -- preset) as the upgrade plan, paid and ordered as buttonConfirm does (menu.repairandupgrade's AddBuildTask6 with the
  -- ship as its object). ship: a slot number or a saved ID.
  elseif op=='refit' then call=function(S)
    return S.with_scope('script.buy',function()
     local station=tools.saved_id(e[3]);local price=e[5]
     local ship=type(e[4])=='number' and tools.slot_id(e[4]) or tools.saved_id(e[4])
     local macro=tools.env.GetComponentData(type(e[4])=='number' and tools.slot_lua(e[4]) or tools.saved_lua(e[4]),'macro')
     tools.env.TransferPlayerMoneyTo(price,station)
     local loadout=tools.loadout(station,macro,ship,e[6] or 1)
     local crew=tools.ffi.new('CrewTransferInfo2')
     local info=tools.ffi.new('AddBuildTask6Container')
     local id=tools.C.AddBuildTask6(station,ship,macro,loadout,price,crew,false,'',info)
     if id~=0 then tools.C.SetBuildTaskTransferredMoney(id,price) end
     return tostring(id)..' macro='..tostring(macro)
    end) end
  -- The map's "Sell ships" confirm for one ship that is docked at the shipyard or wharf (MapMenu.buttonSellShips, a
  -- commit scope): {t,'sell',station,ship}: the ship's value from the station to the player, then SellPlayerShip.
  -- ship: a slot number or a saved ID.
  elseif op=='sell' then call=function(S)
    return S.with_scope('script.sell',function()
     pcall(tools.ffi.cdef,'void SellPlayerShip(UniverseID shipid, UniverseID shipyardid);')
     local station=tools.saved_id(e[3])
     -- a slot's ship as the 64-bit ID the Lua calls take (slot_id's FFI value gives GetTotalValue nothing: no payment)
     local ship=type(e[4])=='number' and tools.slot_id(e[4]) or tools.saved_id(e[4])
     if type(e[4])=='number' then ship=tools.env.ConvertStringTo64Bit((tostring(ship):gsub('ULL$',''))) end
     local price=tools.env.GetTotalValue(ship,true,station)
     S.sale_ship=ship
     tools.env.TransferMoneyToPlayer(price,station,'sellship')
     tools.C.SellPlayerShip(ship,station)
     return string.format('sold price=%.0f',tonumber(price) or -1)
    end) end
  -- The ship configuration's Confirm with a repair for a ship that is docked at the shipyard, wharf or equipment
  -- dock (menu.repairandupgrade): {t,'repair',station,ship}: the repair's price to the station, then the station's
  -- signal 'repairs_initiate' with the ship (the whole hull, no single components). ship: a slot or a saved ID.
  elseif op=='repair' then call=function(S)
    return S.with_scope('script.repair',function()
     pcall(tools.ffi.cdef,'int64_t GetRepairPrice(UniverseID componenttorepairid, UniverseID containerid);')
     local station=tools.saved_id(e[3])
     local ship=type(e[4])=='number' and tools.slot_id(e[4]) or tools.saved_id(e[4])
     local lua=type(e[4])=='number' and tools.slot_lua(e[4]) or tools.saved_lua(e[4])
     local price=tonumber(tools.C.GetRepairPrice(ship,station))
     tools.env.TransferPlayerMoneyTo(price,station)
     tools.env.SignalObject(station,'repairs_initiate',lua,{100,{}})
     return string.format('repair price=%.0f',price)
    end) end
  -- the map's plot placement: ReserveBuildPlot (answers 0 here, the plot appears at the apply)
  elseif op=='plot' then call=function()
    local pos=tools.ffi.new('UIPosRot',{e[4],e[5],e[6],0,0,0})
    return tostring(tools.C.ReserveBuildPlot(tools.saved_id(e[3]),'player','factory',pos,e[7]*1000,e[7]*1000,e[7]*1000)) end
  elseif op=='dismantle' then call=function() tools.C.DismantleShipMod(tools.slot_id(e[3]));return 'ffi' end
  elseif op=='exchange' then call=function()
    local r=tools.C.PerformCrewExchange2(tools.slot_id(e[3]),tools.slot_id(e[4]),nil,0,nil,0,0,0,false,false)
    return 'reason='..tools.ffi.string(r.reason) end
  -- Station construction (reports/LOCKSTEP-UI-CONSTRUCT-20261101.txt). The station configuration's confirm as a record
  -- of its own: {t,'plan',station,'macro,connection,pred,predconnection,x,y,z;...'} ('-' none; the identity rotation).
  elseif op=='plan' then call=function(S)
    return S.with_scope('script.plan',function()
     local ok,why=tools.gate.ui_build_plan(station_of(S,e[3]),e[4])
     return ok==1 and 'plan' or 'refused='..tostring(why)
    end) end
  -- The construction budget (buttonConfirmMoney): money to the station's build storage.
  elseif op=='budget' then call=function(S)
    return S.with_scope('script.budget',function()
     local station=tools.env.ConvertStringTo64Bit(station_of(S,e[3]))
     local storage=tools.env.GetComponentData(station,'buildstorage')
     if not storage or storage==0 then return 'no_buildstorage' end
     tools.env.TransferPlayerMoneyTo(e[4],tools.env.ConvertStringTo64Bit(tostring(storage)))
     return 'budget'
    end) end
  -- Hiring a builder for a station (the map's selectCV): the fee when the builder is not the player's, then its order.
  elseif op=='hire' then call=function(S)
    return S.with_scope('script.hire',function()
     local builder=tools.saved_id(e[3])
     if not tools.env.GetComponentData(builder,'isplayerowned') then tools.env.TransferPlayerMoneyTo(tonumber(tools.C.GetBuilderHiringFee()),builder) end
     tools.C.RemoveAllOrders(builder)
     local idx=tools.C.CreateDeployToStationOrder(builder)
     if idx>0 then tools.env.SetOrderParam(tools.saved_lua(e[3]),idx,1,nil,tools.env.ConvertStringToLuaID(station_of(S,e[4])));tools.C.EnableOrder(builder,idx) end
     return 'order='..tostring(idx)
    end) end
  -- Cancelling the station's construction (the interact menu's buttonCancelConstruction): its first build task.
  elseif op=='cancel' then call=function(S)
    return S.with_scope('script.cancel',function()
     local station=tools.env.ConvertStringTo64Bit(station_of(S,e[3]))
     for _,progress in ipairs({true,false}) do
      local n=tonumber(tools.C.GetNumBuildTasks(station,0,progress,false))
      if n and n>0 then
       local tasks=tools.ffi.new('BuildTaskInfo[?]',n)
       n=tonumber(tools.C.GetBuildTasks(tasks,n,station,0,progress,false))
       if n>0 then return 'cancel='..tostring(tools.C.CancelConstruction(station,tasks[0].id)) end
      end
     end
     return 'no_task'
    end) end
  -- A shipyard's or wharf's queue row of this player's ships of one macro, cancelled by the interact menu's own buttons
  -- (the map's right click on the row): {t,'yard_cancel',station,macro,'one'|'all'[,building]}. 'one' is "Cancel
  -- construction" (buttonCancelConstruction: the row's first task), 'all' the grouped row's "Cancel all"
  -- (buttonCancelAllConstruction: every task of the row X4 lets go). The row as the map builds it: the player's tasks of
  -- that macro, the queued ones, else the ones in progress (or only those: 'building'). No scope: a plain click.
  elseif op=='yard_cancel' then call=function()
    for _,line in ipairs({'uint32_t GetNumBuildTasks(UniverseID,UniverseID,bool,bool);','uint32_t GetBuildTasks(BuildTaskInfo*,uint32_t,UniverseID,UniverseID,bool,bool);',
      'bool CanCancelConstruction(UniverseID containerid, BuildTaskID id);'}) do pcall(tools.ffi.cdef,line) end
    local station=tools.saved_id(e[3])
    local ids,where={},'-'
    for _,progress in ipairs(e[6]=='building' and {true} or {false,true}) do
     local n=tonumber(tools.C.GetNumBuildTasks(station,0,progress,false))
     if n and n>0 then
      local tasks=tools.ffi.new('BuildTaskInfo[?]',n)
      n=tonumber(tools.C.GetBuildTasks(tasks,n,station,0,progress,false))
      for i=0,n-1 do
       if tools.ffi.string(tasks[i].factionid)=='player' and tools.ffi.string(tasks[i].macro)==e[4] then ids[#ids+1]=tasks[i].id end
      end
     end
     if #ids>0 then where=progress and 'building' or 'queued';break end
    end
    if #ids==0 then return 'no_task' end
    local can=0
    for _,id in ipairs(ids) do if tools.C.CanCancelConstruction(station,id) then can=can+1 end end
    local menu
    for _,m in ipairs(type(tools.env.Menus)=='table' and tools.env.Menus or {}) do
     if type(m)=='table' and m.name=='InteractMenu' then menu=m end
    end
    if not menu then return 'no_menu' end
    local saved={menu.componentSlot,menu.construction,menu.shown}
    menu.componentSlot={component=station};menu.construction={id=ids[1],ids=ids,factionid='player',macro=e[4]};menu.shown=nil
    local ok,err=pcall(e[5]=='all' and menu.buttonCancelAllConstruction or menu.buttonCancelConstruction)
    menu.componentSlot,menu.construction,menu.shown=saved[1],saved[2],saved[3]
    return string.format('row=%d %s can=%d button=%s%s',#ids,where,can,e[5]=='all' and 'all' or 'one',ok and '' or ' err='..tostring(err):sub(1,80))
   end
  else error('unknown ui build script op '..tostring(op)) end
  by[at]=by[at] or {};by[at][#by[at]+1]={op=op,call=call}
 end
 return by
end
