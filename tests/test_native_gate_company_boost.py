"""Own companies: BoostRelations (aiscripts/lib.boost.relations.xml) swaps relation boosts against a player 2..N
company ship onto the NPC object toward that company, as stock X4 does for player 1's ships (issue #79):
tools/dev/native_gate_company_boost.xml. Read only: the diff's form, synthetic application, and with X4LAN_GAMEDATA
(the unpacked game data of X4 9.00) its application to the stock script by the gamestarts diff reader. Not evidence
of live-game behaviour (a live X4 run is)."""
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
BOOST = DEV / 'native_gate_company_boost.xml'
TARGET = 'aiscripts/lib.boost.relations.xml'
COMPANY = "(@global.$X4LAN_Companies.{'$' + $_boostobject.trueowner.id} == true)"
GUARD_EXPECTED = '($_boostobject.isplayerowned or %s) and not @$_otherboostobject' % COMPANY
SWAP_EXPECTED = '$_boostobject.isplayerowned or (%s and not $_otherboostobject.isplayerowned)' % COMPANY


def diff_of(path):
    root = ET.parse(path).getroot()
    assert root.tag == 'diff'
    return root


class FormTests(unittest.TestCase):
    def test_is_stock_scripts_only_patch(self):
        self.assertEqual(defaults.MD_PATCHES[TARGET], BOOST.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(BOOST.name), 1)
        self.assertEqual(diff_of(BOOST).tag, 'diff')

    def test_boost_guard_and_swap_include_company_ships(self):
        diff = diff_of(BOOST)
        self.assertEqual([(e.tag, e.get('sel').rsplit('/', 1)[-1], e.text) for e in diff], [
            ('replace', '@value', GUARD_EXPECTED),
            ('replace', '@value', SWAP_EXPECTED),
        ])
        self.assertIn("actions[@name='BoostRelations']/do_if[@value='$_boostobject.isplayerowned and not @$_otherboostobject']", diff[0].get('sel'))
        self.assertIn("do_if[@value='@$_otherboostobject']/do_if[@value='$_boostobject.isplayerowned']", diff[1].get('sel'))

    def test_applies_to_stock_shaped_boost_relations_tree(self):
        stock = ET.fromstring(
            "<aiscript name='lib.boost.relations'><interrupts><library><actions name='BoostRelations'>"
            "<do_if value='$_boostobject.isplayerowned and not @$_otherboostobject'><return/></do_if>"
            "<do_if value='@$_otherboostobject'><do_if value='$_boostobject.isplayerowned'/></do_if>"
            "</actions></library></interrupts></aiscript>"
        )
        gamestarts.apply_diff(stock, diff_of(BOOST), BOOST.name)
        actions = stock.find('interrupts/library/actions')
        self.assertEqual(actions[0].get('value'), GUARD_EXPECTED)
        self.assertEqual(actions[1][0].get('value'), SWAP_EXPECTED)


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def test_boost(self):
        root = ET.parse(Path(GAMEDATA) / 'base' / TARGET).getroot()
        gamestarts.apply_diff(root, diff_of(BOOST), BOOST.name)
        actions = root.find("./interrupts/library/actions[@name='BoostRelations']")
        self.assertIsNotNone(actions)
        guard = [e for e in actions.findall('do_if') if e.get('value') == GUARD_EXPECTED]
        self.assertEqual(len(guard), 1)
        other = actions.find("./do_if[@value='@$_otherboostobject']")
        self.assertIsNotNone(other)
        swap = [e for e in other.findall('do_if') if e.get('value') == SWAP_EXPECTED]
        self.assertEqual(len(swap), 1)
        self.assertEqual(ET.tostring(root, encoding='unicode').count('X4LAN_Companies'), 2)


if __name__ == '__main__':
    unittest.main()
