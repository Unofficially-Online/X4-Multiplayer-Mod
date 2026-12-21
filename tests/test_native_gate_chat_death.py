"""The chat's death lines (native_gate_chat, ON with the chat): the facts-to-cause mapping and the line (Lua core vs the
Python reference), the history of a joiner with death lines, the HUD module's death frame against a fake gate and fake
X4 queries (the cause that comes before or after the death, one that never comes, a stale one of another ship, a killing
player, X4's names, the Tide's systems, every slot 1..8), the probe's hand-over of the gate's death events, chat.log,
the test ops and the release check's plan and verdict.

LuaJIT under lupa with mocked engines: this proves the code paths and the data, not X4's kill events or its names in a
real game (tools/dev/release_check.py death is the live check)."""
import itertools
import random
import re
import sys
import tempfile
import unittest
from native_text import code, module  # noqa: E402
from pathlib import Path

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_gate_chat as ref  # noqa: E402
from lockstep.launcher import chatlog  # noqa: E402
from test_native_gate_chat import FakeX4, items  # noqa: E402

CORE = (DEV / 'native_gate_chat_core.lua').read_text(encoding='utf-8')
CHAT = (DEV / 'native_gate_chat.lua').read_text(encoding='utf-8')
PROBE = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
REPLAY = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
REPLAY_MD = (DEV / 'native_gate_ui_replay.xml').read_text(encoding='utf-8')
GATE = ROOT / 'src/native/engine'
K = ref.KILL


def core():
    lua = LuaRuntime(unpack_returned_tuples=True)
    lua.execute(CORE)
    return lua, lua.globals().X4LAN_CHAT_CORE


def lua_facts(lua, facts):
    t = lua.table()
    for key, value in facts.items():
        t[key] = value
    return t


def lua_cause(lua, K_, facts):
    d = K_.death_cause(lua_facts(lua, facts))
    return {k: d[k] for k in ('code', 'lost', 'by', 'who', 'of', 'at') if d[k] is not None}


def lua_line(K_, lua, d, victim, by_name=None):
    t = lua.table()
    for key, value in d.items():
        t[key] = value
    return [(p[1], p[2]) for p in items(K_.death_line(t, victim, by_name))]


METHODS = [None, 0, 2, 3, 6, 8, 10, 13, 14, 15, 7]
KILLERS = [None, 'known', 'gone', 'env']


def facts_grid():
    for method, killer, by, self_, tide, lost in itertools.product(METHODS, KILLERS, (None, 1, 3, 8), (False, True), (False, True),
                                                                   (False, True)):
        f = {'method': method, 'killer': killer, 'self': self_, 'tide': tide, 'lost': lost}
        if by:
            f['by'] = by
        if killer == 'known':
            f['who'], f['of'] = ('XEN K', 'Xenon') if lost else ('K', 'Xenon')
            f['short'] = 'XEN'
        f['at'] = 'Avarice I' if tide else 'Argon Prime'
        f['tide_name'] = 'The Tide'
        yield {k: v for k, v in f.items() if v is not None}


class CauseTests(unittest.TestCase):
    def test_the_users_lines(self):
        lua, K_ = core()
        cases = [
            ({'method': K['hitbyareadamage'], 'tide': True, 'tide_name': 'The Tide'}, 'Tobi', None, 'Tobi was killed by the Tide'),
            ({'method': K['hitbybullet'], 'killer': 'known', 'who': 'K', 'of': 'Xenon'}, 'Mara', None, 'Mara was killed by K of Xenon'),
            ({'method': K['hitbymissile'], 'killer': 'known', 'by': 1, 'who': 'Kukri'}, 'Vex', 'Kessa', 'Vex was killed by Kessa'),
            ({}, 'Kessa', None, 'Kessa died'),
            ({'method': K['removed']}, 'Kessa', None, 'Kessa died'),
            ({'method': K['selfdestructed'], 'killer': 'known', 'who': 'Nova'}, 'Orin', None, 'Orin was destroyed with their ship'),
            ({'method': K['collided'], 'killer': 'known', 'who': 'Trading Station', 'of': 'Teladi Company'}, 'Ivo', None,
             'Ivo crashed into Trading Station'),
            ({'method': K['collided'], 'by': 2, 'killer': 'known'}, 'Ivo', 'Neve', 'Ivo crashed into Neve'),
            ({'method': K['collided']}, 'Ivo', None, 'Ivo died in a collision'),
            ({'method': K['hitbyareadamage'], 'at': "Tharka's Ravine IV"}, 'Sura', None, "Sura was killed by a hazard in Tharka's Ravine IV"),
            ({'method': K['hitbyareadamage']}, 'Sura', None, 'Sura was killed by a hazard'),
            ({'method': K['suffocated']}, 'Kael', None, 'Kael ran out of air'),
            ({'method': K['hitbybullet'], 'killer': 'gone'}, 'Kael', None, 'Kael was killed'),
            ({'method': K['hitbyareadamage'], 'killer': 'env', 'tide': True, 'tide_name': 'Die Flut'}, 'Tobi', None, 'Tobi was killed by Die Flut'),
            ({'method': K['hitbybullet'], 'killer': 'known', 'self': True, 'who': 'own'}, 'Tobi', None, 'Tobi died'),
            ({'method': K['hitbybullet'], 'killer': 'known', 'by': 2, 'self': True}, 'Tobi', 'Neve', 'Tobi died'),
            ({'lost': True, 'method': K['hitbymissile'], 'killer': 'known', 'who': 'K', 'of': 'Xenon'}, 'Vex', None,
             "Vex's ship was destroyed by K of Xenon"),
            ({'lost': True, 'method': K['hitbybullet'], 'by': 2}, 'Vex', 'Lior', "Vex's ship was destroyed by Lior"),
            ({'lost': True, 'method': K['hitbyareadamage'], 'tide': True}, 'Vex', None, "Vex's ship was destroyed by the Tide"),
            ({'lost': True}, 'Vex', None, "Vex's ship was destroyed"),
            ({'method': K['unknown'], 'tide': True, 'tide_name': 'The Tide'}, 'Tobi', None, 'Tobi was killed by the Tide'),
            ({'method': K['unknown']}, 'Tobi', None, 'Tobi died'),
            ({'method': K['removed'], 'tide': True}, 'Tobi', None, 'Tobi died'),
            ({'method': K['hitbyareadamage'], 'tide': True, 'killer': 'known', 'who': 'K', 'of': 'Xenon'}, 'Tobi', None,
             'Tobi was killed by K of Xenon'),
            # X4's own name of a Xenon M is "XEN M" (live, 27 Nov): the faction's name in front instead of its short name
            ({'method': K['hitbybullet'], 'killer': 'known', 'who': 'XEN M', 'of': 'Xenon', 'short': 'XEN'}, 'Vex', None,
             'Vex was killed by Xenon M'),
            ({'method': K['collided'], 'killer': 'known', 'who': 'XEN K', 'of': 'Xenon', 'short': 'XEN'}, 'Vex', None,
             'Vex crashed into Xenon K'),
            ({'method': K['hitbybullet'], 'killer': 'known', 'who': 'XEN', 'of': 'Xenon', 'short': 'XEN'}, 'Vex', None,
             'Vex was killed by XEN of Xenon'),
            ({'method': K['hitbybullet'], 'killer': 'known', 'who': 'Nova Vanguard', 'of': 'Argon Federation', 'short': 'ARG'}, 'Vex',
             None, 'Vex was killed by Nova Vanguard of Argon Federation'),
        ]
        for facts, victim, by_name, want in cases:
            with self.subTest(want=want):
                d = ref.death_cause(facts)
                self.assertEqual(ref.death_plain(ref.death_line(d, victim, by_name)), want)
                self.assertEqual(lua_cause(lua, K_, facts), d)
                self.assertEqual(K_.death_plain(K_.death_line(lua_facts(lua, d), victim, by_name)), want)

    def test_lua_and_python_alike_on_every_combination(self):
        lua, K_ = core()
        n = 0
        for facts in facts_grid():
            d = ref.death_cause(facts)
            self.assertEqual(lua_cause(lua, K_, facts), d, facts)
            self.assertIn(d['code'], ref.DEATH_CODES)
            self.assertEqual(lua_line(K_, lua, d, 'Vex', 'Lior'), ref.death_line(d, 'Vex', 'Lior'), facts)
            text = ref.death_text(d)
            self.assertEqual(K_.death_text(lua_facts(lua, d)), text)
            self.assertEqual(ref.death_read(text), d)
            back = K_.death_read(text)
            self.assertEqual({k: back[k] for k in ('code', 'lost', 'by', 'who', 'of', 'at') if back[k] is not None}, d)
            n += 1
        self.assertGreater(n, 1000)

    def test_names_keep_the_text_rules_and_the_history_text_refuses_what_is_not_a_cause(self):
        lua, K_ = core()
        rnd = random.Random(7)
        for _ in range(200):
            who = ''.join(rnd.choice('aZ09 |%{},:\x1bä\U0001f680()') for _ in range(rnd.randint(0, 70)))
            facts = {'method': 8, 'killer': 'known', 'who': who, 'of': who[::-1]}
            d = ref.death_cause(facts)
            self.assertEqual(lua_cause(lua, K_, facts), d)
            self.assertLessEqual(len(d.get('who', '')), ref.DEATH_NAME_CHARS)
            self.assertNotIn('\x1b', d.get('who', ''))
            self.assertEqual(ref.death_read(ref.death_text(d)), d)
        for bad in ('', 'ship', 'boom||||die', 'player||||die', 'ship|3||||die', 'died|||||maybe', 'player|9||||die', 'ship||a b|||die'):
            self.assertIsNone(ref.death_read(bad), bad)
            self.assertIsNone(K_.death_read(bad), bad)
        self.assertEqual(K_.tide_name('The Tide'), 'the Tide')
        self.assertEqual(K_.tide_name(''), 'the Tide')
        self.assertEqual(K_.tide_name('La Marée'), 'La Marée')
        self.assertEqual(ref.tide_name('The Tide'), 'the Tide')

    def test_kill_methods_are_x4s_table(self):
        """The ids are the index in X4.exe's killmethod name table (unknown..weaponswap); the gate's own 'removed' is 13."""
        self.assertEqual(K['removed'], 13)
        self.assertIn('#define PDEATH_KILL_REMOVED 13u', (GATE / 'players/slots/pilot_death/types.h').read_text(encoding='utf-8'))
        lua, K_ = core()
        for name, value in K.items():
            self.assertEqual(K_.KILL[name], value)
        self.assertEqual(sorted(K.values()), list(range(21)))


class SectionTests(unittest.TestCase):
    def test_every_client_applies_the_same_death_line_and_a_joiner_gets_it(self):
        lua, K_ = core()
        lua.execute('''
          logs={};entries={}
          C={}
          for k=1,3 do
            logs[k]={};entries[k]={}
            C[k]=X4LAN_CHAT_CORE.section{slot=k,clients=3,log=function(t) table.insert(logs[k],t) end,
              on_entry=function(e) table.insert(entries[k],e) end}
          end
          C[1].names={'Vex','Lior','Orin'};C[2].names={'Vex','Lior','Orin'};C[3].names={'Vex','Lior','Orin'}
          for k=1,3 do
            C[k].event(700,'died',2,{code='ship',who='M',of='Xenon',lost=false})
            C[k].event(900,'died',1,{code='player',by=3,lost=false})
            C[k].event(950,'died',3,{code='tide',who='the Tide',lost=false})
            C[k].event(990,'died',3,{code='nonsense'})
            C[k].event(991,'died',9,{code='died'})
          end''')
        g = lua.globals()
        rows = [[r for r in items(g.logs[k]) if r.startswith('CHAT_EVENT')] for k in (1, 2, 3)]
        self.assertEqual(rows[0], rows[1])
        self.assertEqual(rows[0], rows[2])
        self.assertEqual(rows[0], [
            'CHAT_EVENT tick=700 kind=died slot=2 name=Lior cause=ship by=0 lost=false text=Lior%20was%20killed%20by%20M%20of%20Xenon',
            'CHAT_EVENT tick=900 kind=died slot=1 name=Vex cause=player by=3 lost=false text=Vex%20was%20killed%20by%20Orin',
            'CHAT_EVENT tick=950 kind=died slot=3 name=Orin cause=tide by=0 lost=false text=Orin%20was%20killed%20by%20the%20Tide'])
        self.assertTrue(any('CHAT_ERROR death cause slot=3' in r for r in items(g.logs[1])))
        texts = [lua.eval(f'C[{k}].state_text()') for k in (1, 2, 3)]
        self.assertEqual(len(set(texts)), 1)
        history = [{'tick': 700, 'slot': 2, 'kind': 'died', 'name': 'Lior', 'death': {'code': 'ship', 'who': 'M', 'of': 'Xenon', 'lost': False}},
                   {'tick': 900, 'slot': 1, 'kind': 'died', 'name': 'Vex', 'death': {'code': 'player', 'by': 3, 'lost': False}},
                   {'tick': 950, 'slot': 3, 'kind': 'died', 'name': 'Orin', 'death': {'code': 'tide', 'who': 'the Tide', 'lost': False}}]
        self.assertEqual(texts[0], ref.history_text(history, {1: 'Vex', 2: 'Lior', 3: 'Orin'}, 3))
        self.assertTrue(all(32 <= ord(c) <= 126 for c in texts[0]))
        lua.execute(f"J=X4LAN_CHAT_CORE.section{{slot=3,clients=3,log=function() end}};J.restore_text('{texts[0]}')")
        self.assertEqual(lua.eval('#J.history'), 3)
        self.assertEqual(lua.eval('J.history[1].death.who'), 'M')
        self.assertEqual(lua.eval('J.history[2].death.by'), 3)
        self.assertEqual(lua.eval("X4LAN_CHAT_CORE.death_plain(X4LAN_CHAT_CORE.death_line(J.history[3].death,J.history[3].name))"),
                         'Orin was killed by the Tide')
        # a broken death entry refuses the whole history (the joiner plays on without it)
        broken = ref.history_text([{'tick': 1, 'slot': 1, 'kind': 'died', 'name': 'Vex', 'death': {'code': 'ship', 'lost': False}}], {}, 3)
        broken = broken.replace(ref.death_text({'code': 'ship', 'lost': False}).encode().hex(), 'boom|||||die'.encode().hex())
        self.assertIsNone(lua.eval(f"(X4LAN_CHAT_CORE.history_read('{broken}'))"))


class DeathX4(FakeX4):
    """FakeX4 with a gate that knows the slots' ships and their kills, and X4's queries of names and classes."""

    def __init__(self, testcase, slot=1, clients=3, cfg=None):
        super().__init__(testcase, slot=slot, cfg=cfg)
        self.run(f'''
          X4LAN_CHAT.clients={clients}
          ships={{}};causes={{}};world={{}};classes={{}};contexts={{}};texts={{['30251:1']='The Tide'}}
          for k=1,8 do ships[k]=1000+k end
          gate.pilot_ship=function(k) return ships[k],'0' end
          gate.pilot_death_cause=function(k)
            local c=causes[k]
            if not c then return nil end
            return c.tick,c.method,c.killer,c.ship,c.count or 1,c.dead or 0
          end
          ConvertStringToLuaID=function(s) return 'id:'..s end
          ConvertIDTo64Bit=function(id) return tonumber((tostring(id):gsub('^id:',''))) end
          IsValidComponent=function(id) local n=tonumber((tostring(id):gsub('^id:',''))) return world[n]~=nil end
          GetComponentData=function(id,...)
            local n=tonumber((tostring(id):gsub('^id:','')))
            local o=world[n] or {{}}
            local out={{}}
            for i,key in ipairs({{...}}) do out[i]=o[key] end
            return unpack(out,1,select('#',...))
          end
          ReadText=function(page,id) return texts[page..':'..id] end
          factions={{xenon={{shortname='XEN',name='Xenon'}}}}
          GetFactionData=function(f,key) return factions[f] and factions[f][key] end
          X4LAN_CHAT.ffi={{new=function(_,v) return v end,C={{
            GetContextByClass=function(n,class,self) local c=contexts[n] return c and c[class] or 0 end,
            IsComponentClass=function(n,class) return classes[n]==class end}}}}
          function put_ship(k,sector)
            world[1000+k]={{name='Ship '..k,ownername='Player',sectorid='id:'..(5000+k)}}
            world[5000+k]={{macro=sector,name=sector=='cluster_500_sector001_macro' and 'Avarice I' or 'Windfall I'}}
          end
          for k=1,8 do put_ship(k,'cluster_501_sector001_macro') end
        ''')

    def tick(self, tick, events=None):
        self.g.death_events = events
        self.run(f'X4LAN_CHAT.death_frame({tick},death_events)')

    def died_rows(self):
        return [line.split('NATIVE_GATE ')[1] for line in self.logs() if 'CHAT_EVENT' in line and 'kind=died' in line]

    def fact_rows(self):
        return [line.split('NATIVE_GATE ')[1] for line in self.logs() if 'CHAT_DEATH ' in line]

    def last_line(self):
        return self.lua.eval('X4LAN_CHAT.lines[#X4LAN_CHAT.lines]')

    def segments(self):
        line = self.last_line()
        # a slot's name colour is the players' palette entry ({name=, r=, g=, b=}): compared by its name
        return [(s[1], s[2] if isinstance(s[2], str) else s[2]['name']) for s in items(line.segments)]


class HudTests(unittest.TestCase):
    def test_a_xenon_kill_seen_before_the_death_pass(self):
        x = DeathX4(self)
        x.run("names={'Vex','Lior','Orin'} for k=1,3 do section.names[k]=names[k] end")
        x.tick(600)                                                     # the sectors noted
        x.run('''world[7001]={name='XEN M',ownername='Xenon',owner='xenon'}; contexts[7001]={defensible=7001}
                 causes[2]={tick=699,method=8,killer=7001,ship=1002,dead=1002}''')
        x.tick(700, 'die:2,suit:2')
        self.assertEqual(x.died_rows(), ['CHAT_EVENT tick=700 kind=died slot=2 name=Lior cause=ship by=0 lost=false '
                                         'text=Lior%20was%20killed%20by%20Xenon%20M'])
        self.assertEqual(x.segments(), [('Lior', 'violet'), (' was killed by ', 'text_lowlight'), ('Xenon M', 'text_normal')])
        facts = x.fact_rows()[0]
        self.assertRegex(facts, r'^CHAT_DEATH tick=700 slot=2 died=700 lost=false method=8 killer=7001 cause_tick=699 ship=1002 '
                                r'kind=known by=- self=false at=cluster_501_sector001_macro tide=false code=ship$')
        x.update()
        self.assertEqual(x.plain()[-1], 'Lior was killed by Xenon M')
        # a killer without a known short name keeps its owner after it
        x.run("world[7002]={name='Nova',ownername='Argon Federation',owner='argon'}; causes[3]={tick=799,method=8,killer=7002,ship=1003,dead=1003}")
        x.tick(800, 'die:3')
        self.assertTrue(x.died_rows()[-1].endswith('text=Orin%20was%20killed%20by%20Nova%20of%20Argon%20Federation'))
        self.assertEqual(x.M.shown, 'hud')

    def test_a_turret_of_another_player_and_a_kill_event_after_the_pass(self):
        x = DeathX4(self, slot=2)
        x.run("names={'Vex','Lior','Orin'} for k=1,3 do section.names[k]=names[k] end")
        # slot 1's turret 7100 on its ship 1001 kills slot 3; X4's KillEvent comes two ticks after the pass saw the death
        x.run("world[7100]={name='Turret',ownername='Player'}; contexts[7100]={defensible=1001}; causes[3]={tick=300,method=8,killer=9,ship=1003,dead=1003}")
        x.tick(800, 'die:3')
        self.assertEqual(x.died_rows(), [])                               # a kill of 500 ticks ago is not this death's
        x.tick(801)
        x.run("causes[3]={tick=802,method=10,killer=7100,ship=1003,dead=1003}")
        x.tick(802)
        self.assertEqual(x.died_rows(), ['CHAT_EVENT tick=802 kind=died slot=3 name=Orin cause=player by=1 lost=false '
                                         'text=Orin%20was%20killed%20by%20Vex'])
        self.assertEqual(x.segments()[-1], ('Vex', 'lime'))           # the killer in its slot's colour
        self.assertEqual(x.segments()[0], ('Orin', 'rose'))

    def test_no_kill_event_a_stale_one_and_a_gone_killer(self):
        x = DeathX4(self)
        # no cause at all: 'died' after DEATH_WAIT ticks, at the same tick on every client
        x.tick(100, 'die:1')
        for t in range(101, 100 + x.M.DEATH_WAIT):
            x.tick(t)
        self.assertEqual(x.died_rows(), [])
        x.tick(100 + x.M.DEATH_WAIT)
        self.assertEqual(x.died_rows()[-1], 'CHAT_EVENT tick=110 kind=died slot=1 name=Player%201 cause=died by=0 lost=false '
                                            'text=Player%201%20died')
        # a recent kill of the slot's earlier ship (another runtime ID than the one it died with) is not this death's
        x.run("causes[2]={tick=395,method=8,killer=7001,ship=999,dead=1002}")
        x.tick(400, 'die:2')
        x.tick(410)
        self.assertIn('cause=died', x.died_rows()[-1])
        # the killer had an ID but is gone by now
        x.run("causes[3]={tick=499,method=8,killer=7777,ship=1003,dead=1003}")
        x.tick(500, 'die:3')
        self.assertEqual(x.died_rows()[-1], 'CHAT_EVENT tick=500 kind=died slot=3 name=Player%203 cause=killed by=0 lost=false '
                                            'text=Player%203%20was%20killed')

    def test_the_tide_in_avarice_and_a_hazard_elsewhere(self):
        x = DeathX4(self)
        x.run("put_ship(2,'cluster_500_sector001_macro')")
        x.tick(3000)
        x.run("causes[2]={tick=3100,method=6,killer=0,ship=1002,dead=1002}")
        x.tick(3101, 'die:2')
        self.assertTrue(x.died_rows()[-1].endswith('cause=tide by=0 lost=false text=Player%202%20was%20killed%20by%20the%20Tide'))
        self.assertIn('tide=true', x.fact_rows()[-1])
        # the region itself as X4's killer (a part of space): still the Tide
        x.run("world[8800]={name='region'}; classes[8800]='region'; causes[2]={tick=3200,method=6,killer=8800,ship=1002,dead=1002}")
        x.tick(3201, 'die:2')
        self.assertIn('cause=tide', x.died_rows()[-1])
        # X4's own killer of a region's damage (live 27 Nov): the sector it lies in; it decides the place over the noted one
        x.run('''world[8801]={name='Avarice IV',macro='cluster_500_sector003_macro',ownername='Riptide Rakers'}; classes[8801]='sector'
                 put_ship(1,'cluster_101_sector001_macro'); causes[1]={tick=3250,method=6,killer=8801,ship=1001,dead=1001}''')
        x.tick(3251, 'die:1')
        self.assertIn('cause=tide', x.died_rows()[-1])
        self.assertIn('kind=env', x.fact_rows()[-1])
        self.assertIn('at=cluster_500_sector003_macro', x.fact_rows()[-1])
        x.run('''world[8802]={name='The Void',macro='cluster_27_sector001_macro'}; classes[8802]='sector'
                 causes[3]={tick=3260,method=6,killer=8802,ship=1003,dead=1003}''')
        x.tick(3261, 'die:3')
        self.assertTrue(x.died_rows()[-1].endswith('text=Player%203%20was%20killed%20by%20a%20hazard%20in%20The%20Void'))
        # the same damage in another sector: a hazard there
        x.run("causes[1]={tick=3300,method=6,killer=0,ship=1001,dead=1001}")
        x.tick(3301, 'die:1')
        self.assertTrue(x.died_rows()[-1].endswith('text=Player%201%20was%20killed%20by%20a%20hazard%20in%20Windfall%20I'))

    def test_a_lost_ship_self_destruct_and_every_slot(self):
        x = DeathX4(self, clients=8)
        x.run("for k=1,8 do section.names[k]='P'..k end; section.clients=8")
        x.tick(30)
        x.run("world[7001]={name='K',ownername='Xenon'}; causes[4]={tick=59,method=10,killer=7001,ship=1004,dead=1004}")
        x.tick(60, 'lost:4')
        self.assertTrue(x.died_rows()[-1].endswith("text=P4%27s%20ship%20was%20destroyed%20by%20K%20of%20Xenon"))
        self.assertIn('lost=true', x.died_rows()[-1])
        x.run("causes[5]={tick=70,method=14,killer=1005,ship=1005,dead=1005}")
        x.tick(70, 'die:5')
        self.assertTrue(x.died_rows()[-1].endswith('text=P5%20was%20destroyed%20with%20their%20ship'))
        # every slot 1..8 at once; slot 8 killed by slot 7's ship
        x.run("for k=1,8 do causes[k]={tick=100,method=8,killer=1000+(k%8)+1,ship=1000+k,dead=1000+k} end")
        x.run("for k=1,8 do world[1000+k].name='Ship '..k end")
        x.tick(100, ','.join('die:%d' % k for k in range(1, 9)))
        rows = x.died_rows()[-8:]
        self.assertEqual([re.search(r'slot=(\d)', r).group(1) for r in rows], [str(k) for k in range(1, 9)])
        self.assertEqual([re.search(r'text=(\S*)', r).group(1) for r in rows],
                         ['P%d%%20was%%20killed%%20by%%20P%d' % (k, k % 8 + 1) for k in range(1, 9)])

    def test_off_and_without_the_gate_function(self):
        x = DeathX4(self, cfg={'native_gate_tick_hz': 30, 'native_gate_chat': {'hint': False, 'deaths': False}})
        x.tick(100, 'die:1')
        x.tick(200)
        self.assertEqual(x.died_rows(), [])
        self.assertTrue(any('deaths=false' in line for line in x.logs()))
        y = DeathX4(self)
        y.run('gate.pilot_death_cause=nil')
        y.tick(100, 'die:2')
        y.tick(110)
        self.assertIn('cause=died', y.died_rows()[-1])
        # an error in X4's queries never stops anything: a row, and the line still comes
        z = DeathX4(self)
        z.run("GetComponentData=function() error('boom') end; causes[1]={tick=99,method=8,killer=1002,ship=1001,dead=1001}")
        z.tick(100, 'die:1')
        self.assertEqual(len(z.died_rows()), 1)
        self.assertIn('cause=player by=2', z.died_rows()[0])

    def test_suffocation_and_respawn_death_lines(self):
        # Spacesuit oxygen exhaustion (method=15) prints "<Name> ran out of air"; /respawn (die:k,respawn:k)
        # suppresses the duplicate "died" line because the 'respawn' chat line already announced it.
        x = DeathX4(self)
        x.run("section.names[2]='Mira'; causes[2]={tick=200,method=15,killer=0,ship=2002,dead=2002}")
        x.tick(200, 'die:2')
        self.assertEqual(len(x.died_rows()), 1)
        self.assertIn('cause=air', x.died_rows()[0])
        self.assertTrue(x.died_rows()[0].endswith('text=Mira%20ran%20out%20of%20air'))
        # /respawn emits die:2,respawn:2 -> no duplicate died line even after DEATH_WAIT ticks.
        x.tick(250, 'die:2,respawn:2,create:2')
        for t in range(251, 270):
            x.tick(t)
        self.assertEqual(len(x.died_rows()), 1)


class WiringTests(unittest.TestCase):
    def test_the_probe_hands_every_tick_and_its_events_to_the_chat(self):
        body = PROBE[PROBE.index('local function death_frame(tick)'):PROBE.index('pilot_view.death_arm,pilot_view.death_frame=')]
        self.assertIn('pcall(X4LAN_CHAT.death_frame,tick,events)', body)
        self.assertLess(body.index('local events=gate.pilot_death_frame()'), body.index('X4LAN_CHAT.death_frame'))

    def test_the_gate_notes_the_cause_in_every_ship_kill_event_and_exports_it(self):
        death = (GATE / 'determinism/random/death.h').read_text(encoding='utf-8')
        listener = death[death.index('static void death_listener('):]
        self.assertIn(code('pdeath_cause_note(self,source,reason,killer);'), code(listener[:listener.index('death_fn original')]))
        gate = module(GATE / 'core/gate.c')
        self.assertIn('METHOD(pilot_death_cause);', gate)
        lua = module(GATE / 'core/gate.c', lua=True)  # the unit with its Lua files, wherever they live
        self.assertIn('static int lua_pilot_death_cause(lua_State *L)', lua)
        self.assertIn('test_pdeath_cause();', (GATE / 'core/tests/test_gate.c').read_text(encoding='utf-8'))

    def test_chat_log_writes_a_death_line_once(self):
        with tempfile.TemporaryDirectory() as d:
            log = chatlog.ChatLog(d, clock=lambda: 'T')
            row = ('[X4LAN] NATIVE_GATE CHAT_EVENT tick=700 kind=died slot=2 name=Lior cause=ship by=0 lost=false '
                   'text=Lior%20was%20killed%20by%20M%20of%20Xenon')
            self.assertEqual(log.line(1, row), 'T  tick 700  Lior was killed by M of Xenon (player 2)')
            self.assertIsNone(log.line(2, row))
            self.assertEqual(log.line(2, row.replace('kind=died', 'kind=joined').replace(' cause=ship by=0 lost=false text=Lior%20was%20killed%20by%20M%20of%20Xenon', '')),
                             'T  tick 700  Lior (player 2) joined the game.')

    def test_the_test_ops_hostile_without_a_name_and_the_tide(self):
        self.assertIn("if type(e[4])=='string' and e[4]~='' then t.a=e[4] end", REPLAY)
        self.assertIn("elseif op=='tide' then call=function() tools.env.AddUITriggeredEvent('X4LAN_UiReplay','Tide',{});return 'lua' end", REPLAY)
        self.assertIn('tide=true}', REPLAY)       # a canonical fixture
        self.assertIn('<cue name="Tide" instantiate="true" namespace="this">', REPLAY_MD)
        self.assertIn('<find_cluster name="$cluster" macro="macro.cluster_500_macro"/>', REPLAY_MD)
        self.assertIn('<do_if value="$p.$a?">', REPLAY_MD)
        self.assertNotIn('.[$p.$a, ', REPLAY_MD)   # the rows read a missing name as null


class ReleaseCheckTests(unittest.TestCase):
    def setUp(self):
        import release_check
        self.rc = release_check

    def test_the_plan_holds_the_same_fixtures_for_every_player(self):
        rc = self.rc
        plans = [rc.death_plan(k, 2) for k in (1, 2)]
        fixtures = [[e for e in p if e[1] in ('hostile', 'hull_set', 'tide')] for p in plans]
        self.assertEqual(fixtures[0], fixtures[1])
        self.assertEqual([e[1] for e in fixtures[0]], ['tide', 'hostile', 'hull_set', 'hostile', 'hull_set', 'hostile', 'hull_set'])
        tide = fixtures[0][5]
        self.assertEqual((tide[0], tide[2], tide[7], tide[9]), (3000, 2, 0, 'cluster_500_sector001_macro'))
        # the wave about 3500 ticks after the op: player 2 is in Avarice I by then, and alive after its first death
        self.assertLess(tide[0] + 120, rc.DEATH_TIDE + 3400)
        text = rc.lua(plans)
        self.assertIn("{300,'hostile',2,'','xenon','ship_xen_s_fighter_02_a_macro',1500,3,nil,'cluster_503_sector001_macro'}", text)
        self.assertIn("{180,'chat_name','hex:4c696f72'}", text)
        lua = LuaRuntime()
        self.assertEqual(lua.eval(text)[2][4][10], 'cluster_503_sector001_macro')   # the nil keeps WARP at its place

    def test_the_verdict_from_rows(self):
        rc = self.rc

        def log(lines):
            return [f'[=ERROR=] 1.0 [X4LAN] NATIVE_GATE {line}' for line in lines]
        lines = ['CHAT_EVENT tick=700 kind=died slot=2 name=Lior cause=ship by=0 lost=false text=Lior%20was%20killed%20by%20Xenon%20M',
                 'CHAT_DEATH tick=700 slot=2 died=700 lost=false method=8 killer=7001 cause_tick=699 ship=1002',
                 'CHAT_EVENT tick=1900 kind=died slot=1 name=Vex cause=ship by=0 lost=false text=Vex%20was%20killed%20by%20M%20of%20Xenon',
                 'CHAT_EVENT tick=4700 kind=died slot=2 name=Lior cause=tide by=0 lost=false text=Lior%20was%20killed%20by%20the%20Tide']
        with tempfile.TemporaryDirectory() as d:
            run = Path(d)
            for k in (1, 2):
                (run / f'client{k}').mkdir()
                (run / f'client{k}' / 'x.log').write_text('\n'.join(log(lines)) + '\n', encoding='utf-8')
            (run / 'chat.log').write_text('T  tick 700  Lior was killed by Xenon M (player 2)\nT  tick 1900  Vex was killed by M of Xenon '
                                          '(player 1)\nT  tick 4700  Lior was killed by the Tide (player 2)\n', encoding='utf-8')
            logs = {k: run / f'client{k}' / 'x.log' for k in (1, 2)}
            report = rc.Report('t')
            rc.death_verdict(report, logs, run)
            text = report.text()
            self.assertIn('the same death lines everywhere', text)
            for name in ('player 2: killed by an enemy ship (Xenon)', 'player 1: killed by an enemy ship (Xenon)', 'player 2: killed by the Tide',
                         'chat.log has the death lines'):
                self.assertRegex(text, r'PASS[^\n]*' + re.escape(name), text)
            # client 2 without the Tide line: differ, and the Tide check fails on client 1's lines only if missing there
            (run / 'client2' / 'x.log').write_text('\n'.join(log(lines[:3])) + '\n', encoding='utf-8')
            report = rc.Report('t')
            rc.death_verdict(report, logs, run)
            self.assertRegex(report.text(), r'FAIL[^\n]*the same death lines everywhere')

    def test_the_lock_waits_while_the_latest_showcase_note_says_priority(self):
        rc = self.rc
        with tempfile.TemporaryDirectory() as d:
            root = Path(d)
            (root / 'PROFILES.txt').write_text('rules\nUPDATE 1: showcase PRIORITY for ONE turn\nUPDATE 2: showcase 4-client turn DONE.\n',
                                               encoding='utf-8')
            locks = rc.Locks('X4-Multiplayer-deathmsg', 'death', root=root)
            self.assertIsNone(locks.showcase_priority())
            held, _ = locks.try_acquire('two')
            self.assertEqual(sorted(held), ['x4-a', 'x4-b'])
            locks.done()
            with open(root / 'PROFILES.txt', 'a', encoding='utf-8') as f:
                f.write('UPDATE 3: showcase PRIORITY again for ONE 4-client turn: NO other X4 starts\nUPDATE 4: the pipeline run goes next\n')
            held, why = locks.try_acquire('two')
            self.assertIsNone(held)
            self.assertIn('showcase priority', why)
            self.assertFalse((root / 'x4-a').exists())


if __name__ == '__main__':
    unittest.main()
