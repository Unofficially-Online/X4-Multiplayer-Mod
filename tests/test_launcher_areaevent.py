"""A mining area whose content was worked out in the very step of the save (launcher/areaevent.py; 27 Dec: X4 ends at the
load of such a save): the continue's copy writes X4's own form of an area that fills up again, the same text by every way
the copy is made and wherever a block ends; a save without such an event keeps every byte of its areas. Synthetic saves
only; their area lines have the form of a save X4 wrote, its IDs changed."""
import gzip
import os
import re
import unittest
from unittest import mock

import test_launcher_copy_beside as beside
import test_launcher_copy_fast as fast_copy
from test_launcher_milestone import save_text
from lockstep.launcher import areaevent, milestone  # noqa: E402 (tests.test_launcher_milestone puts src on the path)

SECTOR = '<component class="sector" macro="cluster_23_sector001_macro" id="[0x3]">\n'
FIELDS = '<offset>\n<position x="-270000" y="10000" z="-70000"/>\n</offset>\n<fields>\n<field region="[0x9]" macro="m" weight="1074621"/>\n</fields>\n</area>\n'
READY = '<event event="resourceareaactivated" time="2698.151" area="[0xfe5e3]"/>\n'   # X4's own: this area is full at that moment
READY_AREA = '<area id="[0xfe5e3]" yieldid="sphere_tiny_ice_low_fast" starttime="2698.151">\n' + FIELDS


def answer(ident):
    return f'<event event="resourcearearespawnjobfinished" time="0" area="[{ident}]"/>\n'


def area(ident, kept=' yield="0" starttime="0"'):
    return f'<area id="[{ident}]" yieldid="sphere_large_nividium_low_veryfast"{kept}>\n' + FIELDS


def areas_save(events, rows, text=None, time=' time="344.451"'):
    text = (text or save_text(2, flying=True)).replace('seed="276944566"', 'seed="276944566"' + time, 1)
    return text.replace(SECTOR, SECTOR + '<events>\n' + events + '</events>\n<resourceareas>\n' + rows + '</resourceareas>\n', 1)


class AreaEventTests(unittest.TestCase):
    # the line by line copy against the fast one at several block sizes
    setUp, copy, same = fast_copy.CopyFastTests.setUp, fast_copy.CopyFastTests.copy, fast_copy.CopyFastTests.same

    def runs(self, text):
        """The copy by runs without the fast form, small blocks: the way of a save the fast form does not take."""
        with mock.patch.dict(os.environ, {milestone.FAST_SWITCH: '0', milestone.RUNS_SWITCH: '1'}):
            out = set()
            for block in (None, 5, 64, 300, 4096):
                save, made = self.root / 'runs.xml.gz', self.root / 'runs-out.xml.gz'
                save.write_bytes(gzip.compress(text.encode()))
                with mock.patch.object(milestone, 'RUN_BLOCK', block or milestone.RUN_BLOCK):
                    milestone.one_player(save, made, None, None, {})
                out.add(gzip.decompress(made.read_bytes()))
        self.assertEqual(len(out), 1)
        return out.pop()

    def check(self, events, rows, want_events, want_rows, count, blocks=None, **shape):
        text = areas_save(events, rows, **shape)
        want = areas_save(want_events, want_rows, **shape)
        plain = self.copy(gzip.compress(want.encode()), False, rest=None)[0][0]
        got = self.same(text, rest=None, **({'blocks': blocks} if blocks else {}))[0]
        self.assertEqual(got.decode(), plain.decode())
        self.assertEqual(self.runs(text), plain)
        for fast in (False, True):
            self.assertEqual(self.copy(gzip.compress(text.encode()), fast)[1]['areas'], count)
        return got

    def test_none(self):
        rows = area('0x10', ' yield="589285" starttime="0"') + area('0x11') + READY_AREA
        copied = self.check(READY, rows, READY, rows, 0)
        self.assertIn(('<events>\n' + READY + '</events>\n<resourceareas>\n' + rows + '</resourceareas>\n').encode(), copied)

    def test_one(self):
        full = area('0x11', ' starttime="3944.451"')   # 344.451 of the save and an hour
        self.check(answer('0x11'), area('0x10') + area('0x11') + area('0x12'), '<event event="resourceareaactivated" time="3944.451" area="[0x11]"/>\n',
                   area('0x10') + full + area('0x12'), 1)

    def test_several_beside_other_events_and_areas(self):
        other = '<event event="other" time="5" area="[0x13]"/>\n'
        events, rows = answer('0x12') + READY + answer('0x10') + other, area('0x10') + READY_AREA + area('0x11') + area('0x12') + area('0x13')
        ready = '<event event="resourceareaactivated" time="3944.451" area="[%s]"/>\n'
        self.check(events, rows, ready % '0x12' + READY + ready % '0x10' + other, area('0x10', ' starttime="3944.451"') + READY_AREA + area('0x11')
                   + area('0x12', ' starttime="3944.451"') + area('0x13'), 2)

    def test_the_same_wherever_a_block_ends(self):
        text = areas_save(answer('0x11'), area('0x10') + area('0x11'))
        at = text.index(answer('0x11'))
        # blocks that end before, in and after the event, and before, in and after the area's own line
        around = [n for p in (at, text.index('<area id="[0x11]"')) for n in range(p - 30, p + 110, 3)]
        self.check(answer('0x11'), area('0x10') + area('0x11'), '<event event="resourceareaactivated" time="3944.451" area="[0x11]"/>\n',
                   area('0x10') + area('0x11', ' starttime="3944.451"'), 1, blocks=[40, 41, 43, 47, *around])

    def test_an_id_that_begins_like_another_is_another_area(self):
        self.check(answer('0x1'), area('0x11') + area('0x1'), '<event event="resourceareaactivated" time="3944.451" area="[0x1]"/>\n',
                   area('0x11') + area('0x1', ' starttime="3944.451"'), 1)

    def test_an_area_that_is_new_and_full_gets_its_moment_too(self):
        self.check(answer('0x11'), area('0x11', ' starttime="-1"'), '<event event="resourceareaactivated" time="3944.451" area="[0x11]"/>\n',
                   area('0x11', ' starttime="3944.451"'), 1)

    def test_a_save_without_its_time_and_an_event_of_another_form(self):
        self.check(answer('0x11'), area('0x11'), '<event event="resourceareaactivated" time="3600" area="[0x11]"/>\n',
                   area('0x11', ' starttime="3600"'), 1, time='')
        odd = '<event event="resourcearearespawnjobfinished" time="0"/>\n'   # names no area: X4's handler is never called for it
        self.check(odd, area('0x11'), odd, area('0x11'), 0)

    def test_edits_behind_it_keep_their_lines(self):
        text = areas_save(answer('0x11'), area('0x11'))
        line = text.splitlines().index('<md>') + 1
        copied = self.same(text, edits={line: ('after', b'<new/>\n')})[0]
        self.assertIn(b'<md>\n<new/>\n', copied)
        self.assertNotIn(b'respawnjobfinished', copied)

    def test_line_ends_of_windows_stay(self):
        text = areas_save(answer('0x11'), area('0x11')).replace('\n', '\r\n')
        copied = self.same(text, took='not taken (CRLF', rest=None)[0]
        self.assertIn(b'<event event="resourceareaactivated" time="3944.451" area="[0x11]"/>\r\n', copied)
        self.assertEqual(self.runs(text), copied)
        self.assertIsNone(re.search(rb'[^\r]\n', copied))


class PreparedTests(unittest.TestCase):
    """The whole continue, its copy beside the scan and after it: the same save for both, one line in the log."""
    fast, base = '1', beside.CopyBesideTests
    setUp, milestone, prepare, made, edited = base.setUp, base.milestone, base.prepare, base.made, base.edited
    pools = beside.FastCopyBesideTests.text

    def test_the_continue_says_it_once(self):
        found = []
        for switch in ('1', '0'):
            for events, count in ((answer('0x11') + answer('0x12'), 1), ('', 0)):
                with mock.patch.object(self, 'text', lambda n: areas_save(events, area('0x11') + area('0x12'), self.pools(n)), create=True):
                    made, rows = self.edited(switch, {})
                said = [r for r in rows if r.startswith('mining areas: ')]
                self.assertEqual(len(said), count, rows)
                self.assertTrue(all(r.startswith('mining areas: 2 waiting') for r in said), said)
                self.assertNotIn(b'respawnjobfinished', made)
                found.append(made)
        self.assertEqual(found[0], found[2])
        self.assertEqual(found[1], found[3])


if __name__ == '__main__':
    unittest.main()
