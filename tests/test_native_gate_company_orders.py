"""Own companies: a company ship answers a halt and an attack by its company's standing orders, as the player faction's
ships do (owncompany-gaps, 19 Dec 2026): tools/dev/native_gate_company_halt.xml (aiscripts/lib.respond.inspected.xml) and
native_gate_company_attacked.xml (aiscripts/interrupt.attacked.xml). Read only: the diffs' form, and with X4LAN_GAMEDATA
(the unpacked game data of X4 9.00) their application to the stock scripts by the gamestarts diff reader. Not evidence of
a live answer (a game is)."""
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
HALT = DEV / 'native_gate_company_halt.xml'
ATTACKED = DEV / 'native_gate_company_attacked.xml'
COMPANY = "(@global.$X4LAN_Companies.{'$' + this.ship.trueowner.id} == true)"
TARGETS = {'aiscripts/lib.respond.inspected.xml': HALT, 'aiscripts/interrupt.attacked.xml': ATTACKED}


def diff_of(path):
    root = ET.parse(path).getroot()
    assert root.tag == 'diff'
    return root


class FormTests(unittest.TestCase):
    def test_each_is_its_stock_scripts_only_patch(self):
        for stock, patch in TARGETS.items():
            self.assertEqual(defaults.MD_PATCHES[stock], patch.name)
            self.assertEqual(list(defaults.MD_PATCHES.values()).count(patch.name), 1)
            self.assertEqual(diff_of(patch).tag, 'diff')

    def test_halt_takes_the_player_way_for_a_company_ship_without_player_ones_question(self):
        diff = diff_of(HALT)
        values = [(e.tag, e.get('sel').rsplit('/', 1)[-1], e.text) for e in diff]
        self.assertEqual(values, [
            ('replace', '@value', 'not (this.isplayerowned or %s) or ($response == \'distract\')' % COMPANY),
            ('replace', '@value', 'not (this.isplayerowned or %s) or ($response == \'distract\')' % COMPANY),
            ('add', 'write_to_logbook', 'if this.isplayerowned then 100 else 0'),
            ('replace', '@value', "this.isplayerowned and this.ship.signal.{$mode}.shouldaskplayer and ($mode == 'piratehalt' or "
                                  "this.inventory.illegalto.{this.zone.policefaction} or this.assignedcontrolled.cargo.illegalto.{this.zone.policefaction})"),
            ('replace', '@value', 'this.isplayerowned or %s' % COMPANY)])
        self.assertEqual(diff[2].get('type'), '@chance')
        # the branch's own value is replaced last: the selectors before it still name the stock value
        self.assertTrue(all("do_if[@value='this.isplayerowned']" in e.get('sel') for e in diff[2:]))

    def test_attacked_answers_as_the_player_factions_ships(self):
        diff = diff_of(ATTACKED)
        company = "(@global.$X4LAN_Companies.{'$' + event.object.trueowner.id} == true)"
        self.assertEqual([e.text for e in diff], ['event.object.isplayerowned or %s' % company,
                                                  "not (event.object.isplayerowned or %s) or (@event.object.signal.{'attacked'}.response.id == 'distract')" % company])
        self.assertIn("check_any[@comment='fight or flight']/check_all[@comment='flee']", diff[0].get('sel'))


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def patched(self, stock):
        root = ET.parse(Path(GAMEDATA) / 'base' / stock).getroot()
        patch = TARGETS[stock]
        gamestarts.apply_diff(root, ET.parse(patch).getroot(), patch.name)
        return root

    def test_halt(self):
        root = self.patched('aiscripts/lib.respond.inspected.xml')
        actions = root.find('attention/actions')
        branch = [c for c in actions if c.tag == 'do_if' and c.get('value') == 'this.isplayerowned or %s' % COMPANY]
        self.assertEqual(len(branch), 1)
        self.assertEqual(branch[0].find('write_to_logbook').get('chance'), 'if this.isplayerowned then 100 else 0')
        asks = [e.get('value') for e in branch[0].iter('do_if') if 'shouldaskplayer' in (e.get('value') or '')]
        self.assertEqual(len(asks), 1)
        self.assertTrue(asks[0].startswith('this.isplayerowned and '))
        flees = [e.get('value') for e in root.iter('param') if e.get('name') == 'deploydistraction']
        self.assertEqual(flees, ['not (this.isplayerowned or %s) or ($response == \'distract\')' % COMPANY] * 2)

    def test_attacked(self):
        root = self.patched('aiscripts/interrupt.attacked.xml')
        text = ET.tostring(root, encoding='unicode')
        self.assertEqual(text.count('X4LAN_Companies'), 2)
        flees = [e.get('value') for e in root.iter('param') if e.get('name') == 'deploydistraction']
        self.assertEqual(len(flees), 1)
        self.assertTrue(flees[0].startswith('not (event.object.isplayerowned or '))


if __name__ == '__main__':
    unittest.main()

if __name__ == '__main__':
    unittest.main()
