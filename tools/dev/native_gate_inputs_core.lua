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
