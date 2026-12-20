-- Timelines rewards per player (native_gate_timelines, ON BY DEFAULT; tools/dev/native_gate_timelines.py has the MD and
-- the model). This client tells the session its own player's Timelines progress once: the ratings its launcher read from
-- the player's own profile (src/lockstep/launcher/timelines.py: X4LAN_CONFIG.native_gate_timelines_own), its identity
-- and its faction, as SignalObject(galaxy, 'x4lan_timelines', id, {slot*100+faction, A, B, epoch}) through the UI
-- replay's events family (made as this client's click: the core's S.click), captured as this slot's call: every client
-- runs it at the same apply tick, so every client holds the same table for every slot and our MD X4LAN_Timelines makes
-- each player's own copies. A and B carry the twelve ratings (0..9, X4's are 1..5 stars) as six decimal digits each, r1
-- the highest digit of A: one call event holds at most K.EVENT_MAX = 200 bytes and a table pays a key per item.
--   when      M.DELAY ticks into the pilot window (every slot present at the start; a continued game is such a start),
--             or M.DELAY ticks after this slot's handover for a joiner (handover() names the tick); once per session.
--   identity  'n' + FNV-1a 64 of the chat name in lower case (the name the chat uses: native_gate_chat_name or /name),
--             or 's' + the slot for a player who kept the default "Player k" (as a continued game keeps that slot).
--   epoch     8 hex of the FNV-1a 64 of the session token: every client of one session (a joiner too) has the same one,
--             a continued game a new one (the MD gives a second slot with the same identity its own records then).
--   faction   0 the player faction (coop, and player 1 in factions mode), n x4lan_player<n>: the slot's faction of the
--             identity plan.
-- Without the events family or missions per player nothing is sent (a local SignalObject would run on this client only).
-- Pure Lua apart from LuaJIT's 64-bit integers; the engine parts (the signal, the log) are injected.
X4LAN_TIMELINES={}
local M=X4LAN_TIMELINES
M.KEYS={'protect_object','dragonfyre','race_1','race_2','race_3','escort_1','waveattack_antigone','tharkas_cascade',
 'khaak_boss_battle','presidents_end_1','m0_boss_battle','hub_a6s4'}   -- the wire's order (timelines.py KEYS)
M.DELAY=45            -- ticks after the pilot window's start or a handover: the identity plan and the kits are applied
M.RATING_MAX=9          -- one decimal digit per rating on the wire
M.RETRY_TICKS=300       -- a click the UI replay could not take (not a local moment) is tried again this long
M.SIGNAL='x4lan_timelines'

local ffi=require('ffi')
local bit=require('bit')
local FNV_BASIS,FNV_PRIME=0xcbf29ce484222325ULL,0x100000001b3ULL
-- FNV-1a 64 of a byte string, as 16 lowercase hex digits.
function M.fnv64(text)
 local h=ffi.new('uint64_t',FNV_BASIS)
 for i=1,#text do h=bit.bxor(h,ffi.new('uint64_t',text:byte(i)))*FNV_PRIME end
 return bit.tohex(h,16)
end
function M.identity(name,default_name,slot)
 name=type(name)=='string' and name or ''
 if name=='' or name==default_name then return 's'..slot end
 return 'n'..M.fnv64(name:lower())
end
function M.epoch(token) return M.fnv64('x4lan-timelines|'..tostring(token or '')):sub(1,8) end
function M.faction_index(plan,slot)
 local row=type(plan)=='table' and type(plan.slots)=='table' and plan.slots[slot] or nil
 local f=type(row)=='table' and row.faction or nil
 local n=type(f)=='string' and tonumber(f:match('^x4lan_player(%d+)$')) or nil
 return (n and n>=1 and n<=16) and n or 0
end
-- The ratings of the config's table in the wire's order: whole numbers 0..RATING_MAX, anything else 0.
function M.ratings(own)
 local given=type(own)=='table' and type(own.ratings)=='table' and own.ratings or {}
 local out={}
 for i,key in ipairs(M.KEYS) do
  local v=tonumber(given[key]) or 0
  if v~=v or v<0 then v=0 end
  out[i]=math.min(math.floor(v),M.RATING_MAX)
 end
 return out
end
function M.payload(slot,faction,epoch,ratings)
 local a,b=0,0
 for i=1,6 do a=a*10+(ratings[i] or 0) end
 for i=7,12 do b=b*10+(ratings[i] or 0) end
 return {slot*100+faction,a,b,epoch}
end
-- The ratings a payload carries (the MD's decoding, for the tests).
function M.unpack(p)
 local out={}
 for i=1,6 do out[i]=math.floor(p[2]/10^(6-i))%10 end
 for i=7,12 do out[i]=math.floor(p[3]/10^(12-i))%10 end
 return math.floor(p[1]/100),p[1]%100,p[4],out
end

-- o: cfg, slot (this client's), window (the pilot window), joiner (this client joins a running session: it tells at its
-- handover, never at the window), name (the chat name or a function answering it), default_name, ready (events family and
-- missions per player), signal(id, payload) answering ok, why, raise (the stock AddUITriggeredEvent), log(text).
function M.start(o)
 M.slot,M.log,M.signal=o.slot,o.log or function() end,o.signal
 M.sent,M.due=false,nil
 M.ready=o.ready==true and o.signal~=nil
 M.name,M.default_name=o.name,o.default_name
 local cfg=o.cfg or {}
 M.epoch_text=M.epoch(cfg.token)
 M.faction=M.faction_index(cfg.native_gate_player_identity_plan,o.slot)
 M.own=M.ratings(cfg.native_gate_timelines_own)
 -- Test only (native_gate_timelines_test_claim = {slot=k, reward='elite_sport', tick=T}, or a list of such, the same on every
 -- client): at tick T every client raises the stock event X4LAN_Timelines/TestClaim and our MD gives slot k's copy of that
 -- reward to slot k's faction, as a claim would (the live check of the reward path without flying to the ship).
 local function claim(t) return (type(t)=='table' and type(t.slot)=='number' and type(t.reward)=='string' and type(t.tick)=='number') and t or nil end
 local t=cfg.native_gate_timelines_test_claim
 M.tests={}
 if claim(t) then M.tests[1]=t
 elseif type(t)=='table' then for _,c in ipairs(t) do if claim(c) then M.tests[#M.tests+1]=c end end end
 M.raise=o.raise
 local w=o.window
 if type(w)=='table' and type(w[1])=='number' and not o.joiner then M.due=w[1]+M.DELAY end
 M.started=true
 local told={}
 for i,v in ipairs(M.own) do if v>0 then told[#told+1]=M.KEYS[i]..'='..v end end
 M.log('TIMELINES_ARMED slot='..tostring(o.slot)..' ready='..tostring(M.ready)..' due='..tostring(M.due)..' faction='..M.faction..
  ' epoch='..M.epoch_text..' own='..(#told>0 and table.concat(told,',') or 'none'))
 return M
end
-- A join's handover (every client hears every one): this slot's own player tells its progress M.DELAY ticks later.
function M.handover(k,h)
 if M.started and k==M.slot and type(h)=='number' and not M.sent then M.due=h+M.DELAY end
end
-- signal(id, payload) answers ok, why (S.click's answer: false,'not_local' when the UI replay could not take it now).
function M.frame(tick)
 if M.started and M.raise then
  for _,c in ipairs(M.tests or {}) do
   if tick==c.tick then
    local ok,why=pcall(M.raise,'X4LAN_Timelines','TestClaim',{slot=c.slot,reward='$'..c.reward})
    M.log('TIMELINES_TEST_CLAIM tick='..tick..' slot='..c.slot..' reward='..c.reward..' ok='..tostring(ok)..(ok and '' or ' why='..tostring(why)))
   end
  end
 end
 if not M.started or M.sent or not M.due or tick<M.due then return end
 local name=M.name
 if type(name)=='function' then name=name() end
 local id=M.identity(name,M.default_name,M.slot)
 if not M.ready then
  M.sent=true
  M.log('TIMELINES_ANNOUNCE_SKIPPED slot='..M.slot..' tick='..tick..' why=no_events_or_missions')
  return
 end
 local called,ok,why=pcall(M.signal,id,M.payload(M.slot,M.faction,M.epoch_text,M.own))
 if called and ok then
  M.sent=true
  M.log('TIMELINES_ANNOUNCE_SENT slot='..M.slot..' tick='..tick..' id='..id)
 elseif tick-M.due<M.RETRY_TICKS then
  M.tries=(M.tries or 0)+1
 else
  M.sent=true
  M.log('TIMELINES_ANNOUNCE_FAILED slot='..M.slot..' tick='..tick..' id='..id..' why='..tostring(called and why or ok)..' tries='..tostring(M.tries))
 end
end
