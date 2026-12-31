-- Crew missions (a reader and a rule of the mission bot, tools/dev/native_gate_mission_bot.lua; tests in
-- tests/test_mission_bot_crew.py). "Pilots Wanted", "Get Engineers", "Get Managers", "Get Marines" (GM_GetExactCrew
-- variants 1 to 4, and the crew step of the war guilds' Reinforce Defence threads) ask for 1 to 3 people whose skills
-- reach given levels, for a station of the mission's faction: md/rml_deliver_crew.xml puts a people delivery on the
-- mission, which GetRequestedMissionNPCs lists for that station (run 20261123-181035, all four variants: type
-- generic/transport, objective 'Acquire: Pilots: 2' ...; the bot docked there and stood 'docked' at 0/2 to the end of
-- each drive window).
--
-- What a person does, and so the bot: on a station, talk to a person who offers work (md/conversations.xml DefaultComm:
-- the choice 'Hire (fee)', text 1002/3014), and in the map's hire mode pick the mission's station and the mission's
-- entry of the role list, then Hire. MapMenu.buttonHire pays the fee and signals the station 'npc_mission_delivery'
-- with the mission and the person; RML_Deliver_Crew counts the person when the skills reach the levels and hands them
-- to the station's owner. That needs no docking at the mission's station and no room for crew on the ship, but the
-- people to hire are the ones X4 has placed on a station near the player (md/npc_instantiation.xml, nearby
-- attention), so the bot docks where it looks, as a person walks the dock.
--
-- Reader crew (order 20): ctx.crew_request = {mission=<digits>, missionid=<MissionID>, amount=<people still wanted>,
--   skills={{id='piloting', value=3}, ...}} when the objective's station asks for people for this mission or for a
--   submission of it (a thread's step names its thread: GetMissionIDDetails threadMissionID); nil otherwise. Its word
--   in the row: crew=<amount>:<skill>>=<level>,...
-- Rule crew (order 190), while that request stands:
--   docked (at any station): its people who offer work and whose skills reach the levels, the cheapest first, one at a
--     time: credits when the fee is more than the player has (MD Wallet: credits are an allowed cheat), the talk
--     (StartConversationFromMenu 'default'), the 'Hire (fee)' choice (SelectDialogOption), the hire map's Hire for the
--     mission (hireObject the mission's station, hireIsMission, hireRole the mission's ID), then the count: the
--     request's amount falls. A way that gets no further within M.BOT_TRY_READINGS readings (no Hire choice, no hire
--     map, a hire not counted) ends the talk, and the next person is asked.
--   nobody (left) to ask there: the next station, the mission's own first, then the stations of its sector nearest
--     to it (not hostile, with docks; at most M.BOT_CREW_SEARCH_STATIONS): undock, the autopilot while it is farther
--     than M.BOT_DOCK_RANGE, then the docking flight; one that M.BOT_CREW_DOCK_TRIES flights did not dock at is passed
--     over. None left: it stays and asks whoever X4 places there next ('crew nobody_qualifies', with the levels).
-- Order 190: after the objectives at a place (hunt 90, place 100: this objective is a station); before undock (200:
--   docked elsewhere, that station's people can be hired into the mission, the hire has no distance check, and this
--   rule undocks itself when nobody there will do), approach (300: far from the station and docked nowhere this rule
--   stands aside and the approach flies there), fight (400: the mission's station is never shot at, its destruction
--   fails the mission; a hostile one is not docked at) and station (700: that one docks and stands).
--
-- Lockstep: every world-changing call is one the UI replay captures and replays in this player's scope:
--   StartConversationFromMenu, SelectDialogOption, CancelConversation: the conversation family (K.CONVERSATION);
--   MapMenu.buttonHire: a hire scope (K.HIRE_SCOPES), its TransferPlayerMoneyTo the conversation family's event
--   K.HIRE_MONEY, its SignalObject and the map's AddUITriggeredEvent the events family's (K.GLOBALS; the mission's ID
--   travels as a cue reference), the map's close its CancelConversation; the Wallet cheat (AddUITriggeredEvent, the
--   events family); UndockPlayerShip, StartAutoPilot and the docking flight (the bot's own). The map's context data
--   and discounts set here are this client's menu state, as a person's clicks on the map and the role list set them.
-- Not used: SignalObjectWithNPCSeedAndMissionID, the crew transfer menu's confirm and the hire of a crew member of a
--   ship into a mission (captured since 30 Dec: players/missions/ui_missions persons_hand.rs), and the comm with a ship's crew member (actor {context, person seed}: the
--   seed is no component, K.encode_call refuses it as unmapped, and MD ConversationStart takes entities only). So crew
--   already aboard a ship is not handed over, and no skill cheat (skills are not among the allowed cheats) is used.
-- MP: GetRequestedMissionNPCs lists every player's mission at a station; the bot fills its own mission only.
local M=X4LAN_MISSION_BOT
local ffi=require('ffi')

M.BOT_CREW_SKILL_SLOTS=8          -- skill entries asked for per request when X4 does not say how many skills there are
M.BOT_CREW_HIRE_PAGE=1002         -- DefaultComm's 'Hire (fee)' choice: its text (page, id), the fee in place of the mark
M.BOT_CREW_HIRE_TEXT=3014
M.BOT_CREW_FEE_MARK='$FEE$'
M.BOT_CREW_BUTTONS=6              -- the dialog's buttons
M.BOT_CREW_WALLET_SPARE=10000     -- credits given beyond a fee the player's money does not cover
M.BOT_CREW_DOCK_TRIES=2           -- docking flights to a station before it is passed over
M.BOT_CREW_SEARCH_STATIONS=4      -- stations of the mission station's sector looked at after it
M.BOT_CREW_PERCENT=100            -- a hiring discount's amount is a percentage
M.BOT_CREW_ERROR_TEXT=60          -- characters of an error the row keeps
M.BOT_CREW_UNNAMED='?'            -- the station of a docked ship that X4 does not name

-- The layouts as X4's own menus declare them (menu_map.lua; MissionDetails as native_gate_bot_objective.lua has it),
-- one declaration per line, so that one another file made first does not stop the rest. The module's own (distance,
-- autopilot, undock) are declared when the bot is made, before any reading.
for _,line in ipairs({
  'typedef uint64_t UniverseID;',
  'typedef uint64_t MissionID;',
  'typedef struct { const char* id; uint32_t textid; uint32_t descriptionid; uint32_t value; uint32_t relevance; const char* ware; } SkillInfo;',
  'typedef struct { MissionID missionid; uint32_t amount; uint32_t numskills; SkillInfo* skills; } MissionNPCInfo;',
  'typedef struct { const char* missionName; const char* missionDescription; int difficulty; int upkeepalertlevel; const char* threadType; const char* mainType; const char* subType; const char* subTypeName; const char* faction; int64_t reward; const char* rewardText; size_t numBriefingObjectives; int activeBriefingStep; const char* opposingFaction; const char* license; float timeLeft; double duration; bool abortable; bool hasObjective; UniverseID associatedComponent; UniverseID threadMissionID; } MissionDetails;',
  'uint32_t GetNumSkills(void);',
  'uint32_t GetNumRequestedMissionNPCs(UniverseID containerid);',
  'uint32_t GetRequestedMissionNPCs(MissionNPCInfo* result, uint32_t resultlen, UniverseID containerid);',
  'MissionDetails GetMissionIDDetails(uint64_t missionid);'}) do
 pcall(ffi.cdef,line)
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The request (read only).

-- The levels one request entry asks for, at most `slots` of them (the entry's array): {{id='piloting', value=3}, ...}.
local function entry_skills(entry,slots)
 local skills={}
 local count=math.min(tonumber(entry.numskills),slots)
 for index=0,count-1 do
  local skill=entry.skills[index]
  local id=skill.id~=nil and ffi.string(skill.id) or ''
  skills[#skills+1]={id=id,value=tonumber(skill.value)}
 end
 return skills
end

-- How many skill entries to give each request entry: X4's count of skills, M.BOT_CREW_SKILL_SLOTS when it gives none.
local function skill_slots(C)
 local ok,known=pcall(C.GetNumSkills)
 local slots=ok and tonumber(known) or 0
 if slots<=0 then
  return M.BOT_CREW_SKILL_SLOTS
 end
 return slots
end

-- Every people delivery a station asks for, read as the map's hire and crew transfer menus read it:
-- {{missionid=<MissionID>, amount=<people>, skills={...}}, ...}.
function M.crew_requests(C,station)
 local count=tonumber(C.GetNumRequestedMissionNPCs(station)) or 0
 if count<=0 then
  return {}
 end
 local slots=skill_slots(C)
 local entries=ffi.new('MissionNPCInfo[?]',count)
 local arrays={}       -- the skill arrays X4 fills, kept alive until it has filled them
 for index=0,count-1 do
  arrays[index+1]=ffi.new('SkillInfo[?]',slots)
  entries[index].numskills=slots
  entries[index].skills=arrays[index+1]
 end
 count=tonumber(C.GetRequestedMissionNPCs(entries,count,station)) or 0
 local requests={}
 for index=0,count-1 do
  local entry=entries[index]
  requests[#requests+1]={missionid=entry.missionid,amount=tonumber(entry.amount),skills=entry_skills(entry,slots)}
 end
 return requests
end

-- The levels as the row's words: 'piloting>=3,morale>=3'.
function M.crew_skills_text(skills)
 local parts={}
 for _,skill in ipairs(skills) do
  parts[#parts+1]=skill.id..'>='..skill.value
 end
 return table.concat(parts,',')
end

-- Whether a request is for the bot's mission, or for a submission of it (a thread's step names its thread).
local function serves_mission(ctx,missionid)
 if ctx.plain(missionid)==ctx.mission.id then
  return true
 end
 local ok,details=pcall(ctx.C.GetMissionIDDetails,missionid)
 return ok and details~=nil and ctx.plain(details.threadMissionID)==ctx.mission.id
end

M.reader{name='crew',order=20,read=function(ctx)
 ctx.crew_request=nil
 if ctx.kind~='object' or ctx.class~='station' then
  return
 end
 -- a world without the export (a test's mocked one) asks for nobody; in X4 an error of the reading is the row's
 local found,export=pcall(function()
  return ctx.C.GetNumRequestedMissionNPCs
 end)
 if not found or export==nil then
  return
 end
 for _,request in ipairs(M.crew_requests(ctx.C,ctx.target)) do
  if request.amount>0 and serves_mission(ctx,request.missionid) then
   request.mission=ctx.plain(request.missionid)
   ctx.crew_request=request
   ctx.row_extra[#ctx.row_extra+1]='crew='..request.amount..':'..M.crew_skills_text(request.skills)
   return
  end
 end
end}

-- ---------------------------------------------------------------------------------------------------------------------
-- The people of a station (read only).

-- Whether the levels reach every level asked for.
function M.crew_qualifies(levels,skills)
 for _,skill in ipairs(skills) do
  local level=tonumber(levels[skill.id]) or 0
  if level<skill.value then
   return false
  end
 end
 return true
end

-- A person's levels of the skills asked for: 'piloting:4,morale:3'.
local function levels_text(levels,skills)
 local parts={}
 for _,skill in ipairs(skills) do
  parts[#parts+1]=skill.id..':'..tostring(levels[skill.id] or 0)
 end
 return table.concat(parts,',')
end

-- A person's skill levels as GetComponentData lists them ({name, value} entries): {piloting=4, morale=3, ...}.
local function levels_of(env,person)
 local levels={}
 local ok,list=pcall(env.GetComponentData,person,'skills')
 if not ok or type(list)~='table' then
  return levels
 end
 for _,entry in ipairs(list) do
  levels[entry.name]=entry.value
 end
 return levels
end

local function blackboard(env,person,name)
 local ok,value=pcall(env.GetNPCBlackboard,person,name)
 if ok then
  return value
 end
 return nil
end

-- The people of a station who offer work: a hiring fee (what DefaultComm's 'Hire (fee)' needs) and no mission offer of
-- their own (DefaultComm answers those that they are busy). {{lua, digits, fee, levels}, ...}.
local function hireable_people(ctx,station)
 local env=ctx.env
 local people={}
 local ok,list=pcall(env.GetNPCs,ctx.u64(station))
 if not ok or type(list)~='table' then
  return people
 end
 for _,person in ipairs(list) do
  local fee=blackboard(env,person,'$HiringFee')
  local offering=blackboard(env,person,'$MissionOfferState')
  local busy=offering~=nil and offering~=false
  if type(fee)=='number' and fee>0 and not busy then
   local digits=ctx.plain(env.ConvertIDTo64Bit(person))
   people[#people+1]={lua=person,digits=digits,fee=fee,levels=levels_of(env,person)}
  end
 end
 return people
end

-- The next person to ask: one whose levels reach the request's and who was not asked yet, the cheapest first (then
-- by ID, the same choice at every reading).
local function next_person(people,skills,tried)
 local best=nil
 for _,person in ipairs(people) do
  local cheaper=best==nil or person.fee<best.fee or (person.fee==best.fee and person.digits<best.digits)
  if not tried[person.digits] and cheaper and M.crew_qualifies(person.levels,skills) then
   best=person
  end
 end
 return best
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The talk and the hire map.

-- The button of the conversation's 'Hire (fee)' choice (its text, with any fee where the mark is), nil when the
-- conversation offers none.
local function hire_button(env)
 local ok,template=pcall(env.ReadText,M.BOT_CREW_HIRE_PAGE,M.BOT_CREW_HIRE_TEXT)
 if not ok or type(template)~='string' or template=='' then
  return nil
 end
 local mark=template:find(M.BOT_CREW_FEE_MARK,1,true)
 local head=template
 local tail=''
 if mark then
  head=template:sub(1,mark-1)
  tail=template:sub(mark+#M.BOT_CREW_FEE_MARK)
 end
 for button=1,M.BOT_CREW_BUTTONS do
  local text,selectable=env.GetDialogOption(button)
  text=tostring(text or '')
  local long_enough=#text>=#head+#tail
  local fits=long_enough and text:sub(1,#head)==head and text:sub(#text-#tail+1)==tail
  if selectable and text~='' and fits then
   return button
  end
 end
 return nil
end

-- Whether a conversation shows choices on this client.
local function conversation_open(env)
 for button=1,M.BOT_CREW_BUTTONS do
  local text=env.GetDialogOption(button)
  if text~=nil and tostring(text)~='' then
   return true
  end
 end
 return false
end

-- The map in hire mode for this person (MD opened it on the 'Hire' choice; its mode parameter names the person).
local function hire_map(ctx,person)
 local env=ctx.env
 local menus=type(env.Menus)=='table' and env.Menus or {}
 for _,menu in ipairs(menus) do
  local hiring=type(menu)=='table' and menu.name=='MapMenu' and menu.mode=='hire' and type(menu.modeparam)=='table'
  if hiring and menu.modeparam[2]~=nil then
   local ok,subject=pcall(env.ConvertIDTo64Bit,menu.modeparam[2])
   if ok and ctx.plain(subject)==person.digits then
    return menu
   end
  end
 end
 return nil
end

-- The discounts of the person's station on the fee, read as the map's hire context reads them (h1h, 4 Nov: the
-- button needs them, and the context sets them before the button exists).
local function hiring_discounts(env,menu)
 local person=env.ConvertIDTo64Bit(menu.modeparam[2])
 local station=env.GetContextByClass(person,'container',true)
 local discounts=env.GetComponentData(station,'hiringdiscounts')
 if type(discounts)~='table' then
  discounts={}
 end
 discounts.totalfactor=1
 for _,entry in ipairs(discounts) do
  discounts.totalfactor=discounts.totalfactor-entry.amount/M.BOT_CREW_PERCENT
 end
 return discounts
end

-- The hire map's Hire for the mission, set up as a person's clicks set it: the mission's station picked on the map, the
-- mission's entry of the role list (the menu's dropdown: hireIsMission, the mission's ID as the role); then the button,
-- which the replay core has wrapped (the hire scope).
local function press_hire(ctx,menu,station,mission)
 local env=ctx.env
 local data=menu.contextMenuData or {}
 data.hireObject=env.ConvertStringTo64Bit(station)
 data.hireRole=mission
 data.hireIsMission=true
 data.hireIsPost=nil
 menu.contextMenuData=data
 menu.hiringdiscounts=hiring_discounts(env,menu)
 menu.buttonHire()
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The rule's state, one stage after the other.

-- The rule's state for the request it serves (ctx.state.crew, begun again for another mission):
--   tried, searched    the people asked and the stations looked at (digits = true); docks: docking flights per station
--   wallet             the people credits were given for; goal: the station the search goes to next
--   stage              'talk', 'map', 'hired' or nil; person, since (the reading the stage began), left (the amount
--                      the request asked for when Hire was pressed)
--   undocking          the station left (X4 still holds the ship docked for a while), undock_since its reading
local function plan_of(ctx)
 local mission=ctx.crew_request.mission
 local plan=ctx.state.crew
 if plan==nil or plan.mission~=mission then
  plan={mission=mission,tried={},searched={},docks={},wallet={},stage=nil,person=nil,since=0,left=0,goal=nil,
   undocking=nil,undock_since=0}
  ctx.state.crew=plan
 end
 return plan
end

local function count_of(set)
 local count=0
 for _ in pairs(set) do
  count=count+1
 end
 return count
end

local function begin(ctx,plan,stage)
 plan.stage=stage
 plan.since=ctx.readings
end

-- Whether a stage has had its readings (M.BOT_TRY_READINGS) without getting further.
local function overdue(ctx,plan)
 return ctx.readings-plan.since>=M.BOT_TRY_READINGS
end

-- A way that got no further: the talk ends (when one shows) and the next person is asked.
local function give_up(ctx,plan,why)
 local person=plan.person
 local env=ctx.env
 if hire_map(ctx,person) or conversation_open(env) then
  env.CancelConversation()
 end
 plan.stage=nil
 plan.person=nil
 return 'crew give_up npc='..person.digits..' why='..why
end

-- A hire pressed: counted when the station asks for fewer people (RML_Deliver_Crew's count).
local function hired_stage(ctx,plan)
 local person=plan.person
 local left=ctx.crew_request.amount
 if left<plan.left then
  plan.stage=nil
  plan.person=nil
  return 'crew delivered npc='..person.digits..' left='..left
 end
 if overdue(ctx,plan) then
  return give_up(ctx,plan,'not_counted')
 end
 return 'crew counting npc='..person.digits..' left='..left
end

-- The hire map open for the person: Hire for the mission, then the count. A button that raises (the stock menu's
-- state not what it expects) gives the person up, the error in the row, instead of pressing it at every reading.
local function map_stage(ctx,plan)
 local person=plan.person
 local request=ctx.crew_request
 local menu=hire_map(ctx,person)
 if menu then
  local pressed,why=pcall(press_hire,ctx,menu,ctx.target_id,request.mission)
  if not pressed then
   return give_up(ctx,plan,'hire_error:'..tostring(why):sub(1,M.BOT_CREW_ERROR_TEXT))
  end
  plan.left=request.amount
  begin(ctx,plan,'hired')
  return 'crew hire npc='..person.digits..' fee='..math.floor(person.fee)..' to='..ctx.target_id..
   ' mission='..request.mission
 end
 if overdue(ctx,plan) then
  return give_up(ctx,plan,'no_hire_map')
 end
 return 'crew map_wait npc='..person.digits
end

-- The talk under way: the 'Hire (fee)' choice once it shows, the hire map once MD has opened it.
local function talk_stage(ctx,plan)
 local person=plan.person
 if hire_map(ctx,person) then
  begin(ctx,plan,'map')
  return map_stage(ctx,plan)
 end
 local button=hire_button(ctx.env)
 if button then
  ctx.env.SelectDialogOption(button)
  begin(ctx,plan,'map')
  return 'crew choose_hire npc='..person.digits..' option='..button
 end
 if overdue(ctx,plan) then
  return give_up(ctx,plan,'no_hire_choice')
 end
 return 'crew talk_wait npc='..person.digits
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The stations to look at.

-- How far a station is (metres), nil in another sector (the sectors compared as the docking flight compares them).
local function distance_to(ctx,station)
 local env=ctx.env
 local ok,station_sector=pcall(env.GetComponentData,ctx.lua_id(station),'sectorid')
 local ok2,own_sector=pcall(env.GetComponentData,ctx.lua_id(ctx.ship),'sectorid')
 if not (ok and ok2) or tostring(station_sector)~=tostring(own_sector) then
  return nil
 end
 return ctx.C.GetDistanceBetween(ctx.ship,ctx.u64(station))
end

-- The stations of the mission station's sector to look at after it: not hostile, with docks, the nearest to it first,
-- at most M.BOT_CREW_SEARCH_STATIONS of them (read once per mission).
local function search_list(ctx,plan)
 if plan.stations then
  return plan.stations
 end
 local env=ctx.env
 local found={}
 local ok,sector=pcall(env.GetComponentData,ctx.target_lua,'sectorid')
 local listed,stations=pcall(env.GetContainedStations,sector,true)
 if ok and sector and listed and type(stations)=='table' then
  for _,station in ipairs(stations) do
   local digits=ctx.plain(env.ConvertIDTo64Bit(station))
   local read,enemy,has_docks=pcall(env.GetComponentData,station,'isenemy','isdock')
   if digits~=ctx.target_id and read and enemy~=true and has_docks~=false then
    found[#found+1]={digits=digits,distance=ctx.C.GetDistanceBetween(ctx.target,ctx.u64(digits))}
   end
  end
 end
 table.sort(found,function(first,second)
  if first.distance~=second.distance then
   return first.distance<second.distance
  end
  return first.digits<second.digits
 end)
 plan.stations={}
 for index=1,math.min(#found,M.BOT_CREW_SEARCH_STATIONS) do
  plan.stations[index]=found[index].digits
 end
 return plan.stations
end

-- The next station to look at: the mission's own (unless it is hostile), then the search list's.
local function next_station(ctx,plan)
 if not plan.searched[ctx.target_id] and not ctx.hostile then
  return ctx.target_id
 end
 for _,station in ipairs(search_list(ctx,plan)) do
  if not plan.searched[station] then
   return station
  end
 end
 return nil
end

-- Nobody (left) to ask at this station: undock for the next one; none left: stay and ask whoever comes.
local function leave(ctx,plan,station,hireable)
 plan.searched[station]=true
 local wanted='wanted='..M.crew_skills_text(ctx.crew_request.skills)..' hireable='..hireable
 local goal=next_station(ctx,plan)
 if goal==nil then
  return 'crew nobody_qualifies at='..station..' '..wanted..' searched='..count_of(plan.searched)
 end
 plan.goal=goal
 plan.undocking=station
 plan.undock_since=ctx.readings
 ctx.state.docked_at=nil
 local answer=X4LAN_MISSION_BOT.undock(ctx)
 local answer_text=answer~=nil and ffi.string(answer) or 'nil'
 return 'crew nobody_here at='..station..' '..wanted..' next='..goal..' undock '..answer_text
end

-- Docked: the next person of this station who will do (credits first when the fee is more than the player has), or
-- the next station when nobody is left here.
local function ask_next(ctx,plan,station)
 local request=ctx.crew_request
 local people=hireable_people(ctx,station)
 local person=next_person(people,request.skills,plan.tried)
 if person==nil then
  return leave(ctx,plan,station,#people)
 end
 local money_read,money=pcall(ctx.env.GetPlayerMoney)
 local short=money_read and type(money)=='number' and money<person.fee
 if short and not plan.wallet[person.digits] then
  plan.wallet[person.digits]=true
  local credits=math.ceil(person.fee)+M.BOT_CREW_WALLET_SPARE
  ctx.cheat('Wallet',{credits=credits})
  return 'crew wallet credits='..credits..' npc='..person.digits
 end
 plan.tried[person.digits]=true
 plan.person=person
 begin(ctx,plan,'talk')
 ctx.env.StartConversationFromMenu('default',person.lua)
 return 'crew talk npc='..person.digits..' fee='..math.floor(person.fee)..' skills='..
  levels_text(person.levels,request.skills)..' at='..station
end

-- Docked at a station: the stage under way, or the next person; still docked where it undocked, the undock is
-- awaited M.BOT_TRY_READINGS readings before it is asked again.
local function at_station(ctx,plan,station)
 if plan.goal==station then
  plan.goal=nil
 end
 local waiting=ctx.readings-plan.undock_since<M.BOT_TRY_READINGS
 if plan.undocking==station and waiting then
  return 'crew undocking at='..station..' next='..tostring(plan.goal)
 end
 if plan.stage=='talk' then
  return talk_stage(ctx,plan)
 end
 if plan.stage=='map' then
  return map_stage(ctx,plan)
 end
 if plan.stage=='hired' then
  return hired_stage(ctx,plan)
 end
 return ask_next(ctx,plan,station)
end

-- In flight, for a station to look at (it stays the goal until the ship docks there or gives it up, so that the
-- approach rule does not take the ship back meanwhile): the autopilot there while it is farther than X4's range for a
-- docking request, then the docking flight (state.follow is what the autopilot flies to, as the approach rule keeps
-- it). A station the docking flights did not dock at is passed over for the next.
local function go_to(ctx,plan,goal)
 plan.goal=goal
 plan.undocking=nil
 local distance=distance_to(ctx,goal)
 if distance==nil or distance>=M.BOT_DOCK_RANGE then
  if not ctx.C.IsAutoPilotActive() or ctx.state.follow~=goal then
   ctx.state.follow=goal
   ctx.env.StartAutoPilot(ctx.lua_id(goal))
  end
  local distance_text=distance and tostring(math.floor(distance)) or 'far'
  return 'crew fly to='..goal..' distance='..distance_text
 end
 local flights=(plan.docks[goal] or 0)+1
 if flights>M.BOT_CREW_DOCK_TRIES then
  plan.searched[goal]=true
  plan.goal=next_station(ctx,plan)
  return 'crew dock_refused at='..goal..' flights='..(flights-1)..' next='..tostring(plan.goal)
 end
 plan.docks[goal]=flights
 ctx.state.follow=goal
 return 'crew dock at='..goal..' flight='..flights..' '..ctx.start_docking(goal)
end

-- The docked station (digits), nil in flight: the container that holds the docked ship, else the station the bot's
-- docking flight docked at, else M.BOT_CREW_UNNAMED (nobody is found there, so the ship undocks before any docking
-- flight: a flight started while docked reads the ship docked at once, wherever it is).
local function docked_station(ctx)
 if not ctx.is_docked() then
  return nil
 end
 local ok,container=pcall(ctx.env.GetContextByClass,ctx.lua_id(ctx.ship),'container',false)
 if ok and container then
  return ctx.plain(ctx.env.ConvertIDTo64Bit(container))
 end
 return ctx.state.docked_at or M.BOT_CREW_UNNAMED
end

M.rule{name='crew',order=190,
 when=function(ctx)
  if not (ctx.kind=='object' and ctx.class=='station' and ctx.crew_request~=nil) then
   return false
  end
  local plan=ctx.state.crew
  local searching=plan~=nil and plan.mission==ctx.crew_request.mission and plan.goal~=nil
  return ctx.near or searching or ctx.is_docked()
 end,
 act=function(ctx)
  local plan=plan_of(ctx)
  ctx.guns(false)
  local station=docked_station(ctx)
  if station then
   return at_station(ctx,plan,station)
  end
  local goal=plan.goal or next_station(ctx,plan)
  if goal==nil then
   return 'crew nobody_qualifies wanted='..M.crew_skills_text(ctx.crew_request.skills)..
    ' searched='..count_of(plan.searched)
  end
  return go_to(ctx,plan,goal)
 end}
