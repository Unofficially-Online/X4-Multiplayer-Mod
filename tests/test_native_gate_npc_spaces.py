"""tools/dev/native_gate_npc_spaces.xml (docs/P1_ONLY_CONTENT.md L1): X4's NPC instantiation keeps a player space of every
present player's sector, so stations near players 2+ get their people and dynamic interiors. Read only: the diff's form,
and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) its application to the stock md/npc_instantiation.xml by the
gamestarts diff reader; the probe's naming of a headless server's player. Not evidence of the game's own instantiation
(action_tests.py rooms with players apart is)."""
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
PATCH = DEV / 'native_gate_npc_spaces.xml'
INST = "/mdscript/cues/cue[@name='Instantiation']/cues"
REMOVES = (('PlaceManager', 'ReturnManager'), ('SecurityOffice', 'SecurityOffice_Remove'),
           ('InfrastructureOffice', 'InfrastructureOffice_Remove'), ('GamblingDen', 'GamblingDen_Remove'),
           ('Casino', 'Casino_Remove'), ('CrewquartersInterior', 'CrewquartersInterior_Remove'),
           ('BrigInterior', 'BrigInterior_Remove'))
TRADER = INST + "/cue[@name='PlaceItemTrader']/actions/do_if[2]/do_if/do_if[2]/do_all/do_if[1]"
HELD = "player.container != event.param and player.entity.commoncontext.{event.param}.isclass.space"


class FormTests(unittest.TestCase):
    def setUp(self):
        self.diff = ET.parse(PATCH).getroot()

    def test_it_is_the_stock_scripts_patch(self):
        self.assertEqual(defaults.MD_PATCHES['md/npc_instantiation.xml'], PATCH.name)
        self.assertEqual(self.diff.tag, 'diff')
        sels = [(e.tag, e.get('sel'), e.get('pos')) for e in self.diff]
        self.assertEqual(sels[:3], [
            ('add', INST, None),
            ('add', INST + "/library[@name='FindObjects']/actions/add_to_group", 'after'),
            ('add', INST + "/library[@name='FindObjects']/actions/find_object", 'after')])
        self.assertEqual(sels[3], ('replace', INST + "/cue[@name='RequestAddObject']/actions/do_if/@value", None))
        for i, cue in enumerate(('OnRemoveLargeObject', 'OnRemoveSmallObject')):
            self.assertEqual(sels[4 + i][1], INST + "/cue[@name='%s']/conditions/check_any/check_all/check_value[@value='%s']/@value" % (cue, HELD))
        for i, (owner, cue) in enumerate(REMOVES):
            self.assertEqual(sels[6 + i][1], INST + "/cue[@name='%s']/cues/cue[@name='%s']/conditions/check_any/check_all/check_any/check_value/@value" % (owner, cue))
        self.assertTrue(sels[-3][1].startswith("/mdscript/cues/cue[@name='PlaceNPC']/cues/library[@name='PlaceNPC_CheckNPC']/"))
        self.assertEqual(sels[-2:], [('replace', TRADER + '/@value', None), ('replace', TRADER + '/sort_list/@sortbyvalue', None)])
        self.assertEqual(len(sels), 6 + len(REMOVES) + 3)

    def test_every_line_waits_for_the_players_naming(self):
        # without the probe's naming (no global.$X4LAN_NPCNamed) every changed expression keeps the stock answer
        added = self.diff[1][0]
        self.assertEqual((added.tag, added.get('value')), ('do_if', 'global.$X4LAN_NPCNamed?'))
        self.assertIn('event.param.hascontext.{$PlayerSpace.{1}} or (global.$X4LAN_NPCNamed? and', self.diff[3].text)
        for e in self.diff[4:6]:
            self.assertEqual(e.text, HELD + ' and not @global.$X4LAN_NPCHolders.indexof.{event.param}')
        for e in self.diff[6:6 + len(REMOVES)]:
            self.assertTrue(e.text.startswith('not player.entity.hascontext.{parent.$Interior} and '))
            self.assertEqual(e.text.count('@global.$X4LAN_NPCNamed.{'), 8)
        self.assertTrue(self.diff[-3].text.startswith('player.sector != $BestEntry.$location.sector and not @global.'))

    def test_a_companys_station_gets_traders_as_the_player_factions(self):
        # PlaceItemTrader: the stock test of faction.player keeps its answer; a company x4lan_player<k> takes the same branch
        # (the economic faction it stands best with sends the trader), sorted by the owner's own relations
        test, order = self.diff[-2].text, self.diff[-1].text
        self.assertTrue(test.startswith('this.$Owner == faction.player or ['))
        self.assertEqual(["'x4lan_player%d'" % k in test for k in range(1, 17)], [True] * 16)
        self.assertTrue(test.endswith('].indexof.{@this.$Owner.id}'))
        self.assertEqual(order, 'this.$Owner.relationto.{loop.element}')

    def test_the_spaces_skip_the_server_and_keep_slot_order(self):
        lib = self.diff[0].find("library[@name='X4LAN_NPCSpaces']")
        self.assertEqual(lib[0][0].get('exact'), '[player.entity]')   # player 1 first, then the named list in slot order
        text = ET.tostring(lib, encoding='unicode')
        self.assertIn('$X4LAN_E != @global.$X4LAN_ServerPlayer', text)
        self.assertIn('not $X4LAN_S.indexof.{$X4LAN_P}', text)   # each space once
        named = self.diff[0].find("cue[@name='X4LAN_NPCNamed']")
        events = named.findall('conditions/check_any/event_ui_triggered')
        self.assertEqual([(e.get('screen'), e.get('control')) for e in events],
                         [("'X4LAN_PlayerGroups'", "'Players'"), ("'X4LAN_PlayerGroups'", "'Arrival'")])
        self.assertEqual(named.find('actions/do_if[@value="not $X4LAN_Same"]/include_actions').get('ref'), 'FindObjects')
        self.assertEqual(self.diff[0].find("cue[@name='X4LAN_NPCServer']/conditions/event_ui_triggered").get('control'), "'Server'")

    def test_the_probe_names_a_servers_player_before_the_list(self):
        core = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        server = core.index("AddUITriggeredEvent,'X4LAN_PlayerGroups','Server',server")
        self.assertLess(server, core.index("AddUITriggeredEvent,'X4LAN_PlayerGroups','Players',list"))
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn('server=cfg.native_gate_server_slot and function() local id=gate.ui_inventory_player(cfg.native_gate_server_slot)', probe)

    @unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
    def test_it_applies_to_the_stock_script(self):
        root = ET.parse(Path(GAMEDATA) / 'base/md/npc_instantiation.xml').getroot()
        gamestarts.apply_diff(root, self.diff, PATCH.name)
        find = root.find(".//library[@name='FindObjects']/actions")
        self.assertEqual([c.tag for c in find][:5], ['add_to_group', 'do_if', 'debug_text', 'find_object', 'do_all'])
        self.assertEqual(sum(1 for e in root.iter('check_value') if 'X4LAN_NPCNamed.{8}' in (e.get('value') or '')), len(REMOVES))
        self.assertEqual(sum(1 for e in root.iter('check_value') if 'X4LAN_NPCHolders' in (e.get('value') or '')), 2)
        branch = root.find(".//cue[@name='PlaceItemTrader']/actions/do_if[2]/do_if/do_if[2]/do_all/do_if[1]")
        self.assertIn('x4lan_player16', branch.get('value'))
        self.assertEqual(branch.find('sort_list').get('sortbyvalue'), 'this.$Owner.relationto.{loop.element}')
        self.assertEqual([c.get('name') for c in root.find(".//cue[@name='Instantiation']/cues")][-3:],
                         ['X4LAN_NPCSpaces', 'X4LAN_NPCServer', 'X4LAN_NPCNamed'])


LEAKS = DEV / 'native_gate_leak_spaces.xml'
CHANGES = "/mdscript/cues/cue[@name='Manager']/cues/cue[@name='PlayerChangesSpace']"


class LeakFormTests(unittest.TestCase):
    """native_gate_leak_spaces.xml (L2): md/signal_leaks.xml's player space, the same rule."""
    def setUp(self):
        self.diff = ET.parse(LEAKS).getroot()

    def test_it_is_the_stock_scripts_patch(self):
        self.assertEqual(defaults.MD_PATCHES['md/signal_leaks.xml'], LEAKS.name)
        self.assertEqual([(e.tag, e.get('sel'), e.get('pos')) for e in self.diff], [
            ('add', "/mdscript/cues/cue[@name='Manager']/cues", None),
            ('add', CHANGES + '/conditions/check_any', None),
            ('replace', CHANGES + '/actions/do_if/@value', None),
            ('replace', CHANGES + '/actions/do_if/add_to_group/@object', None),
            ('add', CHANGES + '/actions/do_if/add_to_group', 'after'),
            ('add', CHANGES + '/actions/do_if/find_station', 'after')])
        self.assertEqual(self.diff[1][0].get('cue'), 'X4LAN_LeakRefresh')
        self.assertEqual(self.diff[2].text, 'player.sector or @global.$X4LAN_LeakSpaces.count')
        self.assertEqual(self.diff[4][0].get('value'), '@global.$X4LAN_LeakSpaces.count')   # nothing named: the stock group
        named = self.diff[0].find("cue[@name='X4LAN_LeakNamed']")
        self.assertEqual(named.find('conditions/event_ui_triggered').get('control'), "'Players'")
        self.assertIn('$X4LAN_E != @global.$X4LAN_ServerPlayer', ET.tostring(named, encoding='unicode'))

    @unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
    def test_it_applies_to_the_stock_script(self):
        root = ET.parse(Path(GAMEDATA) / 'base/md/signal_leaks.xml').getroot()
        gamestarts.apply_diff(root, self.diff, LEAKS.name)
        cue = root.find(".//cue[@name='PlayerChangesSpace']")
        self.assertEqual(cue.find('conditions/check_any')[-1].get('cue'), 'X4LAN_LeakRefresh')
        self.assertEqual([c.tag for c in cue.find('actions/do_if')][:6], ['add_to_group', 'do_if', 'do_all', 'clear_group', 'find_station', 'do_all'])


if __name__ == '__main__':
    unittest.main()
