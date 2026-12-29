"""The options of ordinary mods in a session: tools/dev/native_gate_mod_options_core.lua with the real UI replay core under
LuaJIT, on two and three PCs of a small game made here (notebooks, a script that reads them, a mod of our own writing that
keeps a saved table, speaks to the scripts at the load and hands its table over). What is asked: every PC's scripts read
the same table at the same step; a change in any player's name is there for all; the first words of a mod are not lost;
a late guest. A synthetic test: X4's own behaviour is proven only by a live run."""
from pathlib import Path
import re
import sys
import unittest
import xml.etree.ElementTree as ET

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT/'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402

CORE = (DEV/'native_gate_mod_options_core.lua').read_text(encoding='utf-8')
REPLAY = (DEV/'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
PROBE = (DEV/'native_gate_probe.lua').read_text(encoding='utf-8')
MD = DEV/'native_gate_mod_options.xml'

# One PC of the game. Scripts' tables are Lua tables here: the notebook door copies, the MD half's Share points at the same
# one. A step: the scripts' words to Lua (raised in the step before) reach the handlers in the UI's phase, then the step's
# events of all slots run, then the scripts.
PC = r'''
  ffi=require('ffi')
  logs={};local_phase=0;outbox={};DUE={};scope=1;posted={};raised={};seen={};notebook={};live=false;bypass=0;refusals=0
  function log(s) logs[#logs+1]=s end
  local function copy(v) if type(v)~='table' then return v end local t={} for k,x in pairs(v) do t[k]=copy(x) end return t end
  function show(v)
    if type(v)~='table' then return tostring(v) end
    local keys={};for k in pairs(v) do keys[#keys+1]=k end
    table.sort(keys,function(a,b) return tostring(a)<tostring(b) end)
    local out={};for _,k in ipairs(keys) do out[#out+1]=tostring(k)..'='..show(v[k]) end
    return '{'..table.concat(out,',')..'}'
  end
  ids={}
  function make_id(d) local u=newproxy(true);ids[u]=d;return u end
  local function slot_of(id)
    local d=ids[id] or tostring(id):gsub('ULL$','')
    return tonumber(d)-1000
  end
  env={
    ConvertIDTo64Bit=function(u) return ids[u] and (ids[u]..'ULL') or error('not an id') end,
    ConvertStringToLuaID=function(d) return make_id(d) end,
    ConvertStringTo64Bit=function(d) return tonumber(d)+0ULL end,
    AddUITriggeredEvent=function(screen,control,value) posted[#posted+1]={scope=scope,screen=screen,control=control,value=value} end,
    SetNPCBlackboard=function(id,key,value)
      if local_phase==1 and bypass==0 then guarded=(guarded or 0)+1;return end   -- the native guard
      notebook[slot_of(id)][key]=copy(value) end,
    GetNPCBlackboard=function(id,key) local b=notebook[slot_of(id)];return b and copy(b[key]) end,
  }
  local player=setmetatable({},{__index=function(_,k) return tostring(1000+k) end})
  gate={
    ui_replay_ref=function(d) return string.format('%016x',tonumber(d))..'aabbccdd' end,
    ui_replay_resolve=function(h) return string.format('%d',tonumber(h:sub(1,16),16)) end,
    ui_replay_push=function(op,hex)
      assert(#hex/2<=160,'an event longer than the queue takes')
      if not live then refusals=refusals+1;return 0 end
      outbox[#outbox+1]=op..':'..hex;return 1 end,
    ui_replay_local=function() return local_phase==1 and bypass==0 and 1 or 0 end,
    ui_replay_lua=function(tick) return DUE[tick] end,
    ui_replay_bypass=function(on) bypass=on end,
    ui_replay_result=function() end,ui_replay_refusals=function() end,ui_replay_fail=function(why) FAILED=why end,
    ui_replay_status=function() return 'x queued='..#outbox..' ' end,ui_replay_frame=function() return 'PUIREP_1:x' end,
    mpp_scope=function(k) scope=k;return 1 end,mpp_unscope=function() scope=1;return 1 end,
  }
  function start(me,slots,host,first,names)
    ME=me
    for k=1,slots do notebook[k]=notebook[k] or {} end
    S=X4LAN_UI_REPLAY_CORE.session{gate=gate,C={},env=env,log=log,mask=256,slot_ships=function() return {} end,own_slot=me,mpp=true,coop=COOP,
      slots=slots,mod_options=names and {saved=names,host=host,first=first,new=NEW,slots=slots,player_of=function(k)
        return notebook[k] and make_id(player[k]) or nil end}}
  end
  -- ---- a mod of ours: a saved table, a first word at the load, the hand-over in its start ----
  function mod_load(saved)
    env.MOD_SAVED=saved
    mod={ready=false}
  end
  handlers={
    First=function() env.AddUITriggeredEvent('ModLoader','First') end,
    Go=function()
      if mod.ready then return end
      mod.ready=true
      env.AddUITriggeredEvent('ModLoader','Ready')
      if next(env.MOD_SAVED)==nil then
        local kept=env.GetNPCBlackboard(tonumber(player[ME])+0ULL,'$MOD_SAVED')
        if kept then env.MOD_SAVED=kept end
      end
      env.SetNPCBlackboard(tonumber(player[ME])+0ULL,'$MOD_SAVED',env.MOD_SAVED)
      env.AddUITriggeredEvent('Options','Ready')
    end,
    Changed=function(who)
      local t=env.GetNPCBlackboard(tonumber(player[ME])+0ULL,'$MOD_SAVED')
      env.MOD_SAVED[who]=t and t[who]
    end}
  function click(name,value) local_phase=1;env.AddUITriggeredEvent('Options',name,value);local_phase=0 end
  -- a menu written in Lua: the player changes the mod's own table, the mod hands it over again and says so
  function menu(change) local_phase=1;change(env.MOD_SAVED)
    env.SetNPCBlackboard(tonumber(player[ME])+0ULL,'$MOD_SAVED',env.MOD_SAVED);env.AddUITriggeredEvent('Options','Ready');local_phase=0 end
  local function script(tick,e)
    if e.screen=='X4LAN_ModOptions' and e.control=='Set' then            -- native_gate_mod_options.xml, by hand
      local book=notebook[slot_of(e.value.from)]
      for _,c in ipairs(e.value.list) do
        if c.whole then book[e.value.key]=c.v
        else
          local at=book[e.value.key]
          for i,name in ipairs(c.p) do
            if i<#c.p then if type(at[name])~='table' then at[name]={} end;at=at[name] else at[name]=c.v end
          end
        end
      end
    elseif e.screen=='X4LAN_ModOptions' then
      notebook[slot_of(e.value.to)][e.value.key]=notebook[slot_of(e.value.from)][e.value.key]
    elseif e.screen=='Long' then seen[#seen+1]=tick..'/'..e.scope..' long='..show(e.value)
    elseif e.screen=='ModLoader' and e.control=='First' then raised[#raised+1]={'Go'}
    elseif e.screen=='Options' and e.control=='Ready' then seen[#seen+1]=tick..'/'..e.scope..':'..show(notebook[e.scope]['$MOD_SAVED'])
    elseif e.screen=='Options' then
      local t=notebook[e.scope]['$MOD_SAVED']
      t.mod=t.mod or {}
      t.mod[e.control]=e.value;raised[#raised+1]={'Changed','mod'}
      seen[#seen+1]=tick..'/'..e.scope..'='..show(t)
    else seen[#seen+1]=tick..'/'..e.scope..' '..e.screen..'/'..e.control end
  end
  function ui() local list=raised;raised={};local_phase=1;for _,r in ipairs(list) do handlers[r[1]](r[2]) end;local_phase=0 end
  function step(tick)
    S.tick=tick
    S.replaying=true;gate.ui_replay_bypass(1);gate.ui_replay_bypass(0);S.replaying=false
    apply(tick)
    if S.mod_options then S.mod_options.frame(tick) end
    local list=posted;posted={}
    for _,e in ipairs(list) do script(tick,e) end
  end
  function apply(tick)
    S.player_groups=function() end;S.slot_offers=function() end;S.slot_avatars=function() end
    S.apply(tick)
  end
  -- X4 before the session's first step: the scripts and the Lua they wake take turns, and no call counts as a player's yet
  function boot()
    for _=1,4 do
      local list=raised;raised={}
      for _,r in ipairs(list) do handlers[r[1]](r[2]) end
      local said=posted;posted={}
      for _,e in ipairs(said) do script(0,e) end
    end
  end
  function take() local e=table.remove(outbox,1);return e end
'''


class Game:
    """PCs in one session: an event a PC sends runs on all of them DELAY steps later, one a slot and step."""
    DELAY = 6

    def __init__(self, saved, names="{'MOD_SAVED'}", host=1, first=40, notebooks=None, new=False):
        self.pcs, self.first, self.names, self.host, self.tick, self.log, self.new = {}, first, names, host, 0, {}, new
        for k, text in enumerate(saved, 1):
            self.pcs[k] = self.pc(k, len(saved), text, notebooks)
            self.pcs[k].execute("raised={{'First'}}")

    def pc(self, me, slots, saved, notebooks=None):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(CORE)
        lua.execute(REPLAY)
        lua.execute(PC)
        if notebooks:
            lua.execute(f'for k,b in pairs({notebooks}) do notebook[k]=b end')
        lua.execute(f'mod_load({saved})')
        lua.execute('NEW=true' if self.new else 'NEW=nil')
        lua.execute(f'start({me},{slots},{self.host},{self.first},{self.names})')
        return lua

    def run(self, steps):
        for _ in range(steps):
            self.tick += 1
            for lua in self.pcs.values():
                lua.globals().ui()
            for lua in self.pcs.values():
                lua.globals().live = self.tick >= self.first
                lua.globals().step(self.tick)
            due = [f'{k}:{event}' for k, lua in sorted(self.pcs.items()) for event in [lua.globals().take()] if event]
            if due:
                self.log[self.tick + self.DELAY] = ';'.join(due)
                for lua in self.pcs.values():
                    lua.globals().DUE[self.tick + self.DELAY] = ';'.join(due)

    def seen(self, k):
        return list(self.pcs[k].globals().seen.values())

    def saved(self, k):
        return self.pcs[k].eval('show(env.MOD_SAVED)')

    def rows(self, k, name):
        return [row for row in self.pcs[k].globals().logs.values() if row.startswith(name + ' ')]


A = "{mod={speed=3,name='host',list={1,2,3},deep={on=true}},other={x=1}}"
B = "{mod={speed=9,name='guest',list={7},deep={on=false,mine=4}},menu={y=2}}"


class Options(unittest.TestCase):
    def test_without_the_part_the_first_word_is_lost(self):
        # The game as it was: the first word at step 1 is refused (no window yet), so the mod never starts.
        game = Game([A, B], names='nil')
        game.run(200)
        self.assertEqual(game.seen(1), [])
        self.assertEqual(game.pcs[1].globals().refusals, 1)

    def test_what_is_said_before_the_first_step_waits(self):
        # Measured in X4 (a new session's load): the mods' first words come before step 1, when gate.ui_replay_local says 0.
        # They went to each PC's scripts at once, with that PC's own options: other worlds from the first step on.
        game = Game([A, B])
        for lua in game.pcs.values():
            lua.globals().boot()
            self.assertEqual(list(lua.globals().seen.values()), [])
        game.run(300)
        self.assertEqual(game.seen(1), game.seen(2))
        host = game.pcs[1].eval(f'show({A})')
        reads = [s.split(':', 1) for s in game.seen(1) if ':' in s]
        self.assertEqual(sorted(r[0].split('/')[1] for r in reads), ['1', '2'])
        self.assertEqual({r[1] for r in reads}, {host})
        self.assertEqual(game.rows(1, 'MOD_OPTIONS_EARLY'), ['MOD_OPTIONS_EARLY tick=1 words=1 tables=0 refused=0 line=1'])
        self.assertEqual(game.rows(1, 'MOD_OPTIONS'), game.rows(2, 'MOD_OPTIONS'))

    def test_a_hand_over_before_the_first_step(self):
        # A mod that hands its options over in its very first word (no answer of the scripts awaited).
        game = Game([A, B])
        for lua in game.pcs.values():
            lua.execute("raised={{'Go'}}")
            lua.globals().boot()
            self.assertEqual(lua.eval('show(notebook)'), '{1={},2={}}')
        game.run(300)
        self.assertEqual(game.seen(1), game.seen(2))
        host = game.pcs[1].eval(f'show({A})')
        self.assertEqual({s.split(':', 1)[1] for s in game.seen(1) if ':' in s}, {host})
        self.assertIn(' words=3 tables=1 ', game.rows(2, 'MOD_OPTIONS_EARLY')[0])
        self.assertEqual(game.saved(1), host)

    def test_what_is_no_option_is_missing_on_all_alike(self):
        # A plain value, or a table X4 does not save, written before the first step: every PC would have its own. In play the
        # native guard refuses such a call; here it waits and is refused too, never written on one PC alone.
        game = Game([A, B])
        for k, lua in game.pcs.items():
            lua.execute(f'''raised={{}};local id={1000 + k}ULL
              env.SetNPCBlackboard(id,'$plain',{k});env.SetNPCBlackboard(id,'$other',{{{k}}});env.SetNPCBlackboard(id,'$gone',nil)''')
        game.run(100)
        for k, lua in game.pcs.items():
            self.assertEqual(lua.eval('show(notebook)'), '{1={},2={}}')
            self.assertEqual(game.rows(k, 'MOD_OPTIONS_EARLY'), ['MOD_OPTIONS_EARLY tick=1 words=3 tables=0 refused=3 line=0'])
            self.assertEqual([r.split(' ')[2:4] for r in game.rows(k, 'MOD_OPTIONS_NOT_SHARED')],
                             [['key=$plain', 'type=number'], ['key=$other', 'type=table'], ['key=$gone', 'type=nil']])

    def test_before_the_first_step_x4s_and_our_own_words_go_through(self):
        game = Game([A, B])
        lua = game.pcs[2]
        lua.execute('''raised={}
          env.AddUITriggeredEvent('TopLevelMenu','');env.AddUITriggeredEvent('X4LAN_NativeGate','Engage')''')
        self.assertEqual(lua.eval('#posted'), 2)
        # without a mod's saved table nothing waits
        plain = Game([A, B], names='nil').pcs[1]
        plain.globals().boot()
        self.assertEqual(plain.eval('seen[1]'), '0/1 ModLoader/Ready')

    LONG = "{title=string.rep('a long word ',15),rows={},deep={a={b={c={d={e=1}}}}}}"

    def test_a_long_event_travels_in_pieces(self):
        # The right-click menu of a mods' library says what was clicked in a table over the 200 bytes of one event.
        game = Game([A, B])
        game.run(300)
        for lua in game.pcs.values():
            lua.execute('seen={}')
        lua = game.pcs[2]
        lua.execute(f'''long={self.LONG};for i=1,60 do long.rows[i]='row '..i end
          local_phase=1;env.AddUITriggeredEvent('Long','Menu',long);env.AddUITriggeredEvent('Other','After');local_phase=0''')
        game.run(60)
        want = lua.eval('show(long)')
        self.assertGreater(len(want), 700)
        for k in (1, 2):
            self.assertIsNone(game.pcs[k].globals().FAILED)
            self.assertEqual([s.split('/', 1)[1] for s in game.seen(k)], ['2 long=' + want, '2 Other/After'])   # once, in its order
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertEqual(len(game.rows(2, 'MOD_LONG')), 1)
        self.assertEqual(lua.globals().refusals, 0)

    def test_a_late_guest_while_a_long_event_is_on_its_way(self):
        game = Game([A, B])
        game.run(300)
        lua = game.pcs[2]
        lua.execute(f'''long={self.LONG};for i=1,60 do long.rows[i]='row '..i end
          local_phase=1;env.AddUITriggeredEvent('Long','Menu',long);local_phase=0''')
        game.run(10)                                                     # some pieces are there, not all
        state = game.pcs[1].eval('S.mod_options.join_state()')
        guest = game.pc(3, 3, A)
        guest.globals().state = state
        guest.execute("S.mod_options.join_restore(state)")
        self.assertEqual(guest.eval("S.mod_options.join_state()"), state)

    def test_a_table_that_never_fits_is_refused(self):
        game = Game([A, B])
        game.run(300)
        game.pcs[1].execute("local_phase=1;env.AddUITriggeredEvent('Long','Menu',{string.rep('x',300)});local_phase=0")
        game.run(20)
        self.assertTrue(any('UI_REPLAY_REFUSED what=AddUITriggeredEvent why=string' in r for r in game.pcs[1].globals().logs.values()))
        self.assertIsNone(game.pcs[1].globals().FAILED)

    def test_a_clock_of_a_mod_goes_out_once_a_step(self):
        game = Game([A, B])
        game.run(300)
        for lua in game.pcs.values():
            lua.execute('seen={}')
        lua = game.pcs[2]
        for step in range(200):
            lua.execute("local_phase=1;for i=1,3 do env.AddUITriggeredEvent('Time','Frame',i) end;local_phase=0")
            if step == 150:
                lua.execute("click('Lamp',5)")
            game.run(1)
        game.run(10)
        frames = sum('Time/Frame' in s for s in game.seen(1))
        self.assertLess(frames, 3 * 10 + 200)                            # 600 were said
        self.assertGreater(frames, 100)
        self.assertLess(lua.eval('#outbox'), 3)                          # nothing piles up in front of the player's clicks
        self.assertEqual(sum('mod=' in s and 'Lamp=5' in s for s in game.seen(1)), 1)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertGreater(lua.eval('S.mod_options.steadies'), 100)
        # a slider: the last word is never the one that is let go
        lua.execute("for i=1,40 do S.tick=S.tick+1;last=i;S.mod_options.steady('AddUITriggeredEvent','Volume/Slide','Volume','Slide',i) end")
        game.run(10)
        self.assertTrue(game.seen(1)[-1].endswith('Volume/Slide'))
        # a menu that sends everything under one name: its button is no newer word of its slider, and comes behind the value
        for lua in game.pcs.values():
            lua.execute('seen={}')
        for step in range(12):
            lua.execute(f"local_phase=1;env.AddUITriggeredEvent('Long','Event',{{type='slider',value={step}}});local_phase=0")
            game.run(1)
        lua.execute('''local_phase=1;env.AddUITriggeredEvent('Long','Event',{type='slider',value=77})
          env.AddUITriggeredEvent('Long','Event',{type='confirm',value=77});local_phase=0''')
        game.run(12)
        self.assertEqual([s.split('=', 1)[1] for s in game.seen(1)][-2:],
                         [lua.eval("show({type='slider',value=77})"), lua.eval("show({type='confirm',value=77})")])
        self.assertEqual(game.seen(1), game.seen(2))
        lua.execute("for i=1,500 do S.mod_options.steady('AddUITriggeredEvent','Row/'..i,'Row',tostring(i)) end")   # a number in a name
        # a few words of one kind in one step are no clock
        self.assertEqual(lua.eval("S.mod_options.steady('AddUITriggeredEvent','Map/Select')"), False)

    def test_mods_without_a_saved_table(self):
        game = Game(['{}', '{}'], names='{}')
        for k, lua in game.pcs.items():
            lua.execute(f"raised={{}};env.AddUITriggeredEvent('Loaded','Now');env.SetNPCBlackboard({1000 + k}ULL,'$mine',{k})")
        game.run(100)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertEqual(sorted(s.split('/', 1)[1] for s in game.seen(1)), ['1 Loaded/Now', '2 Loaded/Now'])
        self.assertEqual(game.pcs[1].eval('show(notebook)'), '{1={},2={}}')

    def test_one_table_for_all_the_hosts(self):
        game = Game([A, B])
        game.run(300)
        one, two = game.seen(1), game.seen(2)
        self.assertEqual(one, two)                                       # the same words at the same steps
        reads = [s.split(':', 1) for s in one if ':' in s]
        self.assertEqual(sorted(r[0].split('/')[1] for r in reads), ['1', '2'])      # each player's own scripts read once
        host = game.pcs[1].eval(f'show({A})')
        self.assertEqual({r[1] for r in reads}, {host})
        # both PCs' own tables: the game's values, and a name of the guest's own that the game does not have
        self.assertEqual(game.saved(1), host)
        self.assertEqual(game.saved(2), game.pcs[1].eval("show({mod={speed=3,name='host',list={1,2,3},deep={on=true,mine=4}},menu={y=2},other={x=1}})"))
        for k in (1, 2):
            self.assertIsNone(game.pcs[k].globals().FAILED)
        self.assertEqual(game.rows(1, 'MOD_OPTIONS'), game.rows(2, 'MOD_OPTIONS'))
        self.assertEqual(len(game.rows(1, 'MOD_OPTIONS')), 2)
        self.assertIn('from=host:1', game.rows(1, 'MOD_OPTIONS')[0])
        self.assertIn('from=game:1', game.rows(1, 'MOD_OPTIONS')[1])

    def test_a_change_by_any_player_is_there_for_all(self):
        game = Game([A, B, B])
        game.run(300)
        game.pcs[2].execute("click('speed',55)")
        game.run(30)
        game.pcs[1].execute("click('name','both')")
        game.run(30)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertEqual(game.seen(1), game.seen(3))
        for k in (1, 2, 3):
            self.assertIn('speed=55', game.saved(k))
            self.assertIn('name=both', game.saved(k))
            for book in (1, 2, 3):
                self.assertIn('speed=55', game.pcs[k].eval(f"show(notebook[{book}]['$MOD_SAVED'])"))
        game.run(600)
        look = game.rows(3, 'MOD_OPTIONS_LOOK')
        self.assertEqual(look, game.rows(1, 'MOD_OPTIONS_LOOK'))
        self.assertTrue(look and look[-1].endswith('notebooks=2/2'), look)

    def test_the_set_in_the_save_counts(self):
        kept = "{[1]={['$MOD_SAVED']={mod={speed=77}}}}"
        game = Game([A, B], notebooks=kept)
        game.run(200)
        reads = [s for s in game.seen(2) if ':' in s]
        self.assertEqual(len(reads), 2)
        self.assertTrue(all(s.endswith(':{mod={speed=77}}') for s in reads), reads)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertIn('speed=77', game.saved(1))
        self.assertFalse(any(' op=71 ' in row and 'mod_piece' in row for row in game.rows(1, 'UI_REPLAY_APPLIED')))   # nothing sent

    def test_a_new_game_takes_the_hosts_and_not_its_start_saves(self):
        # mo-0296m19-late and -m20-late, 28 Dec: the start save was made by an X4 without the host's options, the mod had written its
        # defaults into the notebook there, and they counted as the game's own: the host's 11 were 0 from the first step.
        kept = "{[1]={['$MOD_SAVED']={mod={speed=0,old=1}}}}"
        for host, speed in ((1, 'speed=3'), (2, 'speed=9')):
            with self.subTest(host=host):
                game = Game([A, B, B], notebooks=kept, host=host, new=True)
                game.run(200)
                reads = [s for s in game.seen(3) if ':' in s]
                self.assertEqual(len(reads), 3)
                self.assertTrue(all(speed in s and 'old=1' not in s for s in reads), reads)
                self.alike(game, speed)
                self.assertFalse([row for k in game.pcs for row in game.rows(k, 'ERROR')])
        game = Game(['{}', B], notebooks=kept, new=True)                  # a host without options of its own: what the save has
        game.run(200)
        self.alike(game, 'speed=0', 'old=1')

    def test_a_new_game_whose_host_says_nothing(self):
        game = Game([A, B], notebooks="{[1]={['$MOD_SAVED']={mod={speed=77}}}}", new=True)
        game.pcs[1].execute('mod.ready=true')                            # its mod hands the table over from a menu only
        game.run(330)
        self.assertFalse([s for s in game.seen(1) if ':' in s])
        game.run(60)                                                     # the guest has asked once more
        reads = [s for s in game.seen(1) if ':' in s]
        self.assertTrue(reads and all('speed=77' in s for s in reads), reads)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertIn('speed=77', game.saved(2))
        self.assertFalse([row for k in game.pcs for row in game.rows(k, 'ERROR')])

    def test_an_empty_set_in_the_save_gives_way(self):
        game = Game([A, B], notebooks="{[1]={['$MOD_SAVED']={}}}")
        game.run(200)
        self.assertTrue(all('speed=3' in s for s in game.seen(2) if ':' in s))
        self.assertEqual(game.seen(1), game.seen(2))

    def test_nobody_has_options(self):
        game = Game(['{}', '{}'])
        game.run(200)
        self.assertEqual([s.split(':', 1)[1] for s in game.seen(1) if ':' in s], ['{}', '{}'])
        self.assertEqual(game.seen(1), game.seen(2))
        game.pcs[2].execute("click('speed',5)")
        game.run(20)
        self.assertEqual(game.saved(1), '{mod={speed=5}}')
        self.assertEqual(game.saved(2), '{mod={speed=5}}')
        self.assertEqual(game.seen(1), game.seen(2))

    def test_host_in_another_slot(self):
        game = Game([A, B], host=2)
        game.run(300)
        self.assertTrue(all('speed=9' in s for s in game.seen(1) if ':' in s))
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertIn('speed=9', game.saved(1))

    def test_a_large_table_in_pieces(self):
        big = "(function() local t={} for i=1,300 do t['entry_'..i]={v=i*1.25,s='text '..i} end return {mod=t} end)()"
        game = Game([big, '{}'])
        game.run(500)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertEqual(game.saved(2), game.pcs[1].eval(f'show({big})'))
        for k in (1, 2):
            self.assertTrue(any('mod_table=1' in row for row in game.rows(k, 'UI_REPLAY_APPLIED')))

    def test_a_table_too_large_is_said_and_starts_empty(self):
        big = "(function() local t={} for i=1,3000 do t['entry_'..i]={v=i*1.25,s='text '..i} end return {mod=t} end)()"
        game = Game([big, B])
        game.run(300)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertTrue(game.rows(1, 'ERROR MOD_OPTIONS_TOO_LARGE'))
        self.assertTrue(all(s.endswith(':{}') for s in game.seen(2) if ':' in s))

    def test_the_line_keeps_its_order(self):
        game = Game([A, B])
        game.pcs[1].execute("local_phase=1;env.AddUITriggeredEvent('Early','One');env.AddUITriggeredEvent('Early','Two');local_phase=0")
        game.run(200)
        words = [s.split(' ', 1)[1] for s in game.seen(2) if ' ' in s and not s.startswith('x') and '/1 ' in s]
        self.assertEqual(words, ['Early/One', 'Early/Two', 'ModLoader/Ready'])
        self.assertIn('open=1 line=0', game.pcs[1].eval('S.mod_options.status()'))

    def test_a_guest_without_an_answer_goes_on(self):
        # the host's mod never hands its table over (its start failed): the guest's line stands K.WAIT steps, no longer
        game = Game([A, B])
        game.pcs[1].execute("handlers.Go=function() end")
        game.run(900)
        self.assertTrue(game.rows(2, 'ERROR MOD_OPTIONS_LATE'))
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertTrue(any(s.split('/', 1)[1] == '2:nil' for s in game.seen(1)), game.seen(1))

    def test_a_late_guest(self):
        game = Game([A, B, '{}'])
        third = game.pcs.pop(3)
        del third
        game.run(300)
        # player 3 comes: player 1's notebook is in the save, the others' are not; the join state says who shares it
        state = game.pcs[1].eval('S.mod_options.join_state()')
        self.assertEqual(state, 'v4|0|$MOD_SAVED=1.2:1|')
        self.assertEqual(state, game.pcs[2].eval('S.mod_options.join_state()'))
        kept = game.pcs[1].eval("show(notebook[1]['$MOD_SAVED'])")
        new = game.pc(3, 3, '{mod={speed=1}}', "{[1]={['$MOD_SAVED']=" + A + "}}")
        for due, text in game.log.items():
            new.globals().DUE[due] = text
        new.execute(f"S.tick={game.tick};S.mod_options.join_restore('{state}')")
        self.assertEqual(new.eval("show(notebook[2]['$MOD_SAVED'])"), kept)
        new.execute("raised={{'First'}}")
        game.pcs[3] = new
        before = len(game.seen(1))
        game.run(60)
        self.assertEqual(game.seen(1)[before:], game.seen(3))
        self.assertTrue(any(s.split('/')[1].startswith('3:') and 'speed=3' in s for s in game.seen(3) if ':' in s), game.seen(3))
        self.assertIn('speed=3', game.saved(3))
        for k, name in ((3, 'late'), (2, 'mine')):
            game.pcs[k].execute(f"click('{name}',{k})")
            game.run(20)
        for k in (1, 2, 3):
            for book in (1, 2, 3):
                text = game.pcs[k].eval(f"show(notebook[{book}]['$MOD_SAVED'])")
                self.assertIn('late=3', text)
                self.assertIn('mine=2', text)
            self.assertIsNone(game.pcs[k].globals().FAILED)

    def test_a_late_guest_of_a_new_game_before_the_mod_spoke(self):
        # share-audit, 28 Dec: whether the game is a new one stands in each PC's own config, and a late guest's is another one.
        # He takes the game's word and its step: the host's table counts on every PC, or the start save's on every PC.
        kept = "{[1]={['$MOD_SAVED']={mod={speed=77}}}}"
        for his, host_speaks in ((True, True), (False, True), (True, False), (False, False)):
            with self.subTest(his=his, host_speaks=host_speaks):
                game = Game([A, B, '{}'], notebooks=kept, new=True)
                del game.pcs[3]
                game.pcs[1].execute('mod.ready=true')                    # its mod hands the table over from a menu only
                game.run(200)
                state = game.pcs[1].eval('S.mod_options.join_state()')
                self.assertTrue(state.startswith('v4|340||'), state)
                self.assertEqual(state, game.pcs[2].eval('S.mod_options.join_state()'))
                game.new, game.first = his, 200                          # his window opens later, too
                new = game.pc(3, 3, '{mod={speed=1}}', kept)
                for due, text in game.log.items():
                    new.globals().DUE[due] = text
                new.globals().state = state
                new.execute(f"S.tick={game.tick};S.mod_options.join_restore(state);raised={{{{'First'}}}}")
                game.pcs[3] = new
                before = len(game.seen(1))
                game.run(60)
                self.assertFalse([s for s in game.seen(3) if ':' in s])  # he waits as the other guest does
                if host_speaks:
                    game.pcs[1].execute('menu(function(t) t.mod.speed=5 end)')
                game.run(200)
                self.assertEqual(game.seen(1)[before:], game.seen(3))
                self.assertEqual(game.seen(1), game.seen(2))
                for k in game.pcs:
                    texts = [game.pcs[k].eval(f"show(notebook[{book}]['$MOD_SAVED'])") for book in (1, 2, 3)]
                    texts += [game.saved(k)] if k > 1 or host_speaks else []   # a host's mod that never spoke took nothing
                    self.assertTrue(all(('speed=5' if host_speaks else 'speed=77') in text for text in texts), (k, texts))
                self.assertFalse([row for k in game.pcs for row in game.rows(k, 'ERROR')])

    def test_a_late_guest_whose_mods_hear_no_load(self):
        """X4 loads on the guest's PC alone, so its scripts must not hear a load and its mods say nothing (mo-0294mo-late)."""
        game = Game([A, B, '{}'])
        del game.pcs[3]
        game.run(300)
        state = game.pcs[1].eval('S.mod_options.join_state()')
        new = game.pc(3, 3, '{mod={speed=9},own={z=1}}', "{[1]={['$MOD_SAVED']=" + A + "}}")
        for due, text in game.log.items():
            new.globals().DUE[due] = text
        new.execute(f"S.tick={game.tick};S.mod_options.join_restore('{state}')")
        game.pcs[3] = new
        game.run(30)
        wanted = game.pcs[1].eval("show(notebook[1]['$MOD_SAVED'])")
        for k in (1, 2, 3):
            self.assertEqual(game.pcs[k].eval("show(notebook[3]['$MOD_SAVED'])"), wanted)    # for the scripts, on every PC
            self.assertTrue(game.pcs[k].eval("rawequal(notebook[3]['$MOD_SAVED'],notebook[1]['$MOD_SAVED'])"))
        self.assertIn('speed=3', game.saved(3))                                              # and for the guest's own menus
        self.assertEqual(new.eval('show(env.X4LAN_MOD_SHARED)'), '{MOD_SAVED=true}')         # the launcher gives its own back
        # its first change in a menu written in Lua is a change, not a question that throws it away
        new.execute('menu(function(t) t.mod.speed=8 end)')
        game.run(30)
        for k in (1, 2, 3):
            self.assertIn('speed=8', game.pcs[k].eval("show(notebook[1]['$MOD_SAVED'])"))
            self.assertIn('speed=8', game.saved(k))
            self.assertIsNone(game.pcs[k].globals().FAILED)

    def alike(self, game, *texts):
        """Every PC's scripts and every PC's own table have what the texts say, and the scripts read the same all along."""
        first = min(game.pcs)
        for k, pc in game.pcs.items():
            self.assertEqual(game.seen(k), game.seen(first))
            self.assertIsNone(pc.globals().FAILED)
            for book in game.pcs:
                self.assertEqual(pc.eval(f"show(notebook[{book}]['$MOD_SAVED'])"), game.pcs[first].eval("show(notebook[1]['$MOD_SAVED'])"))
            for text in texts:
                self.assertIn(text, game.saved(k))
                self.assertIn(text, pc.eval("show(notebook[1]['$MOD_SAVED'])"))

    def test_a_table_handed_over_again_is_a_change(self):
        # searches' reading, 26 Dec: the second hand-over got the old values back, so no option of a Lua menu could be changed
        for who in (1, 2, 3):
            with self.subTest(who=who):
                game = Game([A, B, B])
                game.run(300)
                game.pcs[who].execute("menu(function(t) t.mod.speed=61;t.mod.list={9,8};t.mod.fresh={a={b=1}} end)")
                game.run(40)
                self.alike(game, 'speed=61', 'list={1=9,2=8}', 'fresh={a={b=1}}', "name=host")
                self.assertIn('speed=61', game.seen(1)[-1])                  # the word behind the hand-over reads the new value
                self.assertEqual(game.rows(1, 'MOD_OPTIONS')[-1], game.rows(3, 'MOD_OPTIONS')[-1])
                self.assertIn('from=change:3 ', game.rows(2, 'MOD_OPTIONS')[-1])
                game.pcs[who].execute("menu(function(t) t.mod.fresh=nil end)")
                game.run(40)
                self.alike(game, 'speed=61')
                for k in (1, 2, 3):
                    self.assertNotIn('fresh', game.saved(k))
                game.pcs[who].execute("menu(function(t) end)")               # nothing changed: nothing sent
                game.run(20)
                self.assertIn('changes=0 sends=0', game.rows(who, 'MOD_OPTIONS_AGAIN')[-1])
                self.assertIn(' changes=2 refused=0', game.pcs[1].eval('S.mod_options.status()'))

    def test_a_script_s_change_in_another_player_s_name_reaches_every_own_table(self):
        # mo-0296m16-late, 28 Dec: the guest's click let a script set an option; the word to the Lua went to his PC alone (a word about
        # player 2 is player 2's), and the host's own table held the old value until the next load.
        game = Game([A, B])
        game.run(300)
        own = game.saved(2)
        self.assertIn('y=2', own)
        for lua in game.pcs.values():
            lua.execute("notebook[1]['$MOD_SAVED'].mod.speed=66")
        game.run(200)
        self.assertNotIn('speed=66', game.saved(2))
        game.run(110)                                                    # behind the look at 600
        for k in (1, 2):
            self.assertIn('speed=66', game.saved(k))
        self.assertIn('y=2', game.saved(2))                              # what is his alone stays his
        self.assertTrue(game.pcs[2].eval('S.mod_options.status()').endswith(' follows=1'))
        # the player is in the middle of a menu: what is not handed over yet is not taken from him, the rest follows
        game.pcs[2].execute("env.MOD_SAVED.mod.name='his'")
        for lua in game.pcs.values():
            lua.execute("notebook[1]['$MOD_SAVED'].mod.speed=67")
        game.run(600)
        self.assertIn('speed=67', game.saved(1))
        self.assertIn('name=his', game.saved(2))
        self.assertIn('speed=67', game.saved(2))
        self.assertIn('name=host', game.saved(1))                        # nobody else has it before he hands it over
        game.pcs[2].execute('menu(function(t) end)')                     # now he hands it over
        self.assertIn(' changes=1 ', game.rows(2, 'MOD_OPTIONS_AGAIN')[-1])
        game.run(40)
        self.alike(game, 'speed=67', 'name=his')
        game.run(600)
        self.assertTrue(game.pcs[2].eval('S.mod_options.status()').endswith(' follows=2'))   # nothing new: nothing taken again

    def test_a_script_s_change_follows_also_where_the_player_had_one_of_his_own(self):
        # mo-0296m20-opt, 28 Dec: player 2's click let a script set 77, which his PC heard and wrote into his own table; then a click of
        # player 1 made it 78. His table was no longer the one it had been given, so it followed nothing until the next load.
        game = Game([A, B])
        game.run(300)
        for lua in game.pcs.values():
            lua.execute("notebook[1]['$MOD_SAVED'].mod.speed=77")
        game.pcs[2].execute('env.MOD_SAVED.mod.speed=77')
        game.run(100)
        for lua in game.pcs.values():
            lua.execute("notebook[1]['$MOD_SAVED'].mod.speed=78")
        game.pcs[1].execute('env.MOD_SAVED.mod.speed=78')
        game.run(250)                                                    # behind the look at 600
        self.alike(game, 'speed=78')
        self.assertIn('speed=78', game.saved(2))
        self.assertTrue(game.pcs[1].eval('S.mod_options.status()').endswith(' follows=0'))   # his own PC had it already
        self.assertTrue(game.pcs[2].eval('S.mod_options.status()').endswith(' follows=1'))
        game.pcs[2].execute('menu(function(t) end)')                     # and nothing old of his goes out with his next word
        self.assertIn(' changes=0 ', game.rows(2, 'MOD_OPTIONS_AGAIN')[-1])

    def test_a_refused_change_snaps_back(self):
        # searches' reading of f35f830156: after one refused change this player's own table was never filled again
        game = Game([A, B])
        game.run(300)
        big = "for i=1,14 do t.mod['part'..i]=string.rep('y',1000) end"
        game.pcs[1].execute(f"menu(function(t) {big} end)")
        game.pcs[2].execute(f"menu(function(t) {big.replace('part', 'more')};t.mod.speed=8 end)")
        game.run(300)
        for k in (1, 2):
            self.assertTrue(any(' why=mod_too_large' in row for row in game.rows(k, 'MOD_OPTIONS_REFUSED')), k)
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertIn('speed=3', game.saved(2))                          # back to the game's
        self.assertIn('part14', game.saved(2))
        game.pcs[1].execute("menu(function(t) t.mod.speed=12 end)")
        game.run(60)
        self.alike(game, 'speed=12')

    def test_what_lua_cannot_carry_stays_in_the_game(self):
        for k in (1, 2):
            with self.subTest(who=k):
                game = Game([A, B])
                game.run(300)
                for pc in game.pcs.values():                             # a script keeps a ship and a long text in the same table
                    pc.execute("ship=ship or newproxy(true);local t=notebook[1]['$MOD_SAVED'];t.ship=ship;t.mod.text=string.rep('z',3000);t.fleet={a=1,ship=ship}")
                game.pcs[k].execute("menu(function(t) t.mod.speed=21 end)")
                game.run(40)
                for pc in game.pcs.values():
                    self.assertTrue(pc.eval("notebook[2]['$MOD_SAVED'].ship==ship and #notebook[2]['$MOD_SAVED'].mod.text==3000 and notebook[1]['$MOD_SAVED'].mod.speed==21"))
                # a whole branch that holds such a thing is not put in its place
                game.pcs[k].execute("menu(function(t) t.fleet=5;t.mod.speed=22 end)")
                game.run(40)
                for pc in game.pcs.values():
                    self.assertTrue(pc.eval("notebook[1]['$MOD_SAVED'].fleet.ship==ship and notebook[1]['$MOD_SAVED'].mod.speed==22"))
                self.assertIn('from=change:1+refused:1 ', game.rows(1, 'MOD_OPTIONS')[-1])
                self.assertEqual(game.rows(1, 'MOD_OPTIONS')[-1], game.rows(2, 'MOD_OPTIONS')[-1])

    def test_many_names_at_once(self):
        # searches' reading of 780a83899f: the list of changes was copied within the limits of a table and ended the step
        for change, text, changes in (("for i=1,530 do t['a'..i]=true end", 'a530=true', 530),
                                      ("for i=1,900 do t.mod['n'..i]=i end", 'n900=900', 1)):       # shorter as the whole table
            with self.subTest(text=text):
                game = Game([A, B])
                game.run(300)
                game.pcs[2].execute(f'menu(function(t) {change} end)')
                game.run(200)
                self.alike(game, text, 'speed=3')
                self.assertIn(f'from=change:{changes} ', game.rows(1, 'MOD_OPTIONS')[-1])

    def test_a_table_that_is_a_list(self):
        game = Game(["{'a','b'}", "{'c'}"])
        game.run(300)
        game.pcs[2].execute("menu(function(t) t[3]='d';t[1]='e' end)")
        game.run(40)
        self.alike(game, '{1=e,2=b,3=d}')

    def test_two_in_one_step(self):
        game = Game([A, B, B])
        game.run(300)
        for k, name in ((1, 'one'), (2, 'two'), (3, 'three')):
            game.pcs[k].execute(f"menu(function(t) t.mod.{name}={k} end)")
        game.run(40)
        self.alike(game, 'one=1', 'two=2', 'three=3')
        rows = [row for row in game.rows(2, 'MOD_OPTIONS') if ' from=change:' in row]
        self.assertEqual(len(rows), 3)
        self.assertEqual({row.split(' tick=')[1].split()[0] for row in rows}.__len__(), 1)      # one step
        found = re.search(r' digest=(\w+) expected=(\w+) ', rows[-1])
        self.assertEqual(found[1], found[2])                             # the scripts' half did what this half meant

    def test_two_change_different_things_at_once(self):
        game = Game([A, B])
        game.run(300)
        game.pcs[1].execute("menu(function(t) t.mod.speed=1 end)")
        game.pcs[2].execute("menu(function(t) t.mod.name='two';t.other.x=2 end)")
        game.run(40)
        self.alike(game, 'speed=1', 'name=two', 'other={x=2}')
        game.pcs[1].execute("menu(function(t) t.mod.speed=11 end)")          # the same thing: the later one counts, for all
        game.pcs[2].execute("menu(function(t) t.mod.speed=22 end)")
        game.run(1)
        game.pcs[2].execute("menu(function(t) t.mod.speed=23 end)")
        game.run(60)
        self.alike(game, 'speed=23')

    def test_a_change_deeper_than_a_table_may_be_is_no_loss(self):
        game = Game([A, B])
        game.run(300)
        game.pcs[2].execute("menu(function(t) t.other={a={b={c={d={e={f=7}}}}}} end)")
        game.run(40)
        self.alike(game, 'f=7')

    def test_a_late_guest_while_a_change_is_on_its_way(self):
        for steps in (1, 3, 7, 8, 9, 10, 12):
            with self.subTest(steps=steps):
                game = Game([A, B, '{}'])
                del game.pcs[3]
                game.run(300)
                game.pcs[2].execute("menu(function(t) t.mod.text=string.rep('x',400)..'\\n|\\\\' end)")
                game.run(steps)
                state = game.pcs[1].eval('S.mod_options.join_state()')
                self.assertNotIn('\n', state)
                self.assertEqual(state, game.pcs[2].eval('S.mod_options.join_state()'))
                game.pcs[1].execute("function kept(v) if type(v)~='table' then return type(v)=='string' and string.format('%q',v) or tostring(v) end "
                                    "local o={} for k,x in pairs(v) do o[#o+1]='['..kept(k)..']='..kept(x) end return '{'..table.concat(o,',')..'}' end")
                new = game.pc(3, 3, '{}', "{[1]={['$MOD_SAVED']=" + game.pcs[1].eval("kept(notebook[1]['$MOD_SAVED'])") + '}}')
                for due, text in game.log.items():
                    new.globals().DUE[due] = text
                new.globals().state = state
                new.execute(f'S.tick={game.tick};S.mod_options.join_restore(state)')
                game.pcs[3] = new
                before = len(game.seen(1))
                game.run(60)
                self.assertEqual(game.seen(1)[before:], game.seen(3))
                for k in (1, 2, 3):
                    self.assertIn('x' * 400, game.pcs[k].eval("show(notebook[1]['$MOD_SAVED'])"))
                    self.assertIn(' refused=0', game.pcs[k].eval('S.mod_options.status()'))

    def test_the_games_tables_are_named_for_the_launcher(self):
        game = Game([A, B], names="{'MOD_SAVED','MENU_ONLY'}")
        game.pcs[2].execute('env.MENU_ONLY={zoom=1}')
        self.assertEqual(game.pcs[2].eval('show(env.X4LAN_MOD_SHARED)'), '{}')
        game.run(200)
        self.assertEqual(game.pcs[2].eval('show(env.X4LAN_MOD_SHARED)'), '{MOD_SAVED=true}')
        self.assertIn('env.X4LAN_MOD_SHARED=env.X4LAN_MOD_SHARED or {}', CORE)      # an earlier game of the same X4 is not forgotten

    def test_a_menus_own_table_stays_its_players(self):
        game = Game([A, B], names="{'MOD_SAVED','MENU_ONLY'}")
        for k in (1, 2):
            game.pcs[k].execute(f'env.MENU_ONLY={{zoom={k}}}')
        game.run(200)
        self.assertEqual([game.pcs[k].eval('env.MENU_ONLY.zoom') for k in (1, 2)], [1, 2])

    def test_other_notebook_calls_are_as_before(self):
        game = Game([A, B])
        game.run(80)
        game.pcs[1].execute("local_phase=1;env.SetNPCBlackboard(1001ULL,'$Else',{1});env.SetNPCBlackboard(1001ULL,'$MOD',5);local_phase=0")
        self.assertEqual(game.pcs[1].globals().guarded, 2)               # the native guard's
        self.assertEqual(game.pcs[1].eval('#S.mod_options.line'), 0)


class Packed(unittest.TestCase):
    def setUp(self):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(CORE)
        self.K = self.lua.globals().X4LAN_MOD_OPTIONS

    def test_one_text_whatever_the_order(self):
        lua, K = self.lua, self.K
        lua.execute("a={x=1,y={2,3},z='t'};b={};b.z='t';b.y={};b.y[2]=3;b.y[1]=2;b.x=1")
        self.assertEqual(K.pack(lua.globals().a)[0], K.pack(lua.globals().b)[0])
        lua.execute("back=X4LAN_MOD_OPTIONS.unpack((X4LAN_MOD_OPTIONS.pack(a)));same=back.x==1 and back.y[2]==3 and back.z=='t'")
        self.assertTrue(lua.globals().same)
        lua.execute("n={0.1,1/3,1e300,-2^53,5};m=X4LAN_MOD_OPTIONS.unpack((X4LAN_MOD_OPTIONS.pack(n)));same=true;for i=1,5 do same=same and n[i]==m[i] end")
        self.assertTrue(lua.globals().same)

    def test_what_is_no_data_stays_out(self):
        lua = self.lua
        lua.execute("t={f=function() end,ok=1,nan=0/0,id=newproxy(true),long=string.rep('x',2000)};t.me=t;b,s=X4LAN_MOD_OPTIONS.pack(t)")
        self.assertEqual((lua.globals().b, lua.globals().s), ('{S2:okN1;}', 5))
        lua.execute("d={};local x=d;for i=1,20 do x.a={};x=x.a end;b,s=X4LAN_MOD_OPTIONS.pack(d)")
        self.assertEqual(lua.globals().s, 1)

    def test_bad_bytes(self):
        for bad in ('', '{', '{S1:a', 'N1;', '{S1:aN1}', '{S9:aT}', '{TT}', '{S1:aTS1:aT}', '{}x', '{S1:aNnan;}', '{S1:aN1e999;}', '{S1:aQ}', '{'*50):
            value, why = self.K.unpack(bad)
            self.assertIsNone(value, bad)
            self.assertTrue(why, bad)

    def test_names(self):
        for bad in ('nil', '{x=1}', "{'a b'}", "{'a','a'}", '{1}', "{'x;os.exit()'}"):
            self.assertIsNone(self.lua.eval(f'X4LAN_MOD_OPTIONS.names({bad})')[0], bad)
        self.assertTrue(self.lua.eval("X4LAN_MOD_OPTIONS.names({'__SOME_TABLE','b2'})"))
        self.assertTrue(self.lua.eval('X4LAN_MOD_OPTIONS.names({})'))       # mods, and none of them has a saved table

    def test_forged_events(self):
        game = Game([A, B])
        run = game.pcs[1].eval("function(slot,control,a,b) return S.mod_options.run(slot,{'X4LAN_Mod',control,a,b},4,50) end")
        self.assertEqual(run(2, 'c1:1/1', '{}', ''), (False, 'mod_not_host'))
        self.assertEqual(run(1, 'c9:1/1', '{}', ''), (False, 'mod_piece'))
        self.assertEqual(run(1, 'c1:2/3', '{}', ''), (False, 'mod_order'))
        self.assertEqual(run(1, 'c1:1/9999', '{}', ''), (False, 'mod_piece'))
        self.assertEqual(run(1, 'c1:1/1', '{S1:a', '')[0], False)
        self.assertEqual(run(1, 'h1', '$MOD_SAVED', 'OTHER'), (False, 'mod_name'))
        self.assertEqual(run(1, 'h1', 'player', 'MOD_SAVED'), (False, 'mod_key'))
        self.assertEqual(run(1, 'x', None, None), (False, 'mod_control'))
        self.assertEqual(run(2, 'n1', '$MOD_SAVED', 'MOD_SAVED'), (False, 'mod_order'))          # a change without its pieces
        self.assertEqual(run(2, 'd1:1/1', '{N1;{S1:p{N1;S1:a}}}', '')[0], True)
        self.assertEqual(run(2, 'n1', '$MOD_SAVED', 'MOD_SAVED'), (False, 'mod_not_shared'))
        game.run(200)
        for bad in ('{N1;{S1:p{}}}', '{N1;{S1:p{N1;N2;}}}', '{N1;{S5:wholeT}}', '{N1;T}', '{', ''):
            self.assertEqual(run(2, 'd1:1/1', bad, '')[0], True)
            self.assertFalse(run(2, 'n1', '$MOD_SAVED', 'MOD_SAVED')[0], bad)
        self.assertIn('speed=3', game.pcs[1].eval("show(notebook[1]['$MOD_SAVED'])"))


class Mirrors(unittest.TestCase):
    def test_the_same_words_everywhere(self):
        self.assertIn("K.MOD_SCREEN='X4LAN_Mod'", REPLAY)
        self.assertIn("K.SCREEN='X4LAN_Mod'", CORE)
        md = ET.parse(MD).getroot()
        event = md.find('.//event_ui_triggered')
        self.assertEqual((event.get('screen'), event.get('control')), ("'X4LAN_ModOptions'", "'Share'"))
        self.assertIn("K.MD_SCREEN,K.MD_CONTROL='X4LAN_ModOptions','Share'", CORE)
        self.assertIn("K.MD_SET='Set'", CORE)
        self.assertEqual([e.get('control') for e in md.iter('event_ui_triggered')], ["'Share'", "'Set'"])
        self.assertEqual(md.get('name'), 'X4LAN_ModOptions')

    def test_a_figure_that_sits_nowhere_yet_has_a_notebook(self):
        # Live, 27 Dec: at a late guest's first steps its figure is in no room and no seat, X4 calls it not existing, and the guest's
        # scripts read no option of any mod to the end of the game. The type is asked instead, of whoever's notebook is written.
        asks = [i.get('value') for i in ET.parse(MD).getroot().iter('do_if') if '$key == datatype.string' in i.get('value')]
        self.assertEqual(len(asks), 2)
        for ask, names in zip(asks, (('$from', '$to'), ('$from',))):
            self.assertNotIn('.exists', ask)
            for name in names:
                self.assertIn(f'typeof @{name} == datatype.component', ask)

    def test_in_the_session(self):
        self.assertIn('ui/native_gate_mod_options_core.lua', defaults.UI_FILES)
        self.assertIn('md/native_gate_mod_options.xml', defaults.MD_FILES)
        self.assertIn('native_gate_mod_options', defaults.ON_KEYS)
        self.assertIn('mod_options=pilot_view.mod_options(window)', PROBE)
        self.assertIn('new=cfg.native_gate_continue==nil,', PROBE)
        self.assertIn("X4LAN_JOIN_CORE.provide('mod_options',S.mod_options.join_state,S.mod_options.join_restore)", PROBE)

    def test_no_mods_name_in_it(self):
        self.assertIsNone(re.search('sirnukes|galaxy|kuertee|__MOD_USERDATA', (CORE + MD.read_text(encoding='utf-8')).lower()))


if __name__ == '__main__':
    unittest.main()
