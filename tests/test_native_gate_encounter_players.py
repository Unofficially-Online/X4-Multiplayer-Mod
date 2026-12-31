"""tools/dev/native_gate_encounter_players.xml (docs/P1_ONLY_CONTENT.md L4): X4's encounters start around the player whose
ship changed zone, with each player's own cooldown. Read only: the diff's form, and with X4LAN_GAMEDATA (the unpacked game
data of X4 9.00) its application to the stock md/encounters.xml by the gamestarts diff reader. Not evidence of the game's
own encounters (a live run with player 2 alone is)."""
import os
import re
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
PATCH = DEV / 'native_gate_encounter_players.xml'
V2 = "/mdscript/cues/cue[@name='Manager']/cues/cue[@name='PlayerChangedZone_Wrapper']/cues/cue[@name='PlayerChangedZone_v2']"
ENCOUNTERS = ('Lone_Plunderer', 'Resource_Scout_Low', 'Lone_Miner', 'Mining_Group_Small', 'Mining_Group_Large', 'Xenon_S_Lone',
              'Xenon_S_Group', 'Khaak_S_Lone', 'Khaak_S_Group')


class FormTests(unittest.TestCase):
    def setUp(self):
        self.diff = ET.parse(PATCH).getroot()

    def test_it_is_the_stock_scripts_only_patch(self):
        self.assertEqual(defaults.MD_PATCHES['md/encounters.xml'], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)
        self.assertEqual(self.diff.tag, 'diff')

    def test_the_zone_change_is_the_named_players_with_its_own_cooldown(self):
        sels = [(e.tag, e.get('sel'), e.get('pos')) for e in self.diff]
        self.assertIn(('remove', V2 + '/conditions/check_age', None), sels)          # the shared cooldown leaves the conditions
        resolve = next(e for e in self.diff if e.get('sel') == V2 + '/actions[1]')
        text = ET.tostring(resolve, encoding='unicode')
        self.assertEqual(resolve[1].get('exact'), '[player.entity]')               # player 1 first, then the named list
        self.assertIn('$X4LAN_E != @global.$X4LAN_EncServer', text)
        self.assertIn('@$X4LAN_E.container == $playership', text)
        self.assertIn('Manager.$X4LAN_Next.{$X4LAN_Player}? then Manager.$X4LAN_Next.{$X4LAN_Player} else (if $X4LAN_Player == player.entity then Manager.$NextCheckTime else 0s)', text)
        # the first zone change finds no table yet: asked with @, X4 writes no failed lookup
        self.assertNotIn('typeof Manager.', PATCH.read_text(encoding='utf-8'))
        check = next(e for e in self.diff if e.get('sel') == V2 + '/actions[2]/do_if/@value')
        self.assertEqual(check.text, '$playership and @$X4LAN_Player.exists and ($playership == $X4LAN_Player.container) and $playership.sector')
        hand = next(e for e in self.diff if e.get('sel') == V2 + '/actions[2]/do_if/do_if/do_if/signal_cue_instantly')
        self.assertEqual(hand.get('pos'), 'before')
        self.assertEqual([c.get('name') for c in hand], ['Manager.$X4LAN_Ship', 'Manager.$X4LAN_Player'])
        named = self.diff[0].find("cue[@name='X4LAN_EncNamed']")
        self.assertEqual(named.find('conditions/event_ui_triggered').get('control'), "'Players'")
        self.assertEqual(self.diff[0].find("cue[@name='X4LAN_EncServer']/conditions/event_ui_triggered").get('control'), "'Server'")

    def test_every_encounter_takes_the_handed_ship(self):
        for name in ENCOUNTERS:
            sel = "/mdscript/cues/cue[@name='%s']/cues/cue[@name='%s_New_Encounter_Check']/actions" % (name, name)
            add = next(e for e in self.diff if e.get('sel') == sel)
            self.assertEqual(add.get('pos'), 'prepend')
            self.assertEqual(add[0].get('exact'), 'if @Manager.$X4LAN_Ship.exists then Manager.$X4LAN_Ship else player.ship')
        replaced = [e for e in self.diff if e.tag == 'replace' and 'PlayerChangedZone' not in e.get('sel')]
        self.assertEqual(len(replaced), 39)
        for e in replaced:
            self.assertNotRegex(e.text, r'player\.(ship|sector|entity)')
            self.assertIn('$X4LAN_Ship', e.text)


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def test_it_applies_to_the_stock_script(self):
        root = ET.parse(Path(GAMEDATA) / 'base/md/encounters.xml').getroot()
        gamestarts.apply_diff(root, ET.parse(PATCH).getroot(), PATCH.name)
        left = []
        for e in root.iter():
            for k, v in e.attrib.items():
                if re.search(r'player\.(ship|sector|entity|container)', v) and e.tag != 'debug_text':
                    left.append(v)
        # only the fallbacks (no ship handed over), player 1 at the head of the list and player 1's stock cooldown name player 1
        self.assertEqual(sorted(set(left)), ['[player.entity]', 'if @Manager.$X4LAN_Ship.exists then Manager.$X4LAN_Ship else player.ship',
                                             'not $X4LAN_Player or player.age lt (if Manager.$X4LAN_Next.{$X4LAN_Player}? then Manager.$X4LAN_Next.'
                                             '{$X4LAN_Player} else (if $X4LAN_Player == player.entity then Manager.$NextCheckTime else 0s))'])
        v2 = root.find(".//cue[@name='PlayerChangedZone_v2']")
        self.assertEqual([c.tag for c in v2.find('conditions')], ['event_object_changed_zone', 'check_value', 'check_value', 'check_value'])
        self.assertEqual([c.get('name') for c in root.find(".//cue[@name='Manager']/cues")][-2:], ['X4LAN_EncServer', 'X4LAN_EncNamed'])


if __name__ == '__main__':
    unittest.main()
