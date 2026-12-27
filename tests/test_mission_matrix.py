"""tools/dev/mission_matrix.py: the plans it writes, the rows it reads, the verdicts (no game involved)."""
import contextlib
import importlib.util
import io
import re
import sys
import tempfile
import unittest
import xml.dom.minidom
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))   # session() puts its own ROOT there, which a test here replaces
spec = importlib.util.spec_from_file_location('mission_matrix', ROOT / 'tools/dev/mission_matrix.py')
matrix = importlib.util.module_from_spec(spec)
spec.loader.exec_module(matrix)


def row(name, slot, value):
    return "[Scripts] 12.5 *** Context:md.X4LAN_UiReplay.MtEnd: [X4LAN] MT_RESULT type=%s slot=%d player=0x1 value=%s took=5 time=12.5 text=null\n" % (name, slot, value)


class Plans(unittest.TestCase):
    def test_every_client_holds_every_offer_and_only_its_own_accepts(self):
        plans, end = matrix.plans(['flyto', 'collect'], 2)
        offers = [e for e in plans[0] if e[1] == 'mt_offer']
        self.assertEqual(offers, [e for e in plans[1] if e[1] == 'mt_offer'])       # the probe's own call: the same tick everywhere
        self.assertEqual([(e[2], e[3]) for e in offers], [('flyto', 1), ('flyto', 2), ('collect', 1), ('collect', 2)])
        self.assertEqual([e for e in plans[0] if e[1] == 'mt_accept'], [(120, 'mt_accept', 'flyto', 1), (1320, 'mt_accept', 'collect', 1)])
        self.assertEqual([e for e in plans[1] if e[1] == 'mt_accept'], [(720, 'mt_accept', 'flyto', 2), (1920, 'mt_accept', 'collect', 2)])
        self.assertEqual(end, matrix.START + 4 * matrix.SPACING + matrix.SPACING)
        # one test at a time: the tests of two players never overlap (a shared standing would answer for both)
        ticks = [e[0] for e in offers]
        self.assertTrue(all(b - a == matrix.SPACING for a, b in zip(ticks, ticks[1:])))

    def test_the_script_is_a_lua_table_per_client(self):
        text, _ = matrix.script(['target'], 3)
        self.assertEqual(text, "{{{60,'mt_offer','target',1},{120,'mt_accept','target',1},{660,'mt_offer','target',2},{1260,'mt_offer','target',3}},"
                               "{{60,'mt_offer','target',1},{660,'mt_offer','target',2},{720,'mt_accept','target',2},{1260,'mt_offer','target',3}},"
                               "{{60,'mt_offer','target',1},{660,'mt_offer','target',2},{1260,'mt_offer','target',3},{1320,'mt_accept','target',3}}}")

    def test_a_type_with_ops_of_its_own(self):
        plans, _ = matrix.plans(['deploy'], 2)
        # the stock for the ship is the probe's own call (every client), the launch is the player's own
        self.assertIn((180, 'launch_stock', 1, 'eq_arg_satellite_01_macro', 1), plans[0])
        self.assertIn((180, 'launch_stock', 1, 'eq_arg_satellite_01_macro', 1), plans[1])
        self.assertIn((330, 'launch', 'satellite', 'eq_arg_satellite_01_macro'), plans[0])
        self.assertNotIn((330, 'launch', 'satellite', 'eq_arg_satellite_01_macro'), plans[1])
        self.assertIn((930, 'launch', 'satellite', 'eq_arg_satellite_01_macro'), plans[1])
        self.assertIn((780, 'launch_stock', 2, 'eq_arg_satellite_01_macro', 1), plans[0])

    def test_every_type_has_its_md_cue_and_the_ops_exist(self):
        md = xml.dom.minidom.parse(str(ROOT / 'tools/dev/native_gate_ui_replay.xml'))
        checks = {c.getAttribute('value') for c in md.getElementsByTagName('check_value')}
        refs = {c.getAttribute('ref') for c in md.getElementsByTagName('cue') if c.getAttribute('ref')}
        for name, (library, _, _) in matrix.TYPES.items():
            self.assertIn("$Type == '%s'" % name, checks)
            self.assertIn('md.' + library, refs)
        core = (ROOT / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        self.assertIn("op=='mt_offer'", core)
        self.assertIn("op=='mt_accept'", core)
        self.assertTrue(re.search(r"K\.CANONICAL=\{[^}]*mt_offer=true", core))      # the offer is the probe's own call


class Table(unittest.TestCase):
    def verdicts(self, client1, client2, types=('flyto', 'destroy'), run=None):
        with tempfile.TemporaryDirectory() as folder:
            logs = []
            for i, rows in enumerate((client1, client2)):
                path = Path(folder) / ('c%d.log' % i)
                path.write_text(''.join(rows), encoding='latin-1')
                logs.append(path)
            out = io.StringIO()
            with contextlib.redirect_stdout(out):
                failed = matrix.table(logs, list(types), 2, run)
            return failed, out.getvalue()

    def test_player_two_must_match_player_one(self):
        good = [row('flyto', 1, '1'), row('flyto', 2, '1'), row('destroy', 1, '-1'), row('destroy', 2, '-1')]
        failed, text = self.verdicts(good, good)
        self.assertEqual(failed, 0, text)
        self.assertIn('2 of 2 tests passed', text)
        bad = [row('flyto', 1, '1'), row('flyto', 2, 'timeout'), row('destroy', 1, '-1'), row('destroy', 2, '-1')]
        failed, text = self.verdicts(bad, bad)
        self.assertEqual(failed, 1, text)
        self.assertIn('FAIL: player 2', text)

    def test_a_wrong_reference_blames_the_test(self):
        rows = [row('flyto', 1, 'timeout'), row('flyto', 2, 'timeout'), row('destroy', 1, '-1'), row('destroy', 2, '-1')]
        failed, text = self.verdicts(rows, rows)
        self.assertEqual(failed, 1, text)
        self.assertIn('REFERENCE FAILED', text)

    def test_a_missing_row_and_clients_that_differ_fail(self):
        one = [row('flyto', 1, '1'), row('flyto', 2, '1'), row('destroy', 1, '-1')]
        failed, text = self.verdicts(one, one)
        self.assertEqual(failed, 1, text)
        self.assertIn('no row', text)
        other = [row('flyto', 1, '1'), row('flyto', 2, '1'), row('destroy', 1, '-1'), row('destroy', 2, '-1')]
        failed, text = self.verdicts(other, one)
        self.assertGreaterEqual(failed, 1, text)
        self.assertIn('different rows', text)

    def test_the_first_row_of_a_test_counts(self):
        rows = [row('flyto', 1, '1'), row('flyto', 1, 'timeout'), row('flyto', 2, '1'), row('destroy', 1, '-1'), row('destroy', 2, '-1')]
        self.assertEqual(self.verdicts(rows, rows)[0], 0)

    def test_a_split_or_an_error_row_of_the_run_fails(self):
        rows = [row('flyto', 1, '1'), row('flyto', 2, '1'), row('destroy', 1, '-1'), row('destroy', 2, '-1')]
        with tempfile.TemporaryDirectory() as run:
            (Path(run) / 'desyncs.log').write_text('16:00:00 NATIVE_GATE STALL tick=5\n', encoding='utf-8')
            self.assertEqual(self.verdicts(rows, rows, run=run)[0], 0)             # a stall is no split
            (Path(run) / 'desyncs.log').write_text('16:00:00 NATIVE_GATE DESYNC tick=5 slots=2 first=5 mismatches=1\n', encoding='utf-8')
            failed, text = self.verdicts(rows, rows, run=run)
            self.assertEqual(failed, 1, text)
            self.assertIn('the clients split', text)
            (Path(run) / 'desyncs.log').write_text('', encoding='utf-8')
            (Path(run) / 'errors.log').write_text('client1 [=ERROR=] something\n', encoding='utf-8')
            self.assertEqual(self.verdicts(rows, rows, run=run)[0], 1)



def op_row(tick, op, result, ok='true'):
    return "[=ERROR=] 30.0 [X4LAN] NATIVE_GATE UI_REPLAY_SCRIPT tick=%d op=%s ok=%s result=%s\n" % (tick, op, ok, result)


class Offers(unittest.TestCase):
    def test_only_the_player_under_test_has_a_plan(self):
        text, end = matrix.offers_script(2, 2, 2)
        self.assertEqual(text, "{{},{{700,'offers_list'},{760,'offer_accept_next'},{910,'mis_new'},{940,'mis_abort_new'},"
                               "{1060,'offer_accept_next'},{1210,'mis_new'},{1240,'mis_abort_new'}}}")
        self.assertEqual(end, 760 + 2 * matrix.OFFER_SPACING)

    def read(self, lines):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'c.log'
            path.write_text(''.join(lines), encoding='latin-1')
            return matrix.read_offers(path)

    def test_an_offer_its_mission_and_the_errors_between(self):
        got = self.read([op_row(700, 'offers_list', 'n=3 1:generic/destroy:argon'),
                         "[=ERROR=] 1.0 Error in MD cue md.Before.The.First: not counted\n",
                         op_row(760, 'offer_accept_next', 'accepted generic/destroy argon Shakedown'),
                         "[=ERROR=] 31.0 Error in MD cue md.GM_Destroy.Start: something\n",
                         op_row(910, 'mis_new', 'new=1 Shakedown'), op_row(940, 'mis_abort_new', 'aborted=1'),
                         op_row(1060, 'offer_accept_next', 'accepted generic/patrol terran Peace'),
                         op_row(1210, 'mis_new', 'new=0 '), op_row(1240, 'mis_abort_new', 'aborted=0'),
                         op_row(1360, 'offer_accept_next', 'none'), op_row(1510, 'mis_new', 'new=0 '), op_row(1540, 'mis_abort_new', 'aborted=0')])
        self.assertEqual([(e['offer'], e['started'], e['errors']) for e in got],
                         [('generic/destroy argon Shakedown', 1, 1), ('generic/patrol terran Peace', 0, 0)])   # 'none' is no offer

    def test_a_player_that_does_worse_than_the_first_fails(self):
        def entry(name, started, errors=0):
            return {'offer': name, 'started': started, 'errors': errors, 'refused': False, 'missions': ''}
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            same = matrix.offers_table({1: [entry('a', 1), entry('b', 1)], 2: [entry('a', 1), entry('b', 1)]})
            worse = matrix.offers_table({1: [entry('a', 1), entry('b', 1)], 2: [entry('a', 0), entry('b', 1, 2)]})
            other = matrix.offers_table({1: [entry('a', 0)], 2: [entry('a', 0), entry('c', 1)]})   # nothing to compare a new offer with
        self.assertEqual((same, worse, other), (0, 2, 0), out.getvalue())
        self.assertIn('NO MISSION', out.getvalue())
        self.assertIn('not offered', out.getvalue())


class Real(unittest.TestCase):
    def test_the_plan_takes_one_offer_and_goes_from_target_to_target(self):
        text, end = matrix.real_script(2, 2, 'Steady_Trigger', 2, 500)
        self.assertEqual(text, "{{},{{700,'offers_list'},{730,'account'},{760,'offer_accept_named','Steady_Trigger'},{910,'mis_look'},"
                               "{940,'mis_goto',500},{985,'mis_target'},{1000,'aim_fire',1},{1210,'aim_fire',0},"
                               "{1240,'mis_goto',500},{1285,'mis_target'},{1300,'aim_fire',1},{1510,'aim_fire',0},"
                               "{1540,'mis_list'},{1570,'account'}}}")
        self.assertEqual(end, 1600)

    def test_the_rows_of_a_finished_mission(self):
        with tempfile.TemporaryDirectory() as folder:
            path = Path(folder) / 'c.log'
            path.write_text(''.join([
                op_row(760, 'offer_accept_named', 'accepted generic/destroy paranid Steady'),
                "[=ERROR=] 31.0 [X4LAN] MT_GOTO slot=2 player=0x1 ship=0x2 target=0x3 macro=mine owner=xenon hull=10 sector=Far distance=500m time=31\n",
                "[=ERROR=] 40.0 [X4LAN] MT_REAL end=completed name=Steady Trigger reward=12000Cr player=0x1 money=500Cr time=40\n",
                "[=ERROR=] 41.0 Error in MD cue md.Some.Cue: something\n",
                op_row(1570, 'account', '50000')]), encoding='latin-1')
            ends, flights, ops, errors = matrix.read_real(path)
        self.assertEqual(ends, [('completed', 'Steady Trigger', '12000Cr', '0x1', '500Cr', '40')])
        self.assertEqual([row[:4] for row in flights], [('2', '0x1', '0x2', '0x3')])
        self.assertEqual([(op, result) for _, op, _, result in ops], [('offer_accept_named', 'accepted generic/destroy paranid Steady'), ('account', '50000')])
        self.assertEqual(errors, 1)


class Splits(unittest.TestCase):
    def test_every_session_carries_the_diagnostic_rows_unless_the_caller_set_them(self):
        self.assertEqual(matrix.with_diagnostics([]), list(matrix.DIAGNOSTIC_SETS))
        self.assertEqual(matrix.with_diagnostics(['native_gate_swarm_seed=true']), ['native_gate_swarm_seed=true'] + list(matrix.DIAGNOSTIC_SETS))
        self.assertEqual(matrix.with_diagnostics(['native_gate_digest_parts={1,5}']),
                         ['native_gate_digest_parts={1,5}', 'native_gate_runtime_ids_rows=true'])

    def test_a_split_is_named_by_the_parts_and_the_runtime_id_keys_that_differ(self):
        def log(rid, world, keys_before, keys_at):
            return ''.join([
                "[=ERROR=] 1.0 [X4LAN] NATIVE_GATE DIGEST_PARTS tick=41 sample=aa pilot=bb rid=11 world=22 hash=33\n",
                "[=ERROR=] 1.0 [X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=40 tick=41 next=0000000000000001 count=3 seq=1 sum=2 keys=%s\n" % keys_before,
                "[=ERROR=] 1.1 [X4LAN] NATIVE_GATE DIGEST_PARTS tick=42 sample=aa pilot=bb rid=%s world=%s hash=%s%s\n" % (rid, world, rid, world),
                "[=ERROR=] 1.1 [X4LAN] NATIVE_GATE RUNTIME_IDS_ROW index=41 tick=42 next=0000000000000001 count=3 seq=1 sum=2 keys=%s\n" % keys_at,
                "[=ERROR=] 1.2 [X4LAN] NATIVE_GATE DIGEST_PARTS tick=43 sample=cc pilot=bb rid=99 world=22 hash=77\n"])
        with tempfile.TemporaryDirectory() as folder:
            one, two, bare = Path(folder) / 'c1.log', Path(folder) / 'c2.log', Path(folder) / 'c3.log'
            one.write_text(log('11', '22', 'aaaa0001:2,bbbb0002:1', 'cccc0003:4'), encoding='latin-1')
            two.write_text(log('12', '22', 'aaaa0001:1,bbbb0002:1', 'cccc0003:4,dddd0004:1'), encoding='latin-1')
            bare.write_text("[=ERROR=] 1.0 [X4LAN] NATIVE_GATE STATUS tick=42\n", encoding='latin-1')
            line = '21:50:16 NATIVE_GATE DESYNC tick=42 slots=2 first=42 mismatches=1'
            self.assertEqual(matrix.split_note([one, two], line), [
                '  at tick 42 the clients differ in: rid',
                '  runtime IDs, tick 41, key aaaa0001: 2 / 1',
                '  runtime IDs, tick 42, key dddd0004: 0 / 1'])
            # The same rows on both: said so. No rows at all, or no tick in the line: nothing.
            self.assertEqual(matrix.split_note([one, one], line), [
                '  at tick 42 the clients differ in: no part (only the whole)',
                '  runtime IDs: the same keys the same number of times in ticks 41 and 42'])
            self.assertEqual(matrix.split_note([bare, bare], line), [])
            self.assertEqual(matrix.split_note([one, two], 'no tick here'), [])
            self.assertEqual(matrix.split_note([Path(folder) / 'missing.log'], line), [])


if __name__ == '__main__':
    unittest.main()


class RelayTickTests(unittest.TestCase):
    """mission_matrix.session waits by the game: the relay's latest tick from the end of its log."""

    def test_the_latest_tick_from_the_end_of_the_relay_log(self):
        import tempfile
        with tempfile.TemporaryDirectory() as d:
            Path(d, 'relay.log').write_text('start\n' + ''.join('NATIVE_GATE tick=%d failure=none done=False\n' % t for t in range(1, 5000)))
            self.assertEqual(matrix.relay_tick(d), 4999)
            self.assertIsNone(matrix.relay_tick(Path(d) / 'none'))
        self.assertIsNone(matrix.relay_tick(None))

    def test_session_forwards_mode_to_build_play_overlay(self):
        import argparse
        import subprocess
        from unittest import mock
        captured = {}

        def fake_run(cmd, **kwargs):
            captured['cmd'] = cmd
            return subprocess.CompletedProcess(cmd, 2, stdout='', stderr='stop')

        with tempfile.TemporaryDirectory() as d:
            args = argparse.Namespace(
                first_profile=None, beside=False, snapshot=Path(d) / 's.xml.gz',
                session=Path(d) / 's.json', gate_dll=Path(d) / 'g.dll',
                players=2, mode='factions', set=[],
            )
            with mock.patch.object(matrix.subprocess, 'run', side_effect=fake_run), \
                 mock.patch.object(matrix, 'ROOT', Path(d)):
                matrix.session(args, '{}', 100, lambda logs: True, lambda logs, r: 0, 'test')
        idx = captured['cmd'].index('--mode')
        self.assertEqual(captured['cmd'][idx + 1], 'factions')
