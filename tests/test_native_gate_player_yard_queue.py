"""An order of a player's own company at a yard waits for its wares as player 1's does (issue 61).

A player 2 with a company of their own ordered ships at a yard that lacked hull parts. After an hour the ships were gone from
the queue, and so was the money. X4 gives an order up after 40 minutes (warships) or 60, unless it is its one player
faction's (aiscripts/build.shiptrader.xml), and a waiting refit after 10 to 12 (aiscripts/order.build.equip.xml). The orders
of player 2 are x4lan_player2's. Found and first cured by von-Benette (issue 61, pull request 62); these are our words of it.

The conditions are evaluated: for player 1, for a player's own company and for anybody else, in X4's own script and in ours.
With the read-only stock scripts (X4LAN_GAMEDATA's or the x4-re copy). Nothing here runs X4. What an order cost
comes back in the gate: src/native/rust/engine/players/factions/company_accounts/refund.rs has its own tests.
"""
import itertools
import os
from pathlib import Path
import sys
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults
RE = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re'))
GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
FOLDERS = ([Path(GAMEDATA) / 'base'] if GAMEDATA else []) + [RE / 'gamescripts/resolved/base']
YARD, EQUIP = 'aiscripts/build.shiptrader.xml', 'aiscripts/order.build.equip.xml'
STOCK = {name: next((folder / name for folder in FOLDERS if (folder / name).is_file()), None) for name in (YARD, EQUIP)}
POOL = '[' + ', '.join("'x4lan_player%d'" % i for i in range(1, 17)) + ']'
QUEUE = "/aiscript/attention/actions/do_if[@value='$builds.count and this.object.freebuildprocessor']/"
FIRST, COMPANY, OTHERS = 'player 1', "a player's own company", 'anybody else'


def ops(name):
    """Our replaces of the four conditions of the queue, or the one of the equip order."""
    root = ET.parse(DEV / defaults.MD_PATCHES[name]).getroot()
    return [op for op in root if op.tag == 'replace' and (name == EQUIP or op.get('sel').startswith(QUEUE))]


def nodes_at(root, sel):
    """The elements whose `value` a selector of ours names."""
    path = sel.removeprefix('/aiscript/').removesuffix('/@value')
    assert sel == '/aiscript/%s/@value' % path, sel
    return root.findall('./' + path)


def conditions(name, is_ours):
    """The conditions as X4 reads them: its own, or behind our file, whose operations X4 applies one after the other."""
    root = ET.parse(STOCK[name]).getroot()
    nodes = []
    for op in ops(name):
        node, = nodes_at(root, op.get('sel'))
        nodes.append(node)
        if is_ours:
            node.set('value', op.text)
    return [node.get('value') for node in nodes]


def is_true(condition, who, **facts):
    """What X4 makes of `condition` for an order of `who`."""
    for name in ('$build', '$loopbuild'):
        condition = condition.replace('@%s.indexof.{@%s.faction.id}' % (POOL, name), 'company')
        condition = condition.replace('%s.faction == faction.player' % name, 'first')
        condition = condition.replace('%s.faction != faction.player' % name, '(not first)')
        condition = condition.replace('%s.isshipbuild' % name, 'ship')
    condition = condition.replace('@%s.indexof.{@this.ship.trueowner.id}' % POOL, 'company')
    condition = condition.replace('this.object.hasrelation.dock.{$build.faction}', 'dock').replace('this.isplayerowned', 'first')
    condition = condition.replace('$haswaitingplayerbuild', 'waiting').replace('$wait?', 'waiting')
    return bool(eval(condition, {'__builtins__': {}}, dict(facts, first=who == FIRST, company=who == COMPANY)))


@unittest.skipIf(not all(STOCK.values()), 'needs the stock scripts (read only)')
class YardQueueTests(unittest.TestCase):
    def cases(self):
        """Every condition and every state it asks for: (its number, X4's own, ours, the facts)."""
        both = [pair for name in (YARD, EQUIP) for pair in zip(conditions(name, False), conditions(name, True))]
        self.assertEqual(len(both), 5)
        for (number, (stock, ours)), values in itertools.product(enumerate(both), itertools.product((False, True), repeat=3)):
            yield number, stock, ours, dict(zip(('ship', 'dock', 'waiting'), values))

    def test_a_players_company_is_asked_like_player_one(self):
        for number, stock, ours, facts in self.cases():
            with self.subTest(condition=number, **facts):
                self.assertEqual(is_true(ours, COMPANY, **facts), is_true(stock, FIRST, **facts))

    def test_everybody_else_reads_the_stock_line(self):
        for number, stock, ours, facts in self.cases():
            for who in (FIRST, OTHERS):
                with self.subTest(condition=number, who=who, **facts):
                    self.assertEqual(is_true(ours, who, **facts), is_true(stock, who, **facts))

    def test_x4s_own_lines_give_the_company_up(self):
        """The fault: each of the five conditions told player 1 from a player's own company."""
        unlike = {number for number, stock, _, facts in self.cases()
                  if is_true(stock, COMPANY, **facts) != is_true(stock, FIRST, **facts)}
        self.assertEqual(unlike, {0, 1, 2, 3, 4})

    def test_no_other_line_of_the_queue_asks_for_the_player_faction(self):
        """A new version of X4 with one more such line shows here."""
        queue, = nodes_at(ET.parse(STOCK[YARD]).getroot(), QUEUE + '@value')
        asks = [e.get('value') for e in queue.iter() if 'faction.player' in e.get('value', '')]
        self.assertEqual(asks[:4], conditions(YARD, False))
        # behind them stand the settlement (test_native_gate_player_refit_settle) and a word to an open page to look again
        self.assertEqual(asks[4:], ['$build.faction == faction.player and not this.isplayerowned', '$build.faction == faction.player'])
        page, = [e for e in queue.iter('do_if') if e.get('value') == asks[5] and any(c.tag == 'raise_lua_event' for c in e)]
        self.assertEqual([c.tag for c in page], ['raise_lua_event'])


if __name__ == '__main__':
    unittest.main()
