"""X4's diplomacy for every player of a session (29 Dec 2026): tools/dev/native_gate_company_agents.xml (md/npc_agent.xml) and
native_gate_company_diplomacy.xml (md/diplomacy.xml), one script for one shared company and for a company each. Read only: the diffs'
form, and with X4LAN_GAMEDATA (the unpacked game data of X4 9.00) their application to the stock scripts. Not evidence of an
agent hired or an operation ended (a game is)."""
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
import native_gate_research_unlocks as unlocks  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')
AGENTS, EVENTS = 'native_gate_company_agents.xml', 'native_gate_company_diplomacy.xml'
REPRESENTATIVE = 'native_gate_company_representative.xml'
NOTES = {'md/npc_agent.xml': (AGENTS, '$x4ep1_diplomacy_agent', 'HelperLibrary_HireAgent'),
         'md/diplomacy.xml': (EVENTS, '$x4ep1_diplomacy_interference', 'DiplomaticEvent_Started')}
COMPANY = 'if player.headquarters then player.headquarters.owner else faction.player'
EACH = 'global.$X4LAN_Companies? and global.$X4LAN_Companies.keys.count gt 0'


def diff(patch):
    return ET.parse(DEV / patch).getroot()


def at(patch, *words):
    """The one change whose place holds all of `words`."""
    found, = [op for op in diff(patch) if all(word in op.get('sel') for word in words)]
    return found


class FormTests(unittest.TestCase):
    def test_each_is_its_stock_scripts_only_patch(self):
        for stock, (patch, _note, _place) in NOTES.items():
            self.assertEqual(defaults.MD_PATCHES[stock], patch)
            self.assertEqual(list(defaults.MD_PATCHES.values()).count(patch), 1)

    def test_the_note_goes_to_player_1_whose_every_page_reads(self):
        for patch, note, place in NOTES.values():
            op = at(patch, "[@name='%s']" % place, 'player.entity.' + note)
            asked, = op
            self.assertEqual((op.get('pos'), asked.get('value')), ('after', '@global.$X4LAN_Players.{1}.exists'))
            self.assertEqual([(e.get('name'), e.get('exact')) for e in asked], [('global.$X4LAN_Players.{1}.' + note, 'true')])

    def test_whose_company_is_asked_of_the_headquarters(self):
        """X4 folds a fixed faction into the step: it would be player 1's in every player's name."""
        for patch, words in ((AGENTS, ('HelperLibrary_HireAgent', 'set_owner')), (EVENTS, ('AgentActor_CloneHandling',)),
                             (EVENTS, ('GenerateDiplomaticEvent', 'do_if')), (EVENTS, ('GenerateDiplomaticEvent', 'do_else'))):
            self.assertEqual(at(patch, *words).text, COMPANY, words)

    def test_the_talk_counts_the_talkers_own_agents(self):
        count = ET.tostring(at(AGENTS, 'player.money lt $fee')).decode()
        self.assertIn('value="%s"' % EACH, count)
        for research, more in (('01', 2), ('02', 4)):
            self.assertIn('(if ware.research_agentslot_%s.research.unlocked then %d else 0)' % (research, more), count)
        self.assertEqual(at(AGENTS, 'PlayerAgentLimit').text, '$X4LAN_Hired ge $X4LAN_Limit')
        guard = ET.tostring(at(AGENTS, 'add_player_choice_sub')).decode()
        self.assertIn('md.$PlayerAgentTable.{$AgentActor}?', guard)
        self.assertIn('not @%s.{global.$X4LAN_Players.indexof.{player.entity}}' % unlocks.EMBASSY_OPEN, guard)

    def test_the_way_to_an_agent_goes_by_the_talkers_own_agents(self):
        """dip-daltalk-0297d10 (29 Dec): with one agent of player 1's and one of player 2's X4's count of all agents had reached
        X4's one limit, and Dal, the diplomats and the representatives told nobody any more where an agent is."""
        lend, back = ({'ref': 'md.NPC_Agent.X4LAN_AgentLimit' + end} for end in ('', 'Back'))
        asked = []
        for patch in (EVENTS, REPRESENTATIVE):
            ops = [op for op in diff(patch) if len(op) and op[0].tag == 'run_actions']
            for first, second in zip(ops[::2], ops[1::2]):   # never one without the other
                self.assertEqual(first.get('sel'), second.get('sel'))
                self.assertEqual([(op.get('pos'), len(op), op[0].attrib) for op in (first, second)], [('before', 1, lend), ('after', 1, back)])
                asked.append(re.findall(r"cue\[@name='(\w+)'\]", first.get('sel'))[-1])
            self.assertEqual(len(ops) % 2, 0)
        self.assertEqual(asked, ['Diplomat_ConversationStarted', 'DalConversation_LocateAgents', 'ConversationStarted', 'ConversationNextSection'])
        self.assertEqual(defaults.MD_PATCHES['md/npc_factionrepresentative.xml'], REPRESENTATIVE)
        # Dal's stands in a condition, too: with a company each that one lets everybody pass, and the answer is asked
        few = 'md.$PlayerAgentTable.keys.count lt $PlayerAgentLimit'
        self.assertEqual(at(EVENTS, 'DalConversation_LocateAgents', 'conditions').text, '(%s) or %s' % (EACH, few))
        chance, = [op for op in diff(EVENTS) if op.get('type') == '@chance' and 'DalConversation_LocateAgents' in op.get('sel')]
        self.assertEqual(chance.text, 'if %s then 100 else 0' % few)

    def test_x4s_limit_is_lent_for_one_question(self):
        """Lent only with a company each and only once at a time, and given back as it was: X4 saves it, and a game without us reads it."""
        parts = {c.get('name'): c for op in diff(AGENTS) if op.get('sel') == '/mdscript/cues' for c in op}
        lend, back = parts['X4LAN_AgentLimit'], parts['X4LAN_AgentLimitBack']
        self.assertEqual([(e.tag, e.get('purpose')) for e in (lend, back)], [('library', 'run_actions')] * 2)
        guard, = lend.find('actions')
        self.assertTrue(guard.get('value').startswith(EACH + ' and '))
        self.assertTrue(guard.get('value').endswith(' and not md.$X4LAN_AgentLimit?'))
        limit = 'md.Diplomacy.Start.$PlayerAgentLimit'
        sets = [(e.get('name'), e.get('exact')) for e in guard.iter('set_value')]
        self.assertEqual(sets[0], ('md.$X4LAN_AgentLimit', limit))
        self.assertEqual(sets[1:3], [('$Own', '0'), ('$Own', None)])
        self.assertEqual(guard.find('do_all/do_if').get('value'), '@md.$PlayerAgentTable.keys.{$I}.owner == faction.player')
        own = ET.tostring(at(AGENTS, 'player.money lt $fee')).decode()   # the hire's own limit, word for word
        room = re.fullmatch(r'md\.\$PlayerAgentTable\.keys\.count \+ \(if \$Own lt (.*) then 1 else 0\)', sets[3][1]).group(1)
        self.assertEqual((sets[3][0], len(sets)), (limit, 4))
        self.assertIn('exact="%s"' % room, own)
        given, = back.find('actions')
        self.assertEqual(given.get('value'), 'md.$X4LAN_AgentLimit?')
        self.assertEqual([(e.tag, e.get('name'), e.get('exact')) for e in given],
                         [('set_value', limit, 'md.$X4LAN_AgentLimit'), ('remove_value', 'md.$X4LAN_AgentLimit', None)])

    def test_an_agents_successor_belongs_to_nobody(self):
        """An instance begun inside a player's own step is that player's for good."""
        op = at(AGENTS, 'AgentCleanUp')
        self.assertIn("signal_cue_instantly[@cue='EvaluateFactions']", op.get('sel'))
        self.assertEqual([e.tag for e in op], ['do_if', 'append_to_list', 'signal_cue'])
        self.assertEqual(op[2].attrib, {'cue': 'X4LAN_Successor'})   # a value it drops (md.xsd): the list carries the faction
        step, = [c for a in diff(AGENTS) if a.get('sel') == '/mdscript/cues' for c in a if c.get('name') == 'X4LAN_Successor']
        self.assertEqual([(e.get('cue'), e.get('param')) for e in step.iter('signal_cue_instantly')], [('EvaluateFactions', '$Factions')])

    def test_the_embassys_steps_take_the_room_there_is(self):
        """Player 1's first; a guest who opened first has the only one (native_gate_research_unlocks.py embassy_cue)."""
        rooms = re.findall(r'then (\S+)\.Start\.\$EmbassyRoom', at(EVENTS, '$EmbassyRoom').text)
        self.assertEqual(rooms, ['md.X4Ep1_Mentor_Subscriptions'] + ['@md.X4Ep1_Mentor_Subscriptions_P%d' % k for k in range(2, 8)])
        home = at(AGENTS, 'Update_AgentPlacement', '$EmbassyRoom').text
        self.assertEqual(re.findall(r'_P(\d)\.Start\.\$EmbassyRoom\.station\.owner == \$AgentActor\.owner', home), list('2345678'))
        self.assertTrue(home.endswith(' md.X4Ep1_Mentor_Subscriptions.Start.$EmbassyRoom'))

    def test_dals_steps_wait_for_dal(self):
        """dip-own-0297d4 (29 Dec): a guest's key opened the embassy before X4's story brought Dal: X4's two listeners to a talk
        with him were begun without him (four script errors), and would have been deaf once he came."""
        dal = '@$MissionActors.$DalBusta'
        for step in ('AgentIntroduction_Interference_CallToAction', 'AgentIntroduction_ProtocolNull'):
            self.assertEqual([e.attrib for e in at(EVENTS, "[@name='%s']/conditions" % step)], [{'value': dal}], step)
        researched = at(EVENTS, 'ProtocolNull_Researched')
        self.assertEqual((researched.get('type'), researched.text), ('@chance', 'if %s then 100 else 0' % dal))
        self.assertEqual([e.attrib for e in at(EVENTS, "[@name='Dal_AgentConversation']/conditions")], [{'value': '$DalBusta?'}])
        came, = [c for op in diff(EVENTS) for c in op if c.get('name') == 'X4LAN_DalCame']
        self.assertEqual((came.get('checkinterval'), came.get('instantiate')), ('10s', None))   # asked again, done once
        self.assertEqual([e.attrib for e in came.find('actions')], [{'cue': 'Dal_AgentConversation'}])

    def test_the_save_carries_influence_and_agents_of_players_2_to_n(self):
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        cues = {c.get('name'): ET.tostring(c).decode() for op in diff(AGENTS) if op.get('sel') == '/mdscript/cues' for c in op}
        self.assertEqual(sorted(cues), ['X4LAN_AgentLimit', 'X4LAN_AgentLimitBack', 'X4LAN_DiplomacyBack', 'X4LAN_DiplomacyKeep', 'X4LAN_Successor'])
        for cue, word in (('X4LAN_DiplomacyKeep', 'x4lan_diplomacy_keep'), ('X4LAN_DiplomacyBack', 'x4lan_diplomacy_back')):
            self.assertIn("'%s'" % word, cues[cue])
            self.assertEqual(probe.count("'%s'" % word), 1)
        back = cues['X4LAN_DiplomacyBack']
        self.assertLess(back.index('$OriginalOwner'), back.index('recruit_diplomacy_agent'))
        self.assertLess(back.index('recruit_diplomacy_agent'), back.index('faction="$Company"'))


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class ApplyTests(unittest.TestCase):
    def patched(self, stock):
        root = ET.parse(Path(GAMEDATA) / 'base' / stock).getroot()
        gamestarts.apply_diff(root, diff(NOTES[stock][0]), NOTES[stock][0])
        return root

    def test_behind_the_stock_note(self):
        for stock, (_patch, note, place) in NOTES.items():
            actions, = [e.find('actions') for e in self.patched(stock).iter() if e.tag in ('cue', 'library') and e.get('name') == place]
            here, = [i for i, e in enumerate(actions) if e.get('name') == 'player.entity.%s' % note]
            self.assertEqual(actions[here + 1].tag, 'do_if')
            self.assertIn('X4LAN_Players', actions[here + 1].get('value'))

    def test_x4s_questions_for_room_all_stand_between_the_two(self):
        for stock, patch, places in (('md/diplomacy.xml', EVENTS, 2), ('md/npc_factionrepresentative.xml', REPRESENTATIVE, 2)):
            root = ET.parse(Path(GAMEDATA) / 'base' / stock).getroot()
            gamestarts.apply_diff(root, diff(patch), patch)
            parent, inside = {c: e for e in root.iter() for c in e}, 0
            for e in root.iter():
                if e.tag == 'check_value' or 'lt' not in (e.get('value') or e.get('chance') or '').split() \
                        or '$PlayerAgentLimit' not in (e.get('value') or e.get('chance')):
                    continue
                while e in parent:
                    row, at_ = list(parent[e]), list(parent[e]).index(e)
                    if 0 < at_ < len(row) - 1 and [row[i].get('ref') for i in (at_ - 1, at_ + 1)] == \
                            ['md.NPC_Agent.X4LAN_AgentLimit', 'md.NPC_Agent.X4LAN_AgentLimitBack']:
                        inside += 1
                        break
                    e = parent[e]
                else:
                    self.fail(stock + ': a question for room without the talker\'s own limit')
            self.assertEqual(inside, places, stock)

    def test_no_fixed_company_is_left_where_x4_copies_it(self):
        for stock in NOTES:
            left = [e.tag for e in self.patched(stock).iter() if e.tag in ('set_owner', 'create_diplomacy_event_operation')
                    and 'faction.player' in (e.get('faction'), e.get('owner'))]
            self.assertEqual(left, [], stock)

    def test_the_guard_stands_before_the_choice(self):
        talk, = [e for e in self.patched('md/npc_agent.xml').iter('cue') if e.get('name') == 'Agent_ConversationStarted']
        rows = [(e.tag, e.get('name')) for e in talk.iter()]
        hired = [i for i, (_tag, name) in enumerate(rows) if name == '$player_cannothire']
        self.assertGreater(len(hired), 3)
        self.assertLess(max(hired), [i for i, (tag, _name) in enumerate(rows) if tag == 'add_player_choice_sub'][0])


if __name__ == '__main__':
    unittest.main()
