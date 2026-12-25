"""Recycling of the shared runtime IDs (native_gate_runtime_ids_recycle; lockstep_runtime_ids.h rrc_*): the probe's side. Its
arming rides gate.runtime_ids (the arming function is at LuaJIT's length limit), its cells ride the 'ids' input section (kind
0x49) and every admission hands every slot's cells to gate.runtime_ids_recycle_agree, whose receipt joins the declared state; the
long-session notices read high= (the highest slot the head stood on) before head=, which goes back to slots linked again.
Synthetic: the probe's blocks in LuaJIT (lupa) with a stand-in gate, no X4. The engine side has C tests as text
(test_lockstep_runtime_ids.h test_runtime_ids_recycle)."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import x4_widget_fake as fake  # noqa: E402
from test_native_gate_lobby_views import MP_BLOCK, PROBE, SESSION  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None

ROOT = Path(__file__).resolve().parents[1]
_START = PROBE.index('function ticklog.rid_limit_arm(base)')
_END_TEXT = "  refused=function(tick) gate.runtime_ids_recycle_refused(tick) end})\nend\n"
BLOCK = PROBE[_START:PROBE.index(_END_TEXT, _START) + len(_END_TEXT)]
DEFAULTS = (ROOT / 'tools/dev/native_gate_defaults.lua').read_text(encoding='utf-8')


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class RecycleProbe(unittest.TestCase):
    def run_block(self, config, base=65536, recycle_ok=1, wire3=True):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(f"""rows, calls, sections = {{}}, {{}}, {{}}
          function log(text) rows[#rows + 1] = text end
          ticklog = {{write = function(text) rows[#rows + 1] = text end}}
          wire3 = {'true' if wire3 else 'nil'}
          cfg = {config}
          function input_section(name, owner, adapter) sections[name] = {{owner = owner, adapter = adapter}} end
          gate = {{runtime_ids = function(b) calls[#calls + 1] = 'arm ' .. b return 1 end,
                   runtime_ids_limit = function(n) calls[#calls + 1] = 'limit ' .. n return 1 end,
                   runtime_ids_recycle = function(slot) calls[#calls + 1] = 'recycle ' .. slot return {recycle_ok} end,
                   runtime_ids_recycle_agree = function(tick, n, payloads, apart)
                     calls[#calls + 1] = 'agree ' .. tick .. ' ' .. n .. ' ' .. payloads .. (apart == 1 and ' apart' or '')
                     return receipt end,
                   runtime_ids_recycle_report = function(tick, budget) calls[#calls + 1] = 'report ' .. tick .. ' ' .. budget return 'cells' end,
                   runtime_ids_recycle_refused = function(tick) calls[#calls + 1] = 'refused ' .. tick end,
                   runtime_ids_recycle_status = function() return 'on=1 round=3' end}}
          receipt = 'RIDS_1|1|1|0|0|0|0000000000000000'""")
        lua.execute(BLOCK)
        return lua, lua.globals()

    def test_off_nothing_armed_no_section(self):
        lua, g = self.run_block('{slot = "p2"}')
        self.assertEqual(g.gate.runtime_ids(65536), 1)
        self.assertEqual(list(g.calls.values()), ['arm 65536'])
        self.assertIsNone(g.sections.ids)

    def test_on_arms_with_this_clients_slot_and_registers_the_ids_section(self):
        lua, g = self.run_block('{slot = "p3", native_gate_runtime_ids_recycle = true}')
        self.assertEqual(g.gate.runtime_ids(65536), 1)
        self.assertEqual(list(g.calls.values()), ['arm 65536', 'recycle 3'])
        self.assertEqual(list(g.rows.values()), ['RUNTIME_IDS_RECYCLE_ARMED slot=3'])
        self.assertEqual(g.sections.ids.owner, 'ids')

    def test_with_hot_join_armed_alike(self):
        """The join package carries the state (RRCS) and the gate holds the rounds through a join: no refusal."""
        lua, g = self.run_block('{slot = "p2", native_gate_runtime_ids_recycle = true, native_gate_join = true}')
        self.assertEqual(g.gate.runtime_ids(65536), 1)
        self.assertEqual(list(g.calls.values()), ['arm 65536', 'recycle 2'])
        self.assertEqual(list(g.rows.values()), ['RUNTIME_IDS_RECYCLE_ARMED slot=2'])

    def test_refused_by_the_gate_without_the_wire_or_in_observe_mode(self):
        for config, base, ok, wire3, why in (
                ('{slot = "p1", native_gate_runtime_ids_recycle = true}', 65536, 0, True, ''),
                ('{slot = "p1", native_gate_runtime_ids_recycle = true}', 65536, 1, False, ''),
                ('{slot = "p1", native_gate_runtime_ids_recycle = true}', 0, 1, True, ''),
                ('{slot = "p1", native_gate_runtime_ids_recycle = 1}', 65536, 1, True, '')):
            with self.subTest(config=config, base=base, wire3=wire3):
                lua, g = self.run_block(config, base, ok, wire3)
                self.assertEqual(g.gate.runtime_ids(base), 0)
                self.assertEqual(list(g.rows.values())[-1], 'RUNTIME_IDS_RECYCLE refused slot=1' + why)

    def test_the_section_hands_every_slots_cells_to_the_gate_and_returns_its_receipt(self):
        lua, g = self.run_block('{slot = "p1", native_gate_runtime_ids_recycle = true}')
        adapter = g.sections.ids.adapter
        inputs = lua.table_from({1: 'aa', 2: '', 3: 'bb'})
        self.assertEqual(adapter.apply(700, inputs, 3), 'RIDS_1|1|1|0|0|0|0000000000000000')
        self.assertEqual(list(g.calls.values())[-1], 'agree 700 3 aa,,bb')
        self.assertEqual(list(g.rows.values()), [])                     # no round decided yet: no row
        g.receipt = 'RIDS_1|1|2|f|3|701|00000000000000aa'
        adapter.apply(701, inputs, 3)
        adapter.apply(702, inputs, 3)                                   # the same round decided: its row once
        self.assertEqual(list(g.rows.values()), ['RUNTIME_IDS_RECYCLE tick=701 on=1 round=3'])
        self.assertEqual(adapter.proposal(705, 200), 'cells')
        adapter.refused(705)
        self.assertEqual(list(g.calls.values())[-2:], ['report 705 200', 'refused 705'])
        g.receipt = None
        with self.assertRaisesRegex(Exception, 'runtime ids recycling agreement refused'):
            adapter.apply(703, inputs, 3)

    def test_with_the_players_apart_the_gate_is_told_and_every_round_writes_its_row(self):
        lua, g = self.run_block('{slot = "p1", native_gate_runtime_ids_recycle = true}')
        adapter = g.sections.ids.adapter
        inputs = lua.table_from({1: '', 2: ''})
        g.receipt = 'RIDS_1|7|0|0|0|4100|0000000000000000'
        adapter.apply(4199, inputs, 2)
        self.assertEqual(list(g.calls.values())[-1], 'agree 4199 2 ,')
        self.assertEqual(list(g.rows.values()), [])
        lua.execute('ticklog.satt_has_split = true')
        for tick in (4200, 4201):
            adapter.apply(tick, inputs, 2)
        self.assertEqual(list(g.calls.values())[-1], 'agree 4201 2 , apart')
        g.receipt = 'RIDS_1|8|0|0|0|4100|0000000000000000'
        adapter.apply(4801, inputs, 2)
        self.assertEqual([row.split(' on=')[0] for row in g.rows.values()],
                         ['RUNTIME_IDS_RECYCLE tick=4200', 'RUNTIME_IDS_RECYCLE tick=4801'])

    def test_on_by_default_with_the_wire3_input(self):
        on = DEFAULTS[DEFAULTS.index('D.ON={'):DEFAULTS.index('D.CONFLICTS={')]
        self.assertIn("{'native_gate_runtime_ids_recycle',true,'native_gate_runtime_ids @wire3','freed shared runtime IDs come back", on)
        excluded = DEFAULTS[DEFAULTS.index('D.EXCLUDED={'):DEFAULTS.index('D.TUNING={')]
        self.assertNotIn("'native_gate_runtime_ids_recycle'", excluded)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class SharedUsedReadsHigh(unittest.TestCase):
    def read(self, status):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute('status = %r\ngate.runtime_ids_status = function() return status end\ncfg = {slot = "p1"}' % status)
        mp_menu = lua.execute(MP_BLOCK + '\nreturn mp_menu')
        return mp_menu.ids_read()

    def test_high_before_head(self):
        """With recycling the head goes back to slots linked again; the share used is the highest slot it stood on."""
        base = 'mode=set base=65536 installed=1 restored=0 stage=set failures=0 frame=9 head_before=845 head=1200000 tail=2097152 '
        self.assertEqual(self.read(base + 'limit=30408704 high=2000000 recycle=12:i:900000:3000:4:1'), (2000000, 30408704, 'set'))
        self.assertEqual(self.read(base + 'limit=30408704'), (1200000, 30408704, 'set'))   # a gate without the field


class JoinPackageCarriesTheState(unittest.TestCase):
    """The saver's recycling state rides the join package as the OPTIONAL section RRCS (103, v13; lockstep_join.h join_rrcs_rec):
    the launcher's reader (native_gate_join.read_package) takes a package with it and hands its bytes over; without recycling
    the package has no RRCS and is what it was."""
    @staticmethod
    def with_rrcs(package, payload):
        import hashlib
        import struct
        from test_native_gate_join import join
        body = bytearray(package[:-32])
        count = struct.unpack_from('<I', body, 12)[0]
        struct.pack_into('<I', body, 12, count+1)
        body += join.SECTION.pack(join.SEC_RRCS, len(payload)//16, len(payload), hashlib.sha256(payload).digest())+payload
        return bytes(body)+hashlib.sha256(bytes(body)).digest()

    @staticmethod
    def records(state, pad=0):
        import struct
        n = (8+len(state)+15)//16
        payload = bytearray(struct.pack('<Q', len(state))+state+bytes(n*16-8-len(state)))
        if pad:
            payload[-1] = pad
        return bytes(payload)

    def test_read_with_and_without(self):
        from test_native_gate_join import golden, join
        package = golden()
        self.assertNotIn('rrcs', join.read_package(package)['sections'])
        state = b'RRC1' + bytes(range(41))
        read = join.read_package(self.with_rrcs(package, self.records(state)))
        self.assertEqual(read['sections']['rrcs'], state)
        self.assertEqual(read['header']['sections'], join.read_package(package)['header']['sections']+1)

    def test_refused_shapes(self):
        from test_native_gate_join import golden, join
        package = golden()
        with self.assertRaisesRegex(join.JoinError, 'rrcs_shape'):
            join.read_package(self.with_rrcs(package, self.records(b'RRC1 state', pad=1)))   # padding not zero
        with self.assertRaisesRegex(join.JoinError, 'rrcs_shape'):
            join.read_package(self.with_rrcs(package, self.records(b'RRC1 state')+bytes(16)))   # more records than it needs
        with self.assertRaisesRegex(join.JoinError, 'section_head'):
            join.read_package(self.with_rrcs(golden(version=12), self.records(b'RRC1 state')))   # not before version 13


if __name__ == '__main__':
    unittest.main()
