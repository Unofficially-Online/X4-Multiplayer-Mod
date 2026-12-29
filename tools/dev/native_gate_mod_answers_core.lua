-- One answer to one question, and a mod's notebook (native_gate_mod_answers; with the options of mods,
-- native_gate_mod_options_core.lua, whose line carries every word of this part).
--
-- An ordinary mod is written for one PC: its scripts ask its Lua (raise_lua_event), often with a list of commands in the
-- player's notebook, and the Lua answers into the scripts (AddUITriggeredEvent), empties the list and writes what it found.
-- In a session the scripts run on every PC, so the Lua of every PC hears the question and every one answered. Here:
--   the question   the library puts two marks around it in X4's queue (md_presentation/raise_marks.rs): for which player. A
--                  question in a player's own cue or behind that player's own click reaches that PC alone, as X4 shows a menu
--                  to its player; one that is nobody's reaches every PC.
--   the answer     is given by one PC: the asked player's, or the host's. What the Lua of the others says meanwhile is
--                  taken and goes nowhere. An answer that comes later from a frame's own script (an alarm) is known by the
--                  word of the question it is named after.
--   the notebook   what a mod writes is an order: every PC writes it at the same step, in its order with the events. A list
--                  that was read and set to nil is "read to entry n": the PC that read it sees only newer entries at once,
--                  the world's list goes at the order's step if nothing newer stands in it, and a PC whose Lua is late
--                  keeps the entries for itself until it has heard them. Any other value is one entry, known by its content.
--   X4's own lists a mod changes a list of X4's (a blacklist), remembers what it wrote and compares at its next word: what is
--                  missing the player took out. On one PC the change is done by then; here it runs with this PC's orders, some
--                  steps later. So a word of a name whose answer once changed something of X4's waits until the last such
--                  change has run (M.fence: a mark behind it in the same line), and every word that comes meanwhile goes
--                  behind it: a mod hears its words in their order. On the PCs that only listen too: their Lua remembers
--                  as well.
--                  A list is made anew by a word for one player: in one company that word goes to the others' Lua as well,
--                  behind the change (FOLLOW: the word, what was read in the notebook behind it, the number of the list),
--                  and what it calls there goes nowhere: the mod's next word is about the new list, whoever's PC gives
--                  the answer. What a mod does by itself a frame later is not stopped there (loose=).
--   the player     a mod knows one player and often keeps its number from the load on. Whatever player it names, a question
--                  is read in the notebook its script wrote to (the mark's second number: that player's whose scope was
--                  open, else player 1's), and what the Lua writes is its own PC's player's, whose event goes out behind it.
-- A click, a file that loads, a slider: said by one PC itself, that player's own, as before. Player 1's PC says which of its
-- words are the player's (A.deed); the others it says for the game, and what the scripts ask behind them is nobody's.
--   a late guest   X4 loads on its PC alone, so the scripts must not hear a load, and what they said to the Lua at the
--                  game's own load (load this file, here are the menus, begin) its mods never heard: they would stand still.
--                  Every PC keeps the words of the beginning, with what the Lua read in the notebook behind each; the
--                  guest's Lua hears them at its first step, and what it says to them goes nowhere: the world has it.
local K=X4LAN_MOD_ANSWERS or {}
X4LAN_MOD_ANSWERS=K
K.MARK='X4LAN.'
K.READ,K.WRITE=2,3      -- a notebook word's number in the line's pieces (1: a long event)
K.FOLLOW=4              -- a word whose answer made a list, for the others' Lua
K.ASKED_KEPT=256        -- words of questions remembered for a late answer
K.ASKED_STEPS=36000
K.LOOK_EVERY=600
K.MADE_KEPT=256         -- as many as the library keeps
K.BEGIN_STEPS=600       -- the beginning: the load, and this many steps from the players' first on
K.BEGIN_WORDS=256
K.EARLY_NAMES=24        -- MOD_WORDS_EARLY names this many
K.BEGIN_BYTES=131072    -- of all of them, as they stand in the join state
K.FENCE_STEPS=120       -- longer than a call is on its way: a change that has not run by then is given up
K.LATER_MAX=4096        -- a mod's page is one burst: 1,700 words of Galaxy Trader's (27 Dec, md-0296m6-gt-fleet2)
K.LOOSE_STEPS=60        -- about a second
K.NAMES_KEPT=1024       -- words known by name
-- X4's own scripts' events: every PC's menus, as before; and debugLog, X4's word for every line of its log: hundreds at a
-- load, they took the room of the mods' words of the beginning (27 Dec, mb-0296m-book: 256 kept, 769 lost).
K.X4S_OWN={mapfilter=true,info_updatePeople=true,coverabilitychanged=true,debugLog=true}
-- The words an answer may be named after: 'alarm7:12.5' is asked for by 'alarm7'.
function K.words(text)
 local out={text}
 for w in tostring(text):gmatch('[^%s,;:|]+') do
  if #out>8 then break end
  if w~=text then out[#out+1]=w end
 end
 return out
end
local function copy(v,depth)   -- a mod empties the list it has read
 if type(v)~='table' or (depth or 0)>8 then return v end
 local out={}
 for k,one in pairs(v) do out[k]=copy(one,(depth or 0)+1) end
 return out
end
local function listy(t)   -- a list with something in it
 if type(t)~='table' or #t==0 then return false end
 local n=0
 for _ in pairs(t) do n=n+1 end
 return n==#t
end

-- S: the UI replay's session with its mod_options; p: the same parameters as that part's, and answers=false (off), joins=true (a late guest).
function K.attach(S,p,core)
 local env,gate,log=p.env,p.gate,p.log
 local me,host=p.own_slot or 1,p.host or 1
 local stock={set=env.SetNPCBlackboard,get=env.GetNPCBlackboard}
 local A={on=false,started=false,updating=false,asked={},asked_n=0,real={},reals={},named=0,book={},reads={},gens={},
  heard=0,early=0,first={},mine=0,others=0,held=0,late=0,read=0,written=0,kept=0,refused=0,
  began={},began_n=0,began_bytes=0,began_lost=0,bare={},bare_n=0,said=0,gone=0,
  changes={},later={},gone_by=0,fences={},unmarked={},waited=0,deepest=0,given_up=0,
  followed=0,unfollowed=0,loose=0,
  making=false,names=0}   -- changes[name]: its answer changed something of X4's (false: heard, and it did not); fences[slot]: such changes under way
 local OTHER,OWN=1,2

 local function answers(slot) return (slot>0 and slot or host)==me end
 local function here()   -- a word of this PC's own Lua, as M.early has it
  if S.replaying then return false end
  return S.tick==nil or gate.ui_replay_local()==1
 end
 local function content(v)   -- the mark of a value that is no list; nil: it cannot be told
  S.ctx.wide=true
  local ok,hex=pcall(core.encode_call,{v},1,S.ctx,core.WIDE_MAX)   -- as the line writes it: ships by their number, names in order
  S.ctx.wide=nil
  return ok and hex and X4LAN_MOD_OPTIONS.digest(hex) or nil
 end

 -- ---- the question ----
 local function note(arg,slot)
  if type(arg)~='string' or arg=='' then return end
  if A.asked_n>=K.ASKED_KEPT then
   local now,left=S.tick or 0,0
   for w,q in pairs(A.asked) do if now-q.tick>K.ASKED_STEPS then A.asked[w]=nil else left=left+1 end end
   if left>=K.ASKED_KEPT then A.asked,left={},0 end
   A.asked_n=left
  end
  for _,w in ipairs(K.words(arg)) do
   local q=A.asked[w]
   if not q then q={};A.asked[w]=q;A.asked_n=A.asked_n+1 end
   q[slot],q.tick=S.tick or 0,S.tick or 0   -- who asked, and when: two may ask by one name
  end
 end
 -- The words of the beginning: {name, param, key, what was read there, ...}, each once.
 -- Until when is the game's: a late guest has it from the others, its own first step is no beginning.
 A.begin_ends=(p.first or 1)+K.BEGIN_STEPS
 local function begins(slot) return slot==0 and (S.tick==nil or S.tick<A.begin_ends) end
 -- bare: said before our marks stood. X4's own are among them, one for each picture its load shows ('gfx_busy'), so how
 -- many kinds a PC heard is its own pace: counted apart (bare=), as in MOD_WORDS_EARLY. Said again with a mark: the game's.
 local function keep(hex,bare)   -- false: it is there
  if A.began[hex] then
   if A.bare[hex] and not bare then A.bare[hex],A.bare_n=nil,A.bare_n-1 end
   return false
  end
  A.began_n,A.began_bytes=A.began_n+1,A.began_bytes+#hex
  A.began[hex],A.began[A.began_n]=true,hex
  if bare then A.bare[hex],A.bare_n=true,A.bare_n+1 end
  return true
 end
 local function begin_word(tape,bare)
  S.ctx.wide=true
  local ok,hex=pcall(core.encode_call,tape,tape.n,S.ctx,core.WIDE_MAX)
  S.ctx.wide=nil
  if ok and hex and A.began[hex] then keep(hex,bare);return end
  if not (ok and hex) or A.began_n>=K.BEGIN_WORDS or A.began_bytes+#hex>K.BEGIN_BYTES then
   A.began_lost=A.began_lost+1
   if A.began_lost<=8 then log('MOD_BEGIN_LOST tick='..tostring(S.tick)..' what='..tostring(tape[1]):sub(1,64)..' why='..(ok and hex and 'full' or 'too_long')) end
   return
  end
  keep(hex,bare)
 end
 -- A late guest's Lua hears them at its first picture in the session, in their order: a file they load is there for the words behind it.
 local function begin_said()
  local list=A.waiting
  if not list or not A.on then return end
  A.waiting=nil
  for _,hex in ipairs(list) do
   S.ctx.wide=true
   local ok,args,n=pcall(core.decode_call,hex,S.ctx)
   S.ctx.wide=nil
   if ok and type(args)=='table' and type(args[1])=='string' then
    A.said=A.said+1
    note(args[2],0)   -- nobody's question: a clock it sets rings here too, and only the host's ringing is said
    A.now,A.about,A.page,A.tape_in=OTHER,0,1,{at=3,n=n,args=args}
    local before=gate.ui_replay_mute and gate.ui_replay_mute(host) or 0
    local fine,why=pcall(A.events,args[1],args[2])
    if gate.ui_replay_mute then A.muted=(A.muted or 0)+gate.ui_replay_mute(0)-before end
    A.now,A.tape_in=nil,nil
    if not fine then log('MOD_BEGIN_ERROR what='..args[1]:sub(1,64)..' why='..tostring(why):sub(1,160)) end
   else A.gone=A.gone+1 end   -- it names something that is no more
  end
  log('MOD_BEGIN_SAID tick='..tostring(S.tick)..' slot='..me..' words='..A.said..' gone='..A.gone)
 end
 local function left() return #A.later-A.gone_by end   -- the words that wait
 -- The changes of X4's lists by the answers so far have run.
 local function settled()
  for slot=1,p.slots or 1 do
   local f=A.fences[slot]
   if f and (S.tick or 0)-f.tick>K.FENCE_STEPS then
    A.given_up,A.fences[slot]=A.given_up+1,nil
    A.unmarked[slot]=A.unmarked[slot] or {}
    for name in pairs(f.names) do A.unmarked[slot][name]=true end   -- only this PC's copy makes that change: no waiting for it again
    if A.given_up<=8 then log('MOD_CHANGE_GIVEN_UP tick='..tostring(S.tick)..' slot='..slot..' waiting='..left()) end
   end
  end
  if next(A.fences)~=nil then return false end
  A.making=false
  return true
 end
 -- Does a word wait for the changes under way? One that changes something of X4's itself, or that nobody has heard here
 -- yet; and every one behind a list just made: until that has run the mod's Lua asks for a list X4 does not know, and
 -- makes another.
 local function waits(name) return (A.making or A.changes[name]~=false) and not settled() end
 -- A change has run. none: that player's PC changed nothing this time, only the others' Lua may have thought so.
 function A.done(slot,none)
  A.unmarked[slot]=nil
  local f=A.fences[slot]
  if not f or none and slot==me then return end
  f.left=f.left-1
  if f.left<=0 then A.fences[slot]=nil end
 end
 -- The answer made a list: the word goes to the others behind it.
 local function follow(tape,first)
  tape[1]=first
  if S.mod_options.tape(K.FOLLOW,tape) then return end
  A.unfollowed=A.unfollowed+1
  if A.unfollowed<=8 then log('MOD_FOLLOW_LOST tick='..tostring(S.tick)..' what='..tostring(tape[2]):sub(1,64)) end
 end
 -- The mod's Lua hears a word: this PC gives the answer, or another one does and what is called here goes nowhere.
 -- q.first: that player's PC has given it, and this is the number of the first list it made (q.args: what it read).
 local function hear(events,q)
  local own=not q.first and answers(q.slot)
  local by=q.slot>0 and q.slot or host
  if own then A.mine=A.mine+1 end
  A.now,A.about,A.page,A.tape=own and OWN or OTHER,q.slot,q.page,q.tape
  if q.first then
   note(q.arg,q.slot)   -- what the mod says to it a frame later is that player's PC's to say
   A.tape_in={at=4,n=q.n,args=q.args}
   A.followed,A.follow_tick,A.follow_name=A.followed+1,S.tick or 0,q.name
  end
  -- -1: what it calls before this PC's window opens waits for it
  local before,had,taken=0,0,0
  -- The third: of a word that is nobody's this PC says itself what concerns its own player's company (their ship gets the list).
  if gate.ui_replay_mute then before,had,taken=gate.ui_replay_mute(own and -1 or by,q.first or 0,q.slot==0 and 1 or 0) end
  local ok,why=pcall(events,q.name,q.arg)
  local calls,made=0,0
  if gate.ui_replay_mute then
   local now,has,took=gate.ui_replay_mute(0)
   had=had or 0
   calls,made=now-before,(has or 0)-had
   if not q.first and made+(took or 0)-(taken or 0)>0 then A.making=true end
  end
  A.now,A.tape,A.tape_in=nil,nil,nil
  if not own then A.muted=(A.muted or 0)+calls end
  if own and made>0 and q.follow then follow(q.tape,had+1) end
  if calls>0 then A.changes[q.name]=true
  elseif A.changes[q.name]==nil and A.names<K.NAMES_KEPT then A.changes[q.name],A.names=false,A.names+1 end
  if q.first==nil and A.changes[q.name] then
   -- Of nobody's word the others' Lua may make a change where this one made none: they get their mark either way.
   local marked=own and (calls>0 or q.slot==0 and (p.slots or 1)>1) and S.mod_options.fence(calls==0)
   if calls>0 and (marked or not own and not (A.unmarked[by] and A.unmarked[by][q.name])) then
    local f=A.fences[by] or {left=0,names={}}
    A.fences[by],f.left,f.tick,f.names[q.name]=f,f.left+1,S.tick or 0,true
   end
  end
  if q.tape and not q.follow then begin_word(q.tape,q.bare) end
  if not ok then error(why,0) end
 end
 -- The words that wait, in their order, until one of them makes a change to wait for. all: none waits any more.
 local function hear_waiting(all)
  while left()>0 and (all or settled()) do
   A.gone_by=A.gone_by+1
   local q=A.later[A.gone_by]
   if left()==0 then A.later,A.gone_by={},0 end
   local fine,why=pcall(hear,A.events,q)
   if not fine then log('MOD_ANSWER_ERROR what='..tostring(q.name):sub(1,64)..' why='..tostring(why):sub(1,160)) end
  end
 end
 local function later(q)
  A.later[#A.later+1]=q
  A.deepest=math.max(A.deepest,left())
  if left()>=K.LATER_MAX then   -- the order of the words is worth more than one change: a list may be made twice
   A.given_up=A.given_up+1
   if A.given_up<=8 then log('MOD_CHANGE_GIVEN_UP tick='..tostring(S.tick)..' slot='..tostring(q.slot)..' waiting='..left()..' why=too_many') end
   hear_waiting(true)
  end
 end
 local function on_event(events,name,arg)
  if type(name)=='string' and name:sub(1,5)=='X4LAN' then
   local mark=name:sub(1,#K.MARK)==K.MARK and name:sub(#K.MARK+1)
   if not mark then return events(name,arg) end   -- our own scripts' events
   local slot,page=mark:match('^For(%d)(%d)$')   -- 'Done': none
   A.slot,A.written_in=tonumber(slot),tonumber(page)
   return
  end
  local slot,page=A.slot,A.written_in or 1
  local bare=slot==nil
  if K.X4S_OWN[name] then slot=nil
  elseif slot==nil and not A.started and not p.joins then slot=0 end   -- the load, the same on every PC: asked before our marks stood
  if slot==nil then return events(name,arg) end
  A.heard=A.heard+1
  if not A.started then
   local key=(bare and '*' or '')..name   -- *: without our marks, so X4's own or said before they stood
   A.early,A.first[key]=A.early+1,(A.first[key] or 0)+1
  end
  if slot>0 and slot~=me then
   A.others=A.others+1
   return
  end
  note(arg,slot)
  local q={name=name,arg=arg,slot=slot,page=page,bare=bare,follow=slot>0 and p.coop or nil}
  q.tape=q.follow and {0,name,arg,n=3} or begins(slot) and {name,arg,n=2} or nil
  if left()>0 or waits(name) then   -- in their order: none overtakes one that waits
   A.waited=A.waited+1
   return later(q)
  end
  return hear(events,q)
 end
 local function on_update(updates)
  if A.waiting and A.started then begin_said() end   -- here, where a mod's word counts as this PC's own and is stopped
  hear_waiting()
  A.updating=true
  -- A followed word is muted while the mod hears it. What the mod changes by itself a frame later is this PC's as well: a
  -- second list. Counted here, not stopped: it may be the player's own hotkey.
  local watch=A.follow_tick and (S.tick or 0)-A.follow_tick<=K.LOOSE_STEPS
  local before=watch and gate.ui_replay_mute(-1) or 0
  local ok,why=pcall(updates)
  local calls=watch and gate.ui_replay_mute(0)-before or 0
  A.updating=false
  if calls>0 then
   A.loose=A.loose+1
   if A.loose<=8 then log('MOD_CHANGE_LOOSE tick='..tostring(S.tick)..' behind='..tostring(A.follow_name):sub(1,64)..' calls='..calls) end
  end
  if not ok then error(why,0) end
 end
 -- Before anything else a captured event asks: is it another PC's to say?
 function A.drop(name,screen,control,value)
  if not A.on or S.replaying or type(screen)=='string' and screen:sub(1,5)=='X4LAN' then return false end
  if A.now==OTHER then A.held=A.held+1;return true end
  if A.updating then
   local q,fresh,mine=A.asked[tostring(control)],false,false
   for slot=0,q and 8 or -1 do
    if q[slot] and (S.tick or 0)-q[slot]<=K.ASKED_STEPS then fresh=true;mine=mine or answers(slot) end
   end
   if fresh and not mine then A.late=A.late+1;return true end
  end
  return false
 end
 -- A word this PC lets out now: player 1's own deed? Not the answer to a question that is nobody's. What a frame's script
 -- says by itself is a player's own (a hotkey), as on every PC, but for the clocks the host says for all (A.clock).
 function A.deed(control,value)
  if not A.on or me~=1 then return false end
  if A.now then return A.now==OWN and A.about==me end
  if not A.updating then return true end
  local q=A.asked[tostring(control)]
  if q then return q[me]~=nil and q[0]==nil end
  return value~=nil and type(value)~='number'
 end
 -- A clock that a frame's script makes of a bare number is the same on every PC: the host's is enough.
 function A.clock(value) return A.on and A.updating and me~=host and (value==nil or type(value)=='number') end

 -- ---- the notebook, this PC's side ----
 local function named(key) return type(key)=='string' and #key<=64 and key:match('^%$[%w_]+$')~=nil end
 local function refuse(key,why)
  A.refused=A.refused+1
  if A.refused<=8 then log('MOD_BOOK_REFUSED tick='..tostring(S.tick)..' key='..tostring(key):sub(1,64)..' why='..tostring(why)) end
 end
 -- Which players' notebooks a mod means when it names one: read here first, then here; written here. nil: not a player's.
 local function whose(who)
  local k=S.mod_options.slot_of(who)
  if not k then return nil end
  if A.now then return A.page,A.now==OWN and me or nil,me end
  if k==1 or k==me then return me,k,me end
  return k,nil,k
 end
 local function book_of(slot,key,...)
  local player=slot and p.player_of(slot)
  if player==nil then return nil end
  return stock.get(player,key,...)
 end
 local function look(who,key,...)
  local k,other=whose(who)
  if not k then return stock.get(who,key,...) end
  local v=book_of(k,key,...)
  if v==nil and other and other~=k then
   v=book_of(other,key,...)
   if v~=nil then k=other end
  end
  local at=k..' '..key
  local gen,m=A.gens[at] or 0,v==nil and 0 or listy(v) and #v or content(v)
  A.reads[at]=m and {n=m,gen=gen} or nil
  local b=A.book[at]
  if not b or not m then return v end
  if type(m)=='string' then
   if b.gen==gen and b.seen==m then return nil end   -- read already, it goes at the order's step
   return v
  end
  if m==0 and b.whole~=nil then return b.whole end
  local out={}
  for _,e in ipairs(b.kept or {}) do out[#out+1]=e end
  for i=(b.gen==gen and type(b.seen)=='number' and b.seen or 0)+1,m do out[#out+1]=v[i] end
  if #out==0 then return nil end
  return out
 end
 local function get(who,key,...)
  if not A.on or not named(key) or not here() then return stock.get(who,key,...) end
  local tape=A.tape_in
  if tape and S.mod_options.slot_of(who) then   -- a word of the beginning, or one that follows: what stood there then
   for i=tape.at,tape.n,2 do
    if tape.args[i]==key then tape.at=i+2;return tape.args[i+1] end
   end
   return nil
  end
  local v=look(who,key,...)
  if A.tape and S.mod_options.slot_of(who) then
   local n=A.tape.n
   A.tape[n+1],A.tape[n+2],A.tape.n=key,copy(v),n+2
  end
  return v
 end
 local function set(who,key,value,...)
  if not A.on or not named(key) or not here() or S.mod_options.option(key,value) then return stock.set(who,key,value,...) end
  local k,other,mine=whose(who)
  if not k then return stock.set(who,key,value,...) end   -- a person's or a ship's: as before
  local silent=A.now==OTHER
  if value==nil then   -- "I have read it": the one it has read
   local at=k..' '..key
   if not A.reads[at] and other then k,at=other,other..' '..key end
   local r=A.reads[at]
   if r then
    A.reads[at]=nil
    A.book[at]=r.gen==(A.gens[at] or 0) and r.n~=0 and {seen=r.n,gen=r.gen} or nil
    if not silent and r.n~=0 then
     A.read=A.read+1
     local scope=A.now==OWN and A.about or k>1 and k or 0
     S.mod_options.book(K.READ,p.player_of(k),key,{r.n,r.gen,scope},3)
    end
    return
   end
  end
  if silent then A.held=A.held+1;return end
  local player=p.player_of(mine)
  if player==nil then return refuse(key,'player') end
  A.written=A.written+1
  -- The script that asked may look for it where it wrote its question (a cue without a scope: player 1's notebook).
  local page=A.now==OWN and A.page~=mine and A.page or nil
  S.mod_options.book(K.WRITE,player,key,{value,page},page and 2 or 1)
 end

 -- ---- a list just made (a blacklist, a fight or trade rule) ----
 -- X4 gives its number at once; in a session the Lua holds a stand-in until the create has run on every PC. In a word to
 -- the scripts the stand-in becomes X4's number: they keep it, and it goes into the save.
 function A.made(token,real)
  A.real[token],A.reals[#A.reals+1]=real,token
  if #A.reals>K.MADE_KEPT then A.real[table.remove(A.reals,1)]=nil end
 end
 function A.with_real(v,depth)
  if #A.reals==0 then return v end
  if type(v)=='number' then
   if v>=0x7f000000 and A.real[v] then A.named=A.named+1;return A.real[v] end
   return v
  end
  if type(v)~='table' or (depth or 0)>8 then return v end
  local out={}
  for k,one in pairs(v) do out[k]=A.with_real(one,(depth or 0)+1) end
  return out
 end

 -- ---- a word that follows, and the notebook, at the apply: every PC, the same step ----
 local function run_follow(slot,args,n)
  local name=args[2]
  if not p.coop or type(args[1])~='number' or type(name)~='string' or name:sub(1,5)=='X4LAN' or K.X4S_OWN[name] then return false,'mod_follow' end
  if slot~=me then
   if left()+1<K.LATER_MAX then later{name=name,arg=args[3],slot=slot,page=slot,first=args[1],args=args,n=n}
   else A.unfollowed=A.unfollowed+1 end
  end
  return true,'mod_follow='..name:sub(1,64)
 end
 function A.run(slot,kind,args,tick,n)
  if kind==K.FOLLOW then return run_follow(slot,args,n) end
  local k,key=args[1],args[2]
  if type(k)~='number' or k<1 or k>(p.slots or 1) or k%1~=0 or not named(key) then return false,'mod_book' end
  local who,at=p.player_of(k),k..' '..key
  if who==nil then return false,'mod_book_who' end
  if kind==K.WRITE then
   local value,page=A.with_real(args[3]),args[4]
   stock.set(who,key,value)
   local asker=type(page)=='number' and page~=k and page>=1 and page<=(p.slots or 1) and page%1==0 and p.player_of(page)
   if asker then stock.set(asker,key,value) end
   return true,'mod_wrote='..key
  end
  local g,scope=args[4],args[5]
  n=args[3]
  if type(n)~='number' and type(n)~='string' or type(g)~='number' or type(scope)~='number' then return false,'mod_book' end
  local gen=A.gens[at] or 0
  if g~=gen then return true,'mod_read_before='..key end   -- that list went already
  local v=stock.get(who,key)
  if v==nil then return true,'mod_read_none='..key end
  local list=listy(v)
  if list~=(type(n)=='number') or not list and content(v)~=n then return true,'mod_read_another='..key end   -- a newer value stands there
  if list and #v>n then return true,'mod_read='..key..':'..n..'/'..#v end   -- newer commands stand in it: they go with a later word
  local b=A.book[at]
  local seen,kept,whole=b and b.gen==gen and b.seen or 0,b and b.kept,nil
  if scope==0 or scope==me then   -- this PC's Lua has not got to these yet
   if not list then
    if seen~=n then whole=v;A.kept=A.kept+1 end
   else for i=(type(seen)=='number' and seen or 0)+1,#v do kept=kept or {};kept[#kept+1]=v[i];A.kept=A.kept+1 end end
  end
  A.gens[at]=gen+1
  A.book[at]=(kept or whole~=nil) and {seen=0,gen=gen+1,kept=kept,whole=whole} or nil
  stock.set(who,key,nil)
  return true,'mod_read='..key..':'..n
 end

 -- ---- on, every step, a late guest ----
 -- False: this PC's own hooks do not stand (A.on). Its Lua answers everything then, as without this part; what the other
 -- PCs' orders write and empty is done here all the same, or the notebooks would part.
 -- X4's menu file hands the queue to the addons with two functions of its own globals: ours stand before them. The file's
 -- table is kept from session to session, so the hooks are put in once and pointed at the session that runs.
 function A.arm()
  local place=gate.ui_function_env and type(env.CallEventScripts)=='function' and gate.ui_function_env(env.CallEventScripts)
  local why=not (gate.md_raise_marks and gate.ui_replay_mute) and 'library' or type(place)~='table' and 'place' or nil
  local doors=not why and rawget(place,'X4LAN_ANSWERS')
  if not why and not doors then
   if place.CallEventScripts~=env.CallEventScripts or type(place.CallUpdateScripts)~='function' then why='dispatcher'
   else
    doors={events=place.CallEventScripts,updates=place.CallUpdateScripts}
    place.X4LAN_ANSWERS=doors
    place.CallEventScripts=function(name,arg)
     if doors.on_event then return doors.on_event(doors.events,name,arg) end
     return doors.events(name,arg)
    end
    place.CallUpdateScripts=function()
     if doors.on_update then return doors.on_update(doors.updates) end
     return doors.updates()
    end
   end
  end
  if not why and gate.md_raise_marks(1)~=1 then why='marks' end
  if why then
   if doors then doors.on_event,doors.on_update=nil,nil end
   log('MOD_ANSWERS_OFF why='..why)
   return false
  end
  doors.on_event,doors.on_update=on_event,on_update
  A.events=doors.events
  env.SetNPCBlackboard,env.GetNPCBlackboard=set,get
  A.on=true
  log('MOD_ANSWERS_ON slot='..me..' host='..host..' late_guest='..(p.joins and 1 or 0))
  return true
 end
 -- Before the first step X4 runs a few frames of its own, how many is each PC's own speed, and a script with a word for every
 -- frame (the Mod Support APIs' clock) says that many more. early=: the words until then, by name in this row; heard=: those
 -- since, the same on every PC that was there from the first step.
 local function early(tick)
  local names={}
  for name,n in pairs(A.first) do names[#names+1]=name:gsub('[^%w_%.%*]','_'):sub(1,48)..':'..n end
  table.sort(names)
  log('MOD_WORDS_EARLY tick='..tostring(tick)..' slot='..me..' early='..A.early..' kinds='..#names..' names='..(#names>0 and table.concat(names,',',1,math.min(#names,K.EARLY_NAMES)) or '-'))
  A.first={}
 end
 function A.status()
  return 'heard='..(A.heard-A.early)..' early='..A.early..' answered='..A.mine..' others='..A.others..' held='..A.held..' late='..A.late..' muted='..tostring(A.muted or 0)..
   ' read='..A.read..' written='..A.written..' kept='..A.kept..' named='..A.named..' refused='..A.refused..
   ' began='..A.began_n-A.bare_n..' bare='..A.bare_n..' began_lost='..A.began_lost..' said='..A.said..' waited='..A.waited..' deepest='..A.deepest..' given_up='..A.given_up..
   ' followed='..A.followed..' unfollowed='..A.unfollowed..' loose='..A.loose
 end
 function A.frame(tick)
  if A.on and not A.started then early(tick) end
  A.started=true
  if A.on and tick%K.LOOK_EVERY==0 then log('MOD_ANSWERS_STATE tick='..tick..' slot='..me..' '..A.status()) end
 end
 -- How often each list went: with it a word about an older list is known, on a late guest's PC too. And the numbers of
 -- lists made lately, and the words of the beginning.
 function A.join_state()
  local out={}
  for at,gen in pairs(A.gens) do out[#out+1]=gen..' '..at end
  table.sort(out)
  local made={}
  for i,token in ipairs(A.reals) do made[i]=token..'='..A.real[token] end
  local words={}
  for i,hex in ipairs(A.began) do words[i]=(A.bare[hex] and '*' or '')..hex end
  return 'v4|'..A.begin_ends..'|'..table.concat(out,';')..'|'..table.concat(made,';')..'|'..table.concat(words,',')
 end
 function A.join_restore(text)
  local ends,list,made,began=tostring(text):match('^v4|(%d+)|([^|]*)|([^|]*)|([%x%*,]*)$')
  assert(list,'mod answers join state')
  A.begin_ends=tonumber(ends)
  for token,real in made:gmatch('(%d+)=(%d+)') do A.made(tonumber(token),tonumber(real)) end
  -- Kept here too, for a guest behind this one. What this PC's own Lua has heard at a load of its own is not said again.
  for mark,hex in began:gmatch('(%*?)(%x+)') do
   if keep(hex,mark=='*') then
    A.waiting=A.waiting or {}
    A.waiting[#A.waiting+1]=hex
   end
  end
  for one in list:gmatch('[^;]+') do
   local gen,at=one:match('^(%d+) (%S+ %S+)$')
   A.gens[assert(at,'mod answers join state')]=tonumber(gen)
  end
 end
 return A
end
