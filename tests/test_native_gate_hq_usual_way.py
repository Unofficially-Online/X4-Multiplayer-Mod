"""Who goes on behind the last chapter of the Terran story (tools/dev/native_gate_hq_usual_way.xml and the last two changes of
native_gate_hq_story_players.xml): the player who flew it, whom X4's usual headquarters script is given before its own phase
begins. Read only: the diffs' form, that player 1 and a player alone keep X4's own line, that every slot 2..8 is asked through
its own relay, that the step's name is the one the gate gives a whole story for, that X4's phase begins once whatever happens,
and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) the application to the stock scripts. Not evidence of the game's
behaviour (the live games are)."""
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

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
USUAL = DEV / 'native_gate_hq_usual_way.xml'
TERRAN = DEV / 'native_gate_hq_story_players.xml'
TARGET = 'md/x4ep1_mentor_subscription.xml'
OWNERS = 'engine/players/missions/mission_owners/types'
PLOT = 'md.X4Ep1_Mentor_Subscriptions'
OWN_COMPANIES = 'global.$X4LAN_Companies? and global.$X4LAN_Companies.keys.count gt 0'
SLOTS = range(2, 9)
OWN_COMPANY = "@global.$X4LAN_Companies.{'$' + $X4LAN_EarsCompany.id} == true"
PLAYER_OBJECT = re.compile(r'(?<![A-Za-z0-9_$.])player\.(entity|ship|occupiedship|controlled|computer|primaryship)(?![A-Za-z0-9_])')


def cue(root, name):
    (one,) = [c for c in root.iter('cue') if c.get('name') == name]
    return one


class SignalTests(unittest.TestCase):
    def test_no_script_of_ours_gives_a_value_to_the_signal_that_carries_none(self):
        # X4 drops it without a word (md.xsd: signal_cue has cue and check, signal_cue_instantly has param too): the last
        # chapter's station stayed with the Pioneers that way (md-0295za-oberth-13s)
        files = [p for kind in ('*.xml', '*.py', '*.lua') for p in DEV.rglob(kind)]
        self.assertIn(USUAL, files)
        lost = [f'{p.name}: {hit}' for p in files
                for hit in re.findall(r'<signal_cue\s[^>]*\bparam\d?\s*=[^>]*>', p.read_text(encoding='utf-8', errors='replace'))]
        self.assertEqual(lost, [])


OURS = ['X4LAN_PassKeep', 'X4LAN_StoryTake', 'X4LAN_HandOverLate', 'X4LAN_Sleep', 'X4LAN_Arrival', 'X4LAN_HolderTold', 'X4LAN_Ears',
        'X4LAN_EarsJoin', 'X4LAN_OwnStation']   # the middle three: test_two_headquarters.py
OWN_ROOM = f'not {PLOT}.Start.$X4LAN_Copies? or (@{PLOT}.Start.$HQ.exists and @event.param.container == {PLOT}.Start.$HQ)'   # what a research is asked in two stations
OFFICE = "/mdscript/cues/cue[@name='Start']/cues/cue[@name='Manage_PlayerOffice_Room']/actions/create_dynamic_interior"


class UsualWayTests(unittest.TestCase):
    def setUp(self):
        self.diff = ET.parse(USUAL).getroot()

    def test_it_is_the_stock_scripts_only_patch_and_adds_cues_and_one_condition(self):
        self.assertEqual(defaults.MD_PATCHES[TARGET], USUAL.name)
        self.assertEqual(list(defaults.MD_PATCHES.values()).count(USUAL.name), 1)
        # and one condition more at X4's own check 'the player is in a ship': behind a Resync it waits for the flyer
        ship = ('Start', 'Phase_Terranborn', 'Phase_Terranborn_Intro_Conv_Start',
                'Phase_Terranborn_Ownership_Speak_2', 'Phase_Terranborn_On_Ship')
        path = '/mdscript' + ''.join(f"/cues/cue[@name='{name}']" for name in ship) + '/conditions'
        rooms = [e for e in self.diff if len(e) == 1 and e[0].get('value') == OWN_ROOM]   # two stations: test_two_headquarters.py
        self.assertEqual(len(rooms), 17)
        self.assertEqual([(e.tag, e.get('sel'), e.get('pos')) for e in self.diff if e not in rooms],
                         [('add', "/mdscript/cues/cue[@name='Start']/cues", None), ('add', OFFICE, None), ('add', path, None)])
        self.assertEqual([(e.tag, e.attrib) for e in self.diff[-1]], [('check_value', {'value': (
            'not $X4LAN_HolderSlot? or not (global.$X4LAN_Companies? and global.$X4LAN_Companies.keys.count gt 0) '
            'or global.$X4LAN_PlayerSlots? or player.entity == @global.$X4LAN_Players.{$X4LAN_HolderSlot}')})])
        self.assertEqual([c.get('name') for c in self.diff[0]], OURS)

    def test_as_long_as_the_script_is_somebody_elses_the_flyers_own_relay_is_asked(self):
        keep = cue(self.diff, 'X4LAN_PassKeep')
        self.assertEqual(keep.get('checkinterval'), '1s')
        first, second = [c.get('value') for c in keep.find('conditions')]
        # no note, no question: every game without this ending, and player 1's own
        self.assertTrue(first.startswith('$X4LAN_HolderSlot? and global.$X4LAN_Players? and '))
        self.assertEqual(second, '@global.$X4LAN_Players.{$X4LAN_HolderSlot}.exists and '
                                 'player.entity != global.$X4LAN_Players.{$X4LAN_HolderSlot}')
        actions = keep.find('actions')
        self.assertEqual(actions.find("set_value[@name='$X4LAN_Ask']").get('exact'),
                         '[global.$X4LAN_Players.{$X4LAN_HolderSlot}, X4LAN_StoryTake, @$HQ, $X4LAN_Answer]')
        go = [(e.get('value'), e.find('signal_cue_instantly')) for e in actions if e.tag in ('do_if', 'do_elseif')]
        self.assertEqual([(v, s.get('cue'), s.get('param')) for v, s in go],
                         [(f'$X4LAN_HolderSlot == {k}', f'md.X4LAN_ApproachP{k}.Fire', '$X4LAN_Ask') for k in SLOTS])
        self.assertTrue(set(SLOTS) <= set(defaults.APPROACH_SLOTS))
        # it does not reset itself in its own actions (checked again at once, without end, 7 Dec)
        self.assertEqual(list(actions.iter('reset_cue')), [])
        again = cue(keep, 'X4LAN_PassKeep_Again')
        self.assertEqual(again.find('delay').get('exact'), '3s')
        self.assertEqual([e.get('cue') for e in again.find('actions')], ['X4LAN_StoryTake', 'X4LAN_PassKeep'])

    def test_the_steps_name_is_the_one_the_gate_gives_a_whole_story_for(self):
        take = cue(self.diff, 'X4LAN_StoryTake')
        self.assertEqual([c.tag for c in take.find('conditions')], ['event_cue_signalled'])
        self.assertIn(f'#define MPP_STORY_STEP "{take.get("name")}"', (ROOT / f'src/native/{OWNERS}.h').read_text(encoding='utf-8'))
        self.assertIn(f'pub const STORY_STEP: &[u8] = b"{take.get("name")}";',
                      (ROOT / f'src/native/rust/{OWNERS}.rs').read_text(encoding='utf-8'))

    def test_x4s_phase_begins_once_as_the_flyer_or_late_as_it_always_did(self):
        over, late = cue(self.diff, 'X4LAN_HandOver'), cue(self.diff, 'X4LAN_HandOverLate')
        self.assertEqual(over.find('conditions')[0].get('value'),
                         '$X4LAN_Handover? and $X4LAN_HolderSlot? and player.entity == @global.$X4LAN_Players.{$X4LAN_HolderSlot}')
        self.assertIn(over, list(cue(self.diff, 'X4LAN_StoryTake').iter('cue')))
        self.assertNotIn(late, list(cue(self.diff, 'X4LAN_StoryTake').iter('cue')))   # it needs nothing from the step
        self.assertEqual(late.find('conditions')[0].get('value'),
                         '$X4LAN_Handover? and $X4LAN_HandoverTime? and player.age gt $X4LAN_HandoverTime + 30s')
        for one in (over, late):
            # both hear the same note and take it away in the same frame: never two talks
            self.assertEqual([(e.get('cue'), e.get('param')) for e in one.iter('signal_cue_instantly')], [('Phase_Terranborn', '$X4LAN_Handover')])
            self.assertIn('$X4LAN_Handover', [e.get('name') for e in one.find('actions').findall('remove_value')])
        # behind the late one the script is asked for no more
        self.assertIn('$X4LAN_HolderSlot', [e.get('name') for e in late.find('actions').findall('remove_value')])


    def test_with_a_company_each_the_ships_check_waits_for_the_flyer(self):
        # behind a load the script is nobody's for some steps and player 1 may sit in a ship: the station would be theirs for good
        ship = self.diff[-1]
        self.assertTrue(ship.get('sel').endswith("/cue[@name='Phase_Terranborn_On_Ship']/conditions"))
        (check,) = ship
        self.assertEqual(check.get('value').split(' or '),
                         ['not $X4LAN_HolderSlot?', f'not ({OWN_COMPANIES})', 'global.$X4LAN_PlayerSlots?',
                          'player.entity == @global.$X4LAN_Players.{$X4LAN_HolderSlot}'])


def renewed(root, name):
    """The steps the cue `name` makes wait again: (what the player does, what the player is told about a research)."""
    actions = cue(root, name).find('actions')
    own = actions.find('do_if[@value="' + OWN_COMPANY + '"]')
    return [[e.find('reset_cue').get('cue') for e in part.findall('do_if') if e.find('reset_cue') is not None] for part in (actions, own)]


class Player:
    """A player's object and its own variables."""
    def __init__(self):
        self.vars = {}


class Ears:
    """X4LAN_Ears played from the file's own text: the third question and the lines that write the note. Small on purpose: only the
    words these lines use, and one it does not know stops the test."""
    WORDS = ((r"'%s/%s'\.\[([^,]+), player\.age\]", r"note(\1, age)"),
             (r'(global\.\$X4LAN_Players|event\.param2)\.indexof\.\{player\.entity\}', 'place'),
             (r'global\.\$X4LAN_Players\.\{1\}', 'first'),
             (r'player\.entity\.\$(\w+)\?', r"('\1' in entity.vars)"), (r'player\.entity\.\$(\w+)', r"entity.vars['\1']"),
             (r'player\.entity', 'entity'),
             (r'@\$(\w+)\.exists', r"(script.get('\1') is not None)"), (r'@\$(\w+)', r"script.get('\1')"),
             (r'\$(\w+)\?', r"('\1' in script)"), (r'\$(\w+)', r"script['\1']"),
             (r'\bif (.+?) then (.+?) else ([^()]+|\(.+\))', r'((\2) if (\1) else (\3))'))

    def __init__(self, diff, own, world=None):
        ears = cue(diff, 'X4LAN_Ears')
        self.ask = ears.find('conditions')[2].get('value')
        writes = list(ears.find('actions'))
        self.notes = writes[:[e.get('name') for e in writes].index('$X4LAN_EarsCount')]
        joins = list(cue(diff, 'X4LAN_EarsJoin').find('actions'))
        self.joins = joins[:[e.get('name') for e in joins].index('$X4LAN_EarsCount')]
        self.count = sum(map(len, renewed(diff, 'X4LAN_Ears')[:2 if own else 1]))
        self.world = world or {'players': [Player() for _ in range(8)], 'age': 40.0}
        self.script, self.holder = {}, 1

    def value(self, text):
        for word, python in self.WORDS:
            text = re.sub(word, python, text)
        players = self.world['players']
        return eval(text, {'__builtins__': {}}, {'entity': players[self.holder - 1], 'first': players[0], 'place': self.holder,
                                                 'script': self.script, 'age': self.world['age'], 'note': '{}/{}'.format})

    def run(self, lines):
        done = False
        for line in lines:
            if line.tag in ('do_if', 'do_else'):
                done = not done if line.tag == 'do_else' else bool(self.value(line.get('value')))
                if done:
                    self.run(line)
            elif line.tag == 'remove_value':
                del self.script[line.get('name')[1:]]
            else:
                own = line.get('name').startswith('player.entity.')
                into = self.world['players'][self.holder - 1].vars if own else self.script
                into[line.get('name').rsplit('$', 1)[1]] = self.value(line.get('exact'))

    def seconds(self, n):
        """The question once a second; the renewed steps of every time it said yes."""
        rows = []
        for _ in range(n):
            self.world['age'] += 1
            if self.value(self.ask):
                self.run(self.notes)
                rows.append(self.count)
        return rows

    def load(self):
        """Players 2..8's objects are left out of the save and made anew; then our step repairs every name a script kept."""
        self.world['players'][1:] = [Player() for _ in range(7)]
        self.world['age'] += 2.2
        self.repaired()

    def repaired(self):
        for name, held in self.script.items():
            if isinstance(held, Player):
                self.script[name] = self.world['players'][self.holder - 1]

    def join(self):
        self.run(self.joins)


class EarsTests(unittest.TestCase):
    """X4 ties a waiting step 'the player does X' to who is the player when it begins to wait; a load begins all of them as player 1."""
    def setUp(self):
        self.diff = ET.parse(USUAL).getroot()

    def test_the_steps_wait_again_once_whenever_the_script_runs_as_another_player(self):
        ears = cue(self.diff, 'X4LAN_Ears')
        self.assertEqual([c.get('value') for c in ears.find('conditions')], [
            'global.$X4LAN_Players? and global.$X4LAN_Players.count gt 1',
            'player.entity.exists and global.$X4LAN_Players.indexof.{player.entity} gt 0',
            # player 1: only behind another player; the others: no word on their object (new, or behind a load), or another's
            'if player.entity == global.$X4LAN_Players.{1} then $X4LAN_EarsKey? else '
            '(not player.entity.$X4LAN_EarsKey? or @$X4LAN_EarsKey != player.entity.$X4LAN_EarsKey)'])
        # no note names a player's object: our own repair gives such a name the new object behind a load
        for name in ('X4LAN_Ears', 'X4LAN_EarsJoin'):
            self.assertNotIn('player.entity', [e.get('exact') for e in cue(self.diff, name).find('actions').iter('set_value')])

    def test_behind_every_load_the_steps_of_players_2_to_8_are_made_again(self):
        # in the game's order: the load, the names, OUR step that gives every name kept in a script the new object, the question
        does, told = map(len, renewed(self.diff, 'X4LAN_Ears'))
        for own, count in ((False, does), (True, does + told)):
            for holder in SLOTS:
                game = Ears(self.diff, own)
                self.assertEqual(game.seconds(3), [])                 # player 1 holds it, as X4 made it
                game.holder = holder
                self.assertEqual(game.seconds(3), [count])            # the hand-over, once
                game.load()
                self.assertEqual(game.seconds(3), [count])            # behind a Resync, once
                game.load(), game.load()
                self.assertEqual(game.seconds(3), [count])            # two loads, one behind the other
                game.holder = holder % 8 + 1
                game.load()                                           # a load before the question was asked
                self.assertEqual(game.seconds(3), [count])
                game.holder = holder
                self.assertEqual(game.seconds(3), [count])

    def test_player_1_as_the_holder_has_no_row(self):
        for own in (False, True):
            game = Ears(self.diff, own)
            for _ in range(3):
                self.assertEqual(game.seconds(3), [])
                game.load()
            self.assertEqual(game.seconds(3), [])

    def test_two_scripts_of_one_player_do_not_call_each_other_awake(self):
        first = Ears(self.diff, True)
        second = Ears(self.diff, True, first.world)
        first.holder = second.holder = 2
        for _ in range(3):
            self.assertEqual((len(first.seconds(1)), len(second.seconds(1))), (1, 1))
            self.assertEqual((first.seconds(2), second.seconds(2), first.seconds(1)), ([], [], []))
            first.load(), second.repaired()

    def test_the_note_of_0295zc_fails_in_this_order(self):
        # the control: a note that names the player is given the new object before the question is asked
        game = Ears(self.diff, True)
        game.ask = 'player.entity != (if @$X4LAN_EarsFor.exists then $X4LAN_EarsFor else global.$X4LAN_Players.{1})'
        game.notes = [ET.fromstring('<set_value name="$X4LAN_EarsFor" exact="player.entity"/>')]
        game.holder = 2
        self.assertEqual(len(game.seconds(3)), 1)
        game.load()
        self.assertEqual(game.seconds(3), [])

    def test_a_late_guests_word_leaves_nothing_to_renew(self):
        # the guest's PC has made the players' objects anew, the others' have theirs: one word on all, and no second row
        for fresh in (False, True):
            game = Ears(self.diff, True)
            game.holder = 3
            game.seconds(3)
            if fresh:
                game.world['players'][2] = Player()
            game.join()
            self.assertEqual(game.seconds(3), [])

    def test_a_guests_word_renews_them_on_every_pc_and_takes_no_number(self):
        join = cue(self.diff, 'X4LAN_EarsJoin')
        event = join.find('conditions')[0]
        self.assertEqual((event.tag, event.get('object'), event.get('param')), ('event_object_signalled', 'player.galaxy', "'x4lan_join_plot_watch'"))
        self.assertIn('<signal_objects object="player.galaxy" param="\'x4lan_join_plot_watch\'" param2="event.param3"/>',
                      (DEV / 'native_gate_join_shipyards.xml').read_text(encoding='utf-8'))
        for name in ('X4LAN_Ears', 'X4LAN_EarsJoin'):
            self.assertIsNone(cue(self.diff, name).get('instantiate'))
        self.assertEqual(renewed(self.diff, 'X4LAN_EarsJoin'), renewed(self.diff, 'X4LAN_Ears'))

    def test_the_own_station_is_asked_again_on_every_pc_when_a_guest_has_come(self):
        own = cue(self.diff, 'X4LAN_OwnStation')
        self.assertEqual([c.get('value') for c in own.find('conditions')][1], '@$HQ.exists and not @player.entity.$X4LAN_HQ.exists')
        self.assertEqual([(e.get('name'), e.get('exact')) for e in own.find('actions').findall('set_value')], [('player.entity.$X4LAN_HQ', '$HQ')])
        self.assertNotIn('X4LAN_OwnStation', [e.get('cue') for e in own.find('actions').iter('reset_cue')])
        last = cue(self.diff, 'X4LAN_EarsJoin').find('actions')[-1]
        self.assertEqual((last.get('value'), [(e.tag, e.get('name')) for e in last]),
                         ('player.entity.$X4LAN_HQ?', [('remove_value', 'player.entity.$X4LAN_HQ')]))

    def test_only_a_step_that_waits_and_never_itself(self):
        for name in ('X4LAN_Ears', 'X4LAN_EarsJoin'):
            one = cue(self.diff, name)
            for do in one.find('actions').iter('do_if'):
                if do.find('reset_cue') is not None:
                    self.assertEqual(do.get('value'), f"{do.find('reset_cue').get('cue')}.state == cuestate.waiting")
            # checked again at once, without end, when a step resets itself in its own actions (7 Dec)
            self.assertNotIn(name, [e.get('cue') for e in one.find('actions').iter('reset_cue')])
            again = cue(one, name + '_Again')
            self.assertEqual((again.find('delay').get('exact'), [e.get('cue') for e in again.find('actions')]), ('1s', [name]))

    def test_a_research_is_heard_as_the_one_it_is_told_to(self):
        # one shared company: player 1 (research_owner.h); a company each: the player whose company the station is
        does, told = renewed(self.diff, 'X4LAN_Ears')
        self.assertFalse(set(does) & set(told))
        self.assertIn('Research_Started', told)
        self.assertIn('Phase_Terranborn_Elevator_Button', does)
        # a name first: X4 folds faction.player.id to player 1's when it loads the script
        company = [e for e in cue(self.diff, 'X4LAN_Ears').iter('set_value') if e.get('name') == '$X4LAN_EarsCompany']
        self.assertEqual([e.get('exact') for e in company], ['faction.player'])
        self.assertNotIn('faction.player.id', USUAL.read_text(encoding='utf-8'))


class TerranWayTests(unittest.TestCase):
    def setUp(self):
        self.note, self.last = ET.parse(TERRAN).getroot()[-2:]   # before them: how the story begins (test_terran_way.py)

    def test_the_flyer_is_noted_when_the_last_cue_begins(self):
        self.assertTrue(self.note.get('sel').endswith("/cue[@name='Ch3_HQ_Warping']/actions[1]"))
        first, count = self.note
        self.assertEqual((first.get('name'), first.get('exact')), ('$X4LAN_Flyer', '1'))   # alone, and in a story nobody owns
        self.assertEqual(count.get('value'), 'global.$X4LAN_Players?')
        self.assertEqual(count.find('do_all/do_if').get('value'), '@global.$X4LAN_Players.{$X4LAN_I} == player.entity')

    def test_the_last_line_gives_the_station_to_the_players_own_copy_first(self):
        # every player gets a headquarters of their own, also in one shared company (native_gate_plot_copies.py)
        picks = [(e.get('value'), e.find('set_value').get('exact')) for e in self.last
                 if e.tag in ('do_if', 'do_elseif') and e.get('value').startswith('$X4LAN_K ==')]
        self.assertEqual(picks, [(f'$X4LAN_K == {k}', f'@{PLOT}_P{k}.Phase_Terranborn') for k in (1, *SLOTS)])   # 1: a friend holds the script itself
        # the copies go by the player's number, the note by the place in the list
        number = self.last.find("do_if[@value='$X4LAN_K and global.$X4LAN_PlayerSlots?']/set_value")
        self.assertEqual((number.get('name'), number.get('exact')), ('$X4LAN_K', '(global.$X4LAN_PlayerSlots.{$X4LAN_K})i'))
        own = self.last.find("do_if[@value='$X4LAN_Next and $X4LAN_Next.state == cuestate.waiting']")
        self.assertEqual([(e.tag, e.get('cue'), e.get('param')) for e in own],
                         [('signal_cue_instantly', '$X4LAN_Next', '$HandoverTable')])
        self.assertLess(list(self.last).index(own), list(self.last).index(self.last.findall('do_elseif')[-1]))

    def test_without_a_copy_the_last_line_leaves_the_station_with_that_note_or_is_x4s_own(self):
        self.assertTrue(self.last.get('sel').endswith("/cue[@name='Ch3_HQ_Warping']/actions[10]/signal_cue_instantly"))
        noted, own = self.last.findall('do_elseif')[-1], self.last.find('do_else')
        self.assertEqual(noted.get('value'), f'$X4LAN_Flyer? and $X4LAN_Flyer ge 2 and not global.$X4LAN_PlayerSlots? and '
                                             f'@{PLOT}.X4LAN_HandOverLate.state == cuestate.waiting')
        self.assertEqual({e.get('name'): e.get('exact') for e in noted},
                         {f'{PLOT}.Start.$X4LAN_HandoverTime': 'player.age', f'{PLOT}.Start.$X4LAN_HolderSlot': '$X4LAN_Flyer',
                          f'{PLOT}.Start.$X4LAN_Handover': '$HandoverTable'})
        self.assertEqual([(e.tag, e.get('cue'), e.get('param')) for e in own],
                         [('signal_cue_instantly', f'{PLOT}.Phase_Terranborn', '$HandoverTable')])


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def test_the_usual_script_gets_our_cues_last_and_nothing_else(self):
        root = ET.parse(Path(GAMEDATA) / TARGET).getroot()
        self.assertEqual(cue(root, 'Start').get('namespace'), 'this')   # our words lie at that cue
        self.assertEqual([c.tag for c in cue(root, 'Phase_Terranborn').find('conditions')], ['event_cue_signalled'])
        before = [ET.tostring(e) for e in cue(root, 'Start').find('cues')]
        self.assertEqual([c.tag for c in cue(root, 'Phase_Terranborn_On_Ship').find('conditions')], ['check_value'])
        gamestarts.apply_diff(root, ET.parse(USUAL).getroot(), USUAL.name)
        (office,) = cue(root, 'Manage_PlayerOffice_Room').iter('create_dynamic_interior')   # a copy's station has its office already
        self.assertEqual(office.attrib.pop('chance'), 'if @$OfficeRoom.exists then 0 else 100')
        told = {c.get('name'): c.find('conditions') for c in root.iter('cue') if c.find('conditions') is not None
                and any(e.tag.startswith('event_player_production_') for e in c.find('conditions').iter())}
        self.assertGreater(len(told), 15)
        for name, waits in told.items():   # every step that hears a research, and no other, asks last whose station it is
            self.assertEqual(waits[-1].get('value'), OWN_ROOM, name)
            waits.remove(waits[-1])
        self.assertNotIn(OWN_ROOM, [e.get('value') for e in root.iter()])
        ship = cue(root, 'Phase_Terranborn_On_Ship').find('conditions')
        self.assertEqual(len(ship), 2)   # X4's own check first, ours behind it: both must hold
        ship.remove(ship[1])
        after = list(cue(root, 'Start').find('cues'))
        self.assertEqual([ET.tostring(e) for e in after[:len(before)]], before)
        self.assertEqual([c.get('name') for c in after[len(before):]], OURS)

    def test_every_step_that_waits_for_the_player_is_on_a_list(self):
        root = ET.parse(Path(GAMEDATA) / TARGET).getroot()
        up = {child: one for one in root.iter() for child in one}
        waits, told = [], []
        for one in root.iter('cue'):
            events = [e for e in (one.find('conditions') if one.find('conditions') is not None else ()) for e in e.iter()
                      if e.tag.startswith(('event_player_', 'event_ui_')) or
                      e.tag.startswith('event_') and any(PLAYER_OBJECT.search(v) for v in e.attrib.values())]
            over = one
            while over is not None and over.tag != 'library':
                over = up.get(over)
            if not events or over is not None:   # a library's: only the hints of the building lesson, held here
                self.assertTrue(over is None or not events or over.get('name').startswith('HQ_Tutorial_Build'))
                continue
            research = all(e.tag.startswith(('event_player_production_', 'event_player_research_')) for e in events)
            (told if research else waits).append(one.get('name'))
            self.assertEqual(sum(c.get('name') == one.get('name') for c in root.iter('cue')), 1)
            if one.get('instantiate') == 'true':   # begun again it loses its instances: none has a step of its own
                self.assertIsNone(one.find('cues'))
            over = up.get(one)
            while over is not None:                # a step inside an instance would be named in vain
                self.assertNotEqual(over.get('instantiate'), 'true')
                over = up.get(over)
        does, hears = renewed(ET.parse(USUAL).getroot(), 'X4LAN_Ears')
        self.assertEqual((sorted(does), sorted(hears)), (sorted(waits), sorted(told)))
        self.assertGreater(len(waits) + len(told), 30)

    def test_the_stories_last_line_keeps_x4s_own_words(self):
        root = ET.parse(Path(GAMEDATA) / 'ego_dlc_terran/md/story_hq_discovery.xml').getroot()
        lines = [e for e in root.iter() if e.get('cue') == f'{PLOT}.Phase_Terranborn']
        self.assertEqual([(e.tag, e.get('param')) for e in lines], [('signal_cue_instantly', '$HandoverTable')])
        gamestarts.apply_diff(root, ET.parse(TERRAN).getroot(), TERRAN.name)
        actions = cue(root, 'Ch3_HQ_Warping').findall('actions')
        self.assertEqual(actions[0].findall('set_value')[-1].get('name'), '$X4LAN_Flyer')
        self.assertEqual([e.tag for e in actions[9]][-7:], ['do_if', 'do_if', 'do_elseif', 'do_else'] + ['remove_value'] * 3)
        self.assertEqual(len([e for e in root.iter() if e.get('cue') == f'{PLOT}.Phase_Terranborn']), 1)


if __name__ == '__main__':
    unittest.main()
