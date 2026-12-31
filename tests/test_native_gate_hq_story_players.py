"""tools/dev/native_gate_hq_story_players.xml: the Terran way to the headquarters (one script per game, no offer to accept)
belongs to a player who was given it: at once when player 1 was not, else to who comes to the ship first. Read only: the
diff's form, that every slot 2..8 is asked in the same words and in slot order, that player 1's own arrival leaves the stock
story alone, that our step's name is the one the gate gives a whole story for, and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) its application to the stock
script and the names it reads there. Not evidence of the game's behaviour (a live run with player 2 at the ship is)."""
import os
import re
import sys
import unittest
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402
import native_gate_plot_copies as plot_copies  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
PATCH = DEV / 'native_gate_hq_story_players.xml'
TARGET = 'extensions/ego_dlc_terran/md/story_hq_discovery.xml'
OWNERS = 'engine/players/missions/mission_owners/types'
STEP = 'Ch1_Intro_At_Scientist'
GIVEN = 'Ch9_1_Conversation_HQ_Mission_Handover_Finished'
PIONEER = 'Ch3_Complete'
SLOTS = range(2, 9)


def reach(k):
    e = f'global.$X4LAN_Players.{{{k}}}'
    return (f'@{e}.exists and @{e}.sector.exists and {e}.sector == $ScientistShip.sector and '
            f'{e}.distanceto.{{$ScientistShip}} lt 3km')


def done(*steps):
    return ' or '.join(f'{s} == cuestate.{state}' for s in steps for state in ('complete', 'cancelled'))


def given(k):
    return (f'global.$X4LAN_Players.count ge {k} and not @md.$X4LAN_WayCopies.{{{k}}} and '
            f'({done(f"@md.Story_Yaki_P{k}.{GIVEN}.state", f"@md.GS_Terran2_P{k}.{PIONEER}.state")})')


# player 1 was given it only in a game of a Terran start: the plot before it ends with this one for such a start alone
FIRST_GIVEN = (f"@$HasCustomGamestartSkip or (if player.module == 'x4ep1_gamestart_terran2' "
               f"then ({done(f'@md.GS_Terran2.{PIONEER}.state')}) else (player.module == 'x4ep1_gamestart_terran1' and "
               f"({done(f'@md.Story_Yaki.{GIVEN}.state')})))")


class FormTests(unittest.TestCase):
    def setUp(self):
        self.diff = ET.parse(PATCH).getroot()
        self.add = self.diff.find('add')
        self.ask = self.diff.find("add/cue[@name='X4LAN_StoryAsk']")
        self.take = self.diff.find("add/cue[@name='X4LAN_StoryTake']")

    def test_it_is_the_stock_scripts_only_patch_and_adds_two_cues_of_ours(self):
        self.assertEqual(defaults.MD_PATCHES[TARGET], PATCH.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(PATCH.name), 1)
        # behind our cues: the last cue's note and the story's last line (test_native_gate_hq_usual_way.py)
        self.assertEqual((self.diff.tag, [e.tag for e in self.diff]), ('diff', ['replace', 'replace', 'add', 'add', 'replace']))
        self.assertEqual(self.add.get('sel'), "/mdscript/cues/cue[@name='Start']/cues")
        self.assertEqual([c.get('name') for c in self.add], ['X4LAN_StoryAsk', 'X4LAN_StoryTake'])

    def test_the_story_also_begins_by_our_own_signal_and_then_answers_with_the_friends_start(self):
        begins, variant = self.diff.findall('replace')[:2]
        self.assertEqual(begins.get('sel'), "/mdscript/cues/cue[@name='Start']/conditions")
        (either,) = begins.find('conditions')
        self.assertEqual((either.tag, [e.tag for e in either]), ('check_any', ['check_all', 'event_cue_signalled']))
        self.assertNotIn('cue', either[1].attrib)   # signalled by name: native_gate_session_start.py way_actions alone does it
        self.assertEqual(variant.get('sel'), "/mdscript/cues/cue[@name='Start']/actions/set_value[@name='$PioneerVariant']/@exact")
        self.assertIn('if @md.$X4LAN_TerranWay then md.$X4LAN_TerranWay else player.module', variant.text)
        self.assertIn("'md.$X4LAN_TerranWay'", (ROOT / 'tools/dev/native_gate_session_start.py').read_text(encoding='utf-8'))

    def test_the_steps_name_is_the_one_the_gate_gives_a_whole_story_for(self):
        name = self.take.get('name')
        self.assertLess(len(name), 16)
        self.assertIn(f'#define MPP_STORY_STEP "{name}"', (ROOT / f'src/native/{OWNERS}.h').read_text(encoding='utf-8'))
        self.assertIn(f'pub const STORY_STEP: &[u8] = b"{name}";',
                      (ROOT / f'src/native/rust/{OWNERS}.rs').read_text(encoding='utf-8'))
        # a cue that waits for a signal alone: only a player's relay fires it, inside that player's frame
        self.assertEqual([c.tag for c in self.take.find('conditions')], ['event_cue_signalled'])
        self.assertIsNone(self.take.get('instantiate'))

    def test_only_a_player_who_was_given_the_mission_and_only_while_the_first_step_waits(self):
        conditions = self.ask.find('conditions')
        self.assertEqual(self.ask.get('checkinterval'), '1s')
        self.assertEqual([c.tag for c in conditions], ['check_value'] * 4 + ['check_any'])
        values = [c.get('value') for c in conditions.findall('check_value')]
        self.assertEqual(values[0], 'global.$X4LAN_Players? and global.$X4LAN_Players.count gt 1')
        # in a story that is slot k's already this check runs as slot k: it asks no more
        self.assertEqual(values[1], 'player.entity == global.$X4LAN_Players.{1}')
        self.assertTrue(values[2].startswith(f'{STEP}.state == cuestate.waiting and @$ScientistShip.exists'))
        # with a company each players 2..N have a story of their own (native_gate_session_start.py way_actions): never this one
        self.assertTrue(values[3].startswith('not (global.$X4LAN_Companies? and ') and '@md.$X4LAN_WayStation.keys.count' in values[3])
        alone, both = conditions.find('check_any')
        for block, first, asked in ((alone, f'not ({FIRST_GIVEN})', [given(k) for k in SLOTS]),
                                    (both, f'not ({reach(1)})', [f'{given(k)} and {reach(k)}' for k in SLOTS])):
            self.assertEqual([c.tag for c in block], ['check_value', 'check_any'])
            self.assertEqual(block[0].get('value'), first)
            self.assertEqual([c.get('value') for c in block[1]], asked)
        # the copies of the story before it are the ones asked (native_gate_plot_copies.py)
        self.assertEqual(plot_copies.PLOTS['yaki']['script'], 'Story_Yaki')

    def test_the_lowest_slot_takes_it_through_its_own_relay(self):
        actions = self.ask.find('actions')
        self.assertEqual(actions.find("set_value[@name='$X4LAN_Both']").get('exact'), FIRST_GIVEN)
        picks = [e for e in actions.findall('do_if') if e.get('value') != '$X4LAN_Slot ge 2']
        self.assertEqual([e.get('value') for e in picks],
                         [f'$X4LAN_Slot == 0 and {given(k)} and (not $X4LAN_Both or ({reach(k)}))' for k in SLOTS])
        self.assertEqual([e.find('set_value').get('exact') for e in picks], [str(k) for k in SLOTS])
        go = actions.find("do_if[@value='$X4LAN_Slot ge 2']")
        self.assertEqual(go.find("set_value[@name='$X4LAN_Ask']").get('exact'),
                         '[global.$X4LAN_Players.{$X4LAN_Slot}, X4LAN_StoryTake, $ScientistShip, $X4LAN_Answer]')
        relays = [(e.get('value'), e.find('signal_cue_instantly')) for e in go if e.tag in ('do_if', 'do_elseif')]
        self.assertEqual([(v, s.get('cue'), s.get('param')) for v, s in relays],
                         [(f'$X4LAN_Slot == {k}', f'md.X4LAN_ApproachP{k}.Fire', '$X4LAN_Ask') for k in SLOTS])
        self.assertTrue(set(SLOTS) <= set(defaults.APPROACH_SLOTS))
        self.assertIn('[X4LAN] STORY_TAKEN story=Story_HQ_Discovery slot=%s', go.find('debug_text').get('text'))

    def test_a_refused_take_is_asked_again_and_never_by_resetting_itself(self):
        # a cue that reset itself in its own actions was checked again at once, without end (7 Dec)
        self.assertEqual(list(self.ask.find('actions').iter('reset_cue')), [])
        (again,) = self.ask.find('cues')
        self.assertEqual(again.find('delay').get('exact'), '10s')
        (guard,) = again.find('actions')
        self.assertEqual(guard.get('value'), f'{STEP}.state == cuestate.waiting')
        self.assertEqual([e.get('cue') for e in guard], ['X4LAN_StoryTake', 'X4LAN_StoryAsk'])


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def setUp(self):
        self.root = ET.parse(Path(GAMEDATA) / 'ego_dlc_terran/md/story_hq_discovery.xml').getroot()

    def test_it_adds_our_cues_last_and_changes_nothing_else(self):
        before = [ET.tostring(e) for e in self.root.find("cues/cue[@name='Start']/cues")]

        def tests(conditions):   # without the comments, which say nothing to X4
            return [(e.tag, sorted((n, v) for n, v in e.attrib.items() if n != 'comment')) for e in conditions]
        asked = tests(self.root.find("cues/cue[@name='Start']/conditions"))
        gamestarts.apply_diff(self.root, ET.parse(PATCH).getroot(), PATCH.name)
        after = [e for e in self.root.find("cues/cue[@name='Start']/cues") if e.tag == 'cue']
        self.assertEqual([e.get('name') for e in after[-2:]], ['X4LAN_StoryAsk', 'X4LAN_StoryTake'])
        self.assertEqual(len(self.root.find("cues/cue[@name='Start']/cues")), len(before) + 2)
        # X4's own conditions stand whole beside our signal
        kept = self.root.find("cues/cue[@name='Start']/conditions/check_any/check_all")
        self.assertEqual(tests(kept), asked)

    def test_the_names_it_reads_are_the_stocks_and_the_step_asks_the_same_question(self):
        start = self.root.find("cues/cue[@name='Start']")
        self.assertEqual(start.get('namespace'), 'this')
        steps = [e for e in self.root.iter('cue') if e.get('name') == STEP]
        self.assertEqual(len(steps), 1)
        self.assertIsNone(steps[0].get('instantiate'))
        asked = ' '.join(e.get('value') or '' for e in steps[0].find('conditions').iter())
        self.assertIn('$ScientistShip', asked)
        self.assertTrue(re.search(r'(lt|le) 3km', asked), asked)
        self.assertIn('$HasCustomGamestartSkip', [e.get('name') for e in self.root.iter('set_value')])
        yaki = ET.parse(Path(GAMEDATA) / 'ego_dlc_terran/md/story_yaki.xml').getroot()
        self.assertEqual(len([e for e in yaki.iter('cue') if e.get('name') == GIVEN]), 1)
        pioneer = ET.parse(Path(GAMEDATA) / 'ego_dlc_terran/md/gs_terran2.xml').getroot()
        (last,) = [e for e in pioneer.iter('cue') if e.get('name') == PIONEER]
        self.assertIn('md.Story_HQ_Discovery.Ch1_Intro', [e.get('cue') for e in last.iter('signal_cue')])


if __name__ == '__main__':
    unittest.main()
