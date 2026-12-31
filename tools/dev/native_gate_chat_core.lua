-- Chat between the players (native_gate_chat, ON BY DEFAULT): the text rules, the wire codec and the input section.
-- Pure Lua, no engine calls (LuaJIT-tested: tests/test_native_gate_chat.py; the Python reference is
-- tools/dev/native_gate_chat.py). The HUD box, the key and the edit box are native_gate_chat.lua.
--
-- Transport: the lockstep input path. A line travels in its sender's input blob as the 'chat' section (kind 0x43 'C' of
-- native_gate_inputs_core.lua), cut into parts of at most 48 bytes, one part per tick; the relay carries blobs opaquely,
-- so every path a session has (the relay of a host or of the master, direct LAN, a mapped port, Tailscale, a drop-in join)
-- carries chat as it carries the players' inputs, with no change to the relay, the gate or the wire. Every client applies
-- the same parts at the same tick: the same lines in the same order everywhere, and the same history in a joiner's
-- package (the 'chat' provider of native_gate_join_core.lua). The section is presentation only (K.PRESENTATION of the
-- multiplexer): nothing of it enters the declared state, the simulation, MD, the runtime IDs or the simulation's RNG.
--
-- Part (one per tick and slot): version 1 | message id 1..255 | part index 1..count | part count 1..12 | data (1..48 bytes).
-- Message (the parts' data joined): kind (1 say, 2 me, 3 name, 6 color) | name length | name (UTF-8) | text (UTF-8).
--   say   "Name: text"        me   "* Name text"        name   the sender's new name (no text): "Old is now New."
--   color the colour asked for by its name, or 'reset' (K.colors_of below)
-- Text rules (sender and every receiver): valid UTF-8 only; control characters (C0, DEL, C1, ESC: X4's inline colour and
-- icon escapes), zero-width, bidi and private-use characters removed; tabs and line breaks become spaces; runs of spaces
-- one; X4 text references {page,id} lose their braces; at most 200 characters and 400 bytes. Names: the same, without
-- : * [ ] < > { } ( ), at most 24 characters.
X4LAN_CHAT_CORE={}
local K=X4LAN_CHAT_CORE
K.VERSION=1
-- 'respawn' and 'home' are asks (the slot's own ship again): no text. 'home' is no line either: the player who asked is
-- told what came of it.
K.WIRE={say=1,me=2,name=3,respawn=4,home=5,color=6}
K.WIRE_NAMES={'say','me','name','respawn','home','color'}
K.BODYLESS={name=true,respawn=true,home=true}
K.TEXT_CHARS,K.TEXT_BYTES=200,400
K.NAME_CHARS,K.NAME_BYTES=24,64
K.PART_HEAD,K.PART_DATA,K.PARTS_MAX=4,48,12
K.PENDING_MAX=3                     -- lines this client keeps waiting to be sent (the one being sent included)
K.SEND_WINDOW_S,K.SEND_MAX=10,5     -- this client: at most 5 lines in 10 seconds
K.RECV_WINDOW_S,K.RECV_MAX=10,8     -- every client, per slot: at most 8 lines in 10 seconds of ticks (a changed client)
K.PART_TIMEOUT_S=3                  -- a message whose next part has not come for this long is dropped
K.HISTORY=8                         -- lines kept for a joiner (the join package)

local function integer(v,lo,hi) return type(v)=='number' and v==math.floor(v) and v>=lo and v<=hi end
local function hex_ok(h) return type(h)=='string' and #h%2==0 and not h:find('[^0-9a-f]') end
local function tohex(s) return (s:gsub('.',function(c) return string.format('%02x',c:byte()) end)) end
local function fromhex(h) return (h:gsub('%x%x',function(x) return string.char(tonumber(x,16)) end)) end
K.tohex,K.fromhex=tohex,fromhex

-- UTF-8: the code points of a string; a byte that starts no valid sequence (overlong, surrogate, past U+10FFFF, cut) is
-- skipped. And back.
function K.codepoints(s)
 local out,i,n={},1,#s
 while i<=n do
  local c=s:byte(i)
  local len,cp
  if c<0x80 then len,cp=1,c
  elseif c>=0xc2 and c<=0xdf then len,cp=2,c-0xc0
  elseif c>=0xe0 and c<=0xef then len,cp=3,c-0xe0
  elseif c>=0xf0 and c<=0xf4 then len,cp=4,c-0xf0 end
  local ok=len~=nil and i+len-1<=n
  if ok then
   for j=1,len-1 do
    local b=s:byte(i+j)
    if b<0x80 or b>0xbf then ok=false;break end
    cp=cp*64+(b-0x80)
   end
  end
  if ok and ((len==3 and (cp<0x800 or (cp>=0xd800 and cp<=0xdfff))) or (len==4 and (cp<0x10000 or cp>0x10ffff))) then ok=false end
  if ok then out[#out+1]=cp;i=i+len else i=i+1 end
 end
 return out
end
function K.utf8(cp)
 if cp<0x80 then return string.char(cp) end
 if cp<0x800 then return string.char(0xc0+math.floor(cp/64),0x80+cp%64) end
 if cp<0x10000 then return string.char(0xe0+math.floor(cp/4096),0x80+math.floor(cp/64)%64,0x80+cp%64) end
 return string.char(0xf0+math.floor(cp/262144),0x80+math.floor(cp/4096)%64,0x80+math.floor(cp/64)%64,0x80+cp%64)
end
-- Characters a line never carries: X4 would interpret them (ESC starts its colour and icon escapes) or they hide or turn
-- text (zero-width, bidi controls, invisible operators, BOM, interlinear annotation, private use, noncharacters).
local function dropped(cp)
 return cp<0x20 or cp==0x7f or (cp>=0x80 and cp<=0x9f) or (cp>=0x200b and cp<=0x200f) or (cp>=0x2028 and cp<=0x202e) or
  (cp>=0x2060 and cp<=0x206f) or cp==0xfeff or (cp>=0xfff9 and cp<=0xfffb) or (cp>=0xe000 and cp<=0xf8ff) or
  cp>=0xf0000 or cp%65536>=0xfffe or (cp>=0xfdd0 and cp<=0xfdef)
end
local SPACE={[9]=true,[10]=true,[11]=true,[12]=true,[13]=true,[0x85]=true,[0xa0]=true,[0x2028]=true,[0x2029]=true}
local NAME_OUT={[0x3a]=true,[0x2a]=true,[0x5b]=true,[0x5d]=true,[0x3c]=true,[0x3e]=true,[0x7b]=true,[0x7d]=true,[0x28]=true,[0x29]=true}
-- A line as every client shows it (see the text rules above); '' when nothing is left. name=true: the name rules.
function K.clean(text,chars,bytes,name)
 if type(text)~='string' then return '' end
 chars,bytes=chars or K.TEXT_CHARS,bytes or K.TEXT_BYTES
 local kept,space={},true   -- space: the last kept character is a space (or nothing is kept yet)
 for _,cp in ipairs(K.codepoints(text)) do
  if SPACE[cp] or cp==0x20 then
   if not space then kept[#kept+1]=0x20;space=true end
  elseif not dropped(cp) and not (name and NAME_OUT[cp]) then
   kept[#kept+1]=cp;space=false
  end
 end
 while kept[#kept]==0x20 do kept[#kept]=nil end
 local out,size={},0
 for i=1,math.min(#kept,chars) do
  local c=K.utf8(kept[i])
  if size+#c>bytes then break end
  out[#out+1]=c;size=size+#c
 end
 local s=table.concat(out)
 while s:sub(-1)==' ' do s=s:sub(1,-2) end
 -- X4's text references: {1001,2} loses its braces, so no client shows a text of the game's database in its place.
 s=s:gsub('{( *%-?%d+ *, *%-?%d+ *)}','(%1)')
 return s
end
function K.clean_name(name) return K.clean(name,K.NAME_CHARS,K.NAME_BYTES,true) end
function K.default_name(slot) return 'Player '..tostring(slot) end
-- What of a name X4 can draw in an English game: its font there has the letters U+0021 to U+0491 (Latin, Greek, Cyrillic)
-- and draws '?' for the rest (Chinese, Japanese, Korean, emoji). Returns how the name looks there, how many of its
-- letters can be read and how many cannot. The same on every PC, whatever language its X4 has.
function K.look(name)
 local out,read,lost={},0,0
 for _,cp in ipairs(K.codepoints(tostring(name))) do
  if cp==0x20 then out[#out+1]=' '
  elseif cp>0x20 and cp<=0x491 then out[#out+1]=K.utf8(cp);read=read+1
  else out[#out+1]='?';lost=lost+1 end
 end
 return table.concat(out),read,lost
end
-- A log row's field: bytes outside A-Z a-z 0-9 . _ ~ - as %XX (no space, so no row of the probe's can be imitated).
function K.pct(s) return (tostring(s):gsub('[^%w%._~%-]',function(c) return string.format('%%%02X',c:byte()) end)) end

-- One message's bytes (hex), or nil and why. kind: one of K.WIRE.
function K.encode_message(kind,name,text)
 local wire=K.WIRE[kind]
 if not wire then return nil,'kind' end
 local bodyless=K.BODYLESS[kind]
 name=K.clean_name(name)
 text=bodyless and '' or K.clean(text)
 if name=='' then return nil,'name' end
 if not bodyless and text=='' then return nil,'empty' end
 return string.format('%02x%02x',wire,#name)..tohex(name)..tohex(text)
end
-- Message hex -> {kind, name, text} (cleaned again: a receiver keeps the rules whatever another client sent) or nil,why.
function K.decode_message(hex)
 if not hex_ok(hex) or #hex<4 then return nil,'message_length' end
 local wire,n=tonumber(hex:sub(1,2),16),tonumber(hex:sub(3,4),16)
 local kind=K.WIRE_NAMES[wire]
 if not kind then return nil,'message_kind' end
 if 2+n>#hex/2 then return nil,'message_length' end
 local bodyless=K.BODYLESS[kind]
 local name=K.clean_name(fromhex(hex:sub(5,4+2*n)))
 local text=K.clean(fromhex(hex:sub(5+2*n)))
 if name=='' then return nil,'message_name' end
 if not bodyless and text=='' then return nil,'message_empty' end
 if bodyless and text~='' then return nil,'message_text' end
 return {kind=kind,name=name,text=text}
end
-- A message (hex) as its parts (hex, the section payloads in order), or nil and why.
function K.parts(id,message)
 if not integer(id,1,255) or not hex_ok(message) or message=='' then return nil,'part_field' end
 local data=2*K.PART_DATA
 local count=math.ceil(#message/data)
 if count>K.PARTS_MAX then return nil,'too_long' end
 local out={}
 for i=1,count do
  out[i]=string.format('%02x%02x%02x%02x',K.VERSION,id,i,count)..message:sub((i-1)*data+1,i*data)
 end
 return out
end
function K.decode_part(hex)
 if not hex_ok(hex) then return nil,'encoding' end
 local n=#hex/2
 if n<K.PART_HEAD+1 or n>K.PART_HEAD+K.PART_DATA then return nil,'part_length' end
 if tonumber(hex:sub(1,2),16)~=K.VERSION then return nil,'chat_version' end
 local id,index,count=tonumber(hex:sub(3,4),16),tonumber(hex:sub(5,6),16),tonumber(hex:sub(7,8),16)
 if id<1 or count<1 or count>K.PARTS_MAX or index<1 or index>count then return nil,'part_field' end
 return {id=id,index=index,count=count,data=hex:sub(9)}
end

-- Death lines (with the chat, ON BY DEFAULT; native_gate_chat = {deaths = false} turns them off): when a player dies
-- every client shows one system line, at the same tick, from the same simulation facts. The facts: the gate's death pass
-- (players/slots/pilot_death.h: die:k when slot k's ship died with its player aboard, lost:k when it went while the player
-- walked) and X4's own KillEvent for that ship (pdeath_cause_note: X4's kill method and the killer's runtime ID). The
-- names are X4's, read on each client at that tick (the killer ship's and its owner faction's, the sector's, the Tide's
-- own text), so each client shows them in its own language. K.death_cause maps the facts to a cause, K.death_line
-- builds the line; the HUD colours the victim and a killing player in their slot colours.
--   facts: lost (true: the ship went without its player), method (X4's kill method, nil: no kill event came), killer
--   ('known' a ship, station or other object of the world; 'gone' it had a killer that no longer exists; 'env' a part
--   of space such as a region; nil none), by (the slot whose ship killed it), self (the victim's own ship), who and of
--   (the killer's name and its owner's), short (its owner's short name: X4's "XEN M" reads "Xenon M"), tide (the ship
--   was in the Tide's systems), at (the sector's name). The Tide:
--   no killer (a region's damage names no attacker: U::DamageEvent +0x60 is 0) and kill method 6 or 0, in its systems.
--   cause: code, by, who, of, at, lost. Codes and lines (V the victim, J a player, N/F names):
--     player  V was killed by J            pcrash    V crashed into J        ship  V was killed by N of F (or by F N)
--     crash   V crashed into N             tide      V was killed by the Tide (X4's own name of it)
--     hazard  V was killed by a hazard in S   collision V died in a collision  air   V ran out of air
--     sd      V was destroyed with their ship (self-destruct)   killed  V was killed (its killer is gone)   died  V died
--     lost:   V's ship was destroyed [by J | by N of F | by the Tide]
K.KILL={unknown=0,collected=1,collided=2,contextkilled=3,detached=4,dismantled=5,hitbyareadamage=6,hitbybomb=7,
 hitbybullet=8,hitbymine=9,hitbymissile=10,lowattentionattack=11,recycling=12,removed=13,selfdestructed=14,suffocated=15,
 targetpointdiscarded=16,timedout=17,venturecaptured=18,venturekilled=19,weaponswap=20}   -- X4.exe's killmethod table order
K.DEATH_CODES={player=1,pcrash=2,ship=3,crash=4,tide=5,hazard=6,collision=7,air=8,sd=9,killed=10,died=11}
K.DEATH_NAME_CHARS,K.DEATH_NAME_BYTES=48,144
K.TIDE_CLUSTER='cluster_500_'   -- Tides of Avarice: Avarice I, IV and V (cluster_500_sector00N_macro), the Tide's systems
K.TIDE_TEXT={30251,1}            -- X4's own name of it ("The Tide")
-- A name in a death line: the text rules, at most 48 characters.
function K.death_name(text) return K.clean(text,K.DEATH_NAME_CHARS,K.DEATH_NAME_BYTES) end
-- X4's name of the Tide in the middle of a line: English "The Tide" -> "the Tide" (X4's text starts a sentence).
function K.tide_name(text)
 text=K.death_name(text)
 if text=='' then return 'the Tide' end
 local rest=text:match('^The (.+)$')
 return rest and 'the '..rest or text
end
function K.death_cause(f)
 f=type(f)=='table' and f or {}
 local m=tonumber(f.method)
 local d={code='died',lost=f.lost==true}
 local by=integer(f.by,1,8) and not f.self and f.by or nil
 if m==K.KILL.selfdestructed then d.code='sd'
 elseif by then d.code=m==K.KILL.collided and 'pcrash' or 'player';d.by=by
 elseif f.killer=='known' and not f.self and K.death_name(f.who)~='' then
  d.code=m==K.KILL.collided and 'crash' or 'ship';d.who=K.death_name(f.who);d.of=K.death_name(f.of)
  -- X4 names a ship of some factions with their short name first ("XEN M" of Xenon): the faction's name there instead
  -- ("Xenon M"), and no " of Xenon" after it
  local short=K.death_name(f.short)
  if short~='' and d.of~='' and #d.who>#short+1 and d.who:sub(1,#short+1)==short..' ' then
   d.who=K.death_name(d.of..' '..d.who:sub(#short+2));d.of=''
  end
 elseif f.killer=='gone' and not f.self then d.code='killed'
 elseif f.tide and f.killer~='known' and (m==K.KILL.hitbyareadamage or m==K.KILL.unknown) then   -- the Tide's damage field
  d.code='tide';d.who=K.tide_name(f.tide_name)                                                -- names no attacker
 elseif m==K.KILL.hitbyareadamage then d.code='hazard';d.at=K.death_name(f.at)
 elseif m==K.KILL.collided then d.code='collision'
 elseif m==K.KILL.suffocated then d.code='air' end
 for _,k in ipairs({'who','of','at'}) do if d[k]=='' then d[k]=nil end end
 return d
end
-- The line: a list of {text, role}; role 'victim', 'player' (the killing player), 'name' (X4's names), 'plain'.
-- victim: the victim's name; by_name: the killing player's name (its slot's name now).
function K.death_line(d,victim,by_name)
 local s={{victim,'victim'}}
 local function add(t,role) s[#s+1]={t,role or 'plain'} end
 local function killer()
  if d.code=='player' or d.code=='pcrash' then add(by_name or K.default_name(d.by or 0),'player')
  else add(d.who or '?','name');if d.code=='ship' and d.of then add(' of ');add(d.of,'name') end end
 end
 if d.lost then
  add("'s ship was destroyed")
  if d.code=='player' or d.code=='pcrash' or d.code=='ship' or d.code=='crash' or d.code=='tide' then add(' by ');killer() end
  return s
 end
 if d.code=='player' or d.code=='ship' or d.code=='tide' then add(' was killed by ');killer()
 elseif d.code=='pcrash' or d.code=='crash' then add(' crashed into ');killer()
 elseif d.code=='hazard' then add(' was killed by a hazard');if d.at then add(' in ');add(d.at,'name') end
 elseif d.code=='collision' then add(' died in a collision')
 elseif d.code=='air' then add(' ran out of air')
 elseif d.code=='sd' then add(' was destroyed with their ship')
 elseif d.code=='killed' then add(' was killed')
 else add(' died') end
 return s
end
function K.death_plain(segments)
 local out={}
 for _,p in ipairs(segments) do out[#out+1]=p[1] end
 return table.concat(out)
end
-- A cause in the history (the join package): code|by|who|of|at|die-or-lost, the names percent-encoded.
local function unpct(s) return (s:gsub('%%(%x%x)',function(h) return string.char(tonumber(h,16)) end)) end
function K.death_text(d)
 return table.concat({d.code,d.by and tostring(d.by) or '',K.pct(d.who or ''),K.pct(d.of or ''),K.pct(d.at or ''),d.lost and 'lost' or 'die'},'|')
end
function K.death_read(text)
 if type(text)~='string' then return nil end
 local code,by,who,of,at,how=text:match('^(%l+)|(%d?)|([%w%._~%-%%]*)|([%w%._~%-%%]*)|([%w%._~%-%%]*)|(%l+)$')
 if not code or not K.DEATH_CODES[code] or (how~='die' and how~='lost') then return nil end
 local d={code=code,lost=how=='lost'}
 if code=='player' or code=='pcrash' then
  d.by=tonumber(by)
  if not integer(d.by,1,8) then return nil end
 elseif by~='' then return nil end
 d.who,d.of,d.at=K.death_name(unpct(who)),K.death_name(unpct(of)),K.death_name(unpct(at))
 for _,k in ipairs({'who','of','at'}) do if d[k]=='' then d[k]=nil end end
 return d
end

-- The players' colours (/color; native_gate_chat = {colors = false} turns them off). Presentation only, decided in the
-- section's apply: the same asks at the same tick in the same order of the slots, so the same answer on every client.
-- A colour is its number in the palette (native_gate_ui_replay_core.lua PLAYER_PALETTE: twelve, the first eight the
-- slots' own). claims[k] = {c = the colour, s = how strong} for a slot that asked and got it; a slot without one has its
-- own colour, or while another player has that, the first nobody has (the four that are no slot's own first).
-- An ask's text: a colour's name or 'reset', and before the name, for what a client says by itself at its start:
--   '+'  its player had this colour in the round this one goes on with (strength 2, as a typed one)
--   '?'  its player chose this colour in another game (strength 1)
-- At the start both go before a colour a slot only has as its own, and '+' before '?': after a Resync everybody has what
-- they had, whoever speaks first. A typed one, and every ask once somebody joined the running game, gets only a colour
-- nobody has.
function K.colors_of(claims,slots,count)
 local out,used={},{}
 for k=1,slots do local c=claims[k];if c then out[k]=c.c;used[c.c]=k end end
 for k=1,slots do if not out[k] and k<=count and not used[k] then out[k]=k;used[k]=k end end
 for k=1,slots do
  if not out[k] then
   for i=0,count-1 do
    local c=(8+i)%count+1
    if not used[c] then out[k]=c;used[c]=k;break end
   end
   out[k]=out[k] or k
  end
 end
 return out,used
end
-- The colour (its number) of a word in a palette ({name, ...} each), or nil.
function K.color_named(palette,word)
 for i,c in ipairs(palette or {}) do if c.name==word then return i end end
 return nil
end

-- The join package's text of the history: printable hex (session/join/join.h join_lua_put takes ASCII 32..126 only).
-- Count u8, each entry tick u32 | slot u8 | kind u8 (1 say, 2 me, 3 name, 4 joined, 5 died) | name length u8 | name | text
-- length u16 | text (died: K.death_text), then the slots' current names: count u8, each length u8 | name, then their
-- colours (K.colors_of's claims): count u8, each colour u8 (0: none) | strength u8. Little endian.
local HISTORY_KIND={say=1,me=2,name=3,joined=4,died=5,respawn=6,color=7}
local HISTORY_NAMES={'say','me','name','joined','died','respawn','color'}
local function le(v,n) local out={};for _=1,n do out[#out+1]=string.format('%02x',v%256);v=math.floor(v/256) end;return table.concat(out) end
function K.history_text(history,names,slots,claims)
 local parts={string.format('%02x',#history)}
 for _,e in ipairs(history) do
  parts[#parts+1]=le(e.tick,4)..string.format('%02x%02x%02x',e.slot,HISTORY_KIND[e.kind],#e.name)..tohex(e.name)..le(#e.text,2)..tohex(e.text)
 end
 parts[#parts+1]=string.format('%02x',slots)
 for k=1,slots do local name=names[k] or '';parts[#parts+1]=string.format('%02x',#name)..tohex(name) end
 parts[#parts+1]=string.format('%02x',slots)
 for k=1,slots do local c=claims and claims[k];parts[#parts+1]=string.format('%02x%02x',c and c.c or 0,c and c.s or 0) end
 return table.concat(parts)
end
-- The history, names and colours back from that text, or nil and why (never an error: a joiner plays on without its history).
function K.history_read(text)
 if not hex_ok(text) then return nil,'encoding' end
 local at=1
 local function take(n) local s=text:sub(at,at+2*n-1);if #s<2*n then error('short',0) end;at=at+2*n;return s end
 local function u(n) local s,v=take(n),0;for i=n,1,-1 do v=v*256+tonumber(s:sub(2*i-1,2*i),16) end;return v end
 local ok,history,names,claims=pcall(function()
  local history,names,claims={},{},{}
  for _=1,u(1) do
   local e={tick=u(4),slot=u(1),kind=HISTORY_NAMES[u(1)]}
   e.name=K.clean_name(fromhex(take(u(1))))
   e.text=fromhex(take(u(2)))
   if e.kind=='died' then
    e.death=K.death_read(e.text)
    if not e.death then error('entry',0) end
    e.text=K.death_text(e.death)
   else e.text=K.clean(e.text) end
   if not e.kind or e.slot<1 or e.slot>8 then error('entry',0) end
   history[#history+1]=e
  end
  for k=1,u(1) do local name=K.clean_name(fromhex(take(u(1))));names[k]=name~='' and name or nil end
  for k=1,u(1) do local c,s=u(1),u(1);if c>0 then claims[k]={c=c,s=s} end end
  if at<=#text then error('trailing',0) end
  return history,names,claims
 end)
 if not ok then return nil,tostring(history) end
 return history,names,claims
end

-- The input section of one client (the multiplexer's adapter: apply, proposal, refused) and its sender.
-- o: slot (this client's), clients, tick_hz (the session's steps per second), log(text) (one NATIVE_GATE row),
-- on_entry(entry) (optional: every line and tick event as it is applied, for the HUD), now() (optional: real seconds,
-- the sender's rate window), palette (optional: the players' colours, {name, ...} each; without it no colours),
-- on_color(k,answer) (optional: every ask for a colour as it is decided).
-- An entry: {tick, slot, kind = 'say'|'me'|'name'|'joined'|'died'|'color', name (the slot's name then), text (kind 'name':
-- the name before; 'died': K.death_text of its cause; 'color': the colour's name), death (kind 'died': the cause)}. Applied entries are the same on every
-- client (a death's X4 names in each client's language); the last K.HISTORY of them go into a join package.
function K.section(o)
 assert(integer(o.slot,1,8) and integer(o.clients,1,8) and type(o.log)=='function','chat section needs slot, clients and log')
 local hz=tonumber(o.tick_hz) or 30
 local now=o.now or function() return 0 end
 local S={slot=o.slot,clients=o.clients,pending={},current=nil,next_id=0,rx={},names={},history={},recv={},sent_at={},
  applied=0,parts_sent=0,lines=0,refusals=0,last_tick=0,claims={},palette=type(o.palette)=='table' and #o.palette>=8 and o.palette or nil}
 local function log(text) pcall(o.log,text) end
 -- names-1: the same name twice in one game (two Steam accounts of one name) shows as "Name (2)", "Name (3)" by slot
 -- order: every client has the same names, so every client shows the same (only the shown name; the kept one is as told).
 function S.name_of(k)
  local name=S.names[k]
  if not name then return K.default_name(k) end
  local key,n=name:lower(),1
  for j=1,k-1 do local other=S.names[j];if other and other:lower()==key then n=n+1 end end
  if n==1 then return name end
  local tail=' ('..n..')'
  return K.clean(name,K.NAME_CHARS-#tail,K.NAME_BYTES-#tail,true)..tail
 end
 -- Player k's name as the texts on the screen say it (name: another one of k's, such as a chat line's at its time). A
 -- name with nothing in it X4 can draw, or one that looks like another player's, has the player's number behind it:
 -- "? (player 2)". Only what is drawn: the chat's own names, the logs, the companies and the saves keep the name as it is.
 function S.shown(k,name)
  local raw=name or S.names[k]
  if not raw then return K.default_name(k) end
  local look,read,lost=K.look(raw)
  if lost==0 then return name or S.name_of(k) end
  local number=read==0
  for j=1,S.clients or 0 do number=number or j~=k and S.names[j]~=nil and K.look(S.names[j])==look end
  return number and raw..' (player '..k..')' or raw
 end
 local function tell(e)
  if o.on_entry then
   local ok,why=pcall(o.on_entry,e)
   if not ok then log('CHAT_ERROR on_entry '..tostring(why)) end
  end
 end
 local function push(e)
  S.history[#S.history+1]=e
  while #S.history>K.HISTORY do table.remove(S.history,1) end
  S.lines=S.lines+1
  tell(e)
 end
 -- This client's line (or name change) for the wire. Returns true (and 'cut' when the text was shortened) or false and why:
 -- 'empty', 'name', 'busy' (K.PENDING_MAX lines wait), 'rate' (K.SEND_MAX in K.SEND_WINDOW_S).
 function S.say(kind,text,name)
  local bodyless=K.BODYLESS[kind]
  name=K.clean_name(name or S.name_of(S.slot))
  if name=='' then return false,'name' end
  if not bodyless and K.clean(text)=='' then return false,'empty' end
  local t=now()
  while S.sent_at[1] and t-S.sent_at[1]>=K.SEND_WINDOW_S do table.remove(S.sent_at,1) end
  if #S.sent_at>=K.SEND_MAX then return false,'rate' end
  if #S.pending+(S.current and 1 or 0)>=K.PENDING_MAX then return false,'busy' end
  local message,why=K.encode_message(kind,name,text)
  if not message then return false,why end
  S.next_id=S.next_id%255+1
  local parts=assert(K.parts(S.next_id,message))
  S.pending[#S.pending+1]={id=S.next_id,parts=parts,at=1,kind=kind}
  S.sent_at[#S.sent_at+1]=t
  local cut=not bodyless and K.clean(text)~=K.clean(text,1e9,1e9)
  return true,cut and 'cut' or nil
 end
 function S.busy() return S.current~=nil or #S.pending>0 end
 -- The multiplexer asks once per report tick with the hex characters left in this client's blob.
 function S.proposal(tick,budget)
  if not S.current then S.current=table.remove(S.pending,1) end
  local c=S.current
  if not c then return nil end
  local part=c.parts[c.at]
  if budget and #part>budget then return nil end   -- the next tick has room (chat comes after every input of the simulation)
  S.last={tick=tick,message=c,at=c.at}
  c.at=c.at+1
  S.parts_sent=S.parts_sent+1
  if c.at>#c.parts then
   log('CHAT_SENT tick='..tick..' slot='..S.slot..' id='..c.id..' parts='..#c.parts..' kind='..c.kind)
   S.current=nil
  end
  return part
 end
 -- The multiplexer refused the part it was given (no room after all): it goes again next tick.
 function S.refused(tick,why)
  local l=S.last
  if l and l.tick==tick then
   l.message.at=l.at
   if S.current~=l.message then
    if S.current then table.insert(S.pending,1,S.current) end
    S.current=l.message
   end
   S.last=nil
  end
  log('CHAT_PART_REFUSED tick='..tick..' reason='..tostring(why))
 end
 local function refuse(tick,k,why)
  S.refusals=S.refusals+1
  log('CHAT_REFUSED tick='..tick..' slot='..k..' reason='..why)
 end
 -- The slots' colours now ({slot = number}) and who has each ({number = slot}); nil without a palette.
 function S.colors()
  if not S.palette then return nil end
  return K.colors_of(S.claims,S.clients,#S.palette)
 end
 -- Slot k's ask for a colour. Returns {ok, c (the colour asked for), name, by (who has it), mark, was, now}.
 local function color_ask(k,text)
  local mark,word=text:match('^([+?]?)(%l+)$')
  local before,used=S.colors()
  local a={ok=false,mark=mark or '',name=word,was=before[k],now=before[k]}
  if word=='reset' then a.c=k elseif word then a.c=K.color_named(S.palette,word) end
  if not a.c then a.why='unknown';return a end
  local h=used[a.c]
  if h==k then h=nil end
  local strength=mark=='?' and 1 or 2
  if h then
   local held=S.claims[h]
   if word=='reset' then
    if held then a.by=h end                                  -- a slot that only stands in for its own gives it back
   elseif mark=='' or S.running or held and held.s>=strength then a.by=h end
   if a.by then a.why='taken';return a end
   S.claims[h]=nil
  end
  S.claims[k]=word~='reset' and {c=a.c,s=strength} or nil
  a.ok=true;a.now=S.colors()[k]
  return a
 end
 local function complete(tick,k,message)
  local m,why=K.decode_message(message)
  if not m then return refuse(tick,k,why) end
  local window=K.RECV_WINDOW_S*hz
  local recv=S.recv[k] or {}
  S.recv[k]=recv
  while recv[1] and tick-recv[1]>=window do table.remove(recv,1) end
  if #recv>=K.RECV_MAX then return refuse(tick,k,'rate') end
  recv[#recv+1]=tick
  local e={tick=tick,slot=k,kind=m.kind,name=m.name,text=m.text}
  if m.kind=='name' then
   e.old=S.name_of(k)
   if e.old==m.name then return end   -- no change: nothing to show
   e.text=e.old                       -- a name change's text is the name before (so the history keeps it)
  end
  if m.kind~='color' then S.names[k]=m.name end   -- a colour is asked for by itself at the start: no word on the name
  if m.kind=='home' then return tell(e) end   -- no line, nothing for a joiner: its row is CHAT_HOME
  if m.kind=='color' then
   if not S.palette then return refuse(tick,k,'colors_off') end
   local a=color_ask(k,m.text)
   local now=S.colors()
   for i=1,#now do now[i]=S.palette[now[i]].name end
   log(string.format('CHAT_COLOR tick=%d slot=%d ask=%s ok=%s why=%s by=%d now=%s',tick,k,K.pct(m.text),tostring(a.ok),a.why or '-',
    a.by or 0,table.concat(now,',')))
   if o.on_color then
    local ok,why=pcall(o.on_color,k,a)
    if not ok then log('CHAT_ERROR on_color '..tostring(why)) end
   end
   if a.ok and a.mark=='' and a.now~=a.was then e.name,e.text=S.name_of(k),S.palette[a.now].name;push(e) end   -- a typed one: a line for everybody
   return
  end
  log(string.format('CHAT tick=%d slot=%d kind=%s name=%s text=%s%s',tick,k,m.kind,K.pct(m.name),K.pct(e.text),
   e.old and ' old='..K.pct(e.old) or ''))
  push(e)
 end
 local function apply(tick,inputs)
  for k=1,#inputs do
   local hex=inputs[k]
   local r=S.rx[k]
   if r and tick-r.tick>K.PART_TIMEOUT_S*hz then
    log('CHAT_PART_LOST tick='..tick..' slot='..k..' id='..r.id..' parts='..#r.data..'/'..r.count)
    S.rx[k]=nil;r=nil
   end
   if hex and hex~='' then
    local p,why=K.decode_part(hex)
    if not p then refuse(tick,k,why)
    elseif p.index==1 then
     if r then log('CHAT_PART_LOST tick='..tick..' slot='..k..' id='..r.id..' parts='..#r.data..'/'..r.count) end
     r={id=p.id,count=p.count,data={p.data},tick=tick}
     S.rx[k]=r
    elseif r and r.id==p.id and r.count==p.count and p.index==#r.data+1 then
     r.data[#r.data+1]=p.data;r.tick=tick
    else
     S.rx[k]=nil;r=nil
     refuse(tick,k,'part_order')
    end
    if r and #r.data==r.count then
     S.rx[k]=nil
     complete(tick,k,table.concat(r.data))
    end
   end
  end
 end
 -- Every client, the admitted payloads of tick (the same everywhere). Nothing it does may stop the session: an error is
 -- one row. Returns nothing (the multiplexer leaves presentation sections out of its receipt anyway).
 function S.apply(tick,inputs)
  if not (integer(tick,1,4294967295) and tick>S.applied) then return nil end
  S.applied=tick
  local ok,why=pcall(apply,tick,inputs)
  if not ok then log('CHAT_ERROR apply tick='..tick..' '..tostring(why)) end
  return nil
 end
 -- A tick event every client applies at the same tick: a drop-in player's handover ('joined'), a player's death ('died',
 -- with its cause from K.death_cause): a line of the history. The row's text is the line as this client shows it.
 function S.event(tick,kind,k,cause)
  if not integer(k,1,8) then return end
  if kind=='joined' then
   S.running=true   -- from here on nobody loses a colour to a newcomer's wish (color_ask)
   log(string.format('CHAT_EVENT tick=%d kind=%s slot=%d name=%s',tick,kind,k,K.pct(S.name_of(k))))
   push({tick=tick,slot=k,kind=kind,name=S.name_of(k),text=''})
  elseif kind=='died' then
   local d=type(cause)=='table' and K.death_read(K.death_text(cause)) or nil   -- the cause as the history keeps it
   if not d then log('CHAT_ERROR death cause slot='..k);return end
   local line=K.death_plain(K.death_line(d,S.name_of(k),d.by and S.name_of(d.by)))
   log(string.format('CHAT_EVENT tick=%d kind=%s slot=%d name=%s cause=%s by=%s lost=%s text=%s',tick,kind,k,K.pct(S.name_of(k)),d.code,
    tostring(d.by or 0),tostring(d.lost),K.pct(line)))
   push({tick=tick,slot=k,kind=kind,name=S.name_of(k),text=K.death_text(d),death=d})
  end
 end
 -- The join package's 'chat' provider: the last lines, the names and the colours, the same text on every saver.
 function S.state_text() return K.history_text(S.history,S.names,S.clients,S.claims) end
 function S.restore_text(text)
  local history,names,claims=K.history_read(text)
  if not history then log('CHAT_HISTORY_REFUSED why='..tostring(names));return end
  S.history,S.names=history,names
  S.claims,S.running={},true
  for k,c in pairs(claims) do if S.palette and S.palette[c.c] then S.claims[k]=c end end
  S.restored=history
  log('CHAT_HISTORY_RESTORED lines='..#history)
 end
 return S
end

-- A test plan's text argument: 'hex:<UTF-8 bytes as hex>' (any characters, through plans that allow few) or the text.
function K.plan_text(v)
 if type(v)~='string' then return nil end
 local h=v:match('^hex:(%x*)$')
 if h and #h%2==0 then return fromhex(h:lower()) end
 return v
end
