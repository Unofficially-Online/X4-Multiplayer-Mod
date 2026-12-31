"""Own companies: X4's lost ship replacement is offered once any player's company has a yard (md/fleet_reconstitution.xml,
tools/dev/native_gate_company_lost_ships.xml). Read only: the diff's form, its application to a tree of the stock shape,
and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) to the stock script. Not evidence of a live game (a game is)."""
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
PATCH = DEV / 'native_gate_company_lost_ships.xml'
TARGET = 'md/fleet_reconstitution.xml'
FOUND = 'this.$FoundShipyard'


class Tests(unittest.TestCase):
    def check(self, root):
        gamestarts.apply_diff(root, ET.parse(PATCH).getroot(), PATCH.name)
        actions = [c for c in root.iter('cue') if c.get('name') == 'EnableUI_Periodic'][0].find('actions')
        stock, ours, enable = list(actions)[:3]
        self.assertEqual((stock.tag, stock.get('name'), stock.get('faction')), ('find_station_by_true_owner', FOUND, 'faction.player'))
        self.assertEqual((enable.tag, enable.get('value')), ('do_if', FOUND))
        self.assertEqual(enable[0].tag, 'enable_lost_ship_replacement')
        # only when player 1's company has none, only a listed company's, and the first one found is enough
        self.assertEqual((ours.tag, ours.get('value')), ('do_if', f'not @{FOUND} and global.$X4LAN_Companies?'))
        inner = ours.find('do_all/do_if')
        self.assertEqual(inner.get('value'), f"not @{FOUND} and @global.$X4LAN_Companies.{{'$' + lookup.faction.{{$X4LAN_I}}.id}} == true")
        self.assertEqual(dict(inner[0].attrib, faction='faction.player'), stock.attrib)
        self.assertEqual(inner[0].get('faction'), 'lookup.faction.{$X4LAN_I}')

    def test_form(self):
        self.assertEqual(defaults.MD_PATCHES[TARGET], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)
        self.check(ET.fromstring(
            f'<mdscript><cues><cue name="Init"><cues><cue name="EnableUI"><cues><cue name="EnableUI_Periodic"><actions><find_station_by_true_owner name="{FOUND}" '
            f'faction="faction.player" canbuildships="true" space="player.galaxy"/><do_if value="{FOUND}"><enable_lost_ship_replacement/></do_if>'
            f'<remove_value name="{FOUND}"/></actions></cue></cues></cue></cues></cue></cues></mdscript>'))

    @unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
    def test_the_stock_script(self):
        self.check(ET.parse(Path(GAMEDATA) / 'base' / TARGET).getroot())


if __name__ == '__main__':
    unittest.main()
