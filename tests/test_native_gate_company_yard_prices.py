"""Own companies: X4's own companies pay at every player's yard what they pay at player 1's (row 361): for the ships they
order (md/job_helper.xml), for supplies (aiscripts/interrupt.restock.xml) and for repairs (aiscripts/order.repair.xml).
Read only: each diff applied to a tree of the stock shape, and to the stock scripts where they are at hand (X4LAN_GAMEDATA, the
unpacked game data of X4 9.00, or the x4-re copy). Not evidence of a live game (a game is); the money itself is moved by
players/factions/company_accounts/delivery.rs, which has its own tests."""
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
RE = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re'))
STOCK = next((p for p in ([Path(GAMEDATA) / 'base'] if GAMEDATA else []) + [RE / 'gamescripts/resolved/base'] if p.is_dir()), None)
JOBS, SUPPLIES, REPAIRS = 'md/job_helper.xml', 'aiscripts/interrupt.restock.xml', 'aiscripts/order.repair.xml'
PLACE = '$destination_station_interrupt'


def players(yard):
    """The yard is player 1's company's, or a listed company's."""
    return "(%s.isplayerowned or @global.$X4LAN_Companies.{'$' + %s.owner.id} == true)" % (yard, yard)


# What each script reads instead of the stock line: (stock, ours, how often).
CHANGED = {
    JOBS: [('if $Shipyard.isplayerowned then $ShipCostTable.{$Shipyard} else 0Cr',
            'if ' + players('$Shipyard') + ' then $ShipCostTable.{$Shipyard} else 0Cr', 1)],
    SUPPLIES: [('not this.isplayerowned and %s.isplayerowned' % PLACE, 'not this.isplayerowned and ' + players(PLACE), 4)],
    REPAIRS: [('$destination.isplayerowned', players('$destination'), 1),
              ('$destination.isclass.station', '$destination.isplayerowned and $destination.isclass.station', 1)]}


class Tests(unittest.TestCase):
    def changes(self, target, root):
        """Every attribute our diff changes, counted; nothing is added or taken away."""
        patch = DEV / defaults.MD_PATCHES[target]
        before = [(e, dict(e.attrib)) for e in root.iter()]
        gamestarts.apply_diff(root, ET.parse(patch).getroot(), patch.name)
        self.assertEqual([e for e, _ in before], list(root.iter()))
        found = {}
        for element, stock in before:
            self.assertEqual(set(stock), set(element.attrib))
            for name, value in stock.items():
                if element.get(name) != value:
                    pair = (value, element.get(name))
                    found[pair] = found.get(pair, 0) + 1
        return found

    def test_each_patch_is_listed_once(self):
        for target in CHANGED:
            patch = defaults.MD_PATCHES[target]
            self.assertTrue((DEV / patch).is_file())
            self.assertEqual(list(defaults.MD_PATCHES.values()).count(patch), 1)

    def test_a_repair_is_paid_at_every_players_yard(self):
        root = ET.fromstring('<aiscript><attention><actions><do_if value="this.ship.isplayerowned"/><do_elseif value="$destination.isplayerowned">'
                             '<transfer_money from="this.owner" to="$destination" amount="$repairprice"/>'
                             '<do_if value="$destination.isclass.station"><write_to_logbook/></do_if></do_elseif></actions></attention></aiscript>')
        self.assertEqual(self.changes(REPAIRS, root), {(stock, ours): n for stock, ours, n in CHANGED[REPAIRS]})

    @unittest.skipUnless(STOCK, 'needs the unpacked game data of X4 9.00, read only')
    def test_the_stock_scripts(self):
        for target, expected in CHANGED.items():
            with self.subTest(target):
                root = ET.parse(STOCK / target).getroot()
                self.assertEqual(self.changes(target, root), {(stock, ours): n for stock, ours, n in expected})


if __name__ == '__main__':
    unittest.main()
