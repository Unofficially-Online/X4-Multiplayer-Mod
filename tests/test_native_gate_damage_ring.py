"""The damage ring (native_gate_damage_ring, log-1): the probe's arming with the dump file beside the log, a refusal (one
row, the session goes on), the status row (LuaJIT, mock gate: synthetic). The hook, the rings and the dump are covered by
src/native/engine/x4/tests/diagnostics/test_damage_ring.h on a mapped copy of X4.exe; no X4 runs here."""
from pathlib import Path
import re
import sys
import unittest

from lupa.luajit21 import LuaRuntime

sys.path[:0] = [str(Path(__file__).resolve().parent), str(Path(__file__).resolve().parents[1] / 'src')]
from lockstep.launcher import report
import test_native_gate_scope_flags as flags

MOCKS = '''
  ring_calls=0
  gate.damage_ring=function(...) assert(select('#',...)==1);ring_path=...;ring_calls=ring_calls+1;return ring_native or 1 end
  gate.damage_ring_status=function() return 'installed='..(ring_native or 1)..' intact=1 stage=armed sites=13 calls=40 kept=12 areas=3' end
  gate.damage_ring_dump=function() ring_dumps=(ring_dumps or 0)+1;return 'ok=1 rows=15 torn=0 file=x4lan-damage-ring.txt' end
'''


class ProbeTests(unittest.TestCase):
    def test_off(self):
        for config in ('', 'X4LAN_CONFIG.native_gate_damage_ring=false'):
            runtime = flags.lua(MOCKS + config)
            flags.run(runtime)
            self.assertEqual(runtime.globals().ring_calls, 0)
            self.assertFalse(any('DAMAGE_RING' in line for line in flags.logs(runtime)))

    def test_on(self):
        runtime = flags.lua(MOCKS + 'X4LAN_CONFIG.native_gate_damage_ring=true')
        flags.run(runtime)
        lines = flags.logs(runtime)
        self.assertEqual(runtime.globals().ring_calls, 1)
        self.assertTrue(str(runtime.globals().ring_path).endswith('/x4lan-damage-ring.txt'), runtime.globals().ring_path)
        self.assertNotIn('/save/', str(runtime.globals().ring_path))   # beside the log, not in the save folder
        self.assertTrue(any('DAMAGE_RING_ARMED ok=true' in line for line in lines))
        self.assertTrue(any('DAMAGE_RING tick=1 installed=1' in line for line in lines), lines[-12:])
        self.assertFalse(any('ERROR' in line for line in lines))
        self.assertIsNone(runtime.globals().ring_dumps)   # written only at a desync

    def test_a_refusal_is_one_row_and_the_session_goes_on(self):
        for config in ('ring_native=0', 'gate.damage_ring=nil'):
            runtime = flags.lua(MOCKS + 'X4LAN_CONFIG.native_gate_damage_ring=true;' + config)
            flags.run(runtime)
            lines = flags.logs(runtime)
            self.assertEqual(sum('DAMAGE_RING_REFUSED' in line for line in lines), 1, config)
            self.assertFalse(any('DAMAGE_RING tick=' in line for line in lines), config)
            self.assertFalse(any('ERROR' in line for line in lines), config)


PROBE = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')


class DesyncRecordTests(unittest.TestCase):
    """ticklog.desync_record (the first desync this PC hears of): the damage ring and the desync rings (log-1) are written
    beside the log, one DESYNC_* row each; a ring not armed writes nothing; a refusal is a row."""

    def lua(self, setup):
        body = re.search(r'^function ticklog\.desync_record\(.*?^end$', PROBE, re.S | re.M).group(0)
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          cfg = {native_gate_desync_record = true}
          savepath = 'C:/x4/example/save'
          emitted = {}; dumps = {}
          ticklog = {DESYNC = {parts = 600, after = 120, first_whole = 10}, MOTION_LOOKS = {-64, 64, 128}, last = 2000, parts_ring = {},
                     emit = function(rows) for _, r in ipairs(rows) do emitted[#emitted + 1] = r end end,
                     write = function(r) emitted[#emitted + 1] = r end, rid_ring_live = function() return false end}
          gate = {damage_ring_dump = function() dumps[#dumps + 1] = 'damage'; return 'ok=1 rows=3 torn=0 file=x4lan-damage-ring.txt' end,
                  rows_dump = function(kind, path) dumps[#dumps + 1] = kind .. '|' .. path
                    if kind == 'view' then return nil, 'refused=not_armed' end
                    return 'ok=1 rows=9 evicted=0 cut=0 bytes=900' end}
        ''' + setup)
        lua.execute(body)
        lua.execute('ticklog.desync_record(1951)')
        return list(lua.globals().emitted.values()), list(lua.globals().dumps.values())

    def test_every_armed_ring_is_written_beside_the_log(self):
        rows, dumps = self.lua('ticklog.damage_ring = true; ticklog.event_ring = true; ticklog.view_ring = true; ticklog.script_ring = true')
        self.assertEqual(dumps, ['event|C:/x4/example/x4lan-event-ring.txt', 'view|C:/x4/example/x4lan-view-ring.txt',
                                 'script|C:/x4/example/x4lan-script-ring.txt',
                                 'script-old|C:/x4/example/x4lan-script-old-ring.txt', 'damage'])
        self.assertIn('DESYNC_RING first=1951 kind=script ok=1 rows=9 evicted=0 cut=0 bytes=900', rows)
        self.assertIn('DESYNC_RING first=1951 kind=script-old ok=1 rows=9 evicted=0 cut=0 bytes=900', rows)
        self.assertIn('DESYNC_RING first=1951 kind=event ok=1 rows=9 evicted=0 cut=0 bytes=900', rows)
        self.assertIn('DESYNC_RING first=1951 kind=view refused=not_armed', rows)
        self.assertIn('DESYNC_DAMAGE_RING first=1951 ok=1 rows=3 torn=0 file=x4lan-damage-ring.txt', rows)

    def test_the_scripts_timers_are_written_with_the_rings(self):
        rows, dumps = self.lua('cfg.native_gate_desync_rings = true')
        self.assertEqual(dumps, ['timer|C:/x4/example/x4lan-timer-ring.txt'])
        self.assertIn('DESYNC_RING first=1951 kind=timer ok=1 rows=9 evicted=0 cut=0 bytes=900', rows)
        _rows, dumps = self.lua("cfg.native_gate_desync_rings = true; gate.platform = function() return 'linux' end")
        self.assertEqual(dumps, [])

    def test_the_report_takes_every_ring_the_probe_writes(self):
        kinds = re.findall(r"'(event|view|script|script-old|timer)'\}", PROBE)
        draws = re.search(r'^function ticklog\.draws_rings\(.*?^end$', PROBE, re.S | re.M).group(0)
        first = {f'x4lan-draws-{kind}-ring.txt' for kind in re.findall(r"'(event|script)'\}", draws)}
        self.assertEqual({f'x4lan-{kind}-ring.txt' for kind in kinds} | {'x4lan-damage-ring.txt'} | first, set(report.RING_FILES))
        self.assertEqual(len(first), 2)

    def test_the_rings_of_the_first_unlike_draws_have_files_of_their_own(self):
        body = re.search(r'^function ticklog\.draws_rings\(.*?^end$', PROBE, re.S | re.M).group(0)
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          savepath = 'C:/x4/example/save'; rows = {}; dumps = {}
          ticklog = {event_ring = true, script_ring = true, write = function(r) rows[#rows + 1] = r end}
          gate = {rows_dump = function(kind, path) dumps[#dumps + 1] = kind .. '|' .. path; return 'ok=1 rows=9' end}
        ''')
        lua.execute(body)
        lua.execute('ticklog.draws_rings(0)')   # the game begins: an older game's files are written over, no row
        g = lua.globals()
        paths = ['event|C:/x4/example/x4lan-draws-event-ring.txt', 'script|C:/x4/example/x4lan-draws-script-ring.txt']
        self.assertEqual((list(g.dumps.values()), list(g.rows.values())), (paths, []))
        lua.execute('ticklog.script_ring = nil; ticklog.draws_rings(6460)')
        self.assertEqual(list(g.dumps.values()), paths + paths[:1])
        self.assertEqual(list(g.rows.values()), ['SCRIPT_DRAWS_RING step=6460 kind=event ok=1 rows=9'])
        lua.execute("gate.rows_dump = function() return nil, 'refused=not_armed' end; ticklog.draws_rings(0)")
        self.assertEqual(list(g.rows.values())[1:], ['SCRIPT_DRAWS_RING step=0 kind=event refused=not_armed'])

    def test_only_a_test_game_that_asks_writes_files_for_the_draws(self):
        # a file written inside a step holds every player while a disk does not answer
        block = re.search(r'^if cfg\.native_gate_script_draws and .*?^end$', PROBE, re.S | re.M).group(0)
        for value, given in (('true', False), ("'rings'", True)):
            lua = LuaRuntime(unpack_returned_tuples=True)
            lua.execute('''
              cfg = {native_gate_script_draws = %s, native_gate_script_rng = true}; wire3 = true; sections = {}
              gate = {script_rng_status = function() return ' draws=7 last_drawset=ab' end}
              ticklog = {write = function() end, draws_rings = function() end}
              X4LAN_INPUT_MUX_CORE = {DRAWS_EVERY = 20, draws = function(p) told = p; return {adapter = {}} end}
              function input_section(name) sections[#sections + 1] = name end
            ''' % value)
            lua.execute(block)
            g = lua.globals()
            self.assertEqual((g.told.rings is not None, list(g.sections.values())), (given, ['chat']))
            self.assertEqual(tuple(g.told.read()), (7, 'ab'))

    def test_the_record_says_the_first_unlike_draws_again(self):
        rows, _dumps = self.lua("ticklog.draws = {sent = 97, compared = 96, unlike = 2, first_row = 'SCRIPT_DRAWS_UNLIKE step=1940 from=1920'}")
        self.assertIn('DESYNC_SCRIPT_DRAWS first=1951 sent=97 compared=96 unlike=2 | SCRIPT_DRAWS_UNLIKE step=1940 from=1920', rows)
        rows, _dumps = self.lua('ticklog.draws = {sent = 97, compared = 96, unlike = 0}')
        self.assertIn('DESYNC_SCRIPT_DRAWS first=1951 sent=97 compared=96 unlike=0', rows)
        rows, _dumps = self.lua('')
        self.assertFalse(any('SCRIPT_DRAWS' in r for r in rows))

    def test_the_answers_to_the_scripts_around_the_first_unlike_step(self):
        body = re.search(r'^function ticklog\.desync_asks\(.*?^end$', PROBE, re.S | re.M).group(0)
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          cfg = {native_gate_created_identities = true}; ticklog = {}; rows = {}; steps = {100, 909, 910, 1000, 1005, 1006, 1040, 1041}
          gate = {created_identities_status = function(what, n)
            if what ~= 3 then return nil end
            if not n then return 'ta_armed=1 ta_rows=8 ta_large=' end
            return steps[n] and 'tick=' .. steps[n] .. ' kind=9'
          end}
        ''')
        lua.execute(body)
        lua.execute('ticklog.desync_asks(1000, rows)')
        asked = [f'DESYNC_TARGET_ASK tick={step} kind=9' for step in (1040, 1006, 1005, 1000, 910)]
        self.assertEqual(list(lua.globals().rows.values()), ['DESYNC_TARGET_ASKS first=1000 ta_armed=1 ta_rows=8 ta_large='] + asked)
        # as in the thick of a fight: the newest 600; and an older library has no such row
        lua.execute('''gate.created_identities_status = function(what, n)
          return n and 'tick=1000 kind=4' or 'ta_rows=9000' end; rows = {}; ticklog.desync_asks(1000, rows)''')
        self.assertEqual(len(list(lua.globals().rows.values())), 601)
        # 300 answers behind that window: the 200 nearest to it stand first, also when nothing lies inside it
        lua.execute('''gate.created_identities_status = function(what, n)
          return n and (n > 10 and 'tick=1030 n=' .. n or 'tick=1000 n=' .. n) or 'ta_rows=310' end; rows = {}; ticklog.desync_asks(1000, rows)''')
        got = list(lua.globals().rows.values())
        self.assertEqual((len(got), got[1], got[200], got[201]), (211, 'DESYNC_TARGET_ASK tick=1030 n=210', 'DESYNC_TARGET_ASK tick=1030 n=11', 'DESYNC_TARGET_ASK tick=1000 n=10'))
        lua.execute('''gate.created_identities_status = function(what, n)
          return n and (n > 10 and 'tick=1030 n=' .. n or 'tick=100 n=' .. n) or 'ta_rows=310' end; rows = {}; ticklog.desync_asks(1000, rows)''')
        self.assertEqual(len(list(lua.globals().rows.values())), 201)
        lua.execute('gate.created_identities_status = function() return nil end; rows = {}; ticklog.desync_asks(1000, rows)')
        self.assertEqual(list(lua.globals().rows.values()), [])

    def test_rings_not_armed_write_nothing(self):
        rows, dumps = self.lua('')
        self.assertEqual(dumps, [])
        self.assertFalse(any('DESYNC_RING' in r or 'DESYNC_DAMAGE_RING' in r for r in rows))


if __name__ == '__main__':
    unittest.main()
