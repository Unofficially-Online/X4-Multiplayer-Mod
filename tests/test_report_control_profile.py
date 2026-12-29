"""A control profile's file the player named himself (inputmap_<name>.xml) in a report without the player's name: the own
settings' note in the launcher's log named the files it brought over from the player's profile, and the piece at an
autosave carried the row up (28 Dec 2026, a test game with made-up names). machine.json and the settings files told such a
file by a number already; now the Scrubber takes the name out of every text.

Run: python -m unittest tests.test_report_control_profile (from the repository root)."""
import json
import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / 'src'), str(ROOT / 'tests')]

from lockstep.launcher import report  # noqa: E402
from test_savereport import RUN, InTheFlow as Flow, Packing as Pack, grow, rows, wait_for  # noqa: E402

NOTE = ('05:16:27 lobby: own settings: privacy notice acknowledged before, config.xml (3 own settings, own profile), '
        'inputmap_2.xml (own profile), %s (own profile), inputmap.xml (changed in multiplayer)\n')
KEPT = ('inputmap.xml', 'inputmap_1.xml', 'inputmap_12.xml', 'INPUTMAP_3.XML', 'x4ls-mp-inputmap.xml', 'settings/inputmap-other2.xml')
NAMES = ('inputmap_fennimoor.xml', 'inputmap_Fennimoor.xml', 'InputMap_Fennimoor.XML', 'inputmap-Fennimoor.xml', 'inputmapFennimoor.xml',
         'inputmap_Old Fennimoor, the 2nd.xml', 'inputmap_2_Fennimoor.xml', 'inputmap_12Fennimoor.xml', 'my_inputmap_Fennimoor.xml',
         'inputmap_J\u00f6rg Fennimoor.xml', 'inputmap_' + 'Fennimoor' * 26 + '.xml', "inputmap_Fennimoor's.v2.xml")


class Name(unittest.TestCase):
    def test_a_name_goes_from_every_spelling_and_every_text(self):
        for name in NAMES:
            for text in (NOTE % name, f'C:\\X4\\45853\\{name} is missing\n', f'/x/45853/{name}', json.dumps({'file': f'settings/{name}'}),
                         json.dumps({'file': name}, ensure_ascii=False)):
                scrubber = report.Scrubber()
                clean = scrubber.apply(text)
                with self.subTest(name=name, text=text):
                    self.assertNotIn('fennimoor', clean.lower())
                    self.assertNotIn('rg F', clean)
                    self.assertIn('inputmap-other.xml', clean)
                    self.assertEqual(scrubber.counts.get('control_profile'), 1)

    def test_the_rest_of_the_row_stays(self):
        self.assertEqual(report.Scrubber().apply(NOTE % 'inputmap_Fennimoor.xml'), NOTE % 'inputmap-other.xml')

    def test_x4s_own_names_and_the_stand_in_stay(self):
        for name in KEPT:
            scrubber = report.Scrubber()
            text = f'{name} (own profile), read {name}\n'
            self.assertEqual(scrubber.apply(text), text)
            self.assertNotIn('control_profile', scrubber.counts)
        twice = report.Scrubber().apply(report.Scrubber().apply(NOTE % 'inputmap_Fennimoor.xml'))   # a queued report is cleaned again
        self.assertEqual(twice, NOTE % 'inputmap-other.xml')

    def test_a_row_without_such_a_file_is_not_touched(self):
        for text in ('the inputmap loaded, config.xml follows\n', 'inputmap_ of row one\nconfig.xml of row two\n'):
            self.assertEqual(report.Scrubber().apply(text), text)

    def test_who_sends_the_players_name_keeps_it(self):
        text = NOTE % 'inputmap_Fennimoor.xml'
        for scrubber in (report.Scrubber(keep_usernames=True), report.Scrubber(names=True)):
            self.assertEqual(scrubber.apply(text), text)


class Piece(Pack):
    def test_no_piece_holds_it(self):
        launcher = grow(self.root / 'launcher.log', NOTE % 'inputmap_fennimoor.xml')
        _info, text = self.piece([('launcher.log', launcher)])
        self.assertIn('[@launcher.log] ' + NOTE % 'inputmap-other.xml', text)
        self.assertNotIn('fennimoor', text)


class WholeReport(Flow):
    def test_neither_the_pieces_nor_the_ends_report_hold_it(self):
        flow = self.game()
        flow.report_name_on = lambda: False                                  # 'Include username in reports' off
        grow(self.local / 'runs' / RUN / 'launcher.log', NOTE % 'inputmap_fennimoor.xml')
        self.autosave(flow)
        grow(self.log, rows(400, 50))
        flow.backend.busy = False
        flow.session_over.set()
        flow.game_over({'outcome': 'played'}, self.local / 'runs' / RUN)
        self.assertTrue(wait_for(lambda: len(self.master.sent) == 2 and len(self.master.logs) == 2))   # the end's log goes last
        self.assertEqual([sent['kind'] for sent in self.master.sent], ['session', 'ended'])
        texts = [self.master.whole_log(code, name) for code, name in list(self.master.logs)]
        texts += [str(more['files']) + json.dumps(more['report'], ensure_ascii=False) for more in self.master.more]
        self.assertTrue(any('inputmap-other.xml' in (text or '') for text in texts))
        self.assertFalse([text for text in texts if 'fennimoor' in (text or '').lower()])


def load_tests(loader, _tests, _pattern):
    """This file's own tests only: the classes it borrows the made-up game from run theirs in tests/test_savereport.py."""
    return unittest.TestSuite([*loader.loadTestsFromTestCase(Name), Piece('test_no_piece_holds_it'),
                               WholeReport('test_neither_the_pieces_nor_the_ends_report_hold_it')])


if __name__ == '__main__':
    unittest.main()
