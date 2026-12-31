"""A new ship of a player's own company gets its pilot as player 1's does (tools/dev/native_gate_player_refit.xml's add;
bug-shipyard-4, 19 Dec: the owner, as the joiner in own companies: a ship bought at a wharf "didn't get a pilot").

X4 hires a new ship's pilot when its build finishes (aiscripts/build.shiptrader.xml, event_build_finished): for a ship
of its player faction from the yard owner's people with the rookie tag, for any other from the ship owner's own people.
In own companies a player 2..N's ship belongs to x4lan_player<k>, a faction without people of its own: no pilot. The
same holds for a yard such a company owns (row 332): it takes the player faction's people, as player 1's own yard does.

The yard's script runs in its owner's scope, and there `isplayerowned` and `faction.player` mean that owner. The first
cure of row 332 used both and did nothing in the game. So these tests PLAY the few lines, X4's own (read only,
X4LAN_GAMEDATA's or the x4-re copy) and then ours, with Python's own XML reader, for every owner of ship and yard, in no
scope and in the yard owner's: whose people, which races, which tags reach X4's create_control_entity. An expression the
small player does not know fails the test. Nothing here runs X4: the live proof is a ship from the own yard with a pilot.
"""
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
SCRIPT = 'aiscripts/build.shiptrader.xml'
STOCK = next((folder / SCRIPT for folder in ([Path(GAMEDATA) / 'base'] if GAMEDATA else []) + [RE / 'gamescripts/resolved/base']
              if (folder / SCRIPT).is_file()), None)
POOL = '[' + ', '.join("'x4lan_player%d'" % i for i in range(1, 17)) + ']'
FACTIONS = ('argon', 'player', 'x4lan_player2', 'x4lan_player3')
WITH_PEOPLE = ('argon', 'player')
RACES = ['paranid']


def only(items):
    item, = items
    return item


class Play:
    """X4's lines for one new ship, as far as the choice of its pilot goes. `scope` is the company in whose name the
    yard's script runs (None: nobody's), which is what `isplayerowned` and the literal `faction.player` answer by."""

    def __init__(self, ship, yard, scope):
        me = scope or 'player'
        self.v = {'$object': ship, 'this': yard, 'scope': me, '$playerownedobject': ship == me, '$playerownedbuilder': yard == me}

    def value(self, text):
        v = self.v
        said = text.replace(POOL, 'POOL')
        known = {
            '$playerownedobject': lambda: v['$playerownedobject'],
            '$playerownedobject or $playerownedbuilder': lambda: v['$playerownedobject'] or v['$playerownedbuilder'],
            '$playerownedbuilder and this.assignedcontrolled.isclass.station': lambda: v['$playerownedbuilder'],
            '$object.primarypurpose == purpose.fight': lambda: False,
            'this.assignedcontrolled.workforce.races': lambda: RACES,
            'this.owner': lambda: v['this'],
            '$object.owner': lambda: v['$object'],
            'faction.player': lambda: v['scope'],
            '[]': lambda: [],
            '[controlpost.aipilot.tag]': lambda: ['pilot'],
            '[controlpost.aipilot.tag, tag.rookie]': lambda: ['pilot', 'rookie'],
            'tag.rookie': lambda: 'rookie',
            'tag.regular': lambda: 'regular',
            "@POOL.indexof.{@$object.owner.id} or (@$object.owner.id == 'player' and @POOL.indexof.{@this.owner.id})": lambda: (
                v['$object'].startswith('x4lan_player') or v['$object'] == 'player' and v['this'].startswith('x4lan_player')),
            '@POOL.indexof.{@this.owner.id}': lambda: v['this'].startswith('x4lan_player'),
            'not $select_races.count and ($playerownedbuilder or @POOL.indexof.{@this.owner.id}) and '
            'this.assignedcontrolled.isclass.station': lambda: not v['$select_races'] and (
                v['$playerownedbuilder'] or v['this'].startswith('x4lan_player')),
            'lookup.faction.count': lambda: len(FACTIONS),
            "lookup.faction.{$X4LAN_I}.id == 'player'": lambda: FACTIONS[v['$X4LAN_I'] - 1] == 'player',
            'lookup.faction.{$X4LAN_I}': lambda: FACTIONS[v['$X4LAN_I'] - 1],
        }
        return known[said]()

    def lines(self, elements):
        taken = False
        for e in elements:
            if e.tag in ('do_if', 'do_elseif', 'do_else'):
                taken = False if e.tag == 'do_if' else taken
                if not taken and (e.tag == 'do_else' or self.value(e.get('value'))):
                    taken = True
                    self.lines(e)
            elif e.tag == 'set_value':
                self.v[e.get('name')] = self.value(e.get('exact'))
            elif e.tag == 'append_to_list':
                self.v[e.get('name')] = self.v[e.get('name')] + [self.value(e.get('exact'))]
            elif e.tag == 'append_list_elements':
                self.v[e.get('name')] = self.v[e.get('name')] + self.value(e.get('other'))
            elif e.tag == 'do_all':
                for i in range(1, self.value(e.get('exact')) + 1):
                    self.v[e.get('counter')] = i
                    self.lines(e)
            else:
                raise AssertionError(e.tag)
        return self

    def pilot(self):
        """Whose people, which races, which tags; X4 finds nobody among a company's own people."""
        return self.v['$select_owner'], self.v['$select_races'], self.v['$pilottags']


class Ours(unittest.TestCase):
    def setUp(self):
        self.add = only(op for op in ET.parse(DEV / 'native_gate_player_refit.xml').getroot() if op.tag == 'add')


class NewShipPilotTests(Ours):
    def test_the_add_is_for_a_companys_ship_or_yard_and_comes_before_the_pilot(self):
        self.assertEqual((self.add.get('sel'), self.add.get('pos')), ("//create_control_entity[@name='$newpilot']", 'before'))
        ours = only(self.add)
        self.assertEqual((ours.tag, ours.get('value')), ('do_if', (
            "@POOL.indexof.{@$object.owner.id} or (@$object.owner.id == 'player' and @POOL.indexof.{@this.owner.id})"
        ).replace('POOL', POOL)))

    def test_nothing_in_it_asks_for_the_player_faction_by_a_word_that_changes_with_the_scope(self):
        for e in only(self.add).iter():
            for text in e.attrib.values():
                self.assertNotIn('faction.player', text)
                self.assertNotIn('$playerownedobject', text)

    def test_the_patch_ships_for_the_ship_trader(self):
        self.assertEqual(defaults.MD_PATCHES[SCRIPT], 'native_gate_player_refit.xml')


@unittest.skipIf(STOCK is None, 'needs the stock aiscripts/build.shiptrader.xml (read only)')
class PlayedTests(Ours):
    def setUp(self):
        super().setUp()
        root = ET.parse(STOCK).getroot()
        made = only(e for e in root.iter('create_control_entity') if e.get('name') == '$newpilot')
        block = only(e for e in root.iter() if made in list(e))
        self.stock = list(block)[:list(block).index(made)]
        self.assertEqual(made.find('select').attrib, {'faction': '$select_owner', 'race': '$select_races', 'tags': '$pilottags'})
        self.assertEqual(made.find('owner').get('exact'), '$object.owner')

    def asked(self, ship, yard, scope=None, cured=True):
        play = Play(ship, yard, scope).lines(self.stock)
        return (play.lines(self.add) if cured else play).pilot()

    def test_a_ship_from_the_companys_own_yard_has_player_ones_pilot_in_its_scope_and_out_of_it(self):
        player1 = self.asked('player', 'player', cured=False)
        self.assertEqual(player1, ('player', RACES, ['pilot', 'rookie']))
        for scope in (None, 'x4lan_player2'):
            self.assertEqual(self.asked('x4lan_player2', 'x4lan_player2', scope), player1)
            self.assertNotIn(self.asked('x4lan_player2', 'x4lan_player2', scope, cured=False)[0], WITH_PEOPLE)

    @staticmethod
    def scopes(yard):
        """Nobody's, and the yard owner's where that owner is a player's company."""
        return (None, yard) if yard.startswith('x4lan_player') else (None,)

    def test_every_buyer_at_every_yard_is_given_people_who_exist(self):
        """Buyer by yard: the own one, player 1's, another company's, an NPC's. A players' yard gives player 1's people of
        its own workforce's races, whoever of the players buys; an NPC's yard gives its owner's people; both beginners."""
        for ship in ('player', 'x4lan_player2', 'x4lan_player3'):
            for yard in FACTIONS:
                for scope in self.scopes(yard):
                    with self.subTest(ship=ship, yard=yard, scope=scope):
                        self.assertEqual(self.asked(ship, yard, scope),
                                         ('argon', [], ['pilot', 'rookie']) if yard == 'argon' else ('player', RACES, ['pilot', 'rookie']))

    def test_what_x4s_own_lines_give_player_1_at_another_companys_yard(self):
        """Why that buyer needs the cure: a pilot of any race in the yard's scope, nobody at all outside it."""
        self.assertEqual(self.asked('player', 'x4lan_player2', 'x4lan_player2', cured=False)[:2], ('player', []))
        self.assertNotIn(self.asked('player', 'x4lan_player2', None, cured=False)[0], WITH_PEOPLE)

    def test_every_other_ship_reads_x4s_own_lines(self):
        """An NPC's ship from any yard, and player 1's from its own or an NPC's."""
        for ship, yards in (('argon', FACTIONS), ('player', ('player', 'argon'))):
            for yard in yards:
                for scope in self.scopes(yard):
                    self.assertEqual(self.asked(ship, yard, scope), self.asked(ship, yard, scope, cured=False))


if __name__ == '__main__':
    unittest.main()
