"""Own companies: shipyard queue protection and equip-wait parity for player 2..N (issue #61).

In own-companies mode, player 2..N orders at a shipyard, wharf, or equipment dock are owned by x4lan_player<k>,
while aiscripts/build.shiptrader.xml and aiscripts/order.build.equip.xml run outside any player scope where
faction.player / isplayerowned match only player 1:
  - build.shiptrader.xml treated x4lan_player<k> builds as NPC builds: they did not set $haswaitingplayerbuild
    when waiting on wares, were pushed into $blockedbuilds behind waiting player-1 builds, could be deleted via
    <remove_build> on dock-relation failure (zero refund), and were cancelled via <abort_build> after the NPC
    timeout (40 min military / 60 min civilian; zero refund because Container::CancelBuildTask only refunds when
    build_task->faction == g_PlayerFaction).
  - order.build.equip.xml timed out queued/in-progress upgrades after 10-12 min (5-7 min in progress) when
    `not this.isplayerowned`, calling <remove_build> or <abort_build> without refund.

Offline static checks only: diff form, MD_PATCHES registration, synthetic tree application via
native_gate_gamestarts.apply_diff, and (when X4LAN_GAMEDATA is present) application against the read-only stock
scripts. Live X4 playtesting is still required to verify end-to-end shipyard behavior in-game.
"""
import os
from pathlib import Path
import sys
import unittest
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402

try:
    from lxml import etree
except ImportError:
    etree = None

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
SHIPTRADER_PATCH = DEV / 'native_gate_player_refit.xml'
EQUIP_PATCH = DEV / 'native_gate_player_equip_wait.xml'
POOL = '[' + ', '.join("'x4lan_player%d'" % i for i in range(1, 17)) + ']'
QUEUE_PREFIX = "/aiscript/attention/actions/do_if[@value='$builds.count and this.object.freebuildprocessor']/"

EXPECTED_QUEUE_REPLACES = [
    (
        QUEUE_PREFIX + "do_for_each[@name='$build']/do_if[@value='$build.faction == faction.player']/@value",
        "$build.faction == faction.player or @%s.indexof.{@$build.faction.id}" % POOL,
    ),
    (
        QUEUE_PREFIX + "do_for_each[@name='$build']/do_if[@value='$build.isshipbuild and $build.faction != faction.player and not this.object.hasrelation.dock.{$build.faction}']/@value",
        "$build.isshipbuild and $build.faction != faction.player and not @%s.indexof.{@$build.faction.id} and not this.object.hasrelation.dock.{$build.faction}" % POOL,
    ),
    (
        QUEUE_PREFIX + "do_for_each[@name='$build']/do_else/do_if[@value='$haswaitingplayerbuild and $build.faction != faction.player']/@value",
        "$haswaitingplayerbuild and $build.faction != faction.player and not @%s.indexof.{@$build.faction.id}" % POOL,
    ),
    (
        QUEUE_PREFIX + "do_for_each[@name='$loopbuild']/do_if[@value='$blockedbuilds.indexof.{$loopbuild}']/do_if[@value='$loopbuild.isshipbuild and $loopbuild.faction != faction.player']/@value",
        "$loopbuild.isshipbuild and $loopbuild.faction != faction.player and not @%s.indexof.{@$loopbuild.faction.id}" % POOL,
    ),
]

EXPECTED_EQUIP_SEL = "/aiscript/attention/actions/do_while[@value='$wait?']/do_if[@value='$wait?']/do_elseif[@value='$wait? and not this.isplayerowned']/@value"
EXPECTED_EQUIP_VAL = "$wait? and not this.isplayerowned and not @%s.indexof.{@this.ship.trueowner.id}" % POOL


def queue_diff():
    """Subset <diff> containing only the four shipyard queue-protection <replace> operations."""
    src = ET.parse(SHIPTRADER_PATCH).getroot()
    sub = ET.Element('diff')
    for op in src:
        if op.tag == 'replace' and op.get('sel', '').startswith(QUEUE_PREFIX):
            sub.append(op)
    return sub


class FormTests(unittest.TestCase):
    def test_both_patches_ship_in_md_patches(self):
        self.assertEqual(defaults.MD_PATCHES['aiscripts/build.shiptrader.xml'], SHIPTRADER_PATCH.name)
        self.assertEqual(defaults.MD_PATCHES['aiscripts/order.build.equip.xml'], EQUIP_PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(SHIPTRADER_PATCH.name), 1)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(EQUIP_PATCH.name), 1)

    def test_shipyard_queue_replaces_match_expected_selectors_and_expressions(self):
        diff = queue_diff()
        self.assertEqual([(e.get('sel'), e.text) for e in diff], EXPECTED_QUEUE_REPLACES)

    def test_equip_wait_patch_exempts_company_ships_from_timeout_abort(self):
        diff = ET.parse(EQUIP_PATCH).getroot()
        self.assertEqual(diff.tag, 'diff')
        ops = [e for e in diff if isinstance(e.tag, str)]
        self.assertEqual([(e.tag, e.get('sel'), e.text) for e in ops],
                         [('replace', EXPECTED_EQUIP_SEL, EXPECTED_EQUIP_VAL)])

    def test_apply_diff_against_synthetic_stock_skeletons(self):
        shiptrader = ET.fromstring("""<aiscript name="build.shiptrader">
          <attention min="unknown"><actions>
            <do_if value="$builds.count and this.object.freebuildprocessor">
              <do_for_each name="$build" in="$builds" counter="$i">
                <do_if value="$build.faction == faction.player">
                  <set_value name="$numplayerbuilds" operation="add"/>
                </do_if>
              </do_for_each>
              <do_for_each name="$build" in="$builds" counter="$i">
                <do_if value="$build.isshipbuild and $build.faction != faction.player and not this.object.hasrelation.dock.{$build.faction}">
                  <remove_build build="$build" object="this.object"/>
                </do_if>
                <do_else>
                  <do_if value="$haswaitingplayerbuild and $build.faction != faction.player">
                    <append_to_list name="$blockedbuilds" exact="$build"/>
                  </do_if>
                </do_else>
              </do_for_each>
              <do_for_each name="$loopbuild" in="$builds" counter="$i" reverse="true">
                <do_if value="$blockedbuilds.indexof.{$loopbuild}">
                  <do_if value="$loopbuild.isshipbuild and $loopbuild.faction != faction.player">
                    <abort_build build="$loopbuild" container="this.object"/>
                  </do_if>
                </do_if>
              </do_for_each>
            </do_if>
          </actions></attention>
        </aiscript>""")
        gamestarts.apply_diff(shiptrader, queue_diff(), SHIPTRADER_PATCH.name)
        values = [e.get('value') for e in shiptrader.iter('do_if')]
        for _, expected in EXPECTED_QUEUE_REPLACES:
            self.assertIn(expected, values)

        equip = ET.fromstring("""<aiscript name="order.build.equip">
          <attention min="unknown"><actions>
            <do_while value="$wait?">
              <do_if value="$wait?">
                <do_if value="$buildstarted?"/>
                <do_elseif value="$wait? and not this.isplayerowned">
                  <set_value name="$cleanupaction" exact="'remove_build'"/>
                </do_elseif>
              </do_if>
            </do_while>
          </actions></attention>
        </aiscript>""")
        gamestarts.apply_diff(equip, ET.parse(EQUIP_PATCH).getroot(), EQUIP_PATCH.name)
        branches = [e.get('value') for e in equip.iter('do_elseif')]
        self.assertEqual(branches, [EXPECTED_EQUIP_VAL])


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class StockApplyTests(unittest.TestCase):
    def test_shipyard_queue_diff_applies_to_stock_script(self):
        stock = Path(GAMEDATA) / 'base/aiscripts/build.shiptrader.xml'
        root = ET.parse(stock).getroot()
        gamestarts.apply_diff(root, queue_diff(), SHIPTRADER_PATCH.name)
        values = [e.get('value') for e in root.iter('do_if')]
        for _, expected in EXPECTED_QUEUE_REPLACES:
            self.assertEqual(values.count(expected), 1)
        if etree is not None:
            doc = etree.parse(str(stock))
            for op in etree.parse(str(SHIPTRADER_PATCH)).getroot():
                if isinstance(op.tag, str):
                    self.assertEqual(len(doc.xpath(op.get('sel'))), 1, op.get('sel'))

    def test_equip_wait_diff_applies_to_stock_script(self):
        stock = Path(GAMEDATA) / 'base/aiscripts/order.build.equip.xml'
        root = ET.parse(stock).getroot()
        gamestarts.apply_diff(root, ET.parse(EQUIP_PATCH).getroot(), EQUIP_PATCH.name)
        branches = [e.get('value') for e in root.iter('do_elseif') if e.get('value') == EXPECTED_EQUIP_VAL]
        self.assertEqual(len(branches), 1)


if __name__ == '__main__':
    unittest.main()
