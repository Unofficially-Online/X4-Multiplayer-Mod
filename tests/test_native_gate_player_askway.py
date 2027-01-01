"""tools/dev/native_gate_player_askway.xml: a way asked of a person is its asker's own course, and in own companies a
person assigned to a company ship's post belongs to that ship's company. Read only: the diff's form,
the probe's handler, and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) its application to the stock
md/conversations.xml by the gamestarts diff reader. Not evidence of the game's own guidance (a live run is)."""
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
PATCH = DEV / 'native_gate_player_askway.xml'


class FormTests(unittest.TestCase):
    def setUp(self):
        self.diff = ET.parse(PATCH).getroot()

    def test_it_is_the_stock_scripts_patch(self):
        self.assertEqual(defaults.MD_PATCHES['md/conversations.xml'], PATCH.name)

    def test_each_line_raises_the_askers_event_or_keeps_the_stock_one(self):
        replaces = [r for r in self.diff.findall('replace') if 'NPCAssigned' not in r.get('sel') and 'playerownedship_proceed' not in (r.text or '')]
        self.assertEqual(len(replaces), 2)
        for r in replaces:
            raised = r.find('do_if/raise_lua_event')
            self.assertIn("'X4LAN_AskWay%s'.[global.$X4LAN_Players.indexof.{player.entity}]", raised.get('name'))
            self.assertEqual(r.find('do_if').get('value'), '@global.$X4LAN_Players.indexof.{player.entity} gt 0')
            stock = r.find('do_else/signal_cue_instantly')
            self.assertEqual(stock.get('cue'), 'md.Guidance.NewTarget')

    def test_an_assigned_person_joins_the_ships_company(self):
        transfer = "/mdscript/cues/cue[@name='NPCAssigned']/cues/cue[@name='NPCAssigned_Transfer']/actions/"
        ops = [e for e in self.diff if 'NPCAssigned' in (e.get('sel') or '')]
        self.assertEqual([e.tag for e in ops], ['add'] + ['replace'] * 5)   # the last: busy, test_native_gate_player_waiting.py
        add = ops[0]
        self.assertEqual((add.get('sel'), add.get('pos')), (transfer + "set_value[@name='$Perform']", 'before'))
        company = add.find('set_value')
        self.assertEqual(company.get('name'), '$X4LAN_Company')
        # a slot company's ship gives its company; anything else the stock player faction (coop, player 1, no gate)
        self.assertEqual(company.get('exact'), "if @md.X4LAN_PlayerIdentity.State.$isPool.{'$' + @$selectedobject.owner.id}"
                                               " then $selectedobject.owner else faction.player")
        self.assertEqual(add.find('debug_text').get('chance'), 'if $X4LAN_Company == faction.player then 0 else 100')
        owners = [e for e in ops[1:] if e.get('sel').endswith(('/@owner', '/@faction'))]
        self.assertEqual(len(owners), 3)
        self.assertTrue(all(e.text == '$X4LAN_Company' and e.get('sel').startswith(transfer) for e in owners))
        check = [e for e in ops[1:] if e.get('sel').endswith('/@value')]
        self.assertEqual([e.text for e in check], ['if $X4LAN_Company == faction.player then not $actor.isplayerowned'
                                                   ' else $actor.owner != $X4LAN_Company'])
        # the pool the expression reads is the identity step's own table
        identity = (DEV / 'native_gate_player_identity.xml').read_text(encoding='utf-8')
        self.assertIn('<cue name="State">', identity)
        self.assertIn("<set_value name=\"State.$isPool.{'$' + $f.id}\" exact=\"true\"/>", identity)

    def test_the_probe_sets_the_course_on_the_askers_client_only(self):
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        self.assertIn("RegisterEvent('X4LAN_AskWay'..tostring(slot),", probe)
        self.assertIn('ffi.C.SetGuidance(ConvertIDTo64Bit(target),', probe)

    @unittest.skipUnless(GAMEDATA, 'X4LAN_GAMEDATA: the unpacked game data')
    def test_it_applies_to_the_stock_script(self):
        root = ET.parse(Path(GAMEDATA) / 'base/md/conversations.xml').getroot()
        gamestarts.apply_diff(root, self.diff, PATCH.name)
        handler = root.find(".//cue[@name='AskForWayFinishedHandler']/actions/do_if")
        self.assertEqual([c.tag for c in handler], ['do_if', 'do_else'])
        raised = [e for e in root.iter('raise_lua_event') if 'X4LAN_AskWay' in (e.get('name') or '')]
        self.assertEqual(len(raised), 2)
        self.assertEqual(sum(1 for e in root.iter('signal_cue_instantly') if e.get('cue') == 'md.Guidance.NewTarget'), 2)
        transfer = root.find(".//cue[@name='NPCAssigned_Transfer']/actions")
        names = [c.get('name') for c in transfer if c.tag == 'set_value']
        self.assertLess(names.index('$X4LAN_Company'), names.index('$Perform'))
        made = [e for e in transfer.iter() if e.tag in ('create_npc_from_template', 'set_owner')]
        self.assertEqual([(e.tag, e.get('owner') or e.get('faction')) for e in made],
                         [('create_npc_from_template', '$X4LAN_Company'), ('set_owner', '$X4LAN_Company'),
                          ('create_npc_from_template', '$X4LAN_Company')])
        self.assertFalse([e for e in root.iter() if 'faction.player' in (e.get('owner') or '') and
                          e in set(transfer.iter())])


if __name__ == '__main__':
    unittest.main()
