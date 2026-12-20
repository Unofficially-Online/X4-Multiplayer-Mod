"""The continue's copy in its fast form (launcher/onecopy.py, X4MP_COPY_NATIVE): the text it writes, the players it keeps and
takes out, its flight counts and its refusals are those of the line by line copy (X4MP_COPY_RUNS=0), for the saves of
test_launcher_milestone and lines placed where a place begins or ends, at any block size, with and without edits.
Synthetic saves only."""
import gzip
import os
import random
import tempfile
import unittest
from pathlib import Path
from unittest import mock

from test_launcher_copy_runs import FOOT, REST, odd_lines
from test_launcher_milestone import save_text
from lockstep.launcher import milestone, onecopy  # noqa: E402 (tests.test_launcher_milestone puts src on the path)

IDENTITY = ('<script id="12" name="X4LAN_PlayerIdentity">\n<cue id="1" name="A" state="waiting">\n<vars>\n'
            '<value name="$x" type="integer" value="1"/>\n</vars>\n</cue>\n</script>\n')
SHAPES = [dict(players=2), dict(players=2, flying=True), dict(players=2, slot2_suit=True), dict(players=2, slot2_suit=True, left=None),
          dict(players=2, p1_in_ship=False, p1_last='[0x69534]'), dict(players=1), dict(players=1, flying=True)]
BLOCKS = (None, 40, 64, 300, 4096)


class CopyFastTests(unittest.TestCase):
    def setUp(self):
        held = tempfile.TemporaryDirectory()
        self.addCleanup(held.cleanup)
        self.root = Path(held.name)

    def copy(self, data, fast, block=None, keep=None, rest=REST, edits=None):
        save, out = self.root / 'save.xml.gz', self.root / 'out.xml.gz'
        save.write_bytes(data)
        report, tally = {}, {}
        with mock.patch.dict(os.environ, {milestone.RUNS_SWITCH: '1' if fast else '0', milestone.FAST_SWITCH: ''}), \
                mock.patch.object(onecopy, 'BLOCK', block or onecopy.BLOCK), \
                mock.patch.object(onecopy, 'READ', 7 if block else onecopy.READ):
            kept, removed = milestone.one_player(save, out, keep, rest, report, edits, tally)
        return (gzip.decompress(out.read_bytes()), kept, removed, report, tally['lines']), tally, out.read_bytes()[10:]

    def same(self, text, blocks=BLOCKS, took='on', **kwargs):
        data = gzip.compress(text.encode('utf-8'))
        want, _, stream = self.copy(data, False, **kwargs)
        for block in blocks:
            with self.subTest(block=block):
                got, tally, again = self.copy(data, True, block, **kwargs)
                self.assertEqual(got, want)
                self.assertTrue(tally['fast'].startswith(took), tally['fast'])
                self.assertEqual(again, stream)   # the deflate stream too: savepack makes it again
        return want

    def texts(self):
        for shape in SHAPES:
            text = save_text(**shape)
            yield shape, text
            yield shape, odd_lines(text).replace('</md>\n', IDENTITY + '</md>\n', 1)

    def test_the_continue_tests_saves_copy_alike(self):
        for shape, text in self.texts():
            for rest in (REST, [], None):
                with self.subTest(shape=shape, rest=rest):
                    self.same(text, rest=rest)

    def test_every_line_can_be_edited_alike(self):
        refs = milestone.tools_refs()
        for shape in (dict(players=2, flying=True), dict(players=2, slot2_suit=True)):
            text = odd_lines(save_text(**shape))
            data = gzip.compress(text.encode('utf-8'))
            for number in range(1, text.count('\n') + 1):
                edits = {number: ('before', b'<new/>\n')}
                with self.subTest(shape=shape, number=number):
                    results = []
                    for fast in (False, True):
                        try:
                            results.append(self.copy(data, fast, 300 if fast else None, edits=edits)[0])
                        except milestone.ContinueError as error:   # a line the copy leaves out
                            results.append(str(error))
                    self.assertEqual(results[1], results[0])
        self.assertEqual(refs.rewrite(b'a\n', ('before', b'b\n')), b'b\na\n')

    def test_many_edits_and_doubled_worlds_copy_alike(self):
        lines = save_text(2, flying=True).splitlines(True)
        galaxy = next(i for i, line in enumerate(lines) if 'class="ship_s"' in line)
        rng = random.Random(4)
        filler = []
        for n in range(400):   # ships of nobody, with parts and empty connections, between the players'
            filler += [f'<component class="ship_m" macro="m" owner="argon" id="[0x{0x900000 + 4 * n:x}]">\n',
                       '<movement class="navigation">\n', '<velocity>\n', '<linear z="5"/>\n', '</velocity>\n', '</movement>\n',
                       '<boost start="1"/>\n', '<sound travel="1"/>\n', '<connections>\n'] + (
                      ['</connections>\n'] if rng.random() < .3 else
                      ['<connection connection="con_engine_01">\n', f'<component class="engine" macro="e" id="[0x{0x900001 + 4 * n:x}]">\n',
                       '<travel active="1"/>\n', '</component>\n', '</connection>\n', '</connections>\n']) + ['</component>\n']
        text = ''.join(lines[:galaxy] + filler + lines[galaxy:])
        edits = {n: ('after', b'<new/>\n') for n in range(galaxy + 3, galaxy + 900, 97)}
        want = self.same(text, (None, 512, 4096), edits=edits)
        self.assertEqual(want[0].count(b'<new/>'), len(edits))

    def test_a_walking_figure_and_the_identity_script_end_alike(self):
        copied = self.same(save_text(2).replace('</md>\n', IDENTITY + FOOT + IDENTITY + '</md>\n', 1))[0]
        self.assertNotIn(b'X4LAN_PlayerIdentity', copied)
        self.assertIn(b'<value name="$slot" type="integer"/>', copied)

    def test_a_save_of_another_shape_is_copied_as_before(self):
        self.same(save_text(2).replace('\n', '\r\n'), took='not taken (CRLF')
        self.same(save_text(2).replace('<component class="zone" macro="', '<component macro="x" class="zone" name="', 1), took='not taken (a component')
        self.same(save_text(2).rstrip('\n'))

    def test_the_refusals_are_the_same(self):
        for text, keep in ((save_text(2).replace('class="player"', 'class="other"'), None), (save_text(2), '123'),
                           (save_text(2).split('<ware ware="weapon_x"')[0], None)):
            said = []
            for fast in (False, True):
                with self.assertRaises(milestone.ContinueError) as caught:
                    self.copy(gzip.compress(text.encode('utf-8')), fast, keep=keep)
                said.append(str(caught.exception))
            self.assertEqual(said[1], said[0])

    def test_a_cut_file_is_refused_not_copied(self):
        data = gzip.compress(save_text(2).encode('utf-8'))
        for cut in (len(data) // 2, len(data) - 4):
            for fast in (False, True):
                with self.assertRaises(EOFError):
                    self.copy(data[:cut], fast)

    def test_a_write_error_is_raised_and_the_threads_end(self):
        import threading
        before = threading.active_count()

        class Full:
            def write(self, data):
                raise OSError(28, 'No space left on device')

            def close(self):
                pass
        save = self.root / 'save.xml.gz'
        save.write_bytes(gzip.compress(save_text(2).encode('utf-8')))
        with self.assertRaises(OSError):
            milestone.one_player(save, self.root / 'out', None, REST, {}, writer=lambda path: Full())
        self.assertEqual(threading.active_count(), before)

    def test_on_by_default_and_off_with_the_runs(self):
        self.assertTrue(milestone.fast_on({}))
        self.assertFalse(milestone.fast_on({milestone.FAST_SWITCH: '0'}))
        with mock.patch.dict(os.environ, {milestone.RUNS_SWITCH: '0'}):
            self.assertFalse(milestone.fast_on({}))

    def test_the_stage_row_says_whether_it_was_taken(self):
        self.assertIn('X4MP_COPY_NATIVE on)', milestone.stage_row(1, 2, True, True, {'fast': 'on'}))


if __name__ == '__main__':
    unittest.main()
