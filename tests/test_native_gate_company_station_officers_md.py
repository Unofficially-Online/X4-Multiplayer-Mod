"""A player's own company's stations get the defence officer and the engineer X4 gives every other owner's
(tools/dev/native_gate_player_identity.xml cue CompanyStationOfficers; bug-dockstore, 19 Dec 2026).

The owner's report (own companies, player 2): his own ships docked at his station, the host's ships and NPC traders took
their trade there, flew there and never got a pad, while every owner's ships docked at player 1's station. X4's dock
request lets a ship of another owner dock only when the station has a control entity at post 'defence'; the company
stations of his save had a manager and neither the defence officer nor the engineer (player 1's and every NPC station
read: all three).

Static checks of the cue. Nothing here runs X4: the live proof is a game on a test copy of such a save.
"""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
IDENTITY = ROOT / 'tools/dev/native_gate_player_identity.xml'
try:
    from lxml import etree
except ImportError:
    etree = None


def cue(name):
    found = etree.parse(str(IDENTITY)).getroot().xpath("//cue[@name='%s']" % name)
    assert len(found) == 1, (name, len(found))
    return found[0]


@unittest.skipIf(etree is None, 'needs lxml')
class CompanyStationOfficersTests(unittest.TestCase):
    def test_every_client_at_the_same_ticks_for_own_companies_only(self):
        c = cue('CompanyStationOfficers')
        self.assertEqual(c.get('instantiate'), 'true')
        self.assertTrue(c.get('checkinterval'))
        # the MD's own clock after the companies are known: no event of one client's UI
        self.assertEqual(c.xpath('conditions/*/@value'), ['State.$ready'])
        self.assertEqual(len(c.xpath('conditions/*')), 1)
        guard = c.xpath('actions/do_all/do_if')[0].get('value')
        self.assertIn('typeof $f == datatype.faction', guard)
        self.assertIn('$f.hasownaccount', guard)          # never coop: every player is `player` there
        self.assertEqual(c.xpath('actions/do_all/do_if/find_station/@owner'), ['$f'])

    def test_both_missing_posts_are_made_as_x4_makes_them(self):
        c = cue('CompanyStationOfficers')
        made = {e.get('post'): e for e in c.xpath('.//create_control_entity')}
        self.assertEqual(sorted(made), ['controlpost.defence', 'controlpost.engineer'])
        for post, e in made.items():
            self.assertEqual(e.get('object'), '$s')
            # computers belong to no faction: a lookup naming one (the company's or another) finds none
            select = e.xpath('select')
            self.assertEqual(len(select), 1)
            self.assertEqual(select[0].get('tags'), post + '.tag')
            self.assertIsNone(select[0].get('faction'))
            self.assertEqual(e.xpath('owner/@exact'), ['$s.owner'])
            flag = e.getparent().get('value')
            need = c.xpath(".//set_value[@name='%s']/@exact" % flag)
            self.assertEqual(len(need), 1, flag)
            self.assertIn('not @$s.controlentity.{%s}' % post, need[0])     # an existing officer stays
            self.assertIn('$s.canhavecontrolentity.{%s}' % post, need[0])

    def test_one_try_per_station_and_a_log_row_not_a_notice(self):
        c = cue('CompanyStationOfficers')
        text = etree.tostring(c, encoding='unicode')
        self.assertIn('State.$officerTries.{$s}', text)
        tries = c.xpath(".//set_value[@name='State.$officerTries.{$s}']")
        self.assertEqual(len(tries), 1)
        # the try is marked before the posts are made, inside the guard that a post is missing AND can be held
        guard = tries[0].getparent()
        self.assertIs(guard, c.xpath('.//create_control_entity')[0].getparent().getparent())
        self.assertIn('$needd or $neede', guard.get('value'))
        self.assertIn('not @State.$officerTries.{$s}', guard.get('value'))
        self.assertEqual(len(c.xpath('.//debug_text')), 1)
        self.assertIn('COMPANY_STATION_OFFICERS', c.xpath('.//debug_text/@text')[0])
        for banned in ('show_notification', 'show_help', 'raise_lua_event'):
            self.assertEqual(c.xpath('.//' + banned), [], banned)

    def test_the_cue_lies_apart_from_the_build_storage_cues(self):
        names = etree.parse(str(IDENTITY)).getroot().xpath('//cue/@name')
        self.assertLess(names.index('CompanyStationOfficers'), names.index('CompanyAccounts'))


if __name__ == '__main__':
    unittest.main()
