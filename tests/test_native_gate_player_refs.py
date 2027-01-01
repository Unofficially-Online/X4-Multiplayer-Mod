"""The player references of a continued session (tools/dev/native_gate_player_refs.py): the check of a save, the repoint's
plan, its edits in the continue's copy (src/lockstep/launcher/milestone.py one_player) and the generated MD. A synthetic save
in X4's line shape (own text); the MD is checked for its form, not run: what X4 does with it is measured live (r2)."""
import gzip
import io
import json
import os
import re
from contextlib import redirect_stdout
from pathlib import Path
import sys
import tempfile
import unittest
import unittest.mock
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools/dev'))
sys.path.insert(0, str(ROOT / 'src'))
import native_gate_milestones as milestones  # noqa: E402
import native_gate_player_refs as refs  # noqa: E402
import native_gate_refs_fast as refs_fast  # noqa: E402
from lockstep.launcher import milestone  # noqa: E402

try:
    from lxml import etree
except ImportError:
    etree = None
RE = Path(os.environ.get('X4_RE', ROOT.parent / 'x4-re'))
MD_XSD = RE / 'gamescripts/resolved/base/libraries/md.xsd'

# Slots 1, 2, 3 and 8: player objects 0x100.. in ships 0x110..; X4's own (slot 1's) is named.
SLOTS = {str(k): {'player': f'{k * 0x100:016x}', 'ship': f'{k * 0x100 + 0x10:016x}'} for k in (1, 2, 3, 8)}
P = {k: k * 0x100 for k in (1, 2, 3, 8)}
SHIP = {k: k * 0x100 + 0x10 for k in (1, 2, 3, 8)}
SCRIPTS = {'GS_Terran1_P2': 2, 'Story_Yaki_P3': 3}   # the session's story copies (script_owners)


def ship(k):
    named = ' name="{1021,402}"' if k == 1 else ''
    return [f'<component class="ship_s" macro="ship_ter_s_fighter_01_a_macro" owner="player" id="[0x{SHIP[k]:x}]">', '<connections>',
            '<connection connection="player">',
            f'<component class="player" macro="character_player_terran_macro" connection="room"{named} owner="player" id="[0x{P[k]:x}]">',
            '</component>', '</connection>', '</connections>', '</component>']


def save_text(owners=True, md_vars=True):
    lines = ['<?xml version="1.0" encoding="UTF-8"?>', '<savegame>', '<info>', '<game start="x4ep1_gamestart_terran1"/>', '</info>',
             '<universe>', '<component class="galaxy" macro="xu_ep2_universe_macro" id="[0x1]">', '<connections>',
             '<connection connection="ships">']
    for k in (1, 2, 3, 8):
        lines += ship(k)
    lines += ['</connection>', '</connections>', '</component>', '</universe>',
              '<refs type="string">', '<ref id="5" string="$x"/>', '</refs>',
              '<refs type="list">',
              '<ref id="10">', '<value type="cue" value="50"/>', '<value type="component" value="[0x999]"/>', '<value type="cue" value="60"/>',
              '<value type="cue" value="71"/>', '<value type="cue" value="51"/>', '</ref>',
              '<ref id="11">', '<value type="integer" value="3"/>', '<value type="integer" value="2"/>', '<value type="integer" value="8"/>',
              '<value type="integer" value="3"/>', '<value type="integer" value="1"/>', '</ref>',
              f'<ref id="12">', '<value type="integer"/>', f'<value type="component" value="[0x{P[2]:x}]"/>', '<value type="list" value="12"/>', '</ref>',
              '<ref id="13">', f'<value type="component" value="[0x{P[1]:x}]"/>', f'<value type="component" value="[0x{P[2]:x}]"/>', '</ref>',
              '<ref id="14"/>', '</refs>',
              '<refs type="group">', '<ref id="20">', '<members>', f'<member id="[0x{SHIP[3]:x}]"/>', '</members>', '</ref>', '</refs>',
              '<vars>', '<value name="$X4LAN_Players" type="list" value="13"/>', '</vars>',
              '<md>',
              '<script id="1" name="GenericMissions">', '<cue id="40" name="Manager" state="complete">', '<cue id="41" name="SelectMission" state="waiting">',
              '<instances>',
              '<cue id="50" state="complete">', '<vars>', f'<value name="$X4LAN_Owner" type="component" value="[0x{P[3]:x}]"/>', '</vars>', '</cue>',
              '<cue id="60" state="complete">', '<vars>', f'<value name="$X4LAN_Owner" type="component" value="[0x{P[8]:x}]"/>', '</vars>', '</cue>',
              '<cue id="51" state="complete">', '<vars>', f'<value name="$X4LAN_Owner" type="component" value="[0x{P[2]:x}]"/>', '</vars>', '</cue>',
              '</instances>', '</cue>', '</cue>', '</script>',
              '<script id="2" name="GM_Destroy_Objects">', '<cue id="70" name="GenerateGenericMission" state="waiting">', '<instances>',
              '<cue id="71" state="complete">', '<cue id="72" state="waiting">', '<vars>',
              f'<value name="$X4LAN_Owner" type="component" value="[0x{P[3]:x}]"/>', '</vars>', '</cue>', '</cue>',
              '</instances>', '</cue>', '</script>',
              '<script id="3" name="GS_Terran1_P2">', '<cue id="80" name="Start" state="complete">', '<vars>',
              f'<value name="$CurrentPlayerShip" type="component" value="[0x{SHIP[1]:x}]"/>',
              f'<value name="$Mine" type="component" value="[0x{SHIP[2]:x}]"/>',
              '<value name="$Things" type="list" value="12"/>', '<value name="$Wing" type="group" value="20"/>', '</vars>',
              '<cue id="81" name="Ch2_2_Approach_TraderWreck_Ref" state="complete">', '<vars>',
              f'<value name="$ApproachObject" type="component" value="[0x{P[1]:x}]"/>', '</vars>', '</cue>', '</cue>', '</script>',
              '<script id="4" name="Story_Terran_Prelude">', '<cue id="90" name="Prelude_Approach" state="complete">', '<vars>',
              f'<value name="$ApproachObject" type="component" value="[0x{P[3]:x}]"/>', '</vars>', '</cue>', '</script>',
              '<script id="5" name="Story_Yaki_P3">', '<cue id="91" name="Start" state="complete">', '<vars>',
              f'<value name="$Player" type="component" value="[0x{P[3]:x}]"/>', '</vars>', '</cue>', '</script>',
              '<script id="6" name="Upkeep">', '<cue id="95" name="Acquire" state="waiting">', '<vars>',
              f'<value name="$Object" type="component" value="[0x{SHIP[2]:x}]"/>', f'<value name="$Boss" type="component" value="[0x{P[1]:x}]"/>',
              '</vars>', '</cue>', '</script>',
              '<script id="7" name="X4LAN_PilotRespawn">', '<cue id="99" name="State" state="complete">', '<vars>',
              f'<value name="$P" type="component" value="[0x{P[2]:x}]"/>', '</vars>', '</cue>', '</script>']
    if md_vars:
        lines += ['<vars>'] + (['<value name="$X4LAN_Owners" type="list" value="10"/>', '<value name="$X4LAN_OwnerSlots" type="list" value="11"/>']
                               if owners else []) + ['<value name="$Other" type="list" value="14"/>', '</vars>']
    lines += ['</md>', '<missions>', '<mission id="72" type="destroy">', f'<objective step="1" target="[0x{P[3]:x}]"/>', '</mission>', '</missions>',
              '<aidirector>', '<entity id="[0x3f0]">',
              '<script id="9" name="orders.base" label="loop">', '<vars>', f'<value name="$object" type="component" value="[0x{SHIP[3]:x}]"/>', '</vars>', '</script>',
              '<script id="10" name="order.fight.protect.ship" attention="visible" label="start">', '<command type="protect">',
              f'<param type="component" value="[0x{SHIP[3]:x}]"/>', '</command>', '<vars>',
              f'<value name="$target" type="component" value="[0x{SHIP[3]:x}]"/>', f'<value name="$leaderpilot" type="component" value="[0x{P[3]:x}]"/>',
              f'<value name="$X4LAN_Escorted" type="component" value="[0x{P[3]:x}]"/>', '</vars>', '</script>',
              '<script id="11" name="order.patrol" label="start">', '<vars>', f'<value name="$boss" type="component" value="[0x{P[8]:x}]"/>', '</vars>',
              '</script>', '</entity>', '</aidirector>', '</savegame>']
    return '\n'.join(lines) + '\n'


def write(path, text):
    with gzip.open(path, 'wb') as f:
        f.write(text.encode())
    return path


class RefsTests(unittest.TestCase):
    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)

    def judged(self, text=None, live=False):
        save = write(self.root / 's.xml.gz', text or save_text())
        objects = refs.objects_of(SLOTS)
        s = refs.scan(save, objects)
        removed = set() if live else {o for o in s.players if o != P[1]}
        findings, counts = refs.judge(s, objects, removed, SCRIPTS, P[1])
        return save, s, findings, counts

    def test_the_owners_of_the_saves_missions_and_offers(self):
        # in the mission manager's order: the owner table (cue 72 under the claimed 71; its 999 is a cue that had ended, as
        # X4 saves it), a slot's own script, a stock script that is player 1's here, and nobody's
        text = save_text().replace('<missions>\n', '<missions>\n<offer id="50" name="x"/>\n<mission id="81" active="1"/>\n<mission id="90"/>\n<mission id="95"/>\n')
        _, s, _, _ = self.judged(text)
        self.assertEqual((s.accepted, s.offers), (['81', '90', '95', '72'], ['50']))
        self.assertEqual(refs.mission_owners(s, SCRIPTS, ('Story_Terran_Prelude', 'GS_Terran1_P2')), [2, 1, 0, 3])
        self.assertEqual(refs.owner(s, '50', refs.owner_table(s), SCRIPTS), (3, 'table'))

    def test_a_threads_sub_mission_is_one_mission_and_each_has_its_key(self):
        # The owner's continued game (r1204-held, 19 Dec): the Boron story's thread names its current sub-mission inside its
        # own element (<thread><mission id="N"/></thread>) and X4 lists that sub-mission once, as its own element after it.
        # Counted twice, every later saved owner was one place off the load's list (two nobody's missions given to player
        # 1, CONTINUE_MISSIONS_FAILED at every load). The course (main type guidance) is listed by X4 too: nobody's. A
        # mission named inside an offer is no accepted one either.
        missions = ['<offer id="50" name="Join" type="plot">', '<thread>', '<mission id="51"/>', '</thread>', '</offer>',
                    '<mission id="81" time="2.3" name="The Queen\'s Herald" type="plot">', '<thread>', '<mission id="90"/>', '</thread>',
                    '</mission>',
                    '<mission id="90" time="2.3" name="Debriefing &quot;one&quot; &amp; two[\\012]" type="plot">',
                    f'<objective step="1" target="[0x{P[3]:x}]"/>', '<thread id="81"/>', '</mission>',
                    '<mission id="95" name="Restock Cargo Drones" type="upkeep_subordinates"/>',
                    '<mission id="96" active="1" priority="29" name="Guidance" type="guidance">', '</mission>']
        text = save_text().replace('<missions>\n', '<missions>\n' + '\n'.join(missions) + '\n')
        _, s, _, _ = self.judged(text)
        self.assertEqual((s.accepted, s.offers), (['81', '90', '95', '96', '72'], ['50']))
        self.assertEqual(s.active, (text.splitlines().index(missions[-2]) + 1, 3))
        self.assertEqual(s.mission_keys, [('plot', "The Queen's Herald"), ('plot', 'Debriefing "one" & two\n'),
                                          ('upkeep_subordinates', 'Restock Cargo Drones'), ('guidance', 'Guidance'), ('destroy', '')])
        self.assertEqual(refs.mission_keys(s)[3], ['guidance', 'Guidance'])
        # the sub-mission's own target is its own (not its thread's)
        self.assertIn(('90', P[3]), [(m.mission, m.obj) for m in s.missions])
        owners = refs.mission_owners(s, SCRIPTS, ())
        self.assertEqual(len(owners), 5)
        self.assertEqual(refs.saved_owners(s, [1, 2, 0, 1, 3]), [1, 2, 0, 0, 3])   # the course nobody's, the rest as they are

    def test_the_listeners_the_load_made_on_nothing_are_named(self):
        # 7 Dec (a continued cadet game): player 2's satellite step waits in md.LIB_Generic's ApproachObject_Handler, whose
        # waiting ApproachObject_Failed listens for the destruction of $ApproachObject; made at the load on the object the
        # continue took out, it is on nothing, and the repoint does not make it again. The continue names it per entry
        # (the library and its sub-cues by the save's ref= ids), and the session's MD says it in one row each.
        lib = ['<script id="8" name="LIB_Generic">', '<library id="300" name="ApproachObject_Handler" version="6">',
               '<cue id="301" name="ApproachObject_Failed"/>', '<cue id="302" name="Approach_ObjectPriorityDefault">',
               '<cue id="303" name="ApproachObject_Success_V4"/>', '</cue>', '</library>', '</script>']
        step = ('<cue id="81" name="Ch2_2_Approach_TraderWreck_Ref" state="complete">',
                '<cue id="81" name="Ch2_2_Approach_TraderWreck_Ref" ref="300" state="complete">')
        kids = ['<cue id="82" ref="301" state="waiting"/>', '<cue id="83" ref="302" state="complete">', '<cue id="84" ref="303" state="waiting"/>', '</cue>']
        text = save_text().replace(step[0], step[1]).replace(f'<value name="$ApproachObject" type="component" value="[0x{P[1]:x}]"/>',
                                                             f'<value name="$ApproachObject" type="component" value="[0x{P[2]:x}]"/>')
        at = text.index('</vars>', text.index(step[1])) + len('</vars>\n')
        text = text[:at] + '\n'.join(kids) + '\n' + text[at:]
        text = text.replace('<script id="4" name="Story_Terran_Prelude">', '\n'.join(lib) + '\n<script id="4" name="Story_Terran_Prelude">')
        _, s, findings, _ = self.judged(text)
        self.assertEqual(refs.lost_listeners(s, '81', '$ApproachObject'), ['ApproachObject_Failed:event_object_destroyed'])
        self.assertEqual(refs.lost_listeners(s, '81', '$ApproachTarget'), [])          # not a listener of the table
        self.assertEqual(refs.lost_listeners(s, '90', '$ApproachObject'), [])          # not a library's step
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        at = [i for i, e in enumerate(p.entries) if e[0] == '81']
        self.assertEqual([p.lost[i] for i in at], ['ApproachObject_Failed:event_object_destroyed'])
        self.assertEqual(sum(1 for v in p.lost if v), 1)
        self.assertEqual(p.resets, ('82',))                          # the waiting sub-cue, reset after the repoint
        block = refs.block(p)
        self.assertEqual((len(block['lost']), block['resets']), (block['entries'], 1))
        md = refs.refs_md(block)
        self.assertIn("PLAYER_REF_LISTENER n=%s slot=%s cue=%s var=%s lost=%s result=%s", md)
        self.assertIn("listeners_lost=%s", md)
        self.assertIn("'ApproachObject_Failed:event_object_destroyed'", md)
        # waiting no more (the step resolved before the save): nothing lost
        _, s, findings, _ = self.judged(text.replace('<cue id="82" ref="301" state="waiting"/>', '<cue id="82" ref="301" state="complete"/>'))
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        self.assertFalse(any(p.lost))
        self.assertNotIn('lost', refs.block(p))
        # an instance's step (a mission's own ref= cue made per accept, testmissions' tm5): the saved cue and its sub-cues
        # refer to the library through their static cues (base=, whose ref= names the library's cue)
        statics = ['<cue id="91" name="ES_Step" ref="300">', '<cue id="92" ref="301"/>', '<cue id="93" ref="303"/>', '</cue>']
        inst = text.replace(step[1], '<cue id="81" base="91" state="complete">').replace(
            '<cue id="82" ref="301" state="waiting"/>', '<cue id="82" base="92" state="waiting"/>').replace(
            '<cue id="84" ref="303" state="waiting"/>', '<cue id="84" base="93" state="waiting"/>')
        inst = inst.replace('<script id="4" name="Story_Terran_Prelude">', chr(10).join(statics) + chr(10) + '<script id="4" name="Story_Terran_Prelude">')
        _, si, _, _ = self.judged(inst)
        self.assertEqual(refs.library_of(si, '81'), '300')
        self.assertEqual(refs.lost_listeners(si, '81', '$ApproachObject'), ['ApproachObject_Failed:event_object_destroyed'])
        # the block's check: one per entry, each a list of sub-cue:event
        for bad in (['x'], ['A:event_x'] * (block['entries'] + 1), ["A:event_x'; drop"] + [''] * (block['entries'] - 1)):
            with self.assertRaises(refs.RefsError):
                refs.check_block(dict(block, lost=bad))

    def test_a_scripts_own_listener_on_a_repointed_variable_is_reset(self):
        # a stock script's own cue that listens on the variable (not one of md.LIB_Generic's steps): found in the script's
        # definition (game data, the overlay; a slot's copy read as its stock script) and reset like a library's
        md = ('<?xml version="1.0"?><mdscript name="Story_Terran_Prelude"><cues><cue name="Prelude_Approach"><cues>'
              '<cue name="Heard" instantiate="true"><conditions><event_object_signalled object="$ApproachObject"/></conditions></cue>'
              '<cue name="Other"><conditions><event_cue_signalled/></conditions></cue>'
              '<cue name="Ship"><conditions><event_object_destroyed object="$ApproachObject.ship"/></conditions></cue>'
              '</cues></cue></cues></mdscript>')
        folder = self.root / 'md'
        folder.mkdir()
        (folder / 'story_terran_prelude.xml').write_text(md, encoding='utf-8')
        find = refs.definitions([folder, self.root / 'none'], {'Story_Terran_Prelude_P2': 'Story_Terran_Prelude'})
        self.assertIsNotNone(find('Story_Terran_Prelude_P2'))
        self.assertIsNone(find('Nothing'))
        self.assertEqual(refs.listeners_of(find('Story_Terran_Prelude'), '$ApproachObject'),
                         {'Heard': 'event_object_signalled', 'Ship': 'event_object_destroyed'})
        kids = ['<cue id="92" base="902" state="waiting"/>', '<cue id="93" base="903" state="waiting"/>', '<cue id="94" base="904" state="complete"/>']
        statics = ['<cue id="902" name="Heard"/>', '<cue id="903" name="Other"/>', '<cue id="904" name="Ship"/>']
        text = save_text()
        at = text.index('</vars>', text.index('<cue id="90" name="Prelude_Approach"')) + len('</vars>' + chr(10))
        text = text[:at] + chr(10).join(kids) + chr(10) + text[at:]
        text = text.replace('<script id="5" name="Story_Yaki_P3">', chr(10).join(statics) + chr(10) + '<script id="5" name="Story_Yaki_P3">')
        _, s, findings, _ = self.judged(text)
        self.assertEqual(refs.defined_waiting(s, '90', '$ApproachObject', find), [('Heard:event_object_signalled', '92')])
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1], find)
        self.assertEqual(p.resets, ('92',))
        self.assertIn('Heard:event_object_signalled', p.lost)
        self.assertEqual(refs.plan(s, findings, refs.objects_of(SLOTS), P[1]).resets, ())   # no definitions: nothing

    def test_a_removed_player_in_a_group_is_put_back_by_the_md(self):
        # a group drops a member that is not there at the load: the MD adds the slot's new object again
        text = save_text().replace(f'<member id="[0x{SHIP[3]:x}]"/>', f'<member id="[0x{P[2]:x}]"/>')
        _, s, findings, _ = self.judged(text)
        f = next(f for f in findings if f.var == '$Wing{group}')
        self.assertEqual((f.why, f.fix, f.target), ('removed', 'md', 2))
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        n = p.paths.index('$Wing{group}') + 1
        root = ET.fromstring(refs.refs_md(refs.block(p)).split(chr(10), 2)[2])
        branch = next(e for e in root.iter() if e.tag in ('do_if', 'do_elseif') and e.get('value') == f'$i == {n}')
        self.assertEqual(branch[0].get('exact'), '@$c.$Wing')
        add = branch.find('do_if/add_to_group')
        self.assertEqual((add.get('groupname'), add.get('object')), ('$g', '$w'))
        self.assertIn('typeof $g == datatype.group and not $g.indexof.{$w}', branch.find('do_if').get('value'))
        # a table's value under a name (the string pool's key): its value, by the MD; a key, an unnamed value: named only
        text = save_text().replace('<refs type="list">', '<refs type="table">' + chr(10) + '<ref id="30">' + chr(10) + '<key type="string" value="5"/>' + chr(10) +
                                   f'<value type="component" value="[0x{P[2]:x}]"/>' + chr(10) + '</ref>' + chr(10) + '</refs>' + chr(10) + '<refs type="list">')
        text = text.replace('<value name="$Wing" type="group" value="20"/>', '<value name="$Wing" type="group" value="20"/><value name="$Tab" type="table" value="30"/>')
        _, s, findings, _ = self.judged(text)
        f = next(f for f in findings if f.var.startswith('$Tab'))
        self.assertEqual((f.var, f.fix), ("$Tab{'$x'}", 'md'))
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        n = p.paths.index("$Tab{'$x'}") + 1
        root = ET.fromstring(refs.refs_md(refs.block(p)).split(chr(10), 2)[2])
        branch = next(e for e in root.iter() if e.tag in ('do_if', 'do_elseif') and e.get('value') == f'$i == {n}')
        self.assertEqual(branch.find('do_if/set_value').get('name'), "$c.$Tab.{'$x'}")
        for bad in ('$T{value}', '$T{key}', '$T{2}{value}'):
            self.assertIsNone(refs.container_of(bad))
        self.assertEqual(refs.container_of('$Things{2}{1}'), ('$Things', '{2}{1}'))
        with self.assertRaises(refs.RefsError):
            refs.check_block(dict(refs.block(p), paths=['$T{value}'] * len(p.entries)))

    def test_x4s_own_active_mission_is_taken_off_when_it_is_another_players(self):
        # The user's save of 7 Dec: X4's own active mission (player 1's after a continue) was player 2's cadet story, kept by a
        # build before players/missions/mission_owners.h mpp_active_keep; player 1's HUD led to player 2's satellite after the load.
        text = save_text().replace('<missions>\n', '<missions>\n<mission id="81" active="1" priority="3"/>\n<mission id="90"/>\n<mission id="95"/>\n')
        _, s, _, _ = self.judged(text)
        owners = refs.mission_owners(s, SCRIPTS, ('Story_Terran_Prelude', 'GS_Terran1_P2'))
        self.assertEqual(owners, [2, 1, 0, 3])
        line = text.splitlines().index('<mission id="81" active="1" priority="3"/>') + 1
        self.assertEqual(s.active, (line, 0))
        edits, who = refs.active_edit(s, owners)
        self.assertEqual((edits, who), ({line: ('drop', b' active="1"')}, 2))
        self.assertEqual(refs.rewrite(b'<mission id="81" active="1" priority="3"/>\n', edits[line]), b'<mission id="81" priority="3"/>\n')
        with self.assertRaises(refs.RefsError):
            refs.rewrite(b'<mission id="81"/>\n', edits[line])
        # player 1's own (its stock script), nobody's, and no active mission at all: nothing
        for active, owner in ((90, 1), (95, 0)):
            _, s, _, _ = self.judged(text.replace(' active="1"', '').replace(f'<mission id="{active}"/>', f'<mission id="{active}" active="1"/>'))
            self.assertEqual(refs.active_edit(s, owners), ({}, owner))
        _, s, _, _ = self.judged(text.replace(' active="1"', ''))
        self.assertEqual((s.active, refs.active_edit(s, owners)), (None, ({}, 0)))

    def test_the_check_names_every_reference_that_is_not_its_holders_own(self):
        _, s, findings, counts = self.judged()
        self.assertEqual(sorted(s.players), [P[1], P[2], P[3], P[8]])
        got = {(f.where, f.cue, f.var): (f.why, f.fix, f.owner, f.held, f.kind, f.target) for f in findings}
        self.assertEqual(got, {
            # the owner table: slot 3's and slot 8's offers, held their own removed objects: the slot's new one (MD)
            ('md', '50', '$X4LAN_Owner'): ('removed', 'md', 3, 3, 'player', 3),
            ('md', '60', '$X4LAN_Owner'): ('removed', 'md', 8, 8, 'player', 8),
            # a cue slot 1 owns holding slot 2's removed object: slot 1's own, written in the copy
            ('md', '51', '$X4LAN_Owner'): ('removed', 'save', 1, 2, 'player', 1),
            # a mission's cue under an owned ancestor (the owner table's nearest)
            ('md', '72', '$X4LAN_Owner'): ('removed', 'md', 3, 3, 'player', 3),
            # slot 2's story copy (by its script): player 1's ship and object
            ('md', '80', '$CurrentPlayerShip'): ('other', 'save', 2, 1, 'ship', 2),
            ('md', '81', '$ApproachObject'): ('other', 'md', 2, 1, 'player', 2),
            # ...and slot 2's removed object inside a list (its own list too: walked once): its element, by the MD
            ('md', '80', '$Things{2}'): ('removed', 'md', 2, 2, 'player', 2),
            # ...and slot 3's ship in a group
            ('md', '80', '$Wing{group}'): ('other', 'unsupported', 2, 3, 'ship', 2),
            # a shared script's step that slot 3 took: slot 3's new object
            ('md', '90', '$ApproachObject'): ('removed', 'md', None, 3, 'player', 3),
            ('md', '91', '$Player'): ('removed', 'md', 3, 3, 'player', 3),
            # a cue nobody owns holding slot 2's ship: named, right as it is
            ('md', '95', '$Object'): ('unowned_other', 'none', None, 2, 'ship', None),
            # the wingmate's protect order: started over by a signal to the ship it protects; another AI script named
            ('ai', 0x3f0, '$leaderpilot'): ('removed', 'signal', None, 3, 'player', SHIP[3]),
            ('ai', 0x3f0, '$X4LAN_Escorted'): ('removed', 'signal', None, 3, 'player', SHIP[3]),
            ('ai', 0x3f0, '$boss'): ('removed', 'none', None, 8, 'player', None),
            # a mission's objective target
            ('mission', '72', 'target'): ('removed', 'none', None, 3, 'player', None)})
        self.assertEqual(counts['ours'], 1)                         # X4LAN_PilotRespawn keeps its own
        self.assertEqual(counts['own'], 2)                          # slot 2's own ship; player 1's object in a shared cue
        rows = [refs.row(f) for f in findings]
        self.assertIn('PLAYER_REF why=other fix=save where=md owner=2/script holds=1:ship obj=0x110 cue=80 path=GS_Terran1_P2.Start '
                      'var=$CurrentPlayerShip target=2', rows)
        self.assertIn('PLAYER_REF why=removed fix=signal where=ai owner=-/- holds=3:player obj=0x300 cue=0x3f0 path=order.fight.protect.ship '
                      'var=$leaderpilot target=0x310', rows)

    def test_whose_listeners_a_story_copy_has_is_left_as_the_load_makes_it(self):
        # The copy's watch makes its listeners again when this variable is not the player's object of now (PLAYER_RELISTEN). The
        # repoint wrote the new object there first, and player 2's waiting steps went on hearing player 1 (31 Dec).
        mark = '<value name="$X4LAN_Listening" type="component" value="[0x%x]"/>\n'
        at = '<value name="$CurrentPlayerShip" type="component" value="[0x%x]"/>\n' % SHIP[1]
        _, _, before, counts = self.judged()
        for held in (P[2], P[1]):   # slot 2's object, which the continue takes out; another player's
            _, s, findings, now = self.judged(save_text().replace(at, mark % held + at))
            self.assertEqual([r.obj for r in s.md if r.var == '$X4LAN_Listening'], [held])
            self.assertEqual([(f.cue, f.var) for f in findings], [(f.cue, f.var) for f in before])
            self.assertEqual(now['ours'], counts['ours'] + 1)
            self.assertNotIn('$X4LAN_Listening', refs.plan(s, findings, refs.objects_of(SLOTS), P[1]).vars)

    def test_the_objects_the_save_does_not_hold_are_gone_as_well(self):
        """THE FAULT (row 608): on a dedicated server the other players' bodies hang in nothing, so X4 writes none of them, and what
        scripts keep of them passed for healthy: no finding, no repoint, and every step that watched its player was blind."""
        whole = save_text()
        others = '|'.join('%x' % P[k] for k in (2, 3, 8))   # (their lines as another thing's: the save holds no such player)
        text = re.sub(r'<component class="player"([^>]*) id="\[0x(?:%s)\]"' % others, r'<component class="npc"\1 id="[0x7ffff]"', whole)
        self.assertEqual((whole.count('<component class="player"'), text.count('<component class="player"')), (4, 1))
        _, _, before, _ = self.judged(whole)
        save, s, blind, counts = self.judged(text)
        self.assertEqual((s.players, [f for f in blind if f.why == 'removed']), ([P[1]], []))   # as it was: nothing is seen
        objects = refs.objects_of(SLOTS)
        self.assertEqual(milestone.taken_out(s, objects, P[1]), {P[2], P[3], P[8]})
        now, _ = refs.judge(s, objects, milestone.taken_out(s, objects, P[1]), SCRIPTS, P[1])
        self.assertEqual([(f.why, f.fix, f.cue, f.var, f.target) for f in now], [(f.why, f.fix, f.cue, f.var, f.target) for f in before])
        self.assertIn(('90', 3), [(e[0], e[1]) for e in refs.plan(s, now, objects, P[1]).entries])   # the step that watches
        said, first = [], {'slots': {str(k): {'start': 'x4ep1_gamestart_discover'} for k in (1, 2, 3, 8)}, 'players': 8}
        got = milestone.player_refs(save, {'slots': SLOTS}, first, f'{P[1]:016x}', self.root, said.append)   # the launcher's own way
        self.assertEqual((got['block'] or {}).get('slots'), [2, 3, 8])
        self.assertIn("3 of the other players' objects are not in the save", '\n'.join(said))

    LIBRARY = ['<script id="8" name="LIB_Generic">', '<library id="300" name="ApproachObject_Handler" version="6">',
               '<cue id="301" name="ApproachObject_Failed"/>', '<cue id="303" name="ApproachObject_Success_V4"/>', '</library>', '</script>']

    def prepared(self, text, first=None, script=None):
        """The launcher's own way with a save: (the block of the session, the log, the rows of player-refs.txt)."""
        save, said = write(self.root / 'h.xml.gz', text), []
        first = first or {'slots': {str(k): {'start': 'x4ep1_gamestart_discover'} for k in (1, 2, 3, 8)}, 'players': 8}
        with unittest.mock.patch.object(milestone, 'step_definitions', lambda *a, **k: lambda name: ET.fromstring(script) if script else None):
            got = milestone.player_refs(save, {'slots': SLOTS}, first, f'{P[1]:016x}', self.root, said.append)
        return got['block'] or {}, '\n'.join(said), (self.root / 'player-refs.txt').read_text(encoding='utf-8')

    def lost_step(self, state='waiting', owned=True):
        """A save whose story step watches nobody, as the next save has it behind a load that lost its player (slot 3 owns it)."""
        step = ['<script id="12" name="Story_Hyperion">', '<cue id="%s" name="Start" state="complete">' % ('71' if owned else '400'),
                '<cue id="401" name="Scan_Gate_Ref" ref="300" state="complete">', '<vars>',
                '<value name="$ApproachObject" type="component" value="[0x0]"/>', f'<value name="$ApproachTarget" type="component" value="[0x{SHIP[2]:x}]"/>',
                '</vars>', f'<cue id="402" ref="301" state="{state}"/>', f'<cue id="403" ref="303" state="{state}"/>', '</cue>', '</cue>', '</script>']
        text = save_text()
        if owned:   # (the owner table has cue 71 for slot 3: the mission of the small save gives its number to this story)
            text = text.replace('<cue id="71" state="complete">', '<cue id="711" state="complete">')
        return text.replace('<script id="4" name="Story_Terran_Prelude">', '\n'.join(self.LIBRARY + step) + '\n<script id="4" name="Story_Terran_Prelude">')

    STORY = ('<mdscript name="Story_Hyperion"><cues><cue name="Start"><cues><cue name="Scan_Gate_Ref" ref="md.LIB_Generic.ApproachObject_Handler">'
             '<param name="ApproachTarget" value="$gate"/>%s</cue></cues></cue></cues></mdscript>')

    def test_a_step_that_lost_its_player_gets_its_owners_figure(self):
        """THE HEAL (row 608): the step watches nobody and waits on; its story is slot 3's, and X4's script names nobody else."""
        _, _, before = self.prepared(save_text())
        block, _, rows = self.prepared(self.lost_step(), script=self.STORY % '')
        self.assertIn('PLAYER_REF why=lost fix=md where=md owner=3/table', rows)
        self.assertEqual(rows.count('why=lost'), 1)
        self.assertIn('ApproachObject_Failed:event_object_destroyed', block['lost'])   # and its listeners are made anew
        self.assertEqual(block['resets'], 1)
        self.assertNotIn('why=lost', before)
        self.assertNotIn('nobody', rows)

    def test_nobody_else_is_made_into_the_player(self):
        other = '<param name="ApproachObject" value="$Convoy"/>'
        for text, script, why in ((self.lost_step(), self.STORY % other, 'the step watches a ship of the story'), (self.lost_step(), None, 'the script is not known'),
                                  (self.lost_step(owned=False), self.STORY % '', 'nobody owns the story')):
            with self.subTest(why):
                block, _, rows = self.prepared(text, script=script)
                self.assertIn('why=lost fix=none', rows)
                self.assertNotIn('why=lost fix=md', rows)
        for text, why in ((self.lost_step(state='complete'), 'the step is over'), (self.lost_step().replace('Story_Hyperion', 'Story_Hyperion_P3'), 'a copy has its own watch')):
            with self.subTest(why):
                self.assertNotIn('why=lost', self.prepared(text, script=self.STORY % '')[2])
        self.assertIn('why=lost fix=md', self.prepared(self.lost_step(), script=self.STORY % other.replace('$Convoy', 'player.entity'))[2])

    def test_more_names_than_the_list_has_room_for_cost_the_least_useful_ones_alone(self):
        """THE FAULT: above 64 names nothing at all was repaired, not even a ship."""
        at = '<cue id="91" name="Start" state="complete">\n<vars>\n'
        text = save_text().replace(at, at + ''.join(f'<value name="$N{i}" type="component" value="[0x{P[3]:x}]"/>\n' for i in range(70)))
        block, said, rows = self.prepared(text)
        self.assertEqual(len(block['vars']), refs.MAX_VARS)
        self.assertTrue({'$ApproachObject', '$CurrentPlayerShip', '$X4LAN_Owner'} <= set(block['vars']))
        self.assertIn('left as they are: the list has room for 64 names', said)
        self.assertNotIn('NOT repointed', said)
        self.assertEqual(refs.check_block(block), block)                 # what every player's launcher takes

    def test_a_save_that_holds_all_of_them_is_judged_as_before(self):
        _, s, _, _ = self.judged()
        self.assertEqual(milestone.taken_out(s, refs.objects_of(SLOTS), P[1]), {o for o in s.players if o != P[1]})

    def test_a_running_sessions_save_names_only_another_players_objects(self):
        _, _, findings, _ = self.judged(live=True)
        self.assertEqual(sorted((f.cue, f.var, f.why) for f in findings),
                         [('51', '$X4LAN_Owner', 'other'), ('80', '$CurrentPlayerShip', 'other'), ('80', '$Wing{group}', 'other'),
                          ('81', '$ApproachObject', 'other'), ('95', '$Object', 'unowned_other')])

    def test_the_plan_and_the_continues_copy(self):
        save, s, findings, _ = self.judged()
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        self.assertEqual(p.vars, ['$X4LAN_Owner', '$CurrentPlayerShip', '$Things', '$ApproachObject', '$Player'])
        self.assertEqual(p.slots, [2, 3, 8])
        self.assertEqual(p.ships, [SHIP[3]])
        self.assertEqual(p.entries, [('50', 3, 1, 0), ('60', 8, 1, 0), ('51', 1, 1, P[1]), ('72', 3, 1, 0), ('80', 2, 2, SHIP[2]),
                                     ('80', 2, 3, 0), ('81', 2, 4, 0), ('90', 3, 4, 0), ('91', 3, 5, 0)])
        self.assertEqual(p.paths, ('', '', '', '', '', '$Things{2}', '', '', ''))   # the list's element, by the MD
        self.assertEqual(refs.block(p)['slots'], [2, 3, 8])
        out = self.root / 'copy.xml.gz'
        kept, removed = milestone.one_player(save, out, f'{P[1]:016x}', None, None, p.edits)
        self.assertEqual((kept, sorted(removed)), (f'{P[1]:016x}', [f'{P[k]:016x}' for k in (2, 3, 8)]))
        with gzip.open(out, 'rt') as f:
            text = f.read()
        doc = ET.fromstring(text)                                   # still one whole document
        self.assertEqual(text.count('<component class="player"'), 1)
        self.assertIn(f'<value name="$CurrentPlayerShip" type="component" value="[0x{SHIP[2]:x}]"/>', text)   # written anew
        self.assertIn(f'<value name="$Mine" type="component" value="[0x{SHIP[2]:x}]"/>', text)
        self.assertEqual(text.count(f'value="[0x{P[1]:x}]"/>\n</vars>\n</cue>\n<cue id="60"'), 0)
        cue51 = text[text.index('<cue id="51"'):]
        self.assertTrue(cue51.startswith(f'<cue id="51" state="complete">\n<vars>\n<value name="$X4LAN_Owner" type="component" value="[0x{P[1]:x}]"/>'))
        pools = {r.get('id'): r for r in doc.find("refs[@type='list']")}
        md_vars = {v.get('name'): v.get('value') for v in doc.find('md').find('vars')}
        self.assertEqual(list(md_vars)[:6], list(refs.LISTS))      # right after the md-level <vars>, before the save's own
        self.assertEqual(md_vars['$X4LAN_Owners'], '10')
        cues, slots, names, want, ships, resets = (pools[md_vars[name]] for name in refs.LISTS)
        self.assertEqual(list(resets), [])                          # no waiting library listener in this save
        self.assertEqual(md_vars['$X4LAN_RefCues'], '21')          # past the highest pool ID of every pool
        self.assertEqual([(v.get('type'), v.get('value')) for v in cues], [('cue', c) for c in ('50', '60', '51', '72', '80', '80', '81', '90', '91')])
        self.assertEqual([v.get('value') for v in slots], ['3', '8', '1', '3', '2', '2', '2', '3', '3'])
        self.assertEqual([v.get('value') for v in names], ['1', '1', '1', '1', '2', '3', '4', '4', '5'])
        self.assertEqual([(v.get('type'), v.get('value')) for v in want],
                         [('integer', None), ('integer', None), ('component', '[0x100]'), ('integer', None), ('component', '[0x210]'),
                          ('integer', None), ('integer', None), ('integer', None), ('integer', None)])
        self.assertEqual([v.get('value') for v in ships], ['[0x310]'])
        # the copy judged again as the continued session loads it: only what the MD repoints, gone (read as null)
        side = {k: v for k, v in SLOTS.items() if k == '1'}
        s2 = refs.scan(out, refs.objects_of(SLOTS))
        again, _ = refs.judge(s2, refs.objects_of(SLOTS), {P[2], P[3], P[8]}, SCRIPTS, P[1])
        self.assertNotIn(('80', '$CurrentPlayerShip'), [(f.cue, f.var) for f in again])
        self.assertNotIn(('51', '$X4LAN_Owner'), [(f.cue, f.var) for f in again])
        self.assertTrue(side)

    def test_a_save_without_md_level_variables_gets_them(self):
        save, s, findings, _ = self.judged(save_text(owners=False, md_vars=False))
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        out = self.root / 'copy.xml.gz'
        milestone.one_player(save, out, f'{P[1]:016x}', None, None, p.edits)
        with gzip.open(out, 'rt') as f:
            doc = ET.fromstring(f.read())
        self.assertEqual([v.get('name') for v in doc.find('md').find('vars')], list(refs.LISTS))
        # without the owner table the generic offers are nobody's: each its holder's own
        self.assertIn(('50', 3, 1, 0), p.entries)

    def test_nothing_to_repoint_edits_nothing(self):
        text = save_text()
        for k in (2, 3, 8):
            text = text.replace(f'[0x{P[k]:x}]"/>\n</vars>', f'[0x{P[1]:x}]"/>\n</vars>')
        save, s, findings, _ = self.judged(text)
        p = refs.plan(s, [f for f in findings if f.fix in ('none', 'unsupported')], refs.objects_of(SLOTS), P[1])
        self.assertEqual((p.edits, p.entries, p.ships), ({}, [], []))

    def test_a_save_whose_lists_nobody_can_read_is_repointed_beside_them(self):
        """Before 27 Dec such a save was refused and nothing of it was repointed."""
        text = save_text().replace('<value name="$Other" type="list" value="14"/>', '<value name="$X4LAN_RefCues" type="list" value="14"/>')
        _, s, findings, _ = self.judged(text)
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        self.assertEqual((p.generation, p.taken, len(p.entries)), (1, 0, 9))

    def waiting(self, done=(2,)):
        """(save, block): the save of a game of players 1, 2, 3, 8 continued by players 1 and 2 alone: the repoint is done
        for the slots `done`, X4 has dropped the references to the players who are away."""
        save, s, findings, _ = self.judged()
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        out = self.root / 'copy.xml.gz'
        milestone.one_player(save, out, f'{P[1]:016x}', None, None, p.edits)
        with gzip.open(out, 'rt') as f:
            text = f.read()
        if done:
            text = text.replace('<value name="$X4LAN_RefCues"', '<value name="$X4LAN_RefDone" type="list" value="77"/>\n<value name="$X4LAN_RefCues"', 1)
            pool = '<ref id="77">\n' + ''.join(f'<value type="integer" value="{k}"/>\n' for k in done) + '</ref>\n'
            text = text.replace('<refs type="list">\n', '<refs type="list">\n' + pool, 1)
        for k in (3, 8):   # read as nothing at the load, saved as nothing
            text = text.replace(f' type="component" value="[0x{P[k]:x}]"', '')
        return write(self.root / 'later.xml.gz', text), refs.block(p)

    def test_a_player_who_was_away_is_still_waited_for_behind_the_next_continue(self):
        """A game of three continued by two, saved, continued again: the third player's own references are nowhere in the
        save but in the first continue's lists."""
        later, block = self.waiting()
        for s in (refs.scan(later, refs.objects_of(SLOTS)), refs_fast.scan(later, refs.objects_of(SLOTS), refs)):
            findings, _ = refs.judge(s, refs.objects_of(SLOTS), {P[2]}, SCRIPTS, P[1])
            findings = [f for f in findings if f.fix != 'signal']
            p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1], before=block)
            new = {(e[0], e[1], p.vars[e[2] - 1]) for e in p.entries if e[1] in (3, 8)}
            self.assertEqual(new, {('50', 3, '$X4LAN_Owner'), ('60', 8, '$X4LAN_Owner'), ('72', 3, '$X4LAN_Owner'), ('90', 3, '$ApproachObject'),
                                   ('91', 3, '$Player')})
            self.assertEqual((p.generation, p.taken, p.ships), (1, 5, [SHIP[3]]))
            self.assertEqual(p.slots, sorted({3, 8} | {e[1] for e in p.entries if e[3] == 0}))
            again = refs.block(p)
            self.assertEqual((again['gen'], again['entries']), (1, len(p.entries)))
            refs.check_block(again)
            out = self.root / 'copy2.xml.gz'
            milestone.one_player(later, out, f'{P[1]:016x}', None, None, p.edits)
            with gzip.open(out, 'rt') as f:
                names = [v.get('name') for v in ET.fromstring(f.read()).find('md').find('vars')]
            self.assertEqual(names[:6], [f'{n}_1' for n in refs.LISTS])
            self.assertEqual(len(names), len(set(names)))
            script = refs.refs_md(again)
            for name in (*refs.LISTS, refs.DONE):   # the older ones go, these are read
                self.assertIn(f'<remove_value name="md.{name}"', script)
                self.assertIn(f'<remove_value name="md.{name}_1"', script)
            # and a third time, nobody having come: from the lists of generation 1
            s = refs.scan(out, refs.objects_of(SLOTS))
            third = refs.plan(s, [], refs.objects_of(SLOTS), P[1], before=again)
            self.assertEqual({(e[0], e[1], third.vars[e[2] - 1]) for e in third.entries if e[1] in (3, 8)}, new)
            self.assertEqual(third.generation, 2)

    def test_what_is_done_is_not_done_again(self):
        later, block = self.waiting(done=(2, 3, 8))
        s = refs.scan(later, refs.objects_of(SLOTS))
        self.assertEqual(refs.unfinished(s, block), refs.Unfinished(1, [], [], []))
        later, block = self.waiting(done=())   # a build before the slots were named: nothing of it ran
        s = refs.scan(later, refs.objects_of(SLOTS))
        self.assertEqual({e[1] for e in refs.unfinished(s, block).entries}, {2, 3, 8})
        for other in (None, {}, dict(block, entries=3), dict(block, gen=1)):   # not this save's block
            self.assertEqual(refs.unfinished(s, other).entries, [])

    def test_a_ship_that_is_gone_is_not_taken_for_a_players_person(self):
        later, block = self.waiting(done=())
        with gzip.open(later, 'rt') as f:
            text = f.read()
        s = refs.scan(write(later, text.replace(f'<value type="component" value="[0x{SHIP[2]:x}]"/>', '<value/>')), refs.objects_of(SLOTS))
        self.assertNotIn(('80', '$CurrentPlayerShip'), [(e[0], e[2]) for e in refs.unfinished(s, block).entries])

    def test_an_edit_that_is_not_written_stops_the_copy(self):
        save, s, findings, _ = self.judged()
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        edits = dict(p.edits)
        edits[10 ** 6] = ('after', b'x')
        with self.assertRaisesRegex(milestone.ContinueError, 'not written'):
            milestone.one_player(save, self.root / 'copy.xml.gz', f'{P[1]:016x}', None, None, edits)

    def test_the_md_repoints_and_checks_every_entry(self):
        save, s, findings, _ = self.judged()
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        block = refs.block(p)
        text = refs.refs_md(block)
        root = ET.fromstring(text.split('\n', 2)[2])
        cue = root.find('cues/cue')
        self.assertEqual((cue.get('name'), cue.get('instantiate'), cue.get('checkinterval')), ('Repoint', 'true', '100ms'))
        self.assertEqual(cue.find('conditions/check_value').get('value'),
                         'md.$X4LAN_RefCues? and global.$X4LAN_Players? and ('
                         + ' or '.join(f'(@global.$X4LAN_Players.{{{k}}}.exists and not @md.$X4LAN_RefDone.indexof.{{{k}}})' for k in (2, 3, 8)) + ')')
        actions = cue.find('actions')
        # the lists go when everybody was there, not at the first of them
        self.assertEqual(actions.findall('remove_value'), [])
        over = next(e for e in actions.findall('do_if') if e.get('value') == '$later == 0')
        self.assertEqual([r.get('name') for r in over.iter('remove_value')], [f'md.{n}' for n in (*refs.LISTS, refs.DONE)])
        self.assertEqual([r.get('name') for r in actions.iter('remove_value') if r.get('name').startswith('md.')],
                         [r.get('name') for r in over.iter('remove_value')])
        turns = [e for e in actions.findall('do_if') if [c.get('name') for c in e] == ['$turn', 'md.$X4LAN_RefDone']]
        self.assertEqual([[c.get('exact') for c in e] for e in turns], [['2', '2'], ['3', '3'], ['8', '8']])
        loop = next(e for e in actions.findall('do_all') if e.get('exact') == '$cues.count')
        self.assertEqual([e.get('value') for e in loop], ['if typeof $want.{$i} == datatype.component then $first else $turn.indexof.{@$slots.{$i}}'])
        sets = [e.get('name') for e in actions.iter('set_value')]
        for name in p.vars:
            self.assertIn(f'$c.{name}', sets)
        rows = [e.get('text') for e in actions.iter('debug_text')]
        self.assertTrue(rows[0].startswith("'[X4LAN] PLAYER_REF n=%s slot=%s cue=%s var=%s was=%s now=%s result=%s"))
        self.assertTrue(rows[1].startswith("'[X4LAN] PLAYER_REF_LISTENER n=%s slot=%s cue=%s var=%s lost=%s"))   # only with a lost one
        self.assertTrue(rows[2].startswith("'[X4LAN] PLAYER_REF_RESET n=%s cue=%s result=%s"))                  # each waiting sub-cue reset
        self.assertTrue(rows[3].startswith("'[X4LAN] PLAYER_REFS checked=%s repointed=%s right=%s wrong=%s gone=%s changed=%s ships=%s/%s "
                                           "vars=$X4LAN_Owner,$CurrentPlayerShip,$Things,$ApproachObject,$Player"))
        # the list's element: by the entry's own number, the variable named as it is
        element = next(e for e in actions.iter('do_if') if e.get('value') == '$i == 6')
        self.assertEqual([(e.tag, e.get('name'), e.get('exact')) for e in element][:2],
                         [('set_value', '$l', '@$c.$Things'), ('set_value', '$was', 'if typeof $l == datatype.list and $l.count ge 2 then $l.{2} else null')])
        self.assertEqual(element.find('do_if/set_value').get('name'), '$c.$Things.{2}')
        self.assertEqual([e.get('param') for e in actions.iter('signal_objects')], [f"'{refs.SIGNAL}'"])
        if etree is not None and MD_XSD.is_file() and os.environ.get('X4LAN_MD_XSD'):
            schema = etree.XMLSchema(etree.parse(str(MD_XSD)))
            schema.assertValid(etree.fromstring(text.split('\n', 2)[2].encode()))

    @unittest.skipUnless(etree is not None and MD_XSD.is_file() and os.environ.get('X4LAN_MD_XSD'),
                         'the stock md.xsd takes about two minutes to compile: X4LAN_MD_XSD=1')
    def test_the_md_is_valid_md(self):
        save, s, findings, _ = self.judged()
        text = refs.refs_md(refs.block(refs.plan(s, findings, refs.objects_of(SLOTS), P[1])))
        etree.XMLSchema(etree.parse(str(MD_XSD))).assertValid(etree.fromstring(text.split('\n', 2)[2].encode()))

    def test_the_session_block_is_checked_and_the_md_written_from_it(self):
        save, s, findings, _ = self.judged()
        block = refs.block(refs.plan(s, findings, refs.objects_of(SLOTS), P[1]))
        cont = {'format': milestones.CONTINUE_FORMAT, 'name': 'c1-t3600', 'slots': {}, 'refs': block}
        self.assertIs(milestones.check_continue(cont), cont)
        for bad in ({'vars': ['$a"/><x']}, {'vars': ['$X', '$X']}, {'slots': [1]}, {'slots': [9]}, {'entries': -1}, {'format': 'x'}):
            with self.assertRaises(milestones.MilestoneError):
                milestones.check_continue(dict(cont, refs=dict(block, **bad)))
        out = self.root / 'overlay'
        self.assertEqual(refs.write_md(out, {'continue': cont}), [refs.MD_FILE])
        self.assertIn('$c.$CurrentPlayerShip', (out / refs.MD_FILE).read_text(encoding='utf-8'))
        self.assertEqual(refs.write_md(self.root / 'none', {'continue': dict(cont, refs=dict(block, entries=0, ships=0))}), [])
        self.assertEqual(refs.write_md(self.root / 'none', {'continue': {'name': 'x'}}), [])
        self.assertEqual(refs.write_md(self.root / 'none', {}), [])

    def test_the_cli_prints_one_row_per_finding_and_the_count(self):
        save = write(self.root / 'c1-t3600.xml.gz', save_text())
        (self.root / 'c1-t3600.json').write_text(json.dumps({'slots': SLOTS, 'session': {'slots': {
            '2': {'plots': [{'copy': 'GS_Terran1_P2'}]}, '3': {'plots': [{'copy': 'Story_Yaki_P3'}]}}}}))
        out = io.StringIO()
        with redirect_stdout(out):
            code = refs.main(['check', str(save)])
        lines = out.getvalue().splitlines()
        self.assertEqual(code, 1)
        self.assertEqual(len([l for l in lines if l.startswith('PLAYER_REF ')]), 15)
        self.assertEqual(lines[-1], 'PLAYER_REFS findings=15 wrong=14 other=3 removed=11 unowned_other=1 own=2 ours=1')
        out = io.StringIO()
        with redirect_stdout(out):
            refs.main(['check', str(save), '--live'])
        self.assertEqual(out.getvalue().splitlines()[-1], 'PLAYER_REFS findings=5 wrong=4 other=4 unowned_other=1 own=8 ours=1')


if __name__ == '__main__':
    unittest.main()


BOARD = ('<blackboard>', '<value name="$X4LAN_Pilots" type="table" value="31"/>',
         '<value name="$x4ep1_player_cover_ability" type="table" value="32"/>',
         '<value name="$x4ep1_player_cover_ability_cooldown" type="time" value="512.5"/>', '<value name="$Mod_Off" type="integer"/>',
         '<value name="$X4LAN_LastExposedObject" type="component" value="[0x210]"/>', '</blackboard>')
KEPT = f'$X4LAN_Kept_{P[2]:016x}'


def with_board(text, k=2, board=BOARD, cover=' cover="yaki"'):
    """The save with values of scripts on player k's person, and a cover on it."""
    person = f' owner="player" id="[0x{P[k]:x}]">\n'
    assert text.count(person) == 1
    return text.replace(person, f' owner="player"{cover} id="[0x{P[k]:x}]">\n' + '\n'.join(board) + '\n')


class MemoryTests(unittest.TestCase):
    """27 Dec, md-0296m5-coverb-back: behind a Resync player 2 flew on under a foreign flag and had lost the ability to take
    it off, which X4 keeps on the player's person; player 1 kept it."""

    def setUp(self):
        self.dir = tempfile.TemporaryDirectory()
        self.addCleanup(self.dir.cleanup)
        self.root = Path(self.dir.name)

    def copied(self, text):
        save, out = write(self.root / 's.xml.gz', text), self.root / 'copy.xml.gz'
        s = refs.scan(save, refs.objects_of(SLOTS))
        findings, _ = refs.judge(s, refs.objects_of(SLOTS), {o for o in s.players if o != P[1]}, SCRIPTS, P[1])
        p = refs.plan(s, findings, refs.objects_of(SLOTS), P[1])
        _, removed = milestone.one_player(save, out, f'{P[1]:016x}', None, None, refs.memory_place(s, p.edits))
        with gzip.open(out, 'rt') as f:
            doc = ET.fromstring(f.read())
        return removed, [dict(v.attrib) for v in doc.find('md').find('vars')]

    def test_the_persons_values_go_among_the_md_level_variables(self):
        removed, values = self.copied(with_board(save_text()))
        self.assertEqual([v['name'] for v in values][:len(refs.LISTS)], list(refs.LISTS))
        self.assertEqual(values[len(refs.LISTS):len(refs.LISTS) + 5], [
            {'name': KEPT, 'type': 'integer', 'value': '1'},
            {'name': KEPT + '_1', 'type': 'table', 'value': '32'},             # X4's: the ships whose flag the player can change
            {'name': KEPT + '_2', 'type': 'time', 'value': '512.5'},
            {'name': KEPT + '_3', 'type': 'integer'},                          # a mod's, off (X4 writes a 0 so)
            {'name': KEPT + '_4', 'type': 'component', 'value': '[0x210]'}])   # of ours only the ship last exposed
        self.assertEqual([v['name'] for v in values][len(refs.LISTS) + 5:], ['$X4LAN_Owners', '$X4LAN_OwnerSlots', '$Other'])
        state = refs.memory_state(f'{P[2]:016x}', removed[f'{P[2]:016x}']['memory'])
        self.assertEqual(state, {'object': f'{P[2]:016x}', 'cover': True, 'names': [
            '$x4ep1_player_cover_ability', '$x4ep1_player_cover_ability_cooldown', '$Mod_Off', '$X4LAN_LastExposedObject']})
        self.assertIs(refs.check_memory(state), state)
        self.assertIsNone(refs.memory_state(f'{P[3]:016x}', removed[f'{P[3]:016x}']['memory']))   # nothing on player 3's

    def test_a_save_without_md_level_variables_gets_them(self):
        _, values = self.copied(with_board(save_text(owners=False, md_vars=False)))
        self.assertEqual([v['name'] for v in values], [*refs.LISTS, KEPT, *(f'{KEPT}_{n}' for n in (1, 2, 3, 4))])

    def test_nobody_had_anything_nothing_is_written(self):
        save = write(self.root / 's.xml.gz', save_text(md_vars=False))
        s = refs.scan(save, refs.objects_of(SLOTS))
        out = self.root / 'copy.xml.gz'
        milestone.one_player(save, out, f'{P[1]:016x}', None, None, refs.memory_place(s, {}))
        with gzip.open(out, 'rt') as f:
            self.assertIsNone(ET.fromstring(f.read()).find('md').find('vars'))
        self.assertEqual(refs.rewrite(b'<vars>\r\n', ('persons', 'after', b''), {}), b'<vars>\r\n')

    def test_a_value_x4_would_not_read_back_is_left_and_named(self):
        person = ET.fromstring('<component class="player"><blackboard><value name="$Good" type="string" value="5"/>'
                               '<value name="$Deep" type="table"><value/></value><value name="No name" type="integer"/></blackboard></component>')
        self.assertEqual(refs.memory_of(person), {'values': [['$Good', {'type': 'string', 'value': '5'}]], 'left': ['$Deep', 'No name'], 'cover': False})
        self.assertEqual(refs.memory_of(ET.fromstring('<component class="player"/>')), {'values': [], 'left': [], 'cover': False})

    def test_the_md_gives_each_player_its_own_and_only_once(self):
        ids = {k: f'{P[k]:016x}' for k in (2, 8)}
        doc = ET.fromstring(refs.memory_md({8: {'object': ids[8], 'names': ['$Mod_Off']},
                                            2: {'object': ids[2], 'names': [refs.ABILITY, refs.COOLDOWN], 'cover': True}}).split('-->', 1)[1])
        cues = {c.get('name'): c for c in doc.iter('cue')}
        self.assertEqual(list(cues), ['Person_2', 'Person_8', 'Ability'])
        for k in (2, 8):
            cue, mark = cues[f'Person_{k}'], f'md.$X4LAN_Kept_{ids[k]}'
            self.assertEqual(cue.find('conditions/check_value').get('value'),
                             f'{mark}? and global.$X4LAN_Players? and @global.$X4LAN_Players.{{{k}}}.exists')
            actions = cue.find('actions')
            self.assertEqual(actions[0].attrib, {'name': mark})                 # the mark goes first: once
            self.assertEqual(actions[1].get('exact'), f'global.$X4LAN_Players.{{{k}}}')
        first = cues['Person_2'].find('actions').findall('do_if')[0]
        self.assertEqual(first.get('value'), f'md.$X4LAN_Kept_{ids[2]}_1?')
        self.assertEqual(first.find('do_if').get('value'), '$p.$x4ep1_player_cover_ability?')          # what it has stays
        self.assertEqual(first.find('do_else/set_value').attrib, {'name': '$p.$x4ep1_player_cover_ability', 'exact': f'md.$X4LAN_Kept_{ids[2]}_1'})
        self.assertEqual(first.find('remove_value').get('name'), f'md.$X4LAN_Kept_{ids[2]}_1')
        two, eight = (ET.tostring(cues[f'Person_{k}'], encoding='unicode') for k in (2, 8))
        for piece in ('global.$X4LAN_CoverDueNext', '<set_cover_owner object="$p" faction="$p.object.coverowner"', 'md.X4LAN_SlotP2.Relay'):
            self.assertIn(piece, two)
            self.assertNotIn(piece, eight)
        self.assertIn('PLAYER_MEMORY slot=2 of=2', two)
        # the names our cover manager ends a cooldown by, and the relay, are these
        manager = (ROOT / 'tools/dev/native_gate_player_cover_manager.xml').read_text(encoding='utf-8')
        for name in ('global.$X4LAN_CoverDue"', 'global.$X4LAN_CoverDueNext"'):
            self.assertIn(name, manager)

    def test_a_block_from_a_host_is_checked(self):
        good = {'object': '0' * 16, 'names': ['$a']}
        refs.check_memory(good)
        for bad in ({'names': ['$a']}, dict(good, names=['a']), dict(good, names=["$a'"]), dict(good, names=['$a', '$a']), dict(good, object='x'),
                    dict(good, names=[]), dict(good, cover='yaki'), dict(good, more=1), dict(good, names=['$a'] * 600), [], 'x'):
            with self.assertRaises(refs.RefsError, msg=str(bad)[:60]):
                refs.check_memory(bad)

    def test_what_the_load_before_had_not_given_back_is_given_by_the_next(self):
        one, two, three = ({'object': f'{P[k]:016x}', 'names': [f'$a{k}']} for k in (2, 3, 8))
        marks = [one['object'], two['object']]
        self.assertEqual(refs.memory_waiting(None, one, marks), one)                      # nothing on the new person yet
        self.assertEqual(refs.memory_waiting(three, one, marks), {**three, 'earlier': [one]})   # something else on it
        self.assertEqual(refs.memory_waiting(three, {**one, 'earlier': [two]}, marks), {**three, 'earlier': [one, two]})
        self.assertEqual(refs.memory_waiting(one, {**one, 'earlier': [two]}, marks), {**one, 'earlier': [two]})   # it did not come back
        for memory in (None, three):                                                      # given: its mark is gone
            self.assertEqual(refs.memory_waiting(memory, {**one, 'earlier': [two]}, []), memory)
            self.assertEqual(refs.memory_waiting(memory, None, marks), memory)
        both = refs.memory_waiting(three, {**one, 'earlier': [two]}, marks)
        self.assertIs(refs.check_memory(both), both)
        cues = {c.get('name'): c for c in ET.fromstring(refs.memory_md({2: both}).split('-->', 1)[1]).iter('cue')}
        self.assertEqual(list(cues), ['Person_2', 'Person_2_1', 'Person_2_2', 'Ability'])
        self.assertEqual([cues[n].find('actions/remove_value').get('name') for n in list(cues)[:3]],
                         [f'md.$X4LAN_Kept_{v["object"]}' for v in (three, one, two)])
        for bad in ({**one, 'earlier': [one]}, {**one, 'earlier': [{**two, 'earlier': [three]}]}, {**one, 'earlier': {}}, {**one, 'earlier': ['x']},
                    {**one, 'earlier': [two, two]}):
            with self.assertRaises(refs.RefsError, msg=str(bad)[:80]):
                refs.check_memory(bad)

    def test_the_files_a_session_asks_for(self):
        memory = {'object': '0' * 16, 'names': ['$a']}
        self.assertEqual(refs.write_md(self.root / 'o', {'continue': {'slots': {'2': {'memory': memory}, '3': {'inventory': []}}}}), [refs.MEMORY_FILE])
        self.assertIn('name="Person_2"', (self.root / 'o' / refs.MEMORY_FILE).read_text(encoding='utf-8'))
        self.assertEqual(refs.write_md(self.root / 'n', {'continue': {'slots': {'2': {'inventory': []}}}}), [])


class ScanSpansTests(unittest.TestCase):
    """sync-4 (the resync's prepare): the wider C-speed passes (X4MP_SCAN_SPANS=1) find what the line by line scan finds:
    the lines they pass over (non-player components, the MD's listeners, params and values outside <vars>, an AI script's
    values without an object) change nothing the scan keeps."""

    def test_the_spans_scan_equals_the_line_scan(self):
        extra = ['<listener cue="41" object="[0x%x]"/>' % P[2], '<params>', '<param name="$x" type="component" value="[0x%x]"/>' % P[3],
                 '</params>', '<value name="$NotAVar" type="component" value="[0x%x]"/>' % P[2]]
        text = save_text()
        text = text.replace('<cue id="41" name="SelectMission" state="waiting">\n',
                            '<cue id="41" name="SelectMission" state="waiting">\n' + '\n'.join(extra) + '\n')
        text = text.replace('<script id="11" name="order.patrol" label="start">\n',
                            '<script id="11" name="order.patrol" label="start">\n<value name="$n" type="integer" value="3"/>\n')
        text = text.replace('<connection connection="ships">\n', '<connection connection="ships">\n'
                            '<component class="station" macro="m" owner="player" id="[0x%x]">\n</component>\n' % P[8])
        self.assertIn('<listener cue="41"', text)
        root = Path(tempfile.mkdtemp())
        self.addCleanup(lambda: __import__('shutil').rmtree(root, ignore_errors=True))
        objects = refs.objects_of(SLOTS)
        for name, body in (('lf', text), ('crlf', text.replace('\n', '\r\n'))):
            save = write(root / f'{name}.xml.gz', body)
            line, spans = refs.scan(save, objects, spans=False), refs.scan(save, objects, spans=True)
            self.assertEqual(vars(line), vars(spans), name)
            self.assertTrue(line.md and line.ai and line.missions and line.players, name)   # the parts are all there
        self.assertTrue(refs.spans_on({}))   # on by default since the live OFF / ON pair
        self.assertTrue(refs.spans_on({'X4MP_SCAN_SPANS': '1'}))
        self.assertFalse(refs.spans_on({'X4MP_SCAN_SPANS': '0'}))
        with unittest.mock.patch.dict(os.environ, {'X4MP_SCAN_SPANS': '1', 'X4MP_SCAN_FAST': '0'}):
            self.assertEqual(vars(refs.scan(save, objects)), vars(line))
        with unittest.mock.patch.dict(os.environ, {'X4MP_SCAN_SPANS': '0', 'X4MP_SCAN_FAST': '0'}):
            self.assertEqual(vars(refs.scan(save, objects)), vars(line))
