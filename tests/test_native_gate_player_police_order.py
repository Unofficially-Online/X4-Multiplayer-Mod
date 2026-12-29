"""X4's order Police treats every player's own ship as it treats player 1's (27 Dec 2026): the halt, the scan of 10 s, the
search of their own pockets, the chance to drop contraband, and the words on that player's own screen.

Static checks of tools/dev/native_gate_player_police_order.xml, native_gate_player_interaction.xml and native_gate_talk.xml:
every clause is false without the gate's table, no blocking action is added (X4 finds its place in a running script by
counting them), every word of the order names its player, and md.X4LAN_Talk answers the speaker in every way it can end.
With lxml and the read-only stock scripts every selector hits one node. What the police do is measured live (docs/PLAYTEST.md).
"""
import copy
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
STOCK_DIRS = ([Path(GAMEDATA) / 'base'] if GAMEDATA else []) + [RE / 'gamescripts/resolved/base']
ORDER, TALK = 'aiscripts/order.move.recon.xml', 'aiscripts/player.interaction.xml'
PLUNDER, WATCH = 'aiscripts/order.plunder.xml', 'aiscripts/masstraffic.watchdog.xml'
PATCHES = {ORDER: 'native_gate_player_police_order.xml', TALK: 'native_gate_player_interaction.xml', PLUNDER: 'native_gate_player_plunder.xml',
           WATCH: 'native_gate_player_watchdog.xml'}
WHO = '@player.entity.$X4LAN_Pilots.{$localtarget}'
OTHER = '@player.entity.$X4LAN_Pilots.{$target}'
BLOCKING = ('run_script', 'wait', 'move_to', 'move_strafe', 'run_interrupt_script')


def stock_path(name):
    return next((d / name for d in STOCK_DIRS if (d / name).is_file()), None)


def patched(name):
    """The stock script with our diff applied as X4 applies it; every selector must name one node."""
    doc = etree.parse(str(stock_path(name)))
    for op in etree.parse(str(DEV / PATCHES[name])).getroot():
        if not isinstance(op.tag, str):
            continue
        nodes = doc.xpath(op.get('sel'))
        assert len(nodes) == 1, (op.get('sel'), len(nodes))
        node, kids = nodes[0], [copy.deepcopy(k) for k in op if isinstance(k.tag, str)]
        if op.tag == 'replace' and hasattr(node, 'attrname'):
            node.getparent().set(node.attrname, op.text)
        elif op.tag == 'replace':
            node.getparent().replace(node, kids[0])
        elif op.get('type', '').startswith('@'):
            assert op.get('type')[1:] not in node.attrib, op.get('sel')
            node.set(op.get('type')[1:], op.text)
        elif op.get('pos') in ('after', 'before'):
            for k in reversed(kids) if op.get('pos') == 'after' else kids:
                (node.addnext if op.get('pos') == 'after' else node.addprevious)(k)
        else:
            node.extend(kids)
    return doc


class PoliceOrderTests(unittest.TestCase):
    def setUp(self):
        self.order, self.talk = (ET.parse(DEV / PATCHES[n]).getroot() for n in (ORDER, TALK))
        self.md = ET.parse(DEV / 'native_gate_talk.xml').getroot()

    def cue(self, name):
        return self.md.find(f".//cue[@name='{name}']")

    def test_they_ship_with_the_session_defaults(self):
        for name, source in PATCHES.items():
            self.assertEqual(defaults.MD_PATCHES.get(name), source)
        self.assertIn('md/native_gate_talk.xml', defaults.MD_FILES)
        self.assertEqual(self.md.get('name'), 'X4LAN_Talk')

    def test_without_the_gate_every_clause_is_false(self):
        for op in self.order:
            text = (op.text or '') + ''.join(ET.tostring(k, encoding='unicode') for k in op)
            if '$X4LAN' not in text and "'x4lan_talk'" in text:   # X4's own end of the wait, and a word only md.X4LAN_Talk says
                self.assertIn('<event_conversation_finished actor="this" />', text)
                continue
            if '$X4LAN' not in text:   # the stock line kept as the else of ours
                self.assertIn('<do_else><set_value name="player.entity.$haltedby" exact="this.assignedcontrolled" /></do_else>', text)
                continue
            self.assertLess(text.index('@player.entity.$X4LAN_Pilots'), text.index('player.entity.$X4LAN_Pilots'), op.get('sel'))
        for op in self.talk:
            text = (op.text or '') + ''.join(ET.tostring(k, encoding='unicode') for k in op)
            self.assertTrue('@$X4LAN_For' in text or 'X4LAN_For" default="null"' in text or "'x4lan_talk'" in text or 'event_object_signalled' in text, op.get('sel'))

    def test_no_blocking_action_is_added(self):
        for root in (self.order, self.talk):
            self.assertEqual([e.tag for e in root.iter() if e.tag in BLOCKING], [])

    def test_the_talk_is_that_players_through_their_relay(self):
        use = self.cue('Hear').find(".//set_value[@name='$X4LAN_Use']")
        self.assertEqual(use.get('exact'), '[event.param2.$player, md.X4LAN_Talk.Talk, event.param2, $X4LAN_Relay]')
        self.assertEqual(self.cue('Hear').find('.//include_actions').get('ref'), 'md.Notifications.X4LAN_SlotRelay')
        self.assertIn(self.cue('Talk'), list(self.md.find('cues')))   # a root cue: its instance is the slot's, its waits too

    def test_the_speaker_hears_every_end(self):
        said = {n: [(s.get('object'), s.get('param2')) for s in self.cue(n).findall('actions//signal_objects')] for n in ('Hear', 'Talk', 'Started', 'Stopped', 'Old', 'Gone')}
        self.assertEqual(said, {'Hear': [('event.param2.$npc', "'stopped'")], 'Talk': [('$Npc', "'stopped'")],
                                'Started': [('$Npc', "'started'")], 'Stopped': [('$Npc', "'stopped'")],
                                'Old': [('$Npc', "'stopped'")], 'Gone': [('$Npc', "'stopped'")]})
        clicked = [a.tag for a in self.cue('Clicked').find('actions')]
        self.assertEqual(clicked[:3], ['cancel_cue', 'stop_cutscene', 'start_conversation'])   # not 'stopped' by our own stop
        for name in ('Stopped', 'Ended', 'Old', 'Gone'):
            self.assertIn('Talk', [c.get('cue') for c in self.cue(name).findall('actions/cancel_cue')])   # no instance is left behind

    def test_only_the_players_own_talk_takes_a_call_from_them(self):
        """X4 has one conversation for the world: a call that comes while another player talks is shown all the same (md-0296m9-police-answer:
        player 1 left the map of their talk open, the police shot player 2 without a word)."""
        busy = self.cue('Talk').find('actions/do_if').get('value')
        self.assertEqual(busy, 'player.isinconversation and @global.$X4LAN_TalkOf == player.entity')
        stock = [op.text for op in self.talk if "'player.isinconversation'" in op.get('sel')]
        self.assertEqual(stock, ['player.isinconversation and not @$X4LAN_For and not @global.$X4LAN_TalkOf'] * 2)   # player 1's: X4's own two questions
        of = self.cue('Of')
        self.assertIn(of, list(self.md.find('cues')))
        self.assertEqual(of.find('conditions/event_object_signalled').get('param'), "'x4lan_talk_of'")
        self.assertEqual([(e.tag, e.get('value'), e.find('set_value').get('exact')) for e in of.find('actions')],
                         [('do_if', 'event.param2 gt 1', 'player.entity'), ('do_else', None, 'null')])
        self.assertEqual({e.get('name') for e in of.iter('set_value')}, {'global.$X4LAN_TalkOf'})

    def test_no_wait_of_the_speaker_outlives_the_player(self):
        gone = self.cue('Gone').find('conditions/check_value').get('value')
        for part in ('not @$T.$player.exists', 'not @global.$X4LAN_Players.indexof.{$T.$player}', 'not @$Ship.isoperational'):
            self.assertIn(part, gone)
        hears = lambda root: sum(e.get('object') == 'this' and e.get('param') == "'x4lan_talk'" for e in root.iter('event_object_signalled'))
        self.assertEqual((hears(self.talk), hears(self.order)), (3, 1))   # the picture, the click, the talk; the police's wait behind "comply"

    @unittest.skipUnless(etree is not None and all(stock_path(n) for n in PATCHES), 'needs lxml and the stock aiscripts read only')
    def test_every_line_the_order_speaks_to_the_player_names_them(self):
        doc = patched(ORDER)
        lines = doc.xpath("//run_script[@name=\"'player.interaction'\"]")
        told = [r for r in lines if r.xpath("param[@name='X4LAN_For'][@value=$v]", v=WHO)]
        self.assertEqual((len(lines), len(told)), (7, 6))   # the seventh asks the owner of a police ship of the player's own
        left = [e.get('value') for e in doc.xpath("//*[contains(@value,'$localtarget == player.occupiedship')]") if WHO not in e.get('value')]
        self.assertEqual(left, ['$localtarget == player.occupiedship and $attacker != player.occupiedship',
                                '$localtarget == player.occupiedship and @player.entity.$haltedby == this.assignedcontrolled'])   # ours beside each
        both = doc.xpath("//do_if[do_if/set_value[contains(@name,'$X4LAN_Pilots')]]")[0]
        self.assertEqual([c.tag for c in both if isinstance(c.tag, str)][:2], ['do_if', 'do_else'])

    @unittest.skipUnless(etree is not None and all(stock_path(n) for n in PATCHES), 'needs lxml and the stock aiscripts read only')
    def test_the_stock_talk_says_nothing_for_another_player(self):
        doc = patched(TALK)
        shown = doc.xpath('//speak | //start_conversation | //stop_cutscene | //play_cutscene')
        self.assertEqual(len(shown), 5)
        for e in shown:
            quiet = e.get('chance') == 'if @$X4LAN_For then 0 else 100' or any('not @$X4LAN_For' in (p.get('value') or '') for p in e.iterancestors())
            self.assertTrue(quiet, etree.tostring(e)[:120])
        self.assertEqual(doc.xpath("count(//wait)"), etree.parse(str(stock_path(TALK))).xpath('count(//wait)'))

    def test_pirates_and_station_drones_give_every_line_its_player(self):
        for name, lines in ((PLUNDER, 4), (WATCH, 10)):
            ops = list(ET.parse(DEV / PATCHES[name]).getroot())
            told = [op for op in ops for e in op.iter('param') if (e.get('name'), e.get('value')) == ('X4LAN_For', OTHER)]
            self.assertEqual(len(told), lines, name)
            self.assertEqual([e.tag for op in ops for e in op.iter() if e.tag in BLOCKING], [], name)
            first = [i for i, op in enumerate(ops) if op.tag == 'replace' and 'player.occupiedship' in op.text and '$X4LAN_Pilots' in op.text and '/run_script' not in op.get('sel')]
            self.assertLess(max(i for i, op in enumerate(ops) if op in told), max(first), name)   # the lines first: their places are named by X4's own words
        ends = [op for op in ET.parse(DEV / PATCHES[PLUNDER]).getroot() if op.get('sel').endswith('//event_conversation_finished')]
        self.assertEqual([(e.get('param'), e.get('param2')) for e in ends[0].iter('event_object_signalled')], [("'x4lan_talk'", "'stopped'")])

    @unittest.skipUnless(etree is not None and all(stock_path(n) for n in PATCHES), 'needs lxml and the stock aiscripts read only')
    def test_no_line_to_the_player_is_left_to_player_one_alone(self):
        for name in (PLUNDER, WATCH):
            doc = patched(name)
            for one in doc.xpath('//run_script[@name="\'player.interaction\'"]'):
                self.assertEqual(one.xpath("string(param[@name='X4LAN_For']/@value)"), OTHER, name)
                asked = [str(v) for p in one.iterancestors('do_if') for v in (p.get('value'), p.get('exact')) if v and 'player.occupiedship' in v]
                self.assertTrue(asked and all('$X4LAN_Pilots' in v for v in asked), (name, asked))


if __name__ == '__main__':
    unittest.main()
