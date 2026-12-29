"""One answer to one question, and a mod's notebook: tools/dev/native_gate_mod_answers_core.lua with the real UI replay and
options cores under LuaJIT, two PCs whose events travel through a model of the input lockstep (test_native_gate_mod_options).
The scripts, X4's queue of Lua events and its menu file are models here; what X4 itself does is measured in its games
(ma-*-asks, md-*). The marks around a question are the library's (its C test: test_md_presentation)."""
import unittest

import test_native_gate_mod_options as options

CORE = (options.DEV/'native_gate_mod_answers_core.lua').read_text(encoding='utf-8')

# X4's queue: a script's event with our marks around it; the menu file's two functions; a mod's Lua as mods write it.
MOD = r'''
  queue={};listeners={};updates={};muted=0;mutes=0;heard={}
  file={}
  file.CallEventScripts=function(name,arg) for _,f in ipairs(listeners[name] or {}) do assert(pcall(f,name,arg)) end end
  file.CallUpdateScripts=function() for _,f in ipairs(updates) do f() end end
  env.CallEventScripts=file.CallEventScripts
  env.GetNPCBlackboard0=env.GetNPCBlackboard
  gate.ui_function_env=function(f) return f==env.CallEventScripts and file or nil end
  gate.md_raise_marks=function(on) marks=on==1;return on end
  spoke=0;calls=0;rules=0;ran=0;creates=0
  gate.ui_replay_mute=function(on,first,nobodys) muted=on;owners=nobodys==1;ran=first or 0;if on==1 then mutes=mutes+1 elseif on==-1 then spoke=spoke+1 end;return calls,rules,creates end
  -- a script's raise_lua_event, for the player in whose scope it runs (0: nobody's)
  -- page: the player whose notebook the script writes to (a frame shown for a player may run without a scope: player 1's)
  function raise(name,arg,slot,page)
    if marks then queue[#queue+1]={'X4LAN.For'..(slot or 0)..(page or (slot or 0)>0 and slot or 1)} end
    queue[#queue+1]={name,arg}
    if marks then queue[#queue+1]={'X4LAN.Done'} end
  end
  function listen(name,f) listeners[name]=listeners[name] or {};table.insert(listeners[name],f) end
  local old=ui
  function ui()
    if asleep then return end
    old();local_phase=S.tick and 1 or 0
    local list=queue;queue={}
    for _,e in ipairs(list) do file.CallEventScripts(e[1],e[2]) end
    file.CallUpdateScripts();local_phase=0
  end
  local stepped=step
  function step(tick) stepped(tick);if S.mod_answers then S.mod_answers.frame(tick) end end   -- the replay core's frame does it
  me64=function() return tonumber(1000+ME)+0ULL end
  say=function(...) env.AddUITriggeredEvent(...) end
  -- the mod: a time asked for, an alarm that rings later, a list of commands, a result in the notebook
  listen('Time.get',function(_,id) say('Time',id,12.5) end)
  alarms={}
  listen('Time.alarm',function(_,text) local id,at=text:match('^(.-):(%d+)$');alarms[#alarms+1]={id=id,left=tonumber(at)} end)
  updates[1]=function()
    for i=#alarms,1,-1 do local a=alarms[i];a.left=a.left-1;if a.left<=0 then table.remove(alarms,i);say('Time',a.id,99) end end
  end
  listen('Menu.commands',function()
    local list=env.GetNPCBlackboard(me64(),'$commands')
    if not list then return end
    env.SetNPCBlackboard(me64(),'$commands',nil)
    for _,c in ipairs(list) do heard[#heard+1]=c end
  end)
  listen('Trade.do',function(_,id)
    env.SetNPCBlackboard(me64(),'$result',{ok=true,id=id,ware='a long name of a ware that fills more than one piece of a word, and more than two of them'})
    say('Trade','done',id)
  end)
  function command(c) local b=notebook[1];b['$commands']=b['$commands'] or {};table.insert(b['$commands'],c);raise('Menu.commands') end
  -- a mod that hands its Lua one value, no list: a table of names, or a text
  wants={}
  listen('Args.go',function()
    local a=env.GetNPCBlackboard(me64(),'$args')
    if a==nil then return end
    env.SetNPCBlackboard(me64(),'$args',nil)
    wants[#wants+1]=type(a)=='table' and a.what or a
  end)
  function args(v,again) if v~=nil then notebook[1]['$args']=v end;raise('Args.go') end
  -- a list of X4's own (a blacklist): X4's reader and writer; the write runs with the player's orders. The mod adds to it,
  -- remembers what it wrote, and takes for gone what it does not find again.
  list={};wrote={}
  local post=env.AddUITriggeredEvent
  env.AddUITriggeredEvent=function(screen,control,value)
    if screen=='X4List' then list=value;return end
    return post(screen,control,value)
  end
  function x4_write(v)
    calls=calls+(muted~=0 and 1 or 0)
    if muted>0 then return end
    local core=X4LAN_UI_REPLAY_CORE
    for id,name in pairs(core.GLOBALS) do if name=='AddUITriggeredEvent' then
      gate.ui_replay_push(core.OP_LUA_GLOBAL,string.format('%02x',id)..assert(core.encode_call({'X4List','set',v},3,S.ctx))) end end
  end
  listen('List.add',function(_,item)
    local out={}
    for name in pairs(list) do out[name]=true end
    for name in pairs(wrote) do if not list[name] then say('List','gone',name) end end
    out[item]=true;wrote=out;x4_write(out)
  end)
  -- The list made anew: the mod keeps the number the library answers, whose create it is and which of that PC's.
  function make(item)
    if muted<=0 then rules=rules+1 else creates=creates+1 end
    mine=muted<=0 and ME..':'..rules or muted..':'..(ran>0 and ran or 'guess')
    made=item;x4_write({[item]=true})
  end
  listen('List.make',function(_,item) make(item) end)
  listen('List.thing',function(_,id) make(env.ConvertIDTo64Bit(id)) end)          -- the word names a ship
  listen('List.read',function()                                                   -- the item stands in the notebook
    local a=env.GetNPCBlackboard(me64(),'$args')
    if a==nil then made='nothing' return end
    env.SetNPCBlackboard(me64(),'$args',nil)
    make(table.remove(a.items,1)..table.remove(a.items,1))
  end)
  listen('List.say',function(_,item) make(item);alarms[#alarms+1]={id=item,left=1} end)   -- and says so a frame later
  listen('List.again',function(_,item) make(item);again=item end)                 -- and changes it a frame later
  updates[2]=function() if again then x4_write({[again..again]=true});again=nil end end
  function command2(c) local b=notebook[2];b['$commands']=b['$commands'] or {};table.insert(b['$commands'],c);raise('Menu.commands',nil,2) end
'''


class Answers(options.Game):
    def __init__(self, on=True, slots=2, kept=False, broken=0, coop=False, **words):
        self.on, self.kept, self.broken, self.coop = on, kept, broken, coop   # kept: the mod took its player's number at the load, player 1's on every PC
        super().__init__(['{}'] * slots, names='{}', **words)

    def pc(self, me, slots, saved, notebooks=None, late=False):
        lua = options.LuaRuntime(unpack_returned_tuples=True)
        for text in (options.CORE, CORE, options.REPLAY, options.PC):
            lua.execute(text)
        lua.execute(MOD)
        if self.kept:
            lua.execute('me64=function() return 1001+0ULL end')
        lua.execute(f'COOP={str(self.coop).lower()}')
        lua.execute(f'mod_load({saved})')
        lua.execute(f'start({me},{slots},{self.host},{self.first},{self.names})')
        if self.broken == me:
            lua.execute('env.CallEventScripts=nil')
            assert lua.eval('S.mod_answers.arm()') is False
            lua.execute('env.CallEventScripts=file.CallEventScripts')
        elif self.on:
            assert lua.eval('S.mod_answers.arm()') is True
        else:
            lua.execute('S.mod_answers=nil')
        return lua

    def scripts(self, code):
        for lua in self.pcs.values():
            lua.execute(code)

    def heard(self, k):
        return list(self.pcs[k].globals().heard.values())

    def told(self, k, screen='Time'):
        return [s.split('/', 1)[1] for s in self.seen(k) if f' {screen}/' in s]


class ModAnswers(unittest.TestCase):
    def test_without_the_part_every_pc_answers(self):
        game = Answers(on=False)
        game.run(100)
        game.scripts("raise('Time.get','q1')")
        game.run(20)
        self.assertEqual(sorted(game.told(1)), ['1 Time/q1', '2 Time/q1'])

    def test_one_answer(self):
        game = Answers()
        game.run(100)
        game.scripts("raise('Time.get','q1');raise('Time.get','q2',2);raise('Time.get','q3',1)")
        game.run(30)
        for k in (1, 2):
            self.assertEqual(sorted(game.told(k)), ['1 Time/q1', '1 Time/q3', '2 Time/q2'])   # each in its player's scope
        self.assertEqual(game.seen(1), game.seen(2))
        self.assertEqual(game.pcs[2].globals().mutes, 1)             # q1: heard, and what it calls there goes nowhere
        self.assertEqual(game.pcs[2].globals().muted, 0)
        self.assertEqual([game.pcs[k].globals().spoke for k in (1, 2)], [2, 1])   # who answers says so: its calls wait for its window
        self.assertEqual(game.pcs[1].globals().muted, 0)
        # the player's own word goes out as before, right behind it
        game.pcs[2].execute("local_phase=1;say('Click','Mine');local_phase=0")
        game.run(20)
        self.assertEqual(game.told(1, 'Click'), ['2 Click/Mine'])

    def test_player_1s_own_word(self):
        # Player 1's PC speaks for the player and for the game. The scripts must know which: a page behind their click is
        # theirs alone, what a question of nobody's brings is everybody's. X4 hands a word out later: it carries the mark.
        game = Answers()
        game.run(100)
        game.scripts('''own={}
          gate.mpp_mod_word=function() return 1 end
          local was=S.stock.AddUITriggeredEvent
          S.stock.AddUITriggeredEvent=function(screen,control,value,...)
            local name,mark=control:match('^([^\\127]*)(\\127?)$')
            own[screen..'/'..name]=#mark..':'..select('#',...);return was(screen,name,value) end''')
        game.pcs[1].execute('''updates[#updates+1]=function()   -- a hotkey's text, a number of every picture
          if not sent then sent=true;say('Hot','Key','text');say('Hot','Tick',5) end end''')
        game.pcs[1].execute("local_phase=1;say('Click','Mine');say('Click','Value',{a=1});local_phase=0")
        game.pcs[2].execute("local_phase=1;say('Click','Theirs');local_phase=0")
        game.scripts("raise('Time.get','q1');raise('Time.get','q2',1);raise('Time.get','q3',2)")
        game.scripts("raise('Time.alarm','a7:30');raise('Time.alarm','a8:35',1)")
        for i in range(12):                                             # a slider player 1 draws: a word in every step
            game.pcs[1].execute(f"local_phase=1;say('Slide','Go',{i});local_phase=0")
            game.run(1)
        game.run(80)
        want = {'Click/Mine': 1, 'Click/Value': 1, 'Click/Theirs': 0, 'Time/q1': 0, 'Time/q2': 1, 'Time/q3': 0,
                'Time/a7': 0, 'Time/a8': 1, 'Slide/Go': 1, 'Hot/Key': 1, 'Hot/Tick': 0}
        for k in (1, 2):
            own = dict(game.pcs[k].globals().own.items())
            self.assertEqual({name: own.get(name) for name in want}, {name: f'{one}:0' for name, one in want.items()})
        self.assertEqual(game.seen(1), game.seen(2))

    def test_a_list_of_x4s_read_again_too_early(self):
        # Two sectors in one moment: on one PC the first stands in X4's list when the mod reads it for the second.
        for fence in (False, True):
            game = Answers()
            game.run(100)
            if not fence:
                game.scripts('S.mod_options.fence=function() return false end')
            game.scripts("raise('List.add','a');raise('List.add','b');raise('Time.get','q1')")
            game.run(2)
            game.scripts("raise('List.add','c')")
            game.run(80)
            for k in (1, 2):
                self.assertEqual(game.pcs[k].eval('show(list)'), '{a=true,b=true,c=true}' if fence else '{c=true}')
                self.assertEqual(len(game.told(k, 'List')), 0 if fence else 2)
                self.assertEqual(game.told(k), ['1 Time/q1'])
            self.assertRegex(game.pcs[1].eval('S.mod_answers.status()'), r' waited=%d deepest=%d given_up=0 ' % ((3, 3) if fence else (0, 0)))
            if fence:   # the PC that only listens waits as well, and remembers the same
                self.assertRegex(game.pcs[2].eval('S.mod_answers.status()'), r' waited=3 deepest=3 given_up=0 ')
                self.assertEqual(game.pcs[2].eval('show(wrote)'), '{a=true,b=true,c=true}')

    def test_a_change_that_never_runs_holds_nobody_for_ever(self):
        game = Answers()
        game.run(100)
        game.scripts('S.mod_options.fence=function() return true end')
        game.scripts("raise('List.add','a');raise('List.add','b');raise('Time.get','q1')")
        game.run(60)
        self.assertEqual((game.told(1), game.pcs[1].eval('show(list)')), ([], '{a=true}'))
        game.run(260)
        for k in (1, 2):
            self.assertEqual((game.told(k), game.pcs[k].eval('show(list)')), (['1 Time/q1'], '{a=true,b=true}'))
            self.assertRegex(game.pcs[k].eval('S.mod_answers.status()'), r' waited=2 deepest=2 given_up=%d ' % (2 if k == 1 else 1))

    def test_a_mod_hears_its_words_in_their_order(self):
        # 'item, item, done': the second item waits for the first one's change, and 'done' does not overtake it.
        game = Answers()
        game.run(100)
        game.scripts("order={};for _,n in ipairs({'List.add','Time.get'}) do listen(n,function(_,a) order[#order+1]=a end) end")
        game.scripts("raise('List.add','a');raise('List.add','b');raise('Time.get','done')")
        game.run(60)
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval('show(order)'), '{1=a,2=b,3=done}')

    def test_whose_word_it_is_goes_to_the_library(self):
        # Of nobody's word a PC says itself what concerns its own player's things; the library is told which words those are.
        game = Answers()
        game.run(50)
        for lua in game.pcs.values():
            lua.execute("about={};listen('Ships.list',function(_,k) about[#about+1]=k..':'..tostring(owners)..':'..muted end)")
        game.scripts("raise('Ships.list','n',0)")
        game.scripts("raise('Ships.list','2',2)")
        game.run(4)
        self.assertEqual([list(game.pcs[k].globals().about.values()) for k in (1, 2)], [['n:true:-1'], ['n:true:1', '2:false:-1']])
        self.assertFalse(game.pcs[2].globals().owners)   # and a frame's own script is nobody's word no more

    def test_a_burst_behind_a_change_keeps_its_order(self):
        # A mod's page is hundreds of words at once, behind a list it has just had made: none is heard before those that wait,
        # not even when no more may wait.
        for most, given_up in ((None, 0), (5, 1)):
            with self.subTest(most=most):
                game = Answers()
                game.run(100)
                if most:
                    game.scripts(f'X4LAN_MOD_ANSWERS.LATER_MAX={most}')
                game.scripts("order={};for _,n in ipairs({'List.add','Page.row'}) do listen(n,function(_,a) order[#order+1]=a end) end")
                game.scripts("raise('List.add','a');for i=1,7 do raise('Page.row',i) end")
                game.run(60)
                for k in (1, 2):
                    self.assertEqual(game.pcs[k].eval('show(order)'), '{1=a,2=1,3=2,4=3,5=4,6=5,7=6,8=7}')
                    self.assertRegex(game.pcs[k].eval('S.mod_answers.status()'), r' deepest=%d given_up=%d ' % (most or 7, given_up))
        game = Answers()
        game.run(100)
        game.scripts("order={};listen('Page.row',function(_,a) order[#order+1]=a end)")
        game.scripts("raise('List.add','a');for i=1,700 do raise('Page.row',i) end")
        game.run(60)
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval('table.concat(order,",")'), ','.join(map(str, range(1, 701))))

    def test_a_change_only_the_listener_makes(self):
        # Player 2's copy of the mod remembers something else and writes where the host's does not: the mark comes all the same.
        game = Answers()
        game.run(100)
        game.scripts("listen('List.sync',function(_,v) if not known then x4_write({[v]=true}) end;known=true end)")
        game.scripts("raise('List.sync','a')")
        game.run(60)
        game.pcs[2].execute('known=false')
        game.scripts("raise('List.sync','b');raise('Time.get','q1');raise('Time.get','q2',2)")
        game.run(40)
        self.assertEqual(sorted(game.told(1)), ['1 Time/q1', '2 Time/q2'])
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval('show(list)'), '{a=true}')
            self.assertRegex(game.pcs[k].eval('S.mod_answers.status()'), r' given_up=0 ')

    def test_a_list_made_anew_for_one_player(self):
        # Player 2 has the mod's list made anew. The mod's next word is nobody's and player 1's PC answers it: in one
        # company it must know the new list by then. Player 1 made one before, so the two PCs' numbers differ.
        for coop in (True, False):
            with self.subTest(coop=coop):
                game = Answers(coop=coop)
                game.run(100)
                game.scripts("raise('List.make','old',1)")
                game.run(60)
                game.scripts("raise('List.make','a',2);raise('List.make','b',2)")
                game.run(60)
                self.assertEqual(game.pcs[2].globals().mine, '2:2')
                self.assertEqual(game.pcs[1].globals().mine, '2:2' if coop else '1:1')
                for k in (1, 2):   # and what it calls there went nowhere
                    self.assertEqual(game.pcs[k].eval('show(list)'), '{b=true}')
                    self.assertEqual(game.pcs[k].globals().rules, 1 if k == 1 else 2)
                self.assertRegex(game.pcs[1].eval('S.mod_answers.status()'), r' followed=%d unfollowed=0 loose=0$' % (2 if coop else 0))

    def test_the_next_word_waits_for_a_list_just_made(self):
        # 'make it anew, put this in it': the second word was never heard on that PC. X4 knows the new list a few steps
        # later; a mod that asks before finds none and makes another, and its players see two.
        game = Answers(coop=True)
        game.run(100)
        game.scripts('''
          listen('List.put',function(_,item)
            asked=(asked or 0)+1
            if mine and next(list)==nil then make('again') else list[item]=true;x4_write(list) end
          end)
          listen('List.look',function(_,id) say('Look',id,next(list)~=nil) end)''')
        game.scripts("raise('List.look','q0',2)")
        game.run(20)
        game.scripts("raise('List.make','a',2);raise('List.put','b',2);raise('List.look','q1',2)")
        game.run(80)
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval('show(list)'), '{a=true,b=true}')
            self.assertEqual(game.told(k, 'Look'), ['2 Look/q0', '2 Look/q1'])
        self.assertEqual([game.pcs[k].globals().mine for k in (1, 2)], ['2:1', '2:1'])
        self.assertRegex(game.pcs[2].eval('S.mod_answers.status()'), r' waited=2 deepest=2 ')

    def test_what_the_word_is_about_goes_with_it(self):
        # A ship has another number on each PC, and the notebook is empty by the time the others hear the word.
        game = Answers(coop=True)
        game.run(100)
        for word, item in (("raise('List.thing',make_id('4711'),2)", '4711ULL'),
                           ("notebook[2]['$args']={items={'n','m'}};raise('List.read',nil,2)", 'nm')):
            game.scripts(word)
            game.run(60)
            self.assertEqual([game.pcs[k].globals().made for k in (1, 2)], [item, item])
        self.assertEqual([game.pcs[k].globals().mine for k in (1, 2)], ['2:2', '2:2'])
        self.assertEqual([game.pcs[k].eval("notebook[2]['$args']") for k in (1, 2)], [None, None])

    def test_what_a_follower_says_a_frame_later_is_said_once(self):
        game = Answers(coop=True)
        game.run(100)
        game.scripts("raise('List.say','a9',2)")
        game.run(80)
        self.assertEqual([game.told(k) for k in (1, 2)], [['2 Time/a9'], ['2 Time/a9']])

    def test_what_a_follower_changes_a_frame_later_is_said_loudly(self):
        game = Answers(coop=True)
        game.run(100)
        game.scripts("raise('List.again','a',2)")
        game.run(80)
        self.assertEqual(len(game.rows(1, 'MOD_CHANGE_LOOSE')), 1)
        self.assertEqual(len(game.rows(2, 'MOD_CHANGE_LOOSE')), 0)
        self.assertRegex(game.pcs[1].eval('S.mod_answers.status()'), r' followed=1 unfollowed=0 loose=1$')

    def test_a_word_that_makes_no_list_stays_its_players(self):
        game = Answers(coop=True)
        game.run(100)
        game.scripts("raise('List.add','a',2)")
        game.run(60)
        self.assertEqual([game.pcs[k].eval('show(wrote)') for k in (1, 2)], ['{}', '{a=true}'])
        self.assertRegex(game.pcs[1].eval('S.mod_answers.status()'), r' followed=0 unfollowed=0 loose=0$')

    def test_a_change_the_answering_pc_never_makes(self):
        # No mark ever comes for it: one wait is given up, then the name is not waited for, or this PC's mods fall behind for good.
        game = Answers()
        game.run(100)
        game.scripts("listen('List.mine',function(_,v) if ME==2 then x4_write({[v]=true}) end end)")
        for i in range(12):
            game.scripts(f"raise('List.mine','v{i}');raise('Time.get','q{i}',2)")
            game.run(20)
        self.assertEqual(game.told(1), [f'2 Time/q{i}' for i in range(12)])
        self.assertRegex(game.pcs[2].eval('S.mod_answers.status()'), r' given_up=1 ')
        self.assertEqual(game.pcs[1].eval('show(list)'), '{}')

    def test_no_mark_without_a_library_that_takes_it_off(self):
        game = Answers()
        game.run(100)
        game.pcs[1].execute("local_phase=1;say('Click','Mine');local_phase=0")
        game.run(20)
        self.assertEqual(game.told(2, 'Click'), ['1 Click/Mine'])

    def test_the_words_before_the_first_step_are_counted_apart(self):
        # X4 runs a few frames of its own before the first step, each PC as many as it is fast: a clock's word for every frame.
        game = Answers()
        for k, frames in ((1, 2), (2, 5)):
            game.pcs[k].execute(f"marks=false;S.tick=nil;for i=1,{frames} do raise('Time.MD_New_Frame') end;marks=true;raise('Time.get','first');ui()")
        game.run(30)
        game.scripts("raise('Time.MD_New_Frame');raise('Menu.commands',nil,2)")
        game.run(5)
        for k, early in ((1, 3), (2, 6)):
            self.assertRegex(game.pcs[k].eval('S.mod_answers.status()'), rf'^heard=2 early={early} ')
            rows = [r for r in game.pcs[k].globals().logs.values() if 'MOD_WORDS_EARLY' in r]
            self.assertEqual(len(rows), 1)
            self.assertRegex(rows[0], rf'MOD_WORDS_EARLY tick=\d+ slot={k} early={early} kinds=2 names=\*Time.MD_New_Frame:{early - 1},Time.get:1$')

    def test_x4s_log_lines_are_no_words_of_the_beginning(self):
        game = Answers()
        for lua in game.pcs.values():
            lua.execute("marks=false;S.tick=nil;for i=1,300 do raise('debugLog','line '..i) end;raise('Time.get','first');marks=true;ui()")
        self.assertRegex(game.pcs[1].eval('S.mod_answers.status()'), r' began=0 bare=1 began_lost=0 ')

    def test_what_x4_says_while_it_loads_is_counted_apart(self):
        # Live, 28 Dec: 'gfx_busy' and 'gfx_ok' came before player 2's first step behind a Resync and not before player 1's: 5 | 7.
        game = Answers()
        for k, words in ((1, ()), (2, ('gfx_busy', 'gfx_ok'))):
            game.pcs[k].execute('marks=false;S.tick=nil;' + ''.join(f"raise('{w}');" for w in ('addonLoaded', *words)) + "marks=true;raise('Time.get','first');ui()")
        game.run(30)
        for k, bare in ((1, 1), (2, 3)):
            self.assertRegex(game.pcs[k].eval('S.mod_answers.status()'), rf' began=1 bare={bare} began_lost=0 ')
        game.scripts("raise('gfx_busy')")   # now the game says it, on every PC
        game.run(5)
        for k, bare in ((1, 1), (2, 2)):
            self.assertRegex(game.pcs[k].eval('S.mod_answers.status()'), rf' began=2 bare={bare} began_lost=0 ')
        state = game.pcs[2].eval('S.mod_answers.join_state()')
        self.assertEqual(state.split('|')[-1].count('*'), 2)

    def test_a_question_of_the_load(self):
        # The scripts ask while the game loads: our marks do not stand yet and nobody counts as a player.
        game = Answers()
        for lua in game.pcs.values():
            lua.execute("marks=false;raise('Time.get','first');marks=true;S.tick=nil;ui()")
        game.run(120)
        self.assertEqual(game.told(1), ['1 Time/first'])
        self.assertEqual(game.seen(1), game.seen(2))

    def test_an_alarm_rings_once(self):
        game = Answers()
        game.run(100)
        game.scripts("raise('Time.alarm','a7:30');raise('Time.alarm','a8:35',2)")
        game.run(80)
        for k in (1, 2):
            self.assertEqual(sorted(game.told(k)), ['1 Time/a7', '2 Time/a8'])

    def test_a_list_of_commands_is_heard_once_by_everybody(self):
        for kept in (False, True):
            with self.subTest(kept=kept):
                self.commands(Answers(kept=kept))

    def test_a_players_own_list(self):
        for kept in (False, True):
            with self.subTest(kept=kept):
                game = Answers(kept=kept)
                game.run(100)
                for i in range(9):
                    game.scripts(f"command2('p{i}')")
                    game.run(1)
                game.run(20)
                self.assertEqual(game.heard(1), [])
                self.assertEqual(game.heard(2), [f'p{i}' for i in range(9)])
                for k in (1, 2):
                    self.assertIsNone(game.pcs[k].eval("notebook[2]['$commands']"))
                    self.assertIsNone(game.pcs[k].globals().guarded)

    def commands(self, game):
        game.run(100)
        game.pcs[2].execute('asleep=true')                               # this PC's pictures are late
        for i in range(40):
            if i % 3 != 2:
                game.scripts(f"command('c{i}')")
            if i == 12:
                game.pcs[2].execute('asleep=false')
            game.run(1)
        game.scripts("command('last')")
        game.run(40)
        want = [f'c{i}' for i in range(40) if i % 3 != 2] + ['last']
        self.assertEqual(game.heard(1), want)
        self.assertEqual(game.heard(2), want)
        for k in (1, 2):
            self.assertIsNone(game.pcs[k].eval("notebook[1]['$commands']"))
            self.assertIsNone(game.pcs[k].globals().guarded)
            self.assertIsNone(game.pcs[k].globals().FAILED)

    def test_one_value_is_heard_once_too(self):
        for late in (False, True):
            with self.subTest(late=late):
                game = Answers()
                game.run(100)
                game.pcs[2].execute(f'asleep={str(late).lower()}')
                game.scripts("args({what='a',list={1,2}})")
                game.run(1)
                game.scripts("args()")                       # asked again before the order's step: nothing new stands there
                game.run(1)
                game.scripts("args({what='b'})")             # a newer one, between the reading and its order
                game.run(12)
                game.pcs[2].execute('asleep=false')
                game.scripts("args('text')")
                game.run(20)
                self.assertEqual(list(game.pcs[1].globals().wants.values()), ['a', 'b', 'text'])
                self.assertEqual(list(game.pcs[2].globals().wants.values())[-1], 'text')
                if not late:
                    self.assertEqual(list(game.pcs[2].globals().wants.values()), ['a', 'b', 'text'])
                for k in (1, 2):
                    self.assertIsNone(game.pcs[k].eval("notebook[1]['$args']"))
                    self.assertIsNone(game.pcs[k].globals().guarded)

    def test_two_ask_by_one_name(self):
        game = Answers()
        game.run(100)
        game.scripts("raise('Time.alarm','same:20',2);raise('Time.alarm','same:25')")
        game.run(60)
        self.assertEqual(set(game.told(1)), {'1 Time/same', '2 Time/same'})

    def test_a_dispatcher_that_fails_leaves_nothing_open(self):
        game = Answers()
        game.run(100)
        lua = game.pcs[1]
        lua.execute("listen('Bad',function() error('x') end);raise('Bad')")
        with self.assertRaises(Exception):
            lua.execute('ui()')
        lua.execute("local_phase=1;bad=S.mod_answers.drop('AddUITriggeredEvent','Click','Mine');local_phase=0")
        self.assertIs(lua.globals().bad, False)

    def test_two_values_that_differ_in_a_ship(self):
        game = Answers()
        game.run(100)
        for value in ("{what='x',ship=make_id('501')}", "{what='x',ship=make_id('502')}", "'one'", "'two'", '7', '8'):
            game.scripts(f"args({value})")
            game.run(1)
        game.run(20)
        for k in (1, 2):
            self.assertEqual(list(game.pcs[k].globals().wants.values()), ['x', 'x', 'one', 'two', 7, 8])
            self.assertIsNone(game.pcs[k].eval("notebook[1]['$args']"))
            self.assertIsNone(game.pcs[k].globals().guarded)

    def test_a_question_shown_for_a_player_whose_script_wrote_to_player_1(self):
        # A signalled cue runs behind the scope: shown for player 2, its player.entity is player 1's.
        for kept in (False, True):
            with self.subTest(kept=kept):
                game = Answers(kept=kept)
                game.run(100)
                game.scripts("local b=notebook[1];b['$commands']={'menu','row'};raise('Menu.commands',nil,2,1)")
                game.run(20)
                self.assertEqual(game.heard(1), [])
                self.assertEqual(game.heard(2), ['menu', 'row'])
                game.scripts("raise('Trade.do','t9',2,1)")
                game.run(20)
                for k in (1, 2):
                    self.assertIsNone(game.pcs[k].eval("notebook[1]['$commands']"))
                    self.assertIn('id=t9', game.pcs[k].eval("show(notebook[2]['$result'])"))   # where player 2's event looks
                    self.assertIn('id=t9', game.pcs[k].eval("show(notebook[1]['$result'])"))   # and the script that asked
                    self.assertEqual(game.told(k, 'Trade'), ['2 Trade/done'])

    def test_a_key_cleared_to_be_sure_takes_nothing_of_player_1s(self):
        game = Answers(kept=True)
        game.run(100)
        game.pcs[1].execute('asleep=true')
        game.scripts("notebook[1]['$world']='still to be read'")
        game.pcs[2].execute("local_phase=1;env.SetNPCBlackboard(me64(),'$world',nil);local_phase=0")
        game.run(20)
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval("notebook[1]['$world']"), 'still to be read')

    def test_a_result_stands_before_the_word_about_it(self):
        game = Answers()
        game.scripts("listen_done=true")
        game.run(100)
        game.scripts("raise('Trade.do','t1')")
        for _ in range(30):
            game.run(1)
            for k in (1, 2):
                if game.told(k, 'Trade'):
                    self.assertIn('id=t1', game.pcs[k].eval("show(notebook[1]['$result'])"))
        for k in (1, 2):
            self.assertEqual(game.told(k, 'Trade'), ['1 Trade/done'])
        self.assertEqual(game.pcs[1].eval('show(notebook)'), game.pcs[2].eval('show(notebook)'))

    def test_what_a_player_does_writes_a_notebook_too(self):
        game = Answers()
        game.run(100)
        game.pcs[2].execute("local_phase=1;env.SetNPCBlackboard(1002+0ULL,'$chosen',3);say('Pick','Go');local_phase=0")
        game.run(20)
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval("notebook[2]['$chosen']"), 3)
            self.assertEqual(game.told(k, 'Pick'), ['2 Pick/Go'])
        # with a number from the load it is that player's all the same, and what only player 1's has is read there
        game.pcs[2].execute("local_phase=1;env.SetNPCBlackboard(1001+0ULL,'$chosen',4);local_phase=0")
        game.scripts("notebook[1]['$world']=7")
        game.run(20)
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval("show(notebook[2]['$chosen'])..show(notebook[1]['$chosen'])"), '4nil')
        self.assertEqual(game.pcs[2].eval("(function() local_phase=1;local v=env.GetNPCBlackboard(1001+0ULL,'$world');local_phase=0;return v end)()"), 7)

    def test_a_persons_notebook_stays_x4s(self):
        game = Answers()
        game.run(100)
        before = game.pcs[1].eval('S.mod_answers.status()')
        game.pcs[1].execute("local_phase=1;env.SetNPCBlackboard(77+0ULL,'$TradeDone',true);local_phase=0")
        self.assertEqual(game.pcs[1].eval('S.mod_answers.status()'), before)

    def test_a_list_just_made_goes_by_x4s_number(self):
        game = Answers()
        game.run(100)
        game.pcs[2].execute("local_phase=1;env.AddUITriggeredEvent('Long','Made',{id=0x7f020001,n=5});"
                            "env.SetNPCBlackboard(me64(),'$list',0x7f020001);local_phase=0")
        for k in (1, 2):
            game.pcs[k].execute('S.mod_answers.made(0x7f020001,31)')    # the create ran before the word about it
        game.run(20)
        for k in (1, 2):
            self.assertEqual([s.split('=', 1)[1] for s in game.seen(k) if 'long=' in s], ['{id=31,n=5}'])
            self.assertEqual(game.pcs[k].eval("notebook[2]['$list']"), 31)
            self.assertEqual(game.pcs[k].eval('S.mod_answers.join_state()'), 'v4|640||2130837505=31|')
        for i in range(300):
            game.pcs[1].execute(f'S.mod_answers.made({0x7f010001 + i},{i + 1})')
        self.assertEqual(game.pcs[1].eval('S.mod_answers.with_real(0x7f020001)'), 0x7f020001)      # as few as the library keeps

    def test_a_late_guest(self):
        game = Answers()
        game.run(100)
        for i in range(3):
            game.scripts(f"command('c{i}')")
            game.run(20)
        state = game.pcs[1].eval('S.mod_answers.join_state()')
        self.assertRegex(state, r'^v4\|640\|3 1 \$commands\|\|[0-9a-f,]+$')
        guest = game.pc(2, 2, '{}')
        guest.globals().state = state
        guest.execute('S.mod_answers.join_restore(state)')
        self.assertEqual(guest.eval('S.mod_answers.join_state()'), state)
        with self.assertRaises(Exception):
            guest.execute("S.mod_answers.join_restore('v0|')")

    LOADER = """loaded={};menus={};later={}
      listen('Loader.load',function(_,path)
        loaded[#loaded+1]=path
        listen('Menus.begin',function()
          local list=env.GetNPCBlackboard(me64(),'$menus')
          if not list then return end
          env.SetNPCBlackboard(me64(),'$menus',nil)
          for _,m in ipairs(list) do menus[#menus+1]=m end
          env.SetNPCBlackboard(me64(),'$menus_made',#list);say('Menus','ready',#list)
        end)
        say('Loader','loaded',path)
      end)
      listen('Later.word',function(_,w) later[#later+1]=w end)"""

    def test_a_late_guest_hears_the_beginning(self):
        """Its X4 alone loads, so no script speaks to its mods' Lua: what was said at the game's load is said to it again."""
        game = Answers(slots=3)
        del game.pcs[3]
        game.scripts(self.LOADER)
        game.scripts("marks=false;raise('Loader.load','ui/a');raise('Loader.load','ui/a');marks=true;S.tick=nil;ui()")
        game.run(60)
        game.scripts("notebook[1]['$menus']={'m1','m2'};raise('Menus.begin');raise('Loader.load','own/2',2)")
        game.scripts("raise('Time.alarm','old:5')")                    # rang long ago when the guest hears of it
        game.run(700)
        game.scripts("raise('Later.word','x')")                        # the beginning is over
        game.run(20)
        state = game.pcs[1].eval('S.mod_answers.join_state()')
        self.assertEqual(state, game.pcs[2].eval('S.mod_answers.join_state()'))
        first, game.first = game.first, game.tick                     # the guest's own first step is no beginning
        new = game.pc(3, 3, '{}')
        game.first = first
        new.execute(self.LOADER)
        for due, text in game.log.items():
            new.globals().DUE[due] = text
        new.globals().state = state
        new.execute(f'S.tick={game.tick};S.mod_answers.join_restore(state)')
        for book in (1, 2):
            new.execute(f"notebook[{book}]={{}}")
        new.execute("notebook[1]['$menus_made']=2")                     # in the save
        game.pcs[3] = new
        before, sent = len(game.seen(1)), len(game.log)
        game.run(40)
        table = lambda k, name: list(game.pcs[k].globals()[name].values())
        self.assertEqual((table(3, 'loaded'), table(3, 'menus'), table(3, 'later')), (['ui/a'], ['m1', 'm2'], []))   # each once, in order
        self.assertEqual(len(game.log), sent)                            # what it says to them goes nowhere,
        self.assertIn(' late=1 ', new.eval('S.mod_answers.status()'))    # nor what the alarm says that it sets
        self.assertEqual(game.seen(3), game.seen(1)[before:])
        self.assertIsNone(new.globals().FAILED)
        self.assertIsNone(new.eval("notebook[1]['$menus']"))
        self.assertEqual(new.eval("notebook[1]['$menus_made']"), 2)
        self.assertTrue(any('MOD_BEGIN_SAID' in r and 'words=3 gone=0' in r for r in new.globals().logs.values()))
        self.assertEqual(new.eval('S.mod_answers.join_state()'), state)  # and a guest behind this one gets them from it
        # from here on it hears what the others hear
        game.scripts("notebook[1]['$menus']={'m3'};raise('Menus.begin')")
        game.run(20)
        self.assertEqual([table(k, 'menus')[-1] for k in (1, 2, 3)], ['m3'] * 3)
        self.assertEqual({p.eval('S.mod_answers.join_state()') for p in game.pcs.values()}, {game.pcs[1].eval('S.mod_answers.join_state()')})
        self.assertEqual(new.eval('S.mod_answers.join_state()').split('|')[-1], state.split('|')[-1])   # no word of the beginning since
        self.assertEqual(len([s for s in game.seen(1) if 'Menus/ready' in s]), 2)

    def test_the_beginning_has_an_end_and_a_limit(self):
        game = Answers()
        game.run(50)
        for i in range(300):
            game.scripts(f"raise('Time.set','w{i}')")
            game.run(1)
        text = game.pcs[1].eval('S.mod_answers.status()')
        self.assertIn(' began=256 bare=0 began_lost=44 ', text)
        self.assertEqual(len([r for r in game.pcs[1].globals().logs.values() if 'MOD_BEGIN_LOST' in r]), 8)

    def test_forged_words(self):
        game = Answers()
        game.run(100)
        run = game.pcs[1].eval('function(a) local ok,what=S.mod_answers.run(2,2,a,200);return tostring(ok)..what end')
        table = game.pcs[1].eval
        self.assertEqual(run(table("{1,'x',1,0,0}")), 'falsemod_book')
        self.assertEqual(run(table("{9,'$x',1,0,0}"))[:5], 'false')
        self.assertEqual(run(table("{1,'$x',true,0,0}")), 'falsemod_book')
        self.assertEqual(run(table("{1,'$x',1,5,0}")), 'truemod_read_before=$x')

    def test_an_older_library(self):
        # Without the library's three doors the part stays off and says so; X4's functions are as they were.
        game = Answers(on=False)
        lua = game.pcs[1]
        lua.execute('S=nil;gate.ui_replay_mute=nil')
        lua.execute("start(1,2,1,40,{})")
        self.assertIs(lua.eval('S.mod_answers.arm()'), False)
        self.assertTrue(any(r.startswith('MOD_ANSWERS_OFF why=library') for r in lua.globals().logs.values()))
        self.assertTrue(lua.eval('file.CallEventScripts==env.CallEventScripts'))

    def test_a_pc_whose_hooks_do_not_stand_runs_the_others_words(self):
        game = Answers(broken=2)
        guest = game.pcs[2]
        game.run(100)
        game.pcs[1].execute("local_phase=1;env.SetNPCBlackboard(me64(),'$chosen',3);local_phase=0")
        game.scripts("listeners['Menu.commands']=ME==1 and listeners['Menu.commands'] or {};command('c1');command('c2')")
        game.run(20)
        for k in (1, 2):
            self.assertEqual(game.pcs[k].eval("notebook[1]['$chosen']"), 3)
            self.assertIsNone(game.pcs[k].eval("notebook[1]['$commands']"))
        self.assertEqual(game.heard(1), ['c1', 'c2'])
        gens = [lua.eval('S.mod_answers.join_state()').rsplit('|', 1)[0] for lua in (guest, game.pcs[1])]
        self.assertEqual(*gens)                                          # it hears no marks, so it keeps no words of the beginning

    def test_x4s_own_events_and_ours_stay(self):
        game = Answers()
        game.run(100)
        game.scripts("got={};for _,n in ipairs({'mapfilter','X4LAN_Own.Word'}) do listen(n,function(name) got[#got+1]=name end) end")
        game.scripts("raise('mapfilter',nil,1);raise('X4LAN_Own.Word',nil,2)")
        game.run(3)
        for k in (1, 2):
            self.assertEqual(list(game.pcs[k].globals().got.values()), ['mapfilter', 'X4LAN_Own.Word'])

    def test_shipped(self):
        import native_gate_defaults as defaults
        self.assertIn('ui/native_gate_mod_answers_core.lua', defaults.UI_FILES)
        order = defaults.UI_FILES.index
        self.assertLess(order('ui/native_gate_mod_options_core.lua'), order('ui/native_gate_mod_answers_core.lua'))
        self.assertLess(order('ui/native_gate_mod_answers_core.lua'), order('ui/native_gate_ui_replay_core.lua'))


if __name__ == '__main__':
    unittest.main()
