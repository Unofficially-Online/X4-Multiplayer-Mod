"""X4 offers no mission, signal leak or black marketeer of its own on a player's station (27 Dec 2026): the players' companies
stand on X4's own four lists beside faction.player (tools/dev/native_gate_player_identity.xml, CompaniesHostNothing).
Red before: "No suitable NPCGenerator found with ... factions=faction.x4lan_player2" in seven games where player 2's company
had a station. Static checks; where X4's scripts are at hand each list is looked up there."""
from pathlib import Path
import os
import re
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
STOCK = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re')) / 'gamescripts/resolved/base/md'
LISTS = {'md.GenericMissions.Manager.$DefaultExcludedOfferFactions': 'genericmissions.xml',
         'md.Signal_Leaks.Manager.$ExcludedLeakFactions': 'signal_leaks.xml',
         'md.Signal_Leaks.Manager.$ExcludedMissionFactions': 'signal_leaks.xml',
         'md.NPC_ShadyGuy.GameStarted.$MatchOwnerList': 'npc_shadyguy.xml'}


class CompanyHostsTests(unittest.TestCase):
    def setUp(self):
        self.root = ET.parse(ROOT / 'tools/dev/native_gate_player_identity.xml').getroot()
        self.library, = [e for e in self.root.iter('library') if e.get('name') == 'CompaniesHostNothing']

    def test_every_company_goes_on_each_list_once(self):
        loop, = self.library.iter('do_all')
        self.assertEqual(loop.get('exact'), '16')
        self.assertIn("'$x4lan_player' + $i", loop.find('set_value').get('exact'))
        guard = loop.find('do_if')
        self.assertEqual(guard.get('value'), 'typeof $f == datatype.faction')
        done = {}
        for block in guard.findall('do_if'):
            add = block.find('append_to_list')
            done[add.get('name')] = block.get('value')
            self.assertEqual(add.get('exact'), '$f')
        self.assertEqual(set(done), set(LISTS))
        for name, value in done.items():
            self.assertEqual(value, 'typeof @%s == datatype.list and not %s.indexof.{$f}' % (name, name))

    def test_at_the_beginning_and_once_in_an_older_save(self):
        calls = [e for e in self.root.iter('include_actions') if e.get('ref') == 'CompaniesHostNothing']
        self.assertEqual(len(calls), 2)
        begin, = [e for e in self.root.iter('do_elseif') if e.get('value') == "$a.$step == 'begin'"]
        ready = begin.find('do_else')
        names = [(e.tag, e.get('name') or e.get('ref')) for e in ready]
        self.assertEqual(names, [('set_value', 'State.$ready'), ('include_actions', 'CompaniesHostNothing'), ('set_value', '$result')])
        once, = [c for c in self.root.iter('cue') if c.get('name') == 'CompaniesHostNothingOnce']
        self.assertIsNone(once.get('instantiate'))   # completes, and a save keeps it completed
        self.assertTrue(once.get('checkinterval'))
        self.assertEqual([c.get('value') for c in once.find('conditions')], ['State.$ready'])

    @unittest.skipUnless(STOCK.is_dir(), "X4's own scripts are not at hand")
    def test_they_are_x4s_lists_and_lead_with_the_player(self):
        for name, file in LISTS.items():
            text = (STOCK / file).read_text(encoding='utf-8')
            cue, variable = name.split('.')[2:]
            self.assertIn('<mdscript name="%s"' % name.split('.')[1], text)
            self.assertIn('<cue name="%s"' % cue, text)
            made = re.findall(r'<set_value name="%s" exact="\[(faction\.\w+)' % re.escape(variable), text)
            self.assertTrue(made and set(made) == {'faction.player'}, (name, made))
            self.assertRegex(text, r'owner="[\w.]*%s"|%s\.indexof' % ((re.escape(variable),) * 2))


if __name__ == '__main__':
    unittest.main()
