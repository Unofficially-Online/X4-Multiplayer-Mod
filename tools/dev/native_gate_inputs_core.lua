-- Protocol 3 input multiplexer: one blob per slot and tick carries pilot records, hit claims and player
-- orders. Pure Lua, no engine calls (LuaJIT-tested). The blob format is the container of
-- src/native/engine/determinism/physics/hit_claims.h (input_mux_decode/encode, hit_payload_decode); this file is
-- its Lua mirror, tools/dev/native_gate_inputs.py the Python reference. Report:
-- reports/LOCKSTEP-INPUT-MUX-20261029.txt.
--   ''                       no input
--   28 bytes starting 0x01   pilot record v1 alone (legacy form)
--   starting 0x50 'P'        player orders v1 alone (legacy form)
--   0x4d 'M', version 1, sections kind u8 | length u8 | payload, kinds strictly ascending:
--     0x01 pilot (28 bytes, version byte 1), 0x48 'H' hit claims, 0x4e 'N' nav mesh report (4 bytes,
--     native_gate_nav_mesh_release 'agreed'), 0x4f 'O' nav octree report (20 bytes,
--     native_gate_nav_octree 'agreed'), 0x4a 'J' hot join record (session/join/join.h, native_gate_join_core.lua,
--     version byte 1), 0x50 'P' orders (own v1 bytes), 0x53 'S' stock piloting
--     record (players/input/pilot_stock.h, version byte 3), 0x55 'U' UI replay events
--     (presentation/ui/replay/ui_replay.h, version byte 1), 0x58 'X' relayed UI FFI calls (presentation/ui/replay/ui_exports.h,
--     version byte 1, then records: length u8, export index u16, encoded arguments), 0x59 'Y' hybrid
--     sector record (determinism/attention/hybrid.h, native_gate_hybrid, version byte 1), 0x43 'C' chat between the players
--     (native_gate_chat_core.lua, version byte 1: presentation only, see K.PRESENTATION), 0x56 'V' periodic save report
--     (9 bytes: version 1, the save's tick u32 LE, this client's X4 save call in ms u32 LE, or from 0xfd000000 on how a save went; the probe's
--     report_heard), 0x5a 'Z' the sectors a player's map shows
--     (native_gate_map_fresh_core.lua: version byte 1, then 1..4 changes of 6 bytes), 0x49 'I' runtime ID recycling cells
--     (lockstep_runtime_ids.h rrc_report_text, native_gate_runtime_ids_recycle: version byte 1, round u32, first cell u16, count u8,
--     then 14 bytes a cell; the probe's section adapter)
-- A container holding only a channel that has a legacy form is refused: one encoding per content.
X4LAN_INPUT_MUX_CORE={}
-- Section 0x49 carries runtime ID recycling cells in protocol 3.
local K=X4LAN_INPUT_MUX_CORE
K.TAG,K.VERSION=0x4d,1
K.MAX_BYTES=240                 -- INPUT_MUX_MAX; the wire carries 480 hex per slot and tick
K.MAX_HEX=2*K.MAX_BYTES
K.PILOT_BYTES,K.PILOT_VERSION=28,1
K.HITS_MAX,K.HIT_WINDOW=14,24
K.HIT_LOT_VERSION,K.HIT_LOT_HEAD,K.HIT_LOT_TARGET,K.HIT_LOT_CLAIM,K.HIT_LOT_SPREAD=2,4,8,16,31
K.HIT_BYTES,K.HIT_VERSION,K.HITS_OLD_MAX=26,1,8   -- the first form of a claim, read only
K.HIT_NAMES_VERSION,K.HIT_NAMES_HEAD,K.HIT_NAMED_MAX,K.HIT_NAMES_PLACES,K.HIT_NAMES_WORDS=3,4,32,128,4096   -- hit_native/names.h
K.INCOMING,K.OUTGOING=1,2
K.KIND={pilot=0x01,chat=0x43,hits=0x48,ids=0x49,join=0x4a,navmesh=0x4e,octree=0x4f,orders=0x50,stock=0x53,ui=0x55,save=0x56,ffi=0x58,hybrid=0x59,mapview=0x5a}
K.SECTIONS={'pilot','chat','hits','ids','join','navmesh','octree','orders','stock','ui','save','ffi','hybrid','mapview'}   -- wire order (ascending kind)
K.PRIORITY={'join','save','stock','ui','ffi','pilot','orders','hits','chat','navmesh','octree','mapview','ids','hybrid'}   -- default packing order (hot join records
                                                              -- first: rare, small, a join waits for them; a save report (9 bytes,
                                                              -- once per periodic save) after them; stock flies a slot;
                                                              -- relayed UI calls follow the UI events; a chat part (at most 52
                                                              -- bytes, only while a line is sent) after every input of the
                                                              -- simulation; the nav mesh report (6 bytes with its header, only
                                                              -- while a build waits for agreement), octree, the map's changes (at most 27 bytes, only when the list
                                                              -- changes) and the hybrid record, which shrinks to its
                                                              -- budget, take the room left; the runtime ID recycling
                                                              -- cells, cumulative, wait for room before the hybrid record)
-- Presentation-only sections: their payload never reaches the simulation and never the declared state. The multiplexer
-- hands them to their adapter but leaves them out of its receipt (the digest data): a tick's receipt is byte for byte the
-- same with or without them. A client that has not registered such a section skips it (the rest of that slot's blob is
-- applied as usual); every other unregistered section refuses the whole blob.
K.PRESENTATION={chat=true}
K.FFI_VERSION=1
K.STOCK_VERSION=5
K.UI_VERSION=1
K.HYBRID_VERSION=1
K.JOIN_VERSION=1
K.CHAT_VERSION=1
K.SAVE_VERSION,K.SAVE_BYTES=1,9
K.OCTREE_BYTES=20
K.NAVMESH_BYTES=4
K.MAPVIEW_VERSION,K.MAPVIEW_OP,K.MAPVIEW_MAX=1,6,25
K.IDS_VERSION,K.IDS_HEAD,K.IDS_CELL=1,8,14
K.ZERO=string.rep('0',16)

local function hex_ok(h) return type(h)=='string' and #h%2==0 and not h:find('[^0-9a-f]') end
local function byte(h,i) return tonumber(h:sub(2*i-1,2*i),16) end   -- 1-based byte index
local function integer(v,lo,hi) return type(v)=='number' and v==math.floor(v) and v>=lo and v<=hi end
K.integer=integer
local function mapview_ok(hex) local n=#hex/2;return n>K.MAPVIEW_OP and n<=K.MAPVIEW_MAX and (n-1)%K.MAPVIEW_OP==0 and byte(hex,1)==K.MAPVIEW_VERSION end
local function ids_ok(hex) local n=#hex/2;return n>=K.IDS_HEAD+K.IDS_CELL and (n-K.IDS_HEAD)%K.IDS_CELL==0 and byte(hex,1)==K.IDS_VERSION and byte(hex,8)==(n-K.IDS_HEAD)/K.IDS_CELL end
local function id_ok(id) return type(id)=='string' and #id==16 and not id:find('[^0-9a-f]') and id~=K.ZERO end

-- Blob (lowercase hex) -> {pilot=hex,hits=hex,orders=hex} (absent sections nil) or nil,reason.
-- Reasons equal input_mux_decode's; 'encoding' is the Lua-only text check.
function K.decode(hex)
 if not hex_ok(hex) then return nil,'encoding' end
 local n=#hex/2
 if n>K.MAX_BYTES then return nil,'too_long' end
 if n==0 then return {} end
 local first=byte(hex,1)
 if first==K.KIND.pilot then
  if n~=K.PILOT_BYTES then return nil,'pilot_length' end
  return {pilot=hex}
 end
 if first==K.KIND.orders then return {orders=hex} end
 if first~=K.TAG then return nil,'channel' end
 if n<2 or byte(hex,2)~=K.VERSION then return nil,'version' end
 local out,last,count,at={},0,0,3
 while at<=n do
  if n-at+1<2 then return nil,'truncated' end
  local kind,length=byte(hex,at),byte(hex,at+1)
  at=at+2
  if kind<=last then return nil,'order' end
  if length==0 or length>n-at+1 then return nil,'section_length' end
  local payload=hex:sub(2*at-1,2*(at+length-1))
  if kind==K.KIND.pilot then
   if length~=K.PILOT_BYTES or byte(hex,at)~=K.PILOT_VERSION then return nil,'pilot_length' end
   out.pilot=payload
  elseif kind==K.KIND.hits then out.hits=payload
  elseif kind==K.KIND.join then
   if byte(hex,at)~=K.JOIN_VERSION then return nil,'join_version' end
   out.join=payload
  elseif kind==K.KIND.navmesh then
   if length~=K.NAVMESH_BYTES then return nil,'navmesh_length' end
   out.navmesh=payload
  elseif kind==K.KIND.octree then
   if length~=K.OCTREE_BYTES then return nil,'octree_length' end
   out.octree=payload
  elseif kind==K.KIND.orders then
   if byte(hex,at)~=K.KIND.orders then return nil,'orders_channel' end
   out.orders=payload
  elseif kind==K.KIND.stock then
   if byte(hex,at)~=K.STOCK_VERSION then return nil,'stock_version' end
   out.stock=payload
  elseif kind==K.KIND.ui then
   if byte(hex,at)~=K.UI_VERSION then return nil,'ui_version' end
   out.ui=payload
  elseif kind==K.KIND.ffi then
   if byte(hex,at)~=K.FFI_VERSION then return nil,'ffi_version' end
   out.ffi=payload
  elseif kind==K.KIND.hybrid then
   if byte(hex,at)~=K.HYBRID_VERSION then return nil,'hybrid_version' end
   out.hybrid=payload
  elseif kind==K.KIND.chat then
   if byte(hex,at)~=K.CHAT_VERSION then return nil,'chat_version' end
   out.chat=payload
  elseif kind==K.KIND.save then
   if length~=K.SAVE_BYTES or byte(hex,at)~=K.SAVE_VERSION then return nil,'save_length' end
   out.save=payload
  elseif kind==K.KIND.mapview then
   if not mapview_ok(payload) then return nil,'mapview_length' end
   out.mapview=payload
  elseif kind==K.KIND.ids then
   if not ids_ok(payload) then return nil,'ids_length' end
   out.ids=payload
  else return nil,'kind' end
  last=kind;count=count+1;at=at+length
 end
 if count==0 or (count==1 and not out.hits and not out.navmesh and not out.octree and not out.stock and not out.ui and not out.ffi and not out.hybrid and not out.join and not out.chat and not out.save and not out.mapview and not out.ids) then return nil,'noncanonical' end
 return out
end
-- Shape of one section payload as the decoder requires it.
function K.section_ok(name,hex)
 if not hex_ok(hex) or hex=='' or #hex/2>255 then return false,'section_length' end
 if name=='pilot' then return #hex==2*K.PILOT_BYTES and byte(hex,1)==K.PILOT_VERSION,'pilot_length' end
 if name=='orders' then return byte(hex,1)==K.KIND.orders,'orders_channel' end
 if name=='hits' then local ok,why=K.hits_decode(hex);return ok~=nil,why end
 if name=='navmesh' then return #hex==2*K.NAVMESH_BYTES,'navmesh_length' end
 if name=='octree' then return #hex==2*K.OCTREE_BYTES,'octree_length' end
 if name=='stock' then return byte(hex,1)==K.STOCK_VERSION,'stock_version' end
 if name=='ui' then return byte(hex,1)==K.UI_VERSION,'ui_version' end
 if name=='ffi' then return byte(hex,1)==K.FFI_VERSION,'ffi_version' end
 if name=='hybrid' then return byte(hex,1)==K.HYBRID_VERSION,'hybrid_version' end
 if name=='join' then return byte(hex,1)==K.JOIN_VERSION,'join_version' end
 if name=='chat' then return byte(hex,1)==K.CHAT_VERSION,'chat_version' end
 if name=='save' then return #hex==2*K.SAVE_BYTES and byte(hex,1)==K.SAVE_VERSION,'save_length' end
 if name=='mapview' then return mapview_ok(hex),'mapview_length' end
 if name=='ids' then return ids_ok(hex),'ids_length' end
 return false,'kind'
end
-- Sections -> canonical blob ('' when empty) or nil,reason. encode(decode(x)) == x for every valid x.
function K.encode(sections)
 sections=sections or {}
 local count=0
 for name,hex in pairs(sections) do
  if not K.KIND[name] then return nil,'kind' end
  local ok,why=K.section_ok(name,hex)
  if not ok then return nil,why end
  count=count+1
 end
 if count==0 then return '' end
 if count==1 and not sections.hits and not sections.navmesh and not sections.octree and not sections.stock and not sections.ui and not sections.ffi and not sections.hybrid and not sections.join and not sections.chat and not sections.save and not sections.mapview and not sections.ids then
  local hex=sections.pilot or sections.orders
  if #hex>K.MAX_HEX then return nil,'too_long' end
  return hex
 end
 local parts,size={string.format('%02x%02x',K.TAG,K.VERSION)},2
 for _,name in ipairs(K.SECTIONS) do
  local hex=sections[name]
  if hex then
   size=size+2+#hex/2
   if size>K.MAX_BYTES then return nil,'too_long' end
   parts[#parts+1]=string.format('%02x%02x',K.KIND[name],#hex/2)..hex
  end
 end
 return table.concat(parts)
end
-- Encoded size in bytes of a section set (no validation).
function K.size(sections)
 local count,bytes=0,0
 for _,hex in pairs(sections) do count=count+1;bytes=bytes+#hex/2 end
 if count==0 then return 0 end
 if count==1 and not sections.hits and not sections.navmesh and not sections.octree and not sections.stock and not sections.ui and not sections.ffi and not sections.hybrid and not sections.join and not sections.chat and not sections.save and not sections.mapview and not sections.ids then return bytes end
 return 2+2*count+bytes
end

-- Hits payload (hit_payload_encode/decode), a lot, little endian: count u8 1..14, 2<<4|targets, the oldest claim's
-- observe16, the targets' portable IDs u64 each once in the order in which the claims name them, then 16-byte claims: ticks
-- after the oldest (5 bits), which target (4 bits), 1 bit for outgoing; projectile key u64; point 3 x int16 (1/8 m in the
-- target frame, -32768 invalid). The first form, read only: count u8 1..8, then 26-byte claims: 1<<4|kind, flags 0,
-- observe16, projectile key, target, point. IDs are 16-hex big-endian strings in Lua.
local function le(hex16) local out={};for i=8,1,-1 do out[#out+1]=hex16:sub(2*i-1,2*i) end;return table.concat(out) end
local function u16le(v) return string.format('%02x%02x',v%256,math.floor(v/256)) end
-- The targets of the first claims that go into `room` bytes together, which one each claim names, the ticks from the first
-- claim to the oldest (0 or less) and how many claims these are.
local function hits_gather(claims,room)
 local targets,known,which,oldest,newest,count={},{},{},0,0,0
 for i=1,math.min(#claims,K.HITS_MAX) do
  local c=claims[i]
  local at=(c.observe16-claims[1].observe16)%65536;if at>=32768 then at=at-65536 end
  local from,last=math.min(oldest,at),math.max(newest,at)
  local named=#targets+(known[c.target] and 0 or 1)
  if last-from>K.HIT_LOT_SPREAD or K.HIT_LOT_HEAD+named*K.HIT_LOT_TARGET+i*K.HIT_LOT_CLAIM>room then break end
  if not known[c.target] then targets[named]=c.target;known[c.target]=named end
  which[i],oldest,newest,count=known[c.target],from,last,i
 end
 return targets,which,oldest,count
end
function K.hits_fit(claims,room) return (select(4,hits_gather(claims,room))) end
function K.hits_encode(claims)
 if type(claims)~='table' or #claims<1 or #claims>K.HITS_MAX then return nil,'count' end
 local parts,seen,points={},{},{}
 for _,c in ipairs(claims) do
  if c.kind~=K.INCOMING and c.kind~=K.OUTGOING then return nil,'claim' end
  if not integer(c.observe16,0,65535) then return nil,'claim' end
  if not id_ok(c.projectile) or not id_ok(c.target) then return nil,'identity' end
  if seen[c.projectile] then return nil,'duplicate' end
  seen[c.projectile]=true
  local p=c.point
  if type(p)~='table' or #p~=3 then return nil,'point' end
  local point={}
  for i=1,3 do
   if not integer(p[i],-32767,32767) then return nil,'point' end
   point[i]=u16le(p[i]<0 and p[i]+65536 or p[i])
  end
  points[#points+1]=table.concat(point)
 end
 local targets,which,oldest,count=hits_gather(claims,K.MAX_BYTES-4)
 if count<#claims then return nil,'room' end
 local first=(claims[1].observe16+oldest)%65536
 parts[1]=string.format('%02x%02x',count,K.HIT_LOT_VERSION*16+#targets)..u16le(first)
 for _,target in ipairs(targets) do parts[#parts+1]=le(target) end
 for i,c in ipairs(claims) do
  parts[#parts+1]=u16le((c.observe16-first)%65536+32*(which[i]-1)+(c.kind==K.OUTGOING and 512 or 0))..le(c.projectile)..points[i]
 end
 return table.concat(parts)
end
local function hits_lot_decode(hex,n,count)
 local named=byte(hex,2)%16
 if n<K.HIT_LOT_HEAD or count>K.HITS_MAX or named<1 or named>count or n~=K.HIT_LOT_HEAD+named*K.HIT_LOT_TARGET+count*K.HIT_LOT_CLAIM then return nil,'length' end
 local function u16(j) return byte(hex,j)+256*byte(hex,j+1) end
 local function id(j) return le(hex:sub(2*j-1,2*(j+7))) end
 local first,targets,claims,has,seen,named_so_far,oldest=u16(3),{},{},{},{},0,K.HIT_LOT_SPREAD
 for k=1,named do
  local target=id(5+(k-1)*K.HIT_LOT_TARGET)
  if target==K.ZERO then return nil,'identity' end
  if has[target] then return nil,'claim' end
  targets[k],has[target]=target,true
 end
 for i=1,count do
  local at=1+K.HIT_LOT_HEAD+named*K.HIT_LOT_TARGET+(i-1)*K.HIT_LOT_CLAIM
  local word=u16(at)
  local after,which=word%32,math.floor(word/32)%16
  if word>=1024 or which>named_so_far or which>=named then return nil,'claim' end
  if which==named_so_far then named_so_far=named_so_far+1 end
  oldest=math.min(oldest,after)
  local c={kind=word>=512 and K.OUTGOING or K.INCOMING,observe16=(first+after)%65536,projectile=id(at+2),target=targets[which+1],point={}}
  for k=1,3 do
   local v=u16(at+10+2*(k-1))
   if v==32768 then return nil,'point' end
   c.point[k]=v>=32768 and v-65536 or v
  end
  if c.projectile==K.ZERO then return nil,'identity' end
  if seen[c.projectile] then return nil,'duplicate' end
  seen[c.projectile]=true
  claims[i]=c
 end
 if named_so_far<named or oldest>0 then return nil,'claim' end
 return claims
end
-- Hits named by their shot's touch (determinism/physics/hit_native/names.h, which alone writes and resolves them): count u8
-- 1..32, 3<<4|1 when a lot follows, the step the ages count from (u16), a word for each hit in rising order: its age above
-- bit 7, its place in that step's list below. What the engine refuses is refused here, or the sender's session ends.
local function hits_names_decode(hex,n,count)
 local more,used=byte(hex,2)%16,K.HIT_NAMES_HEAD+2*count
 if count>K.HIT_NAMED_MAX or more>1 or (more==0 and n~=used) or (more==1 and n<used+2) then return nil,'length' end
 local function u16(j) return byte(hex,j)+256*byte(hex,j+1) end
 local from,claims,last=u16(3),{},-1
 for i=1,count do
  local word=u16(K.HIT_NAMES_HEAD+2*i-1)
  if word>=K.HIT_NAMES_WORDS or word<=last then return nil,'claim' end
  last=word
  claims[i]={kind=K.INCOMING,observe16=(from+math.floor(word/K.HIT_NAMES_PLACES))%65536,place=word%K.HIT_NAMES_PLACES}
 end
 if more==1 then
  local rest=hex:sub(2*used+1)
  if math.floor(byte(rest,2)/16)~=K.HIT_LOT_VERSION then return nil,'length' end
  local others,why=hits_lot_decode(rest,n-used,byte(rest,1))
  if not others then return nil,why end
  for _,c in ipairs(others) do claims[#claims+1]=c end
 end
 return claims
end
function K.hits_decode(hex)
 if not hex_ok(hex) then return nil,'encoding' end
 local n=#hex/2
 local count=n>=1 and byte(hex,1) or 0
 if n<2 or count==0 then return nil,'length' end
 if math.floor(byte(hex,2)/16)==K.HIT_LOT_VERSION then return hits_lot_decode(hex,n,count) end
 if math.floor(byte(hex,2)/16)==K.HIT_NAMES_VERSION then return hits_names_decode(hex,n,count) end
 if count>K.HITS_OLD_MAX or n~=1+count*K.HIT_BYTES then return nil,'length' end
 local claims,seen={},{}
 for i=1,count do
  local at=2+(i-1)*K.HIT_BYTES
  local head,flags=byte(hex,at),byte(hex,at+1)
  if math.floor(head/16)~=K.HIT_VERSION or (head%16~=K.INCOMING and head%16~=K.OUTGOING) or flags~=0 then return nil,'claim' end
  local function u16(j) return byte(hex,j)+256*byte(hex,j+1) end
  local function id(j) return le(hex:sub(2*j-1,2*(j+7))) end
  local c={kind=head%16,observe16=u16(at+2),projectile=id(at+4),target=id(at+12),point={}}
  for k=1,3 do
   local v=u16(at+20+2*(k-1))
   if v==32768 then return nil,'point' end
   c.point[k]=v>=32768 and v-65536 or v
  end
  if c.projectile==K.ZERO or c.target==K.ZERO then return nil,'identity' end
  if seen[c.projectile] then return nil,'duplicate' end
  seen[c.projectile]=true
  claims[i]=c
 end
 return claims
end
-- Observe tick from its low 16 bits for a blob admitted at r (sealed with report r-1), as hit_stage.
function K.hit_observe(observe16,r)
 if r<2 then return nil,'far' end -- hit_stage admits from tick 2
 local back=((r-1)-observe16)%65536
 if back>K.HIT_WINDOW or back>r-1 then return nil,'far' end
 return r-1-back
end

-- The multiplexer: X4LAN_NATIVE_INPUTS for the probe (apply/proposal contract of
-- docs/LOCKSTEP-NSLOT-WIRE.txt) over registered sections. A section adapter keeps that contract
-- for its own payload: apply(tick, inputs, clients, slot) gets inputs[1..N] = this section's
-- payload of every slot ('' when absent) and may return a receipt string; proposal(tick, budget)
-- returns its payload for the local blob (or nil/'') within budget hex characters; optional
-- refused(tick, reason) learns that a proposal was dropped. Registration is per section name with
-- an owner tag; only the same owner may replace a section (UI reload).
function K.mux(log)
 log=log or function() end
 local M={owner='mux',sections={},priority=K.PRIORITY,applied=0,proposed=0,cache=nil,refusals=0,overflows=0}
 function M.register(name,owner,adapter)
  assert(K.KIND[name],'unknown input section '..tostring(name))
  assert(type(owner)=='string' and owner:match('^[a-z][a-z0-9_]*$'),'input section owner tag must be an identifier')
  assert(type(adapter)=='table' and (adapter.apply==nil or type(adapter.apply)=='function') and
   (adapter.proposal==nil or type(adapter.proposal)=='function') and (adapter.refused==nil or type(adapter.refused)=='function') and
   (adapter.reserve==nil or type(adapter.reserve)=='function'),
   'invalid input section adapter '..name)
  local old=M.sections[name]
  assert(not old or old.owner==owner,'input section '..name..' is owned by '..(old and old.owner or '?'))
  M.sections[name]={owner=owner,adapter=adapter}
  log('INPUT_SECTION ARMED section='..name..' owner='..owner)
 end
 -- pilot, orders and hits once each; octree may be listed too, otherwise it is offered last (navmesh, unlisted, just
 -- before it); stock may
 -- be listed too, otherwise it is offered first; ui may be listed too, otherwise it follows stock; ffi
 -- may be listed too, otherwise it follows ui; hybrid may be listed too, otherwise it comes after
 -- everything else.
 function M.set_priority(list)
  assert(type(list)=='table' and #list>=#K.PRIORITY-11 and #list<=#K.PRIORITY,'input priority lists pilot, orders and hits once each')
  local seen,out={},{}
  for _,name in ipairs(list) do
   assert(K.KIND[name] and not seen[name],'input priority lists pilot, orders and hits once each');seen[name]=true;out[#out+1]=name
  end
  assert(seen.pilot and seen.orders and seen.hits,'input priority lists pilot, orders and hits once each')
  if not seen.navmesh then
   local placed=false
   for i,name in ipairs(out) do if name=='octree' then table.insert(out,i,'navmesh');placed=true;break end end
   if not placed then out[#out+1]='navmesh' end
  end
  if not seen.octree then out[#out+1]='octree' end
  if not seen.mapview then out[#out+1]='mapview' end
  if not seen.ids then out[#out+1]='ids' end   -- the runtime ID recycling cells: cumulative, they wait for room
  if not seen.hybrid then out[#out+1]='hybrid' end
  if not seen.stock then table.insert(out,1,'stock') end
  if not seen.ui then
   for i,name in ipairs(out) do if name=='stock' then table.insert(out,i+1,'ui');break end end
  end
  if not seen.ffi then
   for i,name in ipairs(out) do if name=='ui' then table.insert(out,i+1,'ffi');break end end
  end
  -- A periodic save report may be listed too; unlisted it is offered first (9 bytes, once per save).
  if not seen.save then table.insert(out,1,'save') end
  -- Hot join records may be listed too; unlisted they are offered first (rare and small; a join waits for them).
  if not seen.join then table.insert(out,1,'join') end
  -- Chat may be listed too; unlisted it follows the hit claims (after every input of the simulation).
  if not seen.chat then
   for i,name in ipairs(out) do if name=='hits' then table.insert(out,i+1,'chat');break end end
  end
  M.priority=out
 end
 function M.names()
  local out={}
  for _,name in ipairs(K.SECTIONS) do if M.sections[name] then out[#out+1]=name..'/'..M.sections[name].owner end end
  return table.concat(out,',')
 end
 -- Every client, the identical admitted blobs: demultiplex, hand each section its slot list and
 -- fold one canonical receipt (per-slot decode result, then per section present/bytes/receipt).
 function M.apply(tick,inputs,clients,slot)
  assert(integer(tick,1,4294967295) and tick>M.applied,'input mux tick must increase')
  assert(type(inputs)=='table' and #inputs>=1,'input mux needs the admitted blobs')
  M.applied=tick
  local lists,rows={},{}
  for name in pairs(M.sections) do lists[name]={} end
  for k=1,#inputs do
   local s,why=K.decode(inputs[k])
   if s then
    for _,name in ipairs(K.SECTIONS) do
     if s[name] and not M.sections[name] and not K.PRESENTATION[name] then s,why=nil,'unregistered_'..name;break end
    end
   end
   if not s then
    M.refusals=M.refusals+1
    rows[k]=k..':refused_'..why
    log('INPUT_MUX_REFUSED tick='..tick..' slot='..k..' reason='..why)
    s={}
   else
    local kinds={}
    for _,name in ipairs(K.SECTIONS) do if s[name] and not K.PRESENTATION[name] then kinds[#kinds+1]=name end end
    rows[k]=k..':'..(#kinds>0 and table.concat(kinds,'+') or '-')
   end
   for name,list in pairs(lists) do list[k]=s[name] or '' end
  end
  local parts={'INPUTS_1',tostring(tick),table.concat(rows,',')}
  for _,name in ipairs(K.SECTIONS) do
   local section=M.sections[name]
   if section and K.PRESENTATION[name] then
    -- Presentation only: the adapter sees every slot's payload, the receipt (the digest data) nothing of it.
    if section.adapter.apply then section.adapter.apply(tick,lists[name],clients,slot) end
   elseif section then
    local present,bytes=0,0
    for k=1,#inputs do local hex=lists[name][k];if hex~='' then present=present+1;bytes=bytes+#hex/2 end end
    local receipt
    if section.adapter.apply then receipt=section.adapter.apply(tick,lists[name],clients,slot) end
    assert(receipt==nil or type(receipt)=='string','input section '..name..' receipt must be a string')
    parts[#parts+1]=name..':'..present..'/'..bytes
    parts[#parts+1]=receipt or '-'
   end
  end
  return table.concat(parts,'|')
 end
 -- This client's blob for report tick: sections in priority order, each within the bytes left
 -- (container accounting: tag+version, 2 bytes per section header). A payload larger than its
 -- budget is refused for this tick (logged; adapter.refused), later sections are still offered.
 -- Idempotent per tick.
 function M.proposal(tick)
  if tick==M.proposed then return M.cache end
  assert(integer(tick,1,4294967295) and tick>M.proposed,'input mux proposal tick must increase')
  M.proposed=tick
  local chosen,used,late={},2,{}
  local function offer(name,section,budget)
   local hex=section.adapter.proposal(tick,2*budget)
   if hex~=nil and hex~='' then
    local ok,why=K.section_ok(name,hex)
    assert(ok,'invalid '..name..' proposal: '..tostring(why))
    if #hex/2>budget then
     M.overflows=M.overflows+1
     log('INPUT_MUX_OVERFLOW tick='..tick..' section='..name..' bytes='..(#hex/2)..' budget='..budget)
     if section.adapter.refused then section.adapter.refused(tick,'overflow') end
    else
     chosen[name]=hex;used=used+2+#hex/2
    end
   end
  end
  for _,name in ipairs(M.priority) do
   local section=M.sections[name]
   if section and section.adapter.proposal then
    local budget=K.MAX_BYTES-used-2
    -- A section that can fill (adapter.reserve: the UI replay, whose long transfers' parts grow into the room)
    -- holds here the bytes it would take at its place and proposes last, into them and the room no other
    -- section took: every other section keeps the room it had. nil: no reserve this tick, proposed at its place.
    local held=section.adapter.reserve and section.adapter.reserve(tick,2*budget)
    if held==nil then
     offer(name,section,budget)
    elseif held>0 and held<=budget then
     late[#late+1]={name=name,section=section,held=held};used=used+2+held
    end
   end
  end
  for _,l in ipairs(late) do
   used=used-2-l.held
   offer(l.name,l.section,K.MAX_BYTES-used-2)
  end
  M.cache=assert(K.encode(chosen))
  return M.cache
 end
 return M
end

-- The scripts' draws beside the step's check (native_gate_script_draws, ON BY DEFAULT). A script that runs otherwise on
-- one PC shows in the check only once something has moved by it, hundreds of steps later: the gate's rings hold nothing
-- of the cause any more. So every EVERY steps each client says how many random words its scripts have drawn since the
-- last time, and the sum of who drew them in the step before. All clients hear the same parts at the same step and find
-- the same first unlike one: a row in the log (in a test game that asks also the rings as they stand then), never an alarm.
-- As many words but another sum = other scripts were woken: most often by a menu that is open on one PC alone, whose
-- listeners draw nothing. That is counted for itself (woken=, SCRIPT_DRAWS_WOKEN).
-- It travels in the chat's section (presentation only: nothing of it enters the receipt) while no line is sent, as a part
-- with message number 0, which no line has: version 1 | 0 | 'D' | step u32 | words u32 | sum u32, big endian.
--   p: chat (the section's adapter so far, or nil), read() -> words drawn so far, the last step's sum (hex) or nil,
--   log(text), rings(step) (0: the game begins; else what stands in the rings goes beside the log), apart() -> the
--   players' PCs run different scripts by design (sector loading): nothing is said any more
K.DRAWS_HEAD,K.DRAWS_BYTES,K.DRAWS_EVERY,K.DRAWS_KEEP='010044',15,20,16
function K.draws(p)
 local every,chat,log,rings=p.every or K.DRAWS_EVERY,p.chat or {},p.log or function() end,p.rings or function() end
 local D={sent=0,compared=0,unlike=0,woken=0,adapter={}}
 local at,total,out,due      -- the last step looked at, its words; the part that waits; the step whose rings are due
 local heard={}              -- step -> what was heard first of it, and from whom
 -- Every step of the simulation, at one place of it.
 function D.note(tick)
  if due then rings(due);due=nil end
  if tick%every~=0 then return end
  if p.apart and p.apart() then at,out=nil,nil;return end
  if not D.begun then D.begun=true;rings(0) end
  local words,sum=p.read()
  if words and at==tick-every then
   out=K.DRAWS_HEAD..string.format('%08x%08x',tick,(words-total)%4294967296)..('0000000'..sum):sub(-8)
  end
  at,total=words and tick or nil,words
  if tick%600==0 then log('SCRIPT_DRAWS tick='..tick..' sent='..D.sent..' compared='..D.compared..' unlike='..D.unlike..' first='..tostring(D.first or '-')..' woken='..D.woken) end
 end
 local function hear(tick,slot,hex)
  local step=#hex==2*K.DRAWS_BYTES and tonumber(hex:sub(7,14),16)
  if not step or step%every~=0 or step>tick or step<=tick-every*K.DRAWS_KEEP then return end
  for old in pairs(heard) do if old<=tick-every*K.DRAWS_KEEP then heard[old]=nil end end
  local said,first=hex:sub(15),heard[step]
  if not first then heard[step]={slot=slot,said=said};return end
  D.compared=D.compared+1
  if first.said==said or first.told then return end
  local function words(s) return tonumber(s:sub(1,8),16) end
  local kind,since='unlike','first'
  if words(first.said)==words(said) then kind,since='woken','first_woken' end
  first.told=true;D[kind]=D[kind]+1
  if not D[since] then D[since],due=step,step end
  if D[kind]<=3 or D[kind]%30==0 then
   local row=string.format('SCRIPT_DRAWS_%s step=%d from=%d heard=%d slots=%d,%d words=%d|%d sum=%s|%s %s=%d first=%d',kind:upper(),step,step-every,tick,
    first.slot,slot,words(first.said),words(said),first.said:sub(9),said:sub(9),kind,D[kind],D[since])
   -- A desync's record says the first again (the log's beginning may be out of a report): the first with other words if there is one.
   if not D.first_row or kind=='unlike' and D.unlike==1 then D.first_row=row end
   log(row)
  end
 end
 for name,f in pairs(chat) do D.adapter[name]=f end
 function D.adapter.proposal(tick,budget)
  local line=chat.proposal and chat.proposal(tick,budget)
  if line and line~='' or not out or budget<#out then return line end
  line,out=out,nil
  D.sent=D.sent+1
  return line
 end
 function D.adapter.apply(tick,inputs,clients,slot)
  for k=1,#inputs do
   local hex=inputs[k]
   if hex:sub(1,6)==K.DRAWS_HEAD then inputs[k]='';hear(tick,k,hex) end
  end
  if chat.apply then return chat.apply(tick,inputs,clients,slot) end
 end
 return D
end

-- Both sides of a split in one log (native_gate_split_sides, ON BY DEFAULT). At the first unlike step each PC wrote only its
-- own ships, so one player's report could not say which ship had parted: that took a second report, and often there is none.
-- So each PC tells the others, behind the split and never before it: round 1, the sum of each part of the step's check and
-- of each ship it looked at in that step; round 2, for the ships that are unlike (SIDES_SHIPS at most), their raw words in
-- that step, in the one before and in a far ship's last look (64 steps before), and the marks of their last flight updates
-- where the gate keeps any. Every PC writes its own and the others' side by side: which ship, which word first, both values.
-- It travels in the chat's section as the scripts' draws do (presentation only, never in the receipt; the relay passes it on
-- unread): a part with message number 0, only in a step where neither a line nor a draw goes out, and SIDES_FREE bytes stay for
-- the sections behind the chat's. Everyone hears every part once and in order. Nobody waits for one: who says nothing is named as
-- missing. Object numbers and the game's own values, no name. A PC that may not send (p.may: its player has turned the
-- automatic reports off) says so in one part, and writes what it hears.
--   part: version 1 | 0 | 'S' | round | first step u32 | offset u16 | whole u16 | data; numbers big endian.
--   round 0, one byte: 1 may not send, 2 the step's ships are gone from the ring
--   round 1: parts u8, {place in p.names u8, sum u32}; ships there u16, ships sent u16, {key's low half u32, sum u32} by key
--   round 2: unlike ships u16, rows u16, {key 8, steps before u8, flags u16, type u32, ctl u32, space 8, 18 words u32}, round 3 follows u8
--   round 3: marks u16, {key's low half u32, step u32, class u8, n u8, n sums u32}
--   p: chat (the section's adapter so far), slot, hz, log(text), may(), names (of the check's parts), parts(step) -> {name=hex},
--   ships(step) -> the gate's MOTION_STEP / MOTION_HASHES / MOTION_SHIP lines of that step or nil; the ships of a sector that has
--   an owner are not in them, as they are not in the step's check: left_out() -> how many sectors that are now (sector sharing)
--   hold() -> the step the gate's marks of the ships' updates were stopped at (they are few steps' worth: first of all), or nil: it
--   keeps none; marks(key,from,to) -> its UPDATE_MARK lines of one ship, one ship a step (it looks through all of them)
K.SIDES_HEAD,K.SIDES_HEAD_BYTES,K.SIDES_PART,K.SIDES_STEP,K.SIDES_LEAST,K.SIDES_FREE='010053',12,160,400,24,48   -- SIDES_STEP: all PCs' parts of one step
K.SIDES_ROWS,K.SIDES_SHIPS,K.SIDES_LOOK,K.SIDES_MARK_STEPS,K.SIDES_MARK_NEAR,K.SIDES_MARKS=5000,16,64,100,10,10
K.SIDES_WORDS={'place.x','place.y','place.z','turn.1','turn.2','turn.3','turn.4','turn.5','turn.6','turn.7','turn.8','turn.9',
 'speed.x','speed.y','speed.z','spin.x','spin.y','spin.z'}
-- Eight hex digits as the float they are.
function K.float(h)
 local n=tonumber(h,16)
 local sign,e,m=n>=2147483648 and -1 or 1,math.floor(n/8388608)%256,n%8388608
 if e==255 then return m==0 and sign*math.huge or 0/0 end
 if e==0 then return sign*m*2^-149 end
 return sign*(1+m/8388608)*2^(e-127)
end
function K.sides(p)
 local chat,log,names,hz=p.chat or {},p.log or function() end,p.names or {},p.hz or 60
 local S={sent=0,bytes=0,waited=0,adapter={}}
 local out,at={},0             -- the rounds that wait, as hex; how many bytes of the first one have gone
 local last                    -- {step, bytes} of the part that went out last
 local got={}                  -- slot -> what was heard of it: {round -> {hex=,whole=}, off=, lost=}
 local seen={}                 -- slot -> the last step something of its was in the section (the draws: every 16 steps)
 local text={}                 -- steps before -> the gate's lines of that step
 local marked={}               -- this PC's marks of the unlike ships, for round 3
 local function low(key) return ('0000000'..key):sub(-8) end
 local function pad(v,n) return (string.rep('0',n)..v):sub(-n) end
 local function put(round,data) out[#out+1]={head=string.format('%s%02x%08x',K.SIDES_HEAD,round,S.first),data=data};S.bytes=S.bytes+#data/2 end
 local function list(t,sep) return #t>0 and table.concat(t,sep or ',') or '-' end

 -- This PC heard of the game's first unlike step.
 function S.begin(first,tick)
  if S.first then return end
  S.first,S.began=first,tick
  local ok,held=pcall(p.hold or function() end)
  S.held=ok and type(held)=='number' and held or nil
  ok,S.left=pcall(p.left_out or function() end)
  S.left=ok and tonumber(S.left) or '-'
  S.moved=tick
  local may=not p.may or p.may()
  if not may then put(0,'01') end
  for _,back in ipairs({0,1,K.SIDES_LOOK}) do text[back]=first-back>=1 and p.ships(first-back) or nil end
  local rows={}
  for line in (text[0] or ''):gmatch('[^\n]+') do
   if line:sub(1,14)=='MOTION_HASHES ' then
    for key,space,sum,flags in line:gmatch(' (%x+):(%x+):(%x+):(%x+)') do
     if tonumber(flags,16)<128 then rows[#rows+1]=low(key=='0' and space or key)..sum:sub(-8) end   -- not a slice watch's extra rows
    end
   end
  end
  if not text[0] then if may then put(0,'02') end;return end
  table.sort(rows)
  local parts,sums={},p.parts and p.parts(first) or {}
  for i,name in ipairs(names) do if sums[name] then parts[#parts+1]=string.format('%02x',i)..pad(sums[name]:sub(1,8),8) end end
  local n=math.min(#rows,K.SIDES_ROWS)
  local data=string.format('%02x%s%04x%04x%s',#parts,table.concat(parts),math.min(#rows,65535),n,table.concat(rows,'',1,n))
  if may then put(1,data) else S.mine=data end      -- who sends nothing compares its own for itself
 end

 -- One slot's round 1: {parts={name=sum}, ships={low half of the key -> its sums}, total=, last= (the last key sent, when cut)}.
 local function round1(hex)
  local r,i={parts={},ships={}},3
  for _=1,tonumber(hex:sub(1,2),16) do
   r.parts[names[tonumber(hex:sub(i,i+1),16)] or '?']=hex:sub(i+2,i+9);i=i+10
  end
  local n
  r.total,n=tonumber(hex:sub(i,i+3),16),tonumber(hex:sub(i+4,i+7),16);i=i+8
  for _=1,n do
   local key,sum=hex:sub(i,i+7),hex:sub(i+8,i+15)
   assert(#sum==8,'short')
   r.ships[key]=r.ships[key] and r.ships[key]..'+'..sum or sum
   r.last=key;i=i+16
  end
  if n==r.total then r.last=nil end
  return r
 end
 -- The keys that are not the same on every PC that spoke, in order.
 local function compare(sides,slots)
  local all,unlike,upto={},{},nil
  for _,k in ipairs(slots) do
   if sides[k].last and (not upto or sides[k].last<upto) then upto=sides[k].last end
   for key in pairs(sides[k].ships) do all[key]=true end
  end
  for key in pairs(all) do
   for _,k in ipairs(slots) do
    if (not upto or key<upto) and sides[k].ships[key]~=sides[slots[1]].ships[key] then unlike[#unlike+1]=key;break end
   end
  end
  table.sort(unlike)
  return unlike
 end
 local function round2(unlike)
  local want,rows={},{}
  S.asks=S.held and {} or nil
  for i=1,math.min(#unlike,K.SIDES_SHIPS) do want[unlike[i]]=true end
  for _,back in ipairs({0,1,K.SIDES_LOOK}) do
   for line in (text[back] or ''):gmatch('[^\n]+') do
    local key=line:match('^MOTION_SHIP tick=%d+ key=(%x+)')
    local id=key and low(key:find('[^0]') and key or line:match(' space=(%x+)') or '0')
    if key and want[id] then
     local space,kind,ctl,flags=line:match(' space=(%x+) type=(%x+) ctl=(%x+) flags=(%x+)')
     local words=line:match(' w=(%x+)') or ''
     if space and #words==144 and #rows<3*K.SIDES_SHIPS then
      rows[#rows+1]=pad(key,16)..string.format('%02x',back)..pad(flags,4)..pad(kind,8)..pad(ctl,8)..pad(space,16)..words
      if S.asks and want[id]==true then
       want[id]=key
       S.asks[#S.asks+1]={key=key,from=math.max(1,S.first-(tonumber(flags,16)%2==1 and K.SIDES_MARK_NEAR or K.SIDES_MARK_STEPS))}
      end
     end
    end
   end
  end
  return string.format('%04x%04x%s%02x',math.min(#unlike,65535),#rows,table.concat(rows),S.asks and 1 or 0)
 end
 -- The marks of the next unlike ship; behind the last one round 3 goes out.
 local function ask()
  local a=table.remove(S.asks,1)
  if not a then
   local data=string.format('%04x',#marked)..table.concat(marked)
   if S.mine then S.mine3=data else put(3,data) end
   S.asks,marked=nil,{};return
  end
  local ok,lines=pcall(p.marks,a.key,a.from,S.first+2)
  local own={}
  for mark in (ok and type(lines)=='string' and lines or ''):gmatch('[^\n]+') do
   local tick,class,sums=mark:match('^UPDATE_MARK tick=(%d+) key=%x+ class=(%d+) sums=([%x.]+)')
   if tick then
    local n,h=0,{}
    for sum in sums:gmatch('%x+') do n=n+1;h[n]=pad(sum,8) end
    if n<=40 then own[#own+1]=low(a.key)..string.format('%08x%02x%02x',tonumber(tick),tonumber(class)%256,n)..table.concat(h) end
   end
  end
  for i=math.max(1,#own-K.SIDES_MARKS+1),#own do marked[#marked+1]=own[i] end
 end

 -- Round 1 of everybody who spoke: the row of the split, and this PC's round 2.
 local function judge(tick)
  local slots,sides,off,gone,missing,unread={},{},{},{},{},{}
  for k=1,S.clients do
   local g=got[k]
   if g and g.first~=S.first then g=nil;seen[k]=seen[k] or tick end
   local one=g and g[1]
   local hex=one and one.done and one.hex or k==p.slot and S.mine
   if g and g.off then local t=g.off=='01' and off or gone;t[#t+1]=k end
   if hex then
    local ok,side=pcall(round1,hex)
    if ok then slots[#slots+1]=k;sides[k]=side else unread[#unread+1]=k end
   elseif not (g and g.off) and (g or seen[k]) then missing[#missing+1]=k end
  end
  local parts,ships={},{}
  for _,name in ipairs(names) do
   for _,k in ipairs(slots) do
    if sides[k].parts[name]~=sides[slots[1]].parts[name] then parts[#parts+1]=name;break end
   end
  end
  for i,k in ipairs(slots) do ships[i]=sides[k].total..(sides[k].last and '(cut)' or '') end
  local unlike=#slots>1 and compare(sides,slots) or {}
  S.slots,S.unlike=slots,#unlike
  log('SPLIT_SIDES first='..S.first..' at='..tick..' slots='..list(slots)..' off='..list(off)..' gone='..list(gone)..' missing='..list(missing)..' unread='..list(unread)..
   ' parts='..list(parts)..' ships='..list(ships,'|')..' unlike='..#unlike..' held='..(S.held or '-')..' left_out='..S.left)
  for i=1,math.min(#unlike,4*K.SIDES_SHIPS) do
   local sums={}
   for j,k in ipairs(slots) do sums[j]='p'..k..'='..(sides[k].ships[unlike[i]] or 'none') end
   log('SPLIT_SIDES_SHIP first='..S.first..' key='..unlike[i]..' '..table.concat(sums,' '))
  end
  if #unlike==0 then return false end
  local own=round2(unlike)
  if S.mine then S.mine=own elseif got[p.slot] and got[p.slot][1] then put(2,own) else S.asks=nil end
  return true
 end

 local function words(row) local t={};for i=1,18 do t[i]=row.words:sub(8*i-7,8*i) end;return t end
 local function number(h) return string.format('%.9g',K.float(h)) end
 -- Round 2: every side's rows as they came, then what is unlike between them.
 local function finish(tick)
  local rows,marks,order,morder,silent,lines={},{},{},{},{},0
  for _,k in ipairs(S.slots) do
   local two=got[k] and got[k][2]
   local hex=two and two.done and two.hex or k==p.slot and S.mine
   local ok=hex and pcall(function()
    local i=9
    for _=1,tonumber(hex:sub(5,8),16) do
     local row={key=hex:sub(i,i+15),back=tonumber(hex:sub(i+16,i+17),16),flags=hex:sub(i+18,i+21),kind=hex:sub(i+22,i+29),
      ctl=hex:sub(i+30,i+37),space=hex:sub(i+38,i+53),words=hex:sub(i+54,i+197)}
     assert(#row.words==144,'short');i=i+198
     local id=string.format('%s/%03d',row.key,255-row.back)
     if not rows[id] then rows[id]={};order[#order+1]=id end
     rows[id][k]=row
    end
   end)
   if not ok then silent[#silent+1]=k end
   local three=got[k] and got[k][3]
   hex=three and three.done and three.hex or k==p.slot and S.mine3
   ok=not hex or pcall(function()
    local i=5
    for _=1,tonumber(hex:sub(1,4),16) do
     local n=tonumber(hex:sub(i+18,i+19),16)
     local id=hex:sub(i,i+7)..'/'..hex:sub(i+8,i+15)
     local mark={class=tonumber(hex:sub(i+16,i+17),16),sums=hex:sub(i+20,i+19+8*n)}
     assert(#mark.sums==8*n,'short');i=i+20+8*n
     if not marks[id] then marks[id]={};morder[#morder+1]=id end
     marks[id][k]=mark
    end
   end)
   if not ok then silent[#silent+1]=k..'(marks)' end
  end
  table.sort(order);table.sort(morder)
  for _,id in ipairs(order) do
   local first
   for _,k in ipairs(S.slots) do
    local row=rows[id][k]
    if row then
     local w,step=words(row),S.first-row.back
     log('SPLIT_SIDES_ROW first='..S.first..' step='..step..' key='..row.key..' slot='..k..' space='..row.space..' type='..row.kind..' ctl='..row.ctl..
      ' flags='..row.flags..' place='..number(w[1])..','..number(w[2])..','..number(w[3])..' speed='..number(w[13])..','..number(w[14])..','..number(w[15])..' w='..row.words)
     lines=lines+1
     if not first then first={slot=k,row=row,words=w}
     else
      local n,where=0,nil
      for i=1,18 do if w[i]~=first.words[i] then n=n+1;where=where or i end end
      local other=(row.space~=first.row.space and ' space' or '')..(row.ctl~=first.row.ctl and ' ctl' or '')..(row.flags~=first.row.flags and ' flags' or '')
      log('SPLIT_SIDES_WORD first='..S.first..' step='..step..' key='..row.key..' slots='..first.slot..'|'..k..' unlike='..n..
       (where and ' word='..K.SIDES_WORDS[where]..' '..number(first.words[where])..'|'..number(w[where]) or '')..(other~='' and ' also='..other:sub(2):gsub(' ',',') or ''))
     end
    end
   end
  end
  local told={}               -- a ship's first unlike update only; every mark as it came
  for _,id in ipairs(morder) do
   local key,step=id:sub(1,8),tonumber(id:sub(10),16)
   local first
   for _,k in ipairs(S.slots) do
    local mark=marks[id][k]
    if mark then
     log('SPLIT_SIDES_MARK first='..S.first..' step='..step..' key='..key..' slot='..k..' class='..mark.class..' sums='..mark.sums:gsub('(%x%x%x%x%x%x%x%x)','%1.'):sub(1,-2))
     lines=lines+1
     if not first then first={slot=k,mark=mark}
     elseif not told[key] and (mark.sums~=first.mark.sums or mark.class~=first.mark.class) then
      local at={}
      for i=1,math.max(#mark.sums,#first.mark.sums)/8 do if mark.sums:sub(8*i-7,8*i)~=first.mark.sums:sub(8*i-7,8*i) then at[#at+1]=i end end
      told[key]=true
      log('SPLIT_SIDES_MARK_UNLIKE first='..S.first..' step='..step..' key='..key..' slots='..first.slot..'|'..k..' places='..list(at)..
       (mark.class~=first.mark.class and ' class='..first.mark.class..'|'..mark.class or ''))
     end
    end
   end
  end
  log('SPLIT_SIDES_END first='..S.first..' at='..tick..' ships='..S.unlike..' rows='..lines..' silent='..list(silent)..' sent='..S.sent..' bytes='..S.bytes..' waited='..S.waited)
 end

 local function hear(tick,k,hex)
  if S.done or #hex<2*K.SIDES_HEAD_BYTES then return end
  local round,first,offset,whole=tonumber(hex:sub(7,8),16),tonumber(hex:sub(9,16),16),tonumber(hex:sub(17,20),16),tonumber(hex:sub(21,24),16)
  if not whole then return end
  local g=got[k]
  if not g or g.first~=first then
   if g and g.first<first then return end      -- the game's first split only
   g={first=first};got[k]=g
  end
  S.moved=tick
  local r=g[round]
  if offset==0 then r={hex='',whole=whole};g[round]=r end
  if not r or r.done or #r.hex/2~=offset or r.whole~=whole or #hex/2-K.SIDES_HEAD_BYTES>whole-offset then g.lost=true;return end
  r.hex=r.hex..hex:sub(2*K.SIDES_HEAD_BYTES+1)
  r.done=#r.hex/2==whole
  if r.done and round==0 then g.off=r.hex end
 end
 -- Everyone who is there has said this round, or has been given the time for it.
 local function all(tick,round)
  for k=1,S.clients do
   local g=got[k]
   local there=k==p.slot or seen[k] and tick-seen[k]<=2*K.DRAWS_EVERY+2
   if round==1 and (there or g) and not (g and (g.off or g[1] and g[1].done)) then return false end
   if round==2 and g and g[1] and g[1].done and not (g[2] and g[2].done and (g[2].hex:sub(-2)=='00' or g[3] and g[3].done)) then return false end
  end
  return true
 end
 -- 10 s behind the last part anyone sent, a minute behind the split at the latest.
 local function in_time(tick) return tick-S.moved<10*hz and tick-S.began<60*hz end
 local function step(tick)
  if not S.first or S.done then return end
  if not S.judged then
   if not all(tick,1) and in_time(tick) then return end
   S.judged=tick
   if not judge(tick) then S.done,text=true,{} end
  elseif S.asks then ask()
  elseif all(tick,2) or not in_time(tick) then
   finish(tick)
   S.done,text,got=true,{},{}
  end
 end

 for name,f in pairs(chat) do S.adapter[name]=f end
 function S.adapter.proposal(tick,budget)
  local line=chat.proposal and chat.proposal(tick,budget)
  if line and line~='' or not out[1] then return line end
  local head,data=out[1].head,out[1].data
  local share=math.max(60,math.min(K.SIDES_PART,math.floor(K.SIDES_STEP/(S.clients or 8))))   -- so that a step's inputs of all stay in one datagram
  local room=math.min(math.floor(budget/2)-K.SIDES_FREE,share)-K.SIDES_HEAD_BYTES
  local take=math.min(room,#data/2-at)
  if room<K.SIDES_LEAST and take>room-1 then S.waited=S.waited+1;return line end
  local part=head..string.format('%04x%04x',at,#data/2)..data:sub(2*at+1,2*(at+take))
  last={tick=tick,at=at,round=out[1]}
  at=at+take
  if at>=#data/2 then table.remove(out,1);at=0 end
  S.sent=S.sent+1
  return part
 end
 function S.adapter.refused(tick,why)
  if last and last.tick==tick then            -- this step's part did not go: once more
   if out[1]~=last.round then table.insert(out,1,last.round) end
   at,last=last.at,nil;S.sent=S.sent-1;return
  end
  if chat.refused then return chat.refused(tick,why) end
 end
 function S.adapter.apply(tick,inputs,clients,slot)
  S.clients=#inputs
  for k=1,#inputs do
   local hex=inputs[k]
   if hex~='' then seen[k]=tick end
   if hex:sub(1,6)==K.SIDES_HEAD then inputs[k]='';pcall(hear,tick,k,hex) end
  end
  local ok,why=pcall(step,tick)
  if not ok then S.done,text=true,{};log('SPLIT_SIDES_ERROR first='..tostring(S.first)..' '..tostring(why)) end
  if chat.apply then return chat.apply(tick,inputs,clients,slot) end
 end
 return S
end

-- Hit claims carrier (native_gate_hit_claims = 'carry'): carries claims on the wire and folds the
-- admitted ones into the receipt; it never applies a hit (the native claim staging and resolution
-- of determinism/physics/hit_claims.h is not bound to Lua yet). Claims come from a scripted plan
-- {[slot]={[tick]={{kind=,back=,projectile=,target=,point={x,y,z}},...}}} (back = observe offset
-- 0..8 before the report tick). The future native adapter registers the same section name.
function K.hit_carrier(p)
 local own,script,log=p.slot,p.script or {},p.log or function() end
 assert(integer(own,1,8),'hit claims need slot p1..p8')
 assert(type(script)=='table','invalid hit claim script')
 for slot,plan in pairs(script) do
  assert(integer(slot,1,8) and type(plan)=='table','invalid hit claim script slot')
  for tick,claims in pairs(plan) do
   assert(integer(tick,1,18000) and type(claims)=='table','invalid hit claim script tick')
   for _,c in ipairs(claims) do
    assert(integer(c.back or 0,0,K.HIT_WINDOW),'hit claim back must be 0..'..K.HIT_WINDOW)
    assert(K.hits_encode({{kind=c.kind,observe16=0,projectile=c.projectile,target=c.target,point=c.point}}),'invalid scripted hit claim at tick '..tick)
   end
  end
 end
 local queue,last={},0
 local A={}
 function A.proposal(tick,budget)
  for _,c in ipairs((script[own] or {})[tick] or {}) do
   queue[#queue+1]={kind=c.kind,observe16=(tick-(c.back or 0))%65536,projectile=c.projectile,target=c.target,point=c.point}
  end
  local fit=K.hits_fit(queue,math.min(math.floor((budget or K.MAX_HEX)/2),K.MAX_BYTES-4))
  if fit<1 then return nil end
  local take={}
  for i=1,fit do take[i]=queue[i] end
  local hex=assert(K.hits_encode(take))
  for _=1,fit do table.remove(queue,1) end
  log('HIT_CLAIMS_PROPOSED tick='..tick..' slot='..own..' count='..fit..' queued='..#queue)
  return hex
 end
 function A.apply(tick,inputs)
  assert(tick>last,'hit claim tick must increase');last=tick
  local rows={}
  for slot=1,#inputs do
   local hex=inputs[slot]
   if hex~='' then
    local claims,why=K.hits_decode(hex)
    if not claims then rows[#rows+1]=slot..':refused_'..why
    else
     for i,c in ipairs(claims) do
      local observe,far=K.hit_observe(c.observe16,tick)
      local what=c.place and 'touch/'..c.place or string.format('%s/%s/%d,%d,%d',c.projectile,c.target,c.point[1],c.point[2],c.point[3])
      local row=string.format('%d/%d/%s/%s/%s/%s',slot,i,c.kind==K.INCOMING and 'in' or 'out',observe and tostring(observe) or '-',
       what,observe and 'carried' or 'refused_'..far)
      rows[#rows+1]=row
      log('HIT_CLAIM tick='..tick..' '..row)
     end
    end
   end
  end
  return 'HITS_1|'..tick..'|'..(#rows>0 and table.concat(rows,';') or '-')
 end
 function A.queued() return #queue end
 return A
end
