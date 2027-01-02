"""Research a player earns, per company (tools/dev/native_gate_research_unlocks.py): the generated MD, the probe's naming,
the overlay, and the list of earned research the kit and the sync leave to each player's own scripts
(native_gate_ui_replay_core.lua S.EARNED_RESEARCH). Text checks of our own MD; the game itself is not run here."""
import re
import sys
import tempfile
import unittest
from pathlib import Path
from xml.etree import ElementTree as ET

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'tools' / 'dev'))
import native_gate_defaults as defaults  # noqa: E402
import native_gate_research_unlocks as ru  # noqa: E402
import native_gate_timelines as tl  # noqa: E402

PROBE = (ROOT / 'tools' / 'dev' / 'native_gate_probe.lua').read_text(encoding='utf-8')
CORE = (ROOT / 'tools' / 'dev' / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')


def earned():
    block = CORE[CORE.index(' S.EARNED_RESEARCH={'):CORE.index(' function S.slot_known(')]
    return set(re.findall(r'(research_[a-z0-9_]+)=true', block))


class Md(unittest.TestCase):
    def test_files_and_names(self):
        files = ru.files()
        self.assertEqual(sorted(files), sorted(f'md/x4lan_research_p{k}.xml' for k in range(1, 9)))
        for k in range(1, 9):
            root = ET.fromstring(files[f'md/x4lan_research_p{k}.xml'].encode())
            self.assertEqual(root.get('name'), f'X4LAN_ResearchP{k}')
            names = [c.get('name') for c in root.iter('cue')]
            self.assertEqual(len(names), len(set(names)), names)

    def test_every_unlock_is_the_slots_own_and_waits_for_its_research(self):
        for k in (2, 5):
            text = ru.slot_md(k)
            for u in ru.UNLOCKS:
                cue = text[text.index(f'<cue name="Earn_{u["id"]}"'):]
                cue = cue[:cue.index('</cue>')]
                self.assertIn(f'@global.$X4LAN_Players.{{{k}}} == player.entity', cue)   # a frame of player k only
                self.assertIn(ru.research_open(k), cue)
                self.assertIn(f"""<add_encyclopedia_entry type="researchables" item="'{u['research']}'"/>""", cue)
                self.assertIn(f"RESEARCH_EARNED slot={k} id={u['id']}", cue)
            self.assertNotIn('faction.player', text.replace('cuestate', ''))           # never X4's player faction
            # the one notice: the shard pickup's, at the pickup, with own companies only (coop: the stock story writes it)
            self.assertEqual(text.count('write_incoming_message'), 1)
            seen = text[text.index('<cue name="Seen_xenon_equipment"'):]
            seen = seen[:seen.index('</cue>')]
            self.assertIn(f"<do_if value=\"@global.$X4LAN_Companies.{{'$x4lan_player{k}'}} == true\">\n"
                          '       <write_incoming_message title="{30005,14100}" text="{30005,14110}" source="{30301,101}"'
                          ' highpriority="true"/>', seen)

    def test_the_triggers(self):
        text = ru.slot_md(3)
        # a shard held once counts (X4's pickup event, whenever it came): marked, then earned once the research is open
        seen = text[text.index('<cue name="Seen_xenon_equipment"'):]
        self.assertIn("not Slot.$Owned.{'$xenon_equipment'}? and player.entity.inventory.{ware.inv_quantum_data_shard}.exists",
                      seen[:seen.index('</conditions>')])
        self.assertIn('<set_value name="Slot.$Owned.{\'$xenon_equipment\'}" exact="player.age"/>', seen)
        earn = text[text.index('<cue name="Earn_xenon_equipment"'):]
        earn = earn[:earn.index('</conditions>')]
        self.assertIn("Slot.$Owned.{'$xenon_equipment'}?", earn)
        self.assertNotIn('inventory', earn)
        self.assertIn('<find_ship name="$Found" macro="macro.ship_gen_m_corvette_02_macro" owner="faction.x4lan_player3" space="player.galaxy"/>', text)
        self.assertIn("== player.entity and @macro.ship_gen_m_corvette_02_macro and not Slot.$Owned.{'$cypher'}?\"/>", text)   # a game without its extension: never
        embassy = text[text.index('<cue name="Earn_embassy"'):]
        self.assertIn('<delay exact="300s"/>', embassy[:embassy.index('<actions>')])
        # the stock story's reward when the research is done, in the slot's own library
        done = text[text.index('<cue name="Done_xenon_equipment"'):]
        self.assertIn('ware.research_equipment_xenon.research.unlocked', done[:done.index('</conditions>')])
        self.assertIn('ware.turret_xen_l_plasma_01_mk1', done[:done.index('</actions>')])
        self.assertIn('<add_blueprints wares="[ware.ship_gen_m_corvette_02, ware.turret_gen_m_gatling_01_mk1]"/>', text)

    def test_no_cue_resets_itself(self):
        """rsF (19 Dec): a checkinterval cue that reset itself in its own actions was checked again at once, for ever, and
        both clients' simulation stopped. Repeated checks are instances of an instantiating cue."""
        for k in (2, 8):
            root = ET.fromstring(ru.slot_md(k).encode())
            for cue in root.iter('cue'):
                for r in cue.iter('reset_cue'):
                    self.fail(f"{cue.get('name')} resets {r.get('cue')}")
            own = [c for c in root.iter('cue') if c.get('name', '').startswith('Own_')]
            self.assertTrue(own)
            for c in own:
                self.assertEqual((c.get('instantiate'), c.get('checkinterval')), ('true', '30s'))
                self.assertIn("not Slot.$Owned.{'$cypher'}?", c.find('conditions/check_value').get('value'))
            seen = [c for c in root.iter('cue') if c.get('name', '').startswith('Seen_')]
            self.assertEqual([c.get('name') for c in seen], ['Seen_xenon_equipment'])
            for c in seen:
                self.assertEqual((c.get('instantiate'), c.get('checkinterval')), ('true', '10s'))
            for name in ('Keep', 'Forget'):
                c = [c for c in root.iter('cue') if c.get('name') == name][0]
                self.assertEqual((c.get('instantiate'), c.get('checkinterval')), ('true', '30s'))
        world = ET.fromstring(ru.world_md().encode())
        self.assertEqual([(c.get('name'), c.get('instantiate'), c.get('checkinterval')) for c in world.iter('cue')],
                         [('World', 'true', '30s'), ('Slot', None, None), ('Embassy', 'true', '10s')])
        self.assertFalse(list(world.iter('reset_cue')))

    def embassy(self, k):
        text = ru.world_md() if k == 1 else ru.slot_md(k)
        found = [c for c in ET.fromstring(text.encode()).iter('cue') if c.get('name') == 'Embassy']
        self.assertEqual(len(found), 1)
        self.assertEqual((found[0].get('instantiate'), found[0].get('checkinterval')), ('true', '10s'))
        return found[0], [c.get('value') for c in found[0].findall('conditions/check_value')]

    def test_each_players_own_research_opens_that_players_embassy(self):
        """29 Dec, own companies: X4 opens the embassy with player 1's research and the end of a story a game has once, so
        players 2..8 paid and nothing opened. One key for everybody: the own research, at the own headquarters."""
        for k in range(1, 9):
            cue, checks = self.embassy(k)
            hq = 'md.X4Ep1_Mentor_Subscriptions' + ('' if k == 1 else f'_P{k}')
            self.assertTrue(checks[0].startswith(f'@global.$X4LAN_Players.{{{k}}} == player.entity and '), checks[0])
            self.assertIn('global.$X4LAN_Companies', checks[0])                    # never in one shared company
            self.assertTrue(checks[0].endswith(f'not @global.$X4LAN_Embassy.{{{k}}}'), checks[0])   # once
            self.assertIn('ware.research_diplomacy_network.research.unlocked', checks[1])
            self.assertIn(f'@{hq}.UnlockResearch.state == cuestate.complete', checks[2])
            texts = [t.get('text') for t in cue.iter('debug_text')]
            self.assertTrue(any(f'EMBASSY_OPEN slot={k} room=%s agents=%s management=%s actions=%s by=research' in t for t in texts))
            marks = {v.get('name') for v in cue.iter('set_value') if v.get('name').startswith('player.entity.')}
            self.assertEqual(marks, {'player.entity.$x4ep1_diplomacy_agent', 'player.entity.$x4ep1_diplomacy_interference'})

    def test_x4s_menu_shows_a_guest_his_pages_before_anybody_hired(self):
        """X4's menu asks its one player for the two marks, player 1 on every PC: a guest who opens first sets them there too,
        in the step that opens his embassy, and only while player 1's person is there."""
        for k in range(1, 9):
            cue, _ = self.embassy(k)
            first = [d for d in cue.iter('do_if') if d.get('value') == '@global.$X4LAN_Players.{1}.exists']
            self.assertEqual(len(first), 0 if k == 1 else 1)       # player 1's own person is player.entity
            if first:
                self.assertEqual([(v.tag, v.get('name'), v.get('exact')) for v in first[0]],
                                 [('set_value', f'global.$X4LAN_Players.{{1}}.{m}', 'true') for m in
                                  ('$x4ep1_diplomacy_agent', '$x4ep1_diplomacy_interference')])
                opens = next(d for d in cue.iter('do_if') if first[0] in list(d))
                self.assertIn(f'global.$X4LAN_Embassy.{{{k}}}', [v.get('name') for v in opens.findall('set_value')])

    def test_a_guests_room_is_at_its_own_headquarters(self):
        for k in (2, 8):
            cue, checks = self.embassy(k)
            own = f'md.X4Ep1_Mentor_Subscriptions_P{k}'
            self.assertIn(f'@{own}.Start.$HQ', checks[2])
            # a script that is not in every game is never named where X4 looks a step up at the load: by a variable
            step = [v.get('exact') for v in cue.iter('set_value') if v.get('name') == '$Step']
            self.assertEqual(step, [f'{own}.Manage_EmbassyOffice_Room'])
            named = [c.get('cue') for tag in ('signal_cue', 'signal_cue_instantly', 'cancel_cue') for c in cue.iter(tag)]
            self.assertFalse([n for n in named if '_P' in n], named)
            # the first diplomat's mission is player 1's: ended only when player 1 has no embassy yet
            ends = [d.get('value') for d in cue.iter('do_if') if d.find('cancel_cue') is not None]
            self.assertEqual(ends, ['not @md.X4Ep1_Mentor_Subscriptions.Start.$EmbassyRoom and '
                                    'md.Diplomacy.EmbassyIntroduction.state != cuestate.cancelled'])
        cue, checks = self.embassy(1)
        self.assertIn('@md.X4Ep1_Mentor_Subscriptions.Start.$EmbassyRoom', checks[2])   # X4's own script made it
        self.assertFalse(list(cue.iter('cancel_cue')))
        self.assertNotIn('Manage_EmbassyOffice_Room', ET.tostring(cue, encoding='unicode'))

    def test_the_world_opens_once(self):
        """Agents, their management and the actions are one for the game: each step is signalled only while it waits, and a
        player 1 who came by X4's story keeps what the story gave."""
        for k in (1, 2):
            cue, _ = self.embassy(k)
            for step in (ru.AGENTS, ru.MANAGEMENT, ru.ACTIONS):
                asked = [d for d in cue.iter('do_if') if [c for c in list(d) if c.get('cue') == step]]
                self.assertEqual([d.get('value') for d in asked], [f'{step}.state == cuestate.waiting'])
                # in a frame of its own, nobody's: an instant one would make the agents' steps this player's for good
                self.assertEqual([c.tag for c in cue.iter() if c.get('cue') == step], ['signal_cue'])
            story = [d for d in cue.iter('do_if') if 'by=story' in ''.join(t.get('text') for t in d.findall('debug_text'))]
            self.assertEqual(len(story), 1 if k == 1 else 0)
            if story:
                self.assertEqual(story[0].get('value'), f'{ru.AGENTS}.state == cuestate.complete and not @global.$X4LAN_Embassy.keys.count'
                                 ' and not @global.$X4LAN_EmbassyAsked')
            # whoever asks X4 for the agents says so with the same step: at a later pass, of his or of player 1's key, they are
            # done and must not be taken for the story's (dip-old-0297d8: player 1 stood there without X4's two marks)
            asks = next(d for d in cue.iter('do_if') if [c for c in list(d) if c.get('cue') == ru.AGENTS])
            self.assertIn(('global.$X4LAN_EmbassyAsked', 'true'), [(v.get('name'), v.get('exact')) for v in asks.findall('set_value')])

    def test_no_headquarters_script_no_research_to_pay_for(self):
        """With a company of its own and no copy of the headquarters' script (a session made without one) the key has no
        room to open: the research is not offered there, and an older save's list loses it until the copy is there."""
        self.assertEqual(ru.NEEDS_COPY, ('research_diplomacy_network',))
        for k in (2, 8):
            text = ru.slot_md(k)
            ET.fromstring(text.encode())
            none = f"@global.$X4LAN_Companies.{{'$x4lan_player{k}'}} == true and not @md.X4Ep1_Mentor_Subscriptions_P{k}.UnlockResearch"
            earn = text[text.index('<cue name="Earn_embassy"'):]
            self.assertIn(f'and not ({none})', earn[:earn.index('</conditions>')])
            closed = text[text.index('<cue name="Closed_research_diplomacy_network" instantiate="true" checkinterval="30s">'):]
            closed = closed[:closed.index('</cue>')]
            self.assertIn(f'== player.entity and {none}"/>', closed)
            self.assertIn('exists and not ware.research_diplomacy_network.research.unlocked"/>', closed)
            self.assertNotIn('$Earned', closed)                  # still earned: Keep gives it back with the copy
            keep = text[text.index('<cue name="Keep"'):]
            self.assertIn(f"not (['research_diplomacy_network'].indexof.{{$Item}} and {none})", keep[:keep.index('</cue>')])

    def test_a_key_that_hangs_is_seen_in_a_report(self):
        for k in (1, 2):
            cue, _ = self.embassy(k)
            says = [d.get('value') for d in cue.iter('do_if') if [t for t in d.findall('debug_text') if 'EMBASSY_WAITS' in t.get('text')]]
            self.assertEqual(says, ['Slot.$EmbassyWaits le 6 or Slot.$EmbassyWaits % 60 == 0'])   # a minute, then every ten

    def test_more_agents_are_offered_behind_the_own_embassy(self):
        text = ru.slot_md(4)
        for name in ('agentslot_01', 'agentslot_02'):
            cue = text[text.index(f'<cue name="Earn_{name}"'):]
            cue = cue[:cue.index('</conditions>')]
            self.assertIn("@global.$X4LAN_Companies.{'$x4lan_player4'} == true and @global.$X4LAN_Embassy.{4}", cue)

    def test_kept_after_a_continue(self):
        text = ru.slot_md(2)
        keep = text[text.index('<cue name="Keep"'):]
        self.assertIn('instantiate="true" checkinterval="30s"', keep[:keep.index('>')])
        self.assertIn('not player.encyclopedia.researchables.{$Item}.exists', keep)
        self.assertIn('<add_encyclopedia_entry type="researchables" item="$Item"/>', keep)

    def test_the_pages_tab_comes_back_to_a_world_that_lost_its_value(self):
        # The value X4's story sets and the page's tab asks for, in the book of the player whose own story is that far.
        core = (ROOT / 'tools' / 'dev' / 'native_gate_ui_build_core.lua').read_text(encoding='utf-8')
        self.assertIn(f"K.RESEARCH_MARK='{ru.OPEN_MARK}'", core)
        for k in ru.SLOTS:
            cue = ET.fromstring(ru.slot_md(k)).find(".//cue[@name='Mark']")
            self.assertEqual(cue.find('conditions/check_value').get('value'),
                             f'@global.$X4LAN_Players.{{{k}}} == player.entity and '
                             f'@md.X4Ep1_Mentor_Subscriptions_P{k}.UnlockResearch.state == cuestate.complete and '
                             'not @player.entity.$x4ep1_hq_research_unlocked')
            self.assertEqual([(e.get('name'), e.get('exact')) for e in cue.iter('set_value')],
                             [('player.entity.$x4ep1_hq_research_unlocked', 'true')])
        self.assertNotIn('"Mark"', ru.world_md())       # X4 keeps its own player's book

    def test_world_research_x4_takes_back_leaves_every_company(self):
        """X4LAN_ResearchP1 (X4's player's frames) writes what X4's player knows and has researched of WORLD; slot k's Forget
        takes out of its own list what X4's player no longer knows, and the research when X4's player's library lost it
        too (X4's crisis removes both at its end). Nothing else of slot k's list is touched."""
        self.assertEqual(ru.WORLD, ('research_xenon_crisis_01', 'research_xenon_crisis_02'))
        world = ru.world_md()
        self.assertIn('<mdscript name="X4LAN_ResearchP1"', world)
        for w in ru.WORLD:
            self.assertIn(f"<set_value name=\"global.$X4LAN_ResearchWorld.{{'${w}'}}\" exact=\"[player.encyclopedia.researchables"
                          f".{{'{w}'}}.exists, ware.{w}.research.unlocked]\"/>", world)
        self.assertNotIn('remove_', world)                       # X4's player's list is X4's own
        for k in (2, 7):
            text = ru.slot_md(k)
            forget = text[text.index('<cue name="Forget"'):]
            forget = forget[:forget.index('</cue>')]
            self.assertIn(f'@global.$X4LAN_Players.{{{k}}} == player.entity and typeof @global.$X4LAN_ResearchWorld == datatype.table',
                          forget)
            for w in ru.WORLD:
                at = f"global.$X4LAN_ResearchWorld.{{'${w}'}}"
                block = forget[forget.index(f'typeof @{at} == datatype.list'):]
                block = block[:block.index('RESEARCH_FORGOT')]
                self.assertIn(f"not {at}.{{1}} and player.encyclopedia.researchables.{{'{w}'}}.exists", block)
                self.assertIn(f"<remove_encyclopedia_entry type=\"researchables\" item=\"'{w}'\"/>", block)
                self.assertIn(f'<set_value name="$Undone" exact="ware.{w}.research.unlocked and not {at}.{{2}}"/>', block)
                self.assertIn(f'<do_if value="$Undone">\n        <remove_research ware="ware.{w}"/>', block)
            self.assertEqual(forget.count('remove_encyclopedia_entry'), len(ru.WORLD))
            # the world research, and what opens nothing without a headquarters' script
            self.assertEqual(text.count('<remove_'), 2 * len(ru.WORLD) + len(ru.NEEDS_COPY))

    def test_the_research_open_rule_is_the_timelines_one(self):
        for k in range(2, 9):
            self.assertEqual(ru.research_open(k), tl.research_open(k))


class Earned(unittest.TestCase):
    """What the kit and the sync do not copy from X4's player's list: every research our per-player scripts give, and
    the stock stories' that a player earns; never a world research."""

    def test_the_per_player_scripts_research_is_earned(self):
        mine = {u['research'] for u in ru.UNLOCKS} | {s['research'] for s in tl.SHIPS if s['research']}
        self.assertEqual(mine - earned(), set())

    def test_the_stories_research_is_earned_and_the_world_research_is_not(self):
        for ware in ('research_warp_hq_01', 'research_warp_hq_02', 'research_agentslot_01',
                     'research_agentslot_02', 'research_interference_network', 'research_module_welfare_1',
                     'research_module_welfare_1_pre', 'research_module_welfare_2', 'research_module_welfare_2_pre',
                     'research_erlking_core', 'research_condensate_sample'):
            self.assertIn(ware, earned())
        for ware in ('research_xenon_crisis_01', 'research_xenon_crisis_02', 'research_mod_engine_mk1', 'research_teleportation'):
            self.assertNotIn(ware, earned())
        self.assertEqual(set(ru.WORLD) & earned(), set())     # the sync gives them; Forget takes them back

    def test_nothing_a_new_game_knows_is_earned(self):
        """The researchables of the player in a new game's save (X4 634655, the discover start, read 19 Dec): every company
        has them from its start, so none is left out of the kit."""
        fresh = ('research_mod_engine_mk1 research_mod_engine_mk2 research_mod_engine_mk3 research_mod_engine_pre '
                 'research_mod_shield_mk1 research_mod_shield_mk2 research_mod_shield_mk3 research_mod_shield_pre '
                 'research_mod_ship_mk1 research_mod_ship_mk2 research_mod_ship_mk3 research_mod_ship_pre research_mod_weapon_mk1 '
                 'research_mod_weapon_mk2 research_mod_weapon_mk3 research_mod_weapon_pre research_module_defence research_module_dock '
                 'research_module_habitation research_module_production research_module_storage research_seta research_seta_pre '
                 'research_teleportation research_teleportation_range_01 research_teleportation_range_02 '
                 'research_teleportation_range_03').split()
        self.assertEqual(len(fresh), 27)
        self.assertEqual(set(fresh) & earned(), set())


class Wiring(unittest.TestCase):
    def test_the_probe_names_each_slots_script(self):
        # slot 1's too: X4LAN_ResearchP1 reads X4's player's world research in X4's player's frames
        self.assertIn("for k=1,8 do named[#named+1]=k..'='..tostring(gate.mpp_first('X4LAN_ResearchP'..k,k)) end", PROBE)
        at = PROBE.index("gate.mpp_first('X4LAN_ResearchP'..k,k)")
        self.assertIn("if cfg.native_gate_missions_per_player==true and gate.mpp_first then", PROBE[at - 400:at])

    def test_the_stock_stories_are_player_1s_with_own_companies(self):
        """Factions mode: the stock stories X4LAN_ResearchP<k> stands in for are slot 1's by name, so the forward of the
        scripts nobody owns no longer hands them player k's events (player 2's shard pickup unhid it for player 1).
        Coop: unnamed (one company: anyone's pickup is the company's; the stock story's notice goes to the picker)."""
        at = PROBE.index("gate.mpp_first('X4LAN_ResearchP'..k,k)")
        block = PROBE[at:PROBE.index("log('RESEARCH_SLOTS_ARMED", at)]
        names = '{' + ','.join(f"'{n}'" for n in ru.STOCK_FIRST) + '}'
        self.assertIn("local plan=cfg.native_gate_player_identity_plan\n"
                      "   if type(plan)=='table' and plan.mode=='factions' then\n"
                      f"    for _,name in ipairs{names} do named[#named+1]=name..'='..tostring(gate.mpp_first(name,1)) end", block)
        self.assertEqual(ru.STOCK_FIRST, ('Story_Research_Xen_Equipment', 'Story_Research_Cypher'))

    def test_every_overlay_ships_it(self):
        with tempfile.TemporaryDirectory() as tmp:
            defaults.ship_cover_slots(tmp)
            for k in range(1, 9):
                self.assertTrue((Path(tmp) / f'md/x4lan_research_p{k}.xml').is_file())


if __name__ == '__main__':
    unittest.main()
