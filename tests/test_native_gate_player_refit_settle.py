"""A refit's settlement for every player's own company (tools/dev/native_gate_player_refit.xml; bug-sale, 18 Dec).

X4 settles a player's refit (equipment bought or removed at a wharf, shipyard or equipment dock) when the yard starts
the work (aiscripts/build.shiptrader.xml): the build's price against the money paid at the confirm, a refund for
removed equipment. Only builds of X4's player faction are settled. In own companies a player 2..N's confirm runs in
that player's faction scope, so the build's faction is x4lan_player<k> and the refund was never paid.

Static checks: the diff's settlement selectors hit one node each in the stock script, the stock values are the ones
replaced, and the patched settlement takes a build of the player faction as the stock does and a build of a player's
own company with that company's account, at another player's yard too. With lxml and the read-only stock script (X4LAN_GAMEDATA's or the x4-re
copy). Nothing here runs X4: the live proof is the action test's refit with removed equipment.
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
BLOCK = "//do_elseif[set_value/@name='$buildaborted']/do_if[set_value/@name='$buildprice']"
POOL = '[' + ', '.join("'x4lan_player%d'" % i for i in range(1, 17)) + ']'
PLAYERS = "['player', " + POOL[1:]       # player 1's faction is one of the players' companies, too


def ops(kind='replace'):
    """The diff's operations of that kind (None: all; the add is the new ship's pilot: test_native_gate_player_newship_pilot)."""
    return [op for op in etree.parse(str(PATCH)).getroot() if isinstance(op.tag, str) and kind in (None, op.tag)]


def patched():
    doc = etree.parse(str(STOCK[0]))
    for op in ops():
        nodes = doc.xpath(op.get('sel'))
        assert len(nodes) == 1, (op.get('sel'), len(nodes))
        node = nodes[0]
        assert op.tag == 'replace' and getattr(node, 'attrname', None), op.get('sel')
        node.getparent().set(node.attrname, op.text)
    return doc


@unittest.skipIf(etree is None or not STOCK, 'needs lxml and the stock aiscripts/build.shiptrader.xml (read only)')
class SettlementTests(unittest.TestCase):
    def test_the_stock_settlement_is_the_player_factions_only(self):
        doc = etree.parse(str(STOCK[0]))
        block = doc.xpath(BLOCK)
        self.assertEqual(len(block), 1)
        self.assertEqual(block[0].get('value'), '$build.faction == faction.player and not this.isplayerowned')
        moves = block[0].xpath('.//transfer_money')
        self.assertEqual([(m.get('from'), m.get('to')) for m in moves],
                         [('faction.player', 'this.object'), ('this.object', 'faction.player')])
        self.assertEqual(block[0].xpath("do_if[@value='$missingpayment gt 0']/do_if/@value"),
                         ['player.money lt $missingpayment'])

    def test_every_selector_hits_one_node(self):
        doc = etree.parse(str(STOCK[0]))
        for op in ops(None):
            self.assertEqual(len(doc.xpath(op.get('sel'))), 1, op.get('sel'))

    def test_a_players_own_company_is_settled_with_its_own_account(self):
        block = patched().xpath(BLOCK)
        self.assertEqual(len(block), 1)
        cond = block[0].get('value')
        # by the ids, whoever's scope the yard's script runs in; not at the buyer's own yard, but at another player's
        own = "@%s.indexof.{@$build.faction.id} and ($build.faction.id == 'player' or $build.faction.hasownaccount)" % PLAYERS
        self.assertEqual(cond, own + ' and $build.faction != this.owner')
        who = 'if $build.faction == faction.player then faction.player else $build.faction'
        moves = block[0].xpath('.//transfer_money')
        self.assertEqual([(m.get('from'), m.get('to')) for m in moves], [(who, 'this.object'), ('this.object', who)])
        self.assertEqual(block[0].xpath("do_if[@value='$missingpayment gt 0']/do_if/@value"),
                         ['(if $build.faction == faction.player then player.money else $build.faction.money) lt $missingpayment'])
        # No other place of the settlement names the player faction's account.
        text = etree.tostring(block[0], encoding='unicode')
        self.assertNotIn('"faction.player"', text)
        self.assertNotIn('player.money lt', text.replace('then player.money else', ''))

    def test_the_notice_names_what_a_players_company_paid(self):
        stock = etree.parse(str(STOCK[0])).xpath("//set_value[@name='$finishedbuildprice']/@exact")
        self.assertEqual(stock, ['event.param3.price'])
        ours = patched().xpath("//set_value[@name='$finishedbuildprice']/@exact")
        self.assertEqual(ours, ['if @%s.indexof.{@$object.owner.id} then event.param3.transferredamount else event.param3.price' % PLAYERS])

    def test_the_refit_start_clause_is_kept(self):
        start = patched().xpath("//do_elseif[set_value/@name='$buildaborted']/@value")
        self.assertEqual(len(start), 1)
        self.assertIn('@player.entity.$X4LAN_Controlled.indexof.{$build.buildobject}', start[0])


class ScopeWiringTests(unittest.TestCase):
    def test_a_slots_confirm_runs_in_its_faction_scope(self):
        """Why the build's faction is x4lan_player<k>: the replay swaps X4's player faction for the record's run."""
        records = (ROOT / 'src/native/engine/presentation/ui/menus/ui_build/records.h').read_text(encoding='utf-8')
        self.assertIn('uitrade_scope_enter(slot)', records)
        scope = (ROOT / 'src/native/engine/presentation/ui/menus/ui_trade/factions.h').read_text(encoding='utf-8')
        self.assertIn('*uitrade_player_faction() = faction;', scope)

    def test_the_patch_ships_for_the_ship_trader(self):
        import sys
        sys.path.insert(0, str(DEV))
        import native_gate_defaults as defaults
        self.assertEqual(defaults.MD_PATCHES['aiscripts/build.shiptrader.xml'], 'native_gate_player_refit.xml')


if __name__ == '__main__':
    unittest.main()
