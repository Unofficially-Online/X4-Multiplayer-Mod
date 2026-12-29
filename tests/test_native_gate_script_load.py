"""What X4 refuses when it loads a script, with one line in its log and nothing in the game (md-0296m8-police-cargo, 27 Dec 2026):
- a line break inside an expression ("Error while scanning expression: Invalid character"). In a script's own attribute the
  reader makes a space of it; in the text of a patch's <replace sel=".../@..."> it stays. The police then found no ship at
  all, because the clause that asks whether a ship may be scanned was gone.
- a cue that waits for no event and does not say how often it looks ("Found non-event condition ..., event condition
  required!"): it never begins.
Every script of ours is read here for both."""
from pathlib import Path
import re
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
LOOKS = {'checkinterval', 'checktime', 'onfail', 'ref'}


def broken_lines(root):
    """The attribute patches whose text holds a line break or a tab between its words."""
    return [e.get('sel') for e in root.iter() if e.tag in ('replace', 'add') and re.search(r'/@[A-Za-z_]+$', e.get('sel') or '')
            and re.search(r'[\r\n\t]', (e.text or '').strip())]


def deaf_cues(root):
    """The cues whose conditions name no event and that never look by themselves."""
    out = []
    for cue in root.iter('cue'):
        conditions = cue.find('conditions')
        if conditions is None or LOOKS & set(cue.attrib) or not len(conditions):
            continue
        if not any(isinstance(e.tag, str) and (e.tag.startswith('event_') or e.tag == 'include_actions') for e in conditions.iter()):
            out.append(cue.get('name'))
    return out


class LoadTests(unittest.TestCase):
    def test_the_reader_knows_them(self):
        patch = '<diff><replace sel="//a/@value">%s</replace></diff>'
        self.assertEqual(broken_lines(ET.fromstring(patch % '$a\n  and $b')), ['//a/@value'])
        self.assertEqual(broken_lines(ET.fromstring(patch % '\n $a and $b\n')), [])
        self.assertEqual(broken_lines(ET.fromstring('<diff><add sel="//a">\n<b/>\n</add></diff>')), [])
        cue = '<cues><cue name="A"%s><conditions>%s</conditions></cue></cues>'
        self.assertEqual(deaf_cues(ET.fromstring(cue % ('', '<check_age value="1s"/>'))), ['A'])
        for more, inside in ((' checkinterval="1s"', '<check_age value="1s"/>'), (' onfail="cancel"', '<check_value value="1"/>'),
                             ('', '<check_all><event_cue_signalled/><check_value value="1"/></check_all>')):
            self.assertEqual(deaf_cues(ET.fromstring(cue % (more, inside))), [], inside)

    def test_no_script_of_ours_has_one(self):
        read, found = 0, []
        for path in sorted((ROOT / 'tools/dev').rglob('*.xml')):
            try:
                root = ET.parse(path).getroot()
            except ET.ParseError:
                continue
            read += 1
            found += [f'{path.name}: a line break in {sel}' for sel in broken_lines(root)]
            found += [f'{path.name}: cue {name} waits for no event and does not look' for name in deaf_cues(root)]
        self.assertGreater(read, 40)
        self.assertEqual(found, [])


if __name__ == '__main__':
    unittest.main()
