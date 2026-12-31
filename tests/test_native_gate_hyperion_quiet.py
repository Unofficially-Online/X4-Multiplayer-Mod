"""tools/dev/native_gate_hyperion_quiet.xml + native_gate_player_groups.xml's mentor time per slot (hyperion-2, 11 Dec): the
Hyperion sighting call waits 300 s after the entering player's own mentors spoke, not after any player's. Read only: the
diffs' form, and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) their application to the stock scripts by the
gamestarts diff reader. Not evidence of a live call (a sighting raised for a player while another player's mentor talks is)."""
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
PATCH = DEV / 'native_gate_hyperion_quiet.xml'
GROUPS = DEV / 'native_gate_player_groups.xml'
TARGET = 'extensions/ego_dlc_mini_01/md/story_hyperion.xml'
STOCK = 'player.age ge (md.$LastMentorSpeak + 300s)'
UPDATE = ("/mdscript/cues/cue[@name='Start']/cues/cue[@name='LastSpeak_Manager']/cues/cue[@name='AddStoryMentor']/cues/"
          "cue[@name='LastSpeak_Update']/actions")


def mentor_add():
    return [e for e in ET.parse(GROUPS).getroot() if e.tag == 'add' and e.get('sel') == UPDATE]


class FormTests(unittest.TestCase):
    def test_it_is_the_stock_scripts_only_patch_under_the_dlcs_path(self):
        diff = ET.parse(PATCH).getroot()
        self.assertEqual(defaults.MD_PATCHES[TARGET], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)
        self.assertEqual(diff.tag, 'diff')
        self.assertEqual(len(diff), 1)
        (replace,) = diff
        self.assertEqual(replace.tag, 'replace')
        self.assertTrue(replace.get('sel').endswith(f"cue[@name='Hyperion_Sighting_Triggers']/conditions/check_value[@value='{STOCK}']/@value"))
        value = replace.text
        # the entering player's own slot time, else (no gate players, no time yet) the stock rule
        self.assertTrue(value.startswith('if global.$X4LAN_Players? and md.$X4LAN_MentorSpeak? then '))
        self.assertIn('md.$X4LAN_MentorSpeak.{global.$X4LAN_Players.indexof.{player.entity}}', value)
        self.assertTrue(value.endswith(f' else {STOCK}'))
        self.assertEqual(value.count('('), value.count(')'))

    def test_the_setup_patch_writes_the_time_per_slot(self):
        (add,) = mentor_add()
        (guard,) = list(add)
        self.assertEqual(guard.get('value'), 'global.$X4LAN_Players? and parent.$story')
        text = ET.tostring(guard, encoding='unicode')
        for k in range(2, 9):   # every slot's copies of the plots with mentors (native_gate_plot_copies.py)
            self.assertIn(f'@md.Story_Yaki_P{k}.Start', text)
            self.assertIn(f'@md.X4Ep1_Mentor_Subscriptions_P{k}.Start', text)
            self.assertIn(f'@md.Story_Unbihexium_P{k}.Start', text)
            self.assertIn(f'exact="{k}"', text)
        sets = [e for e in guard.iter('set_value') if e.get('name') == 'md.$X4LAN_MentorSpeak.{$X4LAN_Slot}']
        self.assertEqual([e.get('exact') for e in sets], ['player.age'])
        self.assertNotIn('md.$LastMentorSpeak', text)   # the stock value stays the stock script's

    def test_the_copies_with_mentors_are_the_ones_named(self):
        import native_gate_plot_copies as plot_copies
        # the Terran way to the headquarters names no mentor: its talks stand in the headquarters' script
        scripts = {p['script'] for name, p in plot_copies.PLOTS.items() if name != plot_copies.TERRAN_WAY}
        self.assertEqual(scripts, {'Story_Yaki', 'X4Ep1_Mentor_Subscriptions', 'Story_Unbihexium'})


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def test_the_terran_way_names_no_mentor(self):
        import native_gate_plot_copies as plot_copies
        for name, plot in plot_copies.PLOTS.items():
            text = (Path(GAMEDATA) / plot['extension'] / 'md' / plot['file']).read_text(encoding='utf-8')
            self.assertEqual('md.Setup.AddStoryMentor' in text, name != plot_copies.TERRAN_WAY, name)

    def test_the_trigger_reads_the_slots_time(self):
        root = ET.parse(Path(GAMEDATA) / 'ego_dlc_mini_01/md/story_hyperion.xml').getroot()
        cue = next(e for e in root.iter('cue') if e.get('name') == 'Hyperion_Sighting_Triggers')
        self.assertIn(STOCK, [e.get('value') for e in cue.find('conditions')])
        gamestarts.apply_diff(root, ET.parse(PATCH).getroot(), PATCH.name)
        values = [e.get('value') for e in cue.find('conditions')]
        self.assertNotIn(STOCK, values)
        self.assertEqual(sum(v.startswith('if global.$X4LAN_Players?') for v in values if v), 1)

    def test_the_mentor_update_gets_the_slot_lines(self):
        root = ET.parse(Path(GAMEDATA) / 'base/md/setup.xml').getroot()
        diff = ET.Element('diff')
        diff.extend(mentor_add())
        gamestarts.apply_diff(root, diff, GROUPS.name)
        cue = next(e for e in root.iter('cue') if e.get('name') == 'LastSpeak_Update')
        actions = cue.find('actions')
        self.assertEqual(actions[0].get('exact'), 'player.age')   # the stock line first, untouched
        self.assertEqual(actions[-1].get('value'), 'global.$X4LAN_Players? and parent.$story')


if __name__ == '__main__':
    unittest.main()
