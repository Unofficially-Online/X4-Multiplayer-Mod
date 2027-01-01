"""The desync record's runtime-ID rows (tools/dev/native_gate_probe.lua: ticklog.rid_ring_arm, ticklog.desync_rid_rows,
ticklog.rid_rows_after): with native_gate_desync_record (a default) and without native_gate_runtime_ids_rows, the gate's
runtime-ID row ring is armed but not written each step; at the first desync every PC writes the ring's rows of the steps
from DESYNC.parts before the first differing one (oldest first, behind a DESYNC_RID header), then the newer rows each step
until DESYNC.after. Three of the 9 Dec cross-PC splits parted in the rid part alone and no row named the allocation.

LuaJIT under lupa with a stand-in gate ring: this proves the Lua paths and the rows' order and window, not the gate's ring."""
from pathlib import Path
import re
import sys
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
PROBE = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
sys.path.insert(0, str(ROOT / 'tools/dev'))
import desync_explain  # noqa: E402


def chunk(name):
    """The text of `function ticklog.<name>(...)` up to its closing `end` at column 0."""
    m = re.search(r'^function ticklog\.%s\(.*?^end$' % re.escape(name), PROBE, re.S | re.M)
    assert m, name
    return m.group(0)


class DesyncRidRing(unittest.TestCase):
    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          cfg = {native_gate_desync_record = true, native_gate_runtime_ids = 'set', native_gate_created_identities = true}
          written = {}
          ticklog = {DESYNC = {parts = 600, after = 120}, write = function(row) written[#written + 1] = row end}
          ring = {count = 0, first = 0, armed = 0}   -- the gate's ring: rows of ticks with shared allocations
          function add_row(tick, next_id, key)
            ring[ring.count] = string.format('index=%d tick=%d next=%016x count=1 first=0 last=0 threads=1/0/0 seq=0 sum=0 keys=%s',
              ring.count, tick, next_id, key)
            ring.count = ring.count + 1
          end
          gate = {
            runtime_ids_rows = function() ring.armed = ring.armed + 1 return 1 end,
            runtime_ids_row = function(i)
              if i >= ring.count then return nil end
              if i < ring.first then return 'index=' .. i .. ' evicted=1' end
              return ring[i]
            end,
          }
        ''')
        for name in ('ring_end', 'rid_ring_arm', 'rid_ring_live', 'desync_rid_rows', 'rid_rows_after'):
            lua.execute(chunk(name))

    def test_arm_needs_the_record_and_set_mode(self):
        lua = self.lua
        self.assertTrue(lua.eval('ticklog.rid_ring_arm()'))
        self.assertEqual(lua.eval('ring.armed'), 1)
        lua.execute("ticklog.rid_ring = nil; cfg.native_gate_runtime_ids = 'observe'")
        self.assertFalse(lua.eval('ticklog.rid_ring_arm()'))
        lua.execute("cfg.native_gate_runtime_ids = 'set'; cfg.native_gate_desync_record = nil")
        self.assertFalse(lua.eval('ticklog.rid_ring_arm()'))
        self.assertEqual(lua.eval('ring.armed'), 1)

    def test_record_window_order_and_after(self):
        lua = self.lua
        lua.execute('for t = 1, 2000 do if t % 3 ~= 0 then add_row(t, 0x10000 + t, string.format("%08x:1", t)) end end')
        lua.execute('ring.first = ring.count - 1024')   # the gate keeps 1,024 rows
        out = lua.eval('ticklog.desync_rid_rows(1900)')
        rows = [out[i] for i in range(1, len(out) + 1)]
        self.assertTrue(rows[0].startswith('DESYNC_RID first=1900 rows='))
        ticks = [int(re.search(r' tick=(\d+)', r).group(1)) for r in rows[1:]]
        self.assertEqual(ticks, sorted(ticks))
        self.assertEqual(ticks[0], 1300)                # 1900 - 600, the oldest kept
        self.assertEqual(ticks[-1], 2000)
        self.assertEqual(int(rows[0].split('rows=')[1].split()[0]), len(rows) - 1)
        self.assertTrue(all(r.startswith('RUNTIME_IDS_ROW index=') for r in rows[1:]))
        # desync_explain reads these rows
        self.assertTrue(desync_explain.RID_ROW.search(rows[1]))
        # newer rows each step until DESYNC.after
        lua.execute('ticklog.desync_after = 2010; ticklog.last = 2005; add_row(2003, 0x20000, "0000abcd:1")')
        lua.execute('ticklog.rid_rows_after()')
        self.assertEqual(lua.eval('#written'), 1)
        self.assertIn('tick=2003', lua.eval('written[1]'))
        lua.execute('ticklog.rid_rows_after()')
        self.assertEqual(lua.eval('#written'), 1)       # nothing new: nothing written
        lua.execute('ticklog.last = 2011; add_row(2011, 0x20001, "0000abce:1"); ticklog.rid_rows_after()')
        self.assertEqual(lua.eval('#written'), 1)       # past DESYNC.after

    def test_ring_shorter_than_the_window(self):
        lua = self.lua
        lua.execute('for t = 1, 50 do add_row(t, t, "00000001:1") end; ring.first = 10')
        out = lua.eval('ticklog.desync_rid_rows(40)')
        self.assertEqual(len(out), 1 + 40)              # rows 10..49 (ticks 11..50); the evicted ones end the walk
        self.assertEqual(lua.eval('ticklog.rid_cursor'), 50)

    def test_the_ring_is_found_after_the_loads_reload(self):
        """Soak 11 Dec: the ring was armed before the load (step_load), the load's UI reload made a new ticklog without
        the flag, and the record at the rid split wrote no DESYNC_RID row. The record now asks the gate."""
        lua = self.lua
        self.assertFalse(lua.eval('ticklog.rid_ring_live()'))      # armed or not, an empty ring writes nothing
        lua.execute('for t = 1, 1500 do add_row(t, t, "61976b06:1") end; ring.first = ring.count - 1024')
        lua.execute('ticklog.rid_ring = nil')                       # the flag went with the reload
        self.assertTrue(lua.eval('ticklog.rid_ring_live()'))        # index 0 answers 'evicted=1': the ring holds rows
        self.assertTrue(lua.eval('ticklog.rid_ring'))
        out = lua.eval('ticklog.desync_rid_rows(1400)')
        self.assertTrue(out[1].startswith('DESYNC_RID first=1400 rows='))
        self.assertIn('keys=61976b06:1', out[2])
        # per-step rows already written: no second copy; no record: nothing
        lua.execute('ticklog.rid_ring = nil; cfg.native_gate_runtime_ids_rows = true')
        self.assertFalse(lua.eval('ticklog.rid_ring_live()'))
        lua.execute('cfg.native_gate_runtime_ids_rows = nil; cfg.native_gate_desync_record = nil')
        self.assertFalse(lua.eval('ticklog.rid_ring_live()'))
        lua.execute('cfg.native_gate_desync_record = true; gate.runtime_ids_row = nil')
        self.assertFalse(lua.eval('ticklog.rid_ring_live()'))       # a gate without the ring

    def test_a_late_callers_row_is_read_by_its_key(self):
        """A stack that missed the full caller table (lockstep_runtime_ids.h rid_callers_late) ends its row in late=1, after
        key=: the readers that name a RUNTIME_IDS_ROW key still find its stack."""
        import census_runtime_callers
        row = ('RUNTIME_IDS_CALLER tick=185998 phase=play thread=moveworker route=shared count=2 '
               'frames=5c0017,5c7a99,5c805b,5c8435,5ca2d6,c08120,b58ca9,106e3fb key=61976b06 late=1')
        m = desync_explain.CALLER.search(row)
        self.assertEqual((m.group(1), m.group(3)), ('5c0017,5c7a99,5c805b,5c8435,5ca2d6,c08120,b58ca9,106e3fb', '61976b06'))
        m = census_runtime_callers.KEY.search(row)
        self.assertEqual(m.group(6), '61976b06')
        self.assertTrue(census_runtime_callers.ROW.search(row))

    def test_probe_wires_the_ring(self):
        self.assertIn("elseif ticklog and ticklog.rid_ring_arm() then log('RUNTIME_IDS_ROWS_ARMED ring') end", PROBE)
        self.assertIn('if ticklog.rid_ring_live() then ticklog.emit(ticklog.desync_rid_rows(first)) end', PROBE)
        self.assertIn('elseif ticklog.rid_cursor then ticklog.rid_rows_after() end', PROBE)
        lua = LuaRuntime()
        why = lua.eval('function(s) local f, e = loadstring(s, "=native_gate_probe.lua") return e end')(PROBE)
        self.assertIsNone(why)


class DesyncMarks(unittest.TestCase):
    """ticklog.update_marks: the marks of the parted step, then of the step before and of the one behind it; each question
    goes on behind the last line of the one before, and there is a most lines. Behind them the far ships' marks of the 64 steps
    since the look before. The gate's answer is a stand-in; every fourth mark is a far ship's."""

    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          ticklog = {emit = function(rows) out = rows end}
          marks, asked = {}, 0   -- the step of each mark; five lines an answer
          gate = {path_parallel_status = function(what, key, from, to, behind)
            asked = asked + 1
            local text = {}
            for n = behind + 1, #marks do
              if marks[n] >= from and marks[n] <= to and #text < 5 and (key == '0' or key == 'far' and n % 4 == 0) then
                text[#text + 1] = string.format('UPDATE_MARK tick=%d key=%x sums=1.2 at=%d', marks[n], n, n)
              end
            end
            return #text > 0 and table.concat(text, '\\n') or nil
          end}
        ''')
        for name in ('MARKS_MAX', 'MARKS_FAR_MAX'):
            lua.execute(f'ticklog.{name}=' + re.search(rf'^ticklog\.{name}=(\d+)', PROBE, re.M).group(1))
        lua.execute(chunk('update_marks'))

    def test_each_mark_once_the_parted_step_first(self):
        lua = self.lua
        lua.execute('for n = 1, 40 do marks[n] = 98 + math.floor((n - 1) / 8) end; ticklog.update_marks(100)')
        rows = list(lua.eval('out').values())
        self.assertEqual(rows[0], 'DESYNC_MARKS first=100')
        steps = [int(re.search(r' tick=(\d+)', r).group(1)) for r in rows[1:]]
        self.assertEqual(steps, [100] * 8 + [99] * 8 + [101] * 8 + [98] * 2)      # the last two: the far ones of the step before those
        self.assertEqual(len(set(rows)), 27)
        self.assertEqual(lua.eval('asked'), 11)         # two answers and an empty one a step; one and an empty one for the far ones

    def test_the_far_ships_of_the_steps_since_the_look_before(self):
        lua = self.lua
        lua.execute('for n = 1, 400 do marks[n] = 30 + math.floor((n - 1) / 4) end; ticklog.update_marks(100)')
        rows = list(lua.eval('out').values())[1:]
        far = [int(re.search(r' tick=(\d+)', r).group(1)) for r in rows[12:]]
        self.assertEqual(far, list(range(36, 99)))      # 64 steps before the parted one to two before it, one far ship a step
        self.assertEqual(len(set(rows)), len(rows))

    def test_the_first_steps_of_a_game_have_no_look_before(self):
        lua = self.lua
        lua.execute('for n = 1, 8 do marks[n] = 1 + math.floor((n - 1) / 4) end; ticklog.update_marks(2)')
        self.assertEqual(len(list(lua.eval('out').values())), 9)

    def test_a_busy_place_ends_at_the_most_lines(self):
        lua = self.lua
        lua.execute('for n = 1, 9000 do marks[n] = 100 end; ticklog.update_marks(100)')
        self.assertLess(lua.eval('#out'), 3010)

    def test_no_marks_no_row(self):
        self.lua.execute('ticklog.update_marks(100)')
        self.assertIsNone(self.lua.eval('out'))


class RouteMarks(unittest.TestCase):
    """The ways worked out round the parted step come first, then those of the 64 steps before; three lines each."""

    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute('''
          ticklog = {emit = function(rows) out = rows end}
          ways = {}   -- the step of each way; two ways an answer
          gate = {path_parallel_status = function(what, from, to, behind)
            assert(what == 'routes')
            local text = {}
            for n = behind + 1, #ways do
              if ways[n] >= from and ways[n] <= to and #text < 6 then
                for part = 0, 1 do text[#text + 1] = string.format('ROUTE_THINGS tick=%d key=%x part=%d 1/2', ways[n], n, part) end
                text[#text + 1] = string.format('ROUTE_MARK tick=%d key=%x at=%d', ways[n], n, n)
              end
            end
            return #text > 0 and table.concat(text, '\\n') or nil
          end}
        ''')
        lua.execute('ticklog.WAYS_MAX=' + re.search(r'^ticklog\.WAYS_MAX=(\d+)', PROBE, re.M).group(1))
        lua.execute(chunk('route_marks'))

    def test_the_parted_step_first_and_each_way_once(self):
        self.lua.execute('for n = 1, 100 do ways[n] = n + 10 end; ticklog.route_marks(100)')
        rows = list(self.lua.eval('out').values())
        self.assertEqual(rows[0], 'DESYNC_ROUTES first=100')
        steps = [int(re.search(r' tick=(\d+)', r).group(1)) for r in rows[1:] if r.startswith('ROUTE_MARK')]
        self.assertEqual(steps, [99, 100, 101] + list(range(36, 99)))
        self.assertEqual(len(set(rows)), 1 + 3 * 66)

    def test_a_busy_place_ends_at_the_most_lines_and_none_has_no_row(self):
        self.lua.execute('ticklog.route_marks(100)')
        self.assertIsNone(self.lua.eval('out'))
        self.lua.execute('for n = 1, 9000 do ways[n] = 100 end; ticklog.route_marks(100)')
        self.assertLess(self.lua.eval('#out'), 1510)

    def test_what_an_unlike_ship_asked_for_is_told_once(self):
        lua = self.lua
        lua.execute('''
          emitted = 0; ticklog.emit = function(rows) out = rows; emitted = emitted + 1 end
          -- 'ab' chases 'cd', which flies round a station; each has a line an answer
          asked = {}
          gate.path_parallel_status = function(what, keys, from, to, behind)
            assert(what == 'whole' and from == 4 and to == 19)
            asked[#asked + 1] = keys
            if behind > 0 then return nil end
            if keys == 'ab' then return 'UPDATE_MARK tick=4 key=ab at=1\\nUPDATE_ASKS key=ab asks=19/cd>7f:1,4/0>7f:2 at=1' end
            if keys == 'cd' then return 'UPDATE_MARK tick=4 key=cd at=2\\nUPDATE_ASKS key=cd asks=14/ab>7f:1,14/ef>7f:1 at=2' end
          end''')
        lua.execute('ticklog.ASKS_MAX=' + re.search(r'^ticklog\.ASKS_MAX=(\d+)', PROBE, re.M).group(1))
        lua.execute(chunk('update_asks'))
        lua.execute("ticklog.update_asks('ab', 14, 19); ticklog.update_asks('cd', 14, 19); ticklog.update_asks('ab', 14, 19)")
        self.assertEqual(list(lua.eval('asked').values()), ['ab', 'ab', 'cd', 'cd', 'ef'])
        self.assertEqual(lua.eval('emitted'), 1)
        self.assertEqual([r.split(' ')[0] + r[r.index(' key='):][:7] for r in lua.eval('out').values()],
                         ['UPDATE_MARK key=ab', 'UPDATE_ASKS key=ab', 'UPDATE_MARK key=cd', 'UPDATE_ASKS key=cd'])

    def test_the_short_marks_of_the_steps_before(self):
        lua = self.lua
        lua.execute('''
          gate.path_parallel_status = function(what, from, to, behind)
            assert(what == 'shorts' and from == 36 and to == 101)
            local step = from + behind
            return step <= to and string.format('MARKS_SHORT tick=%d ships=ab:123456789abc at=%d', step, behind + 1) or nil
          end''')
        lua.execute('ticklog.SHORTS_MAX=' + re.search(r'^ticklog\.SHORTS_MAX=(\d+)', PROBE, re.M).group(1))
        lua.execute(chunk('marks_short'))
        lua.execute('ticklog.marks_short(100)')
        rows = list(lua.eval('out').values())
        self.assertEqual((rows[0], len(rows)), ('DESYNC_SHORTS first=100', 67))
        lua.execute('ticklog.SHORTS_MAX = 9; ticklog.marks_short(100)')
        rows = list(lua.eval('out').values())
        self.assertEqual((len(rows), rows[-1]), (11, 'MARKS_SHORT_CUT lines=9'))


if __name__ == '__main__':
    unittest.main()
