"""A player's own company's stations and build storages keep an account of their own (tools/dev/native_gate_player_identity.xml
cue CompanyAccounts; bug-budget, 19 Dec).

X4 makes a station's or a build storage's own account when its owner becomes its player faction (Container vfunc 718) and
points every other owner's at that faction's account. In own companies player 2..N's company x4lan_player<k> is not X4's
player faction there, so its station's budget and its construction budget were the company's account itself: the
station overview's, the station configuration's and the map's transfers moved money from the company to itself and
nothing changed (the owner's 0.27.2.1 game as player 2; action test 'budget', run bb1b: player 2's build storage read
the company's 3,942,085 Cr, every leg +0).

Static checks of the cue and of the test fixture that hid it (StationReady gave every owner's station an account).
Nothing here runs X4: the live proof is the action test 'budget' in own companies.
"""
from pathlib import Path
import unittest

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
try:
    from lxml import etree
except ImportError:
    etree = None
IDENTITY = DEV / 'native_gate_player_identity.xml'
REPLAY = DEV / 'native_gate_ui_replay.xml'


def cue(path, name):
    found = etree.parse(str(path)).getroot().xpath("//cue[@name='%s']" % name)
    assert len(found) == 1, (path.name, name, len(found))
    return found[0]


@unittest.skipIf(etree is None, 'needs lxml')
class CompanyAccountsTests(unittest.TestCase):
    def test_the_cue_runs_on_every_client_after_the_companies_are_known(self):
        c = cue(IDENTITY, 'CompanyAccounts')
        self.assertEqual(c.get('instantiate'), 'true')
        self.assertTrue(c.get('checkinterval'))
        self.assertEqual(c.xpath('conditions/*/@value'), ['State.$ready'])
        # no event of one client's UI: the MD's own clock, the same ticks on every client
        self.assertFalse(c.xpath('conditions/*[starts-with(local-name(), "event_")]'))

    def test_only_the_pool_companies_that_hold_an_account(self):
        c = cue(IDENTITY, 'CompanyAccounts')
        loop = c.xpath('actions/do_all')[0]
        self.assertEqual(loop.get('exact'), '16')
        self.assertEqual(loop.xpath('set_value[@name="$f"]/@exact'), ["@State.$byId.{'$x4lan_player' + $i}"])
        guard = loop.xpath('do_if')[0].get('value')
        self.assertIn('typeof $f == datatype.faction', guard)
        self.assertIn('$f.hasownaccount', guard)          # coop: no pool company holds one
        self.assertNotIn('faction.player', etree.tostring(c.xpath('actions')[0], encoding='unicode'))   # X4 gives player 1's itself

    def test_each_station_and_build_storage_without_its_own(self):
        c = cue(IDENTITY, 'CompanyAccounts')
        find = c.xpath('.//find_station')
        self.assertEqual(len(find), 1)
        self.assertEqual((find[0].get('owner'), find[0].get('multiple')), ('$f', 'true'))
        sets = {s.get('object'): s.getparent().get('value') for s in c.xpath('.//set_object_account')}
        self.assertEqual(sets, {'$s': 'not $s.hasownaccount',
                                '$s.buildstorage': '$s.buildstorage and not $s.buildstorage.hasownaccount'})
        # nothing else moves money or accounts here: the new account starts empty, as player 1's does
        for tag in ('transfer_money', 'reward_player', 'remove_object_account', 'share_object_account'):
            self.assertFalse(c.xpath('.//' + tag), tag)

    def test_the_station_fixture_gives_an_account_to_the_player_factions_only(self):
        c = cue(REPLAY, 'StationReady')
        sets = c.xpath('.//set_object_account')
        self.assertEqual(len(sets), 1)
        self.assertEqual(sets[0].getparent().get('value'), '$Owner == faction.player')


@unittest.skipIf(etree is None, 'needs lxml')
class CompanyStationSurplusTests(unittest.TestCase):
    """What player 2's station held above its limit stayed in it, player 1's went to player 1 at once (26 Dec, own companies,
    0.29.4: 500,000 Cr into each)."""

    def test_every_client_for_the_pool_companies_only(self):
        c = cue(IDENTITY, 'CompanyStationSurplus')
        self.assertEqual((c.get('instantiate'), c.xpath('conditions/*/@value')), ('true', ['State.$ready']))
        self.assertTrue(c.get('checkinterval'))
        guard = c.xpath('actions/do_all/do_if')[0].get('value')
        self.assertIn('typeof $f == datatype.faction', guard)
        self.assertIn('$f.hasownaccount', guard)          # coop: no pool company holds one
        self.assertNotIn('faction.player', etree.tostring(c.xpath('actions')[0], encoding='unicode'))   # X4 pays player 1 itself

    def test_the_stations_own_company_gets_it(self):
        c = cue(IDENTITY, 'CompanyStationSurplus')
        self.assertEqual([(f.get('owner'), f.get('multiple')) for f in c.xpath('.//find_station')], [('$f', 'true')])
        self.assertEqual([dict(p.attrib) for p in c.xpath('.//transfer_money')],
                         [{'from': '$s', 'to': '$f', 'amount': '$rest'}])

    def test_the_rule_is_x4s(self):
        c = cue(IDENTITY, 'CompanyStationSurplus')
        paid = c.xpath('.//transfer_money')[0].getparent()
        station = paid.getparent()
        self.assertEqual(paid.get('value'), '$had * 2 gt $need * 3 and $rest ge 1Cr')
        self.assertEqual(station.get('value'), '$s.isoperational and $s.hasownaccount and $s.maxbudget ge 0Cr and '
                                               '$s.money gt [$s.maxbudget, 100000Cr].max')
        # what production needs is asked only of a station that passed all else
        self.assertEqual([(v.get('name'), v.get('exact')) for v in station.findall('set_value')],
                         [('$need', '$s.productionmoney'), ('$had', '$s.money'),
                          ('$rest', '$had - [$s.minbudget, $need].max')])
        self.assertEqual(etree.tostring(c, encoding='unicode').count('productionmoney'), 1)

    def test_it_says_every_ten_minutes_that_it_stands(self):
        # by the game's time alone: no step of the session's start and no loading sets the mark, so a late guest's is the same
        c = cue(IDENTITY, 'CompanyStationSurplus')
        said = c.xpath('actions/do_if')[0]
        self.assertEqual(said.get('value'), 'not @State.$surplusSaid or player.age ge State.$surplusSaid + 10min')
        everywhere = etree.parse(str(IDENTITY)).xpath('//set_value[@name="State.$surplusSaid"]')
        self.assertEqual([v.get('exact') for v in everywhere], ['player.age'])
        self.assertEqual(everywhere[0].getparent().get('value'), said.get('value'))


@unittest.skipIf(etree is None, 'needs lxml')
class CompanyBuildManagersTests(unittest.TestCase):
    """The owner's station that took no plan (19 Dec, player 2, own companies): its build storage had no manager, so X4's
    build script never ran there (three test saves: player 1's storages 4 of 4 with a manager, player 2's 0 of 5)."""

    def test_every_client_for_each_companys_storage_without_a_manager(self):
        c = cue(IDENTITY, 'CompanyBuildManagers')
        self.assertEqual((c.get('instantiate'), c.xpath('conditions/*/@value')), ('true', ['State.$ready']))
        self.assertTrue(c.get('checkinterval'))
        self.assertIn('$f.hasownaccount', c.xpath('actions/do_all/do_if')[0].get('value'))
        guard = c.xpath('.//assign_control_entity')[0].getparent().get('value')
        self.assertIn('not @$b.controlentity.{controlpost.manager}', guard)
        self.assertIn('$b.owner == $f', guard)

    def test_the_manager_is_the_companys_and_takes_the_storages_post(self):
        c = cue(IDENTITY, 'CompanyBuildManagers')
        self.assertEqual(c.xpath('.//create_cue_actor/owner/@exact'), ['$f'])
        self.assertEqual(c.xpath('.//create_cue_actor/select/@tags'), ['controlpost.manager.tag'])
        post = c.xpath('.//assign_control_entity')[0]
        self.assertEqual((post.get('object'), post.get('post')), ('$b', 'controlpost.manager'))
        self.assertIsNone(post.get('init'))        # X4 starts the post's own script (build.buildstorage)

    def test_the_waiting_plans_are_dropped_never_carried_out(self):
        # main's ruling (19 Dec 13:09): the presses X4 never answered are attempts, not a decision (in the owner's save the
        # newest of 16 would have removed six built modules by itself): all dropped, the station keeps its present plan,
        # and the player's NEXT Confirm is taken by X4's script through the new manager
        c = cue(IDENTITY, 'CompanyBuildManagers')
        self.assertEqual(c.xpath('.//process_build'), [])
        drop = c.xpath('.//remove_build')
        self.assertEqual(len(drop), 1)
        self.assertEqual((drop[0].get('object'), drop[0].get('build')), ('$b', '$waiting.{$k}'))
        loop = drop[0].getparent()
        self.assertEqual((loop.tag, loop.get('exact'), loop.get('counter')), ('do_all', '$waiting.count', '$k'))
        # a copy of the queue taken before the drops, and only once the storage has its manager
        self.assertEqual(c.xpath('.//set_value[@name="$waiting"]/@exact'), ['$b.builds.queued'])
        self.assertIn('controlpost.manager', loop.getparent().get('value'))
        # only where a manager was missing: X4's script answers every plan of a staffed storage itself
        self.assertIs(loop.getparent().getparent(), c.xpath('.//assign_control_entity')[0].getparent())

    def test_one_row_with_the_count(self):
        c = cue(IDENTITY, 'CompanyBuildManagers')
        rows = c.xpath('.//debug_text/@text')
        self.assertEqual(len(rows), 1)
        for field in ('slot=', 'storage=', 'manager=', 'waiting=', 'dropped=', 'left=', 'planned='):
            self.assertIn(field, rows[0])


if __name__ == '__main__':
    unittest.main()
