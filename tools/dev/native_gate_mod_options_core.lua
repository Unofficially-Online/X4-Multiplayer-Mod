-- The options of ordinary mods in a session (config native_gate_mod_options, on by default; native_gate_mod_saved names
-- the tables). LuaJIT-tested: tests/test_native_gate_mod_options.py; the simulation's half: native_gate_mod_options.xml.
--
-- A mod keeps its options in a saved table of its own (ui.xml: <savedvariable name="..." storage="userdata"/>): X4 writes
-- it into the PC's profile, so every player has another one. Its Lua hands the table to the scripts through the player's
-- notebook (SetNPCBlackboard(player, key, table)), and there the simulation reads it: other options on two PCs are other
-- worlds. In a session what the scripts can read is one table for the whole game:
--   * The game's own set counts (a save holds player 1's notebook); a game without one yet gets the host's. So does a NEW
--     game: its start save was made by an X4 without the host's options, or for a game before, and holds what the mod wrote then.
--   * The host's table travels as events of its slot, in pieces, and every PC writes it into player 1's notebook at one
--     step. Every other player's notebook then points at the SAME table (the MD half): a change by a script in any
--     player's name is a change for all at that step, on every PC.
--   * Each PC's own Lua table takes the game's values before the mod says a word to the scripts that follows its hand-over:
--     that word waits in line behind the answer (a barrier).
--   * A mod whose own menu changed its table hands it over again: what the player changed since travels as a change of its
--     slot, any player's, and is put into the game's table on every PC at one step.
--   * A saved table a mod never hands to the scripts (the map settings of a menu mod) stays each player's own.
--     X4LAN_MOD_SHARED, a saved table of ours, names those that were the game's: the launcher gives a guest its own back.
-- No mod's name stands here: the door is the call, the names of the tables come from the ui.xml files (the launcher).
--
-- The first words: a mod's Lua speaks to the scripts as soon as the game is loaded, but a player's events are taken from
-- the step the players' window opens (tick 40). Until then they were refused, and a mod that waits for an answer waited for
-- ever. With this part they wait in line and go out, in their order, when the window opens. The very first ones come before
-- the session's first step: a new X4 takes no call for a player's until then (gate.ui_replay_local is 0), and they went to
-- this PC's scripts at once, with this PC's options. They wait as they were said (M.early) and join the line at the first step.
X4LAN_MOD_OPTIONS={}
local K=X4LAN_MOD_OPTIONS
K.SCREEN='X4LAN_Mod'                                   -- our events: never handed to X4 (native_gate_ui_replay_core.lua run_one)
K.MD_SCREEN,K.MD_CONTROL='X4LAN_ModOptions','Share'    -- the MD half's cues
K.MD_SET='Set'
K.NAMES_MAX=32       -- saved tables of all mods together
K.BYTES_MAX=16384    -- one table, packed (128 bytes a step: 16 KiB is 6 s)
K.NODES_MAX=4096     -- values and tables in one
K.DEPTH_MAX=8
K.TEXT_MAX=1024      -- one string
K.CHANGE={bytes=K.BYTES_MAX,nodes=2*K.NODES_MAX,depth=K.DEPTH_MAX+2}   -- a list of changes: names and values of one table
K.WAY={bytes=917504,nodes=65536,depth=K.DEPTH_MAX}                    -- a late guest's: every table and change on its way (its state holds 1 MiB)
K.PIECE=64           -- one string of an event (native_gate_ui_replay_core.lua STRING_MAX); a piece event has two
K.LINE_MAX=512       -- events waiting in line
K.EVENTS_A_STEP=8    -- of them sent in one step (pieces: one a step)
K.QUEUE_MAX=40       -- while this slot's own queue (64 places, the player's clicks too) holds fewer
K.WAIT=600           -- steps a PC's line stands at a barrier before it goes on without the answer
K.NEW_WAIT=300       -- steps of the window a guest waits for the host's word in a new game whose start save has a table already
K.LOOK_EVERY=600     -- MOD_OPTIONS_LOOK
K.CALL=1             -- the number of a long event's pieces ('e1:2/5'); 2 and 3: a notebook's words, 4: a word that follows (native_gate_mod_answers_core.lua)
K.CALLS=4
K.STEADY=10          -- steps in a row an event came in: then it is a clock
K.CLOCKS_KEPT=64     -- names of clocks looked at, before the old ones are forgotten
K.CLOCK_ROOM=4       -- a clock waits while so many others stand in this slot's queue

-- ---- the packed form: one text for one table, whatever order it was filled in ----
-- numbers ascending, then strings ascending; nil when a key is neither
local function sorted_keys(t)
 local numbers,strings,other={},{},0
 for k in pairs(t) do
  if type(k)=='number' and k==k and k~=math.huge and k~=-math.huge then numbers[#numbers+1]=k
  elseif type(k)=='string' and #k<=K.TEXT_MAX then strings[#strings+1]=k
  else other=other+1 end
 end
 table.sort(numbers);table.sort(strings)
 for _,k in ipairs(strings) do numbers[#numbers+1]=k end
 return numbers,other
end
-- A table as bytes and how many values stayed out (things, functions, texts too long, tables too deep or in themselves);
-- nil and why when it is larger than a table of options may be.
function K.pack(value,most)
 local out,nodes,skipped,open={},0,0,{}
 local bytes_max,nodes_max,depth_max=K.BYTES_MAX,K.NODES_MAX,K.DEPTH_MAX
 if most then bytes_max,nodes_max,depth_max=most.bytes,most.nodes,most.depth end
 local function put(v,depth)
  nodes=nodes+1
  if nodes>nodes_max then error('nodes',0) end
  local kind=type(v)
  if kind=='boolean' then out[#out+1]=v and 'T' or 'F'
  elseif kind=='number' then out[#out+1]='N'..string.format('%.17g',v)..';'
  elseif kind=='string' then out[#out+1]='S'..#v..':'..v
  else
   open[v]=true
   out[#out+1]='{'
   local keys,other=sorted_keys(v)
   skipped=skipped+other
   for _,k in ipairs(keys) do
    local x=v[k];local t=type(x)
    if t=='boolean' or t=='number' and x==x and x~=math.huge and x~=-math.huge or t=='string' and #x<=K.TEXT_MAX or
     t=='table' and depth<depth_max and not open[x] then put(k,depth+1);put(x,depth+1) else skipped=skipped+1 end
   end
   out[#out+1]='}'
   open[v]=nil
  end
 end
 if type(value)~='table' then return nil,'type' end
 local ok,why=pcall(put,value,1)
 if not ok then return nil,tostring(why) end
 local bytes=table.concat(out)
 if #bytes>bytes_max then return nil,'too_long' end
 return bytes,skipped
end
-- The table of packed bytes, built new and in the order of the text (every PC builds the same one); nil and why.
function K.unpack(bytes,most)
 most=most or {bytes=K.BYTES_MAX,nodes=K.NODES_MAX,depth=K.DEPTH_MAX}
 if type(bytes)~='string' or #bytes>most.bytes then return nil,'too_long' end
 local at,nodes=1,0
 local take
 function take(depth)
  nodes=nodes+1
  if nodes>most.nodes then error('nodes',0) end
  local tag=bytes:sub(at,at)
  at=at+1
  if tag=='T' then return true elseif tag=='F' then return false end
  if tag=='N' then
   local stop=bytes:find(';',at,true)
   local text=stop and stop-at<=32 and bytes:sub(at,stop-1)
   local v=text and text:match('^[%d%.eE%+%-]+$') and tonumber(text)
   if not v or v~=v or v==math.huge or v==-math.huge then error('number',0) end
   at=stop+1
   return v
  end
  if tag=='S' then
   local n,colon=bytes:match('^(%d+)():',at)
   n=tonumber(n)
   if not n or n>K.TEXT_MAX or colon+n>#bytes then error('text',0) end
   at=colon+1+n
   return bytes:sub(colon+1,colon+n)
  end
  if tag~='{' then error('tag',0) end
  if depth>most.depth then error('depth',0) end
  local t={}
  while bytes:sub(at,at)~='}' do
   local k=take(depth+1)
   if type(k)~='number' and type(k)~='string' or t[k]~=nil then error('key',0) end
   t[k]=take(depth+1)
  end
  at=at+1
  return t
 end
 local ok,value=pcall(take,1)
 if not ok then return nil,tostring(value) end
 if type(value)~='table' then return nil,'type' end
 if at~=#bytes+1 then return nil,'trailing' end
 return value
end
function K.digest(bytes)
 local h=7
 for i=1,#bytes do h=(h*31+bytes:byte(i))%4294967291 end
 return string.format('%08x',h)
end
local function listy(t) for k in pairs(t) do if type(k)=='number' then return true end end return false end
-- The mod's own table takes the game's values, in place (the mod's Lua holds it, and parts of it). A list becomes the
-- game's list; in a table of names the game's win and a name the game does not have stays: menus' own settings.
-- How many values changed, how many stayed that are this PC's alone.
function K.fill(own,game)
 local changed,kept=0,0
 local exact=listy(own) or listy(game)
 for k,v in pairs(own) do
  if game[k]==nil then
   if exact then own[k]=nil;changed=changed+1 else kept=kept+1 end
  end
 end
 for k,v in pairs(game) do
  if type(v)=='table' and type(own[k])=='table' and own[k]~=v then
   local c,n=K.fill(own[k],v)
   changed=changed+c;kept=kept+n
  elseif own[k]~=v then own[k]=v;changed=changed+1 end
 end
 return changed,kept
end
local function same(a,b)
 if type(a)~='table' or type(b)~='table' then return a==b end
 for k,v in pairs(a) do if not same(v,b[k]) then return false end end
 for k in pairs(b) do if a[k]==nil then return false end end
 return true
end
-- What the player changed in its table since it last was the game's: {{p={name,...},v=value},...}, without v a name that
-- went. Only what the game does not have already (a mod's Lua also writes what the scripts told it); a list is one value.
function K.changes(before,now,game)
 if listy(before) or listy(now) or listy(game) then   -- the table itself is a list
  return (same(before,now) or same(now,game)) and {} or {{whole=true,v=now}}
 end
 local out={}
 local function walk(b,n,g,path)
  local seen,keys={},{}
  for _,t in ipairs({b,n}) do for k in pairs(t) do if not seen[k] then seen[k]=true;keys[#keys+1]=k end end end
  table.sort(keys,function(x,y) if type(x)==type(y) then return x<y end return type(x)=='number' end)
  for _,k in ipairs(keys) do
   local vb,vn,vg=b[k],n[k],g[k]
   if not same(vb,vn) and not same(vn,vg) then
    local p={}
    for i=1,#path do p[i]=path[i] end
    p[#p+1]=k
    if type(vb)=='table' and type(vn)=='table' and type(vg)=='table' and not (listy(vb) or listy(vn) or listy(vg)) then walk(vb,vn,vg,p)
    else out[#out+1]={p=p,v=vn} end
   end
  end
 end
 walk(before,now,game,{})
 return out
end
-- The changes in a table, in place (the MD half's Set does the same to the game's); a table that is not there is made. How many.
function K.change(t,list)
 local n=0
 for _,c in ipairs(list) do
  if c.whole then
   for k in pairs(t) do t[k]=nil end
   for k,v in pairs(c.v) do t[k]=v end
  else
   local at=t
   for i=1,#c.p-1 do
    if type(at[c.p[i]])~='table' then at[c.p[i]]={} end
    at=at[c.p[i]]
   end
   at[c.p[#c.p]]=c.v
  end
  n=n+1
 end
 return n
end
-- What came as a list of changes is one: every name a text, no path longer than a table may be deep.
function K.changes_ok(list)
 if type(list)~='table' then return false end
 for _,c in ipairs(list) do
  if type(c)~='table' then return false end
  if c.whole~=nil then
   if c.whole~=true or type(c.v)~='table' then return false end
  else
   if type(c.p)~='table' or #c.p<1 or #c.p>K.DEPTH_MAX then return false end
   for _,name in ipairs(c.p) do if type(name)~='string' or name=='' then return false end end
  end
 end
 return true
end
-- The event strings of a packed table: {{'c<table>:<i>/<n>',first,second},...}; 'd' the pieces of a player's changes.
function K.pieces(idx,bytes,letter)
 local out,size={},2*K.PIECE
 local n=math.max(1,math.ceil(#bytes/size))
 for i=1,n do
  local chunk=bytes:sub((i-1)*size+1,i*size)
  out[i]={string.format('%s%d:%d/%d',letter or 'c',idx,i,n),chunk:sub(1,K.PIECE),chunk:sub(K.PIECE+1)}
 end
 return out
end
-- native_gate_mod_saved: a list of Lua names. The list, or nil and why.
function K.names(value)
 if type(value)~='table' or next(value)~=nil and #value==0 then return nil,'none' end   -- {}: mods, and none has a saved table
 if #value>K.NAMES_MAX then return nil,'too_many' end
 local seen={}
 for i,name in ipairs(value) do
  if type(name)~='string' or #name>64 or not name:match('^[%a_][%w_]*$') or seen[name] then return nil,'name '..tostring(i) end
  seen[name]=true
 end
 return value
end

-- ---- one session ----
-- S: the UI replay's session (native_gate_ui_replay_core.lua K.session); p: its parameters and, for this part,
--   saved: the names; host: the host's slot; first: the first step of the players' window; new: no game goes on here (a
--   late guest takes the game's word for it, not his own: the join state);
--   player_of(k): slot k's own player entity as Lua takes it, nil when this PC has none now.
function K.attach(S,p,core)
 local env,gate,log=p.env,p.gate,p.log
 local names=assert(K.names(p.saved))
 local me,host=p.own_slot or 1,p.host or 1
 local stock={set=env.SetNPCBlackboard,get=env.GetNPCBlackboard,signal=nil}
 local event
 for id,name in ipairs(core.GLOBALS) do if name=='AddUITriggeredEvent' then event=string.format('%02x',id) end end
 assert(event and stock.set and stock.get and env.AddUITriggeredEvent and p.player_of,'mod options: a part of X4 is missing')
 stock.signal=p.signal   -- X4's own AddUITriggeredEvent (the session's stock one)
 -- line: this PC's words in order: {hex=,named=} an event, {piece=true} one of the host's pieces, {barrier=idx} the answer
 local M={line={},open=false,asked={},coming={},bytes={},waiting={},shared={},who={},table_of={},held=0,sent=0,dropped=0,late=0,shares=0,changes=0,refused=0,due={},longs=0,steadies=0,ran=0,follows=0}
 M.new_until=p.new and (p.first or 1)+K.NEW_WAIT or nil   -- a new game: up to which step a guest waits for the host's word; one step on every PC
 env.X4LAN_MOD_SHARED=env.X4LAN_MOD_SHARED or {}   -- ui.xml's saved table: the names that were a game's since this X4 started; never emptied here
 local function reads(k,key)
  local player=p.player_of(k)
  if not player then return nil end
  local ok,t=pcall(stock.get,player,key)
  return ok and type(t)=='table' and t or nil,player
 end
 local function index_of(t)
  for i,name in ipairs(names) do if rawequal(rawget(env,name),t) then return i end end
 end
 -- Which saved table this is, when the key is one a notebook takes.
 local function option_key(key,value)
  return type(value)=='table' and type(key)=='string' and #key<=64 and key:match('^%$[%w_]+$') and index_of(value) or nil
 end
 local function add(entry)
  if #M.line>=K.LINE_MAX then M.dropped=M.dropped+1;return false end
  M.line[#M.line+1]=entry
  return true
 end
 local function add_own(control,a,b,piece,front)
  local hex,why=core.encode_call({K.SCREEN,control,a,b},4,S.ctx)
  if not hex then log('MOD_OPTIONS_REFUSED tick='..tostring(S.tick)..' what='..control..' why='..tostring(why));return false end
  if front then table.insert(M.line,1,{hex=event..hex});return true end
  return add({hex=event..hex,piece=piece})
 end
 -- A captured event of this PC (the replay core's wrapper, encoded): true when it waits in line.
 function M.hold(hex,named)
  if M.open and #M.line==0 then return false end
  if not add({hex=hex,named=named}) then
   if M.dropped==1 then log('MOD_OPTIONS_FULL tick='..tostring(S.tick)..' waiting='..#M.line) end
   return false
  end
  M.held=M.held+1
  return true
 end
 -- Before the first step: a mod's word, and all it writes into a notebook, waits as it was said. X4's own word for its top
 -- menu and our own go through as before. True when it waits (or, the list full, is dropped and counted: never run here alone).
 local first_words={}
 function M.early(name,a,b,...)
  if not first_words or S.replaying or S.tick~=nil and gate.ui_replay_local()~=1 then return false end
  if name~='SetNPCBlackboard' and (core.ui_only(name,a,b,...) or tostring(a):sub(1,5)=='X4LAN') then return false end
  if #first_words>=K.LINE_MAX then
   M.dropped=M.dropped+1
   if M.dropped==1 then log('MOD_OPTIONS_FULL tick='..tostring(S.tick)..' waiting='..#first_words) end
   return true
  end
  first_words[#first_words+1]={name=name,n=select('#',...)+2,a,b,...}
  return true
 end
 -- A mod hands its saved table to the scripts.
 local function copy(t,most) return (assert(K.unpack((assert(K.pack(t,most))),most))) end
 local function ask(idx,key,own,seen)
  local game=reads(1,key)
  local a=M.asked[idx]
  if a and a.key==key and not a.done then a.own=own;return end   -- the answer is on its way: it goes into this table
  if a and a.key==key and M.shared[key] and game then   -- once more: what the player changed
   local bytes,why=K.pack(own)
   local list=bytes and K.changes(a.before,copy(own),copy(game))
   if list and #list>0 then
    bytes,why=K.pack(list,K.CHANGE)
    if not bytes then list={{whole=true,v=copy(own)}};bytes,why=K.pack(list,K.CHANGE) end   -- so many that the table itself is shorter
    if why~=0 then bytes=nil end   -- a value that stays out would read as a name that went
   end
   if not bytes then
    log('ERROR MOD_OPTIONS_TOO_LARGE tick='..tostring(S.tick)..' table='..names[idx]..' why='..tostring(why)..' (this change stays on this PC)')
    return
   end
   local pieces=#list>0 and K.pieces(idx,bytes,'d') or {}
   if #list>0 and #M.line+#pieces+1>K.LINE_MAX then
    log('MOD_OPTIONS_REFUSED tick='..tostring(S.tick)..' what=change table='..names[idx]..' why=line_full (it goes with the next one)')
    return
   end
   a.own,a.before=own,copy(own)
   if #list>0 then
    for _,e in ipairs(pieces) do add_own(e[1],e[2],e[3],true) end
    if add_own('n'..idx,key,names[idx]) then a.pending=(a.pending or 0)+1 end
   end
   log('MOD_OPTIONS_AGAIN tick='..tostring(S.tick)..' slot='..me..' table='..names[idx]..' changes='..#list..' sends='..(#list>0 and #bytes or 0))
   return
  end
  M.asked[idx]={key=key,own=own}
  local bytes,skipped
  local has=game and next(game)~=nil
  if me==host and (not has or M.new_until and not M.shared[key] and next(own)~=nil) then
   bytes,skipped=K.pack(own)
   if not bytes then
    log('ERROR MOD_OPTIONS_TOO_LARGE tick='..tostring(S.tick)..' table='..names[idx]..' why='..tostring(skipped)..' (the mod starts with its own defaults in this game)')
    if not has then bytes,skipped='{}',0 end
   end
   for _,e in ipairs(bytes and K.pieces(idx,bytes) or {}) do add_own(e[1],e[2],e[3],true) end
  end
  add_own('h'..idx,key,names[idx])
  add({barrier=idx})
  log('MOD_OPTIONS_ASKED tick='..tostring(S.tick)..' slot='..me..' table='..names[idx]..' key='..key..' player_seen='..tostring(seen)..
   ' sends='..(bytes and #bytes or 0)..' skipped='..tostring(skipped or 0)..' line='..#M.line)
 end
 -- A long event of a mod (its call, encoded): in pieces that stand in the line like any word, so the order stays. Every PC
 -- puts them together again and makes the call at the step of the last one (M.run).
 function M.long(hex,what,number)
  local bytes=hex:gsub('%x%x',function(h) return string.char(tonumber(h,16)) end)
  local pieces=K.pieces(number or K.CALL,bytes,'e')
  if #M.line+#pieces>K.LINE_MAX then
   M.dropped=M.dropped+1
   log('MOD_LONG_REFUSED tick='..tostring(S.tick)..' what='..tostring(what)..' bytes='..#bytes..' why=line_full')
   return false
  end
  for _,e in ipairs(pieces) do add_own(e[1],e[2],e[3],#pieces>K.EVENTS_A_STEP) end
  if number then return true end
  M.longs=M.longs+1
  if M.longs<=5 or M.longs%50==0 then log('MOD_LONG tick='..tostring(S.tick)..' what='..tostring(what)..' bytes='..#bytes..' pieces='..#pieces..' n='..M.longs) end
  return true
 end
 -- An event that comes in every step is a clock of a mod (one a picture: two to four a step, in the queue that carries the
 -- player's clicks), or a slider that is drawn. Its latest word goes out with the next step, once, and only while few others
 -- wait; an older one that has not gone is let go. The same words with other NUMBERS are the same clock: a menu may send all
 -- it has under one name, and its button is no newer word of its slider. Before any other word goes, the ones that wait go,
 -- in the order they came: who hears 'confirm' has heard the value. True: not now.
 local clocks,kept,came,passing={},0,0,false
 local function said(value,depth)
  local kind=type(value)
  if kind=='number' then return '#' end
  if kind~='table' or depth>4 then return tostring(value) end
  local keys={}
  for k in pairs(value) do keys[#keys+1]=type(k)=='number' and k or tostring(k) end
  table.sort(keys,function(a,b) if type(a)==type(b) then return a<b end;return type(a)=='number' end)
  for i,k in ipairs(keys) do
   local v=value[k]
   keys[i]=tostring(k)..'='..said(v,depth+1)
  end
  return '{'..table.concat(keys,',')..'}'
 end
 local function send(c)
  local w,deed=c.last,S.deed
  c.last,passing,S.deed=nil,true,w.deed
  local ok,why=pcall(S.capture_event[w.name],unpack(w,1,w.n))
  passing,S.deed=false,deed
  if not ok then log('ERROR MOD_CLOCK_LOST tick='..tostring(S.tick)..' why='..tostring(why)) end
 end
 local function waiting()
  local all={}
  for _,c in pairs(clocks) do if c.last then all[#all+1]=c end end
  table.sort(all,function(a,b) return a.came<b.came end)
  return all
 end
 local function clock(name,what,...)
  if name~='AddUITriggeredEvent' then return false end
  local key=what..'/'..said((select(3,...)),1)
  local c=clocks[key]
  if not c then
   if kept>=K.CLOCKS_KEPT then   -- a running number in a name makes one a call
    kept=0
    for k,old in pairs(clocks) do if not old.last and S.tick-old.step>K.WAIT then clocks[k]=nil else kept=kept+1 end end
   end
   clocks[key]={step=S.tick,row=1};kept=kept+1
   return false
  end
  if c.step~=S.tick then c.row=S.tick==c.step+1 and c.row+1 or 1;c.step=S.tick end
  if c.row<K.STEADY then return false end
  if S.mod_answers and S.mod_answers.clock((select(3,...))) then M.steadies=M.steadies+1;return true end
  if c.last then M.steadies=M.steadies+1
  elseif not c.told then c.told=true;log('MOD_CLOCK tick='..S.tick..' what='..what..' (once a step from here on)') end
  came=came+1
  c.last,c.came={name=name,deed=S.deed,n=select('#',...),...},came
  return true
 end
 function M.steady(name,what,...)
  if passing or not S.tick then return false end
  if clock(name,what,...) then return true end
  for _,c in ipairs(waiting()) do send(c) end
  return false
 end
 local function queued() return gate.ui_replay_status and tonumber(tostring(gate.ui_replay_status()):match(' queued=(%d+)')) or 0 end
 local function clocks_out()
  if #M.line>0 then return end
  for _,c in ipairs(waiting()) do if queued()<K.CLOCK_ROOM then send(c) end end
 end
 local function slot_of(id)
  local ok,text=pcall(S.decimal,id)
  if not ok then return nil end
  for k=1,p.slots or 1 do
   local player=p.player_of(k)
   local okp,mine=pcall(S.decimal,player)
   if player and okp and mine==text then return k end
  end
 end
 -- A word for a notebook: before the first step it waits with the others, then it stands in the line like an event.
 local function book_out(kind,who,key,list,n)
  local k=slot_of(who)
  S.ctx.wide=true
  local hex,why=nil,'who'
  if k then hex,why=core.encode_call({k,key,unpack(list,1,n)},2+n,S.ctx,core.WIDE_MAX) end
  S.ctx.wide=nil
  if hex and M.long(hex,'notebook '..key,kind) then return true end
  if not hex then log('MOD_BOOK_REFUSED tick='..tostring(S.tick)..' key='..key..' why='..tostring(why)) end
  return false
 end
 function M.book(kind,who,key,list,n)
  if first_words then
   if #first_words>=K.LINE_MAX then M.dropped=M.dropped+1;return false end
   first_words[#first_words+1]={name='book',kind,who,key,list,n}
   return true
  end
  for _,c in ipairs(waiting()) do send(c) end   -- a slider's value goes before the word about it
  return book_out(kind,who,key,list,n)
 end
 -- A mark behind what this PC has sent so far: M.run says when it has run (mod_answers' next word waits for it). none: this
 -- PC has changed nothing.
 function M.fence(none) return add_own('w',none and 1 or nil) end
 -- A word with what was read behind it, for the others' Lua.
 function M.tape(kind,tape)
  if first_words then return false end
  S.ctx.wide=true
  local ok,hex=pcall(core.encode_call,tape,tape.n,S.ctx,core.WIDE_MAX)
  S.ctx.wide=nil
  return ok and hex~=nil and M.long(hex,'follow '..tostring(tape[2]),kind)==true
 end
 M.option,M.slot_of=option_key,slot_of
 -- The first words join the line, once player 1 is there (at the window's first step at the latest).
 local function first_out(tick)
  if not first_words or not p.player_of(1) and tick<(p.first or 1) then return end
  local list,tables,refused=first_words,0,0
  first_words=nil
  for _,w in ipairs(list) do
   local ok,why
   if w.name=='book' then ok,why=pcall(book_out,unpack(w,1,5))
   elseif w.name=='SetNPCBlackboard' then
    local idx,key=option_key(w[2],w[3]),w[2]
    local seen=idx and slot_of(w[1])
    if seen then
     tables=tables+1
     ok,why=pcall(ask,idx,key,w[3],seen)
    else   -- no option: as in play, where the native guard refuses it (that guard lets a call of this frame through)
     ok,refused=true,refused+1
     if refused<=8 then log('MOD_OPTIONS_NOT_SHARED tick='..tick..' key='..tostring(key):sub(1,64)..' type='..type(w[3])..' why=before_the_first_step') end
    end
   else ok,why=pcall(S.capture_event[w.name],unpack(w,1,w.n)) end
   if not ok then log('ERROR MOD_OPTIONS_EARLY_LOST tick='..tick..' what='..w.name..' why='..tostring(why)) end
  end
  if #list>0 then log('MOD_OPTIONS_EARLY tick='..tick..' words='..#list..' tables='..tables..' refused='..refused..' line='..#M.line) end
 end
 env.SetNPCBlackboard=function(id,key,value,...)
  if M.early('SetNPCBlackboard',id,key,value,...) then return end
  if type(value)=='table' and type(key)=='string' and not S.replaying and gate.ui_replay_local()==1 then
   local idx=option_key(key,value)
   local seen=idx and slot_of(id)
   if seen then return ask(idx,key,value,seen) end
  end
  return stock.set(id,key,value,...)
 end

 -- ---- at the apply: every PC, the same step, the same order ----
 local function scripts_share(key,from,to)
  stock.signal(K.MD_SCREEN,K.MD_CONTROL,{key=key,from=from,to=to})
 end
 -- The key's table in the world: the player whose notebook has it, or nil. A table with nothing in it counts only once the
 -- key is shared (a save may hold an empty one from before).
 local function holder(key)
  for k=1,p.slots or 1 do
   local t,player=reads(k,key)
   if t and (M.shared[key] or next(t)~=nil) then return k,t,player end
  end
 end
 local function told(tick,slot,idx,key,from,t,expected)
  local bytes,skipped=K.pack(t)
  log('MOD_OPTIONS tick='..tick..' slot='..slot..' table='..names[idx]..' key='..key..' from='..from..' bytes='..(bytes and #bytes or -1)..
   ' digest='..(bytes and K.digest(bytes) or tostring(skipped))..(expected and ' expected='..expected or '')..' skipped='..(bytes and skipped or 0))
 end
 -- The table is the game's from here on, on every PC: before a value of the game can stand in it, by our hand or by the
 -- mod's own (it may read the notebook itself). The launcher then keeps a guest's own values out of it.
 local function shared(key,idx)
  M.shared[key],M.table_of[key]=true,idx
  if idx and names[idx] then env.X4LAN_MOD_SHARED[names[idx]]=true end
 end
 -- This PC's own Lua table takes the game's values; not while a newer change of its player is still on its way.
 local function take(tick,slot,idx,t)
  local a=M.asked[idx]
  if not a or not (a.done or slot==me) or (a.pending or 0)>0 then return end
  local changed,kept=K.fill(a.own,copy(t))
  a.done=true
  a.before=K.pack(a.own) and copy(a.own) or {}
  a.seen=K.pack(t)
  log('MOD_OPTIONS_OWN tick='..tick..' slot='..me..' table='..names[idx]..' changed='..changed..' kept_own='..kept)
  return changed
 end
 local function at(t,path)
  for _,name in ipairs(path) do
   if type(t)~='table' then return nil end
   t=t[name]
  end
  return t
 end
 -- What a script changed in another player's name: its word to the Lua goes to that player's PC alone, so the others' tables
 -- follow at the look. A name this PC's player changed and did not hand over yet stays his, and is still found when he does.
 -- Where the game's value is another one since, the game's counts: a script's word to this PC writes into the same table,
 -- and what it wrote may be old by now.
 local function follow(tick,key,t,bytes)
  local idx=M.table_of[key]
  local a=idx and M.asked[idx]
  if not (a and a.done and bytes and bytes~=a.seen) or (a.pending or 0)>0 or not K.pack(a.own) then return end
  local seen,his,back=K.unpack(a.seen),{},{}
  for _,c in ipairs(K.changes(a.before,copy(a.own),t)) do
   local now=c.p and at(t,c.p)
   if c.p and same(at(seen,c.p),now) then his[#his+1]=c;back[#back+1]={p=c.p,v=now} end
  end
  local put=copy(t)
  K.change(put,his)
  if take(tick,me,idx,put)>0 then M.follows=M.follows+1 end
  K.change(a.before,back)
  a.seen=bytes
 end
 -- Slot k's mod asked: its notebook points at the game's table. false: nobody has one yet.
 local function share(tick,slot,idx,key)
  local from,t,player=holder(key)
  local source='game'
  if from and M.new_until and not M.shared[key] then   -- the host's word says whether it has options of its own
   if M.bytes[idx] then from=nil elseif slot~=host and tick<M.new_until then return false end
  end
  if not from then
   if not M.bytes[idx] then return false end
   player=p.player_of(1)
   if not player then return false end
   stock.set(player,key,(assert(K.unpack(M.bytes[idx]))))
   from,source=1,'host'
   t,player=reads(1,key)
   if not t then log('ERROR MOD_OPTIONS_LOST tick='..tick..' key='..key);return false end
   M.bytes[idx]=nil   -- the game has them now
  end
  shared(key,idx)
  M.who[key]=M.who[key] or {}
  if not M.who[key][1] and from~=1 then   -- player 1's notebook is the one a save keeps
   local first=p.player_of(1)
   if first then scripts_share(key,player,first) end
  end
  M.who[key][1]=true
  local target=p.player_of(slot)
  if slot~=from and slot~=1 and target then scripts_share(key,player,target) end
  M.who[key][slot]=true
  M.shares=M.shares+1
  told(tick,slot,idx,key,source..':'..from,t)
  if slot==me then take(tick,slot,idx,t) end
  return true
 end
 -- Slot k's player changed the table in a menu: the changed names are set in the table that stands, by the MD half: what a
 -- script keeps beside them (a ship, a long text) stays, also where Lua could not carry it. Two steps later the row, and
 -- every PC's own table takes the values.
 local function later(tick,slot,idx,key,list,refused,after)
  M.due[#M.due+1]={tick=tick,slot=slot,idx=idx,key=key,list=list,refused=refused,after=after,expected=after and K.digest((K.pack(after)))}
 end
 local function change(tick,slot,idx,key,bytes)
  local list=K.unpack(bytes,K.CHANGE)
  if not K.changes_ok(list) then return false,'mod_change' end
  local from,t,player=holder(key)
  if not from or not M.shared[key] then return false,'mod_not_shared' end
  local kept,refused={},0
  for _,c in ipairs(list) do
   local old=t
   for i=1,c.whole and 0 or #c.p do old=type(old)=='table' and old[c.p[i]] or nil end
   local packed,skipped=true,0
   if type(old)=='table' then packed,skipped=K.pack(old) end
   if packed and skipped==0 then kept[#kept+1]=c else refused=refused+1 end   -- the whole of it would go, with what Lua cannot carry
  end
  -- what the table must be when the scripts have run: the row shows it beside what is there then
  local last=M.due[#M.due]
  local after=K.pack(last and last.tick==tick and last.key==key and last.after or t)
  after=after and K.unpack(after)
  if not after then return false,'mod_table' end
  K.change(after,kept)
  if not K.pack(after) then return false,'mod_too_large' end
  if #kept>0 then stock.signal(K.MD_SCREEN,K.MD_SET,{key=key,from=player,list=kept}) end
  for k=1,p.slots or 1 do
   local to=k~=from and M.who[key][k] and p.player_of(k)
   if to then scripts_share(key,player,to) end   -- a late guest's are copies until its own word: here too
  end
  M.changes=M.changes+1
  later(tick,slot,idx,key,kept,refused,after)
  return true,'mod_changed='..#kept..(refused>0 and ' refused='..refused or '')
 end
 local function changed(tick)
  while M.due[1] and M.due[1].tick+2<=tick do
   local d=table.remove(M.due,1)
   local t=reads(1,d.key)
   if not t then log('ERROR MOD_OPTIONS_LOST tick='..d.tick..' key='..d.key)
   else
    if d.list then told(d.tick,d.slot,d.idx,d.key,'change:'..#d.list..(d.refused>0 and '+refused:'..d.refused or ''),t,d.expected) end
    local a=M.asked[d.idx]
    if d.list and a and a.done and (a.pending or 0)==0 then K.change(a.own,copy(d.list,K.CHANGE)) end   -- a name that went goes from this PC's own table too
    take(d.tick,d.slot,d.idx,t)
   end
  end
 end
 local function settle(tick,idx)
  local list=M.waiting[idx]
  if not list then return end
  M.waiting[idx]=nil
  for _,w in ipairs(list) do if not share(tick,w.slot,idx,w.key) then M.waiting[idx]=M.waiting[idx] or {};table.insert(M.waiting[idx],w) end end
 end
 -- One of our events. ok, what happened: the same words on every PC.
 function M.run(slot,args,n,tick)
  local control=args[2]
  if type(control)~='string' then return false,'mod_control' end
  local letter,idx,i,of=control:match('^([cde])(%d+):(%d+)/(%d+)$')
  if idx then
   idx,i,of=tonumber(idx),tonumber(i),tonumber(of)
   if letter=='c' and slot~=host then M.refused=M.refused+1;return false,'mod_not_host' end
   if not (letter=='e' and idx>=1 and idx<=(S.mod_answers and K.CALLS or K.CALL) or letter~='e' and names[idx]) or i<1 or of<i or of>math.ceil(K.BYTES_MAX/(2*K.PIECE)) or type(args[3])~='string' or type(args[4])~='string' then
    M.refused=M.refused+1;return false,'mod_piece' end
   local at=letter..slot..':'..idx
   local c=M.coming[at]
   if i==1 then c={of=of,got=0,parts={}};M.coming[at]=c end
   if not c or c.of~=of or c.got~=i-1 then M.coming[at]=nil;M.refused=M.refused+1;return false,'mod_order' end
   c.got=i;c.parts[i]=args[3]..args[4]
   if i<of then return true,'mod_piece='..i..'/'..of end
   local bytes=table.concat(c.parts)
   if letter=='d' then c.bytes=bytes;return true,'mod_change_bytes='..#bytes end   -- the word that ends it follows
   M.coming[at]=nil
   if letter=='e' then   -- a long event of a mod: whole now
    local hex=bytes:gsub('.',function(c) return string.format('%02x',c:byte()) end)
    if idx==K.CALL then M.ran=M.ran+1;return S.run_long(slot,hex,tick) end
    S.ctx.wide=true
    local call,many=core.decode_call(hex,S.ctx)   -- how many, or why not
    S.ctx.wide=nil
    if not call then M.refused=M.refused+1;return false,'mod_book='..tostring(many) end
    return S.mod_answers.run(slot,idx,call,tick,many)
   end
   local t,why=K.unpack(bytes)
   if not t then M.refused=M.refused+1;return false,'mod_table='..tostring(why) end
   M.bytes[idx]=bytes
   settle(tick,idx)
   return true,'mod_table='..idx..' bytes='..#bytes..' digest='..K.digest(bytes)
  end
  letter,idx=control:match('^([hn])(%d+)$')
  idx=tonumber(idx)
  if idx then
   local key=args[3]
   if not names[idx] or args[4]~=names[idx] then   -- the lists come from the same files on every PC: no other mod's table is ever taken for it
    M.refused=M.refused+1
    return false,'mod_name'
   end
   if type(key)~='string' or #key>64 or not key:match('^%$[%w_]+$') then M.refused=M.refused+1;return false,'mod_key' end
   if letter=='n' then
    local at='d'..slot..':'..idx
    local c=M.coming[at]
    M.coming[at]=nil
    local ok,what=false,'mod_order'
    if c and c.bytes then ok,what=change(tick,slot,idx,key,c.bytes) end
    local a=M.asked[idx]
    if slot==me and a and (a.pending or 0)>0 then a.pending=a.pending-1 end
    if not ok then   -- on every PC alike; the player's own table goes back to the game's
     M.refused=M.refused+1
     log('MOD_OPTIONS_REFUSED tick='..tick..' slot='..slot..' what=change table='..names[idx]..' why='..what)
     if slot==me and M.shared[key] then later(tick,slot,idx,key) end
    end
    return ok,what
   end
   if share(tick,slot,idx,key) then
    settle(tick,idx)
    return true,'mod_shared='..idx
   end
   M.waiting[idx]=M.waiting[idx] or {}
   table.insert(M.waiting[idx],{slot=slot,key=key})
   return true,'mod_waits='..idx
  end
  if control=='w' then
   if S.mod_answers then S.mod_answers.done(slot,args[3]==1) end
   return true,'mod_change_done'
  end
  if control=='r' then
   -- A late guest is there. No mod on its PC hears a load, so none hands anything over: its player's notebook gets every
   -- table of the game here, on every PC, and its own Lua tables take the game's values, as if its mods had asked. The
   -- notebooks its PC had to fill by copy point at the one table again.
   local done=0
   local keys={}
   for key in pairs(M.shared) do keys[#keys+1]=key end
   table.sort(keys)
   for _,key in ipairs(keys) do
    local first=p.player_of(1)
    M.who[key]=M.who[key] or {}
    M.who[key][slot]=true
    for k=2,p.slots or 1 do
     local to=M.who[key][k] and p.player_of(k)
     if first and to then scripts_share(key,first,to);done=done+1 end
    end
    local idx=M.table_of[key]
    local own=slot==me and idx and not M.asked[idx] and rawget(env,names[idx])
    local game=type(own)=='table' and reads(1,key)
    if game then
     M.asked[idx]={key=key,own=own}
     take(tick,slot,idx,game)
    end
   end
   return true,'mod_again='..done
  end
  M.refused=M.refused+1
  return false,'mod_control'
 end

 -- ---- every step, this PC's own line ----
 local function send(entry)
  if entry.named and gate.ui_missions_push then return gate.ui_missions_push(core.OP_LUA_GLOBAL,entry.hex,entry.named)==1 end
  return gate.ui_replay_push(core.OP_LUA_GLOBAL,entry.hex)==1
 end
 local function status()
  return 'open='..(M.open and 1 or 0)..' line='..#M.line..' held='..M.held..' sent='..M.sent..' dropped='..M.dropped..' late='..M.late..
   ' shares='..M.shares..' changes='..M.changes..' refused='..M.refused..' long='..M.longs..' long_ran='..M.ran..' clock='..M.steadies..' follows='..M.follows
 end
 M.status=status
 function M.frame(tick)
  M.join_fill(tick)
  first_out(tick)
  changed(tick)
  if me~=host and tick==M.new_until then   -- the host's mod said nothing: asked once more, for what the save has
   for idx,name in ipairs(names) do
    local a=M.asked[idx]
    if a and not a.done then add_own('h'..idx,a.key,name,nil,true) end
   end
  end
  if tick>=(p.first or 1) then
   local n=0
   local before=#M.line>0 and queued() or 0
   while #M.line>0 and n<K.EVENTS_A_STEP and before+n<K.QUEUE_MAX do
    local e=M.line[1]
    if e.barrier then
     local a=M.asked[e.barrier]
     e.since=e.since or tick
     if not (a and a.done) then
      if tick-e.since<K.WAIT then break end
      M.late=M.late+1
      log('ERROR MOD_OPTIONS_LATE tick='..tick..' slot='..me..' table='..names[e.barrier]..' (no answer in '..K.WAIT..' steps: the mod goes on with the scripts\' defaults)')
     end
     table.remove(M.line,1)
    else
     if not send(e) then break end   -- the window is not open yet, or this slot's queue is full: the next step
     if not M.open then
      M.open=true
      log('MOD_OPTIONS_OPEN tick='..tick..' slot='..me..' waiting='..#M.line)
     end
     table.remove(M.line,1)
     M.sent=M.sent+1;n=n+1
     if e.piece then break end
    end
   end
   if #M.line==0 and tick>(p.first or 1)+K.WAIT then M.open=true end
   clocks_out()
  end
  if tick%K.LOOK_EVERY==0 then
   log('MOD_OPTIONS_STATE tick='..tick..' slot='..me..' '..status())
   local keys={}
   for key in pairs(M.shared) do keys[#keys+1]=key end
   table.sort(keys)
   for _,key in ipairs(keys) do
    local game=reads(1,key) or {}
    local bytes=K.pack(game)
    follow(tick,key,game,bytes)
    local same,of=0,0
    for k=2,p.slots or 1 do
     if M.who[key][k] then
      of=of+1
      local t=reads(k,key)
      if t and K.pack(t)==bytes then same=same+1 end
     end
    end
    log('MOD_OPTIONS_LOOK tick='..tick..' key='..key..' bytes='..(bytes and #bytes or -1)..' digest='..(bytes and K.digest(bytes) or '-')..' notebooks='..same..'/'..of)
   end
  end
 end

 -- ---- a late guest ----
 -- Player 1's notebook is in the save it loads; the other players' are in none (their entities are made again): what was
 -- shared, by whom, and which saved table it is: 'key=1.2.3:1;key=...', behind the step a new game waits to (0: none); then what is on its way at that step (pieces, a table nobody asked for yet, who
 -- waits for one), packed, on one line.
 function M.join_state()
  local out={}
  for key in pairs(M.shared) do
   local list={}
   for k in pairs(M.who[key] or {}) do list[#list+1]=k end
   table.sort(list)
   out[#out+1]=key..'='..table.concat(list,'.')..':'..tostring(M.table_of[key] or '')
  end
  table.sort(out)
  local way={coming={},bytes={},waiting={}}
  for at,c in pairs(M.coming) do way.coming[at]={of=c.of,got=c.got,parts=c.parts} end
  for idx,bytes in pairs(M.bytes) do
   local parts={}
   for i=1,#bytes,K.TEXT_MAX do parts[#parts+1]=bytes:sub(i,i+K.TEXT_MAX-1) end
   way.bytes['t'..idx]=parts
  end
  for idx,list in pairs(M.waiting) do way.waiting['t'..idx]=list end
  local head='v4|'..(M.new_until or 0)..'|'..table.concat(out,';')..'|'
  if next(way.coming)==nil and next(way.bytes)==nil and next(way.waiting)==nil then return head end
  local text=K.pack(way,K.WAY)
  assert(text,'mod options join state: what is on its way does not fit')
  return head..text:gsub('[%c\\\128-\255]',function(c) return string.format('\\%02x',c:byte()) end)
 end
 local filling
 function M.join_restore(text)
  local new,list,way=tostring(text):match('^v4|(%d+)|([^|]*)|(.*)$')
  assert(list,'mod options join state')
  M.new_until=tonumber(new)>0 and tonumber(new) or nil
  if way~='' then
   way=assert(K.unpack((way:gsub('\\(%x%x)',function(h) return string.char(tonumber(h,16)) end)),K.WAY))
   for at,c in pairs(way.coming) do M.coming[at]={of=c.of,got=c.got,parts=c.parts,bytes=at:sub(1,1)=='d' and c.got==c.of and table.concat(c.parts) or nil} end
   for idx,parts in pairs(way.bytes) do M.bytes[tonumber(idx:sub(2))]=table.concat(parts) end
   for idx,w in pairs(way.waiting) do M.waiting[tonumber(idx:sub(2))]=w end
  end
  for key,slots,idx in list:gmatch('([^=;]+)=([%d%.]*):(%d*)') do
   shared(key,tonumber(idx))
   M.who[key]={}
   for k in slots:gmatch('%d+') do
    k=tonumber(k)
    M.who[key][k]=true
    if k~=1 then filling=filling or {};filling[#filling+1]={key=key,slot=k} end
   end
  end
  if next(M.shared)~=nil then add_own('r',nil,nil,nil,true) end   -- before a word of the mods
  log('MOD_OPTIONS_JOINED '..tostring(text):sub(1,200))
  M.join_fill(S.tick or 0)
 end
 function M.join_fill(tick)
  if not filling then return end
  local left
  for _,f in ipairs(filling) do
   local game=reads(1,f.key)
   local player=game and p.player_of(f.slot)
   if player then
    local t=reads(f.slot,f.key)
    if not t then stock.set(player,f.key,(assert(K.unpack((assert(K.pack(game))))))) end
    log('MOD_OPTIONS_FILLED tick='..tick..' slot='..f.slot..' key='..f.key..' had='..(t and 1 or 0))
   else left=left or {};left[#left+1]=f end
  end
  filling=left
 end
 log('MOD_OPTIONS_ARMED slot='..me..' host='..host..' tables='..table.concat(names,',')..' first='..tostring(p.first))
 return M
end
