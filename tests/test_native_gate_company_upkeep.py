"""Own companies: X4's upkeep missions for every player's company, each player's own (owncompany-gaps, 19 Dec 2026):
tools/dev/native_gate_company_upkeep.xml patches md/upkeep_management.xml so that every present player's company has its
ships and stations checked by X4's own CheckObject inside that player's relay (md.X4LAN_SlotP<k>.Relay), the missions it
starts being that player's. Read only: the diff's form, and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) its
application to the stock script by the gamestarts diff reader. Not evidence of a live mission (a game is)."""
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
UPKEEP = DEV / 'native_gate_company_upkeep.xml'
TARGETS = {'md/upkeep_management.xml': UPKEEP}


def diff_of(path):
    root = ET.parse(path).getroot()
    assert root.tag == 'diff'
    return root


class FormTests(unittest.TestCase):
    def test_each_is_its_stock_scripts_only_patch(self):
        for stock, patch in TARGETS.items():
            self.assertEqual(defaults.MD_PATCHES[stock], patch.name)
            self.assertEqual(list(defaults.MD_PATCHES.values()).count(patch.name), 1)
            self.assertEqual(diff_of(patch).tag, 'diff')

    def test_upkeep_relays_each_company_through_its_players_relay(self):
        diff = diff_of(UPKEEP)
        # the stock scan's two calls of CheckObject go through our library, which leaves player 1's objects to slot 1's relay
        refs = [e for e in diff if e.tag == 'replace']
        self.assertEqual([(e.get('sel').endswith("include_actions[@ref='CheckObject']/@ref"), e.text) for e in refs],
                         [(True, 'X4LAN_CheckObject'), (True, 'X4LAN_CheckObject')])
        add = [e for e in diff if e.tag == 'add']
        self.assertEqual([(e.get('sel'), [(c.tag, c.get('name')) for c in e]) for e in add],
                         [('/mdscript/cues', [('library', 'X4LAN_CheckObject'), ('library', 'X4LAN_UpkeepWords'), ('library', 'X4LAN_FlownShips'),
                                             ('cue', 'X4LAN_UpkeepOwned'), ('cue', 'X4LAN_CheckOwned')])])
        lib, words, flown, scan, owned = add[0]
        gate = lib.find('actions/do_if')
        # ... and before anybody is named (the session's save is made 9 s into a new game, the stock scan begins at 5 s)
        self.assertEqual(gate.get('value'), '@$Object.trueowner != faction.player or (if global.$X4LAN_UpkeepP1? then not '
                         'global.$X4LAN_UpkeepP1 else player.age ge 60s)')
        # ... and never for a ship one of the players flies: in one shared company X4 wanted a captain for player 2's own
        unflown = 'not $X4LAN_Flown.indexof.{$Object}'
        self.assertEqual([(c.tag, c.get('ref') or c.get('value')) for c in gate], [('include_actions', 'X4LAN_FlownShips'), ('do_if', unflown)])
        self.assertEqual([c.get('ref') for c in gate[1]], ['X4LAN_UpkeepWords', 'CheckObject'])
        steers = 'global.$X4LAN_Players.{$X4LAN_W}.controlled'
        self.assertEqual([(e.get('name'), e.get('exact')) for e in flown.iter('append_to_list')], [('$X4LAN_Flown', steers)])
        self.assertEqual([e.get('value') for e in flown.iter('do_if')], ['global.$X4LAN_Players?', '@' + steers])
        # the scan: only with the players named, every 20 s, only while a pool company keeps its own account (never coop);
        # for a host alone too: with 2 asked, his missions were nobody's before his friend came, and none came after he left
        self.assertEqual((scan.get('instantiate'), scan.get('checkinterval')), ('true', '20s'))
        self.assertEqual(scan.find('conditions/check_value').get('value'), 'global.$X4LAN_Players? and global.$X4LAN_Players.count ge 1')
        text = ET.tostring(scan, encoding='unicode')
        # a company of his own is an ACTIVE pool faction: every pool faction has an account, in one shared company too
        self.assertEqual((text.count('$X4LAN_F.hasownaccount'), text.count('$X4LAN_F.isactive and $X4LAN_F.hasownaccount')), (2, 2))
        pool = ET.parse(ROOT / 'src/lockstep/base/libraries/factions.xml').getroot()
        mine = [f for f in pool.iter('faction') if (f.get('id') or '').startswith('x4lan_player')]
        self.assertEqual((len(mine), {f.get('active') for f in mine}), (16, {'0'}))
        relays = [e.get('cue') for e in scan.iter('signal_cue_instantly')]
        self.assertEqual(relays, ['md.X4LAN_SlotP%d.Relay' % k for k in range(1, 9)])
        self.assertEqual(sorted(k for k in defaults.SLOT_RELAYS), list(range(1, 9)))   # every slot's relay is shipped
        use = [e for e in scan.iter('set_value') if e.get('name') == '$X4LAN_Use'][0]
        self.assertEqual(use.get('exact'), '[$X4LAN_E, X4LAN_CheckOwned, [$X4LAN_Objects, $X4LAN_F, $X4LAN_K], $X4LAN_Relay]')
        p1 = [e for e in scan.iter('set_value') if e.get('name') == 'global.$X4LAN_UpkeepP1']
        self.assertEqual([e.get('exact') for e in p1], ['$X4LAN_P1'])
        finds = [(e.tag, e.get('faction'), e.get('space')) for e in scan.iter() if e.tag.startswith('find_')]
        self.assertEqual(finds, [('find_ship_by_true_owner', '$X4LAN_F', 'player.galaxy'), ('find_station_by_true_owner', '$X4LAN_F', 'player.galaxy')])
        # the relayed check: X4's own CheckObject for every object, one row when the company's count changes
        self.assertEqual((owned.get('instantiate'), owned.get('namespace')), ('true', 'this'))
        loop = owned.find('actions/do_all')
        self.assertEqual([(c.tag, c.get('name') or c.get('value')) for c in loop], [('set_value', '$Object'), ('do_if', unflown)])
        self.assertEqual([c.get('ref') for c in loop[1]], ['CheckObject'])
        self.assertEqual([e.get('ref') for e in owned.iter('include_actions')], ['X4LAN_FlownShips', 'X4LAN_UpkeepWords', 'CheckObject'])   # once a round
        rows = [e.get('text') for e in owned.iter('debug_text')]
        self.assertEqual(len(rows), 1)
        self.assertTrue(rows[0].startswith("'[X4LAN] COMPANY_UPKEEP slot=%s faction=%s player=%s objects=%s missions=%s"))


    def test_a_missions_text_is_put_into_this_pcs_language(self):
        # X4's own $ID: 'Acquire_Control_Entity ' + $ControlPost, the post's name as this PC shows it (ApplyTests)
        words = [c for c in diff_of(UPKEEP).iter('library') if c.get('name') == 'X4LAN_UpkeepWords'][0]
        gate = words.find('actions/do_if')
        self.assertEqual(gate.get('value'), '@global.$X4LAN_UpkeepWord != $X4LAN_Word')   # one comparison for an object, no walk
        puts = [(e.get('name'), e.get('exact')) for e in gate.iter('set_value')]
        for name in ('md.$ObjectUpkeepMissions.{$X4LAN_J}.{1}', '$X4LAN_M.$ID'):          # the list and the cue that looks itself up
            self.assertIn((name, '$X4LAN_Word'), puts)
        self.assertIn(('$X4LAN_Word', "'Acquire_Control_Entity ' + $X4LAN_M.$ControlPost"), puts)


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def patched(self, stock):
        root = ET.parse(Path(GAMEDATA) / 'base' / stock).getroot()
        patch = TARGETS[stock]
        gamestarts.apply_diff(root, ET.parse(patch).getroot(), patch.name)
        return root

    def test_upkeep(self):
        root = self.patched('md/upkeep_management.xml')
        refs = [e.get('ref') for e in root.iter('include_actions') if 'CheckObject' in (e.get('ref') or '')]
        self.assertEqual(sorted(refs), ['CheckObject', 'CheckObject', 'X4LAN_CheckObject', 'X4LAN_CheckObject'])
        names = [c.get('name') for c in root.find('cues')]
        self.assertEqual(names[-5:], ['X4LAN_CheckObject', 'X4LAN_UpkeepWords', 'X4LAN_FlownShips', 'X4LAN_UpkeepOwned', 'X4LAN_CheckOwned'])
        check = [c for c in root.find('cues') if c.get('name') == 'CheckObject'][0]
        self.assertIn('@$Object.isplayerowned', ET.tostring(check, encoding='unicode'))   # X4's own check, unchanged
        ids = [e.get('exact') for e in ET.parse(Path(GAMEDATA) / 'base/md/upkeep.xml').getroot().iter('set_value') if e.get('name') == '$ID']
        self.assertIn("'Acquire_Control_Entity ' + $ControlPost", ids)

if __name__ == '__main__':
    unittest.main()
