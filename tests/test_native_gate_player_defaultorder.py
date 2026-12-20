"""A ship of a player's own company without a commander gets player 1's default order (tools/dev/native_gate_player_defaultorder.xml;
bug-shipyard-6, 19 Dec: in game bp1 the two ships player 2 bought at a wharf undocked by themselves on Patrol, player 1's
two waited docked).

X4 gives a ship without a commander its default order in aiscripts/lib.request.orders: a ship of the player faction
waits (docked ships stay), any other takes an NPC's order (build jobs for a builder, Patrol for an armed ship). In own
companies a player 2..N's ships belong to x4lan_player<k>, which the simulation never reads as the player faction.

Static checks: the patch's form and its one condition (the companies list read exactly as native_gate_player_staydocked.xml
reads it, filled by the identity step); with lxml and the read-only stock script (X4LAN_GAMEDATA's or the x4-re copy) its
selector hits one node, the NPC branch, whose sibling else is the player's Wait. Nothing here runs X4: the live proof is
the action test shipbuy_crew (player 2's bought ships stay docked on Wait as player 1's).
"""
import os
from pathlib import Path
import sys
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402

try:
    from lxml import etree
except ImportError:
    etree = None
RE = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re'))
GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
STOCK = [p for p in ([Path(GAMEDATA) / 'base/aiscripts/lib.request.orders.xml'] if GAMEDATA else [])
         + [RE / 'gamescripts/resolved/base/aiscripts/lib.request.orders.xml'] if p.is_file()]
PATCH = DEV / 'native_gate_player_defaultorder.xml'
STAYDOCKED = DEV / 'native_gate_player_staydocked.xml'
TEST = 'not $object.isplayerowned'
LISTED = "(@global.$X4LAN_Companies.{'$' + $object.owner.id} == true)"


class FormTests(unittest.TestCase):
    def test_it_ships_once_for_the_stock_script(self):
        self.assertEqual(defaults.MD_PATCHES['aiscripts/lib.request.orders.xml'], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)

    def test_one_condition_more_on_the_stock_test(self):
        diff = ET.parse(PATCH).getroot()
        self.assertEqual(diff.tag, 'diff')
        self.assertEqual([e.tag for e in diff], ['replace'])
        sel = diff[0].get('sel')
        self.assertTrue(sel.startswith('/aiscript/'), sel)
        self.assertTrue(sel.endswith("/do_elseif[@value='%s']/@value" % TEST), sel)
        self.assertEqual(diff[0].text, '%s and not %s' % (TEST, LISTED))

    def test_the_companies_are_read_as_the_stay_docked_patch_reads_them(self):
        """One list for both patches: the identity step's global.$X4LAN_Companies, keyed '$' + faction id, true when listed
        (only with native_gate_slot_ship_stay_docked on: test_a_slot_ship_stays_docked_as_player_ones)."""
        stay = ET.parse(STAYDOCKED).getroot()[0].text
        self.assertIn(LISTED.replace('$object', 'this.ship'), stay)
        identity = (DEV / 'native_gate_player_identity.xml').read_text(encoding='utf-8')
        self.assertIn('''<set_value name="global.$X4LAN_Companies.{'$' + $f.id}" exact="true"/>''', identity)


def patched():
    """The stock script with the diff applied as X4's diff loader does (replace of an attribute), and the node it hit."""
    doc = etree.parse(str(STOCK[0]))
    op = etree.parse(str(PATCH)).getroot()[0]
    nodes = doc.xpath(op.get('sel'))
    assert len(nodes) == 1, (op.get('sel'), len(nodes))
    nodes[0].getparent().set(nodes[0].attrname, op.text)
    return doc, nodes[0].getparent()


@unittest.skipIf(etree is None or not STOCK, 'needs lxml and the stock aiscripts/lib.request.orders.xml (read only)')
class StockTests(unittest.TestCase):
    def test_the_selector_hits_the_npc_branch_of_a_ship_without_commander(self):
        doc, branch = patched()
        self.assertEqual(branch.tag, 'do_elseif')
        self.assertEqual(branch.getparent().get('value'), 'not $commander.isoperational')
        npc = [o.get('id') for o in branch.iter('create_order')]
        self.assertIn("'Patrol'", npc)
        self.assertIn("'FindBuildTasks'", npc)

    def test_a_listed_company_ship_falls_through_to_the_players_wait(self):
        doc, branch = patched()
        player = branch.getnext()
        while not isinstance(player.tag, str):
            player = player.getnext()
        self.assertEqual(player.tag, 'do_else')
        orders = player.findall('create_order')
        self.assertEqual([(o.get('id'), o.get('default')) for o in orders], [("'Wait'", 'true')])
        self.assertEqual(orders[0].find('param').attrib, {'name': 'allowdocked', 'value': 'not $object.iscapitalship'})

    def test_nothing_else_of_the_script_changes(self):
        stock = etree.parse(str(STOCK[0]))
        doc, branch = patched()
        a = [(e.tag, dict(e.attrib)) for e in stock.iter() if isinstance(e.tag, str)]
        b = [(e.tag, dict(e.attrib)) for e in doc.iter() if isinstance(e.tag, str)]
        self.assertEqual(len(a), len(b))
        self.assertEqual([i for i, (x, y) in enumerate(zip(a, b)) if x != y], [b.index(('do_elseif', dict(branch.attrib)))])


if __name__ == '__main__':
    unittest.main()
