"""The stations a session's capture copied from a start for players 2..N get what X4 gives player 1's start stations
(tools/dev/native_gate_player_identity.xml cue StartCopyStations; copy audit, 19 Dec 2026).

The owner's save (own companies), read field by field: player 1's start stations (the factory and the HQ) carry a paid
build plot and a manager, a defence officer and an engineer; player 2's copies of the same start had a plot without any
payment and the manager alone. Without the payment the station's plan editor showed the plot as unpaid with its price and
a plot extension charged the whole plot again; a copy owned by X4's player (coop) is also reported by the police scan
as an unpaid plot. Coop copies are not looked at by CompanyStationOfficers (only the companies' stations), so this cue
also gives them the defence officer and engineer.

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
class StartCopyStationsTests(unittest.TestCase):
    def test_one_pass_per_save_on_the_md_clock_after_the_companies_are_known(self):
        c = cue('StartCopyStations')
        # not instantiated: it completes after its one pass, and a save keeps it completed (a continued session's
        # stations are healed by its first load); every client runs it at the same tick
        self.assertIsNone(c.get('instantiate'))
        self.assertTrue(c.get('checkinterval'))
        self.assertEqual(c.xpath('conditions/*/@value'), ['State.$ready'])
        self.assertEqual(len(c.xpath('conditions/*')), 1)

    def test_companies_and_in_coop_x4s_player(self):
        c = cue('StartCopyStations')
        loop = c.xpath('actions/do_all')[0]
        self.assertEqual(loop.get('exact'), '17')
        pick = loop.xpath("set_value[@name='$f']/@exact")[0]
        self.assertIn('faction.player', pick)
        self.assertIn("'$x4lan_player' + $i", pick)
        guard = loop.xpath('do_if')[0].get('value')
        self.assertIn('typeof $f == datatype.faction', guard)
        self.assertIn('$f.hasownaccount', guard)          # a pool faction only with own companies
        self.assertEqual(loop.xpath('do_if/find_station/@owner'), ['$f'])

    def test_only_the_captures_copies(self):
        c = cue('StartCopyStations')
        window = c.xpath('.//do_all/do_if/do_all/do_if')[0].get('value')
        # player 1's own start stations are made at spawn time 0 (X4's start); the capture's copies right after it; a
        # station a player places later (an unpaid plot is his choice) is never touched
        self.assertIn('$s.spawntime gt 0s', window)
        self.assertIn('$s.spawntime le 120s', window)

    def test_the_plot_is_paid_as_x4s_start_scripts_pay_it(self):
        c = cue('StartCopyStations')
        plot = c.xpath(".//set_value[@name='$plot']/@exact")[0]
        self.assertIn('$s.buildplot.exists', plot)
        self.assertIn('not $s.paidbuildplot.exists', plot)     # a paid plot (player 1's, an extension) stays
        made = c.xpath('.//set_build_plot')
        self.assertEqual(len(made), 1)
        self.assertEqual(made[0].get('object'), '$s')
        self.assertEqual(made[0].get('paid'), 'true')
        self.assertEqual([made[0].get(a) for a in 'xyz'], ['$s.buildplot.max.%s' % a for a in 'xyz'])
        self.assertIsNone(made[0].get('allowreduction'))
        self.assertEqual(made[0].getparent().get('value'), '$plot')

    def test_coop_copies_get_their_officers_companies_keep_their_own_cue(self):
        c = cue('StartCopyStations')
        made = {e.get('post'): e for e in c.xpath('.//create_control_entity')}
        self.assertEqual(sorted(made), ['controlpost.defence', 'controlpost.engineer'])
        for post, e in made.items():
            select = e.xpath('select')
            self.assertEqual(len(select), 1)
            self.assertEqual(select[0].get('tags'), post + '.tag')
            self.assertIsNone(select[0].get('faction'))
            self.assertEqual(e.xpath('owner/@exact'), ['$s.owner'])
            need = c.xpath(".//set_value[@name='%s']/@exact" % e.getparent().get('value'))[0]
            self.assertIn('$f == faction.player', need)        # companies: CompanyStationOfficers
            self.assertIn('not @$s.controlentity.{%s}' % post, need)
            self.assertIn('$s.canhavecontrolentity.{%s}' % post, need)

    def test_a_log_row_per_changed_station_and_no_notice(self):
        c = cue('StartCopyStations')
        rows = c.xpath('.//debug_text')
        self.assertEqual(len(rows), 1)
        self.assertIn('START_COPY_STATION', rows[0].get('text'))
        self.assertEqual(rows[0].getparent().get('value'), '$plot or $needd or $neede')
        for banned in ('show_notification', 'show_help', 'raise_lua_event', 'write_to_logbook', 'transfer_money', 'reward_player'):
            self.assertEqual(c.xpath('.//' + banned), [], banned)

    def test_the_cue_lies_between_the_officers_and_the_accounts(self):
        names = etree.parse(str(IDENTITY)).getroot().xpath('//cue/@name')
        self.assertEqual(names.index('StartCopyStations'), names.index('CompanyStationOfficers') + 1)
        self.assertLess(names.index('StartCopyStations'), names.index('CompanyAccounts'))


if __name__ == '__main__':
    unittest.main()
