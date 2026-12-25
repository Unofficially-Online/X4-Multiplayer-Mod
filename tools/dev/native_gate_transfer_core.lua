-- Transfers between players (own companies): a player gives another player credits or a ship of its own company. Pure
-- Lua, no engine calls (LuaJIT-tested: tests/test_native_gate_transfer.py). Engine glue: native_gate_transfer.lua; the
-- simulation's half: native_gate_transfer.xml. The design: RESHAPE state transfer.md (a lane note, not shipped).
-- The wire: the giver's menu raises AddUITriggeredEvent(K.SCREEN, K.CONTROL, request); the events family captures it and
-- every client runs it at the same apply tick in the giver's scope (native_gate_ui_replay_core.lua, op 0x47). At that
-- apply K.stamp writes the giver's slot and both companies from the session plan (never from the sender's word); MD
-- checks again against the world and applies, the same on every client.
X4LAN_TRANSFER_CORE={}
local K=X4LAN_TRANSFER_CORE
K.SCREEN,K.CONTROL='X4LAN_Transfer','Give'
K.MAX_CREDITS=1e12          -- whole credits; sent as millions + units, each exact in MD's numbers
K.MAX_SLOTS=16
K.CONFIRM_S=15              -- the giver's second press within this many seconds confirms
K.KINDS={money=true,ship=true,crew=true,station=true}
K.MAX_PEOPLE=40             -- crew members in one request
K.NAME_MAX=32               -- a person's name in a crew request: one person with both ships fits one event (160 bytes)
-- The crew roles a gift may move: service crew and marines (never the captain / pilot: X4 assigns those by its own
-- personnel posts, and a ship without its captain stops; the receiver's captain stays).
K.CREW_ROLES={service=true,marine=true}
-- Refusal reasons, in the status row's order (Lua at the apply, then MD's).
K.REASONS={'coop','off','request','self','receiver','same_company','credits','account','balance','ship','not_owner','not_operational',
 'mission','player_aboard','suit','own_ship','target','range','room','person','station','headquarters','building','readback'}

local function integer(v,lo,hi) return type(v)=='number' and v==math.floor(v) and v>=lo and v<=hi end
K.integer=integer

-- The giver's request (on its own client). Credits: whole, 1..MAX_CREDITS. Ship: the component as the menu has it.
function K.money_request(to,credits)
 if not integer(to,1,K.MAX_SLOTS) then return nil,'receiver' end
 if not integer(credits,1,K.MAX_CREDITS) then return nil,'credits' end
 return {kind='money',to=to,mega=math.floor(credits/1000000),units=credits%1000000}
end
function K.ship_request(ship,to)
 if not integer(to,1,K.MAX_SLOTS) then return nil,'receiver' end
 if ship==nil or ship==0 then return nil,'ship' end
 return {kind='ship',to=to,ship=ship}
end
-- Station (v3): the component as the menu has it.
function K.station_request(station,to)
 if not integer(to,1,K.MAX_SLOTS) then return nil,'receiver' end
 if station==nil or station==0 then return nil,'station' end
 return {kind='station',to=to,station=station}
end
-- Crew: people ={{name=,role=},...} of the giver's ship `ship`, to the receiver's ship `target`. MD finds each person
-- aboard by name and role (an NPC seed does not survive the trip to MD); the table travels flat (name1, role1, ...).
function K.crew_request(ship,target,to,people)
 if not integer(to,1,K.MAX_SLOTS) then return nil,'receiver' end
 if ship==nil or ship==0 then return nil,'ship' end
 if target==nil or target==0 or target==ship then return nil,'target' end
 if type(people)~='table' or #people<1 or #people>K.MAX_PEOPLE then return nil,'person' end
 local r={kind='crew',to=to,ship=ship,target=target,n=#people}
 for i,p in ipairs(people) do
  if type(p)~='table' or type(p.name)~='string' or p.name=='' or #p.name>K.NAME_MAX or not K.CREW_ROLES[p.role] then return nil,'person' end
  r['name'..i],r['role'..i]=p.name,p.role
 end
 return r
end
-- The crew list of a request (nil when malformed): the same check at the apply as at the send.
function K.crew_people(r)
 if type(r)~='table' or not integer(r.n,1,K.MAX_PEOPLE) then return nil end
 local out={}
 for i=1,r.n do
  local name,role=r['name'..i],r['role'..i]
  if type(name)~='string' or name=='' or #name>K.NAME_MAX or not K.CREW_ROLES[role] then return nil end
  out[i]={name=name,role=role}
 end
 return out
end

-- Whole credits of a request (nil when malformed).
function K.credits(r)
 if type(r)~='table' or not integer(r.mega,0,K.MAX_CREDITS/1000000) or not integer(r.units,0,999999) then return nil end
 local c=r.mega*1000000+r.units
 return c>=1 and c<=K.MAX_CREDITS and c or nil
end

-- Slot k's company in the session plan (native_gate_player_identity_plan): nil in coop (one shared company and wallet).
-- A slot the plan does not name (a joiner) has its own new company, x4lan_player<k>.
function K.company(plan,k)
 if type(plan)~='table' or plan.mode~='factions' or not integer(k,1,K.MAX_SLOTS) then return nil end
 local row=type(plan.slots)=='table' and plan.slots[k]
 local f=type(row)=='table' and row.faction
 if f=='player' or (type(f)=='string' and f:match('^x4lan_player%d+$')) then return f end
 return 'x4lan_player'..k
end

-- The faction ID under which slot `me`'s own windows know slot k's company: a player's own company is 'player' there, and
-- the company that is X4's player faction has the own one's ID (players/factions/faction_present.h: the two change places
-- while this client's menus run). nil in coop.
function K.company_seen(plan,me,k)
 local mine,its=K.company(plan,me),K.company(plan,k)
 if its==mine then return mine and 'player' end
 return its=='player' and mine or its
end

-- At the apply, the same on every client: slot `slot` sent `r`. present(k): slot k plays now. Returns the table MD gets,
-- or nil and the reason. Every field MD reads is written here; nothing of the sender's table travels on but its kind, its
-- amount or its ship.
function K.stamp(slot,r,plan,present)
 if type(plan)~='table' or plan.mode~='factions' then return nil,'coop' end
 if type(r)~='table' or not K.KINDS[r.kind] or not integer(r.to,1,K.MAX_SLOTS) then return nil,'request' end
 if r.to==slot then return nil,'self' end
 if not (present and present(r.to)) then return nil,'receiver' end
 local giver,receiver=K.company(plan,slot),K.company(plan,r.to)
 if not giver or not receiver then return nil,'request' end
 if giver==receiver then return nil,'same_company' end
 local out={kind=r.kind,from=slot,to=r.to,giver=giver,receiver=receiver,mega=0,units=0}
 if r.kind=='money' then
  if not K.credits(r) then return nil,'credits' end
  out.mega,out.units=r.mega,r.units
 elseif r.kind=='crew' then
  if r.ship==nil then return nil,'ship' end
  if r.target==nil or r.target==r.ship then return nil,'target' end
  local people=K.crew_people(r)
  if not people then return nil,'person' end
  out.ship,out.target,out.n=r.ship,r.target,#people
  for i,p in ipairs(people) do out['name'..i],out['role'..i]=p.name,p.role end
 elseif r.kind=='station' then
  if r.station==nil then return nil,'station' end
  out.station=r.station
 else
  if r.ship==nil then return nil,'ship' end
  out.ship=r.ship
 end
 return out
end

-- The players' own ships, for MD as own1, own2, ...: none of them is given away. ship_of(k): the ship slot k started in or
-- flew last and, when that is its suit, the ship it left (the way home, never given).
-- last (native_gate_transfer_last): the ship flown last by a player who walks can be given. Company, orders, seats, Resync
-- and Continue are ready for it (ui_trade ship_given, K.companies, launcher milestone.py), and the giver lets go of it at once
-- (pilot_death given_turn), so its guns and its end are its new owner's. walks(k): slot k is on foot. A player who sits
-- keeps theirs: at a post of another ship they are not on foot, and the end of the ship they left there ends them too.
K.OWN_SHIPS=2*K.MAX_SLOTS   -- the MD's loop
function K.own_ships(out,ship_of,last,walks)
 local n=0
 for k=1,K.MAX_SLOTS do
  local ship,left=ship_of(k)
  if ship and not (last and walks and walks(k)) then n=n+1;out['own'..n]=ship end
  if left then n=n+1;out['own'..n]=left end
 end
end

-- MD's answer: 'kind|result|from|to|credits|label' (result 'applied' or 'refused_<why>').
function K.parse_result(raw)
 local kind,result,from,to,credits,label=tostring(raw):match('^(%a+)|([%w_]+)|(%d+)|(%d+)|(%d+)|(.*)$')
 if not kind then return nil end
 return {kind=kind,result=result,from=tonumber(from),to=tonumber(to),credits=tonumber(credits),label=label}
end

-- Counters of this client's session (the same on every client: every apply runs everywhere).
function K.state() return {given=0,refused={}} end
function K.count(S,result)
 if result=='applied' then S.given=S.given+1;return end
 local why=tostring(result):gsub('^refused_','')
 S.refused[why]=(S.refused[why] or 0)+1
end
-- The status row: TRANSFER given=N refused=why:n,... (the reasons in K.REASONS order, then any other by name).
function K.status(S)
 local parts,seen={},{}
 for _,why in ipairs(K.REASONS) do if S.refused[why] then parts[#parts+1]=why..':'..S.refused[why];seen[why]=true end end
 local rest={};for why in pairs(S.refused) do if not seen[why] then rest[#rest+1]=why end end
 table.sort(rest)
 for _,why in ipairs(rest) do parts[#parts+1]=why..':'..S.refused[why] end
 return 'TRANSFER given='..S.given..' refused='..(#parts>0 and table.concat(parts,',') or '0')
end

-- Credits as X4 writes them (1,234,567 Cr).
function K.credits_text(c)
 local s=string.format('%d',c);local out=s:reverse():gsub('(%d%d%d)','%1,'):reverse()
 return (out:gsub('^,',''))..' Cr'
end
K.WHY={coop='in a shared company everything is shared already',off='this kind of gift is not switched on in this game',request='the request was malformed',self='you cannot give to yourself',
 receiver='that player is not in the game',same_company='that player is in your company',credits='the amount must be 1 to 1,000,000,000,000 Cr',
 account='a company has no account',balance='your company does not have that much',ship='the ship is gone',not_owner='it is not your company\'s',
 not_operational='the ship is not ready (being built or destroyed)',mission='it belongs to a mission',
 player_aboard='a player is aboard (or docked aboard) it: leave it first',
 suit='you are out in your spacesuit: go aboard first',
 own_ship='it is the ship you flew last, or one of its wing is a player\'s: sit down in another ship first, then give it',target='the receiving ship is not that player\'s',
 range='the two ships must be docked at the same station (or one docked aboard the other)',
 room='the receiving ship has no room for them',person='a chosen crew member is not aboard (only service crew and marines)',
 station='the station is gone',headquarters='it is your headquarters (it carries your research and story; it cannot be given)',
 building='a build is in progress there: give it when the build is done',
 readback='the game did not take it'}
-- The notice for this client (me) of a result, or nil (a transfer between two others). name_of(k): a player's name.
function K.notice(res,me,name_of)
 if type(res)~='table' or (me~=res.from and me~=res.to) then return nil end
 local what=res.kind=='money' and K.credits_text(res.credits or 0)
  or (res.label~='' and res.label or (res.kind=='crew' and 'crew' or res.kind=='station' and 'a station' or 'a ship'))
 if res.result=='applied' then
  if me==res.from then return 'You gave '..what..' to '..name_of(res.to)..'.' end
  return name_of(res.from)..' gave you '..what..'.'
 end
 if me~=res.from then return nil end
 local why=tostring(res.result):gsub('^refused_','')
 return 'Not given ('..what..' to '..name_of(res.to)..'): '..(K.WHY[why] or why)..'.'
end

-- The giver's confirm: the first press arms (key, at), a second press of the same key within CONFIRM_S confirms.
function K.confirm(pending,key,now)
 if pending.key==key and pending.at and now>=pending.at and now-pending.at<=K.CONFIRM_S then pending.key,pending.at=nil,nil;return true end
 pending.key,pending.at=key,now
 return false
end
