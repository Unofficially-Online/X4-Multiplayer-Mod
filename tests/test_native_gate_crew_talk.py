"""tools/dev/native_gate_crew_talk.xml: the two crew talks of the Terran way to the headquarters are no report to the head scientist, also
when another player is home already (md-0298talk-oberth-twob3, 30 Dec). Read only: the diff's form, and with X4LAN_GAMEDATA (the
unpacked game data of X4 9.00) that it reaches every place of the stock script that takes any talk with that person."""
import os
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
PATCH = DEV / 'native_gate_crew_talk.xml'
TARGET = 'extensions/ego_dlc_terran/md/story_terraforming.xml'
MEETINGS = ('hq_disco_team_meeting_1', 'hq_disco_team_meeting_2')
CHECK = ' and '.join(f"@event.param != '{name}'" for name in MEETINGS)


class FormTests(unittest.TestCase):
    def test_it_only_adds_the_one_condition(self):
        diff = ET.parse(PATCH).getroot()
        self.assertEqual(defaults.MD_PATCHES[TARGET], PATCH.name)
        self.assertEqual((diff.tag, len(diff)), ('diff', 9))
        self.assertEqual(len({add.get('sel') for add in diff}), 9)
        for add in diff:
            self.assertEqual(add.tag, 'add')
            self.assertTrue(add.get('sel').startswith("/mdscript/cues/cue[@name='Start']/") and add.get('sel').endswith('/conditions'))
            self.assertEqual([(e.tag, e.attrib) for e in add], [('check_value', {'value': CHECK})])


@unittest.skipUnless(GAMEDATA, 'X4LAN_GAMEDATA is not set')
class StockTests(unittest.TestCase):
    def stock(self, name):
        return ET.parse(Path(GAMEDATA) / 'extensions/ego_dlc_terran/md' / name).getroot()

    def test_no_place_takes_a_crew_talk_and_the_talks_are_the_two(self):
        root = gamestarts.apply_diff(self.stock('story_terraforming.xml'), ET.parse(PATCH).getroot(), PATCH.name)
        open_places = 0
        for conditions in root.iter('conditions'):
            any_talk = [e for e in conditions.iter('event_conversation_started')
                        if 'HeadScientist' in (e.get('actor') or '') and not e.get('conversation')]
            if any_talk:
                open_places += 1
                self.assertEqual([e.get('value') for e in conditions.findall('check_value')].count(CHECK), 1)
        self.assertEqual(open_places, 9)
        way = self.stock('story_hq_discovery.xml')
        self.assertEqual(sorted(e.get('conversation') for e in way.iter('start_conversation')), sorted(MEETINGS))


if __name__ == '__main__':
    unittest.main()
