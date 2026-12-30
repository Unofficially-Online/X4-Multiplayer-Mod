-- Plan op embassy_page (the mission bot's op registry, X4LAN_MISSION_BOT.op in native_gate_mission_bot.lua): this
-- client's player uses the embassy's page (X4's DiplomacyMenu) as a mouse does: a row, a drop-down, a button of the open
-- page, each by the handler the page gave it, so the page's own checks and its question windows are part of the test.
-- (The plan op 'diplomacy' makes the page's calls to X4 without the page.) Written for X4 Online's test games.
--     {tick,'embassy_page','open',MODE}          the closed page opened as its key opens it, on its first tab ('opened'); on the
--                                                open page the button of the tab MODE ('embassy', 'agents', 'event') in the bar at
--                                                its left, which X4 draws only for a player whose story features allow the
--                                                tab ('no_tab ..' names the tabs that stand there). Straight on 'embassy' the
--                                                page draws before it knows the influence
--     {tick,'embassy_page','close'}              Escape
--     {tick,'embassy_page','row',WHICH[,'running']}  the click on a row of the tab: an action by its id ('running': the row
--                                                of its operation under way), an agent or an event by its place
--     {tick,'embassy_page','drop',N,CHOICE}      the N-th drop-down of the window beside the list: the CHOICE-th entry a
--                                                person can choose (a number; the entry 'none' is not counted), or the entry
--                                                of that id (a text)
--     {tick,'embassy_page','answer',N}           the N-th answer of the open event
--     {tick,'embassy_page','press',BUTTON}       a button by its text's id: 'start', 'abort', 'commit' (the event's answer),
--                                                'yes' (the question window's), 'close'
--     {tick,'embassy_page','goal'}               the button that lets a person choose the goal on the map (the map opens)
--     {tick,'embassy_page','goal_on_map',STATION}    on that map: the station chosen (a saved ID; {'hq',FACTION}, its headquarters;
--                                                {'any',FACTION}, the first of its stations that the map would let a person choose)
--     {tick,'embassy_page','talk',FACTION[,NAME]}    off the page: the talk with that faction's agent, wherever he stands (plan op
--                                                'dialog' then chooses an answer: 1 hires him); NAME: with the person of that
--                                                name aboard one of its stations instead ('type:WORD': of X4's type WORD, as
--                                                'type:factionrepresentative'); FACTION may be a list of them
--     {tick,'embassy_page','say',PAGE,LINE}      the open talk's answer that shows X4's text PAGE/LINE, wherever it stands
--     {tick,'embassy_page','look'}               read only: what stands on the page, and the tabs in its bar
-- Results: 'clicked ...', or why not: 'no_page', 'no_tab', 'no_window', 'no_row', 'no_drop', 'no_choice', 'no_button', 'no_station',
-- 'no_agent', 'no_answer', 'off ...' (there, but greyed out: a person could not click it).
--
-- NOT CANONICAL: a person's clicks on this client, in this player's plan only; the world changes only through the calls the
-- UI replay captures (kind 15 of the inventory family). Unscoped, as the other clicks of a person.
local BOT=X4LAN_MISSION_BOT
local MENU='DiplomacyMenu'
local MAP='MapMenu'
local TABLE_OF={embassy='actiontable',agents='agenttable',event='eventtable'}   -- the list of each tab
local TAB_ICON={embassy='mapst_embassyaction',agents='mapst_agent',event='mapst_events'}   -- each one's button in the bar
local TEXT_PAGE=1001
local AGENT='agent'             -- the type X4's script gives an agent (md/npc_agent.xml)
local TALK_ANSWERS=6            -- the places X4 has for a talk's answers
local STATION_CDEFS={
 'uint32_t GetNumAllFactionStations(const char* factionid);',
 'uint32_t GetAllFactionStations(UniverseID* result, uint32_t resultlen, const char* factionid);'}
-- The buttons' texts (menu_diplomacy.lua); 'yes' has one text for an abort and one for the other questions.
local BUTTONS={start={12831},abort={12832},commit={12864},yes={12929,2821},close={2670}}
local ANSWER_ICON='^menu_radio_button'   -- what the event window draws on each answer

local function plain(id)
 return tostring(id):match('(%d+)') or '0'
end

-- Every cell of a window that fits, in the order it was made.
local function cells(frame,fits)
 local out={}
 for _,widget in ipairs(type(frame)=='table' and type(frame.content)=='table' and frame.content or {}) do
  for _,row in ipairs(type(widget)=='table' and type(widget.rows)=='table' and widget.rows or {}) do
   for i=1,#row do
    local cell=row[i]
    if type(cell)=='table' and type(cell.handlers)=='table' and fits(cell) then
     out[#out+1]=cell
    end
   end
  end
 end
 return out
end

local function is_button(cell)
 return cell.type=='button'
end

local function is_drop(cell)
 return cell.type=='dropdown'
end

local function icon_of(cell)
 local icon=is_button(cell) and (cell.properties or {}).icon
 return type(icon)=='table' and tostring(icon.icon) or ''
end

local function is_answer(cell)
 return icon_of(cell):find(ANSWER_ICON)~=nil
end

local function is_off(cell)
 return (cell.properties or {}).active==false
end

local function text_of(cell)
 local text=(cell.properties or {}).text
 if type(text)=='table' then
  text=text.text
 end
 return tostring(text or '')
end

local function word(text)
 return (tostring(text):gsub('[%c%s]+','_'):sub(1,40))
end

-- The window a click goes to: the question before all else, then the window beside the list.
local function window(menu)
 if menu.userQuestionMode then
  return menu.userQuestionFrame
 end
 return menu.contextFrame
end

-- The buttons of the bar at the page's left that X4 drew, by their tab.
local function tabs(menu)
 local out,names={},{}
 for _,mode in ipairs({'agents','embassy','event'}) do
  out[mode]=cells(menu.mainFrame,function(cell) return icon_of(cell)==TAB_ICON[mode] end)[1]
  names[#names+1]=out[mode] and mode or nil
 end
 return out,names[1] and table.concat(names,',') or 'none'
end

local VERB={}

function VERB.open(tools,menu,entry)
 local mode=tostring(entry[4])
 assert(TABLE_OF[mode],'embassy_page: no tab '..mode..' (embassy, agents or event)')
 if menu and menu.shown then
  local drawn,names=tabs(menu)
  local tab=drawn[mode]
  if not tab then
   return 'no_tab '..mode..' tabs='..names
  end
  if is_off(tab) then
   return 'off tab '..mode
  end
  if menu.mode~=mode then
   tab.handlers.onClick()
  end
  return 'clicked tab '..mode
 end
 tools.env.OpenMenu(MENU,{0,0},nil)
 return 'opened'
end

function VERB.close(tools,menu)
 menu.onCloseElement('back')
 return 'clicked close'
end

function VERB.row(tools,menu,entry)
 local list=menu[TABLE_OF[menu.mode] or '']
 local which,running=entry[4],entry[5]=='running'
 local place=0
 for _,row in ipairs(type(list)=='table' and list.rows or {}) do
  local data=row.rowdata
  if type(data)=='table' and data.type then
   place=place+1
   if data.id==which and running==(data.operationid~=nil) or type(which)=='number' and place==which then
    menu.lastactivetable=list.id
    menu.onRowChanged(row.index,data,list.id,false,'mouse')
    return 'clicked row '..word(data.id)..' window='..tostring(menu.contextMenuMode)
   end
  end
 end
 return 'no_row rows='..place
end

function VERB.drop(tools,menu,entry)
 local drops=cells(window(menu),is_drop)
 local cell=drops[entry[4]]
 if not cell then
  return 'no_drop drops='..#drops
 end
 local names,n={},0
 for _,option in ipairs(cell.properties.options or {}) do
  local id=tostring(option.id)
  local off=option.active==false
  names[#names+1]=(off and 'off:' or '')..word(id)
  if id~='none' and not off then
   n=n+1
  end
  if id==entry[5] or type(entry[5])=='number' and not off and id~='none' and n==entry[5] then
   if off or is_off(cell) then
    return 'off '..word(id)
   end
   cell.handlers.onDropDownConfirmed(nil,option.id)
   return 'clicked choice '..word(id)
  end
 end
 return 'no_choice '..table.concat(names,',')
end

local function press(cell,name)
 if not cell then
  return 'no_button '..name
 end
 if is_off(cell) or type(cell.handlers.onClick)~='function' then
  return 'off '..name
 end
 cell.handlers.onClick()
 return 'clicked '..name
end

function VERB.press(tools,menu,entry)
 local name=tostring(entry[4])
 local texts=assert(BUTTONS[name],'embassy_page: no button '..name)
 local frame=window(menu)
 if type(frame)~='table' then
  return 'no_window'
 end
 for _,id in ipairs(texts) do
  local text=tools.env.ReadText(TEXT_PAGE,id)
  local found=cells(frame,function(cell) return is_button(cell) and text_of(cell)==text end)
  if found[1] then
   return press(found[1],name)
  end
 end
 return 'no_button '..name
end

function VERB.answer(tools,menu,entry)
 if menu.contextMenuMode~='event' then
  return 'no_window'
 end
 local answers=cells(menu.contextFrame,is_answer)
 return press(answers[entry[4]],'answer '..tostring(entry[4])..' of '..#answers)
end

function VERB.goal(tools,menu)
 local data=menu.contextMenuData or {}
 if menu.contextMenuMode~='actionconfig' or not data.id then
  return 'no_window'
 end
 for i,target in ipairs(tools.env.GetDiplomaticActionTargetParameters(data.id) or {}) do
  if target.type=='object' then
   menu.buttonSelectObject(data.id,i,target)
   return 'clicked goal '..i
  end
 end
 return 'no_button goal'
end

-- One of X4's lists of stations as decimal texts.
local function stations(tools,count,fill,...)
 local n=tonumber(count(...)) or 0
 local out={}
 if n>0 then
  local list=tools.ffi.new('UniverseID[?]',n)
  n=tonumber(fill(list,n,...)) or 0
  for i=0,n-1 do
   out[#out+1]=plain(list[i])
  end
 end
 return out
end

local function all_stations(tools,faction)
 for _,line in ipairs(STATION_CDEFS) do
  pcall(tools.ffi.cdef,line)      -- X4's own menus have declared them once the map was open
 end
 local out=stations(tools,tools.C.GetNumAllFactionStations,tools.C.GetAllFactionStations,faction)
 table.sort(out,function(a,b) return #a~=#b and #a<#b or #a==#b and a<b end)
 return out
end

function VERB.goal_on_map(tools,_,entry)
 local map=tools.menu(MAP)
 if not (map and map.mode=='diplomaticactionparam_object') then
  return 'no_page'
 end
 local ids,which={},entry[4]
 if type(which)~='table' then
  ids[1]=plain(tools.saved_id(which))
 elseif which[1]=='hq' then
  ids[1]=stations(tools,tools.C.GetNumHQs,tools.C.GetHQs,which[2])[1]
 else
  ids=all_stations(tools,which[2])
 end
 for _,id in ipairs(ids) do
  local station=tools.env.ConvertStringTo64Bit(id)
  if map.checkForDiplomaticActionParamObject(station) then     -- the map lets a person choose only what fits
   map.contextMenuMode='select'
   map.contextMenuData={component=station}
   map.buttonSelectHandler()
   return 'clicked goal '..id
  end
 end
 return ids[1] and 'off '..ids[1] or 'no_station'
end

-- The stations of one faction, or of each in a list.
local function stations_of(tools,factions)
 local out={}
 for _,faction in ipairs(type(factions)=='table' and factions or {factions}) do
  for _,id in ipairs(all_stations(tools,faction)) do
   out[#out+1]=id
  end
 end
 return out
end

function VERB.talk(tools,_,entry)
 local env,places,people=tools.env,0,0
 local what,wanted='typestring',AGENT
 if entry[5] then
  local kind=tostring(entry[5]):match('^type:(.+)$')
  what,wanted=kind and 'typestring' or 'name',kind or tostring(entry[5])
 end
 for _,id in ipairs(stations_of(tools,entry[4])) do
  places=places+1
  for _,person in ipairs(env.GetNPCs(env.ConvertStringTo64Bit(id)) or {}) do
   people=people+1
   if env.GetComponentData(person,what)==wanted then
    env.StartConversationFromMenu('default',person)
    return 'talks '..tostring(person)..' station='..id
   end
  end
 end
 return 'no_agent stations='..places..' people='..people
end

-- What of a text stands on the screen whatever X4 puts into its places (%1, %s, a script's $FEE$): its longest piece between them.
local function fixed_piece(text)
 local best=''
 for piece in (text:gsub('%$%w+%$','%%1')..'%1'):gmatch('(.-)%%%w') do
  piece=piece:match('^%s*(.-)%s*$')
  if #piece>#best then
   best=piece
  end
 end
 return best
end

function VERB.say(tools,_,entry)
 local env,shown=tools.env,0
 local wanted=fixed_piece(tostring(env.ReadText(entry[4],entry[5]) or ''))
 assert(wanted~='','embassy_page: no text '..tostring(entry[4])..'/'..tostring(entry[5]))
 for place=1,TALK_ANSWERS do
  local text,selectable=env.GetDialogOption(place)
  text=tostring(text or '')
  if text~='' then
   shown=shown+1
   if text:find(wanted,1,true) then
    if not selectable then
     return 'off '..place
    end
    env.SelectDialogOption(place)
    return 'clicked said '..place
   end
  end
 end
 return 'no_answer shown='..shown
end

function VERB.look(tools,menu)
 local frame=window(menu)
 local out={'shown='..tostring(menu.shown and true or false),'tab='..tostring(menu.mode),'window='..tostring(menu.contextMenuMode),
  'question='..tostring(menu.userQuestionMode and (menu.userQuestionData or {}).mode or 'none'),'agents='..#(menu.agents or {})}
 local _,drawn=tabs(menu)
 out[#out+1]='tabs='..drawn
 local names={}
 for _,cell in ipairs(cells(frame,is_button)) do
  names[#names+1]=(is_off(cell) and 'off:' or '')..word(text_of(cell))
 end
 out[#out+1]='drops='..#cells(frame,is_drop)
 out[#out+1]='buttons='..table.concat(names,',')
 return table.concat(out,' ')
end

local OFF_PAGE={open=true,goal_on_map=true,talk=true,say=true}   -- what needs no open page

BOT.op{name='embassy_page',canonical=false,scoped=false,
 call=function(entry,tools)
  local verb=tostring(entry[3])
  local run=assert(VERB[verb],'embassy_page: no '..verb)
  local menu=tools.menu(MENU)
  if not OFF_PAGE[verb] and not (menu and menu.shown) then
   return 'no_page'
  end
  return run(tools,menu,entry)
 end}
