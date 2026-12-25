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
          ticklog = {DESYNC = {parts = 600, after = 120, first_whole = 10}, last = 2000, parts_ring = {},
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
                                 'script|C:/x4/example/x4lan-script-ring.txt', 'damage'])
        self.assertIn('DESYNC_RING first=1951 kind=script ok=1 rows=9 evicted=0 cut=0 bytes=900', rows)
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
        kinds = re.findall(r"'(event|view|script|timer)'\}", PROBE)
        self.assertEqual({f'x4lan-{kind}-ring.txt' for kind in kinds} | {'x4lan-damage-ring.txt'}, set(report.RING_FILES))

    def test_rings_not_armed_write_nothing(self):
        rows, dumps = self.lua('')
        self.assertEqual(dumps, [])
        self.assertFalse(any('DESYNC_RING' in r or 'DESYNC_DAMAGE_RING' in r for r in rows))


if __name__ == '__main__':
    unittest.main()
