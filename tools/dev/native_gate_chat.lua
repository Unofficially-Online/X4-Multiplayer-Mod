-- Chat between the players in game (native_gate_chat, ON BY DEFAULT): the HUD box, the chat key, the edit box, the
-- system lines and the test ops. The text rules, the wire and the section are native_gate_chat_core.lua; the probe
-- registers the section (X4LAN_CHAT.start) and calls X4LAN_CHAT.update every UI frame.
--
-- What a player sees: the last lines of the session in a compact translucent box at the left, at a fixed place above X4's
-- lower-left messageticker (M.layout; X4 is never asked where its ticker is), each sender's name in the colour of its slot (the players' colours, X4LAN_UI_REPLAY_CORE.PLAYER_PALETTE: the
-- same on the HUD, the radar and the map, colours X4 does not use), every line fading after 8+2 seconds. The chat keys
-- (by default '/' and '\', each by its scan code, labelled as this keyboard's layout types them; X4 9.00 binds no action to
-- either in any default profile, while Enter is X4's interaction key; M.KEY_NAMES) open an edit box under the lines
-- with every recent line shown again; Enter sends, Esc closes. While the box is open X4's player controls are off (the box's frame has playerControls false,
-- as X4's own chat window while typing), so typing neither flies the ship nor triggers X4's keys. It works in flight, on
-- foot, over X4's menus and the Multiplayer session page (layer 3, X4's chat window layer, drawn over the menus' layers 4
-- to 6, and of view type 'Chat', which a menu that opens does not clear). /me <action>, /name <your name> and /chatkey <key>
-- are commands.
-- The key is read through the gate (gate.ui_key, presentation/ui/replay/ui_keys.h: X4's UI Lua reaches no user32), in the window that
-- has the focus only. The read takes nothing from X4: a chat key the player's own controls bind would ALSO run X4's action,
-- so the launcher never gives the chat such a key (chatkeys.py: the next free one, said in one start line). X4's view holds 5 frames: a menu that needs the fifth (live: the map with its question dialog while
-- X4's tutorial hint box shows) takes it from the chat, which comes back when the menu closes (row CHAT_YIELD).
-- System lines in the same box: a drop-in player's handover ("joined", the same tick on every client), a player that left
-- (the lobby's list of a netplay session) or was dropped (the relay's drop mask), the session's end on this client.
-- Death lines ("Tobi was killed by the Tide", "Mara was killed by K of Xenon", "Vex was killed by Kessa", "Kessa died"):
-- when a player's ship dies, every client writes the same line at the same tick (M.death_frame, from the probe's death
-- frame: the gate's die:k / lost:k and X4's KillEvent for that ship, gate.pilot_death_cause). The cause and the line are
-- native_gate_chat_core.lua's K.death_cause / K.death_line; the names are X4's on this client (the killer's ship and its
-- owner, a player's chat name, the sector, the Tide's own text {30251,1}). Off with native_gate_chat = {deaths = false}.
--
-- Nothing here reaches the simulation: the frame and its widgets are UI only (no OpenMenu, so no UI-triggered MD event;
-- no cell has a uiTriggerID), and the lines travel as the presentation-only 'chat' input section.
-- Rows (NATIVE_GATE): CHAT_ARMED, CHAT/CHAT_EVENT (the section's), CHAT_LOCAL (a system line of this client only),
-- CHAT_INPUT (open/send/close), CHAT_SHOWN (the frame displayed), CHAT_FRAME_ERROR, CHAT_DEATH (a death's facts: the
-- tick the gate saw it, X4's kill method and killer, the cause's tick, the ship, where).
X4LAN_CHAT_SAVED=X4LAN_CHAT_SAVED or {}   -- ui.xml's savedvariable (storage userdata): the name chosen with /name, keys with /chatkey, the colour with /color
X4LAN_CHAT={SCRIPT_OPS={chat=true,chat_me=true,chat_name=true,chat_open=true,chat_type=true,chat_send=true,chat_close=true,
 chat_look=true,chat_key=true,chat_char=true,chat_vk=true,chat_notice=true,chat_way=true,chat_color=true,menu_state=true}}
local M=X4LAN_CHAT
M.LAYER=3                    -- X4's chat window layer (ego_chatwindow): over the menus (4..6), under context menus (2)
M.VIEW_TYPE='Chat'           -- a menu that opens clears the views of type 'Helper' only
M.MENU_NAME='X4LAN_ChatMenu'
M.LINES,M.LINES_OPEN=7,12    -- lines on the HUD; lines while the edit box is open
-- A line shows this long, then fades out over this long. In flight the lines are text elements of our own (own_lines
-- below); as a frame of X4's widget system they cost every step of their client 4 to 5 ms while up.
M.SHOW_S,M.FADE_S=8,2
-- System lines kept for the open box and the log (owner, 19 Dec: no banners; the HUD box does not come up for what is
-- neither urgent nor a player's doing): the input delay, a timed save, how to open the chat, a healed desync,
-- other players' problem reports.
M.QUIET={delay=true,save=true,hint=true,note=true}
M.BACKLOG=60                 -- lines kept for the open box
M.FONT,M.FONTSIZE='Zekton outlined',10
M.ROW_HEIGHT=18
-- The box's place: above X4's lower-left messageticker, as in 0.28 and 0.29.0. Fractions of viewWidth / viewHeight; the
-- left and the width bounded by scaled px, so 720p to 4K and 21:9 / 32:9 stay compact at the left, clear of the cockpit's
-- middle.
M.X,M.BOTTOM,M.WIDTH=0.012,0.71,0.26
M.MARGIN_X_MIN,M.MARGIN_X_MAX=16,28
M.MIN_WIDTH,M.MAX_WIDTH=300,500
M.PAD_X,M.PAD_Y=8,4
M.HUD_BG_ALPHA=0.78
M.DROP_FRAMES,M.LOBBY_FRAMES,M.PIPE_FRAMES=60,300,600
-- The players' colours ({name,r,g,b}): the palette of native_gate_ui_replay_core.lua (loaded before this file in a
-- session overlay), the same twelve here for a chat alone (a test asserts they are equal). The first eight are the
-- slots' own; which one a player has now (/color) is the section's S.colors, asked through M.color_code and M.color_of.
M.SLOT_COLORS=(type(X4LAN_UI_REPLAY_CORE)=='table' and X4LAN_UI_REPLAY_CORE.PLAYER_PALETTE) or {
 {name='lime',r=190,g=245,b=0},{name='violet',r=165,g=85,b=235},{name='rose',r=255,g=60,b=135},{name='mint',r=90,g=235,b=170},
 {name='lavender',r=195,g=170,b=255},{name='teal',r=0,g=160,b=120},{name='blue',r=95,g=100,b=255},{name='raspberry',r=200,g=40,b=110},
 {name='bronze',r=190,g=110,b=40},{name='steel',r=135,g=135,b=180},{name='sand',r=185,g=185,b=130},{name='orchid',r=235,g=110,b=215}}
M.KEY_SCAN=0x35              -- the scan code of '/' (X4's INPUT_KEYCODE_SLASH, unbound): the same physical key on any layout
M.VK_OEM_2,M.VK_CONTROL,M.VK_MENU=0xbf,0x11,0x12

local K
local function log(text) pcall(DebugError,'[X4LAN] NATIVE_GATE '..text) end
M.log=log
function M.now()
 if M.clock then return M.clock() end
 if type(GetCurRealTime)=='function' then return GetCurRealTime() end
 if type(getElapsedTime)=='function' then return getElapsedTime() end
 return 0
end
local function ffi_lib()
 if M.ffi==nil then
  local ok,f=pcall(require,'ffi')
  M.ffi=ok and f or false
  if M.ffi then
   for _,line in ipairs({'bool IsStartmenu(void);','bool IsHUDActive(void);','bool IsFullscreenCutsceneActive(void);',
     'float GetTextWidth(const char*const text, const char*const fontname, const float fontsize);',
     'void* GetForegroundWindow(void);','unsigned long GetWindowThreadProcessId(void* hwnd, unsigned long* pid);',
     'unsigned long GetCurrentProcessId(void);','short GetAsyncKeyState(int vk);','unsigned int MapVirtualKeyW(unsigned int code, unsigned int map);',
     'void SetEditBoxText(const int editboxid, const char* text);','short VkKeyScanW(unsigned short ch);',
     'typedef uint64_t UniverseID;','UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);',
     'bool IsComponentClass(UniverseID componentid, const char* classname);'}) do
    pcall(M.ffi.cdef,line)
   end
  end
 end
 return M.ffi or nil
end
local function C_call(name,...)
 local f=ffi_lib()
 if not f then return false end
 local args={...}
 return pcall(function() return f.C[name](unpack(args)) end)
end

-- The menu table X4's Helper draws the frame for: registered with Helper (rows, scripts) but kept out of Menus, so no
-- loop over the open menus counts it (the probe's ended page, the UI replay's menu checks).
local function menu()
 if M.menu then return M.menu end
 local m={name=M.MENU_NAME,frames={}}
 if type(Helper)=='table' and type(Helper.registerMenu)=='function' then Helper.registerMenu(m) end
 m.frames=m.frames or {}
 function m.viewCreated(layer,...)
  if layer==M.LAYER then M.tables={...} end
 end
 -- X4 closes the frame: Esc on the open box (its default interactions), or the view of another menu cleared it.
 function m.onCloseElement(why,layer)
  if layer~=nil and layer~=M.LAYER then return end
  M.gone()
  if M.input then M.close_input('closed') end
 end
 function m.cleanup() end
 M.menu=m
 return m
end

-- ---------------------------------------------------------------------------------------------------------------------
-- Lines

-- A line: {segments = {{text, color id or {r,g,b}}, ...}, color (the text's colour id), at (real seconds), kind}.
-- Player k's colour as its number in M.SLOT_COLORS, and as {name,r,g,b}; nil where the game has no colours to change
-- (native_gate_chat = {colors = false}, or no chat): then the readers draw a slot's own.
function M.color_code(k) return M.codes and M.codes[tonumber(k)] or nil end
function M.color_of(k) return M.SLOT_COLORS[M.color_code(k) or 0] end
-- A line keeps its player's own table here, not the colour of the moment: after /color the lines that stand change too.
M.slot_rgb={}
local function paint(k,c)
 local now=M.color_of(k) or M.SLOT_COLORS[k]
 c.name,c.r,c.g,c.b=now.name,now.r,now.g,now.b
 return c
end
local function slot_color(k)
 k=((tonumber(k) or 1)-1)%8+1
 if not M.slot_rgb[k] then M.slot_rgb[k]=paint(k,{}) end
 return M.slot_rgb[k]
end
function M.repaint()
 M.codes=M.section and M.section.colors()
 for k,c in pairs(M.slot_rgb) do paint(k,c) end
 M.changed=true
end
-- A name as it is drawn: with the player's number where X4 has no letters for it (native_gate_chat_core.lua S.shown).
function M.drawn(k,name)
 local S=M.section
 if S and S.shown then return S.shown(k,name) end
 return name or S and S.name_of(k) or K.default_name(k)
end
-- The host's line before everybody reloads because a friend joins (letin.py; the owner, 2 Jan 2027: not Resync, Hotjoin). Every
-- player's chat hears it at the same step, and that tells this PC what the reload behind it is for (M.join_said): the relay's
-- word for both is the same. Its launcher is told by the RESYNC_WORD row (joinwords.py), without the name.
M.JOIN_HEAD='Hotjoin: '
M.JOIN_LINE='^Hotjoin: (.+) joining, the game reloads for everybody'   -- 'Tom is', 'Tom and Ann are' (joinwords.line)
M.JOIN_SAID_S=600   -- the save may wait for it that long: player 1 in the suit, a call (letin.SUIT_S, PRESS_WAIT_S)
function M.is_join_line(e)
 if e.kind~='me' or type(e.text)~='string' or e.text:sub(1,#M.JOIN_HEAD)~=M.JOIN_HEAD then return false end
 local rs=X4LAN_RESYNC_UI
 local ok,s=pcall(function() return rs.state() end)
 return not (ok and type(s)=='table' and tonumber(s.slot) and tonumber(s.slot)~=tonumber(e.slot))   -- (the host's alone)
end
function M.join_line(e)
 local who=e.text:match(M.JOIN_LINE)
 if who or not e.text:find('the game waits until',1,true) then M.join_who,M.join_at=who,who and M.now() or nil end   -- (called off: nobody)
 log('JOIN_LINE slot='..tostring(e.slot)..' on='..tostring(who~=nil)..' tick='..tostring(e.tick))
end
function M.join_said()
 local at,now=M.join_at,M.now()
 return at and now>=at and now-at<M.JOIN_SAID_S and M.join_who or nil
end
local function line_of(e)
 local name={M.drawn(e.slot,e.name),slot_color(e.slot)}
 if e.kind=='say' then return {segments={name,{': '..e.text,'text_normal'}},color='text_normal'} end
 if M.is_join_line(e) then return {segments={{e.text,'text_warning'}},color='text_warning'} end   -- (the game's word, not the host's)
 if e.kind=='me' then return {segments={{'* ','text_normal'},name,{' '..e.text,'text_normal'}},color='text_normal'} end
 if e.kind=='name' and K and e.text==K.default_name(e.slot) then   -- a player's name told at the start (M.start)
  return {segments={{e.name,name[2]},{' is player '..tostring(e.slot)..'.','text_lowlight'}},color='text_lowlight'}
 end
 if e.kind=='name' then
  return {segments={{M.drawn(e.slot,e.text),slot_color(e.slot)},{' is now called ','text_lowlight'},name,{'.','text_lowlight'}},color='text_lowlight'}
 end
 if e.kind=='color' then
  local c=M.SLOT_COLORS[K.color_named(M.SLOT_COLORS,e.text) or 0]
  return {segments={name,{"'s colour is now ",'text_lowlight'},{tostring(e.text),c or 'text_lowlight'},{'.','text_lowlight'}},color='text_lowlight'}
 end
 if e.kind=='joined' then return {segments={name,{' joined the game.','text_lowlight'}},color='text_lowlight'} end
 if e.kind=='respawn' then return {segments={name,{' respawned.','text_lowlight'}},color='text_lowlight'} end
 if e.kind=='died' and e.death then
  local d,segments=e.death,{}
  for _,p in ipairs(K.death_line(d,name[1],d.by and M.section and M.drawn(d.by))) do
   local c=p[2]=='victim' and slot_color(e.slot) or p[2]=='player' and slot_color(d.by) or p[2]=='name' and 'text_normal' or 'text_lowlight'
   segments[#segments+1]={p[1],c}
  end
  return {segments=segments,color='text_lowlight',kind='died'}
 end
 return {segments={{tostring(e.text),'text_lowlight'}},color='text_lowlight'}
end
local function width_of(text)
 if M.measure then return M.measure(text) end
 local f=ffi_lib()
 local size=type(Helper)=='table' and Helper.scaleFont and Helper.scaleFont(M.FONT,M.FONTSIZE) or M.FONTSIZE
 if f then
  local ok,w=pcall(function() return f.C.GetTextWidth(text,M.FONT,size) end)
  if ok and type(w)=='number' then return w end
 end
 return 0.6*size*#text
end
-- The line's rows within the box's width: words kept whole where they fit, a word wider than a row cut; each row a list
-- of {text, colour} pieces. Continuation rows start with two spaces.
local function wrap(line,width)
 local rows,row,used={},{},0
 local function trim(r) if #r>0 then r[#r][1]=r[#r][1]:gsub(' +$','') end end
 local function flush() trim(row);rows[#rows+1]=row;row={{'  ','text_normal'}};used=width_of('  ') end
 local function put(piece,color)
  local w=width_of(piece)
  if used+w>width and used>width_of('  ')+1 and #row>0 then
   flush()
   piece=piece:gsub('^ +','')
   w=width_of(piece)
  end
  while w>width-used and #piece>1 do   -- a word wider than a row: cut at a character
   local cut=#piece
   while cut>1 and width_of(piece:sub(1,cut))>width-used do cut=cut-1 end
   while cut>1 and piece:byte(cut+1) and piece:byte(cut+1)>=0x80 and piece:byte(cut+1)<0xc0 do cut=cut-1 end
   row[#row+1]={piece:sub(1,cut),color};flush()
   piece=piece:sub(cut+1);w=width_of(piece)
  end
  row[#row+1]={piece,color};used=used+w
 end
 for _,s in ipairs(line.segments) do
  for word in tostring(s[1]):gmatch('%s*[^%s]+%s*') do put(word,s[2]) end
  if not tostring(s[1]):find('[^%s]') and s[1]~='' then put(s[1],s[2]) end
 end
 if #row>0 then trim(row);rows[#rows+1]=row end
 return rows
end
local function add(line)
 line.at=M.now()
 M.lines[#M.lines+1]=line
 while #M.lines>M.BACKLOG do table.remove(M.lines,1) end
 M.changed=true
end
-- Every applied line and tick event (the section's on_entry: inside the step's apply, so only tables here).
-- restored=true when replaying chat history on a hot-joiner (never re-trigger restart/respawn actions).
function M.on_entry(e,restored)
 if e.kind=='home' then return M.seat_home(e) end
 if not restored then
  if e.kind=='me' and type(e.text)=='string' and e.text:sub(1,#M.RESTART_ME)==M.RESTART_ME then M.restart_line(e) end
  if M.is_join_line(e) then M.join_line(e) end
  if e.kind=='respawn' and M.gate and type(M.gate.pilot_death_respawn)=='function' and type(e.tick)=='number' then
   local ok,res=pcall(M.gate.pilot_death_respawn,e.slot,e.tick+1)
   log('CHAT_RESPAWN tick='..tostring(e.tick)..' slot='..tostring(e.slot)..' ok='..tostring(ok)..' accepted='..tostring(res))
   if not (ok and res==1) then   -- refused in the step, the same on every client: nobody 'respawned'
    if e.slot==M.slot then M.notice('No other ship: you are out of your spacesuit already, or your new ship is on its way.') end
    return
   end
  end
 end
 add(line_of(e))
end
-- A system line of this client only (not in the history: it is not the same on every client). show_s: shown this long
-- (then FADE_S of fade) instead of SHOW_S (the timed save's notices: a widget frame costs while it shows).
-- logged: the row's words where the line on the screen names a player
function M.notice(text,color,kind,show_s,logged)
 if not M.started then return end
 log('CHAT_LOCAL kind='..(kind or 'notice')..' text='..K.pct(logged or text))
 add({segments={{text,color or 'text_lowlight'}},color=color or 'text_lowlight',kind=kind or 'notice',show_s=tonumber(show_s)})
end
-- The same with its own coloured pieces (segments); logged: the row's words.
function M.notice_of(segments,logged,kind)
 if not M.started then return end
 log('CHAT_LOCAL kind='..(kind or 'notice')..' text='..K.pct(logged))
 add({segments=segments,color='text_lowlight',kind=kind or 'notice'})
end
-- NO BANNERS (owner 19 Dec 2026 12:10): the mod shows nothing of its own on the screen; ONLY what a player must know at
-- once to keep playing (the session ending or not starting, a save the player asked for that failed) is ONE plain chat
-- line, at most one per kind per URGENT_GAP_S. The row (CHAT_URGENT) is written every time, shown or not. Out of sync
-- and the resync lines keep their own chat lines (the probe's mp_menu / resync paths). Returns true when shown.
M.URGENT_GAP_S=60
M.urgent_at={}
function M.urgent(kind,text,color,logged)
 kind=tostring(kind or 'urgent')
 local now=tonumber(M.now()) or 0
 local last=M.urgent_at[kind]
 local due=M.started==true and (last==nil or now-last>=M.URGENT_GAP_S)
 log('CHAT_URGENT kind='..kind..' shown='..(due and 1 or 0)..' text='..(K and K.pct(logged or text) or tostring(logged or text)))
 if not due then return false end
 M.urgent_at[kind]=now
 M.notice(text,color or 'text_warning',kind,nil,logged)
 return true
end
local function name_of(k) return M.section and M.section.name_of(k) or K.default_name(k) end
-- Sector loading on: player k's ship has been more than 1 km from where their own PC has it, or missing here, for
-- twenty seconds (players/slots/pilot_places/drift.rs says when: once until it is right again). A line of this PC only.
function M.ship_apart(k)
 return M.urgent('ship_apart_'..tostring(k),M.drawn(k).."'s ship is not where they see it. The host can press Resync.")
end

-- ---------------------------------------------------------------------------------------------------------------------
-- Sending

-- This client's line: kind 'say' or 'me', the text, an optional name (a test op's). Returns true or false and why.
function M.say(kind,text,name)
 if not M.started then return false,'not_started' end
 if M.ended then M.notice('The session has ended: nobody receives this.');return false,'ended' end
 if name and K.clean_name(name)~='' then M.name=K.clean_name(name) end
 local ok,why=M.section.say(kind,text,M.name)
 if not ok then
  if why=='rate' or why=='busy' then M.notice('Slow down: at most '..K.SEND_MAX..' lines in '..K.SEND_WINDOW_S..' seconds.') end
  return false,why
 end
 if why=='cut' then M.notice('Your line was cut to '..K.TEXT_CHARS..' characters.') end
 return true,why
end
-- /name: this client's name from now on, told to the others (and kept in this profile for the next session).
function M.set_name(name)
 name=K.clean_name(name)
 if name=='' then M.notice('A name needs letters or digits.');return false,'name' end
 if name==M.name then return true end
 local ok,why=M.section.say('name',nil,name)
 if not ok then return false,why end
 M.name=name
 X4LAN_CHAT_SAVED.name=name
 return true
end
-- /color (and /colour): the colour the others see this player in, on the HUD, the radar, the map, the name tag, in the chat
-- (native_gate_chat_core.lua K.colors_of has who gets which). '/color' lists the free ones, '/color blue' takes one,
-- '/color reset' gives this place's own back. The choice stays in this profile and is asked for again at the next start.
M.COLOR_WORDS={purple='violet',indigo='blue',pink='orchid',lilac='lavender',turquoise='teal',crimson='raspberry',berry='raspberry',
 orange='bronze',brown='bronze',copper='bronze',grey='steel',gray='steel',silver='steel',beige='sand',tan='sand',khaki='sand'}
M.COLOR_X4={red='enemies',green='your own ships',yellow='its markers',gold='its markers',white='its texts',cyan='neutral ships',
 azure='neutral ships',magenta='a faction',black='space'}
-- The colours nobody has, each word in its colour, behind the words `first`; the row has the same words without a name.
function M.color_list(first,logged)
 local _,used=M.section.colors()
 local segments,words={{first..'Free colours:','text_lowlight'}},{}
 for i,c in ipairs(M.SLOT_COLORS) do
  if not used[i] then segments[#segments+1]={' '..c.name,c};words[#words+1]=c.name end
 end
 local mine=M.color_of(M.slot)
 segments[#segments+1]={'. Yours: ','text_lowlight'}
 segments[#segments+1]={mine.name,slot_color(M.slot)}
 segments[#segments+1]={'. /color <name> takes one, /color reset gives your own back.','text_lowlight'}
 M.notice_of(segments,(logged or first)..'Free colours: '..table.concat(words,' ')..'. Yours: '..mine.name)
end
local function color_taken(c,by)
 local name=M.SLOT_COLORS[c].name
 M.color_list(M.drawn(by)..' has '..name..'. ','player '..by..' has '..name..'. ')
end
function M.color(word)
 if not M.color_code(M.slot) then M.notice('This game does not change colours.');return false,'color' end
 word=tostring(word or ''):lower()
 word=M.COLOR_WORDS[word] or word
 if word=='' then M.color_list('');return true,'color' end
 local c=word=='reset' and M.slot or K.color_named(M.SLOT_COLORS,word)
 if not c then
  local use=M.COLOR_X4[word]
  M.color_list(use and 'X4 itself uses '..word..' for '..use..'. ' or "There is no colour '"..word.."'. ")
  return false,'color'
 end
 return M.say('color',word)
end
-- The section's answer to an ask for a colour, on every client at the same tick (o.on_color); a: K.section's color_ask.
function M.on_color(k,a)
 M.repaint()
 X4LAN_CHAT_SAVED.color_now=M.color_of(M.slot).name   -- told again when this game goes on (M.start)
 if k~=M.slot then return end
 if a.ok then
  if a.mark=='' then
   X4LAN_CHAT_SAVED.color=a.name~='reset' and a.name or nil
   if a.now==a.was then M.notice('You have '..M.color_of(k).name..' already.') end
  end
 elseif a.why=='taken' and a.mark=='' then color_taken(a.c,a.by)
 elseif a.why=='taken' then
  local name,mine=M.SLOT_COLORS[a.c].name,M.color_of(k).name
  M.notice('Your colour '..name..' is '..M.drawn(a.by).."'s in this game. You have "..mine..'.',nil,'color',nil,
   'your colour '..name..' is player '..a.by.."'s, you have "..mine)
 end
end
-- What this client says of its player's colour at the start: in a round that goes on with a game this PC was in, the colour
-- its player had there; in another game the one its player chose, if any (K.colors_of: how the two are weighed).
function M.tell_color()
 M.repaint()
 if not M.codes then return end
 local saved=X4LAN_CHAT_SAVED
 local had=M.cfg.native_gate_chat_again==true and K.color_named(M.SLOT_COLORS,saved.color_now) and '+'..saved.color_now
 -- the settings page's word comes before an earlier /color of this profile (chatlook.py)
 local own=K.color_named(M.SLOT_COLORS,M.cfg.native_gate_chat_color) and M.cfg.native_gate_chat_color or saved.color
 local ask=had or K.color_named(M.SLOT_COLORS,own) and '?'..own or nil
 if not had then saved.color_now=M.color_of(M.slot).name end
 local told,why
 if ask then told,why=M.section.say('color',ask,M.name) end
 log('CHAT_COLOR_TOLD slot='..M.slot..' ask='..K.pct(ask or '-')..' ok='..tostring(told)..(why and ' why='..tostring(why) or ''))
end
-- /flight: this player's own ship drawn by X4's own flight or by the older prediction, in the running game (determinism/flight/own_solver.h).
-- '/flight new', '/flight old', or '/flight' for the other one. Nobody else's game changes.
function M.flight(which)
 local draw=M.gate and M.gate.own_solver_draw
 local ok,now=pcall(function() return draw and draw(-1) end)
 if not ok or type(now)~='number' then M.notice('This game has only one way to draw your ship.');return false,'flight' end
 which=tostring(which or ''):lower()
 local to=which=='new' and 1 or which=='old' and 0 or 1-now
 now=draw(to)
 M.notice(now==1 and 'Your ship: the new flight. /flight old for the other one.' or 'Your ship: the old flight. /flight new for the other one.')
 return true,'flight'
end
-- /ahead: the ships around this player drawn ahead as its own ship is (presentation/render/render_ahead.h): '/ahead on', '/ahead off', or
-- '/ahead' for the other one. Nobody else's game changes.
function M.ahead(which)
 local switch=M.gate and M.gate.render_ahead
 local ok,now=pcall(function() return switch and switch(-1) end)
 if not ok or type(now)~='number' then M.notice('This game cannot draw other ships ahead.');return false,'ahead' end
 which=tostring(which or ''):lower()
 now=switch(which=='on' and 1 or which=='off' and 0 or 1-now)
 M.notice(now==1 and 'Other ships: drawn ahead. /ahead off to stop.' or 'Other ships: drawn as simulated. /ahead on to draw them ahead.')
 return true,'ahead'
end
-- /resync: the host's Resync from the chat, as the session page's button (X4LAN_RESYNC_UI of the probe: host only); out
-- of sync, and in sync as well (10 Dec, the owner, stuck by a view bug in a game in sync, asked for /resync to work
-- in a game in sync too: a way out of a stuck game; no second word, the answer says what happens). A second /resync while
-- one is under way is ignored with a short text. '/resync earlier' takes the launcher's offer of the last earlier save
-- while X4 refuses the resync's save. Anyone else is told to ask the host; in a server's game the server is asked (below).
-- Nothing of it reaches the simulation but the host's save ask.
-- A resync under way: what happens now and how long it took so far, in the launcher's words when it gave some (its state's
-- resync.text, e.g. 'this X4 is leaving the game for its start menu (40 s so far)'), else the short answer.
function M.under_way(s)
 local text=type(s)=='table' and type(s.text)=='string' and s.text or ''
 local now='A resync is under way already.'
 if type(X4LAN_JOIN_SAYS)=='function' then now=X4LAN_JOIN_SAYS(now) end
 return text~='' and (now..' '..text) or now
end
-- A headless server hosts this game (the session's recipe names its slot, the same on every PC) and this is a player's PC.
function M.at_server()
 local server=M.cfg and tonumber(M.cfg.native_gate_server_slot)
 return server~=nil and server~=M.slot
end
-- Nobody sits at a server to ask: a player's /resync goes out as that line of the chat. The server's launcher reads it in its
-- own X4's log and does it, or not (src/lockstep/launcher/serverkeep.py hear, why_not: the limits these answers name). It
-- says nothing back, so what it would not do in a round's first steps is not sent. s: X4LAN_RESYNC_UI.state().
M.SERVER_FROM_STEP=600   -- serverkeep.py why_not: resynchold.HOLD_STEPS
function M.ask_server(s)
 if M.started and not M.ended and (M.section.applied or 0)<M.SERVER_FROM_STEP then
  M.notice('The game has only just begun: type /resync again in a minute.');return false,'resync'
 end
 local ok,why=M.say('say','/resync')
 if not ok then return false,why end
 M.notice(s.flagged and 'The server is asked to resync: the game is saved and restarted for everyone. '..
   'Not while a player is just joining: type it again then.'
  or 'The server is asked to resync. The game is in sync: then the server does it once in ten minutes at most, and not for a '..
   'player who came in less than two minutes ago.')
 return true,'resync'
end
function M.resync(rest)
 local rs=X4LAN_RESYNC_UI
 if type(rs)~='table' or type(rs.start)~='function' or type(rs.state)~='function' then
  M.notice('This game cannot be resynced.');return false,'resync'
 end
 local ok,s=pcall(rs.state)
 s=ok and type(s)=='table' and s or {}
 local earlier=tostring(rest or ''):lower():match('^%s*earlier')~=nil
 local fn=earlier and rs.offer or rs.start
 if earlier and not (s.running and type(s.offer)=='table') then
  M.notice('No earlier save is offered now.');return false,'resync'
 elseif not earlier and s.running then
  M.notice(M.under_way(s));return false,'resync'
 end
 local okc,done,why=pcall(fn or function() return false,'none' end)
 if not okc or not done then
  if okc and why=='host_only' and not earlier and M.at_server() then return M.ask_server(s)
  elseif okc and why=='host_only' then M.notice('Only the host can resync the game: ask the host to resync.')
  elseif okc and why=='running' then M.notice(M.under_way(s))
  elseif okc and why=='no_resync' then M.notice('This game cannot be resynced from inside it: stop it and continue its '..
   (s.flagged and 'desync save.' or 'last save.'))
  elseif okc and why=='no_save' then   -- saves are off in this game: the probe's resync notice said why and the way out
  else M.notice('The resync could not start ('..tostring(okc and why or done)..').') end
  return false,'resync'
 end
 M.notice(earlier and 'Resync from the last save: the game restarts for everyone from it.'
  or 'Resync: the game is saved and restarted for everyone.')
 return true,'resync'
end
-- /restart (10 Dec, the owner's ask: /restart takes a save at once, /restart -1 or -2 goes back
-- a save, no confirm step; host only, it acts on the first typing):
--   /restart     a running session: the game is saved now and everyone restarts from that save: the resync's own steps
--                (X4LAN_RESYNC_UI.start('restart'): the save asked of every client at one step, the launcher's RESYNC|restart);
--                out of sync the host's save is the one continued, as for /resync. A session that cannot save any more
--                (it ended: a stop, an error; or saves are off): the newest save there is (X4LAN_RESTART_UI.start, RESTART).
--   /restart -N  no save now: back N saves of this game, newest first (-1 the newest save there is, -2 the one before;
--                the launcher's list, rejoin.game_saves), RESTART|back=N. An N beyond the list changes nothing and names it.
-- Anything else changes nothing and gets the help line with the newest three saves. At the moment it acts the host's
-- chat says it to every player as one /me line ('<host> restarts the game for everyone from ...': the chat's own path,
-- every client at the same step); the probe's own notices of that restart are then left out (M.restart_said).
-- Anyone else is told to ask the host. Nothing of it reaches the simulation but the resync's save ask.
M.RESTART_ME='restarts the game for everyone from '
M.RESTART_SAID_S=60
-- A host's restart line seen (on_entry, every client): the probe's notices of the restart that follows are left out.
function M.restart_line(e)
 local rs=X4LAN_RESYNC_UI
 local ok,s=pcall(function() return rs.state() end)
 if ok and type(s)=='table' and tonumber(s.slot) and tonumber(s.slot)~=tonumber(e.slot) then return end
 M.restart_line_at=M.now()
 log('RESTART_LINE slot='..tostring(e.slot)..' tick='..tostring(e.tick))
end
function M.restart_said(within)
 local at,now=M.restart_line_at,M.now()
 return at~=nil and now>=at and now-at<(tonumber(within) or M.RESTART_SAID_S)
end
-- '19:42 (step 1998, 3 minutes ago)' of a save the launcher shared ({hhmm, at, tick}), else 'step 1998'
function M.save_when(e)
 if type(e)~='table' then return nil end
 local mp=X4LAN_RESTART_UI
 local ok,when=pcall(function() return mp.when(e) end)
 if ok and type(when)=='string' and when~='' then return when end
 return tonumber(e.tick) and ('step '..tostring(e.tick)) or nil
end
function M.saves_list(s)
 local saves=type(s.saves)=='table' and s.saves or {}
 local parts={}
 for i=1,math.min(3,#saves) do parts[#parts+1]='-'..i..': '..(M.save_when(saves[i]) or '?') end
 local count=tonumber(s.count) or #saves
 return #parts>0 and (table.concat(parts,'; ')..(count>3 and '; ...' or '')) or 'no save yet'
end
-- The line every player sees (the host's /me); without the chat's wire (busy, not started) this client's notice alone.
function M.restart_say(from)
 -- a game that changes in place (native_gate_inplace_left: gate DLL copies left, the probe's mp_menu.inplace_words): X4 stays open
 local inplace=(tonumber(cfg and cfg.native_gate_inplace_left) or 0)>=1
 local text=M.RESTART_ME..from..': '..(inplace and 'X4 stays open and loads the game again by itself' or 'X4 closes and comes back by itself')..'.'
 local ok=M.started and M.section and not M.ended and M.section.say('me',text,M.name)
 if ok then log('RESTART_SAID text='..K.pct(text)) else M.notice('You restart the game for everyone from '..from..'.','text_warning') end
end
local function restart_refused(why)
 if why=='host_only' then M.notice('Only the host can restart the game: ask the host.')
 elseif why=='running' then M.notice('A restart is under way already.')
 elseif why=='no_restart' or why=='no_resync' then M.notice('This game cannot be restarted from inside it: stop it and continue its last save.')
 else M.notice('The restart could not start ('..tostring(why)..').') end
 return false,'restart'
end
function M.restart(rest)
 local ru=X4LAN_RESTART_UI
 if type(ru)~='table' or type(ru.start)~='function' or type(ru.state)~='function' then
  M.notice('This game cannot be restarted from inside it.');return false,'restart'
 end
 local ok,s=pcall(ru.state)
 s=ok and type(s)=='table' and s or {}
 if not s.host then M.notice('Only the host can restart the game: ask the host.');return false,'restart' end
 if not s.kind then
  M.notice('This game cannot be restarted from inside it: no launcher of this game can continue a save (only the installed '..
   "app's games and x4ls play games with every player on one PC can). Stop it and continue its last save.")
  return false,'restart'
 end
 rest=tostring(rest or '')
 local back
 if rest:match('%S') then
  local digits=rest:match('^%s*%-(%d%d?%d?%d?)%s*$')
  back=digits and tonumber(digits) or nil
  if not back or back<1 then
   M.notice('/restart saves the game now and restarts everyone from it; /restart -N goes back N saves (-1 the newest save '..
    'there is). Saves: '..M.saves_list(s)..'. Nothing was restarted.')
   return false,'restart_arg'
  end
 end
 if s.running then M.notice('A restart is under way already.');return false,'restart' end
 if back then
  local count=tonumber(s.count) or (type(s.saves)=='table' and #s.saves) or 0
  if count<1 then M.notice('There is no save of this game to go back to yet. Nothing was restarted.');return false,'restart_beyond' end
  if back>count then
   M.notice('Only '..count..' save'..(count==1 and '' or 's')..' of this game: /restart '..(count==1 and '-1' or ('-1 .. -'..count))..
    ' ('..M.saves_list(s)..'). Nothing was restarted.')
   return false,'restart_beyond'
  end
  local okc,done,why=pcall(ru.start,back)
  if not okc or not done then return restart_refused(okc and why or done) end
  local e=type(s.saves)=='table' and s.saves[back] or nil
  M.restart_say('the save of '..(M.save_when(e) or ('save -'..back)))
  return true,'restart_back'
 end
 if s.ended then   -- nothing can be saved any more: the newest save there is (the launcher tells every client which)
  local okc,done,why=pcall(ru.start)
  if not okc or not done then return restart_refused(okc and why or done) end
  return true,'restart'
 end
 local rs=X4LAN_RESYNC_UI
 local okc,done,why,tick=pcall(function() return rs.start('restart') end)
 if okc and not done and why=='no_save' then   -- this session saves nothing: the newest save there is
  local okn,donen,whyn=pcall(ru.start)
  if not okn or not donen then return restart_refused(okn and whyn or donen) end
  M.restart_say('the save of '..(M.save_when(s.save) or 'the last save')..' (this game cannot be saved now)')
  return true,'restart'
 end
 if not okc or not done then return restart_refused(okc and why or done) end
 local okv,rv=pcall(function() return rs.state() end)
 local flagged=okv and type(rv)=='table' and rv.flagged
 M.restart_say('a save taken now (step '..tostring(tick or '?')..(flagged and "; the games differ, so the host's game is kept" or '')..')')
 -- the host alone (a chat line holds 200 characters): no way back; the save of now is -1 then, so the newest one there is by now is -2
 local older=type(s.saves)=='table' and M.save_when(s.saves[1])
 M.notice('The world stays as it is now.'..(older and ' To go back to the save of '..older..' instead: type /restart -2 once the game runs again.' or ''))
 return true,'restart_now'
end
-- /unstuck: this client's own controls back, presentation only (13 Dec: a player on foot whose FIRST_PERSON keys
-- never came back after a stand-up; players/on_foot/pilot_foot.h K1_FP_STALE). On the next frame, after Enter has closed
-- the box: this client's own menus are closed as Escape closes them (Helper.closeMenu; the Ship Interactions menu too,
-- not the HUD's top bar). An own pending conversation choice is ended by the stock cancel (CancelConversation, the
-- conversation family's own path). The gate reruns its walking refresh once with the count rebuilt from this client's
-- own slot (gate.pilot_unstuck). Nothing hashed and nothing replayed beyond what the closes and the cancel already
-- are. One chat line back.
-- Typed again within UNSTUCK_AGAIN_S (a player on foot in a booth, a hull or a stranger's ship whom no key helps): into the
-- own ship besides. That is the simulation's: the chat carries the ask (kind 'home'), every client does it at one step.
local UNSTUCK_AGAIN_S=30
function M.unstuck(rest)
 if rest~='' then M.notice('Type /unstuck on its own.');return false,'arguments' end
 if not (M.gate and M.gate.pilot_unstuck) then M.notice('Controls reset is unavailable.');return false,'unavailable' end
 M.unstuck_due=true
 local at=M.unstuck_at
 if at and (tonumber(M.now()) or 0)-at<=UNSTUCK_AGAIN_S and M.started and not M.ended and M.gate.pilot_seat_home then
  local ok,why=M.section.say('home',nil,M.name)
  if ok then M.unstuck_at=nil;M.unstuck_home=true
  elseif why=='rate' or why=='busy' then M.notice('Slow down: at most '..K.SEND_MAX..' lines in '..K.SEND_WINDOW_S..' seconds.') end
 end
 return true,'unstuck'
end
-- What came of it, for the player who asked (players/slots/lua/pilot_seat_home_lua.h). One who sat all along hears nothing.
local HOME_WORDS={
 suit='You are in your spacesuit: /respawn gives you a ship.',
 dead='You have no ship at the moment.',
 no_ship='You have no ship of your own to be put into.',
 taken='Another player is flying your ship.'}
function M.seat_home(e)
 local ok,taken,why=pcall(function() return M.gate.pilot_seat_home(e.slot) end)
 log('CHAT_HOME tick='..tostring(e.tick)..' slot='..tostring(e.slot)..' ok='..tostring(ok)..' taken='..tostring(taken)..' why='..tostring(why))
 if e.slot~=M.slot or why=='seated' then return end
 if ok and taken==1 then M.notice(e.slot==1 and "You were put aboard your ship: take the pilot's chair." or 'You were put back into your ship.')
 else M.notice(ok and HOME_WORDS[why] or 'You could not be put into your ship.') end
end
local UNSTUCK_KEEP={TopLevelMenu=true}
local STOP_SCENE=0xa5   -- X4's key for ending a full-screen scene (Escape while one runs)
-- What stands between this player and a menu, in one row (25 Dec, a player who could open none until the game was
-- started again): the menus X4 holds as open, its docked and top level menu, a conversation, and whose full-screen scene
-- runs. Read only.
function M.menu_state()
 local open={}
 for _,m in ipairs(type(Menus)=='table' and Menus or {}) do
  if type(m)=='table' and m.shown then
   open[#open+1]=tostring(m.name)..(m.minimized and ':small' or '')..(type(m.frames)=='table' and next(m.frames)==nil and ':empty' or '')
  end
 end
 local H=type(Helper)=='table' and Helper or {}
 local f=ffi_lib()
 local okt,talks=pcall(function() return f.C.IsConversationActive() end)   -- (X4's own menus have declared it)
 local okf,full=pcall(function() return f.C.IsFullscreenCutsceneActive() end)
 local g=M.gate or {}
 local oks,scene=pcall(function() return g.md_fullscreen_owner() end)
 local okc,cancel=pcall(function() return g.conversation_owner_status():match('cancel=[^ ]+') end)
 local okk,key=pcall(function() return g.pilot_inputs_status():match(' key=([^ ]+)') end)
 return 'open='..(#open>0 and table.concat(open,',') or '-')..' docked='..tostring(H.dockedMenu~=nil)..' top='..tostring(H.topLevelMenu~=nil)..
  ' talks='..tostring(okt and talks)..' full='..tostring(okf and full)..' scene='..tostring(oks and scene or '-')..' '..tostring(okc and cancel or 'cancel=-')
  ..' step='..tostring(M.section and M.section.applied)..' key='..tostring(okk and key or '-')
  ..' text='..(M.text_on and 1 or 0)..'@'..tostring(M.text_since or '-')..' front='..tostring(M.FRONT_KINDS[M.front_kind] or '-')
  ..' views='..X4LAN_VIEW_REST.changes..' waits='..X4LAN_VIEW_REST.waits
end
function M.unstuck_run()
 local closed={}
 local H=type(Helper)=='table' and Helper or nil
 log('MENU_STATE at=unstuck '..M.menu_state())
 for _,m in ipairs(type(Menus)=='table' and Menus or {}) do
  if type(m)=='table' and m.shown and not UNSTUCK_KEEP[m.name] and H and type(H.closeMenu)=='function' then
   if pcall(H.closeMenu,m,'close') then closed[#closed+1]=tostring(m.name)
   elseif type(H.clearMenu)=='function' then   -- its own close stops with an error: X4's table of it is emptied, so the next opens
    pcall(H.clearMenu,m)
    m.shown=nil
    closed[#closed+1]=tostring(m.name)
   end
  end
 end
 -- a full-screen scene on this screen ends as by Escape (the key rides the stock record: every PC at one step); another
 -- player's scene is not on this screen, and the key then does nothing (players' own keys: md_fullscreen)
 local okf,full=pcall(function() return ffi_lib().C.IsFullscreenCutsceneActive() end)
 local oks,scene=pcall(function() return tonumber(M.gate.md_fullscreen_owner()) or 0 end)
 local scened=false
 if okf and full==true and (not oks or scene==0 or scene==M.slot) and type(M.gate.pilot_stock_local)=='function' then
  local okk,done=pcall(M.gate.pilot_stock_local,'action',STOP_SCENE,0)
  scened=okk and done==1
 end
 if M.text_on then M.text_mode_off('unstuck') end
 local info=M.gate.pilot_unstuck()
 local ended=false
 if type(info)=='string' and info:match('choices=1') and type(CancelConversation)=='function' then ended=pcall(CancelConversation) end
 log('UNSTUCK frame='..M.frames..' closed='..(#closed>0 and table.concat(closed,',') or '-')..' conversation='..tostring(ended)..' '..tostring(info)..' scene='..tostring(scened))
 local parts={}
 if #closed>0 then parts[#parts+1]='closed '..table.concat(closed,', ') end
 if scened then parts[#parts+1]='ended the scene' end
 if ended then parts[#parts+1]='ended the conversation' end
 M.notice('Controls reset.'..(#parts>0 and (' ('..table.concat(parts,'; ')..')') or ''))
 local asked=M.unstuck_home
 M.unstuck_home=nil
 if not asked and M.started and not M.ended and M.gate.pilot_seat_home then
  M.unstuck_at=tonumber(M.now()) or 0
  if type(info)=='string' and info:match('walks=1') then
   M.notice('Still stuck? Type /unstuck once more and you are put into your ship.')
  end
 end
 return closed,ended,info
end
-- /report [what happened]: the page's Send report without a menu (25 Dec: a player whose menus did not open could send
-- none from inside the game). The request, the words and the code are the page's (X4LAN_REPORT_UI, the probe); the row
-- MENU_STATE goes first, so the report says what held the menus. The answer comes as one line (M.report_answer).
function M.report(rest)
 local ui=X4LAN_REPORT_UI
 if type(ui)~='table' or type(ui.send)~='function' then M.notice('A report cannot be sent from the chat here.');return false,'unavailable' end
 log('MENU_STATE at=report '..M.menu_state())
 if M.report_state=='sending' then
  M.notice('Another report is still being sent'..(M.report_far or '')..': type /report again when it has gone out.');return false,'busy'
 end
 local ok,done=pcall(ui.send,rest or '')
 if not ok or not done then M.notice('The report could not be asked for.');return false,'report' end
 M.report_asked={code=M.report_code,soon=M.frames+M.REPORT_SOON_FRAMES}
 M.notice('A problem report is being made and sent...')
 return true,'report'
end
-- The launcher's word on a report asked for here: once, when it is sent, kept, saved or failed. Its state is read every DROP_FRAMES
-- until then, for REPORT_SOON_FRAMES at most (a launcher that ended says nothing more).
M.REPORT_SOON_FRAMES=30000
function M.report_answer(state)
 local r=type(state.report)=='table' and state.report or nil
 local asked=M.report_asked
 M.report_state=r and r.state
 M.report_far=r and r.state=='sending' and r.size and ' ('..tostring(r.sent)..' of '..tostring(r.size)..' MB are out)' or nil
 if r and r.state~='sending' then M.report_code=r.code end
 if not asked or not r then return end
 if r.state=='sending' then asked.seen=true;return end
 if not asked.seen and r.code==asked.code then return end   -- the word on an earlier report still
 local ui=X4LAN_MP_UI
 local title,text
 if type(ui)=='table' and type(ui.report_words)=='function' then title,text=ui.report_words(r) end
 if not title then   -- without the page's words
  title=r.state=='sent' and 'Report '..tostring(r.code)..' sent.' or r.state=='failed' and 'No report was made.' or 'The report is kept on this PC.'
  text=r.why or ''
 end
 M.report_asked=nil
 M.notice(title..(r.state=='sent' and ' Tell the developers this code.' or ' '..tostring(text)))
end
-- Every frame: this client's own menu count to the gate (the chat box counts as one), its K1_FP_STALE rows to the log,
-- and a due /unstuck once the box is closed.
function M.poll_controls()
 local g=M.gate
 if not (g and g.pilot_foot_menus) then return end
 local rows=g.pilot_foot_menus(M.menus_shown()+(M.input and 1 or 0))
 if type(rows)=='string' then
  for row in (rows..' | '):gmatch('(.-) | ') do if row~='' then log(row) end end
 end
 if M.unstuck_due and not M.input then M.unstuck_due=nil;M.unstuck_run() end
end
-- /respawn (alias /suicide): deterministically respawn a player stranded in a spacesuit into a replacement
-- starter ship. Travels as chat wire kind 'respawn' so every client schedules slot k's respawn at tick+1
-- identically (pilot_death::suit_die_turn with no_stay=1, fast=1). Only allowed while in a spacesuit.
function M.respawn(rest)
 if rest~='' then M.notice('Type /respawn on its own.');return false,'arguments' end
 if not M.started then return false,'not_started' end
 if M.ended then M.notice('The session has ended: nobody receives this.');return false,'ended' end
 if not (M.gate and type(M.gate.pilot_death_respawn)=='function') then
  M.notice('Respawn is unavailable.');return false,'unavailable'
 end
 if M.cfg and M.cfg.native_gate_pilot_death and (tonumber(M.cfg.native_gate_pilot_respawn) or 0)<=0 then
  M.notice('Respawn is turned off in this session.');return false,'disabled'
 end
 if type(M.gate.pilot_death_in_suit)=='function' then
  local ok,suited=pcall(M.gate.pilot_death_in_suit,M.slot)
  if ok and suited~=1 then
   M.notice('You can only use /respawn while in a spacesuit.');return false,'not_in_suit'
  end
 end
 local ok,why=M.section.say('respawn',nil,M.name)
 if not ok then
  if why=='rate' or why=='busy' then M.notice('Slow down: at most '..K.SEND_MAX..' lines in '..K.SEND_WINDOW_S..' seconds.') end
  return false,why
 end
 return true,'respawn'
end
-- /nametags: toggle floating player nametags (3D world + MapMenu) on this client only (presentation only).
-- '/nametags', '/nametags on', '/nametags off', or '/nametags map' (the names in the map's lists and above the ship or
-- station under the mouse). Nobody else's game changes.
function M.nametags(which)
 local nt=X4LAN_NAMETAGS
 if type(nt)~='table' or type(nt.toggle)~='function' or not nt.started then
  M.notice('Player nametags are unavailable.')
  return false,'nametags'
 end
 local state,kind=nt.toggle(which,'chat')
 if kind=='invalid' then
  M.notice('Usage: /nametags [on|off|map]. map: the names in the map\'s lists and under the mouse.')
  return false,'nametags_arg'
 end
 if kind=='map' then
  M.notice('Player names in the map\'s lists and under the mouse: '..(state and 'on. /nametags map to hide them.' or 'off. /nametags map to show them.'))
 else
  M.notice(state and 'Player nametags: on. /nametags off to hide.' or 'Player nametags: off. /nametags on to show.')
 end
 return true,'nametags'
end
-- The '/' that opens the chat stands in its line (open_input), so /respawn typed straight into the game is the command. The
-- same key opens the chat for talk, too: behind that '/' a line that is no command, or has words a command does not take
-- ('/hello all', '/help me please'), goes out as talk without it. Each command: the words it takes (false: none).
M.COMMANDS={me='.',name='.',nick='.',color='^%a+$',colour='^%a+$',report='.',chatkey='.',chatkeys='.',flight='^[no][el][wd]$',ahead='^o[nf]f?$',
 nametags='^[om][nfa][fp]?$',nametag='^[om][nfa][fp]?$',resync='^earlier$',restart='^%-%d+$',unstuck=false,respawn=false,
 suicide=false,talk=false,transporter=false,help=false,['?']=false}
function M.is_command(command,rest)
 local words=M.COMMANDS[command]
 if (command=='testmission' or command=='tm') and X4LAN_TEST_MISSIONS then words='.' end
 return words~=nil and (rest=='' or words and rest:lower():match(words)~=nil)
end
-- Another key opens an empty line. One that is only a command's name still goes out as talk (a word is never run as a
-- command), and its player reads how the command is typed.
M.COMMAND_WORDS={respawn=true,resync=true,unstuck=true,restart=true,report=true,transporter=true,nametags=true,chatkey=true,color=true,
 colour=true,help=true}
function M.say_line(text)
 local word=text:lower()
 if word=='resync' and M.at_server() then return M.resync('') end   -- (a server hears this word without its / as well)
 local ok,why=M.say('say',text)
 if ok and M.COMMAND_WORDS[word] then
  M.notice('That went out as an ordinary line. The command is /'..word..', with the / typed in the chat.')
 end
 return ok,why
end
-- What the edit box sends: a line, or a command. slashed: the line began with the '/' that opened the chat; held down a
-- little long, that key types a second one.
function M.submit(text,slashed)
 text=K.clean(text)
 if text=='' then return false,'empty' end
 local command,rest=text:match(slashed and '^/+(%S*)%s*(.*)$' or '^/(%S*)%s*(.*)$')
 if not command then return M.say_line(text) end
 command=command:lower()
 if slashed and not M.is_command(command,rest) then
  text=K.clean((text:gsub('^/+','')))
  if text=='' then return false,'empty' end
  return M.say('say',text)
 end
 if command=='me' then return M.say('me',rest) end
 if command=='name' or command=='nick' then return M.set_name(rest) end
 if command=='color' or command=='colour' then return M.color(rest) end
 if command=='chatkey' or command=='chatkeys' then return M.chat_key_command(rest) end
 if command=='flight' then return M.flight(rest) end
 if command=='ahead' then return M.ahead(rest) end
 if command=='nametags' or command=='nametag' then return M.nametags(rest) end
 if command=='resync' then return M.resync(rest) end
 if command=='unstuck' then return M.unstuck(rest) end
 if command=='report' then return M.report(rest) end
 if command=='respawn' or command=='suicide' then return M.respawn(rest) end
 if command=='restart' then return M.restart(rest) end
 if command=='talk' or command=='transporter' then
  -- Consume locally, after Enter has closed the edit box. No player, room or destination from chat.
  if rest~='' then M.notice('Type /'..command..' on its own.');return false,'arguments' end
  if not M.station_command then M.notice('Station actions are unavailable.');return false,'unavailable' end
  return M.station_command(command)
 end
 -- a test session's test missions (tools/dev/native_gate_test_missions.lua; absent in a player's session)
 if (command=='testmission' or command=='tm') and X4LAN_TEST_MISSIONS and X4LAN_TEST_MISSIONS.chat then return X4LAN_TEST_MISSIONS.chat(rest,M) end
 if command=='help' or command=='?' or command=='' then
  M.notice('Chat: Enter sends, Esc closes. /me <action>, /name <name>, /color [name], /chatkey <key>, /nametags, /talk beside someone, /transporter on a pad, /respawn in a spacesuit, /unstuck when your keys or menus stop (twice: your ship), /report <what happened>, /resync ('..(M.at_server() and '' or 'host: ')..'save & restart), /restart (-1: earlier save).')
  return true,'help'
 end
 M.notice('Unknown command /'..command..'. Try /help.')
 return false,'command'
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The frame

local function color(id,alpha)
 local c=type(id)=='table' and id or type(Color)=='table' and Color[id] or nil   -- a slot's colour is its own {r,g,b}
 if type(c)~='table' then c={r=255,g=255,b=255,a=100} end
 return {r=c.r,g=c.g,b=c.b,a=(c.a or 100)*alpha,glow=c.glow}
end
local function color_text(id,alpha)
 local c=color(id,alpha)
 return string.format('\027#%02x%02x%02x%02x#',math.floor(c.a*255/100+0.5),c.r,c.g,c.b)
end
local function alpha_of(line,t)
 if M.input then return 1 end
 local age=t-(line.at or t)
 local show=line.show_s or M.SHOW_S
 if age<=show then return 1 end
 return math.max(0,1-(age-show)/M.FADE_S)
end
local HUD_MENUS={TopLevelMenu=true,DockedMenu=true}
-- This client's own menus shown, without the HUD bars (the K1 count's report, gate.pilot_foot_menus).
function M.menus_shown()
 local n=0
 for _,m in ipairs(type(Menus)=='table' and Menus or {}) do
  if type(m)=='table' and m.shown and not HUD_MENUS[m.name] then n=n+1 end
 end
 return n
end
local function a_menu_open()
 for _,m in ipairs(type(Menus)=='table' and Menus or {}) do
  if type(m)=='table' and m.shown and not HUD_MENUS[m.name] then return true end
 end
 return false
end
local function scale_x(v)
 return (type(Helper)=='table' and type(Helper.scaleX)=='function') and Helper.scaleX(v) or v
end
local function scale_y(v)
 return (type(Helper)=='table' and type(Helper.scaleY)=='function') and Helper.scaleY(v) or v
end
-- The box's geometry {x, bottom, width, pad_x, pad_y}, from the view's size alone. NOT from X4's ticker: its place is only
-- to be had from GetUIAnchorScreenPosition, which reads the anchor's object without a check. While a game loads (and
-- whenever that monitor is not there) there is none, and X4 closes; a pcall does not hold that. On 24 Dec the line 'Back in
-- sync' stood here while the continued game loaded in the same X4, and every player's X4 closed.
function M.layout()
 local vw=(type(Helper)=='table' and tonumber(Helper.viewWidth)) or 1920
 local vh=(type(Helper)=='table' and tonumber(Helper.viewHeight)) or 1080
 local x=math.floor(math.max(scale_x(M.MARGIN_X_MIN),math.min(vw*M.X,scale_x(M.MARGIN_X_MAX))))
 local bottom=math.floor(vh*M.BOTTOM)
 local avail=math.max(120,vw-2*x)
 local lo=math.min(avail,scale_x(M.MIN_WIDTH))
 local hi=math.min(avail,scale_x(M.MAX_WIDTH))
 local width=math.floor(math.max(lo,math.min(vw*M.WIDTH,hi)))
 local pad_x=math.max(4,math.floor(scale_x(M.PAD_X)))
 local pad_y=math.max(2,math.floor(scale_y(M.PAD_Y)))
 return {x=x,bottom=bottom,width=width,pad_x=pad_x,pad_y=pad_y}
end
local function text_width(l)
 l=l or M.layout()
 return math.max(80,l.width-2*l.pad_x-2*((Helper and Helper.standardTextOffsetx) or 5)-8)
end
-- A line the HUD box leaves out (M.QUIET): kept for the open box.
local function quiet(line) return not M.input and M.QUIET[line.kind or ''] end
-- The rows to show now: compact (exact active row count for the HUD box) or bottom-aligned in `count` slots (open box).
local function view_rows(t,count,compact,l)
 local rows={}
 local width=text_width(l)
 for i=#M.lines,1,-1 do
  local line=M.lines[i]
  local a=alpha_of(line,t)
  if a<=0 then break end   -- older lines are older still
  if not quiet(line) then
   if line.width~=width then line.rows=wrap(line,width);line.width=width end
   for j=#line.rows,1,-1 do
    table.insert(rows,1,{pieces=line.rows[j],alpha=a,color=line.color})
    if #rows>=count then break end
   end
  end
  if #rows>=count then break end
 end
 if compact then return rows,#rows end
 local out={}
 for i=1,count-#rows do out[i]=false end
 for _,r in ipairs(rows) do out[#out+1]=r end
 return out,#rows
end
function M.row_text(i)
 local r=M.rows and M.rows[i]
 if not r then return '' end
 local parts={}
 for _,p in ipairs(r.pieces) do parts[#parts+1]=color_text(p[2],r.alpha)..p[1] end
 return table.concat(parts)..'\027X'
end
function M.row_color(i)
 local r=M.rows and M.rows[i]
 return color(r and r.color or 'text_normal',r and r.alpha or 0)
end
local function any_visible(t)
 for i=#M.lines,1,-1 do
  local line=M.lines[i]
  if not quiet(line) then return alpha_of(line,t)>0 end   -- the newest line the HUD shows
 end
 return false
end
-- Our view entry, as X4's view helper keeps it: 'ours', another menu's on our layer ('other': we keep out of its way),
-- 'none', or 'unknown' (no view helper to ask).
local function layer_owner()
 if type(View)~='table' or type(View.menus)~='table' then return 'unknown' end
 for _,v in ipairs(View.menus) do
  if v.id=='Helper'..M.LAYER then return v.name==M.MENU_NAME and 'ours' or 'other' end
 end
 return 'none'
end
-- X4 keeps two sets of ready-made menu parts, the full one (21 tables) and a small one for its top bar alone, and gives a
-- closed frame's tables back to the set in use at that moment. A frame of ours that asked for the small set and stayed
-- behind while X4's map closed changed the set in that very picture: the map's tables went into the small one for as long
-- as X4 ran, and after four maps no menu was whole ('Already displaying 21 tables', 0.29.1 and 0.29.2). Three rules for
-- every frame of ours (this box, the name tags, the sync view), all three needed:
--   * none asks for the small set;
--   * one comes or goes only after REST pictures in which X4 opened, closed or drew again no menu of its own. One that is
--     up may be drawn again at any time, and X4's need of the place goes first (at_once);
--   * one of ours at a time: the next waits REST pictures again.
X4LAN_VIEW_REST=X4LAN_VIEW_REST or {REST=4,changes=0,waits=0,seen={},ours={[M.MENU_NAME]=true,X4LanNametags=true,X4LanSyncView=true}}
-- Every road by which a menu comes, goes or is drawn again counts; ours drawn again does not.
function X4LAN_VIEW_REST.watch()
 local all=X4LAN_VIEW_REST
 if type(View)~='table' or type(View.menus)~='table' or all.watched==View then return end
 all.watched=View
 for _,road in ipairs({'registerMenu','unregisterMenu','clearMenus','minimizeMenu','restoreMenu'}) do
  local stock=View[road]
  if type(stock)=='function' then
   View[road]=function(id,...)
    local again=false
    if road=='registerMenu' then
     for _,v in ipairs(View.menus) do again=again or v.id==id and all.ours[v.name] and v.name==select(5,...) end
    end
    if not again then all.changes=all.changes+1 end
    return stock(id,...)
   end
  end
 end
end
-- Each of the three says once a picture that it is at work; free: now one of its frames may come or go.
function X4LAN_VIEW_REST.picture(who)
 local all=X4LAN_VIEW_REST
 all.watch()
 local s=all.seen[who]
 if s and s.changes==all.changes then s.at=s.at+1 else all.seen[who]={changes=all.changes,at=0} end
end
function X4LAN_VIEW_REST.free(who)
 local all=X4LAN_VIEW_REST
 local s=all.seen[who]
 if all.REST==0 or not s or not all.watched or s.changes==all.changes and s.at>=all.REST then return true end
 all.waits=all.waits+1   -- one of ours waits (row MENU_STATE)
 return false
end
local function room()
 if type(View)~='table' or not View.currentFrames or not View.maxFrames then return true end
 return layer_owner()=='ours' or View.currentFrames+1<=View.maxFrames
end
local function chat_frame(m,open,l)
 if m.frames and m.frames[M.LAYER] then Helper.clearDataForRefresh(m,M.LAYER) end
 return Helper.createFrameHandle(m,{layer=M.LAYER,x=l.x,y=0,width=l.width,height=l.bottom,standardButtons={},
  startAnimation=false,blurBackground=false,playerControls=not open,useMiniWidgetSystem=false,keepHUDVisible=true,
  keepCrosshairVisible=not open,enableDefaultInteractions=open,closeOnUnhandledClick=false,viewHelperType=M.VIEW_TYPE})
end
-- The frame as high as its tables (X4 knows a table's height before it is shown), its bottom where the box sits.
local function put_up(frame,tables_height,l)
 local height=math.min(l.bottom,tables_height+(Helper.borderSize or 3)+l.pad_y)
 frame.properties.height=height
 frame.properties.y=math.max(0,l.bottom-height)
 -- frame:display() closes a minimized menu (Helper.closeMinimizedMenus): a chat line must not do that.
 local minimized=Helper.minimizedMenu
 Helper.minimizedMenu=nil
 local ok,why=pcall(frame.display,frame)
 Helper.minimizedMenu=minimized
 if not ok then error(why,0) end
end
local function build(mode,row_count,l)
 local m=menu()
 local open=mode=='input'
 local count=open and M.LINES_OPEN or math.max(1,math.min(M.LINES,row_count or M.LINES))
 l=l or M.layout()
 local width,pad_x,pad_y=l.width,l.pad_x,l.pad_y
 local frame=chat_frame(m,open,l)
 frame:setBackground('solid',{color=open and (Color and Color.chat_background or nil) or color('chat_background',M.HUD_BG_ALPHA)})
 local inner=width-2*pad_x
 local lines=frame:addTable(1,{tabOrder=0,x=pad_x,y=pad_y,width=inner,highlightMode='off',reserveScrollBar=false,borderEnabled=false})
 for i=1,count do
  local row=lines:addRow(false,{})
  row[1]:createText(function() return M.row_text(i) end,{font=M.FONT,fontsize=M.FONTSIZE,minRowHeight=M.ROW_HEIGHT,
   color=function() return M.row_color(i) end})
 end
 local box
 if open then
  box=frame:addTable(1,{tabOrder=1,x=pad_x,y=pad_y+lines:getVisibleHeight()+(Helper.borderSize or 3),width=inner,highlightMode='off',
   reserveScrollBar=false})
  local row=box:addRow(true,{fixed=true})
  row[1]:createEditBox({height=Helper.standardButtonHeight or 23,description='Chat',
   defaultText='Say something to the other players',maxChars=K.TEXT_CHARS,selectTextOnActivation=false}):setText(M.draft or '',{})
  row[1].handlers.onTextChanged=function(_,text) if type(text)=='string' then M.draft=text end end
  row[1].handlers.onEditBoxDeactivated=function(_,text,_,confirmed,by_click) M.deactivated(text,confirmed,by_click) end
  local hint=box:addRow(false,{})
  hint[1]:createText('Enter: send    Esc: close    /me, /name, /chatkey, /help',{font=M.FONT,fontsize=M.FONTSIZE-1,color=Color and Color.text_lowlight or nil})
 end
 local height=pad_y+lines:getVisibleHeight()
 if box then height=height+(Helper.borderSize or 3)+box:getVisibleHeight() end
 M.tables=nil
 put_up(frame,height,l)
 M.frame=frame
 M.shown_rows=count
 M.shown_bottom=l.bottom
 M.shown_width=width
 M.geometry={x=l.x,y=frame.properties.y,width=width,height=frame.properties.height,bottom=l.bottom}
 return count
end
function M.display(mode,row_count,l)
 if layer_owner()=='other' or not room() then return false end   -- another menu's frame on our layer, or a full view
 if layer_owner()=='none' and not X4LAN_VIEW_REST.free('chat') then return false end
 if (M.failures or 0)>=3 and (M.frames or 0)<(M.retry_at or 0) then return false end
 local ok,count=pcall(build,mode,row_count,l)
 if ok and layer_owner()=='none' then ok,count=false,'the view helper did not take the frame' end   -- Helper refused it (its row)
 if not ok then
  M.failures=(M.failures or 0)+1
  if M.failures>=3 then M.retry_at=(M.frames or 0)+600 end   -- a frame X4 refuses again and again: tried every 10 s
  log('CHAT_FRAME_ERROR mode='..mode..' '..tostring(count))
  M.gone()
  return false
 end
 M.failures=0
 M.shown,M.way=mode,'frame'
 if mode=='input' then M.activate=(M.frames or 0)+1 end   -- the box is activated in the next frame (as X4's chat window)
 M.said_shown(mode,count)
 return true
end
function M.gone()   -- nothing of ours is up
 M.shown,M.frame,M.tables,M.way,M.shown_rows,M.shown_bottom,M.shown_width=nil,nil,nil,nil,nil,nil,nil
end
function M.said_shown(mode,count)
 M.shows=(M.shows or 0)+1
 if M.shows<=20 or M.shows%100==0 then
  local g=M.geometry
  log('CHAT_SHOWN mode='..mode..' rows='..count..' lines='..#M.lines..' count='..M.shows..' way='..M.way..
   (g and string.format(' x=%d y=%d w=%d h=%d',g.x,g.y,g.width,g.height) or ''))
 end
end
-- False: not now (X4LAN_VIEW_REST), nothing is changed, the next picture asks again. at_once: X4 needs the place.
function M.hide(at_once)
 if not at_once and layer_owner()=='ours' and not X4LAN_VIEW_REST.free('chat') then return false end
 if M.way=='own' then M.own.hide() end
 if M.shown and M.menu and layer_owner()=='ours' then pcall(Helper.clearFrame,M.menu,M.LAYER) end
 M.gone()
 return true
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The HUD lines without a frame (own_lines, ON BY DEFAULT; native_gate_chat={own_lines=false}: always the frame)
--
-- X4's widget panel keeps two pools of ready-made elements: a small one (2 tables of 2 rows) while the view holds one
-- menu that asks for no more, as X4's top bar in flight, and the full one (170 rows of 13 cells and all the rest) for
-- anything else. X4 walks the whole pool that is on, in every step. A chat frame beside the top bar is a second menu, so
-- it turned the full pool on, whatever it held. Here the lines are cells cloned from the small pool's own cell, placed
-- where the frame's rows are, over one more cell that is the box's background, and written only when something changes.
-- While the full pool is on anyway (a menu, a help box, the edit box) the lines are the frame, as before, and on foot too:
-- no menu is in the view then, and X4 does not draw the panel at all (until 0.29.2 an empty frame of ours in the small pool
-- held it open, which cost X4's menus their tables: X4LAN_VIEW_REST). Any error or a panel that is not as expected: the
-- frame again for the rest of the session (row CHAT_OWN_LINES off).
M.own={cells={},wrote={},misses=0}
M.OWN_MISSES=120            -- frames the small pool may stay off while the view says it is on (a view that opens or closes)
M.NATIVE_WIDTH=880          -- X4's native width of a presentation: a text's box width is given in it
local function own_off(why)
 M.own.off=true
 log('CHAT_OWN_LINES off why='..K.pct(tostring(why)))
end
-- Which pool X4 has on for the menus that are not ours: 'small', 'full', or 'none' (no menu: the panel is off).
local function pool()
 if type(View)~='table' or type(View.menus)~='table' then return 'full' end
 local n,small=0,false
 for _,v in ipairs(View.menus) do
  if not (v.id=='Helper'..M.LAYER and v.name==M.MENU_NAME) then
   n=n+1
   small=type(v.properties)=='table' and v.properties.useMiniWidgetSystem==true
  end
 end
 return n==0 and 'none' or (n==1 and small) and 'small' or 'full'
end
-- The scene and the small pool's root; the cells, made at the first line.
local function own_scene()
 local own=M.own
 if own.root then return true end
 for name,f in pairs({getElement=getElement or 0,setAttribute=setAttribute or 0,goToSlide=goToSlide or 0,
  SetDiffuseColor=SetDiffuseColor or 0,getCurrentSlide=getCurrentSlide or 0,clone=clone or 0}) do
  if type(f)~='function' then own_off('no '..name);return false end
 end
 local ok,err=pcall(function()
  own.scene=assert(getElement('Scene'),'no scene')
  own.root=assert(getElement('Layer.ui_anchor.miniwidgetsystem',own.scene),'no small pool')
  local master=assert(getElement('table_cell',own.root),'no cell')
  for i=1,M.LINES do
   local cell=clone(master,'x4lan_chat'..i)
   own.cells[i]={cell=cell,text=assert(getElement('Text',cell),'no text')}
  end
  own.back=clone(master,'x4lan_chat_back')   -- the box: the cell's own background part, as high and wide as the frame
  own.middle=assert(getElement('middle',own.back),'no background')
  own.paint=assert(getElement('middle.material',own.back),'no background colour')
 end)
 if not ok then own.root=nil;own_off(err) end
 return ok
end
local function own_on()
 local _,name=getCurrentSlide(M.own.scene)
 return type(name)=='string' and name:find('miniwidgets',1,true)~=nil
end
-- Where the frame's box and rows are: the box's place (M.layout), its margins, the row height and the
-- border between two rows, as build() has them. A bottom that moves less than 4 px moves nothing.
local function own_place(rows,l)
 local own=M.own
 local w,h,scale=Helper.viewWidth or 1920,Helper.viewHeight or 1080,Helper.scaleY(1000)
 local key=table.concat({w,h,scale,l.x,l.width,l.pad_x,l.pad_y,rows},'/')
 if own.place==key and math.abs(l.bottom-own.bottom)<4 then return end
 own.place,own.bottom,own.wrote=key,l.bottom,{}
 local border=Helper.borderSize or 3
 local size=Helper.scaleFont and Helper.scaleFont(M.FONT,M.FONTSIZE) or M.FONTSIZE
 local _,high=C_call('GetTextHeight','X',M.FONT,size,0)
 local row=math.max(Helper.scaleY(M.ROW_HEIGHT),type(high)=='number' and high or 0)
 local inner=l.width-2*l.pad_x
 local height=math.min(l.bottom,l.pad_y+rows*row+(rows-1)*border+border+l.pad_y)
 local top=math.max(0,l.bottom-height)
 local indent=Helper.scaleX(Helper.standardTextOffsetx or 5)
 for i,c in ipairs(own.cells) do
  setAttribute(c.cell,'position.x',l.x+l.pad_x-w/2+inner/2)
  setAttribute(c.cell,'position.y',h/2-(top+l.pad_y+(i-1)*(row+border)+row/2))
  setAttribute(c.text,'position.x',indent-inner/2)
  setAttribute(c.text,'position.y',row/2)
  setAttribute(c.text,'horzalign',0)
  setAttribute(c.text,'wordwrap',false)
  setAttribute(c.text,'font',M.FONT)
  setAttribute(c.text,'size',size)
  setAttribute(c.text,'boxwidth',(inner-indent)/M.NATIVE_WIDTH)
 end
 setAttribute(own.back,'position.x',l.x-w/2+l.width/2)
 setAttribute(own.back,'position.y',h/2-(top+height/2))
 setAttribute(own.middle,'position.x',0)
 setAttribute(own.middle,'position.y',0)
 setAttribute(own.middle,'scale.x',l.width/100)   -- the part is 100 by 100, as X4's own tables scale it
 setAttribute(own.middle,'scale.y',height/100)
 local c=color('chat_background',M.HUD_BG_ALPHA)
 SetDiffuseColor(own.paint,c.r,c.g,c.b)
 setAttribute(own.paint,'opacity',c.a)
 M.geometry={x=l.x,y=top,width=l.width,height=height,bottom=l.bottom}
end
-- The box behind the lines, on before it is sized and coloured, as X4 does with its cells; off: also unseen when the
-- panel is off, where X4 leaves a slide change out.
local function own_back(show,pool_off)
 local own=M.own
 if show then
  if own.boxed and not own.again then return end
  own.boxed,own.place=true,nil
  goToSlide(own.back,'background')
 elseif own.boxed then
  own.boxed=nil
  setAttribute(own.paint,'opacity',0)
  if not pool_off then goToSlide(own.back,'inactive') end
 end
end
-- The rows into the cells: only a row that is not as it was written last.
local function own_write(pool_off)
 local own=M.own
 for i,c in ipairs(own.cells) do
  local text,changed=M.shown and M.row_text(i) or '',false
  local color=M.row_color(i)
  local sig=text..'@'..tostring(color.r)..','..tostring(color.g)..','..tostring(color.b)..','..tostring(color.a)
  if own.wrote[i]~=sig then
   own.wrote[i]=sig
   setAttribute(c.text,'textstring',text)
   if text~='' then
    setAttribute(c.text,'textcolor.r',color.r)
    setAttribute(c.text,'textcolor.g',color.g)
    setAttribute(c.text,'textcolor.b',color.b)
    setAttribute(c.text,'opacity',color.a)
    setAttribute(c.text,'glowfactor',color.glow or type(Color)=='table' and Color.text_normal and Color.text_normal.glow or 0)
   end
   changed=true
  end
  -- X4 leaves a slide change out while the pool is off: asked again when it comes on
  if not pool_off and (changed or own.again) then goToSlide(c.cell,text~='' and 'text' or 'inactive') end
 end
 own.again=nil
end
-- 'own' while the lines can stand without a frame, else 'frame'.
function M.own.way()
 local own=M.own
 if own.no or own.off then return 'frame' end
 if pool()~='small' or type(Helper)~='table' or not own_scene() then return 'frame' end
 return 'own'
end
-- One frame with lines up: true, or false when the frame has to take over.
function M.own.draw(rows,l)
 local own=M.own
 local ok,err=pcall(function()
  local on=own_on()
  own.misses=on and 0 or own.misses+1
  if on and not own.was_on then own.again=true end
  own.was_on=on
  if on then own_back(true);own_place(rows,l);own_write() end   -- X4 leaves out (and logs) a slide asked for while the pool is off
 end)
 if ok and own.misses>M.OWN_MISSES then ok,err=false,'the small pool stays off' end
 if not ok then own_off(err) end
 return ok
end
function M.own.hide()
 local own=M.own
 if not own.root then return end
 local shown=M.shown
 M.shown=nil
 local ok,err=pcall(function() local off=not own_on();own_back(false,off);own_write(off) end)
 own.was_on,own.misses=nil,0
 M.shown=shown
 if not ok then own_off(err) end
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The edit box

-- slash: by the key that types '/' on this keyboard. Its '/' stands in the empty line, the caret behind it (X4 puts the
-- caret at the end of the text a box opens with); a line a click left unfinished comes back as it was.
function M.open_input(by,slash)
 if not M.started or M.input then return false end
 M.input=true
 M.opened_by=by
 if (M.draft or '')=='' or M.draft=='/' then M.draft,M.slashed=slash and '/' or '',slash and true or nil end
 log('CHAT_INPUT open by='..tostring(by)..(slash and ' slash=1' or ''))
 M.changed=true
 return true
end
function M.close_input(why)
 if not M.input then return end
 M.input=false
 log('CHAT_INPUT close by='..tostring(why))
 if why~='click' then M.draft,M.slashed='',nil end
 M.changed=true
end
-- X4 ends the box: Enter (confirmed), Esc (not confirmed), a click elsewhere (confirmed by the click).
function M.deactivated(text,confirmed,by_click)
 if type(text)=='string' then M.draft=text end
 if confirmed and not by_click then
  local typed=M.draft or ''
  M.draft=''
  if K.clean(typed)~='' then
   local ok,why=M.submit(typed,M.slashed)
   log('CHAT_INPUT send chars='..#K.codepoints(K.clean(typed))..' ok='..tostring(ok)..(why and ' why='..tostring(why) or ''))
  end
  M.close_input('enter')
 elseif confirmed then
  M.close_input('click')
 else
  M.close_input('esc')
 end
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The chat key

-- The keyboard: the gate's gate.ui_key / gate.ui_key_map (presentation/ui/replay/ui_keys.h: X4's UI Lua reaches only X4.exe's exports
-- through ffi.C, never user32), else user32 through ffi.C where a Lua has it (tests), else none (no chat key: the box
-- opens by the test ops only, said once in the log).
local function key_map(code,map)
 local g=M.gate
 if g and type(g.ui_key_map)=='function' then
  local ok,v=pcall(g.ui_key_map,code,map)
  if ok and type(v)=='number' then return v end
 end
 local ok,v=C_call('MapVirtualKeyW',code,map)
 if ok and type(v)=='number' then return v end
 return nil
end
-- The chat keys (13 Dec, the owner: "some people already have / bound for in game controls and can't use chat"): two by
-- default, '/' and the key X4 calls INPUT_KEYCODE_BACKSLASH (scan 0x2b, above or left of Enter: US '\', UK and German '#',
-- French '*', Nordic "'", never a dead key). X4 9.00's default input maps (every profile, pads and sticks included) bind
-- every F key, Insert/Home/End/Page keys, the grave key and the whole numpad, and none of the punctuation keys below.
-- A key by name is X4's own keycode name (lower case, without INPUT_KEYCODE_): a scan code (the same physical key on any
-- layout, as X4's input map names it) or a fixed virtual key. The launcher (src/lockstep/launcher/chatkeys.py) gives
-- native_gate_chat.keys: the player's choice (--chat-key, the page's Chat key, /chatkey) or the default, with any key the
-- player's own X4 controls bind swapped for the next free one of M.KEY_ORDER, and native_gate_chat.switched to say so.
M.KEY_NAMES={slash={scan=0x35},backslash={scan=0x2b},rbracket={scan=0x1b},lbracket={scan=0x1a},semicolon={scan=0x27},
 apostrophe={scan=0x28},equals={scan=0x0d},minus={scan=0x0c},grave={scan=0x29},oem_102={scan=0x56},comma={scan=0x33},
 period={scan=0x34},insert={vk=0x2d},home={vk=0x24},['end']={vk=0x23},prior={vk=0x21},next={vk=0x22},pause={vk=0x13},
 scroll={vk=0x91}}
for n=1,12 do M.KEY_NAMES['f'..n]={vk=0x6f+n} end
for n=0,9 do M.KEY_NAMES['numpad'..n]={vk=0x60+n} end
-- The characters of the two names (18 Dec, the owner: "people can't open the chat with / or \"): 'slash' and
-- 'backslash' are the keys that TYPE '/' and '\' on this player's layout, with the Shift or AltGr they need there
-- (German '/' = Shift+7, '\' = AltGr+ß; French '/' = Shift+':', '\' = AltGr+8; UK '\' left of Z), asked of the gate
-- (gate.ui_char_key: VkKeyScanW); a gate without that export: the US key by its scan code, as before.
M.KEY_CHARS={slash=0x2f,backslash=0x5c}
-- F11 as well: one key at the same place on every keyboard, bound in X4 9.00's default maps to a debug action only
-- (INPUT_ACTION_DEBUG_F11, nothing in a released game; F9 is Quickload in some maps, F10 is Windows' menu key, F12
-- Steam's screenshot key, Pause and Scroll Lock X4's pause and VR reset).
M.DEFAULT_KEYS={'slash','backslash','f11'}
M.KEY_ORDER={'slash','backslash','rbracket','lbracket','semicolon','apostrophe','equals','minus'}   -- the switch's order
-- Virtual keys of the scan codes on a US layout (no keyboard map: tests, a Lua without the gate's export)
M.US_VK={[0x35]=0xbf,[0x2b]=0xdc,[0x1b]=0xdd,[0x1a]=0xdb,[0x27]=0xba,[0x28]=0xde,[0x0d]=0xbb,[0x0c]=0xbd,[0x29]=0xc0,
 [0x56]=0xe2,[0x33]=0xbc,[0x34]=0xbe}
-- The code point of a text of one character (UTF-8), else nil.
local function one_char(text)
 local b1,b2,b3=text:byte(1,3)
 if #text==1 then return b1 end
 if #text==2 and b1>=0xc2 and b1<0xe0 then return (b1-0xc0)*64+(b2-0x80) end
 if #text==3 and b1>=0xe0 and b1<0xf0 then return (b1-0xe0)*4096+(b2-0x80)*64+(b3-0x80) end
 return nil
end
local function utf8_char(c)
 if c<0x80 then return string.char(c) end
 if c<0x800 then return string.char(0xc0+math.floor(c/64),0x80+c%64) end
 return string.char(0xe0+math.floor(c/4096),0x80+math.floor(c/64)%64,0x80+c%64)
end
-- A key that types a character with Shift or AltGr is kept as vk + 256 * the modifiers it needs (VkKeyScanW's bits: 1
-- Shift, 2 Ctrl, 4 Alt; AltGr is Ctrl+Alt), a plain key as its virtual key; M.KEY_CHAR names a character's key by it.
M.KEY_CHAR={}
-- The key of this layout that types code point cp (gate.ui_char_key, on X4's UI thread: the window's layout), nil
-- without the export, a key or with Ctrl or Alt alone (shortcuts, never text).
function M.char_key(cp)
 local g=M.gate
 if type(g)~='table' or type(g.ui_char_key)~='function' then return nil end
 local ok,v=pcall(g.ui_char_key,cp)
 if not ok or type(v)~='number' or v<0 or v%1~=0 then return nil end
 local vk,mods=v%256,math.floor(v/256)%8
 if vk==0 or vk==255 or mods==2 or mods==4 or mods==3 or mods==5 then return nil end
 local key=vk+256*mods
 M.KEY_CHAR[key]=utf8_char(cp)
 return key
end
-- Whether a press of key (M.key_code's number) counts with the modifiers held now (mods: 1 Shift + 2 Ctrl + 4 Alt): a
-- plain key without Ctrl and Alt (Shift either way, as before); a key of a character exactly with what that needs
-- (German '/': Shift and nothing else; '\': Ctrl+Alt, as AltGr holds them, without Shift).
function M.key_match(key,mods)
 local need=math.floor(key/256)
 if need==0 then return mods<2 end
 return mods==need
end
-- One key's virtual key: a virtual key code, one character (the key that types it here), or a name of M.KEY_NAMES (or
-- X4's INPUT_KEYCODE_<NAME>); nil for anything else. No spec: '/'. A key that needs Shift or AltGr: see M.KEY_CHAR.
function M.key_code(spec)
 if spec==nil then spec='slash' end
 if type(spec)=='number' and spec>=1 and spec<=254 and spec%1==0 then return spec end
 if type(spec)~='string' then return nil end
 local cp=one_char(spec)
 if cp then
  local typed=M.char_key(cp)   -- this layout's own key for it, Shift or AltGr included
  if typed then return typed end
  for _,s in pairs(M.KEY_NAMES) do   -- the key of this layout that types it (the gate's map; X4's UI Lua has no user32)
   if s.scan then
    local v=key_map(s.scan,1)
    local c=v and v>0 and key_map(v,2)
    if c and c>=2^31 then c=c-2^31 end
    if c==cp then return v end
   end
  end
  local ok,vk=C_call('VkKeyScanW',cp)
  if ok and type(vk)=='number' and vk>=0 and vk%256~=255 then return vk%256 end
  if #spec>1 then return nil end
  for name,s in pairs(M.KEY_NAMES) do   -- the US label of a punctuation key
   if s.scan and M.US_VK[s.scan] and M.US_CHAR[M.US_VK[s.scan]]==spec then return M.key_code(name) end
  end
  if spec:match('%w') then return spec:upper():byte() end
  return nil
 end
 local name=spec:lower():gsub('^input_keycode_','')
 local s=M.KEY_NAMES[name]
 if not s then return nil end
 if s.vk then return s.vk end
 local typed=M.KEY_CHARS[name] and M.char_key(M.KEY_CHARS[name])   -- 'slash': the key that types '/' here
 if typed then return typed end
 local vk=key_map(s.scan,1)   -- MAPVK_VSC_TO_VK
 if vk and vk>0 then return vk end
 return M.US_VK[s.scan]
end
M.US_CHAR={[0xbf]='/',[0xdc]='\\',[0xdd]=']',[0xdb]='[',[0xba]=';',[0xde]="'",[0xbb]='=',[0xbd]='-',[0xc0]='`',[0xbc]=',',
 [0xbe]='.'}
-- The chat keys: native_gate_chat.keys (a list, or one key), else native_gate_chat.key (one key: the older setting), else
-- M.DEFAULT_KEYS; unknown and repeated keys left out; at least '/'.
function M.key_codes(spec)
 local want=spec.keys
 if want==nil and spec.key~=nil then want={spec.key} end
 if want==nil then want=M.DEFAULT_KEYS end
 if type(want)~='table' then want={want} end
 local out,seen={},{}
 for _,k in ipairs(want) do
  local vk=M.key_code(k)
  if vk and not seen[vk] then seen[vk]=true;out[#out+1]=vk end
 end
 if #out==0 then out[1]=M.key_code('slash') end
 return out
end
local VK_NAMES={[0x2d]='Insert',[0x24]='Home',[0x23]='End',[0x21]='Page Up',[0x22]='Page Down',[0x13]='Pause',
 [0x91]='Scroll Lock'}
-- The key's label on this keyboard layout ('/', '#', 'ö', 'F7'), 'the chat key' when there is none.
function M.key_name(vk)
 if type(vk)~='number' then return 'the chat key' end
 if M.KEY_CHAR[vk] then return M.KEY_CHAR[vk] end   -- the key of a character (M.char_key): that character
 if vk>255 then return M.key_name(vk%256) end
 if vk>=0x70 and vk<=0x7b then return 'F'..(vk-0x6f) end
 if vk>=0x60 and vk<=0x69 then return 'Numpad '..(vk-0x60) end
 if VK_NAMES[vk] then return VK_NAMES[vk] end
 local c=key_map(vk,2)   -- MAPVK_VK_TO_CHAR (a dead key has its top bit set)
 if c and c>=2^31 then c=c-2^31 end
 if c and c>32 and c~=127 and c<0xd800 then return utf8_char(c) end
 if c==nil and M.US_CHAR[vk] then return M.US_CHAR[vk] end   -- no keyboard map to ask: the US label
 return 'the chat key'
end
function M.set_keys(keys)
 M.chat_keys=keys
 M.key=keys[1]
 M.keys_down={}
end
function M.keys_hex()
 local t={}
 for _,vk in ipairs(M.chat_keys or {M.key}) do t[#t+1]=string.format(vk>255 and '0x%04x' or '0x%02x',vk) end
 return table.concat(t,',')
end
-- The answer key never equals a chat key (the chat key opens the box).
function M.fix_answer_key()
 for _,vk in ipairs(M.chat_keys or {}) do if M.answer_key==vk then M.answer_key=nil end end
end
-- X4's action id as words: INPUT_ACTION_TOGGLE_MAP -> 'toggle map'
function M.action_words(id)
 local w=tostring(id or ''):gsub('^INPUT_[A-Z]+_',''):gsub('_',' '):lower()
 return w~='' and w or 'a game action'
end
-- The start notice when the launcher changed this player's chat key (native_gate_chat.switched: a list of {key=<name of
-- the key the player's own controls bind>, action=<X4's action id>}): one line, nil when nothing changed.
function M.switch_notice(switched)
 if type(switched)~='table' or #switched==0 then return nil end
 local parts={}
 for _,s in ipairs(switched) do
  if type(s)=='table' then
   parts[#parts+1]=M.key_name(M.key_code(s.key))..' for '..M.action_words(s.action)
  end
 end
 if #parts==0 then return nil end
 return 'Your controls use '..table.concat(parts,' and ')..': the chat opens with '..M.keys_text()..' for you.'
end
-- A key as /chatkey keeps it: X4's name of the key that types it here ('#' on a German keyboard: backslash), so that the
-- launcher can check it against the player's own controls (chatkeys.py); else as typed.
function M.key_spec(typed,vk)
 local name=tostring(typed):lower():gsub('^input_keycode_','')
 if M.KEY_NAMES[name] then return name end
 for _,n in ipairs(M.KEY_ORDER) do if M.key_code(n)==vk then return n end end
 for n in pairs(M.KEY_NAMES) do if M.key_code(n)==vk then return n end end
 return typed
end
-- /chatkey: show the chat keys, or set them ('/chatkey \', '/chatkey ] F7', '/chatkey default'), kept in this profile.
function M.chat_key_command(rest)
 rest=tostring(rest or ''):gsub('^%s+',''):gsub('%s+$','')
 if rest=='' then
  M.notice('The chat opens with '..M.keys_text()..'. /chatkey <key> [<key>] to change it, /chatkey default for /, \\ and F11.')
  return true,'chatkey'
 end
 if rest:lower()=='default' then
  X4LAN_CHAT_SAVED.keys=nil
  M.set_keys(M.key_codes({keys=M.DEFAULT_KEYS}))
 else
  local list,keys,seen={},{},{}
  for k in rest:gmatch('%S+') do
   local vk=M.key_code(k)
   if not vk then M.notice('Not a key the chat can use: '..k..'. Try one character, F1 to F12 or a name such as backslash.');return false,'chatkey' end
   if vk==M.VK_CONTROL or vk==M.VK_MENU or vk==0x0d or vk==0x1b then M.notice('That key is taken by the chat box itself.');return false,'chatkey' end
   if not seen[vk] then seen[vk]=true;keys[#keys+1]=vk;list[#list+1]=M.key_spec(k,vk) end
  end
  X4LAN_CHAT_SAVED.keys=table.concat(list,' ')
  M.set_keys(keys)
 end
 M.answer_key=M.cfg_answer_key
 M.fix_answer_key()
 M.notice('The chat opens with '..M.keys_text()..' from now on.')
 return true,'chatkey'
end
-- 'X', 'X or Y', 'X, Y or Z'
function M.keys_text(keys)
 local names={}
 for _,vk in ipairs(keys or M.chat_keys or {M.key}) do names[#names+1]=M.key_name(vk) end
 if #names<=1 then return names[1] or 'the chat key' end
 return table.concat(names,', ',1,#names-1)..' or '..names[#names]
end
local function focused()
 local f=ffi_lib()
 if not f then return false end
 local ok,mine=pcall(function()
  local window=f.C.GetForegroundWindow()
  if window==nil then return false end
  M.pid=M.pid or f.new('unsigned long[1]')
  f.C.GetWindowThreadProcessId(window,M.pid)
  return M.pid[0]==f.C.GetCurrentProcessId()
 end)
 return ok and mine==true
end
local function key_state(vk)
 if M.keys then return M.keys(vk) end
 if M.key_api=='gate' then
  local ok,s=pcall(M.gate.ui_key,vk)
  return ok and type(s)=='number' and s or 0
 end
 if M.key_api=='ffi' then
  local ok,s=C_call('GetAsyncKeyState',vk)
  if ok and type(s)=='number' then return s end
 end
 return 0
end
-- Which way the keyboard is read (row CHAT_KEY_API once): the gate's export, user32 through ffi.C, or none.
local function key_api()
 if M.gate and type(M.gate.ui_key)=='function' and pcall(M.gate.ui_key,M.VK_CONTROL) then return 'gate' end
 local ok,s=C_call('GetAsyncKeyState',M.VK_CONTROL)
 if ok and type(s)=='number' then return 'ffi' end
 return 'none'
end
-- An X4 edit box of another menu is active (the map's search, a ship's name, the Multiplayer page's code box): the key
-- types there and opens nothing. Helper's edit box scripts tell, wrapped once; with no menu open no box can be active.
local function watch_edit_boxes()
 if M.watching or type(Helper)~='table' or type(Helper.setEditBoxScript)~='function' then return end
 M.watching=true
 local stock=Helper.setEditBoxScript
 Helper.setEditBoxScript=function(m,id,tableobj,row,col,script,textchanged,activated,cursor)
  if m~=M.menu and type(m)=='table' then
   local s,a=script or m.editboxUpdateText,activated or m.editBoxActivated
   script=function(...) M.typing_elsewhere=nil;if s then return s(...) end end
   activated=function(...) M.typing_elsewhere=true;if a then return a(...) end end
  end
  return stock(m,id,tableobj,row,col,script,textchanged,activated,cursor)
 end
end
-- X4's view holds at most View.maxFrames (5) frames. A menu that needs them all (a 4-frame menu beside the hint box) must
-- not fail because of the chat: its registration hides our frame first (it comes back once there is room).
local function watch_view()
 if M.view_watched or type(View)~='table' or type(View.registerMenu)~='function' then return end
 M.view_watched=true
 local stock=View.registerMenu
 View.registerMenu=function(id,kind,callback,clear,descriptors,name,properties)
  if id~='Helper'..M.LAYER and M.shown and View.currentFrames and View.maxFrames and layer_owner()=='ours' then
   local n,replaced=0,0
   for _ in pairs(descriptors or {}) do n=n+1 end
   for _,v in ipairs(View.menus or {}) do if v.id==id then replaced=v.numframes or 0 end end
   if n+View.currentFrames-replaced>View.maxFrames then
    log('CHAT_YIELD view='..tostring(id)..' frames='..n)
    M.hide(true)
   end
  end
  return stock(id,kind,callback,clear,descriptors,name,properties)
 end
end
-- Every frame: the key's press (down now and not at the last frame, or tapped between two frames: the low bit) opens the
-- box, in the window that has the focus, with the modifiers M.key_match takes (a plain key without Ctrl or Alt; the key
-- of '/' or '\' with the Shift or AltGr this layout needs for it), when no other edit box takes the keys.
-- Each chat key the same way (M.chat_keys); a chat key pressed while the box is open types its character there.
M.VK_SHIFT=0x10
-- A player who switches the keyboard layout in the game (Win+Space): every LAYOUT_FRAMES frames the chat keys are
-- found again from the same names (the key of '/' moves with the layout); row CHAT_KEYS_LAYOUT when they changed.
M.LAYOUT_FRAMES=60
function M.poll_layout()
 if not M.key_spec_used or (M.frames or 0)%M.LAYOUT_FRAMES~=0 then return false end
 local keys=M.key_codes(M.key_spec_used)
 local same=#keys==#(M.chat_keys or {})
 for i,k in ipairs(keys) do same=same and M.chat_keys[i]==k end
 if same then return false end
 local was=M.keys_hex()
 M.set_keys(keys)
 M.fix_answer_key()
 log('CHAT_KEYS_LAYOUT was='..was..' keys='..M.keys_hex()..' names='..K.pct(M.keys_text()))
 return true
end
function M.poll_key()
 M.keys_down=M.keys_down or {}
 local pressed={}
 for _,key in ipairs(M.chat_keys or {M.key}) do
  local s=key_state(key%256)
  local down=s<0 or (s%65536)>=32768
  local tapped=s%2==1
  local was=M.keys_down[key]
  M.keys_down[key]=down
  -- the first read only primes the state (an old press's low bit opens nothing)
  if was~=nil and ((down and not was) or (tapped and not down and not was)) then pressed[#pressed+1]=key end
 end
 if M.input or #pressed==0 then return false end
 if not (M.keys or M.key_api=='gate' or focused()) then return false end   -- the gate's read is the foreground's only
 local function held(vk) local v=key_state(vk);return v<0 or (v%65536)>=32768 end
 local mods=(held(M.VK_SHIFT) and 1 or 0)+(held(M.VK_CONTROL) and 2 or 0)+(held(M.VK_MENU) and 4 or 0)
 local match
 for _,key in ipairs(pressed) do match=match or M.key_match(key,mods) and key end
 if not match then return false end
 if M.typing_elsewhere then
  if a_menu_open() then return false end
  M.typing_elsewhere=nil
 end
 return M.open_input('key',M.key_name(match)=='/')
end

-- The test op chat_char: the key of code point cp on this layout (M.char_key, the real gate's answer), pressed with
-- exactly the modifiers it needs by a stand-in key state (M.keys) through M.poll_key: the same path as a press.
function M.press_char(cp)
 local key=M.char_key(cp)
 if not key then return 'no_key' end
 return M.press_key(key)
end
-- The test op chat_vk: key = vk + 256 * the modifiers held (1 Shift, 2 Ctrl, 4 Alt) pressed the same way (F11 = 0x7a;
-- a wrong modifier, as '7' without Shift on a German layout = 0x37, must open nothing).
function M.press_key(key)
 local need,down=math.floor(key/256),false
 local mods={[M.VK_SHIFT]=need%2==1,[M.VK_CONTROL]=need%4>=2,[M.VK_MENU]=need>=4}
 local stock=M.keys
 M.keys=function(vk)
  if (vk==key%256 and down) or mods[vk] then return -32768 end
  return 0
 end
 M.poll_key()   -- primes the key's state
 down=true
 local opened=M.poll_key()
 down=false
 M.poll_key()
 M.keys=stock
 return (opened and 'opened' or 'not_opened')..' key='..string.format('0x%04x',key)..' keys='..M.keys_hex()
end
-- The answer key of the target monitor's question (11 Dec hand test of 0.26.5.1: the Hyperion sighting's call showed
-- "Press F" on the host and F did nothing: no action reached X4's dispatch, no answer reached the gate). A mission's
-- picture with a question is the simulation's (presentation/ui/menus/md_media.h): its answer travels as the notification's sequence
-- (RaisePlayerInteractionEvent, captured by the conversation family, raised on every client at the apply). Here the key
-- itself (X4's INPUT_ACTION_EXECUTE_NOTIFICATION, F in every default profile; native_gate_chat.answer_key, false: off)
-- answers the question this client's monitor shows (gate.md_media_question(1): its own player's or everybody's, never
-- another player's hidden call), as X4's key would: in the window that has the focus, no menu open, the chat box shut,
-- without Ctrl or Alt, once per question. When X4's own key works too, the apply raises one answer only (mdv_answer).
-- Row CHAT_ANSWER.
M.ANSWER_KEY=0x46            -- 'F'
function M.poll_answer()
 local g=M.gate
 if not M.answer_key or type(g)~='table' or type(g.md_media_question)~='function' then return false end
 local s=key_state(M.answer_key)
 local down=s<0 or (s%65536)>=32768
 local tapped=s%2==1
 local was=M.answer_down
 M.answer_down=down
 if was==nil then return false end   -- the first read only primes the state
 if not ((down and not was) or (tapped and not down and not was)) then return false end
 if M.input or a_menu_open() then return false end   -- typing in the box; a menu's own F (the map's context menu)
 if not (M.keys or M.key_api=='gate' or focused()) then return false end
 local function held(vk) local v=key_state(vk);return v<0 or (v%65536)>=32768 end
 if held(M.VK_CONTROL) or held(M.VK_MENU) then return false end
 local ok,id,owner=pcall(g.md_media_question,1)
 id=ok and tonumber(id) or 0
 if id<=0 or id==M.answered then return false end
 local raise=M.raise or RaisePlayerInteractionEvent
 if type(raise)~='function' then log('CHAT_ANSWER id='..id..' ok=false why=no_function');M.answered=id;return false end
 M.answered=id
 local done,err=pcall(raise,id)
 log('CHAT_ANSWER id='..id..' owner='..tostring(tonumber(owner) or '-')..' ok='..tostring(done)..
  (done and '' or ' why='..K.pct(tostring(err))))
 return done
end

-- ---------------------------------------------------------------------------------------------------------------------
-- System lines from the session

-- An empty place of the save (cfg.native_gate_not_here, nothere.py) is in the relay's list of who is out as somebody who fell out
-- is, from the first step on. Nobody went: a row, no line. Once a friend has come for it (M.joined) it is like any other.
M.HERE_BY=60   -- steps: by then the relay's list holds every empty place
function M.never_came(k)
 if not M.not_here[k] then return false end
 M.dropped[k]=true
 log('PLAYER_NOT_HERE slot='..k)
 return true
end
-- The relay's drop mask (protocol 4: core/net/lookahead.h's status ' dropped=<hex>'; protocol 5: gate.poll's dropped).
function M.poll_drops()
 local g=M.gate
 if not g then return end
 local mask
 if type(g.lookahead_status)=='function' then
  local ok,text=pcall(g.lookahead_status)
  local hex=ok and type(text)=='string' and text:match('dropped=(%x+)')
  mask=hex and tonumber(hex,16) or nil
 end
 if not mask and type(g.poll)=='function' then
  local ok,s=pcall(g.poll)
  mask=ok and type(s)=='table' and tonumber(s.dropped) or nil
 end
 mask=mask or 0
 for k=1,M.clients do
  local bit=2^(k-1)
  local out=math.floor(mask/bit)%2==1
  -- somebody plays there (the list was made of one look at the lobby; a chat started anew reads it again): named like any other
  if M.not_here[k] and not out and M.section and (tonumber(M.section.applied) or 0)>M.HERE_BY then M.not_here[k]=nil end
  if out and not M.dropped[k] then
   M.dropped[k]=true
   if type(X4LAN_STATUS_ROWS)=='function' then pcall(X4LAN_STATUS_ROWS,'drop') end   -- the probe's kept module statuses
   if not M.never_came(k) and not M.left[k] and k~=M.slot then
    log('PLAYER_LOST slot='..k..' why=dropped')   -- not by the page's Leave: the host's launcher waits for them at a Resync
    local host=M.slot==(tonumber((M.cfg or {}).native_gate_host_slot) or 1)
    M.notice(M.drawn(k)..' dropped out of the game.'..(host and ' Your next Resync brings them back once their connection works.' or ''),'text_lowlight','dropped')
   end
  end
 end
end
-- The session's input delay, a line of this client once it is known and again when the relay raises it (protocol 5:
-- the relay plans the window k from the round trips it measured, tools/dev/native_gate_adaptive.py; the pilot delay is
-- how long a player's controls take to reach every world; the own ship answers at once, native_gate_own_predict).
-- Text, or nil while there is nothing to say. k frames of 1/tick_hz cover a round trip up to k*frame - 10 ms.
function M.delay_text(status,tick_hz,fixed_k,fixed_pilot)
 local hz=tonumber(tick_hz) or 30
 local frame=1000/hz
 local k,pilot,epoch
 if type(status)=='string' then
  k,pilot,epoch=tonumber(status:match(' k=(%d+)')),tonumber(status:match(' pilot=(%d+)')),tonumber(status:match(' epoch=(%d+)'))
  if not (k and pilot and epoch and epoch>=1) then return nil end
 else
  k,pilot=tonumber(fixed_k),tonumber(fixed_pilot)
  if not (k and pilot and k>=1) then return nil end
 end
 local ms=math.floor(pilot*frame+0.5)
 if not status then return string.format('Network: input delay %d ms (fixed).',ms),0 end
 return string.format('Network: input delay %d ms, planned for a ping up to %d ms.',ms,math.max(0,math.floor(k*frame-10))),epoch
end
function M.poll_delay()
 local g,cfg=M.gate,M.cfg or {}
 if not g then return end
 local text,epoch
 if cfg.native_gate_lookahead=='adaptive' then
  if type(g.adaptive_status)~='function' then return end
  local ok,s=pcall(g.adaptive_status)
  if not ok then return end
  text,epoch=M.delay_text(s,cfg.native_gate_tick_hz)
 else
  text,epoch=M.delay_text(nil,cfg.native_gate_tick_hz,cfg.native_gate_lookahead,cfg.native_gate_pilot_delay or 3)
 end
 if text and epoch~=M.delay_epoch and not (M.delay_epoch and cfg.native_gate_tick_dynamic) then   -- one that follows the step rate: said once
  M.delay_epoch=epoch
  M.notice(text,'text_lowlight','delay')
 end
end
-- A netplay session's lobby state (docs/NETPLAY.md: lobby/state.lua or the Steam helper's <pipe>-state): a player who
-- was in its list and is no more has left.
local function lobby_source()
 local lobby=M.cfg and M.cfg.lobby
 if type(lobby)~='table' then return nil end
 if type(lobby.pipe)=='string' then return '\\\\.\\pipe\\'..lobby.pipe..'-state',true end
 return './extensions/x4_lan_lab/lobby/state.lua',false
end
function M.poll_lobby()
 local source=lobby_source()
 if not source then return end
 local ok,chunk=pcall(loadfile,source)
 if not ok or type(chunk)~='function' then return end
 local ran,state=pcall(chunk)
 if not ran or type(state)~='table' then return end
 M.report_answer(state)
 if type(state.players)~='table' then return end
 local now={}
 for _,p in ipairs(state.players) do
  local k=type(p)=='table' and tonumber(p.slot)
  if k then now[k]=true end
 end
 if M.lobby_slots then
  for k in pairs(M.lobby_slots) do
   if not now[k] and k~=M.slot and not M.left[k] then
    M.left[k]=true
    if not M.dropped[k] then M.notice(M.drawn(k)..' left the game.','text_lowlight','left') end
   end
  end
 end
 for k in pairs(now) do M.left[k]=nil end
 M.lobby_slots=now
 M.report_news(state)
 M.resync_news(state)
 M.room_news(state)
 -- a save this PC's disk did not take (saves.py: state.save_notice): one line; told again only after it was over
 local words=type(state.save_notice)=='string' and state.save_notice~='' and state.save_notice or nil
 if words and not M.save_told then M.urgent('save',words) end
 M.save_told=words~=nil
end
-- The safe way to join (letin.py; only the host's launcher sets state.room): its friends wait in the waiting room. say: a
-- number new for every line, which every player reads (M.is_join_line); press: a number new for every ask, which goes by a
-- Resync's steps (the friends load with everybody in its next round); it stands there until the resync began. Player 1 out in the suit
-- (a Resync gives him a new ship after a minute): for a friend's sake the press waits for him until the launcher says that it was
-- long enough (suit_over: letin.SUIT_S by the PC's clock, over every press for these friends). X4's own clock counted it before
-- 31 Dec: it falls behind in long frames, the launcher pressed anew before the 180 s were over, and the wait began again for
-- ever. Nothing of it reaches the simulation but the resync's save ask.
M.room_seen={}
M.ROOM_FRAMES=120   -- the host of such a game reads its launcher's state this often, with friends in the room twice as often
function M.room_news(state)
 local w=type(state.room)=='table' and state.room or nil
 M.room_frames=w and (type(w.friends)=='table' and #w.friends>0 and M.DROP_FRAMES or M.ROOM_FRAMES) or nil
 if not w then return end
 local say,press=tonumber(w.say),tonumber(w.press)
 if say and say~=M.room_seen.say and type(w.text)=='string' and w.text~='' then
  M.room_seen.say=say
  local ok=M.started and M.section and not M.ended and M.section.say('me',w.text,M.name)
  if not ok then M.notice(w.text,'text_warning',nil,nil,'Hotjoin: the chat is not ready, said to this player alone') end
  log('ROOM_SAID all='..tostring(ok and true or false))
 end
 if press and press~=M.room_seen.press then
  local rs=X4LAN_RESYNC_UI
  local suit=M.room_seen.suit
  if suit and suit.press~=press then suit=nil end
  local inside,out=pcall(function() return rs.suit() end)
  out=inside and out==true
  if out and w.suit_over~=true then
   if not suit then
    M.room_seen.suit={press=press,since=M.now()}
    log('ROOM_PRESS waits why=player1_in_suit')
    if M.section then M.section.say('me',M.JOIN_HEAD..'the game waits until player 1 is back in a ship from the spacesuit, 3 minutes at most.',M.name) end
   end
   return
  end
  local ok,done,why=pcall(function() return rs.start('join') end)
  if ok and why=='running' then return end   -- (asked again at the next look, while the press stands)
  M.room_seen.press=press
  -- suit=over: player 1 was still out; x4_s: how long this press waited by X4's clock
  log('ROOM_PRESS ok='..tostring(ok and done==true)..(ok and done==true and '' or ' why='..tostring(ok and why or done))..
   (out and ' suit=over' or '')..(suit and string.format(' x4_s=%.0f',M.now()-suit.since) or ''))
 end
end
-- The restart after a desync (docs/NETPLAY.md "Restart after a desync"): the launcher's resync news in the chat once per
-- kind (state.resync.news: 'back' in the continued game, after the restart).
M.resync_told={}
function M.resync_news(state)
 local r=type(state.resync)=='table' and state.resync or nil
 local news=r and type(r.news)=='string' and r.news or nil
 if news and news~='' and not M.resync_told[news] then
  M.resync_told[news]=true
  M.notice(news,r.phase=='back' and 'text_positive' or 'text_warning','resync')   -- (the launcher's words name nobody here)
 end
 -- (19 Dec) the hold check's verdict after a resync (resynchold.py: state.resync_hold, its words in .text), once per
 -- round: 'held' in the chat; 'split' in the log only (12 Dec rule: after going out of sync ONE chat line, the probe's)
 local h=type(state.resync_hold)=='table' and state.resync_hold or nil
 local verdict=h and (h.state=='held' or h.state=='split') and h.state or nil
 if verdict and type(h.text)=='string' and h.text~='' then
  local key='hold:'..tostring(h.round)..':'..verdict
  if not M.resync_told[key] then
   M.resync_told[key]=true
   if verdict=='held' then M.notice(h.text,'text_positive','resync')
   else log('CHAT_QUIET kind=resync text='..K.pct(h.text)) end
  end
 end
end
-- Problem reports (docs/NETPLAY.md): the launcher's state says the game went out of step, or another player sent a
-- report: one line each in this client's chat, pointing at the in-session page's Send report.
M.reported={}
-- A desync: the launcher sends the desync report itself (trouble.report 'sending', then 'sent' with its code, or 'later'
-- when the server did not take it now); one line once that is known. Without the automatic report ('off', or a launcher
-- of an older release that names none) the line asks for Send report.
M.DESYNC_WAIT_S=90    -- a report still 'sending' this long after the desync: the line is written without its code
function M.desync_line(trouble,now)
 local step=tostring(trouble.tick)
 -- (11 Dec) a split that matched again (the split rule's verdict 'healed'): in sync; its small record, quietly
 if trouble.verdict=='healed' then
  if trouble.report=='sending' then return nil end
  return 'A small record of the step that differed went to the developers'..
   ((trouble.report=='sent' and type(trouble.code)=='string' and trouble.code~='') and (' (code '..trouble.code..').') or '.')
 end
 if trouble.verdict=='apart' and type(trouble.split)=='table' and tonumber(trouble.split.start) then
  step=tostring(trouble.split.start)
 end
 if trouble.report=='sent' and type(trouble.code)=='string' and trouble.code~='' then
  return 'Out of sync at step '..step..' - a report was sent (code '..trouble.code..'). Tell us this code.'
 elseif trouble.report=='later' then
  return 'Out of sync at step '..step..' - a report was made; it is sent after the game.'
 elseif trouble.report=='sending' then
  M.desync_seen=M.desync_seen or now
  if now and M.desync_seen and now-M.desync_seen<M.DESYNC_WAIT_S then return nil end
  return 'Out of sync at step '..step..' - a report is being sent.'
 end
 return 'The game went out of step at step '..step..'. Please send a report: Escape, Multiplayer session, Send report.'
end
-- (12 Dec, the owner: after the first out-of-sync message, no more chat lines) a real desync is said ONCE in X4, by the
-- probe's out-of-sync line (mp_menu.oos_notice, which calls M.desync_said); the report's line of the same desync and the
-- other players' automatic reports of it then stay out of the chat (CHAT_QUIET rows in the log; the session page and the
-- launcher's page show the report and its code). A split rule's 'apart' verdict means the probe said it.
function M.desync_said(step)
 if M.desync_told~=true then log('CHAT_DESYNC_SAID step='..tostring(step)) end
 M.desync_told=true
end
local function quiet(kind,text)
 log('CHAT_QUIET kind='..kind..' text='..K.pct(text))
end
function M.report_news(state)
 local trouble=state.trouble
 if type(trouble)=='table' and trouble.kind=='desync' and not M.desync_told and trouble.verdict=='apart' then
  M.desync_told=true
  local line=M.desync_line(trouble,type(getElapsedTime)=='function' and getElapsedTime() or nil)
  quiet('report',line or ('desync at step '..tostring(trouble.tick)))
 end
 if type(trouble)=='table' and trouble.kind=='desync' and not M.desync_told then
  local now=type(getElapsedTime)=='function' and getElapsedTime() or nil
  local line=M.desync_line(trouble,now)
  if line then
   M.desync_told=trouble.verdict=='healed' and 'healed' or true   -- a healed one's line: a real desync later is told too
   M.notice(line,trouble.verdict=='healed' and 'text_lowlight' or 'text_warning',trouble.verdict=='healed' and 'note' or 'report')
  end
 elseif type(trouble)=='table' and trouble.kind=='desync' and M.desync_told=='healed' and trouble.verdict=='apart' then
  M.desync_told=nil
  return M.report_news(state)
 end
 if type(state.reports_others)=='table' then
  for _,row in ipairs(state.reports_others) do
   local k=type(row)=='table' and tonumber(row.slot)
   if k and k~=M.slot and not M.reported[k] then
    M.reported[k]=true
    local own=type(trouble)=='table' and (trouble.report=='sent' or trouble.report=='later' or trouble.report=='sending')
    local text=M.drawn(k)..(own and ' sent a problem report too.' or ' sent a problem report. Send yours too? Escape, Multiplayer session, Send report.')
    if own and M.desync_told==true then quiet('report',text)   -- (12 Dec) the same desync's automatic reports: quiet
    else M.notice(text,own and 'text_lowlight' or 'text_warning','note') end
   end
  end
 end
end
-- The session's end on this client (the probe's mp_menu block: its title and text).
function M.session_ended(title,text)
 if not M.started or M.ended then return end
 M.ended=true
 M.notice(tostring(title or 'The multiplayer session has ended.')..(text and ' '..tostring(text) or ''),'text_warning','ended')
end
-- A drop-in player's handover (the probe's join client, every client at the same record): a line of the history.
function M.joined(k,tick)
 if M.started and M.section then
  M.left[k],M.dropped[k],M.join_waits[k],M.not_here[k]=nil,nil,nil,nil
  M.section.event(tonumber(tick) or M.section.applied,'joined',k)
 end
end
-- X4 saves no game while its own player talks, sees a call video or sits down, and a joiner loads that save. Said on that
-- player's PC alone, once for each joiner until it is in or gone. `who`: the player the save waits for, dead or on foot; said
-- on every PC, that one's too.
function M.join_cannot_save(k,alone,who)
 if not M.started or M.join_waits[k] then return end
 if who then
  M.join_waits[k]=M.urgent('join_waits',M.drawn(k)..' wants to join. They come in as soon as '..
   (who==M.slot and 'you sit' or M.drawn(who)..' sits')..' in a ship again.') or nil
  return
 end
 -- not shown (another friend's line stands there since less than a minute): said at the next question
 M.join_waits[k]=M.urgent('join_waits',M.drawn(k)..' wants to join. X4 cannot save while you talk, watch a call or sit '..
  'down: '..(alone and 'finish that and they come in.' or 'finish that, then ask them to join again.')) or nil
end
function M.join_aborted(k,reason)
 M.join_waits[k]=nil
 if M.started and reason=='dropped' and not M.dropped[k] and k~=M.slot then
  if (M.section.applied or 0)<=1 and M.never_came(k) then return end   -- a place that stays open: out from the first step on
  M.dropped[k]=true
  M.notice(M.drawn(k)..' dropped out of the game.','text_lowlight','dropped')
 elseif M.started and reason=='mismatch' and k~=M.slot then
  -- the early stop (native_gate_join.py): a joiner apart from the session at its join step is not brought in
  M.notice(M.drawn(k)..' was out of sync at the join and did not join. The host can press Resync to bring them in.','text_warning','join_out_of_sync')
 end
end

-- ---------------------------------------------------------------------------------------------------------------------
-- Death lines: every client, from the probe's death frame of each tick (the same events at the same tick everywhere)

M.DEATH_WAIT=10      -- ticks a death waits for X4's KillEvent of its ship (X4 may deliver it after the pass that saw the death)
M.DEATH_BEFORE=90    -- a kill noted at most this many ticks before the death is that death's
M.SECTOR_EVERY=30    -- each player's sector is noted every second (where a ship died, for the Tide and a hazard)
-- Own companies (factions mode): every player's company is named by that player's chosen name, as any faction has one.
-- In the probe's frame, every client at the same tick (the section's names change at the same tick everywhere): a name
-- that differs from the one the company has is given to it. Slot 1's company is X4's player faction (its own name, the
-- stock SetPlayerFactionName, in the probe's frame where that is the simulation's); slot k's is x4lan_player<k>
-- (native_gate_ui_replay.xml CompanyName). Coop: one company, whose name is the players' own business.
-- What each company was given last travels to a joiner (company_state). Without it the joiner gave every name again, and
-- the cue that this starts took a runtime ID on its PC alone. `hold`: a join's save is due within two ticks; a name given
-- now would have its cue under way in that save, so every client waits for the next naming tick.
M.COMPANY_EVERY=30
function M.company_short(name)
 local letters=tostring(name):gsub('[^%w]',''):upper()
 return letters~='' and letters:sub(1,3) or 'PLR'
end
function M.company_frame(tick,hold)
 if not (M.started and M.section and M.companies) or type(tick)~='number' or tick%M.COMPANY_EVERY~=0 or hold then return end
 M.company_named=M.company_named or {}
 for k=1,M.clients or 0 do
  local name=name_of(k)
  if name and name~=M.company_named[k] then
   M.company_named[k]=name
   if k==1 then
    local f=ffi_lib()
    if f then pcall(f.cdef,'void SetPlayerFactionName(const char* name);') end
    local ok,why=C_call('SetPlayerFactionName',name)
    log('COMPANY_NAME tick='..tick..' slot=1 faction=player name='..K.pct(name)..' ok='..tostring(ok)..(ok and '' or ' why='..K.pct(why)))
   else
    AddUITriggeredEvent('X4LAN_Company','Name',{slot=k,faction='x4lan_player'..k,name=name,short=M.company_short(name),icon='x4lan_player'..k})
    log('COMPANY_NAME tick='..tick..' slot='..k..' faction=x4lan_player'..k..' name='..K.pct(name))
   end
  end
 end
end
-- The join package's 'company_names' provider: '1=NAME,2=NAME' (K.pct) of the companies named by T, '-' for none.
function M.company_state()
 local given={}
 for k=1,M.clients or 0 do
  local name=M.company_named and M.company_named[k]
  if name then given[#given+1]=k..'='..K.pct(name) end
 end
 return given[1] and table.concat(given,',') or '-'
end
function M.company_restore(text)
 local given,n={},0
 for k,name in tostring(text):gmatch('(%d+)=([^,]*)') do
  given[tonumber(k)]=name:gsub('%%(%x%x)',function(h) return string.char(tonumber(h,16)) end);n=n+1
 end
 M.company_named=given
 log('COMPANY_NAMES_RESTORED given='..n)
end
-- Parts of space that are no killer of their own: X4 names the sector as the killer of a region's damage field (live,
-- 27 Nov: the Tide's kills in Avarice I and IV, method 6, killer the sector).
M.SPACE_CLASSES={'region','zone','sector','cluster','galaxy','celestialbody','highway'}
local function lua_id(n) return ConvertStringToLuaID(string.format('%.0f',n)) end
local function component(n)
 if type(n)~='number' or n<=0 then return nil end
 local ok,id=pcall(lua_id,n)
 if not ok then return nil end
 if type(IsValidComponent)=='function' then
  local valid,yes=pcall(IsValidComponent,id)
  if not valid or not yes then return nil end
 end
 return id
end
local function data(n,key)
 local id=component(n)
 if not id or type(GetComponentData)~='function' then return nil end
 local ok,v=pcall(GetComponentData,id,key)
 return ok and v or nil
end
local function context(n,class)
 local f=ffi_lib()
 if not f then return nil end
 local ok,v=pcall(function() return f.C.GetContextByClass(f.new('UniverseID',n),class,true) end)
 v=ok and tonumber(v) or nil
 return v and v>0 and v or nil
end
local function is_class(n,class)
 local f=ffi_lib()
 if not f then return false end
 local ok,v=pcall(function() return f.C.IsComponentClass(f.new('UniverseID',n),class) end)
 return ok and v==true
end
local function ship_of(k)
 local g=M.gate
 if not (g and type(g.pilot_ship)=='function') then return nil end
 local ok,v=pcall(g.pilot_ship,k)
 return ok and tonumber(v) or nil
end
-- Each player's sector (macro and name), noted every M.SECTOR_EVERY ticks on every client.
function M.note_sectors()
 if type(GetComponentData)~='function' then return end
 for k=1,M.clients do
  local ship=component(ship_of(k) or 0)
  local ok,sector=false,nil
  if ship then ok,sector=pcall(GetComponentData,ship,'sectorid') end
  if ok and sector then
   local found,macro,name=pcall(GetComponentData,sector,'macro','name')
   if found and macro then M.sectors[k]={macro=tostring(macro),name=tostring(name or '')} end
  end
 end
end
-- The cause of slot k's last kill: {tick, method, killer, ship, count, dead} or nil (gate.pilot_death_cause).
function M.cause_of(k)
 local g=M.gate
 if not (g and type(g.pilot_death_cause)=='function') then return nil end
 local ok,tick,method,killer,ship,count,dead=pcall(g.pilot_death_cause,k)
 if not ok or type(tick)~='number' then return nil end
 return {tick=tick,method=method,killer=killer,ship=ship,count=count,dead=dead}
end
-- The facts of a death (K.death_cause) as X4 has them now. p: {slot, tick, lost}; cause: M.cause_of's, or nil.
function M.death_facts(p,cause)
 local f={lost=p.lost,method=cause and cause.method}
 local killer=cause and cause.killer or 0
 if killer>0 then
  if not component(killer) then f.killer='gone'
  else
   local own=context(killer,'defensible') or killer   -- a turret's or a weapon's ship or station
   local dead=cause.dead and cause.dead>0 and cause.dead or cause.ship
   if own==dead or own==cause.ship then f.self=true end
   for j=1,M.clients do
    if not f.self and own==ship_of(j) then f.by=j end
   end
   if f.by==p.slot then f.by,f.self=nil,true end
   local space=false
   for _,c in ipairs(M.SPACE_CLASSES) do if is_class(killer,c) then space=true end end
   if space and own==killer then
    f.killer='env'
    -- X4 names the sector a region's damage field lies in as the killer (the Tide: Avarice IV, owner Riptide Rakers;
    -- the base game's radiation: The Void): where it happened, before the noted sector
    if is_class(killer,'sector') then f.where={macro=tostring(data(killer,'macro') or ''),name=tostring(data(killer,'name') or '')} end
   else
    f.killer='known'
    f.who=tostring(data(own,'name') or '')
    f.of=tostring(data(own,'ownername') or '')
    local owner=data(own,'owner')
    if owner and type(GetFactionData)=='function' then
     local ok,short=pcall(GetFactionData,owner,'shortname')
     f.short=ok and short and tostring(short) or nil
    end
   end
  end
 end
 if not M.sectors[p.slot] then M.note_sectors() end   -- a joiner's first second (its ship is the wreck now, if anything)
 local s=f.where and f.where.macro~='' and f.where or M.sectors[p.slot]
 f.where=nil
 f.place=s and s.macro or nil   -- the row's at=
 if s then
  f.tide=s.macro:lower():sub(1,#K.TIDE_CLUSTER)==K.TIDE_CLUSTER
  f.at=s.name
 end
 if f.tide and type(ReadText)=='function' then
  local ok,text=pcall(ReadText,K.TIDE_TEXT[1],K.TIDE_TEXT[2])
  f.tide_name=ok and text or nil
 end
 return f
end
local function death_line(p,cause,tick)
 local f=M.death_facts(p,cause)
 local d=K.death_cause(f)
 log(string.format('CHAT_DEATH tick=%d slot=%d died=%d lost=%s method=%s killer=%.0f cause_tick=%s ship=%.0f kind=%s by=%s self=%s at=%s tide=%s code=%s',
  tick,p.slot,p.tick,tostring(p.lost),tostring(cause and cause.method or '-'),cause and cause.killer or 0,tostring(cause and cause.tick or '-'),
  cause and cause.ship or 0,tostring(f.killer or '-'),tostring(f.by or '-'),tostring(f.self or false),K.pct(f.place or '-'),
  tostring(f.tide or false),d.code))
 M.section.event(tick,'died',p.slot,d)
end
-- The probe's death frame (native_gate_probe.lua death_frame), every tick on every client: events is the gate's
-- pilot_death_frame text of this tick ("die:2,suit:2"), or nil.
function M.death_frame(tick,events)
 if not (M.started and M.section and M.deaths) or type(tick)~='number' then return end
 if tick%M.SECTOR_EVERY==0 then M.note_sectors() end
 if type(events)=='string' then
  local respawned={}
  for kind,k in events:gmatch('(%a+):(%d+)') do
   if kind=='respawn' then respawned[tonumber(k)]=true end
  end
  for kind,k in events:gmatch('(%a+):(%d+)') do
   local slot=tonumber(k)
   if (kind=='die' and not respawned[slot]) or kind=='lost' then
    M.pending_deaths[#M.pending_deaths+1]={slot=slot,tick=tick,lost=kind=='lost'}
   end
  end
 end
 local i=1
 while i<=#M.pending_deaths do
  local p=M.pending_deaths[i]
  local cause=M.cause_of(p.slot)
  local dead=cause and cause.dead and cause.dead>0 and cause.dead or nil
  local ours=cause and cause.tick>=p.tick-M.DEATH_BEFORE and (not dead or cause.ship==dead)
  if ours or tick>=p.tick+M.DEATH_WAIT then
   table.remove(M.pending_deaths,i)
   death_line(p,ours and cause or nil,tick)
  else i=i+1 end
 end
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The frame's loop

-- This window not the active one (7 Dec hand test: a load that ended with another window in front; X4 reads no keys and
-- sets up no mouse capture for it): a notice on this client after 5 s away, at most every 2 minutes (gate.ui_foreground).
-- A change of the kind of window in front is one row for the reports (never its title or program): FRONT_WINDOW.
M.AWAY_S,M.AWAY_REPEAT_S=5,120
M.FRONT_KINDS={[0]='own','x4','launcher','none','other'}
M.FRONT_ROWS=400     -- at most this many rows a game
-- X4's text mode: a text field has the keyboard, and X4 drops nearly every other key. A change is one row TEXT_MODE. With no
-- menu open and the chat's box closed no field can be active: a mode still on then for 2 s is switched off (X4 does that
-- itself when a view closes; a load with a field active is a way it does not), each time a little later.
M.TEXT_STUCK_S=2
local MODE_OFF='void DeactivateDirectInput(void);'
function M.text_mode_off(why)
 local f=ffi_lib()
 if not f then return false end
 pcall(f.cdef,MODE_OFF)
 local ok=pcall(function() f.C.DeactivateDirectInput() end)
 M.text_offs=(M.text_offs or 0)+1
 log('TEXT_MODE_OFF step='..tostring(M.section and M.section.applied)..' why='..why..' ok='..tostring(ok)..' count='..M.text_offs)
 return ok
end
function M.note_text(on)
 if type(on)~='number' then return end
 on=on~=0
 if on~=(M.text_on==true) then
  M.text_on=on;M.text_since=M.section and M.section.applied;M.text_changes=(M.text_changes or 0)+1
  if M.text_changes<=M.FRONT_ROWS then
   log('TEXT_MODE step='..tostring(M.text_since)..' on='..(on and 1 or 0)..' chat='..tostring(M.input~=nil and M.input~=false)
    ..' field='..tostring(M.typing_elsewhere==true)..' changes='..M.text_changes)
  end
 end
 if not on or M.input or a_menu_open() then M.text_alone=nil;return end
 M.text_alone=M.text_alone or M.now()
 if M.now()-M.text_alone>=M.TEXT_STUCK_S*math.max(1,M.text_offs or 0) then M.text_alone=nil;M.text_mode_off('no_menu') end
end
function M.note_front(kind)
 if type(kind)~='number' or kind==M.front_kind then return end
 M.front_kind=kind;M.front_changes=(M.front_changes or 0)+1
 if M.front_changes<=M.FRONT_ROWS then
  log('FRONT_WINDOW step='..tostring(M.section and M.section.applied)..' kind='..(M.FRONT_KINDS[kind] or tostring(kind))
   ..' changes='..M.front_changes)
 end
end
-- The picture wait's row (presentation/render/picture_wait.h, gate.picture_wait_status): once when the game runs, whenever the
-- desktop begins to hold pictures back or lets them flow again, and once a minute meanwhile; at most PICTURE_ROWS a game.
-- Its second answer: the rows on whether the picture fits the window (picture_fit.h), each with its own step; X4's brightness
-- value stands behind each.
M.PICTURE_ROWS=200
function M.note_picture_fit(rows)
 if type(rows)~='string' then return end
 local gamma
 if type(GetGammaOption)=='function' then local ok,v=pcall(GetGammaOption);gamma=ok and tonumber(v) or nil end
 for row in rows:gmatch('[^\n]+') do
  M.picture_fits=(M.picture_fits or 0)+1
  if M.picture_fits<=M.PICTURE_ROWS then log('PICTURE_FIT '..row..' gamma='..(gamma and ('%.2f'):format(gamma) or '-')) end
 end
end
function M.note_pictures()
 local g=M.gate
 if not g or type(g.picture_wait_status)~='function' then return end
 local ok,row,fit=pcall(g.picture_wait_status)
 if ok then M.note_picture_fit(fit) end
 if not ok or type(row)~='string' then return end
 local mark=(row:match('state=%S+') or '')..row:match(' held=%d+')..row:match(' holds=%d+')..row:match(' quiets=%d+')..row:match(' takes=%d+')
 local held=not mark:find(' held=0',1,true) or not row:find(' gap_ms=0',1,true)
 local t=M.now()
 if mark==M.picture_mark and not (held and t-(M.picture_at or t)>=60) then return end
 M.picture_mark=mark;M.picture_at=t;M.picture_rows=(M.picture_rows or 0)+1
 if M.picture_rows<=M.PICTURE_ROWS then log('PICTURE_WAIT step='..tostring(M.section and M.section.applied)..' '..row) end
end
-- The row of AMD's frame generation behind a left window (presentation/render/framegen_left.h, gate.framegen_left_status): once
-- when the game runs and whenever its byte is set or given back; at most PICTURE_ROWS a game. The last one before an end of X4
-- says what the window and the frame generation were.
function M.note_framegen()
 local g=M.gate
 if not g or type(g.framegen_left_status)~='function' then return end
 local ok,row=pcall(g.framegen_left_status)
 if not ok or type(row)~='string' then return end
 local mark=(row:match('state=%S+') or '')..(row:match(' generation=%d+') or '')..(row:match(' left=%d+') or '')..(row:match(' held=%d+') or '')..(row:match(' lefts=%d+') or '')
 if mark==M.framegen_mark then return end
 M.framegen_mark=mark;M.framegen_rows=(M.framegen_rows or 0)+1
 if M.framegen_rows<=M.PICTURE_ROWS then log('FRAMEGEN_LEFT step='..tostring(M.section and M.section.applied)..' '..row) end
end
-- The row of the quiet while the world stands (presentation/ui/held_sound.h, gate.held_sound_status): once when the game runs and
-- whenever it went quiet or came back; at most PICTURE_ROWS a game.
function M.note_quiet()
 local g=M.gate
 if not g or type(g.held_sound_status)~='function' then return end
 local ok,row=pcall(g.held_sound_status)
 if not ok or type(row)~='string' then return end
 local mark=(row:match('state=%S+') or '')..(row:match(' held=%d+') or '')..(row:match(' back=%d+') or '')
 if mark==M.quiet_mark then return end
 M.quiet_mark=mark;M.quiet_rows=(M.quiet_rows or 0)+1
 if M.quiet_rows<=M.PICTURE_ROWS then log('HELD_SOUND step='..tostring(M.section and M.section.applied)..' '..row) end
end
-- The row of a video call's opening (presentation/ui/call_open.h, gate.call_open_status): once when the game runs and whenever a
-- call's event was kept, handed on or lost; at most PICTURE_ROWS a game.
function M.note_call_open()
 local g=M.gate
 if not g or type(g.call_open_status)~='function' then return end
 local ok,row=pcall(g.call_open_status)
 if not ok or type(row)~='string' then return end
 local mark=(row:match('state=%S+') or '')..(row:match(' opened=%d+') or '')..(row:match(' held=%d+') or '')..(row:match(' given=%d+') or '')..(row:match(' lost=%d+') or '')
 if mark==M.call_open_mark then return end
 M.call_open_mark=mark;M.call_open_rows=(M.call_open_rows or 0)+1
 if M.call_open_rows<=M.PICTURE_ROWS then log('CALL_OPEN step='..tostring(M.section and M.section.applied)..' '..row) end
end
function M.poll_foreground()
 if M.frames%5==0 then M.note_framegen();M.note_quiet() end
 if M.frames%30==0 then M.note_pictures();M.note_call_open() end
 if M.frames%5~=0 or not M.gate or type(M.gate.ui_foreground)~='function' then return end
 local ok,v,kind,text=pcall(M.gate.ui_foreground)
 if not ok then return end
 M.note_front(kind)
 M.note_text(text)
 if M.frames%1800==0 then log('MENU_STATE at=minute '..M.menu_state()) end
 if M.frames%30~=0 then return end
 local t=M.now()
 if v==1 then M.away_since=nil;return end
 M.away_since=M.away_since or t
 if t-M.away_since>=M.AWAY_S and (not M.away_told or t-M.away_told>=M.AWAY_REPEAT_S) then
  M.away_told=t
  M.notice('This window is not the active one: click into it (or Alt+Tab to it) to play.')
 end
end
local function in_game()
 if M.in_game_check then return M.in_game_check() end
 local f=ffi_lib()
 if not f then return true end
 local ok,menu_up=pcall(function() return f.C.IsStartmenu() end)
 return ok and menu_up==false
end
-- The HUD box hides cleanly when X4's HUD is hidden (Shift+H -> IsHUDActive()==false) or during a fullscreen
-- cutscene, while staying visible over open menus (MapMenu / Multiplayer session page, where keepHUDVisible=false).
local function hud_visible()
 if M.hud_visible_check then return M.hud_visible_check() end
 local f=ffi_lib()
 if not f then return true end
 local okc,cutscene=pcall(function() return f.C.IsFullscreenCutsceneActive() end)
 if okc and cutscene==true then return false end
 if a_menu_open() then return true end
 local ok,active=pcall(function() return f.C.IsHUDActive() end)
 if ok and active==false then return false end
 return true
end
-- What this game began without because a mod changed one of X4's scripts (cfg.native_gate_left_out, the session's own:
-- native_gate_session_start.py left_out): said once at the start on every PC, the reason is in the launcher's log.
M.LEFT_OUT={story="the story of their start",terran_way="the Terran way to a headquarters",hq="X4's story of the headquarters"}
function M.say_left_out()
 local list=M.cfg and M.cfg.native_gate_left_out
 for _,e in ipairs(type(list)=='table' and list or {}) do
  local what=type(e)=='table' and M.LEFT_OUT[e[2]]
  if what and type(e[1])=='number' then
   M.notice('Player '..e[1]..' plays without '..what..': it could not be made for this game.','text_warning','left_out')
  end
 end
end
-- What this PC's launcher wants its own player told in the game (native_gate_chat_told={id,text}: framegen.py), once for an
-- id: the id shown last stays in this profile (X4LAN_CHAT_SAVED), so a Resync of the same evening does not say it again.
-- The letter before it: X4 keeps a text of digits alone as a number (test game, 29 Dec: the line came again).
M.TOLD_S=20
function M.say_told()
 local t=M.cfg and M.cfg.native_gate_chat_told
 if type(t)~='table' or type(t.text)~='string' or t.text=='' then return end
 local id='t'..tostring(t.id)
 if X4LAN_CHAT_SAVED.told==id then log('CHAT_TOLD again id='..K.pct(id));return end
 X4LAN_CHAT_SAVED.told=id
 M.notice(t.text,'text_warning','told',M.TOLD_S)
end

function M.update()
 if not M.started then return end
 M.frames=M.frames+1
 X4LAN_VIEW_REST.picture('chat')
 if not in_game() then
  if M.input then M.close_input('startmenu') end
  if M.shown then M.hide() end
  return
 end
 if not M.hinted and M.section.applied>0 then
  M.hinted=true
  if M.switched_text then M.notice(M.switched_text) end   -- only when this player's key changed (chatkeys.py)
  M.say_told()
  if M.hint then M.notice('Press '..M.keys_text()..' to chat with the other players.',nil,'hint') end
  M.say_left_out()
 end
 M.poll_layout()
 M.poll_key()
 M.poll_answer()
 M.poll_foreground()
 M.poll_controls()
 if M.frames%M.DROP_FRAMES==0 then
  M.poll_drops()
  if M.delay_line and M.section.applied>0 then M.poll_delay() end
 end
 local _,pipe=lobby_source()
 local soon=M.report_asked and M.frames<(M.report_asked.soon or 0)
 if M.frames%(soon and M.DROP_FRAMES or M.room_frames or (pipe and M.PIPE_FRAMES or M.LOBBY_FRAMES))==0 then M.poll_lobby() end
 local t=M.now()
 local want=M.input and 'input' or (hud_visible() and any_visible(t) and 'hud' or nil)
 local owner=layer_owner()
 if M.shown and M.way=='frame' and (owner=='none' or owner=='other') then M.gone() end   -- cleared by X4 or taken
 if not want then
  M.rows={}
  if M.shown then M.hide() end
  M.sig=''
  M.changed=false
  return
 end
 local way='frame'
 if want=='hud' then way=M.own.way() end
 local l=M.layout()
 local rows,visible=view_rows(t,want=='input' and M.LINES_OPEN or M.LINES,want~='input',l)
 M.rows=rows
 local want_rows=want=='input' and M.LINES_OPEN or math.max(1,visible)
 local sig={}
 for i,r in ipairs(M.rows) do sig[i]=r and (tostring(r.pieces)..'@'..r.alpha) or '-' end
 sig=table.concat(sig,'|')
 if way=='own' then
  if M.shown and M.way~='own' and not M.hide() then return end
  local first=not M.shown
  if first then M.shown,M.way='hud','own' end
  if not M.own.draw(want_rows,l) then M.hide()   -- the frame takes over at the next update
  elseif first then M.said_shown('hud',want_rows) end
  M.sig=sig
  M.changed=false
  return
 end
 if M.way=='own' and not M.hide() then return end
 local need_rebuild=want~=M.shown
 if not need_rebuild and want=='hud' then
  if want_rows~=M.shown_rows or l.width~=M.shown_width or math.abs(l.bottom-(M.shown_bottom or l.bottom))>=4 then
   need_rebuild=true
  end
 end
 if need_rebuild then
  M.display(want,want_rows,l)
  M.sig=sig
 elseif M.shown and M.frame and sig~=M.sig then   -- new rows or a fade: the function cells read them again
  M.sig=sig
  local ok,why=pcall(M.frame.update,M.frame)
  if not ok then log('CHAT_FRAME_ERROR update '..tostring(why));M.hide() end
 end
 M.changed=false
 if M.activate and M.frames>=M.activate and M.tables and M.tables[2] then
  M.activate=nil
  local ok,why=pcall(Helper.activateEditBox,M.tables[2],1,1)
  if not ok then log('CHAT_FRAME_ERROR activate '..tostring(why)) end
 end
end

-- ---------------------------------------------------------------------------------------------------------------------
-- Start (the probe, once the input multiplexer exists): the section adapter for input_section('chat', ...)

-- o: cfg (X4LAN_CONFIG with the defaults applied), gate, slot, clients.
function M.start(o)
 K=assert(X4LAN_CHAT_CORE,'chat core missing (ui/native_gate_chat_core.lua)')
 local cfg=o.cfg or {}
 local spec=type(cfg.native_gate_chat)=='table' and cfg.native_gate_chat or {}
 M.cfg,M.gate,M.slot,M.clients=cfg,o.gate,o.slot,o.clients
 M.lines,M.dropped,M.left,M.join_waits,M.frames,M.draft,M.input=M.lines or {},{},{},{},0,'',false
 M.not_here={}
 for _,k in ipairs(type(cfg.native_gate_not_here)=='table' and cfg.native_gate_not_here or {}) do
  if type(k)=='number' then M.not_here[k]=true end
 end
 M.hint=spec.hint~=false
 M.deaths=spec.deaths~=false          -- death lines (M.death_frame)
 M.delay_line=spec.delay~=false       -- the input delay line (M.poll_delay)
 M.own.no=spec.own_lines==false or nil   -- the lines as a frame of X4's widget system always
 M.pending_deaths,M.sectors={},{}
 local name=K.clean_name(cfg.native_gate_chat_name or '')
 if name=='' then name=K.clean_name(X4LAN_CHAT_SAVED.name or '') end
 if name=='' then name=K.default_name(o.slot) end
 M.name=name
 local plan=cfg.native_gate_player_identity_plan
 M.companies=type(plan)=='table' and plan.mode=='factions' and cfg.native_gate_company_names~=false   -- own companies
 M.section=K.section{slot=o.slot,clients=o.clients,tick_hz=cfg.native_gate_tick_hz,log=log,on_entry=M.on_entry,now=M.now,
  palette=spec.colors~=false and M.SLOT_COLORS or nil,on_color=M.on_color}
 -- A drop-in player gets the last lines with its join package (every saver writes the same text).
 if cfg.native_gate_join and type(X4LAN_JOIN_CORE)=='table' and type(X4LAN_JOIN_CORE.provide)=='function' then
  X4LAN_JOIN_CORE.provide('chat',M.section.state_text,function(text)
   M.section.restore_text(text)
   M.repaint()
   for _,e in ipairs(M.section.restored or {}) do M.on_entry(e,true) end
  end)
  X4LAN_JOIN_CORE.provide('company_names',M.company_state,M.company_restore)
 end
 -- A chosen name is told to the others at the start, so that every client knows it (death lines, and the session's saves:
 -- a continued game gives each returning player its own slot by this name). The default "Player K" is not sent.
 if M.name~=K.default_name(o.slot) and spec.announce~=false then
  local told,why=M.section.say('name',nil,M.name)
  log('CHAT_NAME_TOLD slot='..o.slot..' name='..K.pct(M.name)..' ok='..tostring(told)..(told and '' or ' why='..tostring(why)))
 end
 M.tell_color()
 M.key_api=key_api()
 -- the launcher's per-player keys (native_gate_chat_keys / _switched, as native_gate_chat_name) under the table's own
 if spec.keys==nil and spec.key==nil and type(cfg.native_gate_chat_keys)=='table' then
  spec=setmetatable({keys=cfg.native_gate_chat_keys,switched=spec.switched or cfg.native_gate_chat_switched},{__index=spec})
 end
 -- /chatkey's choice (kept in this profile) where no launcher gave the keys (the launcher reads it too: chatkeys.py)
 local saved=X4LAN_CHAT_SAVED.keys
 if type(saved)=='string' and saved~='' and spec.keys==nil and spec.key==nil then
  local list={}
  for k in saved:gmatch('[^ ]+') do list[#list+1]=k end
  spec=setmetatable({keys=list},{__index=spec})
 end
 M.key_spec_used={keys=spec.keys,key=spec.key}   -- (M.poll_layout: the same names on a layout switched since)
 M.set_keys(M.key_codes(spec))
 M.answer_key=spec.answer_key~=false and M.key_code(spec.answer_key or M.ANSWER_KEY) or nil
 M.cfg_answer_key=M.answer_key
 M.answer_down,M.answered=nil,nil
 M.fix_answer_key()
 M.switched_text=M.switch_notice(spec.switched)
 log('CHAT_KEY_API '..M.key_api..' key=0x'..string.format('%02x',M.key)..' name='..K.pct(M.key_name(M.key))..
  ' keys='..M.keys_hex()..' names='..K.pct(M.keys_text())..(M.switched_text and ' switched=true' or ''))
 watch_edit_boxes()
 watch_view()
 M.started=true
 log('CHAT_ARMED slot='..o.slot..' clients='..o.clients..' name='..K.pct(M.name)..' key=0x'..string.format('%02x',M.key)..
  ' join='..tostring(cfg.native_gate_join and true or false)..' deaths='..tostring(M.deaths)..
  ' causes='..tostring(M.gate~=nil and type(M.gate.pilot_death_cause)=='function'))
 return M.section
end

-- ---------------------------------------------------------------------------------------------------------------------
-- Test ops (native_gate_ui_replay_script, tools/dev/native_gate_ui_replay_core.lua K.script): a person's chat, scripted.
--   {T,'chat',TEXT[,NAME]}   this client's player says TEXT (as NAME: the name of its lines from now on)
--   {T,'chat_me',TEXT}       /me TEXT                   {T,'chat_name',NAME}   /name NAME
--   {T,'chat_color',WORD}    /color WORD
--   {T,'chat_key'}           the chat key's press (the key's own path, without the keyboard)
--   {T,'chat_char',CP}       the typed character's path on this X4's real layout (gate.ui_char_key): its key and
--                            modifiers pressed by a stand-in key state through M.poll_key; 'opened key=0x....'
--   {T,'chat_vk',KEY}        the same for KEY = vk + 256 * modifiers (F11 = 0x7a; Shift 1, Ctrl 2, Alt 4)
--   {T,'chat_open'}          the box opens              {T,'chat_type',TEXT}   TEXT in the open box (as typed)
--   {T,'chat_send'}          Enter in the box           {T,'chat_close'}       Esc in the box
--   {T,'chat_notice',TEXT}   a system line on this client only
--   {T,'chat_way','own'|'frame'}  the HUD lines without X4's frame, or in it (to compare the two in one game)
--   {T,'chat_look'}          read only: what the box holds and shows
-- TEXT and NAME may be 'hex:<UTF-8 bytes in hex>' (any characters through plans that allow few).
function M.script_call(e,tools)
 local op=e[2]
 local function text(i) return K and K.plan_text(e[i]) or e[i] end
 if op=='chat' then return function() return tostring(M.say('say',text(3),e[4] and text(4))) end end
 if op=='chat_me' then return function() return tostring(M.say('me',text(3))) end end
 if op=='chat_name' then return function() return tostring(M.set_name(text(3))) end end
 if op=='chat_color' then return function() return tostring(M.color(text(3))) end end
 if op=='chat_key' then return function() return tostring(M.open_input('key')) end end
 if op=='chat_char' then return function() return M.press_char(tonumber(e[3]) or 0x2f) end end
 if op=='chat_vk' then return function() return M.press_key(tonumber(e[3]) or 0x7a) end end
 if op=='chat_open' then return function() return tostring(M.open_input('op')) end end
 if op=='chat_type' then return function()
   M.draft=text(3) or ''
   local box=M.tables and M.tables[2]
   if box and type(GetCellContent)=='function' then
    local ok,cell=pcall(GetCellContent,box,1,1)
    if ok and cell then C_call('SetEditBoxText',cell,M.draft) end
   end
   return 'typed='..#M.draft end end
 if op=='chat_send' then return function()
   if not M.input then return 'closed' end
   M.deactivated(M.draft,true,false)
   return 'sent' end end
 if op=='chat_close' then return function()
   if not M.input then return 'closed' end
   M.deactivated(M.draft,false,false)
   return 'closed' end end
 if op=='chat_notice' then return function() M.notice(text(3) or '');return 'noticed' end end
 if op=='chat_way' then return function() M.own.no=text(3)=='frame' or nil;return 'way='..(M.own.no and 'frame' or M.own.off and 'frame (own lines off)' or 'own') end end
 if op=='chat_look' then return function()
   local t=M.now()
   local visible=0
   for _,r in ipairs(view_rows(t,M.input and M.LINES_OPEN or M.LINES)) do if r then visible=visible+1 end end
   local last=M.lines[#M.lines]
   local said={}
   if last then for _,p in ipairs(last.segments) do said[#said+1]=p[1] end end
   -- where the player is (on foot: X4's first person view) and which menus are open, and the stock capture's count of
   -- recorded inputs (players/input/pilot_stock.h recorded=): typing in the open box must not add to it
   local shown={}
   for _,m in ipairs(type(Menus)=='table' and Menus or {}) do if type(m)=='table' and m.shown then shown[#shown+1]=tostring(m.name) end end
   local fp=type(IsFirstPerson)=='function' and select(2,pcall(IsFirstPerson)) or nil
   local recorded
   if M.gate and type(M.gate.pilot_inputs_status)=='function' then
    local ok,text=pcall(M.gate.pilot_inputs_status)
    recorded=ok and type(text)=='string' and text:match(' recorded=(%-?%d+)') or nil
   end
   return 'lines='..#M.lines..' rows='..visible..' shown='..tostring(M.shown)..' input='..tostring(M.input)..' name='..K.pct(M.name)..
    ' history='..#M.section.history..' firstperson='..tostring(fp)..' menus='..(#shown>0 and table.concat(shown,',') or '-')..
    ' recorded='..tostring(recorded or '-')..' last='..K.pct(table.concat(said)) end end
 -- {tick,'menu_state',AT}: the row MENU_STATE at=AT now (by itself it comes once in 1,800 pictures), its text as the answer
 if op=='menu_state' then return function()
   local state=M.menu_state()
   log('MENU_STATE at='..tostring(text(3) or 'op')..' '..state)
   return state end end
 error('unknown chat op '..tostring(op))
end
