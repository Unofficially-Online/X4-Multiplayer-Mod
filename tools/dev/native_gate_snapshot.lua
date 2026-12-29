-- Owned save_009 in a disposable lane only; the runner archives/removes that slot.
local cfg=X4LAN_CONFIG
if not cfg or cfg.native_gate_snapshot~='capture' then return end
local ffi=require('ffi');local C=ffi.C
ffi.cdef[[bool IsPlayerValid(void);bool IsGamePaused(void);double GetCurrentGameTime(void);
bool IsSaveListLoadingComplete(void);void ReloadSaveList(void);const char* GetSaveFolderPath(void);
bool IsFullscreenCutsceneActive(void);const char* GetGameStartName(void);]]
-- The undock step's calls (the docked menu's Undock button, the flight assist key), each declared on its own: X4's UI
-- may have declared them already.
for _,line in ipairs({'typedef uint64_t UniverseID;','UniverseID GetPlayerOccupiedShipID(void);',
  'const char* UndockPlayerShip(bool checkonly);','bool IsFlightAssistActive(void);','void ToggleFlightAssist();',
  'const char* GetSaveInquiryReason(void);','bool IsConversationActive(void);','size_t GetNumNotifications();'}) do
 pcall(ffi.cdef,line)
end
-- Why X4 refuses a save now (its options menu's Save says so in the same words): X4's reason (GetSaveInquiryReason:
-- possible, prohibited, startmenu, conversationactive, conversationrequest, interactivenotification, gamestartflag, ...),
-- whether a conversation runs, how many notifications are queued.
local function save_refusal()
 local function ask(f) local ok,v=pcall(f) return ok and tostring(v) or '?' end
 return 'reason='..ask(function() return ffi.string(C.GetSaveInquiryReason()) end)
  ..' conversation='..ask(function() return C.IsConversationActive() end)
  ..' notifications='..ask(function() return tonumber(C.GetNumNotifications()) end)
end
local path=ffi.string(C.GetSaveFolderPath()):gsub('\\','/'):gsub('/+$','')
-- The capture X4 is profile 45841; the host's own X4 capturing on its Multiplayer page (host-norestart: the launcher's
-- page config sets native_gate_snapshot_menu_after) captures in its own disposable multiplayer profile, named in test_profile.
local own=cfg.native_gate_snapshot_menu_after==true and type(cfg.test_profile)=='string' and cfg.test_profile:match('^%d+$')
local want=own and cfg.test_profile or '45841'
assert(cfg.test_profile==want and path:sub(-#('/'..want..'/save'))=='/'..want..'/save','snapshot outside disposable profile')
assert(cfg.enabled==false,'snapshot requires disabled multiplayer gameplay')
-- Optional: other player starts (tools/dev/native_gate_scenarios.py capture-overlay).
local gamestart=cfg.native_gate_snapshot_gamestart
assert(gamestart==nil or (type(gamestart)=='string' and gamestart:match('^[A-Za-z0-9_]+$')),'invalid snapshot gamestart')
-- native_gate_snapshot_fixed=false captures at the normal frame rate (no fixed-tick DLL): the
-- snapshot is a save file every client loads byte for byte, so the capture clock does not matter.
-- Optional: hulls of per-player starts (tools/dev/native_gate_session_start.py). The overlay's generated MD
-- X4LAN_SessionHulls creates them after the fixture check and before the save, so they get saved IDs.
-- native_gate_snapshot_from_save=true (x4ls resume): the game is not a new one but a save a play session wrote while it
-- ran (the launcher's autoload.lua loads it from save_009). Its twelve fixture ships have fought by then, so the MD cue
-- Respawn puts a fresh fixture beside the player's ship (RestoreActors then answers Ready with the count); the hulls of
-- the per-player starts are created again as in a new session; the result is saved as save_010.
local from_save=cfg.native_gate_snapshot_from_save==true
local slot=from_save and 'save_010' or 'save_009'
local first,respawned
local hulls=cfg.native_gate_snapshot_hulls
assert(hulls==nil or (type(hulls)=='number' and hulls%1==0 and hulls>=1 and hulls<=15),'invalid snapshot hull count')
local fixed=cfg.native_gate_snapshot_fixed~=false and assert(package.loadlib('./extensions/x4_lan_lab/native/x4lan_fixedtick_64.dll','luaopen_x4lan_fixedtick'))() or nil
local owner,spawned,ready,refreshed,saving,done,inspecting,nearby
local hulls_raised,hulls_count,save_wait,save_why
-- X4 asks 'may I save' twice: in SaveGame, and once more three frames later, just before it writes. A call that begins
-- between the two (27 Dec, the Terran cadet's wingmate) makes the second answer no: gameSaved then says so, and no file was
-- opened. The save is asked for again, SAVE_AGAIN real seconds later at the earliest, once X4 allows it (frame()).
local SAVE_TRIES=5       -- so many refused in a row stop the capture
local SAVE_AGAIN=1       -- real seconds (the game may be paused)
local save_fails=0
local save_failed_at
local own_seat_asked   -- game time of the last seat click of player 1's own hull (below)
-- Optional: a start whose player stands on a station beside a ship its start docks there (native_gate_session_start.py
-- base form 'seat'): the overlay's generated MD X4LAN_SessionSeat seats the player in that ship (X4's teleport_player)
-- before the fixture is spawned beside the station. The value is that ship's macro.
local seat=cfg.native_gate_snapshot_seat
assert(seat==nil or (type(seat)=='string' and seat:match('^[a-z0-9_]+$')),'invalid snapshot seat macro')
-- The longest wait for X4 to allow the save, in game seconds: 180; a test's shorter one (native_gate_snapshot_save_wait,
-- X4LS_TEST_CAPTURE_SAVE_WAIT: session.capture_save_wait_tail) makes X4's refusal end the capture.
local save_wait_limit=cfg.native_gate_snapshot_save_wait or 180
assert(type(save_wait_limit)=='number' and save_wait_limit>0,'invalid snapshot save wait')
local SEAT_FROM=5        -- game seconds: the start scripts make the ship in their first seconds
local SEAT_LIMIT=60      -- game seconds of asking: no such ship by then stops the capture
local SEAT_EVERY=2       -- game seconds between two asks
local SEAT_SETTLE=2      -- game seconds after the seat before the fixture
local seat_waited=0      -- game seconds spent asking; a fullscreen cutscene in between (frame() skips it) does not count
local seat_last
local seat_asked
local seat_answer
local seated
-- Optional (base forms 'docked' and 'seat', with the seat): the player's ship then leaves the station by X4's own undock,
-- the docked menu's Undock button (UndockPlayerShip), and the session starts in open space just outside the start's
-- station. 23 Nov 2026, live: a session that began docked stopped at its first tick (the trade start, reason 155
-- authority_lost: the gate's first pass needs X4's flight authority test 0xd8dd50, the Agent flying the ship or flight
-- control off with flight assist on, and a docked ship is not flying), and the fixture of a docked player lay 6 km off
-- at 'inzone' attention (intro, tutorial, scientist, terran2). Out of the station, the fixture waits 2-3 km away at
-- 'nearby' as in every space start, and the gate begins from the state it begins from in those.
local undock=cfg.native_gate_snapshot_undock==true
local UNDOCK_EVERY=5       -- game seconds between two undock asks while the ship is still docked
local UNDOCK_LIMIT=90      -- game seconds of asking: a ship still in the station by then stops the capture
local UNDOCK_SETTLE=10     -- game seconds after the ship is out (X4 flies it clear of the dock) before the fixture
local ASSIST_SETTLE=3      -- game seconds after the flight assist key for the assist to be on
local undock_waited=0
local undock_last
local undock_asked
local undock_answer        -- UndockPlayerShip's last answer ('granted' once the undock goes)
local free_asked
local free_answer          -- MD X4LAN_SessionSeat Free: 1 = the ship is not docked and its parent is a zone
local undocked             -- game time the ship was out
local assist_toggled       -- game time the flight assist key was pressed (once)
-- Every stage the capture waits on has a row (WAIT stage=NAME), when the stage begins and every WAIT_EVERY game seconds
-- while it lasts, so a capture that hangs names its stage (23 Nov 2026: the intro start's capture waited 900 s after
-- GAMESTART without a word). The fixture MD has FIXTURE_LIMIT game seconds to answer the Spawn.
local WAIT_EVERY=30
local FIXTURE_LIMIT=60
local wait_stage
local wait_logged
local spawn_asked
local ready_count
local refused
local function log(s) DebugError('[X4LAN] NATIVE_SNAPSHOT '..s) end
local function waiting(stage,detail)
 local time=C.GetCurrentGameTime()
 if stage==wait_stage and time<wait_logged+WAIT_EVERY then
  return
 end
 wait_stage=stage
 wait_logged=time
 log('WAIT stage='..stage..' time='..string.format('%.17g',time)..(detail and ' '..detail or ''))
end
RegisterEvent('X4LAN_SessionHulls.Ready',function(_,count) hulls_count=tonumber(count) or -1 end)
RegisterEvent('X4LAN_SessionSeat.Seated',function(_,answer) seat_answer=tonumber(answer) or 0 end)
RegisterEvent('X4LAN_SessionSeat.Free',function(_,answer) free_answer=tonumber(answer) or 0 end)
-- The seat step of frame(): true while the player is not seated (and settled) yet.
local function seating(time)
 if not seat or (seated and time>=seated+SEAT_SETTLE) then
  return false
 end
 if seated or time<SEAT_FROM then
  waiting(seated and 'seat_settle' or 'start')
  return true
 end
 if seat_last then
  seat_waited=seat_waited+math.min(time-seat_last,SEAT_EVERY)
 end
 seat_last=time
 if seat_answer==1 then
  seated=time
  log('SEATED macro='..seat..' time='..string.format('%.17g',time))
  return true
 end
 assert(seat_waited<SEAT_LIMIT,'no ship '..seat..' of the player to seat it in')
 waiting('seat','ship='..seat..' answer='..tostring(seat_answer))
 if not seat_asked or time>=seat_asked+SEAT_EVERY then
  seat_asked=time
  seat_answer=nil
  AddUITriggeredEvent('X4LAN_SessionSeat','Seat',{macro=seat})
 end
 return true
end
-- The undock step of frame(), after the seat: true while the player's ship is not out of the station and settled.
local function undocking(time)
 if not undock then
  return false
 end
 if undocked then
  if time<undocked+UNDOCK_SETTLE then
   waiting('undock_settle')
   return true
  end
  if C.IsFlightAssistActive() then
   return false
  end
  -- out and clear, flight assist off: X4's own flight assist toggle once (the key a person presses), then the check again
  if not assist_toggled then
   assist_toggled=time
   log('ASSIST_TOGGLE time='..string.format('%.17g',time))
   C.ToggleFlightAssist()
   return true
  end
  assert(time<assist_toggled+ASSIST_SETTLE,'flight assist stays off after the undock')
  waiting('assist','the flight assist key was pressed; the assist is not on yet')
  return true
 end
 if undock_last then
  undock_waited=undock_waited+math.min(time-undock_last,UNDOCK_EVERY)
 end
 undock_last=time
 if free_answer==1 then
  undocked=time
  log('UNDOCKED time='..string.format('%.17g',time)..' answer='..tostring(undock_answer))
  waiting('undock_settle')
  return true
 end
 assert(undock_waited<UNDOCK_LIMIT,'the player ship is not out of the station (undock '..tostring(undock_answer)..
  ', free '..tostring(free_answer)..')')
 local ship=C.GetPlayerOccupiedShipID()
 local docked=tonumber(ship)~=0 and GetComponentData(ConvertStringToLuaID((tostring(ship):gsub('ULL$',''))),'isdocked')
 if docked and undock_answer~='granted' and (not undock_asked or time>=undock_asked+UNDOCK_EVERY) then
  undock_asked=time
  undock_answer=ffi.string(C.UndockPlayerShip(false))
  log('UNDOCK_ASK answer='..undock_answer..' time='..string.format('%.17g',time))
 end
 if not free_asked or time>=free_asked+SEAT_EVERY then
  free_asked=time
  free_answer=nil
  AddUITriggeredEvent('X4LAN_SessionSeat','Free',{})
 end
 waiting('undock','docked='..tostring(docked)..' undock='..tostring(undock_answer)..' free='..tostring(free_answer))
 return true
end
RegisterEvent('X4LAN_NativeGate.Ready',function(_,count)
 -- a player session's capture has no fixture (native_gate_snapshot_no_fixture: native_gate_scenarios.capture_battle_md)
 ready_count=tonumber(count)
 ready=C.GetCurrentGameTime()
 log('ACTORS_READY count='..tostring(ready_count)..' time='..string.format('%.17g',ready))
end)
-- The capture copy of the fixture MD answers a Spawn its guard refuses (native_gate_scenarios.FIXTURE_REFUSED).
RegisterEvent('X4LAN_NativeGate.Refused',function(_,why)
 refused=tostring(why)
end)
RegisterEvent('gameSaved',function(_,success)
 if saving and not done then
  if success~=true and success~=1 then
   save_fails=save_fails+1
   save_failed_at=getElapsedTime()
   saving=nil
   log('SAVE_FAILED count='..save_fails..' time='..string.format('%.17g',C.GetCurrentGameTime())..' '..save_refusal())
   -- the pause of this capture off again: a call X4 waits for ends only while the game runs
   Unpause()
   if C.IsGamePaused() then Unpause(true) end
   return
  end
  done=true
  log('SAVED slot='..slot..' time='..string.format('%.17g',C.GetCurrentGameTime())..' failed='..save_fails)
 end
end)
RegisterEvent('X4LAN_NativeGate.Attention',function(_,count) nearby=tonumber(count) end)
-- native_gate_snapshot_menu_after (X4MP_HOST_SAME_X4: the host's own X4 makes the capture, netlobby.SameX4Capture): once
-- the launcher has put the page's config back (ui/config.lua no longer names a session: the save is copied, or the
-- capture failed), this X4 leaves the new game for its start menu as X4's own Exit to main menu does, back on the page.
local menu_after=cfg.native_gate_snapshot_menu_after==true
local menu_seen,menu_left=0,false
local function page_back()
 local chunk=loadfile('./extensions/x4_lan_lab/ui/config.lua')
 if not chunk then return false end
 local env={};setfenv(chunk,env)
 if not pcall(chunk) then return false end
 local lobby=type(env.X4LAN_CONFIG)=='table' and env.X4LAN_CONFIG.lobby
 return type(lobby)=='table' and not lobby.session
end
local function menu_watch()
 if not menu_after or menu_left then return end
 pcall(ffi.cdef,'const char* GetGameStartName(void);')
 local okname,name=pcall(function() return ffi.string(C.GetGameStartName()) end)
 if not okname or name=='startmenu' then return end   -- never a quit from the start menu itself
 local t=getElapsedTime()   -- real time: the game's clock may be paused
 if t-menu_seen<1 and t>=menu_seen then return end
 menu_seen=t
 if not page_back() then return end
 menu_left=true
 local ok,why=false,'no QuitModule'
 if type(QuitModule)=='function' then ok,why=pcall(QuitModule) end
 log('MENU_AFTER quit_module ok='..tostring(ok)..(why and ' why='..tostring(why) or ''))
end
local function frame()
 menu_watch()
 if done then return end
 if fixed and not owner then owner=assert(fixed.start('fixed60'));log('FIXED60 armed') end
 if not C.IsPlayerValid() then
  waiting('player','X4 has no valid player yet')
  return
 end
 -- Story starts may open with a fullscreen intro; spawn and inspect only outside it.
 if C.IsFullscreenCutsceneActive() then
  waiting('cutscene','a fullscreen cutscene runs')
  return
 end
 local time=C.GetCurrentGameTime()
 first=first or time
 if from_save then
  if time<first+3 then return end   -- the loaded game's first seconds
  if not spawned then
   local started=ffi.string(C.GetGameStartName())
   assert(gamestart==nil or started==gamestart,'snapshot gamestart mismatch '..started)
   log('LOADED id='..started..' time='..string.format('%.17g',time))
   spawned=time;AddUITriggeredEvent('X4LAN_NativeGate','Respawn',{});return
  end
  if not respawned then
   if time<spawned+1 then return end
   respawned=true;AddUITriggeredEvent('X4LAN_NativeGate','RestoreActors',{});return
  end
  assert(ready or time<spawned+30,'the loaded save gave no fixture (no player ship, or no X4LAN_NativeGate Spawn state)')
 end
 if not spawned and seating(time) then return end
 if not spawned and undocking(time) then return end
 if not spawned and time>=5 then
  local started=ffi.string(C.GetGameStartName())
  assert(gamestart==nil or started==gamestart,'snapshot gamestart mismatch '..started)
  log('GAMESTART id='..started..' time='..string.format('%.17g',time))
  spawned=true
  spawn_asked=time
  AddUITriggeredEvent('X4LAN_NativeGate','Spawn',{})
  return
 end
 if not spawned then
  waiting('start','the fixture is asked for at game second 5')
  return
 end
 assert(not refused,'the fixture MD refused the Spawn: '..tostring(refused))
 if not ready then
  waiting('fixture','Spawn asked'..(spawn_asked and ' at '..string.format('%.17g',spawn_asked) or '')..', no Ready yet')
  assert(not spawn_asked or time<spawn_asked+FIXTURE_LIMIT,'the fixture MD gave no answer to the Spawn in '..FIXTURE_LIMIT..
   ' s (its guard: the start module and a player ship)')
  return
 end
 assert(ready_count==12 or (cfg.native_gate_snapshot_no_fixture==true and ready_count==0),'snapshot fixture incomplete: '..tostring(ready_count)..' of 12')
 if time<ready+2 then
  waiting('fixture_settle')
  return
 end
 if saving then
  waiting('saved','the save was asked for; no gameSaved yet')
  return
 end
 assert(save_fails<SAVE_TRIES,'native snapshot save failed '..save_fails..' times')
 if save_failed_at then
  local since=getElapsedTime()-save_failed_at
  if since>=0 and since<SAVE_AGAIN then
   waiting('save_again','X4 refused the save it had allowed; asked again')
   return
  end
  save_failed_at=nil
 end
 if not inspecting then inspecting=true;AddUITriggeredEvent('X4LAN_NativeGate','InspectAttention',{});return end
 if nearby==nil then
  waiting('attention','InspectAttention asked; no answer yet')
  return
 end
 assert(nearby==12 or (cfg.native_gate_snapshot_no_fixture==true and nearby==0),'snapshot requires all 12 actors at nearby attention (nearby='..tostring(nearby)..')')
 if hulls then
  assert(hulls_raised or hulls_count==nil,'session hulls answered before the request')
  if not hulls_raised then
   hulls_raised=true;log('HULLS_REQUEST count='..hulls)
   AddUITriggeredEvent('X4LAN_SessionHulls','Create',{count=hulls});return
  end
  if hulls_count==nil then
   -- player 1's own hull (native_gate_snapshot_player_hull, new-session --hull 1): teleport_player puts the player aboard
   -- a capital ship's bridge but not at its helm (live 5 Dec, a carrier); the seat's own action then, as a person's click
   -- on the pilot's seat (the mission bot's seat finder, native_gate_bot_ship_find.lua), every 2 game seconds
   local time=C.GetCurrentGameTime()
   if cfg.native_gate_snapshot_player_hull==true and X4LAN_MISSION_BOT and X4LAN_MISSION_BOT.ship_seat and
      (not own_seat_asked or time>=own_seat_asked+2) then
    own_seat_asked=time
    local M=X4LAN_MISSION_BOT
    for _,line in ipairs({'UniverseID GetPlayerOccupiedShipID(void);','UniverseID GetPlayerID(void);',
      'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);'}) do pcall(ffi.cdef,line) end
    local function plain(v) return tostring(v):match('(%d+)') or '0' end
    if tonumber(C.GetPlayerOccupiedShipID())==0 then
     local ship=C.GetContextByClass(C.GetPlayerID(),'ship',false)
     if tonumber(ship)~=0 then
      local ctx={C=C,tools={},plain=plain,u64=function(id) return ffi.new('UniverseID',ConvertStringTo64Bit(plain(id))) end,
       word=function(v) return (tostring(v):gsub('%s+','_')) end}
      local ok,seat=pcall(M.ship_seat,ctx,plain(ship))
      local done=ok and seat and C.PerformCompSlotPlayerAction(seat.slot,seat.id)
      log('OWN_SEAT_TRY ship='..plain(ship)..' seat='..tostring(ok and seat and seat.position)..' done='..tostring(done)..
       (ok and '' or ' error='..tostring(seat)))
     end
    end
   end
   waiting('hulls','Create asked for '..hulls..'; no Ready yet')
   return
  end
  assert(hulls_count==hulls,'session hulls incomplete: '..tostring(hulls_count)..' of '..hulls)
  if not refreshed then log('HULLS_READY count='..hulls) end
 end
 if not refreshed then C.ReloadSaveList();refreshed=true;return end
 if not C.IsSaveListLoadingComplete() then
  waiting('savelist','the save list is loading')
  return
 end
 for _,entry in pairs(GetSaveList({[slot]=true}) or {}) do assert(entry.filename~=slot,'snapshot slot occupied') end
 -- A story start can open with talk during which X4 refuses a save (the Terran cadet's wingmate speaks from second 6):
 -- wait for it to end, at most 180 s of game time (save_wait_limit). The rows say X4's reason (save_refusal; live 4 Dec
 -- 'cutscene', the wingmate's call on the monitor, for 8.5 s), and again when it changes;
 -- a capture that ends here is made again with a fresh X4 (session.capture_snapshot).
 if not IsSavingPossible(false) then
  local why=save_refusal()
  if not save_wait then save_wait,save_why=time,why;log('SAVE_WAIT time='..string.format('%.17g',time)..' '..why)
  elseif why~=save_why then save_why=why;log('SAVE_REFUSED time='..string.format('%.17g',time)..' '..why) end   -- another reason
  assert(time<save_wait+save_wait_limit,'native saving unavailable ('..why..')')
  waiting('save_possible','X4 allows no save yet: '..why)
  return
 end
 if not C.IsGamePaused() then Pause() end
 saving=true;log('SAVE_REQUEST time='..string.format('%.17g',time))
 SaveGame(slot,'Native lockstep disposable starting fixture')
end
SetScript('onUpdate',function()
 local ok,why=pcall(frame)
 if not ok then done=true;log('ERROR '..tostring(why)) end
end)
