"""How much a PC's line carries up (launcher/linetest.py), on lines made up here, in a time of their own; and once against the
relay's own process on this PC. No X4, no network."""
import contextlib
import heapq
import random
import sys
import time
import unittest
from pathlib import Path
from types import SimpleNamespace
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT/'src'), str(ROOT/'tools/dev'), str(ROOT/'tests')]
from lockstep.launcher import hostswitches, linetest, lobby, relayask  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:
    LuaRuntime = None


class Made:
    """A line that carries `up` kbit/s: what is asked waits its turn, goes, and is answered a trip later. lost: of 1; stands: the
    relay answers nothing for (from, to) seconds and then all at once; begins: from when on the relay has X4's reports."""

    def __init__(self, up, trip=0.09, lost=0.0, stands=(0, 0), begins=1e9, seed=1, answers=True):
        self.up, self.trip, self.lost, self.stands, self.begins, self.answers = up, trip, lost, stands, begins, answers
        self.now, self.free, self.number, self.bytes, self.way, self.chance = 0.0, 0.0, 0, 0, [], random.Random(seed)

    def clock(self):
        return self.now

    def ask(self, size):
        self.number, self.bytes = self.number + 1, self.bytes + size + linetest.HEADERS
        self.free = max(self.now, self.free) + (size + linetest.HEADERS) * 8 / 1000 / self.up
        back = self.free + self.trip + self.chance.random() * 0.004
        if self.stands[0] <= back < self.stands[1]:
            back = self.stands[1]
        if self.answers and self.chance.random() >= self.lost:
            heapq.heappush(self.way, (back, self.number))
        return self.number

    def come(self, until):
        if not self.way or self.way[0][0] > until:
            self.now = max(self.now, until)
            return []
        self.now, out = max(self.now, self.way[0][0]), []
        while self.way and self.way[0][0] <= self.now:
            out.append((heapq.heappop(self.way)[1], self.now, self.now >= self.begins))
        return out


class Measured(unittest.TestCase):
    def test_a_slow_line_is_called_slow_and_a_good_one_good(self):
        for up, is_slow in ((300, True), (1000, True), (2500, True), (4500, True), (6000, False), (10_000, False), (100_000, False)):
            for seed in range(12):
                trip = (0.02, 0.09, 0.25)[seed % 3]
                result = linetest.measure(Made(up, trip, lost=0.015, seed=seed))
                self.assertEqual(result.kbit < linetest.ENOUGH_KBIT, is_slow, (up, trip, result))
                if is_slow:   # and about what it is
                    self.assertTrue(0.75*up <= result.kbit <= 1.1*up, (up, result))

    def test_it_ends_early_where_a_line_is_full(self):
        slow, good = Made(1000), Made(50_000)
        self.assertEqual(linetest.measure(slow).tries, linetest.TRIES)
        self.assertEqual(linetest.measure(good).tries, 1)
        self.assertLess(slow.bytes, 500_000)
        self.assertLess(good.bytes, 700_000)
        good = Made(50_000)
        self.assertEqual(linetest.measure(good).sent, good.bytes)
        for up in (200, 300, 1000):   # also over a long way, where the first late answer comes when the first stage is over
            line = Made(up, trip=0.3)
            self.assertLess(linetest.measure(line).sent, 500_000, up)
            self.assertLess(line.free-line.now, 1.0, up)   # nothing of it is on its way any longer

    def test_never_more_than_a_megabyte_in_all(self):
        """What docs/PRIVACY.md says and the owner said yes to: every try together, heads and lost questions included."""
        for up in (200, 1000, 3000, 4500, 4900, 5100, 6000, 50_000):
            for seed in range(8):
                for trip, stands in ((0.02, (0, 0)), (0.3, (0, 0)), (0.09, (0.4+0.1*seed, 0.9+0.1*seed))):
                    line = Made(up, trip, lost=0.03, stands=stands, seed=seed)
                    result = linetest.measure(line)
                    self.assertEqual(result.sent, line.bytes)
                    self.assertLessEqual(line.bytes, linetest.MOST_BYTES, (up, trip, stands))
        self.assertIn('about 1 MB', (ROOT/'docs/PRIVACY.md').read_text(encoding='utf-8'))

    def test_a_good_line_that_was_disturbed_has_bytes_left_for_a_second_try(self):
        line = Made(50_000)
        first = linetest.measure(line, tries=1).sent
        self.assertTrue(linetest.enough_left(first), first)
        self.assertFalse(linetest.enough_left(linetest.MOST_BYTES-300_000))

    def test_a_relay_that_stood_still_makes_no_slow_line_good_and_no_good_one_slow(self):
        for at in (0.35, 0.5, 0.7, 1.1):
            self.assertLess(linetest.measure(Made(1000, stands=(at, at+0.4))).kbit, 1300, at)
            self.assertGreaterEqual(linetest.measure(Made(20_000, stands=(at, at+0.4))).kbit, linetest.ENOUGH_KBIT, at)

    def test_it_ends_with_x4s_first_report(self):
        for begins, number in ((0.0, None), (0.5, None), (3.0, 1000)):
            line = Made(1000, begins=begins)
            result = linetest.measure(line)
            self.assertLess(line.now, begins+linetest.PAUSE_S+0.2)   # between two tries the next small question brings the word
            if number is None:
                self.assertIsNone(result.kbit)
            else:   # the tries before it count
                self.assertAlmostEqual(result.kbit, number, delta=150)

    def test_no_answer_gives_no_number(self):
        line = Made(1000, answers=False)
        self.assertEqual(linetest.measure(line)[:2], (None, 1))
        self.assertLess(line.bytes, 500)   # nothing big goes to who does not answer
        self.assertIn('no number', linetest.row(linetest.measure(line)))
        self.assertIsNone(linetest.measure(Made(1000), stop=lambda: True).kbit)

    def test_the_row_has_numbers_only(self):
        self.assertEqual(linetest.row(linetest.Result(950, 3, 412_000, 91)),
                         'this line to the relay: 950 kbit/s up (3 tries, 412 KB sent, 91 ms at rest): too little for sectors nobody is near')
        self.assertNotIn('too little', linetest.row(linetest.Result(linetest.ENOUGH_KBIT, 1, 1, 1)))

    def test_the_limit_is_the_librarys(self):
        text = (ROOT/'src/native/rust/engine/perf/sector_owner/slow_lines.rs').read_text(encoding='utf-8')
        self.assertIn(f'const LEAST: u32 = {linetest.ENOUGH_KBIT:_};', text)
        self.assertIn(f'c"{linetest.VARIABLE}"', text)
        self.assertTrue(hostswitches.DEFAULTS['X4MP_SECTOR_OWNER'].endswith('@600'))   # slow_lines_tests.rs counts from there


class HandedOn(unittest.TestCase):
    """What the page's state has in each round (the game's script reads line_kbit there)."""

    def setUp(self):
        for what in (mock.patch.object(linetest, '_last', None), mock.patch.dict('os.environ')):
            what.start()
            self.addCleanup(what.stop)
        linetest.os.environ.pop(linetest.VARIABLE, None)

    def round(self, **more):
        play, state = SimpleNamespace(), {}
        linetest.begins(play, lambda **fields: state.update(fields), **{'is_host': False, **more})
        return play, state

    def test_a_number_is_kept_for_the_next_round(self):
        play, state = self.round()
        self.assertEqual(state, {'line_kbit': None})
        play.line_hook(950)
        self.assertEqual(state, {'line_kbit': 950})
        play, state = self.round()   # its test has not come to anything yet
        self.assertEqual(state, {'line_kbit': 950})
        play, state = self.round(late=True)   # into a game that runs: nothing is sent, the last number counts
        self.assertEqual((play.line_hook, state), (None, {'line_kbit': 950}))

    def test_the_host_has_none_wherever_the_relay_runs(self):
        self.round()[0].line_hook(950)
        play, state = self.round(is_host=True)
        self.assertEqual((play.line_hook, state), (None, {'line_kbit': None}))
        text = (ROOT/'src/lockstep/launcher/netlobby.py').read_text(encoding='utf-8')
        self.assertIn("relay is not None or start.slot == (getattr(start, 'host_slot', 1) or 1)", text)

    def test_nothing_is_measured_in_a_game_that_does_not_ask(self):
        self.assertTrue(linetest.is_asked({}))
        for name, value in (('X4MP_SPLIT_ATTENTION', '0'), ('X4MP_SECTOR_OWNER', '0'), ('X4MP_SLOW_LINES', '0')):
            self.assertFalse(linetest.is_asked({name: value}), name)
            with mock.patch.dict('os.environ', {name: value}):
                play, state = self.round()
            self.assertEqual((play.line_hook, state), (None, {'line_kbit': None}), name)

    def test_a_number_somebody_has_set_counts_and_nothing_is_sent(self):
        for text, number in (('900', 900), ('0', 0), (' 7000 ', 7000), ('fast', None), ('-3', None), ('', None)):
            self.assertEqual(linetest.own({linetest.VARIABLE: text}), number)
        linetest.os.environ[linetest.VARIABLE] = '900'
        for is_host in (False, True):
            play, state = self.round(is_host=is_host)
            self.assertEqual((play.line_hook, state), (None, {'line_kbit': 900}))

    def test_a_test_without_a_number_changes_nothing(self):
        rows, heard = [], []
        hears = relayask.line_hears(SimpleNamespace(line_hook=heard.append), rows.append)
        hears(linetest.Result(None, 1, 300, None))
        hears(linetest.Result(950, 3, 412_000, 91))
        self.assertEqual((heard, len(rows)), ([950], 2))
        self.assertIsNone(relayask.line_hears(SimpleNamespace(line_hook=None), rows.append))
        self.assertIsNone(relayask.line_hears(SimpleNamespace(), rows.append))


class TheScript(unittest.TestCase):
    """The game's script hands the number from the page's state to the library, before the step in which the library tells it."""
    GAME = '''function(body, given)
     local said,wrote,calls={},'',0
     local gate={own_snap=function(op) return op==19 and 'sectors=0 far=1' or '' end,
      host_switch=function(name,value) said[#said+1]=name..'='..value return 1 end}
     local cfg={native_gate_sector_owner={every=600,spread=true,lane=true},native_gate_clients=3,slot='C2',token='x'}
     local ticklog={write=function(text) if text:find('^SECTOR_LINE') then wrote=text end end,sector_lost=function() end,
      lobby_state=function() calls=calls+1 return given(calls) end}
     setfenv(assert(loadstring(body)),setmetatable({gate=gate,cfg=cfg,ticklog=ticklog},{__index=_G}))()
     for tick=0,900 do ticklog.sector_owner(tick) end
     return table.concat(said,' ')..'|'..calls..'|'..wrote
    end'''

    def played(self, state_of):
        text = (ROOT/'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
        start = text.index('function ticklog.sector_owner(tick)')
        lua = LuaRuntime()

        def given(call):
            fields = state_of(call)
            return None if fields is None else lua.execute(lobby.state_text(1, 'playing', (), **fields))
        return lua.eval(self.GAME)(text[start:text.index('\n-- A change of an owned sector', start)], given)

    @unittest.skipIf(LuaRuntime is None, 'lupa is not installed')
    def test_the_number_goes_into_the_library_once(self):
        self.assertEqual(self.played(lambda call: {'line_kbit': 950}), 'X4MP_LINE_KBIT=950|1|SECTOR_LINE kbit=950 set=1 tick=400')
        # the launcher was just writing it: the next tenth step has it
        self.assertEqual(self.played(lambda call: {'line_kbit': 950} if call == 3 else None),
                         'X4MP_LINE_KBIT=950|3|SECTOR_LINE kbit=950 set=1 tick=420')

    @unittest.skipIf(LuaRuntime is None, 'lupa is not installed')
    def test_a_launcher_without_a_number_takes_an_earlier_one_away(self):
        self.assertEqual(self.played(lambda call: {}), 'X4MP_LINE_KBIT=0|1|SECTOR_LINE kbit=0 set=1 tick=400')
        self.assertEqual(self.played(lambda call: {'line_kbit': 'a word'}), 'X4MP_LINE_KBIT=0|1|SECTOR_LINE kbit=0 set=1 tick=400')

    @unittest.skipIf(LuaRuntime is None, 'lupa is not installed')
    def test_without_a_lobby_the_environment_stays(self):
        self.assertEqual(self.played(lambda call: None), '|10|')

    def test_the_host_alone_turns_it_off_and_each_pc_has_its_own_number(self):
        self.assertTrue(all(hostswitches.allowed('X4MP_SLOW_LINES', value) for value in '01'))
        self.assertIn(linetest.VARIABLE, hostswitches.OWN)
        self.assertNotIn(linetest.VARIABLE, hostswitches.config_lines({linetest.VARIABLE: '950'}))


class WhoAsks(unittest.TestCase):
    def test_nothing_of_it_runs_where_the_way_begins_on_this_pc_but_for_a_test(self):
        here, there = ('127.0.0.1', 9, 'ab'*16, {1: 2}), ('192.0.2.7', 9, 'ab'*16, {1: 2})
        with mock.patch.object(relayask.Asker, 'start', lambda asker: asker), mock.patch.dict('os.environ'):
            relayask.os.environ.pop('X4LS_LINE_TEST', None)
            for to, hook, test, asks, measures in ((here, print, '', False, False), (here, print, '1', True, True), (here, None, '1', False, False),
                                                   (there, print, '', True, True), (there, None, '', True, False)):
                relayask.os.environ['X4LS_LINE_TEST'] = test
                asker = relayask.asker_for(SimpleNamespace(alive_to=to, line_hook=hook), lambda k: True)
                self.assertEqual((asker is not None, getattr(asker, 'line', None) is not None), (asks, measures), (to[0], test))


class AtTheRelay(unittest.TestCase):
    def test_the_relay_answers_the_longest_question_and_the_test_runs_once(self):
        from test_relayask import TOKEN, Relay
        results = []
        with contextlib.closing(Relay()) as relay:
            asker = relayask.Asker('127.0.0.1', relay.port, TOKEN, {1: 2}, lambda k: True, every=0.3, line=results.append).start()
            self.addCleanup(asker.stop)
            end = time.monotonic()+25
            while time.monotonic() < end and not results:
                time.sleep(0.05)
            asked = asker.asked[1]
            time.sleep(0.8)
        self.assertEqual(len(results), 1)
        self.assertGreater(results[0].kbit or 0, 1000)   # (this PC may be busy: what it is called is the made-up lines' test)
        self.assertGreater(asker.asked[1], asked)   # and the questions why X4 is not heard go on


if __name__ == '__main__':
    unittest.main()
