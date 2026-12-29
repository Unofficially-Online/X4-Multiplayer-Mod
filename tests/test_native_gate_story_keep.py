"""X4LAN_StoryKeep in the patches of the stories begun in a talk (native_gate_split_story_players.xml,
native_gate_paranid_story_players.xml): behind a load a taken story that has no mission just then is nobody's, and nobody's is
player 1's; the step gives it back to the slot written down in the story. Read only: the form, the same in every patch. Not
evidence of the game's behaviour (a live run with a Resync in such a wait is)."""
from pathlib import Path
import unittest
import xml.etree.ElementTree as ET

DEV = Path(__file__).resolve().parents[1] / 'tools/dev'
STORIES = {'native_gate_split_story_players.xml': 'Story_Split', 'native_gate_paranid_story_players.xml': 'Story_Paranid'}
STEP, SLOT = 'X4LAN_StoryTake', '$X4LAN_StorySlot'
P1 = 'player.entity == global.$X4LAN_Players.{1}'


class StoryKeepTests(unittest.TestCase):
    def setUp(self):
        self.diffs = {name: ET.parse(DEV / name).getroot() for name in STORIES}

    def test_every_choice_that_takes_the_story_writes_its_slot_down(self):
        for name, diff in self.diffs.items():
            for add in diff[1:]:
                ((signal, mark, _),) = add
                self.assertEqual((signal.get('cue'), mark.get('name'), mark.get('exact')),
                                 (STEP, SLOT, 'global.$X4LAN_Players.indexof.{player.entity}'), name)

    def test_an_answer_that_takes_nothing_writes_nothing_down(self):
        # the step fires once; without this a later yes of player 3 would hand player 2's story over behind the next load
        for name, diff in self.diffs.items():
            for add in diff[1:]:
                self.assertTrue(add[0].get('value').endswith(f' and ({STEP}.state == cuestate.waiting)'), name)

    def test_it_asks_only_for_a_story_that_was_taken_and_is_nobodys_again(self):
        for name, diff in self.diffs.items():
            keep = diff[0][1]
            self.assertEqual((keep.get('name'), keep.get('instantiate'), keep.get('checkinterval')), ('X4LAN_StoryKeep', 'true', '10s'), name)
            checks = [c.get('value') for c in keep.find('conditions')]
            self.assertTrue(checks[0].startswith(SLOT + '? and '), name)
            self.assertEqual(checks[1:], [P1, '@global.$X4LAN_Players.{' + SLOT + '}.exists'], name)

    def test_the_step_waits_again_before_the_players_own_relay_fires_it(self):
        for name, diff in self.diffs.items():
            keep = diff[0][1]
            self.assertEqual([c.tag for c in keep], ['conditions', 'actions', 'delay', 'actions'], name)
            self.assertEqual([(e.tag, e.get('cue')) for e in keep[1]], [('reset_cue', STEP)], name)
            (still,) = keep[3]
            self.assertEqual(still.get('value'), P1, name)
            self.assertEqual({e.get('value'): e[0].get('cue') for e in still if e.tag in ('do_if', 'do_elseif')},
                             {f'{SLOT} == {k}': f'md.X4LAN_ApproachP{k}.Fire' for k in range(2, 9)}, name)
            ask = next(e.get('exact') for e in still if e.get('name') == '$X4LAN_Ask' and e.tag == 'set_value')
            self.assertEqual(ask, '[global.$X4LAN_Players.{' + SLOT + '}, ' + STEP + ', player.galaxy, $X4LAN_Answer]', name)

    def test_it_is_the_same_in_every_story_but_for_the_storys_name(self):
        texts = {ET.tostring(diff[0][1], encoding='unicode').replace(STORIES[name], 'STORY') for name, diff in self.diffs.items()}
        self.assertEqual(len(texts), 1)


if __name__ == '__main__':
    unittest.main()
