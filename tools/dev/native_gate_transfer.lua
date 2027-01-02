-- Transfers between players, engine glue (config native_gate_transfer, on by default; acts in own companies only).
-- The giver's menus (the map's right click on an own ship or station: "Give to <player>"; the Multiplayer session page:
-- "Send credits") raise one AddUITriggeredEvent; the events family carries it to every client's apply tick, where
-- native_gate_ui_replay_core.lua calls X4LAN_TRANSFER.stamp (the giver's slot and both companies, from the session plan)
-- and MD (native_gate_transfer.xml) checks again and applies. MD's result comes back here on every client: the counters
-- and the status row on all, the notice on the giver's and the receiver's client only. Pure part:
-- native_gate_transfer_core.lua.
local cfg=X4LAN_CONFIG
if not cfg or cfg.native_gate_transfer~=true then return end
local K=assert(X4LAN_TRANSFER_CORE,'transfer core missing')
local me=type(cfg.slot)=='string' and tonumber(cfg.slot:match('^p(%d+)$')) or 1
local function log(text) DebugError('[X4LAN] '..text) end
local function plan() return cfg.native_gate_player_identity_plan end
-- present(k): slot k plays now (the probe sets it from the gate's slot ships: the same on every client).
-- slot_ship(k): slot k's own ship (the one it started in or flew last) as MD takes it and, in its spacesuit, the ship it
-- left; nil without one (the probe too). walks(k): slot k is on foot (the probe too).
local M={S=K.state(),pending={},hooked=false,present=nil,slot_ship=nil,walks=nil,viewed=nil}
X4LAN_TRANSFER=M

local function name_of(k)
 local chat=X4LAN_CHAT
 local ok,name=pcall(function() return chat and chat.section and (chat.section.shown or chat.section.name_of)(k) end)
 return ok and type(name)=='string' and name~='' and name or 'Player '..tostring(k)
end
M.name_of=name_of
local function now() return type(getElapsedTime)=='function' and tonumber((getElapsedTime())) or 0 end
local function notice(text) if text and X4LAN_CHAT and X4LAN_CHAT.notice then pcall(X4LAN_CHAT.notice,text) end end

-- Own companies: this game has one company per player (or group); coop shares one, and nothing here applies.
function M.own_companies() return K.company(plan(),me)~=nil end
-- This client's company (a faction ID), nil in coop.
function M.company() return K.company(plan(),me) end
-- The players this client may give to: every other slot of the plan or the pilot slots, in another company.
function M.receivers()
 local out,mine={},K.company(plan(),me)
 if not mine then return out end
 local n=type(cfg.native_gate_pilot_slots)=='table' and #cfg.native_gate_pilot_slots or 0
 for k=1,math.min(n,K.MAX_SLOTS) do
  local here=not M.present or M.present(k)
  if k~=me and here and K.company(plan(),k)~=mine then out[#out+1]={slot=k,name=name_of(k)} end
 end
 return out
end

-- At the apply (native_gate_ui_replay_core.lua, every client, the same tick): the stamped request or nil, why.
-- Stations with native_gate_transfer_stations (on), crew only with native_gate_transfer_more (off until proven live).
M.stations=cfg.native_gate_transfer_stations==true
M.more=cfg.native_gate_transfer_more==true
M.last=cfg.native_gate_transfer_last==true   -- the ship a player flew last too (off: K.own_ships says why)
function M.stamp(slot,r,present)
 local out,why
 if type(r)=='table' and (r.kind=='crew' and not M.more or r.kind=='station' and not M.stations) then why='off'
 elseif type(r)=='table' and r.kind=='ship' and M.suited and M.suited(slot) then why='suit'
 else out,why=K.stamp(slot,r,plan(),present) end
 if out and M.slot_ship then K.own_ships(out,M.slot_ship,M.last,M.walks) end
 if not out then
  K.count(M.S,'refused_'..why)
  log('TRANSFER_REFUSED from='..tostring(slot)..' to='..tostring(type(r)=='table' and r.to)..' why='..why)
  log(K.status(M.S))
  notice(slot==me and K.notice({kind=type(r)=='table' and r.kind or 'money',result='refused_'..why,from=slot,
   to=type(r)=='table' and tonumber(r.to) or 0,credits=K.credits(r) or 0,label=''},me,name_of) or nil)
 end
 return out,why
end

RegisterEvent('X4LAN_Transfer.Result',function(_,raw)
 local res=K.parse_result(raw)
 if not res then log('TRANSFER_RESULT_BAD raw='..tostring(raw));return end
 K.count(M.S,res.result)
 log('TRANSFER_RESULT kind='..res.kind..' from='..res.from..' to='..res.to..' result='..res.result..' credits='..res.credits)
 log(K.status(M.S))
 if res.from==me and res.kind=='money' then   -- the session page's word beside the amount
  local good=res.result=='applied'
  M.said={at=now(),good=good,text=good and 'Sent '..K.credits_text(res.credits or 0)..' to '..name_of(res.to) or K.notice(res,me,name_of)}
 end
 notice(K.notice(res,me,name_of))
end)

-- The giver's sends (its own client). The events family captures the call; nothing changes here.
local function send(r,why)
 if not r then return false,why end
 local ok,err=pcall(AddUITriggeredEvent,K.SCREEN,K.CONTROL,r)
 log('TRANSFER_SENT kind='..r.kind..' to='..r.to..' ok='..tostring(ok)..(ok and '' or ' why='..tostring(err)))
 return ok,err
end
function M.give_money(to,credits) return send(K.money_request(to,credits)) end
function M.give_ship(ship,to)
 local id=ship
 if type(ship)=='cdata' or type(ship)=='number' then id=ConvertStringToLuaID((tostring(ship):gsub('ULL$',''))) end
 return send(K.ship_request(id,to))
end
local function lua_id(c)
 if type(c)=='cdata' or type(c)=='number' then return ConvertStringToLuaID((tostring(c):gsub('ULL$',''))) end
 return c
end
function M.give_station(station,to) return send(K.station_request(lua_id(station),to)) end
-- Crew: one request per person. Two names and both ships do not fit one event of the events family (the native gate
-- refuses the call as too long: tr2a-pre, 18 Dec); MD checks each one at its apply (range, room, person, owners).
function M.give_crew(ship,target,to,people)
 local s,t=lua_id(ship),lua_id(target)
 local whole,why=K.crew_request(s,t,to,people)
 if not whole then return send(nil,why) end
 local ok,err=true,nil
 for _,p in ipairs(people) do
  local one,e=send(K.crew_request(s,t,to,{p}))
  if not one then ok,err=false,e end
 end
 return ok,err
end
-- A press of a give button: the first arms and says so, the second within K.CONFIRM_S sends.
function M.press(key,question,go)
 if K.confirm(M.pending,key,now()) then return go() end
 notice(question..' Choose it again within '..K.CONFIRM_S..' s to confirm.')
 return false,'armed'
end

-- Slot k's company as GetComponentData names an owner now. The menus run with this client's view of the companies
-- (K.company_seen); viewed(), set by the probe, says whether it is open (always for the menus themselves).
function M.seen(k)
 if M.viewed and not M.viewed() then return K.company(plan(),k) end
 return K.company_seen(plan(),me,k)
end
-- Slot k's company by its name, as X4's menus write it; nil in a shared company.
function M.company_name(k)
 if not M.own_companies() or type(GetFactionData)~='function' then return nil end
 local ok,name=pcall(GetFactionData,M.seen(k),'name')
 return ok and type(name)=='string' and name~='' and name or nil
end
-- The map's right click on a ship of this player's company: "Give to <player>" for each player of another company.
local function own_ship(component)
 if not component or component==0 or not M.own_companies() then return false end
 local ok,yes=pcall(function()
  local id=ConvertStringTo64Bit((tostring(component):gsub('ULL$','')))
  if not IsComponentClass(id,'ship') or IsComponentClass(id,'spacesuit') then return false end
  return GetComponentData(id,'owner')==M.seen(me)
 end)
 return ok and yes
end
local function id64(c) return ConvertStringTo64Bit((tostring(c):gsub('ULL$',''))) end
-- The receiver whose company owns this ship (another player's ship), or nil.
local function their_ship(component)
 if not component or component==0 or not M.own_companies() then return nil end
 local ok,owner=pcall(function()
  local id=id64(component)
  if not IsComponentClass(id,'ship') or IsComponentClass(id,'spacesuit') then return nil end
  return GetComponentData(id,'owner')
 end)
 if not ok or not owner then return nil end
 for _,p in ipairs(M.receivers()) do if M.seen(p.slot)==owner then return p end end
 return nil
end
M.their_ship=their_ship
-- A station of this player's company (not its headquarters: MD refuses that with the reason; the entry still shows so
-- the reason is told).
local function own_station(component)
 if not component or component==0 or not M.own_companies() then return false end
 local ok,yes=pcall(function()
  local id=id64(component)
  return IsComponentClass(id,'station') and GetComponentData(id,'owner')==M.seen(me)
 end)
 return ok and yes
end

-- Crew (v2): X4's own crew transfer page between one of my ships (left) and another player's ship (right). X4 opens it
-- for own ships only; the right click on the other player's ship with one own ship selected opens it here. Its Confirm
-- (MapMenu.performCrewExchange) does not run X4's exchange (a different owner) but sends the stamped request: the people
-- chosen on the left go right, nobody comes back, no captain moves. The check-only call (the Confirm button's state)
-- answers by the same rules.
local function crew_pick(menu)
 local d=menu.contextMenuData
 local crew=d and d.crew
 if not crew then return nil,'person' end
 if crew.exchangeCaptains or crew.left.replaceCaptain or crew.right.replaceCaptain or crew.right.replaceShiptrader then return nil,'person' end
 if (crew.right.moved or 0)~=0 or (crew.left.moved or 0)<1 then return nil,'person' end
 local people,seen={},{}
 for _,roleentry in ipairs(crew) do
  for _,tier in ipairs(roleentry.tiers or {}) do
   for _,list in ipairs({tier.left and tier.left.persons or {},tier.left and tier.left.moved or {}}) do
    for _,person in ipairs(list) do
     local key=tostring(person.seed)
     if crew.left.transferList[person.seed] and not seen[key] then
      if not K.CREW_ROLES[roleentry.id] then return nil,'person' end
      seen[key]=true;people[#people+1]={name=person.name,role=roleentry.id}
     end
    end
   end
  end
 end
 if #people~=crew.left.moved or #people>K.MAX_PEOPLE then return nil,'person' end
 if crew.right.total+#people>crew.right.capacity then return nil,'room' end
 return people
end
local function hook_map(menu)
 if menu.x4lan_transfer_crew or type(menu.performCrewExchange)~='function' then return end
 local stock=menu.performCrewExchange
 menu.performCrewExchange=function(checkonly,...)
  local d=menu.contextMenuData
  local p=M.more and d and d.rightShip and own_ship(d.leftShip) and their_ship(d.rightShip)
  if not p then return stock(checkonly,...) end
  local people,why=crew_pick(menu)
  if checkonly then return people~=nil,people and '' or why end
  if not people then notice('Not given (crew to '..p.name..'): '..(K.WHY[why] or why)..'.');return false,why end
  local ok=M.give_crew(d.leftShip,d.rightShip,p.slot,people)
  return ok,ok and '' or 'send'
 end
 menu.x4lan_transfer_crew=true
 log('TRANSFER_HOOKED menu=MapMenu crew slot='..me)
end

function M.hook()
 if M.hooked then return true end
 for _,menu in ipairs(Menus or {}) do
  if menu.name=='MapMenu' and not M.map_hooked then hook_map(menu);M.map_hooked=true end
  if menu.name=='InteractMenu' and type(menu.prepareActions)=='function' and type(menu.insertInteractionContent)=='function' then
   local stock=menu.prepareActions
   menu.prepareActions=function(...)
    local r={stock(...)}
    if not M.map_hooked then for _,m in ipairs(Menus or {}) do if m.name=='MapMenu' then hook_map(m);M.map_hooked=true end end end
    local slot=menu.componentSlot
    local component=slot and slot.component
    if own_ship(component) and menu.actions and menu.actions.main then
     local label=tostring(GetComponentData(ConvertStringTo64Bit((tostring(component):gsub('ULL$',''))),'name') or 'ship')
     for _,p in ipairs(M.receivers()) do
      pcall(menu.insertInteractionContent,'main',{type='actionbutton',text='Give to '..p.name,
       mouseOverText='Give this ship (with its crew, cargo and wing) to '..p.name..'.'..
        (M.last and '' or ' Not the ship you flew last: sit down in another one first.')..' A gift cannot be undone.',
       script=function()
        M.press('ship:'..tostring(component)..':'..p.slot,'Give '..label..' to '..p.name..'?',function() return M.give_ship(component,p.slot) end)
        if type(menu.onCloseElement)=='function' then pcall(menu.onCloseElement,'close') end
       end})
     end
    end
    -- a station of this player's company (v3): "Give to <player>" (pressed twice)
    if M.stations and own_station(component) and menu.actions and menu.actions.main then
     local label=tostring(GetComponentData(id64(component),'name') or 'station')
     for _,p in ipairs(M.receivers()) do
      pcall(menu.insertInteractionContent,'main',{type='actionbutton',text='Give to '..p.name,
       mouseOverText='Give this station (with its manager, workforce, wares and the ships under its command) to '..p.name..
        '. Its account and build money come back to you first. It works on as it stands; to change or add modules '..p.name..
        ' needs the blueprints. Not your headquarters. A gift cannot be undone.',
       script=function()
        M.press('station:'..tostring(component)..':'..p.slot,'Give '..label..' to '..p.name..'?',function() return M.give_station(component,p.slot) end)
        if type(menu.onCloseElement)=='function' then pcall(menu.onCloseElement,'close') end
       end})
     end
    end
    -- another player's ship with exactly one own ship selected: X4's own crew transfer page between the two
    local p=M.more and their_ship(component)
    local sel=p and type(menu.selectedplayerships)=='table' and #menu.selectedplayerships==1 and menu.selectedplayerships[1]
    if sel and own_ship(sel) and menu.actions and menu.actions.main and type(menu.buttonCrewTransfer)=='function' then
     pcall(menu.insertInteractionContent,'main',{type='actionbutton',text='Transfer crew to '..p.name,
      mouseOverText='Give service crew or marines of your selected ship to '..p.name..'\'s ship. Both ships must be docked at the same station (or one aboard the other). A gift cannot be undone.',
      script=function() return menu.buttonCrewTransfer(sel) end})
    end
    return unpack(r)
   end
   M.hooked=true
   log('TRANSFER_HOOKED menu=InteractMenu slot='..me)
  end
 end
 return M.hooked
end
M.hook()
