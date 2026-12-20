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


if __name__ == '__main__':
    unittest.main()
