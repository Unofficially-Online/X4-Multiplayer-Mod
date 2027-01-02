"""The NPC pilot of a ship waits for every player who just got up from its seat, as X4 has it for player 1
(tools/dev/native_gate_player_waiting.xml, native_gate_player_pilots.xml, md/setup.xml's part in
native_gate_player_groups.xml; p82-land-foot, 25 Dec: the pilot took off with player 2 aboard), and a docked ship
waits for every player on foot in the station or on board (native_gate_player_undockwait.xml).

Static checks: the form of the patches, one list for all of them, and nothing written to a global value by the ship's
script; with lxml and the read-only stock scripts (X4LAN_GAMEDATA) each selector hits its one node, in front of X4's own
question, and the two orders made are X4's own with the same parameters. Nothing here runs X4: the live proof is a player
2 who lands a ship whose pilot has an order, gets up, and finds it docked a minute later (rows PILOT_WAITS and
PILOT_WAITS_DOCKED)."""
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

try:
    from lxml import etree
except ImportError:
    etree = None
GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
WAITING = DEV / 'native_gate_player_waiting.xml'
PILOTS = DEV / 'native_gate_player_pilots.xml'
UNDOCK = DEV / 'native_gate_player_undockwait.xml'
GROUPS = DEV / 'native_gate_player_groups.xml'
ASKWAY = DEV / 'native_gate_player_askway.xml'
PROCEED = "['playerownedship_proceed']"
LISTS = {'global.$X4LAN_LastShips', 'global.$X4LAN_LeftTimes', 'global.$X4LAN_TaxiWaits', 'global.$X4LAN_ShipsWaits',
         'global.$X4LAN_Taxis', 'global.$X4LAN_Owners'}
BLOCKING = ('wait', 'run_script', 'move_undocking')


def tree(path):
    return ET.parse(path).getroot()


def orders(root):
    return [(o.get('id'), o.get('object'), o.get('immediate'), {p.get('name'): p.get('value') for p in o.findall('param')})
            for o in root.iter('create_order')]


class FormTests(unittest.TestCase):
    def test_each_ships_once_for_its_stock_script(self):
        self.assertEqual(defaults.MD_PATCHES['aiscripts/orders.base.xml'], WAITING.name)
        self.assertEqual(defaults.MD_PATCHES['md/npc_state_machines.xml'], PILOTS.name)
        self.assertEqual(defaults.MD_PATCHES['aiscripts/move.undock.xml'], UNDOCK.name)

    def test_the_ships_script_reads_the_lists_and_writes_none(self):
        """The order library runs for every ship: with sector sharing on one PC alone. What it wrote to a global value
        would be that PC's own."""
        read = set()
        for patch in (WAITING, UNDOCK):
            for e in tree(patch).iter():
                if e.tag in ('set_value', 'remove_value', 'create_order', 'append_to_list'):
                    self.assertFalse((e.get('name') or '').startswith(('global.', 'md.')), ET.tostring(e))
                self.assertNotIn(e.tag, BLOCKING, 'a save made in the middle of a take-off counts these')
            read |= set(re.findall(r'global\.\$X4LAN_\w+', patch.read_text(encoding='utf-8')))
        self.assertEqual(read, LISTS | {'global.$X4LAN_Companies', 'global.$X4LAN_Players', 'global.$X4LAN_PlayerSlots',
                                       'global.$X4LAN_WaitsStay'})   # the session's word, the same on every PC (X4LAN_PlayerGroupsWaitsEnd)
        body = tree(WAITING)
        self.assertEqual({o[0] for o in orders(body)}, {"'DockAndWait'", "'WaitForSignal'"})
        for order in orders(body):
            self.assertEqual(order[1:3], ('$object', 'true'))
            self.assertEqual(order[3]['releasesignal'], PROCEED)

    def test_a_pilot_waits_once_for_each_time_its_player_gets_up(self):
        """The time the seat was left stands for a minute: an order that ends in it must not bring the next wait (d0146e).
        Behind each of the two orders the pilot notes which getting up that was, and the question leaves that one out."""
        body = tree(WAITING)
        note = ('this.$x4lan_waited', 'global.$X4LAN_LeftTimes.{$x4lan_left}')
        for parent in body.iter():
            steps = list(parent)
            for order, then in zip(steps, steps[1:] + [None]):
                if order.tag == 'create_order':
                    self.assertIsNotNone(then, 'nothing behind the order')
                    self.assertEqual((then.tag, then.get('name'), then.get('exact')), ('set_value', *note))
        self.assertEqual(sum(e.get('name') == note[0] for e in body.iter('set_value')), len(orders(body)))
        minute, = [e for e in body.iter('do_if') if '1min' in (e.get('value') or '')]
        first, waited = minute
        # only a getting up later than the one it waited for, and of two players' the latest: the note is one time
        self.assertEqual((first.tag, first.get('value')),
                         ('do_if', 'not this.$x4lan_waited? or this.$x4lan_waited lt global.$X4LAN_LeftTimes.{$x4lan_i}'))
        latest, = first
        self.assertEqual(latest.get('value'), 'not $x4lan_left or global.$X4LAN_LeftTimes.{$x4lan_left} lt global.$X4LAN_LeftTimes.{$x4lan_i}')
        self.assertEqual([(e.tag, e.get('name')) for e in latest], [('set_value', '$x4lan_left')])
        self.assertEqual((waited.tag, [e.tag for e in waited]), ('do_elseif', ['debug_text']))

    def test_the_lists_are_kept_in_every_players_name_but_player_ones(self):
        cues = {e.get('name'): e for e in tree(GROUPS)[0]}
        made = {e.get('name') for e in cues['X4LAN_PlayerLists'].iter('set_value')}
        self.assertEqual(made, LISTS)
        self.assertIn('PILOT_WAITS_READY', cues['X4LAN_PlayerLists'].find('actions/do_if/debug_text').get('text'))
        # the settings: never X4's word for them, which reads a player 2..N's own object, where nobody writes
        self.assertEqual([v for e in tree(GROUPS).iter() for v in e.attrib.values() if 'player.shouldplayer' in v], [])
        named = cues['X4LAN_PlayerGroupsPlayers']
        self.assertEqual({e.get('name') for e in named.iter('set_value') if 'Waits.{$K}' in e.get('name')},
                         {'global.$X4LAN_TaxiWaits.{$K}', 'global.$X4LAN_ShipsWaits.{$K}'})
        self.assertIn('global.$X4LAN_WaitsNew', [e.get('name') for e in named.iter('remove_value')])
        for name, event in (('X4LAN_SeatLeft', 'event_player_stopped_control'), ('X4LAN_SeatTaken', 'event_player_started_control')):
            cue = cues[name]
            self.assertEqual((cue.get('instantiate'), cue.get('namespace')), ('true', 'this'))
            self.assertEqual([e.tag for e in cue.find('conditions')], [event])
            first, *row, then = cue.find('actions')
            self.assertEqual((first.tag, first.get('ref')), ('include_actions', 'X4LAN_PlayerSlot'))
            self.assertTrue(then.get('value').startswith('$X4LAN_K gt 1'))
            self.assertEqual([e.get('value').split(' and ')[0] for e in row], ['$X4LAN_K'] * (name == 'X4LAN_SeatTaken'))
        taken = cues['X4LAN_SeatTaken']
        self.assertEqual([e.get('param') for e in taken.iter('signal_objects')], ["'npc__return_to_post'", "'playerownedship_proceed'"])
        self.assertEqual([e.get('order') for e in taken.iter('cancel_order')], ['$Order', 'event.param.order'])
        for e in cues['X4LAN_SeatLeft'].iter('set_value'):
            if e.get('name').startswith('global.'):
                self.assertTrue(e.get('name').endswith('.{$X4LAN_K}'), e.attrib)

    def test_a_wait_ends_wherever_it_stands_and_no_order_a_player_gave(self):
        """From the end of the list, for an order that ends leaves it; only what has X4's release signal, and of those not the
        captain's take-off nor the wait beside a lockbox, which the player asked for."""
        cues = {e.get('name'): e for e in tree(GROUPS)[0]}
        every, = [e for e in cues['X4LAN_SeatTaken'].iter('do_all')]
        self.assertEqual((every.get('exact'), every.get('reverse')), ('$Orders', 'true'))
        signal, = every.findall('do_if')
        self.assertEqual(signal.get('value'), '@$Order.$releasesignal == ' + PROCEED)
        wait, = signal.findall('do_if')
        self.assertEqual(wait.get('value'), "$Order.id == 'DockAndWait' or ($Order.id == 'WaitForSignal' and not @$Order.$alignwithecliptic)")
        ends, = wait.findall('do_if')
        self.assertEqual((ends.get('value'), ends[0].get('order')), ('not @global.$X4LAN_WaitsStay', '$Order'))
        word = cues['X4LAN_PlayerGroupsWaitsEnd']
        self.assertEqual(word.find('conditions/event_ui_triggered').get('control'), "'WaitsEnd'")
        self.assertEqual(word.find('actions/set_value').get('exact'), "event.param3 == 'off'")
        self.assertIn("'WaitsEnd',g.waits_end and 'on' or 'off'", (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8'))
        # our own waits do not align, as X4's own for its player
        self.assertEqual({o[3].get('alignwithecliptic') for o in orders(tree(WAITING)) if o[0] == "'WaitForSignal'"}, {'false'})

    def test_a_lists_length_is_the_most_players_there_are(self):
        for e in tree(GROUPS)[0].iter('set_value'):
            if e.get('name') in LISTS and e.get('exact').startswith('['):
                self.assertEqual(e.get('exact').count(',') + 1, 8, e.attrib)

    def test_a_pilot_at_its_post_leaves_the_last_ships_alone(self):
        op = tree(PILOTS)[0]
        self.assertEqual(op.tag, 'replace')
        self.assertTrue(op.get('sel').endswith('/@value'))
        self.assertEqual(op.text.count('global.$X4LAN_LastShips.indexof.{$NPC.controlled}'), 2)


    def test_a_captain_keeps_out_of_the_chair_of_any_player_who_steers(self):
        """Row 524: X4's questions mean player 1. Each of the captain's counts the ships the players 2 to 8 steer now, read from
        the players themselves: a list written at a naming would keep him away when his player has got up."""
        steered = '[' + ', '.join(f'@global.$X4LAN_Players.{{{k}}}.controlled' for k in range(2, 9)) + '].indexof.{'
        ops = tree(PILOTS)[1:]
        cues = [re.search(r"cue\[@name='(\w+)'\]", op.get('sel'))[1] for op in ops]
        self.assertEqual(cues, ['ENTER_ai_pilot'] * 2 + ['ENTER_ai_pilot_move_to_post'] * 2 + ['ENTER_ai_pilot_move_to_post_finished'] * 3)
        for op in ops:
            asked = op.text if op.get('sel').split('/')[-1].startswith('@') else op.find('do_if').get('value')
            self.assertEqual(asked.count(steered), 1, op.get('sel'))
            self.assertNotIn('X4LAN_Pilots', asked)
        assigned, = [e.text for e in tree(ASKWAY) if (e.get('sel') or '').endswith('/set_entity_traits/@busy')]
        self.assertIn('$selectedobject.pilot == player.entity or ' + steered + '$selectedobject}', assigned)


@unittest.skipUnless(etree is not None and GAMEDATA, 'needs lxml and X4LAN_GAMEDATA: the unpacked game data')
class StockTests(unittest.TestCase):
    def hits(self, stock, patch):
        doc = etree.parse(str(Path(GAMEDATA) / 'base' / stock))
        ops = [e for e in etree.parse(str(patch)).getroot() if isinstance(e.tag, str)]
        found = [doc.xpath(op.get('sel')) for op in ops]
        for op, nodes in zip(ops, found):
            self.assertEqual(len(nodes), 1, op.get('sel'))
        return doc, ops, [nodes[0] for nodes in found]

    def test_every_selector_hits_one_node(self):
        for stock, patch in (('aiscripts/orders.base.xml', WAITING), ('md/npc_state_machines.xml', PILOTS),
                             ('aiscripts/move.undock.xml', UNDOCK), ('md/setup.xml', GROUPS), ('md/conversations.xml', ASKWAY)):
            with self.subTest(stock=stock):
                self.hits(stock, patch)

    def test_the_word_to_go_on_is_offered_for_a_companys_ship(self):
        doc, ops, nodes = self.hits('md/conversations.xml', ASKWAY)
        value, = [(op.text, node) for op, node in zip(ops, nodes) if 'playerownedship_proceed' in (op.text or '')]
        self.assertEqual(value[1], "$locobject.isplayerowned and @$locobject.order.$releasesignal.{1} == 'playerownedship_proceed'")
        self.assertTrue(value[0].endswith(value[1].partition(' and ')[2]))

    def test_the_undock_script_keeps_its_own_waits(self):
        """Applied in X4's order (one operation behind the other): X4's own conditions stand in ours word for word, and the
        actions that take time are X4's, in X4's order: a save made in the middle of a take-off goes on at its place."""
        stock = ET.parse(Path(GAMEDATA) / 'base/aiscripts/move.undock.xml').getroot()
        root = ET.parse(Path(GAMEDATA) / 'base/aiscripts/move.undock.xml').getroot()
        gamestarts.apply_diff(root, tree(UNDOCK), UNDOCK.name)
        blocking = [[(e.tag, e.get('name'), e.get('exact')) for e in r.iter() if e.tag.startswith('move_') or e.tag in BLOCKING]
                    for r in (stock, root)]
        self.assertGreater(len(blocking[0]), 4)
        self.assertEqual(*blocking)
        # broken off in a dock with its player in it X4's script lets the ship go; not while it only stood waiting
        goes = [r.find("on_abort/do_if[@value='$thisship.dock']/do_if") for r in (stock, root)]
        self.assertEqual([[e.tag for e in g] for g in goes], [['undock']] * 2)
        self.assertEqual(goes[1].get('value'), goes[0].get('value') + ' and (not $x4lan_stands? or @global.$X4LAN_WaitsStay)')
        actions = [r.find('attention/actions') for r in (stock, root)]
        tops = [a.findall('do_if') for a in actions]
        self.assertEqual(len(tops[1]), len(tops[0]) + 2)
        ours, block, holds, was = *tops[1][2:5], tops[0][2]
        self.assertTrue(ours.get('value').startswith('global.$X4LAN_Taxis? and '))
        self.assertIn(was.get('value'), block.get('value'))
        # behind both waits: while any player steers the ship its own captain asks once more, and the next look must wait again:
        # who steers counts as one on board, and nothing that says 'do not wait' is left
        self.assertEqual(re.findall(r'X4LAN_Players\.\{(\d)\}\.controlled', holds.get('value')), list('12345678'))
        for own in (holds.get('value'), ours.find('do_all/do_if').get('value')):
            self.assertIn('this.assignedcontrolled == $thisship', own)
            self.assertIn('not @global.$X4LAN_WaitsStay', own)
        self.assertTrue(holds.get('value').startswith('($x4lan_aboard.count or $skipwait) and '))
        self.assertEqual([(e.tag, e.get('name'), e.get('exact'), e.get('label')) for e in holds][1:],
                         [('set_value', '$skipwait', 'false', None), ('resume', None, None, 'start')])
        for new, old in ((block.find('do_if'), was.find('do_if')), (block.find('do_if/do_if'), was.find('do_if/do_if'))):
            self.assertIn(old.get('value'), new.get('value'))
            self.assertTrue(new.get('value').startswith('$x4lan_who or (not '))

    def test_the_two_orders_are_the_stock_ones(self):
        doc, ops, (stock, signal) = self.hits('aiscripts/orders.base.xml', WAITING)
        self.assertEqual(ops[0].get('pos'), 'before')
        self.assertEqual(stock.getnext().get('value'), '$undock?')      # what takes the ship off, behind both questions
        own = {o[0]: o[3] for o in orders(ops[0])}
        theirs = {o[0]: o[3] for o in orders(stock)}
        self.assertEqual(own, theirs)
        # the take-off's release signal: X4's condition, and a listed company's ship beside the player's
        self.assertEqual(ops[1].text.replace("($object.isplayerowned or (@global.$X4LAN_Companies.{'$' + $object.owner.id} == true))",
                                             '$object.isplayerowned'), str(signal))


if __name__ == '__main__':
    unittest.main()
