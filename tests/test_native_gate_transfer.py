"""Transfers between players (own companies): tools/dev/native_gate_transfer_core.lua under LuaJIT (requests, the stamp at
the apply in both session modes, MD's result, the counters and status row, the notices, the giver's confirm), and the
mirrors: the replay core's screen, the MD script's screen / control / result event against the Lua, the default stack's
files and its default. A synthetic test: the game's own behaviour is proven only by a live run."""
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

CORE = (DEV/'native_gate_transfer_core.lua').read_text(encoding='utf-8')
GLUE = (DEV/'native_gate_transfer.lua').read_text(encoding='utf-8')
MD = DEV/'native_gate_transfer.xml'
REPLAY = (DEV/'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')


def lua():
    rt = LuaRuntime(unpack_returned_tuples=True)
    rt.execute(CORE)
    return rt, rt.globals().X4LAN_TRANSFER_CORE


FACTIONS = '''return {mode='factions',slots={{faction='player'},{faction='x4lan_player2'},{faction='x4lan_player2'},{faction='x4lan_player4'}}}'''


class Requests(unittest.TestCase):
    def test_money(self):
        rt, K = lua()
        r = K.money_request(2, 1234567)
        self.assertEqual((r.kind, r.to, r.mega, r.units), ('money', 2, 1, 234567))
        self.assertEqual(K.credits(r), 1234567)
        for bad in (0, -5, 1.5, 1e12 + 1):
            self.assertEqual(K.money_request(2, bad)[1], 'credits')
        self.assertEqual(K.money_request(0, 5)[1], 'receiver')
        self.assertEqual(K.credits(K.money_request(3, 1e12)), 1e12)

    def test_ship(self):
        rt, K = lua()
        self.assertEqual(K.ship_request('id', 2).kind, 'ship')
        self.assertEqual(K.ship_request(None, 2)[1], 'ship')
        self.assertEqual(K.ship_request(0, 2)[1], 'ship')
        self.assertEqual(K.ship_request('id', 17)[1], 'receiver')


PEOPLE = "return {{name='Ana Bel',role='service'},{name='Cor Dun',role='marine'}}"


class Crew(unittest.TestCase):
    def setUp(self):
        self.rt, self.K = lua()
        self.plan = self.rt.execute(FACTIONS)
        self.present = self.rt.eval('function(k) return k<=4 end')

    def test_request_travels_flat(self):
        K = self.K
        r = K.crew_request('src', 'dst', 2, self.rt.execute(PEOPLE))
        self.assertEqual((r.kind, r.to, r.ship, r.target, r.n), ('crew', 2, 'src', 'dst', 2))
        self.assertEqual((r.name1, r.role1, r.name2, r.role2), ('Ana Bel', 'service', 'Cor Dun', 'marine'))
        people = K.crew_people(r)
        self.assertEqual((people[2].name, people[2].role), ('Cor Dun', 'marine'))

    def test_request_refusals(self):
        K, rt = self.K, self.rt
        people = rt.execute(PEOPLE)
        self.assertEqual(K.crew_request('src', 'dst', 0, people)[1], 'receiver')
        self.assertEqual(K.crew_request(None, 'dst', 2, people)[1], 'ship')
        self.assertEqual(K.crew_request('src', 'src', 2, people)[1], 'target')
        self.assertEqual(K.crew_request('src', 'dst', 2, rt.execute('return {}'))[1], 'person')
        # the captain / pilot and other roles never travel
        self.assertEqual(K.crew_request('src', 'dst', 2, rt.execute("return {{name='X',role='captain'}}"))[1], 'person')
        many = rt.execute("local t={} for i=1,41 do t[i]={name='N'..i,role='service'} end return t")
        self.assertEqual(K.crew_request('src', 'dst', 2, many)[1], 'person')

    def test_stamped(self):
        K, rt = self.K, self.rt
        out = K.stamp(1, K.crew_request('src', 'dst', 2, rt.execute(PEOPLE)), self.plan, self.present)
        self.assertEqual((out.kind, out.giver, out.receiver, out.ship, out.target, out.n), ('crew', 'player', 'x4lan_player2', 'src', 'dst', 2))
        self.assertEqual((out.name2, out.role2), ('Cor Dun', 'marine'))
        # a forged request: a third person beyond n, a bad role, no target
        bad = rt.execute("return {kind='crew',to=2,ship='s',target='d',n=2,name1='A',role1='service',name2='B',role2='captain'}")
        self.assertEqual(K.stamp(1, bad, self.plan, self.present)[1], 'person')
        bad = rt.execute("return {kind='crew',to=2,ship='s',n=1,name1='A',role1='service'}")
        self.assertEqual(K.stamp(1, bad, self.plan, self.present)[1], 'target')
        extra = rt.execute("return {kind='crew',to=2,ship='s',target='d',n=1,name1='A',role1='service',name2='B',role2='marine',giver='x'}")
        out = K.stamp(1, extra, self.plan, self.present)
        self.assertEqual((out.n, out.name2, out.giver), (1, None, 'player'))
        # coop: refused like every kind
        coop = rt.execute("return {mode='coop'}")
        self.assertEqual(K.stamp(1, K.crew_request('src', 'dst', 2, rt.execute(PEOPLE)), coop, self.present)[1], 'coop')

    def test_one_person_fits_one_event(self):
        """tr2a-pre (18 Dec): a request with two people was refused by the native gate (lua_global too_long); one person
        with the longest allowed name and both ships fits one event of the real codec (the capture adds one byte)."""
        K, rt = self.K, self.rt
        rt.execute(REPLAY)
        R = rt.globals().X4LAN_UI_REPLAY_CORE
        ctx = rt.eval("{ref=function(v) return string.rep('ab',12) end, resolve=function(h) return 'galaxy' end}")
        ship, target = rt.eval('newproxy(false)'), rt.eval('newproxy(false)')

        def size(people):
            r = K.crew_request(ship, target, 8, rt.table_from([rt.table_from(p) for p in people]))
            hexed = R.encode_call(rt.table_from([K.SCREEN, K.CONTROL, r]), 3, ctx, 1000)
            hexed, why = hexed if isinstance(hexed, tuple) else (hexed, None)
            self.assertIsNotNone(hexed, why)
            return len(hexed) // 2 + 1
        longest = {'name': 'N' * K.NAME_MAX, 'role': 'service'}
        self.assertLessEqual(size([longest]), R.EVENT_FIT)     # the longest event a client queues (UIREP_EVENT_FIT)
        self.assertGreater(size([longest, dict(longest, role='marine')]), R.EVENT_FIT)
        self.assertEqual(K.crew_request(ship, target, 2, rt.table_from([rt.table_from(dict(longest, name='N' * (K.NAME_MAX + 1)))]))[1], 'person')

    def test_notice(self):
        K, rt = self.K, self.rt
        name_of = rt.eval("function(k) return 'P'..k end")
        res = K.parse_result('crew|applied|1|2|0|2 crew to Wren (ABC-123)')
        self.assertEqual(K.notice(res, 1, name_of), 'You gave 2 crew to Wren (ABC-123) to P2.')
        self.assertEqual(K.notice(res, 2, name_of), 'P1 gave you 2 crew to Wren (ABC-123).')
        res = K.parse_result('crew|refused_range|1|2|0|crew to Wren (ABC-123)')
        self.assertIn('docked at the same station', K.notice(res, 1, name_of))

    def test_md_crew_branch(self):
        text = MD.read_text(encoding='utf-8')
        self.assertIn("$a.$kind == 'crew'", text)
        self.assertIn('<transfer_people object="$dst" otherobject="$src"', text)
        self.assertIn('entityrole.service', text)
        self.assertIn('entityrole.marine', text)
        for key in ('$name', '$role'):
            self.assertIn("@$a.{'%s' + $i}" % key, text)

    def test_glue_hooks(self):
        self.assertIn("menu.name=='MapMenu'", GLUE)
        self.assertIn('menu.performCrewExchange=function(checkonly', GLUE)
        self.assertIn('menu.buttonCrewTransfer(sel)', GLUE)


class Stamp(unittest.TestCase):
    def setUp(self):
        self.rt, self.K = lua()
        self.plan = self.rt.execute(FACTIONS)
        self.present = self.rt.eval('function(k) return k<=4 end')

    def stamp(self, slot, r, plan=None, present=None):
        return self.K.stamp(slot, r, self.plan if plan is None else plan, present or self.present)

    def test_coop_refused(self):
        coop = self.rt.execute("return {mode='coop',slots={{faction='player'},{faction='player'}}}")
        self.assertEqual(self.stamp(1, self.K.money_request(2, 5), plan=coop)[1], 'coop')
        self.assertEqual(self.K.stamp(1, self.K.money_request(2, 5), None, self.present)[1], 'coop')
        self.assertIsNone(self.K.company(coop, 1))

    def test_companies(self):
        K = self.K
        self.assertEqual(K.company(self.plan, 1), 'player')
        self.assertEqual(K.company(self.plan, 3), 'x4lan_player2')   # a member of slot 2's company
        self.assertEqual(K.company(self.plan, 6), 'x4lan_player6')   # a joiner: its own new company

    def test_companies_as_the_windows_name_them(self):
        seen = lambda me, k: self.K.company_seen(self.plan, me, k)
        self.assertEqual([seen(1, k) for k in (1, 2, 3, 4)], ['player', 'x4lan_player2', 'x4lan_player2', 'x4lan_player4'])
        self.assertEqual([seen(4, k) for k in (1, 2, 3, 4)], ['x4lan_player4', 'x4lan_player2', 'x4lan_player2', 'player'])
        self.assertEqual([seen(3, k) for k in (1, 2, 3, 4)], ['x4lan_player2', 'player', 'player', 'x4lan_player4'])
        coop = self.rt.execute("return {mode='coop',slots={{faction='player'},{faction='player'}}}")
        self.assertIsNone(self.K.company_seen(coop, 1, 2))

    def test_money_stamped_from_the_plan(self):
        r = self.K.money_request(4, 2500000)
        r.giver, r.receiver, r['from'] = 'x4lan_player4', 'player', 4   # the sender's word: never read
        out = self.stamp(1, r)
        self.assertEqual((out['from'], out.to, out.giver, out.receiver, out.mega, out.units),
                         (1, 4, 'player', 'x4lan_player4', 2, 500000))

    def test_ship_stamped(self):
        out = self.stamp(2, self.K.ship_request('ship', 1))
        self.assertEqual((out.kind, out.ship, out.giver, out.receiver), ('ship', 'ship', 'x4lan_player2', 'player'))
        self.assertEqual(out.mega + out.units, 0)

    def test_the_players_own_ships_go_along(self):
        ship_of = self.rt.eval("function(k) if k==1 then return 'one' elseif k==2 then return 'suit','left' elseif k==16 then return 'last' end end")
        out = self.stamp(2, self.K.ship_request('ship', 1))
        self.K.own_ships(out, ship_of)
        self.assertEqual([out['own%d' % n] for n in range(1, 6)], ['one', 'suit', 'left', 'last', None])
        out = self.stamp(2, self.K.ship_request('ship', 1))
        # native_gate_transfer_last: not the one a player on foot flew last; a seated player's, and the way home, still
        self.K.own_ships(out, ship_of, True, self.rt.eval('function(k) return k~=16 end'))
        self.assertEqual([out['own%d' % n] for n in range(1, 4)], ['left', 'last', None])
        # MD looks at every one of them
        self.assertEqual(re.findall(r'<do_all exact="(\d+)" counter="\$k">', MD.read_text(encoding='utf-8')), [str(self.K.OWN_SHIPS)] * 2)

    def test_refusals(self):
        K = self.K
        self.assertEqual(self.stamp(2, K.money_request(2, 5))[1], 'self')
        self.assertEqual(self.stamp(2, K.money_request(3, 5))[1], 'same_company')
        self.assertEqual(self.stamp(1, K.money_request(5, 5))[1], 'receiver')
        self.assertEqual(self.stamp(1, self.rt.execute("return {kind='land',to=2}"))[1], 'request')
        self.assertEqual(self.stamp(1, 'text')[1], 'request')
        self.assertEqual(self.stamp(1, self.rt.execute("return {kind='money',to=2,mega=0,units=0}"))[1], 'credits')
        self.assertEqual(self.stamp(1, self.rt.execute("return {kind='ship',to=2}"))[1], 'ship')


class Results(unittest.TestCase):
    def test_parse_count_status(self):
        rt, K = lua()
        res = K.parse_result('ship|applied|1|2|0|Hermes (ABC-123)')
        self.assertEqual((res.kind, res.result, res['from'], res.to, res.label), ('ship', 'applied', 1, 2, 'Hermes (ABC-123)'))
        self.assertIsNone(K.parse_result('junk'))
        S = K.state()
        self.assertEqual(K.status(S), 'TRANSFER given=0 refused=0')
        for result in ('applied', 'refused_player_aboard', 'refused_balance', 'refused_balance', 'refused_zzz', 'applied'):
            K.count(S, result)
        self.assertEqual(K.status(S), 'TRANSFER given=2 refused=balance:2,player_aboard:1,zzz:1')

    def test_notices(self):
        rt, K = lua()
        name = rt.eval("function(k) return 'P'..k end")
        money = K.parse_result('money|applied|1|2|1234567|')
        self.assertEqual(K.notice(money, 1, name), 'You gave 1,234,567 Cr to P2.')
        self.assertEqual(K.notice(money, 2, name), 'P1 gave you 1,234,567 Cr.')
        self.assertIsNone(K.notice(money, 3, name))
        ship = K.parse_result('ship|refused_player_aboard|2|1|0|Hermes (ABC-123)')
        self.assertEqual(K.notice(ship, 2, name),
                         'Not given (Hermes (ABC-123) to P1): a player is aboard (or docked aboard) it: leave it first.')
        self.assertIsNone(K.notice(ship, 1, name))   # a refusal is the giver's to read
        self.assertEqual(K.credits_text(100), '100 Cr')
        self.assertEqual(K.credits_text(1e12), '1,000,000,000,000 Cr')

    def test_confirm(self):
        rt, K = lua()
        pending = rt.eval('{}')
        self.assertFalse(K.confirm(pending, 'a', 10))
        self.assertTrue(K.confirm(pending, 'a', 20))
        self.assertFalse(K.confirm(pending, 'a', 21))       # used up: arms again
        self.assertFalse(K.confirm(pending, 'b', 22))       # another gift re-arms
        self.assertFalse(K.confirm(pending, 'b', 22 + K.CONFIRM_S + 1))   # too late: arms again
        self.assertTrue(K.confirm(pending, 'b', 22 + K.CONFIRM_S + 2))


class Mirrors(unittest.TestCase):
    def test_screen_and_md(self):
        rt, K = lua()
        self.assertIn(f"K.TRANSFER_SCREEN='{K.SCREEN}'", REPLAY)
        self.assertIn('X4LAN_TRANSFER.stamp(slot,args[3],X4LAN_TRANSFER.present)', REPLAY)
        root = ET.parse(MD).getroot()
        cond = root.find('.//cue[@name="Give"]/conditions/event_ui_triggered')
        self.assertEqual((cond.get('screen'), cond.get('control')), (f"'{K.SCREEN}'", f"'{K.CONTROL}'"))
        event = root.find('.//raise_lua_event').get('name')
        self.assertIn(event.strip("'"), GLUE)
        text = MD.read_text(encoding='utf-8')
        md_reasons = set(re.findall(r"'refused_(\w+)'", text))
        self.assertTrue(md_reasons <= set(K.REASONS.values()), md_reasons - set(K.REASONS.values()))
        self.assertTrue(set(K.REASONS.values()) <= set(K.WHY.keys()))
        self.assertIn('md.LIB_Generic.TransferShipOwnership', text)

    def test_default_stack(self):
        ui = defaults.UI_FILES
        self.assertLess(ui.index('ui/native_gate_transfer_core.lua'), ui.index('ui/native_gate_transfer.lua'))
        self.assertIn('md/native_gate_transfer.xml', defaults.MD_FILES)
        self.assertIn('native_gate_transfer', defaults.ON_KEYS)
        self.assertIn("cfg.native_gate_transfer~=true then return end", GLUE)


class Scenario(unittest.TestCase):
    """The action test 'give' (tools/dev/action_tests.py): its plan and its report on synthetic client rows."""

    def setUp(self):
        import action_tests
        self.at = action_tests
        self.give = action_tests.SCENARIOS['give']

    def client(self, steps, transfers):
        return {'steps': {name: [{'ok': True, 'text': text}] for name, text in steps.items()}, 'transfers': transfers}

    def checks(self, clients, mode='factions'):
        out = {}

        def check(name, ok, text):
            out.setdefault(name, []).append(bool(ok))
        check.note = lambda name, text: None
        self.give.report(check, clients, type('A', (), {'mode': mode})())
        return {name: all(v) for name, v in out.items()}

    def rows(self):
        return [('money', 1, 2, 'refused_balance', self.give.OVER), ('money', 1, 2, 'applied', self.give.CREDITS),
                ('ship', 1, 2, 'applied', 0), ('ship', 2, 1, 'applied', 0), ('ship', 1, 2, 'refused_player_aboard', 0)]

    def test_plan(self):
        plan = self.give.plan(None)
        self.assertEqual(len(plan), len(self.at.PLAYERS))
        ops = [step[2] for step in plan[0][0][3] if step[1] == 'op']
        self.assertIn('give_money', ops)
        self.assertIn('give_ship', ops)
        self.assertIn("native_gate_ui_replay_fleet={'%s'}" % self.give.SHIP, self.give.sets)

    def test_report(self):
        c1 = self.client({'company_start': 'money=10000 ships=3', 'company_money': 'money=9000 ships=3',
                          'company_given': 'money=9000 ships=2', 'company_back': 'money=9000 ships=3',
                          'given': 'state=ok owner=x4lan_player2', 'p1_order': '0'}, self.rows())
        c2 = self.client({'company_start': 'money=200 ships=1', 'company_got': 'money=1200 ships=2',
                          'company_end': 'money=1200 ships=1', 'look_ordered': 'orders=1/DockAndWait/active',
                          'got': 'state=ok owner=player', 'back': 'state=ok owner=x4lan_player2'}, self.rows())
        got = self.checks({1: c1, 2: c2})
        self.assertTrue(all(got.values()), got)
        c2['transfers'] = self.rows()[:2]
        got = self.checks({1: c1, 2: c2})
        self.assertFalse(got['alike'])
        self.assertFalse(self.checks({1: c1, 2: c2}, mode='coop')['mode'])
        c1b = self.client({'company_start': 'money=10000 ships=3', 'company_money': 'money=9000 ships=3',
                           'company_given': 'money=9000 ships=2', 'company_back': 'money=9000 ships=3',
                           'given': 'state=ok owner=x4lan_player2', 'p1_order': '1'}, self.rows())
        self.assertFalse(self.checks({1: c1b, 2: c2})['p1_refused'])   # the giver's order on the given ship ran: a fault


class ThreePlayers(Scenario):
    """The 'give' scenario with --clients 3: the gifts go to player 3 while player 2 watches."""

    def args(self):
        return type('A', (), {'mode': 'factions', 'clients': 3})()

    def test_plan_three(self):
        a = self.args()
        self.at.set_players(3)
        try:
            plan = self.give.plan(a)
        finally:
            self.at.set_players(2)
        self.assertEqual(len(plan), 3)
        steps = {k + 1: plan[k][0][3] for k in range(3)}
        self.assertIn(('money', 'op', 'give_money', 3, self.give.CREDITS), steps[1])
        self.assertIn(('money_over', 'op', 'give_money', 3, self.give.OVER), steps[1])
        self.assertIn(('give', 'op', 'give_ship', self.give.SHIP, 3), steps[1])
        self.assertIn(('give_back', 'op', 'give_ship', self.give.SHIP, 1), steps[3])
        self.assertFalse([s for s in steps[2] if s[1] == 'op' and s[2].startswith('give')])   # the onlooker never acts
        self.assertEqual(self.give.plan(None)[0][0][3][2], ('money_over', 'op', 'give_money', 2, self.give.OVER))

    def test_report_three(self):
        rows = [('money', 1, 3, 'refused_balance', self.give.OVER), ('money', 1, 3, 'applied', self.give.CREDITS),
                ('ship', 1, 3, 'applied', 0), ('ship', 3, 1, 'applied', 0), ('ship', 1, 3, 'refused_player_aboard', 0)]
        c1 = self.client({'company_start': 'money=10000 ships=3', 'company_money': 'money=9000 ships=3',
                          'company_given': 'money=9000 ships=2', 'company_back': 'money=9000 ships=3',
                          'given': 'state=ok owner=x4lan_player3', 'p1_order': '0'}, rows)
        c3 = self.client({'company_start': 'money=200 ships=1', 'company_got': 'money=1200 ships=2',
                          'company_end': 'money=1200 ships=1', 'look_ordered': 'orders=1/DockAndWait/active',
                          'got': 'state=ok owner=player', 'back': 'state=ok owner=x4lan_player3'}, rows)
        c2 = self.client({'company_start': 'money=7 ships=1', 'company_seen': 'money=7 ships=1', 'company_end': 'money=7 ships=1',
                          'seen': 'state=ok owner=x4lan_player3', 'seen_back': 'state=ok owner=x4lan_player2'}, rows)
        out = {}

        def check(name, ok, text):
            out.setdefault(name, []).append(bool(ok))
        check.note = lambda name, text: None
        self.give.report(check, {1: c1, 2: c2, 3: c3}, self.args())
        got = {name: all(v) for name, v in out.items()}
        self.assertTrue(all(got.values()), got)
        self.assertIn('onlooker_seen', got)
        c2['steps']['company_seen'] = [{'ok': True, 'text': 'money=7 ships=2'}]
        out.clear()
        self.give.report(check, {1: c1, 2: c2, 3: c3}, self.args())
        self.assertFalse(all(out['onlooker_ships']))


class CrewScenario(Scenario):
    """The action test 'give_crew': its plan and its report on synthetic client rows."""

    def crew_checks(self, clients, mode='factions'):
        out = {}

        def check(name, ok, text):
            out.setdefault(name, []).append(bool(ok))
        check.note = lambda name, text: None
        self.at.SCENARIOS['give_crew'].report(check, clients, type('A', (), {'mode': mode})())
        return {name: all(v) for name, v in out.items()}

    def test_crew_plan(self):
        sc = self.at.SCENARIOS['give_crew']
        plan = sc.plan(None)
        ops = [step[2] for step in plan[0][0][3] if step[1] == 'op']
        self.assertEqual(ops.count('give_crew'), 4)   # apart, not player 1's ship, one person, three at once
        self.assertEqual([s[2:] for s in plan[1][0][3] if s[0] == 'crew_back'], [('give_crew', sc.B, sc.A, 1, 1)])   # the other direction
        # every op argument is a plain value the Lua op reads (tr2a3: a tuple count stopped the chain at 'far')
        for p in plan:
            for step in p[0][3]:
                self.assertTrue(all(isinstance(v, (int, float, str)) for v in step[2:]), step)
        self.assertIn('give_ship', ops)
        self.assertTrue(set(sc.marks) <= {step[0] for p in plan for step in p[0][3]})

    def test_crew_report(self):
        applied = ('crew', 1, 2, 'applied', 0)
        rows = [('ship', 1, 2, 'applied', 0), ('crew', 1, 2, 'refused_range', 0), ('crew', 1, 2, 'refused_not_owner', 0)] + [applied] * 4 + [('crew', 2, 1, 'applied', 0)]
        sk = ' skills=11/5,12/6,13/7,14/8,15/9,21/1,22/1,23/1'
        looks = {'look_a1': 'state=ok people=5/10,service:11,service:12,marine:13,service:14,pilot:15' + sk,
                 'look_b1': 'state=ok people=3/10,service:21,service:22,marine:23' + sk,
                 'look_a2': 'state=ok people=4/10,service:12,marine:13,service:14,pilot:15' + sk,
                 'look_b2': 'state=ok people=4/10,service:21,service:22,marine:23,service:11' + sk,
                 'look_a3': 'state=ok people=1/10,pilot:15' + sk,
                 'look_b3': 'state=ok people=7/10,service:21,service:22,marine:23,service:11,service:12,marine:13,service:14' + sk,
                 'look_a4': 'state=ok people=2/10,pilot:15,service:21' + sk,
                 'look_b4': 'state=ok people=6/10,service:22,marine:23,service:11,service:12,marine:13,service:14' + sk}
        c1 = self.client(dict(looks, crew='sent people=service:11', crew3='sent people=service:12,marine:13,service:14'), rows)
        c2 = self.client(dict(looks, crew_back='sent people=service:21'), rows)
        got = self.crew_checks({1: c1, 2: c2})
        self.assertTrue(all(got.values()), got)
        self.assertFalse(self.crew_checks({1: self.client(dict(looks), rows[:-1]), 2: c2})['applied_back'])
        # one applied row short: the three were not all given
        c1b = self.client(dict(looks, crew='sent people=service:11', crew3='sent people=service:12,marine:13,service:14'), rows[:3] + rows[4:])
        self.assertFalse(self.crew_checks({1: c1b, 2: self.client(looks, rows[:3] + rows[4:])})['applied_crew'])
        # a person arriving in another role, or with another skill, fails
        c2['steps']['look_b3'] = [{'ok': True, 'text': looks['look_b3'].replace('marine:13', 'service:13')}]
        got = self.crew_checks({1: c1, 2: c2})
        self.assertFalse(got['seeds_crew3_2'])
        self.assertTrue(got['seeds_crew3_1'])
        c2['steps']['look_b3'] = [{'ok': True, 'text': looks['look_b3'].replace('13/7', '13/2')}]
        self.assertFalse(self.crew_checks({1: c1, 2: c2})['skills_crew3_2'])
        c2['steps']['look_b2'] = [{'ok': True, 'text': 'state=ok people=3/10,service:21,service:22,marine:23' + sk}]
        got = self.crew_checks({1: c1, 2: c2})
        self.assertFalse(got['counts_crew_2'])
        self.assertFalse(got['seeds_crew_2'])
        self.assertTrue(got['seeds_crew_1'])


class Station(unittest.TestCase):
    """Stations (v3): the request, the stamp, the notice, the MD branch's rules and the hook."""

    def setUp(self):
        self.rt, self.K = lua()
        self.plan = self.rt.execute(FACTIONS)
        self.present = self.rt.eval('function(k) return k<=4 end')

    def test_request_and_stamp(self):
        K = self.K
        r = K.station_request('st', 2)
        self.assertEqual((r.kind, r.to, r.station), ('station', 2, 'st'))
        self.assertEqual(K.station_request(None, 2)[1], 'station')
        self.assertEqual(K.station_request('st', 0)[1], 'receiver')
        out = K.stamp(1, r, self.plan, self.present)
        self.assertEqual((out.kind, out.giver, out.receiver, out.station), ('station', 'player', 'x4lan_player2', 'st'))
        self.assertEqual(K.stamp(1, self.rt.execute("return {kind='station',to=2}"), self.plan, self.present)[1], 'station')
        self.assertEqual(K.stamp(2, K.station_request('st', 3), self.plan, self.present)[1], 'same_company')

    def test_notice(self):
        K, rt = self.K, self.rt
        name_of = rt.eval("function(k) return 'P'..k end")
        res = K.parse_result('station|refused_headquarters|1|2|0|HQ (ABC-1)')
        self.assertIn('headquarters', K.notice(res, 1, name_of))
        self.assertIsNone(K.notice(res, 2, name_of))
        res = K.parse_result('station|applied|1|2|0|')
        self.assertEqual(K.notice(res, 2, name_of), 'P1 gave you a station.')

    def test_md_rules(self):
        text = MD.read_text(encoding='utf-8')
        branch = text[text.index("$a.$kind == 'station'"):]
        for rule in ('$st.isheadquarters', '$st.ismission', '$building', '$aboard', '$st.trueowner != $giver',
                     '<transfer_money from="$st" to="$giver"', '<transfer_money from="$st.buildstorage" to="$giver"',
                     '<set_owner object="$st" faction="$receiver"/>', '<reinitialise_control_entities object="$st"/>',
                     'md.LIB_Generic.TransferShipOwnership'):
            self.assertIn(rule, branch)
        # the money goes back BEFORE the owner change (X4's order)
        self.assertLess(branch.index('<transfer_money from="$st"'), branch.index('<set_owner object="$st"'))

    def test_hook(self):
        self.assertIn("IsComponentClass(id,'station')", GLUE)
        self.assertIn('M.give_station(component,p.slot)', GLUE)


GLUE_STUBS = r'''
X4LAN_CONFIG={native_gate_transfer=true,native_gate_transfer_more=MORE~=false,native_gate_transfer_stations=MORE~=false,slot=ME or 'p1',native_gate_pilot_slots={1,2},
 native_gate_player_identity_plan={mode='factions',slots={{faction='player'},{faction='x4lan_player2'}}}}
SENT={} NOTES={}
OWNER={mine='player',other='x4lan_player2',st='player'}
CLASS={mine='ship',other='ship',st='station'}
function DebugError() end
function RegisterEvent() end
function getElapsedTime() return 0 end
function ConvertStringTo64Bit(s) return s end
function ConvertStringToLuaID(s) return 'lua:'..s end
function IsComponentClass(id,c) return CLASS[id]==c end
function GetComponentData(id,k) if k=='owner' then return OWNER[id] end return id end
function AddUITriggeredEvent(s,c,r) SENT[#SENT+1]=r end
X4LAN_CHAT={notice=function(t) NOTES[#NOTES+1]=t end,section={name_of=function(k) return 'P'..k end}}
INSERTED={}
local im={name='InteractMenu',actions={main={}},prepareActions=function() end,
 insertInteractionContent=function(where,e) INSERTED[#INSERTED+1]=e end,buttonCrewTransfer=function(s) OPENED=s end}
local mm={name='MapMenu',performCrewExchange=function() return 'stock' end}
Menus={im,mm}
IM,MM=im,mm
'''


class Glue(unittest.TestCase):
    """The glue under stubs (no game): the menu entries a click shows and what the crew page's Confirm sends."""

    def setUp(self):
        self.rt = LuaRuntime(unpack_returned_tuples=True)
        self.rt.execute(GLUE_STUBS)
        self.rt.execute(CORE)
        self.rt.execute(GLUE)
        self.g = self.rt.globals()

    def entries(self, component, selected=None):
        self.rt.execute("INSERTED={} IM.componentSlot={component=%r} IM.selectedplayerships=%s IM.prepareActions()"
                        % (component, '{%r}' % selected if selected else '{}'))
        return [e.text for e in self.g.INSERTED.values()]

    def test_menu_entries(self):
        self.assertEqual(self.entries('mine'), ['Give to P2'])
        self.assertEqual(self.entries('st'), ['Give to P2'])
        self.assertEqual(self.entries('other'), [])
        self.assertEqual(self.entries('other', 'mine'), ['Transfer crew to P2'])
        self.rt.execute("for _,e in pairs(INSERTED) do e.script() end")
        self.assertEqual(self.g.OPENED, 'mine')

    def test_more_off(self):
        rt = LuaRuntime(unpack_returned_tuples=True)
        rt.execute('MORE=false')
        rt.execute(GLUE_STUBS)
        rt.execute(CORE)
        rt.execute(GLUE)
        rt.execute("INSERTED={} IM.componentSlot={component='st'} IM.selectedplayerships={} IM.prepareActions()")
        self.assertEqual(len(rt.globals().INSERTED), 0)
        rt.execute("INSERTED={} IM.componentSlot={component='other'} IM.selectedplayerships={'mine'} IM.prepareActions()")
        self.assertEqual(len(rt.globals().INSERTED), 0)
        rt.execute("INSERTED={} IM.componentSlot={component='mine'} IM.selectedplayerships={} IM.prepareActions()")
        self.assertEqual(len(rt.globals().INSERTED), 1)   # ships and credits stay on
        out, why = rt.eval("X4LAN_TRANSFER.stamp(1,{kind='station',to=2,station='st'},function() return true end)")
        self.assertEqual((out, why), (None, 'off'))
        out, why = rt.eval("X4LAN_TRANSFER.stamp(1,{kind='ship',to=2,ship='mine'},function() return true end)")
        self.assertEqual(out.kind, 'ship')
        self.assertIn('native_gate_transfer_more', [k for k in defaults.EXCLUDED_KEYS])
        self.assertIn('native_gate_transfer_stations', defaults.ON_KEYS)
        import action_tests
        self.assertIn('native_gate_transfer_more=true', action_tests.SCENARIOS['give_crew'].sets)

    def test_player_2_gives_its_own_things(self):
        """25 Dec: in its own windows a player's company is 'player' and player 1's has the player's own ID, so the entry stood
        on player 1's ships and not on player 2's own."""
        self.rt = LuaRuntime(unpack_returned_tuples=True)
        self.rt.execute("ME='p2'")
        self.rt.execute(GLUE_STUBS)   # as player 2's windows read them: 'mine' and 'st' its own, 'other' player 1's
        self.rt.execute(CORE)
        self.rt.execute(GLUE)
        self.g = self.rt.globals()
        self.assertEqual(self.entries('mine'), ['Give to P1'])
        self.assertEqual(self.entries('st'), ['Give to P1'])
        self.assertEqual(self.entries('other'), [])
        self.rt.execute("X4LAN_TRANSFER.viewed=function() return false end")   # outside the windows: X4's own names
        self.assertEqual(self.entries('mine'), [])
        self.assertEqual(self.entries('other'), ['Give to P1'])

    def test_the_ship_flown_last_and_the_way_home_are_not_given(self):
        """25 Dec: the ship a player started in or flew last took its giver along into the receiver's company, its guns and its
        loss hung on the giver. Refused with its reason, unless native_gate_transfer_last and that player walks (the gate lets
        go of it then). Who is out in the suit gives no ship, and nobody one that somebody comes home to."""
        self.rt.execute("X4LAN_TRANSFER.slot_ship=function(k) if k==1 then return 'mine' elseif k==2 then return 'suit2','home2' end end")
        stamp = "X4LAN_TRANSFER.stamp(1,{kind='%s',to=2,ship='mine',station='st',own1='forged'},function() return true end)"
        out, _ = self.rt.eval(stamp % 'ship')
        self.assertEqual((out.ship, out.own1, out.own2, out.own3, out.own4), ('mine', 'mine', 'suit2', 'home2', None))
        self.assertFalse(self.g.X4LAN_TRANSFER.last)
        self.assertIn('native_gate_transfer_last', defaults.EXCLUDED_KEYS)
        self.rt.execute("X4LAN_TRANSFER.last=true;X4LAN_TRANSFER.walks=function(k) return k==1 end")
        out, _ = self.rt.eval(stamp % 'ship')
        self.assertEqual((out.ship, out.own1, out.own2, out.own3), ('mine', 'suit2', 'home2', None))
        self.rt.execute("X4LAN_TRANSFER.walks=function() return false end")   # at a gunner's post of another ship: still refused
        self.assertEqual(self.rt.eval(stamp % 'ship')[0].own1, 'mine')
        self.rt.execute("X4LAN_TRANSFER.suited=function(k) return k==1 end")
        self.assertEqual(tuple(self.rt.eval(stamp % 'ship')), (None, 'suit'))
        self.assertIsNotNone(self.rt.eval(stamp % 'station')[0])
        ship = MD.read_text(encoding='utf-8')
        ship = ship[ship.index("$a.$kind == 'ship'"):ship.index("$a.$kind == 'crew'")]
        self.assertIn('$all.indexof.{$a.{\'$own\' + $k}} gt 0', ship)   # the given ship or one of its wing
        self.assertLess(ship.index("'refused_player_aboard'"), ship.index("'refused_own_ship'"))
        self.assertLess(ship.index("'refused_own_ship'"), ship.index('md.LIB_Generic.TransferShipOwnership'))
        self.assertIn('sit down in another ship first', self.g.X4LAN_TRANSFER_CORE.WHY.own_ship)
        self.assertIn('go aboard first', self.g.X4LAN_TRANSFER_CORE.WHY.suit)
        self.assertIn('leave it first', self.g.X4LAN_TRANSFER_CORE.WHY.player_aboard)

    def test_station_press_twice(self):
        self.entries('st')
        self.rt.execute("INSERTED[1].script()")
        self.assertEqual(len(self.g.SENT), 0)
        self.rt.execute("INSERTED[1].script()")
        r = self.g.SENT[1]
        self.assertEqual((r.kind, r.to, r.station), ('station', 2, 'st'))   # strings pass as they are; the game's 64-bit IDs become Lua IDs

    def test_crew_confirm(self):
        self.entries('mine')   # hooks the map menu as well
        self.rt.execute(r'''
MM.contextMenuData={leftShip='mine',rightShip='other',crew={
 {id='service',tiers={{left={persons={{seed=11,name='Ana'},{seed=12,name='Bo'}},moved={}}}}},
 {id='marine',tiers={{left={persons={{seed=13,name='Cy'}},moved={}}}}},
 left={moved=2,transferList={[11]=true,[13]=true}},right={moved=0,total=3,capacity=10,transferList={}}}}''')
        ok, why = self.rt.eval('MM.performCrewExchange(true)')
        self.assertTrue(ok, why)
        self.rt.eval('MM.performCrewExchange(false)')
        sent = [self.g.SENT[i] for i in (1, 2)]   # one request per person (two do not fit one event: tr2a-pre)
        for r in sent:
            self.assertEqual((r.kind, r.to, r.ship, r.target, r.n, r.name2), ('crew', 2, 'mine', 'other', 1, None))
        self.assertEqual({(r.name1, r.role1) for r in sent}, {('Ana', 'service'), ('Cy', 'marine')})
        # no room, or anybody taken from the other player's ship: the Confirm stays off
        self.rt.execute('MM.contextMenuData.crew.right.capacity=4')
        self.assertEqual(self.rt.eval('MM.performCrewExchange(true)'), (False, 'room'))
        self.rt.execute('MM.contextMenuData.crew.right.capacity=10 MM.contextMenuData.crew.right.moved=1')
        self.assertEqual(self.rt.eval('MM.performCrewExchange(true)'), (False, 'person'))
        # two own ships: X4's own exchange runs
        self.rt.execute("MM.contextMenuData.rightShip='mine'")
        self.assertEqual(self.rt.eval('MM.performCrewExchange(true)'), 'stock')


class StationScenario(Scenario):
    def station_checks(self, clients):
        out = {}

        def check(name, ok, text):
            out.setdefault(name, []).append(bool(ok))
        check.note = lambda name, text: None
        self.at.SCENARIOS['give_station'].report(check, clients, type('A', (), {'mode': 'factions'})())
        return {name: all(v) for name, v in out.items()}

    def test_station_report(self):
        rows = [('station', 1, 2, 'refused_headquarters', 0), ('station', 1, 2, 'applied', 0), ('station', 2, 1, 'applied', 0)]
        theirs = 'stations=2 HQ-001/built=9/owner=x4lan_player1 XYZ-123/built=3/manager=true/budget=0/stored=-/subs=1/owner=x4lan_player1'
        end = 'stations=2 HQ-001/built=9 XYZ-123/built=3/owner=x4lan_player2 money=5000000'
        own = 'stations=2 HQ-001/built=9/owner=x4lan_player2 XYZ-123/built=3/manager=true/budget=0/stored=-/subs=1 money=100'  # player 2's own view
        made = 'stations=2 HQ-001/built=9 XYZ-123/built=3/manager=true/budget=0/stored=-/subs=1'
        c1 = self.client({'company_start': 'money=10000 stations=1', 'company_made': 'money=1952085 stations=2',
                          'company_given': 'money=2010000 stations=1',   # tr2b-pre's own numbers
                          'hq': 'sent code=HQ-001', 'give': 'sent code=XYZ-123', 'look_end': end, 'look_made': made,
                          'look_back': made}, rows)
        c1['steps']['cargo_made'] = [{'ok': True, 'text': 'stations=2 HQ-001/empty XYZ-123/energycells=500'}]
        c2 = self.client({'company_start': 'money=100 stations=0', 'company_got': 'money=100 stations=1', 'look_end': own,
                          'give_back': 'sent code=XYZ-123', 'look_back': theirs,
                          'cargo_got': 'stations=1 XYZ-123/energycells=520',
                          'command': 'confirmed station=XYZ-123 amount=0', 'station_after': 'code=XYZ-123'}, rows)
        got = self.station_checks({1: c1, 2: c2})
        self.assertTrue(all(got.values()), got)
        self.assertFalse(self.station_checks({1: self.client({k: v[0]['text'] for k, v in c1['steps'].items()}, rows[:2]), 2: c2})['applied_back'])
        c2['steps']['command'] = [{'ok': True, 'text': 'not_listed'}]   # the receiver's accounts page lacks the station
        self.assertFalse(self.station_checks({1: c1, 2: c2})['command_receiver'])
        c2['steps']['command'] = [{'ok': True, 'text': 'confirmed station=XYZ-123 amount=0'}]
        c1['steps']['hq'] = [{'ok': True, 'text': 'none'}]   # no headquarters tried: a fault now (the fixture makes one)
        self.assertFalse(self.station_checks({1: c1, 2: c2})['headquarters'])
        c1['steps']['hq'] = [{'ok': True, 'text': 'sent code=HQ-001'}]
        c1['steps']['company_given'] = [{'ok': True, 'text': 'money=1960000 stations=1'}]   # the station kept money
        self.assertFalse(self.station_checks({1: c1, 2: c2})['money_back'])
        c2['steps']['look_end'] = [{'ok': True, 'text': own.replace('subs=1', 'subs=0').replace('manager=true', 'manager=false')}]
        got = self.station_checks({1: c1, 2: c2})      # the freighter and the manager stayed behind
        self.assertFalse(got['subordinates'])
        self.assertFalse(got['manager_2'])
        self.assertTrue(got['storage_2'])
        c2['steps']['look_end'] = [{'ok': True, 'text': end}]   # player 2 still reads it as another company's
        self.assertFalse(self.station_checks({1: c1, 2: c2})['owner_2'])
        plan = self.at.SCENARIOS['give_station'].plan(None)
        self.assertIn('give_station', [s[2] for s in plan[0][0][3] if s[1] == 'op'])


if __name__ == '__main__':
    unittest.main()
