-- UI replay, Lua half (config native_gate_ui_replay, default off; src/native/engine/presentation/ui/replay/ui_replay.h,
-- reports/LOCKSTEP-UI-REPLAY-20261030.txt). Stock menus call a few world-changing functions as Lua C globals, the
-- native hooks cannot see those: here they are wrapped by name (the menus look them up at each call), encoded as
-- events of this client's slot and handed to the gate's queue, so they keep their order with the native events.
-- At the apply tick every client's probe frame runs them through the stock function, canonical, with the same
-- arguments. Nothing runs locally before that. Pure Lua apart from the double's bytes; the engine is injected.
X4LAN_UI_REPLAY_CORE={}
local K=X4LAN_UI_REPLAY_CORE
local ffi=require('ffi')
K.FAMILY={travel=1,target=2,orders=4,autopilot=8,dock=16,weapons=32,missiles=64,queue=128,events=256,flight=512,
 trade=1024,missions=2048,build=4096,assets=8192,conversation=16384,faction=32768,inventory=524288}   -- docs/LOCKSTEP-REGISTRY.txt; trade: X4LAN_UI_TRADE below (presentation/ui/menus/ui_trade.h);
 -- build, assets: native_gate_ui_build_core.lua (presentation/ui/menus/ui_build.h); missions, conversation: players/missions/ui_missions.h;
 -- faction: X4LAN_UI_FACTION below (players/factions/ui_faction.h); inventory: native_gate_ui_inventory_core.lua
K.ALL=63   -- true: the families of the first runs; missiles (pilot fire, target), queue, events and flight are listed by name
K.OP_ORDERS_CLEAR,K.OP_ORDERS_CLEAR2,K.OP_LUA_CALL=0x41,0x42,0x43
K.OP_QUEUE,K.OP_QUEUE_PARAM,K.OP_QUEUE_LIST=0x44,0x45,0x46   -- the queue editor (presentation/ui/replay/ui_replay.h)
K.OP_LUA_GLOBAL=0x47   -- the events family (P3, slot 1): a Lua C global by its number in K.GLOBALS, then its arguments
K.GLOBALS={'AddUITriggeredEvent','SignalObject'}   -- the order is the wire's (presentation/ui/replay/ui_replay.h UIREP_LUA_GLOBALS)
K.TRANSFER_SCREEN='X4LAN_Transfer'   -- transfers between players: stamped at the apply (native_gate_transfer_core.lua K.SCREEN)
K.MOD_SCREEN='X4LAN_Mod'   -- the options of mods: answered at the apply, never handed to X4 (native_gate_mod_options_core.lua K.SCREEN)
-- Signals of ours (on the galaxy) whose MD cue acts as the signalling slot's player: a slot 2..N's replayed one runs in
-- its scope with the generation open (gate.mpp_generate), so the instance is that slot's. x4lan_ai_dock: MD AiDock.
K.SLOT_SIGNALS={x4lan_ai_dock=true,x4lan_wing_attack=true,x4lan_wing_resume=true,   -- x4lan_wing_*: MD WingKey
 x4lan_article=true}   -- MD Article (K.article_page)
-- AddUITriggeredEvent calls that are UI-only, one per client, by {screen, control}: a session's players hand them to nobody (no
-- MD cue of the base game or a DLC listens for the screen; a mod's cue that names no screen would act on one PC alone).
-- Mirrors: tools/dev/ui_guard_inventory.py UI_ONLY_EVENTS,
-- presentation/ui/replay/ui_guard.h uiguard_ui_only. TopLevelMenu '': Helper's show of the HUD's top level menu (every client at the
-- first game plan change after a load, after an undock, and whenever a menu closes in flight).
K.UI_ONLY={{'TopLevelMenu',''}}
-- Missions and conversations of slot 1 (players/missions/ui_missions.h, reports/LOCKSTEP-UI-MISSIONS-20261101.txt): the guard's hook
-- captures the mission exports natively (op 0x48, applied by gate.ui_missions_run); the conversation globals are wrapped
-- here (op 0x49: the number in this list, then the codec; the native side numbers them the same, uimis_conv_names).
K.OP_MISSION,K.OP_CONVERSATION=0x48,0x49
K.MISSION_ASK_OFFER=10   -- of them the question before an offer's accept (ASK_OFFER)
K.MISSION_ASK=6   -- the first kind of op 0x48 that is no export (ui_missions types.rs ASK, HAVE)
K.OP_BULK=0x4b   -- a part of a selection's order batch (presentation/ui/menus/ui_bulk.h, native_gate_ui_bulk_orders)
K.CONVERSATION={'StartConversationFromMenu','StartSubConversationFromMenu','ProceedFromMenu','ReturnFromMenu','CancelConversation',
 'UnsuspendConversation','SelectDialogOption','SelectBackOption'}
K.MISSIONS_NOTICE_TICKS=90   -- the info line of a slot 2+ refusal at most this often
K.CONVERSATION_ROUTINE={UnsuspendConversation=true,CancelConversation=true,ReturnFromMenu=true}   -- a closing menu's own calls (conversation_routine)
K.CONVERSATION_OTHER='Multiplayer: another player is in a conversation - nothing happened.'
K.CONVERSATION_RUNNING='Multiplayer: another conversation is running - nothing happened.'
-- Hiring a person who stands on a station (md/conversations.xml DefaultComm 'g_hireworksomewhere' opens the map in mode
-- 'hire'; reports/LOCKSTEP-ON-FOOT-20261101.txt): MapMenu.buttonHire pays the fee with TransferPlayerMoneyTo to the NPC's
-- station (the trade family refuses that: not the slot's container) and answers the conversation with ProceedFromMenu
-- ('g_hire', {target, role, ispost}); MD's assign_hired_actor follows. With the conversation family that click is a hire
-- scope: slot 1's fee is this family's event (op 0x49, number K.HIRE_MONEY = players/missions/ui_missions.h UIMIS_C_HIRE_MONEY) in
-- call order with the ProceedFromMenu, both run on every client at the apply; slots 2+: the whole click is refused (no fee
-- without the hire). The fee is the player faction's money: the shared wallet in coop, slot 1's own (player) in factions.
K.HIRE_MONEY=16
-- A fleet ship's question answered (the key or the click on its notification: RaisePlayerInteractionEvent): number
-- K.ANSWER = UIMIS_C_ANSWER with the notification's sequence number, captured natively (presentation/ui/menus/md_media.h); every
-- client raises the event at the apply (gate.md_media_answer). With conversation owners (p.conv_slots) any player answers:
-- the answer takes the conversation for its slot first, as a start does, so the conversation the ship's script starts
-- next is that player's (its dialog on that player's screen); a conversation already running refuses it, the same on
-- every client ('busy'). Without them slot 1's only.
K.ANSWER=17
-- The conversation owner's own INPUT_ACTION_DIALOG_SKIPLINE (presentation/ui/replay/conversation_cancel.h cvc_dialog_key): number
-- K.SKIPLINE = UIMIS_C_SKIPLINE, no arguments; every client runs X4's dialog handler with the skip id at the apply
-- (gate.conversation_skipline), the owner's alone. Another player's key never skips: its client keeps the line.
K.SKIPLINE=18
-- A mission offer's interaction (the target monitor's click on an offer: RaisePlayerInteractionEvent of a 'missionoffer
-- interaction'): number K.OFFER = UIMIS_C_OFFER with the offer cue's reference, captured natively (players/missions/
-- ui_missions/capture.h, native_gate_offer_monitor); every client raises X4's own interaction for that offer as the clicking
-- player at the apply, so the conversation and briefing that follow are that player's.
K.OFFER=19
K.HIRE_SCOPES={MapMenu={'buttonHire'}}
K.COMM_ACTION='comm'   -- the interact menu's player action type of Comm (menu_interactmenu.lua: buttonComm off the map only)
-- The UI guard (presentation/ui/replay/ui_guard.h, native_gate_ui_guard): its groups in the native order (bit 1 << index-1).
K.GUARD_GROUPS={'flight','orders','fleet','trade','faction','assets','build','conflict','missions','events','conversation','session','cheat','editor','mods','reads'}
K.GUARD_NOTICE_TICKS=90   -- the info line of a refusal at most this often
K.PLACE_ROW_TICKS=300   -- a told place that changed nothing: its row at most this often for each player (S.place_row)
K.EVENT_MAX=200
-- One event carries 160 bytes (presentation/ui/replay/ui_replay.h UIREP_EVENT_FIT). An order whose parameters need more travels in
-- parts: the interact menu's "Deploy" on a place (DeployObjectAtPosition: the place, the macro, the amount) is 223
-- bytes and was refused as too_long, so a fleet ship could not be sent to drop a satellite or a probe (found by
-- tools/dev/action_tests.py mining, 19 Nov). A part begins with a byte no argument count can be: PART_FIRST and a
-- chunk, PART_MORE and a chunk, ..., PART_LAST and the rest; the receiver joins a slot's parts in the order they arrive.
K.EVENT_FIT,K.PART_MORE,K.PART_LAST,K.PART_FIRST,K.PART_DATA,K.PARTS_MAX=160,0xf0,0xf1,0xf2,159,4
K.REF_HEX=24
-- cue_luaid, cue_id: an MD cue (a mission or offer ID), not a component (players/missions/ui_missions.h: ID and module check).
local TAG={['nil']=0,['false']=1,['true']=2,number=3,string=4,luaid=5,id=6,table=7,cue_luaid=8,cue_id=9}
local DEPTH_MAX,ITEMS_MAX,STRING_MAX=4,32,64
-- A mod's long event (native_gate_mod_options_core.lua, K.WIDE below): wider limits, on both sides, while ctx.wide is set.
local DEPTH_WIDE,ITEMS_WIDE,STRING_WIDE=8,255,255
K.WIDE_MAX=4096   -- bytes of such an event
K.WIDE_WHY={too_long=true,string=true,table=true,depth=true}   -- why a call does not fit one event though it may fit pieces

-- true = every family; a list names them. Returns the mask, or nil and the reason.
function K.families(value)
 if value==true then return K.ALL end
 if type(value)~='table' or #value==0 then return nil,'native_gate_ui_replay must be true or a list of travel, target, orders, autopilot, dock, weapons, missiles, queue, events, flight, trade, missions, build, assets, conversation, faction, inventory' end
 local mask=0
 for _,name in ipairs(value) do
  local bit=K.FAMILY[name]
  if not bit then return nil,'unknown family '..tostring(name) end
  if math.floor(mask/bit)%2==1 then return nil,'family listed twice '..name end
  mask=mask+bit
 end
 return mask
end

-- What a row shows of an events call: AddUITriggeredEvent's screen/control, SignalObject's signal; letters, digits and _ . -
-- as they are, anything else '?', 20 characters each (the native guard's rows use the same text).
local function arg_text(v)
 if v==nil then return '' end
 return (tostring(v):sub(1,20):gsub('[^%w_%.%-]','?'))
end
function K.args_text(name,...)
 local a,b=...
 if name=='AddUITriggeredEvent' then return arg_text(a)..'/'..arg_text(b) end
 if name=='SignalObject' then return arg_text(b) end
 return '-'
end
-- Player 1's client speaks for the player and, with mods that have Lua, for the game (native_gate_mod_answers_core.lua): the
-- answer to a question that is nobody's, a clock. A fourth argument, which X4's call does not have, says that it is the
-- player's own word: a mod's scripts hear it as player 1's, as a word of players 2..N in their scope. X4 only queues a word
-- and hands it out later, so the word itself carries that: K.OWN_MARK behind the control's name, taken off again by the
-- library before a script hears it (mpp_ui_word_own; gate.mpp_mod_word says that it will). A sign that X4's saves keep: a
-- word may wait in one, and X4 writes a byte below 0x20 as another sign.
K.OWN_MARK='\127'
function K.said_by_1(slot,name,args,n) return slot==1 and name=='AddUITriggeredEvent' and n==4 and args[4]==true end
-- A UI-only AddUITriggeredEvent (K.UI_ONLY): exact screen and control.
function K.ui_only(name,screen,control)
 if name~='AddUITriggeredEvent' then return false end
 for _,e in ipairs(K.UI_ONLY) do if screen==e[1] and control==e[2] then return true end end
 return false
end

-- The arguments of a captured AddUITriggeredEvent as they travel. The helper's show of a menu carries the menu's own
-- parameters; the hire map of a crew member ("Work somewhere else" on the crew page) names the person by its ship and its
-- seed ({'signal', ship, 0, seed}: menu_map.lua), and the seed, no component, stays out. No stock script reads it (they ask
-- for the map's opening alone). The menu's own table is left as it is.
function K.event_args(name,args)
 local p=args[3]
 if name~='AddUITriggeredEvent' or args[1]~='MapMenu' or args[2]~='' or type(p)~='table' or p[6]~='hire' or type(p[7])~='table' or p[7][4]==nil then return args end
 local out,param,mode={},{},{}
 for k,v in pairs(args) do out[k]=v end
 for k,v in pairs(p) do param[k]=v end
 for k,v in pairs(p[7]) do mode[k]=v end
 mode[4]=nil;param[7]=mode;out[3]=param
 return out
end
-- With dynamic sector loading each PC makes the person behind a mission offer itself (the offer's cue does), under an ID
-- of its own, and the others cannot find it. So a signal to that person for an offer (the menus' accept) travels without
-- them; the offer has a lasting name, and every PC signals the person of its own offer at the apply.
K.OFFER_SIGNALS={accept=true,decline=true}
function K.offer_signal(name,args) return name=='SignalObject' and K.OFFER_SIGNALS[args[2]] and args[3]~=nil end
function K.sectors_apart(gate) return gate.split_attention_state~=nil and (gate.split_attention_state())==2 end
-- The hire map without a conversation ("Work somewhere else" from a crew page, no fee: buttonHire's 'signal' branch): not
-- the conversation family's hire scope. Its confirm is AssignHiredActor (the assets family, any slot).
function K.hire_signal(menu)
 local m=type(menu)=='table' and menu.modeparam
 return type(m)=='table' and m[1]=='signal' and m[3]==0
end

-- native_gate_ui_guard: 'all' (or true) or a list of groups. Returns the mask, or nil and the reason.
function K.guard_groups(value)
 if value=='all' or value==true then return 2^#K.GUARD_GROUPS-1 end
 local why='native_gate_ui_guard must be all or a list of '..table.concat(K.GUARD_GROUPS,', ')
 if type(value)~='table' or #value==0 then return nil,why end
 local mask,seen=0,{}
 for _,name in ipairs(value) do
  local bit
  for i,g in ipairs(K.GUARD_GROUPS) do if g==name then bit=2^(i-1) end end
  if not bit or seen[name] then return nil,why end
  seen[name]=true;mask=mask+bit
 end
 return mask
end

-- The wait before the first step (native_gate_ui_guard_wait): the world loads, X4's Lua runs, and nothing captures a call
-- yet. The guard is in from the load's request and refuses the deeds of these groups there. true: these; 'count': none, its row counts every
-- call; or a list of groups. Returns the mask, or nil and the reason.
K.WAIT_GROUPS={'orders','fleet','trade','assets','build','conflict'}
function K.wait_groups(value)
 if value=='count' then return 0 end
 local mask=type(value)=='table' and K.guard_groups(value) or value==true and K.guard_groups(K.WAIT_GROUPS)
 if mask then return mask end
 return nil,"native_gate_ui_guard_wait must be true, 'count' or a list of "..table.concat(K.GUARD_GROUPS,', ')
end
-- The wait's frames, from the arming on: a row at its begin and its end, and at a refusal X4's own sound for what cannot be done and a
-- row (at most K.WAIT_ROWS); nothing on the screen. The function returned is asked every frame until it answers false.
K.WAIT_ROWS=20
function K.wait_frames(gate,log,sound)
 local begun,told,rows=false,0,0
 return function()
  local state,refused,row=gate.ui_guard_wait_status()
  if state~=1 and state~=2 then log((state==3 and 'UI_GUARD_WAIT_OVER ' or 'UI_GUARD_WAIT_OFF ')..tostring(row));return false end
  if state==1 then return true end
  if not begun then begun=true;log('UI_GUARD_WAIT_BEGUN '..tostring(row)) end
  if refused>told then
   told,rows=refused,rows+1
   pcall(sound)
   if rows<=K.WAIT_ROWS then log('UI_GUARD_WAIT_REFUSED '..tostring(row)) end
  end
  return true
 end
end

local function byte_hex(b) return string.format('%02x',b) end
local function double_hex(v)
 local d=ffi.new('double[1]',v);local p=ffi.cast('const uint8_t*',d);local out={}
 for i=0,7 do out[#out+1]=byte_hex(p[i]) end
 return table.concat(out)
end
local function hex_double(h)
 local d=ffi.new('double[1]');local p=ffi.cast('uint8_t*',d)
 for i=0,7 do p[i]=tonumber(h:sub(2*i+1,2*i+2),16) end
 return tonumber(d[0])
end
-- Canonical order: numbers ascending, then strings ascending, so every client gets one encoding of a table.
local function sorted_keys(t)
 local numbers,strings={},{}
 for k in pairs(t) do
  if type(k)=='number' then numbers[#numbers+1]=k
  elseif type(k)=='string' then strings[#strings+1]=k
  else return nil end
 end
 table.sort(numbers);table.sort(strings)
 for _,k in ipairs(strings) do numbers[#numbers+1]=k end
 return numbers
end
local encode_value
function encode_value(v,ctx,depth)
 local kind=type(v)
 if kind=='nil' then return byte_hex(TAG['nil']) end
 if kind=='boolean' then return byte_hex(v and TAG['true'] or TAG['false']) end
 if kind=='number' then
  if v~=v or v==math.huge or v==-math.huge then return nil,'number' end
  return byte_hex(TAG.number)..double_hex(v)
 end
 if kind=='string' then
  if #v>(ctx.wide and STRING_WIDE or STRING_MAX) then return nil,'string' end
  local out={byte_hex(TAG.string),byte_hex(#v)}
  for i=1,#v do out[#out+1]=byte_hex(v:byte(i)) end
  return table.concat(out)
 end
 if kind=='userdata' or kind=='cdata' then
  local ref,bad=ctx.ref(v)
  if ref then return byte_hex(kind=='userdata' and TAG.luaid or TAG.id)..ref end
  local cue=ctx.cue_ref and ctx.cue_ref(v)
  if cue then return byte_hex(kind=='userdata' and TAG.cue_luaid or TAG.cue_id)..cue end
  return nil,bad and 'bad_id('..bad..')' or 'unmapped'
 end
 if kind=='table' then
  if depth>=(ctx.wide and DEPTH_WIDE or DEPTH_MAX) then return nil,'depth' end
  local keys=sorted_keys(v)
  if not keys or #keys>(ctx.wide and ITEMS_WIDE or ITEMS_MAX) then return nil,'table' end
  local out={byte_hex(TAG.table),byte_hex(#keys)}
  for _,k in ipairs(keys) do
   local a,why=encode_value(k,ctx,depth+1)
   if not a then return nil,why end
   local b,why2=encode_value(v[k],ctx,depth+1)
   if not b then return nil,why2 end
   out[#out+1]=a;out[#out+1]=b
  end
  return table.concat(out)
 end
 return nil,'type'
end
-- The events of a call that is longer than one: PART_FIRST..chunk, PART_MORE..chunk, ..., PART_LAST..chunk.
function K.split_call(hex)
 local out,size={},K.PART_DATA*2
 for at=1,#hex,size do out[#out+1]=byte_hex(at+size>#hex and K.PART_LAST or at==1 and K.PART_FIRST or K.PART_MORE)..hex:sub(at,at+size-1) end
 return out
end
-- A slot's event of a call at its apply: the whole call's hex; nil,'part' while more follows; nil and a reason for a
-- part without its beginning (the sender's queue was full on the way) or too many parts: nothing runs, the same on
-- every client. `parts` holds what each slot has sent so far; a whole call or a new first part drops an unfinished one.
function K.join_call(parts,slot,hex)
 local head=tonumber(hex:sub(1,2),16)
 if head~=K.PART_FIRST and head~=K.PART_MORE and head~=K.PART_LAST then parts[slot]=nil;return hex end
 if head==K.PART_FIRST then parts[slot]=hex:sub(3);return nil,'part' end
 if not parts[slot] then return nil,'orphan' end
 local so_far=parts[slot]..hex:sub(3)
 if #so_far/2>K.PART_DATA*K.PARTS_MAX then parts[slot]=nil;return nil,'parts' end
 if head==K.PART_MORE then parts[slot]=so_far;return nil,'part' end
 parts[slot]=nil
 return so_far
end
-- (args, n[, limit]) -> event hex (count, values), or nil and the reason. Every capture of a menu's call goes through here,
-- inside X4's own menu scripts, so nothing raises out of it: an error is a reason too (6 Dec: one raised in the map's
-- opening left X4's menu helper with a map that was neither open nor closed, and no map for the rest of the game).
local encode_call
function K.encode_call(...)
 local ok,hex,why=pcall(encode_call,...)
 if not ok then return nil,'error('..tostring(hex)..')' end
 return hex,why
end
function encode_call(args,n,ctx,limit)
 if n>ITEMS_MAX then return nil,'count' end
 local out={byte_hex(n)}
 for i=1,n do
  local h,why=encode_value(args[i],ctx,0)
  if not h then return nil,why end
  out[#out+1]=h
 end
 local hex=table.concat(out)
 if #hex/2>(limit or K.EVENT_MAX) then return nil,'too_long' end
 return hex
end
local decode_value
function decode_value(h,at,ctx,depth)
 if at+1>#h then return nil,nil,'truncated' end
 local tag=tonumber(h:sub(at,at+1),16)
 at=at+2
 if tag==TAG['nil'] then return nil,at end
 if tag==TAG['false'] then return false,at end
 if tag==TAG['true'] then return true,at end
 if tag==TAG.number then
  if at+15>#h then return nil,nil,'truncated' end
  local v=hex_double(h:sub(at,at+15))
  if v~=v or v==math.huge or v==-math.huge then return nil,nil,'number' end
  return v,at+16
 end
 if tag==TAG.string then
  if at+1>#h then return nil,nil,'truncated' end
  local n=tonumber(h:sub(at,at+1),16);at=at+2
  if not n or n>(ctx.wide and STRING_WIDE or STRING_MAX) then return nil,nil,'string' end
  if at+2*n-1>#h then return nil,nil,'truncated' end
  local out={}
  for i=0,n-1 do out[#out+1]=string.char(tonumber(h:sub(at+2*i,at+2*i+1),16)) end
  return table.concat(out),at+2*n
 end
 if tag==TAG.luaid or tag==TAG.id then
  if at+K.REF_HEX-1>#h then return nil,nil,'truncated' end
  local value,why=ctx.resolve(h:sub(at,at+K.REF_HEX-1),tag==TAG.luaid and 'luaid' or 'id')
  if value==nil then return nil,nil,why or 'unresolved' end
  return value,at+K.REF_HEX
 end
 if tag==TAG.cue_luaid or tag==TAG.cue_id then
  if not ctx.resolve_cue or at+K.REF_HEX-1>#h then return nil,nil,'truncated' end
  local value,why=ctx.resolve_cue(h:sub(at,at+K.REF_HEX-1),tag==TAG.cue_luaid and 'luaid' or 'id')
  if value==nil then return nil,nil,why or 'unresolved' end
  return value,at+K.REF_HEX
 end
 if tag==TAG.table then
  if depth>=(ctx.wide and DEPTH_WIDE or DEPTH_MAX) or at+1>#h then return nil,nil,'truncated' end
  local n=tonumber(h:sub(at,at+1),16);at=at+2
  local t={}
  for _=1,n do
   local key,value,why
   key,at,why=decode_value(h,at,ctx,depth+1)
   if not at then return nil,nil,why end
   if key==nil then return nil,nil,'key' end
   value,at,why=decode_value(h,at,ctx,depth+1)
   if not at then return nil,nil,why end
   t[key]=value
  end
  return t,at
 end
 return nil,nil,'tag'
end
-- Event hex -> args, n; or nil and the reason.
function K.decode_call(hex,ctx)
 if type(hex)~='string' or #hex<2 or #hex%2~=0 or hex:find('[^0-9a-f]') then return nil,'encoding' end
 local n=tonumber(hex:sub(1,2),16)
 if n>ITEMS_MAX then return nil,'count' end
 local args,at={},3
 for i=1,n do
  local value,why
  value,at,why=decode_value(hex,at,ctx,0)
  if not at then return nil,why end
  args[i]=value
 end
 if at~=#hex+1 then return nil,'trailing' end
 return args,n
end

-- The entries that stay unblocked per family (native_gate_pilot_block_orders refuses every other one).
K.UNBLOCKED={
 travel={'InteractMenu.buttonTravelMode','hotkey.INPUT_ACTION_ADDON_DETAILMONITOR_TRAVELMODE'},
 orders={'InteractMenu.orderAttack','InteractMenu.orderMoveWait','InteractMenu.orderDock','InteractMenu.orderFollow',
  'MapMenu.orderMoveWait','MapMenu.orderAttack','MapMenu.orderFollow',
  -- The other order entries that make the same calls and no other (a selectable check, RemoveAllOrders2, the Lua
  -- CreateOrder: all captured; an order whose parameters the capture cannot carry is refused whole, as before).
  -- Opened 17 Nov; of these only Explore has run live (tools/dev/action_tests.py orders).
  'InteractMenu.orderAttackInRange','InteractMenu.orderAttackSurfaceElements','InteractMenu.orderCollect','InteractMenu.orderCollectDeployable',
  'InteractMenu.orderCollectLockbox','InteractMenu.orderCollectRadius','InteractMenu.orderDeployAtPosition','InteractMenu.orderDepositInventoryAtHQ',
  'InteractMenu.orderExplore','InteractMenu.orderExploreUpdate','InteractMenu.orderGetSupplies','InteractMenu.orderMining',
  'InteractMenu.orderPlayerDockToTrade','InteractMenu.orderProtect','InteractMenu.orderRescueInRange','InteractMenu.orderRescueShip',
  'InteractMenu.orderSalvageCollect','InteractMenu.orderSalvageCrush','InteractMenu.orderSalvageInRadius','InteractMenu.orderTacticalAttack',
  'MapMenu.orderWithdrawFromCombat','MapMenu.orderAttackMultiple'},
 autopilot={'hotkey.INPUT_ACTION_ADDON_DETAILMONITOR_A_SHIFT'},
 -- The map's order rows and the interact menu's queue entries whose calls are all captured (not ProceedWithOrders).
 -- The behaviour page's confirm (buttonDefaultOrderConfirm: ResetOrderLoop, EnablePlannedDefaultOrder; for a loop
 -- RemoveAllOrders, a default Wait, SetOrderLoop) is one of them since ResetOrderLoop is captured (17 Nov).
 queue={'MapMenu.buttonNewOrder','MapMenu.buttonOrderUp','MapMenu.buttonOrderDown','MapMenu.removeOrder','MapMenu.buttonSetOrderParam',
  'MapMenu.setOrderParamFromMode','MapMenu.slidercellSetOrderParam','MapMenu.buttonStartOrders','MapMenu.buttonDockToTrade',
  'MapMenu.buttonDefaultOrderConfirm',
  -- The trade menu's Confirm in its loop mode (a ship on repeat orders: a SingleBuy or SingleSell order at a station,
  -- CreateOrder, four SetOrderParam, EnableOrder; all the queue family's). Blocked until 19 Nov: a person's click did
  -- nothing (found by tools/dev/action_tests.py tradeloop).
  'MapMenu.buttonConfirmTradeLoop',
  'InteractMenu.buttonRemoveOrder','InteractMenu.setOrderImmediate'},
 -- The trade menu's "Confirm" (the docked trade with the own ship, a trade order for a fleet ship): every call it makes
 -- is the trade family's (AddTradeToShipQueue, the docked trade's signal). Until 17 Nov it stayed blocked: a person's
 -- click on it did nothing in a session, while the scripted trade_buy / trade_sell (the same calls, no menu) traded.
 trade={'MapMenu.buttonConfirmTrade'},
}
-- Entries whose calls belong to several families: open when the replay has all of them. Opened 6 Dec (the user's hand test:
-- "Remove All Orders And Assignments" did nothing, five clicks, only the row PILOT_ORDER_BLOCKED): every entry the block
-- still refused was read in X4's scripts (the same in 9.00 and the hotfix) against what the families capture since.
-- By name nothing of these menus stays blocked. Coordination points: the queue family's. A lost ship that waits to be
-- built again, a wing's formation: native_gate_ui_build_core.lua. Not run live.
K.UNBLOCKED_ALL={
 -- "Remove All Orders", "Remove All Orders And Assignments", "Resume duties": per ship RemoveOrder for each order;
 -- ResetOrderLoop, a default Wait, EnablePlannedDefaultOrder; RemoveCommander2 (the faction family's claim).
 ['InteractMenu.buttonRemoveAllOrders']={'orders','queue','faction'},['InteractMenu.orderRemove']={'orders','queue','faction'},
 ['MapMenu.buttonDeleteAllOrders']={'queue'},                                       -- the order queue's "Delete all": RemoveOrder
 ['InteractMenu.buttonRepeatLastOrder']={'orders'},                                 -- the order entries above, again
 ['InteractMenu.buttonRecallSubordinates']={'queue','flight'},                      -- SetAllDronesArmed, RemoveOrder
 ['InteractMenu.buttonProceedWithOrders']={'events'},                               -- SignalObject(ship,'playerownedship_proceed')
 -- a threatened ship's answer (Attack, Flee, Hold): RemoveOrder, CreateOrder3, SetOrderParam, EnableOrder, AdjustOrder
 ['InteractMenu.buttonChangeOverrideOrder']={'queue'},['MapMenu.dropdownChangeOverrideOrder']={'queue'},
 -- "Withdraw" of a ship or the squad's broadcast, "Hold fire": RemoveAllOrders and the same calls
 ['InteractMenu.orderWithdrawFromCombat']={'orders','queue'},['InteractMenu.orderWithdrawAndHold']={'orders','queue'},
 ['InteractMenu.orderStopAndHoldFire']={'orders','queue'},
 ['InteractMenu.orderSalvageDeliver']={'orders','trade'},['InteractMenu.orderSalvageDeliver_NoTrade']={'orders','queue'},
 ['MapMenu.orderCollectDeployables']={'orders','queue'},
 -- a subordinate's own list in place of its commander's: RemoveOrderListParam or SetOrderParam, ResetOrder
 ['MapMenu.checkboxOrderPlayerOverride']={'queue'},['MapMenu.checkboxOrderPlayerOverrideValue']={'queue'},
 -- a coordination point: an order waits at one (Set/RemoveOrderSyncPointID), it is released (ReleaseOrderSyncPoint, ..FromOrder)
 ['InteractMenu.buttonTriggerSyncPoint']={'queue'},['MapMenu.buttonReleaseSyncPoint']={'queue'},['MapMenu.dropdownNewSyncPoint']={'queue'},
}
function K.unblocked(mask)
 local out={}
 local function has(name) return math.floor(mask/K.FAMILY[name])%2==1 end
 for name in pairs(K.FAMILY) do
  if has(name) then
   for _,entry in ipairs(K.UNBLOCKED[name] or {}) do out[entry]=true end
  end
 end
 for entry,needs in pairs(K.UNBLOCKED_ALL) do
  local all=true
  for _,name in ipairs(needs) do all=all and has(name) end
  if all then out[entry]=true end
 end
 return out
end
-- What a player is told when an order of theirs was refused (a click that does nothing always says so): the calls and ops
-- it is said for, and the text.
K.ORDER_CALLS={CreateOrder=true,SetOrderParam=true,RemoveOrderListParam=true,CreateOrder3=true,EnableOrder=true,AdjustOrder=true,
 RemoveOrder2=true,ResetOrder=true,EnablePlannedDefaultOrder=true,RemovePlannedDefaultOrder=true,CreateDeployToStationOrder=true,
 SetOrderLoop=true,SetCurrentLoopOrder=true,ResetOrderLoop=true,RemoveAllOrders=true,RemoveAllOrders2=true,
 SetOrderSyncPointID=true,RemoveOrderSyncPointID=true,ReleaseOrderSyncPoint=true,ReleaseOrderSyncPointFromOrder=true,
 SetSyncPointAutoRelease=true,SetSyncPointAutoReleaseFromOrder=true,
 orders_clear=true,orders_clear2=true,lua_call=true,queue=true,queue_param=true,queue_list_param=true,CopyDefaultOrderParamsForPlanning=true}
K.HUD_EVERY=10   -- ticks between two looks of hud_watch
-- What X4's crosshair script builds its weapon panel from (crosshair handling.lua initWeaponPanel), for the player X4's
-- readers answer for now: the occupied ship's ID (nil: none), one text of the weapons' and turrets' numbers, each one's icon,
-- ammunition use and clip, the active groups and player 1's, and whether the player has flight control.
-- w: ffi, C, flight(), ship1() player 1's ship.
K.HUD_CDEF={'UniverseID GetPlayerOccupiedShipID(void);','uint32_t GetActivePrimaryWeaponGroup();','uint32_t GetActiveSecondaryWeaponGroup();',
 'size_t GetNumPrimaryWeapons();','size_t GetNumSecondaryWeapons();','size_t GetNumTurrets();','size_t GetNumTurretSlots();','size_t GetNumWeaponSlots();',
 'uint32_t GetDefensibleActiveWeaponGroup(UniverseID defensibleid, bool primary);',
 'typedef struct { const char* icon; const char* mode; uint32_t damageState; bool active; bool usesAmmo; uint32_t ammo; } TurretDetails;',
 'typedef struct { const char* icon; uint32_t damageState; bool active; bool usesAmmo; uint32_t ammo; int32_t currentclip; int32_t maxclip; '..
 'uint32_t mode; float reloadPercent; bool isAutoReloading; double clipReloadTime; uint32_t heatState; float heatPercent; float nextShotHeatPercent; '..
 'float lockPercent; uint64_t counterMeasureTarget; } WeaponDetails4;',
 'TurretDetails GetTurret(size_t turretnum);','WeaponDetails4 GetWeaponDetails3(size_t weaponnum, bool issecondary);',
 'bool IsHUDRadarActive(void);','bool IsStoryFeatureUnlocked(const char* featureid);'}
function K.hud_ready(w)
 if w.ready then return end
 w.ready=true
 for _,line in ipairs(K.HUD_CDEF) do pcall(w.ffi.cdef,line) end   -- one at a time: most are declared already
end
-- The same for player 1, whose HUD X4 tells itself: the occupied ship's ID (nil: none) and whether they have the radar.
function K.radar_look(w)
 K.hud_ready(w)
 local ship=tostring(w.C.GetPlayerOccupiedShipID()):gsub('U?LL$','')
 if ship=='0' then return nil end
 return ship,w.C.IsHUDRadarActive()==true and w.C.IsStoryFeatureUnlocked('x4ep1_gravidar')==true
end
function K.hud_look(w)
 local C,ffi=w.C,w.ffi
 K.hud_ready(w)
 local ship=tostring(C.GetPlayerOccupiedShipID()):gsub('U?LL$','')
 if ship=='0' then return nil end
 -- A reader X4 does not give an extension leaves its part out of the text, not the others.
 local function ask(f,...) local ok,v=pcall(f,...);return ok and v or '?' end
 local function count(name) return ask(function() return tonumber(C[name]()) end) end
 local out={}
 for _,name in ipairs({'GetNumWeaponSlots','GetNumPrimaryWeapons','GetNumSecondaryWeapons','GetNumTurretSlots','GetNumTurrets',
                       'GetActivePrimaryWeaponGroup','GetActiveSecondaryWeaponGroup'}) do out[#out+1]=tostring(count(name)) end
 for _,primary in ipairs({true,false}) do
  out[#out+1]=tostring(ask(function() return tonumber(C.GetDefensibleActiveWeaponGroup(w.ship1(),primary)) end))
 end
 local function each(n,kind,read)
  for i=1,math.min(tonumber(n) or 0,8) do out[#out+1]=kind..ask(read,i) end
 end
 for _,secondary in ipairs({false,true}) do
  each(out[secondary and 3 or 2],secondary and 's' or 'p',function(i)
   local v=C.GetWeaponDetails3(i,secondary)
   return ffi.string(v.icon)..(v.usesAmmo and '+' or '-')..tonumber(v.mode)..'x'..tonumber(v.maxclip)
  end)
 end
 each(out[5],'t',function(i) local v=C.GetTurret(i);return ffi.string(v.icon)..(v.usesAmmo and '+' or '-') end)
 local radar=ask(function() return C.IsHUDRadarActive() and C.IsStoryFeatureUnlocked('x4ep1_gravidar') end)==true
 return ship,table.concat(out,','),(w.flight and w.flight()) and true or false,radar
end
-- X4 has one radar, hung in the cockpit its player sat in when the HUD's script made it. On every client that is player 1's
-- at the load, and it stays there until the script makes another: a slot 2..N's radar had its own ship in the middle and was
-- turned like player 1's (player report, 25 Dec). So each new ship of a slot 2..N has it made anew by the event X4's own radar
-- option raises, off and on (hud_events.h kind 6; no setting is written), again until the radar is another one. Not where
-- its player has it off, or the story has not given it yet (radar). And another player's teleport takes it along, whichever
-- of them it is (test games: player 1's off player 2's ship, and player 2's off player 1's): then the ship the radar hangs in
-- (the third of its parents in ids, render_radar.h: map, cockpit, ship; a carrier further up that the other's ship is docked
-- in does not count) is not the one this player is in, and at the second look in a row it is made anew too (why=left), on
-- player 1's client as well, whose own new ship X4 sees to itself; after K.RADAR_TRIES of those
-- without one look at home the client leaves it alone until its player's next ship. Returns tell(tick,ship,new,radar),
-- called at each look with a ship. UI only. Row UI_HUD_RADAR.
K.RADAR_TRIES=5
function K.hud_radar(p,gate,log)
 local due,found
 local away,back=0,0   -- looks in a row without this ship among the radar's parents; times made anew for that
 local function status()
  local ok,row=pcall(function() return gate.render_radar_status() end)
  return ok and tostring(row) or ''
 end
 local function is() return status():match(' holomap=(%x+)') or '?' end
 local function look(ship)
  local row=status()
  local hung,drawn=row:match(' ids=%x+,%x+,(%x+)'),row:match(' found=(%d+)')
  local fresh=drawn~=found   -- a radar no picture showed since the last look says nothing
  found=drawn
  if not hung or not fresh then return end
  if hung==string.format('%x',tonumber(ship) or 0) then away,back=0,0 else away=away+1 end
 end
 return function(tick,ship,new,radar)
  if new then
   due=radar and {ship=ship,tries=0,why='ship'} or nil
   away,back=0,0
  elseif not due then
   look(ship)
   if away>=2 and radar and back<K.RADAR_TRIES then due,away,back={ship=ship,tries=0,why='left'},0,back+1 end
  end
  if not due then return end
  local now=is()
  if due.tries>0 and (now~=due.was or now=='?') or due.tries>=K.RADAR_TRIES then
   log('UI_HUD_RADAR tick='..tick..' slot='..p.own_slot..' ship='..due.ship..' '..(now~=due.was and 'made_anew' or now=='?' and 'told' or 'kept')..
    ' was='..due.was..' is='..now..' tries='..due.tries..' why='..due.why)
   due=nil
   return
  end
  local scoped=(p.own_slot or 1)>=2   -- X4's own player is player 1 as it is
  if scoped and not p.present(true) then return end
  if p.local_mark then p.local_mark(0) end
  pcall(gate.hud_event,6)
  if p.local_mark then p.local_mark(1) end
  if scoped then p.present(false) end
  due.was,due.tries=now,due.tries+1
 end
end
K.SEND_ROOM=48   -- of the 64 calls a client can have waiting to be sent (S.spread_orders)
-- The menus' order entries that run once per ship (S.wrap_spread): each call is one ship's order, a unit of the waiting list.
K.SPREAD={
 InteractMenu={'orderAssignCommander','orderAttack','orderAttackInRange','orderAttackSurfaceElements','orderCollect',
  'orderCollectDeployable','orderCollectLockbox','orderCollectRadius','orderDeployAtPosition','orderDeployToStation',
  'orderDepositInventoryAtHQ','orderDock','orderExplore','orderExploreUpdate','orderFollow','orderGetSupplies','orderMining',
  'orderMoveWait','orderPlayerDockToTrade','orderProtect','orderRemove','orderRescueInRange','orderRescueShip',
  'orderSalvageCollect','orderSalvageCrush','orderSalvageDeliver','orderSalvageDeliver_NoTrade','orderSalvageInRadius',
  'orderStopAndHoldFire','orderTacticalAttack','orderWithdrawAndHold','orderWithdrawFromCombat'},
 MapMenu={'orderMoveWait','orderAttack','orderAttackMultiple','orderFollow','orderWithdrawFromCombat','orderCollectDeployables',
  'orderDeployToStation'},
}
-- The interact menu's switches its order entries read (menu_interactmenu.lua: clear the queue, priority order; Explore's
-- gate reads the target), which its close resets: a waiting unit runs with those of its click.
K.SPREAD_SWITCHES={'clearOtherOrders','priorityOrderMode','componentSlot'}
K.SPREAD_COST=12      -- calls of one ship's order at most: Assign's reset, CreateOrder, 7 parameters, EnableOrder, AdjustOrder (+1)
K.SPREAD_MAX=4096     -- ship orders one client may have waiting
-- The calls one unit can make: a removal is one per order the ship has and up to six more; collecting deployables a parameter
-- per deployable; every other order at most K.SPREAD_COST.
function K.spread_cost(menu,name,C,ship,...)
 if name=='orderRemove' then
  local ok,n=pcall(function() return tonumber(C.GetNumOrders(ship)) end)
  return (ok and n or 0)+6
 end
 if menu=='MapMenu' and name=='orderCollectDeployables' then
  local deployables=...
  return (type(deployables)=='table' and #deployables or 0)+4
 end
 return K.SPREAD_COST
end
-- A selection's order as ONE batch (presentation/ui/menus/ui_bulk.h; native_gate_ui_bulk_orders, a session default; the owner, 14 Dec:
-- "assigning ships to stations happens 1 by 1 which is quite slow when a player does a bunch of orders it should be in
-- bulk"). The click's events are held natively (gate.ui_bulk_hold) while X4's loop calls the order entry once per selected
-- ship; the next frame packs them into one record, which travels in parts and runs on every client at one step, in the
-- sender's order. The record (bytes): version 1, then items:
--   0 RAW       op, length, data: one event as it is
--   1 TEMPLATE  ship reference (12), event count u16, events (op, length, data), index count u16, indexes (event u16,
--               offset u8): one ship's events as they are; the template of the REPEATs after it. An index is where the
--               template holds its order's place in the queue (as the capture predicted it: a create's answer, the
--               parameters and the enable on that order)
--   2 REPEAT    ship reference (12), index u32: the template's events with every copy of the template's ship reference
--               made this ship's and every index made this one
--   3 REPEAT    ship reference (12): the same with the ship only
-- The sender writes a REPEAT only where rebuilding it gives exactly the ship's own events (K.bulk_encode checks), so what
-- every client runs is byte for byte what the sender captured; anything else travels as it is.
K.BULK_VERSION=1
K.BULK_RECORD_MAX=1048576   -- presentation/ui/menus/ui_bulk.h UIBULK_RECORD_MAX
K.BULK_REF=12
function K.hex2bin(h) return (h:gsub('%x%x',function(c) return string.char(tonumber(c,16)) end)) end
function K.bin2hex(b) return (b:gsub('.',function(c) return string.format('%02x',c:byte()) end)) end
local function bulk_u16(v) return string.char(v%256,math.floor(v/256)%256) end
local function bulk_u32(v) return string.char(v%256,math.floor(v/256)%256,math.floor(v/65536)%256,math.floor(v/16777216)%256) end
-- Every copy of s0 in d made s (from the start, a copy moves past itself), and where the copies are ({first,last}...).
local function bulk_swap(d,s0,s)
 local parts,spans,at=nil,{},1
 while true do
  local a=d:find(s0,at,true)
  if not a then break end
  parts=parts or {}
  parts[#parts+1]=d:sub(at,a-1);parts[#parts+1]=s;spans[#spans+1]={a,a+#s0-1};at=a+#s0
 end
 if not parts then return d,spans end
 parts[#parts+1]=d:sub(at)
 return table.concat(parts),spans
end
-- The template's events for another ship: the ship's reference for the template's, then (indexes given) pk at each index.
function K.bulk_rebuild(template,s0,s,indexes,pk)
 local out={}
 for i,e in ipairs(template) do out[i]={op=e.op,data=(bulk_swap(e.data,s0,s))} end
 for _,x in ipairs(indexes or {}) do
  local d=out[x[1]].data
  out[x[1]].data=d:sub(1,x[2])..pk..d:sub(x[2]+5)
 end
 return out
end
local function bulk_same(a,b)
 if #a~=#b then return false end
 for i=1,#a do if a[i].op~=b[i].op or a[i].data~=b[i].data then return false end end
 return true
end
-- The indexes a unit shows: every copy of p0 in the template outside its ship references where the unit holds pk instead
-- (nil when the unit differs anywhere else: it is no repeat of this template).
local function bulk_indexes(template,s0,list,p0,pk)
 local found={}
 for i,e in ipairs(template) do
  local d,u=e.data,list[i].data
  if #d~=#u or e.op~=list[i].op then return nil end
  local _,spans=bulk_swap(d,s0,s0)
  local at=1
  while true do
   local a=d:find(p0,at,true)
   if not a then break end
   local inside=false
   for _,sp in ipairs(spans) do if a<=sp[2] and a+3>=sp[1] then inside=true end end
   if not inside and u:sub(a,a+3)==pk then found[#found+1]={i,a-1};at=a+4 else at=a+1 end
  end
 end
 return found
end
local function bulk_event(e) return string.char(e.op,#e.data)..e.data end
-- events: {op=, data=(bytes), pred=(the create's predicted index or nil)} in call order; units: {last=(events up to and
-- including this ship's), ref=(its 12-byte reference or nil)} in call order. The record (bytes) and its counts
-- {templates=, repeats=, raw=, ships=}; nil and why when it would be longer than one record may be.
function K.bulk_encode(events,units)
 local items,counts={},{templates=0,repeats=0,raw=0,ships=0}
 local tpl   -- the open template: {events=, s0=, p0=(4 bytes or nil), indexes=(nil until a repeat with another index fixes them)}
 local from=1
 local function raw_upto(last) for i=from,last do items[#items+1]=string.char(0)..bulk_event(events[i]);counts.raw=counts.raw+1 end from=last+1 end
 for _,u in ipairs(units) do
  local last=math.min(u.last,#events)
  if last>=from then
   local list={}
   for i=from,last do list[#list+1]=events[i] end
   local pred
   for _,e in ipairs(list) do if e.pred then pred=e.pred;break end end
   local ref=u.ref
   if not ref or #ref~=K.BULK_REF or #list>65535 then raw_upto(last)
   else
    counts.ships=counts.ships+1
    local pk=pred and bulk_u32(pred) or nil
    local item
    if tpl and #tpl.events==#list and ((pk==nil)==(tpl.p0==nil)) then
     if pk==tpl.p0 or not pk then
      if bulk_same(K.bulk_rebuild(tpl.events,tpl.s0,ref),list) then item=string.char(3)..ref end
     else
      local indexes=tpl.indexes or bulk_indexes(tpl.events,tpl.s0,list,tpl.p0,pk)
      if indexes and #indexes>0 and #indexes<=65535 and bulk_same(K.bulk_rebuild(tpl.events,tpl.s0,ref,indexes,pk),list) then
       tpl.indexes=indexes;item=string.char(2)..ref..pk
      end
     end
    end
    if item then items[#items+1]=item;counts.repeats=counts.repeats+1
    else
     tpl={events=list,s0=ref,p0=pk,item=#items+1}
     items[#items+1]=tpl;counts.templates=counts.templates+1
    end
    from=last+1
   end
  end
 end
 raw_upto(#events)
 local out,size={string.char(K.BULK_VERSION)},1
 for _,item in ipairs(items) do
  if type(item)=='table' then   -- a template, with the indexes its repeats fixed (none: its repeats change the ship only)
   local parts={string.char(1),item.s0,bulk_u16(#item.events)}
   for _,e in ipairs(item.events) do parts[#parts+1]=bulk_event(e) end
   local indexes=item.indexes or {}
   parts[#parts+1]=bulk_u16(#indexes)
   for _,x in ipairs(indexes) do parts[#parts+1]=bulk_u16(x[1])..string.char(x[2]) end
   item=table.concat(parts)
  end
  out[#out+1]=item;size=size+#item
 end
 if size>K.BULK_RECORD_MAX then return nil,'too_long' end
 return table.concat(out),counts
end
-- The record's events {op=, data=} in the sender's order; nil and why when it is malformed (every client alike).
function K.bulk_decode(record)
 if type(record)~='string' or record:byte(1)~=K.BULK_VERSION then return nil,'version' end
 local at,n,events,tpl=2,#record,{},nil
 local function take(k) if at+k-1>n then error('truncated',0) end local v=record:sub(at,at+k-1);at=at+k;return v end
 local function byte() return take(1):byte() end
 local function u16() local lo,hi=byte(),byte();return lo+256*hi end
 local function event() local op,len=byte(),byte();return {op=op,data=take(len)} end
 local ok,why=pcall(function()
  while at<=n do
   local kind=byte()
   if kind==0 then events[#events+1]=event()
   elseif kind==1 then
    local s0=take(K.BULK_REF)
    local list={}
    for i=1,u16() do list[i]=event();events[#events+1]=list[i] end
    local indexes={}
    for i=1,u16() do
     local e,off=u16(),byte()
     if not list[e] or off+4>#list[e].data then error('index',0) end
     indexes[i]={e,off}
    end
    tpl={events=list,s0=s0,indexes=indexes}
   elseif kind==2 or kind==3 then
    if not tpl then error('no_template',0) end
    local s=take(K.BULK_REF)
    local pk=kind==2 and take(4) or nil
    if kind==2 and #tpl.indexes==0 then error('no_index',0) end
    for _,e in ipairs(K.bulk_rebuild(tpl.events,tpl.s0,s,pk and tpl.indexes or nil,pk)) do events[#events+1]=e end
   else error('kind',0) end
  end
 end)
 if not ok then return nil,tostring(why) end
 for _,e in ipairs(events) do if e.op==K.OP_BULK then return nil,'nested' end end
 return events
end
-- The interact menu's entries whose loop over the selected ships makes its calls itself (no order entry between): the
-- target's part runs as the click (the entry with no selection), each selected ship's part is a unit, X4's own loop body
-- (menu_interactmenu.lua). when(...): the entry's arguments that loop over the selection.
K.SPREAD_LOOPS={InteractMenu={
 -- "Remove assignment" of all selected ships: RemoveCommander2 (a faction claim), a default Wait, enabled
 buttonRemoveAssignment={when=function(removeall) return removeall end,
  body=function(C,ship) C.RemoveCommander2(ship);C.CreateOrder(ship,'Wait',true);C.EnablePlannedDefaultOrder(ship,false) end},
 -- "Arm turrets" / "Disarm turrets" of the selection: no guard refuses it (its call is captured), so it is wrapped always
 buttonArmTurrets={always=true,when=function() return true end,body=function(C,ship,armed) C.SetAllTurretsArmed(ship,armed) end},
}}
K.ORDER_OPS={[0x41]=true,[0x42]=true,[0x43]=true,[0x44]=true,[0x45]=true,[0x46]=true}
-- A refusal FOR LENGTH: a selection too large for the events one click may send (too_long, too_many: a click's calls
-- longer than its events hold; never_fits, parts, count: the same found later). Until 13 Dec most such refusals reached
-- only the log (a long Drop, an order parameter, a native family's record): the person saw nothing, or a line that said
-- 'not shared yet'. Now every one, of every family, Lua or native, gives its player one plain line (K.length_refusal:
-- what was refused, that nothing happened, what to do) and counts in the status row (length_refused=, per family).
K.LENGTH_WHY={too_long=true,too_many=true,never_fits=true,parts=true,count=true,exports_lost=true,entries=true,strings=true}   -- entries, strings: a station plan over its limits (presentation/ui/menus/ui_construct.h)
K.LENGTH_FAMILIES={'orders','inventory','build','trade','faction','other'}
-- a refusal's 'what' (a call or hook name, the native op name) -> its family; the cores pass their own family
K.LENGTH_FAMILY_OF={CreateOrder='orders',SetOrderParam='orders',RemoveOrderListParam='orders',lua_call='orders',queue='orders',
 queue_param='orders',queue_list_param='orders',orders_clear='orders',orders_clear2='orders',call='orders',
 DropInventory='inventory',inventory_click='inventory',plan_event='build',trade_lua='trade',trade_ffi='trade',faction_part='faction'}
K.LENGTH_THING={orders='that order',inventory='that many items at once',build='that station plan change',trade='that trade',
 faction='that change',other='that action',DropInventory='dropping that many wares at once',purchase='buying that many at once'}
-- (19 Dec, the owner's 'can't assign crew': 'Work somewhere else' opens the map whose open EVENT is too long) A UI-triggered
-- EVENT refused for length is a notice for scripts, no action of the player: counted and logged, no line of ours.
K.LENGTH_SILENT={AddUITriggeredEvent=true}
function K.length_family(what)
 what=tostring(what)
 return K.LENGTH_FAMILY_OF[what] or (K.ORDER_CALLS and K.ORDER_CALLS[what] and 'orders') or 'other'
end
function K.length_refusal(family,what)
 local first=tostring(what):match('^[%w_]+')
 local thing=K.LENGTH_THING[first] or K.LENGTH_THING[family] or K.LENGTH_THING.other
 return 'Multiplayer: '..thing..' is too large to share in one go - nothing happened. Select fewer at a time and try again.'
end
K.FRIENDS_SHIP='friends_ship'   -- why an order for a ship of another player's company does nothing
function K.order_refusal(why)
 why=tostring(why)
 if why:find('slot_ship',1,true) then return 'Multiplayer: a ship that a player flies takes no orders - nothing happened.' end
 if why=='queue_full' then return 'Multiplayer: too many orders at once, some were not sent - give them again for the rest.' end
 if why:find('own_points',1,true) then return 'Multiplayer: you have no company to use a coordination point for - nothing happened.' end
 if why:find('gone',1,true) then return 'Multiplayer: that ship is gone - nothing happened.' end
 return 'Multiplayer: this order could not be sent ('..why..').'
end
-- An order that every client skipped at its apply: the words for the player who gave it, nil when it was no order (a
-- talk's or a menu's event, a click in another player's talk). The families that change the world: the fleet's orders,
-- a station's building, wares and research, trade, a company's settings; of the missions an offer that is not theirs.
K.WORLD_OPS={[0x41]=true,[0x42]=true,[0x43]=true,[0x44]=true,[0x45]=true,[0x46]=true,[0x50]=true,[0x58]=true,[0x59]=true,[0x5a]=true,[0x90]=true}
K.PURCHASE_MESSAGES={
 known_blueprint='Your company already owns a selected blueprint. Nothing was bought or charged.',
 known_licence='Your company already holds a selected licence. Nothing was bought or charged.',
 duplicate_item='Your selection contains a duplicate item. Nothing was bought or charged.',
 library_unavailable='Could not check company blueprints or licences. Nothing was bought or charged.',
 money='Your company no longer has enough money for this purchase. Nothing was bought or charged.'}
function K.skipped_words(op,what)
 what=tostring(what)
 if what:find(K.FRIENDS_SHIP,1,true) then return nil end   -- a mod's doing: no menu of X4's offers it
 if op==0x90 then
  local reason=what:match('^purchase ([%w_]+)$')
  if reason and K.PURCHASE_MESSAGES[reason] then return K.PURCHASE_MESSAGES[reason] end
 end
 if what:find('^offer_') then return 'That mission is not offered to you any more.' end
 if not K.WORLD_OPS[op] then return nil end
 local why='.'
 if what:find('no_ship',1,true) or what:find('no_faction',1,true) then why=': you have no ship right now.'
 elseif what:find('slot_ship',1,true) then why=': a player is flying that ship.'
 elseif what:find('not_owner',1,true) then why=': that is not your company\'s.'
 elseif what:find('own_points',1,true) then why=': this player has no company to use a coordination point for.'
 elseif what:find('order_gone',1,true) then why=': the order it was for is over.'
 elseif what:find('gone',1,true) then why=': what it was for is not there any more.' end
 return 'Your order was not carried out'..why
end

-- Dragging an order on the map (6 Dec, the user's hand test: dragging orders on the map did not work well).
-- X4's map (menu_map.lua onUpdate) writes a dragged order's place every frame (SetOrderParam) and its map draws the
-- marker from the order itself, in C. In a session the write takes effect an input delay later (10 steps, 0.29 s there), so
--   - the marker trails the mouse; and X4 asks each frame which order marker is under the mouse and goes on with that one
--     ((X4's own comment: it takes it for the dragged one)): with the marker behind the mouse that is any other order
--     of the same ship the mouse passes, whose place was then written instead;
--   - bending a ship's line makes an order X4 reads back in the same frame, which is not there yet: with an empty queue it
--     went on with the ship's default order, and wrote that one's place;
--   - every step sent one (42 in 42 steps), each a change of the order the ship is carrying out.
-- Here the drag is this module's: the same steps as X4's, on the order the drag began with, its number followed as the
-- queue moves on. This client's map draws that order under the mouse (gate.order_drag, presentation/ui/menus/order_drag.h), from the
-- drag's start until the place sent when it is let go has been applied, so it neither trails nor jumps back; nothing is sent
-- before that. Without that hook the marker is X4's, and the place goes out DRAG_EVERY seconds apart on the way too.
-- Let go off the map or the map closed: the last place on the map, as in X4. The order done or the ship gone meanwhile:
-- nothing more is sent. One order of one ship, as in X4, whatever is selected. Every slot, player 1 too (its orders take the
-- delay as well). An order the drag itself makes (a ship's line bent) is drawn once it is there, the delay later.
-- Also: a position defence's drag (a claim of the faction family) asks once, when it is let go, not every frame; a storage
-- ware's price slider sends its price once it rests, not at every move.
-- p: env (the menus' globals), C, menus(), log, natives {position(holomap, adaptive, sector, {x,y,z}) -> component, x, y, z;
-- queue(ship) -> its orders' names, nil for a ship that is gone; loop(ship) -> whether it has one, the current index},
-- gate or nil (order_drag_arm, order_drag), params() -> how many order parameters this client has sent and how many of them
-- have been applied, or nil.
K.DRAG_EVERY,K.SLIDER_REST,K.DRAG_HOLD=0.2,0.25,2
K.DRAG_PARAM={MoveWait=1,CollectDropsInRadius=1,SalvageInRadius=1,DeployObjectAtPosition=1,AttackInRange=1,RescueInRange=1,
 ProtectPosition=1,MiningCollect=1,MiningPlayer=1,Explore=2,ExploreUpdate=2,SupplyFleet=2}   -- menu_map.lua orderDragSupport
function K.drag_natives(C)
 for _,line in ipairs({'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;',
   'UniverseID GetMapPositionOnEcliptic2(UniverseID holomapid, UIPosRot* position, bool adaptiveecliptic, UniverseID eclipticsectorid, UIPosRot eclipticoffset);',
   'size_t GetOrderQueueFirstLoopIdx(UniverseID controllableid, bool* isvalid);','size_t GetOrderQueueCurrentIdx(UniverseID controllableid);',
   'bool IsOrderSelectableFor(const char* orderdefid, UniverseID controllableid);','UniverseID GetPlayerOccupiedShipID(void);',
   'bool AdjustOrder(UniverseID controllableid, size_t idx, size_t newidx, bool enabled, bool forcestates, bool checkonly);',
   'bool SetCurrentLoopOrder(UniverseID controllableid, size_t idx, bool enabled, bool forcestates, bool checkonly);',
   'uint32_t CreateOrder(UniverseID controllableid, const char* orderid, bool defaultorder);'}) do pcall(ffi.cdef,line) end
 -- X4 lets extension scripts call the exports on a list of its own: one that is not leaves the drag to X4
 local ok,why=pcall(function()
  local _=C.GetMapPositionOnEcliptic2,C.GetOrderQueueFirstLoopIdx,C.GetOrderQueueCurrentIdx,C.IsOrderSelectableFor,C.AdjustOrder,C.SetCurrentLoopOrder,C.CreateOrder
  return ffi.new('UIPosRot'),ffi.new('Order3[?]',1)
 end)
 if not ok then return nil,why end
 local N={}
 function N.position(holomap,adaptive,sector,at)
  local out,offset=ffi.new('UIPosRot'),ffi.new('UIPosRot')
  offset.x,offset.y,offset.z=at[1] or at.x or 0,at[2] or at.y or 0,at[3] or at.z or 0
  local component=C.GetMapPositionOnEcliptic2(holomap,out,adaptive,sector,offset)
  if component==0 then return nil end
  return component,out.x,out.y,out.z
 end
 function N.queue(ship)
  if not C.IsComponentOperational(ship) then return nil end
  local n=tonumber(C.GetNumOrders(ship))
  local list={}
  if n>0 then
   local orders=ffi.new('Order3[?]',n)
   n=tonumber(C.GetOrders3(orders,n,ship))
   for i=0,n-1 do list[i+1]=ffi.string(orders[i].orderdef) end
  end
  return list
 end
 function N.loop(ship)
  local has=ffi.new('bool[1]')
  C.GetOrderQueueFirstLoopIdx(ship,has)
  return has[0],tonumber(C.GetOrderQueueCurrentIdx(ship))
 end
 return N
end
-- Where the order that was number `index` of the queue `old` is in the queue `new`: its number, or nil when it is gone. A
-- shorter queue lost its front (orders end there; nobody deletes one while the mouse holds another), a longer one got
-- orders at its end, or a temporary one in front.
function K.drag_follow(old,new,index)
 local def,fewer=old[index],#old-#new
 if fewer>0 then
  index=index-fewer
  return index>0 and new[index]==def and index or nil
 end
 local front=fewer<0
 for i=1,#old do if old[i]~=new[i] then break elseif i==#old then front=false end end
 if front then index=index-fewer end
 return new[index]==def and index or nil
end
function K.order_drag(p)
 local env,C,N=p.env,p.C,p.natives
 local D={sent=0,drags=0,lost=0,rest={}}
 local gate=p.gate
 if gate and gate.order_drag_arm and gate.order_drag then
  local ok,armed,why=pcall(gate.order_drag_arm)
  D.marker=ok and armed==1
  D.marker_why=ok and tostring(why) or 'error'
 end
 -- the order drawn at its place on this client's map: whether it is
 local function show(st)
  if not D.marker then return false end
  local taken=gate.order_drag(tonumber(st.ship),st.index,tonumber(st.sector),st.at[1],st.at[2],st.at[3])
  D.shown=taken==1
  return D.shown
 end
 local function hide() if D.shown then D.shown=nil;gate.order_drag() end D.hold=nil end
 -- after the release: drawn there until what was sent has been applied and the map had a moment to draw it
 local function held()
  local hold=D.hold
  if not hold then return end
  local now=env.GetCurRealTime()
  local _,applied=p.params()
  if not hold.done and applied>=hold.sent then hold.done=now end
  if (hold.done and now-hold.done>=0.15) or now-hold.at>=K.DRAG_HOLD then hide() end
 end
 local function log(text) if p.log then p.log(text) end end
 local function finish(after,ok,...)
  after()
  if not ok then error((...),0) end
  return ...
 end
 -- the mouse has moved (or 0.5 s went by) since the button went down: a drag, no click (X4's rule)
 local function moved(menu)
  local down=menu.leftdown
  return down and (down.time+0.5<env.getElapsedTime() or env.Helper.comparePositions(down.position,{env.GetLocalMousePosition()},5)) and true or false
 end
 local function begin(menu,drag)
  local id64=env.ConvertStringTo64Bit(tostring(drag.component))
  local st={menu=menu,ship=drag.component,id64=id64,lua=env.ConvertStringToLuaID(tostring(drag.component)),index=tonumber(drag.order.queueidx),
   enabled=drag.order.enabled,def=drag.isintermediate and 'MoveWait' or tostring(drag.orderdefid),new=drag.isintermediate and true or false,at={0,0,0},sector=0}
  st.param=K.DRAG_PARAM[st.def]
  hide()
  D.st=st;D.drags=D.drags+1
  if drag.component==C.GetPlayerOccupiedShipID() or not env.GetComponentData(id64,'assignedpilot') then st.off='no_pilot';return end
  st.queue=N.queue(drag.component)
  if not st.queue or not st.param then st.off='gone';return end
  if st.new then return end
  local params=env.GetOrderParams(st.lua,st.index==0 and 'default' or st.index)
  local value=type(params)=='table' and params[st.param] and params[st.param].type=='position' and params[st.param].value
  if type(value)~='table' or type(value[2])~='table' then st.off='no_place';return end
  st.sector,st.at=env.ConvertIDTo64Bit(value[1]),value[2]
 end
 -- the queue as it is now: the dragged order's number in it
 local function follow(st)
  local queue=N.queue(st.ship)
  if not queue then st.off='gone';return end
  if st.made then   -- its own new order, seen in the queue once it is there
   if #queue>#st.queue and queue[st.index]=='MoveWait' then st.made,st.new,st.queue=nil,false,queue end
   return
  end
  if st.new or st.index==0 then
   -- the place in the queue of an order still to be made: the orders before it may end
   if st.new and st.index>0 and #queue<#st.queue then st.index=math.max(1,st.index-(#st.queue-#queue)) end
   st.queue=queue
   return
  end
  local index=K.drag_follow(st.queue,queue,st.index)
  if not index then st.off='order_ended';return end
  st.index,st.queue=index,queue
 end
 local function place(st)
  if not st.menu.holomap or st.menu.holomap==0 then return end
  local component,x,y,z=N.position(st.menu.holomap,st.sector~=0,st.sector,st.at)
  if not component then return end
  st.place,st.sector,st.at={env.ConvertStringToLuaID(tostring(component)),{x,y,z}},component,{x,y,z}
 end
 local function key(place) return place and tostring(place[1])..':'..table.concat(place[2],':') end
 -- X4's bend of a ship's line: a fly-to order at that number of the queue (menu_map.lua, the same calls)
 local function make(st)
  local has,current=N.loop(st.ship)
  local defs=st.menu.orderdefbyid
  if not C.IsOrderSelectableFor('MoveWait',st.ship) or (has and not (type(defs)=='table' and defs.MoveWait and defs.MoveWait.loopable)) then st.off='not_selectable';return end
  local index=tonumber(C.CreateOrder(st.ship,'MoveWait',false))
  if not index or index<=0 then st.off='not_made';return end
  env.SetOrderParam(st.lua,index,1,nil,st.place)
  env.SetOrderParam(st.lua,index,5,nil,true)
  if st.index==0 then st.index=index end   -- in front of a default order: the last of the queue (X4 counts it there)
  C.AdjustOrder(st.ship,index,st.index,st.enabled,false,false)
  if has and st.index==current then C.SetCurrentLoopOrder(st.ship,st.index,true,false,false) end
  if st.menu.infoTableMode=='mission' then st.menu.refreshIF=env.getElapsedTime() end
  st.made,st.first,st.last,st.sent_at=true,true,key(st.place),env.GetCurRealTime()
  D.sent=D.sent+1
 end
 local function send(st)
  if st.off or not st.place or key(st.place)==st.last then return end
  if st.new and not st.made then return make(st) end
  env.SetOrderParam(st.lua,st.index==0 and 'default' or st.index,st.param,nil,st.place)
  st.last,st.sent_at=key(st.place),env.GetCurRealTime()
  D.sent=D.sent+1
 end
 local function step(st,last)
  if st.off then return end
  follow(st)
  if st.off then return end
  if last~='closed' then
   local before=st.last or key(st.place)
   place(st)
   -- the first place is where the mouse took it: an order not moved yet is not written
   if not last and not st.new and not st.first then st.first=true;st.last=key(st.place);return end
   if st.place and not st.new and st.first and show(st) and not last then return end
   if before==key(st.place) and not last then return end
  end
  if last or not st.sent_at or env.GetCurRealTime()-st.sent_at>=K.DRAG_EVERY then send(st) end
 end
 local function over(how)
  local st=D.st
  if not st then return end
  D.st=nil
  local before=D.sent
  local ok,why=pcall(step,st,how)
  if st.off then D.lost=D.lost+1 end
  if D.shown and how=='released' and ok and not st.off and D.sent>before and p.params then D.hold={at=env.GetCurRealTime(),sent=(p.params())}
  else hide() end
  log('UI_ORDER_DRAG order='..st.def..' end='..how..' number='..tostring(st.index)..' '..(not ok and 'error='..tostring(why) or st.off and 'stopped='..st.off or 'placed='..tostring(st.place~=nil)))
 end
 local function rest(all)
  local now=env.GetCurRealTime()
  for k,r in pairs(D.rest) do
   if all or now-r.at>=K.SLIDER_REST then D.rest[k]=nil;K.held(env,r.call,unpack(r,1,r.n)) end
  end
 end
 local function wrap(menu)
  local update,up,cleanup=menu.onUpdate,menu.onRenderTargetMouseUp,menu.cleanup
  if type(update)~='function' or type(up)~='function' or type(cleanup)~='function' then return end
  D.wrapped=menu
  menu.x4lan_drag={onUpdate=update,onRenderTargetMouseUp=up,cleanup=cleanup}
  menu.onUpdate=function(...)
   local drag,defence=menu.orderdrag,menu.intersectordrag
   if next(D.rest) then rest() end
   if D.hold then held() end
   if not drag and not defence then
    if D.st then D.st=nil;hide() end   -- X4 let go of it by itself
    return update(...)
   end
   -- X4's own part of the drag is left out of its frame (its other work is done)
   menu.orderdrag,menu.intersectordrag,D.cleaned=nil,nil,nil
   return finish(function()
    if D.cleaned then return end
    menu.orderdrag,menu.intersectordrag=drag,defence
    local ok,why=pcall(function()
     if defence and defence.isclick and moved(menu) then defence.isclick=false end
     if not drag then return end
     if drag.isclick and moved(menu) then drag.isclick=false;begin(menu,drag) end
     if not drag.isclick and D.st then step(D.st) end
    end)
    if not ok then D.st=nil;hide();log('UI_ORDER_DRAG error='..tostring(why)) end
   end,K.held_call(env,update,...))
  end
  menu.onRenderTargetMouseUp=function(...)
   local drag=menu.orderdrag
   if drag then
    over('released')
    drag.isclick=true   -- X4's own branch lets go and writes nothing
   end
   return up(...)
  end
  menu.cleanup=function(...)
   D.cleaned=true
   over('closed');hide();rest(true)
   return cleanup(...)
  end
  local price=menu.slidercellStorageWarePriceOverride
  if type(price)=='function' then
   menu.x4lan_drag.price=price
   menu.slidercellStorageWarePriceOverride=function(container,ware,side,...)
    D.rest[tostring(container)..'/'..tostring(ware)..'/'..tostring(side)]={call=price,at=env.GetCurRealTime(),n=3+select('#',...),container,ware,side,...}
   end
  end
  log('UI_ORDER_DRAG_ARMED marker='..(D.marker and 'own' or 'x4 why='..tostring(D.marker_why)))
 end
 function D.wrap()
  if D.wrapped then return end
  for _,menu in ipairs(p.menus()) do
   if type(menu)=='table' and menu.name=='MapMenu' then
    -- a re-arm finds its own wrappers: X4's functions again first
    for name,f in pairs(menu.x4lan_drag or {}) do menu[name=='price' and 'slidercellStorageWarePriceOverride' or name]=f end
    wrap(menu)
   end
  end
 end
 return D
end

-- Ship Interactions (DockedMenu) on a client of slot 2..N: the probe arms it (pilot_view.arm_ui_replay).
-- X4 opens DockedMenu by itself from three places (menu_docked.lua's first game plan change and its checkActivation after
-- a conversation or a cinematic camera, the menu helper's closeMenu after another menu closed), each asking first "is
-- the player's ship docked, or does the player sit at a post that is not the pilot's". When such a handler runs outside
-- this client's own view of the player, "the player" is player 1: when player 1 docked, the menu opened on every other
-- client too, as that client's Ship Interactions, held its flight controls and stopped its ship (X4's stop in menus; two
-- scripted clients, 16 Nov). So an automatic open is asked again inside this client's presentation scope (p.own) and
-- left out when the answer is no.
-- A person opens the same menu without that question: the HUD's top level bar ("Ship Interactions", in the HUD's own
-- top level menu and in the tabs of the map, the player information and the other top level menus; their tab scroll keys)
-- goes Helper.scrollTopLevelInternal -> Helper.closeMenuAndOpenNewMenu -> OpenMenu('DockedMenu',{0,0},...), and Back from
-- a menu opened out of it (its "Ship Information" map) goes Helper.closeMenu(menu,'back') -> OpenMenu(its return record).
-- Until 24 Nov the automatic opens' question was asked of these too; in flight its answer is no, so player 2's click on
-- Ship Interactions closed the bar or the map and opened nothing (live games rk7 and rk8: UI_DOCKED_MENU kept=N right
-- after each click, scope=false). Now the two Helper routes mark their call as a person's navigation and the open
-- passes as in stock (row UI_DOCKED_MENU ... person=N via=tab|back). The Enter key (INPUT_ACTION_OPEN_COCKPIT_MENU,
-- action 0x13d) opens the menu natively (X4's 0x8c7a70 -> MenuHandler::OpenMenu 0x8c82f0), not through OpenMenu.
-- What the menu then does for slot k (flight assist, modes, deployables, autopilot, dock, Get Up, weapons) goes through
-- the stock calls the replay families and the guard already take, as player 1's does.
-- p: present(on) (the probe's: true opens the scope from the probe's canonical frame and answers whether it did, false
-- closes it again), own() (the question, in whatever scope is open; may raise), log(text). Once per Lua state (a re-arm
-- finds the wrappers in env.X4LAN_OPEN_MENU_STOCK); returns the state {kept, passed, person, helper} or nil, why.
-- X4's automatic open asked for this client's own player (the probe's p.own): its ship docked, or a post that is not
-- the pilot's. A player on foot holds no post (post ''): aboard its docked ship it walks, and X4 opens no Ship
-- Interactions for it (13 Dec, stuck-1: player 2 stood up during its ship's docking approach; the menu opened at the
-- dock event for a walking player and its first-person keys never came back).
function K.docked_menu_own(occupied_docked,post,walking)
 if walking and (post==nil or post=='') then return false end
 return (occupied_docked and true or false) or ((post~=nil and post~='') and post~='pilotcontrol')
end
function K.docked_menu(env,p)
 if type(env.OpenMenu)~='function' then return nil,'no_open_menu' end
 if env.X4LAN_OPEN_MENU_STOCK then return nil,'armed' end
 local D={kept=0,passed=0,person=0,helper=false}
 local stock_open=env.OpenMenu
 env.X4LAN_OPEN_MENU_STOCK=stock_open
 local nav,via   -- the menu a person's navigation is opening right now, and its route
 local function counts() return 'kept='..D.kept..' passed='..D.passed..' person='..D.person end
 env.OpenMenu=function(name,...)
  if name~='DockedMenu' then return stock_open(name,...) end
  if nav=='DockedMenu' then
   D.person=D.person+1
   p.log('UI_DOCKED_MENU '..counts()..' via='..tostring(via))
   return stock_open(name,...)
  end
  local opened=p.present(true)
  local ok,own=pcall(p.own)
  if opened then p.present(false) end
  if ok and not own then
   D.kept=D.kept+1
   p.log('UI_DOCKED_MENU '..counts()..' scope='..tostring(opened))
   return
  end
  D.passed=D.passed+1
  return stock_open(name,...)
 end
 local H=env.Helper
 if type(H)=='table' and type(H.closeMenuAndOpenNewMenu)=='function' and type(H.closeMenu)=='function' then
  local stock={closeMenuAndOpenNewMenu=H.closeMenuAndOpenNewMenu,closeMenu=H.closeMenu}
  env.X4LAN_DOCKED_NAV_STOCK=stock
  -- the mark holds for the stock call only, also when it raises (the error goes on unchanged)
  local function finish(before,before_via,ok,...)
   nav,via=before,before_via
   if not ok then error((...),0) end
   return ...
  end
  local function marked(name,route,f,...)
   local before,before_via=nav,via
   nav,via=name,route
   return finish(before,before_via,K.held_call(env,f,...))
  end
  H.closeMenuAndOpenNewMenu=function(menu,newname,...)
   return marked(newname,'tab',stock.closeMenuAndOpenNewMenu,menu,newname,...)
  end
  -- Back with a return record (no conversation menu: that one returns to its conversation); without one it only closes
  H.closeMenu=function(menu,due,...)
   if due=='back' and type(menu)=='table' and not menu.conversationMenu and type(menu.param2)=='table' and type(menu.param2[1])=='string' then
    return marked(menu.param2[1],'back',stock.closeMenu,menu,due,...)
   end
   return stock.closeMenu(menu,due,...)
  end
  D.helper=true
 end
 return D
end

-- Another player's ship in the stock menus (manual test of 0.24.0: "shouldn't be able to add another player's ship to a
-- squad"). In coop every slot shares the player faction, so another player's slot ship is a "player-owned" ship to X4's
-- menus: the interact menu offered "Assign" (as a subordinate of the own ship, or the own ships as its subordinates),
-- its orders, the queue rows, rename, crew transfer, trade, the fleet entries and "Transfer to" for it, the map's
-- Information, Crew, Loadout, Order queue and Standing orders tabs its edit rows. In factions mode another player's ship
-- is another faction's to X4 already; its slot ship is handled the same way (it is never this client's own).
--   interact  every entry the menu inserts (menu.insertInteractionContent, looked up at each call) while its target, or one
--             of its selected ships, is another slot's ship, goes in inactive with K.OTHER_SHIP_TEXT as its mouseover,
--             unless it changes nothing of that ship: looking at it (K.OTHER_SHIP_ANY, the guidance section, X4's Info
--             entry, the scan and match speed actions by their key hint), the player's squad's broadcast orders, and
--             with only this player's own ships selected the orders those ships take with it as their target
--             (K.OTHER_SHIP_ON_TARGET: follow, dock at, fly to). The own ships and NPC-crewed fleet ships stay as before.
--   map       the map's info tabs of a ship (K.OTHER_SHIP_MAP) are drawn with "isplayerowned" false for another slot's ship
--             (GetComponentData swapped for the length of the call), so the map shows it read-only, as X4 shows a ship
--             that is not the player's: no name box, no crew sliders, no loadout settings, no queue editor.
--   net       the replay refuses such calls anyway (presentation/ui/replay/ui_replay.h, presentation/ui/menus/ui_build.h, the trade and faction
--             families' authority, the queue's slot_ship): a click can never change another player's ship.
-- p: env (Menus' globals: GetComponentData, Helper), menus() -> the menu tables, other(id) -> the slot of another
-- player's ship or nil, log(text) or nil. Returns the state {greyed, opened, wrapped={}, map_calls} with wrap() (every
-- frame until both menus are wrapped).
K.OTHER_SHIP_TEXT="This is another player's ship."
K.OTHER_SHIP_ANY={info=true,encyclopedia=true,guidance=true,targetobject=true,targetview=true,behaviourinspection=true,
 stopbehaviourinspection=true,livestream=true}
K.OTHER_SHIP_ON_TARGET={follow=true,dockat=true,dockrequest=true,flyto=true}
K.OTHER_SHIP_SECTIONS={guidance=true,behaviourinspection=true,playersquad_orders=true}
K.OTHER_SHIP_HINTS={'INPUT_ACTION_INFO_ACTION','INPUT_STATE_MATCH_SPEED','INPUT_ACTION_SCAN_ACTION'}
K.OTHER_SHIP_MAP={'setupInfoSubmenuRows','setupCrewInfoSubmenuRows','setupLoadoutInfoSubmenuRows','createOrderQueue','createStandingOrdersMenu'}
K.OTHER_SHIP_OWNED={isplayerowned=true,isreallyplayerowned=true}
-- The verdict for one entry: nil (as X4 has it) or 'other_ship'. case: 'target' (only the target is another player's) or
-- 'selected' (a selected ship is); hints: the key hints of K.OTHER_SHIP_HINTS that are not empty, as a set; info: X4's
-- Info handler (menu.buttonInfo).
function K.other_ship_verdict(case,section,entry,hints,info)
 if not case or type(entry)~='table' then return nil end
 if K.OTHER_SHIP_SECTIONS[section] then return nil end
 local kind=entry.type
 if kind~=nil then
  if K.OTHER_SHIP_ANY[kind] then return nil end
  if case=='target' and K.OTHER_SHIP_ON_TARGET[kind] then return nil end
  return 'other_ship'
 end
 -- X4's own actions (GetCompSlotPlayerActions) carry no type: Info by its handler, scan and match speed by their hint
 if info~=nil and entry.script==info then return nil end
 if type(entry.mouseOverText)=='string' and hints and hints[entry.mouseOverText] then return nil end
 return 'other_ship'
end
-- Map -> Teleport normally starts a fade on the client that clicked. Only the instant,
-- on-foot event travels through presentation/ui/menus/ui_compslot.h. Use that event without force or
-- control, after X4 has granted the destination for this player. A seated player first
-- sends the same GetUp as the dock menu and waits for the shared walking state. A player in
-- its own spacesuit sends at once (gate.pilot_suited): X4 grants it there, and X4's handler
-- (slot 1) or the gate's board (slots 2..N) ends the suit as X4 does at a dock-in.
-- With native_gate_friendly_passenger_teleport (opt-in, off by default) in own-companies mode,
-- a non-hostile teammate's walkable M/L/XL ship bypasses X4's +27 Allied check using force=true
-- while still enforcing teleportation research, hard/forced X4 denials, refusing S/XS ships,
-- and locking allowcontrolling=false.
K.TELEPORT_HARD_DENY={instorage=true,malfunction=true,research=true,range=true,size=true,slot=true}
K.WALKABLE_SHIP_CLASSES={'ship_m','ship_l','ship_xl'}
K.FRIENDLY_TELEPORT_TEXT='Teleport'
K.FRIENDLY_TELEPORT_HINT="Teleport as passenger onto this player's ship."
function K.friendly_passenger_check(p,S,id,why)
 if p.friendly_passenger_teleport~=true or p.coop then return false,why end
 if why and K.TELEPORT_HARD_DENY[why] then return false,why end
 local ok_d,dec=pcall(S.decimal,id)
 local target_slot=ok_d and p.slot_ships and p.slot_ships()[dec]
 if not target_slot or target_slot==p.own_slot then return false,why end
 local walkable=false
 if p.C then
  for _,cls in ipairs(K.WALKABLE_SHIP_CLASSES) do
   local ok_c,is_cls=pcall(function() return p.C.IsComponentClass(id,cls) end)
   if ok_c and is_cls then walkable=true;break end
  end
 end
 if not walkable then return false,'size' end
 if p.C then
  local ok_r,has_r=pcall(function() return p.C.HasResearched('research_teleportation') end)
  if not ok_r or not has_r then return false,'research' end
  local ok_f,fwhy=pcall(function() return ffi.string(p.C.CanTeleportPlayerTo(id,false,true)) end)
  if not ok_f then return false,why end
  if fwhy~='granted' then return false,fwhy end
 end
 if p.env and type(p.env.GetComponentData)=='function' then
  local lua_id=id
  if type(p.env.ConvertStringToLuaID)=='function' then
   local ok_l,lid=pcall(p.env.ConvertStringToLuaID,dec)
   if ok_l and lid~=nil then lua_id=lid end
  end
  local ok_e,hostile,enemy,owner=pcall(p.env.GetComponentData,lua_id,'ishostile','isenemy','owner')
  if ok_e and (hostile or enemy) then return false,'hostile' end
  if ok_e and type(owner)=='string' and owner~='' and type(p.env.GetUIRelation)=='function' then
   local ok_u,rel=pcall(p.env.GetUIRelation,owner)
   if ok_u and type(rel)=='number' and rel<0 then return false,'hostile' end
  end
 end
 return true,nil
end
-- What a refused click says to this PC's player. A fast travel out of a seat is no missing feature: up first.
function K.refused_text(p,name)
 local gate,slot=p.gate,p.own_slot or 1
 if name=='TeleportPlayerTo' and gate.pilot_foot_walking then
  local sits
  if slot<2 then
   pcall(ffi.cdef,'bool CanPlayerStandUp(void);')
   local ok,can=pcall(function() return p.C.CanPlayerStandUp() end)
   sits=ok and can
  else sits=gate.pilot_foot_walking(slot)~=1 and not (gate.pilot_suited and gate.pilot_suited(slot)==1) end
  if sits then return 'Stand up first (Get Up, Shift+D), then travel.',true end
 end
 if name=='TriggerAutosave' then return 'A tutorial is a game of its own: leave the multiplayer game first.',true end
 return 'Multiplayer: '..name..' is not shared between the players yet - nothing happened.'
end
function K.map_teleport(p,S)
 for _,decl in ipairs({'const char* CanTeleportPlayerTo(UniverseID,bool,bool);',
   'bool TeleportPlayerTo(UniverseID,bool,bool,bool);','bool CanPlayerStandUp(void);','bool GetUp(void);',
   'bool IsComponentClass(UniverseID,const char*);','bool HasResearched(const char*);'}) do
  pcall(ffi.cdef,decl)
 end
 local C,gate,slot=p.C,p.gate,p.own_slot
 local pending
 local function report(tick,id,result,message)
  p.log('UI_MAP_TELEPORT tick='..tostring(tick)..' slot='..slot..' target='..tostring(id)..' result='..result)
  if message and p.notify then pcall(p.notify,message) end
 end
 local function friendly_check(id)
  if p.friendly_passenger_teleport~=true or p.coop or id==nil or id==0 then return false end
  local ok_w,why=pcall(function() return ffi.string(C.CanTeleportPlayerTo(id,false,false)) end)
  if not ok_w or why=='granted' then return false end
  local allow=K.friendly_passenger_check(p,S,id,why)
  return allow==true
 end
 local function request(id)
  if pending then report(S.tick,id,'busy','A teleport is already pending.');return end
  if id==nil or id==0 or S.replaying or gate.ui_replay_local()~=1 then
   report(S.tick,id,'unavailable','Teleport unavailable.');return
  end
  -- Closing the menu drops its component slot. Pin the same reference the shared
  -- event uses so a recycled destination cannot take its place during GetUp.
  local ref=S.ctx.ref(id)
  if not ref then report(S.tick,id,'missing','Teleport destination unavailable.');return end
  pending={id=id,ref=ref,expires=S.tick+120}
 end
 -- On foot, and not in a chair: in one that is no post (the captain's quarters of a parked ship, a station's room) the
 -- gate still says player 1 walks, and X4's own player, theirs, can stand up.
 local function walks()
  return gate.pilot_foot_walking(slot)==1 and not (slot==1 and C.CanPlayerStandUp())
 end
 local function frame(tick)
  local q=pending
  if not q then return end
  if tick>=q.expires then
   pending=nil;report(tick,q.id,'timeout','Could not stand up to teleport.');return
  end
  if q.standing and not walks() then return end
  pending=nil
  local ok,result=S.click(function()
   if S.ctx.ref(q.id)~=q.ref then return 'changed' end
   local why=ffi.string(C.CanTeleportPlayerTo(q.id,false,false))
   local force=false
   if why~='granted' then
    local allow,reason=K.friendly_passenger_check(p,S,q.id,why)
    if not allow then return 'denied_'..tostring(reason or why) end
    force=true
   end
   if walks() then
    return C.TeleportPlayerTo(q.id,false,true,force) and 'sent' or 'refused'
   end
   if not q.standing and gate.pilot_suited and gate.pilot_suited(slot)==1 then
    return C.TeleportPlayerTo(q.id,false,true,force) and 'sent_suit' or 'refused_suit'
   end
   if not q.standing and C.CanPlayerStandUp() and C.GetUp() then return 'standing' end
   return 'seated'
  end,slot~=1)
  if not ok then result='error_'..tostring(result) end
  if result=='standing' then q.standing=true;pending=q end
  local message
  if result=='seated' then message='Stand up before teleporting.'
  elseif result~='standing' and result~='sent' and result~='sent_suit' then message='Teleport unavailable. Check the destination and range.' end
  report(tick,q.id,result,message)
 end
 return {request=request,frame=frame,friendly_check=friendly_check}
end
function K.other_ship_menus(p)
 local env=p.env
 local O={greyed=0,opened=0,wrapped={},map_calls=0}
 local function other(id) if id==nil or id==0 then return nil end;local ok,slot=pcall(p.other,id);return ok and slot or nil end
 local function log(text) if p.log then pcall(p.log,text) end end
 -- 'target', 'selected' or nil for the menu as it is now, and the other slot.
 function O.case(menu)
  for _,ship in ipairs(type(menu.selectedplayerships)=='table' and menu.selectedplayerships or {}) do
   local slot=other(ship)
   if slot then return 'selected',slot end
  end
  -- the target: menu.componentSlot is X4's UIComponentSlot (an ffi struct, cdata), its component a UniverseID
  local cs=menu.componentSlot
  local ok,component=pcall(function() return cs~=nil and cs.component or nil end)
  local slot=ok and other(component)
  if slot then return 'target',slot end
 end
 local function hints()
  local H=env.Helper;local out={}
  if type(H)~='table' or type(H.getInputMouseOverText)~='function' then return out end
  for _,name in ipairs(K.OTHER_SHIP_HINTS) do
   local ok,text=pcall(H.getInputMouseOverText,name)
   if ok and type(text)=='string' and text~='' then out[text]=true end
  end
  return out
 end
 local function wrap_interact(menu)
  local insert,prepare=menu.insertInteractionContent,menu.prepareActions
  if type(insert)~='function' or type(prepare)~='function' then return false end
  local teleport=menu.buttonTeleport
  local can_transfer=p.teleport and type(teleport)=='function'
  if can_transfer then
   menu.buttonTeleport=function(...)
    if menu.mode=='shipconsole' then return teleport(...) end
    p.teleport.request(menu.componentSlot.component)
    menu.onCloseElement('close')
   end
  end
  local current   -- the case of the menu being filled: {case, slot, hints, greyed, seen_teleport}
  menu.insertInteractionContent=function(section,entry,...)
   local c=current
   if not c then local case,slot=O.case(menu);c=case and {case=case,slot=slot,hints=hints(),greyed=0} or false end
   -- Leave X4's eligibility and tooltip intact only for our passenger button on the target.
   local aboard=c and c.case=='target' and can_transfer and menu.mode~='shipconsole' and
    section=='interaction' and type(entry)=='table' and entry.type=='teleport' and entry.script==menu.buttonTeleport
   if aboard then
    if current then current.seen_teleport=true end
    if not entry.active and p.teleport.friendly_check then
     local cs=menu.componentSlot
     local ok_id,comp=pcall(function() return cs~=nil and cs.component or nil end)
     if ok_id and comp and p.teleport.friendly_check(comp) then
      entry.active=true;entry.mouseOverText=K.FRIENDLY_TELEPORT_HINT
     end
    end
   end
   if c and not aboard and K.other_ship_verdict(c.case,section,entry,c.hints,menu.buttonInfo) then
    entry.active=false;entry.mouseOverText=K.OTHER_SHIP_TEXT
    O.greyed=O.greyed+1;if current then current.greyed=current.greyed+1 end
   end
   return insert(section,entry,...)
  end
  menu.prepareActions=function(...)
   local case,slot=O.case(menu)
   current=case and {case=case,slot=slot,hints=hints(),greyed=0,seen_teleport=false} or false
   local results=K.held(env,prepare,...)   -- its "drop inventory" entry reads the venture items (X4LAN_RESTRICTED_INSIDE)
   local c=current;current=nil
   if results[1] and c and c.case=='target' and not c.seen_teleport and can_transfer and
    menu.mode~='shipconsole' and p.teleport.friendly_check then
    local cs=menu.componentSlot
    local ok_id,comp=pcall(function() return cs~=nil and cs.component or nil end)
    if ok_id and comp and p.teleport.friendly_check(comp) then
     local label=K.FRIENDLY_TELEPORT_TEXT
     if type(env.ReadText)=='function' then
      local ok_t,text=pcall(env.ReadText,1001,7808)
      if ok_t and type(text)=='string' and text~='' then label=text end
     end
     insert('interaction',{type='teleport',text=label,helpOverlayID='interactmenu_teleport',
      helpOverlayText=' ',helpOverlayHighlightOnly=true,script=menu.buttonTeleport,active=true,
      mouseOverText=K.FRIENDLY_TELEPORT_HINT})
    end
   end
   if c then O.opened=O.opened+1;log('OTHER_SHIP_MENU menu=InteractMenu case='..c.case..' slot='..tostring(c.slot)..' greyed='..c.greyed) end
   if not results[1] then error(results[2],0) end
   return unpack(results,2,results.n)
  end
  return true
 end
 local depth,stock_gcd,crew_page=0,nil,false
 -- the crew page of a ship whose player holds no post on it now (p.crew_free(slot), coop): X4's own, buttons and all
 local function crew_free(id)
  local slot=crew_page and p.crew_free and other(id)
  if not slot then return false end
  local ok,free=pcall(p.crew_free,slot)
  return ok and free==true
 end
 local function scoped_gcd(id,...)
  local n=select('#',...)
  local results={stock_gcd(id,...)}
  local owned=false
  for i=1,n do if K.OTHER_SHIP_OWNED[select(i,...)] then owned=true;break end end
  if owned and other(id) and not crew_free(id) then
   for i=1,n do if K.OTHER_SHIP_OWNED[select(i,...)] then results[i]=false end end
  end
  return unpack(results,1,n)
 end
 local function wrap_map(menu)
  local count=0
  for _,name in ipairs(K.OTHER_SHIP_MAP) do
   local orig=menu[name]
   if type(orig)=='function' then
    count=count+1
    menu[name]=function(...)
     if depth==0 then
      if type(env.GetComponentData)~='function' then return orig(...) end
      stock_gcd=env.GetComponentData;env.GetComponentData=scoped_gcd
      crew_page=name=='setupCrewInfoSubmenuRows'
     end
     depth=depth+1;O.map_calls=O.map_calls+1
     local results=K.held(env,orig,...)   -- the crew tab reads the venture items (X4LAN_RESTRICTED_INSIDE)
     depth=depth-1
     if depth==0 then env.GetComponentData=stock_gcd;stock_gcd=nil end
     if not results[1] then error(results[2],0) end
     return unpack(results,2,results.n)
    end
   end
  end
  return count>0
 end
 function O.wrap()
  if O.wrapped.InteractMenu and O.wrapped.MapMenu then return end
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   if type(menu)=='table' and not O.wrapped[menu.name] then
    local done=(menu.name=='InteractMenu' and wrap_interact(menu)) or (menu.name=='MapMenu' and wrap_map(menu))
    if done then O.wrapped[menu.name]=true;log('OTHER_SHIP_MENUS_WRAPPED menu='..menu.name) end
   end
  end
 end
 return O
end

-- p: gate, C (ffi.C), env (the Lua globals), log, mask, slot_ships() -> {decimal=slot}, script (by absolute tick).
-- The players' colours by name: the chat's names (native_gate_chat.lua takes this list), the name tags, the HUD's
-- brackets, the radar's and the map's icons and the map's lists (native_gate_player_colours; players/player_colours.h).
-- The first eight are the slots' own; a player takes any that nobody has with /color (native_gate_chat_core.lua
-- K.colors_of), so a code names a colour, not a slot. Colours X4 9.00
-- does not use on its HUD, radar or map (user, 27 Nov): each one's OKLab hue is at least 14 degrees from every hue of
-- the 490 colour mappings those use (libraries/colors.xml: relations, factions, missions, guidance, highlights, the
-- holomap, the target monitor, the chat authors) and at least 0.08 (OKLab) from every one of those colours; the eight are
-- 0.117 or more apart, slots 1..4 and 1..5 also for protan and deutan vision (docs/PLAYTEST.md has the table). The four
-- after them (30 Dec, for /color) keep the 0.117 from one another and from the eight, and 0.08 from every colour X4 has
-- for an enemy, a neutral one, a friend and one's own; bronze lies by X4's dark orange (0.04: Split's colour on the map by
-- factions, ore), steel by its middle grey (0.078). Protan and deutan vision: violet and blue 0.025, all others 0.055 or more.
-- A player's fleet takes a lighter tint of its player's colour (K.PLAYER_TINT of the way to white). Codes: 1..12 the
-- colours (a player's own objects), 13..24 (12 + the colour) their tints (its fleet).
K.PLAYER_PALETTE={
 {name='lime',r=190,g=245,b=0},{name='violet',r=165,g=85,b=235},{name='rose',r=255,g=60,b=135},{name='mint',r=90,g=235,b=170},
 {name='lavender',r=195,g=170,b=255},{name='teal',r=0,g=160,b=120},{name='blue',r=95,g=100,b=255},{name='raspberry',r=200,g=40,b=110},
 {name='bronze',r=190,g=110,b=40},{name='steel',r=135,g=135,b=180},{name='sand',r=185,g=185,b=130},{name='orchid',r=235,g=110,b=215}}
K.PLAYER_COLOURS=12       -- the colours; with their tints the gate's codes (PCOL_CODES 24)
K.PLAYER_TINT=0.30
K.PLAYER_COLOURS_MAX=64   -- objects in the set (the gate's PCOL_MAX)
-- A course to a place in space, as X4 shows it (native_gate_tempzone_local, determinism/navigation/tempzone_local.h). With the module,
-- GetZoneAt in this client's own menus answers the sector itself where no zone holds the place (no temporary zone is made
-- for one client), so the menus' Plot course puts the course on the sector with the offset. The menus ask whether the
-- course is the object clicked (IsSameComponent(GetActiveGuidanceMissionComponent(), object): plotCourse removes the
-- course then, and the interact menu's entry reads "Remove course"); in X4 a course to a place is on its temporary zone,
-- never the sector clicked, so a second Plot course in that sector moves it. Here a course one of the two plotCourse
-- functions put on a sector through GetZoneAt's answer (the module's count moved during that call) is not that sector to
-- the menus: GetActiveGuidanceMissionComponent answers nil for it while it is the course; any other course, and that
-- one once another plotCourse (to a station, the sector itself, Remove course) replaced it, as X4 has it. The guidance
-- itself, the HUD, the map and the autopilot are X4's. p: env (the menus' globals), menus(), gate, log or nil. Returns
-- the state {hidden, marks, wrapped={}} with wrap() (every frame until both menus are wrapped; the global once).
function K.course_menus(p)
 local env,gate=p.env,p.gate
 local C={hidden=0,marks=0,wrapped={},mark=nil}
 local function course() local seq,sector=gate.tempzone_local_course();return seq,sector end
 local function id64(c)
  local ok,v=pcall(env.ConvertIDTo64Bit,c)
  return ok and tonumber(v) or nil
 end
 local function wrap_plot(menu)
  local orig=menu.plotCourse
  if type(orig)~='function' then return false end
  menu.plotCourse=function(...)
   local before=course()
   local results=K.held(env,orig,...)
   local after,sector=course()
   if after~=before then C.mark=sector;C.marks=C.marks+1 else C.mark=nil end
   if not results[1] then error(results[2],0) end
   return unpack(results,2,results.n)
  end
  return true
 end
 function C.wrap()
  if not C.global and type(env.GetActiveGuidanceMissionComponent)=='function' and gate.tempzone_local_course then
   local stock=env.GetActiveGuidanceMissionComponent
   C.stock=stock;K.course_stock=stock   -- the core's own looks read X4's answer
   env.GetActiveGuidanceMissionComponent=function(...)
    local c=stock(...)
    if c and C.mark and id64(c)==C.mark then C.hidden=C.hidden+1;return nil end
    if not c then C.mark=nil end
    return c
   end
   C.global=true
  end
  if C.wrapped.InteractMenu and C.wrapped.MapMenu then return end
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   if type(menu)=='table' and (menu.name=='InteractMenu' or menu.name=='MapMenu') and not C.wrapped[menu.name] and wrap_plot(menu) then
    C.wrapped[menu.name]=true
    if p.log then p.log('COURSE_MENUS_WRAPPED menu='..menu.name) end
   end
  end
 end
 return C
end
-- The map's orders page (a ship's orders and behaviour, menu_map.lua createOrderQueue) across the input delay. X4's page
-- reads the world back right after a click; in a session the click's calls land a delay later, on every client the same.
-- Measured from the playtest of 7 Dec (the anchor mining button worked only in part; remove all orders and behaviours
-- needed work) and X4's scripts (the same in 9.00 and the hotfix):
--  1. A new behaviour (buttonNewOrder with default: CreateOrder of a planned default order) found no planned order yet:
--     createOrderQueue left the planning page (no planned default order -> orderqueuemode nil), the page showed the old
--     behaviour, and the player chose the routine again (player 2 chose each mining routine twice, 2.3 s apart).
--  2. A change to the behaviour the ship has (a parameter of the 'default' order, the anchor space of a running mining
--     routine: copyDefaultOrderForPlanning) made the copy and asked for its parameters before either was there: the
--     stock handler then read the planned order's parameters, found none and stopped with a Lua error, so nothing was set.
--     (Its CopyDefaultOrderParamsForPlanning is the queue family's since 7 Dec: K.OP_QUEUE_LIST with the ship alone.)
--  3. Nothing drew the page again when a click's calls landed: X4 draws it again when the queue changes (onUpdate), not
--     when the behaviour, the planned behaviour or a parameter does. The anchor space picked, a behaviour confirmed, the
--     behaviour reset by "Remove all orders and assignments" stayed as they were on the page.
-- Here, for this client's own clicks (every slot, player 1 too): a planning page it asked for stays one until its planned
-- behaviour lands (K.PLAN_HOLD seconds at most), with the copy that is on its way as the planned order the handlers read
-- meanwhile (the behaviour the ship has and its parameters: what the copy will be); and every order call of this client's
-- player that lands draws the open orders page again: the shared wait (S.menus.wait, X4LAN_UI_MENUS: redraw 'MapMenu',
-- both panels) opened at the click, cancelled by the page's own Confirm and Discard. p: env, C, menus(), log or nil,
-- wait(spec) -> the wait or nil. Returns {wrapped, kept, standins, waits} with wrap() (every frame until the map is wrapped).
K.PLAN_HOLD=5
K.ORDER_PAGES={orderqueue=true,orderqueue_advanced=true,standingorders=true}
-- The ops whose landing draws this player's open orders page again: the orders and queue families' (K.OP_ORDERS_CLEAR ..
-- K.OP_QUEUE_LIST) and the faction family's records (RemoveCommander2 of "Remove all orders and assignments", F.OP).
K.PAGE_OPS={[0x41]=true,[0x42]=true,[0x43]=true,[0x44]=true,[0x45]=true,[0x46]=true,[0x5a]=true}
function K.order_page(p)
 local env=p.env
 local P={wrapped=false,kept=0,standins=0,waits=0,holds={}}   -- holds[instance]={object,at,copy,wait}
 local function now() local ok,t=pcall(env.getElapsedTime);return ok and tonumber(t) or 0 end
 local function log(text) if p.log then p.log(text) end end
 local function hold_of(menu,instance)
  local h=P.holds[instance]
  if h and (now()-h.at>K.PLAN_HOLD or h.object~=menu.infoSubmenuObject) then P.holds[instance]=nil;h=nil end
  return h
 end
 local function planned(menu)
  local ok,yes=pcall(function() return p.C.GetPlannedDefaultOrder(ffi.new('Order'),menu.infoSubmenuObject) end)
  return ok and yes
 end
 -- The copy on its way, as the handlers read it: the behaviour the ship has, with its parameters.
 local function standin(menu,instance)
  local data=menu.infoTableData and menu.infoTableData[instance]
  if not data or type(data.defaultorder)~='table' or not next(data.defaultorder) or planned(menu) then return end
  local copy={}
  for key,value in pairs(data.defaultorder) do copy[key]=value end
  local ok,params=pcall(env.GetOrderParams,menu.infoSubmenuObject,'default')
  copy.params=ok and type(params)=='table' and params or {}
  data.planneddefaultorder=copy
  P.standins=P.standins+1
 end
 -- A hold of a panel (nil: none): a new one opens the shared wait for this player's own order calls; the page is drawn
 -- again when one of them has run here (its planned order, a parameter), K.PLAN_HOLD seconds at most; an ended one is cancelled.
 local function hold(instance,h)
  local old=P.holds[instance]
  if old and old.wait and old.wait.cancel then pcall(old.wait.cancel) end
  if h and p.wait and not P.off then
   local ok,w=pcall(p.wait,{name='orderpage',landed=function(what,op) return K.PAGE_OPS[tonumber(op) or -1] or false end,redraw='MapMenu',keep=K.PLAN_HOLD})
   if ok and w then h.wait=w;P.waits=P.waits+1 end
  end
  P.holds[instance]=h
 end
 local function wrap(menu)
  local create,new,copy=menu.createOrderQueue,menu.buttonNewOrder,menu.copyDefaultOrderForPlanning
  local confirm,discard=menu.buttonDefaultOrderConfirm,menu.buttonDefaultOrderDiscard
  if type(create)~='function' or type(new)~='function' or type(copy)~='function' then return false end
  -- the planning page createOrderQueue itself left because its planned order is not there yet: kept
  local function keep(instance,before,results)
   local persistent=menu.infoTablePersistentData and menu.infoTablePersistentData[instance]
   local h=persistent and not P.off and hold_of(menu,instance)
   if h and type(before)=='table' and before.mode=='plandefaultorder' and persistent.orderqueuemode==nil and not planned(menu) then
    persistent.orderqueuemode=before
    if h.copy then persistent.planneddefaultorderiscopy=true;standin(menu,instance) end
    P.kept=P.kept+1
   end
   if not results[1] then error(results[2],0) end
   return unpack(results,2,results.n)
  end
  menu.createOrderQueue=function(frame,mode,instance)
   local persistent=menu.infoTablePersistentData and menu.infoTablePersistentData[instance]
   local before=persistent and persistent.orderqueuemode
   return keep(instance,before,K.held(env,create,frame,mode,instance))
  end
  menu.buttonNewOrder=function(orderid,default,instance,...)
   if default and orderid and orderid~='loop' and orderid~='TradePerform' and instance then hold(instance,{object=menu.infoSubmenuObject,at=now()}) end
   return new(orderid,default,instance,...)
  end
  menu.copyDefaultOrderForPlanning=function(instance,...)
   if instance then hold(instance,{object=menu.infoSubmenuObject,at=now(),copy=true}) end
   local results=K.held(env,copy,instance,...)
   if instance and P.holds[instance] and not P.off then standin(menu,instance) end
   if not results[1] then error(results[2],0) end
   return unpack(results,2,results.n)
  end
  if type(confirm)=='function' then menu.buttonDefaultOrderConfirm=function(instance,...) if instance then hold(instance,nil) end;return confirm(instance,...) end end
  if type(discard)=='function' then menu.buttonDefaultOrderDiscard=function(instance,...) if instance then hold(instance,nil) end;return discard(instance,...) end end
  return true
 end
 function P.wrap()
  if P.wrapped then return end
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   if type(menu)=='table' and menu.name=='MapMenu' and wrap(menu) then
    P.wrapped,P.map=true,menu
    log('ORDER_PAGE_WRAPPED menu=MapMenu')
   end
  end
 end
 return P
end
-- The 24 colours {r,g,b} in code order: the palette (default K.PLAYER_PALETTE), then its tints.
function K.player_colour_list(palette)
 palette=palette or K.PLAYER_PALETTE
 local list,n={},K.PLAYER_COLOURS
 for k=1,n do
  local c=type(palette)=='table' and palette[k] or nil
  if type(c)~='table' or type(c.r)~='number' or type(c.g)~='number' or type(c.b)~='number' then return nil,'no colour '..k end
  list[k]={r=c.r,g=c.g,b=c.b}
 end
 for k=1,n do
  local c=list[k]
  local function tint(v) return math.floor(v+(255-v)*K.PLAYER_TINT+0.5) end
  list[n+k]={r=tint(c.r),g=tint(c.g),b=tint(c.b)}
 end
 return list
end
-- "rrggbb,..." for the gate's map and radar answer.
function K.player_colour_hex(list)
 local parts={}
 for code=1,2*K.PLAYER_COLOURS do local c=list[code];parts[code]=string.format('%02x%02x%02x',c.r,c.g,c.b) end
 return table.concat(parts,',')
end
-- The chunk the gate runs once in the target system's own environment (ui/core/lua/targetsystem.lua, its own Anark Lua
-- state): config.relationColor[7 + code] for the gate's statuses 6 + code, each a copy of the player's own property's
-- entry (index 6: the same alpha and glow, the obstructed variant as much darker as X4's own) in the code's colour.
-- Its last line is the marker the gate looks for.
-- The HUD's boxes in every drawn frame (native_gate_hud_boxes, presentation/ui/hud_boxes.h). The chunk the gate runs once in the
-- target system's own environment (ui/core/lua/targetsystem.lua, its own Anark Lua state) after it has put the script's
-- private table there (X4LAN_BOX_PRIVATE, an upvalue of its onUpdate). It defines X4LAN_BOXES, which the gate calls in
-- every slot 10 call (the step's frame and each frame between two steps) with the drawn poses and camera in place: each
-- connected target element on screen is moved to its target's projection in that frame, and its box corners to that
-- frame's box size, as the script's own update places them once a step (getTargetElementPosition / updateRectangleElements:
-- GetUIElementRectangleScreenPosition for a box, GetUIElementScreenPosition for an icon). Nothing else: no state, slide,
-- relation or text, no element that went off screen or changed its mode (the step's update does those), nothing in the
-- worldspace (VR) mode. Returns the elements moved, the sum and the largest move (screen units): how far the step's
-- placement was off the drawn ship in this frame; then the screen jitter of the biggest box on screen (the nearest large
-- ship: the change of its per-frame screen motion from one frame to the next, X4LAN_BOX_LAST keeps the last two): its
-- count, sum of squares and largest (screen units). Then the HUD's target elements by their objects (a measurement, 3 Dec: the
-- 0.25.1 report 'icons pop in and out'): objects that got an element since the last call, objects that lost theirs, and
-- of the first those that had lost it within K.HUD_BOX_BACK_FRAMES calls (dropped and shown again: a pop). Last the element
-- and the projection of the biggest box (or the first icon), which the gate compares with what it draws. Its last line is
-- the marker the gate looks for.
-- With a box go, by the same move, what the step's script laid out with it: the brackets of the target and of a mission
-- target, the lead marker of the target (it keeps its place beside the box: X4 computes both from one state), its missile
-- locks (the ring on the target, and the one on its way there, at the same share of the way). An element at the screen's
-- edge goes to this frame's place on the edge while it stays off screen.
-- Between two steps (9 Dec, a hand test: the hull and shield bars stuttered in turns): an element that left the screen goes to
-- this frame's place on the edge, one that came on goes onto its projection (X4's next update changes their modes), and a
-- box whose size changed takes what the step laid out from its corner along: the hull/shield bar (height and width) and the
-- rectangle mode's icons. A box of a whole object keeps its size: no extra work then. (The chunk must stay below the gate's
-- HBOX_CHUNK_MAX, 8192 bytes.)
K.HUD_BOX_BACK_FRAMES=60
-- The flight direction marker (targetsystem updateVelocityIndicator, once a step), only where the environment has pcall and
-- require: the target system's has both (its file starts with require('ffi') and declares C.GetVelocityScreenPosition);
-- elsewhere the marker stays X4's. That call's answer does not move between two steps (10 Dec, hud-3: it turns the ship's
-- velocity at the thread's game time into the ship's frame with its simulated pose at that time, and neither moves in the
-- frames between two steps; the drawn ship and the camera on it then cancel out), so per frame it only repeated the step's
-- place. native_gate_hud_marker (mode, the probe's own value when absent):
--   'lead'  (default) between two steps the marker goes on along its own screen motion of the last step, a share i/n of it
--           (i: frames since the step, n: frames a step, measured), so it is close to the next step's place when that comes;
--           at most one step's worth; a step's move beyond K.HUD_MARK_JUMP screen units (a view change, the marker shown
--           again) is not carried on;
--   'glide' from where it was drawn to the step's place over the step's frames (one step behind; the fallback);
--   'step'  the frame's own call (as 0.26.5); false / 'off': X4's place, once a step.
-- A new step is seen when X4's update has written a place other than the one written here (these are multiples of 1/4,
-- X4's whole units). Off screen (the edge mode) the marker stays X4's. Only the marker's two position attributes are set.
-- native_gate_hud_marker_rows = N: a VELOCITY_MARK row (DebugError, X4's log) for each of the first N frames placed.
K.HUD_MARK_JUMP=150
K.HUD_MARK_MODES={lead=true,glide=true,step=true,off=true}
function K.hud_marker_mode(v)
 if v==nil or v==true then return 'lead' end
 if v==false then return 'off' end
 return K.HUD_MARK_MODES[v] and v or nil
end
function K.hud_boxes_chunk(mode,rows)
 mode=K.hud_marker_mode(mode) or 'lead'
 rows=math.max(0,math.floor(tonumber(rows) or 0))
 local text=(([==[
local P=X4LAN_BOX_PRIVATE
local GA,SA=getAttribute,setAttribute
local VP=type(pcall)=='function' and pcall or nil
local VOK,VFFI=false,nil
if VP and type(require)=='function' then VOK,VFFI=VP(require,'ffi') end
local VC=VOK and type(VFFI)=='table' and VFFI.C or nil
local VM,VR,M='MODE',ROWS,{n=4,f=0}
X4LAN_BOX_MARK=M
local function mark()
 local v=P.velocityIndicator
 if not VC or VM=='off' or type(v)~='table' or not v.active or not v.onscreen or v.element==nil then M.ox=nil return end
 local e=v.element
 local ok,r=VP(function() return VC.GetVelocityScreenPosition(v.size,v.size_offscreen*1.5) end)
 if not(ok and r and r.onscreen and r.speed>1) then M.ox=nil return end
 local gx,gy,ax,ay=r.screenx,r.screeny,GA(e,'position.x'),GA(e,'position.y')
 local new,ex,ey=ax~=M.ox or ay~=M.oy
 if new then
  if M.ox then
   M.n=M.n+(M.i+1-M.n)/4
   ex,ey=gx-M.ox,gy-M.oy
   M.dx,M.dy,M.gx,M.gy=gx-M.sx,gy-M.sy,M.ox-gx,M.oy-gy
  else M.dx,M.dy,M.gx,M.gy=0,0,0,0 end
  M.sx,M.sy,M.i=gx,gy,0
 else M.i=M.i+1 end
 local t,ox,oy,dx,dy=M.i/M.n,gx,gy,M.dx,M.dy
 if VM=='glide' then t=1-(M.i+1)/M.n dx,dy=M.gx,M.gy end
 if t>1 then t=1 elseif t<0 then t=0 end
 if VM~='step' and dx*dx+dy*dy<JUMP*JUMP then ox,oy=gx+dx*t,gy+dy*t end
 ox,oy=ox-ox%0.25,oy-oy%0.25
 SA(e,'position.x',ox) SA(e,'position.y',oy)
 M.ox,M.oy,M.f=ox,oy,M.f+1
 if M.f<=VR and DebugError then DebugError('[X4LAN] VELOCITY_MARK f='..M.f..' new='..(new and 1 or 0)..' i='..M.i..' n='..M.n..' x4='..ax..','..ay..' g='..gx..','..gy..' out='..ox..','..oy..' err='..(ex and ex..','..ey or '-')) end
end
local LAST={te=nil,x=nil,y=nil,dx=nil,dy=nil}
X4LAN_BOX_LAST=LAST
local LINK={frame=0,on={},gone={}}
X4LAN_BOX_LINK=LINK
local function links()
 LINK.frame=LINK.frame+1
 local now,ups,downs,backs={},0,0,0
 for _,te in ipairs(P.targetElements) do
  if te.connected and te.componentID then now[tostring(te.componentID)]=true end
 end
 for id in pairs(now) do
  if not LINK.on[id] then
   ups=ups+1
   local g=LINK.gone[id]
   if g and LINK.frame-g<=BACK then backs=backs+1 end
   LINK.gone[id]=nil
  end
 end
 for id in pairs(LINK.on) do if not now[id] then downs=downs+1;LINK.gone[id]=LINK.frame end end
 LINK.on=now
 if LINK.frame%600==0 then for id,g in pairs(LINK.gone) do if LINK.frame-g>BACK then LINK.gone[id]=nil end end end
 return ups,downs,backs
end
local function shift(e,dx,dy)
 local x,y=GA(e,'position.x'),GA(e,'position.y')
 if type(x)=='number' and type(y)=='number' then SA(e,'position.x',x+dx) SA(e,'position.y',y+dy) end
end
local function target(ox,oy,x,y)
 if P.aimTargetElementActive and P.aimTargetElementMode~='inactive' and P.aimElement then shift(P.aimElement,x-ox,y-oy) end
 if not P.missileLocksEnabled or type(P.missileLock)~='table' then return end
 for _,m in ipairs(P.missileLock) do
  if m.state~='inactive' then
   local mx,my=GA(m.targetElement,'position.x'),GA(m.targetElement,'position.y')
   if type(mx)=='number' and type(my)=='number' and (mx-ox)*(mx-ox)+(my-oy)*(my-oy)<1 then
    SA(m.targetElement,'position.x',x) SA(m.targetElement,'position.y',y)
    local lx,ly,r=GA(m.lockElement,'position.x'),GA(m.lockElement,'position.y'),ox*ox+oy*oy
    if r>1 and type(lx)=='number' and type(ly)=='number' then
     local share=(lx*ox+ly*oy)/r
     SA(m.lockElement,'position.x',x*share) SA(m.lockElement,'position.y',y*share)
    end
   end
  end
 end
end
-- What the step's script laid out from its box's corner (updateHullShield, the rectangle mode's icons): moved with the corner
-- when this frame's box size differs from the step's. The hull/shield bar hangs at the upper left corner's height and is as
-- wide as the box: its height follows the corner, its width (scale.x, 100 screen units to 1) the change of the box's width
-- (twice the corner's x move, which keeps its centre where it is). Elements that are not shown are moved the same way.
local function layout(te,dx,dy)
 if te.hullShieldElement~=nil then
  local y,sx=GA(te.hullShieldElement,'position.y'),GA(te.hullShieldElement,'scale.x')
  if type(y)=='number' then SA(te.hullShieldElement,'position.y',y+dy) end
  if type(sx)=='number' then SA(te.hullShieldElement,'scale.x',sx-2*dx/100) end
 end
 if te.iconActive and te.rectangleNormalElement~=nil then
  if te.mainTextureElement~=nil then shift(te.mainTextureElement,dx,dy) end
  if te.commanderIconElement~=nil then shift(te.commanderIconElement,dx,dy) end
  if type(te.additionalIcons)=='table' then
   for i=1,4 do local a=te.additionalIcons[i] if type(a)=='table' and a.active and a.modelElement~=nil then shift(a.modelElement,dx,dy) end end
  end
 end
end
X4LAN_BOXES=function()
 if type(P)~='table' or P.useWorldSpacePositions or type(P.targetElements)~='table' then return 0,0,0,0,0,0,0,0,0,nil,0,0 end
 local n,sum,max=0,0,0
 local big,bx,by,barea=nil,nil,nil,0
 local first,fx,fy=nil,0,0
 local maxsize=config.maxRectangleScreenSize
 for _,te in ipairs(P.targetElements) do
  if te.connected and te.posID and te.onScreen and te.targetSystem then
   local x,y,on,w,h
   if te.rectangleNormalElement~=nil or te.rectangleMissionElement~=nil then
    local size=(te.connectionName=='') and te.minRectangleSize or maxsize
    local a,b,_,o,ww,hh=GetUIElementRectangleScreenPosition(te.posID,te.minRectangleSize,size)
    x,y,on,w,h=a,b,o,ww,hh
   end
   if not on then
    local a,b,_,o=GetUIElementScreenPosition(te.posID,P.reservationSize,P.reservationSize)
    x,y,on,w,h=a,b,o,nil,nil
   end
   if on and type(x)=='number' and type(y)=='number' then
    local ox,oy=GA(te.targetSystem,'position.x'),GA(te.targetSystem,'position.y')
    if type(ox)=='number' and type(oy)=='number' then
     local d=((x-ox)*(x-ox)+(y-oy)*(y-oy))^0.5
     sum=sum+d
     if d>max then max=d end
     if te.softtarget then target(ox,oy,x,y) end
    end
    SA(te.targetSystem,'position.x',x)
    SA(te.targetSystem,'position.y',y)
    if not first then first,fx,fy=te,x,y end
    if w and h and w*h>barea then big,bx,by,barea=te,x,y,w*h end
    if w and h then
     local c=config.rectangleSizeCorrection
     local soft=te.softtarget and (te.isSofttargetRectangleShown and te.rectangleSofttargetElement or te.rectangleTargetElement)
     local cdx,cdy=0,0
     for _,entry in ipairs(config.targetBracketElements) do
      local nx,ny=entry.xDir*(w+c)/2,entry.yDir*(h+c)/2
      local corner=te.rectangleNormalElement or te.rectangleMissionElement
      if entry.positionid=='upperleft' and corner~=nil then
       local px,py=GA(getElement(entry.element,corner),'position.x'),GA(getElement(entry.element,corner),'position.y')
       if type(px)=='number' and type(py)=='number' then cdx,cdy=nx-px,ny-py end
      end
      if te.rectangleNormalElement~=nil then
       local element=getElement(entry.element,te.rectangleNormalElement)
       local px,py=GA(element,'position.x'),GA(element,'position.y')
       SA(element,'position.x',nx)
       SA(element,'position.y',ny)
       if soft and type(px)=='number' and type(py)=='number' then shift(getElement(entry.element,soft),nx-px,ny-py) end
      end
      if te.rectangleMissionElement~=nil then
       local element=getElement(entry.element,te.rectangleMissionElement)
       SA(element,'position.x',nx)
       SA(element,'position.y',ny)
      end
     end
     if cdx~=0 or cdy~=0 then layout(te,cdx,cdy) end
    end
    n=n+1
   elseif type(x)=='number' and type(y)=='number' then
    -- it left the screen since the step: to this frame's place on the edge (its mode changes at the next step)
    SA(te.targetSystem,'position.x',x)
    SA(te.targetSystem,'position.y',y)
    n=n+1
   end
  elseif te.connected and te.posID and te.onScreen==false and te.targetSystem then
   -- along the edge, or onto the screen where it came on since the step (its mode changes at the next step)
   local x,y=GetUIElementScreenPosition(te.posID,P.reservationSize,P.reservationSize)
   if type(x)=='number' and type(y)=='number' then
    SA(te.targetSystem,'position.x',x)
    SA(te.targetSystem,'position.y',y)
    n=n+1
   end
  end
 end
 local jn,jsq,jmax=0,0,0
 if big and big==LAST.te and LAST.x then
  local dx,dy=bx-LAST.x,by-LAST.y
  if LAST.dx then
   local j=((dx-LAST.dx)*(dx-LAST.dx)+(dy-LAST.dy)*(dy-LAST.dy))^0.5
   jn,jsq,jmax=1,j*j,j
  end
  LAST.dx,LAST.dy=dx,dy
 else
  LAST.dx,LAST.dy=nil,nil
 end
 LAST.te,LAST.x,LAST.y=big,bx,by
 mark()
 local ups,downs,backs=links()
 local m=big or first
 return n,sum,max,jn,jsq,jmax,ups,downs,backs,m and m.targetSystem,big and bx or fx,big and by or fy
end
X4LAN_HBOX=1]==]):gsub('BACK',tostring(K.HUD_BOX_BACK_FRAMES)):gsub('MODE',mode):gsub('ROWS',tostring(rows)):gsub('JUMP',tostring(K.HUD_MARK_JUMP)))
 -- without the indentation: the gate takes at most 8,191 bytes (HBOX_CHUNK_MAX)
 return (text:gsub('\n[ \t]+','\n'))
end
function K.player_colour_chunk(list)
 local lines={'local rc=config.relationColor local base=rc[6]',
  'local floor=math and math.floor or function(v) return v-v%1 end',
  'local function top(c) local m=c.r if c.g>m then m=c.g end if c.b>m then m=c.b end return m end',
  'local dim=top(base.element.normal)>0 and top(base.element.obstructed)/top(base.element.normal) or 1',
  'local function copy(src,r,g,b) local t={} for k,v in pairs(src) do t[k]=v end t.r=r t.g=g t.b=b return t end',
  'local function entry(r,g,b) local function d(v) return floor(v*dim+0.5) end',
  ' return {element={normal=copy(base.element.normal,r,g,b),obstructed=copy(base.element.obstructed,d(r),d(g),d(b))},',
  '  text={normal=copy(base.text.normal,r,g,b),obstructed=copy(base.text.obstructed,r,g,b)}} end'}
 for code=1,2*K.PLAYER_COLOURS do local c=list[code];lines[#lines+1]=string.format('rc[%d]=entry(%d,%d,%d)',7+code,c.r,c.g,c.b) end
 lines[#lines+1]='X4LAN_PCOLOUR='..2*K.PLAYER_COLOURS
 return table.concat(lines,'\n')
end
-- X4's restricted Lua functions (the online ones: OnlineGetUserItems, the player information's venture items) check every
-- Lua frame on the stack, not only their caller (Lua::RegisteredFunctionWrapper -> its verification walks lua_getstack 1..n
-- and refuses when any frame's source is not one of the game's own files): one frame of ours under a stock menu function
-- (a wrapper around onShowMenu, a scope around a button) made the call answer nil with "called from non-verified source",
-- and the stock menu failed on it (9 Dec, 0.26.5-pre1: the player information menu opened half, then its onUpdate failed
-- every frame; the host's game had no menu for 1,700 steps). Our wrappers therefore call a stock function as a tail call
-- where they have nothing to do after it (LuaJIT keeps no frame of the caller), and where a frame of ours must stay (the
-- faction view, the inventory scope) these functions answer what K.RESTRICTED gives instead of being refused: the stock
-- menus index the answer at once. K.cover_restricted puts that answer in front of the global once per Lua state: a call
-- with no frame of this extension on the stack goes to X4's function as a tail call (unchanged, verified as before).
-- The answers are an offline game's (no session, no venture items, no team): every restricted function the stock menus
-- read a value from (an audit of 9.00's UI scripts, 9 Dec: the player information, the map, the interact menu, the station
-- configuration and the helper call 30 of X4's 98), so a stock function under a frame of ours shows what it shows offline
-- instead of failing on X4's nil. The ones that only act (log in, send, clear) are refused by X4 itself there (nothing).
local function none() return {} end
local function no() return false end
local function zero() return 0 end
local function invalid() return {isvalid=false} end
K.RESTRICTED={OnlineGetUserItems=none,OnlineGetUserItemAmount=zero,GetVentureOutcomes=none,OnlineGetLogbookRewards=none,
 OnlineGetContacts=none,OnlineGetNumContacts=zero,OnlineGetPlatformFriendList=none,OnlineGetChatMessages=none,
 OnlineGetChatGroupUsers=none,OnlineGetNumUnreadChatMessages=zero,OnlineGetScenarioRankings=none,
 OnlineGetCurrentTeam=invalid,OnlineGetCurrentOperation=invalid,OnlineGetCurrentSeason=invalid,
 OnlineGetUserName=function() return '','' end,OnlineGetCurrentUserLanguage=function() return '' end,
 OnlineHasSession=no,OnlineIsOnlineModeActive=no,OnlineIsCurrentTeamValid=no,OnlineHasVentureLogbookReward=no,
 IsOnlineSavePossible=no,OnlineIsGameRegistered=no,OnlineHasPreviousSessionToken=no,OnlineUserArePrivateMessagesAllowed=no,
 OnlineIsVentureAssetAccessUnlocked=no,OnlineCanUnlockVentureAssetAccess=no,OnlineCanInviteUser=no,OnlineCanChangeTeamName=no,
 OnlineGetVersionIncompatibilityState=zero,OnlineGetMultiversePatronInfo=none}
-- A stock function called from a wrapper of ours that has work to do after it (so a frame of ours stays under it): the
-- restricted functions answer K.RESTRICTED's value for its length (X4 would refuse them: X4LAN_RESTRICTED_INSIDE). Every
-- wrapper of a stock menu function either ends in a tail call to it or calls it through here (the guard test
-- tests/test_native_gate_ui_restricted.py arms every wrapper module and fails on a frame of ours under X4's check).
-- Returns pcall's results packed ({n=..., ok, ...}); K.held_call the same unpacked.
function K.held(env,fn,...)
 local inside=env.X4LAN_RESTRICTED_INSIDE
 env.X4LAN_RESTRICTED_INSIDE=true
 local results={n=0}
 local function keep(...) results={n=select('#',...),...} end
 keep(pcall(fn,...))
 env.X4LAN_RESTRICTED_INSIDE=inside
 return results
end
function K.held_call(env,fn,...)
 local r=K.held(env,fn,...)
 return unpack(r,1,r.n)
end
K.EXTENSION_SOURCE='x4_lan_lab'
-- true when a Lua frame of this extension is on the stack from `level` on, counted from this function (debug.getinfo,
-- called directly: through pcall the levels would count pcall's frame; nil when the debug library is not there: then
-- nothing is covered by the stack and the specific fixes alone hold).
function K.own_frame_on_stack(dbg,level)
 if type(dbg)~='table' or type(dbg.getinfo)~='function' then return nil end
 for at=level or 3,200 do
  local info=dbg.getinfo(at,'S')
  if not info then return false end
  if info.what~='C' and type(info.source)=='string' and info.source:find(K.EXTENSION_SOURCE,1,true) then return true end
 end
 return false
end
function K.cover_restricted(env,log,dbg)
 local stock=env.X4LAN_RESTRICTED_STOCK
 if stock then return stock end
 stock={}
 env.X4LAN_RESTRICTED_STOCK=stock
 dbg=dbg or env.debug
 local covered,said=0,{}
 for name,answer in pairs(K.RESTRICTED) do
  local orig=env[name]
  if type(orig)=='function' then
   stock[name]=orig
   env[name]=function(...)
    if env.X4LAN_RESTRICTED_INSIDE or K.own_frame_on_stack(dbg,3) then
     if not said[name] then said[name]=true;log('UI_RESTRICTED_COVERED name='..name..' (a frame of the extension under a stock call: answered for X4)') end
     return answer(...)
    end
    return orig(...)   -- a tail call: X4's check sees the stock caller's frames only
   end
   covered=covered+1
  end
 end
 log('UI_RESTRICTED_COVER functions='..covered..' stack='..tostring(type(dbg)=='table' and type(dbg.getinfo)=='function'))
 return stock
end
-- The menus' 3D previews in a session (9 Dec, two games of 0.26.5-pre1 and a reproduction on two clients: out of sync
-- some steps after a player looked at Encyclopedia entries with their preview). X4's previews are world objects of one
-- client: CreateObjectInPresentationCluster makes a cluster under the galaxy and an object of the entry's macro in it
-- (U::Galaxy::CreatePresentationCluster: a cluster of the universe at runtime, marked as a presentation), the world's
-- update moves them and takes them away again when the menu cleans up, and a cutscene (CreateCutsceneDescriptor,
-- StartCutscene) orbits them or a real object: all on the viewing client alone, with runtime IDs and work the other
-- clients never have. The paint mod preview even sends its InstallPaintMod on that client's own object to every client
-- (the assets family captures it). Until the engine gives such objects their own IDs and keeps them out of the world's
-- step, a session makes none: the three globals answer nothing in the menus' environment (the Encyclopedia, the player
-- information's empire, inventory, message and personnel pages, the timelines menu; the HUD's monitors have their own
-- environment and the gate's own mission videos), and the Encyclopedia shows the entry's icon in the preview's place.
-- p.previews == true keeps X4's previews (a test of the engine's fix). Once per Lua state; rows UI_PREVIEWS_OFF (armed)
-- and UI_PREVIEW_OFF (the first refused call of each global, then every 100th).
K.PREVIEW_GLOBALS={'CreateObjectInPresentationCluster','CreateCutsceneDescriptor','StartCutscene'}
function K.previews_off(env,log)
 if env.X4LAN_PREVIEW_STOCK then return env.X4LAN_PREVIEW_STOCK end
 local stock,counts,armed={},{},0
 env.X4LAN_PREVIEW_STOCK=stock
 for _,name in ipairs(K.PREVIEW_GLOBALS) do
  local orig=env[name]
  if type(orig)=='function' then
   stock[name]=orig;armed=armed+1
   env[name]=function()
    local n=(counts[name] or 0)+1;counts[name]=n
    if n==1 or n%100==0 then log('UI_PREVIEW_OFF name='..name..' calls='..n..' (a menu preview makes no object or cutscene in a session)') end
    return nil
   end
  end
 end
 log('UI_PREVIEWS_OFF functions='..armed)
 return stock
end
-- The Encyclopedia draws its entry's icon where the preview was (its own icon mode, as for entries without a model):
-- its setupRenderTarget asked as for an icon, a tail call (no frame of ours stays). Once per menu table.
function K.preview_menus(menus)
 for _,menu in ipairs(menus and menus() or {}) do
  if type(menu)=='table' and menu.name=='EncyclopediaMenu' and not menu.x4lan_preview_icon and type(menu.setupRenderTarget)=='function' then
   local setup=menu.setupRenderTarget
   menu.x4lan_preview_icon=setup
   menu.setupRenderTarget=function(renderobject,isicon,paintmod,iscomponent) return setup(renderobject,true,paintmod,iscomponent) end
   return true
  end
 end
end
-- The timeline's voiced articles in a session (28 Dec). X4's page starts the film and the voice by itself, on the PC where it
-- is open: the film is off (above), and the voice (StartVoiceSequence2) is a line of the ship's computer in the world, whose
-- end X4's scripts hear. X4's Envoy story waits for just that ('watch the archive entry'), so it went on on one PC alone.
-- Here the page's own start finds no voice, and the article is a signal of its player instead (K.SLOT_SIGNALS): every PC's
-- script speaks it as that player's line (native_gate_ui_replay.xml Article), heard by that player only, and that player's
-- story goes on (native_gate_envoy_article.xml). 'stop': the page is closed, or another article picked, while it speaks. The
-- menu's own StopVoiceSequence then finds nothing to stop. Rows UI_ARTICLE_PAGE and UI_ARTICLE. true: the page is wrapped.
function K.article_page(menus,env,slot,galaxy,log)
 for _,menu in ipairs(menus and menus() or {}) do
  if type(menu)=='table' and menu.name=='TimelineMenu' and type(menu.onUpdate)=='function' and type(menu.onRowChanged)=='function'
    and type(menu.cleanupHelper)=='function' then
   if menu.x4lan_article then menu.x4lan_article.slot=slot;return true end
   local update,changed,clean,A=menu.onUpdate,menu.onRowChanged,menu.cleanupHelper,{slot=slot}
   menu.x4lan_article=A
   local function say(what)
    log('UI_ARTICLE what='..what..' slot='..A.slot)
    env.SignalObject(galaxy(),'x4lan_article',what,A.slot)
   end
   local function hush() if A.speaks then A.speaks=nil;say('stop') end end
   menu.onUpdate=function(...)
    local since,entry=menu.activatecutscene,menu.selectedEntry
    local voice=type(entry)=='table' and entry.voice
    if not since or type(voice)~='string' or voice=='' then return update(...) end   -- nothing to start: X4's own
    entry.voice=''
    local out=K.held(env,update,...)
    entry.voice=voice
    if not out[1] then error(out[2],0) end
    -- X4 starts the article one second behind the page's drawing, and again in every update until the film's place is there: once here
    if since+1<env.getElapsedTime() and A.since~=since and env.IsKnownItem('timeline',entry.id) then A.since,A.speaks=since,true;say(voice) end
    return unpack(out,2,out.n)
   end
   menu.onRowChanged=function(...)
    local before=menu.selectedEntry
    changed(...)
    if menu.selectedEntry~=before then hush() end
   end
   menu.cleanupHelper=function(...) clean(...);hush() end
   return true
  end
 end
end
-- Slot k's company faction, for the trade and the faction family. It is settled in the step in which the slot's ship first
-- has the owner the session's plan names for the slot (p.company_of): from then on neither a ship it sells nor one it gives
-- to another player nor one it is given changes it (25 Dec: giving away the ship one had flown last gave the giver the
-- receiver's windows and money). Before that, and without a plan: its ship's owner while that is a player company, else the
-- last company it had (mirrors native uitrade_slot_faction: selling the slot's active ship to a wharf must never turn the
-- slot into terran/boron). Kept once a step, for every slot, in the probe's frame: the same step and the same world on
-- every PC. A read from a PC's own menus keeps nothing: there the slot's own faction may stand in the player faction's place.
-- One shared company (mode 'coop'): every slot plays for X4's player faction, with a ship or without one. Until 29 Dec 2026
-- nothing was settled there, and a player who had lost their ship and walked had each order to the stations refused.
function K.company_of(plan)
 if type(plan)~='table' or type(plan.slots)~='table' then return nil end
 if plan.mode=='coop' then return function() return 'player' end end
 if plan.mode~='factions' then return nil end
 return function(slot) local s=plan.slots[slot];return type(s)=='table' and s.faction or nil end
end
function K.companies(p)
 local gate,env,kept,settled=p.gate,p.env,{},{}
 local R={kept=kept,settled=settled}
 -- A new world: the gate forgets what the world before it settled.
 for slot=1,p.company_of and gate.ui_trade_company and p.slots or 0 do gate.ui_trade_company(slot,'') end
 function R.slot_ship(slot) for d,s in pairs(p.slot_ships()) do if s==slot then return d end end end
 function R.faction_of(decimal)
  if not decimal then return nil end
  local ok,owner=pcall(env.GetComponentData,env.ConvertStringTo64Bit(decimal),'owner')
  return ok and type(owner)=='string' and owner or nil
 end
 function R.is_company(id) return type(id)=='string' and (id=='player' or id:match('^x4lan_player%d+$')~=nil) end
 local function viewed() return gate.faction_present_open~=nil and gate.faction_present_open()==1 end
 -- Settled only when the gate has it too (1); a gate that refuses (0) is asked again in the next step, one without the
 -- question (native Linux) leaves it to these scripts ('none').
 local refused={}
 local function settle(slot,id)
  if not (p.company_of and p.company_of(slot)==id) then return nil end
  kept[slot]=id
  local native=gate.ui_trade_company and gate.ui_trade_company(slot,id) or 'none'
  settled[slot]=native~=0 or nil
  if native~=0 then return native end
  if refused[slot] then return nil end
  refused[slot]=true
  return 0
 end
 -- The company slot k plays for whatever they fly: nil before it is settled, and without a plan.
 function R.settled_faction(slot) return settled[slot] and R.slot_faction(slot) or nil end
 function R.slot_faction(slot)
  if settled[slot] then
   -- in a PC's own menus its own company and X4's player faction have changed places (players/factions/faction_present.h)
   local id,mine=kept[slot],kept[p.own_slot]
   if not (mine and viewed()) then return id end
   return id==mine and 'player' or id=='player' and mine or id
  end
  local faction=R.faction_of(R.slot_ship(slot))
  if R.is_company(faction) then return faction end
  return kept[slot] or faction
 end
 function R.keep()
  if viewed() or (gate.ui_replay_local and gate.ui_replay_local()==1) then return end
  local function seen(slot,faction)
   if settled[slot] then return end
   kept[slot]=faction
   local native=settle(slot,faction)
   if native then p.log('SLOT_COMPANY slot='..slot..' company='..faction..' native='..tostring(native)) end
  end
  -- X4's own player is of X4's player faction from the start, with a ship or without one (they gave their only ship away),
  -- and in one shared company every player is
  for slot=1,p.company_of and (p.slots or 1) or 0 do if p.company_of(slot)=='player' then seen(slot,'player') end end
  for decimal,slot in pairs(p.slot_ships()) do
   local faction=R.faction_of(decimal)
   if R.is_company(faction) then seen(slot,faction) end
  end
 end
 -- For a joiner (the join package's 'slot_company'): 'v1|' and slot:company, by slot. The joiner has not seen a ship that
 -- was sold before it came; its gate keeps the company too (the money row, the faction scope).
 function R.state()
  local slots,parts={},{}
  for slot in pairs(kept) do slots[#slots+1]=slot end
  table.sort(slots)
  for i,slot in ipairs(slots) do parts[i]=string.format('%d:%s',slot,kept[slot]) end
  return 'v1|'..table.concat(parts,',')
 end
 function R.restore(text)
  local list=assert(tostring(text):match('^v1|(.*)$'),'slot company join state')
  for part in list:gmatch('[^,]+') do
   local slot,id=part:match('^(%d+):([%w_]+)$')
   assert(slot and R.is_company(id),'slot company join state')
   kept[tonumber(slot)]=id
   local native=settle(tonumber(slot),id) or not p.company_of and gate.ui_trade_company and gate.ui_trade_company(tonumber(slot),id) or 'none'
   p.log('SLOT_COMPANY_JOINED slot='..slot..' company='..id..' native='..tostring(native))
  end
 end
 return R
end
function K.session(p)
 local gate,C,env,log,mask=p.gate,p.C,p.env,p.log,p.mask
 K.cover_restricted(env,log)
 if p.previews~=true then K.previews_off(env,log) end
 local S={replaying=false,captured=0,refused=0,applied=0,ui_only=0,unblocked=K.unblocked(mask),ops={},extras={},parts={}}   -- ops, extras: other cores' parts
 local orders=math.floor(mask/K.FAMILY.orders)%2==1
 local queue=math.floor(mask/K.FAMILY.queue)%2==1
 local events=math.floor(mask/K.FAMILY.events)%2==1
 local missions=math.floor(mask/K.FAMILY.missions)%2==1
 local conversation=math.floor(mask/K.FAMILY.conversation)%2==1
 -- A component ID's digits; nil and what it was for a value that is none (a crew member's seed is 64 bits wide and X4's
 -- ConvertIDTo64Bit answers with a Lua number: 1.2e+19).
 local function id_text(id)
  local kind=type(id)
  if kind=='number' then return string.format('%.0f',id) end
  local ok,value=true,id
  if kind~='cdata' then ok,value=pcall(env.ConvertIDTo64Bit,id) end
  local text=(tostring(value):gsub('ULL$',''))
  if ok and text:match('^%d+$') then return text end
  return nil,kind..':'..tostring(id)..(kind~='cdata' and '->'..(ok and type(value) or 'error')..':'..tostring(value) or '')
 end
 local function decimal(id) return (assert((id_text(id)),'invalid runtime component ID')) end
 S.decimal=decimal
 local ctx
 ctx={
  -- never raises: a capture runs inside X4's own menu scripts (nil and what the value was: K.encode_call's reason)
  ref=function(id)
   local text,bad=id_text(id)
   if not text then return nil,bad end
   local ref=gate.ui_replay_ref(text)
   ctx.first=ctx.first or ref   -- the call's first object: a talk's person (the conversation family's send, below)
   return ref
  end,
  resolve=function(ref,kind)
   local runtime,why=gate.ui_replay_resolve(ref)
   if not runtime then return nil,why end
   return kind=='luaid' and env.ConvertStringToLuaID(runtime) or env.ConvertStringTo64Bit(runtime)
  end}
 -- Mission and offer IDs are MD cues: with the missions or conversation family they travel as cue references (the
 -- events family's SignalObject 'accept' carries the offer's ID). Without them such a value stays unmapped (refused).
 if (missions or conversation) and gate.ui_missions_cue_ref then
  ctx.cue_ref=function(id)
   local ok,text=pcall(decimal,id)
   local ref=ok and gate.ui_missions_cue_ref(text) or nil
   ctx.named=ref or ctx.named   -- the call names this mission or offer (the events family's send, below)
   return ref
  end
  ctx.resolve_cue=function(ref,kind)
   local id,why=gate.ui_missions_cue_resolve(ref)
   if not id then return nil,why end
   return kind=='luaid' and env.ConvertStringToLuaID(id) or env.ConvertStringTo64Bit(id)
  end
 end
 S.ctx=ctx
 -- No refusal without a word (29 Dec 2026: 78 orders of a player on foot were skipped and the game said nothing): what is
 -- refused of this client's own player is one plain chat line, at most one a minute (p.say: the probe's ticklog.urgent,
 -- CHAT_URGENT kind=order_refused), beside the rows; never a banner.
 function S.say(text)
  if p.say and text then pcall(p.say,'order_refused',(tostring(text):gsub('^Multiplayer: %l',function(m) return m:sub(-1):upper() end))) end
 end
 -- An order of this client's player that did nothing: its info line, at most every K.GUARD_NOTICE_TICKS ticks.
 local order_told
 function S.tell_order(why)
  if why=='mismatch' and S.split_apart then return end   -- out of sync: S.tell_ref_refused's line instead
  if tostring(why):find(K.FRIENDS_SHIP,1,true) then return end   -- a mod's doing: no menu of X4's offers it
  local tick=S.tick or 0
  if not p.notify or (order_told and tick-order_told<K.GUARD_NOTICE_TICKS) then return end
  order_told=tick
  pcall(p.notify,K.order_refusal(why));S.say(K.order_refusal(why))
 end
 -- A refusal for length of any family (the cores call it: R.tell_length): counted, and its player's line at most every
 -- K.GUARD_NOTICE_TICKS ticks.
 local length_told
 S.length_refused={}
 for _,family in ipairs(K.LENGTH_FAMILIES) do S.length_refused[family]=0 end
 S.native_globals={}   -- the events calls the native queue refused this frame, in order (its row names only lua_global)
 function S.tell_length(family,what)
  family=S.length_refused[family] and family or 'other'
  S.length_refused[family]=S.length_refused[family]+1
  if K.LENGTH_SILENT[tostring(what)] then return end   -- an event, no action: no line (K.LENGTH_SILENT)
  local tick=S.tick or 0
  if not p.notify or (length_told and tick-length_told<K.GUARD_NOTICE_TICKS) then return end
  length_told=tick
  pcall(p.notify,K.length_refusal(family,what));S.say(K.length_refusal(family,what))
 end
 function S.length_status()
  local out={}
  for _,family in ipairs(K.LENGTH_FAMILIES) do out[#out+1]=family..':'..S.length_refused[family] end
  return table.concat(out,',')
 end
 -- (19 Dec, the owner's session ended by a stop 164 ui_ref_mismatch while out of sync) A reference that differs in a game
 -- known out of sync (the probe's split verdict 'apart' in gate.ui_replay_split) refuses its action on this PC and the
 -- session runs on: one UI_REF_REFUSED row per action, the acting player's line once per action (another player's at
 -- most every K.GUARD_NOTICE_TICKS ticks). In sync nothing changes: such a reference stops the session.
 S.ref_refused=0
 S.REF_REFUSED_LINE='This action could not be matched: the game is out of sync. Ask the host to resync.'
 local other_refused_told
 function S.split_state()   -- gate.ui_replay_split's answer, nil without the method
  if not gate.ui_replay_split then return nil end
  local ok,text=pcall(gate.ui_replay_split)
  text=ok and tostring(text or '') or ''
  local t,k,kind=text:match('last=(%d+):(%d+):(%S+)')
  return {apart=text:match('apart=1')~=nil,sections=tonumber(text:match('sections=(%d+)')) or 0,
   refs=tonumber(text:match('refs=(%d+)')) or 0,tick=tonumber(t),slot=tonumber(k),kind=kind}
 end
 function S.tell_ref_refused(tick,slot,kind)
  S.ref_refused=S.ref_refused+1
  slot=tonumber(slot) or 0
  log(string.format('UI_REF_REFUSED tick=%d slot=%d kind=%s n=%d',tonumber(tick) or 0,slot,tostring(kind),S.ref_refused))
  if not p.notify then return end
  if slot==(p.own_slot or 1) then pcall(p.notify,S.REF_REFUSED_LINE) return end
  tick=tonumber(tick) or 0
  if other_refused_told and tick-other_refused_told<K.GUARD_NOTICE_TICKS then return end
  other_refused_told=tick
  pcall(p.notify,'An action of player '..slot..' could not be matched here: the game is out of sync. Ask the host to resync.')
 end
 -- The native part of a slot's action refused in the gate's frame (gate.ui_replay_split's sections rose): told here.
 function S.split_seen(tick)
  local split=S.split_state()
  if not split then return nil end
  if split.sections>(S.split_sections or 0) then
   S.split_sections=split.sections
   S.tell_ref_refused(split.tick or tick,split.slot,split.kind)
  end
  return split
 end
 local function refuse(what,why,args)
  S.refused=S.refused+1
  log('UI_REPLAY_REFUSED what='..what..' why='..tostring(why)..(args and ' args='..args or ''))
  if K.LENGTH_WHY[why] then S.tell_length(K.length_family(what),what)
  elseif K.ORDER_CALLS[what] then S.tell_order(why) end
 end
 -- Stock functions, once per Lua state (a re-arm finds the wrappers in the globals).
 local stock=env.X4LAN_UI_REPLAY_STOCK
 if not stock then
  stock={CreateOrder=env.CreateOrder,SetOrderParam=env.SetOrderParam,RemoveOrderListParam=env.RemoveOrderListParam,
   CopyDefaultOrderParamsForPlanning=env.CopyDefaultOrderParamsForPlanning}
  for _,name in ipairs(K.GLOBALS) do stock[name]=env[name] end
  for _,name in ipairs(K.CONVERSATION) do stock[name]=env[name] end
  env.X4LAN_UI_REPLAY_STOCK=stock
 end
 S.stock=stock
 -- Missions per player: this client's mission menus list its own slot's missions (players/missions/mission_owners.h 'lists'). The
 -- stock menus walk GetNumMissions() and GetMissionDetails(i): both answer the own slot's and nobody's (a client's own
 -- guidance, a mission no accept made), by index among those. Presentation only: nothing here reaches the simulation.
 if p.mpp and env.GetNumMissions and env.GetMissionDetails and gate.mpp_owner then
  if not stock.GetNumMissions then stock.GetNumMissions,stock.GetMissionDetails=env.GetNumMissions,env.GetMissionDetails end
  if not stock.GetMissionObjective then stock.GetMissionObjective=env.GetMissionObjective end
  local map,last_tick,last_total={},-1,-1
  local function own(id)
   local ok,text=pcall(decimal,id)
   if not ok then return true end
   local owner=gate.mpp_owner(text)
   return owner==0 or owner==p.own_slot
  end
  local function refresh()
   map={}
   last_tick=S.tick
   last_total=tonumber(stock.GetNumMissions()) or 0
   for i=1,last_total do if own((stock.GetMissionDetails(i))) then map[#map+1]=i end end
   return #map
  end
  local function ensure(i)
   local total=tonumber(stock.GetNumMissions()) or 0
   if S.tick~=last_tick or total~=last_total or not map[i] or map[i]>total or not own((stock.GetMissionDetails(map[i]))) then refresh() end
   return map[i]
  end
  env.GetNumMissions=function() return refresh() end
  env.GetMissionDetails=function(i)
   local raw=ensure(i)
   if raw then return stock.GetMissionDetails(raw) end
  end
  -- The map's mission manager reads each listed mission's objective, timeout and progress by the same index
  -- (menu_map.lua getMissionInfoHelper: GetMissionObjective(i)): it is the own list's index too (live 1 Dec, mission
  -- sweep: player 2's "Pilots Wanted" showed no objective and its upkeep mission showed player 1's).
  if type(stock.GetMissionObjective)=='function' then
   env.GetMissionObjective=function(i)
    if type(i)~='number' then return stock.GetMissionObjective(i) end
    local raw=ensure(i)
    if raw then return stock.GetMissionObjective(raw) end
   end
  end
  S.own_missions=refresh
 end
 -- Offers per player (#57): this client's offer lists hold its own slot's offers and nobody's (an offer the session's own
 -- generation made around slot 1's player, an NPC's), never another slot's (players/missions/mission_owners.h 'offers': slot k's
 -- generation claims what it makes for slot k). The map's Mission Offers read the list with
 -- Helper.ffiVLA(list,'uint64_t',C.GetNumCurrentMissionOffers,C.GetCurrentMissionOffers,...); the target monitor and the
 -- interact menu name a station's offer with GetMissionOfferAtConnection (its eleventh answer, the offer). Presentation
 -- only, the same rule as the mission lists: nothing here reaches the simulation.
 if p.mpp and gate.mpp_owner then
  local function own_offer(id)
   local ok,text=pcall(decimal,id)
   if not ok then return true end
   local owner=gate.mpp_owner(text)
   return owner==0 or owner==p.own_slot
  end
  S.own_offer=own_offer
  -- A call's answer takes the caller's offer (live H1, 11 Dec): md.Story_Hyperion's sighting call asks "press F" while the
  -- Huntress' offer (Ch1_CreateOffer: create_offer actor=$CryptidHuntressActor cue=$MissionCue) waits on the map; X4's
  -- answer and the board's accept both end in Ch1_AcceptMission (create_mission offercue=$MissionCue). The board's accept
  -- of slot k claims the offer's cue for slot k first (SignalObject(actor,'accept',offer) below), so the mission and the
  -- story's next frames are player k's; the answer took nothing, and Ch1_AcceptMission ran as nobody's: the mission
  -- and its course would have been player 1's. Now, after slot k's answer was raised (its own frames of the call heard it
  -- in its scope; the story's signals to the accept are later frames), the offer whose person is the one the question is
  -- about (GetMissionOfferDetails' 22nd answer; gate.md_media_actor) and that nobody owns is claimed for slot k, as the
  -- board's accept claims it. Another player's offer stays theirs. X4's own lists, the same on every client (the probe's
  -- M.offers). ' offer=<id>:<claimed|own|slotN>' on the apply's row, '' when the caller has no offer.
  function S.answer_offer(slot,actor)
   if not (C and env.GetMissionOfferDetails and env.ConvertStringToLuaID and gate.mpp_claim) then return '' end
   -- Offer discovery filters GetCurrentMissionOffers by the active universe player (P_1 when unscoped), so
   -- scan inside slot's scope when player 2+ answers a call while player 1 is in another sector.
   local scoped=slot~=1 and gate.mpp_scope and gate.mpp_unscope
   if scoped and gate.mpp_scope(slot)~=1 then return '' end
   local found
   pcall(function()
    for _,board in ipairs({true,false}) do
     local n=tonumber(C.GetNumCurrentMissionOffers(board)) or 0
     if n>0 and n<=4096 then
      local list=ffi.new('uint64_t[?]',n)
      for i=0,(tonumber(C.GetCurrentMissionOffers(list,n,board)) or 0)-1 do
       local id=(tostring(list[i]):gsub('ULL$',''))
       local d={env.GetMissionOfferDetails(env.ConvertStringToLuaID(id))}
       local ok,who=pcall(decimal,d[22])
       if ok and who==actor then found=id;return end
      end
     end
    end
   end)
   if scoped and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave');return '' end
   if not found then return '' end
   local owner=tonumber(gate.mpp_owner(found)) or 0
   if owner==slot then return ' offer='..found..':own' end
   if owner~=0 then return ' offer='..found..':slot'..owner end
   return ' offer='..found..(gate.mpp_claim(slot,found)==1 and ':claimed' or ':refused')
  end
  local H=env.Helper
  if type(H)=='table' and type(H.ffiVLA)=='function' and not stock.ffiVLA then
   stock.ffiVLA=H.ffiVLA
   local function same(a,b)
    local ok,yes=pcall(function() return a==b or tostring(a)==tostring(b) end)
    return ok and yes
   end
   local offers_fn=C and select(2,pcall(function() return C.GetCurrentMissionOffers end))
   local map_missions_fn=C and select(2,pcall(function() return C.GetMapComponentMissions end))
   H.ffiVLA=function(result,kind,size_fn,fn,...)
    local is_offers=offers_fn and same(fn,offers_fn)
    local is_map_missions=not is_offers and map_missions_fn and same(fn,map_missions_fn)
    if not ((is_offers or is_map_missions) and type(result)=='table') then return stock.ffiVLA(result,kind,size_fn,fn,...) end
    local before=#result
    local answer=(function(...) return {n=select('#',...),...} end)(stock.ffiVLA(result,kind,size_fn,fn,...))
    local kept,hidden=before,0
    for i=before+1,#result do
     local id=result[i]
     result[i]=nil
     if own_offer(id) then kept=kept+1;result[kept]=id else hidden=hidden+1 end
    end
    if is_offers then S.offers_hidden=(S.offers_hidden or 0)+hidden
    else S.map_missions_hidden=(S.map_missions_hidden or 0)+hidden end
    return unpack(answer,1,answer.n)
   end
  end
  if type(env.GetMissionOfferAtConnection)=='function' and not stock.GetMissionOfferAtConnection then
   stock.GetMissionOfferAtConnection=env.GetMissionOfferAtConnection
   env.GetMissionOfferAtConnection=function(...)
    local answer=(function(...) return {n=select('#',...),...} end)(stock.GetMissionOfferAtConnection(...))
    if answer[11]~=nil and not own_offer(answer[11]) then
     S.offers_hidden=(S.offers_hidden or 0)+1
     return
    end
    return unpack(answer,1,answer.n)
   end
  end
 end
 -- A ship no order of slot `slot` (default: this client's) may change (presentation/ui/replay/ui_replay.h uirep_slot_ship_for, asked
 -- through gate.ui_replay_ship_refused): another player's ship, or any ship a player holds a post on. A player's own ship
 -- it holds no post on (on foot, standing in it docked, out in its spacesuit) takes orders as the fleet ship X4 has it then
 -- (playtest of 7 Dec: player 1's "Remove all orders and assignments" and "Dock at" on its own ship refused while it
 -- walked). Without the gate's answer, and in the A/B's 'before', every slot ship (the rule before).
 local function is_slot_ship(id,slot)
  local ok,text=true,id   -- a Lua ID or the decimal runtime ID itself
  if not (type(id)=='string' and id:match('^%d+$')) then ok,text=pcall(decimal,id) end
  if not ok then return false end
  if S.order_page_off or not gate.ui_replay_ship_refused then return p.slot_ships()[text]~=nil end
  return gate.ui_replay_ship_refused(text,slot or p.own_slot or 1)~=0
 end
 -- At the apply: why no order of slot `slot` may change this ship, nil when it may. Beside the rule above a ship of another
 -- player's company (uirep_friends_ship): X4's menus never offer one, but it clears its queue and ends its loop for whoever
 -- calls, and a mod that looks after every ship calls it from player 1's PC (30 Dec).
 local function order_refused(id,slot)
  if is_slot_ship(id,slot) then return 'slot_ship' end
  if S.order_page_off or not gate.ui_replay_ship_refused then return nil end
  local ok,text=true,id
  if not (type(id)=='string' and id:match('^%d+$')) then ok,text=pcall(decimal,id) end
  if ok and gate.ui_replay_ship_refused(text,slot,1)==2 then return K.FRIENDS_SHIP end
 end
 -- A course to a place in space in the stock menus (K.course_menus, native_gate_tempzone_local).
 if p.course_menus and p.menus then S.course_menus=K.course_menus{env=env,menus=p.menus,gate=gate,log=log} end
 -- The map's orders page across the input delay (K.order_page): every slot's own clicks, on by default with the queue family.
 -- Its redraw at the landing is the shared wait's (S.menus.wait, X4LAN_UI_MENUS: made at the end of this session).
 if queue and p.menus then S.order_page=K.order_page{env=env,C=C,menus=p.menus,log=log,wait=function(spec) return S.menus and S.menus.wait(spec) end} end
 -- Another player's ship in the stock menus (K.other_ship_menus): greyed out on this client, read-only in the map.
 if p.slot_ships and p.own_slot and p.menus then
  if p.compslot and gate.pilot_foot_walking then S.teleport=K.map_teleport(p,S) end
  -- coop: a slot on foot or in its suit holds no post on the ship it left: that ship's crew page is the company's
  -- (the crew claims' held-post rule, ui_replay queue.h uirep_ship_held_other)
  local free=p.coop and gate.pilot_foot_walking and function(slot)
   return gate.pilot_foot_walking(slot)==1 or (gate.pilot_suited~=nil and gate.pilot_suited(slot)==1)
  end or nil
  S.other_ship=K.other_ship_menus{env=env,menus=p.menus,log=log,teleport=S.teleport,crew_free=free,other=function(id)
   local slot=p.slot_ships()[decimal(id)]
   if slot and slot~=p.own_slot then return slot end
  end}
 end
 if orders then
  env.CreateOrder=function(...)
   if S.replaying then return stock.CreateOrder(...) end
   local args,n={...},select('#',...)
   if n<1 then return refuse('CreateOrder','arguments') or 0 end
   if is_slot_ship(args[1]) then return refuse('CreateOrder','slot_ship') or 0 end
   local hex,why=K.encode_call(args,n,ctx,K.PART_DATA*K.PARTS_MAX)
   if not hex then return refuse('CreateOrder',why) or 0 end
   if #hex/2<=K.EVENT_FIT then
    if gate.ui_replay_push(K.OP_LUA_CALL,hex)==1 then S.captured=S.captured+1 end   -- a native refusal counts and logs itself
    return 0
   end
   local sent=0
   for _,part in ipairs(K.split_call(hex)) do
    if gate.ui_replay_push(K.OP_LUA_CALL,part)~=1 then break end   -- the queue is full: the receiver drops what it has
    sent=sent+1
   end
   if sent>0 then S.captured=S.captured+1 end
   return 0
  end
 end
 -- Order parameters of queued orders (the queue editor): captured with the queue family, with the count of this slot's
 -- creates applied so far (the index they mean is mapped at apply), refused without it.
 if orders or queue then
  local function param(name,op)
   return function(...)
    if S.replaying then return stock[name](...) end
    if not queue then return refuse(name,'not_replayed_yet') end
    local n=select('#',...)
    if n<3 then return refuse(name,'arguments') end
    if is_slot_ship((...)) then return refuse(name,'slot_ship') end
    -- one event, at most EVENT_FIT bytes (the native queue's limit): a longer one is refused HERE, with the person's line
    -- (it went to the queue and was refused there, in the log only). The stock menus set a list one entry per call
    -- (menu_map.lua: RemoveOrderListParam of each old entry, then SetOrderParam of each new one), so a list of any
    -- length goes through as calls of one ware or sector each (13 Dec).
    local hex,why=K.encode_call({gate.ui_replay_queue_seen(),...},n+1,ctx,K.EVENT_FIT)
    if not hex then return refuse(name,why) end
    if gate.ui_replay_push(op,hex)==1 then
     S.captured=S.captured+1;S.params_sent=(S.params_sent or 0)+1
     if S.menus then S.menus.param_sent(name,...) end   -- the chosen value shows at the click (X4LAN_UI_MENUS)
    end
   end
  end
  env.SetOrderParam=param('SetOrderParam',K.OP_QUEUE_PARAM)
  env.RemoveOrderListParam=param('RemoveOrderListParam',K.OP_QUEUE_LIST)
  -- The behaviour page's change to the behaviour a ship has (menu_map.lua copyDefaultOrderForPlanning: CreateOrder of a
  -- planned copy, then this): the copy takes the running behaviour's parameters. Until 7 Dec the UI guard refused it (no
  -- family had it): the copy kept the routine's own defaults, and Confirm reset the other parameters of a running mining
  -- or trade routine. Captured with the queue family behind the copy's create, as K.OP_QUEUE_LIST with the ship alone.
  if queue and stock.CopyDefaultOrderParamsForPlanning then
   env.CopyDefaultOrderParamsForPlanning=function(...)
    local name='CopyDefaultOrderParamsForPlanning'
    if S.replaying then return stock[name](...) end
    if S.order_page_off then return refuse(name,'order_page_off') end   -- the A/B's 'before' (op order_page 0)
    if select('#',...)<1 then return refuse(name,'arguments') end
    if is_slot_ship((...)) then return refuse(name,'slot_ship') end
    local hex,why=K.encode_call({gate.ui_replay_queue_seen(),(...)},2,ctx)
    if not hex then return refuse(name,why) end
    if gate.ui_replay_push(K.OP_QUEUE_LIST,hex)==1 then S.captured=S.captured+1 end
   end
  end
 end
 -- The events family (P3): AddUITriggeredEvent and SignalObject reach MD, whose player.entity is slot 1's player. Slot 1's
 -- client captures its menus' calls and every client runs them at the apply tick (canonical: slot 1's, the others
 -- dropped); slots 2+ are refused until their MD scope exists. The probe's own calls, the simulation's (no local phase)
 -- and the apply run the stock function at once. A UI-only event (K.UI_ONLY) goes nowhere: X4 gives it to scripts alone.
 -- Every row names the call's screen/control or signal (K.args_text).
 if events then
  S.capture_event={}
  for id,name in ipairs(K.GLOBALS) do
   if stock[name] then
    env[name]=function(...)
     if S.mod_answers and not K.ui_only(name,...) and S.mod_answers.drop(name,...) then return end   -- another PC gives this answer
     if S.mod_options and S.mod_options.early(name,...) then return end   -- before the first step: a mod's words wait
     if S.replaying or gate.ui_replay_local()~=1 then return stock[name](...) end
     S.deed=name=='AddUITriggeredEvent' and S.mod_answers~=nil and S.mod_answers.deed(select(2,...))
     local out=S.capture_event[name](...)
     S.deed=nil
     return out
    end
    S.capture_event[name]=function(...)
     local args=K.args_text(name,...)
     if K.ui_only(name,...) then
      S.ui_only=S.ui_only+1
      log('UI_REPLAY_LOCAL what='..name..' args='..args..' why=ui_only')
      return
     end
     if p.own_slot~=1 and not p.mpp then return refuse(name,'slot',args) end   -- missions per player: every slot's own
     if S.mod_options and S.mod_options.steady(name,args,...) then return end   -- a clock: once a step is enough
     ctx.named=nil
     local sent_args,count=K.event_args(name,{...}),select('#',...)
     if S.deed and count<=3 then sent_args[4],count=true,4 end   -- player 1's own word (K.said_by_1)
     if K.offer_signal(name,sent_args) and K.sectors_apart(gate) then sent_args[1]=nil end
     local hex,why=K.encode_call(sent_args,count,ctx)
     if S.mod_options then
      if hex and #hex/2+1>K.EVENT_FIT then hex,why=nil,'too_long' end   -- what the queue would refuse
      if not hex and K.WIDE_WHY[why] then   -- a mod's long words travel in pieces
       ctx.wide=true
       local long,why2=K.encode_call(sent_args,count,ctx,K.WIDE_MAX)
       ctx.wide=nil
       if long and S.mod_options.long(byte_hex(id)..long,args) then S.captured=S.captured+1;return end
       why=why2 or why
      end
     end
     if not hex then return refuse(name,why,args) end
     -- A mod's first words wait for the players' window, and what follows a mod's options for the game's answer.
     if S.mod_options and S.mod_options.hold(byte_hex(id)..hex,ctx.named) then S.captured=S.captured+1;return end
     -- With dynamic sector loading an offer may be on this PC alone: the native half asks the others first and sends the
     -- call when every PC has it (players/missions/ui_missions asks_run); without it the call goes out at once.
     local sent
     if ctx.named then sent=gate.ui_missions_push(K.OP_LUA_GLOBAL,byte_hex(id)..hex,ctx.named)
     else sent=gate.ui_replay_push(K.OP_LUA_GLOBAL,byte_hex(id)..hex) end
     if sent==1 then S.captured=S.captured+1
     else S.native_globals[#S.native_globals+1]=name;log('UI_REPLAY_REFUSED what='..name..' why=native args='..args) end   -- the native row (UI_REPLAY_REFUSED_NATIVE) says why
    end
   end
  end
 end
 -- The options of mods (native_gate_mod_options_core.lua): one table for the game, the notebook's door and the line.
 if events and p.mod_options and X4LAN_MOD_OPTIONS then
  p.mod_options.env,p.mod_options.gate,p.mod_options.log,p.mod_options.own_slot=env,gate,log,p.own_slot
  p.mod_options.signal=stock.AddUITriggeredEvent
  p.mod_options.coop=p.coop
  S.mod_options=X4LAN_MOD_OPTIONS.attach(S,p.mod_options,K)
  if X4LAN_MOD_ANSWERS and p.mod_options.answers~=false then S.mod_answers=X4LAN_MOD_ANSWERS.attach(S,p.mod_options,K) end   -- on with S.mod_answers.arm()
 end
 -- The conversation family (slot 1): the menus' conversation calls are captured like the events family's and run on
 -- every client at the apply tick; the four without component arguments reach the guard's hook as well when a script
 -- holds the C function itself (captured there, the same event). Slots 2+: refused, the person is told at most every
 -- K.MISSIONS_NOTICE_TICKS ticks (MD acts on slot 1's player; per player conversations are the report's model (c)).
 local notice_slot
 local function slot_notice(text)
  local tick=S.tick or 0
  if p.notify and (not notice_slot or tick-notice_slot>=K.MISSIONS_NOTICE_TICKS) then
   notice_slot=tick
   pcall(p.notify,text)
  end
 end
 local function slot_refuse(name,args)
  refuse(name,'slot',args)
  slot_notice(p.conv_slots and K.CONVERSATION_OTHER or 'Multiplayer: '..name..' works for player 1 only for now - nothing happened.')
 end
 S.slot_refuse=slot_refuse
 -- With dynamic sector loading a click is asked first (players/missions/ui_missions asks_run): a mission, an offer or a
 -- question that not every PC has, or a conversation that runs on one of them, and the click goes nowhere; or a choice
 -- that would change the world in a talk with a person whom not every PC has, and the talk ends (talks_verify). X4's own
 -- sound of a click that cannot be, on this PC alone; a taken conversation is also said, as at the apply.
 -- A question answered in vain because somebody talks stays on the monitor: the answer key takes it again (native_gate_chat.lua poll_answer).
 function K.ask_again() if type(X4LAN_CHAT)=='table' then X4LAN_CHAT.answered=nil end end
 K.ASKED_IN_VAIN={not_on_every_pc=true,no_answer=true,asks_full=true,conversation_busy=true,person_not_everywhere=true}
 local function vain_sound()
  local play=p.env and p.env.PlaySound
  return play and pcall(play,'ui_target_set_fail')
 end
 function S.asked_in_vain(what,why)
  local ok=vain_sound()
  log('UI_ASKED_IN_VAIN tick='..tostring(S.tick)..' what='..what..' why='..why..' sound='..tostring(ok and true or false))
  if why=='conversation_busy' then K.ask_again() end
  -- its own talk still running here (a double click) is not worth a word, as at the apply
  if why=='conversation_busy' and S.conversation_now()~=p.own_slot then slot_notice(K.CONVERSATION_OTHER) end
 end
 -- A conversation's owner slot (presentation/ui/replay/conversation_owner.h, p.conv_slots): any slot may start one; a choice, a proceed,
 -- a return or a cancel is its owner's alone. Without it: slot 1 only, as before.
 local function conversation_refused(name)
  if not p.conv_slots then return p.own_slot~=1 end
  return name~='StartConversationFromMenu' and gate.conversation_owner_may(p.own_slot)~=1
 end
 -- The conversation of now, read without counting a refusal: its owner slot (0 nobody; nil not known), the manager idle.
 local function conversation_now()
  local ok,text=pcall(function() return gate.conversation_owner_status() end)
  text=ok and type(text)=='string' and text or ''
  return tonumber(text:match(' owner=(%d+)')),text:find(' manager=1.0 ',1,true)~=nil
 end
 S.conversation_now=conversation_now
 -- A conversation call that a menu's close makes as a routine (K.CONVERSATION_ROUTINE), on a client whose player has no
 -- conversation for it to act on: nothing, and nothing said (6 Dec: every Comm of player 2's showed "another player is in
 -- a conversation" and then worked). helper.lua calls UnsuspendConversation before the result of every closing menu. And
 -- it takes a menu opened while anybody talks for a conversation's (IsConversationActive is the world's), so closing
 -- that menu ends with CancelConversation or ReturnFromMenu; those two are still refused aloud for a running
 -- conversation that nobody owns (a script's), where the player may have meant it. Never run here: the manager is
 -- simulation. A player's own conversation: captured and replayed as before.
 local function conversation_routine(name)
  if not p.conv_slots or not K.CONVERSATION_ROUTINE[name] then return false end
  local owner,idle=conversation_now()
  if not owner or owner==p.own_slot or (owner==0 and p.own_slot==1) then return false end
  return name=='UnsuspendConversation' or owner~=0 or idle
 end
 -- The apply of a start that found the conversation taken: the player who asked hears X4's sound of a click that cannot be, on
 -- their PC alone, as after a click asked in vain (S.asked_in_vain); the words go to the log (no line on the screen: owner, 19 Dec).
 -- MEASURED 30 Dec (md-0297e16-oberth-twob2): player 2's call during a story talk of player 1's did nothing at all, seen or heard.
 -- A second start of the owner's own (a double click) is not worth a sound.
 local function conversation_busy(slot)
  local owner=conversation_now()
  if slot==p.own_slot then K.ask_again() end
  if slot==p.own_slot and owner and owner~=slot then
   log('UI_TALK_REFUSED tick='..tostring(S.tick)..' slot='..slot..' owner='..owner..' sound='..tostring(vain_sound() and true or false))
   slot_notice(owner~=0 and K.CONVERSATION_OTHER or K.CONVERSATION_RUNNING)
  end
  return false,'busy'
 end
 if conversation then
  for id,name in ipairs(K.CONVERSATION) do
   assert(stock[name],'ui replay refused: conversation family without the Lua global '..name)
   env[name]=function(...)
    if S.replaying or gate.ui_replay_local()~=1 then return stock[name](...) end
    if conversation_routine(name) then S.conv_routine=(S.conv_routine or 0)+1;return end
    if conversation_refused(name) then return slot_refuse(name) end
    ctx.named,ctx.first=nil,nil
    local hex,why=K.encode_call({...},select('#',...),ctx)
    if not hex then return refuse(name,why) end
    -- With dynamic sector loading a talk is asked first and names its person: not every PC may have them (talks_verify).
    local named=ctx.named
    if name=='StartConversationFromMenu' then named=ctx.first end
    if gate.ui_missions_push(K.OP_CONVERSATION,byte_hex(id)..hex,named)==1 then
     S.captured=S.captured+1
     log('UI_MISSIONS_CAPTURED tick='..tostring(S.tick)..' what='..name..' via=lua')
    else log('UI_REPLAY_REFUSED what='..name..' why=native') end
   end
  end
  -- The hire scope (K.HIRE_SCOPES): the fee joins the conversation's events; slots 2+ refused as a whole.
  if stock.TransferPlayerMoneyTo==nil then stock.TransferPlayerMoneyTo=env.TransferPlayerMoneyTo end
  S.hires=0
  function S.hire_scope(name,fn,...)
   if S.replaying or S.hire or gate.ui_replay_local()~=1 then return fn(...) end
   if conversation_refused(name) then return slot_refuse(name) end
   S.hire=name;S.hires=S.hires+1
   local saved=env.TransferPlayerMoneyTo
   env.TransferPlayerMoneyTo=function(...)
    if S.replaying or gate.ui_replay_local()~=1 then return saved(...) end
    local hex,why=K.encode_call({...},select('#',...),ctx)
    if not hex then return refuse('TransferPlayerMoneyTo',why) end
    if gate.ui_missions_push(K.OP_CONVERSATION,byte_hex(K.HIRE_MONEY)..hex)==1 then
     S.captured=S.captured+1
     log('UI_MISSIONS_CAPTURED tick='..tostring(S.tick)..' what=TransferPlayerMoneyTo via=hire')
    else log('UI_REPLAY_REFUSED what=TransferPlayerMoneyTo why=native') end
   end
   local results={n=0}
   local function keep(ok,...) results={n=select('#',...)+1,ok,...} end
   keep(K.held_call(env,fn,...))
   env.TransferPlayerMoneyTo=saved;S.hire=nil
   if not results[1] then error(results[2],0) end
   return unpack(results,2,results.n)
  end
  -- The stock menus' hire buttons, wrapped once per menu table (the handlers look them up when they run).
  function S.wrap_hire_menus()
   for _,menu in ipairs(p.menus and p.menus() or {}) do
    -- Comm in flight (K.COMM_ACTION): the interact menu opened on a target lists "Comm" as one of the slot's player actions,
    -- and its button runs the engine's comm action (PerformCompSlotPlayerAction, X4's own player's; the guard refuses it
    -- for every slot, the user's 0.24 report "the comms menu on other ships appears broken"). The menu's own Comm
    -- button (buttonComm: the map's way, Helper.closeMenuForNewConversation 'default' with the control entity and the
    -- ship) starts the same conversation through StartConversationFromMenu, which this family captures for any slot.
    if type(menu)=='table' and menu.name=='InteractMenu' and type(menu.buttonPerformPlayerAction)=='function' and
       type(menu.buttonComm)=='function' and not menu.x4lan_comm_perform then
     local orig=menu.buttonPerformPlayerAction
     menu.x4lan_comm_perform=orig
     menu.buttonPerformPlayerAction=function(id,actiontype,...)
      if actiontype==K.COMM_ACTION and not S.replaying and gate.ui_replay_local()==1 then
       -- On-foot NPC entities (e.g. Trader's Corner item traders) have no control entity, so menu.buttonComm()
       -- does nothing; start the 'default' conversation directly with the NPC entity instead.
       local comp=menu.component or (type(menu.componentSlot)=='table' and menu.componentSlot.component)
       local is_npc=false
       if comp and comp~=0 and env.C and type(env.C.IsComponentClass)=='function' then
        local okc,res=pcall(env.C.IsComponentClass,comp,'entity')
        is_npc=okc and res==true
       end
       if is_npc then
        local okd,text=pcall(decimal,comp)
        local actor=okd and text and env.ConvertStringToLuaID(text) or comp
        log('UI_MISSIONS_COMM tick='..tostring(S.tick)..' via=npc_entity actor='..tostring(okd and text or '?'))
        if env.Helper and type(env.Helper.closeMenuForNewConversation)=='function' then
         return env.Helper.closeMenuForNewConversation(menu,'default',actor)
        end
        if type(env.StartConversationFromMenu)=='function' then
         return env.StartConversationFromMenu('default',actor)
        end
       end
       log('UI_MISSIONS_COMM tick='..tostring(S.tick)..' via=buttonComm')
       return menu.buttonComm()
      end
      return orig(id,actiontype,...)
     end
     log('UI_MISSIONS_COMM_SCOPE menu=InteractMenu function=buttonPerformPlayerAction')
    end
    local names=type(menu)=='table' and K.HIRE_SCOPES[menu.name]
    for _,fname in ipairs(names or {}) do
     local orig=menu[fname]
     if type(orig)=='function' and not menu['x4lan_hire_'..fname] then
      menu['x4lan_hire_'..fname]=orig
      local scope=menu.name..'.'..fname
      menu[fname]=function(...)
       if K.hire_signal(menu) then
        log('UI_MISSIONS_HIRE_SIGNAL tick='..tostring(S.tick)..' menu='..scope)
        return orig(...)
       end
       return S.hire_scope(scope,orig,...)
      end
      log('UI_MISSIONS_HIRE_SCOPE menu='..menu.name..' function='..fname)
     end
    end
   end
  end
 end
 S.companies=K.companies(p)
 -- The trade family (X4LAN_UI_TRADE below): its wrappers go on top of the ones above (SignalObject: the docked trade's only).
 if math.floor(mask/K.FAMILY.trade)%2==1 then S.trade=X4LAN_UI_TRADE.attach(S,p,refuse) end
 -- The faction family (X4LAN_UI_FACTION below): captured natively in the guard's hook; its op and receipt join S.ops/S.extras.
 if math.floor(mask/K.FAMILY.faction)%2==1 then S.faction=X4LAN_UI_FACTION.attach(S,p) end
 -- All clients remember the slot that last sent this ship an order or a clear. Its calls are
 -- presented on that client only. Simulation ownership is unchanged.
 function S.order_owner(slot,id,op,tick)
  if not gate.mpp_cmd_note then return end
  local ok,text=true,id
  if not (type(id)=='string' and id:match('^%d+$')) then ok,text=pcall(decimal,id) end
  if not ok or type(text)~='string' then return end
  local okn,noted=pcall(gate.mpp_cmd_note,text,slot)
  log('UI_ORDER_OWNER tick='..tostring(tick)..' slot='..tostring(slot)..' ship='..text..' op='..tostring(op)..
   ' noted='..tostring(okn and noted or 'error'))
 end
 -- One due event; ok, what happened. A reference that is gone is the same on every client, a refusal too.
 local function run_one(slot,op,hex,tick)
  if S.ops[op] then return S.ops[op](slot,hex,tick) end   -- another core's op (native_gate_ui_build_core.lua: 0x50)
  if S.trade and (op==X4LAN_UI_TRADE.OP_LUA or op==X4LAN_UI_TRADE.OP_FFI) then return S.trade.run(slot,op,hex,tick) end
  if op==K.OP_LUA_CALL then
   local whole,part=K.join_call(S.parts,slot,hex)
   if not whole then return part=='part',part end   -- a part: nothing runs yet; too many parts: refused, on every client
   local args,n=K.decode_call(whole,ctx)
   if not args then
    if n=='mismatch' then gate.ui_replay_fail('ui_ref_mismatch') elseif n~='gone' then gate.ui_replay_fail('ui_lua_decode') end
    return false,n
   end
   local no=order_refused(args[1],slot)
   if no then return false,no end
   local ok,result=pcall(stock.CreateOrder,unpack(args,1,n))
   if ok then S.order_owner(slot,args[1],op,tick) end
   return ok,ok and 'order='..tostring(args[2]) or tostring(result)
  end
  if op==K.OP_ORDERS_CLEAR or op==K.OP_ORDERS_CLEAR2 then
   local runtime,why=gate.ui_replay_resolve(hex:sub(1,K.REF_HEX))
   if not runtime then return false,why end
   local no=order_refused(runtime,slot)
   if no then return false,no end
   local id=env.ConvertStringTo64Bit(runtime)
   S.order_owner(slot,runtime,op,tick)
   if op==K.OP_ORDERS_CLEAR then return pcall(C.RemoveAllOrders,id),'clear' end
   local flags=tonumber(hex:sub(K.REF_HEX+1,K.REF_HEX+2),16)
   return pcall(C.RemoveAllOrders2,id,flags%2==1,flags>=2),'clear2'
  end
  -- The queue editor's FFI calls run natively (index mapping, X4's answer); its Lua parameters here, mapped the same way.
  if op==K.OP_QUEUE then
   local ok,what=gate.ui_replay_queue_run(slot,hex)
   return ok==1,what
  end
  if op==K.OP_LUA_GLOBAL then
   local name=K.GLOBALS[tonumber(hex:sub(1,2),16) or 0]
   if (slot~=1 and not p.mpp) or not name or not stock[name] then gate.ui_replay_fail('ui_lua_op');return false,'op' end
   local args,n=K.decode_call(hex:sub(3),ctx)
   if not args then
    if n=='mismatch' then gate.ui_replay_fail('ui_ref_mismatch') elseif n~='gone' then gate.ui_replay_fail('ui_lua_decode') end
    return false,n
   end
   local own_word=K.said_by_1(slot,name,args,n)
   if own_word then args[4],n=nil,3 end
   if name=='AddUITriggeredEvent' and args[1]==K.MOD_SCREEN then   -- the options of mods: ours alone
    if not S.mod_options then return false,'mod_options_off' end
    return S.mod_options.run(slot,args,n,tick)
   end
   -- Missions per player (players/missions/mission_owners.h): slot k's call runs in slot k's scope on every client, and its accept
   -- (SignalObject(actor, 'accept', offer), the stock menus' form) claims the offer's cue tree for slot k first.
   local claimed=''
   if p.mpp and name=='SignalObject' and args[2]=='accept' and args[3]~=nil then   -- slot 1's too: its menus' lists
    local okd,text=pcall(decimal,args[3])
    -- Personal missions: an offer another player owns (its slot's generation made it, or that player took it) is not this
    -- slot's to take. Its menus never list it (S.own_offer), so only a stale or scripted accept names it; that accept is
    -- refused before any scope or call, on every client (the owner table is the same everywhere). Live r1b (4 Dec): slot 3's
    -- test accept took slot 2's Mine Disposal offer at the same tick as slot 2's own accept, and the later claim won.
    local owner=okd and gate.mpp_owner and tonumber(gate.mpp_owner(text)) or 0
    if owner~=0 and owner~=slot then
     S.offers_refused=(S.offers_refused or 0)+1
     return false,'offer_of_slot_'..owner..' SignalObject('..tostring(args[1])..',accept)'
    end
    claimed=' claim='..tostring(okd and gate.mpp_claim(slot,text)==1)
   end
   -- A transfer between players (native_gate_transfer.lua): the giver is the slot that sent it and both companies come from
   -- the session plan, stamped here; a refusal runs nothing, the same on every client.
   if name=='AddUITriggeredEvent' and args[1]==K.TRANSFER_SCREEN then
    local stamped,why
    if X4LAN_TRANSFER then stamped,why=X4LAN_TRANSFER.stamp(slot,args[3],X4LAN_TRANSFER.present) else why='off' end
    if not stamped then return false,'transfer_'..tostring(why) end
    args[3]=stamped
   end
   if S.mod_answers then for i=3,n do args[i]=S.mod_answers.with_real(args[i]) end end   -- a list made a moment ago, by X4's number
   if slot~=1 and gate.mpp_scope(slot)~=1 then gate.ui_replay_fail('mpp_scope');return false,'mpp_scope' end
   -- A signal of ours that acts as its slot's player (K.SLOT_SIGNALS): the generation open as well, so the cue instance
   -- it makes is slot k's and its frames run in slot k's scope (as ConversationStartSlot's signal below).
   local made=slot~=1 and name=='SignalObject' and K.SLOT_SIGNALS[args[2]] and gate.mpp_generate and gate.mpp_generate(slot)==1
   -- An offer's signal that came without its person (K.offer_signal): this PC's own offer says who it is here.
   local person=true
   if args[1]==nil and K.offer_signal(name,args) then
    local okd,details=pcall(function() return {env.GetMissionOfferDetails(args[3])} end)
    args[1]=okd and details[22] or nil
    person=args[1]~=nil
   end
   local said=args[2]
   own_word=own_word and type(said)=='string' and said~='' and gate.mpp_mod_word and gate.mpp_mod_word()==1
   if own_word then args[2]=said..K.OWN_MARK end
   local ok,result=false,'no_person'
   if person then ok,result=pcall(stock[name],unpack(args,1,n)) end
   if made then gate.mpp_generate(0) end
   if slot~=1 and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
   return ok,ok and name..'('..tostring(args[1])..','..tostring(said)..')'..claimed..(made and ' generated' or '')..(own_word and ' own' or '') or tostring(result)
  end
  -- Missions (op 0x48): the export, natively, with its cue resolved there first (gone: nothing, the same everywhere).
  if op==K.OP_MISSION then
   local question=(tonumber(hex:sub(1,2),16) or 0)>=K.MISSION_ASK   -- who has a mission, and the answers: any slot's, they call nothing
   if slot~=1 and not p.mpp and not question then gate.ui_replay_fail('ui_lua_op');return false,'op' end   -- slot k's: in its scope, natively
   -- The accept of an offer signals the offer's person (K.offer_signal): a PC that has the offer without them says no.
   local person
   if question and tonumber(hex:sub(1,2),16)==K.MISSION_ASK_OFFER then
    local okd,details=pcall(function() return {env.GetMissionOfferDetails(ctx.resolve_cue(hex:sub(5,4+K.REF_HEX),'luaid'))} end)
    person=okd and details[22]~=nil
   end
   local ok,what=gate.ui_missions_run(slot,hex,person and 1 or 0)
   return ok==1,what
  end
  -- Conversations (op 0x49): the stock global with the captured arguments; a conversation start through MD (below).
  if op==K.OP_CONVERSATION then
   local number=tonumber(hex:sub(1,2),16) or 0
   if number==K.ANSWER then
    if (slot~=1 and not p.conv_slots) or not gate.md_media_answer then gate.ui_replay_fail('ui_lua_op');return false,'op' end
    local args=K.decode_call(hex:sub(3),ctx)
    if not args or type(args[1])~='number' then gate.ui_replay_fail('ui_lua_decode');return false,'decode' end
    -- an answer's hold is short (presentation/ui/replay/conversation_owner.h 'answer'): many questions start no conversation
    if p.conv_slots and gate.conversation_owner_take(slot,1)~=1 then return conversation_busy(slot) end
    -- slot k's answer is raised inside slot k's scope (presentation/ui/menus/md_media.h mdv_answer_as): X4 posts it on the universe's
    -- player, and a cue of slot k's listens on P_k (live H1, 11 Dec: player 2's Hyperion answer reached player 1's object)
    local actor=p.mpp and gate.md_media_actor and gate.md_media_actor(args[1]) or ''   -- before: the answer may end the call
    local r=gate.md_media_answer(args[1],slot)
    local raised=r==1
    local took=raised and actor~='' and S.answer_offer and S.answer_offer(slot,actor) or ''
    return raised,raised and 'answer('..args[1]..')'..took or (r==-1 and 'mpp_scope' or 'gone')   -- gone: the question was over, the same on every client
   end
   -- The offer's interaction: md.Conversations accepts the offer of a raised 'missionoffer interaction' (accept_offer), and the
   -- offer's script opens its conversation with the briefing. The offer is claimed for the clicking slot first (as the board's
   -- accept claims it), the conversation taken for it, and the interaction raised in its scope, so all of it is that player's;
   -- an offer another player owns is refused, an offer gone is nothing: the same on every client (the owner table is).
   if number==K.OFFER then
    if (slot~=1 and not p.conv_slots) or not (gate.ui_missions_cue_resolve and env.CreateInteractionDescriptor2 and
       env.RaisePlayerInteractionEvent and env.ConvertStringToLuaID) then gate.ui_replay_fail('ui_lua_op');return false,'op' end
    local offer,gone=gate.ui_missions_cue_resolve(hex:sub(3,2+K.REF_HEX))   -- 'mismatch' stops there
    if not offer then return false,'offer_'..tostring(gone) end
    local owner=p.mpp and gate.mpp_owner and tonumber(gate.mpp_owner(offer)) or 0
    if owner~=0 and owner~=slot then
     S.offers_refused=(S.offers_refused or 0)+1
     return false,'offer_of_slot_'..owner..' missionoffer('..offer..')'
    end
    if p.conv_slots and gate.conversation_owner_take(slot)~=1 then return conversation_busy(slot) end
    local claimed=p.mpp and gate.mpp_claim and ' claim='..tostring(gate.mpp_claim(slot,offer)==1) or ''
    if slot~=1 and gate.mpp_scope(slot)~=1 then gate.ui_replay_fail('mpp_scope');return false,'mpp_scope' end
    local ok,why=pcall(function()
     env.RaisePlayerInteractionEvent(env.CreateInteractionDescriptor2('missionoffer interaction',env.ConvertStringToLuaID(offer)))
    end)
    if slot~=1 and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
    if ok then S.offer_talks=(S.offer_talks or 0)+1 end
    return ok,ok and 'missionoffer('..offer..')'..claimed or tostring(why)
   end
   if number==K.SKIPLINE then
    if not p.conv_slots or not gate.conversation_skipline then gate.ui_replay_fail('ui_lua_op');return false,'op' end
    if gate.conversation_owner_may(slot)~=1 then return false,'not_owner' end
    if slot~=1 and gate.mpp_scope(slot)~=1 then gate.ui_replay_fail('mpp_scope');return false,'mpp_scope' end   -- the owner's skip in its scope
    local r=gate.conversation_skipline()
    if slot~=1 and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
    return r==1,r==1 and 'skipline' or 'gone'   -- gone: no conversation any more, the same on every client
   end
   local name=K.CONVERSATION[number] or (number==K.HIRE_MONEY and 'TransferPlayerMoneyTo' or nil)   -- the hire scope's fee
   if (slot~=1 and not p.conv_slots) or not name or not stock[name] then gate.ui_replay_fail('ui_lua_op');return false,'op' end
   local args,n=K.decode_call(hex:sub(3),ctx)
   if not args then
    -- a talk with a person this PC does not have (dynamic sector loading): it runs elsewhere, the click is applied. The
    -- answers told every PC so (1): then another object under that ID here is no mismatch either.
    local away=n~='truncated' and p.conv_slots and name=='StartConversationFromMenu' and gate.conversation_owner_take(slot,2)==1
    if n=='mismatch' and not away then gate.ui_replay_fail('ui_ref_mismatch')
    elseif n~='gone' and not away then gate.ui_replay_fail('ui_lua_decode') end
    return false,away and 'gone' or n
   end
   -- X4 starts a menu conversation only as the result of a closing menu (Helper.closeMenuForNewConversation): a bare call
   -- from the replay's frame was ignored (m1d, m1e). So every client raises X4LAN_UiConversation/Start here and our MD
   -- (native_gate_ui_replay.xml ConversationStart) starts the same conversation at the same tick: start_conversation with the
   -- captured actor, name and parameter (the names MD knows; another is refused there, the same on every client).
   -- The owner (p.conv_slots): a start takes the conversation for its slot when the manager is idle and free, the same on
   -- every client; everything else is the owner's alone.
   if p.conv_slots then
    if name=='StartConversationFromMenu' then
     if gate.conversation_owner_take(slot)~=1 then return conversation_busy(slot) end
    elseif gate.conversation_owner_may(slot)~=1 then return false,'not_owner' end
   end
   if name=='StartConversationFromMenu' and stock.AddUITriggeredEvent then
    -- MD takes a component from a Lua ID only: a 64-bit actor (the captured call's own form) is converted here (m1f).
    local actor,form=args[2],type(args[2])
    if form=='cdata' or form=='number' then
     local okd,text=pcall(decimal,actor)
     actor=okd and env.ConvertStringToLuaID(text) or actor
    end
    local okt,text=pcall(decimal,actor)
    -- The person answers for this player: its lines sound on this player's client only (presentation/ui/speech_local.h
    -- spl_conv_note; the game of 7 Dec: player 2's comm was answered on player 1's client).
    if okt and gate.speech_conv_note then gate.speech_conv_note(text,slot) end
    -- Slot k's start: the galaxy is signalled inside slot k's scope with the generation open, so our MD cue
    -- ConversationStartSlot runs start_conversation as slot k's and its instance is slot k's (the same four
    -- names ConversationStart allows: default, gTrade_offerselect, gMain_propertyResult, X4LAN_Talk; any
    -- other name is refused, the same on every client).
    if slot~=1 then
     local galaxy=p.galaxy or (p.offers and p.offers.galaxy)
     local conv=args[1]
     local allowed=conv=='default' or conv=='gTrade_offerselect' or conv=='gMain_propertyResult' or conv=='X4LAN_Talk'
     local param,pform=args[3],type(args[3])
     if conv=='default' then
      -- a parameter: the component Comm names (the ship whose pilot answers, buttonComm's convparam), as a Lua ID;
      -- treat empty/boolean/zero sentinel params from stock UI wrappers as nil (matching Slot 1) instead of refusing.
      if pform=='cdata' or pform=='number' then
       if param==0 then
        param=nil; pform='nil'
       else
        local okp,ptext=pcall(decimal,param)
        param=okp and env.ConvertStringToLuaID(ptext) or nil
       end
      elseif param=='' or param==false then
       param=nil; pform='nil'
      elseif pform~='nil' and pform~='userdata' then param=nil end   -- userdata: already a Lua ID
     elseif conv=='gTrade_offerselect' or conv=='gMain_propertyResult' then
      -- menu conversations may carry an arbitrary convparam (nil, string, number, table, or component ID);
      -- convert raw 64-bit cdata component IDs to a Lua ID for MD, keeping other types intact
      if pform=='cdata' then
       local okp,ptext=pcall(decimal,param)
       param=okp and env.ConvertStringToLuaID(ptext) or nil
      end
     end
     if not galaxy or not allowed or (pform~='nil' and (conv=='X4LAN_Talk' or param==nil)) then
      return false,'slot_conversation:'..tostring(conv)
     end
     if gate.mpp_scope(slot)~=1 then gate.ui_replay_fail('mpp_scope');return false,'mpp_scope' end
     gate.mpp_generate(slot)
     local ok,result=pcall(stock.SignalObject,galaxy(),'x4lan_conversation:'..conv,actor,param)
     gate.mpp_generate(0)
     if gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
     return ok,ok and 'md:'..name..'('..tostring(conv)..','..form..':'..(okt and text or '?')..') slot='..slot or tostring(result)
    end
    local ok,result=pcall(stock.AddUITriggeredEvent,'X4LAN_UiConversation','Start',{conversation=args[1],actor=actor,convparam=args[3]})
    return ok,ok and 'md:'..name..'('..tostring(args[1])..','..form..':'..(okt and text or '?')..')' or tostring(result)
   end
   if slot~=1 and gate.mpp_scope(slot)~=1 then gate.ui_replay_fail('mpp_scope');return false,'mpp_scope' end   -- the owner's call in its scope
   local ok,result=pcall(stock[name],unpack(args,1,n))
   if slot~=1 and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
   return ok,ok and name..'('..tostring(args[1])..')' or tostring(result)
  end
  if op==K.OP_QUEUE_PARAM or op==K.OP_QUEUE_LIST then
   local args,n=K.decode_call(hex,ctx)
   if not args then
    if n=='mismatch' then gate.ui_replay_fail('ui_ref_mismatch') elseif n~='gone' then gate.ui_replay_fail('ui_lua_decode') end
    return false,n
   end
   -- the behaviour page's copy of a ship's running behaviour takes its parameters: K.OP_QUEUE_LIST with the ship alone
   if op==K.OP_QUEUE_LIST and n==2 and type(args[1])=='number' then
    local no=order_refused(args[2],slot)
    if no then return false,no end
    local ok,result=pcall(stock.CopyDefaultOrderParamsForPlanning,args[2])
    return ok,ok and 'CopyDefaultOrderParamsForPlanning' or tostring(result)
   end
   if type(args[1])~='number' or n<4 then gate.ui_replay_fail('ui_lua_decode');return false,'decode' end
   local call={}
   for i=2,n do call[i-1]=args[i] end
   local no=order_refused(call[1],slot)
   if no then return false,no end
   -- The order a parameter belongs to is an index of the queue (mapped to where X4 put that create) or one of X4's
   -- words for the orders outside the queue ('default', 'planneddefault': the behaviour page's order). A word stays
   -- as it is: mapped like an index it became 0, the parameter went nowhere and the planned behaviour's confirm
   -- failed for want of it (17 Nov, action_tests.py orders: Patrol as the default order).
   if type(call[2])=='number' then call[2]=gate.ui_replay_queue_index(slot,decimal(call[1]),call[2],args[1]) end
   local name=op==K.OP_QUEUE_PARAM and 'SetOrderParam' or 'RemoveOrderListParam'
   local ok,result=pcall(stock[name],unpack(call,1,n-1))
   return ok,ok and name..'@'..tostring(call[2]) or tostring(result)
  end
  gate.ui_replay_fail('ui_lua_op')
  return false,'op'
 end
 -- A mod's long event, whole again (native_gate_mod_options_core.lua M.run): the call its pieces carried, with the wider limits.
 function S.run_long(slot,hex,tick)
  if not K.GLOBALS[tonumber(hex:sub(1,2),16) or 0] then return false,'mod_long' end
  ctx.wide=true
  local fine,ok,what=pcall(run_one,slot,K.OP_LUA_GLOBAL,hex,tick)
  ctx.wide=nil
  if fine then return ok,what end
  return false,tostring(ok)
 end
 -- An order is given as its player's faction (factions mode, slots 2..N): X4 takes an order for a ship of its player
 -- faction only, and at the apply that is player 1's on every client. Run fa3 (19 Nov): player 2 made its freighter its
 -- station's trader in the stock menu, every call replayed on both clients, CreateOrder3 answered 0 and nothing was
 -- assigned. The order, queue and clear ops of a slot run inside that slot's faction scope (the trade family's:
 -- g_PlayerFaction is the slot's faction for the length of the call); in coop and for slot 1 there is none to open.
 -- X4's own test then also keeps a player from ordering another player's ships about, where X4 has one: not where it
 -- clears a queue or ends a loop, so order_refused asks for the company in every one of them.
 local ORDER_OPS={[K.OP_LUA_CALL]=true,[K.OP_ORDERS_CLEAR]=true,[K.OP_ORDERS_CLEAR2]=true,[K.OP_QUEUE]=true,[K.OP_QUEUE_PARAM]=true,[K.OP_QUEUE_LIST]=true}
 -- A dead player (2..N, from the death to the respawn) begins no talk and takes no offer: that needs the person, who is
 -- in no room. The click runs on no PC; the answer is the same on every one. Their company goes on: orders, trades,
 -- crew, buildings. A mission's own clicks ask the same natively (ui_missions 'refused_dead').
 local function needs_life(op,hex)
  local number=tonumber(hex:sub(1,2),16) or 0
  if op==K.OP_CONVERSATION then
   if number==K.OFFER then return 'missionoffer' end
   return K.CONVERSATION[number]=='StartConversationFromMenu' and K.CONVERSATION[number] or nil
  end
  if op~=K.OP_LUA_GLOBAL or K.GLOBALS[number]~='SignalObject' then return nil end
  local args=K.decode_call(hex:sub(3),ctx)
  return args and args[2]=='accept' and 'SignalObject accept' or nil
 end
 local function run(slot,op,hex,tick)
  if slot~=1 and gate.pilot_slot_dead and gate.pilot_slot_dead(slot)==1 then
   local fine,what=pcall(needs_life,op,hex)   -- one that raises raises below again, as every player's does
   if fine and what then return false,what..':dead' end
  end
  -- a record that raises is a refused one (ok=false), and an opened scope is closed in every case
  local function guarded() local fine,ok,what=pcall(run_one,slot,op,hex,tick);if fine then return ok,what end;return false,'error' end
  if op==K.OP_CONVERSATION and S.talk_said then
   -- a click of the talk's own player: a save that waits for the talk goes on waiting (the probe's X4LAN_TALK.said). Asked of
   -- the owner, which is the same on every client; whether the call was taken may not be (a person one client does not have).
   local ok,what=guarded()
   local owner=S.conversation_now()
   if owner==slot or (owner==0 and slot==1) then S.talk_said(tick) end
   return ok,what
  end
  if not ORDER_OPS[op] or not gate.ui_trade_scope then return guarded() end
  local opened=gate.ui_trade_scope(slot)
  local ok,what=guarded()
  if opened==1 then
   if gate.ui_trade_scope_end()~=1 then return false,'scope' end
   what=tostring(what)..' scope'
  end
  return ok,what
 end
 -- Generic mission offers per slot (players/missions/mission_owners.h 'offers'; MD native_gate_ui_replay.xml SlotOffers): every
 -- client, at the same ticks (stateless: a joiner computes the same ticks), signals the galaxy inside slot k's scope with the
 -- generation open, so X4's own selection runs for slot k's sector and player and what it makes is slot k's.
 -- p.offers={first=tick,every=ticks,stagger=ticks,galaxy=function -> Lua ID}.
 -- 1 when slot k's offers are due at this tick (stateless).
 function S.slot_offers_due(tick,k)
  local o=p.offers
  if not (p.mpp and o and gate.mpp_generate) or k<2 or k>p.slots then return false end
  local at=o.first+(k-2)*o.stagger
  return tick>=at and (tick-at)%o.every==0
 end
 function S.slot_offers(tick)
  local o=p.offers
  if not (p.mpp and o and gate.mpp_generate) or tick<o.first then return end
  for k=2,p.slots do
   if S.slot_offers_due(tick,k) then
    local done,before='no_scope',gate.ui_missions_state and gate.ui_missions_state() or '-'
    if gate.mpp_scope(k)==1 then
     S.replaying=true;gate.ui_replay_bypass(1)
     local ok,why=pcall(function()
      assert(gate.mpp_generate(k)==1,'generate refused')
      stock.SignalObject(o.galaxy(),'x4lan_slot_offers',k)
     end)
     gate.mpp_generate(0)
     gate.ui_replay_bypass(0);S.replaying=false
     if gate.mpp_unscope(k)~=1 then gate.ui_replay_fail('mpp_leave') end
     done=ok and 'signalled' or 'error:'..tostring(why)
    end
    log('MPP_OFFERS tick='..tick..' slot='..k..' '..done..' before=['..tostring(before)..'] after=['..
     tostring(gate.ui_missions_state and gate.ui_missions_state() or '-')..'] '..tostring(gate.mpp_status()))
   end
  end
 end
 -- A test fixture's signal on the galaxy as slot k's own (tools/dev/mission_sweep.py gm_force): every client at the same
 -- tick, the probe's own call (no capture), inside slot k's scope with the generation open as S.slot_offers does, so what
 -- the MD makes of it belongs to slot k and `player` there is slot k's player. Slot 1 (X4's own player) needs no scope.
 -- Returns 'signalled' or why not.
 function S.slot_signal(k,name,value,extra)
  local galaxy=p.galaxy or (p.offers and p.offers.galaxy)
  if not galaxy then return 'no_galaxy' end
  local scoped=k~=1
  if scoped and not (p.mpp and gate.mpp_generate) then return 'no_missions_per_player' end
  if scoped and gate.mpp_scope(k)~=1 then return 'no_scope' end
  S.replaying=true;gate.ui_replay_bypass(1)
  local ok,why=pcall(function()
   if scoped then assert(gate.mpp_generate(k)==1,'generate refused') end
   stock.SignalObject(galaxy(),name,value,extra)
  end)
  if scoped then gate.mpp_generate(0) end
  gate.ui_replay_bypass(0);S.replaying=false
  if scoped and gate.mpp_unscope(k)~=1 then gate.ui_replay_fail('mpp_leave') end
  return ok and 'signalled' or 'error:'..tostring(why)
 end
 -- Whose the world's one conversation is now, for the calls the others get meanwhile (md.X4LAN_Talk Of): told in the owner's
 -- scope at every change of the owner (0: nobody's), on every client at the same step.
 function S.talk_of(owner) return S.slot_signal(owner>1 and owner or 1,'x4lan_talk_of',owner) end
 -- Players see each other on foot (native_gate_foot_avatars, on by default; MD native_gate_ui_replay.xml Avatar): every
 -- client, at the same ticks, signals the galaxy once per slot: slot 1 in the probe's own frame, slot k inside slot k's
 -- scope with the generation open, so the cue instance the signal makes is slot k's and all its later frames see slot
 -- k's player. That instance keeps a stand-in figure where its player walks. p.avatars={first=tick,stagger=ticks,
 -- galaxy=function -> Lua ID}. Stateless: the instance is in the world a joiner loads.
 function S.slot_avatars(tick)
  local a=p.avatars
  if not (a and a.galaxy) or tick<a.first then return end
  for k=1,p.slots do
   if tick==a.first+(k-1)*a.stagger then
    local done='no_scope'
    if k==1 then
     S.replaying=true;gate.ui_replay_bypass(1)
     local ok,why=pcall(function() stock.SignalObject(a.galaxy(),'x4lan_avatar',1) end)
     gate.ui_replay_bypass(0);S.replaying=false
     done=ok and 'signalled' or 'error:'..tostring(why)
    elseif not (p.mpp and gate.mpp_generate) then done='no_missions_per_player'
    elseif gate.mpp_scope(k)==1 then
     S.replaying=true;gate.ui_replay_bypass(1)
     local ok,why=pcall(function()
      assert(gate.mpp_generate(k)==1,'generate refused')
      stock.SignalObject(a.galaxy(),'x4lan_avatar',k)
     end)
     gate.mpp_generate(0)
     gate.ui_replay_bypass(0);S.replaying=false
     if gate.mpp_unscope(k)~=1 then gate.ui_replay_fail('mpp_leave') end
     done=ok and 'signalled' or 'error:'..tostring(why)
    end
    log('FOOT_AVATAR tick='..tick..' slot='..k..' '..done)
   end
  end
  -- On foot or not, per slot: the gate's answer, told to the figures' cues at its changes (the same tick everywhere).
  if gate.pilot_foot_walking and tick>a.first+p.slots*a.stagger then
   -- Riding a lift (native_gate_foot_avatar_lift, on by default): told once to every slot's figure cue, the same tick on
   -- every client (MD Avatar's AvatarLift); with it a figure stands on the moving platform with its player.
   -- At its one tick (native_gate_join_avatar_tell, a session default): a hot joiner or a rejoin's reloaded X4 starts after
   -- it, and the session's tell is in the world it loaded; a second tell there makes more cue instances (AvatarLift,
   -- AvatarFollow, AvatarRoom per slot), shared runtime IDs the session never made (the joiner's next ID ahead at T+1,
   -- the digest's runtime IDs part apart at T+2: every late join). a.tell_any (the switch false): the first tick after
   -- it in this process, as before.
   if not a.lift_told and (a.tell_any or tick==a.first+p.slots*a.stagger+1) then
    a.lift_told=true
    for k=1,p.slots do
     S.replaying=true;gate.ui_replay_bypass(1)
     local ride=a.lift and (a.landing and 2 or 1) or 0
     local ok,why=pcall(function() stock.SignalObject(a.galaxy(),'x4lan_avatar_lift',k*10+ride) end)
     gate.ui_replay_bypass(0);S.replaying=false
     log('FOOT_AVATAR_LIFT tick='..tick..' slot='..k..' lift='..tostring(a.lift==true)..' '..(ok and 'signalled' or 'error:'..tostring(why)))
    end
    -- How a figure follows its player (native_gate_foot_avatar_follow, on by default): its walk's aim a.follow steps ahead,
    -- a stop by the player's own step motion, no walk for a turn on the spot (MD Avatar's AvatarFollow); nil: as before.
    for k=1,p.slots do
     S.replaying=true;gate.ui_replay_bypass(1)
     local ok,why=pcall(function() stock.SignalObject(a.galaxy(),'x4lan_avatar_follow',k*100+(a.follow and a.follow+1 or 0)) end)
     gate.ui_replay_bypass(0);S.replaying=false
     log('FOOT_AVATAR_FOLLOW tick='..tick..' slot='..k..' lead='..tostring(a.follow)..' '..(ok and 'signalled' or 'error:'..tostring(why)))
    end
    -- A figure that X4 moved out of its player's room is placed in it again (native_gate_foot_avatar_room, on by default;
    -- MD Avatar's AvatarRoom): told once to every slot's figure cue with the lift, the same tick on every client.
    for k=1,p.slots do
     S.replaying=true;gate.ui_replay_bypass(1)
     local ok,why=pcall(function() stock.SignalObject(a.galaxy(),'x4lan_avatar_room',k*10+(a.room and 1 or 0)) end)
     gate.ui_replay_bypass(0);S.replaying=false
     log('FOOT_AVATAR_ROOM tick='..tick..' slot='..k..' room='..tostring(a.room==true)..' '..(ok and 'signalled' or 'error:'..tostring(why)))
    end
   end
   if not a.walks then   -- the walk states: a process that starts after the tell takes them as they are (the session told them)
    a.walks={}
    if not a.tell_any and tick>a.first+p.slots*a.stagger+1 then
     for k=1,p.slots do a.walks[k]=gate.pilot_foot_walking(k)==1 end
    end
   end
   for k=1,p.slots do
    local walks=gate.pilot_foot_walking(k)==1
    if walks~=(a.walks[k] or false) then
     a.walks[k]=walks
     S.replaying=true;gate.ui_replay_bypass(1)
     local ok,why=pcall(function() stock.SignalObject(a.galaxy(),'x4lan_avatar_walk',k*10+(walks and 1 or 0)) end)
     gate.ui_replay_bypass(0);S.replaying=false
     log('FOOT_AVATAR_WALK tick='..tick..' slot='..k..' walks='..tostring(walks)..' '..(ok and 'signalled' or 'error:'..tostring(why)))
    end
   end
  end
 end
 -- A start's story for slot k (native_gate_story = {[k]='<Script>.<Cue>'}; MD x4lan_story.xml Begin, generated per
 -- session): every client, the same tick, names the start script's static cue to the gate and signals the galaxy inside
 -- slot k's scope with the generation open; the MD signals that cue at once, the gate claims it for slot k at its first
 -- frame (gate.mpp_story) and everything below it and every root instance it makes is slot k's.
 -- Diagnostic (native_gate_plot_debug): the generated story MD's PlotDebug cue signals a plot's own debug cue; every
 -- client, the same tick, outside any slot's scope (a copy's cue is the owning slot's by its root cue).
 local function plot_signal(tick,signal,row,code)
  local galaxy=p.galaxy or (p.offers and p.offers.galaxy)
  local done='no_galaxy'
  if galaxy then
   S.replaying=true;gate.ui_replay_bypass(1)
   local ok,why_not=pcall(function() stock.SignalObject(galaxy(),signal,code) end)
   gate.ui_replay_bypass(0);S.replaying=false
   done=ok and 'signalled' or 'error:'..tostring(why_not)
  end
  log(row..' tick='..tick..' code='..tostring(code)..' '..done)
  return done
 end
 function S.plot_debug(tick,code) return plot_signal(tick,'x4lan_plot_debug','PLOT_DEBUG',code) end
 -- Player 1's plot begun with its result (native_gate_plot_ready; the story MD's PlotReady): the same way, once.
 function S.plot_ready(tick,code) return plot_signal(tick,'x4lan_plot_ready','PLOT_READY',code) end
 -- Milestones (the probe's native_gate_milestones and native_gate_continue; MD x4lan_milestones.xml): a signal of ours on
 -- the galaxy with any value (a cue as a Lua ID: X4 gives MD the cue it names), every client the same tick, outside every
 -- slot's scope, X4's own SignalObject (not the capture's). The caller writes the rows (one snapshot is many signals).
 -- A call of the probe's frame as a person's click (a person's quick save, native_gate_milestones): this client's slot's
 -- event, captured and run on every client at the apply tick like a menu's. Refused when the call would not be captured
 -- (it would run on this client alone): (ok, result) of the call, or false and why.
 function S.click(fn,require_scope)
  if not p.local_mark then return false,'no_local_mark' end
  p.local_mark(0)
  local scoped=p.present and p.present(true) or false   -- where a person's click runs (the console's and scripted ops' form)
  local ok,result
  if require_scope and not scoped then ok,result=false,'no_player_scope'
  elseif gate.ui_replay_local()==1 then ok,result=pcall(fn) else ok,result=false,'not_local' end
  if scoped then p.present(false) end
  p.local_mark(1)
  return ok,result
 end
 function S.galaxy_signal(signal,value,value2)
  local galaxy=p.galaxy or (p.offers and p.offers.galaxy)
  if not galaxy then return 'no_galaxy' end
  S.replaying=true;gate.ui_replay_bypass(1)
  local ok,why_not=pcall(function()
   if value2==nil then stock.SignalObject(galaxy(),signal,value) else stock.SignalObject(galaxy(),signal,value,value2) end
  end)
  gate.ui_replay_bypass(0);S.replaying=false
  return ok and 'signalled' or 'error:'..tostring(why_not)
 end
 -- X4 saves no game while its one conversation is open, so a talk left open held every player's save. A save that must be
 -- made ends it on every client at the same step (the probe's X4LAN_TALK.finish): its owner's own way out, X4's
 -- CancelConversation as their Escape makes it, in their scope. One X4 does not let its player leave goes on. A talk
 -- that nobody owns is player 1's. Returns the slot, whether X4 took it and whether it is this client's own player's;
 -- nil: no conversation.
 function S.talk_open() local _,idle=S.conversation_now();return not idle end
 function S.end_talk()
  local owner,idle=S.conversation_now()
  if idle or not stock.CancelConversation then return nil end
  local slot=owner and owner>0 and owner or 1
  local scoped=slot~=1 and p.mpp and gate.mpp_scope and gate.mpp_scope(slot)==1
  S.replaying=true;gate.ui_replay_bypass(1)
  local ok,taken=pcall(stock.CancelConversation)
  gate.ui_replay_bypass(0);S.replaying=false
  if scoped and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
  return slot,ok and taken==true,slot==p.own_slot
 end
 -- A start's blueprints and research for a slot with a faction of its own (factions mode; the gate's library per faction,
 -- players/factions/research_owner.h): every client, the same tick, inside slot k's scope, where the universe's player is slot k's
 -- with its own library, X4's own LearnBlueprint and AddResearch add to it (as an add_blueprints of its own mission would).
 -- kit = {blueprints={ware, ...}, research={ware, ...}}. The row names what the slot's library holds afterwards.
 -- why='join' (a joiner is given what the others got long ago): without X4's news of it (gate.library_quiet), or the scripts
 -- of the joiner alone would hear of a blueprint and act.
 function S.slot_library(tick,k,why,kit)
  local blueprints,research=kit.blueprints or {},kit.research or {}
  local quiet,quiet_row=why=='join' and gate.library_quiet~=nil,nil
  local done='no_scope'
  if not (p.mpp and gate.mpp_scope and gate.research_list and p.library) then done='no_library_per_faction'
  elseif gate.mpp_scope(k)==1 then
   S.replaying=true;gate.ui_replay_bypass(1)
   if quiet then gate.library_quiet(1) end
   local ok,why_not=pcall(function()
    for _,ware in ipairs(blueprints) do C.LearnBlueprint(ware) end
    for _,ware in ipairs(research) do C.AddResearch(ware) end
   end)
   if quiet then quiet_row=select(2,gate.library_quiet(0)) end
   gate.ui_replay_bypass(0);S.replaying=false
   if gate.mpp_unscope(k)~=1 then gate.ui_replay_fail('mpp_leave') end
   done=ok and 'given' or 'error:'..tostring(why_not)
  end
  local has,count=nil,nil
  if gate.research_list then has,count=gate.research_list(k) end
  log('KIT_LIBRARY tick='..tick..' slot='..k..' why='..tostring(why)..' blueprints='..#blueprints..' research='..#research..' '..done..
   ' now=blueprints:'..tostring(count)..' research:'..tostring(has and select(2,has:gsub('[^,]+','')) or nil)..
   (quiet_row and ' quiet '..tostring(quiet_row) or ''))
  return done
 end
 -- The researchables of a slot with a faction of its own (native_gate_research_known: the researchables list goes with the
 -- library). X4's research menu lists a research only when it is one of the 'researchables' (IsKnownItem), and nothing filled
 -- slot k's own list: its company's menu built a tree without a row and X4's menu failed (no HQ: 'Invalid first row 1, number
 -- of rows is 0'; with one: 'flowchart:addNode(): Row 1 does not exist'; the owner's 19 Dec report: the joiner's research
 -- menu did not open). Slot k gets the researchables X4's player knows, as a player of this start knows them: read outside
 -- every scope (X4's player's own list, the same on every client), added inside slot k's scope by X4's own AddKnownItem
 -- (only those slot k does not know). Every client, the same tick (the start kit's moments). 'off' without the switch.
 -- Not the researchables a player EARNS (S.EARNED_RESEARCH): X4's player's list holds player 1's own (its headquarters
 -- story, its claimed ships, its Timelines rewards), which are not slot k's; slot k's own come from slot k's own scripts
 -- (its Timelines rewards, X4LAN_ResearchP<k>, a plot copy), each in slot k's scope. Its kit's research (the wares slot
 -- k's own start has researched) is known to it too. why='sync' (pilot_view.research_sync, every RESEARCH_SYNC ticks):
 -- the same during play, so a research the game unhides for X4's player later (a world crisis, a mod's) reaches every
 -- company too; a row only when something was added (the owner, 19 Dec: 'the research list also dynamically gets new
 -- researches when they are usually unlocked').
 S.EARNED_RESEARCH={
  -- the headquarters plot (X4Ep1_Mentor_Subscriptions): its research missions (research_seta is not one: a new game knows
  -- it, measured in a 634655 discover start's save, 19 Dec)
  research_warp_hq_01=true,research_warp_hq_02=true,
  -- the headquarters' research open (+300 s): the embassy (Story_Research_Embassy); X4LAN_ResearchP<k> gives slot k's
  research_diplomacy_network=true,
  -- the diplomacy script (agents, interference)
  research_agentslot_01=true,research_agentslot_02=true,research_interference_network=true,
  -- the welfare research missions (Story_Research_Welfare_1 / _2)
  research_module_welfare_1_pre=true,research_module_welfare_1=true,research_module_welfare_2_pre=true,research_module_welfare_2=true,
  -- a quantum data shard picked up (Story_Research_Xen_Equipment); X4LAN_ResearchP<k> gives slot k's
  research_equipment_xenon=true,
  -- a claimed ship: the Cypher (Story_Research_Cypher; X4LAN_ResearchP<k>), the Timelines ships (X4LAN_TimelinesP<k>)
  research_ship_gen_m_corvette_02=true,research_ship_ter_s_fighter_01=true,research_ship_ter_m_corvette_01=true,
  research_ship_ter_l_flagship_01=true,research_ship_arg_s_racing_01=true,research_ship_tel_s_racing_01=true,
  research_ship_par_s_racing_01=true,
  -- the pirate stories (the Erlking, the Fan)
  research_erlking_core=true,research_condensate_sample=true,
 }
 function S.slot_known(tick,k,why,kit_research)
  if not (gate.research_status and tostring(gate.research_status()):find(' known=on',1,true)) then return 'off' end
  if not (p.mpp and gate.mpp_scope and p.library) then return 'no_library_per_faction' end
  local list,earned,seen={},0,{}
  local read,why_not=pcall(function()
   for _,line in ipairs{'uint32_t GetNumWares(const char* tags, bool research, const char* licenceownerid, const char* exclusiontags);',
     'uint32_t GetWares(const char** result, uint32_t resultlen, const char* tags, bool research, const char* licenceownerid, const char* exclusiontags);'} do
    pcall(ffi.cdef,line)
   end
   local n=tonumber(C.GetNumWares('',true,'','hidden')) or 0
   local wares=ffi.new('const char*[?]',math.max(n,1))
   n=tonumber(C.GetWares(wares,n,'',true,'','hidden')) or 0
   for i=0,n-1 do
    local ware=ffi.string(wares[i])
    if env.IsKnownItem('researchables',ware) then
     if S.EARNED_RESEARCH[ware] then earned=earned+1 else list[#list+1]=ware;seen[ware]=true end
    end
   end
   for _,ware in ipairs(type(kit_research)=='table' and kit_research or {}) do
    if type(ware)=='string' and not seen[ware] then list[#list+1]=ware;seen[ware]=true end
   end
   table.sort(list)
  end)
  local done,added='no_scope',0
  if not read then done='error:'..tostring(why_not)
  elseif gate.mpp_scope(k)==1 then
   S.replaying=true;gate.ui_replay_bypass(1)
   local ok,err=pcall(function()
    for _,ware in ipairs(list) do
     if not env.IsKnownItem('researchables',ware) then env.AddKnownItem('researchables',ware);added=added+1 end
    end
   end)
   gate.ui_replay_bypass(0);S.replaying=false
   if gate.mpp_unscope(k)~=1 then gate.ui_replay_fail('mpp_leave') end
   done=ok and 'given' or 'error:'..tostring(err)
  end
  if why~='sync' or added>0 or done:sub(1,6)=='error:' then
   log('KIT_KNOWN tick='..tick..' slot='..k..' why='..tostring(why)..' researchables='..#list..' earned_kept='..earned..' added='..added..' '..done)
  end
  return done
 end
 -- Slot k's (2..N) active mission (gate.mpp_state's) made active again by X4's own SetActiveMission, on every client at the
 -- same tick in slot k's scope, as that player's click in the mission manager is replayed. A continued game sets it in
 -- the gate's table alone (gate.mpp_active_set), which tells X4's UI nothing: the HUD's mission panel (ui/core/lua/
 -- monitors.lua) reads the active mission when it is first drawn and at X4's missionInfoUpdate only, and what it found
 -- at the load is the save's one active mission, player 1's (a report of 6 Dec: the mission progress looked reset). The table's
 -- mission goes to none first: X4 does nothing for the one that is active. id: decimal. Returns 'set' or why not.
 function S.slot_active(tick,k,id)
  if not (p.mpp and missions and gate.ui_missions_run and gate.ui_missions_cue_ref and gate.mpp_active_set and gate.mpp_scope) then return 'no_missions' end
  local ref=gate.ui_missions_cue_ref(id)
  if not ref then return 'gone' end
  if gate.mpp_scope(k)~=1 then return 'no_scope' end
  if gate.mpp_unscope(k)~=1 then gate.ui_replay_fail('mpp_leave');return 'mpp_leave' end
  if gate.mpp_active_set(k,'0')~=1 then return 'not_cleared' end
  S.replaying=true;gate.ui_replay_bypass(1)
  local called,ok,what=pcall(gate.ui_missions_run,k,'02'..ref)   -- 2: SetActiveMission (players/missions/ui_missions.h)
  gate.ui_replay_bypass(0);S.replaying=false
  if called and ok==1 and tostring(what):match('=1$') then return 'set' end
  gate.mpp_active_set(k,id)
  return 'refused:'..tostring(called and what or ok)
 end
 -- Player 1 without an active mission, by X4's own SetActiveMission(0), unscoped, on every client at the same tick: a
 -- continue whose save held another player's mission as X4's own active one (tools/dev/native_gate_probe.lua
 -- continue_active). X4's call tells the HUD's mission panel, which the gate's table alone does not. Returns 'set' or why not.
 function S.slot1_none(tick)
  if not (missions and gate.ui_missions_run) then return 'no_missions' end
  S.replaying=true;gate.ui_replay_bypass(1)
  local called,ok,what=pcall(gate.ui_missions_run,1,'02'..string.rep('00',12))   -- 2: SetActiveMission, the reference of none
  gate.ui_replay_bypass(0);S.replaying=false
  if called and ok==1 then return 'set' end
  return 'refused:'..tostring(called and what or ok)
 end
 -- A slot's own copies of stock plots (tools/dev/native_gate_plot_copies.py) begin the same way in the same scope: the
 -- slot's entry is then a list {<story path or false>, '<Copy>.<Cue>', ...}; the i-th copy's signal carries k+100*i.
 function S.slot_story(tick,k,why)
  local galaxy=p.galaxy or (p.offers and p.offers.galaxy)
  local entry=type(p.story)=='table' and p.story[k] or nil
  local list=type(entry)=='table' and entry or {entry}
  local path=nil
  for i=1,8 do if type(list[i])=='string' then path=list[i];break end end
  local done,before='no_scope',gate.ui_missions_state and gate.ui_missions_state() or '-'
  if type(path)~='string' then done='no_story'
  elseif not (p.mpp and galaxy and gate.mpp_generate) then done='no_missions_per_player'
  elseif k==1 then   -- player 1's own copy (one shared company): his by name (native_gate_plot_first), so no scope and no claim
   S.replaying=true;gate.ui_replay_bypass(1)
   local asked=0
   for i=1,8 do if type(list[i])=='string' then asked=asked+1;stock.SignalObject(galaxy(),'x4lan_story',k+100*(i-1)) end end
   gate.ui_replay_bypass(0);S.replaying=false
   done='signalled cues='..asked
  elseif not gate.mpp_story then done='gate_without_story'
  elseif gate.mpp_scope(k)==1 then
   S.replaying=true;gate.ui_replay_bypass(1)
   local claimed,asked=true,0
   local ok,why_not=pcall(function()
    assert(gate.mpp_generate(k)==1,'generate refused')
    for i=1,8 do
     local one=list[i]
     if type(one)=='string' then   -- one cue per ask: named, signalled, claimed at its first frame
      asked=asked+1
      assert(gate.mpp_story(k,one)==1,'story refused '..one)
      stock.SignalObject(galaxy(),'x4lan_story',k+100*(i-1))
      if gate.mpp_story(0)~=1 then claimed=false;log('MPP_STORY tick='..tick..' slot='..k..' not_claimed='..one) end
     end
    end
   end)
   if not ok then gate.mpp_story(0);claimed=false end
   gate.mpp_generate(0)
   gate.ui_replay_bypass(0);S.replaying=false
   if gate.mpp_unscope(k)~=1 then gate.ui_replay_fail('mpp_leave') end
   done=(not ok and 'error:'..tostring(why_not) or claimed and 'signalled' or 'not_claimed')..' cues='..asked
  end
  log('MPP_STORY tick='..tick..' slot='..k..' why='..tostring(why)..' '..done..' before=['..tostring(before)..'] after=['..
   tostring(gate.ui_missions_state and gate.ui_missions_state() or '-')..'] '..tostring(gate.mpp_status and gate.mpp_status() or '-'))
  return done
 end
 -- The stock scripts' lists of "the player's" objects hold every player's (native_gate_player_groups; the MD patch
 -- native_gate_player_groups.xml of md.Setup): every client, at the same ticks (stateless: a joiner computes the same
 -- ticks), names the player entities of the slots that have one, in slot order; the script sets its groups again when
 -- the list changed. p.groups={first=tick,every=ticks,player=function(slot) -> Lua ID or nil[,server=function() -> the headless
 -- server's player entity, Lua ID, or nil][,guilds=true or false: native_gate_guilds_per_player]}.
 -- Also one tick before any slot's generic offers (S.slot_offers_due): the signal leak manager (native_gate_leak_spaces.xml)
 -- and the NPC spaces learn the sectors of players 2..N from this naming only, and X4 posts the UI event deferred. Slot
 -- 2's offers came 60 ticks after a naming (offers at window+450+n*5400, namings at window+90+m*150), so a player 2 that
 -- had just entered a sector got offers there while the leak manager still held its old sector: the signal leak repair
 -- offer (GM_RepairSignalLeaks) chose an untracked station by a guessed leak count, the manager's own draw a few seconds
 -- later gave that station no data leak, and the stock mission ends on a tracked station without leaks as all repaired
 -- 8 s after its start (live 9 Dec, 0.26.5-pre4: accepted, paid 10 s later). Named the tick before, the manager's
 -- space change (its stock 1 ms delay) runs before the selection's missions (50 ms to 4 s after the signal), as for player
 -- 1, whose own sector change reaches the manager at once. Stateless: the same ticks on every client and for a joiner.
 -- What each player has set for "my ship waits for me" (1) and "my ships wait for me" (2), added up, by the player's
 -- number, 8 long; nil when all wait (X4's default: nothing to name). From the gate's own table of the settings, the same
 -- on every client at a step (player_settings.h, the row PLAYER_SETTINGS_STATE); a player without values of its own (one
 -- faction for all) has player 1's, as X4 reads them.
 function S.ship_waits()
  local state=gate.player_settings_state and gate.player_settings_state()
  if not state then return nil end
  local own={}
  for k,ships,taxi in state:gmatch('slot=(%d+) wait=(%d)/(%d)') do own[tonumber(k)]=tonumber(taxi)+2*tonumber(ships) end
  local out,off={},false
  for k=1,8 do
   out[k]=own[k] or own[1] or 3
   if k>1 and k<=p.slots and out[k]~=3 then off=true end
  end
  return off and out or nil
 end
 function S.player_groups(tick)
  local g=p.groups
  local arrival=S.room_arrival
  S.room_arrival=nil
  if not g or (tick<g.first and not arrival) then return end
  -- A join save omits other player entities. The plot watch tests its own slot
  -- against this list before it can wake. On a join, refresh the list before the
  -- watch signal, even between scheduled namings. A regular naming still runs once.
  local joined=tick>=g.first and g.join_t1 and g.join_t1(tick)
  local scheduled=tick>=g.first and (joined or (tick-g.first)%g.every==0)
  if not scheduled and tick>=g.first then
   for k=2,p.slots do if S.slot_offers_due(tick+1,k) then scheduled=true;break end end
  end
  if not scheduled and not arrival then return end
  local list,numbers={},{}
  for k=1,p.slots do
   local id=g.player(k)
   if id then list[#list+1]=id;numbers[#numbers+1]=k end
  end
  if #list==0 then return end
  S.replaying=true;gate.ui_replay_bypass(1)
  -- a headless server's own player first (native_gate_server_slot; native_gate_npc_spaces.xml leaves its sector out)
  local server=g.server and g.server()
  if server then pcall(env.AddUITriggeredEvent,'X4LAN_PlayerGroups','Server',server) end
  -- A walking slot just arrived. Refresh the stock interior script before the first walking update.
  -- Keep other scripts on their existing schedule. A regular naming already covers this arrival.
  local ok,why
  -- the players' numbers, when one of them left or has not come yet (what the scripts keep by a player's number)
  if scheduled and numbers[#numbers]~=#numbers then
   pcall(env.AddUITriggeredEvent,'X4LAN_PlayerGroups','Slots',numbers)
  end
  -- every player's own guild offers (native_gate_guilds.xml): the session's word once, a save keeps it
  if g.guilds~=nil and (tick==g.first or joined) then
   pcall(env.AddUITriggeredEvent,'X4LAN_PlayerGroups','Guilds',g.guilds and 'on' or 'off')
  end
  local waits=scheduled and S.ship_waits()
  if waits then pcall(env.AddUITriggeredEvent,'X4LAN_PlayerGroups','Waits',waits) end
  if scheduled then ok,why=pcall(env.AddUITriggeredEvent,'X4LAN_PlayerGroups','Players',list)
  else ok,why=pcall(env.AddUITriggeredEvent,'X4LAN_PlayerGroups','Arrival',list) end
  gate.ui_replay_bypass(0);S.replaying=false
  if arrival or joined or tick==g.first or not ok then
   log('PLAYER_GROUPS tick='..tick..' players='..#list..' '..(ok and (scheduled and 'named' or 'arrival') or 'error:'..tostring(why)))
  end
 end
 -- A told place ('known Place(..)=..', players/slots/pilot_places) comes twice a second for each player. Its row is
 -- written when the ship was set or is not here, else once in K.PLACE_ROW_TICKS steps for each player (the status row's
 -- places= counts them all). ' apart' at its end: the one chat line of this PC about that player's ship.
 local place_rows={}
 function S.place_row(tick,slot,what)
  local did=what:match('^known Place%b()=(.*)$')
  if not did then return true end
  if did:find(' apart$') then
   if p.ship_apart then pcall(p.ship_apart,slot) end
   return true
  end
  local usual=did=='told' or did=='right' or did=='unknown' or did:find('^wrong ')
  local last=place_rows[slot]
  if usual and last and tick>=last and tick-last<K.PLACE_ROW_TICKS then return false end   -- before 'last': a new world
  if usual then place_rows[slot]=tick end
  return true
 end
 -- Every client, the probe's frame of the tick, the events in slot order and call order.
 -- One event (a single one or one of a batch's): runs, joins the receipt, its rows and what follows from it.
 local function apply_one(tick,slot,op,hex)
   local ok,what=run(tonumber(slot),tonumber(op),hex,tick)
   gate.ui_replay_result(tick,ok and 1 or 0)
   S.applied=S.applied+1
   -- what changed the game for a menu that is open (not a UI notice, not a 'known' mark): the build core redraws the station menu
   if ok and not tostring(what):find('^AddUITriggeredEvent') and not tostring(what):find('^known ') then S.applied_world=(S.applied_world or 0)+1 end
   -- a station setting of this client's own player landed (an offer, a price, a limit, the account, a trade rule):
   -- the build core draws the open station overview's node again
   if ok and tonumber(slot)==(p.own_slot or 1) and K.station_call(what) then S.applied_station=(S.applied_station or 0)+1 end
   if not ok or S.place_row(tick,tonumber(slot),tostring(what)) then
    log(string.format('UI_REPLAY_APPLIED tick=%d slot=%s op=%s result=%s what=%s',tick,slot,op,ok and 'applied' or 'refused',tostring(what)))
   end
   if S.menus then S.menus.applied(tonumber(slot),tonumber(op),ok,what,tick) end   -- this client's menus catch up (X4LAN_UI_MENUS)
   if tonumber(slot)==(p.own_slot or 1) then
    if not ok and K.ORDER_OPS[tonumber(op)] then S.tell_order(what) end
    if not ok and not S.split_apart then S.say(K.skipped_words(tonumber(op),what)) end   -- out of sync: that has its own line
    if tonumber(op)==K.OP_QUEUE_PARAM or tonumber(op)==K.OP_QUEUE_LIST then S.params_applied=(S.params_applied or 0)+1 end
   end
 end
 -- A part of a slot's batch (presentation/ui/menus/ui_bulk.h): with the last one every event of the batch runs now, in the sender's order.
 local function apply_bulk(tick,slot,hex)
  local r,record=gate.ui_bulk_part(slot,hex,tick)
  if r==0 then return end
  if r~=1 then log('UI_BULK_DROPPED tick='..tick..' slot='..slot..' why='..tostring(record));return end
  local events,why=K.bulk_decode(K.hex2bin(record))
  if not events then log('UI_BULK_DROPPED tick='..tick..' slot='..slot..' why=decode:'..tostring(why));gate.ui_replay_fail('ui_bulk_decode');return end
  for _,e in ipairs(events) do
   local hex_e=K.bin2hex(e.data)
   local ok,bad=gate.ui_bulk_event_ok(slot,e.op,hex_e)
   if ok~=1 then log('UI_BULK_DROPPED tick='..tick..' slot='..slot..' why=event:'..tostring(bad));gate.ui_replay_fail('ui_bulk_event');return end
  end
  for _,e in ipairs(events) do apply_one(tick,slot,e.op,K.bin2hex(e.data)) end
  S.bulk_applied=(S.bulk_applied or 0)+1
  log('UI_BULK_APPLIED tick='..tick..' slot='..slot..' events='..#events)
 end
 -- The bulk lane (core/net/bulk_lane.h): its hello, chunks, offers and resends every step, on every client; a row
 -- BULK_LANE when what it holds or was told changes (not for every datagram sent).
 local lane_seen
 local function bulk_lane(tick)
  if not gate.bulk_lane then return end
  gate.bulk_lane('pump')
  if S.looks_rest and S.looks_rest(tick,3) then return end   -- X4MP_V3_PROBE part 4: the row's look every fourth step
  local text=gate.bulk_lane('status')
  if type(text)~='string' then return end
  local key=text:gsub(' rounds=%d+',''):gsub(' acks=%d+',''):gsub(' sent=%d+',''):gsub(' chunks_in=%d+',''):gsub(' refs_held=%d+','')
  if key~=lane_seen then lane_seen=key;log('BULK_LANE tick='..tick..' '..text) end
 end
 S.bulk_lane=bulk_lane
 -- Every client, the probe's frame of the tick, the events in slot order and call order.
 function S.apply(tick)
  bulk_lane(tick)
  S.player_groups(tick)
  S.slot_offers(tick)
  S.slot_avatars(tick)
  if gate.ui_bulk_sweep then
   local swept=gate.ui_bulk_sweep(tick)
   if swept and swept~=0 then log('UI_BULK_DROPPED tick='..tick..' mask='..swept..' why=stall') end
  end
  local split=S.split_seen(tick)
  S.split_apart=split and split.apart
  local list=gate.ui_replay_lua(tick)
  if not list then return end
  S.replaying=true;gate.ui_replay_bypass(1)
  local refused={}   -- out of sync: a slot whose event had a reference refused runs none of its later events of the tick
  for slot,op,hex in list:gmatch('(%d+):(%d+):(%x*)') do
   if refused[slot] then
    log(string.format('UI_REPLAY_APPLIED tick=%d slot=%s op=%s result=refused what=ref_refused',tick,slot,op))
   else
    local refs=split and split.apart and split.refs
    local fine=pcall(function()
     if tonumber(op)==K.OP_BULK and gate.ui_bulk_part then apply_bulk(tick,tonumber(slot),hex)
     else apply_one(tick,slot,op,hex) end
    end)
    if not fine then
     -- the record is refused; bypass and replaying stay as set for the records that follow
     log(string.format('UI_REPLAY_APPLIED tick=%d slot=%s op=%s result=refused what=error',tick,slot,op))
     gate.ui_replay_bypass(1);S.replaying=true
     if tonumber(slot)==(p.own_slot or 1) and not S.split_apart then S.say(K.skipped_words(tonumber(op),'error')) end
    end
    split=refs and S.split_state() or split
    if refs and split and split.refs>refs then
     refused[slot]=true
     S.tell_ref_refused(tick,slot,'lua_op'..op)
    end
   end
  end
  gate.ui_replay_bypass(0);S.replaying=false
 end
 -- The input section (every client stages every slot's; the proposal is this client's own).
 function S.section()
  return {
   apply=function(_,inputs)
    local staged=0
    for slot=1,#inputs do
     local payload=inputs[slot]
     if payload and payload~='' then
      local ok,why=gate.ui_replay_stage(slot,payload)
      assert(ok==1,'ui replay section refused slot='..slot..' why='..tostring(why))
      staged=staged+1
     end
    end
    return 'ui='..staged
   end,
   -- The mux's two passes (native_gate_inputs_core.lua M.proposal): first the size this tick's section has as
   -- before (mode 2: nothing taken), then, after every other section, the section whose long transfers' parts
   -- grow into that size and the room left (mode 1). A gate without the size answers no number: one pass.
   reserve=function(tick,budget)
    local n=gate.ui_replay_take(tick,math.floor((budget or 472)/2),2)
    if type(n)~='number' then return nil end
    S.held_tick=tick
    return n
   end,
   proposal=function(tick,budget)
    return gate.ui_replay_take(tick,math.floor((budget or 472)/2),S.held_tick==tick and 1 or 0)
   end}
 end
 -- Scripted use of the stock entries, for runs without people: they go through the same capture.
 local script=p.script or {}
 local function run_script(tick)
  for _,e in ipairs(script[tick] or {}) do
   -- As a person's click: the UI half runs on this client alone, so what it allocates is not the probe's. A canonical
   -- op (K.CANONICAL: a test fixture in every client's plan at the same tick) stays the probe's own call.
   if p.local_mark and not e.canonical then p.local_mark(0) end
   -- A scoped op runs where a person's click runs: in the presentation scope, X4's player as this client's slot
   -- (p.present(true) answers whether it opened it; the probe's frame itself is canonical).
   local scoped=e.scoped and p.present and p.present(true) or false
   local ok,result=pcall(e.call,S)
   if scoped then p.present(false) end
   if p.local_mark and not e.canonical then p.local_mark(1) end
   if not (e.quiet and ok and result==nil) then log(string.format('UI_REPLAY_SCRIPT tick=%d op=%s ok=%s result=%s%s',tick,tostring(e.op),tostring(ok),tostring(result),
     e.scoped and (scoped and ' scope=1' or ' scope=0') or '')) end
  end
 end
 -- A slot 2..N's own undock end (presentation/ui/undock_screen.h): X4 raises the UI event playerUndocked only for its own
 -- player's ship, slot 1's, so on a client of slot 2..N the HUD's top level menu never came back after an undock
 -- (menu_toplevel.lua opens it on that event) and the menu helper stayed "undocking". The client raises it itself, as a
 -- person's UI does: in its presentation scope, at the tick its own ship is no longer docked. Row UI_REPLAY_UNDOCKED.
 local undock_was
 local function undock_watch(tick)
  if not p.undocked_event or not p.own_docked or (p.own_slot or 1)<2 or not p.present then return end
  if not p.present(true) then return end
  if p.local_mark then p.local_mark(0) end
  local ok,docked=pcall(p.own_docked)
  local raised,why
  if ok and docked==false and undock_was==true then raised,why=pcall(p.undocked_event) end
  if p.local_mark then p.local_mark(1) end
  p.present(false)
  if raised~=nil then log('UI_REPLAY_UNDOCKED tick='..tick..' slot='..tostring(p.own_slot)..' '..(raised and 'raised' or 'error:'..tostring(why))) end
  if ok and docked~=nil then undock_was=docked end
 end
 S.undock_watch=undock_watch
 -- Dragging an order on the map (K.order_drag): every slot, with the queue family.
 if queue and p.menus then
  local natives,why=p.drag_natives,nil   -- tests give their own
  if not natives then natives,why=K.drag_natives(C) end
  if natives then S.order_drag=K.order_drag{env=env,C=C,menus=p.menus,log=log,natives=natives,gate=gate,params=function() return S.params_sent or 0,S.params_applied or 0 end}
  else log('UI_ORDER_DRAG_OFF why='..tostring(why)) end
 end
 -- X4's HUD scripts count the player's weapons and turrets only when X4 tells them (presentation/ui/hud_events.h), and what X4
 -- tells is player 1's: a slot 2..N's weapon panel started with player 1's guns and kept the old ones after a refit (user
 -- report, 6 Dec). So the client of a slot 2..N looks itself, every K.HUD_EVERY ticks in its presentation scope (K.hud_look),
 -- and tells its own scripts: a change of the weapons, turrets or active groups (player 1's too: X4 shows those on every
 -- panel) as X4's weaponGroupChanged; another ship (a suit, a respawn) and the first look (the load, a join, a UI reload) as
 -- X4's teleportSucceeded. That one switches the crosshair off and, only with flight control, on again: without it
 -- weaponGroupChanged does (the crosshair is off then and comes up with the new counts). Not while the player is on no
 -- ship. What the UI did not take is told again at the next look. UI only. Row UI_HUD_EVENT. The radar: K.hud_radar.
 local hud_ship,hud_seen,hud_failed
 S.hud_radar=K.hud_radar(p,gate,log)
 local function hud_watch(tick)
  if p.own_radar and p.own_slot==1 and gate.hud_event and tick%K.HUD_EVERY==0 then
   local ok,ship,radar=pcall(K.radar_look,p.own_radar)
   if ok and ship then S.hud_radar(tick,ship,false,radar) end
  end
  local w=p.hud_weapons
  if not w or not gate.hud_event or (p.own_slot or 1)<2 or not p.present or tick%K.HUD_EVERY~=0 then return end
  if not p.present(true) then return end
  if p.local_mark then p.local_mark(0) end
  local ok,ship,seen,flight,radar=pcall(K.hud_look,w)
  if p.local_mark then p.local_mark(1) end
  p.present(false)
  if ok and not ship then return end
  local why,result
  if not ok then why,result='look','error:'..tostring(ship)
  else
   why=(ship~=hud_ship and 'ship') or (seen~=hud_seen and 'weapons') or nil
   if not why then return S.hud_radar(tick,ship,false,radar) end
   local kind=(why~='weapons' and flight) and 2 or 1
   local okc,done=pcall(gate.hud_event,kind)
   if okc and done==1 then
    hud_ship,hud_seen,hud_failed=ship,seen,nil
    log('UI_HUD_EVENT tick='..tick..' slot='..p.own_slot..' why='..why..' event='..(kind==2 and 'ship' or 'weapons')..' ship='..ship..' seen='..seen)
    S.hud_radar(tick,ship,why=='ship',radar)
    return
   end
   result=okc and 'refused' or 'error:'..tostring(done)
  end
  if hud_failed~=result then   -- once, not at every look
   hud_failed=result
   log('UI_HUD_EVENT tick='..tick..' slot='..p.own_slot..' why='..why..' '..result..' '..tostring(gate.hud_event_status and gate.hud_event_status()))
  end
 end
 S.hud_watch=hud_watch
 -- Orders for many ships at once (playtest of 11 Dec: seven selected ships assigned to a commander said "too many orders",
 -- six got the order and the seventh a half-made one). Every order entry of the menus runs once per selected ship, and a
 -- ship's order is several calls (Assign: the loop's reset, CreateOrder, seven parameters, EnableOrder, maybe AdjustOrder),
 -- all captured in the click's frame into the client's queue of calls to send, which holds 64 (presentation/ui/replay/ui_replay.h
 -- UIREP_QUEUE) and empties some calls every step; what finds it full is lost. So each ship's order (one call of a
 -- K.SPREAD entry) is one unit: it runs at once while the queue has room for all its calls (K.spread_cost), else it waits
 -- in this client's waiting list and goes at a later step, where a person's click runs (a slot 2..N's in its presentation
 -- scope, outside the probe's mark), in the order given. A unit's calls go in one run, so no other order of the same ship
 -- comes between them; once one waits, every later one waits behind it. The list is the sender's alone: what every client
 -- replays is the stream it sends. A unit keeps the interact menu's order switches of its click (the menu forgets them at
 -- its close). Assign's own loop resets each ship's order loop before its order (buttonAssignCommander); a waiting Assign
 -- unit repeats that reset, as the click's reset found the queue full for a large selection (its refusal says nothing).
 -- At most K.SPREAD_MAX waiting units; a batch of any size says nothing on screen (the owner, 12 Dec: no popup). Every slot. Row
 -- UI_REPLAY_SPREAD when the last of a batch went.
 local spread,spread_sent,quiet_resets={},0,false
 local function send_room(cost)
  local ok,queued=pcall(function() return tonumber(gate.ui_replay_status():match(' queued=(%d+)')) end)
  queued=ok and queued or 0
  return queued==0 or queued+cost<=K.SEND_ROOM
 end
 S.spread_wrapped={}
 local assign_scope=false
 local function unit_run(unit)
  local menu,saved=unit.menu,nil
  if unit.switches then
   saved={}
   for _,name in ipairs(K.SPREAD_SWITCHES) do saved[name]=menu[name];menu[name]=unit.switches[name] end
  end
  local ok,why=pcall(function()
   if unit.reset then C.ResetOrderLoop(unit.ship) end
   return unit.fn(unit.ship,unpack(unit,1,unit.n))
  end)
  if saved then for _,name in ipairs(K.SPREAD_SWITCHES) do menu[name]=saved[name] end end
  return ok,why
 end
 -- A selection's order as one batch (K.bulk_encode; native_gate_ui_bulk_orders): the first ship's entry of a click opens
 -- the native hold, each ship's entry runs at once and marks where its events end; the next frame (S.spread_orders)
 -- closes it. nil when no batch is open now (the switch off, the hold refused): the waiting list as before.
 local bulk
 -- 1 when a batch is open (opened now or before), nil when none can be.
 function S.bulk_open()
  if bulk then return 1 end
  if not (p.bulk_orders and gate.ui_bulk_hold) or #spread>0 then return nil end
  if gate.ui_bulk_hold(1)~=1 then return nil end
  bulk={units={},tick=S.tick,before=gate.ui_bulk_count()}
  return 1
 end
 local function bulk_unit(fn,ship,...)
  if not S.bulk_open() then return nil end
  local ref=ctx.ref(ship)
  local results={pcall(fn,ship,...)}
  local count=gate.ui_bulk_count()
  local last=bulk.units[#bulk.units]
  if count<((last and last.last) or bulk.before) then bulk.broken=true end   -- the hold went out as it was (presentation/ui/menus/ui_bulk.h)
  bulk.units[#bulk.units+1]={last=count,ref=ref and K.hex2bin(ref) or nil}
  if not results[1] then error(results[2],0) end
  return results
 end
 -- The open batch goes out: one record in parts when two or more ships' orders are in it and it packs, else the held
 -- events as they are. Row UI_BULK_SENT.
 function S.bulk_close(tick)
  local b=bulk;bulk=nil
  if not b then return end
  local text=gate.ui_bulk_take()
  if not text then return end
  local events={}
  for op,hex,pred in text:gmatch('(%d+):(%x*):(%d*)') do events[#events+1]={op=tonumber(op),data=K.hex2bin(hex),pred=tonumber(pred)} end
  local why
  if b.broken then why='broken' elseif #b.units<2 then why='one_ship' end
  local record,counts
  if not why then record,counts=K.bulk_encode(events,b.units);if not record then why=counts end end
  local parts=0
  if not why then parts,why=gate.ui_bulk_commit(K.bin2hex(record));if parts==0 then why=why or 'commit' end end
  if parts==0 then
   local n=gate.ui_bulk_release()
   if why~='one_ship' then log('UI_BULK_SENT tick='..tostring(tick)..' as_is='..tostring(n)..' why='..tostring(why)..' ships='..#b.units) end
   return
  end
  log(string.format('UI_BULK_SENT tick=%s clicked=%s ships=%d events=%d bytes=%d parts=%d templates=%d repeats=%d raw=%d',tostring(tick),
   tostring(b.tick),#b.units,#events,#record,parts,counts.templates,counts.repeats,counts.raw))
 end
 -- One ship's unit: at once when nothing waits and its calls fit, else into the waiting list.
 local function spread_add(menu,name,fn,cost,ship,...)
  if #spread==0 then
   local done=bulk_unit(fn,ship,...)
   if done then return unpack(done,2,table.maxn(done)) end
  end
  if #spread==0 and send_room(cost) then return fn(ship,...) end
  if #spread>=K.SPREAD_MAX then
   log('UI_REPLAY_SPREAD tick='..tostring(S.tick)..' refused='..menu.name..'.'..name..' waiting='..#spread)
   S.tell_order('queue_full')
   return
  end
  local unit={n=select('#',...),ship=ship,fn=fn,menu=menu,cost=cost,...}
  if menu.name=='InteractMenu' then
   unit.switches={}
   for _,field in ipairs(K.SPREAD_SWITCHES) do unit.switches[field]=menu[field] end
  end
  if assign_scope and name=='orderAssignCommander' then unit.reset=true;quiet_resets=true end
  spread[#spread+1]=unit
 end
 local function spread_entry(menu,name,orig)
  return function(ship,...) return spread_add(menu,name,orig,K.spread_cost(menu.name,name,C,ship,...),ship,...) end
 end
 -- K.SPREAD_LOOPS: the entry runs with no selection (the target's part, the menu's close), then a unit per selected ship.
 local function spread_loop(menu,name,spec)
  return function(orig)
   return function(...)
    local ships=menu.selectedplayerships
    if not (spec.when(...) and type(ships)=='table' and #ships>0) then return orig(...) end
    local n,args=select('#',...),{...}
    local none={}
    menu.selectedplayerships=none
    local results={pcall(orig,...)}
    if menu.selectedplayerships==none then menu.selectedplayerships=ships end   -- still open: the menu's own list again
    local function body(ship,...) return spec.body(C,ship,...) end
    for _,ship in ipairs(ships) do spread_add(menu,name,body,K.SPREAD_COST,ship,unpack(args,1,n)) end
    if not results[1] then error(results[2],0) end
    return unpack(results,2,table.maxn(results))
   end
  end
 end
 -- Only entries the UI guard leaves open (S.unblocked; the build core adds its own later): a blocked one stays the probe's
 -- refusal. A re-arm (a new session in the same Lua state) finds its wrappers in the menu: it wraps the stock ones again.
 local function assign_wrapper(orig)
  return function(...)
   local was=assign_scope
   assign_scope=true
   S.bulk_open()   -- the loop's own resets come before the first ship's entry: held with the batch
   local results={pcall(orig,...)}
   assign_scope=was
   if not results[1] then error(results[2],0) end
   return unpack(results,2,table.maxn(results))
  end
 end
 function S.wrap_spread()
  if not (orders or queue) or not p.menus then return end
  for _,menu in ipairs(p.menus()) do
   local names=type(menu)=='table' and K.SPREAD[menu.name]
   if names then
    local done=S.spread_wrapped[menu] or {}
    S.spread_wrapped[menu]=done
    local stock=type(menu.x4lan_spread_stock)=='table' and menu.x4lan_spread_stock or {}
    menu.x4lan_spread_stock=stock
    local function wrap(name,make,always)
     if done[name] or not (always or S.unblocked[menu.name..'.'..name]) then return end
     local orig=stock[name] or menu[name]
     if type(orig)~='function' then return end
     done[name],stock[name]=true,orig
     menu[name]=make(orig)
    end
    for _,name in ipairs(names) do wrap(name,function(orig) return spread_entry(menu,name,orig) end) end
    if menu.name=='InteractMenu' then wrap('buttonAssignCommander',assign_wrapper) end
    for name,spec in pairs(K.SPREAD_LOOPS[menu.name] or {}) do wrap(name,spread_loop(menu,name,spec),spec.always) end
   end
  end
 end
 S.wrap_order_remove=S.wrap_spread   -- its name before 11 Dec
 function S.spread_waiting() return #spread end
 function S.spread_orders(tick)
  S.bulk_close(tick)
  if #spread==0 then return end
  while #spread>0 and send_room(spread[1].cost) do
   if p.present and (p.own_slot or 1)>=2 and not p.present(true) then return end
   local unit=table.remove(spread,1)
   if p.local_mark then p.local_mark(0) end
   local ok,why=unit_run(unit)
   if p.local_mark then p.local_mark(1) end
   if p.present and (p.own_slot or 1)>=2 then p.present(false) end
   spread_sent=spread_sent+1
   if not ok then log('UI_REPLAY_SPREAD tick='..tick..' error='..tostring(why)) end
  end
  if #spread==0 then log('UI_REPLAY_SPREAD tick='..tick..' ships='..spread_sent);spread_sent=0 end
 end
 -- A refused call of the queue op while an Assign batch waits: the click's own loop reset of a ship whose unit repeats it.
 function S.spread_quiet(what,why)
  return quiet_resets and what=='queue' and why=='queue_full'
 end
 function S.spread_settle() if #spread==0 then quiet_resets=false end end
 -- A slot 2..N got up: the dock menu open on its client closes. X4's stand-up of its own player raises the UI event
 -- playerGetUp (0x716e20), which the open dock menu answers with its close (menu_docked.lua); a slot's stand-up does not
 -- run that. Until 6 Dec the probe closed it in its canonical frame, where the helper's close asked whether PLAYER 1's
 -- ship is docked: with player 1 in flight it opened the HUD's top level menu for a player 2 on foot (3 of 5 docked
 -- stand-ups of the user's game, the row TopLevelMenu/ one tick after FOOT_AVATAR_WALK), and the close's MD event
 -- (DockedMenu menu_close) ran on that client alone instead of going out with its input. Now the menu's own close runs
 -- where a person's does: in the client's presentation scope (a walking slot occupies no ship: no menu follows),
 -- outside the probe's mark (the event is captured and runs on every client). Row UI_REPLAY_GETUP when it closed one.
 local getup_was=false
 local function getup_watch(tick)
  if (p.own_slot or 1)<2 or not p.present or not gate.pilot_foot_walking then return end
  local walks=gate.pilot_foot_walking(p.own_slot)==1
  if walks==getup_was then return end
  if not walks then getup_was=false;return end
  if not p.present(true) then return end   -- not presenting now: at the next tick that is
  getup_was=true
  if p.local_mark then p.local_mark(0) end
  local did
  for _,menu in ipairs(type(env.Menus)=='table' and env.Menus or {}) do
   if type(menu)=='table' and menu.name=='DockedMenu' and menu.shown and type(menu.close)=='function' then
    local closed,why=pcall(menu.close)
    did=closed and 'closed' or 'error:'..tostring(why)
   end
  end
  if p.local_mark then p.local_mark(1) end
  p.present(false)
  if did then log('UI_REPLAY_GETUP tick='..tick..' slot='..tostring(p.own_slot)..' '..did) end
 end
 S.getup_watch=getup_watch
 -- A slot 2..N at a secondary post of its ship (the gunner's and the other consoles, players/on_foot/pilot_foot_slots.h): X4 opens
 -- its docked menu for its own player only (menu_docked.lua and helper.lua: a control post other than "pilotcontrol" is a
 -- secondary post, as docked), so on a client of slot 2..N it never came for that slot's own post. The client opens it
 -- itself in its presentation scope at the tick its own post becomes a secondary one (core.docked_menu passes it: its own),
 -- and closes it at the tick the slot leaves the post (X4's playerGetUp closes it for its own player only). Presentation
 -- only. Row UI_REPLAY_POST.
 local post_was
 local function post_watch(tick)
  if not p.own_post or (p.own_slot or 1)<2 or not p.present then return end
  if not p.present(true) then return end
  if p.local_mark then p.local_mark(0) end
  local ok,post=pcall(p.own_post)
  local secondary=ok and post~='' and post~='pilotcontrol'
  local did
  if ok and secondary and not post_was then
   local opened,why=pcall(env.OpenMenu,'DockedMenu',{0,0},nil)
   did=opened and 'opened' or 'error:'..tostring(why)
  elseif ok and not secondary and post_was then
   did='left'
   for _,menu in ipairs(type(env.Menus)=='table' and env.Menus or {}) do
    if type(menu)=='table' and menu.name=='DockedMenu' and menu.frame and type(menu.close)=='function' then
     local closed,why=pcall(menu.close)
     did=closed and 'closed' or 'error:'..tostring(why)
    end
   end
  end
  if p.local_mark then p.local_mark(1) end
  p.present(false)
  if did then log('UI_REPLAY_POST tick='..tick..' slot='..tostring(p.own_slot)..' post='..tostring(post)..' '..did) end
  if ok then post_was=secondary end
 end
 S.post_watch=post_watch
 -- The menu X4 opens when it seats its player at a ship's controls, for a slot 2..N on its own client. X4's seating
 -- (0x716670 -> 0x70dc50) ends by opening a menu by name: "DockedMenu" (the dock menu with its Undock) for a docked ship,
 -- else "TopLevelMenu"; a slot's seat does not run it (players/slots/pilot_death.h's menu= counts none), so on its client
 -- neither came until another menu closed (the menu helper's close asks the same question and opens the same menu):
 --   docked     the user's game of 6 Dec (run 185313): player 2 sat down five times in its docked ship, no dock menu
 --              at any of them until it opened and closed the map. Here X4's own question at that open is kept: over the
 --              HUD's top level menu, not over another menu, not while undocking.
 --   in flight  that day's report of the whole HUD gone after a suit exit until the map opened and closed. That this
 --              menu is what brings the HUD back is inferred, not seen live.
 -- The client opens it SEAT_SETTLE ticks after the ship its own player occupies changed (from none: a sit-down), in its
 -- presentation scope; not at a secondary post (post_watch), not over a menu on the screen (its close opens it). At the
 -- session's first reading, a start or a load in the seat, only the dock menu (X4's own start asks about player 1's
 -- ship, menu_docked.lua onGamePlanChange). Presentation only. Row UI_REPLAY_SEAT.
 local SEAT_SETTLE=15
 local seat_was,seat_due,seat_first
 -- The menu on the screen that the seat's menu stays away from; the HUD's own top level menu is none for the dock menu.
 local function seat_menu(docked)
  for _,menu in ipairs(type(env.Menus)=='table' and env.Menus or {}) do
   if type(menu)=='table' and menu.shown and not menu.minimized and not (docked and menu.name=='TopLevelMenu') then return tostring(menu.name) end
  end
 end
 local function seat_open()
  local okd,docked=pcall(p.own_docked or function() return false end)
  local okp,post=pcall(p.own_post or function() return '' end)
  if not okd or docked==nil then return 'unread' end
  if not okp or (post~='' and post~='pilotcontrol') then return 'post' end
  if seat_first and not docked then return nil end
  if docked and type(env.Helper)=='table' and env.Helper.isPlayerUndocking then return 'undocking' end
  local open=seat_menu(docked)
  if open then return 'menu:'..open end
  local name=docked and 'DockedMenu' or 'TopLevelMenu'
  local opened,why=pcall(env.OpenMenu,name,{0,0},nil)
  return opened and 'opened:'..name or 'error:'..tostring(why)
 end
 -- The chair click can succeed with no target label. The native hint is local to the
 -- latest camera pick and validates the same pilot position, owner, occupant and reach.
 -- Give X4's own displayed action priority. A sustained aim gets one short info line.
 -- OFF by default (owner 18 Dec, 0.27.2 live report): a player 2..N back at the captain's chair gets exactly what
 -- player 1 gets, X4's own soft target and 'Take Command of Ship' label and its click, never an info line of ours
 -- (the hint fired where X4 shows nothing: aimed from beyond X4's own reach, or an own NPC pilot in the chair).
 -- Kept only behind the test switch native_gate_ui_seat_banner=true; S.seat_banners counts the lines shown
 -- (UI_REPLAY_STATUS seat_banner=, 0 in every game).
 S.seat_banners=0
 local hint_seen,hint_shown
 if gate.ui_compslot_seat_hint and p.seat_banner then
  pcall(ffi.cdef,'typedef struct { uint32_t messageID; bool obstructed; } CrosshairMessage;')
  pcall(ffi.cdef,'CrosshairMessage GetCurrentCrosshairMessage();')
 end
 local function seat_hint(tick)
  if gate.ui_compslot_seat_hint()~=1 then return end
  local held=hint_seen and tick-hint_seen<10
  hint_seen=tick
  if held or (hint_shown and tick-hint_shown<60) or seat_menu(true) or (env.X4LAN_CHAT and env.X4LAN_CHAT.input) then return end
  local m=C.GetCurrentCrosshairMessage()
  if m and m.messageID~=0 then
   local _,possible,_,_,_,_,displayed=env.GetActionInfo(m.messageID)
   if m.obstructed or (possible and displayed~=false and displayed~=0) then return end
  end
  -- NO BANNERS (owner 19 Dec 2026 12:10): the line of the test switch goes to the log only (UI_SEAT_HINT below)
  S.seat_banners=S.seat_banners+1
  hint_shown=tick
  log('UI_SEAT_HINT tick='..tick..' slot='..p.own_slot)
 end
 -- The menus X4 opened at the load for player 1's ship, asked again for this client's own slot. X4's dock menu and its
 -- top level bar each decide once, at the first change to the cockpit view after a load (menu_docked.lua and
 -- menu_toplevel.lua onGamePlanChange), which menu the player's ship gets; on a client of slot 2..N that change comes
 -- before the slot is seated, so the question was answered for player 1's ship: a dock menu open for PLAYER 1's ship
 -- (its Trade, Repair, Refit and Undock acted on that ship) until player k stood up and sat again (a docked save
 -- continued, 13 Dec, row menu_look ship=<player 1's> own=false), or the top level bar over a docked ship of player k.
 -- At the first seat of the load on this client (SEAT_SETTLE after it), in its presentation scope: a dock menu open for
 -- another ship is closed (the menu helper's close then opens the top level bar for an undocked own ship, as at any
 -- close), a top level bar over an own docked ship or secondary post is closed, and X4's own activation check
 -- (menu_docked.lua checkActivation: docked or at a secondary post) opens the dock menu for the slot's own ship.
 -- Row UI_LOAD_RESHOW slot= had=<the dock menu's ship|top|none> own=<ship> did=reshown|opened|closed|kept.
 local reshow_done
 local function id_text(v)
  if type(v)=='number' then return string.format('%.0f',v) end
  return (tostring(v):gsub('ULL$',''))
 end
 local function load_reshow(ship)
  local okd,docked=pcall(p.own_docked or function() return false end)
  local okp,post=pcall(p.own_post or function() return '' end)
  local want=(okd and docked==true) or (okp and post~='' and post~='pilotcontrol')
  local dock,shown_dock,shown_top,other
  for _,menu in ipairs(type(env.Menus)=='table' and env.Menus or {}) do
   if type(menu)=='table' and menu.name=='DockedMenu' then
    dock=menu
    if menu.shown then shown_dock=menu end
   elseif type(menu)=='table' and menu.name=='TopLevelMenu' and menu.shown then shown_top=menu
   elseif type(menu)=='table' and menu.shown and not menu.minimized then other=true end
  end
  local had,closed='none'
  -- another menu on the screen (its close asks the question itself) or an undock under way: the seat's own rules
  if (other and not shown_dock) or (want and type(env.Helper)=='table' and env.Helper.isPlayerUndocking) then return had,'kept' end
  if shown_dock then
   had=id_text(shown_dock.currentplayership)
   if had==ship then return had,'kept' end
   if type(shown_dock.close)~='function' then return had,'error:no_close' end
   local ok,why=pcall(shown_dock.close)
   if not ok then return had,'error:'..tostring(why) end
   closed=true
  elseif shown_top then
   had='top'
   if not want then return had,'kept' end
   if type(shown_top.close)~='function' then return had,'error:no_close' end
   local ok,why=pcall(shown_top.close)
   if not ok then return had,'error:'..tostring(why) end
  elseif not want then return had,'kept' end
  if not want then return had,'closed' end
  if not dock or type(dock.checkActivation)~='function' then return had,'error:no_check' end
  local ok,why=pcall(dock.checkActivation)
  if not ok then return had,'error:'..tostring(why) end
  return had,closed and 'reshown' or 'opened'
 end
 local function seat_watch(tick)
  if not p.own_ship or (p.own_slot or 1)<2 or not p.present then return end
  if not p.present(true) then return end
  if p.local_mark then p.local_mark(0) end
  local ok,ship=pcall(p.own_ship)
  local did
  if ok then
   if ship=='0' then seat_due=nil
   elseif ship~=seat_was then seat_due,seat_first=tick+SEAT_SETTLE,seat_was==nil end
   if ship=='0' and gate.ui_compslot_seat_hint and p.seat_banner then pcall(seat_hint,tick) end
   seat_was=ship
   if seat_due and tick>=seat_due then
    seat_due=nil
    local reshow
    if not reshow_done then
     reshow_done=true
     local had
     had,reshow=load_reshow(ship)
     log('UI_LOAD_RESHOW tick='..tick..' slot='..tostring(p.own_slot)..' had='..had..' own='..tostring(ship)..' did='..reshow)
    end
    if reshow==nil or reshow=='kept' or reshow:find('^error') then did=seat_open() end
   end
  end
  if p.local_mark then p.local_mark(1) end
  p.present(false)
  if did then log('UI_REPLAY_SEAT tick='..tick..' slot='..tostring(p.own_slot)..' ship='..tostring(ship)..' '..did) end
 end
 S.seat_watch=seat_watch
 -- The ships that protect this client's own player's ship drawn in the player's own colour on this client only
 -- (native_gate_escort_present, p.escort; presentation/render/escort_present.h colours the HUD's targets, the target monitor and
 -- the map's and the radar's icons): the list the ProtectShip orders keep on this player's entity ($X4LAN_Escorts,
 -- native_gate_player_escort.xml), the ships of it that still exist, handed to the gate whenever it changes; the map's
 -- lists and its info header take the player's colour for them too (its own two colour functions, wrapped once).
 -- Presentation only: nothing here goes to the simulation. Row ESCORT_PRESENT_SET when the set changes.
 local escort_keys,escort_text,escort_row={},'',nil
 local function escort_key(id)
  local text=tostring(id):gsub('ULL$','')
  if text:match('^%d+$') then return text end
  local ok,value=pcall(env.ConvertStringTo64Bit,tostring(id))
  return ok and (tostring(value):gsub('ULL$','')) or text
 end
 local function escort_map()
  local map
  for _,menu in ipairs(type(env.Menus)=='table' and env.Menus or {}) do if type(menu)=='table' and menu.name=='MapMenu' then map=menu end end
  if not map or map.x4lan_escort_wrapped or type(map.getContainerNameAndColors)~='function' or type(map.getObjectColor)~='function' then return end
  local list,info=map.getContainerNameAndColors,map.getObjectColor
  map.x4lan_escort_wrapped=true
  map.getContainerNameAndColors=function(container,...)
   local r=(function(...) return {n=select('#',...),...} end)(list(container,...))   -- LuaJIT has no table.pack
   if r[2]~=nil and escort_keys[escort_key(container)] and map.holomapcolor and map.holomapcolor.playercolor then r[2]=map.holomapcolor.playercolor end
   return unpack(r,1,r.n)
  end
  map.getObjectColor=function(object,...)
   local colour=info(object,...)
   if escort_keys[escort_key(object)] and map.holomapcolor and map.holomapcolor.playercolor then return map.holomapcolor.playercolor end
   return colour
  end
 end
 function S.escort(tick)
  local e=p.escort
  if not e or tick<e.first or (tick-e.first)%e.every~=0 then return end
  escort_map()
  local player=e.player()
  local ok,list=pcall(function() return player and env.GetNPCBlackboard(player,'$X4LAN_Escorts') end)
  local ids,keys={},{}
  if ok and type(list)=='table' then
   for _,ship in ipairs(list) do
    local alive=pcall(env.IsValidComponent,ship) and env.IsValidComponent(ship)
    local key=alive and escort_key(ship)
    if key and not keys[key] and #ids<16 then keys[key]=true;ids[#ids+1]=key end
   end
  end
  local text=table.concat(ids,',')
  if text==escort_text then return end
  local set=gate.escort_present_set(text)
  if set==1 then escort_text=text;escort_keys=keys end
  local row=' slot='..tostring(p.own_slot)..' ships='..(text~='' and text or '-')..' set='..tostring(set)
  if row~=escort_row then escort_row=row;log('ESCORT_PRESENT_SET tick='..tick..row) end   -- a refusal once, not every half second
 end
 -- Every other player in its own colour on this client (native_gate_player_colours, p.colours; players/player_colours.h
 -- colours the HUD's target brackets, the radar's and the map's icons): every half second the objects of every other slot
 -- (p.colours.objects(k): its ship, the ship its player is in, its player entity, its stand-in figure) with its player's
 -- colour (p.colours.code(k): what /color gave it, else the slot's own), and the ships those command (p.colours.fleet(k))
 -- with that colour's tint, handed to the gate whenever the set changes; this
 -- client's own player's objects never (they stay as X4 draws the player's own). The map's lists and its info header
 -- take the same colours (its own two colour functions, wrapped once). Presentation only. Row PLAYER_COLOURS_SET.
 local colour_codes,colour_text,colour_row={},nil,nil
 local function colour_of(base,code)
  local c=p.colours and p.colours.list and p.colours.list[code]
  if not c or type(base)~='table' then return nil end
  local t={}
  for key,value in pairs(base) do t[key]=value end
  t.r,t.g,t.b=c.r,c.g,c.b
  return t
 end
 local function colour_map()
  local map
  for _,menu in ipairs(type(env.Menus)=='table' and env.Menus or {}) do if type(menu)=='table' and menu.name=='MapMenu' then map=menu end end
  if not map or map.x4lan_colours_wrapped or type(map.getContainerNameAndColors)~='function' or type(map.getObjectColor)~='function' then return end
  local list,info=map.getContainerNameAndColors,map.getObjectColor
  map.x4lan_colours_wrapped=true
  map.getContainerNameAndColors=function(container,...)
   local r=(function(...) return {n=select('#',...),...} end)(list(container,...))   -- LuaJIT has no table.pack
   local code=colour_codes[escort_key(container)]
   local c=code and r[2]~=nil and colour_of(map.holomapcolor and map.holomapcolor.playercolor or r[2],code)
   if c then r[2]=c end
   return unpack(r,1,r.n)
  end
  map.getObjectColor=function(object,...)
   local colour=info(object,...)
   local code=colour_codes[escort_key(object)]
   return code and colour_of(map.holomapcolor and map.holomapcolor.playercolor or colour,code) or colour
  end
 end
 function S.player_colours(tick)
  local c=p.colours
  if not c or tick<c.first or (tick-c.first)%c.every~=0 then return end
  colour_map()
  local entries,codes,counts,mine={},{},{},{}
  local own=p.own_slot or 1
  local function code_of(k)
   local v=c.code and c.code(k)
   return type(v)=='number' and v>=1 and v<=K.PLAYER_COLOURS and v or k
  end
  do   -- this client's own player's objects stay X4's, also where another player's ship commands them
   local ok,list=pcall(c.objects,own)
   if ok and type(list)=='table' then for _,id in ipairs(list) do mine[escort_key(id)]=true end end
  end
  local function add(id,code)
   if id==nil or #entries>=K.PLAYER_COLOURS_MAX then return end
   local key=escort_key(id)
   if not key:match('^%d+$') or key=='0' or codes[key] or mine[key] then return end
   codes[key]=code;entries[#entries+1]=key..':'..code;counts[code]=(counts[code] or 0)+1
  end
  for k=1,p.slots or 1 do   -- the players' own objects first: a player's ship stays its player's colour when another's ship commands it
   if k~=own then local ok,list=pcall(c.objects,k);if ok and type(list)=='table' then for _,id in ipairs(list) do add(id,code_of(k)) end end end
  end
  for k=1,p.slots or 1 do
   if k~=own and c.fleet then local ok,list=pcall(c.fleet,k);if ok and type(list)=='table' then for _,id in ipairs(list) do add(id,K.PLAYER_COLOURS+code_of(k)) end end end
  end
  local text=table.concat(entries,',')
  if text==colour_text then return end
  local set=gate.player_colours_set(text)
  if set==1 then colour_text=text;colour_codes=codes end
  local parts={}
  for code=1,2*K.PLAYER_COLOURS do if counts[code] then parts[#parts+1]=code..'='..counts[code] end end
  local row=' slot='..tostring(own)..' objects='..#entries..' codes='..(#parts>0 and table.concat(parts,',') or '-')..' set='..tostring(set)
  if row~=colour_row then colour_row=row;log('PLAYER_COLOURS_SET tick='..tick..row..' ids='..(text~='' and text or '-')) end
 end
 -- Test console (native_gate_ui_replay_console, default off): p.console() loads a Lua file of this client that the
 -- person at the test rig rewrites while the session runs: `return {n=NUMBER, run=function(tools,S) ... end}`. A
 -- number above the last one seen runs once, where a scripted op runs: as a person's click (not the probe's own
 -- frame), in the presentation scope. One client only, so it may read anything but must change the game only through
 -- the stock entries, which are captured and replayed like a click's. Row UI_REPLAY_CONSOLE.
 local console_seen=0
 local function run_console(tick)
  if not p.console or tick%3~=0 then return end
  local loaded,cmd=pcall(p.console)
  if not loaded or type(cmd)~='table' or type(cmd.n)~='number' or cmd.n<=console_seen or type(cmd.run)~='function' then return end
  console_seen=cmd.n
  if p.local_mark and not cmd.canonical then p.local_mark(0) end
  local scoped=not cmd.unscoped and p.present and p.present(true) or false
  local ok,result=pcall(cmd.run,p.console_tools,S)
  if scoped then p.present(false) end
  if p.local_mark and not cmd.canonical then p.local_mark(1) end
  log(string.format('UI_REPLAY_CONSOLE tick=%d n=%d ok=%s result=%s',tick,cmd.n,tostring(ok),tostring(result)))
 end
 -- Test protection (native_gate_ui_replay_min_hull): every slot ship keeps at least this hull percentage, set by MD
 -- on every client at the same tick (the fleet's tick), so the missile run's hits do not end the player's ship.
 local protected=false
 local function protect(tick)
  if protected or not p.min_hull or tick<(p.fleet_tick or 0) then return end
  protected=true
  for slot=1,p.slots or 0 do
   env.AddUITriggeredEvent('X4LAN_UiReplay','MinHull',{ship=p.slot_lua(slot),hull=p.min_hull})
  end
  log('UI_REPLAY_MIN_HULL tick='..tick..' slots='..tostring(p.slots or 0)..' hull='..p.min_hull)
 end
 -- The test fleet: `player` ships, as the stock UI needs them, from the same tick on every client; their queues
 -- join the receipt, so an order that reached one client only shows at once.
 local fleet=p.fleet or {}
 local fleet_owned=false
 local function fleet_rows(tick)
  if #fleet==0 then return '' end
  if not fleet_owned and tick>=(p.fleet_tick or 0) then
   fleet_owned=true
   for _,saved in ipairs(fleet) do
    env.AddUITriggeredEvent('X4LAN_UiReplay','Own',{ship=p.saved_lua(saved)})
   end
  end
  local rows={}
  for _,saved in ipairs(fleet) do rows[#rows+1]=saved..':'..tostring(p.queue_of(saved)) end
  local text=table.concat(rows,',')
  if tick%30==0 then log('UI_REPLAY_FLEET tick='..tick..' '..text) end
  return '|UIFLEET_1:'..text
 end
 -- The UI guard (p.guard: armed): what it refused since the last frame, one row each, and an info line for the person at
 -- most every K.GUARD_NOTICE_TICKS ticks (p.notify: a stock UI call, nothing of the world). The native rows are
 -- tick:name:group:verdict:args (verdict refused, or ui_only for a UI-only AddUITriggeredEvent it let run; args '-' or
 -- the events call's screen/control or signal).
 local notice_at
 local function guard_frame(tick)
  if not p.guard then return end
  local rows=gate.ui_guard_refusals()
  if rows then
   local last
   for at,name,group,verdict,args in rows:gmatch('(%d+):([%w_]+):(%a+):([%a_]+):([^,]*)') do
    local named=args~='-' and ' args='..args or ''
    if verdict=='ui_only' then log('UI_GUARD_PASSED tick='..at..' op='..name..' group='..group..named..' why=ui_only')
    else
     local quiet=K.GUARD_QUIET[name] or group=='mods'   -- args: the mod's folder and the file that called; the log only
     log('UI_GUARD_REFUSED tick='..at..' op='..name..' group='..group..named..(quiet and ' quiet=1' or ''))
     if not quiet then last=name end
     if name=='TriggerAutosave' then
      -- The question before a tutorial waits for that save: the next one of the session's own would start the tutorial.
      for _,menu in ipairs(p.env and type(p.env.Menus)=='table' and p.env.Menus or {}) do
       if type(menu)=='table' and menu.name=='UserQuestionMenu' then menu.saveTriggered=nil end
      end
     end
    end
   end
   if last and p.notify and (not notice_at or tick-notice_at>=K.GUARD_NOTICE_TICKS) then
    notice_at=tick
    local words,seated=K.refused_text(p,last)
    pcall(p.notify,words)
    S.say(seated and words or 'That is not shared between the players yet: nothing happened.')
   end
  end
  if tick%120==0 then log('UI_GUARD_STATUS tick='..tick..' '..tostring(gate.ui_guard_status())) end
 end
 -- Missions and conversations: what the guard's hook captured (one row each), the managers as they change, the status,
 -- and the receipt's part (offers; the conversation manager's state): what took on one client only differs at once.
 local function missions_frame(tick)
  if not (missions or conversation) or not gate.ui_missions_frame then return '' end
  local rows=gate.ui_missions_rows()
  if rows then
   for at,op,name,id in rows:gmatch('(%d+):(%d+):([%w_]+):(%d+)') do
    log('UI_MISSIONS_CAPTURED tick='..at..' what='..name..' id='..id..' op='..op..' via=native')
   end
  end
  local state=not (S.looks_rest and S.looks_rest(tick,1)) and gate.ui_missions_state()   -- log only: with X4MP_V3_PROBE part 4 every fourth step
  if state then
   if p.active_mission then local ok,active=pcall(p.active_mission);state=state..' active='..(ok and tostring(active) or '?') end
   if state~=S.missions_state then S.missions_state=state;log('UI_MISSIONS_STATE tick='..tick..' '..state) end
  end
  if tick%120==0 then log('UI_MISSIONS_STATUS tick='..tick..' '..tostring(gate.ui_missions_status())) end
  local part=gate.ui_missions_frame()
  return part and '|'..part or ''
 end
 -- A player 2..N's own mode sounds (0.23.0 report, 1 Dec). Player 1's travel drive, scan mode and long-range scan
 -- start and end through md/modes.xml, which plays their UI sounds (and tints the cockpit) on player 1's screen only
 -- (players/missions/mission_owners.h); a player 2..N's modes are set by the UI replay's adapter without MD, so its own client
 -- heard nothing. Here this client plays its own slot's mode sounds as md/modes.xml names them, when the receipt's
 -- activity of its slot changes (the same on every client; only the client of that slot plays them). Presentation
 -- only: PlaySound on this PC, nothing shared. Row UI_MODE_SOUND.
 K.MODE_SOUNDS={[1]={'ui_modes_travel_on','ui_modes_travel_off'},[2]={'ui_modes_scan_long_on','ui_modes_scan_long_off'},
  [3]={'ui_modes_scan_on','ui_modes_scan_off'}}
 function S.mode_sounds(tick,slots)
  local k=tonumber(p.own_slot)
  if not k or k<2 then return end
  local n,now,host=0,nil,nil
  for entry in tostring(slots):gmatch('[^,]+') do
   n=n+1
   if n==1 then host=tonumber(entry:match('^(%d+)/')) end
   if n==k then now=tonumber(entry:match('^(%d+)/')) end
  end
  if not now then return end
  local was=S.own_activity
  S.own_activity=now
  if was==now then return end
  -- A continued save can load player 1's cockpit colour on every screen before
  -- the first receipt. Initialise a guest's display silently, once. A target
  -- change or a later switch on another player's ship is not a mode change here.
  if was==nil then
   if gate.mode_tint and (K.MODE_SOUNDS[host] or K.MODE_SOUNDS[now]) then
    local tint=K.MODE_SOUNDS[now] and now or 0
    local ok,done=pcall(gate.mode_tint,tint)
    log('UI_MODE_TINT tick='..tick..' slot='..k..' activity=load>'..now..' tint='..tint..' done='..tostring(ok and done==1))
   end
   if gate.hud_event then
    local ok,done=pcall(gate.hud_event,3)
    log('UI_HUD_EVENT tick='..tick..' slot='..k..' why=activity event=activity activity=load>'..now..' done='..tostring(ok and done==1))
   end
   return
  end
  local play=p.env and p.env.PlaySound
  local off=K.MODE_SOUNDS[was] and K.MODE_SOUNDS[was][2]
  local on=K.MODE_SOUNDS[now] and K.MODE_SOUNDS[now][1]
  for _,sound in ipairs({off or false,on or false}) do
   if sound then
    local ok=play and pcall(play,sound)
    log('UI_MODE_SOUND tick='..tick..' slot='..k..' activity='..was..'>'..now..' sound='..sound..' played='..tostring(ok and true or false))
   end
  end
  -- ...and its cockpit tint (3 Dec, "the orange UI effect doesn't appear for player 2"): the mode's colour, or X4's reset
  -- when its last mode ends (presentation/ui/mode_tint.h; this client's screen only). Row UI_MODE_TINT.
  local tint=K.MODE_SOUNDS[now] and now or (K.MODE_SOUNDS[was] and 0 or nil)
  if tint and gate.mode_tint then
   local ok,done=pcall(gate.mode_tint,tint)
   log('UI_MODE_TINT tick='..tick..' slot='..k..' activity='..was..'>'..now..' tint='..tint..' done='..tostring(ok and done==1))
  end
  if gate.hud_event then
   local ok,done=pcall(gate.hud_event,3)
   log('UI_HUD_EVENT tick='..tick..' slot='..k..' why=activity event=activity activity='..was..'>'..now..' done='..tostring(ok and done==1))
  end
 end
 -- The wing keys (presentation/ui/menus/ui_compslot/c_kept_wing.h): the ships that follow this player's own attack its
 -- target (1) or go back to their places (2), by a signal every client carries out (MD WingKey). Without such a ship, or
 -- without a target to attack, only X4's 'not possible' sound here. The signal's name is the row's what.
 function S.wing_key(tick,which)
  local signal=which==1 and 'x4lan_wing_attack' or 'x4lan_wing_resume'
  local ok,result=S.click(function()
   for _,line in ipairs({'UniverseID GetPlayerControlledShipID(void);','UniverseID GetPlayerGalaxyID(void);'}) do pcall(ffi.cdef,line) end
   local ship=ffi.C.GetPlayerControlledShipID()   -- the ship this player flies: a passenger has no wing to order (X4's cue: player.controlled)
   if ship==0 then return 'no_ship' end
   local wing=env.GetSubordinates(env.ConvertStringToLuaID(tostring(ship)))
   if type(wing)~='table' or #wing==0 then return 'no_wing' end
   local target=which==1 and env.GetPlayerTarget() or nil
   if which==1 and not target then return 'no_target' end
   local galaxy=env.ConvertStringToLuaID(tostring(ffi.C.GetPlayerGalaxyID()))
   if target then env.SignalObject(galaxy,signal,target) else env.SignalObject(galaxy,signal) end
   return 'asked ships='..#wing
  end)
  if not ok or tostring(result):find('^no_') then pcall(function() env.PlaySound('ui_interaction_not_possible') end) end
  log('UI_WING_KEY tick='..tostring(tick)..' what='..signal..' result='..tostring(result):gsub('%s+','_'))
 end
 -- A person clicked on foot (presentation/ui/menus/ui_compslot.h, talk): the conversation X4's own click starts, as this player's. A
 -- player's stand-in figure (native_gate_ui_replay.xml, cue Avatar) has nothing to say.
 function S.talk_click(tick)
  local person,wing,place
  if gate.ui_compslot_talk then person,wing,place=gate.ui_compslot_talk() end
  if wing==1 or wing==2 then S.wing_key(tick,wing) end
  -- A teleport key (ui_compslot/c_kept_teleport.h; X4 has said yes): the way of the map menu's Teleport.
  if place then
   local ok,why=false,'no_teleport'
   if S.teleport then ok,why=S.click(function() S.teleport.request(env.ConvertStringTo64Bit(place)) end) end
   log('UI_TELEPORT_KEY tick='..tostring(tick)..' target='..place..' result='..(ok and 'asked' or tostring(why)))
  end
  if not person then return end
  local result='no_conversations'
  if conversation then
   local actor=env.ConvertStringToLuaID(person)
   local okm,macro=pcall(env.GetComponentData,actor,'macro')
   if okm and type(macro)=='string' and macro:find('^x4lan_figure_') then result='figure'
   else
    local ok,why=S.click(function() return env.StartConversationFromMenu('default',actor) end)
    result=ok and 'asked' or tostring(why)
   end
  end
  log('UI_TALK tick='..tostring(tick)..' person='..person..' result='..result)
 end
 -- Shift+D on foot normally goes directly to the slot's own docked ship. If there
 -- was no direct trip, let the stock menu list the ships in this walker's container.
 -- The replayed key only schedules this UI on its owner's client. The menu's choice
 -- uses the existing, shared platform teleport without granting flight control.
 function S.fast_travel(tick)
  local slot=p.own_slot or 1
  if slot<2 or not p.compslot or not gate.ui_compslot_picker or gate.ui_compslot_picker()~=1 then return end
  local ok,result=S.click(function()
   if gate.pilot_foot_walking(slot)~=1 then return 'seated' end
   for _,menu in ipairs(p.menus and p.menus() or {}) do
    if menu.name=='PlatformUndockMenu' and menu.shown then return 'shown' end
   end
   if not env.GetPlayerContextByClass('container') then return 'no_container' end
   local open=env.X4LAN_OPEN_MENU_STOCK or env.OpenMenu
   open('PlatformUndockMenu',{0,0},nil)
   return 'opened'
  end,true)
  log('UI_FAST_TRAVEL tick='..tick..' slot='..slot..' result='..tostring(result))
  if (not ok or result=='no_container') and p.notify then pcall(p.notify,'Fast travel unavailable here.') end
 end
 -- The station commands use the same local call and capture as the menus. A chat edit can end
 -- outside the frame, so read the actual player and the room once, on the next UI frame.
 function S.station_chat(chat,tools)
  local pending
  function chat.station_command(command)
   if pending or (command~='talk' and command~='transporter') then return false,'busy' end
   pending=command
   return true,command
  end
  function S.station_frame(tick)
   if not pending then return end
   local command=pending
   pending=nil
   local ok,why=S.click(function()
    if chat.input then return 'Close chat before using a station action.' end
    if command=='talk' and not conversation then return 'Conversations are unavailable.' end
    return K.station_action(tools,command)
   end,p.own_slot~=1)
   log('UI_STATION_ACTION tick='..tick..' slot='..p.own_slot..' command='..command..' ok='..tostring(ok and not why)..' result='..tostring(why or 'asked'))
   if not ok or why then chat.notice(ok and why or 'Station action unavailable. Try again on foot.') end
  end
 end
 -- The module's part of the probe's frame; the receipt joins the pilot receipt.
 function S.frame(tick)
  S.tick=tick
  S.companies.keep()   -- before this step's events: a ship sold by one of them still had its company here
  -- S.light (X4MP_PIPE_CHECKS part 16): after the session's first 60 frames the other cores look for menus to wrap, and
  -- the faction part reads its response row (log only), every 15 steps, as the block below does.
  S.frames=(S.frames or 0)+1
  S.wraps_idle=S.light and S.frames>60 and tick%15~=0
  if S.wraps_idle then S.light_steps=(S.light_steps or 0)+1 end
  if tick<=60 or tick%15==0 then
   if S.wrap_hire_menus then S.wrap_hire_menus() end   -- the conversation family's hire scope, once each menu exists
   if p.previews~=true and p.menus and not S.preview_icon then   -- the Encyclopedia's icon in its preview's place (K.previews_off)
    S.preview_icon=K.preview_menus(p.menus)
    if S.preview_icon then log('UI_PREVIEW_ICON menu=EncyclopediaMenu') end
   end
   if events and p.menus and (p.galaxy or p.offers) and not S.article_page then   -- the timeline's voiced articles are every PC's (K.article_page)
    S.article_page=K.article_page(p.menus,env,p.own_slot,p.galaxy or (p.offers and p.offers.galaxy),log)
    if S.article_page then log('UI_ARTICLE_PAGE menu=TimelineMenu') end
   end
   if S.other_ship then S.other_ship.wrap() end   -- another player's ship greyed out in the menus, once each menu exists
   S.wrap_spread()
   if S.order_drag then S.order_drag.wrap() end
   if S.course_menus then S.course_menus.wrap() end   -- Plot course to a place: the menus' toggle as X4 has it
   if S.order_page then S.order_page.wrap() end   -- the map's orders page across the input delay
  end
  S.apply(tick)
  if S.split then S.split('u_apply') end
  if S.mod_options then S.mod_options.frame(tick) end
  if S.mod_answers then S.mod_answers.frame(tick) end
  if S.menus then S.menus.frame(tick) end
  S.talk_click(tick)
  S.fast_travel(tick)
  if S.teleport then S.teleport.frame(tick) end
  if S.station_frame then S.station_frame(tick) end
  if S.split then S.split('u_talk') end
  protect(tick)
  run_script(tick)
  run_console(tick)
  S.spread_orders(tick)
  if S.split then S.split('u_script') end
  undock_watch(tick)
  hud_watch(tick)
  getup_watch(tick)
  post_watch(tick)
  seat_watch(tick)
  S.escort(tick)
  S.player_colours(tick)
  if S.split then S.split('u_watch') end
  guard_frame(tick)
  if S.split then S.split('u_guard') end
  local refusals=gate.ui_replay_refusals()
  if refusals then
   log('UI_REPLAY_REFUSED_NATIVE tick='..tick..' '..refusals)
   for what,why in tostring(refusals):gmatch('%d+:([%w_]+):([%w_]+)') do
    if what=='lua_global' then what=table.remove(S.native_globals,1) or what end   -- the events call it was
    if K.ASKED_IN_VAIN[why] then S.asked_in_vain(what,why)
    elseif K.LENGTH_WHY[why] then S.tell_length(K.length_family(what),what)
    elseif K.ORDER_CALLS[what] and not S.spread_quiet(what,why) then S.tell_order(why) end
   end
  end
  if #S.native_globals>0 then S.native_globals={} end
  S.spread_settle()
  if tick%120==0 then log('UI_REPLAY_STATUS tick='..tick..' '..tostring(gate.ui_replay_status())..' length_refused='..S.length_status()..' seat_banner='..tostring(S.seat_banners or 0)..(S.light and ' light='..tostring(S.light_steps or 0) or '')) end
  local receipt=assert(gate.ui_replay_frame(),'ui replay receipt unavailable')
  if S.split then S.split('u_gate') end
  -- Every slot's activity and soft target as they change: what the receipt hashes, readable.
  local slots=receipt:match('|(.*)$')
  if slots and slots~=S.slots then S.slots=slots;K.slots_now=slots;log('UI_REPLAY_SLOTS tick='..tick..' '..slots);S.mode_sounds(tick,slots) end
  local extra=''
  for i,part in ipairs(S.extras) do   -- another core's receipt
   extra=extra..part(tick)
   if S.split then S.split('u_x'..i) end
  end
  receipt=receipt..fleet_rows(tick)..missions_frame(tick)
  if S.split then S.split('u_miss') end
  return receipt..(S.trade and S.trade.frame(tick) or '')..extra
 end
 -- This client's menus and its own clicks (X4LAN_UI_MENUS below): display only, outside the receipt.
 if p.menus then
  S.menus=X4LAN_UI_MENUS.session{env=env,gate=gate,log=log,menus=p.menus,own_slot=p.own_slot,catchup=p.menu_catchup,
   replaying=function() return S.replaying end,page_owner=function() return S.order_page~=nil end,present=p.present,local_mark=p.local_mark}
 end
 return S
end

-- Ops that run in the presentation scope, as a person's click on this client does (U6c): X4's soft target refuses the
-- ship the player controls (ui/core/messageconfigurationgraph.xml: untargetableconditions is_playercontrolled), and in
-- the probe's canonical frame that is slot 1's ship on every client, so slot k could not target it. The other ops keep
-- the canonical frame their live runs (U5, U7) passed with. Guidance is set and ended where the map's click runs too.
-- target_obj as target_slot (1 Dec, action test aim_target): a saved object as player k's target where its click runs.
-- ap_toggle too (25 Nov): ToggleAutoPilot chooses stop or start by X4's player's autopilot (0x2f4b7d8, IsAutoPilotActive's
-- read; per slot), so in the canonical frame client k's toggle read slot 1's autopilot (off), took the start branch for
-- slot 1's player and answered false before any capture: player k's autopilot stayed on. The docked menu's button and
-- the map's Shift+A (C.ToggleAutoPilot(false)) run in client k's presentation scope and stop slot k's (live, rk16).
K.SCOPED={mouse_at=true,walk_route=true,walk_to=true,crew_board=true,dock_look=true,room_changed=true,room_mark=true,person_look=true,part_press=true,walk_trail=true,interact_do=true,interact_n=true,picker_pick=true,view_alive=true,tp_why=true,body_at=true,obj_dist=true,body_look=true,body_here=true,body_tree=true,body_census=true,interact_on=true,interact_rows=true,interact_click=true,company_look=true,fleet_look=true,build_look=true,account=true,ap_toggle=true,seat_take=true,hud_weapons=true,cover_ui=true,cover_button=true,stance_set=true,place=true,suit_to=true,dock_named=true,panel_find=true,hack_yes=true,inv_total=true,trader_pick=true,trader_look=true,itemtrader_buy=true,itemtrader_sell=true,suit_launcher=true,suit_weapon=true,bombs_look=true,foot_where=true,transport_list=true,transport_to=true,transport_named=true,target_slot=true,target_obj=true,target_none=true,target_home=true,dock_home=true,suit_home=true,guidance_slot=true,guidance_end=true,guidance_set=true,guidance_look=true,guidance_pos=true,guidance_asteroid=true,course_look=true,inv_read=true,inv_drop=true,inv_research_seen=true,inv_research_hqs=true,toplevel_tab=true,menu_back=true,escort_colour=true,escort_select=true,escort_map=true,aim_look=true,crosshair_look=true,highway_legs=true,seat_look=true,seat_menu=true,transport_aboard=true,goto_ship=true,getup_menu=true,suit_kit=true,inv_kit=true}
-- The factions company_look reads its relations to (an own company's relations come from its own start).
K.COMPANY_FACTIONS={'argon','antigone','hatikvah','teladi','ministry','paranid','holyorder','alliance','split','freesplit','terran','pioneers','boron','scaleplate','xenon','khaak'}
-- own_look reads this client's player as its own screens show it: in the probe's canonical frame X4's player is slot
-- 1's on every client (live, 23 Nov: every start as player 2 looked at player 1's ship and sector).
-- the mission sweep's and the mission bot's ops (tools/dev/mission_sweep.py, native_gate_mission_bot.lua)
for _,name in ipairs({'own_look','mis_mine','transfer_look'}) do K.SCOPED[name]=true end
K.SCOPED.body_at=true   -- the own player's body in its sector (tele-4, 13 Dec)
K.SCOPED.hand_at=true   -- a ship flown by hand at a gate (K.hand_at)
K.SCOPED.mapvis_look=true   -- bug-mapvision-1's own copy: this client's map's view
K.SCOPED.mapvis_sec=true    -- bug-mapvision-5: a sector on this client's map
K.SCOPED.mapvis_obj=true    -- bug-mapvision-5: an object (a scout, a ship) on this client's map
K.SCOPED.tp_why=true   -- X4's teleport answer for this client's own player (tele-2, 13 Dec)
K.SCOPED.view_alive=true   -- this client's player's zone and the view points in it (view-9, 13 Dec)
K.SCOPED.picker_pick=true   -- a person's pick in the Fast Travel menu (tele-2, 13 Dec)
K.SCOPED.interact_n=true    -- X4's count of player actions on a target for this client's player (tele-2, 13 Dec)
K.SCOPED.interact_do=true   -- the map's right click and one entry's click in one go (tele-2, 13 Dec)
-- own_station and drops_look (4 Dec, action tests empire and magnet): this client's own player's station and drops
for _,name in ipairs({'own_station','drops_look'}) do K.SCOPED[name]=true end
-- mode_look (read only, K.SCOPED): this client's own flight modes as its HUD reads them, in its presentation scope:
-- the activity (travel, scan, scan_longrange, seta, none: GetPlayerActivity), the autopilot (IsAutoPilotActive, the
-- HUD's assist_autopilot icon) and flight assist. tools/dev/action_tests.py scenario modes reads it for every player.
K.SCOPED.mode_look=true
-- the map's orders page by its own handlers (action test orderpage): this client's own clicks, in its presentation scope
for _,name in ipairs({'map_orders','map_page','map_behaviour','map_param','map_context','map_context_pick','map_confirm','map_discard','map_delete_all'}) do K.SCOPED[name]=true end
K.SCOPED.hud_look=true   -- the HUD's reads (suithud, 6 Dec)
-- ap_named (3 Dec, action test apxtalk): the autopilot of this client's own player, as ap_toggle
K.SCOPED.ap_named=true
-- seta_look (read only, K.SCOPED): the session's SETA (session/seta.h) and this client's own activity as its HUD reads it.
K.SCOPED.seta_look=true
K.SCOPED.diplo_look=true   -- this client's diplomacy screen's reads in its own scope (starts-13, 18 Dec)
-- bug-diplo-5 (18 Dec): the reads of an object as this client's target monitor, HUD, map and relations screen make them;
-- target_look (read only, NOT scoped: the monitor's own frame) answers diplo_look's target= and ship= parts alone.
function K.diplo_softtarget(tools)
  pcall(tools.ffi.cdef,'typedef struct { UniverseID softtargetID; const char* softtargetConnectionName; } SofttargetDetails;')
  pcall(tools.ffi.cdef,'SofttargetDetails GetSofttarget(void);')
  local ok,t=pcall(tools.C.GetSofttarget)
  return ok and t.softtargetID~=0 and t.softtargetID or nil
end
-- the nearest station (this sector's first, else any) or ship (this sector's) of FACTION to this player's ship, or nil
function K.diplo_nearest(tools,faction,kind)
  local env,C,ffi=tools.env,tools.C,tools.ffi
  pcall(ffi.cdef,'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);')
  local me=C.GetPlayerOccupiedShipID()
  if me==0 then me=C.GetPlayerID() end
  local sector=env.GetComponentData(env.ConvertStringToLuaID(tostring(me)),'sectorid')
  local get=kind=='ships' and env.GetContainedShipsByOwner or env.GetContainedStationsByOwner
  local okl,list=pcall(get,faction,kind=='ships' and sector or nil,true)   -- ships: this sector's only
  local best,bestkey
  for _,object in ipairs(okl and list or {}) do
    local id=env.ConvertIDTo64Bit(object)
    local same=env.GetComponentData(object,'sectorid')==sector
    local okd,d=pcall(C.GetDistanceBetween,me,id)
    local key=(same and 0 or 1e12)+(okd and tonumber(d) or 1e11)
    if not bestkey or key<bestkey then best,bestkey=id,key end
  end
  return best
end
-- 'idcode/owner/rs3=status,value,LED,boost/rs4=status/en=isenemy/ho=ishostile/ui=GetUIRelation(owner)/d=metres'
function K.diplo_object(tools,id)
  if not id then return 'none' end
  local env,C,ffi=tools.env,tools.C,tools.ffi
  pcall(ffi.cdef,'typedef struct { int relationStatus; int relationValue; int relationLEDValue; bool isBoostedValue; } RelationDetails;')
  pcall(ffi.cdef,'RelationDetails GetRelationStatus3(const UniverseID componentid, const char*const connectionname);')
  pcall(ffi.cdef,'typedef struct { int relationStatus; int relationValue; int relationLEDValue; bool isBoostedValue; const char* owningFactionID; } RelationDetails2;')
  pcall(ffi.cdef,'RelationDetails2 GetRelationStatus4(const UniverseID componentid, const char*const connectionname);')
  local lua=env.ConvertStringToLuaID(tostring(id))
  local okc,code,owner,enemy,hostile=pcall(env.GetComponentData,lua,'idcode','owner','isenemy','ishostile')
  local ok3,r3=pcall(C.GetRelationStatus3,id,'')
  local ok4,r4=pcall(C.GetRelationStatus4,id,'')
  local oku,u=pcall(env.GetUIRelation,okc and owner or '')
  local me=C.GetPlayerOccupiedShipID()
  local okd,d=pcall(C.GetDistanceBetween,me~=0 and me or C.GetPlayerID(),id)
  return tostring(okc and code)..'/'..tostring(okc and owner)..'/rs3='..
    (ok3 and (r3.relationStatus..','..r3.relationValue..','..r3.relationLEDValue..','..tostring(r3.isBoostedValue)) or 'err')..
    '/rs4='..(ok4 and tostring(r4.relationStatus) or 'err')..'/en='..tostring(okc and enemy)..'/ho='..tostring(okc and hostile)..
    '/ui='..(oku and tostring(u) or 'err')..'/d='..(okd and string.format('%.0f',tonumber(d) or -1) or '?')
end
K.SCOPED.seta_set=true
-- steer_look and steer_set (read only but the autopilot's answer, K.SCOPED; 4 Dec, action test apsteer): this client's own
-- player's autopilot is read in its presentation scope, as mode_look; the input object is this client's anyway.
K.SCOPED.steer_look=true
K.SCOPED.steer_set=true
-- person_look (read only, K.SCOPED; on-foot talk, 9 Dec): X4's comm test of a person asks X4's player, this client's own
-- in its scope. person_talk's ticks are scoped for the same reads.
K.SCOPED.person_look=true
-- The player station nearest this client's player's ship (the scripts' account and assign ops, scenario empire): one in
-- the ship's own sector first, then any. Returns its Lua ID and whether it is in that sector, or nil.
-- The teleport tests' target (tele-4, 13 Dec): a slot or saved ID as tools.ship_id, or 'station': the player
-- faction's station nearest slot 1's ship (the station_ready fixture's; the same answer on every client).
function K.mouse_at(tools,button,a,b,n)
 if button~='left' then return string.format('mouse=%s x=%.4f y=%.4f n=%d',button,a,b,n or 1) end
 local menu,H=tools.menu('InteractMenu'),tools.env.Helper
 if not menu or type(menu.actions)~='table' then return 'mouse=none no_menu' end
 local script
 for _,list in pairs(menu.actions) do
  for _,entry in ipairs(list) do
   if entry.type==a and tostring(entry.text):find(b,1,true) and not script then script=entry.script end
  end
 end
 if not script then return 'mouse=none no_entry' end
 for _,w in ipairs(menu.frame and menu.frame.content or {}) do
  if w.type=='table' then
   local num=function(v) return tonumber(v) or 0 end
   local top,group,fixed=num((tools.env.GetTopRow or function() return 1 end)(w.id)),0,0
   local x=num(menu.frame.properties.x)+num(w.properties.x)+num(w.properties.width)/2
   local y=num(menu.frame.properties.y)+num(w.properties.y)
   for i,row in ipairs(w.rows) do
    local p=row.properties or {}
    if p.fixed then fixed=i end
    if p.fixed or i>=math.max(top,1)+fixed then
     if (row.group or 0)~=group then
      y=y+((group~=0) and num(H.standardContainerOffset) or 0)+((row.group or 0)~=0 and num(H.standardContainerOffset) or 0);group=row.group or 0
     end
     local h=num(row:getHeight())
     local cell=row[1]
     if cell and cell.handlers and cell.handlers.onClick==script then
      return string.format('mouse=left x=%.4f y=%.4f row=%d',x/H.viewWidth,(y+num(p.paddingTop)+h/2)/H.viewHeight,i)
     end
     y=y+h+num(p.paddingTop)+num(p.paddingBottom)+(p.borderBelow~=false and num(H.borderSize) or 0)
    end
   end
  end
 end
 return 'mouse=none no_row' end
function K.tp_target(tools,ref)
 local start=type(ref)=='string' and tonumber(ref:match('^start:(%d+)$'))
 if start then           -- the ship slot K flew when first asked (the fixture asks before anyone moves)
  K.TP_START=K.TP_START or {}
  K.TP_START[start]=K.TP_START[start] or tools.ship_id(start)
  return K.TP_START[start]
 end
 -- 'elev:K': a ship the elev_ship fixture made (the lift on a carrier test: each player's own small ship docked on a carrier)
 if type(ref)=='string' and ref:match('^elev:%d+$') then return tools.env.ConvertStringTo64Bit(K.ship_digits(tools,ref)) end
 if ref~='station' then return tools.ship_id(ref) end
 pcall(ffi.cdef,'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);')
 local anchor,best,bestd=tools.ship_id(1),nil,nil
 for _,station in ipairs(tools.env.GetContainedStationsByOwner('player',nil,true) or {}) do
  local id=tools.env.ConvertIDTo64Bit(station)
  local ok,d=pcall(tools.C.GetDistanceBetween,anchor,id)
  d=ok and tonumber(d) or -1
  if d<0 then d=1e30 end
  if not best or d<bestd then best,bestd=id,d end
 end
 return assert(best,'ui replay script: no own station')
end
-- OWNER: a faction ID (default 'player'): the budget ops name the company of this client's own slot's ship.
function K.own_station(tools,owner)
 local env=tools.env
 pcall(ffi.cdef,'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);')
 local ship=tools.C.GetPlayerOccupiedShipID()
 local shiplua=env.ConvertStringToLuaID(tostring(ship))
 local sector=shiplua and env.GetContextByClass(shiplua,'sector',false)
 local best,bestsame,bestd
 for _,station in ipairs(env.GetContainedStationsByOwner(owner or 'player',nil,true) or {}) do
  local same=sector~=nil and env.IsSameComponent(env.GetContextByClass(station,'sector',false),sector) and true or false
  local ok,d=pcall(tools.C.GetDistanceBetween,ship,env.ConvertIDTo64Bit(station))
  d=ok and tonumber(d) or 1e30
  if not best or (same and not bestsame) or (same==bestsame and d<bestd) then best,bestsame,bestd=station,same,d end
 end
 return best,bestsame
end
-- The ShipsReady fighters (action test bulkassign) in the sector of this client's player's ship, by ID: n of them after
-- the first `skip`.
function K.bulk_selection(tools,n,skip)
 local env=tools.env
 local shiplua=env.ConvertStringToLuaID(tostring(tools.C.GetPlayerOccupiedShipID()))
 local sector=shiplua and env.GetContextByClass(shiplua,'sector',false)
 local found={}
 -- The owner query can return both players' fighters. Check each ship's actual sector before slicing the selection.
 for _,ship in ipairs(sector and env.GetContainedShipsByOwner('player',sector) or {}) do
  if env.GetComponentData(ship,'macro')=='ship_arg_s_fighter_01_a_macro' and not env.IsSameComponent(ship,shiplua)
     and env.IsSameComponent(env.GetContextByClass(ship,'sector',false),sector) then
   found[#found+1]={id=tonumber((tostring(env.ConvertIDTo64Bit(ship)):gsub('ULL$',''))) or 0,ship=ship}
  end
 end
 table.sort(found,function(a,b) return a.id<b.id end)
 local out={}
 for i=skip+1,math.min(#found,skip+n) do out[#out+1]=found[i].ship end
 return out
end
-- A station's account as the accounts page reads it, and its subordinates: 'CODE/money=N/subs=N'.
function K.station_money(tools,station)
 local env=tools.env
 local code=env.GetComponentData(station,'idcode')
 local money=env.GetAccountData(station,'money') or 0
 local subs=env.GetSubordinates(station)
 return string.format('%s/money=%.0f/subs=%d',tostring(code),tonumber(money) or -1,type(subs)=='table' and #subs or 0)
end
-- The accounts page's estimate of a station (menu.accountSetEstimate): its production money, supply and trade ware budgets.
function K.station_estimate(tools,station)
 for _,line in ipairs({'int64_t GetSupplyBudget(UniverseID containerid);','int64_t GetTradeWareBudget(UniverseID containerid);'}) do pcall(ffi.cdef,line) end
 local ok,value=pcall(function()
  local id=tools.env.ConvertIDTo64Bit(station)
  local production=tools.env.GetComponentData(station,'productionmoney') or 0
  return production+tonumber(tools.C.GetSupplyBudget(id))/100+tonumber(tools.C.GetTradeWareBudget(id))/100
 end)
 return ok and string.format('%.0f',value) or 'err'
end
-- The stock calls of the station overview and the station menu's trade settings, by what their names hold.
function K.station_call(what)
 local name=tostring(what):match('^[%w_]+') or ''
 for _,part in ipairs({'Container','Budget','TradeWare','Supply','TransferMoney','TransferPlayerMoney','Production','Processing'}) do
  if name:find(part,1,true) then return true end
 end
 return false
end
-- A canonical op is the probe's own call, not a person's click: a test fixture that every client's plan holds at the same
-- tick (MD runs it on every client alike, nothing is captured).
K.ONE_CLIENT={contain_destroy=true,contain_named=true}   -- the probe's own call like a canonical op, in one client's plan alone (a deliberate difference)
K.CANONICAL={ship_hold=true,hyp_bot=true,asteroid_find=true,sector_warp=true,cover_look=true,cover_blow=true,cover_trigger=true,panel_look=true,refit_why=true,dock_approach=true,dock_warp=true,station_blueprints=true,mis_fixture=true,mt_offer=true,gm_limit=true,slot_kill=true,slot_mark=true,slot_airlock=true,launch_stock=true,hold_stock=true,hull_set=true,marines_stock=true,abandon=true,dock_kit=true,wallet=true,probe_far=true,groups_look=true,escort_look=true,escort_front=true,inv_seed=true,inv_look=true,inv_join_state=true,inv_join_give=true,transporter_find=true,tide=true}
K.CANONICAL.sb_kit=true   -- the station build test's fixture (K.SB_OPS)
K.CANONICAL.own_given=true  -- a ship changes hands the way X4's boarding and its missions do it (MD OwnGiven)
K.CANONICAL.own_slot=true   -- own companies: a test fleet ship becomes the company of a slot's ship (MD OwnLike)
-- the mission sweep's and the mission bot's ops (tools/dev/mission_sweep.py, native_gate_mission_bot.lua)
for _,name in ipairs({'gm_force','god','offers_gen'}) do K.CANONICAL[name]=true end
-- the kill reward's and the world scene's fixtures (tools/dev/action_tests.py bounty, scene)
for _,name in ipairs({'police_licence','place_tree'}) do K.CANONICAL[name]=true end
-- Refused entries the stock HUD calls by itself, not on a person's action: logged, no info line. AddKnownItem: the
-- encyclopedia entry the HUD adds for whatever comes into view (45 refusals and their info lines in a playtest of 9 Nov).
-- UpdateProduction: the research menu's call when it opens (menu_research.lua onShowMenu, its only caller), X4's lazy
-- catch-up of a headquarters' production to the client's own moment (Container::UpdateProduction: a research that ended is
-- credited then, the cycle's random draws and offer updates happen then). Run on the one client whose menu opens, it would
-- end a research at another step there than on the others; in a session the MD cue X4LAN_UiReplay.ResearchClock brings
-- every headquarters' research up on every client at the same game time (every 2 s), and the menus show what it brought
-- (native_gate_ui_lazy). So the refusal is the session's answer, not a missing feature: a row (quiet=1), no info line
-- (two-PC game of 10 Dec: the owner's notice at the research menu's open).
K.GUARD_QUIET={AddKnownItem=true,UpdateProduction=true}
K.FIXTURE_OFFER,K.FIXTURE_MISSION='X4LAN test offer','X4LAN test mission'   -- native_gate_ui_replay.xml
-- The script op 'briefing''s texture: as long as the stock briefing menu's own (its widget render target's name, 98 bytes
-- in 9.00), so the tests meet the capture's cap as a person's briefing does (a name of 8 bytes hid the old cap of 48 until
-- 9 Dec); without the "-rendertarget" suffix, so nothing renders it.
K.FIXTURE_TEXTURE='x4lan\\test\\presentations\\x4lan_briefing_fixture\\x4lan_briefing_recovered\\detail_monitor-x4lan_rt_1'
-- The mission bot lives in its own module: tools/dev/native_gate_mission_bot.lua (X4LAN_MISSION_BOT), with each
-- behaviour a rule (its built-in rules there, more in tools/dev/native_gate_bot_<name>.lua). The script op 'bot'
-- makes one through K.mission_bot; its settings keep their K.BOT_* names as aliases (set by the module).
function K.mission_bot(tools,every)
 local bot=X4LAN_MISSION_BOT
 if not (bot and bot.make) then
  error('ui replay script: the mission bot module is not loaded (ui/native_gate_mission_bot.lua)')
 end
 return bot.make(tools,every)
end
-- The words of a mission's types, as a set (the module's own function).
function K.bot_type_words(maintype,subtype)
 return X4LAN_MISSION_BOT.type_words(maintype,subtype)
end
-- GetMissionDetails(i), the stock menus' list reader: its sixth answer is the mission's main type.
K.MISSION_MAIN_TYPE=6
-- The script op own_look (read only, K.SCOPED): this client's player as its own screens show it, for
-- tools/dev/mission_sweep.py starts (did the player get its start's ship and chain). The row:
--   ship=        the macro of the ship the player sits in (GetPlayerOccupiedShipID; 'none': no ship)
--   sector=      that ship's sector by name (sectormacro= near the end: by macro)
--   money=       the account
--   missions=N   the missions the client's menus list, by name; types= their main types in the same order ('-': none)
--   own=         1: that ship is this client's own slot ship (gate.pilot_ship), 0: another ship or none, '-': no slot
--                ship known to the gate
-- The op runner adds scope=1 when the look ran inside this client's presentation scope, scope=0 when not: on a client of
-- slot 2..N only the scope shows its own player; outside it X4's player is slot 1's on every client.
function K.own_look(tools)
 pcall(ffi.cdef,'UniverseID GetPlayerOccupiedShipID(void);')
 local function word(value)
  local text=(tostring(value):gsub('%s+','_'))
  if text=='' then
   return '-'
  end
  return text
 end
 local ship=(tostring(tools.C.GetPlayerOccupiedShipID()):gsub('ULL$',''))
 local macro='none'
 local sector='none'
 local sectorid=nil
 if ship~='0' then
  macro,sector,sectorid=tools.env.GetComponentData(tools.env.ConvertStringToLuaID(ship),'macro','sector','sectorid')
 end
 local sectormacro='none'
 if sectorid then
  sectormacro=tostring(tools.env.GetComponentData(sectorid,'macro'))
 end
 local names={}
 local types={}
 for _,mission in ipairs(tools.missions.missions_now()) do
  names[#names+1]=word(mission.name)
  types[#types+1]=word(mission.maintype)
 end
 local own='-'
 local slot_ship=tools.gate.pilot_ship and tools.gate.pilot_ship(tools.own_slot)
 if slot_ship then
  own=string.format('%.0f',slot_ship)==ship and '1' or '0'
 end
 local listed=''
 if #names>0 then
  listed=' '..table.concat(names,' ')
 end
 local kinds='-'
 if #types>0 then
  kinds=table.concat(types,',')
 end
 return 'ship='..tostring(macro)..' sector='..word(sector)..' money='..tostring(tools.env.GetPlayerMoney())..
  ' missions='..#names..listed..' sectormacro='..sectormacro..' types='..kinds..' own='..own
end
-- What the scripted mission ops need of the stock UI's queries (C: ffi.C with the probe's declarations; env: the globals):
-- an offer by its name (the briefing's and the map's lists), with its client, and a mission by its name.
function K.mission_tools(C,env)
 local T={}
 function T.find_offer(name)
  for _,bbs in ipairs({true,false}) do
   local n=tonumber(C.GetNumCurrentMissionOffers(bbs)) or 0
   if n>0 then
    local list=ffi.new('uint64_t[?]',n)
    n=tonumber(C.GetCurrentMissionOffers(list,n,bbs))
    for i=0,n-1 do
     local id=(tostring(list[i]):gsub('ULL$',''))
     local details={env.GetMissionOfferDetails(env.ConvertStringToLuaID(id))}
     if details[1]==name then T.actor=details[22];return id,details[22] end
    end
   end
  end
  error('ui replay script: no mission offer named '..name)
 end
 -- Every offer this client's menus list, in the lists' order: {id, name, type, faction, actor}. With missions per player
 -- the menus list this client's own slot's offers and nobody's (T.own: the session's S.own_offer, set by the probe), so
 -- these do too; all=true: X4's whole list, another player's offers included (a test of the accept's refusal only).
 function T.offers(all)
  local out={}
  for _,bbs in ipairs({true,false}) do
   local n=tonumber(C.GetNumCurrentMissionOffers(bbs)) or 0
   if n>0 then
    local list=ffi.new('uint64_t[?]',n)
    n=tonumber(C.GetCurrentMissionOffers(list,n,bbs))
    for i=0,n-1 do
     local id=(tostring(list[i]):gsub('ULL$',''))
     if all or not T.own or T.own(list[i]) then   -- the 64-bit ID, as the map's list hands it to the session's filter
      local d={env.GetMissionOfferDetails(env.ConvertStringToLuaID(id))}
      out[#out+1]={id=id,name=tostring(d[1]),kind=tostring(d[5])..'/'..tostring(d[6]),faction=tostring(d[8]),actor=d[22]}
     end
    end
   end
  end
  return out
 end
 -- What the map's Mission Offers tab holds (MapMenu.missionOfferList, built by its updateMissionOfferList): the offers
 -- per category (a group's offers counted) beside the stock list read now (test rows: map=<plot>/<guild>/<other> list=N).
 function T.map_offers(m)
  local counts={}
  for _,category in ipairs({'plot','guild','other'}) do
   local n=0
   for _,entry in ipairs((m and m.missionOfferList or {})[category] or {}) do n=n+(entry.missions and #entry.missions or 1) end
   counts[#counts+1]=n
  end
  local list={}
  pcall(env.Helper.ffiVLA,list,'uint64_t',C.GetNumCurrentMissionOffers,C.GetCurrentMissionOffers,true)
  return 'map='..table.concat(counts,'/')..' list='..#list
 end
 -- Every mission this client's menus list: {id, name, maintype} (the main type: 'plot', 'upkeep', 'tutorial', ...).
 function T.missions_now()
  local out={}
  for i=1,tonumber(env.GetNumMissions()) or 0 do
   local details={env.GetMissionDetails(i)}
   out[#out+1]={id=tostring(details[1]),name=tostring(details[2]),maintype=tostring(details[K.MISSION_MAIN_TYPE])}
  end
  return out
 end
 function T.find_mission(name)
  for i=1,tonumber(env.GetNumMissions()) or 0 do
   local id,mission=env.GetMissionDetails(i)
   if mission==name then return env.ConvertStringTo64Bit(tostring(id)) end
  end
  error('ui replay script: no mission named '..name)
 end
 -- The briefing's subject: the fixture mission once accepted, its offer before.
 function T.subject(which)
  if which=='offer' then return env.ConvertStringTo64Bit((T.find_offer(K.FIXTURE_OFFER))) end
  return T.find_mission(K.FIXTURE_MISSION)
 end
 return T
end
-- The flight home of a scripted spacesuit (the op suit_home). X4 takes a suit in when it reaches the ship it asked to
-- dock at, so after the request the suit has to fly there as a person flies it: the flight keys as states of this
-- client's own record (strafe 6..9, throttle 13/14), chosen every tick from where the ship is in the suit's frame
-- (tools.suit_delta: right, up, ahead in metres; nil once the player is no longer in a suit). The throttle is a set
-- point: its key ticks are counted so it comes back to zero. All keys are released at the arrival or the limit.
function K.suit_fly(tools,limit,find)   -- find(): another ship (its 64-bit ID) to fly to and ask to dock at, at the start; else home
 local F={throttle=0,held={},done=false}
 local function set(id,on)
  on=on and 1 or 0
  if (F.held[id] or 0)~=on then F.held[id]=on;tools.gate.pilot_stock_inject('state',id,on) end
 end
 function F.start()
  if find then F.target=find();if not F.target then F.done=true;return 'no_ship' end end
  local home=F.target or tools.home_id()
  return tostring(home)..'='..tostring(tools.C.RequestDockAt(home,false))
 end
 function F.step(i)
  if F.done then return nil end
  local d=tools.suit_delta(F.target)
  if not d or i>=limit then
   for _,id in ipairs({6,7,8,9,13,14}) do set(id,false) end
   F.done=true;return (d and 'limit' or 'home')..' after='..i
  end
  set(7,d[1]>1);set(6,d[1]<-1);set(8,d[2]>1);set(9,d[2]<-1)
  local want=d[3]>3 and 10 or d[3]<-3 and -10 or 0
  local up,down=F.throttle<want,F.throttle>want
  set(13,up);set(14,down);F.throttle=F.throttle+(up and 1 or down and -1 or 0)
  if i%60==0 then return string.format('d=%.1f/%.1f/%.1f throttle=%d',d[1],d[2],d[3],F.throttle) end
  return nil
 end
 return F
end
-- Docking at a station by script (the op dock_station): the autopilot to the station as the map's "Autopilot" starts
-- it, then the station menu's "Request Docking" (RequestDockAt) every second once the ship is within X4's range for a
-- request, until it is granted, then the autopilot to the dock the station assigned. At the dock X4 docks the ship
-- itself when it carries the docking computer (the test fixture dock_kit installs X4's own ware); the step reports
-- the docking when the ship says it is docked. tools.assigned_dock(): that dock as a Lua ID, or nil.
-- tools.dock_state(saved): {docked, distance in metres or nil in another sector}.
-- `detour` (false or 0: none): when an approach brought the ship no nearer to its dock (X4's autopilot to a dock flies
-- to a free place first; for the second ship at the wharf AVK-777 that place was 3.5 km short of the dock and the
-- approach ended there at once whenever it was started again, 17-19 Nov), the autopilot flies to the ship docked
-- nearest to that dock (tools.dock_neighbour: a person targets a ship and presses Shift+A) and the approach starts
-- again from beside it; at most three detours. (A course plotted to a place, SetGuidance, does not serve: a player
-- 2..N's guidance makes no guidance mission, run q1 of 19 Nov, so Shift+A has nothing to fly to.)
-- `hop` (false or 0: none): when an approach within a kilometre of the dock brought the ship no nearer, the ship is
-- flown by its flight keys, as a person flies it: straight up to K.HOP_HEIGHT above the dock (in the dock's frame),
-- across to K.HOP_OUT beyond it, then the approach again; at most two hops. The second pad of the wharf AVK-777 is on
-- the outer face of its module: from the station's side X4's autopilot to that dock, and to a ship docked beside it,
-- runs the ship into the module's wall 200 m up and stops (picture and dock-frame rows of runs 20261120-004252 and
-- -005618); the first ship's approach crosses the module from above and lands from 56 m over the pad.
-- A table for `hop`: the route's points instead, in the dock's frame ('here': the ship's own value at the hop's start;
-- {'approach',dx,dy,dz}: that far from where X4's landing check wants the ship, the answer of the op dock_approach, which
-- the hop waits for). hold=true in it: where the route ends the ship stays and waits for X4's landing (no dock key, no
-- approach again); {hold=true,after=N} without points: from step N the autopilot is stopped and never started again
-- (for the canonical fixture dock_warp at that time). X4 lands a player's ship when it is within the docking
-- computer's reach of its pad (U::Player's update; libraries/parameters.xml: an S dock with the Mk2 computer, 50 m along
-- each of the pad's axes); in a game whose stations' navigation octrees never showed (an open or dropped slot before
-- 25 Nov, determinism/navigation/nav_octree.h) the autopilot to the dock ended 230-470 m in front of it, for player 1 as for player 2.
-- tools.dock_frames(): the ship's and the station centre's places in the dock's frame, the dock's and the station
-- centre's places in the ship's frame, and (when a detour chose one) the other ship's place in both, for a check.
K.DETOUR_NEAR=120
K.HOP_HEIGHT,K.HOP_OUT,K.HOP_NEAR,K.HOP_LIMIT=500,150,40,3600
K.HOP_TPS,K.HOP_GAIN,K.HOP_SPEED,K.HOP_THROTTLE=30,0.5,40,40
K.HOP_LAST_NEAR,K.SETTLE_KEY,K.SETTLE_END=12,90,240
-- A vector of one frame in another frame, from two vectors known in both (the triad method; both frames are X4's, of
-- the same handedness, and differ by a rotation): a1,b1 in frame 1 are a2,b2 in frame 2; v in frame 1 -> frame 2.
function K.frame_map(a1,b1,a2,b2,v)
 local function dot(u,w) return u[1]*w[1]+u[2]*w[2]+u[3]*w[3] end
 local function cross(u,w) return {u[2]*w[3]-u[3]*w[2],u[3]*w[1]-u[1]*w[3],u[1]*w[2]-u[2]*w[1]} end
 local function unit(u) local n=math.sqrt(dot(u,u));return {u[1]/n,u[2]/n,u[3]/n} end
 local function triad(a,b) local t1,t2=unit(a),unit(cross(a,b));return {t1,t2,cross(t1,t2)} end
 local t1,t2=triad(a1,b1),triad(a2,b2)
 local out={0,0,0}
 for i=1,3 do
  local k=dot(v,t1[i])
  for j=1,3 do out[j]=out[j]+k*t2[i][j] end
 end
 return out
end
function K.dock_fly(tools,saved,limit,via,detour,hop)
 local F={stage='fly',done=false,asked=0,detours=0,hops=0,held={},throttle=0}
 local function gap_value()
  local ok,value=pcall(function() return tools.dock_gap and tools.dock_gap() end)
  return ok and value or nil
 end
 -- ' dock_gap=N rel=X/Y/Z centre=X/Y/Z': the ship's distance to its assigned dock, when it has one (tools.dock_gap),
 -- and the ship's and the station centre's places in the dock's frame (tools.dock_rel)
 local function gap()
  local value=gap_value()
  if not value then return '' end
  local ok,rel=pcall(function() return tools.dock_rel and tools.dock_rel() end)
  return ' dock_gap='..math.floor(value)..((ok and rel) and ' rel='..rel or '')
 end
 -- The hop's flight keys (as K.suit_fly: strafe 6 left, 7 right, 8 up, 9 down; throttle 13 up, 14 down, counted)
 local function key(id,on)
  on=on and 1 or 0
  if (F.held[id] or 0)~=on then F.held[id]=on;tools.gate.pilot_stock_inject('state',id,on) end
 end
 local function release() for _,id in ipairs({6,7,8,9,13,14}) do key(id,false) end end
 -- A point of the dock's frame seen from the ship: {right, up, ahead}, the ship's place in the dock's frame, and the
 -- check's error in metres (the other ship mapped from the dock's frame against its place read in the ship's frame).
 -- With the tick `i`: also the ship's velocity in its own frame (m/s, from its place one tick before).
 local function hop_delta(h,i)
  local ok,p,c,ds,cs,nd,ns=pcall(tools.dock_frames)
  if not ok or not p then return nil end
  local a,b={-p[1],-p[2],-p[3]},{c[1]-p[1],c[2]-p[2],c[3]-p[3]}
  local err,v
  if nd and ns then
   local m=K.frame_map(a,b,ds,cs,{nd[1]-p[1],nd[2]-p[2],nd[3]-p[3]})
   err=math.sqrt((m[1]-ns[1])^2+(m[2]-ns[2])^2+(m[3]-ns[3])^2)
  end
  if i then
   local q=F.hop_prev
   if q and F.hop_prev_i==i-1 then v=K.frame_map(a,b,ds,cs,{(p[1]-q[1])*K.HOP_TPS,(p[2]-q[2])*K.HOP_TPS,(p[3]-q[3])*K.HOP_TPS}) end
   F.hop_prev,F.hop_prev_i=p,i
  end
  local function at(k,x) return x=='here' and p[k] or x end
  return K.frame_map(a,b,ds,cs,{at(1,h[1])-p[1],at(2,h[2])-p[2],at(3,h[3])-p[3]}),p,err,c,v
 end
 function F.start()
  tools.env.StartAutoPilot(tools.saved_lua(saved));return 'autopilot'
 end
 function F.step(i)
  if F.done then return nil end
  local d=tools.dock_state(saved)
  if d.docked then F.done=true;F.docked_at=i;return 'docked after='..i..' asked='..F.asked end
  if i>=limit then F.done=true;release();return 'limit stage='..F.stage..' distance='..tostring(d.distance and math.floor(d.distance))..' asked='..F.asked..gap() end
  -- {hold=true,after=N} for `hop`: from step N the autopilot is stopped and never started again (a test that puts
  -- the ship at its dock by a canonical fixture at that time, the op dock_warp, and waits for X4's landing)
  if type(hop)=='table' and hop.hold and hop.after and i>=hop.after and F.stage~='hold' then
   release()
   if tools.env.StopAutoPilot then tools.env.StopAutoPilot() end
   F.stage,F.hold_at='hold',i
   return 'hold after='..i..gap()
  end
  if F.stage=='fly' and d.distance and d.distance<(tools.dock_range or 9000) and i%30==0 then
   F.asked=F.asked+1
   if tools.C.RequestDockAt(tools.saved_id(saved),false) then F.stage='asked';F.granted=i;return 'asked after='..i..' distance='..math.floor(d.distance)..' asked='..F.asked end
  end
  -- The call's own answer is this client's capture (the request itself runs at its apply tick on every client): it is
  -- granted when the station has assigned a dock; none within two seconds: ask again.
  if F.stage=='asked' then
   if tools.assigned_dock() then F.stage='granted';F.granted=i;return 'granted after='..i..' distance='..tostring(d.distance and math.floor(d.distance))..' asked='..F.asked end
   if i>F.granted+60 then F.stage='fly' end
  end
  -- The approach: the autopilot to the dock the station assigned (X4's autopilot flies to a dock's approach position),
  -- started again every 20 s while the ship is not docked (an autopilot that arrived has ended).
  -- A detour under way: the approach again when the ship is beside the other ship (K.DETOUR_NEAR), when ten seconds
  -- brought it no nearer, or after 90 s. Beside means beside: the second pad of the wharf AVK-777 is on the outer face
  -- of its module, and a detour that ended 394 m off the other ship left the ship on the inner side, where the
  -- approach ran it into the module's wall and stopped (picture and dock-frame rows of run 20261120-004252).
  -- A hop under way: to each point in turn (within K.HOP_NEAR), then the throttle back to zero and the approach again;
  -- given up after K.HOP_LIMIT ticks or when the frames cannot be read.
  if F.stage=='hop' then
   local h,p,_,_,v=hop_delta(F.hop_points[F.hop_n],i)
   if not h or i-F.hop_at>=K.HOP_LIMIT then
    release()
    F.stage='unwind'
    return 'hop_stop n='..F.hops..' why='..(h and 'limit' or 'no_frames')..' after='..(i-F.hop_at)..gap()
   end
   local route=type(hop)=='table'
   if math.sqrt(h[1]^2+h[2]^2+h[3]^2)<((route and F.hop_n==#F.hop_points) and K.HOP_LAST_NEAR or K.HOP_NEAR) then
    F.hop_n=F.hop_n+1
    if F.hop_n>#F.hop_points then
     release()
     F.stage='unwind'
     return 'hop_end n='..F.hops..' after='..(i-F.hop_at)..gap()
    end
    return 'hop_point n='..F.hops..' point='..F.hop_n..' after='..(i-F.hop_at)..gap()
   end
   -- each axis wants a speed towards the point that shrinks with the distance (K.HOP_GAIN per second, at most
   -- K.HOP_SPEED); a key is held while the ship is slower than that and its opposite while faster: holding a key
   -- until the point is reached swung the ship 200 m past it in circles (run 20261120-011239)
   local function want(x) return math.max(-K.HOP_SPEED,math.min(K.HOP_SPEED,x*K.HOP_GAIN)) end
   local w={want(h[1]),want(h[2]),want(h[3])}
   v=v or {0,0,0}
   key(7,v[1]<w[1]-3);key(6,v[1]>w[1]+3);key(8,v[2]<w[2]-3);key(9,v[2]>w[2]+3)
   local up=v[3]<w[3]-3 and F.throttle<K.HOP_THROTTLE
   local down=v[3]>w[3]+3 and F.throttle>-K.HOP_THROTTLE
   key(13,up);key(14,down);F.throttle=F.throttle+(up and 1 or down and -1 or 0)
   if (i-F.hop_at)%60==0 then
    return string.format('stage=hop point=%d d=%.0f/%.0f/%.0f v=%.0f/%.0f/%.0f throttle=%d',F.hop_n,h[1],h[2],h[3],v[1],v[2],v[3],F.throttle)..gap()
   end
   return nil
  end
  -- ...the throttle back to zero (its key ticks counted), then the approach again from there
  if F.stage=='unwind' then
   if F.throttle==0 then
    release()
    -- after a route: the ship stands where the first ship's approach ended (X4's docking takes a ship within range of
    -- the dock's approach point); three seconds, then the dock key, five seconds, then the approach as before
    -- a route with hold=true: the ship stays where the route ended (a person who flew to the docking location and
    -- waits for X4's landing); the approach is not started again
    if type(hop)=='table' and hop.hold then F.stage,F.hold_at='hold',i;return 'hold'..gap() end
    if type(hop)=='table' then F.stage,F.settle_at='settle',i;return nil end
    F.stage='granted';F.granted=i-4;F.approach_gap=nil;return nil
   end
   local up,down=F.throttle<0,F.throttle>0     -- (held for this tick, let go at the next: every count is a tick held)
   key(13,up);key(14,down);F.throttle=F.throttle+(up and 1 or down and -1 or 0)
   return nil
  end
  if F.stage=='hold' then
   if (i-F.hold_at)%60==0 then return 'stage=hold after='..(i-F.hold_at)..gap() end
   return nil
  end
  if F.stage=='settle' then
   if i-F.settle_at==K.SETTLE_KEY then
    local ok,answer=pcall(function() return tools.C.QuickDock() end)
    return 'quickdock='..(ok and tostring(answer) or 'error')..' dock='..tostring(tools.assigned_dock())..gap()
   end
   if i-F.settle_at>=K.SETTLE_END then
    F.stage='granted';F.granted=i-4;F.approach_gap=nil
    return 'settle_end dock='..tostring(tools.assigned_dock())..gap()
   end
   return nil
  end
  if F.stage=='detour' then
   local left=tools.detour_left and tools.detour_left()
   local still=false
   if left and (i-F.detour_at)%300==0 then
    still=F.detour_last~=nil and left>F.detour_last-20
    F.detour_last=left
   end
   if (left and left<K.DETOUR_NEAR) or still or i-F.detour_at>=2700 then
    F.detour_last=nil
    F.stage='granted';F.granted=i-4;F.approach_gap=nil
    return 'detour_end n='..F.detours..' left='..tostring(left and math.floor(left))..' after='..(i-F.detour_at)..gap()
   end
   if i%150==0 then return 'stage=detour left='..tostring(left and math.floor(left))..gap() end
   return nil
  end
  if F.stage=='granted' and (i-F.granted)%600==5 then
   local dock=tools.assigned_dock()
   if not dock then   -- the station took the dock back (the ship never docked there): ask again
    F.stage='fly';F.last=nil
    return 'approach dock=nil distance='..tostring(d.distance and math.floor(d.distance))
   end
   local g=gap_value()
   -- Within a kilometre and no nearer: the hop over whatever stands between (up, across to the dock's far side)
   if hop and hop~=0 and (type(hop)~='table' or #hop>0) and F.hops<(type(hop)=='table' and 1 or 2) and g and g<=1000 and F.approach_gap and g>F.approach_gap-20 and tools.dock_frames then
    local seen,p,err,c=hop_delta({0,0,0})
    -- a route that starts from X4's landing pose waits until that pose is known
    local wait=false
    if seen and type(hop)=='table' and not (tools.dock_approach and tools.dock_approach[tonumber(tools.own_slot)]) then
     for _,q in ipairs(hop) do if q[1]=='approach' then wait=true end end
    end
    if wait then
     F.approach_gap=g;tools.env.StartAutoPilot(dock)
     return 'hop_wait why=no_approach'..gap()
    end
    if seen then
     F.hops=F.hops+1
     if tools.env.StopAutoPilot then tools.env.StopAutoPilot() end
     -- the far side: away from the station's centre, in the dock's plane
     local n=math.sqrt(c[1]^2+c[3]^2)
     local ox,oz=(n>0 and -c[1]/n or 0)+0,(n>0 and -c[3]/n or -1)+0     -- (+0: no "-0" in the row)
     F.stage,F.hop_at,F.hop_n,F.hop_prev='hop',i,1,nil
     -- a route given with the op (points of the dock's frame, 'here' for the ship's own value when the hop begins),
     -- or up and across to the far side
     if type(hop)=='table' then
      F.hop_points={}
      -- {'approach',dx,dy,dz}: that far from where X4's landing check wants the ship (tools.dock_approach, the op
      -- dock_approach, read beforehand)
      local a=tools.dock_approach and tools.dock_approach[tonumber(tools.own_slot)]
      for k,q in ipairs(hop) do
       if q[1]=='approach' then
        F.hop_points[k]=a and {a.pos[1]+(q[2] or 0),a.pos[2]+(q[3] or 0),a.pos[3]+(q[4] or 0)} or nil
       else
        F.hop_points[k]={q[1]=='here' and p[1] or q[1],q[2]=='here' and p[2] or q[2],q[3]=='here' and p[3] or q[3]}
       end
      end
     else
      F.hop_points={{p[1],K.HOP_HEIGHT,p[3]},{ox*K.HOP_OUT,K.HOP_HEIGHT,oz*K.HOP_OUT}}
     end
     local last=F.hop_points[#F.hop_points]
     return string.format('hop n=%d check=%s dock_seen=%.0f/%.0f/%.0f points=%d to=%.0f/%.0f/%.0f',F.hops,err and string.format('%.1f',err) or 'none',
      seen[1],seen[2],seen[3],#F.hop_points,last[1],last[2],last[3])..gap()
    end
   end
   -- (Within a kilometre and no nearer, the dock key does not land the ship: at 294 m off the second dock of AVK-777
   -- QuickDock gave the grant back, run q3 of 19 Nov; the first ship's approach ends 74 m off and its docking
   -- computer lands it.)
   if detour and detour~=0 and F.detours<3 and g and g>1000 and F.approach_gap and g>F.approach_gap-200 and tools.dock_neighbour then
    F.detours=F.detours+1
    local ok,via,info=pcall(tools.dock_neighbour)
    if ok and via then
     tools.env.StartAutoPilot(via)
     F.stage,F.detour_at='detour',i
     return 'detour n='..F.detours..' '..tostring(info)..' distance='..tostring(d.distance and math.floor(d.distance))..gap()
    end
    F.approach_gap=g   -- nobody docked to fly to: the approach as before
    tools.env.StartAutoPilot(dock)
    return 'approach dock='..tostring(dock)..' detour_failed='..tostring(ok and info or via)..gap()
   end
   F.approach_gap=g
   tools.env.StartAutoPilot(dock)
   return 'approach dock='..tostring(dock)..' distance='..tostring(d.distance and math.floor(d.distance))..gap()
  end
  -- An autopilot that ended short of the request's range (it stops where it loses its way: seen 16 km out): started
  -- again whenever ten seconds brought the ship no closer.
  if F.stage=='fly' and d.distance and i%300==0 then
   local was=F.last;F.last=d.distance
   if was and d.distance>was-500 then
    -- X4's autopilot to a station ends at a free place around it, which can be far outside the request's range (15 km,
    -- 16 Nov, with another ship already there). `via`: a slot whose ship is docked there: the autopilot to that ship
    -- ends beside the dock.
    F.again=(F.again or 0)+1
    if via and F.again%2==1 then tools.env.StartAutoPilot(tools.slot_lua(via));return 'autopilot via slot '..via..' again='..F.again..' distance='..math.floor(d.distance) end
    tools.env.StartAutoPilot(tools.saved_lua(saved))
    return 'autopilot again='..F.again..' distance='..math.floor(d.distance)
   end
  end
  if i%150==0 then return 'stage='..F.stage..' distance='..tostring(d.distance and math.floor(d.distance))..' asked='..F.asked..gap() end
  return nil
 end
 return F
end
-- Docking by X4's own AI, a test and debug tool (the op ai_dock_station): a player's own ship docked the way a fleet
-- ship docks when it is ordered to. X4's autopilot is not made to dock from end to end: aiscripts/move.autopilot.xml
-- flies to a dock's approach point and leaves the rest to the docking computer, which held the second ship of a run
-- 156 m over the wharf AVK-777's second pad (20 Nov). A fleet ship's Dock order runs aiscripts/order.dock.xml: the
-- dock's entry path, its dock path, the landing. X4 has an MD action that runs that same script for the player's own
-- ship, dock_player_ship_at (MD::DockPlayerShipAtAction 0x11337b0: the station is asked for a dock, 0x7d03e0; granted at
-- once, the ship's steering goes to the AI, 0xd9c920 sets the autopilot word, and the ship computer starts order.dock,
-- 0x731560); no stock script uses it. Here: the autopilot to the station as dock_station starts it; within the
-- request's range the autopilot is stopped and, K.AI_DOCK_SETTLE ticks later, the galaxy is signalled
-- 'x4lan_ai_dock' with the station: the signal travels as the slot's script calls do (the events family) and runs in
-- the slot's scope with the generation open (K.SLOT_SIGNALS), so our MD cue AiDock (native_gate_ui_replay.xml) runs
-- dock_player_ship_at as that slot's player, on every client at the same tick. The action asks once: a station whose
-- docks are all taken grants nothing and nothing flies, so with no dock assigned after K.AI_DOCK_AGAIN ticks it is
-- asked again. Done when the ship says it is docked ('docked after=N asked=K by=ai').
-- The range: a request from 8727 m was granted, from 8803..8896 m never (QAI-604, live s10..s12 of 5 Dec: a yacht
-- that stopped 8.8 km out asked eight times for nothing), so the autopilot flies to within 8.5 km.
K.AI_DOCK_SETTLE,K.AI_DOCK_AGAIN,K.AI_DOCK_RANGE=15,600,8500
function K.ai_dock_signal(tools,saved)
 tools.env.SignalObject(tools.galaxy_lua(),'x4lan_ai_dock',tools.saved_lua(saved))
end
function K.ai_dock_fly(tools,saved,limit)
 local F={stage='fly',done=false,asked=0}
 local function gap()
  local ok,value=pcall(function() return tools.dock_gap and tools.dock_gap() end)
  return (ok and value) and ' dock_gap='..math.floor(value) or ''
 end
 function F.start()
  tools.env.StartAutoPilot(tools.saved_lua(saved));return 'autopilot'
 end
 function F.step(i)
  if F.done then return nil end
  local d=tools.dock_state(saved)
  local distance=tostring(d.distance and math.floor(d.distance))
  if d.docked then F.done=true;F.docked_at=i;return 'docked after='..i..' asked='..F.asked..' by=ai' end
  if i>=limit then F.done=true;return 'limit stage='..F.stage..' distance='..distance..' asked='..F.asked..' dock='..tostring(tools.assigned_dock())..gap() end
  if F.stage=='fly' then
   if d.distance and d.distance<(tools.dock_range or K.AI_DOCK_RANGE) and i%30==0 then
    tools.env.StopAutoPilot()
    F.stage,F.at='stopped',i
    return 'autopilot_stop distance='..distance
   end
   -- an autopilot that ended out of the request's range: started again whenever ten seconds brought the ship no closer
   if d.distance and i%300==0 then
    local was=F.last;F.last=d.distance
    if was and d.distance>was-500 then tools.env.StartAutoPilot(tools.saved_lua(saved));return 'autopilot again distance='..distance end
   end
   return nil
  end
  if F.stage=='stopped' then
   if i-F.at<K.AI_DOCK_SETTLE then return nil end
   F.asked=F.asked+1
   K.ai_dock_signal(tools,saved)
   F.stage,F.at='ai',i
   return 'ai_dock asked='..F.asked..' distance='..distance
  end
  -- the AI flies: a row every ten seconds; no dock assigned after K.AI_DOCK_AGAIN ticks: asked again
  local dock=tools.assigned_dock()
  if not dock and i-F.at>=K.AI_DOCK_AGAIN then
   F.stage,F.at='stopped',i-K.AI_DOCK_SETTLE
   return 'ai_dock_again dock=nil distance='..distance
  end
  if (i-F.at)%300==0 then return 'stage=ai dock='..tostring(dock)..' distance='..distance..' asked='..F.asked..gap() end
  return nil
 end
 return F
end
-- A walking player walks up to another player's figure: the op foot_meet, for runs without people. It reads both
-- figures' places in the station (tools.foot_pose) and steers by what its own walking does: forward for a few ticks,
-- the heading is the way its figure moved; when the other is not ahead it stops, holds a turn key for the ticks the
-- angle takes (K.FOOT_TURN: X4's key turn, 0.2333 rad a tick, seen live 16 Nov) and walks on. Which key turns which
-- way in the station's frame it learns from the first turn. Done when the other is `distance` away or nearer.
-- Keys: FP_MOVE_FORWARD 26, FP_TURN_LEFT 28, FP_TURN_RIGHT 29.
K.FOOT_TURN=0.2333
-- Within K.FOOT_NEAR of the place the walk ends in measured steps: turned to face it, then as many ticks of walking as
-- the distance takes at the speed the walk measured, then the heading read again from that step. Ten ticks of walking
-- at a time overshot a place 1.4 m off and circled it for minutes (room tests, 21 Nov 20:08).
K.FOOT_NEAR=2.5
-- `slot` may also be a function that answers the place to walk to ({x,y,z} in the station's frame, nil: not known yet).
function K.foot_walk(tools,slot,distance)
 local F={held={},sign=1,phase='walk',ticks=0,turns=0}
 local target=type(slot)=='function' and slot or function() return tools.foot_pose(slot) end
 local function key(id,on)
  on=on and true or false
  if (F.held[id] or false)~=on then F.held[id]=on;tools.gate.pilot_stock_inject('state',id,on and 1 or 0) end
 end
 local function release() key(26,false);key(28,false);key(29,false) end
 local function wrap(a) return (a+math.pi)%(2*math.pi)-math.pi end
 function F.start() return 'towards '..(type(slot)=='function' and 'a place' or 'slot '..tostring(slot))..' to '..tostring(distance)..' m' end
 function F.step(i)
  if F.done then return nil end
  local me,other=tools.foot_pose(tools.own_slot),target()
  if not me or not other then release();F.phase='walk';F.ticks=0;F.mark=nil;return i%150==0 and 'waits for both figures' or nil end
  local dx,dz=other.x-me.x,other.z-me.z
  local d=math.sqrt(dx*dx+dz*dz)
  if d<=distance and not other.crumb then
   F.done=true;release()
   return string.format('there after=%d distance=%.1f heading=%s bearing=%.2f turns=%d sign=%d me=%.1f/%.1f/%.1f other=%.1f/%.1f/%.1f',
    i,d,F.heading and string.format('%.2f',F.heading) or '-',math.atan2(dx,dz),F.turns,F.sign,me.x,me.y,me.z,other.x,other.y,other.z)
  end
  F.ticks=F.ticks+1
  -- near the place: a measured step (K.FOOT_NEAR), with the heading and the speed the walk has measured
  -- (also for a trail's crumbs: without it the walk circled each crumb 1.3 m off, run of 21 Nov 20:53)
  if F.phase=='walk' and d<K.FOOT_NEAR and F.heading and F.speed and F.speed>0.005 then
   local err=wrap(math.atan2(dx,dz)-F.heading)
   if math.abs(err)>0.15 then
    key(26,false)
    F.need=math.max(1,math.floor(math.abs(err)/K.FOOT_TURN+0.5));F.turns=F.turns+1
    local right=err*F.sign>0
    key(29,right);key(28,not right);F.phase='turn';F.ticks=0
    F.heading=wrap(F.heading+(err>0 and 1 or -1)*F.need*K.FOOT_TURN);F.near=true
   else
    key(26,true);F.phase='step';F.ticks=0;F.from={x=me.x,z=me.z}
    F.need=math.max(1,math.floor(math.max(d-distance*0.5,0.1)/F.speed+0.5))
   end
   return i%60==0 and string.format('distance=%.1f phase=near heading=%.2f speed=%.3f',d,F.heading,F.speed) or nil
  end
  if F.phase=='step' then
   if F.ticks>=F.need then key(26,false);F.phase='after';F.ticks=0 end
  elseif F.phase=='after' then           -- the step's way out of the records and the body's last slide
   if F.ticks>=8 then
    local vx,vz=me.x-F.from.x,me.z-F.from.z
    -- a step that moved the player: its heading; one that did not (something in the way): the walk's own way round
    -- (ten ticks of walking and its quarter turns), until a walk has measured the heading again
    if vx*vx+vz*vz>=0.0225 then F.heading=math.atan2(vx,vz) else F.heading=nil;F.stuck=(F.stuck or 0)+1 end
    F.phase='walk';F.ticks=0;F.mark=nil
   end
  elseif F.phase=='turn' then
   if F.ticks>F.need then
    key(28,false);key(29,false);F.phase='settle';F.ticks=0
   end
  elseif F.phase=='settle' then          -- the keys' way through the records: a few ticks until the turn has ended
   if F.ticks>=6 then F.phase='walk';F.ticks=0;F.mark=nil end
  else
   key(26,true)
   if not F.mark then F.mark={x=me.x,z=me.z};F.ticks=0 end
   if F.ticks>=10 then
    local vx,vz=me.x-F.mark.x,me.z-F.mark.z
    if vx*vx+vz*vz>=0.25 then
     local heading=math.atan2(vx,vz)
     F.speed=math.sqrt(vx*vx+vz*vz)/math.max(F.ticks,1)
     if F.turned and F.heading and math.abs(F.turned)>=0.4 then   -- which way the last turn went
      local went=wrap(heading-F.heading)
      if went*F.turned<0 and math.abs(went)>0.3 then F.sign=-F.sign end
     end
     F.heading=heading;F.turned=nil;F.stuck=0
     local err=wrap(math.atan2(dx,dz)-heading)
     if math.abs(err)>0.2 then
      key(26,false)
      F.need=math.max(1,math.floor(math.abs(err)/K.FOOT_TURN+0.5));F.turned=err;F.turns=F.turns+1
      local right=err*F.sign>0
      key(29,right);key(28,not right);F.phase='turn';F.ticks=0
     end
    else
     -- Walking and not moving: something is in the way. A quarter turn (one way, then the other), a few steps, and the
     -- steering takes over again from wherever that leads.
     F.stuck=(F.stuck or 0)+1
     if F.stuck%2==0 then
      key(26,false)
      F.dodge=not F.dodge
      F.need=math.floor(1.5708/K.FOOT_TURN+0.5);F.turned=nil;F.heading=nil;F.turns=F.turns+1
      key(29,F.dodge);key(28,not F.dodge);F.phase='turn';F.ticks=0
     end
    end
    F.mark={x=me.x,z=me.z};if F.phase=='walk' then F.ticks=0 end
   end
  end
  return i%60==0 and string.format('distance=%.1f phase=%s heading=%s turns=%d stuck=%d',d,F.phase,F.heading and string.format('%.2f',F.heading) or '-',F.turns,F.stuck or 0) or nil
 end
 F.release=release
 return F
end
-- A walking player follows its own figure's trail to a place the figure walks to by X4's NPC walk (the op walk_guided,
-- after avatar_guide): the figure's places are taken every K.TRAIL_EVERY ticks once it has moved K.TRAIL_STEP metres,
-- the player walks to each in turn (K.foot_walk; one within K.TRAIL_NEAR is passed: farther, the player cut the trail's
-- corners into the walkway's railing, 21 Nov 20:18), and when the figure has stood
-- still for K.TRAIL_STILL ticks and the trail is walked, to `final()` itself (the transporter's own point), done within
-- `distance`. A straight walk ran into the docking bay's wall 25 m short (room tests, 21 Nov).
K.TRAIL_EVERY,K.TRAIL_STEP,K.TRAIL_NEAR,K.TRAIL_STILL=10,0.7,1.0,90
-- Once the figure has stood still that long it is let go (`release`: it follows its player again) and the trail's
-- last K.TRAIL_FIGURE metres are dropped: the figure's own body stood there, beside the transporter, and the player
-- stopped a metre short of it (run of 21 Nov 20:25).
-- A transporter used as a person uses it (core op transporter_ui): the player stands on its pad, looks at its button
-- until X4's crosshair names the transporter's action, clicks, and travels with X4's TransporterMenu.
-- The button: a station's transporter booth (interiors_arg_airlock_01_body, a dock bay's connection27 holds its
-- part_main) is used by a part tagged trigger_interact ui on its side wall (ConnectionFordetail_l_button): in the
-- booth's frame 1.21 m along +x from part_main, 0.09 m along -z, 0.02 m up; its NPC stand place
-- (con_npc_stand_001, where the guide sent the figure) lies 0.1 m along -z from part_main, so the two give the booth's
-- facing: the button is 1.21 m to the left of the way in (+x is -z turned a quarter). Neither the pad nor the doors
-- carry an action.
-- The look: the player's facing (the gate's transform of its player, tools.foot_facing) turned to the button by the
-- turn keys (K.FOOT_TURN a tick, 13 degrees), then finer by the FP_YAW axis (K.UI_YAW_RATE a tick at 1.0) with the
-- facing read again, then the view tilted by the FP_PITCH axis (above 0 looks down, K.UI_PITCH_RATE a tick) to
-- K.UI_ABOVE above the button's angle and down one tick at a time from there with the crosshair read after each
-- (K.UI_SWEEP ticks), and with no hit a few degrees to either side and the sweep again. Both axes are walking inputs of
-- the slot (recorded, replayed on every client); the calibration run of 21 Nov 22:44 (rooms --calibrate) found
-- MOUSELOOK yaw and pitch moving nothing on foot, recorded or local, and every local look refused while walking.
-- The click is TARGETMOUSE_SELECT (state 0x82: a left click on foot).
-- The menu's row for the room is chosen with the table's own SelectRow and "Travel to" is the button's own handler.
K.UI_SETTLE,K.UI_FP_YAW,K.UI_FP_PITCH=6,0xd,0xe
-- An axis is pressed one tick at a time (set, then 0 the next tick, K.UI_PULSE_GAP ticks between): held longer, X4's view
-- speeds up (13 ticks of FP_PITCH at 1.0 looked straight down, run of 21 Nov 22:52). One pulse turns about
-- K.UI_YAW_RATE or tilts about K.UI_PITCH_RATE (the calibration's pictures: six pulses, five degrees).
K.UI_PULSE_GAP,K.UI_YAW_RATE,K.UI_PITCH_RATE=2,0.016,0.014
-- The sides: the button's place from the booth's data was 25 degrees right of the panel seen (run of 21 Nov 22:58:
-- the panel beside the booth's door frame, at the crosshair's height; run of 23:04: aimed at -0.36 and -0.48), so the
-- sweep begins there and then goes to either side.
K.UI_ABOVE,K.UI_SWEEP,K.UI_SIDES,K.UI_EYE,K.UI_FINES=0.16,40,{-0.36,-0.48,-0.24,-0.6,-0.12,0,0.12,0.24},0.0,40
K.BOOTH_BUTTON_SIDE,K.BOOTH_BUTTON_IN,K.BOOTH_BUTTON_UP=1.21,0.09,0.02
-- Where a booth's button is, from its transporter (t) and its stand place (w), both in the station's frame; nil when
-- the two give no facing.
function K.booth_button(t,w)
 if not t or not w then return nil end
 local ux,uz=w.x-t.x,w.z-t.z
 local n=math.sqrt(ux*ux+uz*uz)
 if n<0.02 then return nil end
 ux,uz=ux/n,uz/n
 return {x=t.x-uz*K.BOOTH_BUTTON_SIDE+ux*K.BOOTH_BUTTON_IN,y=t.y+K.BOOTH_BUTTON_UP,z=t.z+ux*K.BOOTH_BUTTON_SIDE+uz*K.BOOTH_BUTTON_IN}
end
K.UI_MOUSELOOK_YAW,K.UI_MOUSELOOK_PITCH,K.UI_SELECT=7,8,0x82
-- mode 'aim': the look alone (ends at 'aimed ...' or 'aim_failed ...'); 'use': the click and the menu alone (the
-- crosshair already on the button); else both.
function K.transporter_ui(tools,room,mode)
 local U={phase=mode=='use' and 'click' or 'look',ticks=0,turns=0,pitches=0,held={},seen={},rows=nil,errors=0}
 pcall(ffi.cdef,'typedef struct { uint32_t messageID; bool obstructed; } CrosshairMessage;')
 pcall(ffi.cdef,'CrosshairMessage GetCurrentCrosshairMessage();')
 pcall(ffi.cdef,'typedef struct { uint64_t poiID; UniverseID componentID; const char* messageType; const char* connectionName; bool isAssociative; bool isMissionTarget; bool isPriorityMissionTarget; bool showIndicator; bool hasAdditionalOffset; } MessageDetails3;')
 pcall(ffi.cdef,'MessageDetails3 GetMessageDetails3(const uint32_t messageid);')
 pcall(ffi.cdef,'typedef struct { UniverseID component; const char* connection; } UIComponentSlot;')
 pcall(ffi.cdef,'const char* GetTransporterLocationName(UIComponentSlot target);')
 local function key(id,on)
  on=on and true or false
  if (U.held[id] or false)~=on then U.held[id]=on;tools.gate.pilot_stock_inject('state',id,on and 1 or 0) end
 end
 local function release() key(28,false);key(29,false) end
 local function crosshair()
  local ok,m=pcall(function() return tools.C.GetCurrentCrosshairMessage() end)
  if not ok then U.errors=U.errors+1;U.error=U.error or tostring(m);return nil end
  if not m or m.messageID==0 then return nil end
  local id=m.messageID
  local okn,name,possible=pcall(tools.env.GetActionInfo,id)
  local okd,d=pcall(function() return tools.C.GetMessageDetails3(id) end)
  local r={id=id,name=okn and tostring(name) or '?',possible=okn and tostring(possible) or '?',
   comp=okd and tostring(d.componentID):gsub('ULL$','') or '?',conn=okd and d.connectionName~=nil and ffi.string(d.connectionName) or '?',
   kind=okd and d.messageType~=nil and ffi.string(d.messageType) or '?'}
  r.text=string.format('id=%d name=%s possible=%s comp=%s conn=%s type=%s obstructed=%s',r.id,r.name,r.possible,r.comp,r.conn,r.kind,tostring(m.obstructed))
  return r
 end
 local function wanted(r)
  local n,c=r.name:lower(),r.conn:lower()
  return n:find('transport') or c:find('transport') or c:find('button')
 end
 local function menu()
  for _,m in ipairs(tools.env.Menus or {}) do
   if type(m)=='table' and m.name=='TransporterMenu' and m.shown then return m end
  end
 end
 local function rows(m)
  local out={}
  local map=m.rowDataMap and m.defaulttable and m.rowDataMap[m.defaulttable] or {}
  for r,data in pairs(map) do
   if type(data)=='table' and data.target then
    local ok,name=pcall(function() return ffi.string(tools.C.GetTransporterLocationName(data.target)) end)
    out[#out+1]={row=r,data=data,name=ok and name or '?'}
   end
  end
  table.sort(out,function(a,b) return a.row<b.row end)
  return out
 end
 function U.start() return 'uses the transporter to '..tostring(room) end
 function U.release() release() end
 function U.step(i)
  if U.done then return nil end
  U.ticks=U.ticks+1
  if U.phase=='look' then
   -- an aim alone whose crosshair already names the transporter's action: done as it stands (a re-aim after a trip
   -- turned a view that was on the button away from it: rooms --reaim, run E2 13 Dec)
   if mode=='aim' and not U.checked then
    U.checked=true
    local r=crosshair()
    if r and wanted(r) then U.done=true;release();return 'aimed already '..r.text end
   end
   local function wrap(x) return (x+math.pi)%(2*math.pi)-math.pi end
   -- an axis pressed one tick at a time, n times, then the view's settling
   if U.pulse then
    local P=U.pulse
    if P.on then
     tools.gate.pilot_stock_inject('range',P.axis,0);P.on=false;U.ticks=0
     return nil
    end
    if U.ticks<K.UI_PULSE_GAP then return nil end
    if P.left>0 then P.left=P.left-1;tools.gate.pilot_stock_inject('range',P.axis,P.value);P.on=true;U.ticks=0;return nil end
    U.pulse=nil;U.ticks=0;U.wait=K.UI_SETTLE;return nil
   end
   if U.wait and U.ticks<U.wait then return nil end
   U.wait=nil
   if U.turning then key(28,false);key(29,false);U.turning=nil;U.ticks=0;U.wait=K.UI_SETTLE;return nil end
   local function pulse(axis,value,n)
    U.pulse={axis=axis,value=value,left=math.max(1,math.floor(n+0.5)),on=false};U.ticks=K.UI_PULSE_GAP
   end
   if not U.button then
    U.button=K.booth_button(tools.transporter_guided and tools.transporter_guided() or nil,tools.guide_place and tools.guide_place[tonumber(tools.own_slot)] or nil)
    if not U.button then U.done=true;return 'aim_failed no booth button (transporter or stand place unknown)' end
    U.stage='turn';U.side=1;U.tilted=0
   end
   local yaw,me
   if tools.foot_facing then yaw,me=tools.foot_facing() end
   if not yaw or not me then U.done=true;return 'aim_failed no facing (a gate without the facing)' end
   local dx,dz=U.button.x-me.x,U.button.z-me.z
   local flat=math.sqrt(dx*dx+dz*dz)
   local err=wrap(math.atan2(dx,dz)+K.UI_SIDES[U.side]-yaw)
   if U.stage=='turn' then
    -- the keys, as near as one tick allows
    if math.abs(err)>K.FOOT_TURN*0.5 and U.turns<8 then
     local n=math.max(1,math.floor(math.abs(err)/K.FOOT_TURN+0.5))
     U.turns=U.turns+1
     if U.last_err and math.abs(err)>math.abs(U.last_err)+0.05 then U.sign=-(U.sign or 1) end
     U.last_err=err
     local right=err*(U.sign or 1)>0
     key(29,right);key(28,not right);U.turning=true;U.ticks=0;U.wait=n
     return nil
    end
    U.stage='fine';U.fines=0
    return nil
   elseif U.stage=='fine' then
    -- the yaw axis, with the facing read after each try (its rate a pulse measured from the try before)
    if math.abs(err)>0.012 and U.fines<K.UI_FINES then
     if U.fine_from then
      local turned=wrap(yaw-U.fine_from.yaw)
      if math.abs(turned)>0.002 then U.yaw_rate=math.abs(turned)/U.fine_from.n end
     end
     local rate=U.yaw_rate or K.UI_YAW_RATE
     local n=math.min(8,math.max(1,math.floor(math.abs(err)/rate+0.5)))
     U.fines=U.fines+1;U.fine_from={yaw=yaw,n=n}
     pulse(K.UI_FP_YAW,err>0 and 1 or -1,n)
     return nil
    end
    -- then down to a little above the button's angle (the eye at the player's place, K.UI_EYE above it)
    U.want_pitch=math.atan2(me.y+K.UI_EYE-U.button.y,flat)
    U.stage='sweep';U.swept=0
    local pre=math.max(0,U.want_pitch-K.UI_ABOVE)/K.UI_PITCH_RATE
    if pre>=1 then pulse(K.UI_FP_PITCH,1,pre);U.tilted=math.floor(pre+0.5) end
    return string.format('faces the button at %.1f/%.1f/%.1f distance=%.2f down=%.2f error=%.3f turns=%d fines=%d yaw_rate=%s side=%.2f',
     U.button.x,U.button.y,U.button.z,flat,U.want_pitch,err,U.turns,U.fines,U.yaw_rate and string.format('%.4f',U.yaw_rate) or '-',K.UI_SIDES[U.side])
   end
   -- the sweep: read, then one tick further down
   local r=crosshair()
   local row
   if r and not U.seen[r.text] then U.seen[r.text]=true;row=string.format('sees down=%d side=%d %s',U.tilted,U.side,r.text) end
   if r and wanted(r) then
    U.phase='click';U.ticks=0;U.hit=r
    if mode=='aim' then U.done=true end
    return string.format('aimed down=%d side=%d %s',U.tilted,U.side,r.text)
   end
   if U.swept>=K.UI_SWEEP then
    -- back up, and the next side
    if U.tilted>0 then pulse(K.UI_FP_PITCH,-1,U.tilted) end
    U.tilted=0;U.side=U.side+1
    if not K.UI_SIDES[U.side] then U.done=true;return 'aim_failed sides='..#K.UI_SIDES..' seen='..(function() local n=0 for _ in pairs(U.seen) do n=n+1 end return n end)()..' reads_failed='..U.errors..(U.error and ' error='..U.error or '') end
    U.stage='turn';U.turns=0;U.last_err=nil;U.fine_from=nil
    return row or 'swept '..K.UI_SWEEP..' ticks down, nothing: the next side '..K.UI_SIDES[U.side]
   end
   U.swept=U.swept+1;U.tilted=U.tilted+1
   pulse(K.UI_FP_PITCH,1,1)
   return row
  elseif U.phase=='click' then
   -- the click as this client's own input (a presentation id), else as a recorded one (a replay id: X4's handler of
   -- the click, 71c640, then runs it on every client in the click's slot)
   if U.ticks==1 then
    U.how=tools.gate.pilot_stock_local('state',K.UI_SELECT,1)==1 and 'local' or tools.gate.pilot_stock_inject('state',K.UI_SELECT,1)==1 and 'record' or 'refused'
    return 'click '..U.how
   end
   if U.ticks==3 then
    if U.how=='local' then tools.gate.pilot_stock_local('state',K.UI_SELECT,0) elseif U.how=='record' then tools.gate.pilot_stock_inject('state',K.UI_SELECT,0) end
    return nil
   end
   local m=menu()
   if m then U.phase='menu';U.ticks=0;U.menu=m;return 'menu open from='..tostring(m.transportercomponent)..'/'..tostring(m.transporterconnection) end
   if U.ticks>=240 then U.done=true;return 'no menu after the click '..(U.hit and U.hit.text or '') end
   return nil
  elseif U.phase=='menu' then
   if U.ticks<20 then return nil end
   local m=U.menu
   if U.ticks==20 then
    local list=rows(m);U.rows=list
    local names={}
    for _,x in ipairs(list) do names[#names+1]=x.row..':'..x.name..(x.data.issubtarget and '(sub)' or '')..(x.data.hassubentries and '(+)' or '') end
    for _,x in ipairs(list) do if x.name==room then U.want=x end end
    if room=='@home' then
     -- the row whose target is the own ship's docking bay (by its ID in the ship's parent chain, not by its text):
     -- 'where my ship is'; else another target of that chain that is not the ship
     local chain=tools.ship_chain and tools.ship_chain() or {}
     local function digits(v) return (tostring(v):gsub('ULL$','')) end
     local function is(t,class) local ok,v=pcall(function() return tools.C.IsComponentClass(t.component,class) end);return ok and v end
     for pass=1,2 do
      for _,x in ipairs(list) do
       local t=x.data.target
       if not U.want and t and not x.data.hassubentries and chain[digits(t.component)] and not is(t,'ship')
          and (pass==2 or is(t,'dockingbay')) then U.want=x end
      end
     end
     if U.want then names[#names+1]='home='..digits(U.want.data.target.component) end
    end
    if room=='@other' then
     -- the first row that is neither the booth the player stands at, nor a category, nor a spacesuit (a test's
     -- "another room"; a second room with no name known beforehand)
     for _,x in ipairs(list) do
      local t=x.data.target
      -- the component as a number on one side and a cdata (…ULL) on the other: compared as digits
      local function id(v) return (tostring(v):gsub('ULL$','')) end
      local con=type(t.connection)=='string' and t.connection or (t.connection~=nil and ffi.string(t.connection) or '')
      local here=id(t.component)==id(m.transportercomponent) and con==tostring(m.transporterconnection)
      if not U.want and not here and not x.data.hassubentries and not x.name:lower():find('suit') then U.want=x end
     end
    end
    if not U.want then
     -- a room inside a category that is closed: the category's own "+" (buttonExtendCategory), then the rows again
     for _,x in ipairs(list) do
      if x.data.hassubentries and not U.extended and type(m.buttonExtendCategory)=='function' then
       U.extended=true;pcall(m.buttonExtendCategory,tostring(x.data.target.component));U.ticks=0
       return 'rows '..table.concat(names,' ')..' -> opens '..x.name
      end
     end
     U.done=true;return 'no row '..tostring(room)..': '..table.concat(names,' ')
    end
    local ok=pcall(tools.env.SelectRow,m.defaulttable,U.want.row)
    return 'selects row='..U.want.row..' '..U.want.name..' ok='..tostring(ok)..' rows '..table.concat(names,' ')
   end
   if U.ticks==50 then
    local sel=m.currentselection and m.currentselection.target
    if not (sel and U.want and tostring(sel.component)==tostring(U.want.data.target.component) and ffi.string(sel.connection)==ffi.string(U.want.data.target.connection)) then
     -- the selection did not reach the menu's row handler: the handler as the table calls it
     Helper.currentTableRow[m.defaulttable]=U.want.row
     pcall(m.onRowChanged,U.want.row,U.want.data)
     return 'selection by the row handler'
    end
    return nil
   end
   if U.ticks==80 then
    -- the menu button's three conditions, read the way X4's buttonGoTo reads them, so a press that travels nowhere
    -- names its condition: sel (a row with a target and no sub-entries), own (the row is the menu's own booth: both
    -- of its comparisons false), locked (the target's room 'islocked'); then whether the menu closed
    local st='?'
    pcall(ffi.cdef,'UniverseID GetRoomForTransporter(UIComponentSlot transporter);')
    pcall(function()
     local s=m.currentselection
     local t=s and s.target
     local selok=s~=nil and ((not s.hassubentries) or t~=nil)
     local cdiff=t~=nil and (m.transportercomponent~=t.component)
     local ndiff=t~=nil and (m.transporterconnection~=t.connection)
     local room,locked='-','-'
     if t then
      local okr,r=pcall(function() return tools.C.GetRoomForTransporter(t) end)
      room=okr and tostring(r):gsub('ULL$','') or 'err'
      if okr and tostring(room)~='0' then
       local okl,l=pcall(tools.env.GetComponentData,tools.env.ConvertStringToLuaID(tostring(room)),'islocked')
       locked=okl and tostring(l) or 'err'
      end
     end
     st=string.format('sel=%s own=%s locked=%s room=%s from=%s/%s target=%s/%s',tostring(selok),tostring(t~=nil and not cdiff and not ndiff),
      locked,room,tostring(m.transportercomponent),tostring(m.transporterconnection),t and tostring(t.component) or '-',
      t and (type(t.connection)=='string' and t.connection or (t.connection~=nil and ffi.string(t.connection)) or '-') or '-')
    end)
    local ok,why=pcall(m.buttonGoTo)
    U.done=true
    return 'there pressed travel ok='..tostring(ok)..(ok and '' or ' '..tostring(why))..' to='..U.want.name..' status '..st..' closed='..tostring(not m.shown)
   end
   return nil
  end
 end
 return U
end
-- On-foot talk (9 Dec, player 1 in a hand test: a story person in a station office; standing right beside it, the click
-- did nothing). What X4 needs for "Talk" on a person (players/on_foot/pilot_foot_people.h, pfppl_look): a pick body, a UI
-- message from the target system's NPC source, and its comm test (CanPlayerCommTarget). K.person_near reads the people of
-- this client's player's station near it, nearest first, the players' stand-in figures left out: {id (decimal digits),
-- name, d (metres, flat), at (the station's frame), comm, look (gate.person_look's row)}; nil and why when it cannot.
function K.person_near(tools,metres)
 pcall(ffi.cdef,'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;')
 pcall(ffi.cdef,'UIPosRot GetPositionalOffset(UniverseID positionalid, UniverseID spaceid);')
 pcall(ffi.cdef,'bool CanPlayerCommTarget(UniverseID componentid);')
 local env=tools.env
 local figure=tools.foot_figures and tools.foot_figures[tonumber(tools.own_slot)]
 if not figure then return nil,'no_figure' end
 local station=tools.foot_frame(ffi.new('UniverseID',env.ConvertStringTo64Bit(tostring(figure))))
 if tonumber(station)==0 then return nil,'no_station' end
 local me=tools.foot_pose(tools.own_slot)
 if not me then return nil,'not_on_foot' end
 local digits=tostring(station):gsub('ULL$','')
 local ok,npcs=pcall(env.GetNPCs,env.ConvertStringTo64Bit(digits))
 if not ok then return nil,'npcs '..tostring(npcs) end
 local figures={}
 for _,f in pairs(tools.foot_figures or {}) do figures[tostring(f):gsub('ULL$','')]=true end
 local list={}
 for _,npc in ipairs(npcs or {}) do
  local okc,id64=pcall(env.ConvertIDTo64Bit,npc)
  local id=okc and tostring(id64):gsub('ULL$','') or nil
  if id and not figures[id] then
   local okp,p=pcall(function() return tools.C.GetPositionalOffset(ffi.new('UniverseID',env.ConvertStringTo64Bit(id)),station) end)
   if okp and p then
    local d=math.sqrt((p.x-me.x)^2+(p.z-me.z)^2)
    if d<=(metres or 8) then
     local okm,comm=pcall(function() return tools.C.CanPlayerCommTarget(ffi.new('UniverseID',env.ConvertStringTo64Bit(id))) end)
     local okn,name=pcall(env.GetComponentData,npc,'name')
     local look=tools.gate.person_look and tools.gate.person_look(tonumber(id)) or nil
     list[#list+1]={id=id,lua=npc,name=okn and tostring(name) or '?',d=d,at={x=p.x,y=p.y,z=p.z},comm=okm and tostring(comm) or '?',look=look or 'look=none'}
    end
   end
  end
 end
 table.sort(list,function(a,b) return a.d<b.d end)
 return list,#(npcs or {}),me,station
end
-- A station office may offer neither a Talk message nor a transporter message. When the player
-- explicitly asks, use X4's conversation or open its ordinary destination picker. No movement here.
function K.station_action(tools,command)
 local gate,slot,C,env=tools.gate,tools.own_slot,tools.C,tools.env
 if gate.pilot_foot_walking(slot)~=1 then return 'Stand on foot at a station first.' end
 pcall(ffi.cdef,'UniverseID GetPlayerID(void);')
 pcall(ffi.cdef,'UniverseID GetContextByClass(UniverseID,const char*,bool);')
 local player=C.GetPlayerID()
 local station=C.GetContextByClass(player,'station',false)
 local room=C.GetContextByClass(player,'room',false)
 if station==0 or room==0 then return 'Stand on foot at a station first.' end
 if command=='talk' then
  -- Offices can overlap in the station frame. Never resolve an actor in a different room.
  local list,_,me,frame=K.person_near(tools,4)
  local best,distance
  if list and frame==station then
   for _,p in ipairs(list) do
    local d=p.d*p.d+(p.at.y-me.y)^2
    if d<=16 and (not best or d<distance) and p.comm=='true' and p.look:find('npc=1 ',1,true) and
       p.look:find(' body=1 ',1,true) and p.look:find(' same_parent=1 ',1,true) then
     local macro=env.GetComponentData(p.lua,'macro')
     if type(macro)=='string' and not macro:find('^x4lan_figure_') then best,distance=p,d end
    end
   end
  end
  if not best then return 'Move closer to someone you can talk to in this room.' end
  env.StartConversationFromMenu('default',best.lua)
  return
 end
 if command~='transporter' then return 'Unknown station action.' end
 local floor=gate.pilot_foot_floor(slot)
 if not floor or floor=='' then return 'Stand on the transporter pad first.' end
 -- X4 can list destinations from anywhere in a room. The exact floor under this player must
 -- itself be a listed station transporter, and that player's terminal must have finished travel.
 local destinations=tools.transport_targets()
 for _,target in ipairs(destinations) do
  if target.component==room and target.connection==floor and (target.class=='room' or target.class=='dockingbay') then
   local id=tostring(room):gsub('ULL$','')
   local state=gate.ui_compslot_part(tonumber(id),floor)
   local key=(slot==1 and 'p' or 's')..slot
   if not state or state:match(' '..key..'=(%S+)')~='4' then return 'Wait for the transporter to finish moving.' end
   env.OpenMenu('TransporterMenu',{0,0,env.ConvertStringToLuaID(id),floor},nil)
   return
  end
 end
 return 'Stand on the transporter pad first.'
end
-- One row of a person: name, distance, comm test, the gate's view.
function K.person_text(p)
 return string.format('%s id=%s d=%.1f at=%.1f/%.1f/%.1f comm=%s %s',p.name:gsub('%s','_'),p.id,p.d,p.at.x,p.at.y,p.at.z,p.comm,p.look)
end
-- What the crosshair names now: {id, comp, name, possible, kind, text} or nil.
function K.crosshair_read(tools)
 pcall(ffi.cdef,'typedef struct { uint32_t messageID; bool obstructed; } CrosshairMessage;')
 pcall(ffi.cdef,'CrosshairMessage GetCurrentCrosshairMessage();')
 pcall(ffi.cdef,'typedef struct { uint64_t poiID; UniverseID componentID; const char* messageType; const char* connectionName; bool isAssociative; bool isMissionTarget; bool isPriorityMissionTarget; bool showIndicator; bool hasAdditionalOffset; } MessageDetails3;')
 pcall(ffi.cdef,'MessageDetails3 GetMessageDetails3(const uint32_t messageid);')
 local ok,m=pcall(function() return tools.C.GetCurrentCrosshairMessage() end)
 if not ok or not m or m.messageID==0 then return nil end
 local id=m.messageID
 local okn,name,possible=pcall(tools.env.GetActionInfo,id)
 local okd,d=pcall(function() return tools.C.GetMessageDetails3(id) end)
 local r={id=id,name=okn and tostring(name) or '?',possible=okn and tostring(possible) or '?',comp=okd and tostring(d.componentID):gsub('ULL$','') or '?',
  kind=okd and d.messageType~=nil and ffi.string(d.messageType) or '?',mission=okd and tostring(d.isMissionTarget) or '?'}
 r.text=string.format('id=%d name=%s possible=%s comp=%s type=%s mission=%s obstructed=%s',r.id,r.name:gsub('%s','_'),r.possible,r.comp,r.kind,r.mission,tostring(m.obstructed))
 return r
end
-- The talk as a person does it (core op person_talk): prefer the nearest person in the same room within `metres`, walked up to
-- (K.foot_walk, 1.2 m), faced by the turn keys and the FP_YAW axis (as K.transporter_ui faces a booth's button), the view
-- tilted up to the person's head and swept down a tick at a time with the crosshair read after each, until the crosshair
-- names that person; then the click (TARGETMOUSE_SELECT, as a left click on foot) and, K.TALK_AFTER ticks later, the
-- result row. Mode 'aim': no click. Rows: 'talk_target ...', the walk's, 'talk_aimed ...' or 'talk_failed ...', then
-- 'talk_result clicked=.. crosshair_at_click=.. comm_after=..' (whether a conversation started is the UI_TALK row and the
-- conversation's own rows).
K.TALK_NEAR,K.TALK_HEAD,K.TALK_SWEEP,K.TALK_AFTER=1.2,1.6,60,150
K.TALK_BACK=40
function K.person_talk(tools,metres,mode)
 local T={phase='pick',ticks=0,held={},turns=0,fines=0,tilted=0,seen={},n=0}
 local function key(id,on)
  on=on and true or false
  if (T.held[id] or false)~=on then T.held[id]=on;tools.gate.pilot_stock_inject('state',id,on and 1 or 0) end
 end
 local function wrap(x) return (x+math.pi)%(2*math.pi)-math.pi end
 local function pulse(axis,value,n) T.pulse={axis=axis,value=value,left=math.max(1,math.floor(n+0.5)),on=false};T.ticks=K.UI_PULSE_GAP end
 function T.start() return 'talks to the nearest person within '..tostring(metres or 8)..' m' end
 function T.release()
  key(28,false);key(29,false);key(27,false)
  if T.walk then T.walk.release() end
  if T.pulse and T.pulse.on then tools.gate.pilot_stock_inject('range',T.pulse.axis,0) end
 end
 function T.step(i)
  if T.done then return nil end
  T.ticks=T.ticks+1
  if T.phase=='pick' then
   local list,n,me=K.person_near(tools,metres)
   if not list then if i%150==0 then return 'talk waits: '..tostring(n) end return nil end
   if #list==0 then if i%150==0 then return 'talk waits: nobody near (people='..tostring(n)..')' end return nil end
   -- Two station offices can have identical coordinates. Prefer the current room, then keep the
   -- nearest candidate for approaches from outside the room or gates without the parent readout.
   T.person=list[1]
   for _,candidate in ipairs(list) do
    if candidate.look:find('same_parent=1',1,true) then T.person=candidate;break end
   end
   -- the closed-loop walker (K.walker) in the station's frame; a gate or harness without it: the old walk
   if tools.gate.pilot_foot_place and not tools.talk_old_walk then
    local W=K.walker(K.walk_io(tools,'station'),function() return {x=T.person.at.x,z=T.person.at.z,last=true} end,{tol=K.TALK_NEAR,model=K.walk_model(tools.own_slot),name='talk'})
    T.walk={step=function() local row=W.step();if W.done and not W.ok then T.done=true;return 'talk_failed walk '..tostring(row) end return row end,
     release=W.release,walker=W}
    setmetatable(T.walk,{__index=function(_,k) if k=='done' then return W.done end end})
   else
    T.walk=K.foot_walk(tools,function() return T.person.at end,K.TALK_NEAR)
   end
   T.phase='walk';T.ticks=0
   local all={}
   for j=1,math.min(#list,6) do all[#all+1]=K.person_text(list[j]) end
   return 'talk_target people='..tostring(n)..' near='..#list..' | '..table.concat(all,' | ')..' selected='..T.person.id
  elseif T.phase=='walk' then
   local row=T.walk.step(T.ticks)
   if T.walk.done then T.phase='turn';T.ticks=0 end
   return row
  elseif T.phase=='click' then
   if T.ticks==1 then
    T.how=tools.gate.pilot_stock_local('state',K.UI_SELECT,1)==1 and 'local' or tools.gate.pilot_stock_inject('state',K.UI_SELECT,1)==1 and 'record' or 'refused'
    return 'talk_click '..T.how
   end
   if T.ticks==3 then
    if T.how=='local' then tools.gate.pilot_stock_local('state',K.UI_SELECT,0) elseif T.how=='record' then tools.gate.pilot_stock_inject('state',K.UI_SELECT,0) end
    return nil
   end
   if T.ticks>=K.TALK_AFTER then
    T.done=true
    local list=K.person_near(tools,metres) or {}
    local after='-'
    local who=T.hit and T.hit.comp or T.person.id
    for _,p in ipairs(list) do if p.id==who then after=K.person_text(p) end end
    return 'talk_result clicked='..tostring(T.how)..' at_click='..(T.hit and T.hit.text or '-')..' after='..after
   end
   return nil
  end
  -- the look: an axis pulse in progress, the view's settling, a turn's keys
  if T.pulse then
   local P=T.pulse
   if P.on then tools.gate.pilot_stock_inject('range',P.axis,0);P.on=false;T.ticks=0;return nil end
   if T.ticks<K.UI_PULSE_GAP then return nil end
   if P.left>0 then P.left=P.left-1;tools.gate.pilot_stock_inject('range',P.axis,P.value);P.on=true;T.ticks=0;return nil end
   T.pulse=nil;T.ticks=0;T.wait=K.UI_SETTLE;return nil
  end
  if T.wait and T.ticks<T.wait then return nil end
  T.wait=nil
  if T.turning then key(28,false);key(29,false);T.turning=nil;T.ticks=0;T.wait=K.UI_SETTLE;return nil end
  local yaw,me
  if tools.foot_facing then yaw,me=tools.foot_facing() end
  if not yaw or not me then T.done=true;return 'talk_failed no facing (a gate without the facing)' end
  local p=T.person.at
  local dx,dz=p.x-me.x,p.z-me.z
  local flat=math.sqrt(dx*dx+dz*dz)
  local err=wrap(math.atan2(dx,dz)-yaw)
  if T.phase=='turn' then
   -- the person stands on the player (talk1, 9 Dec: 0.08 m): no way to face it; a step back first (K.TALK_BACK steps at most)
   if flat<0.6 and (T.backs or 0)<K.TALK_BACK then
    T.backs=(T.backs or 0)+1;key(27,true);T.backing=true
    return T.backs==1 and string.format('talk_steps_back distance=%.2f',flat) or nil
   end
   if T.backing then key(27,false);T.backing=nil;T.wait=K.UI_SETTLE*2;T.ticks=0;return nil end
   if math.abs(err)>K.FOOT_TURN*0.5 and T.turns<8 then
    local n=math.max(1,math.floor(math.abs(err)/K.FOOT_TURN+0.5))
    T.turns=T.turns+1
    if T.last_err and math.abs(err)>math.abs(T.last_err)+0.05 then T.sign=-(T.sign or 1) end
    T.last_err=err
    local right=err*(T.sign or 1)>0
    key(29,right);key(28,not right);T.turning=true;T.ticks=0;T.wait=n
    return nil
   end
   -- what one fine turn is worth is measured (as K.transporter_ui does): a fixed guess four times too small swung past the
   -- person and back until the tries were gone. Within half a fine turn is as near as they come.
   if T.fine_from then
    local turned=math.abs(wrap(yaw-T.fine_from.yaw))/T.fine_from.n
    if turned>0.002 then T.yaw_rate=turned end
    T.fine_from=nil
   end
   local rate=T.yaw_rate or K.UI_YAW_RATE
   if math.abs(err)>math.max(0.02,rate*0.55) and T.fines<K.UI_FINES then
    T.fines=T.fines+1
    local n=math.min(T.yaw_rate and 8 or 2,math.max(1,math.floor(math.abs(err)/rate+0.5)))
    T.fine_from={yaw=yaw,n=n}
    pulse(K.UI_FP_YAW,err>0 and 1 or -1,n)
    return nil
   end
   -- up to the person's head (its place is its feet), then the sweep down
   local up=math.atan2(p.y+K.TALK_HEAD-me.y,math.max(flat,0.3))
   T.phase='sweep';T.swept=0
   local n=math.floor(math.max(0,up+0.1)/K.UI_PITCH_RATE+0.5)
   if n>=1 then pulse(K.UI_FP_PITCH,-1,n) end
   return string.format('talk_faces %s distance=%.2f error=%.3f turns=%d fines=%d up=%.2f',T.person.name:gsub('%s','_'),flat,err,T.turns,T.fines,up)
  end
  -- the sweep: read, then one tick further down
  local r=K.crosshair_read(tools)
  local row
  if r and not T.seen[r.text] then T.seen[r.text]=true;row='talk_sees down='..T.swept..' '..r.text end
  -- the person chosen, or any person the crosshair offers a talk on (X4's own first-person talk): the click follows
  -- whom the crosshair names (T.hit.comp), not the person picked first
  if r and (r.comp==T.person.id or (r.text:find('name=Talk possible=true',1,true) and r.text:find('type=firstperson',1,true))) then
   T.hit=r
   if mode=='aim' then T.done=true else T.phase='click';T.ticks=0 end
   return 'talk_aimed down='..T.swept..' '..r.text
  end
  if T.swept>=K.TALK_SWEEP then
   T.done=true
   local n=0 for _ in pairs(T.seen) do n=n+1 end
   return 'talk_failed swept='..T.swept..' seen='..n..' (the crosshair never named '..T.person.id..') '..K.person_text(T.person)
  end
  T.swept=T.swept+1
  pulse(K.UI_FP_PITCH,1,1)
  return row
 end
 return T
end
-- ==== Benches on foot (core op bench_use; action test bench; 13 Dec) ====
-- The owner (13 Dec): player 2 could not use the ship modification workbench at a shipyard nor the crafting bench aboard
-- the Hyperion. A bench is a part of a room (a connection of the room's template, its group 'workbench' or
-- 'inventoryworkbench'); its Use is the action of the bench's UI message, which X4's room scanners make for the rooms
-- they hold. The bench parts of the dock-area corners, in the corner room's own frame (the game's interior templates):
-- KIND 'mod' = the ship modification workbench, 'craft' = a crafting bench.
K.BENCHES={
 corner_arg_standard_shipdealer_01={mod={x=-9.66,y=4.0,z=0.0,conn='connection28'},craft={x=-8.19,y=4.51,z=2.26,conn='connection35'}},
 corner_arg_standard_inventorytrader_01={craft={x=-4.38,y=4.5,z=6.64,conn='connection06'}},
 corner_arg_standard_shipequipment_01={craft={x=7.95,y=4.49,z=3.51,conn='connection17'}},
}
-- (b1fix run, 13 Dec: a sweep begun at the computed angle never named the bench, and 40 fine yaw pulses left a 0.175 rad
-- error: the room frame's height is not the guess. Now the sweep begins level and goes to 1.4 rad down; at most 6 fines.)
K.BENCH_NEAR,K.BENCH_EYE,K.BENCH_TOP,K.BENCH_SWEEP,K.BENCH_SIDES,K.BENCH_FINES=1.1,1.7,0.45,100,{0,-0.25,0.25},6
-- (the yaw axis's first rate a pulse = the measured 0.0709 on foot, then measured; 3 ticks' settling between
-- two sweep pulses, so that three sides fit the step's window)
K.BENCH_YAW_RATE,K.BENCH_SETTLE=0.0709,3
-- The room this client's walking player stands in: its ID digits and its macro (without '_macro').
function K.bench_room(tools)
 for _,line in ipairs({'UniverseID GetPlayerID(void);','UniverseID GetContextByClass(UniverseID,const char*,bool);'}) do pcall(ffi.cdef,line) end
 local ok,room=pcall(function() return tools.C.GetContextByClass(tools.C.GetPlayerID(),'room',false) end)
 if not ok or tonumber(room)==0 then return nil,nil end
 local id=(tostring(room):gsub('ULL$',''))
 local okm,macro=pcall(tools.env.GetComponentData,tools.env.ConvertStringToLuaID(id),'macro')
 return id,okm and tostring(macro):gsub('_macro$','') or '?'
end
-- What the crosshair names now, with the message's connection (a bench is a connection of its room): K.crosshair_read's
-- table plus conn, and conn= in its text.
function K.bench_read(tools)
 local r=K.crosshair_read(tools)
 if not r then return nil end
 local okd,d=pcall(function() return tools.C.GetMessageDetails3(r.id) end)
 r.conn=okd and d.connectionName~=nil and ffi.string(d.connectionName):lower() or '?'
 r.text=r.text..' conn='..r.conn
 return r
end
-- gate.person_look's count of the room scanners that hold a component's room (the room scanner fix; '-' without it).
function K.bench_scanned(tools,id)
 if not (tools.gate.person_look and id) then return '-' end
 local ok,row=pcall(tools.gate.person_look,tonumber(id))
 return ok and row and tostring(row):match('scanned=(%-?%d+)') or '-'
end
-- The use of a bench as a person does it: the bench of KIND in the corner room the player stands in, walked up to by the
-- closed-loop walker in the room's frame (K.BENCH_NEAR), faced by the turn keys and the FP_YAW axis, the view tilted to
-- above the bench top and swept down a tick at a time with the crosshair read after each (at the three yaw offsets of
-- K.BENCH_SIDES), until the crosshair names the bench (its connection, or its room with a possible action that is not a
-- talk); then the click (TARGETMOUSE_SELECT, a left click on foot) and K.TALK_AFTER ticks later the result row. Mode
-- 'aim': no click. Rows 'bench_target ...', the walk's, 'bench_sees ...' (each new crosshair text), 'bench_aimed ...' or
-- 'bench_failed ...', then 'bench_result clicked=.. at_click=.. menus=..'. Every row names scanned= (the room's scanners).
function K.bench_use(tools,kind,mode)
 local T={phase='pick',ticks=0,held={},turns=0,fines=0,seen={},side=1,reads={none=0,other=0},still=0,rate=K.BENCH_YAW_RATE}
 local function key(id,on)
  on=on and true or false
  if (T.held[id] or false)~=on then T.held[id]=on;tools.gate.pilot_stock_inject('state',id,on and 1 or 0) end
 end
 local function wrap(x) return (x+math.pi)%(2*math.pi)-math.pi end
 local function pulse(axis,value,n) T.pulse={axis=axis,value=value,left=math.max(1,math.floor(n+0.5)),on=false};T.ticks=K.UI_PULSE_GAP end
 local function menus()
  local parts={}
  for _,name in ipairs({'ShipConfigurationMenu','CraftingMenu'}) do
   local menu=tools.menu(name)
   if menu and menu.shown then parts[#parts+1]=name..':'..tostring(menu.mode) end
  end
  return #parts>0 and table.concat(parts,',') or 'none'
 end
 function T.start() return 'uses the '..tostring(kind)..' bench of its room' end
 function T.release()
  key(28,false);key(29,false);key(27,false)
  if T.walk then T.walk.release() end
  if T.pulse and T.pulse.on then tools.gate.pilot_stock_inject('range',T.pulse.axis,0) end
 end
 function T.step(i)
  if T.done then return nil end
  T.ticks=T.ticks+1
  if T.phase=='pick' then
   local room,macro=K.bench_room(tools)
   if not room then if i%150==0 then return 'bench waits: not in a room' end return nil end
   local B=(K.BENCHES[macro] or {})[kind]
   if not B then T.done=true;return 'bench_failed no_bench kind='..tostring(kind)..' room='..room..'/'..macro end
   T.room,T.macro,T.bench=room,macro,B
   T.io=K.walk_io(tools,room)
   T.walker=K.walker(T.io,function() return {x=B.x,z=B.z,last=true} end,{tol=K.BENCH_NEAR,model=K.walk_model(tools.own_slot),name='bench'})
   T.phase='walk';T.ticks=0
   return string.format('bench_target kind=%s room=%s/%s conn=%s at=%.2f/%.2f/%.2f scanned=%s',kind,room,macro,B.conn,B.x,B.y,B.z,K.bench_scanned(tools,room))
  elseif T.phase=='walk' then
   local row=T.walker.step()
   if T.walker.done then
    local me=T.io.pose()
    local flat=me and math.sqrt((T.bench.x-me.x)^2+(T.bench.z-me.z)^2) or 99
    -- a bench's body may stop the walk short of its part's place: the look goes on when the player stands near it
    if not T.walker.ok and flat>2.5 then T.done=true;return 'bench_failed walk distance='..string.format('%.2f',flat)..' '..tostring(row) end
    T.phase='turn';T.ticks=0
    return string.format('bench_walked ok=%s distance=%.2f',tostring(T.walker.ok),flat)
   end
   return row
  elseif T.phase=='click' then
   if T.ticks==1 then
    T.how=tools.gate.pilot_stock_local('state',K.UI_SELECT,1)==1 and 'local' or tools.gate.pilot_stock_inject('state',K.UI_SELECT,1)==1 and 'record' or 'refused'
    return 'bench_click '..T.how
   end
   if T.ticks==3 then
    if T.how=='local' then tools.gate.pilot_stock_local('state',K.UI_SELECT,0) elseif T.how=='record' then tools.gate.pilot_stock_inject('state',K.UI_SELECT,0) end
    return nil
   end
   if T.ticks>=K.TALK_AFTER then
    T.done=true
    return 'bench_result clicked='..tostring(T.how)..' kind='..tostring(kind)..' at_click='..(T.hit and T.hit.text or '-')..' menus='..menus()..' scanned='..K.bench_scanned(tools,T.room)
   end
   return nil
  end
  -- the look: an axis pulse in progress, the view's settling, a turn's keys
  if T.pulse then
   local P=T.pulse
   if P.on then tools.gate.pilot_stock_inject('range',P.axis,0);P.on=false;T.ticks=0;return nil end
   if T.ticks<K.UI_PULSE_GAP then return nil end
   if P.left>0 then P.left=P.left-1;tools.gate.pilot_stock_inject('range',P.axis,P.value);P.on=true;T.ticks=0;return nil end
   T.pulse=nil;T.ticks=0;T.wait=T.settle or K.UI_SETTLE;T.settle=nil;return nil
  end
  if T.wait and T.ticks<T.wait then return nil end
  T.wait=nil
  if T.turning then key(28,false);key(29,false);T.turning=nil;T.ticks=0;T.wait=K.UI_SETTLE;return nil end
  local me=T.io.pose()
  if not me then T.done=true;return 'bench_failed no_pose room='..tostring(T.room) end
  local B=T.bench
  local dx,dz=B.x-me.x,B.z-me.z
  local flat=math.sqrt(dx*dx+dz*dz)
  local err=wrap(math.atan2(dx,dz)+K.BENCH_SIDES[T.side]-me.yaw)
  if T.phase=='turn' then
   -- what the last move did to the facing, one row each (b1fix: 8 turns and 40 fines ended at the same error 0.175, so
   -- the facing never moved or swung to and fro; now seen): a facing that did not move three times ends the turning,
   -- and the yaw axis's rate a pulse is measured from the move before (measured 0.0709 on foot, not 0.016)
   local row
   if T.from then
    local moved=wrap(me.yaw-T.from.yaw)
    if T.from.kind=='fine' and math.abs(moved)>0.002 then T.rate=math.abs(moved)/T.from.n end
    T.still=math.abs(moved)<=0.002 and T.still+1 or 0
    row=string.format('bench_look side=%d %s n=%d yaw=%.3f moved=%.3f err=%.3f rate=%.4f',T.side,T.from.kind,T.from.n,me.yaw,moved,err,T.rate)
    T.from=nil
   end
   if T.still<3 and math.abs(err)>K.FOOT_TURN*0.5 and T.turns<8 then
    local n=math.max(1,math.floor(math.abs(err)/K.FOOT_TURN+0.5))
    T.turns=T.turns+1
    if T.last_err and math.abs(err)>math.abs(T.last_err)+0.05 then T.sign=-(T.sign or 1) end
    T.last_err=err
    local right=err*(T.sign or 1)>0
    key(29,right);key(28,not right);T.turning=true;T.ticks=0;T.wait=n
    T.from={kind='turn',n=n,yaw=me.yaw}
    return row
   end
   if T.still<3 and math.abs(err)>0.02 and T.fines<K.BENCH_FINES then
    T.fines=T.fines+1
    local n=math.min(4,math.max(1,math.floor(math.abs(err)/T.rate+0.5)))
    pulse(K.UI_FP_YAW,err>0 and 1 or -1,n)
    T.from={kind='fine',n=n,yaw=me.yaw}
    return row
   end
   -- the view down to a little above the bench top (the player's place is its feet, the eye K.BENCH_EYE above them):
   -- logged only; the sweep goes from the view's own pitch (level after a walk) down K.BENCH_SWEEP pulses
   local down=math.atan2(me.y+K.BENCH_EYE-(B.y+K.BENCH_TOP),math.max(flat,0.3))
   T.phase='sweep';T.swept=0;T.tilted=0
   return string.format('bench_faces side=%d distance=%.2f error=%.3f turns=%d fines=%d still=%d rate=%.4f yaw=%.3f at=%.2f/%.2f/%.2f down=%.2f',
    T.side,flat,err,T.turns,T.fines,T.still,T.rate,me.yaw,me.x,me.y,me.z,down)..(row and ' | '..row or '')
  end
  -- the sweep: read, one row for every read (side, pulses down, the facing), then one pulse further down
  local r=K.bench_read(tools)
  local row=string.format('bench_read side=%d down=%d yaw=%.3f err=%.3f %s',T.side,T.swept,me.yaw,err,r and r.text or 'none')
  if not r then T.reads.none=T.reads.none+1
  elseif not T.seen[r.text] then T.seen[r.text]=true end
  if r and (r.conn==B.conn or (r.comp==T.room and r.possible=='true' and not r.text:find('name=Talk',1,true))) then
   T.hit=r
   if mode=='aim' then T.done=true else T.phase='click';T.ticks=0 end
   return 'bench_aimed side='..T.side..' down='..T.swept..' '..r.text..' scanned='..K.bench_scanned(tools,T.room)
  end
  if r then T.reads.other=T.reads.other+1 end
  if T.swept>=K.BENCH_SWEEP then
   if T.side<#K.BENCH_SIDES then
    -- the view level again, the next yaw offset
    pulse(K.UI_FP_PITCH,-1,T.swept+T.tilted)
    T.side=T.side+1;T.phase='turn';T.turns=0;T.fines=0;T.last_err=nil;T.still=0;T.from=nil
    return row
   end
   T.done=true
   local n=0 for _ in pairs(T.seen) do n=n+1 end
   return 'bench_failed swept='..T.swept..' sides='..#K.BENCH_SIDES..' seen='..n..' none='..T.reads.none..' other='..T.reads.other..' (the crosshair never named '..B.conn..' of '..T.room..') scanned='..K.bench_scanned(tools,T.room)..' | '..row
  end
  T.swept=T.swept+1
  pulse(K.UI_FP_PITCH,1,1);T.settle=K.BENCH_SETTLE
  return row
 end
 return T
end
-- The figure counts as arrived only when it stands still within K.TRAIL_ARRIVED of the place the walk ends (or has stood
-- still K.TRAIL_GIVE_UP ticks): it also stands still on its way, at a door that opens before it (run of 21 Nov 20:45
-- let it go at a door, 7 m short, and the door closed between the player and the booth).
K.TRAIL_FIGURE,K.TRAIL_ARRIVED,K.TRAIL_GIVE_UP=2.0,3.0,900
function K.foot_follow(tools,figure,final,distance,release)
 local T={crumbs={},still=0,tick=0}
 local function arrived()
  if T.still<K.TRAIL_STILL then return false end
  if T.still>=K.TRAIL_GIVE_UP then return true end
  local goal,at=final(),T.last
  return goal and at and math.sqrt((goal.x-at.x)^2+(goal.z-at.z)^2)<=K.TRAIL_ARRIVED or false
 end
 local function target()
  local me=tools.foot_pose(tools.own_slot)
  if not T.released and arrived() then
   T.released=true
   if release then pcall(release) end
   local at=T.last
   while at and T.crumbs[#T.crumbs] and math.sqrt((T.crumbs[#T.crumbs].x-at.x)^2+(T.crumbs[#T.crumbs].z-at.z)^2)<=K.TRAIL_FIGURE do table.remove(T.crumbs) end
  end
  while me and T.crumbs[1] and math.sqrt((T.crumbs[1].x-me.x)^2+(T.crumbs[1].z-me.z)^2)<=K.TRAIL_NEAR do table.remove(T.crumbs,1) end
  if T.crumbs[1] then return T.crumbs[1] end
  if T.released then return final() end
  return nil
 end
 local walk=K.foot_walk(tools,target,distance)
 local step=walk.step
 function walk.step(i)
  T.tick=T.tick+1
  -- (none once the figure is let go: it walks back to its player then, and its way back is no trail)
  if T.tick%K.TRAIL_EVERY==0 and not T.released then
   local f=figure()
   if f then
    local last=T.crumbs[#T.crumbs] or T.last
    if not last or math.sqrt((f.x-last.x)^2+(f.z-last.z)^2)>=K.TRAIL_STEP then
     T.crumbs[#T.crumbs+1]={x=f.x,y=f.y,z=f.z,crumb=true};T.last=T.crumbs[#T.crumbs];T.still=0
    else T.still=T.still+K.TRAIL_EVERY end
   end
  end
  local out=step(i)
  if out and i%60==0 then out=out..' crumbs='..#T.crumbs..' still='..T.still end
  return out
 end
 return walk
end
-- ==== Walking on foot, closed loop (K.walker; ops walk_to, walk_route, walk_trail) ====
-- Why the walks above failed (elev-4's takes of 9 Dec, onfoottalk): K.foot_walk counts STEPS, not state. It never reads
-- its own facing (it guesses it from ten steps of motion and adds turn-steps x K.FOOT_TURN), settles for fixed 6 / 8
-- steps and calls itself stuck when ten steps move less than 0.5 m. Three things move under it: the step rate (the
-- session default native_gate_tick_dynamic: 20..60 steps a second by load, so a step's walk and turn differ by build and
-- by load: elev-4's takes ran at 19.6, 23.5 and 25.3 steps a second), the input delay (the relay's adaptive pilot delay:
-- a key acts some steps after the step that pressed it), and X4's turn key, which speeds up while held (one step turns
-- 0.016..0.03 rad, a held key 0.23). The same plan then turns and walks other amounts on another build: overshoots to a
-- wall, false "stuck" quarter turns into side rooms and corners, circling.
-- K.walker reads the body's place AND facing every step (gate.pilot_foot_place: the simulation's transform in the frame of
-- a ship or station, the same frame through every room of it), and learns what it needs as it goes, in steps of its own
-- inputs: how many steps an input takes to show (latency), how far a turn key held N steps turns, how far forward held N
-- steps walks, how far the body coasts after the key is let go, the walking speed a step. Every input is followed by a
-- settle that waits for its answer and then for the body to be still (state, not a step count). On the spot it turns
-- with holds that are predicted to stay short of the error (never past it) and reads the facing again; walking, it
-- corrects with short taps once the last one has shown; it stops early enough to coast into the place, and ends with
-- measured steps. A stuck detector (no progress over a window scaled by the measured latency) backs off and side-steps,
-- and after K.WALK.RECOVER_MAX tries without progress the walk FAILS LOUDLY: 'walk_failed why=... at= yaw= target= d=
-- best= where= model='. Nothing here is a function of the step rate. The walker runs on its own client only; its
-- outputs are the slot's recorded walking inputs (gate.pilot_stock_inject), replayed on every client: it cannot part a
-- session. Keys: FP_MOVE_FORWARD 26, BACK 27, TURN_LEFT 28, TURN_RIGHT 29, strafe 32/33.
K.WALK={FWD=26,BACK=27,LEFT=28,RIGHT=29,SIDE={32,33},TOL=0.4,PASS=0.7,LIMIT=3600,
 STILL=0.004,STILL_YAW=0.004,STILL_N=2,SEEN=0.006,SEEN_YAW=0.006,ANSWER_MAX=90,
 TURN1=0.02,TURN_RATE=0.12,STEP1=0.04,SPEED=0.05,TURN_MAX_N=40,STEP_MAX_N=30,TAP_MAX_N=3,
 WALK_TURN=0.6,NEAR_TURN=0.35,AIM_MIN=0.035,AIM_MAX=0.3,FACE_TOL=0.06,STUCK_MIN=12,RECOVER_MAX=4,NEAR_STEPS=12,
 AIM_TRIES=16,NO_POSE=300,ROW_EVERY=150,BACK_STEP=0.4,SIDE_STEP=0.4,DOOR_WAIT=120}
-- What a client has learned of its own player's walking (latency, turns, steps, coast, speed): kept between walks.
K.walk_models={}
function K.walk_model(key)
 local m=K.walk_models[key or 'own']
 if not m then m={sign=1,turn={},step={},flips=0};K.walk_models[key or 'own']=m end
 return m
end
local function wk_wrap(a) return (a+math.pi)%(2*math.pi)-math.pi end
local function wk_ema(old,new,alpha) if not old then return new end return old+(new-old)*(alpha or 0.5) end
-- The amount a hold of n steps gives, from the learned table (interpolated; past the known ends by the per-step slope).
function K.walk_predict(tab,n,first,slope)
 if tab[n] then return tab[n] end
 local lo,hi
 for k in pairs(tab) do
  if k<n and (not lo or k>lo) then lo=k end
  if k>n and (not hi or k<hi) then hi=k end
 end
 if lo and hi then return tab[lo]+(tab[hi]-tab[lo])*(n-lo)/(hi-lo) end
 if lo then return tab[lo]+(n-lo)*slope end
 if hi then return tab[hi]*n/hi end
 return first+(n-1)*slope
end
-- The longest hold whose predicted amount stays within `want` (at least one step).
function K.walk_pick(tab,want,first,slope,nmax)
 local n=1
 while n<nmax and K.walk_predict(tab,n+1,first,slope)<=want do n=n+1 end
 return n
end
function K.walk_model_text(M)
 local function f(v) return v and string.format('%.3f',v) or '-' end
 return string.format('lat=%s turn1=%s rate=%s step1=%s v=%s coast=%s sign=%d',M.lat and tostring(M.lat) or '-',f(M.turn[1]),f(M.rate),f(M.step[1]),f(M.v),f(M.coast),M.sign)
end
-- io: pose() -> {x,y,z,yaw} or nil (yaw = atan2 of the forward axis' x, z), key(id, on), where() -> text (optional).
-- legs: a list of {x=, z=} (the last one is the place; the others are passed within opts.pass) or a function answering
-- the current leg {x=, z=, last=true|false} (nil: nothing to walk to yet). opts: tol, pass, face={x=,z=}, model, name.
function K.walker(io,legs,opts)
 opts=opts or {}
 local Wc=K.WALK
 local M=opts.model or K.walk_model()
 local tol,pass=opts.tol or Wc.TOL,opts.pass or Wc.PASS
 local W={n=0,leg=1,stops=0,taps=0,recover=0,phase='start',done=false,ok=false}
 local held={}
 local P,prev,A,tap
 local nopose=0
 local leg_from,leg_steps,leg_stops,leg_taps,leg_rec,leg_off=nil,0,0,0,0,0
 local best,best_at_rec,hist,dmin=math.huge,math.huge,{},math.huge
 local near_steps,aim_tries=0,0
 local function key(id,on)
  on=on and true or false
  if (held[id] or false)~=on then held[id]=on;io.key(id,on) end
 end
 local function release_all() for id,on in pairs(held) do if on then key(id,false) end end end
 W.release=release_all
 local function count() return type(legs)=='table' and #legs or 1 end
 local function current()
  if type(legs)=='function' then return legs() end
  local l=legs[W.leg]
  if not l then return nil end
  return {x=l.x or l[1],z=l.z or l[2],last=W.leg>=#legs}
 end
 local function where() if io.where then local ok,t=pcall(io.where);if ok and t then return tostring(t) end end return '-' end
 local function fail(why,T)
  release_all();W.done=true;W.ok=false;W.phase='failed'
  local d=T and P and math.sqrt((T.x-P.x)^2+(T.z-P.z)^2) or -1
  local err=T and P and wk_wrap(math.atan2(T.x-P.x,T.z-P.z)-P.yaw) or 0
  W.why=why
  W.row=string.format('walk_failed why=%s name=%s leg=%d/%d at=%s yaw=%s target=%s d=%.2f best=%.2f err=%.2f steps=%d stops=%d recover=%d where=%s model=%s',
   why,tostring(opts.name or '-'),W.leg,count(),P and string.format('%.2f/%.2f/%.2f',P.x,P.y or 0,P.z) or 'none',P and string.format('%.2f',P.yaw) or '-',
   T and string.format('%.2f/%.2f',T.x,T.z) or 'none',d,best<math.huge and best or -1,err,W.n,W.stops,W.recover,where(),K.walk_model_text(M))
  return W.row
 end
 W.fail=fail
 -- an input held n steps (n=nil: until stop_hold), then its settle; done(res) with res={moved, turned, lat, answered}
 local function begin(keys,n,kind,done)
  for _,id in ipairs(keys) do key(id,true) end
  A={keys=keys,n=n,held=0,kind=kind,from=P,prev=P,t0=W.n,still=0,turned=0,done=done,settle=false}
 end
 local function stop_hold()
  if A and not A.settle then for _,id in ipairs(A.keys) do key(id,false) end A.settle=true;A.rel=P;A.t_rel=W.n end
 end
 local function run_action()
  local a=A
  if not a.settle then
   a.held=a.held+1
   if (a.n and a.held>=a.n) or (a.until_moved and math.sqrt((P.x-a.from.x)^2+(P.z-a.from.z)^2)>=a.until_moved) then stop_hold() end
  end
  local dp=math.sqrt((P.x-a.prev.x)^2+(P.z-a.prev.z)^2)
  -- summed step by step: the difference of the ends alone reads a turn of more than half a circle as one the other way
  -- round, and the walker then flips its turn sense to and fro and never learns (md-0294g-oberth-3c4, 26 Dec)
  local dyaw=wk_wrap(P.yaw-a.prev.yaw)
  local dy=math.abs(dyaw)
  a.turned=a.turned+dyaw
  if not a.seen and (dp>Wc.SEEN or dy>Wc.SEEN_YAW) then a.seen=W.n-a.t0 end
  a.dp,a.prev=dp,P
  if a.settle then
   if dp<Wc.STILL and dy<Wc.STILL_YAW then a.still=a.still+1 else a.still=0 end
   local lat=M.lat or 1
   local finished=(a.seen and a.still>=Wc.STILL_N and W.n-a.t_rel>=math.min(lat,8)) or
    (not a.seen and W.n-a.t0>Wc.ANSWER_MAX) or (W.n-a.t_rel>Wc.ANSWER_MAX+120)
   if finished then
    A=nil
    local res={moved=math.sqrt((P.x-a.from.x)^2+(P.z-a.from.z)^2),turned=a.turned,lat=a.seen,answered=a.seen~=nil,
     coast=a.rel and math.sqrt((P.x-a.rel.x)^2+(P.z-a.rel.z)^2) or 0,held=a.held}
    if a.seen and a.seen>=1 and a.seen<=Wc.ANSWER_MAX then M.lat=math.max(1,math.floor(wk_ema(M.lat,a.seen,0.5)+0.5)) end
    return a.done(res)
   end
  end
  return nil
 end
 local function aim_tol(d)
  local t=math.atan2(math.max(0.25*tol,0.08),math.max(d,0.05))
  return math.min(Wc.AIM_MAX,math.max(Wc.AIM_MIN,t,(M.turn[1] or 0)*0.6))
 end
 local function turn_key(e) return ((e>0)==(M.sign>0)) and Wc.RIGHT or Wc.LEFT end
 local function start_turn(e,then_phase)
  local n=K.walk_pick(M.turn,math.abs(e),M.turn[1] or Wc.TURN1,M.rate or Wc.TURN_RATE,Wc.TURN_MAX_N)
  if not M.rate then n=math.min(n,6) end   -- no held turn measured yet: a short one first
  aim_tries=aim_tries+1
  begin({turn_key(e)},n,'turn',function(res)
   if not res.answered then W.dead=(W.dead or 0)+1;W.phase=then_phase;return nil end
   W.dead=0
   if math.abs(res.turned)>0.01 and res.turned*e<0 then   -- the other way round: an overshoot never turns against the error
    M.sign=-M.sign;M.flips=M.flips+1
   else
    M.turn[n]=wk_ema(M.turn[n],math.abs(res.turned),0.5)
    if n>=3 and M.turn[1] then M.rate=wk_ema(M.rate,math.max(0.005,(math.abs(res.turned)-M.turn[1])/(n-1)),0.5) end
   end
   W.phase=then_phase
   return nil
  end)
  W.phase='acting'
 end
 local function leg_row(T,ok)
  local row=string.format('leg n=%d/%d to=%.2f/%.2f at=%.2f/%.2f steps=%d stops=%d taps=%d recover=%d off=%.2f %s',W.leg,count(),T.x,T.z,P.x,P.z,leg_steps,leg_stops,leg_taps,leg_rec,leg_off,ok and 'ok' or 'rough')
  leg_from,leg_steps,leg_stops,leg_taps,leg_rec,leg_off={x=P.x,z=P.z},0,0,0,0,0
  return row
 end
 local function next_leg(T)
  local row=leg_row(T,leg_rec==0)
  W.leg=W.leg+1;best,best_at_rec,dmin,hist,near_steps,aim_tries=math.huge,math.huge,math.huge,{},0,0;W.recover_leg=0
  return row
 end
 local function finish(T)
  local row=leg_row(T,leg_rec==0)
  release_all();W.done=true;W.ok=true;W.phase='done'
  local d=math.sqrt((T.x-P.x)^2+(T.z-P.z)^2)
  W.row=string.format('there after=%d d=%.2f at=%.2f/%.2f/%.2f yaw=%.2f legs=%d stops=%d taps=%d recover=%d model=%s | %s',W.n,d,P.x,P.y or 0,P.z,P.yaw,count(),W.stops,W.taps,W.recover,K.walk_model_text(M),row)
  return W.row
 end
 local function blocked(T,why)
  -- the first stop at a place: a door (X4 opens one while someone stands at its trigger, and its opening takes a while:
  -- wc1, 9 Dec, the Envoy's corridor) is waited for, standing, before any back-off that would take the player away from it
  if not (W.door_at and math.sqrt((P.x-W.door_at.x)^2+(P.z-W.door_at.z)^2)<0.6) then
   W.door_at={x=P.x,z=P.z};W.doorwaits=(W.doorwaits or 0)+1;W.phase='acting'
   begin({},Wc.DOOR_WAIT,'wait',function() W.phase='aim';hist={};dmin=math.huge;return nil end)
   return string.format('walk_waits why=%s at=%.2f/%.2f d=%.2f (a door?)',why,P.x,P.z,math.sqrt((T.x-P.x)^2+(T.z-P.z)^2))
  end
  W.recover=W.recover+1;leg_rec=leg_rec+1;W.recover_leg=(W.recover_leg or 0)+1
  if best<best_at_rec-0.3 then best_at_rec=best;W.recover_leg=1 end
  if W.recover_leg>Wc.RECOVER_MAX then return fail('stuck_'..why,T) end
  local w=math.max(Wc.STUCK_MIN,2*(M.lat or 3)+4)
  -- the same side twice (a pillar is passed by steps that add up), then the other side
  local side=Wc.SIDE[(math.floor((W.recover_leg-1)/2)%2)+1]
  W.phase='acting'
  begin({Wc.BACK},3*w,'back',function()
   begin({side},3*w,'side',function() W.phase='aim';hist={};dmin=math.huge;return nil end)
   A.until_moved=Wc.SIDE_STEP
   W.phase='acting'
   return nil
  end)
  A.until_moved=Wc.BACK_STEP
  return string.format('walk_blocked why=%s n=%d at=%.2f/%.2f d=%.2f best=%.2f side=%d',why,W.recover,P.x,P.z,math.sqrt((T.x-P.x)^2+(T.z-P.z)^2),best,side)
 end
 function W.start() return 'walks '..tostring(opts.name or '')..' legs='..count()..' tol='..tol end
 function W.timeout()
  if W.done then return nil end
  return fail('out_of_time',P and current() or nil)
 end
 function W.step()
  if W.done then return nil end
  W.n=W.n+1
  local p=io.pose()
  if not p or not p.x or not p.yaw then
   nopose=nopose+1
   if A or tap then release_all();A=nil;tap=nil end
   if nopose>=Wc.NO_POSE then return fail('no_pose',nil) end
   return W.n%Wc.ROW_EVERY==0 and 'walk waits for its place' or nil
  end
  nopose=0
  prev,P=P,p
  if not leg_from then leg_from={x=P.x,z=P.z} end
  local T=current()
  if not T then if A then return run_action() end return W.n%Wc.ROW_EVERY==0 and 'walk waits for its place to go' or nil end
  leg_steps=leg_steps+1
  local dx,dz=T.x-P.x,T.z-P.z
  local d=math.sqrt(dx*dx+dz*dz)
  local e=wk_wrap(math.atan2(dx,dz)-P.yaw)
  -- a moving target (a trail's next crumb): the nearest so far was another place's
  if W.tx~=T.x or W.tz~=T.z then W.tx,W.tz=T.x,T.z;dmin=math.huge end
  if d<best then best=d end
  -- how far off the straight line of this leg (a door frame grazed shows here)
  do
   local lx,lz=T.x-leg_from.x,T.z-leg_from.z
   local ll=math.sqrt(lx*lx+lz*lz)
   if ll>0.05 then local off=math.abs((P.x-leg_from.x)*lz-(P.z-leg_from.z)*lx)/ll;if off>leg_off then leg_off=off end end
  end
  local final=T.last==true
  local my_tol=final and tol or (T.tol or pass)
  -- an input on its way: its settle, and while walking the walk's own checks
  if A then
   if A.kind=='walk' and not A.settle then
    A.walked=(A.walked or 0)+1
    local dp=prev and math.sqrt((P.x-prev.x)^2+(P.z-prev.z)^2) or 0
    if A.seen and A.walked-A.seen>3 and dp>0.3*(M.v or Wc.SPEED) then M.v=wk_ema(M.v,dp,0.2) end
    -- a tap in progress
    if tap then
     tap.left=tap.left-1
     if tap.left<=0 then key(tap.id,false);tap.off=W.n;tap.id=nil end
     if tap.off and W.n-tap.off>(M.lat or 4)+1 then tap=nil end
    end
    if d<dmin then dmin=d end
    hist[#hist+1]={x=P.x,z=P.z,d=d}
    if #hist>240 then table.remove(hist,1) end
    local lat=M.lat or 3
    local stop_d=(M.coast or (M.v or Wc.SPEED)*(lat+2))+0.25*my_tol
    if not final and (d<=my_tol or (dmin<=my_tol*1.6 and d>dmin+0.15)) then
     local row=next_leg(T)
     return row
    elseif final and d<=stop_d then stop_hold();W.stops=W.stops+1;leg_stops=leg_stops+1
    elseif math.abs(e)>Wc.WALK_TURN or (d<1.5 and math.abs(e)>Wc.NEAR_TURN) or (dmin<2 and d>dmin+0.3) then stop_hold();W.stops=W.stops+1;leg_stops=leg_stops+1
    elseif not A.seen and A.walked>Wc.ANSWER_MAX then stop_hold();A.blocked='no_motion'
    else
     local w=math.max(Wc.STUCK_MIN,2*lat+4)
     if A.seen and #hist>w then
      local o=hist[#hist-w]
      local disp=math.sqrt((P.x-o.x)^2+(P.z-o.z)^2)
      local expect=(M.v or Wc.SPEED)*w
      if disp<0.3*expect then stop_hold();A.blocked='blocked'
      elseif o.d-d<0.2*expect and math.abs(e)<0.3 then stop_hold();A.blocked='sliding' end
     end
     if not A.settle and not tap then
      local steer=math.min(0.25,math.max(0.04,math.atan2(0.15,math.max(d,0.1))))
      if math.abs(e)>steer and (not W.tap_end or W.n-W.tap_end>lat+1) then
       local n=math.min(Wc.TAP_MAX_N,K.walk_pick(M.turn,math.abs(e)*0.8,M.turn[1] or Wc.TURN1,M.rate or Wc.TURN_RATE,Wc.TAP_MAX_N))
       tap={id=turn_key(e),left=n};key(tap.id,true);W.taps=W.taps+1;leg_taps=leg_taps+1;W.tap_end=W.n+n
      end
     end
    end
    if A.settle and tap then if tap.id then key(tap.id,false) end tap=nil end
   end
   local row=run_action()
   if row then return row end
   if W.done then return W.row end
   return W.n%Wc.ROW_EVERY==0 and string.format('walking leg=%d/%d d=%.2f err=%.2f phase=%s at=%.2f/%.2f',W.leg,count(),d,e,A and A.kind or W.phase,P.x,P.z) or nil
  end
  -- between inputs: arrived, the face at the end, a turn on the spot, measured steps near the place, a walk
  if W.phase=='blocked' then local why=W.block;W.phase='aim';return blocked(T,why) end
  if final and d<=my_tol then
   if opts.face then
    local fe=wk_wrap(math.atan2(opts.face.x-P.x,opts.face.z-P.z)-P.yaw)
    if math.abs(fe)>math.max(Wc.FACE_TOL,(M.turn[1] or 0)*0.6) and (W.face_tries or 0)<Wc.AIM_TRIES then
     W.face_tries=(W.face_tries or 0)+1;start_turn(fe,'aim');return nil
    end
   end
   return finish(T)
  end
  if aim_tries>Wc.AIM_TRIES then
   if math.abs(e)>0.4 then return fail(W.dead and W.dead>=3 and 'turn_no_effect' or 'cannot_aim',T) end
  end
  if (W.dead or 0)>=3 then return fail('turn_no_effect',T) end
  if math.abs(e)>aim_tol(d) and aim_tries<=Wc.AIM_TRIES then start_turn(e,'aim');return nil end
  aim_tries=0
  local near=final and d<=(M.coast or 0)+3*(M.v or Wc.SPEED)+my_tol+0.2
  if near then
   near_steps=near_steps+1
   if near_steps>Wc.NEAR_STEPS then
    if d<=math.max(tol,1.5*(M.step[1] or 0)) then return finish(T) end
    return fail('cannot_settle',T)
   end
   local n=K.walk_pick(M.step,d,M.step[1] or Wc.STEP1,M.v or Wc.SPEED,Wc.STEP_MAX_N)
   begin({Wc.FWD},n,'step',function(res)
    if res.answered then M.step[n]=wk_ema(M.step[n],res.moved,0.5) end
    if not res.answered then W.phase='blocked';W.block='no_motion' else W.phase='aim' end
    return nil
   end)
   W.phase='acting'
   return nil
  end
  -- a walk: forward held until a stop of its own (above), then its settle
  hist,dmin={},math.huge
  begin({Wc.FWD},nil,'walk',function(res)
   W.phase='aim'
   return nil
  end)
  local a=A
  local done=a.done
  a.done=function(res)
   local r=done(res)
   if a.blocked then W.phase='blocked';W.block=a.blocked
   elseif res.answered and a.rel then M.coast=wk_ema(M.coast,res.coast,0.5) end
   return r
  end
  W.phase='acting'
  return nil
 end
 return W
end
-- The walker's io for this client's own walking player in the frame of SPACE: a ship key (K.ship_digits: 'elev:K', a
-- slot number), a component in decimal digits, or nil / 'station': the station (else container) its figure stands in.
function K.walk_io(tools,space)
 local function digits()
  if space==nil or space=='station' then
   local figure=tools.foot_figures and tools.foot_figures[tonumber(tools.own_slot)]
   if not figure or not tools.foot_frame then return nil end
   local f=tools.foot_frame(ffi.new('UniverseID',tools.env.ConvertStringTo64Bit(tostring(figure))))
   if tonumber(f)==0 then return nil end
   return (tostring(f):gsub('ULL$',''))
  end
  if type(space)=='string' and space:match('^%d+$') and #space>2 then return space end
  local ok,d=pcall(K.ship_digits,tools,space)
  return ok and d or nil
 end
 return {
  pose=function()
   local d=digits()
   if not d or not tools.gate.pilot_foot_place then return nil end
   local ok,x,y,z,fx,fz=pcall(tools.gate.pilot_foot_place,tonumber(tools.own_slot),tonumber(d))
   if not ok or not x or not fx or not fz or (fx==0 and fz==0) then return nil end
   return {x=x,y=y,z=z,yaw=math.atan2(fx,fz)}
  end,
  key=function(id,on) tools.gate.pilot_stock_inject('state',id,on and 1 or 0) end,
  where=function()
   local env=tools.env
   for _,line in ipairs({'UniverseID GetPlayerID(void);','UniverseID GetContextByClass(UniverseID,const char*,bool);'}) do pcall(ffi.cdef,line) end
   local room=tools.C.GetContextByClass(tools.C.GetPlayerID(),'room',false)
   local id=(tostring(room):gsub('ULL$',''))
   local okm,macro=pcall(env.GetComponentData,env.ConvertStringToLuaID(id),'macro')
   return 'room='..id..'/'..(okm and tostring(macro) or '?')..' space='..tostring(digits())
  end}
end
-- Many-tick op entries for a walker: its rows each tick, a loud end (an error: a chain stops at once with why=NAME:error)
-- on a failure or at the limit.
function K.walk_entries(by,at,op,W,limit)
 for i=1,limit do
  by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,scoped=true,call=function()
   if W.done then if W.ok then return nil end return nil end
   local row=(i==limit) and W.timeout() or W.step()
   if W.done and not W.ok and row then error(row,0) end
   return row end}
 end
end
-- A chain of script ops (the op chain): steps one after the other, each begun when the one before it has ended, for
-- runs whose steps wait for the game (fly and dock, then buy, then undock, then dock elsewhere...). A step is
--   {NAME,'wait',TICKS}
--   {NAME,'op',OP,...}                        the op, once (an op that runs over many ticks: to its last tick)
--   {NAME,'until',PATTERN,OP,...}             a many-tick op (dock_station, foot_meet) to its first answer that holds
--                                             PATTERN (a Lua pattern); none by its last tick ends the chain
--   {NAME,'poll',PATTERN,EVERY,TICKS,OP,...}  a reading op every EVERY ticks until its answer holds PATTERN; none within
--                                             TICKS ends the chain
--   {NAME,'try',PATTERN,EVERY,TICKS,OP,...}   the same, but none within TICKS is a row 'gave_up' and the chain goes on
--                                             (a check of something the later steps do not need)
-- Every answer is a row part 'step=NAME n=K at=I ok=true|false ANSWER' (I: ticks since the chain's start); the end is
-- 'chain_end ok=true steps=N/N' or 'chain_end ok=false steps=K/N why=NAME:error|never|limit'. A chain's ops run in the
-- presentation scope, where a person's click runs; a canonical op (a fixture of every client's plan) cannot be a step.
function K.chain(tools,steps,limit)
 local C={at=1,since=0,done=false}
 local compiled={}
 local function compile(step,from)
  local e={0}
  for i=from,#step do e[#e+1]=step[i] end
  if K.CANONICAL[e[2]] then error('ui replay script: a chain holds no canonical op ('..tostring(e[2])..')') end
  local by=K.script({e},0,tools)
  local last=0
  for t in pairs(by) do if t>last then last=t end end
  return by,last
 end
 for n,step in ipairs(steps or {}) do
  local kind,c=step[2],nil
  if kind=='wait' then c={ticks=step[3]}
  elseif kind=='op' then c={};c.by,c.last=compile(step,3)
  elseif kind=='until' then c={pattern=step[3]};c.by,c.last=compile(step,4)
  elseif kind=='poll' or kind=='try' then c={pattern=step[3],every=math.max(1,step[4]),ticks=step[5],polls=true,goes_on=kind=='try'};c.by=compile(step,6)
  else error('ui replay script: unknown chain step kind '..tostring(kind)) end
  c.kind,c.name=kind,tostring(step[1])
  compiled[n]=c
 end
 function C.step(i,S)   -- S: the module's frame state, given to each step's op as the plan's own entries get it (rc_drive's tick)
  if C.done then return nil end
  local out={}
  local function stop(why)
   C.done=true
   out[#out+1]='chain_end ok='..(why and 'false' or 'true')..' steps='..(why and C.at-1 or #compiled)..'/'..#compiled..(why and ' why='..why or '')
  end
  local c=compiled[C.at]
  if not c then stop()
  else
   local j,finished,failed=C.since,false,nil
   C.since=j+1
   if c.kind=='wait' then finished=j>=c.ticks
   else
    local due
    if c.polls then due=j%c.every==0 and c.by[0] or nil else due=c.by[j] end
    for _,x in ipairs(due or {}) do
     local ok,value=pcall(x.call,S)
     local hit=c.pattern and ok and value~=nil and tostring(value):find(c.pattern) and true or false
     if not ok then failed='error' end
     if hit then finished=true end
     -- a poll's misses: every tenth is a row, so a wait that never ends shows what it saw
     if not (x.quiet and ok and value==nil) and (not c.polls or hit or not ok or j%(c.every*10)==0) then
      out[#out+1]=string.format('step=%s n=%d at=%d ok=%s %s',c.name,C.at,i,tostring(ok),tostring(value))
     end
    end
    if c.kind=='op' then finished=j>=c.last
    elseif c.kind=='until' and not finished and j>=c.last then failed='never'
    elseif c.polls and not finished and j>=c.ticks then
     if c.goes_on then finished=true;out[#out+1]=string.format('step=%s n=%d at=%d ok=true gave_up',c.name,C.at,i) else failed='never' end
    end
   end
   if failed then stop(c.name..':'..failed)
   elseif finished then
    C.at,C.since=C.at+1,0
    if C.at>#compiled then stop() end
   elseif i>=limit then stop(c.name..':limit') end
  end
  return #out>0 and table.concat(out,' | ') or nil
 end
 return C
end
-- Highway laps (scenario highway_laps of tools/dev/action_tests.py; the live 0.25.2 game of 3 Dec: players 2 and 3 rode
-- the highways of the gate chain Argon Prime .. True Sight in opposite directions and, after 16 rides between them, each
-- stopped at its next highway's start, handed to the highway's scene as traffic: no steering, no stand-up). This client's
-- own player flies legs between the two far ends of a chain of sectors, hop by hop as a person does with the map's
-- "Autopilot" on an object (StartAutoPilot, op ap_obj): each hop's target is the next sector's gate onward, so X4's
-- autopilot jumps one gate and crosses that sector, taking its local highway. (Plot course + Shift+A from the script did
-- not start the autopilot of players 2 and 3 on the live runs of 3 Dec 22:45 and 23:03: GUIDANCE_LOCAL md=0 route=0; the
-- autopilot to an object one gate on is the gates scenarios' proven way.) At every exit from a highway: the autopilot
-- off (StopAutoPilot), the stop key, the stick (K.HWL_STEER held K.HWL_STEER_TICKS: the nose turns), the stand-up
-- (GET_UP: the player leaves the seat), the sit-down (GET_UP does nothing on foot, for player 1 as for players 2..N), the
-- autopilot to the hop's target again. The sit-down as the mission bot takes it (f5aecfe7e): the interact menu's seat
-- action first (K.seat_menu, "Take Command of Ship": proven live for players 1 and 2 on 4 Dec), a second one when the
-- player is still on foot K.HWL_SEAT_AGAIN ticks later (an NPC pilot in the chair leaves at the first), the seat's look
-- and click (K.seat_look) only when the menu finds no seat. The look alone turned too little to find it: one tick of
-- the turn key turns X4's own player about 0.016..0.03 rad, not the 0.2333 a held key reaches, so its four "turns" came
-- to 1.3..3.4 rad, the later ones tilted down (highway_laps --solo 1, 5 Dec: stood up, never clicked, why=sit_down).
-- One row per event, each a chain answer:
--   leg n=L hops=H                                    a leg begins (with its first hop's row)
--   hop n=L h=I to=SAVED dest=MACRO                   a hop begins: the autopilot to SAVED, in sector MACRO
--   ride n=R leg=L highway=MACRO sector=MACRO         the ship is in a highway
--   exit n=R leg=L rode=TICKS hud=MIN/MAX speed=MAX bad=N hwp=LIVE/ENTRIES/FULL/STALE/RECORDED
--                                                     the ride's HUD speed (X4's GetPlayerSpeed, the speed bar's number,
--                                                     m/s; bad: a reading not finite or over K.HWL_HUD_MAX), the ship's
--                                                     own top speed, the highway players' table (gate status)
--   check n=R turn=RAD drift=RAD speed=S0/S1 can_stand=0|1 stood=0|1 sat=0|1 ap=0|1 seat=WAY ok=true|false[ hw=K]
--                                                     after the exit: how far the stick turned the nose (yaw + pitch) and
--                                                     how far it turned by itself over as long, the speed at the stop key
--                                                     and 88 ticks later, X4's CanPlayerStandUp, stood up, sat down again,
--                                                     the autopilot back on (seen on within 120 ticks of its start); WAY:
--                                                     the menu's results (performed, performed+performed: the second
--                                                     click, none+look: no seat by the menu, the look), - when seated;
--                                                     [ hw=K]: the ship took a highway at the check's tick K (after
--                                                     K.HWL_REDO_BEFORE: the autopilot's own way on)
--   trace n=R k=A..B scope=W s=K:YAW/PITCH[~STATE][~rY/P/R],...
--                                                     the check's ticks A..B (the stop key .. the get-up), tick by tick:
--                                                     the nose (yaw/pitch, rad), and when it changes the flight input bank
--                                                     as X4's flight control reads it (gate.pilot_input_bank: STATE
--                                                     fF.aA.kKEYS.lSL.tACTIVITY: flight control, autopilot target set, the
--                                                     digital steering states 2..5, the steering/throttle input locks,
--                                                     X4's player activity) and the processed yaw/pitch/roll; W the scope
--                                                     the bank was read in (pres:K: client K's slot)
--   redo n=R hw=K highway=MACRO turn=RAD drift=RAD then=ride|again
--                                                     the ship took a highway at the check's tick K, while the stick was
--                                                     measured (K <= K.HWL_REDO_BEFORE: the highway's pull turns the nose):
--                                                     not counted; the check again after that ride's exit (then=ride) or
--                                                     at once (again), at most K.HWL_REDO_MAX times in a row
--   ap_again n=L h=I k=K[ ride=R]                     the autopilot was off on the way (or in a ride, K.HWL_IDLE ticks):
--                                                     started again
--   arrived n=L rides=R sector=MACRO                  the leg's end: its last hop through its gate (the sector beyond)
--                                                     or stopped in its sector
-- A hop ends at the sector change after its own sector (X4's autopilot flies through the gate and ends beyond it), or
-- with the autopilot off in its own sector for K.HWL_ARRIVED ticks (in front of the gate).
--   legs_end ok=true|false legs=A/N rides=R exits=E checks=OK/C[ seat=WAY][ why=WHY] hwp=...   (the step's pattern
--                                                     '^legs_end'; seat= after a failed sit-down)
-- WHY: stuck (in one highway over K.HWL_RIDE_MAX ticks: the failure of 3 Dec), sit_down, not_seated, autopilot,
-- time (the op's ticks ran out before the legs: ok when every ride so far ended in an exit and every check passed;
-- 'time cut=ride|check|go' when the op's end came 30 ticks off in that phase: a ride then in progress is no exit).
K.HWL_RIDE_MAX=7200              -- ticks in one highway that count as stuck (the chain's local highways: 10..90 s a ride)
K.HWL_STEER={4,2}                -- steering states held together (the stock record's digital steering: native_gate_bot_station.lua)
K.HWL_STEER_TICKS=30
K.HWL_KEYS={stop=0x7b,get_up=0x115}
K.HWL_SEAT_AGAIN=70              -- ticks after the menu's seat action before a second one (the player still on foot)
K.HWL_TRACE={12,100}             -- the check's ticks traced (the stop key .. the get-up): hwseat2, 5 Dec, player 2's stick
                                 -- recorded at its ticks 56..86 and the nose still (turn=0.000)
K.HWL_REDO_BEFORE=100            -- a highway taken by this check tick spoils the stick's measurement (hwseat2: drift=0.365)
K.HWL_REDO_MAX=2
-- A person's sit-down on foot, for any slot: the mission bot's look for the seat (X4LAN_MISSION_BOT.suit_seat_look,
-- native_gate_bot_suit_seat.lua: the walking turn key until X4's crosshair names a control position of the player's own
-- ship, then the click as this client's own input, which presentation/ui/menus/ui_compslot.h makes slot 1's seat or a slot 2..N's
-- sit-down). The get-up key does nothing on foot, for player 1 (X4) as for players 2..N (players/on_foot/pilot_foot_slots.h).
-- Returns the look ({step(n) -> row or nil, done, result 'clicked'|'no_seat', seat, how, release}) and the ship's digits,
-- or nil and why ('no_bot': the bot's module is not loaded; 'no_ship': the player stands in no ship).
function K.seat_look(tools)
 local M=X4LAN_MISSION_BOT
 if not (M and M.suit_seat_look) then return nil,'no_bot' end
 pcall(ffi.cdef,'UniverseID GetPlayerID(void);')
 pcall(ffi.cdef,'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);')
 local C=tools.C
 local function plain(v) return (tostring(v):gsub('ULL$','')) end
 local ok,ship=pcall(function() return C.GetContextByClass(C.GetPlayerID(),'ship',false) end)
 if not ok or tonumber(ship)==0 then return nil,'no_ship' end
 return M.suit_seat_look({C=C,env=tools.env,tools=tools,state={},plain=plain},plain(ship),{}),plain(ship)
end
-- Read only, for the seat_look op's result row: what X4's crosshair names now, classed by the first of the look's tests
-- (X4LAN_MISSION_BOT.suit_seat_in_view) it fails: 'none' (no message), 'other' (another ship's or no ship's),
-- 'not_seat' (no control position), 'not_possible' (X4 calls the action impossible), else 'seat'; and the thing's
-- 'name@component/connection' (nil for none).
function K.seat_read(tools,ship)
 local C,env=tools.C,tools.env
 local ok,m=pcall(function() return C.GetCurrentCrosshairMessage() end)
 local id=ok and m and tonumber(m.messageID) or 0
 if id==0 then return 'none' end
 local okd,d=pcall(function() return C.GetMessageDetails3(id) end)
 if not okd or d==nil then return 'other','?' end
 local comp=tostring(d.componentID):gsub('ULL$','')
 local conn=d.connectionName~=nil and ffi.string(d.connectionName) or ''
 local okn,name,possible=pcall(env.GetActionInfo,id)
 local what=(okn and tostring(name) or '?')..'@'..comp..'/'..conn
 local oks,owner=pcall(function() return C.GetContextByClass(d.componentID,'ship',true) end)
 if not oks or (tostring(owner):gsub('ULL$',''))~=ship then return 'other',what end
 local okp,position=pcall(function() return C.GetCompSlotControlPosition(d.componentID,conn) end)
 if okp and (position==nil or ffi.string(position)=='') then return 'not_seat',what end
 if not okn or not (possible==true or tostring(possible)=='true') then return 'not_possible',what..':'..tostring(possible) end
 return 'seat',what
end
-- A person's other way to the seat, for any slot: the interact menu's "Take Command of Ship" (the mission bot's
-- M.ship_seat, native_gate_bot_ship_find.lua: the slot of the player's cockpit, room or ship that X4 names a control
-- position for, and its seat action), performed as the menu performs it (PerformCompSlotPlayerAction: slot 1's seat at
-- the apply, a slot 2..N's own seat its sit-down, presentation/ui/menus/ui_compslot.h). Seated already: nothing. The row names the
-- slot X4 answered for (connection, control position, action type, X4's "possible").
function K.transport_aboard(tools,slot,text)
 for _,line in ipairs({'typedef struct { UniverseID component; const char* connection; } UIComponentSlot;',
   'uint32_t GetNumValidTransporterTargets2(UniverseID componentid, UIComponentSlot currentlocation);',
   'uint32_t GetValidTransporterTargets2(UIComponentSlot* result, uint32_t resultlen, UniverseID componentid, UIComponentSlot currentlocation);',
   'const char* GetTransporterLocationName(UIComponentSlot transporter);','void TransportPlayerToTarget(UIComponentSlot target);'}) do
  pcall(ffi.cdef,line)
 end
 local C,env=tools.C,tools.env
 local digits=string.format('%.0f',(assert(tools.gate.pilot_ship(slot),'ui replay script: slot ship unresolved')))
 local okd,docked=pcall(env.GetComponentData,env.ConvertStringToLuaID(digits),'isdocked')
 if not (okd and docked) then return 'transport_aboard result=wait why=not_docked ship='..digits end
 local ship=ffi.new('UniverseID',env.ConvertStringTo64Bit(digits))
 local pick,seen=nil,{}
 for _,name in ipairs({'','connection34','connection108','connection48','connection02'}) do
  local here=ffi.new('UIComponentSlot');here.component=ship;here.connection=name
  local n=tonumber(C.GetNumValidTransporterTargets2(ship,here)) or 0
  if n>0 then
   local buf=ffi.new('UIComponentSlot[?]',n)
   n=tonumber(C.GetValidTransporterTargets2(buf,n,ship,here))
   for i=0,n-1 do
    if tostring(buf[i].component)==tostring(ship) then
     local slot_=ffi.new('UIComponentSlot');slot_.component=buf[i].component;slot_.connection=buf[i].connection
     local label=ffi.string(buf[i].connection)..'/'..ffi.string(C.GetTransporterLocationName(slot_))
     seen[#seen+1]=label
     local helm=label:find('ockpit',1,true) or label:find('ridge',1,true)
     if (not pick or (not text and helm and not pick.helm)) and (not text or label:find(text,1,true)) then pick={slot=slot_,label=label,helm=helm} end
    end
   end
  end
 end
 if not pick then return 'transport_aboard result=none ship='..digits..' seen='..table.concat(seen,',') end
 C.TransportPlayerToTarget(pick.slot)
 return 'transport_aboard result=sent ship='..digits..' to='..pick.label..' seen='..table.concat(seen,',')
end
-- Test only (scoped: this client's own player): {tick,'goto_ship',SLOT}: the docked menu's "Go to Ship" onto slot SLOT's
-- ship, as a person does it on foot at a station (menu_docked.lua buttonGoToShip -> PlatformUndockMenu, the ships of the
-- player faction docked there): one call per step. The menu not on screen: the docked menu's own button when that menu is
-- shown ('result=opened via=dock_menu'), else the menu that button opens, opened the same way ('via=open_menu'). The menu on
-- screen: the ship's row as a click picks it (the widget's row and Helper's row callback, then the menu's onSelectElement,
-- which calls X4's TeleportPlayerTo: presentation/ui/menus/ui_compslot.h captures it, header "go to") ('result=sent'; 'result=other'
-- when the menu went to another ship, to= names it), or 'result=not_listed listed=N'.
function K.goto_ship(tools,slot)
 local env=tools.env
 local digits=K.ship_digits(tools,slot)
 local menu=tools.menu('PlatformUndockMenu')
 if not (menu and menu.shown) then
  local dock=tools.menu('DockedMenu')
  if dock and dock.shown and type(dock.buttonGoToShip)=='function' then
   dock.buttonGoToShip()
   return 'goto_ship result=opened via=dock_menu ship='..digits
  end
  local open=env.X4LAN_OPEN_MENU_STOCK or env.OpenMenu
  open('PlatformUndockMenu',{0,0},nil)
  return 'goto_ship result=opened via=open_menu ship='..digits
 end
 local function plain(v) return (tostring(v):gsub('ULL$','')) end
 local map=type(menu.rowDataMap)=='table' and menu.rowDataMap[menu.defaulttable] or nil
 local row,data,listed=nil,nil,{}
 for map_row,ship in pairs(type(map)=='table' and map or {}) do
  listed[#listed+1]=plain(ship)
  if plain(ship)==digits then row,data=map_row,ship end
 end
 table.sort(listed)
 if not row then return 'goto_ship result=not_listed ship='..digits..' listed='..#listed..' rows='..table.concat(listed,',') end
 -- The click: the widget's row moves (SelectRow) and its callback runs (Helper's menu.rowChanged: the current row, then
 -- the menu's onRowChanged). The current row matters: the menu's frame update re-reads its destination from it
 -- (menu.updateShipStatus), so onRowChanged alone was undone (g2, 5 Dec: player 1 went to its own ship).
 if type(env.SelectRow)=='function' then pcall(env.SelectRow,menu.defaulttable,row) end
 if type(menu.rowChanged)=='function' then pcall(menu.rowChanged,menu.defaulttable,row)
 elseif type(menu.onRowChanged)=='function' then pcall(menu.onRowChanged,row,data,menu.defaulttable) end
 local teleport,went=menu.teleport,nil
 if type(teleport)=='function' then menu.teleport=function(...) went=plain(menu.destination);return teleport(...) end end
 local ok,why=pcall(menu.onSelectElement)
 menu.teleport=teleport
 return 'goto_ship result='..(ok and went==digits and 'sent' or ok and 'other' or 'error')..' ship='..digits..' to='..tostring(went)..
  ' row='..tostring(row)..' listed='..#listed..(ok and '' or ' why='..tostring(why):sub(1,80))
end
-- Test only (scoped: this client's own player): {tick,'getup_menu',SLOT}: the docked menu's "Get Up" as a person presses
-- it (menu_docked.lua's button: X4's GetUp export, which the UI guard hands to pilot_foot_guard): 'result=claimed' (the
-- click became this tick's GET_UP for every client; X4's own GetUp does not run here), 'result=refused' (the guard's
-- UI_GUARD_REFUSED op=GetUp row and its on-screen line: the 19 Dec g33 fault), 'result=error'. dock= the docked menu on
-- screen or not; can= X4's CanPlayerStandUp; walking= the gate's walking flag of SLOT before the press; then foot_where.
function K.getup_menu(tools,slot)
 for _,line in ipairs({'bool GetUp(void);','bool CanPlayerStandUp(void);'}) do pcall(ffi.cdef,line) end
 local C,gate=tools.C,tools.gate
 local dock=tools.menu('DockedMenu')
 local okc,can=pcall(C.CanPlayerStandUp)
 local walking=gate.pilot_foot_walking and gate.pilot_foot_walking(tonumber(slot) or 1) or '-'
 local ok,got=pcall(C.GetUp)
 return 'getup_menu result='..(ok and (got and 'claimed' or 'refused') or 'error')..' dock='..(dock and dock.shown and 'shown' or 'hidden')..
  ' can='..tostring(okc and can)..' walking='..tostring(walking)..(ok and '' or ' why='..tostring(got):sub(1,80))..' '..tools.foot_where()
end
-- Test only (hyperion-5, scoped: this client's own player): {tick,'hyp_claim'}: one step of a person's way into the ship
-- that one of this client's missions says to claim (an objective target that is a room of a ship, e.g. the
-- Hyperion story's "claim" on a ship's control room). Aboard it: 'result=aboard'. Else, as a person does it: the ship
-- (or the station it is docked at) as the autopilot's target until within the dock request's range, then the docking
-- by the ship computer (MD AiDock, as ai_dock); docked and seated: get up (0x115); on foot: the transporter target that
-- lies on that ship (TransportPlayerToTarget). One row per call names the step.
K.HYPC={}
K.HYPC_RANGE=8500   -- metres: the dock requests start this close (K.AI_DOCK_RANGE); between them the autopilot flies closer
function K.hyp_claim(tools,key,crew)
 for _,line in ipairs({'UniverseID GetContextByClass(UniverseID,const char*,bool);','UniverseID GetPlayerID(void);',
   'const char* GetComponentClass(UniverseID componentid);','bool IsComponentClass(UniverseID componentid, const char* classname);'}) do
  pcall(ffi.cdef,line)
 end
 local env,C=tools.env,ffi.C
 local function plain(v) return (tostring(v):gsub('ULL$','')) end
 local function id(v) return ffi.new('UniverseID',env.ConvertStringTo64Bit(plain(v))) end
 local hyp
 -- {tick,'hyp_claim',SHIP}: that ship (K.ship_digits: 'elev:K', a slot) instead of a mission's
 if key~=nil then
  local ok,digits=pcall(K.ship_digits,tools,key)
  if not ok then return 'hyp_claim result=no_target why='..tostring(digits):sub(-60) end
  hyp=id(digits)
 end
 for i=1,(hyp and 0 or tonumber(env.GetNumMissions()) or 0) do
  local d={env.GetMissionDetails(i)}
  for index=0,3 do
   local ok,target=pcall(function() return tools.C.GetMissionIDObjectiveTarget(env.ConvertStringTo64Bit(tostring(d[1])),index) end)
   if ok and plain(target)~='0' and not hyp then
    local t=id(target)
    -- a room of a ship only (the claim objective's control room); a ship itself is a 'fly to' target
    if not C.IsComponentClass(t,'ship') and not C.IsComponentClass(t,'npc') then
     local s=C.GetContextByClass(t,'ship',false)
     if tonumber(s)~=0 then hyp=s end
    end
   end
  end
 end
 if not hyp then return 'hyp_claim result=no_target' end
 local player=C.GetPlayerID()
 local aboard=C.GetContextByClass(player,'ship',false)
 if plain(aboard)==plain(hyp) then
  if crew then return K.hyp_bridge(tools,hyp,plain) end
  return 'hyp_claim result=aboard ship='..plain(hyp)
 end
 local hyp_lua=env.ConvertStringToLuaID(plain(hyp))
 local docked_hyp=env.GetComponentData(hyp_lua,'isdocked') and true or false
 local dest=hyp
 if docked_hyp then local st=C.GetContextByClass(hyp,'station',false);if tonumber(st)~=0 then dest=st end end
 local dest_lua=env.ConvertStringToLuaID(plain(dest))
 local own=K.ship_digits(tools,tools.own_slot)
 local own_lua=env.ConvertStringToLuaID(own)
 local docked=env.GetComponentData(own_lua,'isdocked') and true or false
 local head='hyp_claim ship='..plain(hyp)..' docked_at_station='..tostring(docked_hyp)..' dest='..plain(dest)..' own='..own..' aboard='..plain(aboard)
 if docked then
  if not crew and tonumber(C.GetContextByClass(player,'cockpit',false))~=0 then
   return head..' result=get_up '..tostring(tools.gate.pilot_stock_inject('action',0x115,0))
  end
  local targets=tools.transport_targets()
  local pick,seen=nil,{}
  for _,t in ipairs(targets) do
   local on=plain(t.component)==plain(hyp) or plain(C.GetContextByClass(t.component,'ship',false))==plain(hyp)
   seen[#seen+1]=t.class..':'..t.name..(on and '*' or '')
   if on and (not pick or (t.name:find('ridge',1,true) or t.name:find('ontrol',1,true))) then pick=t end
  end
  if not pick then return head..' result=no_transport seen='..table.concat(seen,',') end
  local slot=ffi.new('UIComponentSlot');slot.component=pick.component;slot.connection=pick.connection
  C.TransportPlayerToTarget(slot)
  return head..' result=transport to='..pick.class..':'..pick.name
 end
 local p,q=C.GetObjectPositionInSector(id(own)),C.GetObjectPositionInSector(dest)
 local same=tostring(env.GetComponentData(own_lua,'sectorid'))==tostring(env.GetComponentData(dest_lua,'sectorid'))
 local distance=same and math.floor(math.sqrt((q.x-p.x)^2+(q.y-p.y)^2+(q.z-p.z)^2)) or -1
 local S=K.HYPC
 S.calls=(S.calls or 0)+1
 if distance<0 or distance>K.HYPC_RANGE then
  if not S.ap or S.calls-S.ap>=10 then S.ap=S.calls;env.StartAutoPilot(dest_lua);return head..' result=autopilot distance='..distance end
  return head..' result=flying distance='..distance
 end
 if tools.assigned_dock and tools.assigned_dock() then return head..' result=ai_docking distance='..distance..' dock='..tostring(tools.assigned_dock()) end
 if not S.asked or S.calls-S.asked>=20 then
  pcall(env.StopAutoPilot)
  S.asked=S.calls;S.asks=(S.asks or 0)+1
  -- odd asks: a person's "Request docking" (RequestDockAt), granted: the autopilot with the docking computer lands;
  -- even asks: the ship computer's docking (MD AiDock)
  if S.asks%2==1 then
   local ok,granted=pcall(function() return tools.C.RequestDockAt(id(dest),false) end)
   if ok and granted then env.StartAutoPilot(dest_lua) end
   return head..' result=dock_request asks='..S.asks..' granted='..tostring(ok and granted)..' distance='..distance
  end
  env.SignalObject(tools.galaxy_lua(),'x4lan_ai_dock',dest_lua)
  return head..' result=dock_asked asks='..S.asks..' distance='..distance
 end
 -- not granted from here: closer by the autopilot between the asks
 if S.calls-S.asked==5 then env.StartAutoPilot(dest_lua);return head..' result=closer distance='..distance end
 return head..' result=wait distance='..distance
end
-- A ship of a test op: a slot's own ship (its number), or 'elev:K', the ship the fixture elev_ship made for slot K
-- (tools.elev_ships, kept by the probe from MD ElevShip's answer). Its ID in decimal.
-- Test only (scoped: this client's own player): {tick,'picker_pick',SHIP}: the "Fast Travel To" / "Choose Ship" menu
-- (PlatformUndockMenu) on screen, SHIP's row (a slot or a saved ID) picked as a person's click picks it (the widget's row,
-- Helper's row callback, then the menu's onSelectElement: X4's teleport for a ship at an outside dock, X4's
-- RequestShipFromInternalStorage2 for one in internal storage, the menu staying open). 'picker_pick result=sent' (the
-- menu's teleport ran for SHIP), 'result=asked' (no teleport: X4 was asked to bring the ship out), 'result=other',
-- 'result=not_listed listed=N rows=...', 'result=no_menu'.
function K.picker_pick(tools,ref)
 local env=tools.env
 local menu=tools.menu('PlatformUndockMenu')
 if not (menu and menu.shown) then return 'picker_pick result=no_menu' end
 local function plain(v) return (tostring(v):gsub('ULL$','')) end
 local digits=plain(K.tp_target(tools,ref))
 local map=type(menu.rowDataMap)=='table' and menu.rowDataMap[menu.defaulttable] or nil
 local row,listed=nil,{}
 for map_row,ship in pairs(type(map)=='table' and map or {}) do
  listed[#listed+1]=plain(ship)
  if plain(ship)==digits then row=map_row end
 end
 table.sort(listed)
 if not row then return 'picker_pick result=not_listed ship='..digits..' listed='..#listed..' rows='..table.concat(listed,',') end
 if type(env.SelectRow)=='function' then pcall(env.SelectRow,menu.defaulttable,row) end
 if type(menu.rowChanged)=='function' then pcall(menu.rowChanged,menu.defaulttable,row)
 elseif type(menu.onRowChanged)=='function' then pcall(menu.onRowChanged,row,map[row],menu.defaulttable) end
 local teleport,went=menu.teleport,nil
 if type(teleport)=='function' then menu.teleport=function(...) went=plain(menu.destination);return teleport(...) end end
 local ok,why=pcall(menu.onSelectElement)
 menu.teleport=teleport
 return 'picker_pick result='..(not ok and 'error' or went==digits and 'sent' or went and 'other' or 'asked')..' ship='..digits..
  ' to='..tostring(went)..' listed='..#listed..(ok and '' or ' why='..tostring(why):sub(1,80))
end
-- Test only (crew_board aboard the ship already): 'Go to Ship' leaves a person in a room of a LARGE ship that is not its
-- bridge (ap-11's c1, 13 Dec: seat_menu answered no_seat there), so the next step of a person's way is the ship's own
-- transporter to its bridge. Where the pilot's chair is (the interact menu's seat, M.ship_seat: a pilot's control
-- position): 'result=aboard at=seat'. Else the transporter target on that ship named as its bridge / control room /
-- cockpit, first from where the player stands (tools.transport_targets, the stock menu's own calls), else from the
-- ship's transporter connections (as K.transport_aboard asks them); one TransportPlayerToTarget per call
-- ('result=bridge to=...'), 'result=no_bridge seen=...' when none is named.
K.HYPB_NAMES={'ridge','ontrol','ockpit'}
function K.hyp_bridge(tools,hyp,plain)
 for _,line in ipairs({'typedef struct { UniverseID component; const char* connection; } UIComponentSlot;',
   'uint32_t GetNumValidTransporterTargets2(UniverseID componentid, UIComponentSlot currentlocation);',
   'uint32_t GetValidTransporterTargets2(UIComponentSlot* result, uint32_t resultlen, UniverseID componentid, UIComponentSlot currentlocation);',
   'const char* GetTransporterLocationName(UIComponentSlot transporter);','void TransportPlayerToTarget(UIComponentSlot target);',
   'UniverseID GetPlayerID(void);','UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);'}) do
  pcall(ffi.cdef,line)
 end
 local C,env=tools.C,tools.env
 local digits=plain(hyp)
 local room=plain(C.GetContextByClass(C.GetPlayerID(),'room',false))
 local head='hyp_claim ship='..digits..' aboard='..digits..' room='..room
 local M=X4LAN_MISSION_BOT
 if M and M.ship_seat then
  local function digits_of(v) return tostring(v):match('(%d+)') or '0' end
  local ctx={C=C,env=env,tools=tools,plain=digits_of,u64=function(v) return ffi.new('UniverseID',env.ConvertStringTo64Bit(digits_of(v))) end,
   word=function(v) return (tostring(v):gsub('%s+','_')) end}
  local ok,seat=pcall(M.ship_seat,ctx,digits)
  if ok and seat and (seat.position=='?' or tostring(seat.position):lower():find('pilot',1,true)) then
   return head..' result=aboard at=seat position='..ctx.word(seat.position)
  end
 end
 local function helm(name) for i,part in ipairs(K.HYPB_NAMES) do if name:find(part,1,true) then return i end end end
 local pick,seen=nil,{}
 local okt,targets=pcall(tools.transport_targets)
 for _,t in ipairs(okt and targets or {}) do
  local on=plain(t.component)==digits or plain(C.GetContextByClass(t.component,'ship',false))==digits
  local h=on and helm(t.name)
  seen[#seen+1]=t.class..':'..t.name..(on and '*' or '')
  if h and (not pick or h<pick.h) then pick={component=t.component,connection=t.connection,label=t.class..':'..t.name,h=h} end
 end
 if not pick then
  local ship=ffi.new('UniverseID',env.ConvertStringTo64Bit(digits))
  for _,name in ipairs({'','connection34','connection108','connection48','connection02'}) do
   local here=ffi.new('UIComponentSlot');here.component=ship;here.connection=name
   local n=tonumber(C.GetNumValidTransporterTargets2(ship,here)) or 0
   if n>0 then
    local buf=ffi.new('UIComponentSlot[?]',n)
    n=tonumber(C.GetValidTransporterTargets2(buf,n,ship,here))
    for i=0,n-1 do
     if plain(buf[i].component)==digits then
      local connection=ffi.string(buf[i].connection)
      local probe=ffi.new('UIComponentSlot');probe.component=buf[i].component;probe.connection=connection
      local label=connection..'/'..ffi.string(C.GetTransporterLocationName(probe))
      local h=helm(label)
      seen[#seen+1]='ship:'..label
      if h and (not pick or h<pick.h) then pick={component=buf[i].component,connection=connection,label='ship:'..label,h=h} end
     end
    end
   end
  end
 end
 if not pick then return head..' result=no_bridge seen='..table.concat(seen,',') end
 local slot=ffi.new('UIComponentSlot');slot.component=pick.component;slot.connection=pick.connection
 C.TransportPlayerToTarget(slot)
 return head..' result=bridge to='..pick.label..' seen='..table.concat(seen,',')
end
-- 'elev:K' as a Lua ID: the fixture event's own (tools.elev_lua), else the decimal converted
function K.elev_lua(tools,key)
 local k=tonumber(tostring(key):match('^elev:(%d+)$'))
 if k and tools.elev_lua and tools.elev_lua[k] then return tools.elev_lua[k] end
 local ok,id=pcall(tools.env.ConvertStringToLuaID,K.ship_digits(tools,key))
 return ok and id or nil
end
function K.ship_digits(tools,key)
 -- A named room keeps its frame while the body crosses a room boundary on a moving platform.
 local tag=type(key)=='string' and key:match('^room:(%w+)$')
 if tag then return (assert(tools.walk_rooms and tools.walk_rooms[tag],'ui replay script: unmarked room '..tag)) end
 local k=type(key)=='string' and tonumber(key:match('^elev:(%d+)$')) or nil
 -- assert returns its message too. The ID converters need exactly one argument, including in tail position.
 if k then return (assert(tools.elev_ships and tools.elev_ships[k],'ui replay script: no elevator ship for slot '..tostring(k))) end
 -- A saved ID (16 hex digits: a fleet fixture's ship, e.g. shiftd --gap's second own ship): its runtime ID.
 if type(key)=='string' and #key==16 and key:match('^%x+$') and tools.saved_id then return (tostring(tools.saved_id(key)):gsub('ULL$','')) end
 return string.format('%.0f',(assert(tools.gate.pilot_ship(key),'ui replay script: slot ship unresolved')))
end
-- The parts of a ship pressed to move them (presentation/ui/menus/ui_compslot.h, header "parts"): the UI messages X4 holds for them
-- (the crosshair's: a lift's, a locker's, a door's; gate.ui_compslot_parts), kept per ship in K.PARTS as {id, name, class}.
-- Read only; the same on every client.
K.PARTS={}
function K.part_find(tools,key)
 if not tools.gate.ui_compslot_parts then return 'part_find result=none why=gate' end
 local digits=K.ship_digits(tools,key)
 local text=tools.gate.ui_compslot_parts(tonumber(digits))
 local found={}
 for id,name,class in tostring(text or ''):gmatch('(%d+):([^:%s]*):(%x+)') do found[#found+1]={id=tonumber(id),name=name,class=class} end
 table.sort(found,function(x,y) return x.name<y.name end)
 K.PARTS[tostring(key)]=found
 return 'part_find result='..(#found>0 and 'found' or 'none')..' ship='..digits..' parts='..#found..' list='..tostring(text)
end
-- The part's states (gate.ui_compslot_part) and every walking player's place in the ship's frame (gate.pilot_foot_place:
-- the simulation's, the same on every client). Read only.
function K.part_look(tools,key,which,connection)
 local parts=K.PARTS[tostring(key)]
 local digits=K.ship_digits(tools,key)
 local out={'part_look ship='..digits}
 local p=parts and parts[which or 1]
 -- by the connection's name when given (the simulation's record: the same on every client; a UI message is the own client's)
 if connection then out[#out+1]=connection..' '..tostring(tools.gate.ui_compslot_part(tonumber(digits),connection))
 elseif p then out[#out+1]=p.name..' '..tostring(tools.gate.ui_compslot_part(p.id)) else out[#out+1]='part=none' end
 -- every record of the part's group in every player's memory, both lists (gate.ui_compslot_group: which entry is left
 -- moving); its own keys (g=, recs=, A/B entries) so the polls on 'p1=' / 's2=' above never match it
 local gname=connection or (p and p.name)
 if gname and tools.gate.ui_compslot_group then out[#out+1]='grp=['..tostring(tools.gate.ui_compslot_group(tonumber(digits),gname))..']' end
 for k=1,8 do
  local x,y,z
  if tools.gate.pilot_foot_place then x,y,z=tools.gate.pilot_foot_place(k,tonumber(digits)) end
  if x and y and z then out[#out+1]=string.format('s%d=%.3f/%.3f/%.3f',k,x,y,z) end
 end
 -- whether the ship is docked (the simulation's: a require_docked lift works only then)
 local okd,docked=pcall(tools.env.GetComponentData,tools.env.ConvertStringTo64Bit(digits),'isdocked')
 out[#out+1]='docked='..(okd and tostring(docked) or '?')
 return table.concat(out,' ')
end
-- What this client draws: every other slot's stand-in figure's place in the ship's frame (its figure follows that
-- player's place, players/on_foot/foot_figure.h / render_foot). This client's own.
function K.part_draw(tools,key)
 pcall(ffi.cdef,'UIPosRot GetPositionalOffset(UniverseID positionalid, UniverseID spaceid);')
 local digits=K.ship_digits(tools,key)
 local out={'part_draw ship='..digits}
 for k,figure in pairs(tools.foot_figures or {}) do
  if tostring(k)~=tostring(tools.own_slot) then
   local ok,q=pcall(tools.C.GetPositionalOffset,ffi.new('UniverseID',ConvertStringTo64Bit(tostring(figure))),ffi.new('UniverseID',ConvertStringTo64Bit(digits)))
   out[#out+1]=ok and string.format('f%s=%.3f/%.3f/%.3f',tostring(k),q.x,q.y,q.z) or ('f'..tostring(k)..'=err')
  end
 end
 return table.concat(out,' ')
end
-- Test only (scoped: this client's own player): the part pressed as a click on it presses it: the target system's
-- PerformAction(message, 1) for the part's UI message (presentation/ui/menus/ui_compslot.h captures it, header "parts").
function K.part_press(tools,key,which)
 local parts=K.PARTS[tostring(key)]
 local p=parts and parts[which or 1]
 local digits=K.ship_digits(tools,key)
 -- Connection names survive a different order of UI messages. Never guess between two matching buttons.
 if type(which)=='string' then
  for _,part in ipairs(parts or {}) do
   local name=part.name:lower()
   if which==part.name or (which=='lift' and (name:find('elevator',1,true) or name:find('lift',1,true))) then
    if p then return 'part_press result=ambiguous ship='..digits end
    p=part
   end
  end
 end
 if not p then return 'part_press result=none ship='..digits end
 local ok,done=pcall(tools.env.PerformAction,p.id,1)
 return 'part_press result='..(ok and 'sent' or 'error')..' ship='..digits..' part='..p.name..'/'..p.id..'/'..p.class..(ok and '' or ' why='..tostring(done):sub(1,80))
end
function K.seat_menu(tools,want)
 local M=X4LAN_MISSION_BOT
 if not (M and M.ship_seat) then return 'seat_menu result=none why=no_bot' end
 pcall(ffi.cdef,'UniverseID GetPlayerOccupiedShipID(void);')
 pcall(ffi.cdef,'UniverseID GetPlayerID(void);')
 pcall(ffi.cdef,'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);')
 local C,env=tools.C,tools.env
 local ok,occupied=pcall(function() return C.GetPlayerOccupiedShipID() end)
 if ok and tonumber(occupied)~=0 and not want then return 'seat_menu result=seated' end
 local function plain(v) return tostring(v):match('(%d+)') or '0' end
 local oks,ship=pcall(function() return C.GetContextByClass(C.GetPlayerID(),'ship',false) end)
 if not oks or tonumber(ship)==0 then return 'seat_menu result=none why=no_ship' end
 local ctx={C=C,env=env,tools=tools,plain=plain,u64=function(id) return ffi.new('UniverseID',env.ConvertStringTo64Bit(plain(id))) end,
  word=function(v) return (tostring(v):gsub('%s+','_')) end}
 local okf,seat=pcall(M.ship_seat,ctx,plain(ship),want)
 if not okf then return 'seat_menu result=none why=error '..tostring(seat) end
 if not seat then return 'seat_menu result=none why=no_seat ship='..plain(ship) end
 local okp,done=pcall(function() return C.PerformCompSlotPlayerAction(seat.slot,seat.id) end)
 return 'seat_menu result='..(okp and 'performed' or 'error')..' answer='..tostring(done)..' ship='..plain(ship)..' connection='..
  tostring(seat.connection)..' position='..ctx.word(seat.position)..' action='..ctx.word(seat.type)..' possible='..tostring(seat.possible)
end
K.HWL_HUD_MAX=100000             -- m/s: a HUD speed above it is not a speed (the speed bar shows 'c' from 1% of light)
K.HWL_ARRIVED=30                 -- ticks with the autopilot off in (or after) the hop's sector that end the hop
K.HWL_IDLE=150                   -- ticks with the autopilot off on the way before it starts again; at most K.HWL_AGAIN times a hop
K.HWL_AGAIN=6
K.HWL_GO=600                     -- ticks from a hop's start to its autopilot at the most (started again every K.HWL_IDLE)
function K.highway_legs(tools,targets,legs,ticks,rides_only)
 for _,line in ipairs({'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;',
   'UIPosRot GetObjectPositionInSector(UniverseID objectid);',
   'UniverseID GetPlayerOccupiedShipID(void);','bool IsAutoPilotActive(void);','bool CanPlayerStandUp(void);','bool GetUp(void);'}) do
  pcall(ffi.cdef,line)
 end
 local env,C,gate=tools.env,tools.C,tools.gate
 local S={leg=0,rides=0,exits=0,checks=0,good=0,arrived=0,phase='go',k=0,done=false}
 local deadline=(ticks or 0)-600
 local function id_text(id) return (tostring(id):gsub('ULL$','')) end
 local function seated() local ok,id=pcall(C.GetPlayerOccupiedShipID);return ok and tonumber(id)~=0 or false end
 local function where()
  local ok,id=pcall(C.GetPlayerOccupiedShipID)
  if not ok or tonumber(id)==0 then return {seated=false,ap=false} end
  local ship=env.ConvertStringToLuaID(id_text(id))
  local sector,highway=env.GetContextByClass(ship,'sector',false),env.GetContextByClass(ship,'highway',false)
  local p=C.GetObjectPositionInSector(id)
  local okA,ap=pcall(C.IsAutoPilotActive)
  return {seated=true,sector=sector and tostring(env.GetComponentData(sector,'macro')):lower() or 'none',
   highway=highway and tostring(env.GetComponentData(highway,'macro')) or nil,yaw=p.yaw,pitch=p.pitch,
   speed=tonumber(env.GetComponentData(ship,'speed')) or -1,ap=okA and ap==true}
 end
 local function hud()
  local ok,_,_,persecond=pcall(env.GetPlayerSpeed)
  return ok and tonumber(persecond) or nil
 end
 local function hwp()
  local ok,st=pcall(function() return ' '..tostring(gate.highway_players_status()) end)
  if not ok then return '-' end
  local function f(pattern) return st:match(pattern) or '-' end
  return f(' live=(%d+)')..'/'..f(' entries=(%d+)')..'/'..(st:match(' table_full=(%d+)') or f(' full=(%d+)'))..'/'..f(' stale=(%d+)')..'/'..f(' recorded=(%d+)')
 end
 local function key(name,on) pcall(gate.pilot_stock_inject,'action',K.HWL_KEYS[name],on or 0) end
 local function ap_on() pcall(env.StartAutoPilot,tools.saved_lua(S.target)) end   -- the map's "Autopilot" on the hop's target
 local function ap_off() pcall(env.StopAutoPilot) end
 local function sector_of(saved)
  local ok,macro=pcall(function() return env.GetComponentData(env.GetContextByClass(tools.saved_lua(saved),'sector',false),'macro') end)
  return ok and macro and tostring(macro):lower() or 'unknown'
 end
 local function steer(value) for _,s in ipairs(K.HWL_STEER) do pcall(gate.pilot_stock_inject,'state',s,value) end end
 local function angle(a,b) return math.abs((a-b+math.pi)%(2*math.pi)-math.pi) end
 -- The check's watch, every tick (c: the check's state): the ship's highway (by the ship: the player may stand), and in
 -- K.HWL_TRACE the nose with the flight input bank (gate.pilot_input_bank: what X4's flight control reads, in this op's
 -- scope the slot's own) and X4's player activity, each only when it changed.
 local function watch(c,k)
  if not c.ship then local ok,id=pcall(C.GetPlayerOccupiedShipID);c.ship=ok and tonumber(id)~=0 and id_text(id) or nil;c.trace={} end
  if c.ship and not c.hw then
   local ok,h=pcall(function() local hw=env.GetContextByClass(env.ConvertStringToLuaID(c.ship),'highway',false)
    return hw and tostring(env.GetComponentData(hw,'macro')) or nil end)
   if ok and h then c.hw,c.hw_macro=k,h end
  end
  if k<K.HWL_TRACE[1] or k>K.HWL_TRACE[2] or not c.trace then return end
  local w,b=where(),{}
  local okb,text=pcall(function() return gate.pilot_input_bank and gate.pilot_input_bank() end)
  for key,value in tostring(okb and text or ''):gmatch('(%w+)=(%S+)') do b[key]=value end
  local oka,activity=pcall(env.GetPlayerActivity)
  local state=string.format('f%s.a%s.k%s.l%s.t%s',b.flight or '-',b.ap or '-',b.keys or '-',((b.lock or '-'):gsub('/','')),
   oka and tostring(activity) or '-')
  local s=string.format('%d:%.4f/%.4f',k,w.yaw or 0,w.pitch or 0)
  if state~=c.tstate then s=s..'~'..state;c.tstate=state end
  if b.rot and b.rot~=c.trot then s=s..'~r'..b.rot;c.trot=b.rot end
  c.tscope=c.tscope or b.scope
  c.trace[#c.trace+1]=s
 end
 local function finish(ok,why)
  S.done=true
  return string.format('legs_end ok=%s legs=%d/%d rides=%d exits=%d checks=%d/%d%s%s hwp=%s',tostring(ok),S.arrived,legs,S.rides,S.exits,
   S.good,S.checks,S.seat_way and ' seat='..S.seat_way or '',why and ' why='..why or '',hwp())
 end
 local function next_hop()
  S.hop=S.hop+1
  S.target=S.list[S.hop]
  S.dest=sector_of(S.target)
  S.phase,S.k,S.again,S.idle,S.still,S.seen,S.through,S.pressed=('go'),0,0,0,0,false,false,false
  return string.format('hop n=%d h=%d to=%s dest=%s',S.leg,S.hop,S.target,S.dest)
 end
 local function begin_leg()
  S.leg=S.leg+1
  S.list,S.hop=targets[(S.leg-1)%2+1],0
  return string.format('leg n=%d hops=%d; ',S.leg,#S.list)..next_hop()
 end
 local L={}
 function L.start() return begin_leg() end
 function L.step()
  if S.done then return nil end
  S.i,S.k=(S.i or 0)+1,S.k+1
  local i=S.i
  local k=S.k
  -- The op's own end near: a ride, a check or a hop's start cut by it ends the legs at their time (a ride that began
  -- before the deadline may be long: hwseat3, 5 Dec, 'legs:never' in a 1,700-tick ride); the cut ride is not an exit.
  if ticks and i>=ticks-30 and S.phase~='fly' then
   return finish(S.rides>0 and S.exits>=S.rides-1 and S.good==S.checks,'time cut='..S.phase)
  end
  do                                 -- the hop's sector seen, then left (through its gate): every tick, in every phase
   local s=where().sector            -- (the check's own autopilot may carry the ship through the gate)
   if s==S.dest then S.seen=true elseif S.seen and s and s~='none' then S.through=true end
  end
  if S.phase=='go' then              -- a hop: the autopilot to its target, again if X4 has not taken it
   local ap=where().ap
   if ap and S.pressed then S.phase,S.k='fly',0;return nil end
   if not S.pressed or (not ap and k-S.pressed>=K.HWL_IDLE) then ap_on();S.pressed=k end   -- the hop's own target first, even with X4's autopilot still on the last hop's (it flew through that gate: 5 Dec)
   if k>=K.HWL_GO then return finish(false,'autopilot hop='..S.hop..' to='..tostring(S.target)) end
   return nil
  elseif S.phase=='fly' then
   local w=where()
   if not w.seated then return finish(false,'not_seated') end
   local function hop_done()
    if S.hop<#S.list then return next_hop() end
    S.arrived=S.arrived+1
    if S.arrived>=legs then return finish(true) end
    local row=string.format('arrived n=%d rides=%d sector=%s',S.leg,S.rides,w.sector)
    return row..'; '..begin_leg()
   end
   -- The hop's end is the sector change: X4's autopilot to a gate flies through it and ends beyond (the next hop's
   -- sector), where the ship drifts back into the ring highway and rides on without the autopilot (plain X4 the same,
   -- 5 Dec; the stop in front of the gate this waited for never came: 'stuck ride=2'). Before the highway test, so the
   -- next hop's autopilot has the ship before a drift's ride begins.
   if S.through then return hop_done() end
   if w.highway then
    S.rides=S.rides+1
    S.ride={n=S.rides,at=i,bad=0,smax=0,macro=w.highway,off=0,again=0}
    S.phase,S.k='ride',0
    return string.format('ride n=%d leg=%d highway=%s sector=%s',S.rides,S.leg,w.highway,w.sector)
   end
   if not w.ap and S.seen then       -- or stopped in the hop's sector (in front of its gate)
    S.still=S.still+1
    if S.still>=K.HWL_ARRIVED then return hop_done() end
   elseif not w.ap then
    S.idle=S.idle+1
    if S.idle>=K.HWL_IDLE then
     S.idle,S.again=0,S.again+1
     if S.again>K.HWL_AGAIN then return finish(false,'autopilot hop='..S.hop..' to='..tostring(S.target)) end
     ap_on()
     return string.format('ap_again n=%d h=%d k=%d',S.leg,S.hop,S.again)
    end
   else S.idle,S.still=0,0 end
   if i>=deadline then return finish(S.rides>0 and S.exits==S.rides and S.good==S.checks,'time') end
   return nil
  elseif S.phase=='ride' then
   local w,r=where(),S.ride
   if k%5==0 and w.highway then      -- the HUD's number while in the highway (the exit's own tick reads the speed after it)
    local h=hud()
    if h==nil or h~=h or math.abs(h)>K.HWL_HUD_MAX then r.bad=r.bad+1
    else r.lo,r.hi=math.min(r.lo or h,h),math.max(r.hi or h,h) end
    if w.speed>r.smax then r.smax=w.speed end
   end
   if w.highway and not w.ap then    -- a ride without the autopilot (a drift into a highway): its key again, as a person would
    r.off=r.off+1
    if r.off>=K.HWL_IDLE and r.again<K.HWL_AGAIN then
     r.off,r.again=0,r.again+1;ap_on()
     return string.format('ap_again n=%d h=%d k=%d ride=%d',S.leg,S.hop,r.again,r.n)
    end
   elseif w.highway then r.off=0 end
   if not w.highway then
    S.exits=S.exits+1
    if rides_only then S.phase,S.k,S.idle,S.still='fly',0,0,0     -- the benchmark: the autopilot flies on, no controls check
    else S.phase,S.k,S.c='check',0,{} end
    return string.format('exit n=%d leg=%d rode=%d hud=%.0f/%.0f speed=%.0f bad=%d hwp=%s',r.n,S.leg,k,r.lo or -1,r.hi or -1,r.smax,r.bad,hwp())
   end
   if k>K.HWL_RIDE_MAX then return finish(false,string.format('stuck ride=%d rode=%d highway=%s sector=%s',r.n,k,r.macro,w.sector)) end
   return nil
  elseif S.phase=='check' then       -- after an exit: the person's controls, one after the other
   local c=S.c
   if c.look and not c.look.done then  -- the seat's look holds the count at 160 until it has clicked (or found none)
    c.n=(c.n or 0)+1;c.look.step(c.n);S.k=160
    return nil
   end
   watch(c,k)
   if k==K.HWL_TRACE[2]+1 and c.trace then
    return string.format('trace n=%d k=%d..%d scope=%s s=%s',S.ride.n,K.HWL_TRACE[1],K.HWL_TRACE[2],c.tscope or '-',table.concat(c.trace,','))
   end
   if k==10 then if where().ap then ap_off() end
   elseif k==12 then key('stop');c.s0=where().speed
   elseif k==40 then local w=where();if w.ap then ap_off() end;c.h0={w.yaw or 0,w.pitch or 0}
   elseif k==55 then local w=where();c.h1={w.yaw or 0,w.pitch or 0};steer(1)
   elseif k==55+K.HWL_STEER_TICKS then steer(0)
   elseif k==100 then
    local w=where();c.h2={w.yaw or 0,w.pitch or 0};c.s1=w.speed
    local ok,can=pcall(C.CanPlayerStandUp);c.can=ok and can==true
    key('get_up')
   elseif k==160 then              -- the sit-down: the interact menu's seat action, the look when the menu finds no seat
    c.stood=not seated();c.way='-'
    if c.stood then
     c.way=K.seat_menu(tools):match('result=(%S+)') or '?'
     if c.way~='performed' then c.look=K.seat_look(tools);c.way=c.way..'+look' end
    end
   elseif k==160+K.HWL_SEAT_AGAIN then   -- still on foot: a second one (an NPC pilot in the chair leaves at the first)
    if c.way=='performed' and not seated() then c.way='performed+'..(K.seat_menu(tools):match('result=(%S+)') or '?') end
   elseif k==300 then
    c.sat=seated()
    if not c.sat then S.checks=S.checks+1;S.seat_way=c.way;return finish(false,'sit_down') end
    ap_on()
   elseif k>300 and k<420 then       -- the autopilot back on (seen once: after the last exit of a hop it may arrive at once)
    if where().ap then c.ap=true elseif k==360 and not S.through then ap_on() end   -- (not to a gate passed)
   elseif k==420 then
    c.ap=c.ap or where().ap
    local turn=angle(c.h2[1],c.h1[1])+angle(c.h2[2],c.h1[2])
    local drift=(angle(c.h1[1],c.h0[1])+angle(c.h1[2],c.h0[2]))*3
    local good=turn>=0.05 and turn>2*drift and c.stood and c.sat and c.ap
    if c.hw and c.hw<=K.HWL_REDO_BEFORE and (S.redo or 0)<K.HWL_REDO_MAX and i<deadline then   -- a highway's pull while the stick was measured (no time left: counted)
     S.redo=(S.redo or 0)+1
     local riding=where().highway
     if riding then S.phase,S.k,S.idle,S.still='fly',0,0,0 else S.phase,S.k,S.c='check',0,{} end   -- its exit's check, or at once
     return string.format('redo n=%d hw=%d highway=%s turn=%.3f drift=%.3f then=%s',S.ride.n,c.hw,c.hw_macro,turn,drift,riding and 'ride' or 'again')
    end
    S.redo=0
    S.checks=S.checks+1
    if good then S.good=S.good+1 end
    S.phase,S.k,S.idle,S.still='fly',0,0,0
    local function b(x) return x and 1 or 0 end
    return string.format('check n=%d turn=%.3f drift=%.3f speed=%.0f/%.0f can_stand=%d stood=%d sat=%d ap=%d seat=%s ok=%s%s',S.ride.n,turn,drift,
     c.s0 or -1,c.s1 or -1,b(c.can),b(c.stood),b(c.sat),b(c.ap),c.way or '-',tostring(good),c.hw and ' hw='..c.hw or '')
   end
   return nil
  end
  return nil
 end
 return L
end
-- A ship flown BY HAND at a saved thing, as a person with a stick flies it (the op hand_at, test only; players who loop round
-- a gate, 28 Dec): every call is one look at where the thing stands in the ship's own frame (GetPositionalOffset: right,
-- up, ahead) and one move of the stick, the steering axes of this client's own record (ranges 1 yaw, 2 pitch). 'try' of a
-- chain calls it every tick until it answers 'there WHY ...'; before that it answers 'on ...'. No autopilot. how:
--   to='at' (or nil): the nose at it; there: 'near' (`within` metres, or `sec` seconds of its flight, before it), 'past'
--                     (it is behind a ship it was ahead of: with `side`), 'through' (the ship is in another sector or in a highway)
--   to='off': the nose away from it; there: 'far' (`beyond` metres, or `sec` seconds of its flight, away) or 'through'
--   to='see': no stick (the autopilot steers), the ends of 'at'; to='ride': no stick, there: 'out' (the ship is in no highway)
--   side=M: at a place M metres beside it, to the ship's right (negative: left): a gate missed
-- Which way an axis turns the ship is learned: the angle on it grew while the stick was held to one side = the other way.
K.HAND={FULL=0.8,LEAD=0.3,LEARN=20,GREW=0.05,AGAIN=10,BEHIND=2.6}   -- radians of a full stick, seconds looked ahead, calls, radians, calls, radians
function K.hand_at(tools,saved,how)
 for _,line in ipairs({'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;',
   'UIPosRot GetPositionalOffset(UniverseID positionalid, UniverseID spaceid);','UIPosRot GetObjectPositionInSector(UniverseID objectid);',
   'UniverseID GetPlayerOccupiedShipID(void);','double GetCurrentGameTime(void);'}) do pcall(ffi.cdef,line) end
 local C,env,H=tools.C,tools.env,K.HAND
 how=how or {}
 local S=tools.hand or {axes={{sign=1,out=0,held=0,n=0},{sign=1,out=0,held=0,n=0}},speed=0}
 tools.hand=S
 local function stick(n,want)
  local a=S.axes[n]
  want=math.floor(math.max(-1,math.min(1,want))*20+0.5)/20
  a.held=a.held+1
  if want==a.out and (want==0 or a.held<H.AGAIN) then return end
  a.out,a.held=want,0
  tools.gate.pilot_stock_inject('range',n,want)
 end
 local function sector_of(x) local s=x and env.GetContextByClass(x,'sector',false);return s and tostring(env.GetComponentData(s,'macro')) or 'none' end
 local id=C.GetPlayerOccupiedShipID()
 if tonumber(id)==0 then return 'on no_ship' end
 local ship=env.ConvertStringToLuaID((tostring(id):gsub('ULL$','')))
 local here,highway=sector_of(ship),env.GetContextByClass(ship,'highway',false)
 local now,p=tonumber(C.GetCurrentGameTime()) or 0,C.GetObjectPositionInSector(id)
 if S.at and S.sector==here and now>S.time then
  S.speed=math.sqrt((p.x-S.at[1])^2+(p.y-S.at[2])^2+(p.z-S.at[3])^2)/(now-S.time)
 end
 local step=S.time and now-S.time or 0
 if not S.time or now~=S.time then S.at,S.time={p.x,p.y,p.z},now end
 S.sector=here
 local function there(why,rest)
  stick(1,0);stick(2,0);S.ahead,S.turn=nil,nil
  return string.format('there %s t=%.2f sector=%s v=%.0f%s',why,now,here,S.speed,rest or '')
 end
 if how.to=='ride' then return highway and 'on ride v='..math.floor(S.speed) or there('out') end
 if highway or here~=sector_of(tools.saved_lua(saved)) then return there('through',highway and ' highway='..tostring(env.GetComponentData(highway,'macro')) or '') end
 local o=C.GetPositionalOffset(tools.saved_id(saved),id)
 local d=math.sqrt(o.x*o.x+o.y*o.y+o.z*o.z)
 local text=string.format(' d=%.0f at=%.0f/%.0f/%.0f stick=%.2f/%.2f sign=%d/%d',d,o.x,o.y,o.z,S.axes[1].out,S.axes[2].out,S.axes[1].sign,S.axes[2].sign)
 local left=S.speed>1 and d/S.speed or math.huge
 if how.to=='off' then
  if (how.beyond and d>=how.beyond) or (how.sec and S.speed>1 and left>=how.sec) then return there('far',text) end
 else
  if (how.within and d<=how.within) or (how.sec and left<=how.sec) then return there('near',text) end
  if o.z>0 then S.ahead=true elseif S.ahead and how.side then return there('past',text) end
  if how.to=='see' then return string.format('on see t=%.2f v=%.0f%s',now,S.speed,text) end
 end
 local x,y,z=o.x+(how.side or 0),o.y,o.z
 if how.to=='off' then x,y,z=-x,-y,-z end
 -- behind the ship: round first, for the nose up would bring it no nearer
 local angles={math.atan2(x,z),z>0 and math.atan2(y,z) or 0}
 S.turn=S.turn or {}
 for n,angle in ipairs(angles) do
  local a=S.axes[n]
  -- straight behind: either way round is right, and the one begun stays
  if n==1 and math.abs(angle)>H.BEHIND and S.turn.way then angle=S.turn.way*math.abs(angle) end
  if n==1 then S.turn.way=angle<0 and -1 or 1 end
  local last=S.turn[n]
  local rate=last and step>0 and (angle-last)/step or 0
  S.turn[n]=angle
  local side=a.out>=0.3 and 1 or a.out<=-0.3 and -1 or 0
  if side==0 or side~=a.side then a.side,a.n,a.from=side,0,math.abs(angle)
  else
   a.n=a.n+1
   if a.n>=H.LEARN then
    if math.abs(angle)>a.from+H.GREW and math.abs(angle)<H.BEHIND then a.sign=-a.sign end
    a.n,a.from=0,math.abs(angle)
   end
  end
  stick(n,a.sign*(angle+H.LEAD*rate)/H.FULL)
 end
 return string.format('on %s t=%.2f v=%.0f%s',how.to or 'at',now,S.speed,text)
end
-- Named script actions for runs without people; arguments are saved IDs or slots, resolved when they run.
-- plan: list of {tick, op, ...}, ticks relative to the pilot window start.
-- The station fixtures' module blueprints (the MD cue StationKit names the same wares for the player faction).
K.STATION_BLUEPRINTS={'module_arg_conn_base_01','module_arg_conn_cross_01','module_arg_stor_container_s_01','module_arg_dock_m_01',
 'module_gen_prod_energycells_01','module_arg_hab_s_01','module_arg_pier_l_01','module_arg_def_claim_01'}
-- One slot ship per player faction, in slot order: slot 1's alone in coop, every slot's in factions mode.
function K.faction_ships(tools)
 local seen,ships={},{}
 for k=1,tools.slots or 1 do
  local ok,ship=pcall(tools.slot_lua,k)
  local owner=ok and tools.env.GetComponentData(ship,'owner') or nil
  if owner and not seen[owner] then seen[owner]=true;ships[#ships+1]=ship end
 end
 return ships
end
-- ---------------------------------------------------------------------------------------------------------------------
-- Station building and trading with its build storage as a person does it in the stock menus (scenario stationbuild of
-- tools/dev/action_tests.py; the game of 7 Dec 2026: station building and trading with a build storage's wares).
-- This client's own player, its own newest plot (the build family's apply names it: tools.build.session.plots), its own
-- fixture ships of {tick,'sb_kit',SLOT} (MD StationTradeKit: construction vessel SBB<slot>, freighter SBF<slot>).
--  {tick,'sb_kit',SLOT[,HULL,CLAY,CELLS,OWN]}: the fixture, canonical (every client's plan at the same tick).
--  {tick,'sb_plot',KM}: the map's plot placement beside this player's ship (ReserveBuildPlot, a KM km cube), as a poll step
--    (every 10 ticks): asked again, on another side, while no plot of this player has appeared K.SB_TRY_CALLS reads after
--    a try (X4 answered 0 at the apply: no room there). Answers 'plot=ID' once there is one.
--  {tick,'sb_licence'}: the map's "Buy licence" for that plot (MapMenu.buttonBuyPlot's calls in its commit scope).
--  {tick,'sb_open'}: the station menu for that plot, as the map's "Continue" opens it.
--  {tick,'sb_load',PLAN}: the station menu's "Load" dropdown with a plan ID (menu.dropdownLoad: the construction map).
--  {tick,'sb_confirm'} / {tick,'sb_estimate'} / {tick,'sb_assign'}: the station menu's "Confirm module changes",
--    "Accept Estimate" and "Assign or hire a Builder" (its own handlers, wrapped by the build core as a click's are).
--  {tick,'sb_select'}: in the map that button opens (mode selectCV), this player's own construction vessel SBB<slot>.
--  {tick,'sb_price',PERCENT}: the station menu's build storage price modifier: its checkbox on, then its slider.
--  {tick,'sb_trade',WHO,PARTNER}: the trade menu in its ware exchange mode as the interact menu's "Exchange wares" opens it,
--    between WHO ('own': this player's ship, 'freighter': SBF<slot>) and PARTNER ('storage': the plot's build storage).
--  {tick,'sb_slide',WARE,UNITS}: that open menu's slider of WARE moved by UNITS out of the ship into the partner (negative:
--    into the ship), the slider's own handler (menu.slidercellShipCargo, as a person's drag); answers the menu's orders.
--  {tick,'sb_trade_confirm'} / {tick,'sb_trade_close'}: that menu's Confirm / its close.
--  {tick,'sb_settle','off'|'on'}: test only, this client: the station menu's plan reload after a commit at once (as before
--    the wait for X4's build storage, native_gate_ui_build_core.lua K.PLAN_SETTLE_OFF), or with the wait again.
--  {tick,'sb_look'}: read only: the station menu (shown, holomap, the plan it shows, unconfirmed changes), the plot's
--    station (planned sequence fingerprint and entries, modules, licence), its build storage (money, wares).
--  {tick,'sb_trade_look'}: read only: the open trade menu (mode, ship, partner, its wares, the orders).
--  {tick,'sb_bigplan',N,MACRO,STEP}: test only: a station plan of N free modules of MACRO on a grid STEP metres apart around
--    the plot's centre committed for this player's plot as the station menu's Confirm does (one plan record: the build
--    family's script plan, gate.ui_build_plan, in a commit scope); answers the record's size and the build core's answer.
--  {tick,'sb_planned_all'}: read only, the same on every client: every player's newest plot's planned modules and the
--    planned sequence's fingerprint (gate.ui_build_planned), slot by slot.
--  {tick,'sb_storage'}: read only, the same on every client: every player station's build storage (money, wares, price
--    factor, its buy offers of hull parts), sorted by code.
--  {tick,'sb_edit','remove'[,'first']}: the open station menu's construction map edited as its own module removal does
--    (RemoveItemFromConstructionMap2 on the menu's entry: the last one, or the first), unconfirmed until sb_confirm.
--  {tick,'sb_tasks'}: read only: the plot's station's build tasks, in progress and queued (ID, faction, queue position,
--    missing resources), as the stock menus read them.
K.SB_OPS={sb_settle=true,sb_kit=true,sb_plot=true,sb_licence=true,sb_use=true,sb_open=true,sb_load=true,sb_confirm=true,sb_estimate=true,sb_assign=true,sb_select=true,
 sb_price=true,sb_trade=true,sb_slide=true,sb_trade_confirm=true,sb_trade_close=true,sb_look=true,sb_trade_look=true,sb_storage=true,
 sb_bigplan=true,sb_planned_all=true,sb_edit=true,sb_tasks=true}
K.SB_TRY_CALLS=12   -- sb_plot's reads (a poll step, one every 10 ticks) before it places the plot on the next side
K.SB={}   -- this client's own plot tries: {tries, at (the read of the try), calls, before (the newest plot then)}
function K.sb_cdefs()
 for _,line in ipairs({'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;',
   'typedef struct { float x; float y; float z; } Coord3D;','UniverseID GetPlayerOccupiedShipID(void);','UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);',
   'UIPosRot GetObjectPositionInSector(UniverseID objectid);','UniverseID ReserveBuildPlot(UniverseID,const char*,const char*,UIPosRot,float,float,float);',
   'int64_t GetBuildPlotPrice(UniverseID sectorid, UIPosRot location, float x, float y, float z, const char* factionid);',
   'int64_t GetBuildPlotPayment(UniverseID stationid, bool* positionchanged);','Coord3D GetBuildPlotSize(UniverseID stationid);',
   'Coord3D GetBuildPlotCenterOffset(UniverseID stationid);','void PayBuildPlotSize(UniverseID stationid, Coord3D plotsize, Coord3D plotcenter);',
   'UniverseID GetSectorControlStation(UniverseID sectorid);','size_t GetNumStationModules(UniverseID stationid, bool includeconstructions, bool includewrecks);',
   'size_t GetNumPlannedStationModules(UniverseID defensibleid, bool includeall);','uint32_t GetNumAssignedConstructionVessels(UniverseID containerid);',
   'float GetContainerGlobalPriceFactor(UniverseID containerid);'}) do pcall(ffi.cdef,line) end
end
function K.sb_digits(v) return v and (tostring(v):gsub('ULL$','')) or nil end
function K.sb_plot_of(tools)
 local b=tools.build
 local plots=type(b)=='table' and type(b.session)=='table' and b.session.plots or nil
 return type(plots)=='table' and plots[tools.own_slot or 1] or nil
end
-- A ship of the player faction by its fixture name (SBB<slot>, SBF<slot>), as a Lua ID, or nil.
function K.sb_named(tools,name)
 for _,object in ipairs(tools.env.GetContainedObjectsByOwner('player') or {}) do
  if tools.env.GetComponentData(object,'name')==name then return object end
 end
end
function K.sb_storage_of(tools,station)
 local storage=station and tools.env.GetComponentData(tools.env.ConvertStringToLuaID(station),'buildstorage')
 return storage and tools.env.ConvertIDTo64Bit(storage) or nil
end
function K.sb_wares(tools,container)
 local cargo=container and tools.env.GetComponentData(tools.env.ConvertStringToLuaID(K.sb_digits(container)),'cargo')
 local names={}
 for ware,amount in pairs(type(cargo)=='table' and cargo or {}) do names[#names+1]=tostring(ware)..':'..tostring(amount) end
 table.sort(names)
 return #names>0 and table.concat(names,',') or '-'
end
-- An op's error is its answer ('error=...'), so a test run goes on past a step a session refuses or a menu lacks.
function K.sb_call(e,tools)
 local call=K.sb_op(e,tools)
 return function(...)
  local ok,result=pcall(call,...)
  if ok then return result end
  return 'error='..tostring(result):gsub('%s+',' '):sub(1,160)
 end
end
function K.sb_op(e,tools)
 local op,env,C=e[2],tools.env,tools.C
 K.sb_cdefs()
 local function menu_shown(name) local m=tools.menu(name);return m and m.shown and m or nil end
 if op=='sb_settle' then return function()
   if type(X4LAN_UI_BUILD_CORE)~='table' then return 'no_build_core' end
   X4LAN_UI_BUILD_CORE.PLAN_SETTLE_OFF=e[3]=='off' or nil
   return 'settle='..(X4LAN_UI_BUILD_CORE.PLAN_SETTLE_OFF and 'off' or 'on') end end
 if op=='sb_kit' then return function()
   env.AddUITriggeredEvent('X4LAN_UiReplay','StationTradeKit',{ship=tools.slot_lua(e[3]),slot=e[3],hull=e[4] or 150,clay=e[5] or 50,cells=e[6] or 100,own=e[7] or 20})
   return 'lua' end end
 if op=='sb_plot' then return function()
   local st=K.SB
   local plot=K.sb_plot_of(tools)
   if st.tries and plot and plot~=st.before then return 'plot='..plot..' tries='..st.tries end
   st.calls=(st.calls or 0)+1
   if st.tries and st.calls-st.at<K.SB_TRY_CALLS then return 'waiting try='..st.tries end
   st.before=st.before or plot or '-'
   st.tries=(st.tries or 0)+1;st.at=st.calls
   local ship=C.GetPlayerOccupiedShipID()
   local sector=C.GetContextByClass(ship,'sector',false)
   local at=C.GetObjectPositionInSector(ship)
   local size=(e[3] or 4)*1000
   local sides={{1,0},{-1,0},{0,1},{0,-1}}
   local side=sides[(st.tries-1)%#sides+1]
   local loc=ffi.new('UIPosRot')
   loc.x=at.x+side[1]*(size/2+1500);loc.y=at.y;loc.z=at.z+side[2]*(size/2+1500)
   local answer=C.ReserveBuildPlot(sector,'player','factory',loc,size,size,size)
   return string.format('try=%d answer=%s sector=%s at=%.0f,%.0f,%.0f',st.tries,K.sb_digits(answer),K.sb_digits(sector),loc.x,loc.y,loc.z) end end
 if op=='sb_licence' then return function()
   local plot=K.sb_plot_of(tools)
   if not plot then return 'no_plot' end
   local id=env.ConvertStringTo64Bit(plot)
   local sector=C.GetContextByClass(id,'sector',false)
   local size=C.GetBuildPlotSize(id)
   local position=C.GetObjectPositionInSector(id)
   local moved=ffi.new('bool[1]',0)
   local paid=tonumber(C.GetBuildPlotPayment(id,moved)) or 0
   local full=tonumber(C.GetBuildPlotPrice(sector,position,size.x,size.y,size.z,'player')) or 0
   local price=math.max(0,full-paid)
   local control=C.GetSectorControlStation(sector)
   local center=C.GetBuildPlotCenterOffset(id)
   tools.build.session.with_scope('MapMenu.buttonBuyPlot',function()
    if price>0 and K.sb_digits(control)~='0' then env.TransferPlayerMoneyTo(price,control) end
    C.PayBuildPlotSize(id,size,center)
   end)
   return string.format('licence plot=%s price=%.0f size=%.0fx%.0fx%.0f',plot,price,size.x,size.y,size.z) end end
 if op=='sb_bigplan' then return function()
   local plot=K.sb_plot_of(tools)
   if not plot then return 'no_plot' end
   local n,macro,step=e[3],e[4],e[5] or 400
   local side=math.ceil(n^(1/3)-1e-9)
   local rows={}
   for i=0,n-1 do
    local x,y,z=i%side,math.floor(i/side)%side,math.floor(i/(side*side))
    rows[#rows+1]=string.format('%s,-,-,-,%d,%d,%d',macro,(x-(side-1)/2)*step,(y-(side-1)/2)*step,(z-(side-1)/2)*step)
   end
   local spec=table.concat(rows,';')
   local b=tools.build
   local ok,why=b.session.with_scope('script.plan',function() return b.tools.gate.ui_build_plan(plot,spec) end)
   return string.format('bigplan modules=%d text=%d plot=%s ok=%s why=%s',n,#spec,plot,tostring(ok),tostring(why)) end end
 if op=='sb_planned_all' then return function()
   local b=tools.build
   local plots=type(b)=='table' and type(b.session)=='table' and b.session.plots or {}
   local parts={}
   for k=1,8 do
    local plot=plots[k]
    if plot then
     local fp,count=b.tools.gate.ui_build_planned(plot)
     parts[#parts+1]=string.format('%d:planned=%s:fp=%s',k,tostring(count),tostring(fp))
    end
   end
   return #parts>0 and table.concat(parts,' ') or 'none' end end
 if op=='sb_edit' then return function()
   local m=menu_shown('StationConfigurationMenu')
   if not m then return 'no_menu' end
   if not m.holomap or m.holomap==0 then return 'no_holomap' end
   for _,line in ipairs({'void RemoveItemFromConstructionMap2(UniverseID holomapid, size_t itemidx, bool removesequence);',
     'size_t GetNumBuildMapConstructionPlan(UniverseID holomapid, bool usestoredplan);'}) do pcall(ffi.cdef,line) end
   local plan=type(m.constructionplan)=='table' and m.constructionplan or {}
   local before=#plan
   if e[3]=='remove' then
    -- the menu's own list: the last entry by default (a leaf of the stock plans), or 'first'
    local at=e[4]=='first' and 1 or before
    local entry=plan[at]
    if type(entry)~='table' then return 'no_entry map='..before end
    local idx=tonumber(entry.idx) or (at-1)
    local held=tonumber(C.GetNumBuildMapConstructionPlan(m.holomap,false))
    C.RemoveItemFromConstructionMap2(m.holomap,idx,false)
    -- the construction map's own count before and after (what the Confirm's capture reads), the menu's list before
    return string.format('edit remove at=%d idx=%d macro=%s component=%s map=%d holo=%d/%d',at,idx,tostring(entry.macro),
     tostring(entry.component and K.sb_digits(entry.component) or '-'),before,held,tonumber(C.GetNumBuildMapConstructionPlan(m.holomap,false)))
   end
   return 'kind='..tostring(e[3]) end end
 if op=='sb_tasks' then return function()
   for _,line in ipairs({'typedef uint64_t BuildTaskID;','typedef struct { BuildTaskID id; UniverseID buildingcontainer; UniverseID component; const char* macro; '..
     'const char* factionid; UniverseID buildercomponent; int64_t price; bool ismissingresources; uint32_t queueposition; } BuildTaskInfo;',
     'uint32_t GetNumBuildTasks(UniverseID,UniverseID,bool,bool);','uint32_t GetBuildTasks(BuildTaskInfo*,uint32_t,UniverseID,UniverseID,bool,bool);'}) do pcall(ffi.cdef,line) end
   local plot=K.sb_plot_of(tools)
   if not plot then return 'no_plot' end
   local station=env.ConvertStringTo64Bit(plot)
   local parts={}
   for _,progress in ipairs({true,false}) do
    local n=tonumber(C.GetNumBuildTasks(station,0,progress,false)) or 0
    local rows={}
    if n>0 then
     local tasks=ffi.new('BuildTaskInfo[?]',n)
     n=tonumber(C.GetBuildTasks(tasks,n,station,0,progress,false))
     for i=0,n-1 do
      rows[#rows+1]=string.format('%s/%s/q%d/m%s',tostring(tasks[i].id),ffi.string(tasks[i].factionid),tonumber(tasks[i].queueposition),tasks[i].ismissingresources and 1 or 0)
     end
    end
    parts[#parts+1]=(progress and 'building=' or 'queued=')..n..(#rows>0 and ':'..table.concat(rows,',') or '')
   end
   return 'tasks '..table.concat(parts,' ') end end
 -- {tick,'sb_use',STATION}: the ops below work on this standing station of the player's (a saved ID), not on a new plot
 if op=='sb_use' then return function()
   local b=tools.build
   if type(b)~='table' or type(b.session)~='table' then return 'no_build_core' end
   b.session.plots=type(b.session.plots)=='table' and b.session.plots or {}
   b.session.plots[tools.own_slot or 1]=K.sb_digits(tools.ship_id(e[3]))
   local plot=K.sb_plot_of(tools)
   return 'station='..tostring(plot)..' owned='..tostring(env.GetComponentData(env.ConvertStringToLuaID(plot),'isplayerowned') and true or false) end end
 if op=='sb_open' then return function()
   local plot=K.sb_plot_of(tools)
   if not plot then return 'no_plot' end
   env.OpenMenu('StationConfigurationMenu',{0,0,env.ConvertStringToLuaID(plot)},nil)
   return 'opened plot='..plot end end
 if op=='sb_load' then return function()
   local m=menu_shown('StationConfigurationMenu')
   if not m then return 'no_menu' end
   if not m.holomap or m.holomap==0 then return 'no_holomap' end
   m.dropdownLoad(nil,e[3])
   return 'loaded map='..tostring(type(m.constructionplan)=='table' and #m.constructionplan)..' changes='..tostring(m.haschanges and true or false) end end
 if op=='sb_confirm' or op=='sb_estimate' or op=='sb_assign' then return function()
   local m=menu_shown('StationConfigurationMenu')
   if not m then return 'no_menu' end
   local map=type(m.constructionplan)=='table' and #m.constructionplan or -1
   if op=='sb_confirm' then m.buttonConfirm()
   elseif op=='sb_estimate' then m.buttonSetMoneyToEstimate()
   else m.buttonAssignConstructionVessel() end
   return op..' map='..map..string.format(' total=%.0f',tonumber(m.totalprice) or -1) end end
 if op=='sb_select' then return function()
   local m=menu_shown('MapMenu')
   if not m then return 'no_map' end
   if m.mode~='selectCV' then return 'mode='..tostring(m.mode) end
   local builder=K.sb_named(tools,'SBB'..tostring(tools.own_slot or 1))
   if not builder then return 'no_builder' end
   m.selectCV(env.ConvertIDTo64Bit(builder))
   return 'selected builder='..tostring(env.GetComponentData(builder,'idcode')) end end
 if op=='sb_price' then return function()
   local m=menu_shown('StationConfigurationMenu')
   if not m then return 'no_menu' end
   if not m.buildstorage or m.buildstorage==0 then return 'no_buildstorage' end
   m.globalpricefactor=C.GetContainerGlobalPriceFactor(m.buildstorage)
   if type(m.tradewares)~='table' then return 'no_tradewares' end
   local wares=#m.tradewares
   -- the ware rows of the open "Ware orders" section hold each ware's price range (the section's own read)
   for _,ware in ipairs(m.tradewares) do
    if not ware.minprice then ware.minprice,ware.maxprice=env.GetWareData(ware.ware,'minprice','maxprice') end
   end
   if m.globalpricefactor<0 then m.checkboxToggleGlobalWarePriceModifier() end
   m.slidercellGlobalWarePriceFactor(nil,e[3])
   return string.format('price percent=%s wares=%d before=%.2f',tostring(e[3]),wares,tonumber(m.globalpricefactor) or -9) end end
 if op=='sb_trade' then return function()
   local plot=K.sb_plot_of(tools)
   local storage=K.sb_storage_of(tools,plot)
   if not storage then return 'no_buildstorage' end
   local ship
   if e[3]=='own' then ship=env.ConvertStringToLuaID(K.sb_digits(C.GetPlayerOccupiedShipID()))
   else ship=K.sb_named(tools,'SBF'..tostring(tools.own_slot or 1)) end
   if not ship then return 'no_ship' end
   env.OpenMenu('MapMenu',{0,0,true,nil,nil,'tradecontext',{env.ConvertStringToLuaID(K.sb_digits(storage)),ship,true}},nil)
   return 'opened ship='..tostring(env.GetComponentData(ship,'idcode'))..' storage='..K.sb_digits(storage) end end
 if op=='sb_slide' then return function()
   local m=menu_shown('MapMenu')
   if not m or m.contextMenuMode~='trade' or type(m.contextMenuData)~='table' then return 'no_trade_menu' end
   local c=m.contextMenuData
   local row
   for _,w in ipairs(type(c.waredatalist)=='table' and c.waredatalist or {}) do if w.ware==e[3] then row=w end end
   if not row then return 'no_row wares='..tostring(type(c.waredatalist)=='table' and #c.waredatalist) end
   m.slidercellShipCargo(row.sell and row.sell.id,row.buy and row.buy.id,e[3],0,-e[4])
   local orders={}
   for id,amount in pairs(c.orders or {}) do if amount~=0 then orders[#orders+1]=tostring(amount) end end
   table.sort(orders)
   return 'slid orders='..(#orders>0 and table.concat(orders,',') or '-')..' buy='..tostring(row.buy and row.buy.amount)..' sell='..tostring(row.sell and row.sell.amount) end end
 if op=='sb_trade_confirm' then return function()
   local m=menu_shown('MapMenu')
   if not m or m.contextMenuMode~='trade' then return 'no_trade_menu' end
   m.buttonConfirmTrade()
   return 'confirmed' end end
 if op=='sb_trade_close' then return function()
   local m=menu_shown('MapMenu')
   if not m then return 'no_map' end
   env.Helper.closeMenu(m,'close')
   if type(m.cleanup)=='function' then m.cleanup() end
   return 'closed' end end
 if op=='sb_trade_look' then return function()
   local m=menu_shown('MapMenu')
   if not m then return 'map=closed' end
   local c=type(m.contextMenuData)=='table' and m.contextMenuData or {}
   local wares={}
   for _,w in ipairs(type(c.waredatalist)=='table' and c.waredatalist or {}) do
    wares[#wares+1]=tostring(w.ware)..':'..tostring(w.buy and w.buy.amount or '-')..'/'..tostring(w.sell and w.sell.amount or '-')
   end
   local orders={}
   for id,amount in pairs(c.orders or {}) do if amount~=0 then orders[#orders+1]=tostring(amount) end end
   return 'map=shown context='..tostring(m.contextMenuMode)..' exchange='..tostring(c.wareexchange)..' ship='..tostring(K.sb_digits(c.currentShip))..
    ' partner='..tostring(K.sb_digits(c.component))..' wares='..(#wares>0 and table.concat(wares,',') or '-')..' orders='..(#orders>0 and table.concat(orders,',') or '-') end end
 if op=='sb_look' then return function()
   local parts={}
   local m=menu_shown('StationConfigurationMenu')
   parts[#parts+1]='menu='..(m and 'shown' or 'closed')
   if m then
    parts[#parts+1]='holomap='..tostring(m.holomap and m.holomap~=0 and 1 or 0)
    parts[#parts+1]='map='..tostring(type(m.constructionplan)=='table' and #m.constructionplan or -1)
    parts[#parts+1]='changes='..tostring(m.haschanges and true or false)
    -- the construction map's own entry count (what a Confirm's capture reads)
    pcall(ffi.cdef,'size_t GetNumBuildMapConstructionPlan(UniverseID holomapid, bool usestoredplan);')
    local okh,held=pcall(function() return m.holomap and m.holomap~=0 and tonumber(C.GetNumBuildMapConstructionPlan(m.holomap,false)) or -1 end)
    parts[#parts+1]='holo='..tostring(okh and held or -2)
    parts[#parts+1]=string.format('total=%.0f',tonumber(m.totalprice) or -1)
    -- the builders the menu lists (its "Assign or hire a Builder" button is there while it lists none)
    parts[#parts+1]='cvs='..tostring(type(m.constructionvessels)=='table' and #m.constructionvessels or -1)
    parts[#parts+1]=string.format('factor=%.2f',tonumber(m.globalpricefactor) or -9)
   end
   local plot=K.sb_plot_of(tools)
   parts[#parts+1]='plot='..tostring(plot or '-')
   if plot then
    local id=env.ConvertStringTo64Bit(plot)
    local fp,count
    if tools.gate.ui_build_planned then fp,count=tools.gate.ui_build_planned(plot) end
    parts[#parts+1]='planned='..tostring(count)..' fp='..tostring(fp)
    parts[#parts+1]='modules='..tonumber(C.GetNumStationModules(id,false,false))..'/'..tonumber(C.GetNumStationModules(id,true,false))
    -- a construction vessel is assigned to the build storage (the station's own count stays 0 while it builds)
    local storage64=K.sb_storage_of(tools,plot)
    parts[#parts+1]='builders='..tonumber(C.GetNumAssignedConstructionVessels(id))..'/'..(storage64 and tonumber(C.GetNumAssignedConstructionVessels(storage64)) or -1)
    local moved=ffi.new('bool[1]',0)
    parts[#parts+1]=string.format('licence=%.0f',tonumber(C.GetBuildPlotPayment(id,moved)) or -1)
    local storage=K.sb_storage_of(tools,plot)
    if storage then
     parts[#parts+1]=string.format('budget=%.0f',tonumber(env.GetComponentData(env.ConvertStringToLuaID(K.sb_digits(storage)),'money')) or -1)
     parts[#parts+1]='stored='..K.sb_wares(tools,storage)
    end
   end
   local f=K.sb_named(tools,'SBF'..tostring(tools.own_slot or 1))
   parts[#parts+1]='freighter='..(f and K.sb_wares(tools,env.ConvertIDTo64Bit(f)) or 'none')
   parts[#parts+1]='own='..K.sb_wares(tools,C.GetPlayerOccupiedShipID())
   return table.concat(parts,' ') end end
 if op=='sb_storage' then return function()
   local rows={}
   for _,station in ipairs(env.GetContainedStationsByOwner('player',nil,true) or {}) do
    local code=env.GetComponentData(station,'idcode')
    local storage=env.GetComponentData(station,'buildstorage')
    if storage then
     local s64=env.ConvertIDTo64Bit(storage)
     local money=env.GetComponentData(storage,'money')
     local buy=0
     local price='-'
     for _,td in ipairs(env.GetTradeList(storage) or {}) do
      if td.isbuyoffer then buy=buy+1;if td.ware=='hullparts' then price=string.format('%.2f/%s',tonumber(td.price) or -1,tostring(td.amount)) end end
     end
     rows[#rows+1]=string.format('%s/budget=%.0f/factor=%.2f/buyoffers=%d/hull=%s/stored=%s',tostring(code),tonumber(money) or -1,
      tonumber(C.GetContainerGlobalPriceFactor(s64)) or -9,buy,price,K.sb_wares(tools,s64))
    end
   end
   table.sort(rows)
   return 'storages='..#rows..(#rows>0 and ' '..table.concat(rows,' ') or '') end end
 error('unknown station build op '..tostring(op))
end
-- Test only: a ship's order failures as X4's map lists them in its order queue (menu_map: a row per failed order with its X,
-- and the failed behaviour's row with its X). The types and calls are X4's own; declared here when no menu did yet.
function K.order_failure_types()
 pcall(ffi.cdef,'typedef uint64_t UniverseID;')
 pcall(ffi.cdef,'typedef uint64_t AIOrderID;')
 if not pcall(ffi.typeof,'OrderFailure') then
  pcall(ffi.cdef,'typedef struct { uint32_t id; AIOrderID orderid; const char* orderdef; const char* message; double timestamp; bool wasdefaultorder; bool wasinloop; } OrderFailure;')
 end
 for _,decl in ipairs({'uint32_t GetNumOrderFailures(UniverseID controllableid, bool includelooporders);',
   'uint32_t GetOrderFailures(OrderFailure* result, uint32_t resultlen, UniverseID controllableid, bool includelooporders);',
   'bool GetDefaultOrderFailure(OrderFailure* result, UniverseID controllableid);','bool HasControllableAnyOrderFailures(UniverseID controllableid);',
   'void RemoveOrderFailure(UniverseID controllableid, uint32_t id);','void RemoveDefaultOrderFailure(UniverseID controllableid);',
   'uint32_t GetNumOrders(UniverseID controllableid);'}) do pcall(ffi.cdef,decl) end
end
-- Test only: X4's own calls for the coordination points, as its menus make them. e: {tick,op,...}; ships are saved IDs, or 'named:NAME'.
function K.sync_point_op(tools,e)
 for _,decl in ipairs({'typedef uint64_t UniverseID;','bool SetOrderSyncPointID(UniverseID controllableid, size_t orderidx, uint32_t syncid, bool checkonly);',
   'void RemoveOrderSyncPointID(UniverseID controllableid, size_t orderidx);','void ReleaseOrderSyncPoint(uint32_t syncid);',
   'void ReleaseOrderSyncPointFromOrder(UniverseID controllableid, size_t idx);','void SetSyncPointAutoRelease(uint32_t syncid, bool all, bool any);',
   'void SetSyncPointAutoReleaseFromOrder(UniverseID controllableid, size_t orderidx, bool all, bool any);',
   'uint32_t GetNumObjectsWithSyncPoint(uint32_t syncid, bool onlyreached);','bool GetSyncPointAutoRelease(uint32_t syncid, bool checkall);',
   'uint32_t GetNumOrders(UniverseID controllableid);',
   'typedef struct { uint32_t id; UniverseID owningcontrollable; size_t owningorderidx; bool reached; } SyncPointInfo2;',
   'bool GetSyncPointInfo2(UniverseID controllableid, size_t orderidx, SyncPointInfo2* result);'}) do pcall(ffi.cdef,decl) end
 local C,op,last=tools.C,e[2],3
 if op=='sync_info' then   -- the point of the order in that place, as the map's row and its list show it (read only)
  local info=ffi.new('SyncPointInfo2')
  local known=C.GetSyncPointInfo2(tools.saved_id(e[3]),e[4],info)
  return ('known=%s point=%d reached=%s'):format(tostring(known),info.id,tostring(info.reached))
 elseif op=='sync_set' then last=5;C.SetOrderSyncPointID(tools.saved_id(e[3]),e[4],e[5],false)
 elseif op=='sync_remove' then last=4;C.RemoveOrderSyncPointID(tools.saved_id(e[3]),e[4])
 elseif op=='sync_release' then C.ReleaseOrderSyncPoint(e[3])
 elseif op=='sync_release_order' then last=4;C.ReleaseOrderSyncPointFromOrder(tools.saved_id(e[3]),e[4])
 elseif op=='sync_auto' then last=5;C.SetSyncPointAutoRelease(e[3],e[4]==1,e[5]==1)
 elseif op=='sync_auto_order' then last=6;C.SetSyncPointAutoReleaseFromOrder(tools.saved_id(e[3]),e[4],e[5]==1,e[6]==1) end
 -- what stands behind it: of the point named last in the plan's line, how many ships have it, how many wait there
 local point=(op=='sync_release' or op=='sync_auto' or op=='sync_state') and e[3] or op=='sync_set' and e[5] or e[last+1]
 if not point then return 'done' end
 return ('point=%d ships=%d waiting=%d auto=%s'):format(point,tonumber(C.GetNumObjectsWithSyncPoint(point,false)),
  tonumber(C.GetNumObjectsWithSyncPoint(point,true)),tostring(C.GetSyncPointAutoRelease(point,true)))
end
-- The failures of the ship (64-bit ID), loop ones too: {id=,order=,message=,default=,loop=} each.
function K.order_failure_list(tools,id)
 K.order_failure_types()
 local C,out=tools.C,{}
 local n=tonumber(C.GetNumOrderFailures(id,true)) or 0
 if n<=0 then return out end
 local buf=ffi.new('OrderFailure[?]',n)
 n=tonumber(C.GetOrderFailures(buf,n,id,true)) or 0
 for i=0,n-1 do
  local f=buf[i]
  out[#out+1]={id=tonumber(f.id),order=f.orderdef~=nil and ffi.string(f.orderdef) or '-',message=f.message~=nil and ffi.string(f.message) or '-',
   default=f.wasdefaultorder and true or false,loop=f.wasinloop and true or false}
 end
 return out
end
-- One line: failures=N [id:order:d|l|-:message ...] behaviour_failed=ORDER|- any=BOOL orders=N (the map's view of the ship).
function K.order_failures(tools,id)
 local C,parts=tools.C,{}
 local list=K.order_failure_list(tools,id)
 for _,f in ipairs(list) do parts[#parts+1]=string.format('%d:%s:%s:%s',f.id,f.order,f.default and 'd' or f.loop and 'l' or '-',(f.message:gsub('[%s,;]','_')):sub(1,60)) end
 local d=ffi.new('OrderFailure')
 local behaviour=C.GetDefaultOrderFailure(d,id) and (d.orderdef~=nil and ffi.string(d.orderdef) or '?') or '-'
 return string.format('failures=%d [%s] behaviour_failed=%s any=%s orders=%s',#list,table.concat(parts,' '),behaviour,
  tostring(C.HasControllableAnyOrderFailures(id)),tostring(tonumber(C.GetNumOrders(id))))
end
function K.script(plan,start,tools)
 local by={}
 for _,e in ipairs(plan or {}) do
  local at,op=start+e[1],e[2]
  local call
  if op=='travel' then call=function() tools.C.StartPlayerActivity('travel');return 'ffi' end
  elseif op=='travel_stop' then call=function() tools.C.StopPlayerActivity('travel');return 'ffi' end
  elseif op=='travel_key' then call=function() return tools.gate.pilot_stock_inject('action',0x12f,0) end
  -- Test only: X4's own setter of this client's "controller active" ({tick,'ctl_flip',1|0}: as a touched pad or a moved
  -- mouse; {tick,'ctl_flip'}: the other one; lockstep_ctl_setpoint.h). The new value, -1 refused.
  elseif op=='ctl_flip' then call=function() return tostring(tools.gate.pilot_ctl_flip(e[3]))..' '..tostring(tools.gate.ctl_setpoint_status and tools.gate.ctl_setpoint_status()) end
  -- This client's SETA key ({tick,'seta_key'}: ask, the next one stop asking; session/seta.h), as travel_key.
  elseif op=='seta_key' then call=function() return tools.gate.pilot_stock_inject('action',0xe1,0) end
  -- This client's player asks for SETA or stops asking ({tick,'seta_set',1|0}): the key only when its own activity is not
  -- already that (an interruption or the travel drive may have ended the request). Scoped: its own HUD's activity.
  elseif op=='seta_set' then call=function()
    local ok,activity=pcall(function() return tools.env.GetPlayerActivity() end)
    local on=ok and activity=='seta'
    if (e[3]==1)==on then return 'kept activity='..tostring(activity) end
    return 'key='..tostring(tools.gate.pilot_stock_inject('action',0xe1,0))..' activity='..tostring(activity) end
  -- Read-only: the session's SETA as the gate decided it for this step and this client's own activity ({tick,'seta_look'}):
  -- the speed, running, the present / asking / held slots (masks), the last interruption (slot:reason@tick), the game time,
  -- the session's rule (1 all, 2 majority, 3 host), the last cancel (cause:slots@tick, session/seta.h SETA_CAUSE_*) and
  -- the slots that never vote (a parked host).
  elseif op=='seta_look' then call=function()
    local speed,engaged,present,requests,veto,last_slot,last_reason,last_tick,game,fast,rule,cause,cause_mask,cause_tick,refused,skip=tools.gate.seta_state()
    local ok,activity=pcall(function() return tools.env.GetPlayerActivity() end)
    -- this client's own ship's sector (own, as the activity: the report compares the rest between the clients)
    local okS,sector=pcall(function()
      local env=tools.env
      local ship=env.ConvertStringToLuaID(tostring(tools.C.GetPlayerOccupiedShipID()))
      local s=ship and env.GetContextByClass(ship,'sector',false)
      return s and tostring(env.GetComponentData(s,'macro')) or 'none' end)
    pcall(ffi.cdef,'bool IsAutoPilotActive(void);')
    local okA,ap=pcall(function() return tools.C.IsAutoPilotActive() end)
    return string.format('activity=%s speed=%.4f engaged=%s present=%s requests=%s veto=%s last=%s:%s@%s game=%.6f fast=%.3f sector=%s autopilot=%s rule=%s cause=%s:%s@%s skip=%s',
     ok and tostring(activity) or 'err',speed or -1,tostring(engaged),tostring(present),tostring(requests),tostring(veto),
     tostring(last_slot),tostring(last_reason),tostring(last_tick),game or -1,fast or -1,okS and tostring(sector) or 'err',
     okA and tostring(ap) or 'err',tostring(rule),tostring(cause),tostring(cause_mask),tostring(cause_tick),tostring(skip)) end
  -- This client's scan mode key ({tick,'scan_key'}: on, the next one off), as travel_key.
  elseif op=='scan_key' then call=function() return tools.gate.pilot_stock_inject('action',0x130,0) end
  -- This client's player starts the deep scan of its target ({tick,'scan_start'}), through the call the UI's scan
  -- action ends in (the action's own key needs the UI to have offered it: a person's hands).
  elseif op=='scan_start' then call=function() return tostring(tools.gate.scan_start())..' '..tostring(tools.gate.scan_diag and tools.gate.scan_diag()) end
  -- Read-only: what X4's can-scan test finds for this client's player and its target ({tick,'scan_diag'}).
  elseif op=='scan_diag' then call=function() return tostring(tools.gate.scan_diag()) end
  -- Read-only: this client's own long-range scan charge as its screen shows it, and what a release now decides
  -- ({tick,'lrs_look'}: presentation/ui/scan_long.h scl_look); {tick,'lrs_status'}: the module's status (the last send's power).
  elseif op=='lrs_look' then call=function() return tostring(tools.gate.scan_long_look and tools.gate.scan_long_look()) end
  elseif op=='lrs_status' then call=function() return tostring(tools.gate.scan_long_status and tools.gate.scan_long_status()) end
  elseif op=='scan_trace' then call=function() return tostring(tools.gate.scan_trace()) end
  -- This client's scan mode on or off ({tick,'scan_mode',1|0}): the call X4's own mode switch ends in.
  elseif op=='scan_mode' then call=function()
    if e[3]==1 or e[3]==true then tools.C.StartPlayerActivity('scan') else tools.C.StopPlayerActivity('scan') end
    return 'ffi' end
  elseif op=='target_slot' then call=function() return tools.C.SetSofttarget(tools.slot_id(e[3]),'') end
  -- {tick,'target_obj',SAVED}: a saved object (a fleet ship, a station) as this player's soft target, as a click on it (the
  -- target view then follows it). The showcase branch's op (e0e44cc1), here for its takes cap0..cap2 on this branch's gates.
  elseif op=='target_obj' then call=function() return tools.C.SetSofttarget(tools.saved_id(e[3]),'') end
  elseif op=='target_none' then call=function() return tools.env.RemoveSofttarget() end
  elseif op=='match' then call=function() return tools.gate.pilot_stock_inject('state',0x5b,e[3]) end
  -- {tick,'aim_look'} (read only): this client's aim HUD as X4 shows it: the aim assist icon (GetAimAssistState: 0 off, 1 on,
  -- 2 active), mouse steering, the soft target and whether it is in the player's weapon range (the lead mark's circle or X).
  elseif op=='aim_look' then call=function()
    for _,line in ipairs({'int32_t GetAimAssistState(void);','bool IsMouseSteeringActive(void);','bool IsTargetInPlayerWeaponRange(const UniverseID componentid);',
      'typedef struct { UniverseID softtargetID; const char* softtargetConnectionName; uint32_t messageID; } SofttargetDetails2;',
      'SofttargetDetails2 GetSofttarget2(void);'}) do pcall(ffi.cdef,line) end
    local target=tools.C.GetSofttarget2().softtargetID
    return 'assist='..tostring(tools.C.GetAimAssistState())..' mouse='..tostring(tools.C.IsMouseSteeringActive())..
      ' target='..tostring(target)..' in_range='..tostring(target~=0 and tools.C.IsTargetInPlayerWeaponRange(target)) end
  -- {tick,'hud_look'} (read only, K.SCOPED): what the stock crosshair script reads when it puts its crosshair, speed and
  -- hull bars up or takes them down (crosshair handling.lua: HasFlightControl, the target view, the widget system's ask,
  -- docked), the ship the HUD names, and the gate's last flight control edges delivered to this client's HUD (hud_last=
  -- state,which@tick,...: players/slots/pilot_slots.h phud_*). Action test suithud (6 Dec: the HUD gone after a suit exit).
  elseif op=='hud_look' then call=function()
    for _,line in ipairs({'bool IsExternalTargetMode(void);','bool IsExternalViewActive(void);','bool IsWidgetsystemRequestingCrosshairVisible(void);',
      'bool IsPlayerOccupiedShipDocked(void);','UniverseID GetPlayerOccupiedShipID(void);'}) do pcall(ffi.cdef,line) end
    local function flag(name) local ok,v=pcall(function() return tools.C[name]() end);return ok and tostring(v):gsub('ULL$','') or '?' end
    local status=tostring(tools.gate.pilot_inputs_status and tools.gate.pilot_inputs_status() or '')
    return 'flight='..tostring(tools.env.HasFlightControl and tools.env.HasFlightControl())..' target_view='..flag('IsExternalTargetMode')..
      ' external='..flag('IsExternalViewActive')..' widget='..flag('IsWidgetsystemRequestingCrosshairVisible')..' docked='..flag('IsPlayerOccupiedShipDocked')..
      ' ship='..flag('GetPlayerOccupiedShipID')..' hud='..(status:match(' hud=(%S+)') or '-')..' hud_last='..(status:match(' hud_last=(%S+)') or '-') end
  -- Test only, this client's own HUD (scenario radar, 3 Dec): {tick,'radar_display',MODE}: the HUD radar as the options
  -- menu's "Radar display" sets it (gameoptions callbackGameRadar): 'off', 'separate' or 'integrated' (display only).
  -- Read only: {tick,'radar_look'}: that setting and the gate's render_radar counters now (presentation/render/render_radar.h).
  elseif op=='radar_display' then call=function()
    for _,line in ipairs({'void SetHUDRadarActive(bool setting);','void SetHUDRadarSeparate(bool setting);'}) do pcall(ffi.cdef,line) end
    local mode=tostring(e[3])
    if mode=='off' then tools.C.SetHUDRadarActive(false)
    elseif mode=='separate' then tools.C.SetHUDRadarActive(true);tools.C.SetHUDRadarSeparate(true)
    elseif mode=='integrated' then tools.C.SetHUDRadarActive(true);tools.C.SetHUDRadarSeparate(false)
    else return 'mode='..mode..' unknown' end
    return 'radar='..mode end
  elseif op=='radar_look' then call=function()
    for _,line in ipairs({'bool IsHUDRadarActive(void);','bool GetHUDSeparateRadar(void);'}) do pcall(ffi.cdef,line) end
    local status=tostring(tools.gate.render_radar_status and tools.gate.render_radar_status() or '')
    local parts={'active='..tostring(tools.C.IsHUDRadarActive()),'separate='..tostring(tools.C.GetHUDSeparateRadar())}
    for _,key in ipairs({'mode','stage','why','calls','idle','found','no_focus','level','model','written','restores','other','big','refill','lag',
                         'identity','rehung','d_mrad','zone','count','failures','model_last'}) do
      local value=status:match('^'..key..'=(%S+)') or status:match(' '..key..'=(%S+)')
      if value then parts[#parts+1]=key..'='..value end
    end
    -- the radar's bars against the drawn radar camera (lockstep_render_radar_bars.h), when the gate has them
    local bars=tostring(tools.gate.render_radar_bars_status and tools.gate.render_radar_bars_status() or '')
    for _,key in ipairs({'matched','replaced','view_mrad','turned','still','rot_mrad','dt_m','last'}) do
      local value=bars:match(' '..key..'=(%S+)')
      if value then parts[#parts+1]='bars_'..key..'='..value end
    end
    return table.concat(parts,' ') end
  -- {tick,'aim_status'} (read only): this client's PILOT_AIM_STATUS row now (gate.pilot_aim_status): its aim samples, the
  -- manual (cursor) ones among them and, with native_gate_pilot_aim_source, its fire source (scenario aim).
  elseif op=='aim_status' then call=function() return tools.gate.pilot_aim_status and tools.gate.pilot_aim_status() or 'no pilot_aim_status' end
  -- {tick,'aim_option',ASSIST,FORCE}: this player's own options set as X4's options menu sets them (SetAimAssistOption
  -- ASSIST: 0 off, 1 on; SetForceShootingAtCursorOption FORCE 0/1); the answer: both read back, then pilot_stock's own=
  -- (on/mode/other/force) and settings= (the per-step check) of this PC (scenario aim --own).
  elseif op=='aim_option' then call=function()
    local env,C=tools.env,ffi.C
    pcall(ffi.cdef,'bool GetForceShootingAtCursorOption(void);void SetForceShootingAtCursorOption(bool);')
    env.SetAimAssistOption(e[3] or 0)
    C.SetForceShootingAtCursorOption((e[4] or 0)~=0)
    local row=tostring(tools.gate.pilot_inputs_status and tools.gate.pilot_inputs_status() or '')
    return 'assist='..tostring(env.GetAimAssistOption())..' force='..tostring(C.GetForceShootingAtCursorOption())..
     (row:match(' own=%S+') or ' own=-')..(row:match(' settings=%S+') or ' settings=-') end
  elseif op=='input' then call=function() return tools.gate.pilot_stock_inject(e[3],e[4],e[5]) end
  -- {tick,'cursor',AXIS,VALUE}: tests without a person: this client's mouse steering output AXIS (0..2) held at VALUE, as a
  -- mouse held off the screen's centre in steering mode gives it, until all three are 0 (gate.pilot_stock_cursor).
  elseif op=='cursor' then call=function() return tools.gate.pilot_stock_cursor and tools.gate.pilot_stock_cursor(e[3],e[4]) end
  -- {tick,'input_local',KIND,ID,VALUE}: the same as this client's own key or mouse (pstk_local_press: X4's handler on
  -- this client, then the record as a person's input is captured), for presentation ids such as the camera's look.
  elseif op=='input_local' then call=function() return tools.gate.pilot_stock_local(e[3],e[4],e[5]) end
  -- This client's guns without a person: {tick,'aim_fire',1} aims with the aim assist at its player's target and holds
  -- the primary trigger, {tick,'aim_fire',0} lets go (gate.pilot_aim_script). A trigger injected as an input state
  -- (state 24) is a key press: it counts only in the window that has the focus (two windows on one PC), so a plan
  -- cannot rely on it. {tick,'aim_fire',1,X,Y,Z}: a manual aim at that point of the ship's frame instead (metres right, up,
  -- ahead), as a person's crosshair on it: a window without the focus captures no aim (players/input/pilot_aim.h), and a gun at
  -- rest shoots along its mount, past a small thing close by (a suit's repair laser at a claim signal 4 m ahead, live c2c).
  elseif op=='aim_fire' then call=function()
    local on=e[3]==1 or e[3]==true
    if on and e[6] then return tools.gate.pilot_aim_script(1,e[4],e[5],e[6],1) end
    return tools.gate.pilot_aim_script(on and 2 or 0,0,0,1000,on and 1 or 0) end
  -- The flight families: autopilot by Lua (no guidance needed) and by the FFI toggle, dock, undock, weapon groups.
  elseif op=='ap_to' then call=function() return tools.env.StartAutoPilot(tools.slot_lua(e[3])) end
  -- The autopilot to any saved object, as the map's "Autopilot" on a station (e.g. to get within docking range first).
  elseif op=='ap_obj' then call=function() return tools.env.StartAutoPilot(tools.saved_lua(e[3])) end
  elseif op=='ap_stop' then call=function() return tools.env.StopAutoPilot() end
  -- {tick,'ap_named',NAME[,OWNER]}: the autopilot to the ship of that name and owner (terran), as the map's "Autopilot"
  -- on it (scoped, K.SCOPED: this client's own player). {tick,'destroy_named',NAME[,OWNER]}: test only (MD Destroy, a UI
  -- event of this client's): that ship leaves the world (an autopilot's target gone: its "Target is invalid").
  -- Read only: {tick,'named_look',NAME[,OWNER]}: 'found' once that ship exists, else 'no_ship' (a scenario waiting for a
  -- ship another player's input makes: its runtime ID is shared some ticks after it appears, apxtalk run 20261203-184440).
  elseif op=='ap_named' or op=='destroy_named' or op=='named_look' or op=='contain_named' then call=function()
    for _,object in ipairs(tools.env.GetContainedObjectsByOwner(e[4] or 'terran') or {}) do
     if tools.env.GetComponentData(object,'name')==e[3] then
      if op=='named_look' then return 'found' end
      if op=='destroy_named' or op=='contain_named' then tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Destroy',{ship=object});return 'lua' end
      local started=tools.env.StartAutoPilot(object)   -- X4's Lua answers nothing
      return 'started '..tostring(started)
     end
    end
    return 'no_ship' end
  -- The HUD's and the map's toggle (menu_docked.lua buttonAutoPilot, menu_map.lua Shift+A), scoped (K.SCOPED).
  elseif op=='ap_toggle' then call=function() return tools.C.ToggleAutoPilot(false) end
  -- Plot course (the map's menu.plotCourse: SetGuidance with no offset) to a saved object for this client's own
  -- player, {tick,'guidance_set',SAVED} (Remove course: guidance_end below). A guidance is its client's
  -- own: the calls stay local (players 2..N: native_gate_player_guidance.xml). Read only, {tick,'guidance_look'
  -- [,SAVED]}: the target of this client's guidance (none), the distance to SAVED, whether its autopilot flies.
  elseif op=='guidance_set' then call=function()
    pcall(ffi.cdef,'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;')
    pcall(ffi.cdef,'void SetGuidance(UniverseID componentid, UIPosRot offset);')
    tools.C.SetGuidance(tools.saved_id(e[3]),ffi.new('UIPosRot',0));return 'set' end
  -- {tick,'guidance_pos',WHERE,X,Y,Z}: Plot course to a place in space, as a right-click on empty space of the map or
  -- the HUD does (the interact menu's "Plot course" there: InteractMenu.plotCourse(sector, offset), which asks
  -- GetZoneAt(sector, offset) for the zone at that place and sets the guidance on that zone; the stock function itself
  -- when the menu is loaded, else its two calls). WHERE: 'own' (X/Y/Z metres from this player's ship in its sector's
  -- frame), a saved object (from it, in its sector's frame), 'sector:SAVED' (from that sector's centre) or 'beyond:GATE'
  -- (from the gate a saved gate leads to, in that other sector's frame). A list of saved stations (modes) plots to
  -- the first distant one in the ship's sector, falling back to 'own'. The place is kept for course_look.
  elseif op=='guidance_pos' then call=function()
    for _,line in ipairs({'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;',
      'void SetGuidance(UniverseID componentid, UIPosRot offset);','UniverseID GetZoneAt(UniverseID sectorid, UIPosRot* uioffset);',
      'UIPosRot GetObjectPositionInSector(UniverseID objectid);','UniverseID GetPlayerOccupiedShipID(void);',
      'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);'}) do pcall(ffi.cdef,line) end
    local where,sector,base=e[3],nil,{x=0,y=0,z=0}
    local x,y,z=tonumber(e[4]) or 0,tonumber(e[5]) or 0,tonumber(e[6]) or 0
    if type(where)=='table' then
      -- Same zero offset as guidance_set. No distance means another sector, which may have no known path.
      local stations=where
      where='own'
      for _,saved in ipairs(stations) do
        local ok,d=pcall(tools.dock_state,saved)
        if ok and d and d.distance and d.distance>=20000 then where,x,y,z='at:'..saved,0,0,0;break end
      end
    end
    if type(where)=='string' and where:match('^at:') then
      -- 'at:SAVED': the course to a point X/Y/Z metres off that object in its own frame, SetGuidance(object, offset) as
      -- a mission's or the map's course near an object (no GetZoneAt); the kept place ignores the object's rotation
      local object=tools.saved_id(where:sub(4))
      sector=tools.C.GetContextByClass(object,'sector',false)
      local p=tools.C.GetObjectPositionInSector(object)
      K.course_place={sector=tostring(sector):gsub('ULL$',''),object=tostring(object):gsub('ULL$',''),x=p.x+x,y=p.y+y,z=p.z+z}
      tools.C.SetGuidance(object,ffi.new('UIPosRot',{x,y,z,0,0,0}))
      return string.format('via=near sector=%s off=%s',K.course_place.sector,where:sub(4))
    end
    if type(where)=='string' and where:match('^sector:') then sector=tools.saved_id(where:sub(8))
    else
      local from
      if where=='own' then from=tools.C.GetPlayerOccupiedShipID()
      elseif type(where)=='string' and where:match('^beyond:') then
        local destination=tools.env.GetComponentData(tools.saved_lua(where:sub(8)),'destination')
        if not destination then return 'no_destination' end
        from=tools.env.ConvertIDTo64Bit(destination)
      else from=tools.saved_id(where) end
      sector=tools.C.GetContextByClass(from,'sector',false)
      local p=tools.C.GetObjectPositionInSector(from);base={x=p.x,y=p.y,z=p.z}
    end
    if not sector or tostring(sector)=='0' or tostring(sector)=='0ULL' then return 'no_sector' end
    local at={x=base.x+x,y=base.y+y,z=base.z+z}
    K.course_place={sector=tostring(sector):gsub('ULL$',''),x=at.x,y=at.y,z=at.z}
    local offset=ffi.new('UIPosRot',{at.x,at.y,at.z,0,0,0})
    local menu=tools.menu('InteractMenu')
    local via='calls'
    if menu and type(menu.plotCourse)=='function' then menu.plotCourse(sector,offset);via='menu'
    else tools.C.SetGuidance(tools.C.GetZoneAt(sector,offset),offset) end
    return string.format('via=%s sector=%s at=%.0f/%.0f/%.0f',via,K.course_place.sector,at.x,at.y,at.z) end
  -- Read only, {tick,'course_look'}: this client's course as its HUD has it: the guidance's target (its ID, class and
  -- macro: a temporary zone's is 'tempzone'), whether the autopilot flies, and the ship's distance to the place the last
  -- guidance_pos plotted (in that sector's frame; 'other' while the ship is in another sector). With 'plotted', wait
  -- for that object or a position course instead of treating a previous mission's target as the new station.
  elseif op=='course_look' then call=function()
    for _,line in ipairs({'bool IsAutoPilotActive(void);','UIPosRot GetObjectPositionInSector(UniverseID objectid);',
      'UniverseID GetPlayerOccupiedShipID(void);','UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);'}) do pcall(ffi.cdef,line) end
    local env=tools.env
    local active=K.course_stock or env.GetActiveGuidanceMissionComponent
    local target=active and active()
    local place=K.course_place
    local text='guidance=none'
    if target and tostring(target)~='0' then
      local id=tostring(ConvertStringTo64Bit(tostring(target)))
      local macro=env.GetComponentData(target,'macro')
      local class=env.IsComponentClass(target,'zone') and 'zone' or env.IsComponentClass(target,'sector') and 'sector' or 'object'
      text=string.format('guidance=%s class=%s macro=%s',id,class,tostring(macro))
      if e[3]=='plotted' and place and (place.object and place.object~=id:gsub('ULL$','') or not place.object and class=='object') then
        text='guidance=other active='..id..' expected='..(place.object or 'position')
      end
    end
    local ship=tools.C.GetPlayerOccupiedShipID()
    if place and tostring(ship)~='0' and tostring(ship)~='0ULL' then
      local sector=tostring(tools.C.GetContextByClass(ship,'sector',false)):gsub('ULL$','')
      if sector~=place.sector then text=text..' distance=other'
      else
        local p=tools.C.GetObjectPositionInSector(ship)
        text=text..' distance='..math.floor(math.sqrt((p.x-place.x)^2+(p.y-place.y)^2+(p.z-place.z)^2))
      end
    end
    return text..' autopilot='..tostring(tools.C.IsAutoPilotActive()) end
  -- Test only (MD NearAsteroid, canonical): {tick,'asteroid_find',SLOT[,METRES]}: the asteroid nearest that slot's ship
  -- within METRES (20000) in its sector, kept on every client for guidance_asteroid (row UI_REPLAY_NEAR_ASTEROID).
  -- {tick,'guidance_asteroid'} (scoped): Plot course to the asteroid found for this client's own slot (SetGuidance, no
  -- offset, as guidance_set); 'none' until one was found.
  elseif op=='asteroid_find' then call=function()
    K.asteroids=K.asteroids or {}
    if not K.asteroid_events then
      K.asteroid_events=true
      for k=1,8 do RegisterEvent('X4LAN_UiReplay.Asteroid'..k,function(_,object) K.asteroids[k]=ConvertIDTo64Bit(object) end) end
    end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','NearAsteroid',{ship=tools.slot_lua(e[3]),slot=e[3],m=tonumber(e[4]) or 20000});return 'lua' end
  elseif op=='guidance_asteroid' then call=function()
    pcall(ffi.cdef,'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;')
    pcall(ffi.cdef,'void SetGuidance(UniverseID componentid, UIPosRot offset);')
    local asteroid=K.asteroids and K.asteroids[tonumber(tools.own_slot)]
    if not asteroid then return 'none' end
    tools.C.SetGuidance(asteroid,ffi.new('UIPosRot',0));return 'set id='..tostring(asteroid):gsub('ULL$','') end
  elseif op=='guidance_look' then call=function()
    pcall(ffi.cdef,'bool IsAutoPilotActive(void);')
    local target=tools.env.GetActiveGuidanceMissionComponent and tools.env.GetActiveGuidanceMissionComponent()
    local text='guidance='..(target and tostring(target)~='0' and (tostring(tools.env.GetComponentData(target,'idcode') or '?')..'/'..
      tostring(ConvertStringTo64Bit(tostring(target)))) or 'none')
    if e[3] then local d=tools.dock_state(e[3]);text=text..' distance='..tostring(d.distance and math.floor(d.distance)) end
    return text..' autopilot='..tostring(tools.C.IsAutoPilotActive()) end
  elseif op=='quickdock' then call=function() return tools.C.QuickDock() end
  elseif op=='dock_at' then call=function() return tools.C.RequestDockAt(tools.saved_id(e[3]),false) end
  -- The spacesuit, out and home, through the calls the stock menus make (each is captured as a person's click is:
  -- presentation/ui/menus/ui_compslot.h 'terminal', presentation/ui/replay/ui_replay.h's dock family), for this client's own player, slot 1 too:
  --  {tick,'suit_out'}: the transporter menu's "Use Spacesuit" while the player walks in its ship
  --    (TransportPlayerToTarget with a zone, the menu's spacesuit target); the ship is noted as the way home.
  --  {tick,'dock_home'}: the ship menu's "Request Docking" on the ship left (menu.buttonDockRequest's RequestDockAt).
  --  {tick,'target_home'}: that ship as the soft target, where a click runs; {tick,'input','action',0xaf,0} is the
  --    dock key then.
  --  {tick,'suit_home'[,limit]}: dock_home, then the suit flies to the ship by its flight keys until X4 has taken the
  --    player in, at most `limit` ticks (900): K.suit_fly.
  elseif op=='suit_out' then call=function()
    local target,zone=tools.suit_target();tools.C.TransportPlayerToTarget(target);return 'zone='..tostring(zone) end
  elseif op=='dock_home' then call=function() local home=tools.home_id();return tostring(home)..'='..tostring(tools.C.RequestDockAt(home,false)) end
  elseif op=='target_home' then call=function() return tools.C.SetSofttarget(tools.home_id(),'') end
  -- {tick,'suit_to',NAME,OWNER[,limit]}: as suit_home, to the ship of that name and owner (a claimed ship: 'player'), or
  -- of that saved ID (16 hex digits; OWNER then unused),
  -- looked up at the op's tick. Live (24 Nov, c1 and c2: player 1 as much as player 2) the flight keys took a suit 47 m
  -- in front of a corvette AWAY from it at 1.7 m/s: the request is what counts here, suit_dock stands in for the flight.
  elseif op=='suit_to' then
    local fly=K.suit_fly(tools,e[5] or 900,function()
     if type(e[3])=='string' and e[3]:match('^%x+$') and #e[3]==16 then return tonumber(tools.gate.ui_replay_saved(e[3])) end   -- a saved ID
     for _,object in ipairs(tools.env.GetContainedObjectsByOwner(e[4] or 'player') or {}) do
      if tools.env.GetComponentData(object,'name')==e[3] then return tools.env.ConvertIDTo64Bit(object) end
     end
    end)
    call=fly.start
    for i=1,e[5] or 900 do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op='suit_fly',call=function() return fly.step(i) end,quiet=true}
    end
  elseif op=='suit_home' then
    local fly=K.suit_fly(tools,e[3] or 900)
    call=fly.start
    for i=1,e[3] or 900 do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op='suit_fly',call=function() return fly.step(i) end,quiet=true}
    end
  -- Docking at a station (K.dock_fly): {tick,'dock_station',SAVED[,limit]} for this client's own ship; its steps run in
  -- the presentation scope, where a person's request runs (the check's answer is about this client's own ship there).
  -- {tick,'dock_kit',SLOT}: test fixture, canonical: X4's docking computer on that slot's ship (MD DockKit).
  -- A fifth entry is a plan of its own whose ticks count from the docking ({ticks after it, op, ...}; within `limit`):
  -- what the player does once the ship is docked, whenever that is. A sixth: a slot whose (docked) ship the approach
  -- flies to when the autopilot to the station ends out of the request's range. A seventh: K.dock_fly's detour, an
  -- eighth its hop (both default on; false or 0: none).
  elseif op=='dock_station' then
    local fly=K.dock_fly(tools,e[3],e[4] or 3000,e[6],e[7]==nil and true or e[7],e[8]==nil and true or e[8])
    local after=e[5] and K.script(e[5],0,tools) or {}
    call=fly.start
    for i=1,e[4] or 3000 do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op='dock_station',quiet=true,scoped=true,call=function()
      local result=fly.step(i)
      local due=fly.docked_at and after[i-fly.docked_at]
      if not due then return result end
      local parts={result}
      for _,x in ipairs(due) do
       local ok,value=pcall(x.call)
       if not (x.quiet and ok and value==nil) then
        parts[#parts+1]='docked+'..(i-fly.docked_at)..' '..tostring(x.op)..' ok='..tostring(ok)..' '..tostring(value)
       end
      end
      return table.concat(parts,' | ')
     end}
    end
  -- Docking by X4's own AI (K.ai_dock_fly, a test and debug tool): {tick,'ai_dock_station',SAVED[,limit]} for this
  -- client's own ship, as dock_station (a chain step 'until' '^docked'); the ship computer flies the fleet ships' dock
  -- order. {tick,'ai_dock',SAVED}: the AI dock alone, once (the ship must be within the request's range; the
  -- autopilot stopped first: ap_stop).
  elseif op=='ai_dock_station' then
    local fly=K.ai_dock_fly(tools,e[3],e[4] or 3000)
    call=fly.start
    for i=1,e[4] or 3000 do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op='ai_dock_station',quiet=true,scoped=true,call=function() return fly.step(i) end}
    end
  elseif op=='ai_dock' then call=function() K.ai_dock_signal(tools,e[3]);return 'signalled' end
  elseif op=='dock_kit' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','DockKit',{ship=tools.slot_lua(e[3])});return 'lua' end
  -- {tick,'ship_hold',SLOT}: test fixture, canonical (every client's plan, same ticks): that slot's docked ship keeps
  -- no NPC pilot and no orders (MD ShipHold), so it stays docked while its player walks
  elseif op=='ship_hold' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','ShipHold',{ship=tools.slot_lua(e[3])});return 'lua' end
  -- {tick,'every',STRIDE,LAST,{{OP,...},...}}: each of those ops at tick, tick+STRIDE, ... up to LAST (a plan's
  -- regular readings in one entry); the ops are any of this list's, each logged under its own name.
  elseif op=='every' then
    local expanded={}
    for t=e[1],e[4],math.max(1,e[3]) do
     for _,inner in ipairs(e[5] or {}) do
      local entry={t}
      for i=1,#inner do entry[#entry+1]=inner[i] end
      expanded[#expanded+1]=entry
     end
    end
    for tick,entries in pairs(K.script(expanded,start,tools)) do
     by[tick]=by[tick] or {}
     for _,entry in ipairs(entries) do by[tick][#by[tick]+1]=entry end
    end
    call=function() return 'readings='..#expanded end
  -- {tick,'bot',TICKS[,EVERY]}: K.mission_bot plays this client's player's newest mission for TICKS ticks.
  elseif op=='bot' then
    local bot=K.mission_bot(tools,e[4])
    call=function() return 'bot ticks='..tostring(e[3]) end
    for i=1,e[3] do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op='bot',quiet=true,scoped=true,call=function() return bot.step(i) end}
    end
    by[at+e[3]+1]=by[at+e[3]+1] or {};by[at+e[3]+1][#by[at+e[3]+1]+1]={op='bot',scoped=true,call=function() bot.stop();return 'MT_BOT stop' end}
  -- {tick,'chain',LIMIT,{STEP,...}}: K.chain, one step action a tick for at most LIMIT ticks.
  elseif op=='chain' then
    local chain=K.chain(tools,e[4],e[3])
    call=function() return 'steps='..#(e[4] or {}) end
    for i=1,e[3] do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op='chain',quiet=true,scoped=true,call=function(S) return chain.step(i,S) end}
    end
  -- Test fixture, canonical ({tick,'wallet',CREDITS} in every client's plan at the same tick): that much money for the
  -- player's account, paid by MD on every client (cue Wallet), so a scripted run can buy.
  elseif op=='wallet' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Wallet',{credits=e[3]});return 'lua' end
  -- Test fixtures of the station tests, canonical (in every client's plan at the same tick), by MD on every client:
  --  {tick,'station_kit',SLOT[,BUILDER]}: the blueprints of a few station modules for the player faction
  --    and, with BUILDER true, a construction vessel of the player's near that slot's ship (cue StationKit).
  --  {tick,'station_wares',AMOUNT}: that much building material in every player station's build storage (StationWares).
  --  {tick,'station_look'}: read only: the player faction's stations as the map lists them (tools.station_look).
  --  In factions mode the fixtures are the faction's whose slot is named; station_wares and builder_warp go to every
  --  player faction (one event per faction, K.faction_ships). A slot's own faction's blueprints:
  --  {tick,'station_blueprints',SLOT}, canonical (every client's plan): the same wares by X4's LearnBlueprint inside
  --  that slot's scope (S.slot_library), where the library is that faction's.
  -- Station building and its build storage through the stock menus (K.SB_OPS below; scenario stationbuild).
  elseif K.SB_OPS[op] then call=K.sb_call(e,tools)
  elseif op=='station_kit' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','StationKit',{ship=tools.slot_lua(e[3]),builder=e[4] and 1 or 0});return 'lua' end
  elseif op=='station_blueprints' then call=function(S)
    return S.slot_library(at,e[3],'station_blueprints',{blueprints=K.STATION_BLUEPRINTS}) end
  elseif op=='station_wares' then call=function()
    for _,ship in ipairs(K.faction_ships(tools)) do tools.env.AddUITriggeredEvent('X4LAN_UiReplay','StationWares',{amount=e[3],ship=ship}) end
    return 'lua' end
  --  {tick,'builder_warp'}: every construction vessel of the player's that is on its way to a player station is put
  --    3 km from it (cue BuilderWarp).
  elseif op=='builder_warp' then call=function()
    for _,ship in ipairs(K.faction_ships(tools)) do tools.env.AddUITriggeredEvent('X4LAN_UiReplay','BuilderWarp',{ship=ship}) end
    return 'lua' end
  elseif op=='station_look' then call=function() return tools.station_look() end
  -- {tick,'budget_look'}: read only, the same text on every client (bug-budget): for each slot's company (once per
  -- company: coop one), 'p<k>=CREDITS' its account as the simulation holds it, then each of its stations by ID code
  -- 'CODE/acc=N/bud=N': the station's account (its budget) and its build storage's (the construction budget).
  elseif op=='budget_look' then call=function()
    local env=tools.env
    local seen,parts={},{}
    for k=1,tools.slots or 1 do
     local ok,ship=pcall(tools.slot_lua,k)
     local owner=ok and ship and env.GetComponentData(ship,'owner') or nil
     if owner and not seen[owner] then
      seen[owner]=true
      local g=tools.gate or gate
      local cents=g and g.ui_trade_money and g.ui_trade_money(k)
      local rows={}
      for _,station in ipairs(env.GetContainedStationsByOwner(owner,nil,true) or {}) do
       local code,money,storage=env.GetComponentData(station,'idcode','money','buildstorage')
       local bud=storage and env.GetComponentData(storage,'money')
       rows[#rows+1]=string.format('%s/acc=%.0f/bud=%.0f',tostring(code),tonumber(money) or -1,tonumber(bud) or -1)
      end
      table.sort(rows)
      parts[#parts+1]=string.format('p%d=%.0f',k,cents and cents/100 or -1)..(#rows>0 and ' '..table.concat(rows,' ') or '')
     end
    end
    return table.concat(parts,' ') end
  --  {tick,'station_ready',SLOT[,EAST]}: a standing, producing station of the player faction with a manager and an
  --    account below that slot's ship (EAST metres aside), an Argon construction vessel to hire and a freighter of
  --    the player's near it (cue StationReady). {tick,'station_ready',SLOT,EAST,'hq'}: that station is the owner's
  --    headquarters instead, without money; ...,'sub'}: its freighter trades for it (the station's subordinate).
  --  {tick,'station_owner',SAVED_STATION,SLOT}: test only: that station belongs to SLOT's ship's owner from now on (the player
  --    faction in coop, the slot's company in factions mode; cue StationOwner), relayed as the UI event it is.
  elseif op=='station_owner' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','StationOwner',{station=tools.saved_lua(e[3]),ship=tools.slot_lua(e[4])});return 'lua' end
  elseif op=='station_ready' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','StationReady',{ship=tools.slot_lua(e[3]),east=e[4] or 0,hq=(e[5]=='hq') and 1 or 0,sub=(e[5]=='sub') and 1 or 0});return 'lua' end
  -- Player Information's Account Management (menu_playerinfo mode 'accounts'; 4 Dec, action test empire), in the open
  -- PlayerInfoMenu of this client, on the player station nearest this client's player's ship (K.own_station: one in its
  -- own sector first), as a person's slider and buttons:
  --  {tick,'account_move',AMOUNT}: that station row's slider at AMOUNT credits (to the player; negative: into the
  --    station), then Confirm (menu.buttonAccountConfirm: SetMaxBudget, SetMinBudget, TransferMoneyToPlayer or
  --    TransferPlayerMoneyTo, the trade family's calls). Answers 'confirmed station=CODE amount=N'.
  --  {tick,'account_estimate'}: that row's "Accept Estimate" (menu.buttonAccountToEstimate), then Confirm.
  --  {tick,'own_station'}: read only: that station, whether it is in the ship's sector, its account as the accounts page
  --    reads it, its subordinates, the menu's estimate, and the account of the player.
  --  {tick,'stations_money'}: read only, the same on every client: every player station's code, account, subordinates.
  --  {tick,'stations_cargo'}: read only, the same on every client: every player station's code and storage (ware=amount),
  --    as the simulation last brought it (a Lua query does not bring it up to date: native_gate_ui_lazy).
  elseif op=='account_move' or op=='account_estimate' then call=function()
    local menu=tools.menu('PlayerInfoMenu')
    if not menu or not menu.shown then return 'no_menu' end
    if menu.mode~='accounts' then return 'mode='..tostring(menu.mode) end
    local station=K.own_station(tools)
    if not station then return 'no_station' end
    local listed
    for _,s in ipairs(type(menu.accountData)=='table' and menu.accountData.stations or {}) do
     if tools.env.IsSameComponent(s,station) then listed=s end
    end
    if not listed then return 'not_listed' end
    if op=='account_move' then
     local _,index=menu.findAccountTransaction(listed)
     if index then menu.accountData.transactions[index].amount=e[3] else table.insert(menu.accountData.transactions,{station=listed,amount=e[3]}) end
    else
     menu.buttonAccountToEstimate(listed)
    end
    local amount=menu.findAccountTransaction(listed)
    menu.buttonAccountConfirm()
    return 'confirmed station='..tostring(tools.env.GetComponentData(listed,'idcode'))..' amount='..string.format('%.0f',tonumber(amount) or 0) end
  -- A station's budget by X4's own menus on this client's screen, on the station of this client's own company nearest
  -- its player's ship (K.own_station), as a person's slider and buttons (bug-budget, 19 Dec: the owner's 0.27.2.1 game as
  -- player 2 in own companies: no money into or out of a station's budget or its construction budget). WHERE:
  --   'station'  its Logical Station Overview (StationOverviewMenu): the account row (the station's budget);
  --   'build'    its station configuration (StationConfigurationMenu): "Available funds" (the build storage's account);
  --   'map'      the map's Information of it (MapMenu infomode 'info'): Account Management's "Station Account" row;
  --   'mapbuild' the same page's "Funds for Station Construction" row (the build storage's account).
  --  {tick,'budget_open',WHERE}: that menu on screen for the station.
  --  {tick,'budget_move',WHERE,DELTA}: that row's slider at the account's balance + DELTA (the slider's own handler:
  --    slidercellAccount / slidercellMoney / the map row's infoSubmenuUpdateTransferAmount), then its Confirm
  --    (buttonAccountConfirm / buttonConfirmMoney / infoSubmenuUpdateManagerAccount: X4's SetMaxBudget, SetMinBudget,
  --    TransferPlayerMoneyTo or TransferMoneyToPlayer). A row X4 draws inactive or not at all (the account not the
  --    player's to this client) is not pressed: 'inactive' / 'no_row'.
  --  {tick,'budget_estimate',WHERE}: that row's Accept Estimate (buttonAccountToEstimate / buttonSetMoneyToEstimate /
  --    infoSubmenuSetManagerAccountToEstimate).
  --  Each answers the account before, the player's money as the menu reads it and whether X4 calls the account the player's.
  elseif op=='budget_open' or op=='budget_move' or op=='budget_estimate' then call=function()
    local env=tools.env
    local okship,ship=pcall(tools.slot_lua,tools.own_slot)
    local owner=okship and ship and env.GetComponentData(ship,'owner') or nil
    local station=e[5] and env.ConvertStringToLuaID(K.sb_digits(tools.ship_id(e[5]))) or K.own_station(tools,owner)   -- e[5]: this one (a saved ID)
    if not station then return 'no_station owner='..tostring(owner) end
    local where=tostring(e[3])
    local build,map=(where=='build' or where=='mapbuild'),where:sub(1,3)=='map'
    local name=map and 'MapMenu' or (build and 'StationConfigurationMenu' or 'StationOverviewMenu')
    local code=tostring(env.GetComponentData(station,'idcode'))
    if op=='budget_open' then
     env.OpenMenu(name,map and {0,0,true,nil,nil,'infomode',{'info',station}} or {0,0,station},nil)
     return 'opened '..where..' station='..code
    end
    local menu=tools.menu(name)
    if not menu or not menu.shown then return 'no_menu' end
    local storage=env.GetComponentData(station,'buildstorage')
    local account=build and storage and storage~=0 and env.ConvertStringTo64Bit(tostring(storage)) or (not build and env.ConvertIDTo64Bit(station))
    if not account then return 'no_buildstorage' end
    local before=tonumber(env.GetComponentData(account,'money')) or 0
    local owned=env.GetComponentData(account,'isplayerowned') and true or false
    local text=string.format(' station=%s before=%.0f player=%.0f owned=%s',code,before,tonumber(env.GetPlayerMoney()) or -1,tostring(owned))
    local row
    if map then   -- the row the map drew for that account (none when X4 shows the station as not the player's)
     local d=type(menu.infoTablePersistentData)=='table' and menu.infoTablePersistentData.left
     d=type(d)=='table' and type(d.cashtransferdetails)=='table' and d.cashtransferdetails.transfers or {}
     for i,entry in ipairs(d) do if tostring(entry.object)==tostring(account) then row=i end end
     if not row then return 'no_row rows='..#d..text end
    end
    if not owned then return 'inactive'..text end
    local value=math.max(0,before+(tonumber(e[4]) or 0))
    -- the overview's Confirm and Accept Estimate redraw its expanded account node after X4's calls (menu.expandedNode):
    -- a node this op did not expand only fails that redraw, so the error is told, not raised
    local ok,err=pcall(function()
     if op=='budget_estimate' then
      if map then menu.infoSubmenuSetManagerAccountToEstimate(row,'left') elseif build then menu.buttonSetMoneyToEstimate() else menu.buttonAccountToEstimate() end
     elseif map then menu.infoSubmenuUpdateTransferAmount('left',value,row,before);menu.infoSubmenuUpdateManagerAccount(row,'left')
     elseif build then menu.slidercellMoney(nil,value);menu.buttonConfirmMoney()
     else menu.slidercellAccount(nil,value);menu.buttonAccountConfirm() end
    end)
    return (op=='budget_estimate' and 'estimate' or string.format('confirmed value=%.0f',value))..text..(ok and '' or ' redraw='..tostring(err):sub(1,60)) end
  -- The research menu (ResearchMenu, the HQ's research: X4's own menu on this client's screen, menu_open first):
  --  {tick,'research_look'}: read only: 'modules=N free=BOOL running=WARE:STATE,... done=N/M first=WARE' (the HQs' research
  --    modules, whether one is free, what each researches, the techs researched of the menu's tree, the first the menu
  --    would start now: not researched, not running, its column's precursors done, a free module);
  --  {tick,'research_start'[,'shortest']}: that first tech's Start button (menu.buttonStartResearch: X4's StartResearch on
  --    the free module); 'started=WARE module=ID time=S resources=N', 'none' when the menu offers nothing. 'shortest': of
  --    the techs the menu offers now, one without resources first, then the shortest research time (a run that waits
  --    for its end). The look also says listed=WARE,... (the research the menu shows running: its own list, which the
  --    owner's "research complete" flash of 10 Dec emptied for 2 s after a Start).
  --  {tick,'research_wares'}: the HQ gets what it lacks of the resources of the research this client started last
  --    (cue X4LAN_BotResearch.BotResearchWares, a person's UI event: every client at one tick); 'none' without one.
  elseif op=='research_look' or op=='research_start' or op=='research_wares' then call=function()
    local menu=tools.menu('ResearchMenu')
    if not menu or not menu.shown then return 'no_menu' end
    local env=tools.env
    if op=='research_wares' then
     if not K.research_last or not menu.hq or menu.hq==0 then return 'none' end
     local hq=env.ConvertStringToLuaID((tostring(menu.hq):gsub('U?LL$','')))
     env.AddUITriggeredEvent('X4LAN_UiReplay','BotResearchWares',{hq=hq,research=K.research_last})
     return 'wares='..K.research_last
    end
    local running={}
    for _,module in ipairs(menu.researchmodules or {}) do
     local data=env.GetProductionModuleData(env.ConvertStringTo64Bit(tostring(module)))
     running[#running+1]=tostring(data and data.blueprintware or '-')..':'..tostring(data and data.state or '-')
    end
    local function cost(entry)
     local resources,time=env.GetWareData(entry.tech,'resources','researchtime')
     return type(resources)=='table' and #resources or 0,tonumber(time) or 0
    end
    local shortest=op=='research_start' and e[3]=='shortest'
    local want=op=='research_start' and type(e[3])=='string' and e[3]:match('^tech=(.+)$')   -- one named research (guide-2)
    local first,done,total
    done,total=0,0
    for mainIdx,main in ipairs(menu.techtree or {}) do
     for col,column in ipairs(main) do
      for _,entry in ipairs(column) do
       total=total+1
       if entry.completed then done=done+1
       elseif not (menu.currentResearch or {})[entry.tech] and menu.isResearchAvailable(entry.tech,mainIdx,col) then
        if want then if entry.tech==want then first=entry end
        elseif not first then first=entry
        elseif shortest then
         local r1,t1=cost(entry)
         local r0,t0=cost(first)
         if (r1>0 and 1 or 0)<(r0>0 and 1 or 0) or ((r1>0)==(r0>0) and (t1<t0 or (t1==t0 and entry.tech<first.tech))) then first=entry end
        end
       end
      end
     end
    end
    if op=='research_start' then
     if not first then return want and ('none tech='..want) or 'none' end
     local module=menu.availableresearchmodule
     local update=menu.updateExpandedNode
     if not menu.expandedNode then menu.updateExpandedNode=function() end end   -- the button of a node that is not open
     local ok,err=pcall(menu.buttonStartResearch,first)
     menu.updateExpandedNode=update
     if not ok then return 'error='..tostring(err):sub(1,80) end
     K.research_last=first.tech
     local resources,time=cost(first)
     return 'started='..first.tech..' module='..(tostring(env.ConvertStringTo64Bit(tostring(module))):gsub('ULL$',''))..' time='..time..' resources='..resources
    end
    local listed={}
    for tech in pairs(menu.currentResearch or {}) do listed[#listed+1]=tech end
    table.sort(listed)
    return string.format('modules=%d free=%s running=%s done=%d/%d first=%s listed=%s',#(menu.researchmodules or {}),tostring(menu.availableresearchmodule~=nil),
     #running>0 and table.concat(running,',') or '-',done,total,first and first.tech or '-',#listed>0 and table.concat(listed,',') or '-') end
  --  {tick,'research_count'}: read only, no menu: 'researched=N running=M' (the research wares this client reads as
  --    researched, HasResearched; the player headquarters' research modules that hold a research), alike on every client.
  elseif op=='research_count' then call=function()
    local ffi,C,env=tools.ffi,tools.C,tools.env
    for _,line in ipairs{'uint32_t GetNumWares(const char* tags, bool research, const char* licenceownerid, const char* exclusiontags);',
      'uint32_t GetWares(const char** result, uint32_t resultlen, const char* tags, bool research, const char* licenceownerid, const char* exclusiontags);',
      'bool HasResearched(const char* wareid);','uint32_t GetNumHQs(const char* factionid);',
      'uint32_t GetHQs(UniverseID* result, uint32_t resultlen, const char* factionid);','uint32_t GetNumResearchModules(UniverseID containerid);',
      'uint32_t GetResearchModules(UniverseID* result, uint32_t resultlen, UniverseID containerid);'} do pcall(ffi.cdef,line) end
    local n=tonumber(C.GetNumWares('',true,'','hidden')) or 0
    local wares=ffi.new('const char*[?]',math.max(n,1))
    n=tonumber(C.GetWares(wares,n,'',true,'','hidden')) or 0
    local researched=0
    for i=0,n-1 do if C.HasResearched(wares[i]) then researched=researched+1 end end
    local busy,count=0,tonumber(C.GetNumHQs('player')) or 0
    local hqs=ffi.new('UniverseID[?]',math.max(count,1))
    count=tonumber(C.GetHQs(hqs,count,'player')) or 0
    for h=0,count-1 do
     local m=tonumber(C.GetNumResearchModules(hqs[h])) or 0
     local modules=ffi.new('UniverseID[?]',math.max(m,1))
     m=tonumber(C.GetResearchModules(modules,m,hqs[h])) or 0
     for i=0,m-1 do
      local data=env.GetProductionModuleData(env.ConvertStringTo64Bit((tostring(modules[i]):gsub('U?LL$',''))))
      if type(data)=='table' and data.state and data.state~='empty' then busy=busy+1 end
     end
    end
    return 'researched='..researched..' running='..busy..' hqs='..count end
  -- Read only: {tick,'magnet_look'}: every player's container magnet as the gate reads it (gate.pilot_magnet:
  -- 'K=F.S,...', F X4's flag of slot K's player, S its loop sound playing); 'no_method' on a gate without it.
  elseif op=='magnet_look' then call=function()
    if not tools.gate.pilot_magnet then return 'no_method' end
    return tostring(tools.gate.pilot_magnet() or 'unread') end
  -- A selection of ships ordered at once (action test bulkassign; presentation/ui/menus/ui_bulk.h):
  --  {tick,'ships_ready',K,N}: slot K requests N fighters near its ship once. Every client replays the ShipsReady event.
  --  {tick,'bulk_ships',N}: read only: the ShipsReady fighters in this client's player's sector ('ships=N').
  --  {tick,'assign_selection',N,ASSIGNMENT,SKIP}: the map's right click on the own station (K.own_station) with N of those
  --    fighters selected (after the first SKIP, by ID), as the map opens the interact menu (Helper.openInteractMenu with
  --    playerships), then that menu's "Assign as ..." button (menu.buttonAssignCommander(ASSIGNMENT, 1)): X4's own loop
  --    over the selection. The map must be open ('no_map').
  --  {tick,'bulk_subs_all'}: read only: for every slot, the station nearest its ship: 'k:CODE:subs=N:HASH' (the sorted
  --    subordinate IDs), one per slot, the same on every client.
  elseif op=='ships_ready' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','ShipsReady',{ship=tools.slot_lua(e[3]),count=e[4] or 50});return 'lua' end
  elseif op=='bulk_ships' then call=function() return 'ships='..#K.bulk_selection(tools,1e9,0) end
  elseif op=='assign_selection' then call=function()
    local station=K.own_station(tools)
    if not station then return 'no_station' end
    local ships=K.bulk_selection(tools,e[3],e[5] or 0)
    if #ships<e[3] then return 'ships='..#ships end
    local map=tools.menu('MapMenu')
    if not (map and map.shown) then return 'no_map' end
    local list={}
    for i,ship in ipairs(ships) do list[i]=tools.env.ConvertIDTo64Bit(ship) end
    tools.env.Helper.openInteractMenu(map,{component=tools.env.ConvertIDTo64Bit(station),playerships=list,
     otherobjects={},playerdeployables={},componentmissions={}})
    local im=tools.menu('InteractMenu')
    if not (im and type(im.buttonAssignCommander)=='function') then return 'no_interact' end
    im.buttonAssignCommander(e[4] or 'defence',1)
    return 'ships='..#list..' station='..tostring(tools.env.GetComponentData(station,'idcode')) end
  elseif op=='bulk_subs_all' then call=function()
    local rows={}
    for k=1,tools.slots or 2 do
     local ship=tools.slot_lua(k)
     local best,bestd
     for _,station in ipairs(ship and tools.env.GetContainedStationsByOwner('player',nil,true) or {}) do
      local ok,d=pcall(tools.C.GetDistanceBetween,tools.env.ConvertIDTo64Bit(ship),tools.env.ConvertIDTo64Bit(station))
      d=ok and tonumber(d) or 1e30
      if not best or d<bestd then best,bestd=station,d end
     end
     if best then
      local ids={}
      for _,sub in ipairs(tools.env.GetSubordinates(best) or {}) do ids[#ids+1]=(tostring(tools.env.ConvertIDTo64Bit(sub)):gsub('ULL$','')) end
      table.sort(ids)
      local h=0
      for _,id in ipairs(ids) do for i=1,#id do h=(h*31+id:byte(i))%4294967296 end end
      rows[#rows+1]=string.format('%d:%s:subs=%d:%08x',k,tostring(tools.env.GetComponentData(best,'idcode')),#ids,h)
     else rows[#rows+1]=k..':none' end
    end
    return table.concat(rows,' ') end
  elseif op=='own_station' then call=function()
    local station,same=K.own_station(tools)
    if not station then return 'station=none' end
    return 'station='..K.station_money(tools,station)..' id='..(tostring(tools.env.ConvertIDTo64Bit(station)):gsub('ULL$',''))..' same='..tostring(same)..
     ' estimate='..K.station_estimate(tools,station)..string.format(' player=%.0f',tonumber(tools.env.GetPlayerMoney()) or -1) end
  elseif op=='stations_cargo' then call=function()
    local rows={}
    for _,station in ipairs(tools.env.GetContainedStationsByOwner('player',nil,true) or {}) do
      local cargo=tools.env.GetComponentData(station,'cargo')
      local names,parts={},{}
      if type(cargo)=='table' then for ware in pairs(cargo) do names[#names+1]=tostring(ware) end end
      table.sort(names)
      for _,ware in ipairs(names) do parts[#parts+1]=ware..'='..tostring(cargo[ware]) end
      rows[#rows+1]=tostring(tools.env.GetComponentData(station,'idcode'))..'/'..(#parts>0 and table.concat(parts,',') or 'empty')
    end
    table.sort(rows)
    return 'stations='..#rows..(#rows>0 and ' '..table.concat(rows,' ') or '') end
  elseif op=='stations_money' then call=function()
    local rows={}
    for _,station in ipairs(tools.env.GetContainedStationsByOwner('player',nil,true) or {}) do rows[#rows+1]=K.station_money(tools,station) end
    table.sort(rows)
    return 'stations='..#rows..(#rows>0 and ' '..table.concat(rows,' ') or '') end
  -- Read only: what a player's ship carries: {tick,'cargo'[,WARE[,SLOT]]} (this client's own without a slot). The row
  -- begins with that ware's amount ('amount=N ware=WARE', 0 when the ship has none), then every ware, then the account.
  elseif op=='cargo' then call=function()
    local ship=type(e[4])=='string' and tools.saved_lua(e[4]) or tools.slot_lua(e[4] or tools.own_slot)   -- a saved ID: a fleet ship
    local cargo=tools.env.GetComponentData(ship,'cargo')
    if type(cargo)~='table' then cargo={} end
    local names,parts={},{}
    for ware in pairs(cargo) do names[#names+1]=tostring(ware) end
    table.sort(names)
    for _,ware in ipairs(names) do parts[#parts+1]=ware..'='..tostring(cargo[ware]) end
    return (e[3] and 'amount='..tostring(cargo[e[3]] or 0)..' ware='..tostring(e[3])..' ' or '')..'wares='..#names..' '..table.concat(parts,' ')..
     (#parts>0 and ' ' or '')..'money='..tostring(tools.env.GetPlayerMoney()) end
  -- The transporter (menu_transporter.lua's calls) for this client's own player: {tick,'transport_list'} logs the
  -- targets X4 offers from where the player is; {tick,'transport_to',N} is the menu's "Travel to" on target N of that
  -- list (TransportPlayerToTarget); {tick,'transport_named',TEXT}: the first target whose name or class holds TEXT.
  -- Test only: {tick,'avatar_hold',true|false}: this client's player's stand-in figure stops following it / follows
  -- again (MD AvatarHold; the signal travels as any script call of the slot does).
  elseif op=='avatar_hold' then call=function()
    tools.env.SignalObject(tools.galaxy_lua(),'x4lan_avatar_hold',tools.own_slot*10+(e[3] and 1 or 0));return 'lua' end
  elseif op=='transport_list' then call=function() return tools.transport_list() end
  elseif op=='transport_to' then call=function() return tools.transport_to(e[3],nil) end
  -- Test only: {tick,'seat_take'[,CONNECTION[,TYPE]]}: the interact menu's player actions of a seat in the room this
  -- client's player stands in, listed; with TYPE that action performed as the menu does (tools.seat_take).
  elseif op=='seat_take' then call=function() return tools.seat_take(e[3],e[4]) end
  -- Test only, read only: {tick,'foot_at',SAVED}: this client's walking player's place in that saved object's frame.
  elseif op=='foot_at' then call=function() return tools.foot_at(e[3]) end
  elseif op=='transport_named' then call=function() return tools.transport_to(nil,e[3]) end
  -- Test only (scoped: this client's own player): {tick,'transport_aboard',SLOT[,TEXT]}: X4's transporter command
  -- (TransportPlayerToTarget) from where this client's player stands to a place inside slot SLOT's ship, as X4 names
  -- that ship's places when asked from the ship itself (K.transport_aboard): another player's ship docked at the same
  -- station, without the walk to the dock's transporter pad (players 2..N walk a dock as children of their cockpit,
  -- so they never stand on that pad). One row: 'transport_aboard result=sent|wait|none ...' (wait: that ship is not docked).
  elseif op=='transport_aboard' then call=function() return K.transport_aboard(tools,e[3],e[4]) end
  -- Test only (scoped: this client's own player): {tick,'goto_ship',SLOT}: the docked menu's "Go to Ship" onto slot SLOT's
  -- ship docked at the same station (K.goto_ship): opens the menu, a later call picks the row ('result=sent').
  elseif op=='goto_ship' then call=function() return K.goto_ship(tools,e[3]) end
  -- Test only (scoped): {tick,'getup_menu',SLOT}: the docked menu's Get Up press (K.getup_menu): claimed / refused.
  elseif op=='getup_menu' then call=function() return K.getup_menu(tools,e[3]) end
  elseif op=='picker_pick' then call=function() return K.picker_pick(tools,e[3]) end
  elseif op=='hyp_claim' then call=function() return K.hyp_claim(tools,e[3]) end
  -- Test only (apcrew, scoped): {tick,'crew_board',SHIP}: one step of this client's player's way aboard SHIP docked at
  -- the station its own ship is docked at (K.hyp_claim: get up, then the station's transporter to that ship's bridge;
  -- aboard already: the ship's own transporter to its bridge, K.hyp_bridge).
  elseif op=='crew_board' then call=function() return K.hyp_claim(tools,e[3],true) end
  -- Test only (read only): {tick,'tick_at',T}: 'tick_at tick=N', with ' reached' from session tick T on: a chain's poll
  -- on 'reached' meets the other players' chains at the same tick (two players' steps at once, by plan).
  elseif op=='tick_at' then call=function(S) local t=S and S.tick or 0;return 'tick_at tick='..tostring(t)..(t>=e[3] and ' reached' or '') end
  -- The elevator tests (lockstep_ui_compslot.h, header "parts"). {tick,'elev_ship',SLOT,SAVED,MACRO}: canonical (every
  -- client's plan at the same tick): MD ElevShip makes a ship of MACRO for the player faction docked at the station SAVED;
  -- the probe keeps its ID as 'elev:SLOT' (K.ship_digits). {tick,'part_find',SHIP[,CONNECTION]} / {tick,'part_look',SHIP}:
  -- read only. {tick,'part_press',SHIP}: scoped, the press. {tick,'part_draw',SHIP}: this client's figures of the others.
  elseif op=='elev_ship' then call=function()
    -- STATION: a saved ID, or 'elev:K' (a ship an earlier elev_ship made: the carrier of the carrier door test)
    -- STATION 'elev:K': MD itself takes the ship it made for K (14 Dec: neither the decimal converted back nor
    -- the event's own Lua ID reached MD as a component for a ship made a moment before)
    local on=type(e[4])=='string' and tonumber(e[4]:match('^elev:(%d+)$'))
    local station=not on and tools.saved_lua(e[4]) or nil
    -- The crew fixtures use codes 1 and 2. Carrier launches specify a height in metres.
    if e[6]==1 or e[6]==2 then
     tools.env.AddUITriggeredEvent('X4LAN_UiReplay','ElevShip',{slot=e[3],station=station,on=on,macro=e[5],crew=e[6]});return 'lua' end
    -- a sixth entry UP (metres): made out of its dock at once, at rest UP over it (MD ElevShip; the carrier tests)
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','ElevShip',{slot=e[3],station=station,on=on,macro=e[5],up=e[6]});return 'lua' end
  -- {tick,'elev_undock',SHIP[,up]}: that lift ship out of its dock, at rest `up` metres over it (MD ElevUndock; the press is
  -- the UI event's: every client takes it at the same tick), with whoever walks in it.
  elseif op=='elev_undock' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','ElevUndock',{ship=K.elev_lua(tools,e[3]),up=e[4] or 60});return 'lua' end
  elseif op=='part_find' then call=function() return K.part_find(tools,e[3]) end
  elseif op=='part_look' then call=function() return K.part_look(tools,e[3],e[4],e[5]) end
  elseif op=='part_draw' then call=function() return K.part_draw(tools,e[3]) end
  elseif op=='part_press' then call=function() return K.part_press(tools,e[3],e[4]) end
  -- The seat in another ship (docs/native/history/ui_compslot.md, 24 Dec). {tick,'walk_back',SLOT}: test only, every client but
  -- SLOT's own: its walker in another ship than its own back into its own on this PC alone, as a PC has it that did not run
  -- the walk (sector loading on, players far apart). {tick,'seat_walked'}: read only, this client's counters
  -- 'seat_walked=APPLIED/BROUGHT/LOST'.
  elseif op=='walk_back' then call=function()
    if e[3]==tools.own_slot then return 'walk_back own' end
    return 'walk_back moved='..tostring(tools.gate.ui_compslot_walk_back(e[3])):sub(1,1) end
  elseif op=='seat_walked' then call=function()
    return 'seat_walked='..tostring(tostring(tools.gate.ui_compslot_walk_back(0)):match(' (%S+)')) end
  -- {tick,'group_rest',AFTER,UPDATE}: test only, on every client at the same tick (a control run): the rests of a part's
  -- group for players 2..N after a press / at their updates on (1) or off (0) (gate.ui_compslot_group_rest)
  elseif op=='group_rest' then call=function()
    if not tools.gate.ui_compslot_group_rest then return 'group_rest result=none' end
    return 'group_rest result='..tostring(tools.gate.ui_compslot_group_rest(e[3] or 1,e[4] or 1)) end
  -- {tick,'foot_meet',SLOT[,metres[,limit]]}: this client's walking player walks towards that slot's figure until it
  -- is `metres` away (K.foot_walk; 3 m, 900 ticks).
  elseif op=='foot_meet' then
    local limit=e[5] or 900
    local walk=K.foot_walk(tools,e[3],e[4] or 3)
    call=walk.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if i==limit then walk.release();return 'ends' end
      return walk.step(i) end}
    end
  -- Test only (scoped: this client's own player): {tick,'highway_legs',{OUT_SAVED,...},{BACK_SAVED,...},LEGS,TICKS}:
  -- K.highway_legs, LEGS legs by X4's autopilot, alternately along the hops OUT (saved objects, each one gate on from the
  -- one before) and BACK, the person's controls tried after every highway exit, in at most TICKS ticks (default 18000).
  -- A chain step: {NAME,'until','^legs_end','highway_legs',...}. A seventh entry true: the rides alone (no controls
  -- check after an exit: the highway benchmark, whose riders are to ride on).
  elseif op=='highway_legs' then
    local ticks=e[6] or 18000
    local legs=K.highway_legs(tools,{e[3],e[4]},e[5] or 2,ticks,e[7]==true)
    call=legs.start
    local function tick() return legs.step() end
    for i=1,ticks do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,scoped=true,call=tick}
    end
  -- Test only (scoped: this client's own player): {tick,'hand_at',SAVED,HOW}: one look and one move of the stick of a ship
  -- flown by hand at a saved gate (K.hand_at). A chain step: {NAME,'try','^there',1,TICKS,'hand_at',SAVED,{within=1500}}.
  elseif op=='hand_at' then call=function() return K.hand_at(tools,e[3],e[4]) end
  -- Test only: {tick,'seat_look'[,TICKS]}: this client's player, on foot in its ship, sits down as a person does: it
  -- looks for its seat and clicks it (K.seat_look; the same for every slot). Rows: 'seat_look start ship=DIGITS' (or
  -- 'seat_look result=none why=WHY'), the look's own rows, then 'seat_look result=clicked|no_seat|limit how=.. seat=..
  -- after=N' (TICKS: the op's ticks, default 2400). Run it as a chain's 'until' step on '^seat_look result='.
  -- Test only: {tick,'seat_menu'}: this client's player, on foot in its ship, takes its seat by the interact menu's
  -- action (K.seat_menu); seated already: nothing. One row: 'seat_menu result=performed|seated|none|error ...'.
  -- {tick,'seat_menu',POST}: the seat of that control post instead ('gunner', 'engineering', ...), also from another seat.
  elseif op=='seat_menu' then call=function() return K.seat_menu(tools,e[3]) end
  elseif op=='seat_look' then
    local ticks,look,n,ship=e[3] or 2400,nil,0,nil
    local reads,seen,order,poses={},{},{},{}   -- the crosshair at each of the look's reads (K.seat_read), for the result row
    call=function()
      look,ship=K.seat_look(tools)
      return look and 'seat_look start ship='..tostring(ship) or 'seat_look result=none why='..tostring(ship)
    end
    local function tick()
      if not look or look.done then return nil end
      n=n+1
      if look.stage=='look' then
        local class,what=K.seat_read(tools,ship)
        reads[class]=(reads[class] or 0)+1
        if what and not seen[what] and #order<8 then seen[what]=true;order[#order+1]=class..'='..what end
        -- where the player stands in its ship and its facing, at each turn's first read (the gate's own transform)
        if look.turns~=reads.turn and tools.gate.pilot_foot_place and tools.own_slot then
          reads.turn=look.turns
          local ok,x,y,z,fx,fz=pcall(tools.gate.pilot_foot_place,tonumber(tools.own_slot),tonumber(ship))
          poses[#poses+1]=ok and x and fx and string.format('%.1f/%.1f/%.1f@%.2f',x,y,z,math.atan2(fx,fz)) or 'none'
        end
      end
      local row=look.step(n)
      if not look.done and n>=ticks then look.release();look.done=true;look.result='limit' end
      if look.done then
        local counts={}
        for _,class in ipairs({'none','other','not_seat','not_possible','seat'}) do counts[#counts+1]=class..':'..(reads[class] or 0) end
        return 'seat_look result='..tostring(look.result)..' how='..tostring(look.how)..' seat='..(look.seat and look.seat.connection or '-')..
          ' after='..n..' reads='..table.concat(counts,',')..' seen='..(#order>0 and table.concat(order,';') or '-')..' poses='..(#poses>0 and table.concat(poses,',') or '-')..(row and ' | '..row or '')
      end
      return row
    end
    for i=1,ticks do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,scoped=true,call=tick}
    end
  -- The room tests. Test only, read only, canonical (in every client's plan at the same ticks): {tick,'transporter_find',
  -- SLOT}: MD finds the transporters around that slot's walking player (TransporterFind) and tells every UI.
  -- {tick,'transporter_look'}: this client's own player's nearest one ('points=N nearest=D at=X/Y/Z', none: points=0).
  -- {tick,'walk_transporter'[,metres[,limit]]}: this client's walking player walks to its nearest transporter, chosen
  -- when the walk begins (K.foot_walk to a place; 0.6 m, 1200 ticks).
  elseif op=='transporter_find' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','TransporterFind',{slot=e[3]});return 'lua' end
  -- Read only: {tick,'figure_look'}: every slot's stand-in figure's place in its station (the same on every client).
  elseif op=='figure_look' then call=function()
    local parts={}
    for k=1,tools.slots or 2 do
     local f=tools.figure_pose and tools.figure_pose(k)
     parts[#parts+1]=k..'='..(f and string.format('%.1f/%.1f/%.1f',f.x,f.y,f.z) or 'none')
    end
    return table.concat(parts,' ') end
  -- Read only: {tick,'crosshair_look'}: what this client's crosshair names now (X4's crosshair message: its component and
  -- connection) and whether that is this client's own player's stand-in figure or another player's (own= / figure=). A
  -- client's own figure must never be in its own crosshair, as X4 has no figure for its own player (players/on_foot/foot_figure.h).
  elseif op=='crosshair_look' then call=function()
    pcall(ffi.cdef,'typedef struct { uint32_t messageID; bool obstructed; } CrosshairMessage;')
    pcall(ffi.cdef,'CrosshairMessage GetCurrentCrosshairMessage();')
    pcall(ffi.cdef,'typedef struct { uint64_t poiID; UniverseID componentID; const char* messageType; const char* connectionName; bool isAssociative; bool isMissionTarget; bool isPriorityMissionTarget; bool showIndicator; bool hasAdditionalOffset; } MessageDetails3;')
    pcall(ffi.cdef,'MessageDetails3 GetMessageDetails3(const uint32_t messageid);')
    local ok,m=pcall(function() return tools.C.GetCurrentCrosshairMessage() end)
    if not ok then return 'crosshair error '..tostring(m) end
    if not m or m.messageID==0 then return 'crosshair none' end
    local okn,name,possible,actions,instant,state,_,displayed=pcall(tools.env.GetActionInfo,m.messageID)
    pcall(ffi.cdef,'bool IsTargetable(const uint32_t messageid);')
    local okt,targetable=pcall(function() return tools.C.IsTargetable(m.messageID) end)
    local okd,d=pcall(function() return tools.C.GetMessageDetails3(m.messageID) end)
    local comp=okd and tostring(d.componentID):gsub('ULL$','') or '?'
    local whose='-'
    for k,f in pairs(tools.foot_figures or {}) do
     if tostring(f):gsub('ULL$','')==comp then whose=(tostring(k)==tostring(tools.own_slot) and 'own' or 'figure')..k end
    end
    return string.format('crosshair name=%s comp=%s conn=%s whose=%s possible=%s obstructed=%s id=%s targetable=%s actions=%s displayed=%s instant=%s state=%s',
     okn and tostring(name) or '?',comp,okd and d.connectionName~=nil and ffi.string(d.connectionName) or '?',whose,
     okn and tostring(possible) or '?',tostring(m.obstructed),tostring(m.messageID),okt and tostring(targetable) or '?',
     tostring(actions),tostring(displayed),tostring(instant),tostring(state)) end
  -- On-foot talk (K.person_near, K.person_talk). Read only: {tick,'person_look'[,METRES]}: the people near this client's
  -- walking player, nearest first (name, distance, X4's comm test, gate.person_look: pick body, attention, room), and what
  -- the crosshair names now. {tick,'person_talk'[,METRES[,LIMIT[,'aim']]]}: this client's walking player walks to the
  -- nearest person, looks at it until the crosshair names it and clicks (walking inputs of the slot: recorded, replayed
  -- everywhere); LIMIT ticks (3000). A chain's 'until' step on '^talk_(result|failed)'.
  elseif op=='person_look' then call=function()
    local list,n=K.person_near(tools,e[3] or 8)
    local r=K.crosshair_read(tools)
    if not list then return 'persons none why='..tostring(n)..' crosshair '..(r and r.text or 'none') end
    local parts={}
    for j=1,math.min(#list,8) do parts[#parts+1]=K.person_text(list[j]) end
    -- nobody near: the three nearest at any distance (where the station's people are, against this player's place)
    local far=''
    if #list==0 then
     local all=K.person_near(tools,1e9) or {}
     local f={}
     for j=1,math.min(#all,3) do f[#f+1]=K.person_text(all[j]) end
     local me=tools.foot_pose(tools.own_slot)
     far=' | nearest '..(me and string.format('from=%.1f/%.1f/%.1f ',me.x,me.y,me.z) or '')..(#f>0 and table.concat(f,' | ') or 'none')
    end
    return 'persons people='..tostring(n)..' near='..#list..(#parts>0 and ' | '..table.concat(parts,' | ') or '')..far..' | crosshair '..(r and r.text or 'none') end
  elseif op=='person_talk' then
    local limit=e[4] or 3000
    local talk=K.person_talk(tools,e[3] or 8,e[5])
    call=talk.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,scoped=true,call=function()
      if i==limit then talk.release();return talk.done and nil or 'talk_failed out_of_time phase='..tostring(talk.phase) end
      return talk.step(i) end}
    end
  -- Benches on foot (K.bench_use; action test bench). {tick,'bench_use',KIND[,LIMIT[,'aim']]}: this client's walking
  -- player walks to the KIND bench ('mod' or 'craft') of the corner room it stands in, looks at it until the crosshair
  -- names it and clicks (walking inputs of the slot: recorded, replayed everywhere); LIMIT ticks (3600). A chain's
  -- 'until' step on '^bench_(result|failed)'.
  elseif op=='bench_use' then
    local limit=e[4] or 3600
    local use=K.bench_use(tools,e[3] or 'craft',e[5])
    call=use.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,scoped=true,call=function()
      if i==limit then use.release();return use.done and nil or 'bench_failed out_of_time phase='..tostring(use.phase) end
      return use.step(i) end}
    end
  -- Read only: {tick,'bench_menu',NAME}: a bench's menu on this client. ShipConfigurationMenu: shown, mode, the ship it
  -- works on and whether that is this client's slot's ship, the ships it offers and whose each is (slot k's ship: pK).
  -- CraftingMenu: shown and the number of craftable wares it lists.
  elseif op=='bench_menu' then call=function()
    local menu=tools.menu(e[3])
    if not menu then return 'bench_menu no_menu '..tostring(e[3]) end
    local parts={'bench_menu',tostring(e[3]),'shown='..tostring(menu.shown and true or false),'mode='..tostring(menu.mode)}
    local function digits(x) return x and (tostring(x):gsub('ULL$','')) or '-' end
    local function whose(id)
     for k=1,tools.slots or 2 do
      local s=tools.gate.pilot_ship and tools.gate.pilot_ship(k)
      if s and digits(id)==string.format('%.0f',s) then return 'p'..k end
     end
     return 'other'
    end
    if e[3]=='ShipConfigurationMenu' then
     parts[#parts+1]='object='..digits(menu.object)..'/'..whose(menu.object)
     local list={}
     for _,ship in ipairs(type(menu.selectableships)=='table' and menu.selectableships or {}) do list[#list+1]=digits(ship)..'/'..whose(ship) end
     parts[#parts+1]='ships='..#list..(#list>0 and ':'..table.concat(list,',') or '')
     parts[#parts+1]='own='..tostring(whose(menu.object)=='p'..tostring(tools.own_slot))
    else
     local n=0
     for _,group in pairs(type(menu.craftable)=='table' and menu.craftable or {}) do n=n+#group end
     parts[#parts+1]='craftable='..n
    end
    return table.concat(parts,' ') end
  -- {tick,'bench_mod',WARE}: in the open ShipConfigurationMenu (its modify mode), WARE (a ship mod) installed on the ship
  -- the menu works on by the menu's own install button (the build family's buttonInstallMod: this slot's event).
  elseif op=='bench_mod' then call=function()
    local menu=tools.menu('ShipConfigurationMenu')
    if not (menu and menu.shown) then return 'bench_mod result=no_menu' end
    if menu.mode~='modify' then return 'bench_mod result=wrong_mode mode='..tostring(menu.mode) end
    local entry=type(menu.modwaresByWare)=='table' and menu.modwaresByWare[e[3]] or nil
    if not entry then
     local have={}
     for _,x in ipairs(type(menu.modwares)=='table' and menu.modwares.ship or {}) do have[#have+1]=x.ware end
     return 'bench_mod result=not_available ware='..tostring(e[3])..' ship_mods='..(#have>0 and table.concat(have,',') or '-')
    end
    local helper=tools.env.Helper
    local price=helper and helper.modQualities and helper.modQualities[entry.quality] and helper.modQualities[entry.quality].price or 0
    -- as a person's click (the session's click: this slot's event, captured; b2exp1: the press from the op's frame was
    -- not captured and installed nothing)
    local click=tools.session and tools.session.click
    local okc,why=true,'direct'
    if click then okc,why=click(function() return menu.buttonInstallMod('ship',menu.object,e[3],price,nil,nil,false) end)
    else menu.buttonInstallMod('ship',menu.object,e[3],price,nil,nil,false) end
    if not okc then return 'bench_mod result=refused why='..tostring(why)..' ware='..tostring(e[3]) end
    return 'bench_mod result=clicked money='..tostring(tools.env.GetPlayerMoney())..' ware='..tostring(e[3])..' craftable='..tostring(entry.craftableamount)..' object='..(tostring(menu.object):gsub('ULL$',''))..' price='..tostring(price) end
  -- {tick,'bench_craft',WARE[,COUNT]}: in the open CraftingMenu, WARE crafted by the menu's own Craft button with its
  -- row chosen (the inventory family's craft: this slot's event), as the person's clicks leave the menu.
  elseif op=='bench_craft' then call=function()
    local menu=tools.menu('CraftingMenu')
    if not (menu and menu.shown) then return 'bench_craft result=no_menu' end
    local group,data
    for name,list in pairs(type(menu.craftable)=='table' and menu.craftable or {}) do
     for _,entry in ipairs(list) do if type(entry)=='table' and entry.ware==e[3] then group,data=name,entry.data end end
    end
    if not group or type(menu.inventoryData)~='table' then return 'bench_craft result=not_listed ware='..tostring(e[3]) end
    menu.category=group
    menu.inventoryData.mode='craft'
    -- the menu's own row data {ware, its data} (its history row reads [2].name after the craft: b2exp1, menu_crafting.lua:335)
    menu.inventoryData.craftWare={e[3],data}
    menu.inventoryData.craftAmount=e[4] or 1
    local click=tools.session and tools.session.click
    local okc,why=true,'direct'
    if click then okc,why=click(function() return menu.buttonInventoryCraft() end) else menu.buttonInventoryCraft() end
    if not okc then return 'bench_craft result=refused why='..tostring(why)..' ware='..tostring(e[3]) end
    return 'bench_craft result=clicked ware='..tostring(e[3])..' group='..tostring(group) end
  -- Fixture, canonical (every client's plan, the same tick): {tick,'bench_kit',WARE,...}: the research wares by X4's own
  -- AddResearch (the player faction's library: the equipment mods it unlocks, e.g. research_mod_ship_mk1).
  elseif op=='bench_kit' then call=function(S)
    pcall(ffi.cdef,'void AddResearch(const char* wareid);')
    local wares={}
    for j=3,#e do wares[#wares+1]=e[j] end
    S.replaying=true;tools.gate.ui_replay_bypass(1)
    local ok,why=pcall(function() for _,w in ipairs(wares) do tools.C.AddResearch(w) end end)
    tools.gate.ui_replay_bypass(0);S.replaying=false
    return 'bench_kit '..(ok and 'given' or 'error:'..tostring(why))..' research='..table.concat(wares,',') end
  elseif op=='transporter_look' then call=function()
    local t,d,n=tools.transporter_near()
    return 'points='..tostring(n)..(t and string.format(' nearest=%.1f at=%.1f/%.1f/%.1f slot=%s',d,t.x,t.y,t.z,tostring(t.name)) or '') end
  -- {tick,'avatar_guide',true|false}: this client's player's figure walks ahead to the nearest player transporter (MD
  -- AvatarGuide; the signal travels as the slot's script calls do), or follows its player again.
  -- {tick,'walk_guided'[,metres[,limit]]}: this client's walking player follows that figure's trail to the transporter
  -- (K.foot_follow; 0.5 m, 2400 ticks).
  elseif op=='avatar_guide' then call=function()
    tools.env.SignalObject(tools.galaxy_lua(),'x4lan_avatar_guide',tools.own_slot*10+(e[3] and 1 or 0));return 'lua' end
  elseif op=='walk_guided' then
    local limit,pick=e[4] or 2400,nil
    local walk=K.foot_follow(tools,function() return tools.figure_pose(tools.own_slot) end,function()
      if not pick then pick=tools.transporter_guided and tools.transporter_guided() or nil end
      return pick end,e[3] or 0.5,
      function() tools.env.SignalObject(tools.galaxy_lua(),'x4lan_avatar_guide',tools.own_slot*10) end)
    call=walk.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if i==limit then walk.release();return 'ends' end
      return walk.step(i) end}
    end
  -- {tick,'walk_point',X,Z[,metres[,limit]]}: this client's walking player walks to a place of its station's frame
  -- (a known transporter pad of a test station; 0.5 m, 1800 ticks).
  elseif op=='walk_point' then
    local limit=e[6] or 1800
    local walk=K.foot_walk(tools,function() return {x=e[3],y=0,z=e[4]} end,e[5] or 0.5)
    call=walk.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if i==limit then walk.release();return 'ends' end
      return walk.step(i) end}
    end
  -- The elevator tests: {tick,'walk_ship',SHIP,X,Z[,metres[,limit]]}: this client's walking player walks to (X, Z) in the
  -- frame of that ship (K.ship_digits) as walk_point walks in a station's: its own place there from the simulation
  -- (gate.pilot_foot_place), K.foot_walk's steering ('there ...').
  elseif op=='walk_ship' then
    local limit=e[7] or 1800
    local T=setmetatable({foot_pose=function(k)   -- the ship looked up when the walk runs (made by a fixture later)
      local ok,digits=pcall(K.ship_digits,tools,e[3])
      if not ok then return nil end
      local x,y,z=tools.gate.pilot_foot_place(k,tonumber(digits))
      if x and y and z then return {x=x,y=y,z=z} end
    end},{__index=tools})
    local walk=K.foot_walk(T,function() return {x=e[4],y=0,z=e[5]} end,e[6] or 0.4)
    call=walk.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if i==limit then walk.release();return 'ends' end
      return walk.step(i) end}
    end
  -- The closed-loop walk (K.walker). {tick,'walk_to',SPACE,X,Z[,tol[,limit[,FX,FZ]]]}: this client's walking player walks
  -- to (X, Z) in SPACE's frame (K.walk_io: 'station' / nil, a ship key 'elev:K' or a slot, decimal digits), within tol
  -- (K.WALK.TOL), then faces (FX, FZ) when given. {tick,'walk_route',SPACE,{X1,Z1,X2,Z2,...}[,tol[,limit[,FX,FZ[,pass]]]]}:
  -- through each point within pass (K.WALK.PASS) to the last one within tol; a row 'leg n=I/N ... steps= stops= taps=
  -- recover= off=' per point (off: the farthest the body got from the leg's straight line; 'rough': it needed a recovery):
  -- the route check. Ends 'there after=...' or, at once, an error 'walk_failed why=...' (a chain stops: why=NAME:error).
  -- limit: steps (K.WALK.LIMIT).
  elseif op=='walk_to' or op=='walk_route' then
    local route=op=='walk_route'
    local legs={}
    if route then
     local pts=e[4] or {}
     assert(#pts>=2 and #pts%2==0,'ui replay script: walk_route needs X Z pairs')
     for j=1,#pts,2 do legs[#legs+1]={x=pts[j],z=pts[j+1]} end
    else legs[1]={x=e[4],z=e[5]} end
    local base=route and 4 or 5
    local tol,limit,fx,fz,pass=e[base+1],e[base+2] or K.WALK.LIMIT,e[base+3],e[base+4],route and e[base+5] or nil
    local W
    call=function()
      W=K.walker(K.walk_io(tools,e[3]),legs,{tol=tol,pass=pass,face=fx and fz and {x=fx,z=fz} or nil,model=K.walk_model(tools.own_slot),name=op})
      return W.start()
    end
    local proxy={}
    setmetatable(proxy,{__index=function(_,k) return W and W[k] end})
    K.walk_entries(by,at,op,proxy,limit)
  -- Turn a walker toward a point on the ship, then tilt the view to watch the other rider.
  elseif op=='face_ship' then
    local limit=e[7] or 600
    local F={stage='turn',ticks=0,held={},turns=0,tilt=e[6] or 0}
    local function key(id,on)
     on=on and true or false
     if (F.held[id] or false)~=on then F.held[id]=on;tools.gate.pilot_stock_inject('state',id,on and 1 or 0) end
    end
    local function wrap(a) return (a+math.pi)%(2*math.pi)-math.pi end
    local function facing()
     local ok,digits=pcall(K.ship_digits,tools,e[3])
     if not ok then return nil end
     local x,y,z,fx,fz=tools.gate.pilot_foot_place(tools.own_slot,tonumber(digits))
     if not (x and fx and fz) then return nil end
     return math.atan2(fx,fz),x,z
    end
    call=function() return 'face_ship towards '..tostring(e[4])..'/'..tostring(e[5])..' tilt='..tostring(F.tilt) end
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if F.stage=='done' then return nil end
      F.ticks=F.ticks+1
      if i==limit then key(28,false);key(29,false);tools.gate.pilot_stock_inject('range',K.UI_FP_PITCH,0);F.stage='done';return string.format('faced out_of_time err=%.2f turns=%d',F.err or 0,F.turns) end
      if F.stage=='turn' then
       local yaw,x,z=facing()
       if not yaw then return i%150==0 and 'face_ship waits for the place' or nil end
       local err=wrap(math.atan2(e[4]-x,e[5]-z)-yaw)
       F.err=err
       if math.abs(err)<0.12 or F.turns>=12 then F.stage='tilt';F.ticks=0;F.left=math.abs(F.tilt);return nil end
       F.need=math.max(1,math.floor(math.abs(err)/K.FOOT_TURN+0.5));F.turns=F.turns+1
       key(29,err>0);key(28,err<=0);F.stage='turning';F.ticks=0;return nil
      elseif F.stage=='turning' then
       if F.ticks>F.need then key(28,false);key(29,false);F.stage='settle';F.ticks=0 end
      elseif F.stage=='settle' then
       if F.ticks>=6 then F.stage='turn';F.ticks=0 end
      elseif F.stage=='tilt' then
       if F.on then tools.gate.pilot_stock_inject('range',K.UI_FP_PITCH,0);F.on=false;F.ticks=0;return nil end
       if F.ticks<K.UI_PULSE_GAP then return nil end
       if F.left>0 then F.left=F.left-1;tools.gate.pilot_stock_inject('range',K.UI_FP_PITCH,F.tilt>0 and 1 or -1);F.on=true;F.ticks=0;return nil end
       F.stage='done'
       return string.format('faced err=%.2f turns=%d tilt=%d',F.err or 0,F.turns,F.tilt)
      end
      return nil end}
    end
  -- {tick,'walk_trail'[,metres[,limit]]}: walk_guided with the closed-loop walker: this client's walking player follows its
  -- own figure's trail (X4's NPC walk, after avatar_guide) to the transporter the guide picked (tools.transporter_guided),
  -- within metres (0.5); the figure is let go when it has stood still (K.foot_follow's rule).
  elseif op=='walk_trail' then
    local limit,pick=e[4] or 5400,nil
    local W
    call=function()
      local T={crumbs={},still=0,tick=0}
      local figure=function() return tools.figure_pose(tools.own_slot) end
      local final=function()
        if not pick then pick=tools.transporter_guided and tools.transporter_guided() or nil end
        return pick end
      local io=K.walk_io(tools,'station')
      local pose=io.pose
      local function arrived()
        if T.still<K.TRAIL_STILL then return false end
        if T.still>=K.TRAIL_GIVE_UP then return true end
        local goal,last=final(),T.last
        return goal and last and math.sqrt((goal.x-last.x)^2+(goal.z-last.z)^2)<=K.TRAIL_ARRIVED or false
      end
      io.pose=function()
        T.tick=T.tick+1
        if T.tick%K.TRAIL_EVERY==0 and not T.released then
          local f=figure()
          if f then
            local last=T.crumbs[#T.crumbs] or T.last
            if not last or math.sqrt((f.x-last.x)^2+(f.z-last.z)^2)>=K.TRAIL_STEP then
              T.crumbs[#T.crumbs+1]={x=f.x,z=f.z};T.last=T.crumbs[#T.crumbs];T.still=0
            else T.still=T.still+K.TRAIL_EVERY end
          end
        end
        local p=pose()
        T.me=p
        return p
      end
      local function leg()
        local me=T.me
        if not T.released and arrived() then
          T.released=true
          pcall(tools.env.SignalObject,tools.galaxy_lua(),'x4lan_avatar_guide',tools.own_slot*10)
          local at=T.last
          while at and T.crumbs[#T.crumbs] and math.sqrt((T.crumbs[#T.crumbs].x-at.x)^2+(T.crumbs[#T.crumbs].z-at.z)^2)<=K.TRAIL_FIGURE do table.remove(T.crumbs) end
        end
        while me and T.crumbs[1] and math.sqrt((T.crumbs[1].x-me.x)^2+(T.crumbs[1].z-me.z)^2)<=K.TRAIL_NEAR do table.remove(T.crumbs,1) end
        if T.crumbs[1] then return {x=T.crumbs[1].x,z=T.crumbs[1].z,last=false} end
        if T.released then local f=final();if f then return {x=f.x,z=f.z,last=true} end end
        return nil
      end
      W=K.walker(io,leg,{tol=e[3] or 0.5,pass=K.TRAIL_NEAR,model=K.walk_model(tools.own_slot),name='trail'})
      return 'follows its figure (closed loop) to '..tostring(e[3] or 0.5)..' m'
    end
    local proxy={}
    setmetatable(proxy,{__index=function(_,k) return W and W[k] end})
    K.walk_entries(by,at,op,proxy,limit)
  -- {tick,'face_ship',SHIP,X,Z[,tilt[,limit]]}: this client's walking player turns where it stands to face (X, Z) in that
  -- ship's frame (its facing from gate.pilot_foot_place, the turn keys as K.foot_walk turns), then tilts its view by
  -- `tilt` pulses of the FP_PITCH axis (above 0 down, about K.UI_PITCH_RATE each); 'faced ...' at the end (the elevator
  -- clips: a player watching the other ride). Both are walking inputs of the slot (recorded, replayed everywhere).
  elseif op=='face_ship' then
    local limit=e[7] or 600
    local F={stage='turn',ticks=0,held={},turns=0,tilt=e[6] or 0}
    local function key(id,on)
     on=on and true or false
     if (F.held[id] or false)~=on then F.held[id]=on;tools.gate.pilot_stock_inject('state',id,on and 1 or 0) end
    end
    local function wrap(a) return (a+math.pi)%(2*math.pi)-math.pi end
    local function facing()
     local ok,digits=pcall(K.ship_digits,tools,e[3])
     if not ok then return nil end
     local x,y,z,fx,fz=tools.gate.pilot_foot_place(tools.own_slot,tonumber(digits))
     if not (x and fx and fz) then return nil end
     return math.atan2(fx,fz),x,z
    end
    call=function() return 'face_ship towards '..tostring(e[4])..'/'..tostring(e[5])..' tilt='..tostring(F.tilt) end
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if F.stage=='done' then return nil end
      F.ticks=F.ticks+1
      if i==limit then key(28,false);key(29,false);tools.gate.pilot_stock_inject('range',K.UI_FP_PITCH,0);F.stage='done';return string.format('faced out_of_time err=%.2f turns=%d',F.err or 0,F.turns) end
      if F.stage=='turn' then
       local yaw,x,z=facing()
       if not yaw then return i%150==0 and 'face_ship waits for the place' or nil end
       local err=wrap(math.atan2(e[4]-x,e[5]-z)-yaw)
       F.err=err
       if math.abs(err)<0.12 or F.turns>=12 then F.stage='tilt';F.ticks=0;F.left=math.abs(F.tilt);return nil end
       F.need=math.max(1,math.floor(math.abs(err)/K.FOOT_TURN+0.5));F.turns=F.turns+1
       key(29,err>0);key(28,err<=0);F.stage='turning';F.ticks=0;return nil
      elseif F.stage=='turning' then
       if F.ticks>F.need then key(28,false);key(29,false);F.stage='settle';F.ticks=0 end
      elseif F.stage=='settle' then
       if F.ticks>=6 then F.stage='turn';F.ticks=0 end
      elseif F.stage=='tilt' then
       if F.on then tools.gate.pilot_stock_inject('range',K.UI_FP_PITCH,0);F.on=false;F.ticks=0;return nil end
       if F.ticks<K.UI_PULSE_GAP then return nil end
       if F.left>0 then F.left=F.left-1;tools.gate.pilot_stock_inject('range',K.UI_FP_PITCH,F.tilt>0 and 1 or -1);F.on=true;F.ticks=0;return nil end
       F.stage='done'
       return string.format('faced err=%.2f turns=%d tilt=%d',F.err or 0,F.turns,F.tilt)
      end
      return nil end}
    end
  -- {tick,'transporter_ui',ROOM[,limit]}: this client's player on a transporter's pad travels to ROOM as a person does
  -- (K.transporter_ui: look round until the crosshair names the transporter, click, X4's TransporterMenu, its row,
  -- "Travel to"); 'there pressed travel ...' when the button was pressed (2400 ticks).
  -- {tick,'transporter_aim'[,limit]} and {tick,'transporter_use',ROOM[,limit]}: the same in two steps (a picture of
  -- what the crosshair is on between them).
  elseif op=='transporter_ui' or op=='transporter_aim' or op=='transporter_use' then
    local room=op~='transporter_aim' and e[3] or nil
    local limit=(op=='transporter_aim' and e[3] or e[4]) or 2400
    local ui=K.transporter_ui(tools,room,op=='transporter_aim' and 'aim' or op=='transporter_use' and 'use' or nil)
    call=ui.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if i==limit then ui.release();return 'ends' end
      return ui.step(i) end}
    end
  elseif op=='walk_transporter' then
    local limit,pick=e[4] or 1200,nil
    local walk=K.foot_walk(tools,function()
      if not pick then pick=tools.transporter_near() end
      return pick end,e[3] or 0.6)
    call=walk.start
    for i=1,limit do
     by[at+i]=by[at+i] or {};by[at+i][#by[at+i]+1]={op=op,quiet=true,call=function()
      if i==limit then walk.release();return 'ends' end
      return walk.step(i) end}
    end
  -- Where this client's player is: tools.foot_where() (the probe's text: the player's room and place in it).
  elseif op=='foot_where' then call=function() return tools.foot_where() end
  -- {tick,'room_mark'}: notes the room this client's walking player is in (foot_where's room=); {tick,'room_changed'}: 'room_changed
  -- from=A to=B' once it is in another room, else 'room_same A' (a chain's poll on '^room_changed': a transporter ride that
  -- moved nobody ends the chain loudly instead of a later step waiting for people who are not there).
  elseif op=='room_mark' then call=function()
    local room=tostring(tools.foot_where()):match('room=(%d+)')
    tools.walk_room_mark=room
    if e[3] then
     tools.walk_rooms=tools.walk_rooms or {}
     tools.walk_rooms[e[3]]=room~='0' and room or nil
    end
    return 'room_mark room='..tostring(room) end
  elseif op=='room_changed' then call=function()
    local room=tostring(tools.foot_where()):match('room=(%d+)')
    if room and tools.walk_room_mark and room~=tools.walk_room_mark then return 'room_changed from='..tools.walk_room_mark..' to='..room end
    return 'room_same '..tostring(room) end
  -- Test only, read only, this client: {tick,'transporter_menu',ROOM}: whether X4's TransporterMenu is shown on THIS
  -- client and where a person clicks in it (shiftd --then transporter: the clicks are window messages of the test
  -- tool, tools/dev/ui_window_input.py; nothing is selected or pressed here). 'closed', or 'open rows=N sel=ROW
  -- vw= vh=' + the row named ROOM (a part of its name) ' row=R rx= ry=' + the travel button ' bx= by= btext=' (a
  -- button cell of the menu's frames: the one whose text names the travel, else the last one), view pixels like
  -- offer_row's (the frame's and the table's place, the rows' own heights).
  elseif op=='transporter_menu' then call=function()
    local env=tools.env
    local m
    for _,x in ipairs(env.Menus or {}) do if type(x)=='table' and x.name=='TransporterMenu' and x.shown then m=x end end
    -- {tick,'transporter_menu',ROOM,'press'} (a chain's poll): with the menu closed, this client's own left click on
    -- foot (state 0x82, K.UI_SELECT, X4's click on what the crosshair names) pressed on one call, let go on the next
    if e[4]=='press' and (tools.tm_pressed or not m) then
      if tools.tm_pressed then tools.tm_pressed=nil;tools.gate.pilot_stock_local('state',K.UI_SELECT,0);return m and 'released' or 'closed released' end
      tools.tm_pressed=true;tools.tm_presses=(tools.tm_presses or 0)+1
      return 'closed pressed='..tostring(tools.gate.pilot_stock_local('state',K.UI_SELECT,1))..' n='..tools.tm_presses
    end
    if not m then return 'closed' end
    local function n(v) return string.format('%.1f',tonumber(v) or -1) end
    pcall(ffi.cdef,'typedef struct { UniverseID component; const char* connection; } UIComponentSlot;')
    pcall(ffi.cdef,'const char* GetTransporterLocationName(UIComponentSlot target);')
    local map=m.rowDataMap and m.defaulttable and m.rowDataMap[m.defaulttable] or {}
    local names,count={},0
    for r,data in pairs(map) do
      if type(data)=='table' and data.target then
        count=count+1
        local ok,name=pcall(function() return ffi.string(tools.C.GetTransporterLocationName(data.target)) end)
        names[r]=ok and name or '?'
      end
    end
    local sel=m.currentselection and m.currentselection.target
    local selname='-'
    if sel then
      local ok,name=pcall(function() return ffi.string(tools.C.GetTransporterLocationName(sel)) end)
      selname=ok and name or '?'
    end
    local out='open rows='..count..' sel='..(selname:gsub('%s+','_'))..' vw='..n(env.Helper.viewWidth)..' vh='..n(env.Helper.viewHeight)
    local want=tostring(e[3] or ''):lower()
    -- the menu's frames: a field of the menu (or of a field), an upvalue of its functions, or one of the Helper's
    -- (v1j2, 18 Dec: TransporterMenu keeps none as a direct field: frames=0)
    local frames,seen,keys={},{},{}
    local function frame(v)
      if type(v)=='table' and not seen[v] and type(v.content)=='table' and type(v.properties)=='table' then seen[v]=true;frames[#frames+1]=v end
    end
    local up=type(debug)=='table' and debug.getupvalue
    for key,v in pairs(m) do
      frame(v)
      if type(v)=='table' then
        keys[#keys+1]=tostring(key)
        for _,w in pairs(v) do frame(w) end
      elseif type(v)=='function' and up then
        for i=1,40 do local name,u=up(v,i);if not name then break end;frame(u) end
      end
    end
    for _,v in pairs(type(env.Helper)=='table' and env.Helper or {}) do
      frame(v)
      if type(v)=='table' then for _,w in pairs(v) do if type(w)=='table' and w.menu==m then frame(w) end end end
    end
    local button,travel,co=nil,nil,tonumber(env.Helper.standardContainerOffset) or 0
    local function text_of(cell)
      local t=cell.text
      if type(t)=='table' then t=t.text end
      if type(t)~='string' and type(cell.properties)=='table' then t=cell.properties.text end
      if type(t)=='table' then t=t.text end
      return type(t)=='string' and t or ''
    end
    for _,frame in ipairs(frames) do
      for _,w in ipairs(frame.content) do
        if type(w)=='table' and w.type=='table' and type(w.rows)=='table' then
          local p=w.properties or {}
          local gtr=GetTopRow or env.GetTopRow
          local top=(w.id and tonumber(gtr and select(2,pcall(gtr,w.id)))) or 1
          local tx=(tonumber(frame.properties.x) or 0)+(tonumber(p.x) or 0)
          local tw=tonumber(p.width) or 0
          local y=(tonumber(frame.properties.y) or 0)+(tonumber(p.y) or 0)
          local cols=tonumber(w.numcols or p.numcols) or #(w.rows[1] or {})
          local widths=w.colwidths or p.colwidths or {}
          local function colx(c,span)
            local known,unknown=0,0
            for i=1,cols do
              local cw=widths[i];cw=type(cw)=='table' and tonumber(cw.width) or tonumber(cw)
              if cw then known=known+cw else unknown=unknown+1 end
            end
            local rest=unknown>0 and math.max(0,tw-known)/unknown or 0
            local x,from,to=tx,0,0
            for i=1,cols do
              local cw=widths[i];cw=type(cw)=='table' and tonumber(cw.width) or tonumber(cw) or rest
              if i==c then from=x end
              x=x+cw
              if i==c+math.max(1,span)-1 then to=x end
            end
            return to>from and (from+to)/2 or tx+tw/2
          end
          local group,fixed=nil,0
          for i,row in ipairs(w.rows) do
            local rp=row.properties or {}
            local shown=rp.fixed or i>=top+fixed
            if rp.fixed then fixed=i end
            if shown then
              if (row.group or 0)~=(group or 0) then y=y+((group or 0)~=0 and co or 0)+((row.group or 0)~=0 and co or 0);group=row.group end
              local okh,h=pcall(function() return row:getHeight() end)
              h=okh and tonumber(h) or 0
              local cy=y+(tonumber(rp.paddingTop) or 0)+h/2
              local index=tonumber(row.index) or i
              local name=w.id==m.defaulttable and (names[index] or names[i])
              if name and want~='' and not travel and name:lower():find(want,1,true) then
                travel=true
                out=out..' row='..index..' name='..(name:gsub('%s+','_'))..' rx='..n(tx+tw/2)..' ry='..n(cy)
              end
              for c=1,cols do
                local cell=row[c]
                if type(cell)=='table' and cell.type=='button' then
                  local t=text_of(cell)
                  local here={x=colx(c,tonumber(cell.colspan or (cell.properties or {}).colspan) or 1),y=cy,text=t}
                  if not (button and button.named) then button=here;button.named=t:lower():find('travel') and true or nil end
                end
              end
              y=y+h+(tonumber(rp.paddingTop) or 0)+(tonumber(rp.paddingBottom) or 0)+(rp.borderBelow~=false and env.Helper.borderSize or 0)
            end
          end
        end
      end
    end
    if want~='' and not travel then
      -- no geometry: the wanted row's index (want_row=: the test tool's layout of the menu places it) and every name
      local all,first={},nil
      for r,name in pairs(names) do
        all[#all+1]=r..':'..(name:gsub('%s+','_'))
        if name:lower():find(want,1,true) and (not first or r<first) then first=r end
      end
      table.sort(all)
      out=out..(first and ' want_row='..first or '')..' norow='..table.concat(all,',')
    end
    if button then out=out..' bx='..n(button.x)..' by='..n(button.y)..' btext='..(button.text:gsub('%s+','_'):sub(1,30)) end
    if #frames==0 then out=out..' keys='..table.concat(keys,','):sub(1,200) end
    return out..' frames='..#frames end
  -- {tick,'effect_distance',V}: this client's own "Effect distance" as the options menu's slider sets it
  -- (menu.callbackGfxEffectDistance: SetGfxQualityOption(0), SetEffectDistanceOption(V)), read back. A player's local
  -- setting, never captured: the simulation must not see it (determinism/attention/region_camera.h 'Effect distance').
  elseif op=='effect_distance' then call=function()
    SetGfxQualityOption(0);SetEffectDistanceOption(e[3])
    return string.format('effect_distance=%.2f',GetEffectDistanceOption()) end
  -- {tick,'gfx_quality',N}: this client's own "Preset" of the graphics as the options menu sets it (1 low to 4 ultra), and
  -- what it was before. X4 writes it into the profile's settings: a test puts the old one back.
  elseif op=='gfx_quality' then call=function()
    local before=GetGfxQualityOption();SetGfxQualityOption(e[3])
    return string.format('gfx_quality=%s was=%s',tostring(GetGfxQualityOption()),tostring(before)) end
  elseif op=='undock' then call=function() return ffi.string(tools.C.UndockPlayerShip(false)) end
  -- Read only: X4's answer to "may this client's player undock now" ({tick,'undock_check'}: 'granted', or why not,
  -- e.g. 'tradecomputerbusy' for some seconds after a docked trade), as the dock menu asks before it offers the button.
  elseif op=='undock_check' then call=function() return ffi.string(tools.C.UndockPlayerShip(true)) end
  elseif op=='wgroup' then call=function() return tools.C.SetDefensibleActiveWeaponGroup(tools.slot_id(tools.own_slot),e[3]==1,e[4]) end
  elseif op=='wkey' then call=function() return tools.gate.pilot_stock_inject('action',e[3],0) end
  -- The spacesuit's bomb launcher as a person sets it in the suit's ship menu (menu_docked.lua's weapon rows): this
  -- client's own suit ({tick,'suit_launcher'[,GROUP[,AMMO]]}): the launcher into primary group GROUP (4) and that group
  -- the active one (SetWeaponGroup, SetDefensibleActiveWeaponGroup), its bombs AMMO (the EMP bomb's macro,
  -- SetAmmoOfWeapon): the UI replay's weapons family, replayed in the player's scope. Answers the launcher, the group,
  -- the ammunition and how many bombs of it the player holds. {tick,'bombs_look'[,METRES]} (read only): the bombs (class
  -- bomb) within METRES (500) of this client's player, by owner: how many and the nearest's distance.
  -- {tick,'suit_weapon',MACRO[,GROUP]}: this client's own suit (scoped) puts its weapon whose macro holds MACRO into primary
  -- group GROUP (1) and makes that group the active one, as the suit's weapon menu does (the suitrepair action test: the
  -- repair laser, spacesuit_gen_repairweapon_01_macro). Read back: the weapon, its group, the active one.
  elseif op=='suit_weapon' then call=function()
    for _,line in ipairs({'size_t GetNumUpgradeSlots(UniverseID destructibleid, const char* macroname, const char* upgradetypename);',
      'UniverseID GetUpgradeSlotCurrentComponent(UniverseID destructibleid, const char* upgradetypename, size_t slot);',
      'void SetDefensibleActiveWeaponGroup(UniverseID defensibleid, bool primary, uint32_t groupidx);',
      'void SetWeaponGroup(UniverseID defensibleid, UniverseID weaponid, bool primary, uint32_t groupidx, bool value);',
      'uint32_t GetDefensibleActiveWeaponGroup(UniverseID defensibleid, bool primary);'}) do pcall(ffi.cdef,line) end
    local C,env=tools.C,tools.env
    local suit=C.GetPlayerOccupiedShipID()
    if suit==0 then return 'no_suit' end
    local found
    for i=1,tonumber(C.GetNumUpgradeSlots(suit,'','weapon')) or 0 do
     local w=C.GetUpgradeSlotCurrentComponent(suit,'weapon',i)
     if w~=0 then
      local ok,m=pcall(function() return env.GetComponentData(env.ConvertStringToLuaID((tostring(w):gsub('ULL$',''))),'macro') end)
      if ok and type(m)=='string' and m:find(e[3],1,true) then found=w end
     end
    end
    if not found then return 'no_weapon' end
    local group=e[4] or 1
    C.SetWeaponGroup(suit,found,true,group,true)
    C.SetDefensibleActiveWeaponGroup(suit,true,group)
    return 'weapon='..(tostring(found):gsub('ULL$',''))..' group='..group..' active='..tonumber(C.GetDefensibleActiveWeaponGroup(suit,true)) end
  elseif op=='suit_launcher' then call=function()
    for _,line in ipairs({'size_t GetNumUpgradeSlots(UniverseID destructibleid, const char* macroname, const char* upgradetypename);',
      'UniverseID GetUpgradeSlotCurrentComponent(UniverseID destructibleid, const char* upgradetypename, size_t slot);',
      'void SetDefensibleActiveWeaponGroup(UniverseID defensibleid, bool primary, uint32_t groupidx);',
      'void SetWeaponGroup(UniverseID defensibleid, UniverseID weaponid, bool primary, uint32_t groupidx, bool value);',
      'const char* GetCurrentAmmoOfWeapon(UniverseID weaponid);','bool SetAmmoOfWeapon(UniverseID weaponid, const char* newammomacro);',
      'bool IsComponentClass(UniverseID componentid, const char* classname);'}) do pcall(ffi.cdef,line) end
    local C=tools.C
    local suit=C.GetPlayerOccupiedShipID()
    if suit==0 then return 'no_suit' end
    local launcher
    for i=1,tonumber(C.GetNumUpgradeSlots(suit,'','weapon')) do
     local w=C.GetUpgradeSlotCurrentComponent(suit,'weapon',i)
     if w~=0 and C.IsComponentClass(w,'bomblauncher') then launcher=w end
    end
    if not launcher then return 'no_launcher' end
    local group,ammo=e[3] or 4,e[4] or 'bomb_player_limpet_emp_01_mk1_macro'
    C.SetWeaponGroup(suit,launcher,true,group,true)
    C.SetDefensibleActiveWeaponGroup(suit,true,group)
    local set=C.SetAmmoOfWeapon(launcher,ammo)
    local item=(tools.env.GetPlayerInventory() or {})[(ammo:gsub('_macro$',''))]
    return 'launcher='..(tostring(launcher):gsub('ULL$',''))..' group='..group..' set='..tostring(set)..' ammo='..ffi.string(C.GetCurrentAmmoOfWeapon(launcher))..
           ' held='..tostring(item and item.amount or 0) end
  elseif op=='bombs_look' then call=function()
    pcall(ffi.cdef,'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);')
    local env,C=tools.env,tools.C
    local me=C.GetPlayerOccupiedShipID()
    if me==0 then me=C.GetPlayerID() end
    local melua=env.ConvertStringToLuaID(tostring(me))
    local sector=melua and env.GetContextByClass(melua,'sector',false)
    if not sector then return 'sector=none' end
    local parts,total,nearest={},0,nil
    for _,owner in ipairs({'player','ownerless','xenon'}) do
     local ok,objects=pcall(env.GetContainedObjectsByOwner,owner,sector)
     local n=0
     for _,obj in ipairs(ok and objects or {}) do
      local id=env.ConvertIDTo64Bit(obj)
      if C.IsComponentClass(id,'bomb') then
       local d=C.GetDistanceBetween(id,me)
       if d<=(e[3] or 500) then n=n+1;nearest=math.min(nearest or d,d) end
      end
     end
     total=total+n;parts[#parts+1]=owner..'='..n
    end
    return string.format('bombs=%d nearest=%s %s',total,nearest and string.format('%.0f',nearest) or '-',table.concat(parts,' ')) end
  -- Guidance as the map's and the interact menu's "Set guidance" / "End guidance": the client's own, never captured
  -- (determinism/creation/guidance_local.h keeps what it runs in the simulation on local IDs with native_gate_guidance_local).
  elseif op=='guidance_slot' then call=function() tools.C.SetGuidance(tools.slot_id(e[3]),ffi.new('UIPosRot'));return 'ffi' end
  elseif op=='guidance_end' then call=function() tools.C.EndGuidance();return 'ffi' end
  -- Missiles: the secondary trigger held (1) or released (0), carried by this client's record.
  elseif op=='missile' then call=function() return tools.gate.ui_replay_missile_hold(e[3]) end
  -- {tick,'bomb_script',1|0}: test only, this client's captures without a camera pick take its soft target as the bomb
  -- launcher's pick (players/slots/pilot_bomb.h gate.pilot_bomb_script; a window without the focus has no cursor, so X4 picks nothing).
  elseif op=='bomb_script' then call=function() return tools.gate.pilot_bomb_script((e[3]==1 or e[3]==true) and 1 or 0) end
  -- The queue editor as the map's rows call it: a create, its parameter and the enable in one Lua call, a move, a removal.
  elseif op=='q_move' then call=function()
    local id=tools.saved_id(e[3]);local idx=tools.C.CreateOrder(id,'MoveWait',false)
    if idx>0 then tools.env.SetOrderParam(tools.saved_lua(e[3]),idx,1,nil,{tools.saved_lua(e[4]),{e[5],e[6],e[7]}});tools.C.EnableOrder(id,idx) end
    return idx end
  -- {tick,'q_dock',ship,station}: DockAndWait at the station, as the map's "Dock at" (create + destination + enable); the
  -- ship's own pilot docks it (a player-flown ship once its autopilot follows the queue: ap_toggle).
  elseif op=='q_dock' then call=function()
    local id=tools.saved_id(e[3]);local idx=tools.C.CreateOrder(id,'DockAndWait',false)
    if idx>0 then tools.env.SetOrderParam(tools.saved_lua(e[3]),idx,1,nil,tools.saved_lua(e[4]));tools.C.EnableOrder(id,idx) end
    return idx end
  elseif op=='q_wait' then call=function()
    local id=tools.saved_id(e[3]);local idx=tools.C.CreateOrder(id,'Wait',false)
    if idx>0 then tools.C.EnableOrder(id,idx) end
    return idx end
  elseif op=='q_adjust' then call=function() return tools.C.AdjustOrder(tools.saved_id(e[3]),e[4],e[5],true,false,false) end
  elseif op=='q_remove' then call=function() return tools.C.RemoveOrder(tools.saved_id(e[3]),e[4],false,false) end
  -- Test only, the map's order failure rows of a ship (a saved ID): {tick,'q_failures',SHIP}: read only (K.order_failures);
  -- {tick,'q_failure_remove',SHIP[,ID|'default']}: that row's X as the map's own handler calls it: RemoveOrderFailure of
  -- failure ID (without one: the first listed), 'default': the failed behaviour's X (RemoveDefaultOrderFailure). Answers
  -- what was removed and the ship's failures after it.
  elseif op=='q_failures' then call=function() return K.order_failures(tools,tools.saved_id(e[3])) end
  -- Test only, coordination points (K.sync_point_op): {tick,'sync_set',SHIP,PLACE,POINT}, 'sync_remove',SHIP,PLACE[,POINT],
  -- 'sync_release',POINT, 'sync_release_order',SHIP,PLACE[,POINT], 'sync_auto',POINT,ALL,ANY,
  -- 'sync_auto_order',SHIP,PLACE,ALL,ANY[,POINT], 'sync_info',SHIP,PLACE and 'sync_state',POINT (read only); a POINT is
  -- named in the answer.
  elseif tostring(op):find('^sync_') then call=function() return K.sync_point_op(tools,e) end
  elseif op=='q_failure_remove' then call=function()
    local id=tools.saved_id(e[3])
    K.order_failure_types()
    if e[4]=='default' then tools.C.RemoveDefaultOrderFailure(id);return 'removed=default '..K.order_failures(tools,id) end
    local which=e[4]
    if which==nil then local first=K.order_failure_list(tools,id)[1];which=first and first.id end
    if which==nil then return 'removed=none '..K.order_failures(tools,id) end
    tools.C.RemoveOrderFailure(id,which)
    return 'removed='..which..' '..K.order_failures(tools,id) end
  elseif op=='clear' then call=function() return tools.C.RemoveAllOrders2(tools.saved_id(e[3]),false,false) end
  elseif op=='attack' then call=function() return tools.env.CreateOrder(tools.saved_lua(e[3]),'Attack',{primarytarget=tools.saved_lua(e[4])},false,false,false,nil,nil,nil,true) end
  elseif op=='move' then call=function() return tools.env.CreateOrder(tools.saved_lua(e[3]),'MoveWait',{destination={tools.saved_lua(e[4]),{e[5],e[6],e[7]}}},false,false,false,nil,nil,nil,true) end
  elseif op=='dock' then call=function() return tools.env.CreateOrder(tools.saved_lua(e[3]),'DockAndWait',{destination=tools.saved_lua(e[4])},false,false,false) end
  -- More orders for a `player` ship (a saved ID), as the stock menus give them:
  --  {tick,'explore',ship,sector[,x,y,z]}: the interact menu's "Explore" on a sector (menu.orderExplore).
  --  {tick,'q_patrol',ship,sector}: the map's order row "Patrol": the new order, its space, the start (buttonNewOrder,
  --    the parameter's set, buttonStartOrders).
  --  {tick,'behaviour',ship,orderdef[,space]}: the map's behaviour page: a new default order and its first parameter
  --    (buttonNewOrder with default, the parameter's set); {tick,'behaviour_confirm',ship}: its Confirm
  --    (buttonDefaultOrderConfirm: ResetOrderLoop, EnablePlannedDefaultOrder), a click later as a person's is.
  elseif op=='explore' then call=function()
    local sector=tools.saved_lua(e[4])
    return tools.env.CreateOrder(tools.saved_lua(e[3]),'Explore',{targetspace=sector,destination={sector,{e[5] or 0,e[6] or 0,e[7] or 0}}},false,false,false,nil,nil,nil,true) end
  elseif op=='q_patrol' then call=function()
    local id=tools.saved_id(e[3]);local idx=tools.C.CreateOrder(id,'Patrol',false)
    if idx>0 then tools.env.SetOrderParam(tools.saved_lua(e[3]),idx,1,nil,tools.saved_lua(e[4]));tools.C.EnableOrder(id,idx) end
    return idx end
  elseif op=='behaviour' then call=function()
    local id=tools.saved_id(e[3])
    local idx=tools.C.CreateOrder(id,e[4],true)
    if e[5] then tools.env.SetOrderParam(tools.saved_lua(e[3]),'planneddefault',1,nil,tools.saved_lua(e[5])) end
    return tostring(idx) end
  -- {tick,'behaviour_param',ship,INDEX,VALUE}: one parameter of the planned default order as the behaviour page sets it
  -- (SetOrderParam on 'planneddefault'; a list parameter takes one more entry per call). VALUE: a number, a string (a
  -- ware), a boolean, or {'id',SAVED} for an object or a space.
  elseif op=='behaviour_param' then call=function()
    local v=e[5]
    if type(v)=='table' then v=tools.saved_lua(v[2]) end
    tools.env.SetOrderParam(tools.saved_lua(e[3]),'planneddefault',e[4],nil,v);return 'lua' end
  -- {tick,'behaviour_loop',ship}: the behaviour page's "Repeat orders" and its Confirm (buttonNewOrder('loop'), then
  -- buttonDefaultOrderConfirm's loop branch: RemoveAllOrders, a default Wait, EnablePlannedDefaultOrder, SetOrderLoop).
  -- {tick,'trade_loop_order',ship,KIND,station,WARE,AMOUNT[,PRICE]}: the trade menu's Confirm in its loop mode
  -- (menu.buttonConfirmTradeLoop): KIND SingleBuy or SingleSell, AMOUNT what the hold is to end with (0 for a sale),
  -- PRICE the threshold in credits (default: the ware's top price to buy, its bottom price to sell).
  elseif op=='behaviour_loop' then call=function()
    for _,line in ipairs({'void RemoveAllOrders(UniverseID controllableid);','bool EnablePlannedDefaultOrder(UniverseID controllableid, bool checkonly);',
      'bool SetOrderLoop(UniverseID controllableid, size_t orderidx, bool checkonly);'}) do pcall(ffi.cdef,line) end
    local id=tools.saved_id(e[3])
    tools.C.RemoveAllOrders(id)
    tools.C.CreateOrder(id,'Wait',true)
    tools.C.EnablePlannedDefaultOrder(id,false)
    return 'loop='..tostring(tools.C.SetOrderLoop(id,0,false)) end
  elseif op=='trade_loop_order' then call=function()
    local id,lua=tools.saved_id(e[3]),tools.saved_lua(e[3])
    local price=e[8] or tools.env.GetWareData(e[6],e[4]=='SingleBuy' and 'maxprice' or 'minprice')
    local idx=tools.C.CreateOrder(id,e[4],false)
    if idx>0 then
     tools.env.SetOrderParam(lua,idx,1,nil,e[6])
     tools.env.SetOrderParam(lua,idx,4,nil,tools.saved_lua(e[5]))
     tools.env.SetOrderParam(lua,idx,5,nil,e[7])
     tools.env.SetOrderParam(lua,idx,7,nil,price*100)
     tools.C.EnableOrder(id,idx)
    end
    return 'order='..tostring(idx)..' price='..tostring(price) end
  elseif op=='behaviour_confirm' then call=function()
    for _,line in ipairs({'void ResetOrderLoop(UniverseID controllableid);','bool EnablePlannedDefaultOrder(UniverseID controllableid, bool checkonly);'}) do pcall(ffi.cdef,line) end
    local id=tools.saved_id(e[3])
    tools.C.ResetOrderLoop(id)
    return tostring(tools.C.EnablePlannedDefaultOrder(id,false)) end
  -- {tick,'move_by',ship,sector,dx,dy,dz}: the interact menu's "Fly to" (menu.orderMoveWait) on a place of the ship's
  -- sector that far from where the ship is now; the place is kept for {tick,'ship_arrived',ship,metres} (read only:
  -- 'near=true|false distance=N').
  elseif op=='move_by' then call=function()
    local p=tools.C.GetObjectPositionInSector(tools.saved_id(e[3]))
    local x,y,z=p.x+(e[5] or 0),p.y+(e[6] or 0),p.z+(e[7] or 0)
    tools.move_targets=tools.move_targets or {}
    tools.move_targets[e[3]]={x,y,z}
    local idx=tools.env.CreateOrder(tools.saved_lua(e[3]),'MoveWait',{destination={tools.saved_lua(e[4]),{x,y,z}}},false,false,false,nil,nil,nil,true)
    return string.format('order=%s from=%.0f/%.0f/%.0f to=%.0f/%.0f/%.0f',tostring(idx),p.x,p.y,p.z,x,y,z) end
  elseif op=='ship_arrived' then call=function()
    local target=assert(tools.move_targets and tools.move_targets[e[3]],'ui replay script: no move_by for that ship yet')
    local p=tools.C.GetObjectPositionInSector(tools.saved_id(e[3]))
    local d=math.sqrt((p.x-target[1])^2+(p.y-target[2])^2+(p.z-target[3])^2)
    return string.format('near=%s distance=%.0f',tostring(d<=(e[4] or 1000)),d) end
  -- The stock menus by their own handlers, where a person's click arrives (a button's onClick names a function of its
  -- menu's table; Menus holds the tables). Whatever the session put in a handler's place runs too (the order block's
  -- refusal answers 0), so a click that is refused to a person is refused here.
  --  {tick,'menu_call',MENU,FUNCTION[,arg...]}: that handler, e.g. 'DockedMenu','buttonTrade',false (the dock menu's
  --    "Trade with station"), 'DockedMenu','buttonUndock'. Answers 'called', 'called answer=0' (the block's refusal:
  --    'blocked'), or what failed. An argument 'saved:ID' is a saved object, as the map's 'addSelectedComponent' takes one.
  --  {tick,'menu_look',MENU}: read only: on screen or not, its mode, its context menu's mode; for the map's trade
  --    context also the trading ship, the trade computer flag and the amounts set.
  --  {tick,'trade_menu_amount',WARE,AMOUNT[,'mission']}: the open trade menu's amount slider of that ware's row, AMOUNT units into
  --    the ship (negative: out of it): menu.orderAmountHelper with the station's offer, as the slider's handler calls.
  elseif op=='menu_call' then call=function()
    local menu=tools.menu(e[3])
    if not menu then return 'no_menu' end
    if type(menu[e[4]])~='function' then return 'no_function' end
    local args={unpack(e,5,#e)}
    for i,arg in ipairs(args) do if type(arg)=='string' and arg:match('^saved:') then args[i]=tools.saved_id(arg:sub(7)) end end
    local answer=menu[e[4]](unpack(args,1,#e-4))
    if answer==0 then return 'blocked answer=0' end
    return 'called'..(answer~=nil and ' answer='..tostring(answer) or '') end
  -- {tick,'frame_click',MENU,FRAME[,N]}: the Nth button of a frame the menu holds (its field, e.g. 'MapMenu',
  -- 'contextFrame': what a mod draws there has no name of its own), run by its own handler as a click runs it; without N
  -- read only: 'buttons=N' and their words. A button that is greyed out is counted and not run ('off').
  elseif op=='frame_click' then call=function()
    local menu=tools.menu(e[3])
    local frame=menu and menu[e[4]]
    if type(frame)~='table' or type(frame.content)~='table' then return 'no_frame' end
    local n,words=0,{}
    for _,w in ipairs(frame.content) do
     for _,row in ipairs(w.type=='table' and w.rows or {}) do
      for i=1,#row do
       local cell=row[i]
       local run=type(cell)=='table' and cell.type=='button' and cell.handlers and cell.handlers.onClick
       if run or type(cell)=='table' and cell.type=='button' then
        n=n+1
        local p=cell.properties or {}
        local off=p.active==false or type(run)~='function'
        local text=type(p.text)=='table' and p.text.text or p.text
        words[#words+1]=n..(off and ':off:' or ':')..tostring(text):gsub('[%c%s]+','_'):sub(1,48)
        if n==e[5] then
         if off then return 'off '..words[#words] end
         local ok,why=pcall(run)
         return 'clicked '..words[#words]..(ok and '' or ' error='..tostring(why))
        end
       end
      end
     end
    end
    return 'buttons='..n..' '..table.concat(words,' ') end
  -- {tick,'trade_menu_open',STATION}: the trade menu for the station this client's player is docked at: the dock menu's
  -- "Trade with station" button when that menu is on screen ('via=dock_menu'); when it is not, the menu that button
  -- opens, opened the same way ('via=open_menu').
  elseif op=='trade_menu_open' then call=function()
    local dock=tools.menu('DockedMenu')
    if dock and dock.shown and type(dock.buttonTrade)=='function' then dock.buttonTrade(false);return 'via=dock_menu' end
    tools.env.OpenMenu('MapMenu',{0,0,true,nil,nil,'tradecontext',{tools.saved_lua(e[3]),nil,false}},nil)
    return 'via=open_menu dock_menu='..tostring(dock and dock.shown and true or false) end
  -- {tick,'menu_open',MENU[,MODE]}: that stock menu on this client's screen as its hotkey opens it (OpenMenu with the plain
  -- parameter; 'MapMenu': the map); MODE: the page the stock buttons open it on (the parameter's third value, e.g.
  -- 'PlayerInfoMenu','empire'); {tick,'menu_close',MENU}: closed as Escape closes it (Helper.closeMenu).
  elseif op=='menu_open' then call=function() tools.env.OpenMenu(e[3],{0,0,e[4]==nil and true or e[4]},nil);return 'opened' end
  -- {tick,'menus_shown'}: read only: the names of the menus on this client's screen ('none': no menu), e.g. what a key
  -- posted to this client's window opened.
  elseif op=='menus_shown' then call=function()
    local names={}
    for _,menu in ipairs(tools.env.Menus or {}) do
     if type(menu)=='table' and menu.shown then names[#names+1]=tostring(menu.name) end
    end
    return 'shown='..(#names>0 and table.concat(names,',') or 'none')..' ' end
  -- {tick,'map_focus',K}: this client's open map focuses slot K's ship, as a double-click on it in the map or in its object
  -- list does (menu_map.lua: C.SetFocusMapComponent(holomap, component, true)): the map then follows that ship. K may be
  -- any object an interact_do takes (a saved ID, 'start:K').
  elseif op=='map_focus' then call=function()
    local menu=tools.menu('MapMenu')
    if not (menu and menu.holomap and menu.holomap~=0) then return 'no_map' end
    tools.C.SetFocusMapComponent(menu.holomap,type(e[3])=='number' and tools.slot_id(e[3]) or K.tp_target(tools,e[3]),true)
    return 'focused' end
  -- {tick,'mouse_at','right'|'move'|'wheel',FX,FY[,N]} / {tick,'mouse_at','left',TYPE,TEXT}: read only, for a click by a
  -- real pointer: the place on this client's screen as fractions of it. 'left': the middle of the open interact menu's row
  -- whose entry is of TYPE and holds TEXT. A tool outside the game reads the row and does it; the game itself does nothing.
  elseif op=='mouse_at' then call=function() return K.mouse_at(tools,e[3],e[4],e[5],e[6]) end
  -- {tick,'hint_look'}: read only: X4's help text queue on this client (helptext.lua's __CORE_HELPTEXT_QUEUE): how many
  -- hints wait, and the one in front (its text id, duration, the start of its text); 'none': no hint on the screen.
  elseif op=='hint_look' then call=function()
    local queue=tools.env.__CORE_HELPTEXT_QUEUE
    if type(queue)~='table' or #queue==0 then return 'hints=none ' end
    local h=queue[1]
    local text=type(h.texts)=='table' and h.texts[1] or h.text
    text=tostring(text or ''):sub(1,80):gsub('[%s,;=]','_')
    return string.format('hints=%d id=%s duration=%s multi=%s text=%s ',#queue,tostring(h.textid or (type(h.textids)=='table' and h.textids[1]) or '-'),
                         tostring(h.duration),tostring(type(h.texts)=='table'),text) end
  elseif op=='menu_close' then call=function()
    local menu=tools.menu(e[3])
    if not menu then return 'no_menu' end
    tools.env.Helper.closeMenu(menu,'close')
    if type(menu.cleanup)=='function' then menu.cleanup() end
    return 'closed' end
  -- {tick,'map_look',SAVED_ID,METRES}: this client's open map: its camera on that object (a ship, a station), METRES away
  -- (the map's own focus and zoom; from contrib/ferrite-117-four).
  elseif op=='map_look' then call=function()
    local menu=tools.menu('MapMenu')
    if not menu or not menu.holomap or menu.holomap==0 then return 'no_map' end
    if menu.contextMenuMode and menu.closeContextMenu then pcall(menu.closeContextMenu) end
    for _,line in ipairs({'void SetFocusMapComponent(UniverseID holomapid, UniverseID componentid, bool resetplayerpan);',
      'void SetMapTargetDistance(UniverseID holomapid, float distance);'}) do pcall(ffi.cdef,line) end
    local id=tools.saved_id(e[3])
    if not id then return 'no_object' end
    tools.C.SetFocusMapComponent(menu.holomap,id,true)
    tools.C.SetMapTargetDistance(menu.holomap,tonumber(e[4]) or 20000)
    return 'look='..tostring(e[3])..' distance='..tostring(tonumber(e[4]) or 20000) end
  -- {tick,'menu_back',MENU}: Back out of that stock menu as its last Back does (Helper.closeMenu 'back': to the menu it
  --   was opened from, when it has that return record). Answers 'back to=NAME' or 'back to=-'.
  elseif op=='menu_back' then call=function()
    local menu=tools.menu(e[3])
    if not menu then return 'no_menu' end
    local to=type(menu.param2)=='table' and type(menu.param2[1])=='string' and menu.param2[1] or '-'
    tools.env.Helper.closeMenu(menu,'back')
    if type(menu.cleanup)=='function' then menu.cleanup() end
    return 'back to='..to end
  -- {tick,'toplevel_tab',ID[,MENU[,NORETURN]]}: a click on entry ID of the HUD's top level bar ('cockpit' = Ship
  --   Interactions, 'docked', 'map', 'playerinfo', ...) in that open menu (default the HUD's own TopLevelMenu): the
  --   button's onClick, Helper.scrollTopLevelInternal(menu, index, nil, NORETURN) (the map's tabs pass true), when the
  --   bar offers the entry (Helper.checkTopLevelConditions). Answers 'pressed opens=MENU', 'not_offered', 'no_entry',
  --   'not_shown'. Runs in the presentation scope, as a click.
  elseif op=='toplevel_tab' then call=function()
    local H=tools.env.Helper
    local menu=tools.menu(e[4] or 'TopLevelMenu')
    if not menu or not menu.shown then return 'not_shown' end
    for i,entry in ipairs(H.topLevelMenus or {}) do
     if entry.id==e[3] then
      if not H.checkTopLevelConditions(entry) then return 'not_offered' end
      H.scrollTopLevelInternal(menu,i,nil,e[5] or nil)
      return 'pressed opens='..tostring(entry.menu)
     end
    end
    return 'no_entry' end
  elseif op=='menu_look' then call=function()
    local menu=tools.menu(e[3])
    if not menu then return 'no_menu' end
    local c=type(menu.contextMenuData)=='table' and menu.contextMenuData or {}
    local parts={'shown='..tostring(menu.shown and true or false),'mode='..tostring(menu.mode),'context='..tostring(menu.contextMenuMode)}
    -- the dock menu's ship (Ship Interactions: the occupied ship it was opened for) and whether it is this client's slot's
    if menu.name=='DockedMenu' and menu.shown and menu.currentplayership~=nil then
     local ship=(tostring(menu.currentplayership):gsub('ULL$',''))
     local own=tools.gate and tools.gate.pilot_ship and tools.gate.pilot_ship(tools.own_slot or 1)
     parts[#parts+1]='ship='..ship..' own='..tostring(own~=nil and ship==string.format('%.0f',own))
    end
    if menu.contextMenuMode=='trade' then
     local orders={}
     for id,amount in pairs(type(c.orders)=='table' and c.orders or {}) do if amount~=0 then orders[#orders+1]=tostring(amount) end end
     table.sort(orders)
     parts[#parts+1]='ship='..(tostring(c.currentShip):gsub('ULL$',''))..' immediate='..tostring(c.immediate)..' amounts='..(#orders>0 and table.concat(orders,',') or '-')
    end
    return table.concat(parts,' ') end
  elseif op=='trade_menu_amount' then call=function()
    local menu=tools.menu('MapMenu')
    if not menu or menu.contextMenuMode~='trade' or type(menu.contextMenuData)~='table' then return 'no_trade_menu' end
    local station=tools.env.ConvertStringToLuaID((tostring(menu.contextMenuData.component):gsub('ULL$','')))
    local sell,buy
    for _,td in ipairs(tools.env.GetTradeList(station) or {}) do
     if td.ware==e[3] and (td.ismissionoffer and true or false)==(e[5]=='mission') then
      if td.isselloffer then sell=sell or td.id elseif td.isbuyoffer then buy=buy or td.id end
     end
    end
    if e[4]>0 and not sell then return 'no_sell_offer' end
    if e[4]<0 and not buy then return 'no_buy_offer' end
    menu.orderAmountHelper(sell,buy,-e[4])
    return 'set' end
  -- {tick,'build',OP,...}: a script op of the build and assets families (native_gate_ui_build_core.lua K.script: buy,
  -- refit, exchange, plot, ...), run through that core's session as its own script runs it, so a chain can hold one.
  elseif op=='build' then call=function()
    local b=assert(tools.build,'ui replay script: the build family is not armed')
    local entry={0}
    for i=3,#e do entry[#entry+1]=e[i] end
    return b.script({entry},0,b.tools)[0][1].call(b.session) end
  -- Read only: {tick,'fleet_look'}: the player faction's ships; {tick,'build_look',STATION}: the player's build tasks at
  -- a shipyard or wharf; {tick,'fit_look',SHIP}: a ship's fitted engines, shields, weapons, turrets and thruster.
  elseif op=='fleet_look' then call=function() return tools.fleet_look() end
  elseif op=='build_look' then call=function() return tools.build_look(e[3]) end
  elseif op=='fit_look' then call=function() return tools.fit_look(e[3]) end
  -- Read only: {tick,'menu_entry',MENU,FUNCTION}: whether a person's click on that stock menu entry is offered in this
  -- session (tools.menu_entry: 'open why=...' or 'blocked'), e.g. 'MapMenu','buttonConfirmTrade'.
  elseif op=='menu_entry' then call=function() return tools.menu_entry(e[3],e[4])..' entry='..tostring(e[3])..'.'..tostring(e[4]) end
  -- Another player's ship in the menus (K.other_ship_menus; tools/dev/action_tests.py other_ship_menus), in this client's
  -- presentation scope (K.SCOPED) as a person's click runs:
  --  {tick,'interact_on',SHIP[,{SELECTED,...}]}: the interact menu on SHIP (a slot number or a saved ID) as the map's right
  --    click opens it (Helper.openInteractMenu, the map's selection: SELECTED slot numbers or saved IDs, or none).
  --  {tick,'interact_rows'}: read only: the open interact menu's entries, 'rows=N greyed=G' and section/type:grey|off|open
  --    of each (grey: inactive with K.OTHER_SHIP_TEXT; off: inactive for X4's own reason).
  --  {tick,'interact_click',TYPE}: the first entry of that type run by its own handler, as a click on it would run it,
  --    greyed out or not: the replay's refusals must leave the world as it was. 'clicked active=...' or 'none'.
  elseif op=='interact_on' then call=function()
    local map,helper=tools.menu('MapMenu'),tools.env.Helper
    if not map or not map.shown then return 'map_not_shown' end
    if type(helper)~='table' or type(helper.openInteractMenu)~='function' then return 'no_helper' end
    local selected={}
    for _,ref in ipairs(e[4] or {}) do selected[#selected+1]=tools.ship_id(ref) end
    local ok,why=pcall(helper.openInteractMenu,map,{component=tools.ship_id(e[3]),playerships=selected,otherobjects={},playerdeployables={},componentmissions={}})
    return ok and 'opened selected='..#selected or 'failed '..tostring(why) end
  elseif op=='interact_rows' then call=function()
    local menu=tools.menu('InteractMenu')
    if not menu or type(menu.actions)~='table' then return 'no_menu' end
    local rows,greyed,parts,sections=0,0,{},{}
    for section in pairs(menu.actions) do sections[#sections+1]=section end
    table.sort(sections)
    for _,section in ipairs(sections) do
     for _,entry in ipairs(menu.actions[section]) do
      rows=rows+1
      local grey=entry.active==false and type(entry.mouseOverText)=='string' and entry.mouseOverText:find(K.OTHER_SHIP_TEXT,1,true)~=nil
      if grey then greyed=greyed+1 end
      if #parts<40 then parts[#parts+1]=section..'/'..tostring(entry.type or '-')..':'..(grey and 'grey' or entry.active==false and 'off' or 'open') end
     end
    end
    return 'rows='..rows..' greyed='..greyed..(#parts>0 and ' '..table.concat(parts,',') or '') end
  --  {tick,'interact_do',SHIP,TYPE[,TEXT[,N]]}: interact_on SHIP and, in the same call, the first entry of TYPE (whose text
  --    holds TEXT; the Nth of them) run by its own handler
  --    (the stock menu closes itself once the mouse is outside its box, which a test's cursor is: a person clicks inside).
  --    'opened rows=N <type>:open|off|grey clicked' or '... none'.
  elseif op=='interact_do' then call=function()
    local map,helper=tools.menu('MapMenu'),tools.env.Helper
    if not map or not map.shown then return 'map_not_shown' end
    local ok,why=pcall(helper.openInteractMenu,map,{component=K.tp_target(tools,e[3]),playerships={},otherobjects={},playerdeployables={},componentmissions={}})
    if not ok then return 'failed '..tostring(why) end
    local menu=tools.menu('InteractMenu')
    if not menu or type(menu.actions)~='table' then return 'no_menu' end
    local rows,found,left=0,nil,e[6] or 1
    for _,list in pairs(menu.actions) do
     for _,entry in ipairs(list) do
      rows=rows+1
      if not found and entry.type==e[4] and type(entry.script)=='function' and (e[5]==nil or tostring(entry.text):find(e[5],1,true)) then
       left=left-1
       if left==0 then found=entry end
      end
     end
    end
    if not found then return 'opened rows='..rows..' '..tostring(e[4])..':none' end
    local state=found.active==false and (type(found.mouseOverText)=='string' and found.mouseOverText:find(K.OTHER_SHIP_TEXT,1,true) and 'grey' or 'off') or 'open'
    local text=type(found.mouseOverText)=='string' and found.mouseOverText:gsub('%s+',' '):sub(1,60) or ''
    local ran,err=pcall(found.script)
    return 'opened rows='..rows..' '..tostring(e[4])..':'..state..' clicked'..(ran and '' or ' error='..tostring(err))..(state~='open' and ' text='..text or '') end
  elseif op=='interact_click' then call=function()
    local menu=tools.menu('InteractMenu')
    if not menu or type(menu.actions)~='table' then return 'no_menu' end
    for _,list in pairs(menu.actions) do
     for _,entry in ipairs(list) do
      if entry.type==e[3] and type(entry.script)=='function' then
       local ok,why=pcall(entry.script)
       return 'clicked active='..tostring(entry.active)..(ok and '' or ' error='..tostring(why))
      end
     end
    end
    return 'none' end
  -- The interact menu on this client's soft target as a person opens it in flight (action test commcancel):
  --  {tick,'interact_enter'}: X4's EnterInteractMenu export, what the target system's click on the soft target's element
  --    calls; the interact key's action reaches the same function through the UI controller. It first ends a
  --    running conversation (presentation/ui/replay/conversation_cancel.h), then the menu opens on
  --    the soft target at the UI's next update. Answers the soft target it opens on ('target=0': none, no menu follows).
  --  {tick,'interact_look'}: read only: whether the interact menu is on this screen ('shown=true|false'), opened on its
  --    own or from another menu (Helper.interactMenuActive with the menu's component slot), and its component.
  elseif op=='interact_enter' then call=function()
    for _,line in ipairs({'void EnterInteractMenu(void);','typedef struct { UniverseID softtargetID; const char* softtargetConnectionName; uint32_t messageID; } SofttargetDetails2;',
      'SofttargetDetails2 GetSofttarget2(void);'}) do pcall(ffi.cdef,line) end
    local ok,target=pcall(function() return tools.C.GetSofttarget2().softtargetID end)
    tools.C.EnterInteractMenu()
    return 'pressed target='..(ok and (tostring(target):gsub('ULL$','')) or '?') end
  elseif op=='interact_look' then call=function()
    local menu,helper=tools.menu('InteractMenu'),tools.env.Helper
    if not menu then return 'shown=false no_menu' end
    local shown=menu.shown and true or (type(helper)=='table' and helper.interactMenuActive==true and menu.componentSlot~=nil) or false
    local ok,component=pcall(function() return menu.componentSlot.component end)
    return 'shown='..tostring(shown)..' component='..(ok and (tostring(component):gsub('ULL$','')) or 'none') end
  -- The map's orders page of a ship (its order queue and behaviour, menu_map.lua createOrderQueue) by the page's own
  -- handlers, as a person's clicks on it run them, in this client's presentation scope (K.SCOPED); the left panel:
  --  {tick,'map_orders',SHIP}: the page on SHIP (a slot number or a saved ID): the map opened on the ship's information
  --    (OpenMenu 'infomode') when it is not on screen ('opening': ask again), then its "Behaviour" tab
  --    (buttonInfoSubMode 'orderqueue'). Answers 'page=orderqueue object=ID' once it shows it.
  --  {tick,'map_page'}: read only: what the page shows and what the world holds: its object, planning mode, the shown
  --    behaviour, planned behaviour and its parameters (name:value), the shown queue; the ship's own default order, planned
  --    order, its default's parameters and queue length.
  --  {tick,'map_behaviour',ORDERDEF}: a new behaviour from the behaviour list (buttonNewOrder(ORDERDEF, true)).
  --  {tick,'map_param',ORDER,INDEX[,VALUE]}: the parameter's button (buttonSetOrderParam): ORDER 'default' (the behaviour the
  --    ship has) or 'planneddefault'; no VALUE opens its list (a sector's: the context menu of sectors); VALUE: a ware, a
  --    number, or {'id',SAVED} for a sector or an object.
  --  {tick,'map_context'}: read only: the open context menu's mode and, for a sector list, how many and which sectors.
  --  {tick,'map_context_pick',SAVED[,'other']}: in the open sector list, the row of that sector clicked (with 'other': the
  --    first row that is not the parameter's value now); no such row: the map's pick of SAVED (closeContextMenu's picking).
  --  {tick,'map_confirm'} / {tick,'map_discard'}: the planned behaviour's Confirm / Discard.
  --  {tick,'map_delete_all'}: the queue's "Delete all" (buttonDeleteAllOrders).
  --  {tick,'order_page',0|1}: test only (the A/B of action test orderpage): 0 turns K.order_page off on this client and
  --    refuses its player's CopyDefaultOrderParamsForPlanning as the UI guard did before 7 Dec (the page as it was), 1 on.
  elseif op=='order_page' then call=function()
    local S=tools.session
    if not S then return 'no_session' end
    S.order_page_off=e[3]==0 or nil
    if S.order_page then S.order_page.off=S.order_page_off end
    return 'order_page='..(S.order_page_off and 'off' or 'on')..' module='..tostring(S.order_page~=nil) end
  elseif op=='map_orders' then call=function()
    local map=tools.menu('MapMenu')
    local id=tools.ship_id(e[3])
    if not map or not map.shown then
     tools.env.OpenMenu('MapMenu',{0,0,true,nil,nil,'infomode',{'info',tools.env.ConvertStringToLuaID(tostring(id))}},nil)
     return 'opening'
    end
    if map.infoTableMode~='info' then
     if type(map.buttonToggleObjectList)~='function' then return 'no_toggle' end
     map.buttonToggleObjectList('info')
    end
    if map.infoSubmenuObject~=id then
     if type(map.setInfoSubmenuObjectAndRefresh)~='function' then return 'no_select' end
     map.setInfoSubmenuObjectAndRefresh(id)
    end
    -- the tab's own column in the header (createOrdersMenuHeader: after the scroll icon, the four object tabs and a gap):
    -- another column is no interactive cell, and its frame's display then fails half way (createInfoFrameRunning stays set)
    if map.infoMode.left~='orderqueue' then map.buttonInfoSubMode('orderqueue',7,'left') end
    return string.format('page=%s object=%s same=%s',tostring(map.infoTableMode=='info' and map.infoMode.left),(tostring(map.infoSubmenuObject):gsub('ULL$','')),tostring(map.infoSubmenuObject==id)) end
  elseif op=='map_page' then call=function()
    local map=tools.menu('MapMenu')
    if not map or not map.shown then return 'page=none' end
    local env,C=tools.env,tools.C
    local function word(v)
     if v==nil then return '-' end
     if type(v)=='table' then local out={};for i,x in ipairs(v) do out[i]=word(x) end;return '['..table.concat(out,'/')..']' end
     if type(v)=='userdata' or type(v)=='cdata' then local ok,d=pcall(env.ConvertIDTo64Bit,v);return ok and (tostring(d):gsub('ULL$','')) or tostring(v) end
     if type(v)=='number' then return string.format('%.6g',v) end
     return (tostring(v):gsub('[%s,;]','_'))
    end
    local function params(list)
     local out={}
     for _,q in ipairs(type(list)=='table' and list or {}) do
      if type(q)=='table' and q.type~='internal' then out[#out+1]=tostring(q.name or '?')..':'..word(q.value) end
     end
     return #out>0 and table.concat(out,',') or '-'
    end
    local data=map.infoTableData and map.infoTableData.left or {}
    local persistent=map.infoTablePersistentData and map.infoTablePersistentData.left or {}
    local id=map.infoSubmenuObject
    local parts={'page='..tostring(map.infoTableMode=='info' and map.infoMode.left),'object='..(tostring(id):gsub('ULL$','')),
     'planning='..tostring(persistent.orderqueuemode and persistent.orderqueuemode.mode or '-')..(persistent.planneddefaultorderiscopy and '/copy' or ''),
     'shown_default='..tostring(data.defaultorder and data.defaultorder.orderdef or '-'),
     'shown_planned='..tostring(data.planneddefaultorder and data.planneddefaultorder.orderdef or '-'),
     'shown_params='..params(data.planneddefaultorder and data.planneddefaultorder.params),
     'shown_orders='..tostring(type(data.orders)=='table' and #data.orders or '-')}
    if id and id~=0 then
     pcall(ffi.cdef,'bool GetPlannedDefaultOrder(Order* result, UniverseID controllableid);')
     pcall(ffi.cdef,'bool GetDefaultOrder(Order* result, UniverseID controllableid);')
     local ok,def=pcall(function() local b=ffi.new('Order');return C.GetDefaultOrder(b,id) and ffi.string(b.orderdef) or '-' end)
     local okp,plan=pcall(function() local b=ffi.new('Order');return C.GetPlannedDefaultOrder(b,id) and ffi.string(b.orderdef) or '-' end)
     local lua=env.ConvertStringToLuaID((tostring(id):gsub('ULL$','')))
     local okd,dp=pcall(env.GetOrderParams,lua,'default')
     local okq,pp=pcall(env.GetOrderParams,lua,'planneddefault')
     parts[#parts+1]='world_default='..(ok and def or 'err')
     parts[#parts+1]='world_planned='..(okp and plan or 'err')
     parts[#parts+1]='world_params='..(okd and params(dp) or 'err')
     parts[#parts+1]='world_planned_params='..(okp and plan~='-' and okq and params(pp) or '-')
     parts[#parts+1]='world_orders='..tostring(tonumber(C.GetNumOrders(id)))
    end
    return table.concat(parts,' ') end
  elseif op=='map_behaviour' then call=function()
    local map=tools.menu('MapMenu')
    if not map or not map.shown then return 'no_map' end
    local ok,why=pcall(map.buttonNewOrder,e[3],true,'left')
    return 'clicked'..(ok and '' or ' error='..tostring(why)) end
  elseif op=='map_param' then call=function()
    local map=tools.menu('MapMenu')
    if not map or not map.shown then return 'no_map' end
    local v=e[5]
    if type(v)=='table' then v=tools.env.ConvertStringTo64Bit((assert(tools.saved_text(v[2]),'ui replay script: saved ID unresolved'))) end
    local ok,why=pcall(map.buttonSetOrderParam,e[3],e[4],nil,v,'left')
    return 'clicked context='..tostring(map.contextMenuMode)..(ok and '' or ' error='..tostring(why)) end
  elseif op=='map_context' then call=function()
    local map=tools.menu('MapMenu')
    if not map or not map.shown then return 'no_map' end
    local d=type(map.contextMenuData)=='table' and map.contextMenuData or {}
    local list={}
    for i,sector in ipairs(type(d.sectors)=='table' and d.sectors or {}) do if i<=6 then list[#list+1]=(tostring(sector):gsub('ULL$','')) end end
    return 'context='..tostring(map.contextMenuMode)..' order='..tostring(d.order)..' param='..tostring(d.param)..' sectors='..
     tostring(type(d.sectors)=='table' and #d.sectors or '-')..(#list>0 and ' first='..table.concat(list,'/') or '') end
  elseif op=='map_context_pick' then call=function()
    local map=tools.menu('MapMenu')
    if not map or not map.shown or map.contextMenuMode~='set_orderparam_sector' then return 'no_list' end
    local d,env=map.contextMenuData,tools.env
    local function dec(v) return (tostring(v):gsub('ULL$','')) end
    local want=tools.gate.ui_replay_saved(e[3])
    local now='-'   -- the parameter's value as the page has it (what 'other' must not be)
    local data=map.infoTableData and map.infoTableData[d.instance or 'left'] or {}
    local order=d.order=='default' and data.defaultorder or data.planneddefaultorder
    local q=order and type(order.params)=='table' and order.params[d.param]
    if q and q.value then local ok,v=pcall(env.ConvertIDTo64Bit,q.value);now=ok and dec(v) or '-' end
    local pick=nil
    for _,sector in ipairs(d.sectors or {}) do
     if e[4]=='other' then if not pick and dec(sector)~=now then pick=sector end
     elseif want and dec(sector)==want then pick=sector end
    end
    -- a person's click on a row (or a pick on the map) has the cursor there: the map's picking flag is not a scripted
    -- click's (set, closeContextMenu would set the sector under the map's cursor after the row's, run ob1c)
    map.picking=nil
    if pick then   -- the list's row, as its onClick runs
     local ok,why=pcall(map.buttonSetOrderParam,d.order,d.param,d.index,pick,d.instance or 'left')
     return 'picked='..dec(pick)..' via=list sectors='..#(d.sectors or {})..' was='..now..(ok and '' or ' error='..tostring(why))
    end
    -- no such row (the list holds the sectors whose resources the player discovered): the map's pick of the sector, as
    -- closeContextMenu's picking branch runs it (SetOrderParam, the event, the redraw)
    if not want then return 'empty sectors='..#(d.sectors or {}) end
    local lua=env.ConvertStringToLuaID(want)
    local ok,why=pcall(function()
     map.mode='orderparam_sector'
     env.SetOrderParam(env.ConvertStringTo64Bit(dec(map.infoSubmenuObject)),d.order,d.param,d.index,lua)
     env.AddUITriggeredEvent(map.name,map.contextMenuMode,lua)
     map.refreshInfoFrame()
     map.closeContextMenu()
    end)
    return 'picked='..want..' via=map sectors='..#(d.sectors or {})..' was='..now..(ok and '' or ' error='..tostring(why)) end
  elseif op=='map_confirm' or op=='map_discard' or op=='map_delete_all' then call=function()
    local map=tools.menu('MapMenu')
    if not map or not map.shown then return 'no_map' end
    local name=({map_confirm='buttonDefaultOrderConfirm',map_discard='buttonDefaultOrderDiscard',map_delete_all='buttonDeleteAllOrders'})[op]
    local ok,why=pcall(map[name],'left')
    return 'clicked '..name..(ok and '' or ' error='..tostring(why)) end
  -- A ship's people, as the map's crew page and the personnel page change them (SHIP: a slot number or a saved ID):
  --  {tick,'crew_fire',SHIP[,ROLE]}: "Fire" on the first crew member (of that role): RemovePerson.
  --  {tick,'captain_fire',SHIP}: "Fire" on the ship's pilot: the entity's signal npc__control_dismissed.
  --  {tick,'crew_promote',SHIP[,ROLE]}: "Promote best crew member to captain" with the first crew member (of that
  --    role; the menu takes the best of service and marines): AssignHiredActor to the pilot's post.
  elseif op=='crew_fire' then call=function()
    pcall(ffi.cdef,'void RemovePerson(UniverseID controllableid, NPCSeed person);')
    local person=tools.ship_people(e[3],e[4])[1]
    if not person then return 'nobody' end
    tools.C.RemovePerson(tools.ship_id(e[3]),person.seed)
    return 'fired='..(tostring(person.seed):gsub('ULL$',''))..' role='..person.role end
  elseif op=='captain_fire' then call=function()
    local id=tools.ship_id(e[3])
    local pilot=tools.env.GetComponentData(tools.env.ConvertStringToLuaID((tostring(id):gsub('ULL$',''))),'assignedpilot')
    if not pilot then return 'no_pilot' end
    local entity=tools.env.ConvertIDTo64Bit(pilot)
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(entity)),'npc__control_dismissed')
    return 'dismissed='..(tostring(entity):gsub('ULL$','')) end
  elseif op=='crew_promote' then call=function()
    pcall(ffi.cdef,'const char* AssignHiredActor(GenericActor actor, UniverseID targetcontrollableid, const char* postid, const char* roleid, bool checkonly);')
    local person=tools.ship_people(e[3],e[4])[1]
    if not person then return 'nobody' end
    local id=tools.ship_id(e[3])
    local actor=ffi.new('GenericActor',{entity=0,personcontrollable=id,personseed=person.seed})
    local reason=ffi.string(tools.C.AssignHiredActor(actor,id,'aipilot',nil,false))
    return 'promoted='..(tostring(person.seed):gsub('ULL$',''))..' role='..person.role..' answer='..(reason=='' and '-' or reason) end
  -- Captains (action test captain; a player's report of 18 Dec: captains could not be reassigned):
  --  {tick,'crew_assign',FROM,TO[,ROLE[,CHECK]]}: "Work somewhere else" of the first crew member of FROM (of that role;
  --    '*' any)
  --    as the captain of TO: the hire map's confirm in its 'signal' mode, AssignHiredActor({FROM, seed}, TO, 'aipilot');
  --    CHECK true: only the menu's own question (checkonly). 'assigned|check=SEED role=R name=NAME answer=REASON'.
  --  {tick,'personnel_promote',SHIP[,ROLE]}: the personnel page's "Promote to captain" of the first crew member of a ship
  --    that has a pilot: PlayerInfoMenu.buttonPersonnelReplacePilot(ship, its pilot, the person).
  --  Read only: {tick,'pilot_look',SHIP[,true]}: 'ship=ID pilot=ENTITY name=NAME' of the ship's pilot ('pilot=0 name=-':
  --    none); with true ' same=true|false' after this client's crew_assign / personnel_promote named the ship: the pilot
  --    is that person (a chain's wait; the readings both clients take leave it out).
  elseif op=='crew_assign' or op=='personnel_promote' or op=='pilot_look' then call=function()
    pcall(ffi.cdef,'const char* GetPersonName(NPCSeed person, UniverseID controllableid);')
    pcall(ffi.cdef,'const char* AssignHiredActor(GenericActor actor, UniverseID targetcontrollableid, const char* postid, const char* roleid, bool checkonly);')
    local env=tools.env
    local function bare(text) return (tostring(text):gsub('ULL$',''):gsub('%s+','_')) end
    local function pilot_of(id)
     local pilot=env.GetComponentData(env.ConvertStringToLuaID(bare(id)),'assignedpilot')
     if not pilot or tostring(pilot)=='0' then return nil,'-' end
     return env.ConvertIDTo64Bit(pilot),bare(env.GetComponentData(pilot,'name') or '-')
    end
    tools.captain_names=tools.captain_names or {}
    if op=='pilot_look' then
     local id=tools.ship_id(e[3])
     local entity,name=pilot_of(id)
     local wanted=e[4]==true and tools.captain_names[bare(id)]
     return 'ship='..bare(id)..' pilot='..(entity and bare(entity) or '0')..' name='..name..(wanted and ' same='..tostring(name==wanted) or '')
    end
    local from=tools.ship_id(e[3])
    local role=e[op=='crew_assign' and 5 or 4]
    local person=tools.ship_people(e[3],role~='*' and role or nil)[1]          -- '*': of any role
    if not person then return 'nobody' end
    local ok,name=pcall(function() return ffi.string(tools.C.GetPersonName(person.seed,from)) end)
    name=ok and bare(name) or '-'
    local who=bare(person.seed)..' role='..person.role..' name='..name
    if op=='crew_assign' then
     local check,to=e[6]==true,tools.ship_id(e[4])
     local actor=ffi.new('GenericActor',{entity=0,personcontrollable=from,personseed=person.seed})
     local reason=ffi.string(tools.C.AssignHiredActor(actor,to,'aipilot',nil,check))
     if not check then tools.captain_names[bare(to)]=name end
     return (check and 'check' or 'assigned')..'='..who..' answer='..(reason=='' and '-' or reason)
    end
    tools.captain_names[bare(from)]=name
    local menu=tools.menu('PlayerInfoMenu')
    if not menu or type(menu.buttonPersonnelReplacePilot)~='function' then return 'no_menu' end
    local old=pilot_of(from)
    if not old then return 'no_pilot' end
    local fine,answer=pcall(menu.buttonPersonnelReplacePilot,from,old,person.seed)
    return 'promoted='..who..' answer='..(fine and tostring(answer) or 'error:'..bare(answer)) end
  -- Read only: {tick,'ship_look',SHIP}: a slot's ship (a number) or a saved one: tools.ship_look (owner, pilot, docked,
  -- place, order queue, default order, people, hull, shield, commander, subordinates, name).
  elseif op=='ship_look' then call=function() return tools.ship_look(e[3]) end
  -- Read only, the same on every client (no owner, no money of a view): {tick,'company_ai_look',SAVED}: what X4's
  -- player-owned AI branches of a fleet ship act on, for tools/dev/action_tests.py company_ai (own companies, 19 Dec):
  -- id= (as given), sector= its sector's macro, orders= count,current,ORDERDEF/STATE.., default= the default order,
  -- io= the first order's internalorder parameter, restock= the first Repair/Resupply/RestockSubordinates/Equip order,
  -- bl= own:<0|1>:<military>/<civilian> blacklist IDs (sectortravel), resp= own:<0|1>:<response to 'attacked'>,
  -- loadout= the resupply level, missiles= held, hull=, cargo= units held, params= minbuy/maxbuy/minsell/maxsell of the
  -- default order, planned= the same of a planned default (the behaviour page before Confirm), skill= its pilot's
  -- piloting, acct= every slot company's account (gate.ui_trade_money, credits). A part X4 does not answer: 'err'.
  elseif op=='company_ai_look' then call=function()
    local env,C=tools.env,tools.C
    for _,line in ipairs({'typedef struct { const char* macro; const char* ware; uint32_t amount; uint32_t capacity; } AmmoData;',
      'uint32_t GetNumAllMissiles(UniverseID defensibleid);','uint32_t GetAllMissiles(AmmoData* result, uint32_t resultlen, UniverseID defensibleid);',
      'uint32_t GetControllableBlacklistID(UniverseID controllableid, const char* listtype, const char* defaultgroup);',
      'bool HasControllableOwnBlacklist(UniverseID controllableid, const char* listtype);',
      'const char* GetDefaultResponseToSignalForControllable(const char* signalid, UniverseID controllableid);',
      'bool HasControllableOwnResponse(UniverseID controllableid, const char* signalid);',
      'float GetDefensibleLoadoutLevel(UniverseID defensibleid);','bool GetPlannedDefaultOrder(Order* result, UniverseID controllableid);',
      'bool GetDefaultOrder(Order* result, UniverseID controllableid);'}) do pcall(ffi.cdef,line) end
    local runtime=tools.gate.ui_replay_saved(e[3])
    if not runtime then return 'id='..tostring(e[3])..' state=gone' end
    local id,lua=env.ConvertStringTo64Bit(runtime),env.ConvertStringToLuaID(runtime)
    if not C.IsComponentOperational(id) then return 'id='..tostring(e[3])..' state=dead' end
    local parts={'id='..tostring(e[3])}
    local function add(name,f) local ok,v=pcall(f);parts[#parts+1]=name..'='..(ok and tostring(v) or 'err') end
    local function num(v) v=tonumber(v);return v and (v==math.floor(v) and string.format('%d',v) or string.format('%.2f',v)) or '-' end
    local function params(list)
     local got={}
     for _,q in ipairs(type(list)=='table' and list or {}) do if type(q)=='table' and q.name then got[q.name]=q.value end end
     return num(got.minbuy)..'/'..num(got.maxbuy)..'/'..num(got.minsell)..'/'..num(got.maxsell)
    end
    add('sector',function() return env.GetComponentData(env.GetComponentData(lua,'sectorid'),'macro') end)
    local restock,io='-','-'
    add('orders',function()
     local count=tonumber(C.GetNumOrders(id))
     local queue={tostring(count)}
     if count>0 then
      local orders=ffi.new('Order3[?]',count)
      count=tonumber(C.GetOrders3(orders,count,id))
      queue[#queue+1]=tostring(tonumber(C.GetOrderQueueCurrentIdx(id)))
      for i=0,count-1 do
       local def=ffi.string(orders[i].orderdef)
       queue[#queue+1]=def..'/'..ffi.string(orders[i].state)
       if restock=='-' and (def=='Repair' or def=='Resupply' or def=='RestockSubordinates' or def=='Equip') then restock=def end
      end
      local ok,list=pcall(env.GetOrderParams,lua,1)
      for _,q in ipairs(ok and type(list)=='table' and list or {}) do if type(q)=='table' and q.name=='internalorder' then io=tostring(q.value) end end
     end
     return table.concat(queue,',') end)
    add('default',function() local b=ffi.new('Order');return C.GetDefaultOrder(b,id) and ffi.string(b.orderdef) or '-' end)
    parts[#parts+1]='io='..io
    parts[#parts+1]='restock='..restock
    -- a ship without a choice of its own: no ID and no response (X4 would answer the reader's own company's default)
    add('bl',function() if not C.HasControllableOwnBlacklist(id,'sectortravel') then return 'own:0:-' end;return 'own:1:'..
      tostring(tonumber(C.GetControllableBlacklistID(id,'sectortravel','military')))..'/'..tostring(tonumber(C.GetControllableBlacklistID(id,'sectortravel','civilian'))) end)
    add('resp',function() if not C.HasControllableOwnResponse(id,'attacked') then return 'own:0:-' end
      local r=C.GetDefaultResponseToSignalForControllable('attacked',id);return 'own:1:'..(r~=nil and ffi.string(r) or '-') end)
    add('loadout',function() return num(C.GetDefensibleLoadoutLevel(id)) end)
    add('missiles',function()
     local n=tonumber(C.GetNumAllMissiles(id));local total=0
     if n>0 then local buf=ffi.new('AmmoData[?]',n);n=tonumber(C.GetAllMissiles(buf,n,id));for i=0,n-1 do total=total+tonumber(buf[i].amount) end end
     return total end)
    add('hull',function() return string.format('%.0f',tonumber(env.GetComponentData(lua,'hullpercent')) or -1) end)
    add('cargo',function() local total=0;for _,v in pairs(env.GetComponentData(lua,'cargo') or {}) do total=total+(tonumber(v) or 0) end;return total end)
    add('params',function() return params(env.GetOrderParams(lua,'default')) end)
    add('planned',function() local b=ffi.new('Order');if not C.GetPlannedDefaultOrder(b,id) then return '-' end;return params(env.GetOrderParams(lua,'planneddefault')) end)
    add('skill',function()
     local skills=env.GetComponentData(env.GetComponentData(lua,'assignedpilot'),'skills') or {}
     if tonumber(skills.piloting) then return num(skills.piloting) end
     for _,s in ipairs(skills) do if type(s)=='table' and s.name=='piloting' then return num(s.value) end end
     return '-' end)
    local acct={}
    for k=1,tools.slots or 1 do
     local cents=tools.gate.ui_trade_money and tools.gate.ui_trade_money(k)
     acct[#acct+1]=cents and string.format('%.0f',cents/100) or '-'
    end
    parts[#parts+1]='acct='..table.concat(acct,'/')
    return table.concat(parts,' ') end
  -- {tick,'live_stream',SHIP}: X4's live stream of a ship (the map's and the interact menu's 'Live Stream'), this
  -- client's own call: the UI replay's CinematicLiveStream applies it for the slot on every client.
  elseif op=='live_stream' then call=function()
    pcall(ffi.cdef,'void SetPlayerCameraCinematicView(UniverseID componentid);')
    local id=tools.ship_id(e[3])
    if not id or id==0 then return 'live_stream=none' end
    tools.C.SetPlayerCameraCinematicView(id)
    return 'live_stream=sent ship='..(tostring(id):gsub('ULL$','')) end
  -- {tick,'view_click',VIEW}: this client's own view, 'cockpit', 'external' or 'floating', switched as a menu's button does
  -- it: inside the open menu's next update, X4's UI move (with X4MP_PIPE_HUD on the UI helper), not in the probe's step.
  elseif op=='view_click' then call=function()
    pcall(ffi.cdef,'void SetPlayerCameraCockpitView(bool force);')
    pcall(ffi.cdef,'void SetPlayerCameraExternalView(bool force);')
    pcall(ffi.cdef,'void SetPlayerCameraFloatingView(bool force);')
    local names={cockpit='SetPlayerCameraCockpitView',external='SetPlayerCameraExternalView',floating='SetPlayerCameraFloatingView'}
    local name=names[e[3]]
    if not name then return 'view=unknown' end
    for _,menu in ipairs(tools.env.Menus or {}) do
     if type(menu)=='table' and menu.shown and type(menu.onUpdate)=='function' then
      local update=menu.onUpdate
      menu.onUpdate=function(...) menu.onUpdate=update;tools.C[name](true);return update(...) end
      return 'view='..e[3]..' menu='..tostring(menu.name) end
    end
    return 'view=no_menu' end
  -- Read only: {tick,'flight_look',k}: slot k's ship's motion as X4 has it: speed, target speed and the docking states
  -- (the undock's end: does anything of X4's still hold the ship, and when does it let go).
  elseif op=='flight_look' then call=function()
    local env=tools.env
    local okk,ship=pcall(tools.slot_lua,tonumber(e[3]) or 1)
    if not okk or not ship then return 'ship=none' end
    local out={}
    for _,key in ipairs({'speed','targetspeed','maxspeed','isdocked','isdocking','isundocking','assignedpilot'}) do
      local ok,v=pcall(env.GetComponentData,ship,key)
      out[#out+1]=key..'='..(ok and tostring(v) or 'err')
    end
    return table.concat(out,' ')
  end
  -- Read only: {tick,'ctl_look',k}: who flies slot k's ship as X4 answers it for this client (Lua GetControlEntity =
  -- the ship's GetPilot, which aiscripts/move.autopilot.xml compares with player.entity), this client's player and the
  -- ship it occupies, and the autopilot (ap-16, 13 Dec: own=true is what the autopilot needs).
  elseif op=='ctl_look' then call=function()
    for _,line in ipairs({'UniverseID GetPlayerID(void);','UniverseID GetPlayerOccupiedShipID(void);','bool IsAutoPilotActive(void);'}) do pcall(ffi.cdef,line) end
    local env,C=tools.env,tools.C
    local okk,ship=pcall(tools.slot_lua,tonumber(e[3]) or 1)
    if not okk or not ship then return 'ship=none' end
    local player=C.GetPlayerID()
    local okc,ctl=pcall(env.GetControlEntity,ship)
    local id=okc and ctl and ConvertStringTo64Bit(tostring(ctl)) or 0
    return string.format('ctl=%s player=%s own=%s occupied=%s ship=%s autopilot=%s',okc and tostring(id) or 'err',tostring(player),
      tostring(okc and id~=0 and id==player),tostring(C.GetPlayerOccupiedShipID()),tostring(ConvertStringTo64Bit(tostring(ship))),
      tostring(C.IsAutoPilotActive()))
  end
  -- Read only: {tick,'explore_look',k}: slot k's ship's sector as this client's faction view has it (scenario 'explore':
  -- what X4 shows for an exploring player, compared between player 1 and player 2): the sector's macro, whether the
  -- sector, its zone and cluster are known, its name as the HUD and the map give it ('Unknown Sector' when not known), and its
  -- stations: how many there are and how many are known (the map's icons).
  elseif op=='explore_look' then call=function()
    local env=tools.env
    local okk,ship=pcall(tools.slot_lua,tonumber(e[3]) or 1)
    if not okk or not ship then return 'ship=none' end
    local sector,zone,cluster=env.GetContextByClass(ship,'sector',false),env.GetContextByClass(ship,'zone',false),env.GetContextByClass(ship,'cluster',false)
    if not sector then return 'sector=none' end
    local function known(o) return o and tostring(env.GetComponentData(o,'isknown')) or 'nil' end
    local stations,sknown=env.GetContainedStations(sector,true) or {},0
    for _,st in ipairs(stations) do if env.GetComponentData(st,'isknown') then sknown=sknown+1 end end
    return string.format('sector=%s known=%s zone_known=%s cluster_known=%s name=%s stations=%d stations_known=%d',
      tostring(env.GetComponentData(sector,'macro')),known(sector),known(zone),known(cluster),
      (tostring(env.GetComponentData(sector,'name')):gsub('%s+','_')),#stations,sknown) end
  -- bug-mapvision-1 (own copy, read only): {tick,'mapvis_look',J} scoped (this client's map's view, K.SCOPED) and
  -- {tick,'mapvis_sim',J} (the probe's canonical frame: the simulation's player faction): slot J's sector as the map
  -- would draw it: the sector known and named, its stations (all/known/live), its ships (all/known/live, live =
  -- CanViewLiveData = X4's IsInLiveView), and the other slot's ship (known, live, owner, own); plus galaxy-wide known
  -- sectors and known stations. bug-mapvision-5: {tick,'mapvis_sec',SECTOR} scoped and {tick,'mapvis_secsim',SECTOR}
  -- canonical: the same for a sector by its saved ID (slot=0, no other slot's ship).
  elseif op=='mapvis_look' or op=='mapvis_sim' or op=='mapvis_sec' or op=='mapvis_secsim' then call=function()
    local env,C=tools.env,tools.C
    for _,line in ipairs({'uint32_t GetNumAllFactions(bool includehidden);','uint32_t GetAllFactions(const char** result, uint32_t resultlen, bool includehidden);',
      'uint32_t GetNumAllFactionShips(const char* factionid);','uint32_t GetAllFactionShips(UniverseID* result, uint32_t resultlen, const char* factionid);',
      'uint32_t GetNumAllFactionStations(const char* factionid);','uint32_t GetAllFactionStations(UniverseID* result, uint32_t resultlen, const char* factionid);'}) do pcall(ffi.cdef,line) end
    local j,sector=0,nil
    if op=='mapvis_sec' or op=='mapvis_secsim' then
     local oks,s=pcall(tools.saved_lua,e[3])
     if not oks or not s then return 'sector=none' end
     sector=s
    else
     j=tonumber(e[3]) or 1
     local okk,ship=pcall(tools.slot_lua,j)
     if not okk or not ship then return 'ship=none' end
     sector=env.GetContextByClass(ship,'sector',false)
    end
    if not sector then return 'sector=none' end
    local sid=tostring(ConvertStringTo64Bit(tostring(sector)))
    local function yes(v) return v and v~=0 and v~=false end
    local function live(o) local ok,v=pcall(env.CanViewLiveData,o) return ok and yes(v) end
    local function known(o) return yes(env.GetComponentData(o,'isknown')) end
    local function secof(o) local okx,x=pcall(env.GetContextByClass,o,'sector',false) if not okx or x==nil then return 'none' end return tostring(ConvertStringTo64Bit(tostring(x))) end
    local n=C.GetNumAllFactions(true)
    local fl=ffi.new('const char*[?]',n)
    n=C.GetAllFactions(fl,n,true)
    local sh={0,0,0,0} local st={0,0,0,0} local gst,gstk=0,0 local own={}   -- total/known/live/known and live
    for i=0,n-1 do
     local f=ffi.string(fl[i])
     local m=C.GetNumAllFactionShips(f)
     if m>0 then local buf=ffi.new('UniverseID[?]',m); m=C.GetAllFactionShips(buf,m,f)
      for q=0,m-1 do local o=ConvertStringTo64Bit(tostring(buf[q]))
       if secof(o)==sid then
        sh[1]=sh[1]+1; if known(o) then sh[2]=sh[2]+1 end; if live(o) then sh[3]=sh[3]+1 end
        if known(o) and live(o) then sh[4]=sh[4]+1 end
        if live(o) then own[f]=(own[f] or 0)+1 end end end end
     m=C.GetNumAllFactionStations(f)
     if m>0 then local buf=ffi.new('UniverseID[?]',m); m=C.GetAllFactionStations(buf,m,f)
      for q=0,m-1 do local o=ConvertStringTo64Bit(tostring(buf[q])); gst=gst+1; local k=known(o); if k then gstk=gstk+1 end
       if secof(o)==sid then
        st[1]=st[1]+1; if k then st[2]=st[2]+1 end; if live(o) then st[3]=st[3]+1 end; if k and live(o) then st[4]=st[4]+1 end end end end
    end
    local seck=0
    local okc,clusters=pcall(env.GetClusters,false)
    if okc and clusters then for _,cl in ipairs(clusters) do local oks,secs=pcall(env.GetSectors,cl)
      if oks and secs then for _,s in ipairs(secs) do if known(s) then seck=seck+1 end end end end end
    local other=j==1 and 2 or 1
    local oko,os=pcall(tools.slot_lua,other)
    local ot='other=none'
    if j==0 then ot='other=-' elseif oko and os then ot=string.format('other%d_known=%s other%d_live=%s other%d_owner=%s other%d_own=%s other%d_here=%s',other,tostring(known(os)),other,tostring(live(os)),
      other,tostring(env.GetComponentData(os,'owner')),other,tostring(env.GetComponentData(os,'isplayerowned')),other,
      tostring(secof(os)==sid))
      local okr,rel=pcall(env.GetUIRelation,env.GetComponentData(os,'owner'))
      local oke,en=pcall(env.GetComponentData,os,'isenemy')
      ot=ot..string.format(' other%d_uirel=%s other%d_enemy=%s',other,okr and tostring(rel) or 'err',other,oke and tostring(en) or 'err') end
    local lf={} local vis=0 for f,c in pairs(own) do if f:find('^visitor') then vis=vis+c else lf[#lf+1]=f..':'..c end end table.sort(lf) if vis>0 then lf[#lf+1]='visitor*:'..vis end
    return string.format('slot=%d sector=%s known=%s name=%s stations=%d/%d/%d/%d ships=%d/%d/%d/%d %s sectors_known=%d stations_known=%d/%d live_by=%s',
      j,tostring(env.GetComponentData(sector,'macro')),tostring(known(sector)),(tostring(env.GetComponentData(sector,'name')):gsub('%s+','_')),
      st[1],st[2],st[3],st[4],sh[1],sh[2],sh[3],sh[4],ot,seck,gstk,gst,table.concat(lf,',')) end
  -- bug-mapvision-5, read only: {tick,'mapvis_obj',OBJ} scoped (this client's map's view; OBJ a slot or a saved ID):
  -- the sector OBJ is in (its macro, known on this map or not) and OBJ itself: known, live (CanViewLiveData, the map's
  -- live data), owner: 'sector=MACRO sector_known=B known=B live=B owner=F'; 'obj=none' when it is gone.
  elseif op=='mapvis_obj' then call=function()
    local env=tools.env
    local oko,o=pcall(function() return type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3]) end)
    if not oko or not o then return 'obj=none' end
    local function yes(v) return v and v~=0 and v~=false end
    local oks,sector=pcall(env.GetContextByClass,o,'sector',false)
    local okl,lv=pcall(env.CanViewLiveData,o)
    return string.format('sector=%s sector_known=%s known=%s live=%s owner=%s',
      (oks and sector) and tostring(env.GetComponentData(sector,'macro')) or 'none',
      tostring((oks and sector) and yes(env.GetComponentData(sector,'isknown')) or false),
      tostring(yes(env.GetComponentData(o,'isknown')) or false),tostring(okl and yes(lv) or false),tostring(env.GetComponentData(o,'owner'))) end
  -- bug-mapvision-1 (own copy): {tick,'mapvis_zoom',METRES,SLOT}: this client's open map centred on SLOT's ship, METRES out
  -- (bug-mapvision-5: SLOT may be a saved ID: a scout of the player's).
  elseif op=='mapvis_zoom' then call=function()
    local menu=tools.menu('MapMenu')
    if not menu or not menu.holomap or menu.holomap==0 then return 'no_map' end
    if menu.contextMenuMode and menu.closeContextMenu then pcall(menu.closeContextMenu) end
    for _,line in ipairs({'void SetFocusMapComponent(UniverseID holomapid, UniverseID componentid, bool resetplayerpan);',
      'void SetMapTargetDistance(UniverseID holomapid, float distance);'}) do pcall(ffi.cdef,line) end
    local okz,ship=pcall(function() return type(e[4])=='string' and tools.saved_lua(e[4]) or tools.slot_lua(tonumber(e[4]) or 1) end)
    if not okz or not ship then return 'no_object' end
    tools.C.SetFocusMapComponent(menu.holomap,ConvertStringTo64Bit(tostring(ship)),true)
    tools.C.SetMapTargetDistance(menu.holomap,tonumber(e[3]) or 2000)
    return 'zoom='..tostring(tonumber(e[3]) or 2000)..' on slot '..tostring(e[4]) end
  -- {tick,'order',SHIP,ORDER,{{PARAM,VALUE},...}[,CLEAR]}: an order of the interact menu's kind for a fleet ship (a
  -- saved ID): the selectable check, with CLEAR the queue's removal, then the Lua CreateOrder with the order's
  -- parameters, as menu.orderProtect, orderFollow, orderCollectRadius, orderAttackInRange... call it. A VALUE is a
  -- number, a string, a boolean, or one of: {'id',SAVED} an object; {'slot',K} a player's ship; {'pos',SECTOR,x,y,z}
  -- a place of a sector; {'at',SECTOR,SHIP[,dx,dy,dz]} the place where that ship is now (plus an offset);
  -- {'deployed',MACRO[,N]} the N-th deployable of the player's of that macro (tools.deployed); {'list',VALUE,...};
  -- {'spot',SECTOR,WARE,SHIP} the place nearest to that ship that yields the ware (tools.mine_spot; where the ship is
  -- when none does).
  elseif op=='order' then call=function()
    pcall(ffi.cdef,'bool IsOrderSelectableFor(const char* orderdefid, UniverseID controllableid);')
    local function value(v)
     if type(v)~='table' then return v end
     local kind=v[1]
     if kind=='id' then return tools.saved_lua(v[2])
     elseif kind=='slot' then return tools.slot_lua(v[2])
     elseif kind=='pos' then return {tools.saved_lua(v[2]),{v[3] or 0,v[4] or 0,v[5] or 0}}
     elseif kind=='at' then
      local p=tools.C.GetObjectPositionInSector(tools.ship_id(v[3]))
      return {tools.saved_lua(v[2]),{p.x+(v[4] or 0),p.y+(v[5] or 0),p.z+(v[6] or 0)}}
     elseif kind=='deployed' then return assert(tools.deployed(v[2],v[3] or 1),'ui replay script: no such deployable in space')
     elseif kind=='spot' then
      local spot=tools.mine_spot(v[2],v[3],v[4])
      if not spot then local p=tools.C.GetObjectPositionInSector(tools.ship_id(v[4]));spot={x=p.x,y=p.y,z=p.z} end
      return {tools.saved_lua(v[2]),{spot.x,spot.y,spot.z}}
     elseif kind=='list' then
      local out={}
      for i=2,#v do out[#out+1]=value(v[i]) end
      return out
     end
     error('ui replay script: order value '..tostring(kind)) end
    local id=tools.ship_id(e[3])
    local lua=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3])
    if not tools.C.IsOrderSelectableFor(e[4],id) then return 'not_selectable' end
    if not tools.env.GetComponentData(lua,'assignedpilot') then return 'no_pilot' end
    local params={}
    for _,pair in ipairs(e[5] or {}) do params[pair[1]]=value(pair[2]) end
    if e[6] then tools.C.RemoveAllOrders2(id,false,false) end
    return 'order='..tostring(tools.env.CreateOrder(lua,e[4],params,false,false,false,nil,nil,nil,true)) end
  -- Wings, as the interact menu's "Assign as subordinate" and "Remove assignment" (SHIP, COMMANDER: saved IDs or slots):
  --  {tick,'assign',SHIP,COMMANDER[,ASSIGNMENT[,GROUP]]}: buttonAssignCommander's calls for one selected ship (COMMANDER
  --    'own_station': the player station nearest this client's player, K.own_station; ASSIGNMENT 'trade', 'mining': a
  --    station's "Trade for commander", "Mine for commander"): the
  --    order loop's reset, then the AssignCommander order with its parameters (menu.orderAssignCommander), enabled
  --    and moved to the front. ASSIGNMENT 'defence' (the default), 'attack', 'interception', ...; GROUP 1.
  --  {tick,'unassign',SHIP}: buttonRemoveAssignment's calls: RemoveCommander2, a default Wait, the planned default
  --    order enabled.
  elseif op=='assign' then call=function()
    for _,line in ipairs({'void ResetOrderLoop(UniverseID controllableid);','bool IsOrderSelectableFor(const char* orderdefid, UniverseID controllableid);'}) do pcall(ffi.cdef,line) end
    local id=tools.ship_id(e[3])
    local lua=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3])
    if not tools.C.IsOrderSelectableFor('AssignCommander',id) then return 'not_selectable' end
    if not tools.env.GetComponentData(lua,'assignedpilot') then return 'no_pilot' end
    local commander=type(e[4])=='number' and tools.slot_lua(e[4]) or e[4]=='own_station' and K.own_station(tools) or tools.saved_lua(e[4])
    if not commander then return 'no_commander' end
    tools.C.ResetOrderLoop(id)
    local idx=tools.C.CreateOrder(id,'AssignCommander',false)
    if idx>0 then
     tools.env.SetOrderParam(lua,idx,1,nil,commander)
     tools.env.SetOrderParam(lua,idx,2,nil,e[5] or 'defence')
     tools.env.SetOrderParam(lua,idx,3,nil,e[6] or 1)
     tools.env.SetOrderParam(lua,idx,4,nil,true)
     tools.env.SetOrderParam(lua,idx,5,nil,true)
     tools.env.SetOrderParam(lua,idx,6,nil,true)
     tools.env.SetOrderParam(lua,idx,8,nil,true)
     tools.C.EnableOrder(id,idx)
     if idx~=1 then tools.C.AdjustOrder(id,idx,1,true,false,false) end
    end
    return 'order='..tostring(idx) end
  elseif op=='unassign' then call=function()
    for _,line in ipairs({'bool RemoveCommander2(UniverseID controllableid);','bool EnablePlannedDefaultOrder(UniverseID controllableid, bool checkonly);'}) do pcall(ffi.cdef,line) end
    local id=tools.ship_id(e[3])
    local removed=tools.C.RemoveCommander2(id)
    local idx=tools.C.CreateOrder(id,'Wait',true)
    return 'removed='..tostring(removed)..' wait='..tostring(idx)..' enabled='..tostring(tools.C.EnablePlannedDefaultOrder(id,false)) end
  -- Read only: {tick,'ship_value',SHIP,STATION}: what the map's "Sell ships" would show for a ship of the player's at
  -- that shipyard or wharf: the value, whether the station takes the ship (CanContainerBuildShip), whether it may be
  -- sold, and whether it is docked. (The sale itself: {tick,'build','sell',STATION,SHIP}, the build family's.)
  elseif op=='ship_value' then call=function()
    pcall(ffi.cdef,'bool CanContainerBuildShip(UniverseID containerid, UniverseID shipid);')
    local ship,station=tools.ship_id(e[3]),tools.saved_id(e[4])
    local lua=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3])
    local price=tools.env.GetTotalValue(ship,true,station)
    local sellable,docked=tools.env.GetComponentData(lua,'issellable','isdocked')
    return string.format('price=%.0f takes=%s sellable=%s docked=%s',tonumber(price) or -1,tostring(tools.C.CanContainerBuildShip(station,ship)),
     tostring(sellable and true or false),tostring(docked and true or false)) end
  -- Read only: {tick,'rules_look'}: the player faction's blacklists, fight rules and trade rules (tools.rules_look);
  -- {tick,'rules_has',NAME}: whether one of them has that name: 'has=true kind=K id=N' or 'has=false'.
  elseif op=='rules_look' then call=function() return tools.rules_look() end
  elseif op=='rules_has' then call=function()
    for _,r in ipairs(tools.rules()) do
     if r.name==e[3] then return 'has=true kind='..r.kind..' id='..r.id end
    end
    return 'has=false' end
  -- Read only: {tick,'ship_gap',SHIP,SHIP}: how far apart two ships of one sector are, in metres: 'gap=N'.
  elseif op=='ship_gap' then call=function()
    local a,b=tools.C.GetObjectPositionInSector(tools.ship_id(e[3])),tools.C.GetObjectPositionInSector(tools.ship_id(e[4]))
    return string.format('gap=%.0f',math.sqrt((a.x-b.x)^2+(a.y-b.y)^2+(a.z-b.z)^2)) end
  -- Read only: {tick,'ship_owned',SHIP}: 'mine=true' while that saved ship exists and is the player faction's, else
  -- 'mine=false' with why (gone, dead, or its owner).
  elseif op=='ship_owned' then call=function()
    local row=tools.ship_look(e[3])
    local owner=row:match(' owner=(%S+)')
    if owner=='player' then return 'mine=true' end
    return 'mine=false '..(owner and 'owner='..owner or row:match('^(state=%S+)') or 'unknown') end
  -- Transfers between players (native_gate_transfer.lua; own companies): {tick,'give_ship',SHIP,TO} gives the saved ship
  -- to slot TO, {tick,'give_money',TO,CREDITS} sends whole credits: what the menus' confirmed press sends ('sent' or why
  -- not); the world changes at the apply on every client (TRANSFER_RESULT rows).
  elseif op=='give_ship' or op=='give_money' then call=function()
    local tr=X4LAN_TRANSFER
    if type(tr)~='table' then return 'off' end
    local ok,why
    -- SHIP 'slot': the ship this client's player sits in (its gift is refused at the apply: a player aboard)
    if op=='give_ship' then ok,why=tr.give_ship(e[3]=='slot' and tools.slot_id(tools.own_slot) or tools.saved_id(e[3]),e[4])
    else ok,why=tr.give_money(e[3],e[4]) end
    return ok and 'sent' or 'refused why='..tostring(why) end
  -- Read only, scoped (K.SCOPED): {tick,'transfer_look'}: this client's own company as its menus read it (its faction
  -- view: its company is 'player'): money (the account), ships and stations (X4's own counts), given: the players whose
  -- last flown ship is another player's company's now (gate.ui_trade_given; '-' none). The transfer scenarios' own-window
  -- read (company_look's name is taken twice in some trees).
  elseif op=='transfer_look' then call=function()
    for _,decl in ipairs({'uint32_t GetNumAllFactionShips(const char* factionid);','uint32_t GetNumAllFactionStations(const char* factionid);'}) do
      pcall(tools.ffi.cdef,decl)
    end
    local function try(f) local ok,v=pcall(f);return ok and tostring(v) or 'err' end
    return 'money='..try(function() return string.format('%.0f',tonumber(tools.env.GetPlayerMoney())) end)..
      ' ships='..try(function() return tonumber(tools.C.GetNumAllFactionShips('player')) end)..
      ' stations='..try(function() return #(tools.env.GetContainedStationsByOwner('player',nil,true) or {}) end)..
      ' given='..try(function()
        local gone={}
        for k=1,tools.slots do if tools.gate.ui_trade_given(k)==1 then gone[#gone+1]=k end end
        return #gone>0 and table.concat(gone,',') or '-' end) end
  -- Read only, not scoped: {tick,'owner_ships',FACTION}: X4's own count of that faction's ships (the registry the
  -- property list reads), beside the scoped company_look's ships= (a gift's receiver: does its list hold the ship).
  elseif op=='owner_ships' then call=function()
    pcall(tools.ffi.cdef,'uint32_t GetNumAllFactionShips(const char* factionid);')
    return 'faction='..tostring(e[3])..' ships='..tostring(tonumber(tools.C.GetNumAllFactionShips(e[3]))) end
  -- {tick,'give_station',TO,WHICH}: the station's right click 'Give to <player>' confirmed, on a station of this
  -- player's company: WHICH 'first' = the oldest (lowest component ID), 'hq' = the newest: the fixture's headquarters,
  -- made after the station to give (station_ready ... 'hq'; Lua has no headquarters key: MD's apply decides and
  -- refuses it). 'sent code=..' or why not.
  elseif op=='give_station' then call=function()
    local tr=X4LAN_TRANSFER
    if type(tr)~='table' or not tr.company then return 'off' end
    local list={}
    for _,st in ipairs(tools.env.GetContainedStationsByOwner(tr.company(),nil,true) or {}) do
     local id=tonumber((tostring(tools.env.ConvertIDTo64Bit(st)):gsub('ULL$',''))) or 0
     list[#list+1]={code=tostring(tools.env.GetComponentData(st,'idcode')),st=st,id=id}
    end
    if e[4]=='hq' then table.sort(list,function(x,y) return x.id>y.id end) else table.sort(list,function(x,y) return x.id<y.id end) end
    if not list[1] or (e[4]=='hq' and not list[2]) then return 'nobody' end
    local ok,why=tr.give_station(list[1].st,e[3])
    return (ok and 'sent' or 'refused why='..tostring(why))..' code='..list[1].code end
  -- {tick,'give_crew',FROM,TO_SHIP,TO,COUNT}: the crew transfer page's Confirm between this player's ship FROM and
  -- slot TO's ship TO_SHIP (saved IDs) with the first COUNT service crew / marines of FROM chosen ('sent' and their
  -- seeds, or why not); the people move at the apply on every client (TRANSFER_RESULT rows).
  elseif op=='give_crew' then call=function()
    local tr=X4LAN_TRANSFER
    if type(tr)~='table' then return 'off' end
    local people,seeds={},{}
    for _,p in ipairs(tools.ship_people(e[3])) do
     local fits=type(p.name)=='string' and #p.name<=((X4LAN_TRANSFER_CORE or {}).NAME_MAX or 32)   -- a longer name is refused
     if #people<e[6] and (p.role=='service' or p.role=='marine') and fits then
      people[#people+1]={name=p.name,role=p.role};seeds[#seeds+1]=p.role..':'..(tostring(p.seed):gsub('ULL$',''))
     end
    end
    if #people==0 then return 'nobody' end
    local ok,why=tr.give_crew(tools.ship_id(e[3]),tools.ship_id(e[4]),e[5],people)
    return (ok and 'sent' or 'refused why='..tostring(why))..' people='..table.concat(seeds,',') end
  -- {tick,'crew_move',FROM,TO[,ROLE[,CHECK]]}: the crew transfer menu's confirm with one crew member of FROM (the first
  -- of that role) moved to TO and nobody back, no captain involved (PerformCrewExchange2); CHECK true: the menu's
  -- question only ("could this be done": the reason, '-' for none).
  elseif op=='crew_move' then call=function()
    pcall(ffi.cdef,'UICrewExchangeResult PerformCrewExchange2(UniverseID controllableid, UniverseID partnercontrollableid, NPCSeed* npcs, uint32_t numnpcs, NPCSeed* partnernpcs, uint32_t numpartnernpcs, NPCSeed captainfromcontainer, NPCSeed captainfrompartner, bool exchangecaptains, bool checkonly);')
    local person=tools.ship_people(e[3],e[5])[1]
    if not person then return 'nobody' end
    local from,to=tools.ship_id(e[3]),tools.ship_id(e[4])
    local moved=ffi.new('NPCSeed[1]')
    moved[0]=person.seed
    local none=ffi.new('NPCSeed[1]')
    local result=tools.C.PerformCrewExchange2(from,to,moved,1,none,0,0,0,false,e[6]==true)
    local reason=ffi.string(result.reason)
    return (e[6]==true and 'check' or 'moved')..'='..(tostring(person.seed):gsub('ULL$',''))..' role='..person.role..' reason='..(reason=='' and '-' or reason) end
  -- Read only: {tick,'deploy_look'[,SHIP]}: the player faction's deployables in space and what that ship still holds.
  elseif op=='deploy_look' then call=function() return tools.deploy_look(e[3]) end
  -- Read only: {tick,'keys_look',SLOT}: what that player's item keys change: its ship's flares and deployables left, the drones'
  -- armed states (defence, transport, ore, gas), the faction's deployables in space (tools.keys_look; scenario keys).
  elseif op=='keys_look' then call=function() return tools.keys_look(e[3]) end
  -- Read only, for a chain: {tick,'deploy_count',KIND}: how many units of that kind ('Satellites', 'NavBeacons',
  -- 'ResourceProbes', 'Mines', 'LaserTowers') this client's own ship holds, and how many fewer than at the first
  -- asking: 'left=N launched=M' (the first asking answers launched=0).
  elseif op=='deploy_count' then call=function()          -- (a fourth value: another ship of the player's, a saved ID)
    local now=tools.deploy_held(e[4] or tools.own_slot,e[3])
    local key=e[3]..(e[4] and ':'..tostring(e[4]) or '')
    tools.deploy_base=tools.deploy_base or {}
    tools.deploy_base[key]=tools.deploy_base[key] or now
    return 'left='..now..' launched='..(tools.deploy_base[key]-now)..' kind='..tostring(e[3]) end
  -- Mining, as the interact menu's "Mine" on a place of a sector (SHIP: a saved ID):
  --   {tick,'mine_spot',SECTOR,WARE,SHIP}: read only, the place the scripted click goes to (tools.mine_spot)
  --   {tick,'mine',SHIP,WARE,SECTOR}: menu.orderMining there: the selectable check, the hold's capacity for the ware,
  --     the MiningPlayer order
  --   {tick,'cargo_gain',SHIP}: read only, what the ship's hold has gained since this op first asked ('gain=N total=M')
  elseif op=='mine_spot' then call=function()
    local spot=tools.mine_spot(e[3],e[4],e[5])
    if not spot then
     -- what the sector does yield near the ship, so a report says whether it has resources at all
     local seen={}
     for ware,s in pairs(tools.mine_scan and tools.mine_scan(e[3],e[5]) or {}) do seen[#seen+1]=ware..':'..s.amount..'@'..math.floor(math.sqrt(s.d)/1000)..'km' end
     table.sort(seen)
     return 'no_spot yields='..(#seen>0 and table.concat(seen,',') or 'none')
    end
    return string.format('at=%.0f/%.0f/%.0f yield=%d away=%.0f',spot.x,spot.y,spot.z,spot.amount,math.sqrt(spot.d)) end
  elseif op=='mine' then call=function()
    pcall(ffi.cdef,'bool IsOrderSelectableFor(const char* orderdefid, UniverseID controllableid);')
    local id,lua=tools.ship_id(e[3]),tools.saved_lua(e[3])
    if not tools.C.IsOrderSelectableFor('MiningPlayer',id) then return 'not_selectable' end
    if not tools.env.GetComponentData(lua,'assignedpilot') then return 'no_pilot' end
    if not ((tonumber(tools.env.GetWareCapacity(lua,e[4],true)) or 0)>0) then return 'no_capacity' end
    local spot=tools.mine_spot(e[5],e[4],e[3])
    if not spot then return 'no_spot' end
    return 'order='..tostring(tools.env.CreateOrder(lua,'MiningPlayer',{destination={tools.saved_lua(e[5]),{spot.x,spot.y,spot.z}},ware=e[4]},false,false,false))..
     string.format(' at=%.0f/%.0f/%.0f yield=%d',spot.x,spot.y,spot.z,spot.amount) end
  -- Read only: {tick,'ship_moved',SHIP,METRES}: how far the ship is from where this op first saw it, in its sector's
  -- frame: 'moved=true|false distance=N' (a ship that changed sector counts as moved).
  elseif op=='ship_moved' then call=function()
    pcall(ffi.cdef,'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);')
    local id=tools.ship_id(e[3])
    local p=tools.C.GetObjectPositionInSector(id)
    local sector=tostring(tools.C.GetContextByClass(id,'sector',false))
    tools.moved_base=tools.moved_base or {}
    local base=tools.moved_base[e[3]]
    if not base then base={x=p.x,y=p.y,z=p.z,sector=sector};tools.moved_base[e[3]]=base end
    local d=math.sqrt((p.x-base.x)^2+(p.y-base.y)^2+(p.z-base.z)^2)
    local away=sector~=base.sector
    return 'moved='..tostring(away or d>=(e[4] or 1000))..' distance='..math.floor(d)..(away and ' sector=other' or '') end
  elseif op=='cargo_gain' then call=function()
    local cargo=tools.env.GetComponentData(tools.saved_lua(e[3]),'cargo')
    local total=0
    for _,amount in pairs(type(cargo)=='table' and cargo or {}) do total=total+amount end
    tools.cargo_base=tools.cargo_base or {}
    tools.cargo_base[e[3]]=tools.cargo_base[e[3]] or total
    return 'gain='..(total-tools.cargo_base[e[3]])..' total='..total end
  -- A deployable this client's script launched, as the interact menu treats a selected one (MACRO names the kind):
  --   {tick,'deploy_mark',MACRO}: notes the newest one of that macro as this script's ('marked=ID')
  --   {tick,'deployable_look',MACRO}: read only: 'state=ok active=true|false' or 'state=gone'
  --   {tick,'deployable_active',MACRO,BOOL}: "Activate" / "Deactivate" (menu.buttonActivateDeployables: ActivateObject
  --     when its state is the other one)
  --   {tick,'deployable_destroy',MACRO}: "Self-destruct" (menu.buttonSelfDestructDeployables: SelfDestructComponent)
  elseif op=='deploy_mark' then call=function() return 'marked='..tostring(tools.deploy_mark(e[3])) end
  --   {tick,'deploy_goto',MACRO,{X,Y,Z}}: test only, this player's ship put at that spot (metres) of the marked one's own frame,
  --     looking at it (MD MtGoto, as goto_obj): a flight into it from there picks it up again ('gone': not out any more)
  --   {tick,'drop_goto',METRES}: test only, the same behind the nearest ware container this player's ship sees (MD MtGotoDrop)
  --   {tick,'edge_goto',KM,DEGREES}: test only, this player's ship KM beyond its sector's core in that direction, looking out (MtGotoEdge)
  elseif op=='edge_goto' then call=function()
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto_edge',tonumber(e[3]) or 20,tonumber(e[4]) or 0)
    return 'goto' end
  elseif op=='drop_goto' then call=function()
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto_drop',tonumber(e[3]) or 60)
    return 'goto' end
  elseif op=='deploy_goto' then call=function()
    local lua=tools.deploy_own(e[3]);local at=e[4] or {}
    if not lua then return 'gone' end
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto',lua,{tonumber(at[1]) or 0,tonumber(at[2]) or 0,tonumber(at[3]) or 0})
    return 'goto' end
  elseif op=='deployable_look' then call=function()
    local lua=tools.deploy_own(e[3])
    if not lua then return 'state=gone ' end
    return 'state=ok active='..tostring(tools.env.GetComponentData(lua,'isactive') and true or false)..' ' end
  elseif op=='deployable_active' or op=='deployable_destroy' then call=function()
    for _,line in ipairs({'void ActivateObject(UniverseID objectid, bool active);','void SelfDestructComponent(UniverseID componentid);'}) do pcall(ffi.cdef,line) end
    local lua,id=tools.deploy_own(e[3])
    if not lua then return 'gone' end
    if op=='deployable_destroy' then tools.C.SelfDestructComponent(id);return 'ffi' end
    local want=e[4] and true or false
    if (tools.env.GetComponentData(lua,'isactive') and true or false)==want then return 'already' end
    tools.C.ActivateObject(id,want);return 'ffi' end
  -- {tick,'ship_name',SHIP,NAME}: the map's rename confirm for a ship of the player's (a slot or a saved ID).
  elseif op=='ship_name' then call=function()
    local lua=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3])
    tools.env.SetComponentName(lua,e[4]);return 'named' end
  -- Test only (MD Hull, canonical): {tick,'hull_set',SHIP,PERCENT}: that ship's hull (a slot or a saved ID).
  -- Test only, read only (MD RefitWhy, canonical): {tick,'refit_why',STATION}: the station's queued builds with the parts
  -- of its ship trader's test for starting an upgrade (rows UI_REPLAY_REFIT_WHY*).
  elseif op=='refit_why' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','RefitWhy',{station=tools.saved_lua(e[3])});return 'lua' end
  -- Test only, read only (MD DockApproach, canonical): {tick,'dock_approach',SLOT}: where X4's landing check wants that
  -- slot's ship before it lands on its assigned dock (get_docking_approach_pos) and where the ship is, in the dock's
  -- frame; the probe keeps the answer (tools.dock_approach[SLOT]) for dock_station's route.
  elseif op=='dock_approach' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','DockApproach',{ship=tools.slot_lua(e[3]),slot=e[3]});return 'lua' end
  -- Test fixture (MD DockWarp, canonical): {tick,'dock_warp',SLOT[,UP[,AHEAD]]}: that slot's ship UP metres (30) over the
  -- dock it was assigned and AHEAD metres (0) along the dock's z, facing along it, at rest, as if a person had flown
  -- it there (within the docking computer's reach; X4's own check then lands it).
  -- Test fixture (MD SectorWarp, canonical): {tick,'sector_warp',SLOT,SECTOR_MACRO[,X,Y,Z]}: that slot's ship into that
  -- sector at X,Y,Z metres (0), at rest: the players far apart (other clusters) for a test. SLOT may be a saved ID (a
  -- string): that ship (a fleet ship put beyond a forbidden sector, company_ai; its row says slot=0).
  elseif op=='sector_warp' then call=function()
    local saved=type(e[3])=='string'
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','SectorWarp',{ship=saved and tools.saved_lua(e[3]) or tools.slot_lua(e[3]),slot=saved and 0 or e[3],
      sector=e[4],x=e[5] or 0,y=e[6] or 0,z=e[7] or 0});return 'lua' end
  elseif op=='dock_warp' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','DockWarp',{ship=tools.slot_lua(e[3]),slot=e[3],up=e[4] or 30,ahead=e[5] or 0});return 'lua' end
  -- Test cheat (MD God, canonical): {tick,'god',SLOT}: that slot's ship cannot lose its hull (X4's own minimum hull, 100 %).
  elseif op=='god' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','God',{ship=tools.slot_lua(e[3])});return 'lua' end
  -- Test fixture (MD Research, canonical): {tick,'research_add',SET}: X4's add_research of a set of wares (the player's
  -- research, as a start or the story gives it): 'teleport' = the teleportation research and its three ranges.
  elseif op=='research_add' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Research',{set=e[3]});return 'lua' end
  -- Test fixture (MD WorldKnown, canonical; bug-research-3): {tick,'world_known',ITEM,ADD}: a world research as X4's Xenon
  -- crisis gives it to X4's player (ADD 1: the researchables entry) and takes it back at its end (ADD 0: the research and
  -- the entry), in X4's player's frame.
  elseif op=='world_known' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','WorldKnown',{i=e[3],a=e[4]});return 'lua' end
  -- Read only, scoped: {tick,'tp_why',SHIP[,FORCE]}: X4's own answer for this client's player to the map's Teleport onto
  -- SHIP (a slot or a saved ID): CanTeleportPlayerTo (granted, instorage, research, range, size, slot, malfunction).
  -- Read only, scoped: {tick,'interact_n',SHIP}: how many player actions X4 offers on SHIP's interact menu for this client's
  -- player (GetNumCompSlotPlayerActions; 0 = the menu closes at once: 'no actions found').
  elseif op=='interact_n' then call=function()
    pcall(ffi.cdef,'typedef struct { UniverseID component; const char* connection; } UIComponentSlot;')
    pcall(ffi.cdef,'uint32_t GetNumCompSlotPlayerActions(UIComponentSlot compslot);')
    local cs=ffi.new('UIComponentSlot');cs.component=K.tp_target(tools,e[3]);cs.connection=''
    return 'interact_n='..tostring(tools.C.GetNumCompSlotPlayerActions(cs))..' target='..(tostring(cs.component):gsub('ULL$',''))..' '..tools.foot_where() end
  -- Test only, read only (scoped; tele-4, 13 Dec): {tick,'body_at'}: where this client's own player's body is in its
  -- sector (X4's GetObjectPositionInSector of GetPlayerID): a walk moves it, a teleport too.
  elseif op=='body_at' then call=function()
    if not tools.body_cdef then   -- once: asked every step, the declarations filled LuaJIT's table of C types after about 5,000 steps
      tools.body_cdef=true
      pcall(ffi.cdef,'typedef struct { float x; float y; float z; float yaw; float pitch; float roll; } UIPosRot;')
      pcall(ffi.cdef,'UIPosRot GetObjectPositionInSector(UniverseID objectid);')
      pcall(ffi.cdef,'UniverseID GetPlayerContainerID(void);')
      pcall(ffi.cdef,'UIPosRot GetPositionalOffset(UniverseID positionalid, UniverseID spaceid);')
    end
    local ok,p=pcall(tools.C.GetObjectPositionInSector,tools.C.GetPlayerID())
    if not ok then return 'body_at=error '..tostring(p) end
    -- ...and its place in the frame of the container it stands in (X4's GetPositionalOffset; tele-live-1: the sector
    -- position reads 0 for a player on foot): a fall through a floor shows as a falling y.
    local ok2,o=pcall(tools.C.GetPositionalOffset,tools.C.GetPlayerID(),tools.C.GetPlayerContainerID())
    return string.format('body_at=%.2f/%.2f/%.2f',p.x,p.y,p.z)..(ok2 and string.format(' off=%.2f/%.2f/%.2f',o.x,o.y,o.z) or ' off=error') end
  -- Test only, read only (scoped; view-9, 13 Dec): {tick,'view_alive'}: the picture's precondition after a teleport: the
  -- zone this client's player stands in and how many of the latched view points are in that zone (0: a zone nobody's view
  -- point brings: no attention, no scene, a black window), and the view points row's follow=/here= when the gate has them.
  elseif op=='view_alive' then call=function()
    pcall(ffi.cdef,'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);')
    local function num(v) return (tostring(v):gsub('ULL$','')) end
    local player=tools.C.GetPlayerID()
    local zone=num(tools.C.GetContextByClass(player,'zone',false))
    local row=tools.gate.view_points_status and tostring(tools.gate.view_points_status()) or ''
    local ids,inside,total=row:match(' ids=([^ ]*)'),0,0
    for hex in (ids or ''):gmatch('[0-9a-f]+') do
      total=total+1
      local ok,z=pcall(tools.C.GetContextByClass,ffi.new('UniverseID',tonumber(hex,16)),'zone',true)
      if ok and num(z)==zone then inside=inside+1 end
    end
    return string.format('view_alive zone=%s points=%d in_zone=%d %s %s %s',zone,total,inside,row:match('follow=[^ ]*') or 'follow=-',
      row:match('here=[^ ]*') or 'here=-',tools.foot_where()) end
  elseif op=='tp_why' then call=function()
    pcall(ffi.cdef,'const char* CanTeleportPlayerTo(UniverseID controllableid, bool allowcontrolling, bool force);')
    local id=K.tp_target(tools,e[3])
    return 'tp_why='..ffi.string(tools.C.CanTeleportPlayerTo(id,false,e[4] and true or false))..' target='..(tostring(id):gsub('ULL$','')) end
  -- Test only (MD Destroy; a deliberate one-client difference): {tick,'contain_destroy',SAVED}: that ship gone, on the
  -- clients whose plan holds it (one of them: their worlds part there). {tick,'contain_named',NAME,OWNER}: the same by name.
  elseif op=='contain_destroy' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Destroy',{ship=tools.saved_lua(e[3])});return 'lua' end
  elseif op=='hull_set' then call=function()
    local lua=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3])
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Hull',{ship=lua,percent=e[4]});return 'lua' end
  -- Test fixture (MD Licence, canonical: in every client's plan at the same tick; kill rewards, 3 Dec):
  -- {tick,'police_licence',SLOT}: the players' faction gets the police licence of the police of slot SLOT's ship's zone
  -- (X4 then rewards a kill of that police's enemies: md/notifications.xml IllegalActivity). Row LICENCE_SET.
  elseif op=='police_licence' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Licence',{ship=tools.slot_lua(e[3])});return 'lua' end
  -- Test fixture (MD PlaceTree, canonical; a world scene per player, 3 Dec): {tick,'place_tree',1} arms the fixture's
  -- world tree of the Hyperion sighting's shape, {tick,'place_tree',0} makes it wait again. Rows PLACETREE_*.
  elseif op=='place_tree' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','PlaceTree',{on=(e[3]==1 or e[3]==true) and 1 or 0});return 'lua' end
  -- Test only (MD Friendly, canonical: in every client's plan at the same tick; friendly fire, 24 Nov):
  -- {tick,'friendly',SLOT,NAME[,FACTION[,MACRO[,METRES[,PILOT[,SHIELD[,HULL[,HOLD[,FLOOR[,SIDE[,RESPONSE[,UNARMED[,SKILL]]]]]]]]]]]]}: a ship of FACTION (terran)
  -- with its pilot (PILOT 0: none, it stays put; SHIELD 0: its shield down at the start; HULL: its hull percentage; HOLD 1: its
  -- pilot waits where it is; FLOOR: its minimum hull percentage), called NAME, METRES (400) straight ahead of slot SLOT's ship
  -- (MACRO: ship_ter_m_corvette_01_a_macro) and SIDE metres (0) to its right; RESPONSE: its pilot's answer to being attacked
  -- (the signal 'attacked': 'attack' fights back and never flees, as a ship set so does for player 1 too); UNARMED 1: its guns
  -- and turrets removed (X4's 'fight' answer needs firepower); SKILL: its pilot's skills (0..15) all set to that (a pilot
  -- of little skill never flees on X4's 'auto' answer, and is likelier to bail).
  -- {tick,'target_named',NAME[,FACTION]}: this
  -- client's player targets the ship of that name and owner (the soft target, as a click on it).
  -- Test only (MD RepairFixture, canonical: in every client's plan at the same tick; the suitrepair action test):
  -- {tick,'repair',SLOT,STEP[,NAME[,MISSING[,METRES]]]}: STEP 'ship' an own cargo drone without a pilot called NAME,
  -- METRES ahead of slot SLOT's suit, MISSING hull points short of its maximum; 'station' an own station (X4's
  -- scenario_spacesuit_station plan) 2.5 km ahead, one module MISSING points short, the suit put 10 m off that module facing
  -- it; 'leak' a data leak on that station at 95 % hull (as X4's spacesuit scenario sets its leaks), the suit put 8 m off
  -- it facing it; 'probe' one row of what the slot's targets hold now (REPAIR_PROBE, every client the same).
  elseif op=='repair' then call=function()
    local t={n=tools.slot_lua(e[3]),k=e[3],s=e[4]}
    if e[5] then t.a=e[5] end
    if e[6] then t.m=e[6] end
    if e[7] then t.d=e[7] end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Repair',t);return 'lua' end
  elseif op=='friendly' then call=function()
    -- short keys, defaults left out: a UI event must fit one replay event (UIREP_EVENT_FIT, 160 bytes)
    local t={n=tools.slot_lua(e[3]),a=e[4],d=e[7] or 400,p=e[8]~=0,s=e[9]==0,w=e[11]==1}
    if e[5] and e[5]~='terran' then t.f=e[5] end
    if e[6] and e[6]~='ship_ter_m_corvette_01_a_macro' then t.m=e[6] end
    if e[10] then t.h=e[10] end
    if e[12] then t.k=e[12] end
    if e[13] and e[13]~=0 then t.x=e[13] end
    if e[14] and e[14]~='auto' then t.r=e[14] end   -- X4's own answer left out (one replay event holds 160 bytes)
    if e[15]==1 then t.u=1 end
    if e[16] then t.q=e[16] end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Friendly',t);return 'lua' end
  -- Test only (MD Hostile, canonical by its UI event; enemy AI per player, 25 Nov):
  -- {tick,'hostile',SLOT,NAME[,FACTION[,MACRO[,METRES[,COUNT[,PURPOSE[,WARP[,FLOOR[,ORDER]]]]]]]]}: COUNT (2) armed ships
  -- of FACTION (xenon, MACRO ship_xen_s_fighter_02_a_macro) with their pilots and X4's Patrol order (ORDER 'recon':
  -- Recon), METRES (3000) ahead of slot SLOT's ship, called NAME 1..COUNT (NAME '' or nil: X4's own names); PURPOSE 1: they look for trade ships only; WARP: a sector macro the slot's
  -- ship is first put in (100 km, 0, -56 km; its protectors wait where they were); FLOOR: the slot ship's minimum hull
  -- percentage; ORDER 'wait': X4's Wait (they hold still); DISARM (a hull percentage): every turret and gun wrecked, no
  -- shield, the hull at DISARM (a boarding target as a player leaves it before the pods go).
  elseif op=='hostile' then call=function()
    -- macros travel without 'ship_'/'cluster_' and '_macro' (MD puts them back), defaults not at all
    local function short(m) return type(m)=='string' and (m:gsub('^ship_',''):gsub('^cluster_',''):gsub('_macro$','')) or m end
    local t={n=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3])}   -- SLOT: a slot, or a saved ID
    if type(e[4])=='string' and e[4]~='' then t.a=e[4] end   -- no NAME: the ships keep X4's own names
    if e[5] and e[5]~='xenon' then t.f=e[5] end
    if e[6] and short(e[6])~='xen_s_fighter_02_a' then t.m=short(e[6]) end
    if e[7] and e[7]~=3000 then t.d=e[7] end
    if e[8] and e[8]~=2 then t.c=e[8] end
    if e[9]==1 then t.u=1 end
    if e[10] and e[10]~='' then t.w=short(e[10]) end   -- '': no warp (a FLOOR after it)
    if e[11] then t.k=e[11] end
    if e[12] and e[12]~='patrol' then t.o=e[12] end
    if e[13] then t.x=e[13] end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Hostile',t);return 'lua' end
  -- Test fixture (MD Tide, canonical by its UI event: the same row in every client's plan at the same tick; the chat's
  -- death lines, 27 Nov): {tick,'tide'}: Tides of Avarice's Tide comes now. The celestial body of its systems
  -- (cluster_500) goes from calm to its warning (X4's own 60 s transition) and on to the wave, as the DLC's own
  -- RequestPhase_Wave makes it; the wave's region (wave_active) damages what is out in the open for about 60 s.
  -- Rows TIDE_START, TIDE_PHASE; TIDE_REFUSED without the DLC's systems.
  elseif op=='tide' then call=function() tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Tide',{});return 'lua' end
  -- {tick,'slot_near',SLOT,OTHER[,METRES]}: test fixture (canonical by its UI event; MD SlotNear): slot SLOT's ship
  -- METRES (5000) to the right of slot OTHER's ship, facing as it does.
  elseif op=='slot_near' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','SlotNear',{s=tools.slot_lua(e[3]),o=tools.slot_lua(e[4]),d=e[5] or 5000});return 'lua' end
  -- {tick,'slot_face',SLOT,OTHER,AHEAD,RIGHT[,LOOK_AHEAD,LOOK_RIGHT]}: test fixture (canonical by its UI event; MD
  -- SlotFace; player colours, 27 Nov): slot SLOT's ship AHEAD metres in front of slot OTHER's ship and RIGHT to its
  -- right, looking at that point of OTHER's frame (default OTHER's ship), so the players see each other.
  elseif op=='slot_face' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','SlotFace',{s=tools.slot_lua(e[3]),o=tools.slot_lua(e[4]),a=e[5] or 300,r=e[6] or 0,la=e[7] or 0,lr=e[8] or 0})
    return 'lua' end
  -- Test only, read only (player colours, 27 Nov): {tick,'colour_look'}: the gate's status (players/player_colours.h:
  -- the target system's entries, its new statuses, the map's and the radar's answers) and, with the map open, the colour
  -- its lists give each slot's ship (menu_map getObjectColor, wrapped by S.player_colours).
  elseif op=='colour_look' then call=function()
    local parts={'status=['..tostring(tools.gate.player_colours_status and tools.gate.player_colours_status() or '-')..']'}
    local menu=tools.menu('MapMenu')
    for k=1,tools.slots or 0 do
     local found,ship=pcall(tools.slot_id,k)
     local id=found and ship and (tostring(ship):gsub('ULL$','')) or nil
     local text='slot'..k..'='..(id or 'none')
     if menu and id and type(menu.getObjectColor)=='function' then
      local ok,c=pcall(menu.getObjectColor,tools.env.ConvertStringTo64Bit(id))
      if ok and type(c)=='table' then text=text..'/map='..tostring(c.r)..','..tostring(c.g)..','..tostring(c.b) end
     end
     parts[#parts+1]=text
    end
    return table.concat(parts,' ') end
  -- Test only (this client's open map): {tick,'map_zoom',METRES[,SAVED]}: the map's camera that far from this client's
  -- own ship (or the object of that saved ID), centred on it (the map's own SetFocusMapComponent /
  -- SetMapTargetDistance), its first-open hint closed first.
  -- Test only (this client's open map): {tick,'map_station',METRES[,TAB]}: the map's camera on this client's own player's
  -- station (K.own_station), METRES away, the station selected as a click on it selects it, and the left bar on TAB
  -- (default 'propertyowned': the property list with the station's rows).
  elseif op=='map_station' then call=function()
    local menu=tools.menu('MapMenu')
    if not menu or not menu.holomap or menu.holomap==0 then return 'no_map' end
    if menu.contextMenuMode and menu.closeContextMenu then pcall(menu.closeContextMenu) end
    for _,line in ipairs({'void SetFocusMapComponent(UniverseID holomapid, UniverseID componentid, bool resetplayerpan);',
      'void SetMapTargetDistance(UniverseID holomapid, float distance);','void SetSelectedMapComponent(UniverseID holomapid, UniverseID componentid);'}) do pcall(ffi.cdef,line) end
    local station=K.own_station(tools)
    if not station then return 'no_station' end
    local id=tools.env.ConvertIDTo64Bit(station)
    tools.C.SetFocusMapComponent(menu.holomap,id,true)
    tools.C.SetMapTargetDistance(menu.holomap,tonumber(e[3]) or 8000)
    local tab=e[4] or 'propertyowned'
    if type(menu.buttonToggleObjectList)=='function' and menu.infoTableMode~=tab then pcall(menu.buttonToggleObjectList,tab,nil,true) end
    local selected=pcall(tools.C.SetSelectedMapComponent,menu.holomap,id)
    return 'station='..tostring(tools.env.GetComponentData(station,'idcode'))..' distance='..tostring(tonumber(e[3]) or 8000)..
     ' tab='..tostring(menu.infoTableMode)..' selected='..tostring(selected) end
  elseif op=='map_zoom' then call=function()
    local menu=tools.menu('MapMenu')
    if not menu or not menu.holomap or menu.holomap==0 then return 'no_map' end
    if menu.contextMenuMode and menu.closeContextMenu then pcall(menu.closeContextMenu) end
    for _,line in ipairs({'void SetFocusMapComponent(UniverseID holomapid, UniverseID componentid, bool resetplayerpan);',
      'void SetMapTargetDistance(UniverseID holomapid, float distance);','UniverseID GetPlayerObjectID(void);'}) do pcall(ffi.cdef,line) end
    local focus=e[4] and tools.saved_id(e[4]) or tools.C.GetPlayerObjectID()
    if not focus or focus==0 then return 'no_object' end
    tools.C.SetFocusMapComponent(menu.holomap,focus,true)
    tools.C.SetMapTargetDistance(menu.holomap,tonumber(e[3]) or 2000)
    return 'zoom='..tostring(tonumber(e[3]) or 2000)..(e[4] and ' on='..tostring(e[4]) or '') end
  -- Test only (MD TurretWatch / TurretLook, canonical by its UI event; turrets per player, 25 Nov):
  -- {tick,'turret_watch',SLOT[,SECONDS]}: count that slot ship's attacks by target and weapon kind (TURRET_WATCH rows);
  -- {tick,'turret_look',SLOT}: one TURRET_LOOK row of its turrets, modes, pilot and defence entity.
  elseif op=='turret_watch' or op=='turret_look' then call=function()
    local t={s=tools.slot_lua(e[3]),k=e[3]}
    if op=='turret_watch' and e[4] then t.t=e[4] end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay',op=='turret_watch' and 'TurretWatch' or 'TurretLook',t);return 'lua' end
  -- A player's cover and its ship's stance (players/slots/cover_slots.h; 25 Nov):
  --   {tick,'cover_look',SLOT}: canonical, read only: SLOT's cover as the simulation holds it (its ship's and its player's
  --     cover owner, the ship's cover ability, the last chosen faction, can=1 when the cooldown is over, the last key's
  --     notice state);
  --   {tick,'cover_ui'}: scoped, read only: what this client's docked menu and HUD read (the four readers for its own
  --     ship, the menus' "player is covered");
  --   {tick,'cover_button'[,FACTION]}: scoped, as the docked menu's cover button (menu_docked.lua buttonCover: the
  --     ship's ability faction to put on, "" to take it off, its default the button's own choice); FACTION for the
  --     dropdown of a ship that may take any cover;
  --   {tick,'cover_key'} / {tick,'stance_key'}: this client's TOGGLE_COVER / TOGGLE_STANCE key;
  --   {tick,'stance_set',STANCE}: scoped, the docked menu's stance dropdown;
  --   {tick,'cover_blow',SLOT[,SCANNED]}: canonical (MD CoverBlow): SLOT's ship is told to lose its cover, as an
  --     attacker that saw it or a police scan tells it (SCANNED 1: as a scan);
  --   {tick,'cover_trigger',SLOT,FACTION}: canonical (MD CoverTrigger): SLOT's ship gets FACTION's scripted cover as a
  --     story or an envoy ship's order gives one (md.Cover's TriggerCover).
  elseif op=='cover_look' then call=function() return tostring(tools.gate.cover_slots_look and tools.gate.cover_slots_look(e[3])) end
  -- Test only (scoped, read only): what this client's HUD weapon panel reads (ui/core/lua/crosshair handling.lua's
  -- updateWeaponPanel): the occupied ship's stance block, the active groups and, per primary (p) and secondary (s) weapon,
  -- GetWeaponDetails3's active flag, mode, damage, heat and reload: p<i>=<active>/<mode>/<damage>/<heat%>/<reload%>.
  elseif op=='hud_weapons' then call=function()
    local ffi,C=tools.ffi,tools.C
    for _,line in ipairs({'UniverseID GetPlayerOccupiedShipID(void);','bool IsObjectShootingDisabledByStanceOnly(UniverseID objectid);',
                          'uint32_t GetActivePrimaryWeaponGroup();','uint32_t GetActiveSecondaryWeaponGroup();','size_t GetNumPrimaryWeapons();',
                          'size_t GetNumSecondaryWeapons();',
                          'typedef struct { const char* icon; uint32_t damageState; bool active; bool usesAmmo; uint32_t ammo; int32_t currentclip; '..
                          'int32_t maxclip; uint32_t mode; float reloadPercent; bool isAutoReloading; double clipReloadTime; uint32_t heatState; '..
                          'float heatPercent; float nextShotHeatPercent; float lockPercent; uint64_t counterMeasureTarget; } WeaponDetails4;',
                          'WeaponDetails4 GetWeaponDetails3(size_t weaponnum, bool issecondary);'}) do
     pcall(ffi.cdef,line)
    end
    local ship=C.GetPlayerOccupiedShipID()
    if ship==0 then return 'no_ship' end
    local out={'ship='..tostring(ship):gsub('ULL$',''),'stance='..tostring(C.IsObjectShootingDisabledByStanceOnly(ship)),
               'groups='..tonumber(C.GetActivePrimaryWeaponGroup())..'/'..tonumber(C.GetActiveSecondaryWeaponGroup())}
    for _,secondary in ipairs({false,true}) do
     local n=tonumber(secondary and C.GetNumSecondaryWeapons() or C.GetNumPrimaryWeapons()) or 0
     for i=1,math.min(n,8) do
      local d=C.GetWeaponDetails3(i,secondary)
      out[#out+1]=string.format('%s%d=%d/%d/%d/%.0f/%.0f',secondary and 's' or 'p',i,d.active and 1 or 0,tonumber(d.mode),tonumber(d.damageState),
                                tonumber(d.heatPercent),tonumber(d.reloadPercent))
     end
    end
    return table.concat(out,' ')
   end
  elseif op=='cover_ui' or op=='cover_button' or op=='stance_set' then call=function()
    local ffi,C=tools.ffi,tools.C
    for _,line in ipairs({'UniverseID GetPlayerOccupiedShipID(void);','const char* GetObjectCoverAbilityFaction(UniverseID shipid);',
                          'bool IsPlayerCoverable(UniverseID controllableid);','bool CanPlayerActivateCoverAbility(void);',
                          'const char* GetPlayerCoverFaction(void);','void SetObjectCoverFaction(UniverseID objectid, const char* factionid);',
                          'void SetPlayerLastCoverFaction(const char* factionid);','bool CanShipSwitchStance(UniverseID shipid);',
                          'const char* GetShipActiveStance(UniverseID shipid);','void SetShipStance(UniverseID shipid, const char* stanceid);'}) do
     pcall(ffi.cdef,line)
    end
    local ship=C.GetPlayerOccupiedShipID()
    if ship==0 then return 'no_ship' end
    local ability=ffi.string(C.GetObjectCoverAbilityFaction(ship))
    local coverable=C.IsPlayerCoverable(ship)
    local current=ffi.string(C.GetPlayerCoverFaction())
    if op=='cover_ui' then
     local covered=type(tools.env.Helper)=='table' and tools.env.Helper.isPlayerCovered and tools.env.Helper.isPlayerCovered()
     return 'ability='..(ability~='' and ability or '-')..' coverable='..tostring(coverable)..' can='..tostring(C.CanPlayerActivateCoverAbility())..
      ' cover='..(current~='' and current or '-')..' covered='..tostring(covered)..' stance='..ffi.string(C.GetShipActiveStance(ship))..
      ' can_stance='..tostring(C.CanShipSwitchStance(ship))
    end
    if op=='stance_set' then
     if not C.CanShipSwitchStance(ship) then return 'stance_not_now' end
     C.SetShipStance(ship,e[3] or '');return 'stance='..tostring(e[3])
    end
    if not C.CanPlayerActivateCoverAbility() then return 'cooldown' end
    local faction=e[3] or ((current=='') and ability or '')
    if (coverable or faction==ability or faction=='') then
     C.SetObjectCoverFaction(ship,faction)
     if coverable and faction~='' then C.SetPlayerLastCoverFaction(faction) end
     return 'set='..(faction~='' and faction or 'none')..' ability='..(ability~='' and ability or '-')
    end
    return 'refused ability='..(ability~='' and ability or '-') end
  elseif op=='cover_key' then call=function() return tools.gate.pilot_stock_inject('action',0x179,0) end
  elseif op=='stance_key' then call=function() return tools.gate.pilot_stock_inject('action',0x17d,0) end
  elseif op=='cover_blow' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','CoverBlow',{ship=tools.slot_lua(e[3]),scanned=e[4]==1});return 'lua' end
  elseif op=='cover_trigger' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','CoverTrigger',{ship=tools.slot_lua(e[3]),faction=tostring(e[4])});return 'lua' end
  -- {tick,'leak_goto',NAME[,OWNER[,METRES]]}: test fixture (canonical by its UI event): this player's ship (its spacesuit)
  -- METRES (4) in front of the claim signal of the ship of that name and owner (ownerless: abandoned), looking at it (MD
  -- LeakGoto). {tick,'dock_named',NAME[,OWNER]}: this player asks to dock at that ship (RequestDockAt, the ship menu's
  -- "Request docking"; in the presentation scope, as suit_to).
  -- {tick,'suit_dock',NAME[,OWNER[,METRES]]}: test fixture (canonical by its UI event): this player's suit METRES (3) out
  -- from that ship's spacesuit dock, as if flown there (MD SuitDock; after its dock request, suit_to or dock_named).
  elseif op=='leak_goto' or op=='dock_named' or op=='suit_dock' then call=function()
    -- NAME may be a saved ID (16 hex digits): that ship, whoever owns it; or 'elev:K' (a ship an elev_ship made: the
    -- carrier of the carrier tests)
    local saved=type(e[3])=='string' and #e[3]==16 and e[3]:match('^%x+$')
    local elev=type(e[3])=='string' and e[3]:match('^elev:%d+$')
    if elev then
     local ok,digits=pcall(K.ship_digits,tools,e[3])
     local object=ok and tools.env.ConvertStringToLuaID(digits)
     if not object then return 'no_ship elev='..tostring(digits) end
     saved={object}
    end
    for _,object in ipairs(elev and saved or saved and {tools.saved_lua(e[3])} or tools.env.GetContainedObjectsByOwner(e[4] or 'ownerless') or {}) do
     if saved or tools.env.GetComponentData(object,'name')==e[3] then
      local id=tools.env.ConvertIDTo64Bit(object)
      if op=='dock_named' then return tostring(tools.C.RequestDockAt(id,false))..' ship='..(tostring(id):gsub('ULL$','')) end
      if op=='suit_dock' then
       tools.env.AddUITriggeredEvent('X4LAN_UiReplay','SuitDock',{s=tools.slot_lua(tools.own_slot),t=object,d=tonumber(e[5]) or 3})
       return 'suit_dock ship='..(tostring(id):gsub('ULL$',''))
      end
      tools.env.AddUITriggeredEvent('X4LAN_UiReplay','LeakGoto',{s=tools.slot_lua(tools.own_slot),t=object,d=tonumber(e[5]) or 4})
      return 'leak_goto ship='..(tostring(id):gsub('ULL$',''))
     end
    end
    return 'no_ship' end
  -- Read only (scenario provoke): {tick,'friendly_look',NAME}: the ship of that name among the owners it can have here
  -- (terran, then ownerless after its crew bailed, then player once claimed): 'owner=.. hostile=.. enemy=.. hull=..
  -- shield=.. pilot=..' (X4's own readings for this client's player), 'no_ship' when none.
  elseif op=='friendly_look' then call=function()
    for _,owner in ipairs({e[4] or 'terran','ownerless','player'}) do
     for _,object in ipairs(tools.env.GetContainedObjectsByOwner(owner) or {}) do
      if tools.env.GetComponentData(object,'name')==e[3] then
       local hostile,enemy,hull,shield,pilot=tools.env.GetComponentData(object,'ishostile','isenemy','hullpercent','shieldpercent','pilot')
       return 'owner='..owner..' hostile='..tostring(hostile and true or false)..' enemy='..tostring(enemy and true or false)..
        ' hull='..tostring(hull)..' shield='..tostring(shield)..' pilot='..tostring(pilot and pilot~=0 and true or false)..' '
      end
     end
    end
    return 'no_ship' end
  -- Read only (scenario provoke --police): {tick,'rel_look',FACTION}: this client's player faction's relation to FACTION
  -- (X4's UI value, -30..30; inside the presentation scope a player's own company in factions mode).
  elseif op=='rel_look' then call=function() return 'rel='..tostring(tools.env.GetUIRelation(e[3]))..' ' end
  -- Read only (the players' own custom starts: relations per company): {tick,'cards_rel_look',{FACTION,..}}: for every
  -- slot, its ship owner's relation to each FACTION as X4's diplomacy UI names it (GetUIRelationName) and its ally /
  -- enemy flags, read the same way on every client; and this client's own UI value (GetUIRelation, -30..30).
  -- 'slotK=OWNER[FACTION:range/ally/enemy,..] own=FACTION:value,..'
  elseif op=='cards_rel_look' then call=function()
    for _,decl in ipairs({'typedef struct { const char* name; const char* colorid; } RelationRangeInfo;',
                          'RelationRangeInfo GetUIRelationName(const char* fromfactionid, const char* tofactionid);',
                          'bool IsFactionAllyToFaction(const char* factionid, const char* otherfactionid);',
                          'bool IsFactionEnemyToFaction(const char* factionid, const char* otherfactionid);'}) do
      pcall(tools.ffi.cdef,decl)
    end
    local C,env,out=tools.C,tools.env,{}
    local targets=type(e[3])=='table' and e[3] or {}
    for k=1,tools.slots or 1 do
      local ok,row=pcall(function()
        local owner=tostring(env.GetComponentData(tools.slot_lua(k),'owner'))
        local parts={}
        for _,t in ipairs(targets) do
          local okn,info=pcall(C.GetUIRelationName,owner,t)
          local okb,back=pcall(C.GetUIRelationName,t,owner)   -- starts-13: the other direction (X4's name is symmetric)
          parts[#parts+1]=t..':'..(okn and tools.ffi.string(info.name):gsub('%s','_') or 'err')..'/'..
            (C.IsFactionAllyToFaction(owner,t) and 'ally' or '-')..'/'..(C.IsFactionEnemyToFaction(owner,t) and 'enemy' or '-')..
            '/back='..(okb and tools.ffi.string(back.name):gsub('%s','_') or 'err')..'/'..(C.IsFactionEnemyToFaction(t,owner) and 'enemy' or '-')
        end
        return owner..'['..table.concat(parts,',')..']'
      end)
      out[#out+1]='slot'..k..'='..(ok and row or 'err:'..tostring(row):sub(1,60))
    end
    local own={}
    for _,t in ipairs(targets) do local ok,v=pcall(env.GetUIRelation,t); own[#own+1]=t..':'..(ok and tostring(v) or 'err') end
    return table.concat(out,' ')..' own='..table.concat(own,',') end
  -- Read only (starts-mod: a mod's start copied per player): {tick,'faction_counts',{FACTION,..}}: how many ships and
  -- stations each FACTION owns (X4's own counts, GetNumAllFactionShips / GetNumAllFactionStations), read the same way on
  -- every client. 'FACTION:ships=N,stations=M ..'
  elseif op=='faction_counts' then call=function()
    for _,decl in ipairs({'uint32_t GetNumAllFactionShips(const char* factionid);',
                          'uint32_t GetNumAllFactionStations(const char* factionid);'}) do
      pcall(tools.ffi.cdef,decl)
    end
    local out={}
    for _,f in ipairs(type(e[3])=='table' and e[3] or {}) do
      local oks,ships=pcall(tools.C.GetNumAllFactionShips,f)
      local okt,stations=pcall(tools.C.GetNumAllFactionStations,f)
      out[#out+1]=f..':ships='..(oks and tostring(ships) or 'err')..',stations='..(okt and tostring(stations) or 'err')
    end
    return table.concat(out,' ') end
  -- Read only (K.SCOPED, starts-13): {tick,'diplo_look',{FACTION,..}}: what this client's diplomacy screen reads for
  -- each FACTION in its own presentation scope: the range name and colour of 'player' to it (GetUIRelationName), the
  -- other direction's name, enemy / ally both ways, and the number (GetUIRelation). 'FACTION:name/colour/back/en>/en</al/n'
  elseif op=='diplo_look' then call=function()
    for _,decl in ipairs({'typedef struct { const char* name; const char* colorid; } RelationRangeInfo;',
                          'RelationRangeInfo GetUIRelationName(const char* fromfactionid, const char* tofactionid);',
                          'bool IsFactionAllyToFaction(const char* factionid, const char* otherfactionid);',
                          'bool IsFactionEnemyToFaction(const char* factionid, const char* otherfactionid);'}) do
      pcall(tools.ffi.cdef,decl)
    end
    local C,ffi,out=tools.C,tools.ffi,{}
    local function name(a,b) local ok,i=pcall(C.GetUIRelationName,a,b); return ok and (ffi.string(i.name):gsub('%s','_'))..'/'..ffi.string(i.colorid) or 'err' end
    for _,t in ipairs(type(e[3])=='table' and e[3] or {}) do
      local okv,v=pcall(tools.env.GetUIRelation,t)
      out[#out+1]=t..':'..name('player',t)..'/back='..(name(t,'player'):match('^[^/]*'))..'/'..
        (C.IsFactionEnemyToFaction('player',t) and 'en>' or '-')..'/'..(C.IsFactionEnemyToFaction(t,'player') and 'en<' or '-')..'/'..
        (C.IsFactionAllyToFaction('player',t) and 'al' or '-')..'/'..(okv and tostring(v) or 'err')
      -- bug-diplo-8: the colour the row draws (the menu's relation colour: GetFactionData's ishostile first, then
      -- isenemy): col=hostile|enemy|normal, and the two reads as h=/e=
      local okc,hostile,enemy=pcall(tools.env.GetFactionData,t,'ishostile','isenemy')
      out[#out]=out[#out]..'/col='..(not okc and 'err' or hostile and 'hostile' or enemy and 'enemy' or 'normal')..
        '/h='..tostring(okc and hostile)..'/e='..tostring(okc and enemy)
    end
    -- bug-diplo-5: the target monitor's reads of this client's selected object (softtarget), each frame's call of
    -- monitors.lua: GetRelationStatus3 (status/value/LED/boost), the HUD's GetRelationStatus4, the map's isenemy /
    -- ishostile and the relations screen's GetUIRelation of its owner; e[4] a faction: its nearest ship in this
    -- player's sector read the same way (the map's colour of a ship placed by diplo_ship).
    out[#out+1]='target='..K.diplo_object(tools,K.diplo_softtarget(tools))
    if type(e[4])=='string' then out[#out+1]='ship='..K.diplo_object(tools,K.diplo_nearest(tools,e[4],'ships')) end
    return table.concat(out,' ') end
  -- Test only (bug-diplo-5): {tick,'diplo_station',FACTION,'go'[,METRES]}: this player's ship warps METRES (default 6000)
  -- in front of FACTION's nearest station (this sector's first), looking at it (MD MtGoto: a galaxy signal replayed in
  -- this player's scope); {tick,'diplo_station',FACTION,'pick'}: that station becomes this client's target, as a click.
  elseif op=='diplo_station' then call=function()
    local station=K.diplo_nearest(tools,e[3],'stations')
    if not station then return 'no_station' end
    local text=K.diplo_object(tools,station)
    if e[4]=='go' then
     tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto',
       tools.env.ConvertStringToLuaID(tostring(station)),tonumber(e[5]) or 6000)
     return 'go '..text
    end
    return 'pick='..tostring(tools.C.SetSofttarget(station,''))..' '..text end
  -- Test only (bug-diplo-5, MD DiploShip): {tick,'diplo_ship',FACTION[,METRES]}: a ship of FACTION without a pilot appears
  -- METRES (default 1500) ahead of this player's ship (a galaxy signal replayed in this player's scope); not a target.
  elseif op=='diplo_ship' then call=function()
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_diplo_ship',
      tostring(e[3]),tonumber(e[4]) or 1500)
    return 'diplo ship '..tostring(e[3]) end
  -- Read only (bug-diplo-5): {tick,'target_look'[,FACTION]}: diplo_look's target= (and with FACTION its ship=) part,
  -- outside the presentation scope, as the target monitor's own frame asks.
  elseif op=='target_look' then call=function()
    local text='target='..K.diplo_object(tools,K.diplo_softtarget(tools))
    if type(e[3])=='string' then text=text..' ship='..K.diplo_object(tools,K.diplo_nearest(tools,e[3],'ships')) end
    return text end
  -- {tick,'scan_menu',NAME[,OWNER]}: the interact menu's Scan of a ship, as a right click on it offers it in scan mode
  -- (menu_interactmenu.lua: GetCompSlotPlayerActions on the ship's slot, the action of type 'scan', and the menu's
  -- buttonPerformPlayerAction: PerformCompSlotPlayerAction). The ship by its name, as target_named. The connections are
  -- tried in turn as the menu gets them (its own 'connectionui', the engine's empty one); the answer names the one used.
  elseif op=='scan_menu' then call=function()
    local C,env=tools.C,tools.env
    for _,d in ipairs({'typedef struct { uint32_t id; const char* text; const char* type; bool ispossible; bool istobedisplayed; } UIAction;',
      'typedef struct { UniverseID component; const char* connection; } UIComponentSlot;',
      'uint32_t GetNumCompSlotPlayerActions(UIComponentSlot compslot);',
      'uint32_t GetCompSlotPlayerActions(UIAction* result, uint32_t resultlen, UIComponentSlot compslot);',
      'bool PerformCompSlotPlayerAction(UIComponentSlot compslot, uint32_t actionid);'}) do pcall(ffi.cdef,d) end
    local ship
    for _,object in ipairs(env.GetContainedObjectsByOwner(e[4] or 'terran') or {}) do
     if env.GetComponentData(object,'name')==e[3] then ship=env.ConvertIDTo64Bit(object);break end
    end
    if not ship then return 'no_ship' end
    local seen={}
    for _,name in ipairs({'connectionui',''}) do
     local keep=ffi.new('char[?]',#name+1,name)
     local slot=ffi.new('UIComponentSlot');slot.component=ship;slot.connection=keep
     local n=tonumber(C.GetNumCompSlotPlayerActions(slot)) or 0
     if n>0 then
      local buf=ffi.new('UIAction[?]',n)
      n=tonumber(C.GetCompSlotPlayerActions(buf,n,slot)) or 0
      for i=0,n-1 do
       local kind=buf[i].type~=nil and ffi.string(buf[i].type) or ''
       seen[#seen+1]=kind..(buf[i].ispossible and '+' or '-')
       if kind=='scan' then
        local id,possible=buf[i].id,buf[i].ispossible
        local done=C.PerformCompSlotPlayerAction(slot,id)
        return 'performed='..tostring(done)..' possible='..tostring(possible)..' connection='..(name=='' and '-' or name)..
         ' ship='..(tostring(ship):gsub('ULL$',''))..' actions='..table.concat(seen,',')
       end
      end
     end
    end
    return 'no_scan_action actions='..(#seen>0 and table.concat(seen,',') or '-') end
  elseif op=='target_named' then call=function()
    for _,object in ipairs(tools.env.GetContainedObjectsByOwner(e[4] or 'terran') or {}) do
     if tools.env.GetComponentData(object,'name')==e[3] then
      local id=tools.env.ConvertIDTo64Bit(object)
      return tostring(tools.C.SetSofttarget(id,''))..' ship='..(tostring(id):gsub('ULL$',''))
     end
    end
    return 'no_ship' end
  -- Test only (MD Hold, canonical: in every client's plan at the same tick): a slot's ship gets wares in its hold, so a
  -- scripted run has something to drop.
  elseif op=='hold_stock' then call=function()          -- (the ship: a slot or a saved ID)
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Hold',{ship=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3]),ware=e[4],amount=e[5] or 1});return 'lua' end
  -- The UI guard and the events family (reports/LOCKSTEP-UI-GUARD-20261101.txt): stock entries as a menu calls them. With the
  -- guard each is refused in the local phase (nothing runs, a UI_GUARD_REFUSED row); with events slot 1's MD calls replay.
  elseif op=='ui_event' then call=function() tools.env.AddUITriggeredEvent('X4LAN_UiGuard',e[3],e[4]);return 'lua' end
  elseif op=='signal' then call=function() tools.env.SignalObject(tools.slot_lua(e[3]),e[4]);return 'lua' end
  -- money and rename answer before->after: with the guard both sides are equal on the client that tried.
  elseif op=='money' then call=function() local before=tools.env.GetPlayerMoney();tools.C.AddPlayerMoney(e[3]);return tostring(before)..'->'..tostring(tools.env.GetPlayerMoney()) end
  elseif op=='rename' then call=function()
    local ship=tools.slot_lua(e[3]);local before=tools.env.GetComponentData(ship,'name');tools.env.SetComponentName(ship,e[4])
    return tostring(before)..'->'..tostring(tools.env.GetComponentData(ship,'name')) end
  elseif op=='flight_assist' then call=function() tools.C.ToggleFlightAssist();return 'ffi' end
  -- An AddUITriggeredEvent as any menu makes it: screen, control, value (a UI-only one runs here, K.UI_ONLY).
  elseif op=='ui_raw' then call=function() tools.env.AddUITriggeredEvent(e[3],e[4],e[5]);return 'lua' end
  -- The flight family (presentation/ui/replay/ui_replay.h): the HUD's turret and drone buttons (crosshair handling.lua), 1-based.
  elseif op=='turret_mode' then call=function() tools.C.CycleTurretMode(e[3]);return 'ffi' end
  elseif op=='turret_missile' then call=function() tools.C.CycleTurretMissile(e[3]);return 'ffi' end
  elseif op=='drones' then call=function() tools.C.ToggleDrones(e[3]);return 'ffi' end
  elseif op=='drone_mode' then call=function() tools.C.CycleNextDroneMode(e[3]);return 'ffi' end
  -- Deployables as the ship interact menu launches them: kind (satellite, navbeacon, probe, mine, lasertower), macro name,
  -- from this client's own slot ship.
  elseif op=='launch' then call=function()
    local fn=({satellite='LaunchSatellite',navbeacon='LaunchNavBeacon',probe='LaunchResourceProbe',mine='LaunchMine',lasertower='LaunchLaserTower'})[e[3]]
    if not fn then error('launch kind '..tostring(e[3])) end
    tools.C[fn](tools.slot_id(tools.own_slot),e[4]);return 'ffi' end
  -- A ship's settings as the docked menu and the map set them, on this client's own slot ship; cargo dropped as the map does.
  -- (a fourth value names another ship of the player's, a slot or a saved ID: the map's loadout page sets any of them)
  elseif op=='turrets_mode' then call=function() tools.C.SetAllTurretModes(e[4] and tools.ship_id(e[4]) or tools.slot_id(tools.own_slot),e[3]);return 'ffi' end
  elseif op=='turrets_armed' then call=function() tools.C.SetAllTurretsArmed(e[4] and tools.ship_id(e[4]) or tools.slot_id(tools.own_slot),e[3] and true or false);return 'ffi' end
  elseif op=='drones_armed' then call=function() tools.C.SetAllDronesArmed(e[4] and tools.ship_id(e[4]) or tools.slot_id(tools.own_slot),e[3] and true or false);return 'ffi' end
  -- Read only: {tick,'systems_look',SHIP}: tools.systems_look (weapon groups, turret and drone modes, armed or not,
  -- the resupply level, the ship's answers to signals); {tick,'pilot_look'}: this client's flight assist and activity;
  -- {tick,'settings_look'}: the faction's settings as the player information menu reads them.
  elseif op=='systems_look' then call=function() return tools.systems_look(e[3]) end
  elseif op=='pilot_look' then call=function() return tools.pilot_look() end
  -- Read only: {tick,'where_look',K[,NAME[,OWNER...]]}: where slot K's ship is on this client, as its map asks the UI (sector,
  -- zone and the position in the sector): both clients must read the same for every slot. With NAME: also the macro of
  -- that vehicle (a suit or a ship) and its distance in metres to the ship of that name (owners ownerless, player and
  -- the OWNERs given; 'dist=none' when there is none).
  elseif op=='where_look' then call=function()
    local runtime=tools.gate.pilot_ship(e[3])
    if not runtime then return 'ship=none' end
    local ship=tools.env.ConvertStringToLuaID(string.format('%.0f',runtime))
    local sector,zone=tools.env.GetComponentData(ship,'sectorid','zoneid')
    local p=tools.C.GetObjectPositionInSector(tools.env.ConvertIDTo64Bit(ship))
    -- (one value, whatever X4 answers: for the ship of a player who just died it answers nothing, and the order broke)
    local function macro(x) return x and tostring((tools.env.GetComponentData(x,'macro'))) or 'none' end
    local text=string.format('slot=%s sector=%s zone=%s at=%.0f/%.0f/%.0f',tostring(e[3]),macro(sector),macro(zone),p.x,p.y,p.z)
    if not e[4] then return text end
    local dist='none'
    for i,owner in ipairs({'ownerless','player',e[5],e[6]}) do
     for _,object in ipairs(tools.env.GetContainedObjectsByOwner(owner) or {}) do
      if dist=='none' and tools.env.GetComponentData(object,'name')==e[4] then
       local q=tools.C.GetObjectPositionInSector(tools.env.ConvertIDTo64Bit(object))
       local osector=tools.env.GetComponentData(object,'sectorid')
       dist=tostring(osector)==tostring(sector) and string.format('%.0f',math.sqrt((p.x-q.x)^2+(p.y-q.y)^2+(p.z-q.z)^2)) or 'elsewhere'
       dist=dist..' owner='..owner
      end
     end
    end
    return text..' vehicle='..macro(ship)..' dist='..dist end
  -- {tick,'steer_look'}: this client's own flight input, read only (not compared): X4's IsMouseSteeringActive (the
  -- crosshair's own question), its autopilot and flight assist, the input object's bytes and the autopilot hold's counts
  -- (players/slots/pilot_death.h: PLAYER_SOUND input=a.m.n.d.x.f.g, hold=installed/own/kept/steer; '-' on a gate without them).
  elseif op=='steer_look' then call=function()
    pcall(ffi.cdef,'bool IsMouseSteeringActive(void);');pcall(ffi.cdef,'bool IsAutoPilotActive(void);');pcall(ffi.cdef,'bool IsFlightAssistActive(void);')
    local okS,steer=pcall(function() return tools.C.IsMouseSteeringActive() end)
    local okA,ap=pcall(function() return tools.C.IsAutoPilotActive() end)
    local okF,fa=pcall(function() return tools.C.IsFlightAssistActive() end)
    local ok,activity=pcall(function() return tools.env.GetPlayerActivity() end)
    local status=tools.gate.player_sound_status and tostring(tools.gate.player_sound_status()) or ''
    return string.format('steer=%s autopilot=%s assist=%s activity=%s input=%s hold=%s ',okS and tostring(steer) or '?',okA and tostring(ap) or '?',
      okF and tostring(fa) or '?',ok and tostring(activity) or '?',status:match('input=(%S+)') or '-',status:match('hold=(%S+)') or '-') end
  -- {tick,'steer_set',ON}: this client's mouse steering on (1) or off (0) by its own key (INPUT_ACTION_TOGGLEMOUSESTEERING
  -- through this client's dispatch, gate.pilot_stock_local) when X4 does not show it so already.
  elseif op=='steer_set' then call=function()
    pcall(ffi.cdef,'bool IsMouseSteeringActive(void);')
    local okS,steer=pcall(function() return tools.C.IsMouseSteeringActive() end)
    if not okS then return 'steer_set unknown' end
    if (steer and true or false)==(e[3]==1) then return 'steer_set as_it_was steer='..tostring(steer) end
    return 'steer_set key='..tostring(tools.gate.pilot_stock_local('action',7,0))..' steer='..tostring(steer) end
  elseif op=='mode_look' then call=function()
    pcall(ffi.cdef,'bool IsAutoPilotActive(void);');pcall(ffi.cdef,'bool IsFlightAssistActive(void);')
    local ok,activity=pcall(function() return tools.env.GetPlayerActivity() end)
    local okA,ap=pcall(function() return tools.C.IsAutoPilotActive() end)
    local okF,fa=pcall(function() return tools.C.IsFlightAssistActive() end)
    -- what this client's MD presentation left out so far (presentation/ui/menus/md_presentation.h: another player's cockpit tint and
    -- UI sounds; by= is its per-action list, set_cockpit_tint the 8th, play_sound the 12th)
    local st=tools.gate.md_presentation_status and tostring(tools.gate.md_presentation_status()) or ''
    local skips={}
    for n in (st:match('by=(%S+)') or ''):gmatch('%d+') do skips[#skips+1]=n end
    -- the cockpit tint as this client draws it (presentation/ui/mode_tint.h: tint=1 when coloured) and the notifications its MD
    -- presentation left out (show_notification, the 6th: another player's, e.g. its autopilot's refusals)
    local look=tools.gate.mode_tint_look and tostring(tools.gate.mode_tint_look()) or ''
    return 'activity='..(ok and tostring(activity) or 'err')..' autopilot='..(okA and tostring(ap) or 'err')..' assist='..(okF and tostring(fa) or 'err')..
      ' tint_skipped='..(skips[8] or '-')..' sound_skipped='..(skips[12] or '-')..' note_skipped='..(skips[6] or '-')..
      ' tint='..(look:match('tint=(%d)') or '-')..' rgb='..(look:match('rgb=(%S+)') or '-') end
  -- Read only: {tick,'slot_look'}: every slot's activity/target/autopilot/... as the receipt's column has them now
  -- (UI_REPLAY_SLOTS; the same on every client), e.g. a scenario waiting for another player's travel drive.
  elseif op=='slot_look' then call=function() return 'slots='..tostring(K.slots_now or '-') end
  elseif op=='settings_look' then call=function() return tools.settings_look() end
  -- Test only (MD OwnLike, canonical): {tick,'own_slot',SHIP,SLOT}: that saved ship becomes the company of slot SLOT's ship
  -- with its pilot and crew (own companies: that player's own faction x4lan_player<k>; coop: the player faction). The fleet
  -- fixture (native_gate_ui_replay_fleet) hands every listed ship to `player`, slot 1's company in factions mode, where the
  -- trade family and the others refuse an order of slot 2..N on it (not_owner, on every client alike). SLOT a saved ID: it
  -- goes over to that ship's faction (a pattern that is in space: X4 refuses one held in reserve), so a player stands in or
  -- beside a ship that is not theirs.
  elseif op=='own_slot' then call=function()
    local like=type(e[4])=='string' and tools.saved_lua(e[4]) or tools.slot_lua(e[4])
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','OwnLike',{ship=tools.saved_lua(e[3]),like=like})
    return 'lua' end
  -- Test only (MD OwnGiven, canonical): {tick,'own_given',SHIP,LIKE}: that ship goes over to LIKE's faction the way X4's
  -- boarding, a ship handed over for a mission and a sale do it: the people aboard keep their own company, and X4 stands its
  -- player up. (own_slot hands the people over too, X4's player with them: no player of a real game gets that.) SHIP and
  -- LIKE each a saved ID or a slot's number (that slot's own ship).
  elseif op=='own_given' then call=function()
    local function lua_of(v) return type(v)=='string' and tools.saved_lua(v) or tools.slot_lua(v) end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','OwnGiven',{ship=lua_of(e[3]),like=lua_of(e[4])})
    return 'lua' end
  -- Test only (MD OwnLike, canonical): {tick,'own_named',NAME,SLOT}: the ship of that name (ownerless or the player's: a
  -- Timelines reward copy, X4LAN_TimelinesP<k>) becomes the company of slot SLOT's ship, as a claim makes it (bug-research-1).
  elseif op=='own_named' then call=function()
    local ship,owner=tools.named_ship(e[3])
    if not ship then return 'no_ship' end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','OwnLike',{ship=ship,like=tools.slot_lua(e[4])})
    return 'sent owner='..tostring(owner) end
  -- {tick,'known_look',LIBRARY,ITEM}: read only: whether this client's game knows ITEM in LIBRARY (IsKnownItem: the
  -- headquarters' research menu lists a research only when it is known as one of the 'researchables'), whether it is
  -- researched, and the research module's status (lockstep_research_owner.h): 'known=BOOL researched=BOOL status'.
  elseif op=='known_look' then call=function()
    pcall(tools.ffi.cdef,'bool HasResearched(const char* wareid);')
    local known=tools.env.IsKnownItem(e[3] or 'researchables',e[4] or '')
    local done=(e[3] or 'researchables')=='researchables' and tools.C.HasResearched(e[4] or '')
    local status=tools.gate.research_status and tools.gate.research_status() or '-'
    local blueprints=tools.gate.research_list and select(2,tools.gate.research_list(1))
    return 'known='..tostring(known and true or false)..' researched='..tostring(done and true or false)..
     ' blueprints='..tostring(blueprints or '-')..' '..
     (tostring(status):match('known=%S+') or 'known=?')..' '..(tostring(status):match('kinds=%S+') or '') end
  -- Test only (the players' own custom starts, customstarts.py): {tick,'cgs_export',NAME[,MONEY]}: X4's own Custom Game
  -- Start editor Save (ExportCustomGameStart, as its Save button) of the budgeted custom start, its money set to MONEY
  -- first: the editor's own file in this client's own (test) profile, customgamestart\NAME.xml. The editor's state only:
  -- nothing of the running game changes. 'exported NAME'. Optional, as the editor's own pages set them first:
  -- e[5] SECTOR macro (universe page), e[6] {{FACTION,UIRELATION -30..30},..} the player's relations (the relations
  -- flowchart: the other pairs are kept as the editor holds them), e[7] {{WARE,N},..} inventory, e[8] {WARE,..} blueprints.
  -- e[9] a SHIP macro (the ship page's pick: X4's SetCustomGameStartShipAndEmptyLoadout, the ship without equipment).
  elseif op=='cgs_export' then call=function()
    for _,decl in ipairs({'void ExportCustomGameStart(const char* filename, const char* id, const char* name);',
                          'void SetCustomGameStartMoneyProperty(const char* id, const char* propertyid, int64_t uivalue);',
                          'void SetCustomGameStartStringProperty(const char* id, const char* propertyid, const char* uivalue);',
                          'typedef struct { const char* factionid; const char* otherfactionid; int32_t relation; } CustomGameStartRelationInfo;',
                          'uint32_t GetCustomGameStartRelationsPropertyCounts(const char* id, const char* propertyid);',
                          'uint32_t GetCustomGameStartRelationsProperty(CustomGameStartRelationInfo* result, uint32_t resultlen, const char* id, const char* propertyid);',
                          'void SetCustomGameStartRelationsProperty(const char* id, const char* propertyid, CustomGameStartRelationInfo* uivalue, uint32_t uivaluecount);',
                          'typedef struct { const char* ware; int32_t amount; } CustomGameStartInventory;',
                          'void SetCustomGameStartInventoryProperty(const char* id, const char* propertyid, CustomGameStartInventory* uivalue, uint32_t uivaluecount);',
                          'typedef struct { const char* ware; } CustomGameStartBlueprint;',
                          'void SetCustomGameStartBlueprintProperty(const char* id, const char* propertyid, CustomGameStartBlueprint* uivalue, uint32_t uivaluecount);',
                          'void SetCustomGameStartShipAndEmptyLoadout(const char* id, const char* shippropertyid, const char* loadoutpropertyid, const char* macroname);'}) do
      pcall(tools.ffi.cdef,decl)
    end
    local G,ffi='custom_budgeted',tools.ffi
    local name=tostring(e[3] or 'x4ls_card'):gsub('[^%w_%-]','_')
    if type(e[4])=='number' then tools.C.SetCustomGameStartMoneyProperty(G,'playermoney',e[4]) end
    if type(e[5])=='string' then tools.C.SetCustomGameStartStringProperty(G,'sector',e[5]) end
    if type(e[9])=='string' then tools.C.SetCustomGameStartShipAndEmptyLoadout(G,'ship','shiploadout',e[9]) end
    local keep={}   -- the strings must live until the set calls are done
    local function cs(s) local b=ffi.new('char[?]',#s+1); ffi.copy(b,s); keep[#keep+1]=b; return b end
    local nrel=0
    if type(e[6])=='table' then
      local pairs_,want={},{}
      for _,r in ipairs(e[6]) do want[tostring(r[1])]=tonumber(r[2]) end
      local n=tonumber(tools.C.GetCustomGameStartRelationsPropertyCounts(G,'universefactionrelations')) or 0
      local buf=ffi.new('CustomGameStartRelationInfo[?]',math.max(n,1))
      n=tonumber(tools.C.GetCustomGameStartRelationsProperty(buf,n,G,'universefactionrelations')) or 0
      for i=0,n-1 do
        local a,b=ffi.string(buf[i].factionid),ffi.string(buf[i].otherfactionid)
        local other=(a=='player' and b) or (b=='player' and a) or nil
        if not (other and want[other]) then pairs_[#pairs_+1]={a,b,buf[i].relation} end
      end
      for f,v in pairs(want) do pairs_[#pairs_+1]={'player',f,v}; nrel=nrel+1 end
      local arr=ffi.new('CustomGameStartRelationInfo[?]',#pairs_)
      for i,p in ipairs(pairs_) do arr[i-1].factionid=cs(p[1]); arr[i-1].otherfactionid=cs(p[2]); arr[i-1].relation=p[3] end
      tools.C.SetCustomGameStartRelationsProperty(G,'universefactionrelations',arr,#pairs_)
    end
    if type(e[7])=='table' and #e[7]>0 then
      local arr=ffi.new('CustomGameStartInventory[?]',#e[7])
      for i,w in ipairs(e[7]) do arr[i-1].ware=cs(tostring(w[1])); arr[i-1].amount=tonumber(w[2]) or 1 end
      tools.C.SetCustomGameStartInventoryProperty(G,'playerinventory',arr,#e[7])
    end
    if type(e[8])=='table' and #e[8]>0 then
      local arr=ffi.new('CustomGameStartBlueprint[?]',#e[8])
      for i,w in ipairs(e[8]) do arr[i-1].ware=cs(tostring(w)) end
      tools.C.SetCustomGameStartBlueprintProperty(G,'playerblueprints',arr,#e[8])
    end
    tools.C.ExportCustomGameStart(name,G,name)
    keep=nil
    return 'exported '..name..' relations='..nrel end
  -- Test only (MD Marines and Abandoned, canonical): {tick,'marines_stock',SHIP,N}: N marines join that ship's crew;
  -- {tick,'abandon',SHIP,NAME[,METRES]}: an ownerless scout without a pilot, called NAME, appears METRES from that ship.
  elseif op=='marines_stock' or op=='abandon' then call=function()
    local lua=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3])
    if op=='marines_stock' then tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Marines',{ship=lua,amount=e[4] or 1})
    else tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Abandoned',{near=lua,name=e[4],metres=e[5] or 1500}) end
    return 'lua' end
  -- Boarding (the map's boarding context, menu_map buttonUpdateBoardingOperation / addShipToBoardingOperation; captured by
  -- the gate as the assets family's claims, presentation/ui/menus/ui_build.h):
  --   {tick,'board_start',SHIP,NAME,FACTION[,APPROACH[,INSERTION]]}: the operation on the ship called NAME of FACTION (the
  --     owner the 'hostile' op gave it) for the player faction with both thresholds (20, 50), SHIP (a slot number: that
  --     slot's ship, or a saved ID) as its attacker with every marine of every tier aboard it, the start. Whoever makes it:
  --     the pilot, or a player at a post or on foot (a menu call, no flight input).
  --   {tick,'board_look',NAME,FACTION[,SHIP]}: read only, the operation's phase for the player faction ('none'), the
  --     target's owner; with SHIP (a slot or a saved ID): 'marines=N' still aboard it, 'dist=M' to the target, the target's
  --     hull and shield.
  -- The boarding menu as a person uses it (playtest 7 Dec: the right-click board menu was suspected of a desync), by the
  -- stock menus' own handlers, in this client's presentation scope as a click:
  --   {tick,'board_menu','open',NAME,FACTION,SHIP}: the map, the interact menu on the ship called NAME of FACTION with SHIP
  --     (a slot number or a saved ID) selected (Helper.openInteractMenu, the map's right click), its "Board" entry
  --     (InteractMenu.buttonBoard: the map's boarding context). Answers the interact menu's rows and the map's context.
  --   {tick,'board_menu','risk',R1,R2}: the context's two risk dropdowns (dropdownBoardingSetRisk; 'verylow'..'veryhigh').
  --   {tick,'board_menu','marines'}: every listed ship's marines of every tier assigned (slidercellBoardingAssignedMarines).
  --   {tick,'board_menu','cancel'}: the context's Cancel (closeContextMenu), then the map closed as Escape closes it.
  --   {tick,'board_menu','confirm'}: the context's Start (buttonUpdateBoardingOperation), then the map closed.
  elseif op=='board_menu' then call=function()
    local env,H=tools.env,tools.env.Helper
    local what=e[3]
    if what=='open' then
     local target
     for _,object in ipairs(env.GetContainedObjectsByOwner(e[5]) or {}) do
      if env.GetComponentData(object,'name')==e[4] then target=object end
     end
     if not target then return 'no_target' end
     local map=tools.menu('MapMenu')
     if not map or not map.shown then env.OpenMenu('MapMenu',{0,0,true},nil);map=tools.menu('MapMenu') end
     if not map or not map.shown then return 'map_not_shown' end
     local ok,why=pcall(H.openInteractMenu,map,{component=env.ConvertIDTo64Bit(target),playerships={tools.ship_id(e[6])},otherobjects={},playerdeployables={},componentmissions={}})
     if not ok then return 'interact_failed '..tostring(why) end
     local menu=tools.menu('InteractMenu')
     if not menu or type(menu.actions)~='table' then return 'no_interact_menu' end
     local types={}
     for section,list in pairs(menu.actions) do for _,entry in ipairs(list) do types[#types+1]=tostring(entry.type) end end
     table.sort(types)
     for _,list in pairs(menu.actions) do
      for _,entry in ipairs(list) do
       if entry.type=='board' and type(entry.script)=='function' then
        local okb,whyb=pcall(entry.script)
        map=tools.menu('MapMenu')
        return 'board active='..tostring(entry.active)..(okb and '' or ' error='..tostring(whyb))..' context='..tostring(map and map.contextMenuMode)..
         ' entries='..table.concat(types,',')
       end
      end
     end
     return 'no_board_entry entries='..table.concat(types,',')
    end
    local map=tools.menu('MapMenu')
    if not map or not map.shown then return 'map_not_shown' end
    local data=map.boardingData
    if type(data)~='table' then return 'no_boarding_data context='..tostring(map.contextMenuMode) end
    if what=='risk' then
     map.dropdownBoardingSetRisk(e[4],1);map.dropdownBoardingSetRisk(e[5],2)
     return 'risk='..tostring(data.risk1)..'/'..tostring(data.risk2)
    elseif what=='marines' then
     local n=0
     for _,ship in ipairs(data.ships or {}) do
      local d=data.shipdata and data.shipdata[ship]
      for _,level in ipairs(data.marinelevels or {}) do
       local have=d and d.marines and d.marines[level.skilllevel] or 0
       if have>0 then map.slidercellBoardingAssignedMarines(ship,level.skilllevel,have);n=n+have end
      end
     end
     return 'assigned='..n..' ships='..#(data.ships or {})
    elseif what=='cancel' or what=='confirm' then
     local active=false
     if what=='confirm' then
      pcall(ffi.cdef,'bool IsDefensibleBeingBoardedBy(UniverseID defensibleid, const char* factionid);')
      active=tools.C.IsDefensibleBeingBoardedBy(data.target,'player')
      map.buttonUpdateBoardingOperation(active)
     end
     map.closeContextMenu()
     H.closeMenu(map,'close')
     if type(map.cleanup)=='function' then map.cleanup() end
     return what..(what=='confirm' and ' already='..tostring(active) or '')
    end
    return 'unknown '..tostring(what) end
  elseif op=='board_start' or op=='board_look' then call=function()
    for _,line in ipairs({'typedef struct { const char* name; int32_t skilllevel; uint32_t amount; } RoleTierData;',
      'uint32_t GetRoleTiers2(RoleTierData* result, uint32_t resultlen, UniverseID controllableid, const char* role, bool includearriving);',
      'bool CreateBoardingOperation(UniverseID defensibletargetid, const char* boarderfactionid, uint32_t approachthreshold, uint32_t insertionthreshold);',
      'bool AddAttackerToBoardingOperation(UniverseID defensibletargetid, UniverseID defensibleboarderid, const char* boarderfactionid, const char* actionid, uint32_t* marinetieramounts, int32_t* marinetierskilllevels, uint32_t nummarinetiers);',
      'bool StartBoardingOperation(UniverseID defensibletargetid, const char* boarderfactionid);',
      'const char* GetCurrentBoardingPhase(UniverseID defensibletargetid, const char* boarderfactionid);'}) do pcall(ffi.cdef,line) end
    local env,C=tools.env,tools.C
    local target
    for _,object in ipairs(env.GetContainedObjectsByOwner(e[op=='board_start' and 5 or 4]) or {}) do
     if env.GetComponentData(object,'name')==e[op=='board_start' and 4 or 3] then target=object end
    end
    if not target then return 'no_target' end
    local id=env.ConvertIDTo64Bit(target)
    local phase=ffi.string(C.GetCurrentBoardingPhase(id,'player'))
    local function marines(ship)
     local buf=ffi.new('RoleTierData[8]')
     local n=tonumber(C.GetRoleTiers2(buf,8,ship,'marine',false))
     local total=0
     for i=0,n-1 do total=total+buf[i].amount end
     return total,n,buf
    end
    if op=='board_look' then
     local text='phase='..(phase~='' and phase or 'none')..' owner='..tostring(env.GetComponentData(target,'owner'))
     if e[5] then   -- SHIP: its marines still aboard, its distance to the target (centres, m); the target's hull and shield
      pcall(ffi.cdef,'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);')
      local ship=tools.ship_id(e[5])
      local hull,shield=env.GetComponentData(target,'hullpercent','shieldpercent')
      text=text..' marines='..marines(ship)..' dist='..math.floor(tonumber(C.GetDistanceBetween(id,ship)) or -1)..
       ' hull='..tostring(hull)..' shield='..tostring(shield)..' '
     end
     return text
    end
    local ship=tools.ship_id(e[3])
    local total,n,buf=marines(ship)
    local amounts,skills=ffi.new('uint32_t[8]'),ffi.new('int32_t[8]')
    for i=0,n-1 do amounts[i]=buf[i].amount;skills[i]=buf[i].skilllevel end
    if total==0 then return 'no_marines tiers='..n end
    local created=C.CreateBoardingOperation(id,'player',e[6] or 20,e[7] or 50)
    local added=C.AddAttackerToBoardingOperation(id,ship,'player','maintaindistance',amounts,skills,n)
    local started=C.StartBoardingOperation(id,'player')
    return 'create='..tostring(created)..' add='..tostring(added)..' start='..tostring(started)..' marines='..total..' tiers='..n..
     ' phase_before='..(phase~='' and phase or 'none') end
  -- {tick,'wreck_look',NAME}: read only, the ship of that name (tools.wreck_look: owner, claimable, pilot).
  -- {tick,'claim',SHIP,NAME}: the interact menu's "Claim" on the ship of that name with one selected ship of the
  -- player's (a saved ID): the entry's conditions (claimable, marines aboard, in radar range, not docked), ClaimShip.
  elseif op=='wreck_look' then call=function() return tools.wreck_look(e[3]) end
  elseif op=='claim' then call=function()
    for _,line in ipairs({'bool ClaimShip(UniverseID shipid, UniverseID shiptobeclaimedid);',
      'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);'}) do pcall(ffi.cdef,line) end
    local wreck,owner,target=tools.named_ship(e[4])
    if not wreck then return 'no_wreck' end
    local id,lua=tools.ship_id(e[3]),tools.saved_lua(e[3])
    local docked,marines,range=tools.env.GetComponentData(lua,'isdocked','hasavailablemarines','maxradarrange')
    local gap=tonumber(tools.C.GetDistanceBetween(target,id))
    if not tools.env.GetComponentData(wreck,'canbeclaimed') then return 'not_claimable owner='..tostring(owner) end
    if not marines then return 'no_marines' end
    if gap>(tonumber(range) or 0) then return 'too_far gap='..math.floor(gap) end
    if docked then return 'docked' end
    return 'claimed='..tostring(tools.C.ClaimShip(id,target))..' gap='..math.floor(gap) end
  -- A wing's group and its fleet (COMMANDER: a saved ID or a slot; GROUP 1..10), the faction family's claims of 19 Nov:
  --   {tick,'wing_look',COMMANDER,GROUP}: read only, tools.wing_look (the group's role, its five switches, the fleet's name)
  --   {tick,'wing_set',COMMANDER,GROUP,WHAT,VALUE}: WHAT 'role' (the group's assignment, as the map's dropdown and the
  --     interact menu set it after the ships' own AssignCommander orders, which are the assign op's), or one of the
  --     group's switches: 'sight' (attack on sight), 'dock' (dock at commander), 'reinforce', 'distress', 'resupply'
  --   {tick,'fleet_name',COMMANDER,NAME}: the map's rename of a fleet
  elseif op=='wing_look' then call=function() return tools.wing_look(e[3],e[4]) end
  elseif op=='wing_set' then call=function()
    local calls={role='SetSubordinateGroupAssignment',sight='SetSubordinateGroupAttackOnSight',dock='SetSubordinateGroupDockAtCommander',
     reinforce='SetSubordinateGroupReinforceFleet',distress='SetSubordinateGroupRespondToDistressCalls',resupply='SetSubordinateGroupResupplyAtFleet'}
    local name=calls[e[5]]
    if not name then error('ui replay script: wing_set '..tostring(e[5])) end
    pcall(ffi.cdef,'void '..name..'(UniverseID controllableid, int group, '..(e[5]=='role' and 'const char* assignment' or 'bool value')..');')
    if e[5]=='role' then tools.C[name](tools.ship_id(e[3]),e[4],e[6]) else tools.C[name](tools.ship_id(e[3]),e[4],e[6] and true or false) end
    return 'ffi' end
  elseif op=='fleet_name' then call=function()
    pcall(ffi.cdef,'void SetFleetName(UniverseID controllableid, const char* fleetname);')
    tools.C.SetFleetName(tools.ship_id(e[3]),e[4]);return 'ffi' end
  -- "Mark as hostile", as the user question menu's Yes makes it after the interact menu's entry (SHIP: any ship, a saved
  -- ID): {tick,'mark_hostile',SHIP}; read only {tick,'relation_look',SHIP}: 'hostile=true|false enemy=.. owner=..'.
  elseif op=='mark_hostile' then call=function()
    pcall(ffi.cdef,'void SetRelationBoostToFaction(UniverseID componentid, const char* factionid, const char* reasonid, float boostvalue, float decayrate, double decaydelay);')
    tools.C.SetRelationBoostToFaction(tools.ship_id(e[3]),'player','markedashostile',-1,1,600);return 'ffi' end
  elseif op=='relation_look' then call=function()
    local lua=tools.saved_lua(e[3])
    local hostile,enemy,owner=tools.env.GetComponentData(lua,'ishostile','isenemy','owner')
    return 'hostile='..tostring(hostile and true or false)..' enemy='..tostring(enemy and true or false)..' owner='..tostring(owner)..' ' end
  -- A docked ship of the player's and its container's internal storage (SHIP: a saved ID or a slot):
  --   {tick,'storage_look',SHIP}: read only, tools.storage_look
  --   {tick,'store',SHIP} / {tick,'retrieve',SHIP}: the interact menu's "Put into storage" and "Retrieve from storage"
  --   (menu.buttonPutIntoStorage: PutShipIntoStorage for a ship at an outside dock, else RequestShipFromInternalStorage2)
  elseif op=='storage_look' then call=function() return tools.storage_look(e[3]) end
  elseif op=='store' or op=='retrieve' then call=function()
    for _,line in ipairs({'void PutShipIntoStorage(UniverseID containerid, UniverseID shipid);',
      'bool RequestShipFromInternalStorage2(UniverseID shipid, bool highpriority, UniverseID refcomponentid);',
      'UniverseID GetContextByClass(UniverseID componentid, const char* classname, bool includeself);',
      'bool IsShipAtExternalDock(UniverseID shipid);','UniverseID GetPlayerID(void);','bool IsShipBeingRetrieved(UniverseID shipid);',
      'bool HasContainerFreeInternalShipStorage(UniverseID containerid, UniverseID shipid);',
      'bool CanPutShipIntoStorage(UniverseID containerid, UniverseID shipid);'}) do pcall(ffi.cdef,line) end
    local id=tools.ship_id(e[3])
    local container=tools.C.GetContextByClass(id,'container',false)
    if container==0 then return 'no_container' end
    -- the entry's conditions (menu_interactmenu.lua "putinstorage"): greyed out without room, or while X4 does not
    -- let the ship in (CanPutShipIntoStorage), or while a stored ship is on its way out
    if op=='store' then
     if not tools.C.IsShipAtExternalDock(id) then return 'inside' end
     if not tools.C.HasContainerFreeInternalShipStorage(container,id) then return 'greyed no_room' end
     if not tools.C.CanPutShipIntoStorage(container,id) then return 'greyed cannot' end
     tools.C.PutShipIntoStorage(container,id);return 'put'
    end
    if tools.C.IsShipAtExternalDock(id) then return 'outside' end
    if tools.C.IsShipBeingRetrieved(id) then return 'greyed on_its_way' end
    return 'requested='..tostring(tools.C.RequestShipFromInternalStorage2(id,false,tools.C.GetPlayerID())) end
  -- One part of a ship's weapons as the docked menu and the map's loadout page set it. SHIP is a slot or a saved ID, N
  -- the part's position in tools.systems' lists (1-based).
  --   {tick,'tgroup_mode',SHIP,N,MODE} / {tick,'tgroup_armed',SHIP,N,BOOL}: turret group N
  --   {tick,'turret_set',SHIP,N,MODE}: single turret N
  --   {tick,'part_mode',SHIP,MODE} / {tick,'part_armed',SHIP,BOOL}: the ship's first turret part, whichever kind it is:
  --     turret group 1 when the ship has groups (a destroyer), else single turret 1 (a frigate)
  --   {tick,'drone_set',SHIP,KIND,N}: the drone type's Nth mode / {tick,'drone_armed',SHIP,KIND,BOOL}
  --   {tick,'weapon_group',SHIP,N,PRIMARY,GROUP,BOOL}: weapon N in or out of a weapon group (the group's checkbox)
  elseif op=='tgroup_mode' or op=='tgroup_armed' then call=function()
    for _,line in ipairs({'void SetTurretGroupMode2(UniverseID defensibleid, UniverseID contextid, const char* path, const char* group, const char* mode);',
      'void SetTurretGroupArmed(UniverseID defensibleid, UniverseID contextid, const char* path, const char* group, bool arm);'}) do pcall(ffi.cdef,line) end
    local s=tools.systems(e[3])
    local g=assert(s.groups[e[4]],'ui replay script: no turret group '..tostring(e[4]))
    if op=='tgroup_mode' then tools.C.SetTurretGroupMode2(s.id,g.context,g.path,g.group,e[5])
    else tools.C.SetTurretGroupArmed(s.id,g.context,g.path,g.group,e[5] and true or false) end
    return 'ffi group='..(g.group~='' and g.group or g.path) end
  elseif op=='part_mode' or op=='part_armed' then call=function()
    for _,line in ipairs({'void SetTurretGroupMode2(UniverseID defensibleid, UniverseID contextid, const char* path, const char* group, const char* mode);',
      'void SetTurretGroupArmed(UniverseID defensibleid, UniverseID contextid, const char* path, const char* group, bool arm);',
      'void SetWeaponMode(UniverseID weaponid, const char* mode);','void SetWeaponArmed(UniverseID weaponid, bool arm);'}) do pcall(ffi.cdef,line) end
    local s=tools.systems(e[3])
    local g,t=s.groups[1],s.turrets[1]
    if g then
     if op=='part_mode' then tools.C.SetTurretGroupMode2(s.id,g.context,g.path,g.group,e[4])
     else tools.C.SetTurretGroupArmed(s.id,g.context,g.path,g.group,e[4] and true or false) end
     return 'ffi group='..(g.group~='' and g.group or g.path)
    elseif t then
     if op=='part_mode' then tools.C.SetWeaponMode(t.id,e[4]) else tools.C.SetWeaponArmed(t.id,e[4] and true or false) end
     return 'ffi turret'
    end
    return 'no_turrets' end
  elseif op=='turret_set' then call=function()
    pcall(ffi.cdef,'void SetWeaponMode(UniverseID weaponid, const char* mode);')
    local t=assert(tools.systems(e[3]).turrets[e[4]],'ui replay script: no single turret '..tostring(e[4]))
    tools.C.SetWeaponMode(t.id,e[5]);return 'ffi' end
  elseif op=='drone_set' or op=='drone_armed' then call=function()
    for _,line in ipairs({'void SetDroneMode(UniverseID defensibleid, const char* dronetype, const char* mode);',
      'void SetDroneTypeArmed(UniverseID defensibleid, const char* dronetype, bool arm);'}) do pcall(ffi.cdef,line) end
    local s=tools.systems(e[3])
    local drone
    for _,d in ipairs(s.drones) do if d.kind==e[4] then drone=d end end
    if not drone then return 'no_drones' end
    if op=='drone_armed' then tools.C.SetDroneTypeArmed(s.id,e[4],e[5] and true or false);return 'ffi' end
    local mode=assert(drone.modes[e[5]],'ui replay script: no drone mode '..tostring(e[5]))
    tools.C.SetDroneMode(s.id,e[4],mode);return 'ffi mode='..mode end
  elseif op=='weapon_group' then call=function()
    pcall(ffi.cdef,'void SetWeaponGroup(UniverseID defensibleid, UniverseID weaponid, bool primary, uint32_t groupidx, bool value);')
    local s=tools.systems(e[3])
    local w=assert(s.weapons[e[4]],'ui replay script: no weapon '..tostring(e[4]))
    tools.C.SetWeaponGroup(s.id,w.id,e[5] and true or false,e[6],e[7] and true or false);return 'ffi' end
  elseif op=='drop_cargo' then call=function() return tostring(tools.C.DropCargo(tools.slot_id(tools.own_slot),e[3],e[4])) end
  -- Read only: {tick,'drops_look'[,METRES]}: the ownerless drops (class collectable) in this client's player's sector
  -- within METRES (5000) of its ship: how many, the nearest's distance (scenario magnet: the container magnet pulls them).
  elseif op=='drops_look' then call=function()
    for _,line in ipairs({'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);','bool IsComponentClass(UniverseID componentid, const char* classname);'}) do pcall(ffi.cdef,line) end
    local env=tools.env
    local ship=tools.C.GetPlayerOccupiedShipID()
    local shiplua=env.ConvertStringToLuaID(tostring(ship))
    local sector=shiplua and env.GetContextByClass(shiplua,'sector',false)
    if not sector then return 'sector=none' end
    local count,nearest,by=0,nil,{}
    for _,owner in ipairs({'ownerless','player'}) do
     local ok,objects=pcall(env.GetContainedObjectsByOwner,owner,sector)
     for _,object in ipairs(ok and type(objects)=='table' and objects or {}) do
      local id=env.ConvertIDTo64Bit(object)
      if tools.C.IsComponentClass(id,'collectable') or tools.C.IsComponentClass(id,'collectablewares') then
       local fine,d=pcall(tools.C.GetDistanceBetween,ship,id)
       d=fine and tonumber(d) or nil
       if d and d<=(tonumber(e[3]) or 5000) then count=count+1;by[owner]=(by[owner] or 0)+1;nearest=(not nearest or d<nearest) and d or nearest end
      end
     end
    end
    return string.format('drops=%d nearest=%s ownerless=%d player=%d',count,nearest and string.format('%.0f',nearest) or '-',by.ownerless or 0,by.player or 0) end
  -- Test only (MD Stock, canonical: in every client's plan at the same tick): a slot's ship gets deployables to launch.
  elseif op=='launch_stock' then call=function()          -- (the ship: a slot or a saved ID)
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Stock',{ship=type(e[3])=='number' and tools.slot_lua(e[3]) or tools.saved_lua(e[3]),macro=e[4],amount=e[5] or 1});return 'lua' end
  -- Test only (MD ProbeFar, canonical): a resource probe launched at the first ore the galaxy's sectors have.
  elseif op=='probe_far' then call=function() tools.env.AddUITriggeredEvent('X4LAN_UiReplay','ProbeFar',{});return 'lua' end
  -- Test only (MD GroupsLook, canonical): the members of md.Setup's four player groups, and whether each slot's ship is
  -- among the controlled ones (native_gate_player_groups).
  elseif op=='groups_look' then call=function()
    local ships={}
    for k=1,tools.slots or 0 do ships[k]=tools.slot_lua(k) end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','GroupsLook',ships);return 'lua' end
  -- Test only (MD EscortLook, canonical): the ships that protect each slot's ship (the Terran cadet's wingmate), their
  -- formation, distance and target, and the pilot a protector sees on the ship (native_gate_player_escort.xml).
  elseif op=='escort_look' then call=function()
    local ships={}
    for k=1,tools.slots or 0 do ships[k]=tools.slot_lua(k) end
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','EscortLook',ships);return 'lua' end
  -- Test only (MD EscortTarget): {tick,'escort_target'[,macro][,metres]} as a person's click: a Xenon ship without a pilot
  -- that far ahead of this player's ship (default a scout at 500 m) becomes this player's target (the galaxy signal
  -- runs in this player's scope on every client, as goto_slot's).
  elseif op=='escort_target' then call=function()
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_escort_target',
      tostring(e[3] or 'ship_xen_s_scout_01_a_macro'),tonumber(e[4]) or 500)
    return 'escort target' end
  -- Test only, read only (scoped: the colours of this client's own HUD): X4's relation status of each slot's ship and of
  -- the protectors the last escort_look found ($X4LAN_EscortGuards on the slot's player entity), as the target system
  -- reads it (GetRelationStatus4: 5 own property = green, 4 allied, 3 friendly, 2 neutral = blue, 1 enemy, 0 hostile).
  elseif op=='escort_colour' then call=function()
    pcall(ffi.cdef,'typedef struct { int relationStatus; int relationValue; int relationLEDValue; bool isBoostedValue; const char* owningFactionID; } RelationDetails2;')
    pcall(ffi.cdef,'RelationDetails2 GetRelationStatus4(const UniverseID componentid, const char*const connectionname);')
    local function status(id)
     local ok,r=pcall(tools.C.GetRelationStatus4,id,'')
     return ok and (tostring(r.relationStatus)..'/'..ffi.string(r.owningFactionID)) or '?'
    end
    -- the map's list and info colours read these (menu_map getContainerNameAndColors / getObjectColor: a mission
    -- target amber, the player's own green, hostile or enemy red, else white), the HUD's its faction colour option
    local function flags(lua)
     local ok,own,mission,enemy,hostile=pcall(tools.env.GetComponentData,lua,'isplayerowned','ismissiontarget','isenemy','ishostile')
     if not ok then return '' end
     return '/own='..tostring(own)..'/mission='..tostring(mission)..'/enemy='..tostring(enemy)..'/hostile='..tostring(hostile)
    end
    local parts={}
    pcall(ffi.cdef,'int GetConfigSetting(const char*const setting);')
    local okf,factioncolour=pcall(function() return tools.C.GetConfigSetting('factioncolortargetsystem') end)
    parts[1]='factioncolour='..(okf and tostring(factioncolour) or '?')
    for k=1,tools.slots or 0 do
     local ship=tools.slot_id(k)
     local text='slot'..k..'='..(ship and status(ship) or 'none')
     local player=tools.gate.ui_inventory_player and tools.gate.ui_inventory_player(k)
     local ok,guards=pcall(function() return player and tools.env.GetNPCBlackboard(tools.env.ConvertStringToLuaID(player),'$X4LAN_EscortGuards') end)
     if ok and type(guards)=='table' then
      for _,g in ipairs(guards) do
       local id=tools.env.ConvertStringTo64Bit(tostring(g))
       text=text..',guard:'..(tostring(id):gsub('ULL$',''))..'='..status(id)..flags(g)
      end
     else text=text..',guards=?' end
     parts[#parts+1]=text
    end
    return table.concat(parts,' ') end
  -- Test only (MD EscortFront, canonical): the protectors of slot K's ship (default this client's) are put 150 m ahead
  -- of it, looking its way, so its player's camera sees them (their order brings them back into the formation).
  elseif op=='escort_front' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','EscortFront',tools.slot_lua(e[3] or tools.own_slot));return 'lua' end
  -- Test only (scoped, as a click on it): the first protector the last escort_look found for this client's own ship
  -- becomes this player's target (the target box and the target monitor show it).
  elseif op=='escort_select' then call=function()
    local player=tools.gate.ui_inventory_player and tools.gate.ui_inventory_player(tools.own_slot)
    local guards=player and tools.env.GetNPCBlackboard(tools.env.ConvertStringToLuaID(player),'$X4LAN_EscortGuards')
    if type(guards)~='table' or not guards[1] then return 'no_guard' end
    local id=tools.env.ConvertStringTo64Bit(tostring(guards[1]))
    return tostring(tools.C.SetSofttarget(id,''))..' '..(tostring(id):gsub('ULL$','')) end
  -- Test only (this client's open map, as a look at it): the colour the map's lists and its info header give this
  -- player's first protector (menu_map getContainerNameAndColors / getObjectColor) against the map's player colour; a
  -- question the map opened with (its first-open hint) is closed first, so a picture shows the map.
  elseif op=='escort_map' then call=function()
    local menu=tools.menu('MapMenu')
    if not menu then return 'no_map' end
    if menu.contextMenuMode and menu.closeContextMenu then pcall(menu.closeContextMenu) end
    local player=tools.gate.ui_inventory_player and tools.gate.ui_inventory_player(tools.own_slot)
    local guards=player and tools.env.GetNPCBlackboard(tools.env.ConvertStringToLuaID(player),'$X4LAN_EscortGuards')
    if type(guards)~='table' or not guards[1] then return 'no_guard' end
    local function rgb(c) return type(c)=='table' and string.format('%d,%d,%d',c.r or -1,c.g or -1,c.b or -1) or tostring(c) end
    local id=tools.env.ConvertStringTo64Bit(tostring(guards[1]))
    local okl,_,listcolour=pcall(menu.getContainerNameAndColors,guards[1],0,false,false)
    local oko,infocolour=pcall(menu.getObjectColor,id)
    local colours=menu.holomapcolor or {}
    return 'list='..(okl and rgb(listcolour) or '?')..' info='..(oko and rgb(infocolour) or '?')..' player='..rgb(colours.playercolor)..
      ' friend='..rgb(colours.friendcolor)..' mission='..rgb(colours.missioncolor) end
  -- Test only (the Hyperion story walk, hyperion-4): {tick,'hyp_bot',SLOT} (canonical, MD HypBot): reads the story's
  -- state and moves SLOT's ship to where its next stage happens (a trigger sector, the gate to scan, the Hyperion);
  -- one row HYP_BOT per client with the stage and the story's cue states (equal on every client = in step).
  elseif op=='hyp_bot' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_UiReplay','HypBot',{ship=tools.slot_lua(e[3]),slot=e[3]});return 'lua' end
  -- Test only: {tick,'mis_talk'}: Comm on the first person among the objective targets of this client's missions
  -- (a person's 'talk to' objective: the interact menu's Comm, StartConversationFromMenu).
  elseif op=='mis_talk' then call=function()
    for i=1,tonumber(tools.env.GetNumMissions()) or 0 do
     local d={tools.env.GetMissionDetails(i)}
     for index=0,3 do
      local ok,target=pcall(function() return tools.C.GetMissionIDObjectiveTarget(tools.env.ConvertStringTo64Bit(tostring(d[1])),index) end)
      local id=ok and (tostring(target):gsub('ULL$','')) or '0'
      if id~='0' then
       local ok3,class=pcall(function() return ffi.string(tools.C.GetComponentClass(tools.env.ConvertStringTo64Bit(id))) end)
       if ok3 and (class=='npc' or class=='computer') then
        tools.env.StartConversationFromMenu('default',tools.env.ConvertStringToLuaID(id));return 'talk id='..id..' class='..class
       end
      end
     end
    end
    return 'no_person' end
  elseif op=='comm' then call=function() return tools.env.StartConversationFromMenu('default',tools.slot_lua(e[3])) end
  -- Missions and conversations (players/missions/ui_missions.h). mis_fixture: the test offer (MD native_gate_ui_replay.xml), canonical;
  -- the rest as the briefing menu, the map's mission list and the dialog call the stock entries.
  -- {tick,'mis_fixture',SLOT,'keep'}: the trigger audit's fixture (tools/dev/trigger_audit.py): the mission stays after its
  -- player's zone changes, and its listeners (TRIG_AUDIT rows) and the global tree start.
  elseif op=='mis_fixture' then call=function() tools.env.AddUITriggeredEvent('X4LAN_UiMissions','Fixture',{location=tools.slot_lua(e[3] or 1),keep=e[4]});return 'lua' end
  -- Mission type tests (MD MissionTest; tools/dev/mission_matrix.py writes the plans): mt_offer, canonical like
  -- mis_fixture, makes the test offer of type e[3] for slot e[4]; mt_accept, in that slot's plan, accepts it as the
  -- stock menus accept an offer.
  elseif op=='mt_offer' then call=function()
    tools.env.AddUITriggeredEvent('X4LAN_MissionTest','Offer',{type=tostring(e[3]),slot=tostring(e[4] or 1),location=tools.slot_lua(e[4] or 1)});return 'lua' end
  elseif op=='mt_accept' then call=function()
    local offer,actor=tools.missions.find_offer('X4LAN mt '..tostring(e[3])..' '..tostring(e[4] or 1))
    tools.env.SignalObject(actor,'accept',tools.env.ConvertStringToLuaID(offer));return offer end
  -- Every stock generic mission on demand (tools/dev/mission_sweep.py; MD GmForce), canonical:
  --  {tick,'gm_force',GENERATOR,VARIANT,SLOT}: X4's own generator md.<GENERATOR>.GenerateGenericMission is asked for
  --    that variant at the stations nearest slot SLOT's ship, in that slot's scope (S.slot_signal), so the offer is
  --    that player's as X4's per-slot offers are; rows MT_GM (made, or why not) and MT_GM_END (the mission's end).
  --  {tick,'offers_mark'} (this client): the offers its menus list now; {tick,'offer_accept_new'}: accepts the first
  --    offer (no tutorial, with a client to signal) that was not there at the mark, as the menus accept an offer.
  -- Test fixture (canonical): {tick,'offers_gen',SLOT}: X4's own generic offer selection for that slot's player now
  -- (MD SlotOffers -> md.GenericMissions.EvaluateSectorMissions): slot k inside its scope with the generation open, as the
  -- session's periodic slot offers; slot 1 outside every scope, as X4's own manager generates (#57: its offers are slot 1's).
  elseif op=='offers_gen' then call=function()
    local k=tonumber(e[3]) or 1
    return tools.session.slot_signal(k,'x4lan_slot_offers',k)..' slot='..k end
  elseif op=='gm_force' then call=function()
    local k=tonumber(e[5]) or 1
    return tools.session.slot_signal(k,'x4lan_gm_force',k,{tostring(e[3]),tonumber(e[4]) or 1,tools.slot_lua(k)})..
     ' '..tostring(e[3])..':'..tostring(e[4])..' slot='..k end
  elseif op=='offers_mark' then call=function()
    tools.missions.marked={}
    local offers=tools.missions.offers()
    for _,o in ipairs(offers) do tools.missions.marked[o.id]=true end
    tools.missions.before={}
    for _,m in ipairs(tools.missions.missions_now()) do tools.missions.before[m.id]=true end
    return 'n='..#offers end
  elseif op=='offer_accept_new' then call=function()
    for _,o in ipairs(tools.missions.offers()) do
     if not (tools.missions.marked or {})[o.id] and not o.kind:find('^tutorial') then
      local name=o.name:gsub('%s+','_')
      if not o.actor then return 'talk '..o.kind..' '..name end
      tools.env.SignalObject(o.actor,'accept',tools.env.ConvertStringToLuaID(o.id))
      return 'accepted '..o.kind..' '..o.faction..' '..name
     end
    end
    return 'none' end
  -- {tick,'offer_accept_other'} (test only, this client): accepts the first offer of X4's whole list that another player
  -- owns (gate.mpp_owner), as a stale menu would; the replayed accept is refused on every client (UI_REPLAY_APPLIED
  -- result=refused what=offer_of_slot_<k>) and the offer stays its owner's. Result: tried <owner> <type> <name>, or none.
  elseif op=='offer_accept_other' then call=function()
    for _,o in ipairs(tools.missions.offers(true)) do
     local owner=tools.gate.mpp_owner and tonumber(tools.gate.mpp_owner(o.id)) or 0
     if owner~=0 and owner~=(tools.own_slot or 1) and o.actor and not o.kind:find('^tutorial') then
      tools.env.SignalObject(o.actor,'accept',tools.env.ConvertStringToLuaID(o.id))
      return 'tried '..owner..' '..o.kind..' '..o.name:gsub('%s+','_')
     end
    end
    return 'none' end
  -- {tick,'chain_take',TYPE[,TYPE...]} (this client; tools/dev/mission_sweep.py chains): every offer that was not
  --   there at the last offers_mark and whose main type (GetMissionOfferDetails: 'plot', 'tutorial', 'think', ...) is
  --   one of TYPEs is accepted as the offer menus accept it (its actor's 'accept' signal); a taken offer joins the
  --   mark, so it is taken once. An offer without an actor is taken in a talk: it is named, not taken.
  elseif op=='chain_take' then call=function()
    local wanted={}
    for index=3,#e do
     wanted[tostring(e[index])]=true
    end
    tools.missions.marked=tools.missions.marked or {}
    local taken={}
    for _,offer in ipairs(tools.missions.offers()) do
     local maintype=offer.kind:match('^([^/]*)')
     local new=not tools.missions.marked[offer.id]
     if new and wanted[maintype] then
      tools.missions.marked[offer.id]=true
      local name=offer.name:gsub('%s+','_')
      if offer.actor then
       tools.env.SignalObject(offer.actor,'accept',tools.env.ConvertStringToLuaID(offer.id))
       taken[#taken+1]=offer.kind..':'..name
      else
       taken[#taken+1]='talk:'..offer.kind..':'..name
      end
     end
    end
    if #taken==0 then
     return 'none'
    end
    return 'taken='..#taken..' '..table.concat(taken,' ')
  end
  -- The stock offers as this client's menus list them (tools/dev/mission_matrix.py offers): offers_list names them
  -- (type, faction; the row is the result), offer_accept_n accepts the e[3]-th as the menus accept an offer (an offer
  -- that is taken through a talk has no actor to signal: refused here), mis_list names the missions, mis_abort_new
  -- aborts those that were not there at the last offers_list (a start's own story stays).
  -- Read only, this client's own: {tick,'offers_shown'}: the offers the map's Mission Offers list shows here, read as the map
  -- reads them (Helper.ffiVLA over the stock list; #57: its own slot's and nobody's), counted by owner (gate.mpp_owner).
  elseif op=='offers_shown' then call=function()
    local list,owners,keys={},{},{}
    tools.env.Helper.ffiVLA(list,'uint64_t',tools.C.GetNumCurrentMissionOffers,tools.C.GetCurrentMissionOffers,true)
    for _,id in ipairs(list) do
     local owner=tools.gate.mpp_owner and tools.gate.mpp_owner((tostring(id):gsub('ULL$',''))) or -1
     if not owners[owner] then owners[owner]=0;keys[#keys+1]=owner end
     owners[owner]=owners[owner]+1
    end
    table.sort(keys)
    local parts={}
    for _,k in ipairs(keys) do parts[#parts+1]=k..':'..owners[k] end
    local all=tonumber(tools.C.GetNumCurrentMissionOffers(true)) or 0
    return 'n='..#list..' all='..all..' owners='..(#parts>0 and table.concat(parts,',') or '-') end
  elseif op=='offers_list' then call=function()
    local offers,parts=tools.missions.offers(),{}
    tools.missions.before={}
    for _,m in ipairs(tools.missions.missions_now()) do tools.missions.before[m.id]=true end
    for i,o in ipairs(offers) do parts[#parts+1]=i..':'..o.kind..':'..o.faction..(o.actor and '' or ':talk') end
    return 'n='..#offers..' '..table.concat(parts,' ') end
  elseif op=='offer_accept_n' then call=function()
    local o=tools.missions.offers()[e[3]]
    if not o then return 'none' end
    if not o.actor then return 'talk '..o.kind end
    tools.env.SignalObject(o.actor,'accept',tools.env.ConvertStringToLuaID(o.id));return 'accepted '..o.kind..' '..o.name:gsub('%s+','_') end
  -- offer_accept_next: the first stock offer (no tutorial, one with a client to signal) this plan has not tried yet;
  -- mis_new: the missions that were not there at the last offers_list.
  elseif op=='offer_accept_next' then call=function()
    tools.missions.tried=tools.missions.tried or {}
    for i,o in ipairs(tools.missions.offers()) do
     if o.actor and not o.kind:find('^tutorial') and not tools.missions.tried[o.id] then
      tools.missions.tried[o.id]=true
      tools.env.SignalObject(o.actor,'accept',tools.env.ConvertStringToLuaID(o.id))
      return 'accepted '..o.kind..' '..o.faction..' '..(o.name:gsub('%s+','_'))
     end
    end
    return 'none' end
  -- {tick,'offer_accept_menu','map'|'briefing'[,'new']} (test only, this client): the next generic offer (no tutorial, no
  -- plot; with 'new' only one made after the last offers_mark) as offer_accept_next picks it,
  -- accepted by the stock menu's own Accept button handler, as a person's click runs it: the map's offer context menu
  -- (MapMenu.buttonMissionOfferAccept with the context data its offer row gives) or the briefing menu
  -- (MissionBriefingMenu.buttonAccept). The handler's own SignalObject is the capture; what the handler does after it
  -- (closing a menu that a script did not open) may fail: the row says so after the accept.
  elseif op=='offer_accept_menu' then call=function()
    tools.missions.tried=tools.missions.tried or {}
    for _,o in ipairs(tools.missions.offers()) do
     local fresh=e[4]~='new' or not (tools.missions.marked or {})[o.id]
     if fresh and o.actor and not o.kind:find('^tutorial') and not o.kind:find('^plot') and not tools.missions.tried[o.id] then
      tools.missions.tried[o.id]=true
      local m
      if e[3]=='briefing' then
       m=assert(tools.menu('MissionBriefingMenu'),'no briefing menu')
       m.isOffer=true;m.missionID=tools.env.ConvertStringTo64Bit(o.id);m.missionData={offeractor=o.actor,onlinechapter=''}
      else
       m=assert(tools.menu('MapMenu'),'no map menu')
       if not m.shown then return 'map_closed' end   -- the handler needs the open map (rc_mm open first)
       m.contextMenuMode='mission';m.contextMenuData={missionid=o.id,offeractor=o.actor,onlinechapter=''}
      end
      local ok,why=pcall(e[3]=='briefing' and m.buttonAccept or m.buttonMissionOfferAccept)
      return 'accepted '..o.kind..' '..o.faction..' '..(o.name:gsub('%s+','_'))..' by='..tostring(e[3])..
       (ok and '' or ' after='..tostring(why):sub(1,80))
     end
    end
    return 'none' end
  -- {tick,'offer_interact'} (test only, this client): the next generic offer (offer_accept_menu's pick) taken the way of an
  -- offer that is not accepted from a list: the player's interaction on the offer (the target monitor's 'missionoffer
  -- interaction', the interact key or a click on the monitor: CreateInteractionDescriptor2 + RaisePlayerInteractionEvent).
  -- X4's script then accepts the offer into a conversation with its client ('mission_offer') whose briefing opens as a
  -- conversation menu, as on a station or after an NPC's call. {tick,'offer_brief_accept'}: that briefing's own Accept
  -- (the SHOWN MissionBriefingMenu's buttonAccept, what its click runs); the row names the menu's offer.
  elseif op=='offer_interact' then call=function()
    tools.missions.tried=tools.missions.tried or {}
    for _,o in ipairs(tools.missions.offers()) do
     if o.actor and not o.kind:find('^tutorial') and not o.kind:find('^plot') and not tools.missions.tried[o.id] then
      tools.missions.tried[o.id]=true
      local env=tools.env
      local id=env.CreateInteractionDescriptor2('missionoffer interaction',env.ConvertStringToLuaID(o.id))
      env.RaisePlayerInteractionEvent(id)
      return 'raised '..o.kind..' '..o.faction..' '..(o.name:gsub('%s+','_'))..' offer='..o.id..' id='..tostring(id)
     end
    end
    return 'none' end
  elseif op=='offer_brief_accept' then call=function()
    local m=tools.menu('MissionBriefingMenu')
    if not m or not m.shown then return 'no_briefing' end
    local what='offer='..tostring(m.missionID)..' isOffer='..tostring(m.isOffer)..' actor='..tostring(m.missionData and m.missionData.offeractor)
    local ok,why=pcall(m.buttonAccept)
    return 'accepted '..what..(ok and '' or ' after='..tostring(why):sub(1,80)) end
  -- {tick,'offer_tab'} (test only, this client): the open map's Mission Offers tab, by the left bar's own call
  -- (MapMenu.buttonToggleObjectList('missionoffer')); the row: the offers its list shows (offers_shown's count).
  -- {tick,'offer_ctx'[,'new']}: the context menu of the next generic offer (offer_accept_menu's pick), opened as a mouse
  -- click on its row opens it (MapMenu.showMissionContext); the row names the context frame and its bottom table in view
  -- pixels, and what greys out its Accept (X4's mission limit), so the harness CLICKS that Accept by window messages.
  -- {tick,'offer_ctx_state'[,'reopen']}: that offer's state: gone (taken), or still offered with its context menu open
  -- or closed ('reopen': opened again, the geometry again).
  elseif op=='offer_tab' then call=function()
    local m=tools.menu('MapMenu')
    if not (m and m.shown) then return 'map_closed' end
    if m.infoTableMode~='missionoffer' then m.buttonToggleObjectList('missionoffer') end
    local list={}
    tools.env.Helper.ffiVLA(list,'uint64_t',tools.C.GetNumCurrentMissionOffers,tools.C.GetCurrentMissionOffers,true)
    return 'tab='..tostring(m.infoTableMode)..' shown='..#list..' all='..(tonumber(tools.C.GetNumCurrentMissionOffers(true)) or 0)..
     ' '..tools.missions.map_offers(m) end
  -- {tick,'offer_map_probe'} (test only, this client): the map's own offer list build (MapMenu.updateMissionOfferList(true))
  -- under pcall, and its first offer's details as the map asks for them (the 64-bit ID's text, 'ULL' and all) beside the
  -- plain decimal: why the tab holds fewer offers than the stock list.
  elseif op=='offer_map_probe' then call=function()
    local m,env=tools.menu('MapMenu'),tools.env
    local list={}
    env.Helper.ffiVLA(list,'uint64_t',tools.C.GetNumCurrentMissionOffers,tools.C.GetCurrentMissionOffers,true)
    if not list[1] then return 'none' end
    local s=tostring(list[1])
    local raw={pcall(function() return env.GetMissionOfferDetails(env.ConvertStringToLuaID(s)) end)}
    local plain={pcall(function() return env.GetMissionOfferDetails(env.ConvertStringToLuaID((s:gsub('ULL$','')))) end)}
    local okg,g=pcall(function() return ffi.string(tools.C.GetMissionGroupDetails2(env.ConvertStringTo64Bit(s)).id) end)
    local oku,why=pcall(m.updateMissionOfferList,true)
    return 'id='..s..' type='..type(list[1])..' raw='..tostring(raw[1])..':'..tostring(raw[2])..':'..tostring(raw[6])..
     ' plain='..tostring(plain[1])..':'..tostring(plain[2])..':'..tostring(plain[6])..' group='..tostring(okg)..':'..tostring(g):sub(1,60)..
     ' update='..tostring(oku)..':'..tostring(why):sub(1,200)..' '..tools.missions.map_offers(m) end
  elseif op=='offer_ctx' or op=='offer_ctx_state' then call=function()
    local m=tools.menu('MapMenu')
    if not (m and m.shown) then return 'map_closed' end
    local env,X=tools.env,tools.missions
    local function geometry(id)
      m.closeContextMenu()
      m.showMissionContext(env.ConvertStringTo64Bit(id))
      local d=m.contextMenuData or {}
      local f=m.contextFrame and m.contextFrame.properties or {}
      pcall(ffi.cdef,'bool IsMissionLimitReached(bool includeupkeep, bool includeguidance, bool includeplot);')
      local ok,limit=pcall(function() return tools.C.IsMissionLimitReached(false,false,false) end)
      local function n(v) return string.format('%.1f',tonumber(v) or -1) end
      return 'id='..id..' mode='..tostring(m.contextMenuMode)..' offer='..tostring(d.isoffer)..' vw='..n(env.Helper.viewWidth)..
       ' vh='..n(env.Helper.viewHeight)..' x='..n(d.xoffset)..' y='..n(d.yoffset)..' w='..n(d.width)..' h='..n(d.height)..
       ' fx='..n(f.x)..' fy='..n(f.y)..' by='..n(d.bottomYOffset)..' bh='..n(d.bottomHeight)..' bl='..tostring(d.bottomLines)..
       ' bt='..((d.briefingbuttontext or '')~='' and 1 or 0)..' limit='..tostring(ok and limit)..' online='..tostring(d.onlinechapter)
    end
    if op=='offer_ctx' then
     X.tried=X.tried or {}
     for _,o in ipairs(X.offers()) do
      local fresh=e[3]~='new' or not (X.marked or {})[o.id]
      if fresh and o.actor and not o.kind:find('^tutorial') and not o.kind:find('^plot') and not X.tried[o.id] then
       X.tried[o.id]=true
       X.ctx={id=o.id,missions=tonumber(env.GetNumMissions()) or 0}
       return 'ctx '..geometry(o.id)..' kind='..o.kind..' name='..(o.name:gsub('%s+','_'))
      end
     end
     return 'none'
    end
    local c=X.ctx
    if not c then return 'none' end
    local present=false
    for _,o in ipairs(X.offers(true)) do if o.id==c.id then present=true end end
    local d=m.contextMenuData
    local open=m.contextMenuMode=='mission' and d and (tostring(d.missionid):gsub('ULL$',''))==c.id
    local missions=tonumber(env.GetNumMissions()) or 0
    local head='state='..(not present and 'gone' or open and 'open' or 'closed')..' missions='..c.missions..'->'..missions
    head=head..' '..X.map_offers(m)
    if present and not open and e[3]=='reopen' then return head..' reopened '..geometry(c.id) end
    return head..' id='..c.id end
  -- {tick,'offer_row'} (test only, this client): where a person clicks an offer's ROW in the open Mission Offers tab (the
  -- stock list's own row: its onRowChanged opens the context menu): the first visible generic offer row's middle in
  -- view pixels, from the table's own row heights (rx= ry= vw= vh=); nothing is opened here.
  -- {tick,'offer_row_state'}: the context menu that click opened (any offer's): its geometry as offer_ctx gives it; that
  -- offer becomes the one offer_ctx_state follows.
  elseif op=='offer_row' or op=='offer_row_state' then call=function()
    local m=tools.menu('MapMenu')
    if not (m and m.shown) then return 'map_closed' end
    local env,X=tools.env,tools.missions
    local function n(v) return string.format('%.1f',tonumber(v) or -1) end
    if op=='offer_row_state' then
      local d=m.contextMenuData or {}
      if m.contextMenuMode~='mission' or not d.missionid then return 'state=none mode='..tostring(m.contextMenuMode)..' '..X.map_offers(m) end
      local id=(tostring(d.missionid):gsub('ULL$',''))
      X.ctx={id=id,missions=tonumber(env.GetNumMissions()) or 0}
      local f=m.contextFrame and m.contextFrame.properties or {}
      pcall(ffi.cdef,'bool IsMissionLimitReached(bool includeupkeep, bool includeguidance, bool includeplot);')
      local ok,limit=pcall(function() return tools.C.IsMissionLimitReached(false,false,false) end)
      return 'ctx id='..id..' mode=mission offer='..tostring(d.isoffer)..' vw='..n(env.Helper.viewWidth)..' vh='..n(env.Helper.viewHeight)..
       ' x='..n(d.xoffset)..' y='..n(d.yoffset)..' w='..n(d.width)..' h='..n(d.height)..' fx='..n(f.x)..' fy='..n(f.y)..
       ' by='..n(d.bottomYOffset)..' bh='..n(d.bottomHeight)..' bl='..tostring(d.bottomLines)..' limit='..tostring(ok and limit)..
       ' by_row='..tostring(m.missionModeContext)
    end
    if m.infoTableMode~='missionoffer' then return 'tab='..tostring(m.infoTableMode) end
    local generic={}
    for _,o in ipairs(X.offers()) do
      if o.actor and not o.kind:find('^tutorial') and not o.kind:find('^plot') then generic[o.id]=o end
    end
    local any={}
    for _,o in ipairs(X.offers(true)) do any[o.id]=o end
    local first
    local frame=m.infoFrame
    for _,w in ipairs(frame and frame.content or {}) do
      if w.type=='table' and w.id==m.infoTable then
        local gtr=GetTopRow or env.GetTopRow
        local top=tonumber(gtr and gtr(w.id)) or 1
        local group,co=nil,tonumber(env.Helper.standardContainerOffset) or 0
        local y=(tonumber(frame.properties.y) or 0)+(tonumber(w.properties.y) or 0)
        local x=(tonumber(frame.properties.x) or 0)+(tonumber(w.properties.x) or 0)+(tonumber(w.properties.width) or 0)/2
        local fixed=0
        for i,row in ipairs(w.rows) do
          local p=row.properties or {}
          local shown=p.fixed or i>=top+fixed
          if p.fixed then fixed=i end
          if shown then
            if (row.group or 0)~=(group or 0) then y=y+((group or 0)~=0 and co or 0)+((row.group or 0)~=0 and co or 0); group=row.group end
            local h=tonumber(row:getHeight()) or 0
            local data=row.rowdata
            local id=type(data)=='table' and (tostring(data[1]):gsub('ULL$','')) or nil
            if id and any[id] and not first then
              first='row='..i..' top='..top..' id='..id..' kind='..any[id].kind..' rx='..n(x)..' ry='..n(y+(tonumber(p.paddingTop) or 0)+h/2)..
               ' vw='..n(env.Helper.viewWidth)..' vh='..n(env.Helper.viewHeight)..' rows='..#w.rows..' generic=none'
            end
            if id and generic[id] then
              return 'row='..i..' top='..top..' id='..id..' kind='..generic[id].kind..' rx='..n(x)..' ry='..n(y+(tonumber(p.paddingTop) or 0)+h/2)..
               ' vw='..n(env.Helper.viewWidth)..' vh='..n(env.Helper.viewHeight)..' rows='..#w.rows
            end
            y=y+h+(tonumber(p.paddingTop) or 0)+(tonumber(p.paddingBottom) or 0)+(p.borderBelow~=false and env.Helper.borderSize or 0)
          end
        end
        if first then return first end
        return 'none rows='..#w.rows..' top='..top..' '..X.map_offers(m)
      end
    end
    return 'no_table'
  end
  -- {tick,'mis_limit'} (read only, this client): what greys out the offer menus' Accept buttons: X4's
  -- IsMissionLimitReached(false,false,false) (the map's and the briefing's test) and with every kind counted.
  elseif op=='mis_limit' then call=function()
    pcall(ffi.cdef,'bool IsMissionLimitReached(bool includeupkeep, bool includeguidance, bool includeplot);')
    local ok,a=pcall(function() return tools.C.IsMissionLimitReached(false,false,false) end)
    local ok2,b=pcall(function() return tools.C.IsMissionLimitReached(true,true,true) end)
    return 'limit='..tostring(ok and a)..' all_kinds='..tostring(ok2 and b)..' missions='..tostring(tools.env.GetNumMissions()) end
  -- {tick,'mis_unmark',TEXT} (test only, after offers_mark): this player's missions whose name holds TEXT (blanks as _)
  -- count as new again, so the bot (op bot: the newest mission) plays one taken before a continue.
  elseif op=='mis_unmark' then call=function()
    local parts={}
    for _,m in ipairs(tools.missions.missions_now()) do
     local name=m.name:gsub('%s+','_')
     if name:find(tostring(e[3]),1,true) and (tools.missions.before or {})[m.id] then
      tools.missions.before[m.id]=nil;parts[#parts+1]=m.id..':'..name
     end
    end
    return 'unmarked='..#parts..' '..table.concat(parts,' ') end
  elseif op=='mis_new' then call=function()
    local parts={}
    for _,m in ipairs(tools.missions.missions_now()) do
     if not (tools.missions.before or {})[m.id] then parts[#parts+1]=(m.name:gsub('%s+','_')) end
    end
    return 'new='..#parts..' '..table.concat(parts,' ') end
  -- A real stock offer finished by this client's player (tools/dev/mission_matrix.py real):
  --  {tick,'offer_accept_named',name}: accepts the stock offer whose name (blanks as _) holds that text, as the
  --    menus accept an offer;
  --  {tick,'mis_goto',metres}: puts this player's ship that far from the first target of the first new mission's
  --    objective, looking at it (MD MtGoto, a signal on the galaxy made by this client: every client replays it in
  --    this player's scope. Not a UI event: one made in slot k's scope is posted on slot k's player, where no cue
  --    that nobody owns listens; seen live, 17 Nov);
  --  {tick,'mis_goto_at',x,y,z[,name]}: the same flight to a spot given in metres relative to that target, in the
  --    target's own frame (a plot's "fly to this part of the station"); with a name the mission whose name holds
  --    that text (blanks as _), new or not;
  --  {tick,'mis_target'}: that target becomes this player's target, as a click on it would make it;
  --  {tick,'account'}: the account this client's menus show (read only).
  elseif op=='offer_accept_named' then call=function()
    for _,o in ipairs(tools.missions.offers()) do
     local name=o.name:gsub('%s+','_')
     if name:find(tostring(e[3]),1,true) then
      if not o.actor then return 'talk '..name end
      tools.env.SignalObject(o.actor,'accept',tools.env.ConvertStringToLuaID(o.id))
      return 'accepted '..o.kind..' '..o.faction..' '..name
     end
    end
    return 'none' end
  -- {tick,'goto_slot',k,metres}: this player's ship is put that far from slot k's ship, looking at it (MD MtGoto, the
  -- same signal as mis_goto): two players meet in one sector without the flight.
  -- {tick,'ui_ping'}: a UI event of this client's menus kind that no stock script listens for (screen X4LAN_Audit); the
  -- audit's shared cue AuditShared, which no player owns, logs who it heard it from.
  elseif op=='ui_ping' then call=function() tools.env.AddUITriggeredEvent('X4LAN_Audit','Ping',tonumber(e[3]) or 1);return 'lua' end
  elseif op=='goto_slot' then call=function()
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto',tools.slot_lua(e[3]),tonumber(e[4]) or 300)
    return 'goto slot '..tostring(e[3]) end
  -- Test only: {tick,'goto_obj',SAVED,metres}: the same for a saved object (a gate, a highway's entry gate), so a test
  -- starts in front of a transition without the flight; {tick,'goto_obj',SAVED,{x,y,z}}: at that spot in the object's own
  -- frame (metres), looking at it (mis_goto_at's form: a gate's front is along its own axis, not the zone's).
  elseif op=='goto_obj' then call=function()
    local at=type(e[4])=='table' and {tonumber(e[4][1]) or 0,tonumber(e[4][2]) or 0,tonumber(e[4][3]) or 0} or (tonumber(e[4]) or 300)
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto',tools.saved_lua(e[3]),at)
    return 'goto '..tostring(e[3]) end
  -- Test only: {tick,'known_obj',SAVED}: a saved gate's way made known to the player faction (the gate, both sectors,
  -- their highways: the replay MD's MtKnown), as a player who has flown it has it: X4's autopilot plans over known gates only.
  elseif op=='known_obj' then call=function()
    tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_known',tools.saved_lua(e[3]))
    return 'known '..tostring(e[3]) end
  -- Test only, read only (scoped: this client's own player): {tick,'place'}: the sector and zone its ship is in now (the
  -- zone may be a highway), the position in the sector and the speed; under 'every', the course of a transition.
  -- Test only, read only (scoped: this client's own player): {tick,'obj_dist',SAVED}: how far this player's ship is from
  -- the saved object's centre (X4's GetDistanceBetween) and its speed: a ship flown at a station's centre that stops short
  -- of it hit the hull; one that comes within a few metres of it flew through (scenario apart, 3 Dec).
  elseif op=='obj_dist' then call=function()
    pcall(ffi.cdef,'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);')
    local env=tools.env
    local id=tools.C.GetPlayerOccupiedShipID()
    local ship=env.ConvertStringToLuaID(tostring(id))
    if not ship or tostring(ship)=='ID: 0' then return 'ship=none' end
    local ok,d=pcall(tools.C.GetDistanceBetween,id,tools.saved_id(e[3]))
    return string.format('d=%s speed=%s hull=%s shield=%s',ok and string.format('%.0f',d) or 'err',tostring(math.floor(tonumber(env.GetComponentData(ship,'speed')) or -1)),
      tostring(env.GetComponentData(ship,'hullpercent')),tostring(env.GetComponentData(ship,'shieldpercent'))) end
  -- Test only, read only (scoped: this client's own player): {tick,'body_look',SAVED}: the physics bodies of the saved object
  -- (a gate's or an accelerator's trigger too) and of this player's ship as X4 keeps them: scene, its anchor zone, the body's
  -- position and where a body made now would be (gate.body_look, determinism/physics/body_look.h; the gates agent's round trip, 3 Dec).
  -- Test only, read only (scoped; tele-live-1, 14 Dec): {tick,'body_here'}: gate.body_look of the room, the walkable module
  -- and the container this client's own player stands in (which scene holds the floor under it).
  elseif op=='body_here' then call=function()
    if not tools.gate.body_look then return 'body_here=none' end
    pcall(ffi.cdef,'UniverseID GetContextByClass(UniverseID,const char*,bool);')
    pcall(ffi.cdef,'UniverseID GetPlayerContainerID(void);')
    local function n(v) return tonumber((tostring(v):gsub('ULL$',''))) end
    local player=tools.C.GetPlayerID()
    local out={}
    for _,w in ipairs({{'room',n(tools.C.GetContextByClass(player,'room',false))},{'walk',n(tools.C.GetContextByClass(player,'walkablemodule',false))},
                       {'cont',n(tools.C.GetPlayerContainerID())}}) do
      out[#out+1]=w[1]..'='..tostring(w[2])..'['..tostring(w[2] and w[2]>0 and tools.gate.body_look(w[2]))..']'
    end
    return table.concat(out,' ') end
  -- Test only, read only (scoped; tele-live-2, 14 Dec): {tick,'body_tree'}: gate.body_tree of the room this client's own
  -- player stands in, down to its grandchildren's children (which part holds the floor, in which scene), and of each
  -- ancestor of that room up to the walkable module (the part alone).
  elseif op=='body_tree' then call=function()
    if not tools.gate.body_tree then return 'body_tree=none' end
    pcall(ffi.cdef,'UniverseID GetContextByClass(UniverseID,const char*,bool);')
    pcall(ffi.cdef,'UniverseID GetParentComponent(UniverseID);')
    local function n(v) return tonumber((tostring(v):gsub('ULL$',''))) end
    local player=tools.C.GetPlayerID()
    local room=n(tools.C.GetContextByClass(player,'room',false))
    local walk=n(tools.C.GetContextByClass(player,'walkablemodule',false))
    if not room or room<=0 then return 'body_tree=noroom walk='..tostring(walk) end
    local up,at={},room
    for _=1,4 do
      local ok,p=pcall(function() return n(tools.C.GetParentComponent(at)) end)
      if not ok or not p or p<=0 then break end
      up[#up+1]=tostring(tools.gate.body_tree(p,0))
      if p==walk then break end
      at=p
    end
    return 'body_tree=room '..tostring(tools.gate.body_tree(room,3))..' up '..table.concat(up,' ') end
  -- Test only, read only (scoped; tele-live-2, 14 Dec): {tick,'body_census'}: gate.body_census of the container this
  -- client's own player stands in: every physics body of every scene owned by a part of it (what holds the floor).
  elseif op=='body_census' then call=function()
    if not tools.gate.body_census then return 'body_census=none' end
    pcall(ffi.cdef,'UniverseID GetPlayerContainerID(void);')
    local c=tonumber((tostring(tools.C.GetPlayerContainerID()):gsub('ULL$','')))
    if not c or c<=0 then return 'body_census=nocontainer' end
    return 'body_census=c'..c..' '..tostring(tools.gate.body_census(c,tools.own_slot)) end
  elseif op=='body_look' then call=function()
    if not tools.gate.body_look then return 'body_look=none' end
    local function n(v) if type(v)=='number' then return v end return tonumber((tostring(v):gsub('ULL$',''))) end
    local ship=n(tools.C.GetPlayerOccupiedShipID())
    return 'obj['..tostring(tools.gate.body_look(n(tools.saved_id(e[3]))))..'] ship['..tostring(ship and ship>0 and tools.gate.body_look(ship))..']' end
  -- Test only, read only: {tick,'dock_look'}: whether X4 holds this client's slot's ship as docked (a save made docked
  -- must resume docked, the owner's rule; ap-13): the ship's parent component and its class (a docking bay when X4
  -- docked it, the zone when it only stands on its pad), its docking bay and container by GetContextByClass, X4's
  -- 'isdocked' and the occupied ship. One row: 'dock_look ship=.. parent=..:CLASS bay=.. container=..:CLASS isdocked=..'.
  elseif op=='dock_look' then call=function()
    for _,line in ipairs({'UniverseID GetParentComponent(UniverseID componentid);','const char* GetComponentClass(UniverseID componentid);',
      'UniverseID GetPlayerOccupiedShipID(void);','UniverseID GetContextByClass(UniverseID,const char*,bool);'}) do pcall(ffi.cdef,line) end
    local C,env=ffi.C,tools.env
    local function dec(v) return (tostring(v):gsub('ULL$','')) end
    local function class(id) local ok,c=pcall(C.GetComponentClass,id);return ok and c~=nil and ffi.string(c) or 'err' end
    local own=tools.gate and tools.gate.pilot_ship and tools.gate.pilot_ship(tools.own_slot or 1)
    local okocc,occ=pcall(C.GetPlayerOccupiedShipID)
    local ship=own and ffi.new('UniverseID',own) or (okocc and occ) or nil
    if not ship or dec(ship)=='0' then return 'dock_look ship=none' end
    local okp,parent=pcall(C.GetParentComponent,ship)
    local okb,bay=pcall(C.GetContextByClass,ship,'dockingbay',false)
    local okc,cont=pcall(C.GetContextByClass,ship,'container',false)
    local lua=env.ConvertStringToLuaID(dec(ship))
    local docked=env.GetComponentData(lua,'isdocked')
    return string.format('dock_look ship=%s parent=%s:%s bay=%s container=%s:%s isdocked=%s occupied=%s',dec(ship),
      okp and dec(parent) or 'err',okp and dec(parent)~='0' and class(parent) or '-',okb and dec(bay) or 'err',
      okc and dec(cont) or 'err',okc and dec(cont)~='0' and class(cont) or '-',tostring(docked and true or false),okocc and dec(occ) or 'err') end
  elseif op=='place' then call=function()
    local env=tools.env
    local ship=env.ConvertStringToLuaID(tostring(tools.C.GetPlayerOccupiedShipID()))
    if not ship or tostring(ship)=='ID: 0' then return 'ship=none' end
    local sector,zone=env.GetContextByClass(ship,'sector',false),env.GetContextByClass(ship,'zone',false)
    local highway=env.GetContextByClass(ship,'highway',false)
    local p=tools.C.GetObjectPositionInSector(env.ConvertIDTo64Bit(ship))
    -- the player's activity and the ship's pilot's AI command (who flies it: a script left running shows here)
    local pilot=env.GetComponentData(ship,'assignedpilot')
    local command,action
    if pilot then command,action=env.GetComponentData(pilot,'aicommand','aicommandaction') end
    local function word(v) return (tostring(v):gsub('%s+','_')) end
    return string.format('sector=%s zone=%s highway=%s pos=%.0f,%.0f,%.0f speed=%s activity=%s ai=%s/%s',tostring(sector and env.GetComponentData(sector,'macro')),
      tostring(zone and env.GetComponentData(zone,'macro')),tostring(highway and env.GetComponentData(highway,'macro')),p.x,p.y,p.z,
      tostring(math.floor(tonumber(env.GetComponentData(ship,'speed')) or -1)),word(env.GetPlayerActivity and env.GetPlayerActivity()),
      word(command),word(action))..
      -- whether this client's faction view knows the sector and zone it is in (the HUD's sector name and the map read it)
      string.format(' known=%s/%s',tostring(sector and env.GetComponentData(sector,'isknown')),tostring(zone and env.GetComponentData(zone,'isknown'))) end
  elseif op=='mis_goto' or op=='mis_target' or op=='mis_goto_at' then call=function()
    for i=1,tonumber(tools.env.GetNumMissions()) or 0 do
     local id,name=tools.env.GetMissionDetails(i)
     id=tostring(id)
     local wanted
     if op=='mis_goto_at' and e[6] then wanted=tostring(name):gsub('%s+','_'):find(tostring(e[6]),1,true)~=nil
     else wanted=not (tools.missions.before or {})[id] end
     if wanted then
      local target=(tostring(tools.C.GetMissionIDObjectiveTarget(tools.env.ConvertStringTo64Bit(id),1)):gsub('ULL$',''))
      if target=='0' then return 'no_target' end
      if op=='mis_target' then return tostring(tools.C.SetSofttarget(tools.env.ConvertStringTo64Bit(target),''))..' '..target end
      if op=='mis_goto_at' then
       tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto',
        tools.env.ConvertStringToLuaID(target),{tonumber(e[3]) or 0,tonumber(e[4]) or 0,tonumber(e[5]) or 0})
       return 'goto_at '..target
      end
      tools.env.SignalObject(tools.env.ConvertStringTo64Bit(tostring(tools.C.GetPlayerGalaxyID())),'x4lan_goto',
       tools.env.ConvertStringToLuaID(target),tonumber(e[3]) or 500)
      return 'goto '..target
     end
    end
    return 'no_mission' end
  elseif op=='account' then call=function() return tostring(tools.env.GetPlayerMoney()) end
  -- mis_look (read only): what each mission that was not there at the last offers_list asks for, as this client's
  -- menus would show it: type, objective text, progress and the objective's targets (class, name, sector).
  elseif op=='mis_look' then call=function()
    local parts={}
    local function word(v) return (tostring(v):gsub('%s+','_')) end
    for i=1,tonumber(tools.env.GetNumMissions()) or 0 do
     local d={tools.env.GetMissionDetails(i)}
     if not (tools.missions.before or {})[tostring(d[1])] then
      local o={tools.env.GetMissionObjective(i)}
      local targets={}
      for index=0,3 do
       local ok,target=pcall(function() return tools.C.GetMissionIDObjectiveTarget(tools.env.ConvertStringTo64Bit(tostring(d[1])),index) end)
       local id=ok and (tostring(target):gsub('ULL$','')) or '0'
       if id~='0' then
        local lua_id=tools.env.ConvertStringToLuaID(id)
        local ok2,name,sector=pcall(tools.env.GetComponentData,lua_id,'name','sector')
        local ok3,class=pcall(function() return ffi.string(tools.C.GetComponentClass(tools.env.ConvertStringTo64Bit(id))) end)
        targets[#targets+1]=index..'='..id..'/'..(ok3 and class or '?')..'/'..word(ok2 and name or '?')..'/'..word(ok2 and sector or '?')
       end
      end
      parts[#parts+1]=word(d[2])..'|'..word(d[6])..'/'..word(d[7])..'|'..word(o[1])..'|'..word(o[4])..'/'..word(o[5])..'|'..table.concat(targets,',')
     end
    end
    return 'look='..#parts..' '..table.concat(parts,' ; ') end
  -- {tick,'own_look'} (read only, scoped): this client's player as its own screens show it (K.own_look).
  elseif op=='own_look' then call=function()
    return K.own_look(tools)
  end
  -- {tick,'mis_mine'} (read only, scoped): this client's own missions as its mission menus list them (IDs) and its active
  -- mission as its HUD shows it (scenario boardmission: another player's boarding mission is in neither).
  elseif op=='mis_mine' then call=function()
    local ids={}
    for _,m in ipairs(tools.missions.missions_now()) do ids[#ids+1]=tostring(m.id):match('%d+') or tostring(m.id) end
    return 'n='..#ids..' active='..(tostring(tools.C.GetActiveMissionID()):gsub('ULL$',''))..' ids='..(#ids>0 and table.concat(ids,',') or '-')
  end
  elseif op=='mis_list' then call=function()
    local parts={}
    for _,m in ipairs(tools.missions.missions_now()) do parts[#parts+1]=(m.name:gsub('%s+','_')) end
    return 'n='..#parts..' '..table.concat(parts,' ') end
  elseif op=='mis_abort_new' then call=function()
    local n=0
    for _,m in ipairs(tools.missions.missions_now()) do
     if not (tools.missions.before or {})[m.id] then tools.C.AbortMission(tools.env.ConvertStringTo64Bit(m.id));n=n+1 end
    end
    return 'aborted='..n end
  -- Test only: the generic missions' limit per sector (MD GmLimit), canonical like mis_fixture.
  elseif op=='gm_limit' then call=function() tools.env.AddUITriggeredEvent('X4LAN_UiMissions','GmLimit',e[3]);return 'lua' end
  -- Test only: slot e[3]'s ship loses its hull (native_gate_pilot_respawn.xml Kill), in every present client's plan at the same tick.
  -- Test only: walking slot e[3] leaves its ship through the airlock (players/slots/pilot_death.h pvehk_ask), in every present
  -- client's plan at the same tick; a person's click on the console goes through presentation/ui/menus/ui_compslot.h instead.
  -- Test only: this client asks X4 for a reload of its UI, as a window resize or a UI scale change does (the stock Lua
  -- call ScheduleReloadUI); with native_gate_ui_reload_hold the session goes on and X4 reloads after it.
  elseif op=='ui_reload' then call=function() tools.env.ScheduleReloadUI();return 'asked' end
  elseif op=='slot_airlock' then call=function() return tostring(tools.gate.pilot_death_out(e[3])) end
  -- {tick,'slot_mark',K} (canonical): note slot K's vehicle now (its ship before it leaves in its suit);
  -- {tick,'slot_kill',K,'marked'}: the noted one dies instead of the slot's vehicle now (scenario suitdeath: the ship a
  -- player left in its suit).
  elseif op=='slot_mark' then call=function()
    local runtime=tools.gate.pilot_ship(e[3])
    K.slot_marks=K.slot_marks or {}
    K.slot_marks[e[3]]=runtime and string.format('%.0f',runtime) or nil
    return 'marked='..tostring(K.slot_marks[e[3]]) end
  elseif op=='slot_kill' then call=function()
    local marked=e[4]=='marked' and K.slot_marks and K.slot_marks[e[3]]
    if e[4]=='marked' and not marked then return 'no_mark' end
    tools.env.AddUITriggeredEvent('X4LAN_PilotRespawn','Kill',{slotname=tostring(e[3]),object=marked and tools.env.ConvertStringToLuaID(marked) or tools.slot_lua(e[3])})
    return 'lua'..(marked and ' marked='..marked or '') end
  elseif op=='offer_accept' or op=='offer_decline' then call=function()
    local offer,actor=tools.missions.find_offer(K.FIXTURE_OFFER)
    tools.env.SignalObject(actor,op=='offer_accept' and 'accept' or 'decline',tools.env.ConvertStringToLuaID(offer));return offer end
  elseif op=='mis_active' then call=function() return tools.C.SetActiveMission(tools.missions.find_mission(K.FIXTURE_MISSION)) end
  -- {tick,'mis_deliver'[,SLOT]}: wares handed over for the test mission, as the interact menu's 'Deliver wares' on a slot's
  -- ship does (own slot by default; the mission waits for its fixture's slot).
  elseif op=='mis_deliver' then call=function()
    local id=(tostring(tools.missions.find_mission(K.FIXTURE_MISSION)):gsub('ULL$',''))
    tools.env.SignalObject(tools.slot_lua(e[3] or tools.own_slot),'ware_mission_delivery',tools.env.ConvertStringToLuaID(id))
    return 'handed_over mission='..id end
  elseif op=='mis_none' then call=function() return tools.C.SetActiveMission(0) end
  elseif op=='mis_abort' then call=function() tools.C.AbortMission(tools.missions.find_mission(K.FIXTURE_MISSION));return 'ffi' end
  elseif op=='briefing' then call=function() tools.C.StartBriefing(tools.missions.subject(e[3]),K.FIXTURE_TEXTURE,false);return 'ffi' end
  elseif op=='briefing_stop' then call=function() tools.C.StopBriefing(tools.missions.subject(e[3]),false);return 'ffi' end
  elseif op=='briefing_button' then call=function() tools.C.MissionBriefingInteractButtonClicked(tools.missions.subject(e[3]));return 'ffi' end
  -- conv_start: our conversation X4LAN_Talk with the fixture's client ('fixture', found with its offer) or a saved object.
  elseif op=='conv_start' then call=function()
    local actor=e[3]=='fixture' and (tools.missions.actor or select(2,tools.missions.find_offer(K.FIXTURE_OFFER))) or tools.saved_lua(e[3])
    tools.env.StartConversationFromMenu(e[4] or 'X4LAN_Talk',actor);return 'lua' end
  elseif op=='dialog' then call=function() tools.env.SelectDialogOption(e[3]);return 'lua' end
  -- A fleet ship's question on the target monitor (an interactive notification; presentation/ui/menus/md_media.h):
  --   {tick,'question_look'}: read only: 'question=ID', this client's interaction ID of the live question (0: none)
  --   {tick,'question_answer'}: the key or the click on the notification: the UI's RaisePlayerInteractionEvent(ID)
  --   both with 'here': the question this player's own monitor shows, as the chat key asks (else the newest of any player's)
  elseif op=='question_look' then call=function()
    return 'question='..tostring(tools.gate.md_media_question and (tools.gate.md_media_question(e[3]=='here' and 1 or 0)) or 'none')..' ' end
  elseif op=='question_answer' then call=function()
    local id=tools.gate.md_media_question and (tools.gate.md_media_question(e[3]=='here' and 1 or 0)) or 0
    if id==0 then return 'no_question' end
    tools.env.RaisePlayerInteractionEvent(id);return 'answered id='..id end
  -- The C function itself, as a script that held it before the arming (the core UI's dialog menu): the guard's hook.
  elseif op=='dialog_native' then call=function() tools.env.X4LAN_UI_REPLAY_STOCK.SelectDialogOption(e[3]);return 'native' end
  elseif op=='conv_cancel' then call=function() tools.env.CancelConversation();return 'lua' end
  -- {tick,'conversation_look'}: read only, the world's one conversation and its owner slot (presentation/ui/replay/conversation_owner.h
  -- status: owner=K, 0 nobody; manager=STATE.CURRENT, 1.0 idle), 'none' without conversation owners.
  elseif op=='conversation_look' then call=function()
    return tools.gate.conversation_owner_status and tostring(tools.gate.conversation_owner_status())..' ' or 'none' end
  -- Hiring a person who stands on a station (the conversation family's hire scope, reports/LOCKSTEP-ON-FOOT-20261101.txt):
  -- hire_talk talks to the first person of the saved station e[3] with a hiring fee (DefaultComm offers 'Hire' then);
  -- hire_confirm confirms the map's hire menu (MD opened it on 'g_hireworksomewhere') for slot e[3]'s ship or a saved
  -- object, role or post e[4] (e[5] true: a post), as its Hire button does.
  -- where: a saved object's position in its sector (read only, nothing captured), e.g. a station to start a ship next to.
  elseif op=='where' then call=function()
    local pos=tools.C.GetObjectPositionInSector(tools.saved_id(e[3]))
    return string.format('%.0f,%.0f,%.0f/%.0f',pos.x,pos.y,pos.z,math.deg(pos.yaw)) end
  -- {tick,'comm_object',SAVED}: the interact menu's Comm on a saved object from anywhere (menu_interactmenu.lua buttonComm:
  -- the first of Helper.getSuitableControlEntities, the object as the conversation's parameter).
  elseif op=='comm_object' then call=function()
    local id=tools.saved_id(e[3])
    local entities=tools.env.Helper and tools.env.Helper.getSuitableControlEntities(id,true) or {}
    if not entities[1] then error('ui replay script: nobody to comm on '..tostring(e[3])) end
    tools.env.StartConversationFromMenu('default',entities[1],id);return tostring(entities[1]) end
  elseif op=='hire_talk' then call=function()
    for _,npc in ipairs(tools.env.GetNPCs(tools.saved_id(e[3])) or {}) do
     local fee=tools.env.GetNPCBlackboard(npc,'$HiringFee')
     if type(fee)=='number' and fee>0 then tools.env.StartConversationFromMenu('default',npc);return tostring(npc)..' fee='..fee end
    end
    error('ui replay script: nobody to hire on '..tostring(e[3])) end
  elseif op=='hire_confirm' then call=function()
    for _,menu in ipairs(tools.env.Menus or {}) do
     if type(menu)=='table' and menu.name=='MapMenu' and menu.mode=='hire' then
      local target=type(e[3])=='number' and tools.slot_id(e[3]) or tools.saved_id(e[3])
      menu.contextMenuData=menu.contextMenuData or {}
      menu.contextMenuData.hireObject,menu.contextMenuData.hireRole,menu.contextMenuData.hireIsPost=target,e[4],e[5]==true
      -- The hire context (createHireContext) sets the container's discounts before its button exists (h1h): read here
      -- the same way, read only on this client.
      if not menu.hiringdiscounts and type(menu.modeparam)=='table' then
       local env=tools.env
       local discounts=env.GetComponentData(env.GetContextByClass(env.ConvertIDTo64Bit(menu.modeparam[2]),'container',true),'hiringdiscounts') or {}
       discounts.totalfactor=1
       for _,entry in ipairs(discounts) do discounts.totalfactor=discounts.totalfactor-entry.amount/100 end
       menu.hiringdiscounts=discounts
      end
      menu.buttonHire()
      return 'hire '..tostring(e[4])
     end
    end
    error('ui replay script: no hire menu open') end
  -- A faction representative and the shop it opens (md/npc_factionrepresentative.xml: the conversation's choices
  -- 'Show me your licences' and 'I would like to buy a blueprint' open BlueprintOrLicenceTraderMenu by
  -- open_conversation_menu; its Confirm adds the licences or learns the blueprints and pays the representative's station):
  --   {tick,'rep_talk',FACTION}: comm the faction's representative (GetFactionRepresentative), as the interact menu's
  --     Comm does (StartConversationFromMenu 'default'); answers the person and its station.
  --   {tick,'trader_look'}: read only: the trader menu open on this client (blueprints/licences or an item trader's),
  --     its mode, the trader's faction, what is selected and the money it read.
  --   {tick,'trader_pick',WHICH}: in the open BlueprintOrLicenceTraderMenu, select a licence or blueprint the player can
  --     buy (not held, affordable, the licence or relation it needs held; WHICH 1 the cheapest, 2 the next...) and press
  --     Confirm, as a person's two clicks do; answers what was picked and its price. {tick,'trader_pick',WHICH,COUNT}:
  --     COUNT offers from WHICH on selected before the one Confirm (a person's several selections); price= their sum.
  --   {tick,'library_look',FACTION}: read only: the blueprints the player holds, the licences of FACTION the player
  --     holds, and the money.
  elseif op=='rep_talk' then call=function()
    pcall(tools.ffi.cdef,'UniverseID GetFactionRepresentative(const char* factionid);')
    local rep=tools.C.GetFactionRepresentative(e[3])
    if rep==0 then error('ui replay script: '..tostring(e[3])..' has no representative') end
    local actor=tools.env.ConvertStringToLuaID(tostring(rep))
    local name,station=tools.env.GetComponentData(actor,'name'),tools.env.GetContextByClass(actor,'container',false)
    tools.env.StartConversationFromMenu('default',actor)
    return (tostring(rep):gsub('ULL$',''))..' name='..tostring(name)..' station='..tostring(station and tools.env.GetComponentData(station,'name')) end
  --   {tick,'rep_look',FACTION}: read only: the room the representative is in (its macro) and that room's station: X4
  --     moves the representative from the headquarters' control room into an office of its own (a dynamic interior)
  --     when the headquarters comes near a player (attention nearby), and only then does its conversation offer the shop.
  elseif op=='rep_look' then call=function()
    pcall(tools.ffi.cdef,'UniverseID GetFactionRepresentative(const char* factionid);')
    local rep=tools.C.GetFactionRepresentative(e[3])
    if rep==0 then return 'rep=none' end
    local env=tools.env
    local actor=env.ConvertStringToLuaID(tostring(rep))
    local room=env.GetContextByClass(actor,'room',false)
    local station=env.GetContextByClass(actor,'station',false)
    return 'room='..tostring(room and env.GetComponentData(room,'macro'))..' station='..tostring(station and env.GetComponentData(station,'idcode'))..' rep='..tostring(rep):gsub('ULL$','') end
  -- An item trader or a shady guy on a station (md/npc_itemtrader.xml: platform actors at the docks, their conversation's
  -- 'Show me your wares' opens InventoryTraderMenu with the wares they hold):
  --   {tick,'npc_talk',SAVED_STATION,TYPE}: comm the first person of that type ('trader', 'shadyguy') of the station;
  --     answers the person or 'nobody' with the types the station has.
  --   {tick,'itemtrader_buy',WHICH[,COUNT]}: in the open InventoryTraderMenu one piece each of COUNT wares (default
  --     one) starting with the WHICH-th cheapest ware the trader sells, then one Confirm for the whole basket.
  --   {tick,'itemtrader_sell',WHICH}: in the open InventoryTraderMenu one piece of the WHICH-th cheapest ware of the
  --     player's own inventory that the trader buys (droppable and IsWillingToBuyFromPlayer: the slider goes left),
  --     then Confirm: X4's TransferMoneyToPlayer and TransferPlayerInventoryTo.
  elseif op=='npc_talk' then call=function()
    local env,seen=tools.env,{}
    for _,npc in ipairs(env.GetNPCs(tools.saved_id(e[3])) or {}) do
     local kind=env.GetComponentData(npc,'typestring')
     seen[#seen+1]=tostring(kind)
     if kind==e[4] then env.StartConversationFromMenu('default',npc);return tostring(npc)..' name='..tostring(env.GetComponentData(npc,'name')) end
    end
    return 'nobody types='..table.concat(seen,',') end
  elseif op=='itemtrader_buy' then call=function()
    local menu=tools.menu('InventoryTraderMenu')
    if not (menu and menu.shown) then return 'no_menu' end
    pcall(tools.ffi.cdef,'bool IsWillingToSellToPlayer(UniverseID componentid, const char* warename);')
    local offers={}
    for _,w in ipairs(menu.tradewares or {}) do
     local have=(menu.traderinventory or {})[w.ware]
     if have and (have.amount or 0)>0 and tools.C.IsWillingToSellToPlayer(menu.trader,w.ware) then offers[#offers+1]=w end
    end
    table.sort(offers,function(a,b) if a.price~=b.price then return a.price<b.price end return a.ware<b.ware end)
    local first,count=e[3] or 1,e[4] or 1
    if first<1 or count<1 or first+count-1>#offers then return 'nothing_to_buy offers='..#offers end
    local wares={}
    for i=first,first+count-1 do
     wares[#wares+1]=offers[i].ware
     menu.updateTradeData(offers[i].ware,1)
    end
    local price=menu.totalprice
    menu.buttonConfirm()
    return 'bought ware='..table.concat(wares,',')..' price='..tostring(price)..' offers='..#offers end
  elseif op=='itemtrader_sell' then call=function()
    local menu=tools.menu('InventoryTraderMenu')
    if not (menu and menu.shown) then return 'no_menu' end
    pcall(tools.ffi.cdef,'bool IsWillingToBuyFromPlayer(UniverseID componentid, const char* warename);')
    local offers,held={},{}
    for _,w in ipairs(menu.tradewares or {}) do
     local mine=(menu.playerinventory or {})[w.ware]
     if mine and (mine.amount or 0)>0 then
      held[#held+1]=w.ware
      if tools.env.GetWareData(w.ware,'allowdrop') and tools.C.IsWillingToBuyFromPlayer(menu.trader,w.ware) then offers[#offers+1]=w end
     end
    end
    table.sort(offers,function(a,b) if a.price~=b.price then return a.price<b.price end return a.ware<b.ware end)
    local w=offers[e[3] or 1]
    if not w then return 'nothing_to_sell held='..table.concat(held,',') end
    menu.updateTradeData(w.ware,-1)
    local price=menu.totalprice
    menu.buttonConfirm()
    return 'sold ware='..w.ware..' price='..tostring(price)..' offers='..#offers end
  -- A station's control panel (presentation/ui/menus/ui_compslot.h hack; the panels of a room are connections of its macro, e.g. the
  -- Security Office's 'connection35' hack_all_turrets, 'connection38' hack_shieldgenerators, 'connection43'
  -- hack_watchdogs):
  --   {tick,'panel_find'[,ROOM[,MACRO]]}: read only: the control panels of the room this client's player is in, or of
  --     the station's room whose transporter name holds ROOM ('Security'), or of the room of macro MACRO next to that one
  --     (the office beside the corridor that holds the transporter): each connection name ConnectionNN of the room that
  --     GetControlPanelInfo knows, name:type:ishack:hacked.
  --   {tick,'hack_yes',TYPE[,ROOM[,MACRO]]}: the question's Yes (UserQuestionMenu 'hackpanel': StartControlPanelHack) on the
  --     panel of that type in that room, as a person's click on Yes does. X4's hack itself does not ask where the player
  --     stands (the question's test before it does): on the station is enough.
  --   {tick,'panel_look',SLOT}: canonical, read only: inside that slot's scope, the panels of its player's room and
  --     whether that player has hacked them (X4's answer is the player's own memory of hacked panels).
  elseif op=='panel_find' then call=function()
    local room,found=tools.panels(e[3] and tools.room_named(e[3],e[4]) or nil)
    if not room then return 'room=none' end
    local parts={}
    for _,p in ipairs(found) do parts[#parts+1]=p.connection..':'..p.type..':'..tostring(p.ishack)..':'..tostring(p.hacked) end
    return 'room='..(tostring(room):gsub('ULL$',''))..' panels='..#found..' '..table.concat(parts,' ') end
  elseif op=='hack_yes' then call=function()
    local room,found=tools.panels(e[4] and tools.room_named(e[4],e[5]) or nil)
    for _,p in ipairs(found) do
     if p.type==e[3] then
      local slot=tools.ffi.new('UIComponentSlot');slot.component=room;slot.connection=p.connection
      tools.C.StartControlPanelHack(slot,e[3])
      return 'asked '..p.connection..' '..e[3]..' hacked_before='..tostring(p.hacked)
     end
    end
    return 'no_panel '..tostring(e[3])..' panels='..#found end
  elseif op=='panel_look' then call=function()
    local k=e[3]
    if k~=1 and tools.gate.mpp_scope(k)~=1 then error('ui replay script: no scope for slot '..tostring(k)) end
    local ok,result=pcall(function()
      local room,found=tools.panels()
      local parts={}
      for _,p in ipairs(found) do parts[#parts+1]=p.type..'='..tostring(p.hacked) end
      return 'slot='..k..' room='..(tostring(room or 'none'):gsub('ULL$',''))..' '..table.concat(parts,' ') end)
    if k~=1 and tools.gate.mpp_unscope(k)~=1 then error('ui replay script: the scope of slot '..tostring(k)..' did not close') end
    if not ok then error(result) end
    return result end
  elseif op=='trader_look' then call=function()
    for _,name in ipairs({'BlueprintOrLicenceTraderMenu','InventoryTraderMenu'}) do
     local menu=tools.menu(name)
     if menu and menu.shown then
      local picked=0
      for _ in pairs(type(menu.blueprintstopurchase)=='table' and menu.blueprintstopurchase or {}) do picked=picked+1 end
      for _ in pairs(type(menu.licencestopurchase)=='table' and menu.licencestopurchase or {}) do picked=picked+1 end
      return 'shown='..name..' mode='..tostring(menu.mode)..' faction='..tostring(menu.traderfaction)..' picked='..picked..
       ' total='..tostring(menu.totalprice)..' money='..tostring(menu.playermoney)
     end
    end
    return 'shown=none' end
  elseif op=='trader_pick' then call=function()
    local menu=tools.menu('BlueprintOrLicenceTraderMenu')
    if not (menu and menu.shown) then return 'no_menu' end
    local env=tools.env
    local which,money=e[3] or 1,env.GetPlayerMoney()
    local offers={}
    if menu.mode=='licence' then
     for _,licence in ipairs(menu.licences or {}) do
      if licence.issellable and not env.HasLicence('player',licence.type,menu.traderfaction) and licence.minrelation<=menu.uirelation
         and (licence.precursor==nil or env.HasLicence('player',licence.precursor,menu.traderfaction)) and licence.price<=money then
       offers[#offers+1]={price=licence.price,name=licence.type,pick=function() menu.buttonSelectLicence(licence,licence.price) end}
      end
     end
    else
     local function consider(ware,price)
      local tradelicence=env.GetWareData(ware,'tradelicence')
      if not menu.blueprintlist[ware] and price<money and env.HasLicence('player',tradelicence,menu.traderfaction) then
       offers[#offers+1]={price=price,name=ware,pick=function() menu.buttonSelectBlueprint(ware,price) end}
      end
     end
     for tag,wares in pairs(menu.table_wares or {}) do
      for key,value in pairs(wares) do
       if type(value)=='table' then for ware,price in pairs(value) do consider(ware,price) end else consider(key,value) end
      end
     end
    end
    table.sort(offers,function(a,b) if a.price~=b.price then return a.price<b.price end return a.name<b.name end)
    local picked,names,price={},{},0
    for i=which,which+math.max(1,e[4] or 1)-1 do
     local offer=offers[i]
     if offer and price+offer.price<=money then picked[#picked+1]=offer;names[#names+1]=offer.name;price=price+offer.price end
    end
    if #picked==0 then menu.buttonCancel();return 'nothing_to_buy offers='..#offers..' money='..tostring(money)..' cancelled' end
    for _,offer in ipairs(picked) do offer.pick() end
    menu.buttonConfirm()
    return 'bought '..tostring(menu.mode)..'='..table.concat(names,'+')..' count='..#picked..' price='..price..' offers='..#offers..' money='..tostring(money) end
  -- {tick,'company_look'}: read only, scoped (K.SCOPED): what this client's menus see of its own company and of the
  -- other players' (own companies, factions mode): its money, the player faction's ships and stations as the property
  -- list asks for them, headquarters, research count, known factions, its relations to a fixed list of factions, and
  -- for every other slot's ship the owner, owner name, isplayerowned and relation as the HUD and the map read them.
  elseif op=='company_look' then call=function()
    local env,C,ffi=tools.env,tools.C,tools.ffi
    for _,line in ipairs({'uint32_t GetNumAllFactionShips(const char* factionid);','uint32_t GetNumHQs(const char* factionid);'}) do pcall(ffi.cdef,line) end
    local parts={'money='..string.format('%.0f',tonumber(env.GetPlayerMoney()) or -1)}
    local function try(name,f) local ok,v=pcall(f);parts[#parts+1]=name..'='..(ok and tostring(v) or 'err') end
    try('ships',function() return tonumber(C.GetNumAllFactionShips('player')) end)
    try('stations',function() return #(env.GetContainedStationsByOwner('player',nil,true) or {}) end)
    try('hqs',function() return tonumber(C.GetNumHQs('player')) end)
    try('known',function() return #(env.GetLibrary('factions') or {}) end)
    -- research as this client's menus read it (HasResearched in the presentation scope) for the wares any slot holds
    try('research',function()
      pcall(ffi.cdef,'bool HasResearched(const char* wareid);')
      local wares,seen={},{}
      for k=1,tools.slots or 1 do
        local list=tools.gate.research_list and tools.gate.research_list(k)
        for ware in tostring(list or ''):gmatch('[%w_]+') do if not seen[ware] and ware~='nil' then seen[ware]=true;wares[#wares+1]=ware end end
      end
      table.sort(wares)
      local held={}
      for _,ware in ipairs(wares) do if C.HasResearched(ware) then held[#held+1]=ware end end
      return #held..'/'..#wares..(#held>0 and ':'..table.concat(held,'+') or '') end)
    local rel={}
    for _,f in ipairs(K.COMPANY_FACTIONS) do
      local ok,v=pcall(env.GetUIRelation,f)
      rel[#rel+1]=f..':'..(ok and tostring(v) or 'err')
    end
    parts[#parts+1]='rel='..table.concat(rel,',')
    local own=tonumber(tostring(tools.own_slot):match('%d+'))
    for k=1,tools.slots or 1 do
      local ok,row=pcall(function()
        local ship=tools.slot_lua(k)
        local owner,name,mine,hostile=env.GetComponentData(ship,'owner','ownername','isplayerowned','ishostile')
        local okr,r=pcall(env.GetUIRelation,owner)
        return 'owner='..tostring(owner)..'|name='..(tostring(name):gsub('%s','_'))..'|mine='..tostring(mine and true or false)..
          '|hostile='..tostring(hostile and true or false)..'|rel='..(okr and tostring(r) or 'err')
      end)
      parts[#parts+1]='slot'..k..(k==own and '(me)' or '')..'='..(ok and row or 'err:'..tostring(row):sub(1,60))
    end
    for k=1,tools.slots or 1 do
      local cents=tools.gate.ui_trade_money and tools.gate.ui_trade_money(k)
      parts[#parts+1]='acct'..k..'='..(cents and string.format('%.0f',cents/100) or '-')
    end
    return table.concat(parts,' ') end
  elseif op=='library_look' then call=function()
    local env,C=tools.env,tools.C
    pcall(tools.ffi.cdef,'uint32_t GetNumBlueprints(const char* set, const char* category, const char* macroname);')
    local held=0
    for _,licence in ipairs(env.GetOwnLicences(e[3]) or {}) do if env.HasLicence('player',licence.type,e[3]) then held=held+1 end end
    return 'blueprints='..tostring(tonumber(C.GetNumBlueprints('','',''))).. ' licences='..held..' money='..tostring(env.GetPlayerMoney()) end
  -- A player's own inventory (each slot's player entity holds one; slot k's is reached in slot k's scope).
  -- {tick,'inv_seed',slot,ware,amount}: test fixture, canonical: that slot's player gets the wares inside the slot's scope,
  -- the same on every client; answers the player entity it reached and the amount before->after.
  -- {tick,'inv_look',slot,ware}: canonical, read only: the slot's amount as its scope reads it.
  -- {tick,'inv_read',ware}: this client's own amount as its menus read it (the presentation scope).
  elseif op=='inv_seed' or op=='inv_look' then call=function()
    local k=e[3]
    if k~=1 and tools.gate.mpp_scope(k)~=1 then error('ui replay script: no scope for slot '..tostring(k)) end
    local function amount() local item=(tools.env.GetPlayerInventory() or {})[e[4]];return item and item.amount or 0 end
    local ok,result=pcall(function()
      local _,who=pcall(function() return tostring(tools.C.GetPlayerID()) end)
      local before=amount()
      if op=='inv_seed' then tools.env.AddInventory(nil,e[4],e[5]) end
      return 'slot='..tostring(k)..' player='..tostring(who)..' '..tostring(e[4])..'='..tostring(before)..(op=='inv_seed' and '->'..tostring(amount()) or '') end)
    if k~=1 and tools.gate.mpp_unscope(k)~=1 then error('ui replay script: the scope of slot '..tostring(k)..' did not close') end
    if not ok then error(result) end
    return result end
  -- {tick,'inv_total'}: this client's own inventory as its menus read it (the presentation scope): pieces and kinds.
  elseif op=='inv_total' then call=function()
    local pieces,kinds=0,0
    for _,item in pairs(tools.env.GetPlayerInventory() or {}) do pieces=pieces+(item.amount or 0);kinds=kinds+1 end
    return 'pieces='..pieces..' kinds='..kinds..' money='..tostring(tools.env.GetPlayerMoney()) end
  -- {tick,'inv_kit'} / {tick,'suit_kit'}: this client's own player's suit wares (scoped): what its inventory holds of the
  -- suit's kinds (weapon_*, engine_*, bomb_* wares: inv=ware:amount,... sorted); with suit_kit also the suit it is in: its
  -- macro, its weapons' and engines' macros (its upgrade slots, sorted) and each bomb launcher's ammunition. The suitkit
  -- action test compares each player's suit with its own inventory (players/slots/pilot_death.h psuit_wares; X4's eject).
  elseif op=='inv_kit' or op=='suit_kit' then call=function()
    for _,line in ipairs({'UniverseID GetPlayerOccupiedShipID(void);',
      'size_t GetNumUpgradeSlots(UniverseID destructibleid, const char* macroname, const char* upgradetypename);',
      'UniverseID GetUpgradeSlotCurrentComponent(UniverseID destructibleid, const char* upgradetypename, size_t slot);',
      'const char* GetCurrentAmmoOfWeapon(UniverseID weaponid);','bool IsComponentClass(UniverseID componentid, const char* classname);'}) do
     pcall(ffi.cdef,line)
    end
    local C,env=tools.C,tools.env
    local held={}
    for ware,item in pairs(env.GetPlayerInventory() or {}) do
     local n=type(item)=='table' and tonumber(item.amount) or 0
     if type(ware)=='string' and (ware:match('^weapon_') or ware:match('^engine_') or ware:match('^bomb_')) and n>0 then held[#held+1]=ware..':'..n end
    end
    table.sort(held)
    local inv='inv='..(#held>0 and table.concat(held,',') or '-')
    if op=='inv_kit' then return inv end
    local suit=C.GetPlayerOccupiedShipID()
    if suit==0 then return 'no_suit '..inv end
    local function macro(id)
     local ok,m=pcall(function() return env.GetComponentData(env.ConvertStringToLuaID((tostring(id):gsub('ULL$',''))),'macro') end)
     return ok and m and tostring(m) or '?'
    end
    local out,ammo={'suit='..macro(suit)},{}
    for _,kind in ipairs({'weapon','engine'}) do
     local got={}
     for i=1,tonumber(C.GetNumUpgradeSlots(suit,'',kind)) or 0 do
      local w=C.GetUpgradeSlotCurrentComponent(suit,kind,i)
      if w~=0 then
       got[#got+1]=macro(w)
       if kind=='weapon' and C.IsComponentClass(w,'bomblauncher') then
        local a=C.GetCurrentAmmoOfWeapon(w);a=a~=nil and ffi.string(a) or ''
        ammo[#ammo+1]=a~='' and a or 'none'
       end
      end
     end
     table.sort(got);out[#out+1]=kind..'s='..(#got>0 and table.concat(got,',') or '-')
    end
    table.sort(ammo);out[#out+1]='ammo='..(#ammo>0 and table.concat(ammo,',') or '-')
    out[#out+1]=inv
    return table.concat(out,' ') end
  elseif op=='inv_read' then call=function()
    local _,who=pcall(function() return tostring(tools.C.GetPlayerID()) end)
    local item=(tools.env.GetPlayerInventory() or {})[e[3]]
    return 'player='..tostring(who)..' '..tostring(e[3])..'='..tostring(item and item.amount or 0) end
  elseif X4LAN_UI_MENUS and X4LAN_UI_MENUS.SCRIPT_OPS[op] then call=X4LAN_UI_MENUS.script_call(e,tools,by,at)   -- menu latency (a many-tick op)
  elseif X4LAN_UI_TRADE and X4LAN_UI_TRADE.SCRIPT_OPS[op] then call=X4LAN_UI_TRADE.script_call(e,tools)   -- the trade family's ops
  elseif X4LAN_UI_FACTION and X4LAN_UI_FACTION.SCRIPT_OPS[op] then call=X4LAN_UI_FACTION.script_call(e,tools)   -- the faction family's ops
  elseif X4LAN_UI_INVENTORY_CORE and X4LAN_UI_INVENTORY_CORE.SCRIPT_OPS[op] then call=X4LAN_UI_INVENTORY_CORE.script_call(e,tools)   -- the inventory family's
  elseif X4LAN_CHAT and X4LAN_CHAT.SCRIPT_OPS[op] then call=X4LAN_CHAT.script_call(e,tools)   -- the chat's ops (native_gate_chat.lua)
  -- {tick,'mp_save',NAME} / {tick,'mp_autosave','off'|'m<minutes>'} / {tick,'mp_save_look'}: the Multiplayer session
  -- page's Save game and Autosave as its buttons do them (native_gate_probe.lua, X4LAN_MP_SAVES), and what it shows
  elseif op=='mp_save' or op=='mp_autosave' or op=='mp_save_look' then call=function()
    local f=type(X4LAN_MP_SAVES)=='table' and X4LAN_MP_SAVES[op]
    if not f then error('ui replay script: '..op..' needs the session page (native_gate_mp_menu)') end
    return f(e) end
  -- ops of files of their own (the mission bot's op registry, X4LAN_MISSION_BOT.op in native_gate_mission_bot.lua:
  -- fixtures such as a relation or an MD signal, without an edit of this list)
  elseif X4LAN_MISSION_BOT and X4LAN_MISSION_BOT.ops and X4LAN_MISSION_BOT.ops[op] then
    local spec=X4LAN_MISSION_BOT.ops[op]
    call=function() return spec.call(e,tools) end
  elseif X4LAN_RELEASE_CHECK and X4LAN_RELEASE_CHECK.SCRIPT_OPS[op] then call=X4LAN_RELEASE_CHECK.script_call(e,tools)   -- tools/dev/release_check.py's ops
  else error('unknown ui replay script op '..tostring(op)) end
  by[at]=by[at] or {};by[at][#by[at]+1]={op=op,call=call,scoped=K.SCOPED[op] or (X4LAN_RELEASE_CHECK and X4LAN_RELEASE_CHECK.SCOPED[op]) or nil,canonical=K.CANONICAL[op] or nil}
  if K.ONE_CLIENT[op] then by[at][#by[at]].canonical=true end
  local own=X4LAN_MISSION_BOT and X4LAN_MISSION_BOT.ops and X4LAN_MISSION_BOT.ops[op]   -- the bot's ops say their own frame
  if own then
   local entry=by[at][#by[at]]
   entry.scoped=entry.scoped or own.scoped or nil
   entry.canonical=entry.canonical or own.canonical or nil
  end
 end
 return by
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The trade family (native_gate_ui_replay lists 'trade', bit 1024; default off; presentation/ui/menus/ui_trade.h,
-- reports/LOCKSTEP-UI-TRADE-20261101.txt). The trade menus' world changes become events of this client's slot, for EVERY
-- slot: every client runs them at the apply tick, in slot order and call order, through the stock function, after an
-- authority check (what the call changes belongs to the slot's faction and is no other slot's ship), inside the slot's
-- faction scope (gate.ui_trade_scope: g_PlayerFaction = the owner of the slot's ship for the length of the call). X4 keeps
-- the player's money on the player faction, so coop (every slot `player`) pays from the one shared wallet and factions mode
-- from x4lan_playerk's own account. Lua C globals are wrapped here (op 0x58); the FFI setters of station trade settings
-- are hooked natively (op 0x59) and run through gate.ui_trade_run after the same check.
X4LAN_UI_TRADE={}
local T=X4LAN_UI_TRADE
T.OP_LUA,T.OP_FFI=0x58,0x59
-- The wire's numbering (presentation/ui/menus/ui_trade.h UITRADE_LUA_GLOBALS).
T.GLOBALS={'AddTradeToShipQueue','TransferPlayerMoneyTo','TransferMoneyToPlayer','SetContainerWarePriceOverride','ClearContainerWarePriceOverride',
 'SetContainerStockLimitOverride','ClearContainerStockLimitOverride','SetMinBudget','SetMaxBudget','SignalObject','SetVirtualCargoMode'}
-- The argument naming what a call changes (the ship that trades; the container whose account takes or gives, whose prices,
-- stock limits or budget change; the ship or container the trade menu keeps its virtual cargo for while open, a per-container
-- state at +0x710 the menu sets on open and clears on close: replayed, every client keeps the same): it must belong to the
-- slot's faction.
T.SUBJECT={AddTradeToShipQueue=2,TransferPlayerMoneyTo=2,TransferMoneyToPlayer=2,SetContainerWarePriceOverride=1,ClearContainerWarePriceOverride=1,
 SetContainerStockLimitOverride=1,ClearContainerStockLimitOverride=1,SetMinBudget=1,SetMaxBudget=1,SignalObject=3,SetVirtualCargoMode=1}
-- SignalObject is the events family's; trade takes the docked trade's signal only: md/orders.xml PlayerTradeOrderAdded creates
-- the trade computer on event.param2 (the ship) and reads nothing of the player, so it means the same for every slot.
T.SIGNALS={docked_player_trade_added=true}
T.BUY,T.SELL,T.MISSION,T.EXCHANGE=1,2,4,8
T.STATUS_TICKS=120
-- The account calls of the stock menus (the station overview's account node, the map's Account Management, the player
-- information's Account Management: SetMaxBudget, SetMinBudget, then TransferPlayerMoneyTo or TransferMoneyToPlayer). A
-- money transfer of this client's own player that was refused (at the click: not sent; at the apply: skipped on every
-- client) says so on this client's screen (a report of 11 Dec 2026: player 2 could not transfer money to a station;
-- the logs held no refusal, and a refusal would have been a log row only). At most every T.MONEY_NOTICE_TICKS ticks.
T.MONEY={TransferPlayerMoneyTo=true,TransferMoneyToPlayer=true,SetMinBudget=true,SetMaxBudget=true}
T.MONEY_NOTICE_TICKS=90
function T.money_refusal(why)
 why=tostring(why)
 if why:find('insufficient_funds source=station',1,true) then
  return 'Multiplayer: not enough money left in that account. Nothing was withdrawn. Check the balance and try again.'
 end
 if why:find('insufficient_funds source=company',1,true) then
  return 'Multiplayer: not enough money left in your company\'s wallet. Nothing was deposited. Check the balance and try again.'
 end
 if why:find('balance_unavailable',1,true) then
  return 'Multiplayer: the balance could not be checked. Nothing was transferred.'
 end
 if why:find('no_ship',1,true) or why:find('no_faction',1,true) then
  return 'Multiplayer: the money transfer did not happen - your player has no ship in the session to pay from right now.'
 end
 if why:find('not_owner',1,true) or why:find('slot_ship',1,true) then
  return 'Multiplayer: the money transfer did not happen - that account is not your faction\'s.'
 end
 if why:find('gone',1,true) then return 'Multiplayer: the money transfer did not happen - that station is gone.' end
 return 'Multiplayer: the money transfer could not be sent ('..why..') - nothing happened.'
end
-- The map can withdraw with a negative TransferPlayerMoneyTo. Stock silently clamps an overdraft
-- to the remaining funds. Read the actual payer again in apply order, after the previous slot paid.
function T.check_balance(gate,env,slot,name,args)
 local amount=tonumber(args[1])
 if not amount then return 'balance_unavailable' end
 if name=='TransferMoneyToPlayer' then amount=-amount end
 if amount==0 then return end
 local source,available
 if amount<0 then
  source='station'
  local id=env.ConvertStringToLuaID(T.id_text(env,args[2]))
  available=tonumber((env.GetComponentData(id,'money')))
 else
  source='company'
  local cents=tonumber((gate.ui_trade_money(slot)))
  available=cents and cents/100
 end
 if not available then return 'balance_unavailable' end
 if available<math.abs(amount) then
  return 'insufficient_funds source='..source..' requested='..math.abs(amount)..' available='..available
 end
end
T.SCRIPT_OPS={trade_to_ship=true,trade_from_ship=true,trade_loop=true,trade_buy=true,trade_sell=true,trade_price=true,trade_budget=true,trade_look=true,
 trade_exchange=true,exchange_look=true,exchange_vcargo=true}
local function trade_hex(b) return string.format('%02x',b) end
-- A component or offer ID as decimal text, from a number, a 64-bit cdata, a Lua ID or decimal text; nil when it is none.
function T.id_text(env,v)
 local kind=type(v)
 if kind=='number' then return string.format('%.0f',v) end
 if kind=='cdata' then return (tostring(v):gsub('ULL$','')) end
 if kind=='string' then return v:match('^%d+$') end   -- the gate's decimal runtime IDs
 if v==nil or kind=='table' or kind=='boolean' then return nil end
 local ok,c=pcall(env.ConvertIDTo64Bit,v)
 if not ok or c==nil then return nil end
 return (tostring(c):gsub('ULL$',''))
end
local function trade_items(list)
 local out={}
 if type(list)~='table' then return out end
 for i=1,#list do out[i]=list[i] end
 return out
end
-- The offers of a list that match ware, kind and mission flag, in the engine's list order.
local function trade_matches(list,ware,kind,mission)
 local out={}
 for _,td in ipairs(trade_items(list)) do
  local k=td.isbuyoffer and T.BUY or td.isselloffer and T.SELL or 0
  if td.ware==ware and k==kind and (td.ismissionoffer and true or false)==mission then out[#out+1]=td end
 end
 return out
end
-- A trade offer is no component (report 7c): its portable reference is the station (a component reference), the ware, buy
-- or sell, the mission flag, the list it is in (the station's own, or the ware exchange between the trading ship and the
-- station), its place among the matching offers of that list and how many there are: {s=station, w=ware, c=code}. Nil and
-- why when the offer is not in either list.
function T.offer_ref(env,offer,ship)
 local ok,td=pcall(env.GetTradeData,offer)
 if not ok or type(td)~='table' or td.station==nil then return nil,'offer' end
 local want=T.id_text(env,offer)
 if not want then return nil,'offer' end
 local ship_text=T.id_text(env,ship)
 for source=0,1 do
  local list
  if source==0 then list=env.GetTradeList(td.station,nil,false)
  elseif ship_text and env.GetWareExchangeTradeList then list=env.GetWareExchangeTradeList(env.ConvertStringToLuaID(ship_text),td.station) end
  for _,entry in ipairs(trade_items(list)) do
   if T.id_text(env,entry.id)==want then
    local kind=entry.isbuyoffer and T.BUY or entry.isselloffer and T.SELL
    if not kind or type(entry.ware)~='string' then return nil,'offer' end
    local mission=entry.ismissionoffer and true or false
    local same,at=trade_matches(list,entry.ware,kind,mission),nil
    for i,m in ipairs(same) do if T.id_text(env,m.id)==want then at=i end end
    if not at or #same>255 then return nil,'offer' end
    return {s=td.station,w=entry.ware,c=kind+(mission and T.MISSION or 0)+source*T.EXCHANGE+16*at+4096*#same}
   end
  end
 end
 return nil,'offer_unlisted'
end
-- At the apply, every client: the offer the reference names now (its ID as the list gives it), or nil and why. A list that
-- no longer holds the same number of matching offers refuses (offer_changed), the same on every client if the economy agrees.
function T.resolve_offer(env,ref,ship)
 if type(ref)~='table' or ref.s==nil or type(ref.w)~='string' or type(ref.c)~='number' then return nil,'offer' end
 local c=ref.c
 local kind,mission,source,at,count=c%4,math.floor(c/4)%2==1,math.floor(c/8)%2,math.floor(c/16)%256,math.floor(c/4096)
 local list
 if source==0 then list=env.GetTradeList(ref.s,nil,false)
 elseif T.id_text(env,ship) and env.GetWareExchangeTradeList then list=env.GetWareExchangeTradeList(env.ConvertStringToLuaID(T.id_text(env,ship)),ref.s) end
 local same=trade_matches(list,ref.w,kind,mission)
 if #same~=count or not same[at] then
  -- what was counted, for the log row: the click's number, this one, which list and how many offers it holds at all
  return nil,'offer_changed',string.format('was=%d now=%d kind=%s mission=%d list=%s of=%d',count,#same,kind==T.BUY and 'buy' or 'sell',
   mission and 1 or 0,source==0 and 'station' or 'exchange',#trade_items(list))
 end
 return same[at].id
end
-- The family's part of a session. p: the session's parameters (gate, C, env, log, mask, slot_ships, own_slot, slots, fleet_tick,
-- trade_fund); refuse(what, why). Returns run(slot, op, hex) and frame(tick) for the core, the counts and authority().
function T.attach(S,p,refuse)
 local gate,C,env,log=p.gate,p.C,p.env,p.log
 local K=X4LAN_UI_REPLAY_CORE
 local R={captured=0,applied=0,skipped=0,refused=0,view=0,exchange_shown=0}
 local stock=S.stock
 for _,name in ipairs(T.GLOBALS) do if stock[name]==nil then stock[name]=env[name] end end
 for _,name in ipairs({'GetPlayerMoney','GetTradeShipList'}) do if stock[name]==nil then stock[name]=env[name] end end
 for _,line in ipairs({'UniverseID GetPlayerID(void);','void AddPlayerMoney(int64_t);','bool HasShipTradeLoopCargoReservationOverride(UniverseID);',
   'void SetShipTradeLoopCargoReservationOverride(UniverseID,bool);','void RemoveShipTradeLoopCargoReservationOverride(UniverseID);'}) do pcall(ffi.cdef,line) end
 local slot_ship,faction_of,slot_faction=S.companies.slot_ship,S.companies.faction_of,S.companies.slot_faction
 R.slot_ship,R.faction_of,R.slot_faction=slot_ship,faction_of,slot_faction
 -- nil when slot `slot` may change `subject` with `name`; else why (the same on every client: the world is the same).
 function R.authority(slot,subject,name,args)
  local id=T.id_text(env,subject)
  if not id then return 'subject' end
  local other=p.slot_ships()[id]
  if other and other~=slot then return 'slot_ship' end
  local mine=slot_ship(slot)
  -- a player without a ship (given away or lost, not in another one yet) still has their company and its money
  if not mine and not S.companies.settled_faction(slot) then return 'no_ship' end
  local faction=slot_faction(slot)
  if not faction or faction_of(id)~=faction then return 'not_owner' end
  -- A ship a player holds a post on (flies it) trades through the trade computer only (docked, immediate): it takes no
  -- trade order. The slot's own ship it holds no post on (on foot, docked out of the seat, in its spacesuit) is a fleet
  -- ship as X4 has it then and takes one, as the orders family's ships do (is_slot_ship, uirep_slot_ship_for). Until
  -- 19 Dec every trade order for the slot's own ship was refused here, the player on foot too (the owner's 0.27.2 game:
  -- player 2's map trade order for its own ship skipped 'slot_ship' on every client, no line shown).
  if name=='AddTradeToShipQueue' and args[4]~=true and R.ship_held(id,slot,mine) then return 'slot_ship' end
 end
 -- The subject ship takes no trade order of slot `slot`: the gate's post rule (presentation/ui/replay/ui_replay/queue.h
 -- uirep_slot_ship_for, the same on every client: posts are world state); without it, the slot's own ship (the rule before).
 function R.ship_held(id,slot,mine)
  if gate.ui_replay_ship_refused then return gate.ui_replay_ship_refused(id,slot)~=0 end
  return id==mine
 end
 -- Capture: this client's UI (a local phase, not the probe's frame, not an apply); nothing runs here, the menus do not use
 -- the answers. The SignalObject wrapper sits on the events family's (or the stock function) and takes the trade signal only.
 local events=math.floor(p.mask/K.FAMILY.events)%2==1
 local signal_prev=events and env.SignalObject or stock.SignalObject
 -- A refused money call of this client's own player: its info line (T.money_refusal), throttled.
 local money_told
 function R.tell_money(name,why,tick)
  if not T.MONEY[name] or not p.notify then return end
  tick=tonumber(tick or S.tick) or 0
  if money_told and tick-money_told<T.MONEY_NOTICE_TICKS then return end
  money_told=tick
  R.money_told=(R.money_told or 0)+1
  pcall(p.notify,T.money_refusal(why));S.say(T.money_refusal(why))
 end
 local function capture(id,name,args,n)
  local hex,why=K.encode_call(args,n,S.ctx)
  if not hex then R.refused=R.refused+1;R.tell_money(name,why);return refuse(name,why) end
  if gate.ui_replay_push(T.OP_LUA,trade_hex(id)..hex)==1 then S.captured=S.captured+1;R.captured=R.captured+1
  else R.refused=R.refused+1;R.tell_money(name,'native');log('UI_REPLAY_REFUSED what='..name..' why=native') end   -- UI_REPLAY_REFUSED_NATIVE says why
 end
 for id,name in ipairs(T.GLOBALS) do
  if stock[name] then
   local prev=name=='SignalObject' and signal_prev or stock[name]
   env[name]=function(...)
    -- the exchange menu's own read again (T.exchange_refresh): the modes it sets are on everywhere already
    if name=='SetVirtualCargoMode' and R.vcargo_quiet then return end
    if S.replaying or gate.ui_replay_local()~=1 then return prev(...) end
    local args,n={...},select('#',...)
    if name=='SetVirtualCargoMode' then   -- the mode an exchange menu waits for (T.exchange_wait), once it is sent
     S.plan_ledger=nil   -- a planning copy made or freed (everywhere at the apply): the sliders' changes start again
     local sent=R.captured
     capture(id,name,args,n)
     if args[2] and R.captured>sent then T.exchange_wait(R,S,p) end
     return
    end
    if name=='SignalObject' then
     if not T.SIGNALS[args[2]] then return prev(...) end
     args[1]=nil   -- the player entity: the apply names X4's own
    elseif name=='AddTradeToShipQueue' then
     T.plan_undo(S,log)   -- the menu's Confirm: its planning copy as the open made it, as on every other client
     local ref,why=T.offer_ref(env,args[1],args[2])
     if not ref then R.refused=R.refused+1;return refuse(name,why) end
     args[1]=ref
    end
    capture(id,name,args,n)
   end
  end
 end
 -- The trade view (factions mode, this client's UI only, presentation): the stock menus show and list the `player` faction's.
 -- When this client's slot belongs to another faction, its money (GetPlayerMoney) is its own faction's and its own ship is in
 -- the trade menu's ship list (GetTradeShipList), so the person can trade with it through the stock menu. Reads only.
 local own=p.own_slot
 local view_logged
 local function view()
  if gate.faction_present_open and gate.faction_present_open()==1 then return nil end
  if not own or gate.ui_replay_local()~=1 then return nil end
  local ship=slot_ship(own)
  local faction=slot_faction(own)
  if not faction or faction=='player' then return nil end
  if not view_logged then view_logged=true;log('UI_TRADE_VIEW slot='..own..' faction='..tostring(faction)) end
  return ship or '',faction   -- '': no ship now, their company's money all the same
 end
 if stock.GetPlayerMoney then
  env.GetPlayerMoney=function(...)
   if view() then local cents=gate.ui_trade_money(own);if cents then R.view=R.view+1;return cents/100 end end
   return stock.GetPlayerMoney(...)
  end
 end
 if stock.GetTradeShipList then
  env.GetTradeShipList=function(...)
   local list=stock.GetTradeShipList(...)
   local ship,faction=view()
   if ship and ship~='' and faction and faction_of(ship)==faction and type(list)=='table' then
    for _,entry in ipairs(trade_items(list)) do if T.id_text(env,entry.shipid)==ship then return list end end
    list[#list+1]={shipid=env.ConvertStringToLuaID(ship)};R.view=R.view+1
   end
   return list
  end
 end
 -- One due event (the probe's frame, every client): ok, what happened.
 function R.run(slot,op,hex,tick)
  if op==T.OP_FFI then
   local subject,gone=gate.ui_trade_subject(hex)
   if not subject then R.skipped=R.skipped+1;return false,gone end   -- a mismatch or a decode error stops natively
   local no=R.authority(slot,subject,'ffi',{})
   if no then R.skipped=R.skipped+1;return false,'ffi '..no end
   local ok,what=gate.ui_trade_run(slot,hex)
   if ok==1 then R.applied=R.applied+1 else R.skipped=R.skipped+1 end
   return ok==1,what
  end
  local name=T.GLOBALS[tonumber(hex:sub(1,2),16) or 0]
  if not name or not stock[name] then gate.ui_replay_fail('ui_trade_op');return false,'op' end
  local args,n=K.decode_call(hex:sub(3),S.ctx)
  if not args then
   if n=='mismatch' then gate.ui_replay_fail('ui_ref_mismatch') elseif n~='gone' then gate.ui_replay_fail('ui_lua_decode') end
   R.skipped=R.skipped+1;return false,name..' '..tostring(n)
  end
  local no=R.authority(slot,args[T.SUBJECT[name]],name,args)
  if no then R.skipped=R.skipped+1;return false,name..' '..no end
  -- Own companies too: friends can share one of them. Not once the players have parted with Dynamic Sector Loading on (p.apart):
  -- the PCs hear of a sum some steps apart then, and one would refuse what another pays.
  if (name=='TransferPlayerMoneyTo' or name=='TransferMoneyToPlayer') and not (p.apart and p.apart()) then
   local ok,why=pcall(T.check_balance,gate,env,slot,name,args)
   if not ok or why then R.skipped=R.skipped+1;return false,name..' '..(ok and why or 'balance_unavailable') end
  end
  local plain,plain_why,station_list,counted
  if name=='AddTradeToShipQueue' then
   station_list=type(args[1])=='table' and type(args[1].c)=='number' and math.floor(args[1].c/T.EXCHANGE)%2==0
   plain,plain_why,counted=T.resolve_offer(env,args[1],args[2])
   if not plain and not station_list then R.skipped=R.skipped+1;return false,name..' '..plain_why..(counted and ' '..counted or '') end
  elseif name=='SignalObject' then
   if not T.SIGNALS[args[2]] then gate.ui_replay_fail('ui_trade_op');return false,'signal' end
   args[1]=env.ConvertStringTo64Bit(T.id_text(env,C.GetPlayerID()))
  end
  -- The slot's faction pays and owns for the length of the call (no scope for the signal: MD runs later, as slot 1's does).
  local scope=0
  if name~='SignalObject' then
   scope=gate.ui_trade_scope(slot)
   if scope<0 then R.skipped=R.skipped+1;return false,name..' no_faction' end
  end
  -- A station's offer is looked up inside the slot's company, as the click named it: X4's list of a station
  -- [F 9.00: GetTradeList 0x2afd50, no ship named: the filter by g_PlayerFaction] leaves out what is reserved for another
  -- faction than the player's. A mission's offer to a player with an own company was therefore there at the click and gone
  -- here, asked as player 1's company: refused offer_changed on every client (0.29.6.2: player 2 could not deliver a
  -- mission's wares). An offer that really changed is refused as before. own_offers: how often only the company's view had it.
  local own=''
  if name=='AddTradeToShipQueue' then
   local offer,why=plain,plain_why
   if scope==1 and station_list then
    local okr,found,no,count=pcall(T.resolve_offer,env,args[1],args[2])
    if okr then offer,why,counted=found,no,count else offer,why,counted=nil,'offer',nil end
    if offer and not (plain and T.id_text(env,plain)==T.id_text(env,offer)) then R.own_offers=(R.own_offers or 0)+1;own=' own_offer' end
   end
   if not offer then
    if scope==1 and gate.ui_trade_scope_end()~=1 then return false,'scope' end
    R.skipped=R.skipped+1;return false,name..' '..why..(counted and ' '..counted or '')
   end
   args[1]=offer
  end
  local ok,result=pcall(stock[name],unpack(args,1,n))
  if scope==1 and gate.ui_trade_scope_end()~=1 then return false,'scope' end
  if ok and T.DUE_CALLS[name] then T.due_refresh(env,log,slot,tick) end   -- the credit display (T.due_refresh)
  if ok then R.applied=R.applied+1 else R.skipped=R.skipped+1 end
  return ok,ok and name..(scope==1 and ' scope' or '')..own or tostring(result)
 end
 -- A money call of this client's own player skipped at its apply (on every client alike): said on this client's screen.
 local run_call=R.run
 function R.run(slot,op,hex,tick)
  local ok,what=run_call(slot,op,hex,tick)
  if not ok and op==T.OP_LUA and slot==(p.own_slot or 1) then
   local name=T.GLOBALS[tonumber(hex:sub(1,2),16) or 0]
   if name then R.tell_money(name,what,tick) end
  end
  return ok,what
 end
 -- Test fixture (native_gate_ui_trade_fund, credits): every slot faction that is not `player` gets this much once, at the
 -- fleet tick, on every client (the stock AddPlayerMoney in that slot's faction scope), so factions mode has money to spend.
 local funded=false
 -- Every slot faction that is not `player` (the plan's pool factions, factions mode) gets its own account once, before any of
 -- its money moves: X4 gives only the player faction one, the others resolve to its dummy account (money made from nothing,
 -- money vanishing; live t2d). The same tick on every client (the fleet tick), outside any scope.
 local accounted=false
 local function accounts(tick)
  if accounted or tick<(p.fleet_tick or 0) or not gate.ui_trade_account then return end
  accounted=true
  for slot=1,p.slots or 0 do
   local faction=slot_faction(slot)
   if faction and faction~='player' then
    local r,why=gate.ui_trade_account(slot)
    log(string.format('UI_TRADE_ACCOUNT tick=%d slot=%d faction=%s made=%s',tick,slot,tostring(faction),tostring(r or why)))
   end
  end
 end
 local function fund(tick)
  if funded or not p.trade_fund or tick<(p.fleet_tick or 0) then return end
  funded=true
  for slot=1,p.slots or 0 do
   local faction=slot_faction(slot)
   if faction and faction~='player' then
    gate.ui_replay_bypass(1)
    local scope=gate.ui_trade_scope(slot)
    if scope==1 then pcall(C.AddPlayerMoney,p.trade_fund*100);gate.ui_trade_scope_end() end
    gate.ui_replay_bypass(0)
    log(string.format('UI_TRADE_FUND tick=%d slot=%d faction=%s credits=%d scope=%d',tick,slot,tostring(faction),p.trade_fund,scope))
   end
  end
 end
 -- The receipt's part: each slot faction's balance (native) and each slot ship's trade loop override. No container money:
 -- a container without its own account answers through X4's dummy account, whose balance getter draws from the thread's
 -- RNG (0x96e0a0), and the receipt must not draw.
 local last
 function R.frame(tick)
  accounts(tick)
  fund(tick)
  local rows={tostring(gate.ui_trade_frame() or 'UITRADE_1:-')}
  for slot=1,p.slots or 0 do
   local ship=slot_ship(slot)
   local reserve='x'
   if ship then
    local ok,r=pcall(C.HasShipTradeLoopCargoReservationOverride,env.ConvertStringTo64Bit(ship))
    if ok then reserve=r and '1' or '0' end
   end
   rows[#rows+1]=reserve
  end
  local text=table.concat(rows,';')
  if text~=last then last=text;log('UI_TRADE_MONEY tick='..tick..' '..text) end
  if tick%T.STATUS_TICKS==0 then
   log('UI_TRADE_STATUS tick='..tick..' '..tostring(gate.ui_trade_status())..' lua='..R.captured..'/'..R.applied..'/'..R.skipped..'/'..R.refused..' view='..R.view..' own_offers='..(R.own_offers or 0))
  end
  return '|'..text
 end
 return R
end
-- The trade menu in its ware exchange mode (the interact menu's "Exchange wares", the dock menu's, the map's), the game of 7
-- Dec 2026: "trading with a build storage's wares" (player 2 opened the exchange with its build storage three times and
-- confirmed nothing). The exchange's wares are X4's player's list GetWareExchangeTradeList(ship, partner) [F 9.00: Lua
-- 0x2b0750 -> 0x72e920], made of both containers' virtual cargo (container+0x710, read by 0x400210), which exists only
-- while SetVirtualCargoMode is on for them. The menu sets the mode on both and reads the list at once
-- (menu_map.lua initTradeContextData). In a session the mode is this family's call: it is on for every client at the
-- apply, a few ticks after the menu read the list. So the menu read an empty list and showed nothing to exchange, for
-- every player and every partner (the scripted exchange test waited for the apply before it read the list). Now the
-- menu's modes are a wait of the replay core's shared menu waits (X4LAN_UI_MENUS U.wait, opened at their capture: one
-- per open, as many modes as it sent): once they have run here, the open exchange menu reads its data again and draws
-- again, as its own ship dropdown does (dropdownShip: initTradeContextData, createContextFrame) and as its open sizes it:
-- once per open, before an amount is set. Display only: the modes it asks for again are on already (not sent again),
-- what reaches the game is the menu's Confirm as before. Row UI_TRADE_EXCHANGE_SHOWN (the wares it now lists).
-- The plain trade mode too (the game of 9 Dec 2026: no trade could be set for a mining ship; the menu showed it empty after
-- its trades although it had none queued): the menu's own ship cargo is GetCargoAfterTradeOrders(ship) [F 9.00:
-- Lua 0x2b1350; without its second argument it only reads the virtual cargo, 0x400210 on container+0x710], read at once
-- after the same SetVirtualCargoMode. Read before the mode had run, it is empty: every ware's amount after trades 0, and a
-- station's buy offer (the ship sells) is active only for a ware in that cargo, so no sale could be set (buying does not ask
-- the cargo: freighters seemed fine, a miner only sells). Every player, every ship's owner. Now the trade mode reads again
-- the same way; once per mode wait (an open, or the ship dropdown's change of ship, which sets the new ship's mode). Row
-- fields mode= (exchange|trade) and cargo= (the wares of the ship's cargo after trades, before/after the read).
T.EXCHANGE_KEEP=10
function T.exchange_wait(R,S,p)
 local U=S.menus
 if not (U and U.wait) then return end
 local w=R.exchange_wait
 if w and w.x.state=='sent' and w.tick==U.tick then w.need=w.need+1;return end   -- the same open's other container
 w={need=1,seen=0,tick=U.tick}
 w.x=U.wait{name='exchange',keep=T.EXCHANGE_KEEP,
  landed=function(what) if tostring(what):find('^SetVirtualCargoMode') then w.seen=w.seen+1 end;return w.seen>=w.need end,
  redraw=function() T.exchange_redraw(R,S,p,w) end}
 R.exchange_wait=w
end
function T.ware_count(t)
 if type(t)~='table' then return -1 end
 local n=0
 for _ in pairs(t) do n=n+1 end
 return n
end
function T.exchange_redraw(R,S,p,w)
 local env=p.env
 local menu
 for _,m in ipairs(type(env.Menus)=='table' and env.Menus or {}) do
  if type(m)=='table' and m.name=='MapMenu' and m.shown and m.contextMenuMode=='trade' then menu=m end
 end
 local c=menu and type(menu.contextMenuData)=='table' and menu.contextMenuData or nil
 local read=w or true   -- once per wait: an open, or a change of ship in the menu's dropdown (a wait of its own)
 if not c or c.x4lan_exchange_read==read then return end
 for _,amount in pairs(type(c.orders)=='table' and c.orders or {}) do if amount~=0 then return end end
 c.x4lan_exchange_read=read
 local before=type(c.waredatalist)=='table' and #c.waredatalist or -1
 local cargo_before=T.ware_count(c.currentcargo)
 local function refresh()
  local numwarerows,numinforows=menu.initTradeContextData()
  menu.updateTradeContextDimensions(numwarerows,numinforows)
  local H=env.Helper
  local height=menu.tradeContext.shipheight+menu.tradeContext.buttonheight+H.borderSize
  c.tradeModeHeight=height
  local y=c.yoffset
  if y and y+height>H.viewHeight-H.frameBorder then y=math.max(H.frameBorder,H.viewHeight-height-H.frameBorder) end
  menu.createContextFrame(menu.tradeContext.width,height,nil,y)
 end
 R.vcargo_quiet=true
 local ok,why=pcall(refresh)
 R.vcargo_quiet=false
 R.exchange_shown=R.exchange_shown+1
 p.log(string.format('UI_TRADE_EXCHANGE_SHOWN tick=%s wares=%s/%s ok=%s mode=%s cargo=%d/%d%s',tostring(S.menus and S.menus.tick),
  tostring(before),tostring(type(c.waredatalist)=='table' and #c.waredatalist or -1),tostring(ok),c.wareexchange and 'exchange' or 'trade',
  cargo_before,T.ware_count(c.currentcargo),ok and '' or ' why='..tostring(why):sub(1,120)))
end
-- The trade menu's Confirm in its ware exchange mode (the game of 9 Dec 2026: player 2 could not trade, nor transfer
-- wares with a build storage; every player, every partner: a ship, a station, a build storage). The menu's sliders plan
-- on both containers' virtual cargo (AddCargo / RemoveCargo / AddAmmo / RemoveAmmo virtual: the inventory core runs them
-- here at once, this client only), and the exchange's offers are X4's list GetWareExchangeTradeList(ship, partner)
-- [F 9.00: 0x72e920, one list per universe], made again from that virtual cargo on every call: an offer whose amount the
-- sliders took to 0 (a ware moved out whole, a partner filled up) is not made again, and X4 deletes it. The capture looks
-- the Confirm's offer up in that list (T.offer_ref), so the offer the menu holds was gone: refused offer_unlisted, and
-- nothing was queued (a log row only). Where it was found (a part moved), the apply still listed it on this client from
-- the sliders' cargo and on the others from the plain one. Now the first trade of a Confirm takes this client's slider
-- changes back first (the inventory core's ledger R.plan_ledger, backwards, X4's own virtual calls): the list is the one
-- the menu showed, and the one every other client makes at the apply. The menu closes in the same click (its
-- SetVirtualCargoMode false frees the copy everywhere). Row UI_TRADE_PLAN_UNDONE (calls run/kept).
function T.plan_undo(S,log)
 local ledger=S.plan_ledger
 S.plan_ledger=nil
 if type(ledger)~='table' or #ledger==0 then return 0 end
 local done=0
 for i=#ledger,1,-1 do
  local ok,ran=pcall(ledger[i])
  if ok and ran then done=done+1 end
 end
 log(string.format('UI_TRADE_PLAN_UNDONE tick=%s calls=%d/%d',tostring(S.menus and S.menus.tick or S.tick),done,#ledger))
 return done
end
-- The credit display's planned trades (the game of 10 Dec 2026: some planned trades did not show up in the
-- credit display, or only a little late). The top bar's "(N Cr due from trades)" is X4's
-- GetCreditsDueFromPlayerTrades [F 9.00: 0x18b830; plus GetCreditsDueFromPlayerBuilds], which X4's helper reads at most
-- once every 5 seconds of real time (Helper.playerInfoConfigTimer; between the reads it shows Helper.rawplayermoneydue)
-- and nothing reads again when a trade is ordered. X4's sum: per ship of the player faction (on client k: its own
-- faction, the faction presentation), its queued sales less its queued purchases, counted only when above 0; no deal
-- between two of the player's own objects (its money is virtual, 0x40d370). So a purchase alone never shows, nor a trade
-- with the player's own station, nor one done before the next read. In a session the order is on the ship at its apply,
-- a few steps after the click (that game's six: 4 steps, 0.2 s), so a read in between waited 5 more seconds. Now every
-- client reads again at the next frame after any slot's trade order applied: the display is X4's own number from the
-- first frame the order exists. Nothing at the capture (no amount of our own beside X4's), nothing of the world written:
-- only the helper's cache timer, a presentation value. Row UI_TRADE_DUE_REFRESH (timer=held: the cache was held and
-- is read again; none: it would be read anyway). A trade order that completes or is removed changes the sum the next read
-- too: the trade family sees no such event (X4's own AI ends the order; the order queue's removal is the order family's).
T.DUE_CALLS={AddTradeToShipQueue=true}
function T.due_refresh(env,log,slot,tick)
 local H=env.Helper
 local held=type(H)=='table' and H.playerInfoConfigTimer~=nil
 if held then H.playerInfoConfigTimer=nil end
 log(string.format('UI_TRADE_DUE_REFRESH tick=%s slot=%s timer=%s',tostring(tick),tostring(slot),held and 'held' or 'none'))
 return held
end
-- Read only, {tick,'trade_due'} (K.SCOPED: this client's presentation, its own faction's ships): what the top bar shows
-- after one frame of it (the helper's own text call, with its 5-second cache) against X4's sum now. due=shown (the
-- same, above 0), zero (both 0), stale (the display differs from the sum), none (no helper).
T.SCRIPT_OPS.trade_due=true
K.SCOPED.trade_due=true
function T.due_look(tools)
 local env,C=tools.env,tools.C
 for _,line in ipairs({'int64_t GetCreditsDueFromPlayerTrades(void);','int64_t GetCreditsDueFromPlayerBuilds(void);'}) do pcall(ffi.cdef,line) end
 local trade=tonumber(C.GetCreditsDueFromPlayerTrades()) or 0
 local build=tonumber(C.GetCreditsDueFromPlayerBuilds()) or 0
 local H=env.Helper
 local drawn='-'
 if type(H)=='table' and type(H.playerInfoConfigInfoText)=='function' then drawn=pcall(H.playerInfoConfigInfoText,nil,nil,false) and 'ok' or 'error' end
 local shown=type(H)=='table' and tonumber(H.rawplayermoneydue) or nil
 local real=trade+build
 local state=shown==nil and 'none' or shown~=real and 'stale' or real>0 and 'shown' or 'zero'
 return string.format('due=%s real=%.0f trade=%.0f build=%.0f display=%s drawn=%s',state,real,trade,build,shown and string.format('%.0f',shown) or '-',drawn)
end
-- Read only, for tests: does the name a click gives an offer still find it when the click is carried out?
--   {tick,'offers_name'[,SHIP]} in this client's own view, as a click: every known station's offers, counted as T.offer_ref
--     counts them; with SHIP (a slot or a saved ID) also the ware exchange list between it and each station, and hidden=: the
--     offers X4's trade page has for that ship (it names the ship in its GetTradeList) which the list without a ship leaves out
--   {tick,'offers_ask'[,SHIP]} the same stations again outside that view, as T.resolve_offer asks at the apply: what parts from
--     the click's count (ware/kind/mission/list:was>now), and the same against the ask before it (what the economy changed)
T.SCRIPT_OPS.offers_name,T.SCRIPT_OPS.offers_ask=true,true
K.SCOPED.offers_name=true
local function offer_counts(env,stations,ship)
 local out,sum={},{offers=0,mission=0,exchange=0,hidden=0,kinds={}}
 for i,station in ipairs(stations) do
  if ship then
   local listed={}
   for _,td in ipairs(trade_items(env.GetTradeList(station,nil,false))) do listed[T.id_text(env,td.id) or '-']=true end
   for _,td in ipairs(trade_items(env.GetTradeList(station,ship,false))) do
    if not listed[T.id_text(env,td.id) or '-'] then
     sum.hidden=sum.hidden+1
     if #sum.kinds<6 then sum.kinds[#sum.kinds+1]=i..'/'..tostring(td.ware)..'/'..(td.isbuyoffer and 'buy' or 'sell')..'/'..(td.ismissionoffer and 1 or 0) end
    end
   end
  end
  for source=0,ship and 1 or 0 do
   local list=trade_items(source==0 and env.GetTradeList(station,nil,false) or source==1 and env.GetWareExchangeTradeList(ship,station) or nil)
   if source==0 then sum.offers=sum.offers+#list else sum.exchange=sum.exchange+#list end
   for _,td in ipairs(list) do
    if td.ismissionoffer then sum.mission=sum.mission+1 end
    local key=table.concat({i,tostring(td.ware),td.isbuyoffer and 'buy' or td.isselloffer and 'sell' or 'none',td.ismissionoffer and 1 or 0,source},'/')
    local row=out[key] or {}
    row[#row+1]=T.id_text(env,td.id) or '-';out[key]=row
   end
  end
 end
 return out,sum
end
local function offer_parts(was,now)
 local keys,parted,moved,shown={},0,0,{}
 for key in pairs(was) do keys[#keys+1]=key end
 for key in pairs(now) do if not was[key] then keys[#keys+1]=key end end
 table.sort(keys)
 for _,key in ipairs(keys) do
  local a,b=was[key] or {},now[key] or {}
  if #a~=#b then
   parted=parted+1
   if #shown<6 then shown[#shown+1]=key..':'..#a..'>'..#b end
  elseif table.concat(a,',')~=table.concat(b,',') then moved=moved+1 end
 end
 return string.format('%d/%d',parted,moved),table.concat(shown,',')
end
function T.offers_look(tools,ask,ship)
 local env=tools.env
 if not ask then
  local stations={}
  for _,cluster in ipairs(env.GetClusters(true) or {}) do
   for _,sector in ipairs(env.GetSectors(cluster) or {}) do
    for _,station in ipairs(env.GetContainedStations(sector,true) or {}) do stations[#stations+1]=station end
   end
  end
  T.offers_named={stations=stations}
  T.offers_named.click,T.offers_named.sum=offer_counts(env,stations,ship)
  local sum=T.offers_named.sum
  return string.format('stations=%d offers=%d mission=%d exchange=%d hidden=%d [%s]',#stations,sum.offers,sum.mission,sum.exchange,sum.hidden,
   table.concat(sum.kinds,','))
 end
 local named=T.offers_named
 if not named then return 'not_named' end
 local now,sum=offer_counts(env,named.stations,ship)
 local click,first=offer_parts(named.click,now)
 local world,changed='-','-'
 if named.world then world,changed=offer_parts(named.world,now) end
 named.world=now
 return string.format('stations=%d offers=%d mission=%d exchange=%d hidden=%d click_parted/moved=%s [%s] world_parted/moved=%s [%s]',#named.stations,
  sum.offers,sum.mission,sum.exchange,sum.hidden,click,first,world,changed)
end
-- Scripted use for runs without people (native_gate_ui_replay_script): the stock entries as the menus call them, captured as
-- a person's click is. A ship argument is a slot number or a saved ID; without one, this client's own slot ship.
function T.script_call(e,tools)
 local op=e[2]
 if op=='trade_due' then return function() return T.due_look(tools) end end
 local function ship64(v) v=v==nil and tools.own_slot or v;if type(v)=='number' then return tools.slot_id(v) end;return tools.saved_id(v) end
 local function shiplua(v) v=v==nil and tools.own_slot or v;if type(v)=='number' then return tools.slot_lua(v) end;return tools.saved_lua(v) end
 if op=='offers_name' or op=='offers_ask' then return function() return T.offers_look(tools,op=='offers_ask',e[3]~=nil and shiplua(e[3]) or nil) end end
 if op=='trade_to_ship' then return function() tools.env.TransferPlayerMoneyTo(e[3],ship64(e[4]));return 'lua' end end
 if op=='trade_from_ship' then return function() tools.env.TransferMoneyToPlayer(e[3],ship64(e[4]));return 'lua' end end
 if op=='trade_loop' then return function()
   if e[3]=='clear' then tools.C.RemoveShipTradeLoopCargoReservationOverride(ship64(e[4]))
   else tools.C.SetShipTradeLoopCargoReservationOverride(ship64(e[4]),e[3]==1) end
   return 'ffi' end end
 -- {tick,'trade_buy'|'trade_sell',station,ware,amount[,ship[,immediate]]}: the station's sell offer (we buy) or buy offer (we
 -- sell); immediate as the docked trade computer, then the menu's signal follows.
 if op=='trade_buy' or op=='trade_sell' then return function()
   local want=op=='trade_buy' and 'isselloffer' or 'isbuyoffer'
   local offer
   for _,td in ipairs(trade_items(tools.env.GetTradeList(tools.saved_lua(e[3])))) do
    if td.ware==e[4] and td[want] and not td.ismissionoffer then offer=td.id;break end
   end
   if offer==nil then return 'no_offer' end
   local immediate=e[7]==true or e[7]==1
   tools.env.AddTradeToShipQueue(offer,ship64(e[6]),e[5],immediate)
   if immediate then tools.env.SignalObject(tools.C.GetPlayerID(),'docked_player_trade_added',shiplua(e[6])) end
   return 'lua' end end
 -- A ware exchange between two ships of the player's, as the map's trade menu in its exchange mode (SHIP is the selected
 -- ship, OTHER the one it exchanges with; slots or saved IDs):
 --   {tick,'trade_exchange',SHIP,OTHER,WARE,AMOUNT}: AMOUNT of the ware from SHIP to OTHER (OTHER's buy offer of the
 --     exchange list; a negative AMOUNT: from OTHER to SHIP, its sell offer), queued as the menu's Confirm queues it
 --   {tick,'exchange_look',SHIP,OTHER,WARE}: read only, the exchange list's offers of the ware ('offers=N buy=A sell=B')
 --   {tick,'exchange_vcargo',SHIP,OTHER,BOOL}: the trade menu's open (true) and close (false) in its exchange mode:
 --     SetVirtualCargoMode on both ships (the trade family's call), before the menu reads the exchange list
 if op=='exchange_vcargo' then return function()
   if e[5] then tools.env.SetVirtualCargoMode(shiplua(e[3]),true,-1);tools.env.SetVirtualCargoMode(shiplua(e[4]),true,-1)
   else tools.env.SetVirtualCargoMode(shiplua(e[3]),false);tools.env.SetVirtualCargoMode(shiplua(e[4]),false) end
   return 'lua' end end
 if op=='trade_exchange' or op=='exchange_look' then return function()
   local list=trade_items(tools.env.GetWareExchangeTradeList(shiplua(e[3]),shiplua(e[4])))
   if op=='exchange_look' then
    local parts={}
    for _,td in ipairs(list) do
     if td.ware==e[5] then parts[#parts+1]=(td.isselloffer and 'sell=' or 'buy=')..tostring(td.amount) end
    end
    return 'offers='..#parts..' '..table.concat(parts,' ')..(#parts>0 and ' ' or '')..'all='..#list..' ' end
   local want=e[6]>=0 and 'isbuyoffer' or 'isselloffer'
   local offer
   for _,td in ipairs(list) do
    if td.ware==e[5] and td[want] and not td.ismissionoffer then offer=td.id;break end
   end
   if offer==nil then return 'no_offer' end
   tools.env.AddTradeToShipQueue(offer,ship64(e[3]),math.abs(e[6]),false)
   return 'lua' end end
 -- {tick,'trade_price',station,ware,1 buy|0 sell,price}; {tick,'trade_budget',station,credits}: as the station menus call them.
 if op=='trade_price' then return function() tools.env.SetContainerWarePriceOverride(tools.saved_id(e[3]),e[4],e[5]==1,e[6]);return 'lua' end end
 if op=='trade_budget' then return function()
   tools.env.SetMaxBudget(tools.saved_id(e[3]),e[4]*3/2);tools.env.SetMinBudget(tools.saved_id(e[3]),e[4]);return 'lua' end end
 -- Read only: {tick,'trade_look',station,ware}: that ware's offers at the station as this client's menus list them
 -- (sell: the station sells, we buy), each price/amount, and the account.
 if op=='trade_look' then return function()
   local parts={}
   for _,td in ipairs(trade_items(tools.env.GetTradeList(tools.saved_lua(e[3])))) do
    if td.ware==e[4] and not td.ismissionoffer then
     parts[#parts+1]=(td.isselloffer and 'sell=' or 'buy=')..tostring(td.price)..'/'..tostring(td.amount)
    end
   end
   return 'offers='..#parts..' '..table.concat(parts,' ')..(#parts>0 and ' ' or '')..'money='..tostring(tools.env.GetPlayerMoney()) end end
 error('unknown trade script op '..tostring(op))
end

-- ---------------------------------------------------------------------------------------------------------------------
-- The faction family (native_gate_ui_replay lists 'faction', bit 32768; default off; needs native_gate_ui_guard;
-- players/factions/ui_faction.h, reports/LOCKSTEP-UI-FACTION-20261101.txt). The player faction's settings for every slot: blacklists,
-- fight rules, trade rules (create, update, remove, the faction's defaults, a controllable's own), default responses to
-- signals (the faction's and a controllable's), the faction's build method, weapon mode and name, the player's own settings
-- (ships and taxi wait, global loadout level, trade loop cargo reservation, illegal wares, logo, paint and clothing theme),
-- supply overrides, module pause and the resupply level. The native half claims the stock FFI entries at the guard's hooks
-- (op 0x5a: one record per call, in parts) and answers a create with a token the later records of the slot may name; this
-- half runs a whole record at its apply (every client, slot and call order): the subject's authority (the slot faction's,
-- no other slot's ship), then gate.ui_faction_run with the slot faction's ID, which runs the stock function in the slot's
-- faction scope (coop: `player` everywhere, the shared faction; factions mode: x4lan_playerk, "player" arguments become it).
X4LAN_UI_FACTION={}
local F=X4LAN_UI_FACTION
F.OP=0x5a
F.STATUS_TICKS=120
F.NOTICE_TICKS=90
-- The claimed entries in the native order (players/factions/ui_faction.h uifac_claims): the mirror the tests compare.
F.CLAIMS={'CreateBlacklist2','UpdateBlacklist2','RemoveBlacklist','SetPlayerBlacklistDefault','SetControllableBlacklist',
 'CreateFightRule','UpdateFightRule','RemoveFightRule','SetPlayerFightRuleDefault','SetControllableFightRule',
 'CreateTradeRule','UpdateTradeRule','RemoveTradeRule','SetPlayerTradeRuleDefault',
 'SetDefaultResponseToSignalForFaction2','ResetDefaultResponseToSignalForFaction','SetDefaultResponseToSignalForControllable','ResetResponseToSignalForControllable',
 'SetFactionBuildMethod','SetFactionDefaultWeaponMode','SetPlayerFactionName',
 'SetPlayerShipsWaitForPlayer','SetPlayerTaxiWaitsForPlayer','SetPlayerGlobalLoadoutLevel','SetPlayerTradeLoopCargoReservationSetting','SetPlayerIllegalWare',
 'SetPlayerLogo','SetPlayerPaintTheme','SetPlayerClothingTheme',
 'UpdateSupplyOverrides','PauseProcessingModule','PauseProductionModule','SetDefensibleLoadoutLevel','RemoveCommander2',
 'SetSubordinateGroupAssignment','SetSubordinateGroupAttackOnSight','SetSubordinateGroupDockAtCommander','SetSubordinateGroupReinforceFleet',
 'SetSubordinateGroupRespondToDistressCalls','SetSubordinateGroupResupplyAtFleet','SetFleetName','SetRelationBoostToFaction',
 'SetNotificationTypeEnabled','SetFleetManagement','RemoveFleetUnit','SetFleetUnitCommander','AddFleetUnitSubordinate',
 'SetFleetUnitSubordinateGroupAssignment','ReassignControllableToFleetUnit',
 'SetSubordinateGroupProtectedLocation','ReleaseDetachedSubordinateGroup',
 'SetFleetLogo',
 'SetFactionRelationToPlayerFaction',
 'SetAllowedWeaponSystems',
 'SetDockingBayReservation','RemoveDockingBayReservation',
 'SetFormationShape'}
-- The gate claims every one of them (the probe, at the arming); the native Linux gate claims fewer: the last ones are not there.
F.whole=false
-- Claims whose component is not the slot faction's own (the authority check lets it be anybody's but another slot's ship):
-- "Mark as hostile" names the object that is to be hostile; a pad is any station's a ship of the player's is stored at.
F.FOREIGN={SetRelationBoostToFaction=true,SetDockingBayReservation=true,RemoveDockingBayReservation=true}
-- Claims that give a thing a rule or take it off. A mod knows one player and gives its list to all its ships, player 2's too:
-- a player's company's thing may be given one by any player. X4's own pages offer another company's things to nobody.
F.GIVEN={SetControllableBlacklist=true,SetControllableFightRule=true}
-- The stock struct layouts the native half reads and builds (size, offsets); a difference refuses the arming, a type no
-- menu declared yet is only reported.
F.LAYOUTS={
 {'BlacklistInfo2',72,{id=0,type=8,name=16,usemacrowhitelist=24,nummacros=28,macros=32,usefactionwhitelist=40,numfactions=44,factions=48,relation=56,hazardous=64}},
 {'FightRuleInfo',32,{id=0,name=8,numfactions=16,factions=24}},
 {'UIFightRuleSetting',24,{factionid=0,civiliansetting=8,militarysetting=16}},
 {'TradeRuleInfo',40,{id=0,name=8,numfactions=16,factions=24,iswhitelist=32}},
 {'UILogo',24,{file=0,icon=8,ispersonal=16}},
 {'SupplyOverride',16,{macro=0,amount=8}},
 {'UIPosRot',24,{x=0,y=4,z=8,yaw=12,pitch=16,roll=20}},
 {'WeaponSystemInfo',24,{id=0,name=8,active=16}},
}
function F.check_layouts(ffi_)
 local missing={}
 for _,entry in ipairs(F.LAYOUTS) do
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
-- The faction view (factions mode, this client's own UI only): the stock functions that show the player faction's settings
-- run with X4's player faction = this client's slot faction (gate.ui_faction_view: the native half opens it only in a local
-- phase of this client's UI, when its slot's faction is not the player faction), so the player information menu lists and
-- edits the slot's own rules, defaults, name and money, and the map's rule lists offer them. Nothing of the world changes
-- in them (every world-changing entry is captured or refused there). Coop and slot 1: the view is never needed (0).
F.VIEW_MENUS={PlayerInfoMenu={'onShowMenu','refreshInfoFrame','onUpdate'}}
F.VIEW_HELPER={'getBlackLists','getFightRules','updateTradeRules'}
-- A rule's create on this client (R.created, the rows' wrapper): the creates, their Global Orders list (the page's
-- empireData.mode[2]) and the menu's edited copy of that rule.
F.INFO_MENU='PlayerInfoMenu'
F.CREATES={CreateTradeRule='traderule',CreateBlacklist2='blacklist',CreateFightRule='fightrule'}
F.EMPIRE_REFRESH={SetPlayerPaintTheme=true,SetPlayerClothingTheme=true,SetPlayerLogo=true,SetFactionRelationToPlayerFaction=true}
-- Claims whose call is made here (R.deeds), once the native run has checked the record: it answers 'Name says=<its string>'.
-- 'player': inside the scope of the slot's player, so that X4 tells its scripts of it as that player's.
-- 'company': inside the scope of the slot's company, as its orders are (the replay core's ORDER_OPS).
F.DEEDS={SetFactionRelationToPlayerFaction='player',SetFormationShape='company'}
-- The escort's orders and where the first of their five formation parameters stands (the page's own two).
F.ESCORT={Escort=2,SupplyFleet=3}
-- "Declare war" as X4's faction page has it (the native half: types.h UIFAC_WAR_*): at war from this relation down.
F.WAR,F.WAR_STEP,F.WAR_REASON=-25,-0.32,'wardeclaration'
F.EDITED={traderule='editedTradeRule',blacklist='editedBlacklist',fightrule='editedFightRule'}
F.TOKEN_KEEP=10   -- seconds a token holds the page at most
-- A create's token (players/factions/ui_faction.h UIFAC_TOKEN: 0x7f000000 | slot << 16 | sequence), of `slot` when given.
function F.is_token(id,slot)
 if type(id)~='number' or id<0x7f000000 or id>=0x80000000 or id%65536==0 then return false end
 return slot==nil or math.floor(id/65536)%256==slot
end
-- A part's index (its head: seq, index, count) from its hex; nil for anything shorter.
function F.part_index(hex)
 if type(hex)~='string' or #hex<6 then return nil end
 return tonumber(hex:sub(3,4),16)
end
-- The token of a create from its record's first part (head, claim, the token little endian); nil when it holds none.
function F.token_of(hex)
 if type(hex)~='string' or #hex<16 or F.part_index(hex)~=0 then return nil end
 local v=0
 for i=3,0,-1 do
  local b=tonumber(hex:sub(9+2*i,10+2*i),16)
  if not b then return nil end
  v=v*256+b
 end
 return F.is_token(v) and v or nil
end
-- true: the page shows a rule this client just created (its ID still a token on its way, pending(id)) and `rowdata` is
-- the "new rule" row of the same list: the switch the redraw after the click would make (X4 would select the new rule's
-- own row there).
function F.keeps_page(menu,rowdata,pending)
 local d=type(menu)=='table' and menu.empireData
 local m=type(d)=='table' and d.mode
 if type(m)~='table' or m[1]~='empire_list' or not F.EDITED[m[2]] or type(m[3])~='table' then return false end
 if menu.mode~='globalorders' and menu.mode~='empire' then return false end
 if type(rowdata)~='table' or rowdata[1]~='empire_list' or rowdata[2]~=m[2] or type(rowdata[3])~='table' or next(rowdata[3])~=nil then return false end
 return pending(m[3].id)==true
end
function F.pack(...) return {n=select('#',...),...} end   -- LuaJIT without the 5.2 extensions has no table.pack
-- Player settings per slot (native_gate_player_settings_per_slot, presentation/ui/menus/player_settings.h; default off): factions mode,
-- every slot k has its own player settings (ships and taxi wait, loadout level, cargo reservation, illegal wares, logo, paint
-- and clothing theme). The native half holds them and makes the readers answer the owner's; this part tells it this
-- client's slot faction (the menus' "player" in the getters by faction ID), logs its state and status, and runs the spawn
-- check (native_gate_player_settings_spawn = {tick, macro}): at that tick, on every client in the probe's frame, a ship of
-- `macro` for every slot faction next to the slot's ship, its installed paint mod logged against the slot's theme.
function F.settings(p,R,log)
 local gate,env=p.gate,p.env
 local last_id,last_state,spawned
 local function paint_of(C,id)
  local mod=ffi.new('UIPaintMod')
  local ok,has=pcall(C.GetInstalledPaintMod,id,mod)
  return ok and has and mod.Ware~=nil and ffi.string(mod.Ware) or '-'
 end
 local function expected(C,theme,faction)
  if not theme or theme=='' then return '-' end
  local mod=ffi.new('UIPaintMod')
  local ok,has=pcall(C.GetPaintThemeMod,theme,faction,mod)
  return ok and has and mod.Ware~=nil and ffi.string(mod.Ware) or '-'
 end
 local function spawn(tick)
  local plan=p.pss_spawn
  if spawned or not plan or tick<plan[1] then return end
  spawned=true
  local C=p.C
  for slot=1,p.slots or 0 do
   local ship=R.slot_ship(slot)
   local faction=R.faction_of(ship)
   local row=string.format('PLAYER_SETTINGS_SPAWN tick=%d slot=%d faction=%s',tick,slot,tostring(faction))
   if ship and faction and C then
    local ok,result=pcall(function()
     local id=env.ConvertStringTo64Bit(ship)
     local sector=env.ConvertIDTo64Bit(env.GetComponentData(id,'sectorid'))
     local pos=C.GetObjectPositionInSector(id)
     local at=ffi.new('UIPosRot',{x=pos.x,y=pos.y,z=pos.z+2000+500*slot})
     gate.ui_replay_bypass(1)
     local made=C.SpawnObjectAtPos2(plan[2],sector,at,faction)
     gate.ui_replay_bypass(0)
     local made_id=(tostring(made):gsub('ULL$',''))
     -- GetComponentData takes a converted ID, not the C call's uint64 (it answered nothing for that: census f3set)
     local owner=env.GetComponentData(env.ConvertStringTo64Bit(made_id),'owner')
     local theme=gate.player_settings_themes(slot)
     return string.format(' ship=%s owner=%s paint=%s theme=%s expected=%s',made_id,tostring(owner),paint_of(C,made),
       theme~='' and theme or '-',expected(C,theme,faction))
    end)
    if not ok then pcall(gate.ui_replay_bypass,0) end
    row=row..(ok and result or ' error='..tostring(result))
   end
   log(row)
  end
 end
 return function(tick)
  local id=(R.slot_faction and R.slot_faction(p.own_slot)) or R.faction_of(R.slot_ship(p.own_slot))
  if id and id~=last_id then last_id=id;gate.player_settings_faction(id) end
  spawn(tick)
  local state=gate.player_settings_state()
  if state and state~=last_state then last_state=state;log('PLAYER_SETTINGS_STATE tick='..tick..' '..state) end
  if tick%F.STATUS_TICKS==0 then log('PLAYER_SETTINGS_STATUS tick='..tick..' '..tostring(gate.player_settings_status())) end
 end
end
-- The family's part of a session. p: gate, env, log, slot_ships(), slots, notify or nil, C or nil (the state row's responses),
-- menus() or nil (the stock menu tables, for the view), pss / pss_spawn (player settings per slot) or nil.
function F.attach(S,p)
 local gate,env,log=p.gate,p.env,p.log
 local R={applied=0,skipped=0,parts=0,dropped=0,refused=0,views=0}
 -- A stock function inside the view (an error inside still closes it).
 -- Not needed (coop, slot 1: 0), refused (-1) or open already (2: the outer call closes it): the stock function as a tail
 -- call, so no frame of ours is under it (X4's restricted functions check every frame: X4LAN_UI_REPLAY_CORE.RESTRICTED).
 -- Open: the restricted functions answer the cover's value while it runs (a frame of ours stays to close the view).
 local function viewed(fn)
  return function(...)
   local opened=gate.ui_faction_view(1)
   if opened~=1 then return fn(...) end
   local inside=env.X4LAN_RESTRICTED_INSIDE
   env.X4LAN_RESTRICTED_INSIDE=true
   local r=F.pack(pcall(fn,...))
   env.X4LAN_RESTRICTED_INSIDE=inside
   R.views=R.views+1;gate.ui_faction_view(0)
   if not r[1] then error(r[2],0) end
   return unpack(r,2,r.n)
  end
 end
 R.viewed=viewed
 local function wrap_view()
  local H=env.Helper
  if type(H)=='table' and not H.x4lan_faction_view then
   H.x4lan_faction_view=true
   local count=0
   for _,name in ipairs(F.VIEW_HELPER) do if type(H[name])=='function' then H[name]=viewed(H[name]);count=count+1 end end
   log('UI_FACTION_VIEW_WRAPPED table=Helper functions='..count)
  end
  for _,menu in ipairs(p.menus and p.menus() or {}) do
   local names=type(menu)=='table' and F.VIEW_MENUS[menu.name]
   if names and not menu.x4lan_faction_view then
    menu.x4lan_faction_view=true
    local count=0
    for _,name in ipairs(names) do if type(menu[name])=='function' then menu[name]=viewed(menu[name]);count=count+1 end end
    log('UI_FACTION_VIEW_WRAPPED table='..menu.name..' functions='..count)
   end
  end
 end
 local slot_ship,faction_of,slot_faction=S.companies.slot_ship,S.companies.faction_of,S.companies.slot_faction
 R.slot_ship,R.faction_of,R.slot_faction=slot_ship,faction_of,slot_faction
 -- nil when slot `slot` may change `subject` (a decimal runtime ID, '' none, 'gone': the native run skips it); else why. The
 -- same on every client: the world is.
 function R.authority(slot,subject,name)
  if not slot_ship(slot) and not S.companies.settled_faction(slot) then return 'no_ship' end   -- as the trade family's
  if subject=='' or subject=='gone' then return nil end
  local other=p.slot_ships()[subject]
  if other and other~=slot then return 'slot_ship' end
  if F.FOREIGN[name] then return nil end
  local faction,theirs=slot_faction(slot),faction_of(subject)
  if faction and theirs==faction then return nil end
  if not (faction and F.GIVEN[name] and S.companies.is_company(theirs)) then return 'not_owner' end
  R.given=(R.given or 0)+1
 end
 -- What X4's page does with a claim's function, on every PC in the same step. A deed answers why it was not done, or nil.
 R.deeds={}
 -- War with a faction of X4. The page's own two looks again, in the step it is done in: at war already the step would make
 -- peace of it, and a relation that is locked stays. Another player's company is no faction of X4's.
 function R.deeds.SetFactionRelationToPlayerFaction(slot,_,other)
  if S.companies.is_company(other) then return 'company' end
  if p.C.GetUIRelation(slot_faction(slot),other)<=F.WAR then return 'at_war' end
  if env.GetFactionData(other,'isrelationlocked') then return 'locked' end
  p.C.SetFactionRelationToPlayerFaction(other,F.WAR_REASON,F.WAR_STEP)
 end
 -- The formation of a wing: X4's word to its leader, then the shape's numbers for every ship of it that escorts, in its orders
 -- and in what it does by default. Another player's own ship in the wing keeps its orders.
 function R.deeds.SetFormationShape(slot,subject,shape)
  local C=p.C
  local info=C.SetFormationShape(env.ConvertStringTo64Bit(subject),shape)
  shape=ffi.string(info.shape)
  if shape=='' then return 'shape' end
  local values={shape,info.radius,info.rollMembers,info.rollFormation,tonumber(info.maxShipsPerLine)}
  local function give(ship,order,def)
   local first=F.ESCORT[ffi.string(def)]
   if first then for i=1,5 do env.SetOrderParam(ship,order,first+i-1,nil,values[i]) end end
  end
  local wing=env.GetSubordinates(env.ConvertStringToLuaID(subject)) or {}
  for i=#wing,1,-1 do
   local ship=env.ConvertIDTo64Bit(wing[i])
   local other=p.slot_ships()[(tostring(ship):gsub('U?LL$',''))]
   if not other or other==slot then
    local n=C.GetNumOrders(ship)
    local orders=ffi.new('Order[?]',n)
    n=C.GetOrders(orders,n,ship)
    for j=1,n do give(ship,j,orders[j-1].orderdef) end
    local default=ffi.new('Order')
    if C.GetDefaultOrder(default,ship) then give(ship,'default',default.orderdef) end
   end
  end
 end
 function R.deed(slot,name,subject,what)
  local scoped=F.DEEDS[name]=='player' and slot~=1
  if scoped and gate.mpp_scope(slot)~=1 then return 'no_scope' end
  local company=F.DEEDS[name]=='company' and gate.ui_trade_scope(slot)==1
  local ok,why=pcall(R.deeds[name],slot,subject,tostring(what):match(' says=(%S+)$'))
  if company and gate.ui_trade_scope_end()~=1 then gate.ui_replay_fail('ui_faction_scope') end
  if scoped and gate.mpp_unscope(slot)~=1 then gate.ui_replay_fail('mpp_leave') end
  if not ok then gate.ui_replay_fail('ui_faction_deed');error(why,0) end
  return why
 end
 -- One part at its apply; the record runs when whole.
 R.first={}
 S.ops[F.OP]=function(slot,hex,tick)
  if F.part_index(hex)==0 then R.first[slot]=hex end   -- a record's first part holds its claim and a create's token
  local state,name,subject=gate.ui_faction_part(slot,hex)
  if state==nil then
   R.dropped=R.dropped+1
   log('UI_FACTION_DROPPED tick='..tostring(tick)..' slot='..slot..' why='..tostring(name))
   return false,'dropped '..tostring(name)
  end
  if state==0 then R.parts=R.parts+1;return true,'part' end
  local no=R.authority(slot,subject,name)
  local ok,what=gate.ui_faction_run(slot,slot_faction(slot) or '',no)
  if ok==1 and F.DEEDS[name] then
   local why=R.deed(slot,name,subject,what)
   if why then ok,what=0,what..' not_done='..why end
  end
  if ok==1 then R.applied=R.applied+1 else R.skipped=R.skipped+1 end
  local token=F.CREATES[name] and F.token_of(R.first[slot])
  local real=token and ok==1 and tonumber(tostring(what):match('=(%-?%d+)$')) or 0
  if token and real>0 and S.mod_answers then S.mod_answers.made(token,real) end   -- on every PC: a mod's word may name it
  if slot==(p.own_slot or 1) and F.CREATES[name] then
   local okc,why=pcall(R.created,name,token,real,tick)
   if not okc then log('UI_FACTION_CREATED_ERROR tick='..tostring(tick)..' why='..tostring(why)) end
  elseif ok==1 and slot==(p.own_slot or 1) and F.EMPIRE_REFRESH[name] then
   pcall(R.empire_refresh)
  end
  R.first[slot]=nil
  return ok==1,what
 end
 -- The player information menu after this client's own rule create (Global Orders: trade rules, blacklists, fight rules).
 -- X4 gives the menu the new rule's ID at the click and the page goes on showing that rule; here the menu holds the
 -- create's token until the record has run (the input delay), no list row carries it, and the redraw right after the
 -- click selected the "new rule" row: the page jumped to an empty new rule (the owner's game, 12 Dec: slot 2's trade
 -- rules were created with their names only, their settings never confirmed). So, on this client only (display):
 -- while the token waits, a switch to the "new rule" row of the same list is not taken (the page keeps the rule just
 -- confirmed); when the create has run, the token in the menu's page becomes X4's ID and the page is drawn again
 -- (the catch-up), so the list selects the rule as X4 does. A create that answered 0 (refused, skipped) leaves the page
 -- as X4 leaves one whose create failed.
 R.tokens={}
 local function now() return env.GetCurRealTime and env.GetCurRealTime() or (env.getElapsedTime and env.getElapsedTime()) or 0 end
 local function info_menu()
  for _,m in ipairs(p.menus and p.menus() or {}) do if type(m)=='table' and m.name==F.INFO_MENU then return m end end
 end
 function R.empire_refresh()
  local menu=info_menu()
  if type(menu)=='table' and menu.shown and not menu.noupdate and not menu.contextMenuMode then menu.over=true end
 end
 function R.created(name,token,real,tick)
  if not token then return end
  R.tokens[token]=nil
  local menu=info_menu()
  local kind=F.CREATES[name]
  local mode=type(menu)=='table' and type(menu.empireData)=='table' and menu.empireData.mode
  local shown=0
  if real and real>0 and type(mode)=='table' then
   -- Confirm clears mode[4]. The stock redraw has already made distinct reference and edited
   -- copies of mode[3], so resolve all three even when the optional draft is absent.
   for _,t in pairs({mode[3],mode[4],menu[kind],menu[F.EDITED[kind]]}) do
    if type(t)=='table' and t.id==token then t.id=real;shown=shown+1 end
   end
  end
  if shown>0 and menu.shown and not menu.noupdate and not menu.contextMenuMode and env.getElapsedTime and not menu.refresh then
   menu.refresh=env.getElapsedTime()-1
  end
  log(string.format('UI_FACTION_CREATED tick=%s kind=%s token=%08x id=%s shown=%d',tostring(tick),kind,token,tostring(real),shown))
 end
 -- true: `id` is a token of this client's own create still on its way (at most F.TOKEN_KEEP seconds: a record that never
 -- runs here, a dropped one, stops holding the page).
 function R.pending(id)
  if not F.is_token(id,p.own_slot or 1) then return false end
  local seen=R.tokens[id]
  if seen==false then return false end
  if not seen then seen=now();R.tokens[id]=seen end
  if now()-seen>F.TOKEN_KEEP then R.tokens[id]=false;return false end
  return true
 end
 local function wrap_rows()
  local menu=info_menu()
  if not menu or menu.x4lan_faction_rows or type(menu.onRowChanged)~='function' then return end
  menu.x4lan_faction_rows=true
  local stock=menu.onRowChanged
  menu.onRowChanged=function(row,rowdata,uitable,...)
   if F.keeps_page(menu,rowdata,R.pending) then R.held=(R.held or 0)+1;return end
   return stock(row,rowdata,uitable,...)   -- a tail call: no frame of ours under the stock handler
  end
  log('UI_FACTION_ROWS_WRAPPED table='..menu.name)
 end
 -- The first signal's default response of each slot faction (a query, rows only): what a response change looks like.
 local signal
 local function responses()
  local C=p.C
  if not C then return '' end
  if signal==nil then
   signal=false
   pcall(function()
    local n=C.GetNumAllSignals()
    if n>0 then local all=ffi.new('SignalInfo[?]',n);n=C.GetAllSignals(all,n);if n>0 then signal=ffi.string(all[0].id) end end
   end)
  end
  if not signal then return '' end
  local parts={}
  for slot=1,p.slots or 0 do
   local faction=slot_faction(slot)
   local text='x'
   if faction then
    local ok,r=pcall(function() return ffi.string(C.GetDefaultResponseToSignalForFaction2(signal,faction,'')) end)
    text=ok and r or '?'
   end
   parts[#parts+1]=text
  end
  return ' response='..signal..':'..table.concat(parts,',')
 end
 -- The probe's frame: this client's capture refusals (a row each, the info line), the state as it changes, the status, the
 -- receipt's part (joins the pilot receipt).
 local notice_at,last_state
 S.extras[#S.extras+1]=function(tick)
  if not S.wraps_idle then wrap_view();wrap_rows() end
  local rows=gate.ui_faction_refusals()
  if rows then
   local last
   for at,what,why in rows:gmatch('(%d+):([%w_]+):([%w_]+)') do
    R.refused=R.refused+1
    log('UI_FACTION_REFUSED tick='..at..' op='..what..' why='..why)
    if S.tell_length and X4LAN_UI_REPLAY_CORE.LENGTH_WHY[why] then S.tell_length('faction',what) else last=what end   -- too large: the line for length
   end
   if last and p.notify and (not notice_at or tick-notice_at>=F.NOTICE_TICKS) then
    notice_at=tick
    pcall(p.notify,'Multiplayer: '..last..' is not shared for your slot yet - nothing happened.')
    S.say('That could not be sent to the other players: nothing happened.')
   end
  end
  if R.settings then R.settings(tick) end
  if not (S.wraps_idle and S.looks_rest and S.looks_rest(tick,2)) then   -- log only, as above
   local state=tostring(gate.ui_faction_state())
   if not S.wraps_idle or state~=R.state_seen then R.state_seen=state;R.responses_seen=responses() end
   state=state..R.responses_seen
   if state~=last_state then last_state=state;log('UI_FACTION_STATE tick='..tick..' '..state) end
  end
  if tick%F.STATUS_TICKS==0 then
   log('UI_FACTION_STATUS tick='..tick..' '..tostring(gate.ui_faction_status())..' lua='..R.applied..'/'..R.skipped..'/'..R.parts..'/'..R.dropped..'/'..R.refused..' given='..(R.given or 0)..' view='..R.views..' held='..(R.held or 0))
  end
  return '|'..assert(gate.ui_faction_frame(),'ui faction receipt unavailable')
 end
 if p.pss then R.settings=F.settings(p,R,log) end
 return R
end
-- Scripted use for runs without people (native_gate_ui_replay_script): the stock entries as the player information menu and
-- the map's behaviour panel call them, captured as a person's click is. A rule op remembers the ID (a token) the create
-- answered, as the menu keeps it; the later ops of the same kind name it.
F.SCRIPT_OPS={fac_blacklist=true,fac_blacklist_name=true,fac_blacklist_ship=true,fac_blacklist_remove=true,fac_fightrule=true,fac_fightrule_ship=true,
 fac_fightrule_remove=true,fac_traderule=true,fac_traderule_remove=true,fac_response=true,fac_ship_response=true,fac_ship_response_reset=true,
 fac_setting=true}
F.last={}
-- {signal index, response index} -> signal ID, response ID (the stock lists, 1-based), or an error.
function F.signal_response(C,si,ri)
 local n=C.GetNumAllSignals()
 local all=ffi.new('SignalInfo[?]',math.max(n,1));n=C.GetAllSignals(all,n)
 assert(si>=1 and si<=n,'ui faction script: no signal '..tostring(si))
 local signal=ffi.string(all[si-1].id)
 local m=C.GetNumAllResponsesToSignal(signal)
 local responses=ffi.new('ResponseInfo[?]',math.max(m,1));m=C.GetAllResponsesToSignal(responses,m,signal)
 assert(ri>=1 and ri<=m,'ui faction script: no response '..tostring(ri)..' to '..signal)
 return signal,ffi.string(responses[ri-1].id)
end
function F.script_call(e,tools)
 local op,C=e[2],tools.C
 local function own() return tools.slot_id(tools.own_slot) end
 -- one value: assert returns its message too, and as a call's last argument both would be passed (the three remove
 -- ops failed with "wrong number of arguments"; found by tools/dev/action_tests.py rules, 18 Nov)
 local function rule(kind) return (assert(F.last[kind],'ui faction script: no '..kind..' created yet')) end
 -- {t,'fac_blacklist',name[,type[,civilian default[,{sector macros}]]]}: CreateBlacklist2, then the default as the confirm
 -- button sets it; the sectors as the blacklist page lists them (their macros; company_ai, 19 Dec);
 -- {t,'fac_blacklist_name',name[,type]}: UpdateBlacklist2 of the last one created.
 -- A SHIP (a saved ID) after the ship ops' own arguments: that fleet ship instead of this client's own (company_ai).
 local function ship(i) return e[i] and tools.saved_id(e[i]) or own() end
 if op=='fac_blacklist' or op=='fac_blacklist_name' then return function()
   local kind=e[4] or 'sectortravel'
   local info=ffi.new('BlacklistInfo2')
   info.type=kind;info.name=e[3];info.relation=''
   local sectors=type(e[6])=='table' and e[6] or nil
   if sectors and #sectors>0 then
    local list=ffi.new('const char*[?]',#sectors)
    for i,m in ipairs(sectors) do list[i-1]=m end
    info.nummacros=#sectors;info.macros=list
   end
   if op=='fac_blacklist_name' then info.id=rule('blacklist');C.UpdateBlacklist2(info);return 'ffi' end
   local id=C.CreateBlacklist2(info)
   F.last.blacklist=id
   if id~=0 and e[5] then C.SetPlayerBlacklistDefault(id,kind,'civilian',true) end
   return string.format('%d',id) end end
 -- {t,'fac_blacklist_ship'[,type[,SHIP]]}: the map's behaviour panel, this client's own ship (or SHIP).
 if op=='fac_blacklist_ship' then return function() C.SetControllableBlacklist(ship(4),rule('blacklist'),e[3] or 'sectortravel',true);return 'ffi' end end
 if op=='fac_blacklist_remove' then return function() C.RemoveBlacklist(rule('blacklist'));return 'ffi' end end
 -- {t,'fac_fightrule',name[,faction[,attack default]]}: one faction's setting, both settings 'default' (empty strings).
 if op=='fac_fightrule' then return function()
   local settings=ffi.new('UIFightRuleSetting[1]')
   settings[0].factionid=e[4] or 'player';settings[0].civiliansetting='';settings[0].militarysetting=''
   local info=ffi.new('FightRuleInfo')
   info.name=e[3];info.numfactions=1;info.factions=settings
   local id=C.CreateFightRule(info)
   F.last.fightrule=id
   if id~=0 and e[5] then C.SetPlayerFightRuleDefault(id,'attack',true) end
   return string.format('%d',id) end end
 if op=='fac_fightrule_ship' then return function() C.SetControllableFightRule(own(),rule('fightrule'),e[3] or 'attack',true);return 'ffi' end end
 if op=='fac_fightrule_remove' then return function() C.RemoveFightRule(rule('fightrule'));return 'ffi' end end
 -- {t,'fac_traderule',name[,{factions}[,whitelist[,trade default]]]}
 if op=='fac_traderule' then return function()
   local list=e[4] or {'player'}
   local factions=ffi.new('const char*[?]',#list)
   for i,f in ipairs(list) do factions[i-1]=f end
   local info=ffi.new('TradeRuleInfo')
   info.name=e[3];info.numfactions=#list;info.factions=factions;info.iswhitelist=e[5]~=false
   local id=C.CreateTradeRule(info)
   F.last.traderule=id
   if id~=0 and e[6] then C.SetPlayerTradeRuleDefault(id,'buy',true);C.SetPlayerTradeRuleDefault(id,'sell',true) end
   return string.format('%d',id) end end
 if op=='fac_traderule_remove' then return function() C.RemoveTradeRule(rule('traderule'));return 'ffi' end end
 -- {t,'fac_response',signal index,response index}: the faction's default (player information, global standing orders).
 if op=='fac_response' then return function()
   local signal,response=F.signal_response(C,e[3] or 1,e[4] or 1)
   C.SetDefaultResponseToSignalForFaction2(response,false,signal,'player','')
   return signal..'/'..response end end
 -- {t,'fac_ship_response',signal index,response index[,SHIP]} / {t,'fac_ship_response_reset',signal index}: this client's
 -- own ship (or SHIP). The signal and the response may be given by their IDs ('attacked', 'flee') instead of indices.
 if op=='fac_ship_response' then return function()
   local signal,response
   if type(e[3])=='string' then signal,response=e[3],e[4] else signal,response=F.signal_response(C,e[3] or 1,e[4] or 1) end
   C.SetDefaultResponseToSignalForControllable(response,false,signal,ship(5))
   return signal..'/'..response end end
 if op=='fac_ship_response_reset' then return function()
   local signal=F.signal_response(C,e[3] or 1,1)
   C.ResetResponseToSignalForControllable(signal,own())
   return signal end end
 -- {t,'fac_setting',what,value[,flag]}: the player information menu's faction and player settings, the own ship's resupply,
 -- a notification type on or off ('notification', its ID, the flag).
 if op=='fac_setting' then return function()
   local what,v=e[3],e[4]
   if what=='ships_wait' then C.SetPlayerShipsWaitForPlayer(v==true or v==1)
   elseif what=='taxi_wait' then C.SetPlayerTaxiWaitsForPlayer(v==true or v==1)
   elseif what=='loop_reserve' then C.SetPlayerTradeLoopCargoReservationSetting(v==true or v==1)
   elseif what=='loadout' then C.SetPlayerGlobalLoadoutLevel(v)
   elseif what=='name' then C.SetPlayerFactionName(v)
   elseif what=='weapon_mode' then C.SetFactionDefaultWeaponMode('player',v)
   elseif what=='build_method' then C.SetFactionBuildMethod('player',v)
   elseif what=='illegal' then C.SetPlayerIllegalWare(v,e[5]==true or e[5]==1)
   elseif what=='resupply' then C.SetDefensibleLoadoutLevel(ship(5),v)   -- {t,'fac_setting','resupply',LEVEL[,SHIP]}
   elseif what=='notification' then
    -- a box of Player Info > Global Orders > Notifications by its type ID (the menu's checkboxNotification makes this call)
    local on=e[5]==true or e[5]==1
    C.SetNotificationTypeEnabled(v,on)
    return v..'='..tostring(on)
   elseif what=='paint' or what=='clothing' then
    -- a theme by its position in the stock list (1-based) or by ID, as the player information menu offers them
    local id=v
    if type(v)=='number' then
     local paint=what=='paint'
     local n=paint and C.GetNumAvailablePaintThemes() or C.GetNumAvailableClothingThemes()
     local buf=ffi.new(paint and 'UIPaintTheme[?]' or 'UIClothingTheme[?]',math.max(n,1))
     n=paint and C.GetAvailablePaintThemes(buf,n) or C.GetAvailableClothingThemes(buf,n)
     assert(v>=1 and v<=n,'ui faction script: no '..what..' theme '..tostring(v))
     id=ffi.string(buf[v-1].ID)
    end
    if what=='paint' then C.SetPlayerPaintTheme(id) else C.SetPlayerClothingTheme(id) end
    return id
   elseif what=='logo' then
    -- a logo by its position in the stock list (standard and custom, 1-based)
    local n=C.GetNumPlayerLogos(true,true)
    local buf=ffi.new('UILogo[?]',math.max(n,1))
    n=C.GetPlayerLogos(buf,n,true,true)
    assert(v>=1 and v<=n,'ui faction script: no logo '..tostring(v))
    C.SetPlayerLogo(buf[v-1])
    return buf[v-1].file~=nil and ffi.string(buf[v-1].file) or '-'
   else error('ui faction script: unknown setting '..tostring(what)) end
   return 'ffi' end end
 error('unknown faction script op '..tostring(op))
end

-- ---------------------------------------------------------------------------------------------------------------------
-- Release check ops (tools/dev/release_check.py; docs/PLAYTEST.md "Release check"). In a slot's plan like any op. Every
-- answer stays under X4's log line (about 500 characters): long lists are cut and counted.
--  {tick,'rc_look'} (scoped, read only): what this client's own player sees of its missions, as its menus and HUD ask:
--    'slot=K active=ID/OWNER ap=0|1 guidance=ID target=ID distance=M step=S/N listed=N[ID/OWNER,...] all=N[ID/OWNER,...]
--    own=[NAME,...] objective=TEXT menus=MENU:MODE'. listed: the wrapped mission list the stock menus walk (this slot's
--    missions and nobody's); all: every mission of the world's mission manager, unwrapped; OWNER: gate.mpp_owner (the
--    slot that claimed it, 0 nobody); active: the manager's active mission inside this client's presentation scope, the
--    one the HUD's mission panel reads; guidance: X4's guidance component (the yellow objective); target: the active
--    mission's first objective target; step: its briefing step of the steps; objective: the HUD's objective line
--    (GetMissionObjective of the unwrapped index); own: the names of the listed missions this slot owns.
--  {tick,'rc_offers'[,TEXT]} (scoped, read only): 'n=N story=[OWNER/NAME,...] other=K': every offer the lists show; story:
--    the plot offers and the offers any slot owns, and the offers whose name holds TEXT; other: how many of them another
--    slot owns.
--  {tick,'rc_mm',open|close}: the mission manager as its hotkey opens it (the map in its mission mode), closed as Escape.
--  {tick,'rc_activate',TEXT}: the mission manager's "set active" on this player's mission whose name holds TEXT
--    (SetActiveMission, the missions family's capture as a click); once per mission.
--  {tick,'rc_accept',TEXT} (unscoped, as offer_accept_named): the first offer of this player's or nobody's whose name holds
--    TEXT, accepted as the stock menus accept an offer, once; nothing while there is none.
--  {tick,'rc_drive'[,TEXT]} (scoped): one step of a player flying the Terran cadet's first chapter by its own inputs: its
--    story mission (the first listed mission that is this slot's, or whose name holds TEXT) made active as above; Shift+A
--    (input action 0xb3 as this client's own key: X4's local dispatch, whose autopilot start the autopilot family
--    captures as a click) while the autopilot is off and the objective is away; the satellite launched by
--    the ship menu's call at a deploy objective; at the repair objective the get-up key, "Use Spacesuit", after the
--    exit's first second the suit stopped by X4's stop key as the player's own action, and once at rest put 12 m from
--    the satellite, looking at it (the test placement MtGoto: the flight there is not the test; RC.SUIT_SETTLE..
--    RC.STOPS), the satellite as the target and the repair laser fired at it (a manual aim straight ahead) until the
--    objective moves on. One row per call (the state, the suit's speed and place relative to the target, what it did).
--  {tick,'rc_drive',TEXT,NOT_BEFORE} (TEXT '' for the player's own story mission): the same, but at the repair
--    objective the get-up waits until tick NOT_BEFORE ('did=wait_until T'): two players' repairs at once for a film
--    (each player's chapter reaches the repair at its own time; 28 Nov: ticks 6340 and 6940). Off without it.
--  {tick,'rc_state'} (scoped, read only): what decides Shift+A and the lead mark's range on this client, as X4 asks
--    them: 'ap=0|1 active=ID target=ID td=M soft=ID sd=M in_range=B pos=X,Y,Z group=P/D primary=N th=H'. td: the
--    distance to the active mission's objective target; soft: the soft target, sd its distance (GetDistanceBetween),
--    in_range X4's IsTargetInPlayerWeaponRange; pos: this ship's position in its sector (metres); group: the active
--    primary weapon group (the HUD's, and the ship's own); primary: the HUD's primary weapons; th: the target's hull
--    in percent (a repair objective's progress).
--  {tick,'rc_comm'} (scoped): Comm on a ship as the interact menu's Comm button does it (buttonComm: StartConversationFromMenu
--    'default' with the ship's pilot and the ship; the conversation family captures it for any slot): the ship is the
--    active mission's objective target (the story's escorted transport), its pilot the one who answers. 'comm ship=ID
--    pilot=ID' or why not ('no_target', 'no_pilot'). {tick,'rc_comm_end'}: the conversation closed as Escape closes it
--    (CancelConversation, the owner's call).
--  {tick,'rc_where'} (scoped, read only): where this client's own player is, as its map shows it: 'sector=MACRO
--    known=0|1 owner=FACTION ship=0|1' (the occupied ship's sector, X4's IsKnownToPlayer of it, its owner; the story
--    check: the sector a story step sends the player to is known on its map after the arrival).
--  {tick,'rc_missions',FROM} (scoped, read only): every mission of X4's list (all players'), RC.MISSIONS_AT_ONCE from
--    the FROM'th: 'n=N from=F [I:ID/OWNER:TYPE:STEP/STEPS:NAME:OBJECTIVE,...]' (OWNER the gate's slot, 0 nobody's; the
--    step and objective as the briefing and HUD give them). A continued game's missions against the save's (a mission's
--    ID is new after a load: they compare by owner, type, name and step).
X4LAN_RELEASE_CHECK={SCRIPT_OPS={rc_missions=true,rc_look=true,rc_offers=true,rc_mm=true,rc_activate=true,rc_accept=true,rc_drive=true,rc_ship=true,rc_state=true,rc_watch=true,rc_where=true,rc_body=true,rc_comm=true,rc_comm_end=true,rp_look=true,rp_goto=true,rp_field=true,rp_sound=true}}
local RC=X4LAN_RELEASE_CHECK
RC.SCOPED={rc_missions=true,rc_look=true,rc_offers=true,rc_mm=true,rc_activate=true,rc_drive=true,rc_state=true,rc_watch=true,rc_where=true,rc_body=true,rc_comm=true,rc_comm_end=true,rp_look=true,rp_sound=true}
RC.SATELLITE='eq_arg_satellite_01_macro'
RC.AUTOPILOT_KEY,RC.GET_UP_KEY=0xb3,0x115
RC.FAR=900          -- metres: an objective further away than this is flown to by the autopilot
RC.RETRY=240        -- ticks between two Shift+A while the autopilot stays off
RC.NEAR,RC.NEAR_AT=480,300   -- metres: an objective the autopilot left further than NEAR, put NEAR_AT from it
RC.LIST_MAX=10      -- entries of a list in one answer
RC.MISSIONS_AT_ONCE=3   -- missions of one rc_missions answer (one X4 log line)
RC.REPAIR_AT=12     -- metres from the repair target: the suit's repair laser reaches it there (live 25 Nov: at 40 m it did not)
-- The suit at the repair objective is placed once and then held by its own controls (the user, 28 Nov: a suit that
-- kept falling and was put back again and again). X4's "Use Spacesuit" pushes it out at 2 m/s and nothing brakes an
-- idle suit (contrib/ferrite-suit-exit: 0/-2/0 m/s for player 1, unbraked); the placement (MD <warp>) keeps that
-- velocity. So: the exit as X4 gives it for SUIT_SETTLE ticks (its push second and the controller handover at +0.5 s),
-- then X4's stop key as the player's own action (scoped, every slot alike), again every HOLD_EVERY ticks while the suit
-- still moves faster than STILL m/s (its speed from its own movement between two calls), at most STOPS times, and only
-- then the placement, once (live 28 Nov, 99ca928f: the stop a second after the placement held both suits, but a
-- second's fall below the satellite, so the beam passed under it). A test step, not product behaviour.
RC.SUIT_SETTLE=45
RC.STOP_KEY=0x7b    -- X4's stop (throttle to zero, full stop): an input action of the player's own ship or suit
RC.HOLD_EVERY=60
RC.STILL=0.3
RC.STOPS=5
local function word(v) return (tostring(v):gsub('[%s,;|%[%]/]+','_')) end
-- A mission's or component's ID as decimal digits: X4 hands Lua IDs ('ID: 1416125'), 64-bit cdata ('1416125ULL'), strings.
local function decimal(v) return tostring(v):match('(%d+)') or '0' end
RC.word,RC.decimal=word,decimal
for _,line in ipairs({'uint64_t GetActiveMissionID(void);','bool IsAutoPilotActive(void);','bool SetActiveMission(uint64_t missionid);',
  'UniverseID GetMissionIDObjectiveTarget(uint64_t,size_t);','UniverseID GetPlayerOccupiedShipID(void);'}) do pcall(ffi.cdef,line) end
function RC.owner(tools,id)
 if not (tools.gate and tools.gate.mpp_owner) then return '-' end
 local ok,o=pcall(tools.gate.mpp_owner,decimal(id))
 return ok and tostring(o) or '?'
end
-- The missions a list reader gives: {id, name, index, details} (the wrapped globals, or the stock ones the wrapper keeps).
-- GetMissionDetails(i): ID, name, description, difficulty, thread type, main type, subtype, subtype name, faction,
-- reward, reward text, briefing objectives ({step, text, failed, ...}), active briefing step, ...
function RC.list(num,details)
 local out={}
 if not (num and details) then return out end
 for i=1,tonumber(num()) or 0 do
  local d={details(i)}
  if d[1] then out[#out+1]={id=decimal(d[1]),name=tostring(d[2]),index=i,details=d} end
 end
 return out
end
function RC.stock(env)
 local stock=env.X4LAN_UI_REPLAY_STOCK or {}
 return RC.list(stock.GetNumMissions or env.GetNumMissions,stock.GetMissionDetails or env.GetMissionDetails)
end
-- The active mission's step, its steps and the HUD's objective line ('?' where X4 has none).
function RC.objective(tools,active)
 local env=tools.env
 if not active or active=='0' or active=='?' then return '-','-','-' end
 for _,m in ipairs(RC.stock(env)) do
  if m.id==active then
   local objectives,current=m.details[12],m.details[13]
   local steps=type(objectives)=='table' and #objectives or '?'
   local stock=env.X4LAN_UI_REPLAY_STOCK or {}
   local objective=stock.GetMissionObjective or env.GetMissionObjective   -- the unwrapped index's reader (K.session wraps it)
   local ok,o=pcall(function() return {objective(m.index)} end)
   local text=ok and o and o[1] and word(o[1]) or '?'
   if text=='?' and type(objectives)=='table' then
    for _,ob in ipairs(objectives) do if ob.step==current then text=word(ob.text) end end
   end
   return tostring(current or '?'),tostring(steps),text
  end
 end
 return '?','?','?'
end
function RC.target(tools,active)
 if not active or active=='0' or active=='?' then return '0' end
 local ok,t=pcall(function() return decimal(tools.C.GetMissionIDObjectiveTarget(tools.env.ConvertStringTo64Bit(active),1)) end)
 return ok and t or '?'
end
function RC.guidance(tools)
 local env=tools.env
 local ok,g=pcall(function() return env.GetActiveGuidanceMissionComponent and env.GetActiveGuidanceMissionComponent() end)
 if not ok or not g or decimal(g)=='0' then return 'none' end
 return decimal(g)
end
function RC.distance(tools,target)
 if not target or target=='0' or target=='?' then return nil end
 local ok,d=pcall(function()
  local C,env=tools.C,tools.env
  local ship=decimal(C.GetPlayerOccupiedShipID())
  if ship=='0' then return nil end
  if tostring(env.GetComponentData(env.ConvertStringToLuaID(ship),'sectorid'))~=tostring(env.GetComponentData(env.ConvertStringToLuaID(target),'sectorid')) then return nil end
  local p,q=C.GetObjectPositionInSector(env.ConvertStringTo64Bit(ship)),C.GetObjectPositionInSector(env.ConvertStringTo64Bit(target))
  return math.sqrt((q.x-p.x)^2+(q.y-p.y)^2+(q.z-p.z)^2)
 end)
 return ok and tonumber(d) or nil
end
-- Where the player's suit is in its sector (metres), nil when unknown.
local function suit_position(tools)
 local ok,p=pcall(function()
  local ship=decimal(tools.C.GetPlayerOccupiedShipID())
  if ship=='0' then return nil end
  return tools.C.GetObjectPositionInSector(tools.env.ConvertStringTo64Bit(ship))
 end)
 return ok and p and tonumber(p.x) and p or nil
end
-- The suit's speed in m/s from its own movement since the call before (d.last_pos at d.last_tick; X4 reports no
-- 'speed' for a spacesuit: live 28 Nov, every row '-'), nil on the first call and after a placement.
function RC.suit_motion(tools,d,tick)
 local p=suit_position(tools)
 local speed=nil
 if p and d.last_pos and tick>d.last_tick then
  local q=d.last_pos
  speed=math.sqrt((p.x-q.x)^2+(p.y-q.y)^2+(p.z-q.z)^2)/((tick-d.last_tick)/30)
 end
 d.last_pos,d.last_tick=p and {x=p.x,y=p.y,z=p.z} or nil,tick
 return speed
end
-- The suit's place relative to the target in the sector's axes, 'dx/dy/dz' in metres ('-' when unknown): a suit
-- below the target has dy<0.
function RC.suit_rel(tools,target)
 if not target or target=='0' or target=='?' then return '-' end
 local p=suit_position(tools)
 local ok,q=pcall(function() return tools.C.GetObjectPositionInSector(tools.env.ConvertStringTo64Bit(target)) end)
 if not p or not ok or not q or not tonumber(q.x) then return '-' end
 return string.format('%.1f/%.1f/%.1f',p.x-q.x,p.y-q.y,p.z-q.z)
end
local function capped(items)
 local out={}
 for i=1,math.min(#items,RC.LIST_MAX) do out[i]=items[i] end
 return #items..'['..table.concat(out,',')..(#items>RC.LIST_MAX and ',+' or '')..']'
end
RC.capped=capped
function RC.look(tools)
 local env,C=tools.env,tools.C
 local own=tostring(tools.own_slot or 1)
 local ok,active=pcall(function() return decimal(C.GetActiveMissionID()) end)
 active=ok and active or '?'
 local listed,names,all={},{},{}
 for _,m in ipairs(RC.list(env.GetNumMissions,env.GetMissionDetails)) do
  local owner=RC.owner(tools,m.id)
  listed[#listed+1]=m.id..'/'..owner
  if owner==own then names[#names+1]=word(m.name):sub(1,24) end
 end
 for _,m in ipairs(RC.stock(env)) do all[#all+1]=m.id..'/'..RC.owner(tools,m.id) end
 local target=RC.target(tools,active)
 local step,steps,text=RC.objective(tools,active)
 local okA,ap=pcall(function() return C.IsAutoPilotActive() and 1 or 0 end)
 local distance=RC.distance(tools,target)
 local menus={}
 for _,name in ipairs({'MapMenu','MissionOverviewMenu','MissionBriefingMenu'}) do
  local m=tools.menu and tools.menu(name)
  if m and m.shown then menus[#menus+1]=name..':'..tostring(m.infoTableMode or m.mode) end
 end
 return table.concat({'slot='..own,'active='..active..'/'..RC.owner(tools,active),'ap='..(okA and ap or '?'),'guidance='..RC.guidance(tools),
  'target='..target,'distance='..(distance and string.format('%.0f',distance) or '-'),'step='..step..'/'..steps,'listed='..capped(listed),
  'all='..capped(all),'own=['..table.concat(names,',',1,math.min(#names,4))..']','menus='..(#menus>0 and table.concat(menus,',') or '-'),
  'objective='..text:sub(1,60)},' ')
end
function RC.offers(tools,text)
 local listed,other=0,0
 local story={}
 local own=tostring(tools.own_slot or 1)
 for _,o in ipairs(tools.missions.offers()) do
  listed=listed+1
  local owner=RC.owner(tools,o.id)
  local name=word(o.name)
  if o.kind:find('plot') or (owner~='0' and owner~='-') or (text and name:find(tostring(text),1,true)) then
   story[#story+1]=owner..'/'..name:sub(1,24)
   if owner~='0' and owner~='-' and owner~=own then other=other+1 end
  end
 end
 return 'n='..listed..' story='..capped(story)..' other='..other
end
-- This slot's mission by a part of its name; without one its story: the first listed mission this slot owns that is no
-- upkeep job (GetMissionDetails' main type), for slot 1 (the stock scripts' player) also a plot mission nobody claimed.
function RC.own_mission(tools,text)
 local own=tostring(tools.own_slot or 1)
 local fallback
 for _,m in ipairs(RC.list(tools.env.GetNumMissions,tools.env.GetMissionDetails)) do
  local owner=RC.owner(tools,m.id)
  local kind=tostring(m.details[6])
  if text and text~='' then
   if word(m.name):find(tostring(text),1,true) then return m end
  elseif kind~='upkeep' then
   if owner==own then return m end
   if own=='1' and owner=='0' and kind=='plot' then fallback=fallback or m end
  end
 end
 return fallback
end
function RC.activate(tools,text)
 local m=RC.own_mission(tools,text)
 if not m then return 'no_mission' end
 local active=decimal(tools.C.GetActiveMissionID())
 if active==m.id then return 'active '..m.id end
 RC.activated=RC.activated or {}
 if RC.activated[m.id] then return 'asked '..m.id..' active='..active end
 RC.activated[m.id]=true
 tools.C.SetActiveMission(tools.env.ConvertStringTo64Bit(m.id))
 return 'set '..m.id..' '..word(m.name):sub(1,40)
end
-- Only an offer of this player's or nobody's: the lists show every player's offers (offers stay the session's), and a
-- story copy's offer belongs to its player.
function RC.accept(tools,text)
 RC.accepted=RC.accepted or {}
 local own=tostring(tools.own_slot or 1)
 for _,o in ipairs(tools.missions.offers()) do
  local name=word(o.name)
  local owner=RC.owner(tools,o.id)
  if name:find(tostring(text),1,true) and (owner==own or owner=='0' or owner=='-') then
   if RC.accepted[o.id] then return 'accepted_before '..o.id end
   if not o.actor then return 'talk '..name end
   RC.accepted[o.id]=true
   tools.env.SignalObject(o.actor,'accept',tools.env.ConvertStringToLuaID(o.id))
   return 'accepted '..o.id..' '..o.kind..' '..o.faction..' '..name
  end
 end
 return nil   -- nothing yet: no row
end
function RC.mm(tools,what)
 if what=='close' then
  local m=tools.menu('MapMenu')
  if not m then return 'no_menu' end
  tools.env.Helper.closeMenu(m,'close')
  if type(m.cleanup)=='function' then m.cleanup() end
  return 'closed'
 end
 tools.env.OpenMenu('MapMenu',{0,0,true,nil,nil,'mission'},nil)
 return 'opened'
end
-- The cadet's first chapter, one step per call (state RC.d, this client's). Phases: fly (Shift+A to the objective),
-- deploy (the satellite launched once at the deploy objective), suit (get up, out in the suit, near the satellite, the
-- repair laser on it), done (the mission is no longer the chapter's).
-- {tick,'rc_watch',A,B,{ox,oy,oz}[,{lx,ly,lz}]} (scoped; test only, a film's watcher: the satellite takes of 29 Nov): this
-- player's ship (one that does not fly its own chapter) held by X4's stop key, then, once slot A's and slot B's repair
-- targets are known (each one's mission whose objective is the repair: their satellites), put ONCE at the midpoint of
-- the two plus the offset (metres, the zone's axes; default 0/120/-280: behind and above the suits, which sit on the
-- -z side of their satellites), looking at the midpoint (MD MtGotoLook), and never again ('did=held'). One row per
-- call: what it found and did, and the spot. A=B: one slot's target. {lx,ly,lz}: the look-at point (and the spot with
-- it) moved that far off the midpoint (e.g. 0/0/-6: halfway between a satellite and its repairing suit, 12 m before it).
RC.WATCH_OFFSET={0,120,-280}
function RC.watch_target(tools,slot)
 for _,m in ipairs(RC.stock(tools.env)) do
  if RC.owner(tools,m.id)==tostring(slot) then
   local _,_,objective=RC.objective(tools,m.id)
   if tostring(objective):lower():find('repair',1,true) then
    local t=RC.target(tools,m.id)
    if t~='0' and t~='?' then return t end
   end
  end
 end
 return nil
end
function RC.watch(tools,a,b,offset,tick,look)
 local w=RC.w or {}
 RC.w=w
 local C,env,gate=tools.C,tools.env,tools.gate
 if w.placed then
  -- where the ship is now, and how far from the spot it was put at (29 Nov: a placement the MD did not carry out shows)
  local p=suit_position(tools)
  if not p or not w.spot then return 'did=held placed='..w.placed end
  return string.format('did=held placed=%d at=%.0f/%.0f/%.0f off=%.0f',w.placed,p.x,p.y,p.z,
   math.sqrt((p.x-w.spot[1])^2+(p.y-w.spot[2])^2+(p.z-w.spot[3])^2))
 end
 if not w.stopped then
  w.stopped=tick
  gate.pilot_stock_inject('action',RC.STOP_KEY,0)
  return 'did=stop'
 end
 local ta,tb=RC.watch_target(tools,a),RC.watch_target(tools,b)
 if not (ta and tb) then return 'did=wait a='..tostring(ta)..' b='..tostring(tb) end
 local ok,pa,pb=pcall(function()
  return C.GetObjectPositionInSector(env.ConvertStringTo64Bit(ta)),C.GetObjectPositionInSector(env.ConvertStringTo64Bit(tb))
 end)
 if not ok or not pa or not pb or not tonumber(pa.x) or not tonumber(pb.x) then return 'did=wait positions a='..ta..' b='..tb end
 local o=type(offset)=='table' and offset or RC.WATCH_OFFSET
 local ox,oy,oz=tonumber(o[1]) or 0,tonumber(o[2]) or 0,tonumber(o[3]) or 0
 local mx,my,mz=(pa.x+pb.x)/2,(pa.y+pb.y)/2,(pa.z+pb.z)/2
 if type(look)=='table' then          -- the look-at point off the midpoint (a side view of a suit and its target)
  mx,my,mz=mx+(tonumber(look[1]) or 0),my+(tonumber(look[2]) or 0),mz+(tonumber(look[3]) or 0)
 end
 w.placed,w.spot=tick,{mx+ox,my+oy,mz+oz}
 env.SignalObject(env.ConvertStringTo64Bit(tostring(C.GetPlayerGalaxyID())),'x4lan_goto_look',env.ConvertStringToLuaID(ta),
  {mx+ox-pa.x,my+oy-pa.y,mz+oz-pa.z,mx-pa.x,my-pa.y,mz-pa.z})
 return string.format('did=place a=%s b=%s pa=%.0f/%.0f/%.0f pb=%.0f/%.0f/%.0f mid=%.0f/%.0f/%.0f spot=%.0f/%.0f/%.0f apart=%.0f',
  ta,tb,pa.x,pa.y,pa.z,pb.x,pb.y,pb.z,mx,my,mz,mx+ox,my+oy,mz+oz,math.sqrt((pa.x-pb.x)^2+(pa.y-pb.y)^2+(pa.z-pb.z)^2))
end
-- {tick,'rc_body'} (test only, read only): the physics bodies of the active mission's target and of this player's ship
-- as X4 keeps them (gate.body_look: scene, anchor zone, body; "none" for a record that is not there). A beam that fires
-- at an object without a body passes through it: 4 Dec, the suits' repair lasers after a continue left the satellites'
-- hull at 20 % (as player 2's guns at a mine without a body, 17 Nov).
function RC.body(tools)
 local C=tools.C
 if not tools.gate.body_look then return 'body_look=none' end
 local function n(v) return tonumber((tostring(v):gsub('ULL$',''))) end
 local target=RC.target(tools,decimal(C.GetActiveMissionID()))
 local t,ship=n(target),n(C.GetPlayerOccupiedShipID())
 return 'target='..tostring(target)..' t['..tostring(t and t>0 and tools.gate.body_look(t) or '-')..'] ship['..
  tostring(ship and ship>0 and tools.gate.body_look(ship) or '-')..']'
end
function RC.drive(tools,text,tick,not_before)
 local d=RC.d or {phase='fly',ap_at=-1e9,step_at=0,fired=false}
 RC.d=d
 local C,env,gate=tools.C,tools.env,tools.gate
 local m=RC.own_mission(tools,text)
 if not m then return 'phase='..d.phase..' no_mission' end
 local active=decimal(C.GetActiveMissionID())
 if active~=m.id then return 'phase='..d.phase..' activate '..RC.activate(tools,text) end
 local target=RC.target(tools,active)
 local step,steps,objective=RC.objective(tools,active)
 local distance=RC.distance(tools,target)
 local ap=C.IsAutoPilotActive()
 local lower=objective:lower()
 local out='phase='..d.phase..' step='..tostring(step)..'/'..tostring(steps)..' objective='..objective:sub(1,48)..' target='..target..
  ' distance='..(distance and string.format('%.0f',distance) or '-')..' ap='..tostring(ap)
 if lower:find('deploy') or lower:find('satellit') and lower:find('place') then
  if not d.launched then
   d.launched=true
   C.LaunchSatellite(tools.slot_id(tools.own_slot),RC.SATELLITE)
   return out..' did=launch'
  end
  return out..' did=wait_deploy'
 end
 if lower:find('repair') then
  d.phase='suit'
  local suit=C.IsComponentClass(C.GetPlayerOccupiedShipID(),'spacesuit')
  if not suit and not d.ship then d.ship=tostring(C.GetPlayerOccupiedShipID()) end   -- the ship it leaves (rc_ship)
  if not suit then
   if not d.got_up and not_before and tick<not_before then return out..' did=wait_until '..not_before end
   if not d.got_up then d.got_up=tick;gate.pilot_stock_inject('action',RC.GET_UP_KEY,0);return out..' did=get_up' end
   if tick-d.got_up<90 then return out..' did=wait_up' end
   if not d.out then
    d.out=tick
    local ok,why=pcall(function() local t=tools.suit_target();C.TransportPlayerToTarget(t) end)
    return out..' did=suit_out '..tostring(ok)..(ok and '' or ' '..tostring(why))
   end
   return out..' did=wait_suit'
  end
  d.in_suit=d.in_suit or tick
  local speed=RC.suit_motion(tools,d,tick)
  out=out..' speed='..(speed and string.format('%.2f',speed) or '-')..' rel='..RC.suit_rel(tools,target)
  if not d.placed and target~='0' and target~='?' then
   if tick-d.in_suit<RC.SUIT_SETTLE then return out..' did=wait_settle' end   -- the exit as X4 gives it
   -- the suit's own controls first, the placement once it is at rest: the placement keeps the suit's velocity, and a
   -- stop after it (live 28 Nov, 99ca928f) left both suits a second's fall (2 m) below the satellite, the beam under it
   if not d.stopped then
    d.stopped,d.stops=tick,1
    gate.pilot_stock_inject('action',RC.STOP_KEY,0)
    return out..' did=stop'
   end
   if (not speed or speed>RC.STILL) and d.stops<RC.STOPS then
    if tick-d.stopped<RC.HOLD_EVERY then return out..' did=wait_still' end
    d.stopped,d.stops=tick,d.stops+1
    gate.pilot_stock_inject('action',RC.STOP_KEY,0)
    return out..' did=stop_again'
   end
   d.placed,d.last_pos=tick,nil            -- (the warp's jump is no motion)
   env.SignalObject(env.ConvertStringTo64Bit(tostring(C.GetPlayerGalaxyID())),'x4lan_goto',env.ConvertStringToLuaID(target),RC.REPAIR_AT)
   return out..' did=place'
  end
  if d.placed and tick-d.placed>=60 and not d.fired then
   d.fired=tick
   C.SetSofttarget(env.ConvertStringTo64Bit(target),'')
   -- a manual aim at the target straight ahead (the placement looks at it): the suit's laser has no aim assist
   gate.pilot_aim_script(1,0,0,RC.REPAIR_AT,1)
   return out..' did=fire'
  end
  if speed and speed>RC.STILL and d.stops<RC.STOPS and tick-d.stopped>=RC.HOLD_EVERY then
   d.stopped,d.stops=tick,d.stops+1
   gate.pilot_stock_inject('action',RC.STOP_KEY,0)
   return out..' did=stop_again'
  end
  return out..' did=repairing'
 end
 if d.fired then d.fired=false;gate.pilot_aim_script(0,0,0,1000,0);return out..' did=cease_fire' end
 if d.phase=='suit' then d.phase='done';return out..' did=chapter_done' end
 -- an objective the autopilot left just out of the step's reach (live 25 Nov, three players on one cadet start: it
 -- stopped 541..761 m from the wingmates, and that step goes on inside about 500 m): after RETRY ticks without getting
 -- closer the ship is put NEAR_AT metres from it, looking at it (the test placement MtGoto, as for the suit)
 if not ap and distance and distance>RC.NEAR and distance<=RC.FAR and target~='0' and target~='?' then
  if not d.still or distance<d.still_d-5 then d.still,d.still_d=tick,distance
  elseif tick-d.still>=RC.RETRY then
   d.still=tick
   env.SignalObject(env.ConvertStringTo64Bit(tostring(C.GetPlayerGalaxyID())),'x4lan_goto',env.ConvertStringToLuaID(target),RC.NEAR_AT)
   return out..' did=place_near'
  end
 end
 if not ap and (distance==nil or distance>RC.FAR) and tick-d.ap_at>=RC.RETRY then
  d.ap_at=tick
  return out..' did=shift_a '..tostring(gate.pilot_stock_local('action',RC.AUTOPILOT_KEY,0))
 end
 return out..' did=fly'
end
-- The ship the driver's player left for the spacesuit, as it is now: speed, position in the sector, its pilot's AI
-- command, its order queue (count, current, the first two orders' definition and state) and the player's flight
-- assist and autopilot ({tick,'rc_ship'}; 'ship=none' before the get-up).
function RC.ship_state(tools)
 local d=RC.d
 if not d or not d.ship or d.ship=='0' then return 'ship=none' end
 if not RC.ship_declared then
  RC.ship_declared=true
  if not pcall(ffi.typeof,'Order3') then
   pcall(ffi.cdef,[[typedef struct { size_t queueidx; const char *state,*statename,*orderdef; size_t actualparams;
    bool enabled,isinfinite,issyncpointreached,istemporder,isoverride,ispriority; } Order3;]])
  end
  for _,line in ipairs({'uint32_t GetNumOrders(UniverseID);','uint32_t GetOrders3(Order3*,uint32_t,UniverseID);',
    'size_t GetOrderQueueCurrentIdx(UniverseID);','bool IsFlightAssistActive(void);','bool IsAutoPilotActive(void);'}) do pcall(ffi.cdef,line) end
 end
 local C,env=tools.C,tools.env
 local ship=env.ConvertStringToLuaID(d.ship)
 local id=env.ConvertStringTo64Bit(d.ship)
 local parts={'ship='..d.ship}
 local function add(name,f)
  local ok,v=pcall(f)
  parts[#parts+1]=name..'='..(ok and tostring(v) or 'err'):gsub('%s+','_')
 end
 add('speed',function() return string.format('%.2f',tonumber(env.GetComponentData(ship,'speed')) or -1) end)
 add('pos',function() local q=C.GetObjectPositionInSector(id);return string.format('%.1f,%.1f,%.1f',q.x,q.y,q.z) end)
 add('ai',function()
  local pilot=env.GetComponentData(ship,'assignedpilot')
  if not pilot then return 'nopilot' end
  local command,action=env.GetComponentData(pilot,'aicommand','aicommandaction')
  return tostring(command)..'/'..tostring(action)
 end)
 add('orders',function()
  local n=tonumber(C.GetNumOrders(id)) or 0
  local text=tostring(n)
  if n>0 and pcall(ffi.typeof,'Order3') then
   local buf=ffi.new('Order3[?]',n)
   local got=tonumber(C.GetOrders3(buf,n,id)) or 0
   text=text..'/cur'..tostring(tonumber(C.GetOrderQueueCurrentIdx(id)))
   for i=0,math.min(got,2)-1 do
    text=text..'/'..ffi.string(buf[i].orderdef or '?')..':'..ffi.string(buf[i].state or '?')..(buf[i].enabled and '' or ':off')
   end
  end
  return text
 end)
 add('fa',function() return C.IsFlightAssistActive() and 1 or 0 end)
 add('ap',function() return C.IsAutoPilotActive() and 1 or 0 end)
 return table.concat(parts,' ')
end
-- {tick,'rp_look',STAGE,PART} (scoped, read only; the differential render test, tools/dev/render_parity.py): what this
-- client's own view holds at a spot of the test, as counters of X4's own render statistics (gate.render_stats,
-- diagnostics/census/render_stats.h: words since X4's start, so two readings give a rate). PART 0: 'stage=S place=SHIP|foot
-- pos=X,Y,Z rot=YAW,PITCH,ROLL sector=MACRO a=<words 0..37>'; PART 1: 'stage=S b=<words 38..74>' (two rows: one answer
-- stays under X4's log line). pos and rot are this player's ship in its sector (metres, degrees), or its walking entity's;
-- 'a=-' without the gate's answer (another build, an older DLL).
RC.RENDER_SPLIT=38
-- {tick,'rp_sound',STAGE} (scoped, read only; render_parity's audio rows): the voices X4 plays on this client now, as its
-- own last sound update left them (gate.sound_census, diagnostics/census/sound_census.h): 'stage=S n=.. play=.. s2=.. s3=.. bad=..
-- cls=<class volumes> v=<entries>', an entry per playing voice, loudest first (RC.SOUND_MAX):
-- name:dim:mode:flags:emitter:gain:att:vol:var:fade:filter:p:eff:d, p the distance OpenAL places it at (metres from the
-- listener), eff its gain with X4's distance curve, d the emitter's distance in metres from this player's own ship (on
-- foot: its walking entity; X4's GetDistanceBetween; -1 none). 'v=-' without the gate's answer.
RC.SOUND_MAX=24
function RC.render_sound(tools,stage)
 local C,env,gate=tools.C,tools.env,tools.gate
 local label='stage='..tostring(stage or '-'):gsub('[^%w_%-]','_')
 local ok,census=pcall(function() return gate.sound_census and gate.sound_census(RC.SOUND_MAX) end)
 if not ok or type(census)~='string' then return label..' v=-' end
 if not RC.sound_declared then
  RC.sound_declared=true
  if ffi then for _,line in ipairs({'float GetDistanceBetween(UniverseID component1id, UniverseID component2id);','UniverseID GetPlayerID(void);'}) do pcall(ffi.cdef,line) end end
 end
 local me=decimal(C.GetPlayerOccupiedShipID())
 if me=='0' then pcall(function() me=decimal(C.GetPlayerID()) end) end
 local mine=env.ConvertStringTo64Bit(me)
 local head,list=census:match('^(.-) v=(.*)$')
 if not head then return label..' '..census end
 local out={}
 for entry in (list or ''):gmatch('[^;]+') do
  local emitter=entry:match('^[^:]*:[^:]*:[^:]*:[^:]*:(%x+):')
  local d=-1
  local id=emitter and tonumber(emitter,16)
  if id and id>0 then
   pcall(function() d=tonumber(C.GetDistanceBetween(env.ConvertStringTo64Bit(tostring(id)),mine)) or -1 end)
  end
  out[#out+1]=entry..':'..string.format('%.0f',d)
 end
 return label..' '..head..' v='..table.concat(out,';')
end
-- {tick,'rp_goto',SAVED,{sx,sy,sz},{lx,ly,lz}} (a test placement, as goto_obj): this player's ship at the spot sx,sy,sz
-- metres from the saved object, looking at the point lx,ly,lz from it, both in the axes of the object's zone (MD
-- MtGotoLook, the signal of rc_watch); the same spot and pose for whichever player the plan is.
-- {tick,'rp_field',SLOT,METRES,STAGE} (canonical, read only: in every client's plan at the same tick, MD RenderField):
-- the asteroids within METRES of that slot's ship and within a tenth of it; row RP_FIELD.
K.CANONICAL.rp_field=true
function RC.render_goto(tools,saved,spot,look)
 local env,C=tools.env,tools.C
 local s,l=spot or {},look or {}
 local at={tonumber(s[1]) or 0,tonumber(s[2]) or 0,tonumber(s[3]) or 0,tonumber(l[1]) or 0,tonumber(l[2]) or 0,tonumber(l[3]) or 0}
 env.SignalObject(env.ConvertStringTo64Bit(tostring(C.GetPlayerGalaxyID())),'x4lan_goto_look',tools.saved_lua(saved),at)
 return 'goto '..tostring(saved)..' '..table.concat(at,',')
end
function RC.render_look(tools,stage,part)
 local C,env,gate=tools.C,tools.env,tools.gate
 local function words(first,count)
  local ok,v=pcall(function() return gate.render_stats and gate.render_stats(first,count) end)
  return ok and v or '-'
 end
 local label='stage='..tostring(stage or '-'):gsub('[^%w_%-]','_')
 if tonumber(part)==1 then return label..' b='..tostring(words(RC.RENDER_SPLIT,75-RC.RENDER_SPLIT)) end
 local parts={label}
 local ship=decimal(C.GetPlayerOccupiedShipID())
 local who,kind=ship,'ship'
 if ship=='0' then
  kind='foot'
  pcall(function() who=decimal(C.GetPlayerID()) end)
 end
 parts[#parts+1]='place='..kind
 pcall(function()
  local q=C.GetObjectPositionInSector(env.ConvertStringTo64Bit(who))
  parts[#parts+1]=string.format('pos=%.1f,%.1f,%.1f rot=%.2f,%.2f,%.2f',q.x,q.y,q.z,math.deg(q.yaw),math.deg(q.pitch),math.deg(q.roll))
 end)
 pcall(function()
  local lua=env.ConvertStringToLuaID(who)
  local sector=env.GetContextByClass(lua,'sector',false)
  parts[#parts+1]='sector='..tostring(sector and env.GetComponentData(sector,'macro'))
 end)
 parts[#parts+1]='a='..tostring(words(0,RC.RENDER_SPLIT))
 return table.concat(parts,' ')
end
function RC.state(tools)
 if not RC.state_declared then
  RC.state_declared=true
  for _,line in ipairs({'bool IsTargetInPlayerWeaponRange(const UniverseID componentid);','float GetDistanceBetween(UniverseID component1id, UniverseID component2id);',
    'uint32_t GetActivePrimaryWeaponGroup();','uint32_t GetDefensibleActiveWeaponGroup(UniverseID defensibleid, bool primary);','size_t GetNumPrimaryWeapons();',
    'typedef struct { UniverseID softtargetID; const char* softtargetConnectionName; uint32_t messageID; } SofttargetDetails2;',
    'SofttargetDetails2 GetSofttarget2(void);'}) do pcall(ffi.cdef,line) end
 end
 local C,env=tools.C,tools.env
 local parts={}
 local function add(name,f)
  local ok,v=pcall(f)
  parts[#parts+1]=name..'='..(ok and tostring(v) or 'err'):gsub('%s+','_')
 end
 local ship=decimal(C.GetPlayerOccupiedShipID())
 local active=decimal(C.GetActiveMissionID())
 local target=RC.target(tools,active)
 local soft='0'
 pcall(function() soft=decimal(C.GetSofttarget2().softtargetID) end)
 local function id(v) return env.ConvertStringTo64Bit(v) end
 local function distance(v) return (v=='0' or v=='?' or ship=='0') and '-' or string.format('%.0f',C.GetDistanceBetween(id(ship),id(v))) end
 local function pos(v) if v=='0' then return '-' end local q=C.GetObjectPositionInSector(id(v));return string.format('%.0f,%.0f,%.0f',q.x,q.y,q.z) end
 add('ap',function() return C.IsAutoPilotActive() and 1 or 0 end)
 parts[#parts+1]='active='..active
 parts[#parts+1]='target='..target
 add('td',function() return distance(target) end)
 parts[#parts+1]='soft='..soft
 add('sd',function() return distance(soft) end)
 add('in_range',function() return soft~='0' and C.IsTargetInPlayerWeaponRange(id(soft)) end)
 add('pos',function() return pos(ship) end)
 add('group',function() return tostring(C.GetActivePrimaryWeaponGroup())..'/'..(ship=='0' and '-' or tostring(C.GetDefensibleActiveWeaponGroup(id(ship),true))) end)
 add('primary',function() return tostring(tonumber(C.GetNumPrimaryWeapons())) end)
 add('th',function() return target=='0' and '-' or tostring(env.GetComponentData(env.ConvertStringToLuaID(target),'hullpercent')) end)
 return table.concat(parts,' ')
end
function RC.missions(tools,from)
 from=math.max(1,math.floor(tonumber(from) or 1))
 local env=tools.env
 local stock=env.X4LAN_UI_REPLAY_STOCK or {}
 local objective=stock.GetMissionObjective or env.GetMissionObjective
 local list=RC.stock(env)
 local out={}
 for i=from,math.min(#list,from+RC.MISSIONS_AT_ONCE-1) do
  local m=list[i]
  local objectives,current=m.details[12],m.details[13]
  local ok,text=pcall(function() return (objective(m.index)) end)
  text=ok and text and text~='' and word(text) or '-'
  if text=='-' and type(objectives)=='table' then
   for _,ob in ipairs(objectives) do if ob.step==current then text=word(ob.text) end end
  end
  local function part(v,n) return (word(v):gsub(':','_'):sub(1,n)) end
  out[#out+1]=i..':'..m.id..'/'..RC.owner(tools,m.id)..':'..part(m.details[6] or '-',16)..':'..tostring(current or '-')..'/'..
   (type(objectives)=='table' and #objectives or '-')..':'..part(m.name,20)..':'..part(text,40)
 end
 return 'n='..#list..' from='..from..' ['..table.concat(out,',')..']'
end
function RC.where(tools)
 local C,env=tools.C,tools.env
 pcall(ffi.cdef,'bool IsKnownToPlayer(UniverseID componentid);')
 local ship=decimal(C.GetPlayerOccupiedShipID())
 if ship=='0' then return 'sector=none known=- owner=- ship=0' end
 local sector=env.GetComponentData(env.ConvertStringToLuaID(ship),'sectorid')
 if not sector then return 'sector=none known=- owner=- ship=1' end
 local macro,owner=env.GetComponentData(sector,'macro','owner')
 local known=C.IsKnownToPlayer(env.ConvertStringTo64Bit(tostring(sector)))
 return 'sector='..word(macro)..' known='..(known and '1' or '0')..' owner='..word(owner)..' ship=1'
end
function RC.comm(tools)
 local C,env=tools.C,tools.env
 local target=RC.target(tools,decimal(C.GetActiveMissionID()))
 if target=='0' or target=='?' then return 'no_target' end
 local ship=env.ConvertStringToLuaID(target)
 local pilot=env.GetComponentData(ship,'pilot')
 if not pilot or decimal(pilot)=='0' then return 'no_pilot ship='..target end
 env.StartConversationFromMenu('default',pilot,ship)   -- the ship as a Lua ID, as Helper.convertComponentIDs gives buttonComm's
 return 'comm ship='..target..' pilot='..decimal(pilot)
end
function RC.script_call(e,tools)
 local op=e[2]
 if op=='rc_look' then return function() return RC.look(tools) end end
 if op=='rc_missions' then return function() return RC.missions(tools,e[3]) end end
 if op=='rc_offers' then return function() return RC.offers(tools,e[3]) end end
 if op=='rc_mm' then return function() return RC.mm(tools,e[3]) end end
 if op=='rc_activate' then return function() return RC.activate(tools,e[3]) end end
 if op=='rc_accept' then return function() return RC.accept(tools,e[3]) end end
 if op=='rc_drive' then return function(S) return RC.drive(tools,e[3],S and S.tick or 0,tonumber(e[4])) end end
 if op=='rc_watch' then return function(S) return RC.watch(tools,e[3],e[4],e[5],S and S.tick or 0,e[6]) end end
 if op=='rc_ship' then return function() return RC.ship_state(tools) end end
 if op=='rc_state' then return function() return RC.state(tools) end end
 if op=='rc_where' then return function() return RC.where(tools) end end
 if op=='rc_body' then return function() return RC.body(tools) end end
 if op=='rc_comm' then return function() return RC.comm(tools) end end
 if op=='rc_comm_end' then return function() tools.env.CancelConversation();return 'cancelled' end end
 if op=='rp_look' then return function() return RC.render_look(tools,e[3],e[4]) end end
if op=='rp_sound' then return function() return RC.render_sound(tools,e[3]) end end
 if op=='rp_goto' then return function() return RC.render_goto(tools,e[3],e[4],e[5]) end end
 if op=='rp_field' then return function()
  tools.env.AddUITriggeredEvent('X4LAN_UiReplay','RenderField',{ship=tools.slot_lua(e[3]),slot=e[3],m=tonumber(e[4]) or 20000,stage=tostring(e[5] or '-')})
  return 'lua' end end
 error('unknown release check op '..tostring(op))
end

-- ---------------------------------------------------------------------------------------------------------------------
-- Menu latency (native_gate_ui_menu_catchup, a session default; the 0.26.3 playtest of 7 Dec: the menus were slow to
-- answer, and a ware chosen in a popup was slow to show). A menu's world-changing call is an input of this client's slot:
-- every client makes it at the apply tick, the input delay D after the click (K.session's wrappers). The stock menus read
-- the world back right after the call and draw it; in a session that read is the world from before the click, and most
-- panels are not drawn again until something else asks: the map's ship information and behaviour pages never by
-- themselves, its object list every 2 s. So a click showed its result only at the player's next click (the friend's game:
-- a mining routine chosen twice, its ware basket shown late). Measured live with tools/dev/action_tests.py menulat
-- (docs/PLAYERS.md "Menu latency"). Here, on each client for its own player's clicks only, display only: nothing of it
-- reaches the game, the inputs or the digest.
--  catch-up  when a record of this client's own slot has run at its apply (applied or refused), the open menus that show
--            the world are drawn again in that frame by their own refresh: the map's left panel (refreshIF, taken in its
--            own onUpdate, never while a slider or drop-down of it is held: noupdate), its right panel (refreshInfoFrame2),
--            the dock menu (its refresh). An event of the events family (SignalObject: a mission's accept) reaches MD at
--            its apply and what MD makes shows a moment later: drawn again M.AGAIN ticks after too.
--  the plan  the behaviour page: a new default behaviour (buttonNewOrder with default) makes the planned order; the stock
--            page reads it back at once and, finding none yet, leaves its planning mode, so the choice was lost from view.
--            The page's planning mode is set again once the page reads the planned order (its creation landed). Where the
--            orders page module K.order_page is armed (contrib/ferrite-orderbtn), it owns this and keeps the planning page
--            during the delay itself; this part then stands aside.
--  params    an order parameter a person chose (SetOrderParam, RemoveOrderListParam on a ware or a ware list) shows at the
--            click: until its record has run here, GetOrderParams answers this client's menus (a local phase of its UI)
--            with the chosen value laid over the world's. The record's apply ends it, applied or refused, and the
--            catch-up draws the world's value: a refused choice is corrected in view. Anything else waits for its apply.
-- What stays: the world change itself shows D steps after the click on the clicking client, as on every other client at
-- the same step; the chosen ware and the menus' own state (tabs, selections, popups) show at once.
X4LAN_UI_MENUS={}
local M=X4LAN_UI_MENUS
M.AGAIN=15            -- ticks: a second draw after an events-family record (MD's own reaction)
M.PARAM_KEEP=10       -- seconds: a chosen value whose record never ran here (a dropped queue) stops being shown
M.PLAN_KEEP=10        -- seconds the behaviour page waits for its planned order
M.LANDED_MAX=32
M.WAIT_KEEP=10        -- seconds a page waits for its own call before it is drawn anyway
-- The other stock menus that read the world back after their own calls (a sweep of 9.00's menus, 7 Dec) and how each is
-- drawn again: 'field' = their own refresh field, which their onUpdate takes (the dock menu, research, diplomacy,
-- terraforming; the player information: rules, accounts, standing orders, themes, personnel, inventory); a function name =
-- called after their own onUpdate (crafting). The player information's redraw is its own field since 9 Dec: called from
-- a frame of ours, its inventory page's OnlineGetUserItems was refused by X4 (a restricted function checks every frame:
-- X4LAN_UI_REPLAY_CORE.RESTRICTED) and the menu failed. The map has its own part (wrap_map).
M.CATCHUP={DockedMenu='field',ResearchMenu='field',DiplomacyMenu='field',TerraformingMenu='field',PlayerInfoMenu='field',
 StationConfigurationMenu='field',CraftingMenu='refreshInfoFrame'}
M.STATUS_EVERY=1800
-- The player information's Global Orders rule pages (a trade rule, a blacklist, a fight rule): the stock page keeps a
-- person's edits in its edited copy, but the name and the default boxes reach its redraw only once an edit of the lists
-- (whitelist, factions, sectors) has put that copy into empireData.mode[4]; a redraw draws the page from the rule again
-- otherwise. X4 draws such a page again only at the person's own clicks; the catch-up draws it when a record of this
-- client has run, which may fall between a ticked default box and its Confirm (the box was lost). Before the catch-up's
-- redraw, edits not yet in mode[4] are put there (the stock page's own check of changes decides), so they stay.
M.RULE_PAGES={traderule={'editedTradeRule','buttonTradeRuleCheckChanges'},blacklist={'editedBlacklist','buttonBlacklistCheckChanges'},
 fightrule={'editedFightRule','buttonFightRuleCheckChanges'}}
function M.keep_edits(menu)
 local d=type(menu)=='table' and menu.empireData
 local m=type(d)=='table' and d.mode
 if type(m)~='table' or m[1]~='empire_list' or m[4]~=nil then return false end
 local page=M.RULE_PAGES[m[2]]
 if not page then return false end
 local edited,check=menu[page[1]],menu[page[2]]
 if type(edited)~='table' or edited==m[3] or type(check)~='function' then return false end
 local ok,changed=pcall(check)
 if not (ok and changed) then return false end
 m[4]=edited
 return true
end
-- An object's runtime ID as decimal digits, from a number, a 64-bit cdata, a Lua ID or a string; nil for anything else.
function M.id_text(env,x)
 local kind=type(x)
 if kind=='number' then return string.format('%.0f',x) end
 if kind=='string' then
  if x:match('^%d+$') then return x end
  local ok,v=pcall(env.ConvertStringTo64Bit,x)
  x,kind=ok and v or nil,ok and type(v) or 'nil'
  if kind=='number' then return string.format('%.0f',x) end
 end
 local ok,v=true,x
 if kind~='cdata' then ok,v=pcall(env.ConvertIDTo64Bit,x) end
 if not ok or v==nil then return nil end
 if type(v)=='number' then return string.format('%.0f',v) end
 local text=(tostring(v):gsub('ULL$',''))
 return text:match('^%d+$') and text or nil
end
-- The parameters whose chosen value is shown at the click: a ware, a list of wares (the behaviours' ware baskets).
function M.predictable(prm)
 if type(prm)~='table' then return false end
 if prm.type=='ware' then return true end
 return prm.type=='list' and type(prm.inputparams)=='table' and prm.inputparams.type=='ware'
end
-- One chosen value laid over a parameter of GetOrderParams' answer, as the call will set it (X4's list semantics: a set
-- without an index appends, with one replaces; a remove takes that entry out).
function M.lay(prm,e)
 if prm.type=='list' then
  if type(prm.value)~='table' then prm.value={} end
  if e.remove then
   if e.index and prm.value[e.index]~=nil then table.remove(prm.value,e.index) end
  elseif e.index then prm.value[e.index]=e.value
  else prm.value[#prm.value+1]=e.value end
 elseif not e.remove then prm.value=e.value end
end
-- Lays the live chosen values of one object's order over a GetOrderParams answer; returns how many.
function M.lay_over(pending,params,o,order)
 local n=0
 for _,e in ipairs(pending) do
  if e.o==o and e.order==order and e.param and M.predictable(params[e.param]) and (e.remove or type(e.value)=='string') then
   M.lay(params[e.param],e)
   n=n+1
  end
 end
 return n
end
-- p: env (the menus' globals), gate, log, menus() (Menus), own_slot, catchup (true: on), replaying() (the apply runs),
-- page_owner() (true: the orders page module K.order_page is armed and keeps the behaviour page's planning mode itself;
-- the plan part here then stands aside: one mechanism per job), present(on) and local_mark(0|1) (a page's own functions
-- run as a person's click: U.wait).
function M.session(p)
 local env,gate,log=p.env,p.gate,p.log
 local own=p.own_slot or 1
 local U={on=p.catchup and true or false,own_applied=0,landed={},pending={},draws=0,docked_draws=0,shown=0,plans=0,replans=0,
  sent=0,expired=0,errors=0,status_at=0,waits={},waited=0,ask={}}
 local function now() return env.GetCurRealTime and env.GetCurRealTime() or 0 end
 local function menu_of(name)
  for _,m in ipairs(p.menus and p.menus() or {}) do if type(m)=='table' and m.name==name then return m end end
 end
 U.menu_of=menu_of
 local wrap_map   -- below: the map's catch-up draw (the waits ask it too)
 -- S.apply: each record of a batch, every slot's; this client's own slot's are what its menus wait for.
 local function wait_landed(slot,op,ok,w,tick)
  for _,x in ipairs(U.waits) do
   if x.state=='sent' and tick>x.tick and (slot==own or x.any) then
    local hit
    if type(x.landed)=='function' then local okm,v=pcall(x.landed,w,op,ok,tick,slot);hit=okm and v
    else hit=(x.landed==nil or w:find(x.landed)~=nil) and (x.key==nil or w:find(x.key,1,true)~=nil) end
    if hit then x.state,x.landed_at,x.ok,x.slot=x.after and 'landed' or 'drawn',tick,ok,slot end
   end
  end
 end
 function U.applied(slot,op,ok,what,tick)
  if slot~=own then
   if #U.waits>0 then wait_landed(slot,op,ok,tostring(what),tick) end   -- a wait for any player's call (any=true)
   return
  end
  local w=tostring(what)
  -- the oldest chosen value is this record's (its apply ran here, applied or refused); other calls of the queue ops (the
  -- planning copy's parameters) are not chosen values
  if (op==K.OP_QUEUE_PARAM or op==K.OP_QUEUE_LIST) and U.pending[1] and (not ok or w:find('^SetOrderParam') or w:find('^RemoveOrderListParam')) then
   table.remove(U.pending,1)
  end
  if w:find('^AddUITriggeredEvent') or w:find('^known ') then return end
  U.own_applied=U.own_applied+1
  U.landed[#U.landed+1]={tick=tick,what=w,ok=ok}
  if #U.landed>M.LANDED_MAX then table.remove(U.landed,1) end
  U.due=true
  if w:find('^SignalObject') then U.again=tick+M.AGAIN end
  wait_landed(slot,op,ok,w,tick)
 end
 -- The shared wait (the coordinator, 7 Dec: one helper for every page that reads the world back at the click): a page
 -- that waits for this client's own call names it; when that call has run here (and, if asked, a world read after it
 -- holds), the page is drawn again once, by its own redraw, where a person's click runs. Meanwhile its pending view.
 --   U.wait{name=TEXT, landed=PATTERN|function(what,op,ok,tick,slot)->bool|nil (any own record but UI events)|false (the
 --     call has run already: a wait opened at its apply, for its 'after' read alone),
 --     any=true|nil (a call of any player counts, not only this client's own: another player's commit of what the page
 --     shows; its UI events too, the pattern or function decides),
 --     key=TEXT|nil (plain text the landed record's what must hold: a station, a container),
 --     after=function()->bool|nil (read each frame after the landing until it holds: X4 takes some calls a step later),
 --     redraw='MapMenu'|'DockedMenu'|function(), pending=function(on)|nil (the page's pending view, on at the wait, off
 --     at its end), keep=seconds (M.WAIT_KEEP: then drawn anyway, the world decides), local_call=true (the page's own
 --     functions run there: the presentation scope and this client's own mark, as a click)}
 --   -> the wait: .state 'sent' -> ('landed' ->) 'drawn' -> 'done' | 'gone'; :cancel() ends it with nothing drawn.
 -- The tick of the click is the frame's: only a record that runs after it counts. Rows UI_MENUS_WAIT at its end.
 function U.wait(spec)
  local x={name=tostring(spec.name or 'page'),landed=spec.landed,key=spec.key and tostring(spec.key) or nil,after=spec.after,any=spec.any and true or nil,
   redraw=spec.redraw,pending=spec.pending,keep=tonumber(spec.keep) or M.WAIT_KEEP,local_call=spec.local_call~=false,
   state='sent',tick=U.tick or 0,at=now()}
  function x.cancel() if x.state~='done' and x.state~='gone' then x.state='cancelled';U.finish(x,false) end end
  if spec.landed==false then x.state,x.landed_at=x.after and 'landed' or 'drawn',x.tick end   -- opened at the apply itself
  U.waits[#U.waits+1]=x
  U.waited=U.waited+1
  if x.pending then U.call(x,x.pending,true) end
  return x
 end
 -- A page's own function, where a person's click runs it. From the probe's frame (U.frame: canonical, X4's player is
 -- slot 1's there) inside this client's presentation scope and with the probe's mark off, as the script ops run a click
 -- (p.present, p.local_mark); from a page's own handler (a wait opened or cancelled at a click) as it is: that is a
 -- click's frame already, and the probe's mark must not be set there (the calls after it would not be captured).
 function U.call(x,fn,...)
  local scoped=x.local_call and U.in_frame
  local opened=scoped and p.present and p.present(true) or false
  if scoped and p.local_mark then p.local_mark(0) end
  local ok,v=pcall(fn,...)
  if scoped and p.local_mark then p.local_mark(1) end
  if opened then p.present(false) end
  if not ok then U.errors=U.errors+1;log('UI_MENUS_WAIT_ERROR name='..x.name..' why='..tostring(v)) end
  return ok and v
 end
 function U.redraw(x)
  local r=x.redraw
  if r=='MapMenu' then
   local m=menu_of('MapMenu')
   if m and m.shown then wrap_map(m);m.x4lan_draw=true end
  elseif r=='DockedMenu' then
   local d=menu_of('DockedMenu')
   if d and d.shown and env.getElapsedTime then d.refresh=env.getElapsedTime()-1 end
  elseif type(r)=='function' then U.call(x,r) end
 end
 function U.finish(x,draw)
  if x.pending then U.call(x,x.pending,false) end
  if draw then U.redraw(x) end
  log(string.format('UI_MENUS_WAIT tick=%d name=%s state=%s ticks=%d landed=%s',U.tick or 0,x.name,x.state,(U.tick or 0)-x.tick,
   x.landed_at and tostring(x.landed_at-x.tick) or '-'))
 end
 local function waits_frame()
  local keep={}
  for _,x in ipairs(U.waits) do
   if x.state=='landed' and U.call(x,x.after) then x.state='drawn' end
   if x.state=='drawn' then x.state='done';U.finish(x,true)
   elseif (x.state=='sent' or x.state=='landed') and now()-x.at>x.keep then x.state='gone';U.finish(x,true) end
   if x.state=='sent' or x.state=='landed' then keep[#keep+1]=x end
  end
  U.waits=keep
 end
 -- The capture of SetOrderParam / RemoveOrderListParam: one record queued (the same order as their applies).
 function U.param_sent(name,object,order,param,index,value)
  U.sent=U.sent+1
  U.pending[#U.pending+1]={o=M.id_text(env,object),order=tostring(order),param=tonumber(param),index=tonumber(index),value=value,
   remove=name=='RemoveOrderListParam',at=now()}
 end
 -- The world's parameters, without the chosen values (the measurement's world reading).
 local stock_params=env.GetOrderParams
 function U.world_params(object,order) return stock_params(object,order) end
 if U.on and type(stock_params)=='function' then
  env.GetOrderParams=function(object,order,...)
   local params=stock_params(object,order,...)
   if U.pending[1]==nil or type(params)~='table' or (p.replaying and p.replaying()) or gate.ui_replay_local()~=1 then return params end
   local t=now()
   while U.pending[1] and t-U.pending[1].at>M.PARAM_KEEP do table.remove(U.pending,1);U.expired=U.expired+1 end
   local ok,n=pcall(M.lay_over,U.pending,params,M.id_text(env,object),tostring(order))
   if ok then U.shown=U.shown+n else U.errors=U.errors+1 end
   return params
  end
 end
 -- The map: drawn again in its own onUpdate; its behaviour page's new default behaviour noted.
 -- A menu whose redraw is one of its functions (M.CATCHUP 'refreshInfoFrame'): called after its own onUpdate, once asked.
 local function wrap_call(menu,fn)
  if menu.x4lan_menus then return end
  local update=menu.onUpdate
  if type(update)~='function' or type(menu[fn])~='function' then return end
  menu.x4lan_menus=true
  menu.onUpdate=function(...)
   if not menu.x4lan_draw then return update(...) end   -- nothing asked: X4's own, no frame of ours under it
   local out=K.held(env,update,...)
   if menu.x4lan_draw and not menu.noupdate and not menu.contextMenuMode then
    menu.x4lan_draw=nil
    local r=K.held(env,menu[fn])
    if r[1] then U.draws=U.draws+1 else U.errors=U.errors+1 end
   end
   if not out[1] then error(out[2],0) end
   return unpack(out,2,out.n)
  end
 end
 -- Stock MapMenu and StationConfigurationMenu set menu.noupdate = true in the Preferred Build Method dropdown's
 -- onDropDownActivated handler and never clear it in menu.dropdownBuildRule (nor define onDropDownDeactivated),
 -- leaving wrap_map / M.CATCHUP redraws frozen after picking a build method. Clear noupdate before tail-calling
 -- the stock handler so no frame of ours sits under it (restricted-function check).
 local function wrap_build_rule(menu)
  if type(menu)~='table' or menu.x4lan_build_rule or type(menu.dropdownBuildRule)~='function' then return end
  menu.x4lan_build_rule=true
  local stock_fn=menu.dropdownBuildRule
  menu.dropdownBuildRule=function(...)
   menu.noupdate=false
   return stock_fn(...)
  end
 end
 wrap_map=function(m)
  if m.x4lan_menus then return end
  m.x4lan_menus=true
  wrap_build_rule(m)
  local update=m.onUpdate
  if type(update)=='function' then
   local function ask()
    m.x4lan_draw=nil
    -- the map's own refresh of its left panel, taken by the onUpdate below (its test: refreshIF < the frame's time)
    m.refreshIF=env.getElapsedTime()-0.001
    U.draws=U.draws+1
    return m.searchTableMode=='info'
   end
   m.onUpdate=function(...)
    local right=false
    if m.x4lan_draw and not m.noupdate then
     local ok,r=pcall(ask)
     if ok then right=r else U.errors=U.errors+1 end
    end
    -- nothing to draw after it: X4's own as a tail call (the map's crew tab and property list read the venture items,
    -- which X4 refuses under a frame of ours); else through K.held
    if not (right and type(m.refreshInfoFrame2)=='function') then return update(...) end
    local out=K.held(env,update,...)
    local r=K.held(env,m.refreshInfoFrame2)
    if not r[1] then U.errors=U.errors+1 end
    if not out[1] then error(out[2],0) end
    return unpack(out,2,out.n)
   end
  end
  local new=m.buttonNewOrder
  -- the orders page module (K.order_page, where it is armed) keeps the planning page across the delay itself
  if type(new)=='function' and not (p.page_owner and p.page_owner()) then
   m.buttonNewOrder=function(orderid,default,instance,...)
    local object=m.infoSubmenuObject
    local r=K.held(env,new,orderid,default,instance,...)
    if not r[1] then error(r[2],0) end
    local out={unpack(r,2,r.n)}
    if default and type(orderid)=='string' and orderid~='loop' and orderid~='TradePerform' and object and object~=0 then
     U.plan={o=M.id_text(env,object),orderid=orderid,instance=instance or 'left',at=now()}
     U.plans=U.plans+1
    end
    return unpack(out)
   end
  end
 end
 -- The behaviour page reads the planned order now: its planning mode again, as X4 set it at the click.
 local function plan_check(m)
  local pl=U.plan
  if not pl then return end
  if now()-pl.at>M.PLAN_KEEP then U.plan=nil;return end
  if M.id_text(env,m.infoSubmenuObject)~=pl.o then return end
  local data=type(m.infoTableData)=='table' and m.infoTableData[pl.instance]
  local planned=type(data)=='table' and type(data.planneddefaultorder)=='table' and data.planneddefaultorder.orderdef
  if planned~=pl.orderid then return end
  U.plan=nil
  local persistent=type(m.infoTablePersistentData)=='table' and m.infoTablePersistentData[pl.instance]
  if type(persistent)=='table' and not persistent.orderqueuemode then
   persistent.orderqueuemode={mode='plandefaultorder',curobject=m.infoSubmenuObject}
   U.replans=U.replans+1
   U.due=true
  end
 end
 -- The module's part of the probe's frame, after S.apply.
 function U.frame(tick)
  U.tick=tick
  if tick-U.status_at>=M.STATUS_EVERY then
   U.status_at=tick
   log(string.format('UI_MENUS_STATUS tick=%d on=%d own_applied=%d draws=%d docked=%d sent=%d pending=%d shown=%d expired=%d plans=%d replans=%d errors=%d',
    tick,U.on and 1 or 0,U.own_applied,U.draws,U.docked_draws,U.sent,#U.pending,U.shown,U.expired,U.plans,U.replans,U.errors))
  end
  if #U.waits>0 then   -- the pages that asked (their owners' switches decide, not the catch-up's)
   U.in_frame=true
   local ok,why=pcall(waits_frame)
   U.in_frame=false
   if not ok then U.errors=U.errors+1;log('UI_MENUS_WAIT_ERROR name=frame why='..tostring(why)) end
  end
  if not U.on then return end
  local m=menu_of('MapMenu')
  if m then wrap_map(m) end
  local sc=menu_of('StationConfigurationMenu')
  if sc then wrap_build_rule(sc) end
  if U.again and tick>=U.again then U.again=nil;U.due=true end
  if m and m.shown and not (p.page_owner and p.page_owner()) then
   local ok=pcall(plan_check,m)
   if not ok then U.errors=U.errors+1;U.plan=nil end
  end
  if U.due then
   U.due=false
   if m and m.shown then m.x4lan_draw=true end
   for name,how in pairs(M.CATCHUP) do
    local menu=menu_of(name)
    if menu and menu.shown then U.ask[name]=how end
   end
  end
  -- the other menus: their own refresh field (taken by their onUpdate), or their redraw in their own onUpdate; never while
  -- one of their sliders or drop-downs is held (noupdate) or a context menu of theirs is open: asked again next frame
  for name,how in pairs(U.ask) do
   local menu=menu_of(name)
   if not (menu and menu.shown) then U.ask[name]=nil
   elseif not menu.noupdate and not menu.contextMenuMode and not menu.contextMode and not menu.activatemap then
    if how=='field' then
     if name=='PlayerInfoMenu' then local okk,kept=pcall(M.keep_edits,menu);if okk and kept then U.kept=(U.kept or 0)+1 end end
     if env.getElapsedTime and not menu.refresh then menu.refresh=env.getElapsedTime()-1 end
     U.ask[name]=nil;U.docked_draws=U.docked_draws+1
    elseif type(how)=='string' then wrap_call(menu,how);menu.x4lan_draw=true;U.ask[name]=nil end
   end
  end
 end
 return U
end

-- Measurement (test only; tools/dev/action_tests.py menulat): {tick,'lat',KIND,...} a person's click and the frames until
-- this client's screen shows its result. The click runs at the op's tick as its control's handler does; from then on, each
-- tick, the menu's own data is read (what it draws: the map's infoTableData, its selection, the open menus) and, for a
-- world change, the world itself. One row when the menu shows it (or at the limit):
--   lat=KIND shown=true|false ticks=N ms=M[ world=TICKS][ landed=TICKS] CLICK
-- ticks/ms: click to the first tick whose menu data shows the result (0: in the click's own frame); world: to the first tick
-- the world holds it; landed: to the first record of this slot run at its apply after the click (D, the input delay).
M.LAT_LIMIT=300
-- The map's information tabs by their column in its header (menu_map.lua config.infoCategories, after the scroll icon)
M.INFO_COLUMNS={objectinfo=2,objectcrew=3,objectloadout=4,objectlogbook=5,orderqueue=7,orderqueue_advanced=8,standingorders=9}
M.SCRIPT_OPS={lat=true}
local function lat_map(t)
 local m=t.menu('MapMenu')
 assert(m and m.shown,'the map is not open')
 return m
end
local function lat_data(m,instance) return type(m.infoTableData)=='table' and m.infoTableData[instance or 'left'] or {} end
local function lat_has(value,want)
 if value==want then return true end
 if type(value)=='table' then for _,v in pairs(value) do if v==want then return true end end end
 return false
end
local function lat_cdefs()
 for _,line in ipairs({'void SetSelectedMapComponent(UniverseID holomapid, UniverseID componentid);','uint32_t GetNumOrders(UniverseID controllableid);'}) do
  pcall(ffi.cdef,line)
 end
end
local function lat_orders(t,ship)
 lat_cdefs()
 return tonumber(t.C.GetNumOrders(t.ship_id(ship)))
end
-- KIND -> {click(t,e,st) -> text, shown(t,e,st) -> bool, world(t,e,st) -> bool or nil}
M.LAT={
 -- view only: the map's left bar (the property list, the object list) and its selection
 tab={click=function(t,e) lat_map(t).buttonToggleObjectList(e[4],nil,true);return 'tab='..tostring(e[4]) end,
  shown=function(t,e) return lat_map(t).infoTableMode==e[4] end},
 select={click=function(t,e,st)
   lat_cdefs()
   local m=lat_map(t)
   st.id=M.id_text(t.env,t.ship_id(e[4]))
   m.addSelectedComponent(t.ship_id(e[4]),true)   -- where every selection of the map ends (a pick, a list row)
   return 'select='..tostring(st.id) end,
  shown=function(t,e,st)
   for id in pairs(lat_map(t).selectedcomponents or {}) do if (tostring(id):gsub('ULL$',''))==st.id then return true end end
   return false end},
 -- view only: the selected ship's information, on its behaviour page (the info tab, then the page's tab)
 info={click=function(t,e,st)
   local m=lat_map(t)
   st.id=M.id_text(t.env,t.ship_id(e[4]))
   if m.infoTableMode~='info' then m.buttonToggleObjectList('info',nil,true) end
   if M.id_text(t.env,m.infoSubmenuObject)~=st.id then m.infoSubmenuObject=t.ship_id(e[4]);m.refreshInfoFrame() end
   if m.infoMode.left~=e[5] then m.buttonInfoSubMode(e[5],M.INFO_COLUMNS[e[5]] or 2,'left') end
   return 'info='..tostring(st.id)..' page='..tostring(e[5]) end,
  shown=function(t,e,st)
   local m=lat_map(t)
   return m.infoTableMode=='info' and m.infoMode.left==e[5] and M.id_text(t.env,m.infoSubmenuObject)==st.id and type(lat_data(m).orders)=='table' end},
 -- view only: the right click (the interact menu on TARGET, the map's selection SELECTED)
 interact={click=function(t,e,st)
   local m=lat_map(t)
   st.target=M.id_text(t.env,t.ship_id(e[4]))
   local selected={}
   for _,ref in ipairs(e[5] or {}) do selected[#selected+1]=t.ship_id(ref) end
   t.env.Helper.openInteractMenu(m,{component=t.ship_id(e[4]),playerships=selected,otherobjects={},playerdeployables={},componentmissions={}})
   return 'interact selected='..#selected end,
  shown=function(t,e,st)
   local i=t.menu('InteractMenu')
   return i and i.componentSlot~=nil and M.id_text(t.env,i.componentSlot.component)==st.target and type(i.actions)=='table' and next(i.actions)~=nil or false end},
 -- a world change: an order from the interact menu (its first entry for ORDERID) for SHIP, as the map's order list shows it
 interact_order={click=function(t,e,st)
   local i=t.menu('InteractMenu')
   assert(i and type(i.actions)=='table','no interact menu')
   st.before=lat_orders(t,e[5])
   local m=lat_map(t)
   local shown=lat_data(m).orders
   st.drawn=type(shown)=='table' and #shown or 0
   -- ORDERID or a list of them: the first one the menu offers active, else the first offered at all
   local wanted=type(e[4])=='table' and e[4] or {e[4]}
   local pick
   for pass=1,2 do
    for _,id in ipairs(wanted) do
     for _,list in pairs(i.actions) do
      for _,entry in ipairs(list) do
       if not pick and entry.orderid==id and type(entry.script)=='function' and (pass==2 or entry.active~=false) then pick=entry end
      end
     end
    end
   end
   assert(pick,'no entry for the orders asked')
   pick.script()
   return 'order='..tostring(pick.orderid)..' active='..tostring(pick.active)..' queue='..tostring(st.before)
  end,
  shown=function(t,e,st)
   local orders=lat_data(lat_map(t)).orders
   return type(orders)=='table' and #orders>st.drawn end,
  world=function(t,e,st) return lat_orders(t,e[5])>st.before end},
 -- a world change: the behaviour page's new default behaviour (buttonNewOrder with default: the planned order)
 behaviour={click=function(t,e,st)
   local m=lat_map(t)
   st.object=m.infoSubmenuObject
   m.buttonNewOrder(e[4],true,'left')
   return 'behaviour='..tostring(e[4]) end,
  shown=function(t,e)
   local m=lat_map(t)
   local planned=lat_data(m).planneddefaultorder
   local persistent=type(m.infoTablePersistentData)=='table' and m.infoTablePersistentData.left or {}
   return type(planned)=='table' and planned.orderdef==e[4] and type(persistent.orderqueuemode)=='table' and persistent.orderqueuemode.mode=='plandefaultorder' end,
  world=function(t,e,st)
   if not pcall(ffi.typeof,'Order') then return nil end
   local buf=ffi.new('Order')
   return t.C.GetPlannedDefaultOrder(buf,st.object) and ffi.string(buf.orderdef)==e[4] end},
 -- a world change: a ware of the planned behaviour (the parameter's ware popup: a ware, or a ware basket's Confirm)
 ware={click=function(t,e,st)
   local m=lat_map(t)
   st.object=m.infoSubmenuObject
   local planned=lat_data(m).planneddefaultorder
   -- a page not drawn since its planned order was made (no catch-up): drawn first, as the player's next look would
   if not (type(planned)=='table' and type(planned.params)=='table') then m.refreshInfoFrame();planned=lat_data(m).planneddefaultorder;st.redrawn=true end
   local prm=assert(type(planned)=='table' and type(planned.params)=='table' and planned.params[e[4]],'no planned parameter '..tostring(e[4]))
   local value=e[5]
   if prm.type=='list' then value={[e[5]]=true} end
   m.buttonSetOrderParam('planneddefault',e[4],nil,value,'left')
   return 'ware='..tostring(e[5])..' param='..tostring(e[4])..' type='..tostring(prm.type)..(st.redrawn and ' redrawn' or '') end,
  shown=function(t,e)
   local planned=lat_data(lat_map(t)).planneddefaultorder
   local prm=type(planned)=='table' and type(planned.params)=='table' and planned.params[e[4]]
   return type(prm)=='table' and lat_has(prm.value,e[5]) end,
  world=function(t,e,st)
   local menus=st.S and st.S.menus
   local params=menus and menus.world_params(st.object,'planneddefault') or t.env.GetOrderParams(st.object,'planneddefault')
   return type(params)=='table' and type(params[e[4]])=='table' and lat_has(params[e[4]].value,e[5]) end},
 -- a world change: the behaviour page's Confirm (the planned behaviour becomes the default)
 confirm={click=function(t,e,st)
   local m=lat_map(t)
   st.object=m.infoSubmenuObject
   m.buttonDefaultOrderConfirm('left')
   return 'confirm='..tostring(e[4]) end,
  shown=function(t,e)
   local m=lat_map(t)
   local d=lat_data(m).defaultorder
   return type(d)=='table' and d.orderdef==e[4] end,
  world=function(t,e,st)
   if not pcall(ffi.typeof,'Order') then return nil end
   local buf=ffi.new('Order')
   return t.C.GetDefaultOrder(buf,st.object) and ffi.string(buf.orderdef)==e[4] end},
 -- view only: the trade menu (the map's trade context) of STATION for SHIP, as the map's Trade button opens it
 trade_open={click=function(t,e,st)
   st.ship=M.id_text(t.env,t.ship_id(e[5]))
   t.env.OpenMenu('MapMenu',{0,0,true,nil,nil,'tradecontext',{t.saved_lua(e[4]),t.ship_id(e[5]),false}},nil)
   return 'trade station='..tostring(e[4]) end,
  shown=function(t,e,st)
   local m=t.menu('MapMenu')
   return m and m.shown and m.contextMenuMode=='trade' and type(m.contextMenuData)=='table' and M.id_text(t.env,m.contextMenuData.currentShip)==st.ship or false end},
 -- local: the trade menu's amount slider of WARE (AMOUNT into the ship), as the slider's handler sets it
 trade_amount={click=function(t,e)
   local m=lat_map(t)
   local station=t.env.ConvertStringToLuaID((tostring(m.contextMenuData.component):gsub('ULL$','')))
   local sell,buy
   for _,td in ipairs(t.env.GetTradeList(station) or {}) do
    if td.ware==e[4] and not td.ismissionoffer then
     if td.isselloffer then sell=sell or td.id elseif td.isbuyoffer then buy=buy or td.id end
    end
   end
   assert(sell or buy,'no offer of '..tostring(e[4]))
   m.orderAmountHelper(sell,buy,-e[5])
   return 'amount='..tostring(e[5]) end,
  shown=function(t)
   local m=lat_map(t)
   for _,amount in pairs(type(m.contextMenuData)=='table' and type(m.contextMenuData.orders)=='table' and m.contextMenuData.orders or {}) do
    if amount~=0 then return true end
   end
   return false end},
 -- a world change: the trade menu's Confirm (the trade joins SHIP's order queue)
 trade_confirm={click=function(t,e,st)
   st.before=lat_orders(t,e[4])
   lat_map(t).buttonConfirmTrade()
   return 'confirm queue='..tostring(st.before) end,
  shown=function(t)
   local m=t.menu('MapMenu')
   return not (m and m.shown and m.contextMenuMode=='trade') end,
  world=function(t,e,st) return lat_orders(t,e[4])>st.before end},
 -- a world change: the test mission offer's accept (the offer menus' SignalObject 'accept'), as the mission list shows it
 accept={click=function(t)
   local offer,actor=t.missions.find_offer(K.FIXTURE_OFFER)
   t.env.SignalObject(actor,'accept',t.env.ConvertStringToLuaID(offer))
   return 'accept='..tostring(offer) end,
  shown=function(t) return (pcall(t.missions.find_mission,K.FIXTURE_MISSION)) end},
}
function M.script_call(e,tools,by,at)
 local kind=assert(M.LAT[e[3]],'ui replay script: no latency kind '..tostring(e[3]))
 local limit=tonumber(e.limit) or M.LAT_LIMIT
 local st={}
 local function row(i,shown)
  local landed
  local U=st.S and st.S.menus
  if U then for _,l in ipairs(U.landed) do if l.tick>st.tick0 then landed=l.tick-st.tick0;break end end end
  return string.format('lat=%s shown=%s ticks=%d ms=%.0f%s%s %s',tostring(e[3]),tostring(shown),st.shown_at or i,st.shown_ms or (tools.env.GetCurRealTime()-st.t0)*1000,
   st.world and ' world='..st.world or '',landed and ' landed='..landed or '',st.text or '')
 end
 -- shown: noted at its first tick; the row waits for the world's own change too (a menu that closes at the click shows at
 -- once, its trade lands later), up to the limit
 local function seen(i)
  if not st.shown_at then st.shown_at,st.shown_ms=i,(tools.env.GetCurRealTime()-st.t0)*1000 end
  return not kind.world or st.world~=nil
 end
 local function look(i)
  if kind.world and not st.world then
   local ok,held=pcall(kind.world,tools,e,st)
   if ok and held then st.world=i end
  end
  local ok,shown=pcall(kind.shown,tools,e,st)
  return ok and shown
 end
 for i=1,limit do
  by[at+i]=by[at+i] or {}
  by[at+i][#by[at+i]+1]={op='lat',quiet=true,call=function(S)
   if st.done or not st.t0 then return nil end
   st.S=st.S or S
   if (st.shown_at or look(i)) and seen(i) then st.done=true;return row(i,true) end
   if st.shown_at and kind.world and not st.world then look(i);if st.world then st.done=true;return row(i,true) end end
   if i==limit then st.done=true;return row(i,st.shown_at~=nil) end
   return nil
  end}
 end
 return function(S)
  st.S,st.t0,st.tick0=S,tools.env.GetCurRealTime(),S and S.tick or 0
  local ok,text=pcall(kind.click,tools,e,st)
  if not ok then st.done=true;return 'lat='..tostring(e[3])..' click_error='..tostring(text) end
  st.text=tostring(text)
  if look(0) and seen(0) then st.done=true;return row(0,true) end
  return nil
 end
end
