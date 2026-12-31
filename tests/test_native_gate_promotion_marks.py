"""A promotion for each company (30 Dec 2026): tools/dev/native_gate_quiet_playerreputation.xml (md/playerreputation.xml) with the talks'
half in native_gate_company_representative.xml and native_gate_company_diplomacy.xml. Read only: the diffs' form, and with
X4LAN_GAMEDATA (the unpacked game data of X4 9.00) their application to the stock scripts. Not evidence of a promotion given
(a game is)."""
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

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
PATCHES = {stock: defaults.MD_PATCHES[stock] for stock in ('md/playerreputation.xml', 'md/npc_factionrepresentative.xml', 'md/diplomacy.xml')}
STOCK = "$PromotionActive"
KEPT = "(if $X4LAN_Mark? then $X4LAN_Mark else '$PromotionActive')"


def diff(stock):
    return ET.parse(DEV / PATCHES[stock]).getroot()


def ours(name):
    found, = [e for op in diff('md/playerreputation.xml') for e in op if e.get('name') == name]
    return found


class FormTests(unittest.TestCase):
    def test_player_1s_and_a_shared_companys_mark_is_x4s(self):
        """A save goes on without us with player 1's promotion, and one company has one promotion whoever talks."""
        sets = [(e.get('name'), e.get('exact')) for e in ours('X4LAN_Mark').iter('set_value')]
        self.assertEqual(sets[:2], [('$X4LAN_Mark', "'$PromotionActive'"), ('$X4LAN_Company', 'null')])
        listed = [e for e in ours('X4LAN_Mark').iter('do_if') if e.get('value') == "@global.$X4LAN_Companies.{'$' + $X4LAN_Id} == true"]
        self.assertEqual([(e.get('name'), e.get('exact')) for e in listed[0]], [('$X4LAN_Mark', "'$PromotionActive_' + $X4LAN_Id")])

    def test_the_look_names_the_same_marks(self):
        exact, = [e.get('exact') for e in ours('X4LAN_Missed').iter('set_value') if e.get('name') == '$Mark']
        self.assertEqual(exact, "if $K == 1 then '$PromotionActive' else '$PromotionActive_' + $Id")

    def test_the_look_asks_once_in_ten_minutes_and_leaves_a_starts_own(self):
        look = ours('X4LAN_Missed')
        self.assertEqual((look.get('checkinterval'), look.get('instantiate'), look.get('namespace')), ('60s', 'true', 'this'))
        self.assertIn('not @md.$X4LAN_QuietRelations', look.find('conditions/check_value').get('value'))
        ask, = [e for e in look.iter('do_elseif') if 'player.age gt' in e.get('value')]
        self.assertIn('$Known and not @md.$FactionData.{$With}.{$Mark} and ', ask.get('value'))
        self.assertIn('ge 0s', ask.get('value'))
        self.assertEqual(ask[0].attrib, {'name': 'md.$X4LAN_Missed.{$Pair}', 'exact': 'player.age'})
        fresh, = [e for e in look.iter('do_elseif') if e.get('value') == '$Fresh and not @md.$FactionData.{$With}.{$Mark}']
        self.assertEqual([e.attrib for e in fresh], [{'name': 'md.$X4LAN_Missed.{$Pair}', 'exact': '-1s'}])

    def test_nothing_is_not_a_standing_of_zero(self):
        """X4 takes 0.0 for null (shown in a game, 30 Dec): the first rank is asked from 0.0, so "no rank is open" is a number below it."""
        look = ours('X4LAN_Missed')
        self.assertEqual([e.get('exact') for e in look.iter('set_value') if e.get('name') == '$From'], ['-1.0f', '0.0f', '0.05f'])
        self.assertEqual([e.get('value') for e in look.iter() if (e.get('value') or '').startswith('$From')], ['$From ge 0.0f', '$From lt 0.0f'])

    def test_a_player_is_asked_for_in_the_body_of_a_minute_ago(self):
        """After a load players 2 to 8 have new bodies, and a promotion the save brings along has not moved to its mark yet."""
        rows = [(e.get('name'), e.get('exact')) for e in ours('X4LAN_Missed').iter('set_value') if e.get('name') in ('$Known', 'md.$X4LAN_Missed.{$Seat}')]
        self.assertEqual(rows, [('$Known', '@md.$X4LAN_Missed.{$Seat} == global.$X4LAN_Players.{$K}'), ('md.$X4LAN_Missed.{$Seat}', 'global.$X4LAN_Players.{$K}')])
        moved = ours('X4LAN_OwnMark')
        self.assertEqual((moved.get('checkinterval'), moved.get('onfail')), ('1s', None))
        self.assertEqual(moved.find('conditions/check_value').get('value'), '$X4LAN_Mark? or @global.$X4LAN_Players.indexof.{player.entity}')

    def test_a_known_companys_ranks_come_by_ceremony_at_a_load_too(self):
        """X4 gives player 1 no rank at a load. The look names the companies it has seen; the load's step (native_gate_player_identity.xml)
        gives the two ranks to the others only, and every other free licence to all as before."""
        known, = [e for e in ours('X4LAN_Missed').iter('set_value') if '$known_' in e.get('name')]
        self.assertEqual((known.get('name'), known.get('exact')), ("md.$X4LAN_Missed.{'$known_' + $Id}", 'true'))
        steps = ET.parse(DEV / 'native_gate_player_identity.xml').getroot().iter('do_elseif')
        step, = [e for e in steps if e.get('value') == "$a.$step == 'faction'"]
        ranks, = [e.get('exact') for e in step.iter('set_value') if e.get('name') == '$ranks']
        self.assertEqual(ranks, "$changed gt 0 or @md.$X4LAN_Missed.{'$known_' + $f.id} != true")
        given, = [e.get('value') for e in step.iter('do_if') if e.find('add_licence') is not None]
        self.assertEqual(given, "not $f.haslicence.{$lic} and $f.canholdlicence.{$lic} and $lic.price == 0 and "
                                "($ranks or ($lic.type != 'ceremonyfriend' and $lic.type != 'ceremonyally'))")

    def test_players_2_to_8_are_asked_in_their_own_name(self):
        look = ours('X4LAN_Missed')
        first, = [e for e in look.iter('do_if') if e.find('signal_cue_instantly') is not None]
        self.assertEqual((first.get('value'), first[0].attrib), ('$K == 1', {'cue': 'Base', 'param': '[$With, $Now, $From]'}))
        relay, = [e for e in look.iter('set_value') if e.get('name') == '$X4LAN_Use']
        self.assertEqual(relay.get('exact'), '[global.$X4LAN_Players.{$K}, Base, [$With, $Now, $From], table[$done = false]]')
        self.assertEqual([e.get('ref') for e in look.iter('include_actions')], ['md.Notifications.X4LAN_SlotRelay'])


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.roots = {}
        for stock, patch in PATCHES.items():
            root = ET.parse(Path(GAMEDATA) / 'base' / stock).getroot()
            gamestarts.apply_diff(root, diff(stock), patch)
            cls.roots[stock] = root

    def named(self, stock, name):
        found, = [e for e in self.roots[stock].iter() if e.tag in ('cue', 'library') and e.get('name') == name]
        return found

    def test_x4s_one_mark_is_asked_nowhere_but_where_it_must(self):
        """Left: the steps for saves of older versions of X4 (its own patches, the representative's Patch_CheckMission), and our move."""
        for stock, root in self.roots.items():
            parent, places = {c: e for e in root.iter() for c in e}, set()
            for e in root.iter():
                if not re.search(r'\}\.\$PromotionActive\b', ' '.join(e.attrib.values())):
                    continue
                while e.tag not in ('cue', 'library', 'patch'):
                    e = parent[e]
                places.add(e.get('name') or e.tag)
            self.assertEqual(places, {'md/playerreputation.xml': {'patch', 'X4LAN_OwnMark'}, 'md/diplomacy.xml': set(),
                                      'md/npc_factionrepresentative.xml': {'Patch_CheckMission'}}[stock], stock)

    def test_the_mark_is_worked_out_before_it_is_asked(self):
        for name in ('Base', 'PromotionInstant', 'PromotionMission'):
            rows = [(e.tag, e.get('ref'), ' '.join(e.attrib.values())) for e in self.named('md/playerreputation.xml', name).find('actions').iter()]
            asked = [i for i, row in enumerate(rows) if '$FactionData.{$Faction}.{$X4LAN_Mark}' in row[2]]
            worked, = [i for i, row in enumerate(rows) if row[1] == 'X4LAN_Mark']
            self.assertEqual(len(asked), 1, name)
            self.assertLess(worked, asked[0], name)

    def test_a_waiting_promotion_reads_its_own_companys_number(self):
        heard = self.named('md/playerreputation.xml', 'ReputationChanged').find('actions')
        new, = [e.get('exact') for e in heard if e.get('name') == '$NewValue']
        self.assertEqual(new, 'if @$X4LAN_Company then $Faction.relationto.{$X4LAN_Company} else event.param2.{1}')
        rows = [e.get('value') for e in heard if e.tag in ('do_if', 'do_elseif')]
        self.assertEqual(rows.count('$RelationNew le $RelationOldParam'), 2)   # our row, X4's own end
        self.assertLess(rows.index('$RelationNew le $RelationOldParam'), [i for i, v in enumerate(rows) if 'X4LAN_Company' in v][0])

    def test_a_ceremony_reaches_its_own_promotion(self):
        called = self.named('md/playerreputation.xml', 'FactionRepresentativePromotionCallback').find('conditions')
        self.assertEqual(called[-1].get('value'), "(if @event.param.{4} then event.param.{4} else '$PromotionActive') == " + KEPT)
        for stock, who in (('md/npc_factionrepresentative.xml', '$FactionRepresentative'), ('md/diplomacy.xml', 'this.$DiplomatActor')):
            words = [re.match(r"\[(.*), '(\w+)', (.*), @?(.*)\]$", e.get('param')).groups() for e in self.roots[stock].iter('signal_cue_instantly')
                     if e.get('cue') == 'md.PlayerReputation.CeremonyEvent']
            mark = who + '.$X4LAN_CeremonyMark'
            self.assertEqual(words, [(who, 'ceremonystarted', 'null', mark), (who, 'ceremonyline', 'event.param2', mark), (who, 'ceremonycomplete', 'event.param2', mark)])


if __name__ == '__main__':
    unittest.main()
