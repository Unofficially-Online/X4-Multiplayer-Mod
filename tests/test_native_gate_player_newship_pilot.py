"""A new ship of a player's own company gets its pilot as player 1's does (tools/dev/native_gate_player_refit.xml's add;
bug-shipyard-4, 19 Dec: the owner, as the joiner in own companies: a ship bought at a wharf "didn't get a pilot").

X4 hires a new ship's pilot when its build finishes (aiscripts/build.shiptrader.xml, event_build_finished): for a ship
of its player faction from the yard owner's people with the rookie tag, for any other from the ship owner's own people.
In own companies a player 2..N's ship belongs to x4lan_player<k>, a faction without people of its own: no pilot.

Static checks with lxml and the read-only stock script (X4LAN_GAMEDATA's or the x4-re copy): the add lands once, just
before the pilot is made, inside the new-ship branch; it takes effect only for a ship of a player's own company that is
not the player faction's; and what it sets is exactly the stock player branch's choice (the same owner expression, the
same races expression, the stock tags plus the same rookie tag), so the two cannot drift apart unseen. Nothing
here runs X4: the live proof is the action test shipbuy_crew (the joiner's bought ship has a pilot).
"""
import os
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
try:
    from lxml import etree
except ImportError:
    etree = None
RE = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re'))
GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
STOCK = [p for p in ([Path(GAMEDATA) / 'base/aiscripts/build.shiptrader.xml'] if GAMEDATA else [])
         + [RE / 'gamescripts/resolved/base/aiscripts/build.shiptrader.xml'] if p.is_file()]
PATCH = DEV / 'native_gate_player_refit.xml'
PILOT = "//create_control_entity[@name='$newpilot']"
POOL = '[' + ', '.join("'x4lan_player%d'" % i for i in range(1, 17)) + ']'


def the_add():
    adds = [op for op in etree.parse(str(PATCH)).getroot() if isinstance(op.tag, str) and op.tag == 'add']
    assert len(adds) == 1, len(adds)
    return adds[0]


def patched():
    """The stock script with every operation of the diff applied as X4's diff loader does (replace of an attribute,
    add before a node)."""
    doc = etree.parse(str(STOCK[0]))
    for op in etree.parse(str(PATCH)).getroot():
        if not isinstance(op.tag, str):
            continue
        nodes = doc.xpath(op.get('sel'))
        assert len(nodes) == 1, (op.get('sel'), len(nodes))
        node = nodes[0]
        if op.tag == 'replace':
            node.getparent().set(node.attrname, op.text)
        else:
            assert op.tag == 'add' and op.get('pos') == 'before', op.tag
            for child in [c for c in op if isinstance(c.tag, str)]:
                node.addprevious(child)
    return doc


@unittest.skipIf(etree is None or not STOCK, 'needs lxml and the stock aiscripts/build.shiptrader.xml (read only)')
class NewShipPilotTests(unittest.TestCase):
    def stock_branch(self):
        doc = etree.parse(str(STOCK[0]))
        made = doc.xpath(PILOT)
        self.assertEqual(len(made), 1)
        block = made[0].getparent()
        own = block.xpath("do_if[@value='$playerownedobject']")
        self.assertEqual(len(own), 1)
        return block, own[0]

    def test_the_stock_hires_a_non_player_ships_pilot_from_its_owner(self):
        """The cause: only the player faction's ship takes the yard owner's people; any other its owner's."""
        block, own = self.stock_branch()
        self.assertEqual(own.xpath("set_value[@name='$select_owner']/@exact"), ['this.owner'])
        self.assertEqual(own.xpath("following-sibling::do_else[1]/set_value[@name='$select_owner']/@exact"), ['$object.owner'])
        made = block.xpath('create_control_entity[@name=\'$newpilot\']')[0]
        self.assertEqual(made.xpath('select/@faction'), ['$select_owner'])
        self.assertEqual(made.xpath('owner/@exact'), ['$object.owner'])

    def test_the_add_lands_once_just_before_the_pilot(self):
        doc = patched()
        made = doc.xpath(PILOT)
        self.assertEqual(len(made), 1)
        before = made[0].getprevious()
        while before is not None and not isinstance(before.tag, str):
            before = before.getprevious()
        self.assertEqual(before.tag, 'do_if')
        self.assertEqual(before.get('value'), 'not $playerownedobject and @%s.indexof.{@$object.owner.id}' % POOL)
        # inside the new-ship branch, after the stock choice (the tags list is set before it)
        names = [e.get('name') for e in before.itersiblings(preceding=True) if e.tag == 'set_value']
        self.assertIn('$pilottags', names)
        self.assertIn('$select_races', names)

    def test_a_company_ship_takes_player_ones_choice(self):
        """What the add sets is the stock player branch's choice, expression for expression."""
        block, own = self.stock_branch()
        add = the_add()
        branch = [c for c in add if isinstance(c.tag, str)][0]
        self.assertEqual(branch.xpath("set_value[@name='$select_owner']/@exact"), own.xpath("set_value[@name='$select_owner']/@exact"))
        races = own.xpath('do_if')[0]
        mine = branch.xpath('do_if')[0]
        self.assertEqual(mine.get('value'), races.get('value'))
        self.assertEqual([(e.tag, dict(e.attrib)) for e in mine if isinstance(e.tag, str)],
                         [(e.tag, dict(e.attrib)) for e in races if isinstance(e.tag, str)])
        tags = block.xpath("set_value[@name='$pilottags']/@exact")[0]
        rookie = block.xpath("do_if[@value='$playerownedobject or $playerownedbuilder']/append_to_list/@exact")
        self.assertEqual(rookie, ['tag.rookie'])
        self.assertEqual(branch.xpath("set_value[@name='$pilottags']/@exact"), [tags[:-1] + ', ' + rookie[0] + ']'])

    def test_the_patch_ships_for_the_ship_trader(self):
        import sys
        sys.path.insert(0, str(DEV))
        import native_gate_defaults as defaults
        self.assertEqual(defaults.MD_PATCHES['aiscripts/build.shiptrader.xml'], 'native_gate_player_refit.xml')


if __name__ == '__main__':
    unittest.main()
