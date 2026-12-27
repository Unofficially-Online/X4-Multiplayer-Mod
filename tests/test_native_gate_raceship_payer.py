"""tools/dev/native_gate_raceship_payer.xml: the ship the Timelines epilogue sells goes to the player who paid. Read only:
the diff's form, and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) its application to the stock script and that
the step it starts ends within one frame. Not evidence of the game's behaviour (a live purchase by player 2 is)."""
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
PATCH = DEV / 'native_gate_raceship_payer.xml'
TARGET = 'extensions/ego_dlc_timelines/md/story_timelines_epilogue.xml'
STEP = 'RaceShip_Handover'


class FormTests(unittest.TestCase):
    def test_only_player_2_and_up_start_the_step_in_their_own_frame(self):
        diff = ET.parse(PATCH).getroot()
        self.assertEqual(defaults.MD_PATCHES[TARGET], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)
        self.assertEqual([e.tag for e in diff], ['replace'])
        (block,) = diff[0]   # one element for one element
        self.assertEqual([e.tag for e in block], ['do_if', 'do_else'])
        self.assertEqual(block[0].get('value'), 'global.$X4LAN_Players? and player.entity != global.$X4LAN_Players.{1}')
        self.assertEqual([(e.tag, e.get('cue')) for e in block[0]], [('signal_cue_instantly', STEP)])
        self.assertEqual([(e.tag, e.get('cue')) for e in block[1]], [('signal_cue', STEP)])


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def test_the_one_sale_and_a_step_that_ends_in_one_frame(self):
        root = ET.parse(Path(GAMEDATA) / 'ego_dlc_timelines/md/story_timelines_epilogue.xml').getroot()
        self.assertEqual([e.get('cue') for e in root.iter('signal_cue')].count(STEP), 1)
        gamestarts.apply_diff(root, ET.parse(PATCH).getroot(), PATCH.name)
        self.assertEqual([e.get('cue') for e in root.iter('signal_cue_instantly')].count(STEP), 1)
        (step,) = [e for e in root.iter('cue') if e.get('name') == STEP]
        self.assertEqual([e.tag for e in step].count('actions'), 1)   # no delay and no second part: all of it is the payer's
        self.assertEqual([e.tag for e in step if e.tag in ('delay', 'cues')], [])


if __name__ == '__main__':
    unittest.main()
