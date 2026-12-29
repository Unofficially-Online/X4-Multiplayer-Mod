"""tools/dev/native_gate_split_story_players.xml: the Split war (one script per game, begun in a talk) belongs to the player who
begins it. Read only: the diff's form, that player 1's talk fires nothing of ours, that our step's name is the one the gate
gives a whole story for, and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) its application to the stock script and
that no other talk begins the story. Not evidence of the game's behaviour (a live run in which player 2 begins it is)."""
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
PATCH = DEV / 'native_gate_split_story_players.xml'
TARGET = 'extensions/ego_dlc_split/md/story_split.xml'
OWNERS = 'engine/players/missions/mission_owners/types'
STEP = 'X4LAN_StoryTake'
TALKS = ('Dal_Offer_Story_Conversation_Start_v4', 'Ch0_Dal_Split_Dialog')
CHAPTERS = ('Ch0', 'Ch1_Arrival')
SIGNALS = ('signal_cue', 'signal_cue_instantly')


class FormTests(unittest.TestCase):
    def setUp(self):
        self.diff = ET.parse(PATCH).getroot()

    def test_it_is_the_stock_scripts_only_patch(self):
        self.assertEqual(defaults.MD_PATCHES[TARGET], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)
        self.assertEqual([e.tag for e in self.diff], ['add'] * 3)

    def test_the_steps_name_is_the_one_the_gate_gives_a_whole_story_for(self):
        self.assertEqual(self.diff[0].get('sel'), "/mdscript/cues/cue[@name='Start']/cues")
        step, _ = self.diff[0]   # and X4LAN_StoryKeep: test_native_gate_story_keep.py
        self.assertEqual((step.get('name'), step.get('instantiate')), (STEP, None))
        self.assertEqual([c.tag for c in step.find('conditions')], ['event_cue_signalled'])
        self.assertIn(f'#define MPP_STORY_STEP "{STEP}"', (ROOT / f'src/native/{OWNERS}.h').read_text(encoding='utf-8'))
        self.assertIn(f'pub const STORY_STEP: &[u8] = b"{STEP}";',
                      (ROOT / f'src/native/rust/{OWNERS}.rs').read_text(encoding='utf-8'))

    def test_both_answers_take_it_first_and_only_for_players_2_and_up(self):
        for add, talk in zip(self.diff[1:], TALKS):
            self.assertIn(f"cue[@name='{talk}']", add.get('sel'))
            self.assertEqual(add.get('pos'), 'prepend')
            (block,) = add
            self.assertEqual((block.tag, block.get('value')),
                             ('do_if', '(@global.$X4LAN_Players.indexof.{player.entity} gt 1) and (X4LAN_StoryTake.state == cuestate.waiting)'))
            self.assertEqual([(e.tag, e.get('cue')) for e in block], [('signal_cue_instantly', STEP), ('set_value', None), ('debug_text', None)])
            self.assertTrue(block[2].get('text').startswith("'[X4LAN] STORY_TAKEN story=Story_Split slot=%s "))


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def test_no_talk_begins_the_story_without_our_step_before_it(self):
        root = ET.parse(Path(GAMEDATA) / 'ego_dlc_split/md/story_split.xml').getroot()
        gamestarts.apply_diff(root, ET.parse(PATCH).getroot(), PATCH.name)
        self.assertEqual([c.get('name') for c in root.find('cues')][0], 'Start')
        begins = {}
        for cue in root.iter('cue'):
            actions = cue.find('actions')
            told = [e.get('cue') for e in actions.iter() if e.tag in SIGNALS] if actions is not None else []
            if any(chapter in told for chapter in CHAPTERS):
                begins[cue.get('name')] = told
        for talk in TALKS:
            told = begins.pop(talk)
            self.assertLess(told.index(STEP), min(told.index(c) for c in CHAPTERS if c in told))
        # what is left goes on with a chapter that has begun: it runs in the story owner's name
        self.assertTrue(all(name.startswith('Ch0_') for name in begins), begins)


if __name__ == '__main__':
    unittest.main()
