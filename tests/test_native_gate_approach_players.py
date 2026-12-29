"""tools/dev/native_gate_approach_players.xml and md/x4lan_approach_p<k>.xml: the approach steps of the world (the DLC
preludes' gate scenes, begun at the game's start on player 1's object) count every player, the success then player k's.
Read only: the diff's form, the relays' form, the probe's naming, and with X4LAN_GAMEDATA (the unpacked game data of X4
9.00) its application to the stock md/lib_generic.xml and the steps it names in the stock scripts. Not evidence of the
game's own behaviour (a live run with player 2 alone at a prelude gate is)."""
import os
import re
import sys
import tempfile
import unittest
from native_text import code, module  # noqa: E402
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
ENGINE = ROOT / 'src/native/engine'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
PATCH = DEV / 'native_gate_approach_players.xml'
HANDLER = "/mdscript/cues/library[@name='ApproachObject_Handler']/cues"
# (file, step name, parent cue name or None): the world's approach steps the patch names
STEPS = (('ego_dlc_terran/md/setup_dlc_terran.xml', 'Terran_Prelude_Player_Approach_Ref', None),
         ('ego_dlc_boron/md/setup_dlc_boron.xml', 'Boron_Prelude_Player_Approach_Ref', None),
         ('ego_dlc_split/md/setup_dlc_split.xml', 'Player_Approach_Gate_Ref', 'Gate_Approach_Handler'),
         ('ego_dlc_terran/md/story_terran_prelude.xml', 'Prelude_Approach_MarsAccelerator_Ref', None),
         ('ego_dlc_boron/md/story_boron_prelude.xml', 'Prelude_Boron_Approach_Gate_Ref', None),
         ('ego_dlc_boron/md/story_boron_prelude.xml', 'Prelude_Boron_Approach_TradeGate_Ref', None),
         ('ego_dlc_pirate/md/story_pirate_prelude.xml', 'Prelude_Scavenger_Approach_Gate_Ref', None),
         ('ego_dlc_pirate/md/story_pirate_prelude.xml', 'Prelude_Approach_Vegas_Ref', None))


class FormTests(unittest.TestCase):
    def setUp(self):
        self.diff = ET.parse(PATCH).getroot()
        self.cue = self.diff.find('add').find("cue[@name='X4LAN_AnyPlayer']")

    def test_it_is_the_stock_librarys_only_patch(self):
        self.assertEqual(defaults.MD_PATCHES['md/lib_generic.xml'], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)
        self.assertEqual(self.diff.tag, 'diff')
        # one cue added, and one check of ours first in each stock success check; nothing of the stock's changed or removed
        self.assertEqual([e.tag for e in self.diff], ['add'] * 3)
        self.assertEqual(self.diff[0].get('sel'), HANDLER)
        self.assertTrue(all(e.get('pos') == 'prepend' and e.get('sel').endswith('/conditions') for e in self.diff[1:]))
        self.assertEqual([c.tag for c in self.diff[0]], ['cue'])

    def test_only_the_worlds_named_steps_on_player_1s_object(self):
        checks = [c.get('value') for c in self.cue.find('conditions').findall('check_value')]
        self.assertEqual([c.tag for c in self.cue.find('conditions')], ['check_value'] * 3 + ['check_any'])
        self.assertEqual(len(checks), 3)
        self.assertIn('not $Invert and global.$X4LAN_Players? and global.$X4LAN_Players.count gt 1', checks[0])
        names = re.findall(r"ApproachObject_Handler\.name == '(\w+)'", checks[1])
        self.assertEqual(sorted(names), sorted(name for _, name, _ in STEPS))
        self.assertIn("@ApproachObject_Handler.parent.name == 'Gate_Approach_Handler'", checks[1])   # story_split has a mission step of that name
        self.assertEqual(checks[2], '$ApproachObject == global.$X4LAN_Players.{1}')
        self.assertEqual(self.cue.get('checkinterval'), '1s')
        # an instance per passing check, as the stock check's: a cue that reset itself in its actions was checked again at
        # once, in the same update, without end (both clients hung at the load, 7 Dec)
        self.assertEqual(self.cue.get('instantiate'), 'true')
        self.assertEqual([e for e in self.cue.iter('reset_cue')], [])

    def test_an_instance_only_while_a_player_is_within_reach(self):
        """9 Dec (ids-1): every instance takes a shared runtime ID, which a session has only so many of; the check made one
        every second for every pending world step whether anyone was near or not (about 1 % of a busy session's IDs). A
        player within reach, any slot, is now a condition: the same reach test as the actions', slot by slot."""
        any_ = self.cue.find('conditions').find('check_any')
        checks = [' '.join(c.get('value').split()) for c in any_]
        self.assertEqual([c.tag for c in any_], ['check_value'] * 8)
        for k, check in enumerate(checks, 1):
            e = f'global.$X4LAN_Players.{{{k}}}'
            want = ('' if k == 1 else f'global.$X4LAN_Players.count ge {k} and ') + (
                f'@{e}.exists and @{e}.sector.exists and {e}.sector == $ApproachTarget.sector and '
                f'(if $ApproachOffset then {e}.distanceto.[$ApproachTarget, $ApproachOffset] else {e}.distanceto.{{$ApproachTarget}}) '
                f'le $ApproachDistance')
            self.assertEqual(check, want)
        # the actions' own test is the same one (they pick the lowest slot within reach)
        loop = ET.tostring(self.cue.find('actions').find('do_all'), encoding='unicode')
        self.assertIn('@$X4LAN_E.exists and @$X4LAN_E.sector.exists and $X4LAN_E.sector == $ApproachTarget.sector', loop)
        self.assertIn('$X4LAN_E.distanceto.[$ApproachTarget, $ApproachOffset] else $X4LAN_E.distanceto.{$ApproachTarget}) le $ApproachDistance', loop)

    def test_the_lowest_slot_within_reach_player_1_too(self):
        actions = self.cue.find('actions')
        loop = actions.find('do_all')
        self.assertEqual(loop.get('exact'), 'global.$X4LAN_Players.count')   # slot order, player 1 first
        text = ET.tostring(loop, encoding='unicode')
        self.assertIn('$X4LAN_Slot == 0', text)                                # the first one within reach: the lowest slot
        self.assertIn('$X4LAN_E.sector == $ApproachTarget.sector', text)
        self.assertIn('$X4LAN_E.distanceto.[$ApproachTarget, $ApproachOffset]', text)
        self.assertIn('$X4LAN_E.distanceto.{$ApproachTarget}', text)
        fire = actions.find("do_if[@value='$X4LAN_Slot ge 1']")                # player 1 within reach: its own relay (its scene is its own)
        relays = [e.find('signal_cue_instantly').get('cue') for e in fire if e.tag in ('do_if', 'do_elseif')]
        self.assertEqual(relays, [f'md.X4LAN_ApproachP{k}.Fire' for k in range(1, 9)])
        self.assertTrue(all(e.find('signal_cue_instantly').get('param') == '$X4LAN_Ask' for e in fire if e.tag in ('do_if', 'do_elseif')))
        ask = fire.find("set_value[@name='$X4LAN_Ask']").get('exact')
        self.assertEqual(ask, '[global.$X4LAN_Players.{$X4LAN_Slot}, $SuccessSignalCue, $ApproachTarget, $X4LAN_Answer]')
        cancel = actions.find("do_if[@value='@$X4LAN_Done and $CancelOnSuccess']")
        self.assertEqual(cancel.find('cancel_cue').get('cue'), 'ApproachObject_Handler')
        self.assertIsNone(actions.find('do_else'))

    def test_each_relay_is_its_players_and_answers_the_handler(self):
        self.assertEqual(defaults.APPROACH_SLOTS, tuple(range(1, 9)))
        for k in defaults.APPROACH_SLOTS:
            md = ET.fromstring(defaults.approach_slot_md(k))
            self.assertEqual(md.get('name'), f'X4LAN_ApproachP{k}')
            fire = md.find("cues/cue[@name='Fire']")
            self.assertEqual(fire.get('instantiate'), 'true')
            guard = fire.find('actions/do_if')
            self.assertIn(f'@global.$X4LAN_Players.{{{k}}} == player.entity and event.param.{{1}} == player.entity', guard.get('value'))
            self.assertEqual([e.tag for e in guard], ['debug_text', 'set_value', 'signal_cue_instantly'])
            self.assertEqual(guard.find('set_value').get('name'), 'event.param.{4}.$done')
            self.assertEqual((guard.find('signal_cue_instantly').get('cue'), guard.find('signal_cue_instantly').get('param')),
                             ('event.param.{2}', 'event.param.{3}'))
        with tempfile.TemporaryDirectory() as tmp:
            defaults.ship_md(Path(tmp))
            self.assertEqual(sorted(p.name for p in (Path(tmp) / 'md').glob('x4lan_approach_p*.xml')),
                             sorted(f'x4lan_approach_p{k}.xml' for k in range(1, 9)))
            self.assertTrue((Path(tmp) / 'md/lib_generic.xml').is_file())

    def test_the_stock_success_checks_leave_those_steps_to_the_players_check(self):
        # the same three conditions as X4LAN_AnyPlayer's, negated, first in both stock success checks: a named shared step
        # fires through the players' check alone while the players are named (player 1's success too); any other step,
        # an inverted one, or a game without the players named runs the stock check as before
        root = ET.parse(DEV / 'native_gate_approach_players.xml').getroot()
        adds = root.findall('add')
        mine = [c.get('value') for c in self.cue.find('conditions').findall('check_value')]
        want = 'not (' + ' and '.join('(' + v.strip() + ')' for v in mine) + ')'
        for name, parent in (('ApproachObject_Success_V4', 'Approach_ObjectPriorityDefault'),
                             ('ApproachObject_Success_HighPriority', 'Approach_ObjectPriorityHighPriority')):
            add = next(a for a in adds if f"cue[@name='{name}']" in a.get('sel'))
            self.assertIn(f"cue[@name='{parent}']/cues/cue[@name='{name}']/conditions", add.get('sel'))
            self.assertEqual(add.get('pos'), 'prepend')
            self.assertEqual([e.tag for e in add], ['check_value'])
            self.assertEqual(' '.join(add[0].get('value').split()), ' '.join(want.split()))

    def test_the_probe_names_each_relay_for_its_slot_as_a_tree_before_the_first_tick(self):
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        at = probe.index("gate.mpp_first('X4LAN_ApproachP'..k,k,1)")
        block = probe[probe.rindex('if cfg.native_gate_missions_per_player==true and gate.mpp_first then', 0, at):at]
        self.assertIn('for k=1,8 do', block)
        self.assertLess(at, probe.index("log('MPP_SCHED sites="))

    def test_the_gate_holds_every_name_and_the_tree_flag(self):
        text = module(ENGINE / 'players/missions/mission_owners.h')
        first = int(re.search(r'#define MPP_FIRST (\d+)u', text).group(1))
        self.assertGreaterEqual(first, 2 * 8 + len(defaults.COVER_SLOTS) + len(defaults.SLOT_RELAYS) + 8 + len(defaults.APPROACH_SLOTS))
        gate = module(ENGINE / 'core/gate.c', lua=True)
        self.assertIn(code('mpp_first_add_slot_tree(script,k,isfinite(tree) && tree==1.0)'), code(gate))


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def test_it_applies_to_the_stock_library(self):
        root = ET.parse(Path(GAMEDATA) / 'base/md/lib_generic.xml').getroot()
        gamestarts.apply_diff(root, ET.parse(PATCH).getroot(), PATCH.name)
        handler = root.find(".//library[@name='ApproachObject_Handler']")
        self.assertEqual([c.get('name') for c in handler.find('cues')],
                         ['ApproachObject_Failed', 'Approach_ObjectPriorityDefault', 'Approach_ObjectPriorityHighPriority',
                          'ApproachObject_Activate_Trigger', 'X4LAN_AnyPlayer'])   # the fourth: X4's deprecated one
        for name in ('ApproachObject_Success_V4', 'ApproachObject_Success_HighPriority'):   # our check first, the stock's after it
            conditions = handler.find(f".//cue[@name='{name}']/conditions")
            self.assertEqual([e.tag for e in conditions], ['check_value', 'check_all'])
            self.assertTrue(conditions[0].get('value').startswith('not ((not $Invert'))
        params = [p.get('name') for p in handler.find('params')]
        for name in ('ApproachObject', 'ApproachTarget', 'ApproachDistance', 'ApproachOffset', 'SuccessSignalCue', 'Invert', 'CancelOnSuccess'):
            self.assertIn(name, params)

    def test_every_named_step_is_a_world_step_on_the_default_object(self):
        for file, name, parent in STEPS:
            root = ET.parse(Path(GAMEDATA) / file).getroot()
            found = [c for c in root.iter('cue') if c.get('name') == name and c.get('ref') == 'md.LIB_Generic.ApproachObject_Handler']
            if parent:
                found = [c for p in root.iter('cue') if p.get('name') == parent for c in p.iter('cue') if c in found]
            self.assertEqual(len(found), 1, (file, name))
            params = {p.get('name'): p.get('value') for p in found[0].findall('param')}
            self.assertNotIn('ApproachObject', params, (file, name))                 # the default: player.entity at its begin
            self.assertNotEqual(params.get('Invert'), 'true', (file, name))
            self.assertIn('SuccessSignalCue', params, (file, name))
            # no mission of the step's own script makes it: a scene of the world, not a player's mission step
            text = ET.tostring(found[0], encoding='unicode')
            self.assertNotIn('create_mission', text)


if __name__ == '__main__':
    unittest.main()
