"""tools/dev/test_missions.py and the test missions' files (synthetic: plans, overlay files, the verdict on made-up rows;
no X4)."""
import importlib.util
from pathlib import Path
import re
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
spec = importlib.util.spec_from_file_location('test_missions_tool', DEV / 'test_missions.py')
tm = importlib.util.module_from_spec(spec)
spec.loader.exec_module(tm)
import native_gate_ui_replay_plans as replay_plans  # noqa: E402

CANONICAL = {'tm_offer', 'tm_drive', 'tm_look', 'tm_ping', 'sector_warp'}


def row(**f):
    text = ' '.join('%s=%s' % kv for kv in f.items())
    return '[=ERROR=] 1.00 [X4LAN] TESTMISSION ' + text


class FilesTests(unittest.TestCase):
    def test_wanted_only_when_set_true(self):
        self.assertTrue(tm.wanted(['native_gate_x=1', 'native_gate_test_missions=true']))
        self.assertFalse(tm.wanted(['native_gate_test_missions=false']))
        self.assertFalse(tm.wanted(None))
        self.assertFalse(tm.wanted([]))

    def test_ship_puts_the_ops_after_the_mission_bot(self):
        order = ['ui/native_gate_defaults.lua', 'ui/native_gate_mission_bot.lua', 'ui/native_gate_bot_a.lua', 'ui/native_gate_bot_z.lua',
                 'ui/native_gate_chat.lua', 'ui/native_gate_probe.lua']
        with tempfile.TemporaryDirectory() as out:
            new = tm.ship(out, order)
            self.assertTrue((Path(out) / tm.MD_FILE).is_file())
            self.assertTrue((Path(out) / tm.LUA_FILE).is_file())
        self.assertEqual(new.index(tm.LUA_FILE), order.index('ui/native_gate_bot_z.lua') + 1)
        self.assertLess(new.index(tm.LUA_FILE), new.index('ui/native_gate_probe.lua'))
        self.assertEqual(new.count(tm.LUA_FILE), 1)

    def test_the_md_is_ours_and_references_libraries_only(self):
        text = (DEV / 'native_gate_test_missions.xml').read_text(encoding='utf-8')
        root = ET.fromstring(text)
        # judged by the player references as a stock script is (native_gate_player_refs.OURS must not match the name)
        import native_gate_player_refs as refs
        self.assertIsNone(refs.OURS.search(root.get('name')))
        # each step waits in a stock library by reference
        refs_used = {c.get('ref') for c in root.iter('cue') if c.get('ref')}
        self.assertTrue(refs_used <= {'md.LIB_Generic.ApproachObject_Handler', 'md.LIB_Generic.ApproachLocation_Handler',
                                      'md.LIB_Generic.ReachedSector', 'md.RML_DeployInPlace.DeployInPlace'}, refs_used)
        # every id with an M_ cue of its own and a drive branch where tm_drive does its step
        for m, (_, _, kind, drives) in tm.MISSIONS.items():
            if kind == 'shared':                  # nobody's step: its own root cue, no offer
                self.assertIn('<cue name="Shared"', text)
                continue
            self.assertIn("$Id == '%s'" % m, text)
            if kind == 'drive':
                self.assertRegex(text, r"\$Id == '%s'( and \$Step == \d)? and @\$\w+\.exists" % m)
        # every id the MD knows is one the ops and the runner know
        ids = set(re.findall(r"'(\w+)'", re.search(r'name="\$Ids" exact="\[([^]]*)\]"', text).group(1)))
        self.assertEqual(ids, {m for m, row in tm.MISSIONS.items() if row[2] != 'shared'})
        lua = (DEV / 'native_gate_test_missions.lua').read_text(encoding='utf-8')
        self.assertEqual(set(re.findall(r'(\w+) = true', re.search(r'M\.IDS = \{([^}]*)\}', lua).group(1))), set(tm.MISSIONS))


class PlanTests(unittest.TestCase):
    CELLS = 'approach_object,approach_area:1,2:fresh,save1,save2'

    def test_cells(self):
        cells = tm.parse_cells(self.CELLS + ';enter_sector:2:host_other')
        self.assertEqual(len(cells), 13)
        self.assertEqual(tm.chain_length(cells), 3)
        self.assertNotIn(('enter_sector', 2, 'host_other'), tm.runnable(cells))
        with self.assertRaises(SystemExit):
            tm.parse_cells('nope:1:fresh')

    def test_every_canonical_entry_in_every_plan(self):
        cells = tm.parse_cells(self.CELLS)
        for index in range(3):
            plans, last, _ = tm.session_plans(cells, index, 2)
            canon = [sorted(tuple(e) for e in plan if e[1] in CANONICAL) for plan in plans]
            self.assertEqual(canon[0], canon[1], 'session %d' % index)
            replay_plans.check_text(tm.lua(plans))
            self.assertTrue(all(e[0] <= last for plan in plans for e in plan))

    def test_accepts_in_the_owners_plan_and_saves_by_client_1(self):
        cells = tm.parse_cells(self.CELLS)
        plans, _, _ = tm.session_plans(cells, 0, 2)
        for k, plan in enumerate(plans, 1):
            self.assertTrue(all(e[3] == k for e in plan if e[1] == 'tm_accept'))
        self.assertEqual([e[2] for e in plans[0] if e[1] == 'mp_save'], ['tmA'])
        self.assertEqual([e for e in plans[1] if e[1] == 'mp_save'], [])
        b, _, _ = tm.session_plans(cells, 1, 2)
        self.assertEqual([e[2] for e in b[0] if e[1] == 'mp_save'], ['tmB'])
        c, _, _ = tm.session_plans(cells, 2, 2)
        self.assertEqual([e for e in c[0] if e[1] == 'mp_save'], [])
        drives = lambda p, tag: {(e[2], e[3]) for e in p if e[1] == 'tm_drive' and e[4] == tag}
        self.assertEqual(drives(plans[0], 'f'), {(m, k) for m in ('approach_object', 'approach_area') for k in (1, 2)})
        self.assertEqual(drives(b[0], 's1'), drives(plans[0], 'f'))
        self.assertEqual(drives(c[0], 's2'), drives(plans[0], 'f'))
        self.assertFalse(drives(b[0], 's2') | drives(plans[0], 's1'))

    def test_players_apart_unless_together(self):
        cells = tm.parse_cells('approach_object:1,2:fresh')
        plans, _, notes = tm.session_plans(cells, 0, 2)
        self.assertTrue(any(e[1] == 'sector_warp' and e[2] == 2 for e in plans[0]))
        plans, _, _ = tm.session_plans(cells, 0, 2, together=True)
        self.assertFalse(any(e[1] == 'sector_warp' for e in plans[0]))

    def test_targets_of_one_player_lie_apart(self):
        # the approach targets (the ones a drive finishes by proximity): no two at one place
        places = {(axis, tm.FAR.get(m, tm.KM)) for (m, tag), axis in tm.AXES.items()}
        self.assertEqual(len(places), len(tm.AXES))
        self.assertEqual(len(set(tm.SECTORS.values())), len(tm.SECTORS))


class VerdictTests(unittest.TestCase):
    def facts(self, lines, clients=2, desyncs=()):
        rows = tm.rows_of(lines)
        return {'run': 'x', 'clients': clients, 'rows': [rows] * clients, 'script': [], 'hashes': [{}] * clients,
                'md_errors': [[]] * clients, 'component0': [[]] * clients, 'desyncs': list(desyncs), 'errors': [], 'summary': {}}

    def a_rows(self, tag):
        return [row(id='approach_object', tag=tag, slot=2, state=s, step=1, scope='ok', refs='var:ok', time=1) for s in ('offered', 'accepted', 'step1')]

    def test_fresh_pass_and_fail(self):
        cell = ('approach_object', 2, 'fresh')
        a = self.a_rows('f') + [row(id='approach_object', tag='f', slot=2, state='done', step=1, scope='ok', refs='var:ok', time=9)]
        self.assertEqual(tm.verdict(cell, [self.facts(a)])[0], 'PASS')
        result, why, _ = tm.verdict(cell, [self.facts(self.a_rows('f'))])
        self.assertEqual(result, 'FAIL')
        self.assertIn('no done row', why)

    def test_save1_needs_done_in_b(self):
        cell = ('approach_object', 2, 'save1')
        a = self.facts(self.a_rows('s1'))
        b_dead = self.facts([row(id='approach_object', tag='s1', slot=2, state='look', step=1, scope='ok', refs='var:ok,lib:null', time=3),
                             row(id='approach_object', tag='s1', slot=2, state='drive', step=1, to='object', time=4)])
        result, why, notes = tm.verdict(cell, [a, b_dead])
        self.assertEqual(result, 'FAIL')
        self.assertIn('session B', why)
        self.assertIn('lib:null', notes)
        b_ok = self.facts([row(id='approach_object', tag='s1', slot=2, state='done', step=1, scope='ok', refs='var:ok', time=5)])
        self.assertEqual(tm.verdict(cell, [a, b_ok])[0], 'PASS')
        self.assertEqual(tm.verdict(cell, [a])[0], 'NOT-RUN')

    def test_not_built_situations(self):
        self.assertEqual(tm.verdict(('approach_object', 2, 'join'), [])[0], 'NOT-RUN')

    def test_rows_equal_and_sync(self):
        a = self.a_rows('f')
        f = self.facts(a)
        self.assertEqual(tm.rows_equal(f), '')
        f['rows'] = [tm.rows_of(a), tm.rows_of(a[:2])]
        self.assertIn('client 1 wrote 3 rows', tm.rows_equal(f))
        f = self.facts(a, desyncs=['NATIVE_GATE DESYNC tick=99'])
        self.assertIn('DESYNC', tm.sync_note(f))
        f = self.facts(a)
        f['hashes'] = [{'1800': 'a'}, {'1800': 'b'}]
        self.assertIn('1800', tm.sync_note(f))

    def test_a_row_written_twice_counts_once(self):
        line = row(id='approach_object', tag='f', slot=1, state='offered', step=0, time=1)
        self.assertEqual(len(tm.rows_of([line, line.split('] 1.00 ')[1]])), 1)


class ModeOptionTests(unittest.TestCase):
    def test_build_overlay_forwards_mode(self):
        import subprocess
        from unittest import mock
        captured = []

        def fake_run(cmd, **kwargs):
            captured.append(cmd)
            return subprocess.CompletedProcess(cmd, 0, stdout='', stderr='')

        with tempfile.TemporaryDirectory() as d, \
             mock.patch.object(tm.subprocess, 'run', side_effect=fake_run):
            tm.build_overlay(Path(d) / 's.xml.gz', Path(d) / 's.json', Path(d) / 'g.dll', Path(d) / 'out', 2, 5, [[], []])
            tm.build_overlay(Path(d) / 's.xml.gz', Path(d) / 's.json', Path(d) / 'g.dll', Path(d) / 'out2', 2, 5, [[], []], mode='factions')
        self.assertEqual(captured[0][captured[0].index('--mode') + 1], 'coop')
        self.assertEqual(captured[1][captured[1].index('--mode') + 1], 'factions')


if __name__ == '__main__':
    unittest.main()
