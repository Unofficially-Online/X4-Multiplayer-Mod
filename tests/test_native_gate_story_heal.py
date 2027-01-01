"""A story that stands still because one talk in it was never spoken goes on behind the next load
(tools/dev/native_gate_story_heal.py), in the copy the continue makes for everybody (milestone.prepare). Synthetic saves in
X4's line shape; no game file, no X4."""
import gzip
import os
import re
import unittest
import xml.etree.ElementTree as ET
from unittest import mock

import test_launcher_milestone as base
from test_launcher_milestone import FIRST, RECIPE, save_text
from lockstep.launcher import milestone  # noqa: E402 (test_launcher_milestone puts src on the path)

refs = milestone.tools_refs()
import native_gate_story_heal as story_heal  # noqa: E402 (tools_refs puts tools/dev on the path)

NOW = 5300.25
SPOKEN = 'state="complete" time="4970.5"'      # the step ran, its speech failed: nothing was heard
ACTOR = 0xabc12


def story(name, first=700, talk=SPOKEN, waits='state="waiting"', leads_to='state="waiting"', aboard=False):
    """The places of Story_Yaki's chapter 8 that count, with cue ids from `first` on."""
    person = [f'<actor id="[0x{ACTOR:x}]"/>'] if aboard else \
        ['<actor>', f'<component class="npc" macro="character_x_macro" owner="terran" id="[0x{ACTOR:x}]">', '</component>', '</actor>']
    return [f'<script id="276" name="{name}">', f'<library id="{first}" name="Setup_Wingmate"/>',
            f'<cue id="{first + 1}" name="Start" version="7" state="complete" time="335">', '<vars>',
            f'<value name="$WingmateActor" type="component" value="[0x{ACTOR:x}]"/>', '</vars>',
            '<actors>', *person, '<actor>', '<component class="npc" macro="character_y_macro" id="[0x9abc1]">', '</component>', '</actor>', '</actors>',
            f'<cue id="{first + 2}" name="Ch8_3_Follow_Trail" state="complete" time="4950">',
            f'<cue id="{first + 3}" name="Ch8_3_Dialog_1" {talk}/>',
            f'<cue id="{first + 4}" name="Ch8_3_Dialog_2_Visual" {waits}>', f'<cue id="{first + 5}" name="Ch8_3_Obelisk_Speak_1_Ref" ref="18290"/>', '</cue>',
            '</cue>', f'<cue id="{first + 6}" name="Ch8_4_Flee" {leads_to}>', f'<cue id="{first + 7}" name="Ch8_4_Gate_Entered"/>', '</cue>',
            '</cue>', '</script>']


def world(*stories, now=NOW):
    lines = [line for one in stories for line in one]
    text = save_text(2).replace('<md>\n', '<refs type="list">\n<ref id="40"/>\n</refs>\n<md>\n' + '\n'.join(lines) + '\n')
    time = f' time="{now}"' if now is not None else ''
    text, n = re.subn(r'<game (?![^>]*\btime=)', f'<game id="X4"{time} ', text, count=1)
    assert n == 1
    return text


class HealTests(unittest.TestCase):
    setUp, milestone, prepare = base.ContinueTests.setUp, base.ContinueTests.milestone, base.ContinueTests.prepare

    def continued(self, text, fast='1', **options):
        """(the steps as the copy has them {script: {name: (state, time)}}, the heal's rows, the copy, the save)"""
        logs, recipe = [], options.pop('recipe', None) or dict(RECIPE)
        first = dict(FIRST, slots={'2': dict(FIRST['slots']['2'], plots=[
            *FIRST['slots']['2']['plots'], {'id': 'yaki', 'script': 'Story_Yaki', 'copy': 'Story_Yaki_T1_P2', 'cue': 'Start', 'slot': 2, 'turn': 1}])})
        with mock.patch.object(milestone, 'game_data_root', lambda *a, **k: None), mock.patch.dict(os.environ, {refs.FAST_SWITCH: fast}):
            result, _ = self.prepare(self.milestone(text, session=first, recipe=recipe), log=logs.append, **options)
        self.assertEqual(result['outcome'], 'ready')
        with gzip.open(self.root / 'new/session-save.xml.gz', 'rt') as f:
            copy = f.read()
        steps = {s.get('name'): {c.get('name'): (c.get('state'), c.get('time')) for c in s.iter('cue')} for s in ET.fromstring(copy).iter('script')}
        self.assertEqual(any('read line by line' in line for line in logs), fast == '0')
        return steps, [line for line in logs if line.startswith('STORY_HEAL')], copy

    def test_the_talk_that_was_never_spoken_is_spoken_behind_the_load(self):
        # The world of 31 Dec: player 2's copy stands still, X4's own story (nobody's yet) has not come there.
        text = world(story('Story_Yaki', 900, talk='', waits='', leads_to=''), story('Story_Yaki_T1_P2'))
        for fast in ('1', '0'):
            with self.subTest(fast=fast):
                if (self.root / 'new').exists():
                    base.shutil.rmtree(self.root / 'new')
                steps, rows, copy = self.continued(text, fast)
                self.assertEqual(steps['Story_Yaki_T1_P2']['Ch8_3_Dialog_1'], ('active', '5773.25'))   # + its own 7 s: 480 s behind the save
                self.assertEqual(steps['Story_Yaki_T1_P2']['Ch8_3_Dialog_2_Visual'], ('waiting', None))
                self.assertEqual(steps['Story_Yaki']['Ch8_3_Dialog_1'], (None, None))
                self.assertEqual(rows, ['STORY_HEAL slot=2 script=Story_Yaki_T1_P2 cue=Ch8_3_Dialog_1 actor=0xabc12 '
                                        'was=complete@4970.5 now=active@5773.25 result=speaks_again'])
                # one line of the stories is another one, and no other
                old, new = (t[t.index('<script id="276"'):t.rindex('name="Ch8_4_Gate_Entered"')].splitlines() for t in (text, copy))
                self.assertEqual([b for a, b in zip(old, new, strict=True) if a != b], ['<cue id="703" name="Ch8_3_Dialog_1" state="active" time="5773.25"/>'])

    def test_every_players_story_goes_on(self):
        # player 1's is X4's own script; every slot's copy
        names = ['Story_Yaki', *(f'Story_Yaki_P{k}' for k in range(3, 9)), 'Story_Yaki_T1_P2']
        steps, rows, _ = self.continued(world(*(story(name, 1000 + 20 * n) for n, name in enumerate(names))))
        self.assertEqual({steps[name]['Ch8_3_Dialog_1'] for name in names}, {('active', '5773.25')})
        self.assertEqual([row.split()[1:3] for row in rows], [[f'slot={k}', f'script={name}'] for k, name in zip((1, 3, 4, 5, 6, 7, 8, 2), names)])

    def test_a_story_that_goes_its_way_is_left_alone(self):
        for what, shape in (('not there yet', dict(talk='state="waiting"')), ('spoken', dict(waits='state="complete" time="4980"')),
                            ('further on', dict(leads_to='state="complete" time="5020"')), ('about to speak', dict(talk='state="active" time="5295"')),
                            ('not begun', dict(talk='', waits='', leads_to='')), ('ended', dict(waits='state="cancelled"', leads_to='state="cancelled"'))):
            with self.subTest(what):
                text = world(story('Story_Yaki_T1_P2', **shape))
                if (self.root / 'new').exists():
                    base.shutil.rmtree(self.root / 'new')
                steps, rows, copy = self.continued(text)
                self.assertEqual(rows, [])
                self.assertIn('\n'.join(story('Story_Yaki_T1_P2', **shape)), copy)
        # another story with steps of these names
        self.assertEqual(self.edits(world(story('Story_Yakima'), story('My_Story_Yaki'))), ({}, []))

    def edits(self, text, away=(), fast=None):
        save = self.root / 's.xml.gz'
        with gzip.open(save, 'wb') as f:
            f.write(text.encode())
        return story_heal.heal(refs.scan(save, {}, fast=fast), save, refs, {}, away)

    def test_nobody_speaks_without_an_actor_or_a_time(self):
        edits, [row] = self.edits(world(story('Story_Yaki_P2', aboard=True)))
        self.assertEqual((edits, row.split()[-1]), ({}, 'result=no_actor'))
        edits, [row] = self.edits(world(story('Story_Yaki_P2'), now=None))
        self.assertEqual((edits, row.split()[-1]), ({}, 'result=no_time'))

    def test_a_story_waits_for_a_player_who_is_away(self):
        # its place is open at the start: what follows the talk would run without them
        steps, rows, _ = self.continued(world(story('Story_Yaki_T1_P2')), recipe=dict(RECIPE, open=[2]), open=(2,))
        self.assertEqual(steps['Story_Yaki_T1_P2']['Ch8_3_Dialog_1'], ('complete', '4970.5'))
        self.assertTrue(rows[0].endswith('now=complete@4970.5 result=waits_for_player'), rows)

    def test_a_talk_that_was_set_and_has_not_come_yet(self):
        # saved again just before the actor spoke: everybody has to load first; taken back for a place that is open
        text = world(story('Story_Yaki_P2', talk='state="active" time="5330.5"'))
        line = text.splitlines().index('<cue id="703" name="Ch8_3_Dialog_1" state="active" time="5330.5"/>') + 1
        for fast in (True, None):
            edits, _ = self.edits(text, fast=fast)
            self.assertEqual(edits, {line: ('swap', b' state="active" time="5330.5"', b' state="active" time="5353.25"')})
        edits, [row] = self.edits(text, away={2})
        self.assertEqual(edits, {line: ('swap', b' state="active" time="5330.5"', b' state="complete" time="5300.25"')})
        self.assertTrue(row.endswith('was=active@5330.5 now=complete@5300.25 result=waits_for_player'), row)
        # ...and that is the place as it was: the talk is set again when they are back
        back = refs.rewrite(text.splitlines()[line - 1].encode() + b'\n', edits[line]).decode().strip()
        edits, _ = self.edits('\n'.join([*text.splitlines()[:line - 1], back, *text.splitlines()[line:]]) + '\n')
        self.assertEqual(edits[line][2], b' state="active" time="5773.25"')

    def test_a_time_that_was_set_is_never_shortened(self):
        # a Resync two minutes behind a Continue: the talk stays 400 s ahead, as long as there is time enough to load
        for time in ('5700', '5353.25'):
            edits, [row] = self.edits(world(story('Story_Yaki_P2', talk=f'state="active" time="{time}"')))
            self.assertEqual(edits, {}, time)
            self.assertTrue(row.endswith(f'was=active@{time} now=active@{time} result=speaks_again'), row)
        edits, _ = self.edits(world(story('Story_Yaki_P2', talk='state="active" time="5353.2"')))
        self.assertEqual([edit[2] for edit in edits.values()], [b' state="active" time="5353.25"'])

    def test_an_error_in_it_ends_no_continue(self):
        # every Continue and every Resync comes by here
        text = world(story('Story_Yaki_T1_P2'))
        with mock.patch.object(story_heal, 'saved_at', side_effect=FileNotFoundError(2, 'No such file', 'C:/Users/somebody/save.gz')):
            steps, rows, _ = self.continued(text)
        # one row, which says where it was and nothing of this PC: these logs are sent
        self.assertEqual(len(rows), 1)
        self.assertRegex(rows[0], r'^STORY_HEAL result=error \(FileNotFoundError in \w+, line \d+\): the stories stay as they are$')
        self.assertEqual(steps['Story_Yaki_T1_P2']['Ch8_3_Dialog_1'], ('complete', '4970.5'))
        # a step that says its state twice is none of X4's: it stays, and the copy does not end on it
        twice = 'state="complete" time="4970.5" state="complete" time="4970.5"'
        self.assertEqual(self.edits(world(story('Story_Yaki_P2', talk=twice)))[0], {})

    def test_the_copy_changes_a_part_of_a_line_once(self):
        edit = ('swap', b' state="complete"', b' state="active"')
        self.assertEqual(refs.rewrite(b'<cue id="1" state="complete"/>\n', edit), b'<cue id="1" state="active"/>\n')
        for line in (b'<cue id="1"/>\n', b'<a state="complete"/><b state="complete"/>\n'):
            with self.assertRaises(refs.RefsError):
                refs.rewrite(line, edit)


if __name__ == '__main__':
    unittest.main()
