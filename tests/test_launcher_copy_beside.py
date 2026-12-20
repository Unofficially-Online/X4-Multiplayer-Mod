"""The continue's one-player copy beside the reference scan (milestone.BesideCopy, X4MP_COPY_BESIDE_SCAN; resync-time-5, 18
Dec): the copy a second process makes at once is taken only when the scan agrees (the same X4's own player, no edits for
the copy), and the continued save is then the very lines the copy after the scan writes; otherwise the copy runs after the
scan as before. Synthetic saves (tests.test_launcher_milestone's save_text), a real child process."""
import gzip
import os
import unittest
from unittest import mock

import test_launcher_milestone as base
from test_launcher_milestone import save_text
from lockstep.launcher import milestone  # noqa: E402 (tests.test_launcher_milestone puts src on the path)

REAL_REFS = milestone.player_refs


class CopyBesideTests(unittest.TestCase):
    fast = '0'   # X4MP_COPY_NATIVE of the copy beside the scan; the one after it is always the old one
    refused = 'not taken (line 1000000000 of an edit is not in the copy as it is)'
    setUp, milestone, prepare = base.ContinueTests.setUp, base.ContinueTests.milestone, base.ContinueTests.prepare

    def text(self, *args, **shape):
        return save_text(*args, **shape)

    def made(self, switch, text=None, **patches):
        rows = []
        new = self.root / 'new'
        if new.exists():
            import shutil
            shutil.rmtree(new)
        with mock.patch.dict(os.environ, {milestone.BESIDE_SWITCH: switch, milestone.FAST_SWITCH: self.fast if switch == '1' else '0'}):
            result, _ = self.prepare(self.milestone(text), log=rows.append)
        self.assertEqual(result['outcome'], 'ready')
        self.assertFalse((new / (milestone.SESSION_SAVE + '.beside')).exists())   # the child's box is gone
        return gzip.decompress((new / milestone.SESSION_SAVE).read_bytes()), rows

    def test_the_copy_beside_the_scan_is_the_copy_after_it(self):
        for shape in (dict(players=2), dict(players=2, flying=True), dict(players=2, slot2_suit=True), dict(players=1)):
            with self.subTest(shape=shape):
                after, rows_after = self.made('0', self.text(**shape))
                beside, rows = self.made('1', self.text(**shape))
                self.assertEqual(beside, after)
                self.assertIn('one player: the copy made beside the scan is taken', rows)
                self.assertFalse(any('beside the scan' in row for row in rows_after))
                same = [r for r in rows if r.startswith(('one player: X4', 'flight:'))]
                self.assertEqual(same, [r for r in rows_after if r.startswith(('one player: X4', 'flight:'))])

    def edited(self, switch, edits):
        real = milestone.player_refs

        def with_edits(*args, **kwargs):
            refs = real(*args, **kwargs)
            refs['edits'] = dict(edits)
            return refs
        with mock.patch.object(milestone, 'player_refs', with_edits):
            return self.made(switch, self.text(2))

    def test_edits_are_written_into_the_copy_beside_the_scan_as_after_it(self):
        lines = self.text(2).splitlines()
        md_end = lines.index('</md>') + 1
        info = next(n for n, line in enumerate(lines, 1) if line.strip().startswith('<info'))
        edits = {md_end: ('before', b'<vars>\n<value name="$X4LAN_RefCues" type="list" value="90037"/>\n</vars>\n'),
                 info: ('after', b'<note text="x"/>\n'), 1: ('after', b'')}
        after, _ = self.edited('0', edits)
        beside, rows = self.edited('1', edits)
        self.assertIn('one player: the copy made beside the scan is taken', rows)
        self.assertEqual(beside, after)
        self.assertIn(b'$X4LAN_RefCues', beside)
        self.assertIn(b'<note text="x"/>', beside)

    def test_an_edit_on_a_line_the_copy_leaves_out_is_refused_as_before(self):
        rows = []
        with self.assertRaises(milestone.ContinueError) as old:
            self.edited('0', {10 ** 9: ('after', b'<x/>\n')})
        with mock.patch.object(milestone, 'player_refs', lambda *a, **k: dict(REAL_REFS(*a, **k), edits={10 ** 9: ('after', b'<x/>\n')})), \
                mock.patch.dict(os.environ, {milestone.BESIDE_SWITCH: '1', milestone.FAST_SWITCH: self.fast}), self.assertRaises(milestone.ContinueError) as new:
            import shutil
            shutil.rmtree(self.root / 'new', ignore_errors=True)
            self.prepare(self.milestone(self.text(2)), log=rows.append)
        self.assertEqual(str(new.exception), str(old.exception))
        self.assertTrue(any(self.refused in r for r in rows), rows)


    def test_another_own_player_or_a_failed_child_copies_after_the_scan(self):
        box = self.root / 'box'
        box.mkdir()
        out = box / milestone.SESSION_SAVE
        out.write_bytes(b'half')
        child = milestone.BesideCopy(self.root / 'none.xml.gz', out, '0000000000069539', None)
        self.assertIsNone(child.take('69540', {}, {}, {}))
        self.assertIn('another', child.why)
        self.assertFalse(out.exists())
        child = milestone.BesideCopy(self.root / 'none.xml.gz', out, '0000000000069539', None)
        self.assertIsNone(child.take('69539', {}, {}, {}))   # no such save: the child fails
        self.assertIn('its process ended with', child.why)
        self.assertFalse((box / (milestone.SESSION_SAVE + '.beside')).exists())

    def test_the_switch_is_on_by_default(self):
        self.assertTrue(milestone.beside_on({}))
        self.assertTrue(milestone.beside_on({milestone.BESIDE_SWITCH: ''}))
        self.assertFalse(milestone.beside_on({milestone.BESIDE_SWITCH: '0'}))


class FastCopyBesideTests(CopyBesideTests):
    """The same with the fast copy (onecopy.py): its process writes the continued save itself and waits at the save's first
    pool for the scan's edits."""
    fast = '1'
    refused = 'not taken (its process ended with 1 ('

    def text(self, *args, **shape):   # a save's pools, between the universe and the MD
        return save_text(*args, **shape).replace('<md>\n', '<refs type="string">\n<ref id="1" string="a"/>\n</refs>\n<refs type="list">\n'
                                                 '<ref id="40"/>\n</refs>\n<md>\n', 1)

    def test_edits_are_written_into_the_copy_beside_the_scan_as_after_it(self):
        lines = self.text(2).splitlines()
        pools = [n for n, line in enumerate(lines, 1) if line == '</refs>']
        edits = {lines.index('</md>') + 1: ('before', b'<vars>\n<value name="$X4LAN_RefCues" type="list" value="90037"/>\n</vars>\n'),
                 pools[0] - 2: ('before', b'<first/>\n'), pools[1]: ('before', b'<ref id="41">\n</ref>\n')}   # the first pool's own line too
        after, _ = self.edited('0', edits)
        beside, rows = self.edited('1', edits)
        self.assertIn('one player: the copy made beside the scan is taken', rows)
        self.assertTrue(any('X4MP_COPY_NATIVE on, beside the scan)' in r for r in rows), rows)
        self.assertEqual(beside, after)
        self.assertIn(b'<ref id="41">', beside)

    def test_an_edit_before_the_pools_is_copied_after_the_scan(self):
        edits = {3: ('after', b'<note text="x"/>\n')}
        after, _ = self.edited('0', edits)
        beside, rows = self.edited('1', edits)
        self.assertTrue(any('not taken' in r and 'before the pools' in r for r in rows), rows)
        self.assertEqual(beside, after)

    def test_a_save_without_pools_waits_for_the_edits_first(self):
        with mock.patch.object(self, 'text', save_text):
            CopyBesideTests.test_edits_are_written_into_the_copy_beside_the_scan_as_after_it(self)


if __name__ == '__main__':
    unittest.main()
