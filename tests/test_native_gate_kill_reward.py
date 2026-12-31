"""A kill's reward and its notices for the player who earned it (3 Dec live report on 0.25.1: a player 2's kill of a criminal
ship made no sound or notice on player 2's client).

Static checks: each player's own relay script (tools/dev/native_gate_defaults.py slot_relay_md, shipped with the overlay's MD
patches, named slot k's by the probe before the first tick), the gate's capacity for the names, and the
md/notifications.xml patch (tools/dev/native_gate_quiet_notifications.xml). With lxml and the read-only stock
md/notifications.xml (X4LAN_GAMEDATA's or the x4-re copy): every selector of the diff hits one node, the reward booking
keeps its earner, the trigger hands the stock use case (the same table) to the earner's relay and keeps the stock signal
as the fallback. The C half (notice frames inside a slot's scope, player 1's place trees) is the gate's own test
(build_native_gate.py --test). Nothing here runs X4.
"""
import copy
import os
from pathlib import Path
import re
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
ENGINE = ROOT / 'src/native/engine'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402
from native_text import module  # noqa: E402

try:
    from lxml import etree
except ImportError:
    etree = None
RE = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re'))
GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
STOCK = [p for p in ([Path(GAMEDATA) / 'base/md/notifications.xml'] if GAMEDATA else []) +
         [RE / 'gamescripts/resolved/base/md/notifications.xml'] if p.is_file()]
SKIP_STOCK = 'needs the stock md/notifications.xml read only: X4LAN_GAMEDATA/base/md or the x4-re copy (and lxml)'
PATCH = DEV / 'native_gate_quiet_notifications.xml'
TRIGGER = ("/mdscript/cues/cue[@name='Init']/cues/cue[@name='IllegalActivity']/cues/cue[@name='ReputationTriggerStart']"
           "/cues/cue[@name='ReputationTrigger']")
ACCUMULATE = "/mdscript/cues/cue[@name='Init']/cues/cue[@name='IllegalActivity']/cues/cue[@name='AccumulateRewards']"


def patched():
    """The stock script with our diff applied as X4 applies it: an attribute replaced or added (type="@name"), elements
    added before, after, prepended or appended."""
    doc = etree.parse(str(STOCK[0]))
    for op in etree.parse(str(PATCH)).getroot():
        if not isinstance(op.tag, str):
            continue
        nodes = doc.xpath(op.get('sel'))
        assert len(nodes) == 1, (op.get('sel'), len(nodes))
        node = nodes[0]
        if op.tag == 'replace':
            if hasattr(node, 'attrname'):
                node.getparent().set(node.attrname, op.text)
            else:
                kids = [copy.deepcopy(k) for k in op if isinstance(k.tag, str)]
                assert len(kids) == 1
                node.getparent().replace(node, kids[0])
            continue
        if op.get('type', '').startswith('@'):
            node.set(op.get('type')[1:], op.text)
            continue
        kids = [copy.deepcopy(k) for k in op if isinstance(k.tag, str)]
        pos = op.get('pos')
        if pos == 'after':
            for k in reversed(kids):
                node.addnext(k)
        elif pos == 'before':
            for k in kids:
                node.addprevious(k)
        elif pos == 'prepend':
            for k in reversed(kids):
                node.insert(0, k)
        else:
            for k in kids:
                node.append(k)
    return doc


class RelayScriptTests(unittest.TestCase):
    def test_one_relay_per_slot_named_by_the_script(self):
        self.assertEqual(defaults.SLOT_RELAYS, tuple(range(1, 9)))
        for k in defaults.SLOT_RELAYS:
            md = ET.fromstring(defaults.slot_relay_md(k).encode('utf-8'))
            self.assertEqual(md.get('name'), f'X4LAN_SlotP{k}')
            cue = md.find("cues/cue[@name='Relay']")
            self.assertEqual(cue.get('instantiate'), 'true')
            self.assertIsNotNone(cue.find('conditions/event_cue_signalled'))
            guard = cue.find('actions/do_if')
            # only its own player, and only as that player (a frame refused its scope sees player 1)
            self.assertIn(f'@global.$X4LAN_Players.{{{k}}} == player.entity', guard.get('value'))
            self.assertIn('event.param.{1} == player.entity', guard.get('value'))
            kinds = [c.tag for c in guard]
            self.assertEqual(kinds, ['debug_text', 'set_value', 'signal_cue_instantly'])
            self.assertEqual(guard.find('set_value').get('name'), 'event.param.{4}.$done')   # set before the signal
            self.assertEqual(guard.find('signal_cue_instantly').get('cue'), 'event.param.{2}')
            self.assertEqual(guard.find('signal_cue_instantly').get('param'), 'event.param.{3}')

    def test_shipped_with_the_patches_on_every_platform(self):
        with tempfile.TemporaryDirectory() as tmp:
            defaults.ship_files(Path(tmp), [])
            self.assertEqual(sorted(p.name for p in (Path(tmp) / 'md').glob('x4lan_slot_p*.xml')),
                             sorted(f'x4lan_slot_p{k}.xml' for k in range(1, 9)))
        with tempfile.TemporaryDirectory() as tmp:
            defaults.ship_md(Path(tmp))
            self.assertEqual(len(list((Path(tmp) / 'md').glob('x4lan_slot_p*.xml'))), 8)
            self.assertTrue((Path(tmp) / 'md/notifications.xml').is_file())

    def test_the_probe_names_each_relay_for_its_slot_before_the_first_tick(self):
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        at = probe.index("gate.mpp_first('X4LAN_SlotP'..k,k)")
        block = probe[probe.rindex('if cfg.native_gate_missions_per_player==true and gate.mpp_first then', 0, at):at]
        self.assertIn('for k=1,8 do', block)
        self.assertLess(at, probe.index("log('MPP_SCHED sites="))   # with the other names, before the arm ends

    def test_the_gate_holds_every_name(self):
        text = module(ENGINE / 'players/missions/mission_owners.h')
        first = int(re.search(r'#define MPP_FIRST (\d+)u', text).group(1))
        plot_copies, cover, relays = 2 * 8, len(defaults.COVER_SLOTS), len(defaults.SLOT_RELAYS)
        self.assertGreaterEqual(first, plot_copies + cover + relays)


class HullLineTests(unittest.TestCase):
    """"Hull damaged." is the line of the player whose ship it is (27 Dec: player 1's computer said it for player 2's ship)."""

    def setUp(self):
        root = ET.parse(PATCH).getroot()
        here = "/mdscript/cues/cue[@name='Init']/cues/cue[@name='PlayerShipDamage']/cues"
        self.stock_check = [r for r in root.findall('replace') if r.get('sel').startswith(here)]
        self.cues = {c.get('name'): c for a in root.findall('add') if a.get('sel') == here for c in a}

    def test_the_stock_cue_keeps_player_1s_ship_and_a_game_without_a_session(self):
        self.assertEqual(len(self.stock_check), 1)
        was = re.search(r"check_value\[@value='([^']+)'\]/@value$", self.stock_check[0].get('sel')).group(1)
        self.assertEqual(self.stock_check[0].text, was + ' and (not @global.$X4LAN_Players.count or @global.$X4LAN_Players.{1}.container == event.object)')

    def test_every_other_player_aboard_has_a_worst_hit_and_two_seconds_of_their_own(self):
        hears = self.cues['X4LAN_ShipHullDamaged']
        self.assertEqual({e.get('group') for e in hears.find('conditions/check_any')}, {'global.$PlayerContainerGroup'})
        self.assertIn('global.$X4LAN_Companies', hears.findall('conditions/check_value')[1].get('value'))   # own companies: a slot's own ship
        each = hears.find('actions/do_if[@value="$Level"]/do_all')
        self.assertEqual(each.get('exact'), 'global.$X4LAN_Players.count')
        asked = each.find('do_if').get('value')
        for part in ('$I gt 1', '@$P.container == event.object', 'player.age ge $P.$X4LAN_HullNext'):
            self.assertIn(part, asked)
        worse, first = each.find('do_if')
        self.assertEqual(worse.find('set_value').get('exact'), '[$P.$X4LAN_HullLevel, $Level].max')
        self.assertEqual([c.tag for c in first], ['set_value', 'signal_cue_instantly'])                      # one line on its way, not one a hit

    def test_the_line_goes_through_that_players_relay_and_frees_the_next(self):
        say = self.cues['X4LAN_ShipHullSay']
        self.assertEqual(say.find('delay').get('exact'), '200ms')
        steps = say.find('actions/do_if')
        self.assertEqual(steps.findall('set_value')[1].get('exact'), '[event.param, X4LAN_ShipHullSpeak, event.param.$X4LAN_HullLevel, $X4LAN_Relay]')
        self.assertEqual(steps.find('include_actions').get('ref'), 'X4LAN_SlotRelay')
        self.assertEqual((steps[-2].get('name'), steps[-2].get('exact')), ('event.param.$X4LAN_HullNext', 'player.age + 2s'))
        self.assertEqual((steps[-1].tag, steps[-1].get('name')), ('remove_value', 'event.param.$X4LAN_HullLevel'))

    def test_the_lines_are_the_stock_ones(self):
        mine = {c.get('value'): c.find('speak') for c in self.cues['X4LAN_ShipHullSpeak'].find('actions')}
        self.assertEqual({v: (s.get('line'), s.get('priority')) for v, s in mine.items()},
                         {'event.param == 2': ('55', '20'), 'event.param == 3': ('56', '30'), 'event.param == 4': ('52', '40')})

    @unittest.skipUnless(STOCK and etree is not None, SKIP_STOCK)
    def test_the_numbers_are_the_stock_ones(self):
        damage = patched().xpath("/mdscript/cues/cue[@name='Init']/cues/cue[@name='PlayerShipDamage']/cues")[0]
        stock, mine = (damage.xpath(f"cue[@name='{n}']")[0] for n in ('PlayerShipHullDamaged', 'X4LAN_ShipHullDamaged'))
        percent = lambda cue: [c.get('value') for c in cue.xpath('.//*[contains(@value,"hullpercentage")]')]
        self.assertEqual(percent(mine), percent(stock))
        self.assertEqual([(e.tag, e.get('group')) for e in mine.find('conditions/check_any')], [(e.tag, e.get('group')) for e in stock.find('conditions/check_any')])
        said = {(s.get('line'), s.get('priority')) for s in damage.xpath("cue[@name='PlayerShipDamageFeedback']//speak")}
        self.assertEqual(said - {('50', '10')}, {(s.get('line'), s.get('priority')) for s in damage.xpath("cue[@name='X4LAN_ShipHullSpeak']//speak")})   # 50: X4 never says it
        self.assertEqual(damage.xpath("cue[@name='PlayerShipDamageFeedback']/delay")[0].get('exact'), damage.xpath("cue[@name='X4LAN_ShipHullSay']/delay")[0].get('exact'))


class RewardPlaceTests(unittest.TestCase):
    """The company and the earner of a booking stand where no other mod writes, whoever changes X4's list first (30 Dec 2026).
    A stand-in for X4's script steps: the list's length and the places written, not X4 itself."""

    @staticmethod
    def book(steps, entry):
        for step in steps:
            if step.tag == 'do_if':
                least = re.fullmatch(r'\$curdata\.count lt (\d+)', step.get('value'))
                if len(entry) < int(least.group(1)):
                    RewardPlaceTests.book(step, entry)
            elif step.tag == 'resize_list':
                assert step.get('list') == '$curdata'
                n = int(step.get('count'))
                entry[:] = entry[:n] + [None] * (n - len(entry))
            elif step.tag == 'set_value':
                at = int(re.fullmatch(r'\$curdata\.\{(\d+)\}', step.get('name')).group(1))
                assert 1 <= at <= len(entry), 'X4 refuses a place behind the end'
                entry[at - 1] = step.get('exact')
            else:
                assert step.tag == 'debug_text', step.tag
        return entry

    def test_the_company_is_kept_whoever_lengthens_the_list_first(self):
        booking = [a for a in ET.parse(PATCH).getroot() if "signal_cue[@cue='ReputationTriggerStart']" in a.get('sel')]
        self.assertEqual(len(booking), 1)
        ours = list(booking[0][0])
        mods = list(ET.fromstring('<a><do_if value="$curdata.count lt 10"><resize_list list="$curdata" count="10"/></do_if>'
                                  '<set_value name="$curdata.{10}" exact="mod"/><set_value name="$curdata.{7}" exact="null"/></a>'))
        stock = ['npc', 'start', 'trigger', 'relation', 'bounty', 'reason']
        both = 'table[$Company = $X4LAN_Company, $Earner = player.entity]'
        for order in ([ours], [mods, ours], [ours, mods], [mods, ours, mods, ours], [ours, mods, ours, mods]):   # one kill, or two with the same NPC
            entry = list(stock)
            for steps in order:
                self.book(steps, entry)
            self.assertEqual((entry[:6], len(entry), entry[32]), (stock, 33, both))


@unittest.skipUnless(STOCK and etree is not None, SKIP_STOCK)
class NotificationsPatchTests(unittest.TestCase):
    def test_every_selector_hits_one_node(self):
        patched()   # asserts inside

    def test_the_booking_keeps_its_earner(self):
        doc = patched()
        first = doc.xpath(ACCUMULATE + "/actions/do_if[@value='$faction and $object']")[0][0]
        self.assertEqual(first.tag, 'do_if')
        self.assertEqual(first.get('value'), 'global.$X4LAN_Players?')
        self.assertEqual(first[0].get('name'), '$npc.$X4LAN_RewardPlayer')
        self.assertEqual(first[0].get('exact'), 'player.entity')

    def test_the_trigger_hands_the_stock_use_case_to_the_earner(self):
        stock = etree.parse(str(STOCK[0]))
        stock_signal = stock.xpath(TRIGGER + "/actions/do_if/do_if/signal_cue_instantly[@cue='md.NPC_UseCases.UseCase']")[0]
        doc = patched()
        signal = doc.xpath(TRIGGER + "/actions/do_if/do_if/signal_cue_instantly[@cue='md.NPC_UseCases.UseCase']")[0]
        self.assertEqual(signal.get('chance'), 'if $X4LAN_Relay.$done then 0 else 100')   # the fallback: stock, as before
        self.assertEqual(signal.get('param'), stock_signal.get('param'))
        self.assertEqual((signal.getprevious().tag, signal.getprevious().get('name')), ('remove_value', '$X4LAN_Earner'))
        relay = signal.getprevious().getprevious()
        earner = relay.getprevious()   # the entry's own, an older save's 8th, a still older one's: the NPC's mark
        self.assertEqual((earner.tag, earner.get('name'), earner.get('exact')),
                         ('set_value', '$X4LAN_Earner', 'if $curdata.count ge 33 then $curdata.{33}.$Earner else if $curdata.count == 8 then $curdata.{8} else @$curdata.{1}.$X4LAN_RewardPlayer'))
        self.assertEqual(relay.get('value'), 'global.$X4LAN_Players? and @$X4LAN_Earner.exists')
        answer = earner.getprevious()
        self.assertEqual((answer.tag, answer.get('name'), answer.get('exact')), ('set_value', '$X4LAN_Relay', 'table[$done = false]'))
        self.assertEqual(relay.tag, 'do_if')
        use = relay.find('set_value')
        self.assertEqual(use.get('name'), '$X4LAN_Use')
        # [earner, the stock cue, the stock table, the answer]
        norm = lambda s: re.sub(r'\s+', ' ', s).strip()
        self.assertTrue(use.get('exact').startswith('[$X4LAN_Earner, md.NPC_UseCases.UseCase, '))
        self.assertIn(norm(stock_signal.get('param')), norm(use.get('exact')))
        self.assertTrue(use.get('exact').endswith(', $X4LAN_Relay]'))
        self.assertEqual(relay.find('include_actions').get('ref'), 'X4LAN_SlotRelay')
        # the cleanup signal after it is the stock one
        self.assertEqual(signal.getnext().get('cue'), 'Cleanup_ReputationTrigger')

    def test_the_library_signals_only_the_earners_relay(self):
        doc = patched()
        lib = doc.xpath("/mdscript/cues/library[@name='X4LAN_SlotRelay']")
        self.assertEqual(len(lib), 1)
        branches = [c for c in lib[0].find('actions') if c.tag in ('do_if', 'do_elseif')]
        self.assertEqual([b.get('value') for b in branches], [f'$X4LAN_K == {k}' for k in range(1, 9)])
        self.assertEqual([b.find('signal_cue_instantly').get('cue') for b in branches], [f'md.X4LAN_SlotP{k}.Relay' for k in range(1, 9)])
        self.assertTrue(all(b.find('signal_cue_instantly').get('param') == '$X4LAN_Use' for b in branches))

    def test_the_company_is_the_scopes_players_own(self):
        lib = patched().xpath("/mdscript/cues/library[@name='X4LAN_RewardCompany']")
        self.assertEqual((len(lib), lib[0].get('purpose')), (1, 'include_actions'))
        first, asked = lib[0].find('actions')
        self.assertEqual((first.get('name'), first.get('exact')), ('$X4LAN_Company', 'faction.player'))   # player 1, one company, no session
        self.assertEqual(asked.get('value'), 'global.$X4LAN_Players?')
        seat = asked.findall('set_value')
        self.assertEqual([s.get('exact') for s in seat], ['global.$X4LAN_Players.indexof.{player.entity}'])
        self.assertEqual(asked.find('do_if/set_value').get('exact'), '(global.$X4LAN_PlayerSlots.{$X4LAN_K})i')   # an empty seat before this one
        own = asked.xpath("do_if[@value='$X4LAN_K gt 1']")[0]
        self.assertEqual(own.find('set_value').get('exact'), "@md.X4LAN_PlayerIdentity.State.$byId.{'$x4lan_player' + $X4LAN_K}")
        self.assertEqual(own.find('do_if').get('value'), 'typeof $X4LAN_F == datatype.faction and $X4LAN_F.hasownaccount')   # one company: none
        self.assertEqual(own.find('do_if/set_value').get('exact'), '$X4LAN_F')

    def test_the_licence_is_asked_of_the_killers_company(self):
        where = "/mdscript/cues/cue[@name='Init']/cues/cue[@name='IllegalActivity']/cues/cue[@name='AttackResponse']/actions//do_if[contains(@value,'haslicence')]"
        stock = etree.parse(str(STOCK[0])).xpath(where)
        self.assertEqual(len(stock), 1)
        ask = patched().xpath(where)
        self.assertEqual(len(ask), 1)
        self.assertEqual(ask[0].get('value'), stock[0].get('value').replace('faction.player.', '$X4LAN_Company.'))
        self.assertNotEqual(ask[0].get('value'), stock[0].get('value'))
        self.assertEqual([c.get('cue') for c in ask[0] if c.tag == 'signal_cue_instantly'], ['AccumulateRewards'])
        row = ask[0].getprevious()
        self.assertIn('REWARD_LICENCE', row.get('text'))
        self.assertEqual(row.getprevious().get('ref'), 'X4LAN_RewardCompany')
        self.assertEqual(row.getprevious().getprevious().get('name'), '$policelicence')

    def test_one_entry_per_npc_and_company(self):
        book = patched().xpath(ACCUMULATE + "/actions/do_if[@value='$faction and $object']")[0]
        kids = [c for c in book if isinstance(c.tag, str)]
        at = next(n for n, c in enumerate(kids) if c.get('name') == '$index')
        self.assertEqual(kids[at + 1].get('ref'), 'X4LAN_RewardCompany')
        mine = kids[at + 2]
        self.assertEqual((mine.tag, mine.get('value'), mine[0].get('name'), mine[0].get('exact')), ('do_if', 'global.$X4LAN_Players?', '$index', '0'))
        self.assertEqual(mine.find('do_all/do_if').get('value'),
                         '$X4LAN_E.{1} == $npc and (if $X4LAN_E.count ge 33 then $X4LAN_E.{33}.$Company else if $X4LAN_E.count ge 7 and typeof $X4LAN_E.{7} == datatype.faction then $X4LAN_E.{7} else faction.player) == $X4LAN_Company')
        self.assertEqual(kids[at + 3].get('value'), 'not $index')   # stock: a new entry, else add to the one found
        self.assertEqual(kids[at + 4].tag, 'do_else')
        # the stock entry has six fields, a mod adds its own behind them: company and earner stand far behind both
        new = kids[at + 3].find("set_value[@name='$curdata']").get('exact')
        self.assertEqual(new.count(','), 5)
        keep = kids[at + 5]
        self.assertEqual((keep.get('value'), keep[0].get('value')), ('global.$X4LAN_Players?', '$curdata.count lt 33'))
        self.assertEqual([(a.tag, a.get('list'), a.get('count')) for a in keep[0]], [('resize_list', '$curdata', '33')])
        self.assertEqual((keep[1].get('name'), keep[1].get('exact')), ('$curdata.{33}', 'table[$Company = $X4LAN_Company, $Earner = player.entity]'))
        self.assertEqual(kids[at + 6].get('cue'), 'ReputationTriggerStart')

    def test_no_place_a_mod_uses_holds_the_company(self):
        """30 Dec: a mod made the list ten long before our booking came; no company was written, the bounty was paid to nobody."""
        text = PATCH.read_text(encoding='utf-8').split('<diff>')[1]
        self.assertEqual(set(re.findall(r'(?:name="\$curdata|append_to_list name="\$curdata)([^"]*)"', text)), {'.{33}'})   # what we write
        self.assertEqual(text.count('.{7} else faction.player'), text.count('.{7} == datatype.faction then '))   # an older save's, if it is one

    def test_the_bounty_goes_to_the_company_of_the_entry(self):
        where = "/mdscript/cues/cue[@name='Init']/cues/cue[@name='IllegalActivity']/cues/cue[@name='IllegalActivityReward']/actions//transfer_money"
        stock = etree.parse(str(STOCK[0])).xpath(where)
        self.assertEqual([p.get('to') for p in stock], ['faction.player'])
        pay = patched().xpath(where)
        self.assertEqual([p.get('to') for p in pay], ['if event.param.count ge 33 then event.param.{33}.$Company else if event.param.count ge 7 and typeof event.param.{7} == datatype.faction then event.param.{7} else faction.player'])
        self.assertEqual({k: v for k, v in pay[0].attrib.items() if k != 'to'},
                         {k: v for k, v in stock[0].attrib.items() if k != 'to'})   # the same money, from the same account
        self.assertIn('REWARD_PAID', pay[0].getnext().get('text'))

    def test_an_offence_throws_out_the_offenders_rewards_alone(self):
        response = "/mdscript/cues/cue[@name='Init']/cues/cue[@name='IllegalActivity']/cues/cue[@name='AttackResponse']/actions"
        throws = "//remove_value[@name='IllegalActivity.$rewardnpcs.{$i}']/.."
        stock, mine = etree.parse(str(STOCK[0])).xpath(response + throws), patched().xpath(response + throws)
        self.assertEqual((len(stock), len(mine)), (1, 1))
        company = '(if IllegalActivity.$rewardnpcdata.{$i}.count ge 33 then IllegalActivity.$rewardnpcdata.{$i}.{33}.$Company else if IllegalActivity.$rewardnpcdata.{$i}.count ge 7 and typeof IllegalActivity.$rewardnpcdata.{$i}.{7} == datatype.faction then IllegalActivity.$rewardnpcdata.{$i}.{7} else faction.player) == $X4LAN_Company'
        self.assertEqual(mine[0].get('value'), stock[0].get('value') + ' and ' + company)
        self.assertEqual([(e.tag, e.get('name')) for e in mine[0]][1:], [(e.tag, e.get('name')) for e in stock[0]])   # both lists, the same place
        self.assertIn('REWARD_CANCELLED', mine[0][0].get('text'))
        gate = mine[0].getparent().getparent()   # only when this station's NPC has a booking of that company
        self.assertEqual((gate.get('value'), stock[0].getparent().getparent().get('value')), ('$X4LAN_Booked', 'IllegalActivity.$rewardnpcs.indexof.{$tradenpc}'))
        look = gate.getprevious()
        self.assertEqual((look.tag, look.find('do_if').get('value'), look.find('do_if/set_value').get('name')),
                         ('do_all', '$X4LAN_E.{1} == $tradenpc and (if $X4LAN_E.count ge 33 then $X4LAN_E.{33}.$Company else if $X4LAN_E.count ge 7 and typeof $X4LAN_E.{7} == datatype.faction then $X4LAN_E.{7} else faction.player) == $X4LAN_Company', '$X4LAN_Booked'))
        self.assertEqual((look.getprevious().get('name'), look.getprevious().get('exact')), ('$X4LAN_Booked', '0'))
        self.assertEqual(look.getprevious().getprevious().get('ref'), 'X4LAN_RewardCompany')

    def test_a_stations_surplus_goes_to_its_own_company(self):
        # stock: to="faction.player", read as player 1's company when the script loads
        where = "/mdscript/cues/cue[@name='Init']/cues/cue[@name='PlayerOwnedMoneyUpdated']/actions"
        stock = etree.parse(str(STOCK[0])).xpath(where + '//transfer_money')
        self.assertEqual([t.get('to') for t in stock], ['faction.player'])
        doc = patched()
        pay = doc.xpath(where + '//transfer_money')
        self.assertEqual(len(pay), 1)
        self.assertEqual(pay[0].get('to'), '$accountholder.owner')
        self.assertEqual({k: v for k, v in pay[0].attrib.items() if k != 'to'},
                         {k: v for k, v in stock[0].attrib.items() if k != 'to'})   # the same money, from the same account
        self.assertEqual(doc.xpath(where + "/set_value[@name='$accountholder']/@exact"), ['event.object'])

    def test_the_money_statistic_stays_player_1s_companys(self):
        # stock: whoever is told of a payment; with a company each that is every player now
        where = "/mdscript/cues/cue[@name='Init']/cues/cue[@name='PlayerMoneyTransfer']/actions"
        stock, mine = etree.parse(str(STOCK[0])).xpath(where)[0], patched().xpath(where)[0]
        self.assertEqual((stock[0].get('name'), stock[0].get('exact')), ('stat.money_player', 'event.param2 / 1Cr'))
        self.assertEqual(mine[0].get('exact'), 'if not (global.$X4LAN_Companies? and global.$X4LAN_Companies.keys.count gt 0) '
                         'or player.entity == @global.$X4LAN_Players.{1} then event.param2 / 1Cr else stat.money_player')
        self.assertEqual([etree.tostring(e) for e in mine[1:]], [etree.tostring(e) for e in stock[1:]])   # words and sound as they are


if __name__ == '__main__':
    unittest.main()
