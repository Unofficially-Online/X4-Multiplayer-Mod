"""A player's own custom start (src/lockstep/launcher/customstarts.py): the editor save read from the player's own profile,
cut to a start card by the whitelist, checked again as received, refused by name for content the session's game data
lacks or over the host's rules, and made a slot's start by the stock per-player path (newsession.apply_cards ->
native_gate_session_start.build_spec). Synthetic editor saves; the session spec with X4LAN_GAMEDATA (the unpacked game
data of X4 9.00, read only). Unit tests only: not evidence of behaviour in the game."""
import copy
import gzip
import json
import os
from pathlib import Path
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools/dev'))
from lockstep.launcher import customstarts, newsession  # noqa: E402
from lockstep.launcher.profile import STATION_PLANS  # noqa: E402
import native_gate_gamestarts as gamestarts  # noqa: E402
import native_gate_session_start as session_start  # noqa: E402

GAMEDATA = os.environ.get('X4LAN_GAMEDATA')

EDITOR_SAVE = """<?xml version="1.0" encoding="utf-8"?>
<gamestarts>
  <gamestart id="custom_budgeted" name="My fighter" image="gamestart_custom_01" tags="customeditor budget">
    <location galaxy="xu_ep2_universe_macro" sector="cluster_14_sector001_macro">
      <position x="12000" y="0" z="-3000"/>
      <rotation yaw="90" pitch="0" roll="0"/>
    </location>
    <player macro="character_player_custom_f_asi_macro" female="true" money="50000" name="Me">
      <ship macro="ship_arg_s_scout_01_a_macro">
        <loadout>
          <macros>
            <engine macro="engine_arg_s_travel_01_mk2_macro" path="../con_engine_01"/>
            <weapon macro="weapon_gen_s_laser_01_mk1_macro" path="../con_primaryweapon_01" optional="1"/>
            <shield macro="shield_arg_s_standard_01_mk1_macro" path="../con_shield_01"/>
          </macros>
          <ammunition><ammunition macro="countermeasure_flares_01_macro" exact="4"/></ammunition>
          <software><software ware="software_trademk1"/></software>
          <virtualmacros><thruster macro="thruster_gen_s_allround_01_mk1_macro"/></virtualmacros>
        </loadout>
        <modification paint="paintmod_0006"/>
      </ship>
      <inventory><ware ware="software_scannerobjectmk3" amount="2"/></inventory>
      <blueprints><ware ware="paintmod_0048"/></blueprints>
      <knownspace><space sector="cluster_14_sector001_macro"/></knownspace>
      <encyclopedia><entry type="warebasket" ref="research_gamestart_common"/></encyclopedia>
      <theme paint="painttheme_player_01"/>
    </player>
    <universe><factions><relations><relation faction="player" otherfaction="argon" relation="0.5"/></relations></factions></universe>
    <budget><money><states><state ref="base_budget" value="0" score="30000000"/></states></money></budget>
  </gamestart>
</gamestarts>
"""
MACROS = {'ship_arg_s_scout_01_a_macro', 'engine_arg_s_travel_01_mk2_macro', 'weapon_gen_s_laser_01_mk1_macro',
          'shield_arg_s_standard_01_mk1_macro', 'countermeasure_flares_01_macro', 'thruster_gen_s_allround_01_mk1_macro'}
WARES = {'software_trademk1', 'paintmod_0006', 'software_scannerobjectmk3', 'paintmod_0048'}
# The same save as X4's editor writes it with two stations: one of a building plan the player drew (player_...), one of the
# game's own (the form measured on 27 Dec). Neither is in the card.
STATIONS = """      <property>
        <station id="station0" macro="station_gen_factory_base_01_macro" name="Mine">
          <location sector="cluster_14_sector001_macro"><position x="60000" z="-60000"/></location>
          <construction ref="player_1700000001"/>
        </station>
        <station id="station1" macro="station_gen_factory_base_01_macro" name="Theirs">
          <location sector="cluster_14_sector001_macro"><position x="60000" z="60000"/></location>
          <construction ref="arg_administration"/>
        </station>
      </property>
"""
WHOLE_SAVE = EDITOR_SAVE.replace('    </player>\n', STATIONS + '    </player>\n')
OWN_PLANS = """<?xml version="1.0" encoding="utf-8"?>
<plans>
  <plan id="player_1700000001" name="My plan"><entry index="1" macro="hab_arg_s_01_macro"/></plan>
  <plan id="player_1700000002" name="Another"><entry index="1" macro="hab_arg_m_01_macro"/></plan>
</plans>
"""


def card():
    return customstarts.make_card(EDITOR_SAVE, 'My fighter')


class CardTest(unittest.TestCase):
    def test_the_editor_save_is_cut_to_the_players_own_parts_and_the_rest_is_named(self):
        c = card()
        self.assertEqual((c['card'], c['name'], c['base']), (1, 'My fighter', 'custom_budgeted'))
        self.assertIn('ship_arg_s_scout_01_a_macro', c['xml'])
        self.assertIn('money="50000"', c['xml'])
        for gone in ('knownspace', 'encyclopedia', 'budget', 'character_player', 'customeditor', 'theme'):
            self.assertNotIn(gone, c['xml'])
        self.assertEqual(c['dropped'], ['gamestart/budget', 'gamestart/player/encyclopedia', 'gamestart/player/knownspace',
                                        'gamestart/player/theme'])
        self.assertEqual(customstarts.player_relations(c), {'argon': 0.5})   # the player's own relations travel
        self.assertEqual(customstarts.check_card(json.loads(json.dumps(c))), c)

    def test_real_editor_saves_are_read_as_x4_writes_them(self):
        # X4's own Custom Game Start editor Save (ExportCustomGameStart, live 18 Dec, run sce2, a test profile): galaxy="",
        # a <ship> without its macro (the base start's own ship kept), inventory without amount, the player's relations
        fixtures = ROOT / 'tests/fixtures/customstarts'
        host, joiner, plain = (customstarts.load_card(fixtures / f'editor_{n}.xml') for n in ('sce_host', 'sce_joiner', 'plain'))
        for c in (host, joiner, plain):
            self.assertEqual(c['base'], 'custom_budgeted')
            self.assertEqual(c['dropped'], ['gamestart/player/knownspace', 'gamestart/player/theme'])
            self.assertNotIn('galaxy=', c['xml'])
            self.assertEqual(customstarts.check_card(json.loads(json.dumps(c))), c)
        self.assertEqual((host['name'], customstarts.summary(host)), ('editor_sce_host', {'ship': '', 'money': 345678}))
        self.assertEqual(customstarts.player_relations(host), {'paranid': 0.32, 'teladi': -0.32})
        self.assertEqual(customstarts.player_relations(joiner), {'paranid': -0.32, 'teladi': 0.32})
        self.assertEqual(customstarts.player_relations(plain), {})
        root = __import__('xml.etree.ElementTree', fromlist=['x']).fromstring(joiner['xml'])
        self.assertEqual(root.find('location').get('sector'), 'cluster_14_sector001_macro')
        self.assertEqual([(w.get('ware'), w.get('amount')) for w in root.findall('player/inventory/ware')],
                         [('inv_advancedtargetingmodule', None)])
        self.assertEqual([w.get('ware') for w in root.findall('player/blueprints/ware')], ['engine_arg_s_combat_01_mk1'])
        self.assertEqual(len(root.findall('player/ship/loadout/macros/*')), 5)
        self.assertEqual(len(root.findall('player/ship/loadout/ammunition/ammunition')), 2)
        # the host fills the ship's macro from the base start's own ship, as X4's import keeps it
        import xml.etree.ElementTree as ET
        stock = ET.fromstring('<gamestart id="custom_budgeted"><player><ship macro="ship_arg_s_scout_01_a_macro"/></player></gamestart>')
        full = customstarts.with_base_ship(joiner, stock)
        self.assertEqual(customstarts.summary(full)['ship'], 'ship_arg_s_scout_01_a_macro')
        self.assertEqual(customstarts.check_card(full), full)
        self.assertIs(customstarts.with_base_ship(full, stock), full)
        with self.assertRaises(customstarts.CardError):
            customstarts.with_base_ship(joiner, None)

    def test_a_received_card_is_checked_field_by_field(self):
        for change, words in ((lambda c: c.update(sha256='0' * 64), 'damaged'),
                              (lambda c: c.update(extra=1), 'unknown card fields'),
                              (lambda c: c.update(base='x4ep1_gamestart_fight'), "not one of X4's custom starts"),
                              (lambda c: c.update(card=2), 'not a start card'),
                              (lambda c: c.update(xml=c['xml'].replace('<inventory>', '<research><ware ware="a"/></research><inventory>')),
                               'damaged')):
            c = card()
            change(c)
            with self.assertRaises(customstarts.CardError) as caught:
                customstarts.check_card(c)
            self.assertIn(words, str(caught.exception))

    def test_a_card_with_parts_outside_the_whitelist_is_refused_even_with_a_matching_sha(self):
        import hashlib
        c = card()
        c['xml'] = c['xml'].replace('<inventory>', '<research><ware ware="a" /></research><inventory>')
        c['sha256'] = hashlib.sha256(c['xml'].encode()).hexdigest()
        with self.assertRaises(customstarts.CardError) as caught:
            customstarts.check_card(c)
        self.assertIn('research is not part of a start card', str(caught.exception))
        c = card()
        c['xml'] = c['xml'].replace('money="50000"', 'money="5e4"')
        c['sha256'] = hashlib.sha256(c['xml'].encode()).hexdigest()
        with self.assertRaises(customstarts.CardError) as caught:
            customstarts.check_card(c)
        self.assertIn('money', str(caught.exception))

    def test_unsafe_or_unusable_saves_are_refused(self):
        for text, words in ((EDITOR_SAVE.replace('<gamestarts>', '<!DOCTYPE x [<!ENTITY a "b">]><gamestarts>'), 'entities'),
                            (EDITOR_SAVE.replace('custom_budgeted', 'x4ep1_gamestart_fight'), 'no custom game start'),
                            (EDITOR_SAVE.replace('sector="cluster_14_sector001_macro">', 'sector="cluster_14_sector001_macro" station="s1">'),
                             'docked'),
                            (EDITOR_SAVE.replace('ship macro="ship_arg_s_scout_01_a_macro"', 'ship macro="a b"'), 'not a valid value'),
                            ('<gamestarts><gamestart id="custom_creative"><location sector="s"/><player money="1"/></gamestart></gamestarts>',
                             'no ship'),
                            ('<gamestarts', 'not readable')):
            with self.assertRaises(customstarts.CardError, msg=words) as caught:
                customstarts.make_card(text, 'x')
            self.assertIn(words, str(caught.exception))
        big = EDITOR_SAVE.replace('<blueprints>', '<blueprints>' + '<ware ware="paintmod_0048"/>' * 3900)
        with self.assertRaises(customstarts.CardError) as caught:
            customstarts.make_card(big, 'x')
        self.assertIn('KiB', str(caught.exception))

    def test_own_cards_lists_this_profiles_editor_saves_with_their_state(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / customstarts.FOLDER
            folder.mkdir()
            (folder / 'My fighter.xml').write_text(EDITOR_SAVE, encoding='utf-8')
            with gzip.open(folder / 'Packed.xml.gz', 'wt', encoding='utf-8') as out:
                out.write(EDITOR_SAVE.replace('custom_budgeted', 'custom_creative'))
            (folder / 'Broken.xml').write_text('<gamestarts>', encoding='utf-8')
            (folder / 'notes.txt').write_text('x', encoding='utf-8')
            rows = customstarts.own_cards(tmp)
            # the shown name: the one the editor stored in the file (Packed.xml.gz holds 'My fighter'), else the file's
            self.assertEqual([(r['name'], r['file'], bool(r['card']), bool(r['refused'])) for r in rows],
                             [('Broken', 'Broken.xml', False, True), ('My fighter', 'My fighter.xml', True, False),
                              ('My fighter', 'Packed.xml.gz', True, False)])
            on = {customstarts.SWITCH_ENV: '1', customstarts.MY_CARD_ENV: 'Packed'}
            self.assertEqual(customstarts.my_card(on, profile=tmp)['base'], 'custom_creative')   # by its file name
            with self.assertRaisesRegex(customstarts.CardError, "'Broken': not readable XML"):
                customstarts.my_card(dict(on, **{customstarts.MY_CARD_ENV: 'Broken'}), profile=tmp)
            self.assertEqual(rows[2]['card']['base'], 'custom_creative')
            self.assertEqual(customstarts.load_card(folder / 'My fighter.xml'), card())
            (Path(tmp) / 'c.json').write_text(json.dumps(card()), encoding='utf-8')
            self.assertEqual(customstarts.load_card(Path(tmp) / 'c.json'), card())
        self.assertEqual(customstarts.own_cards(Path(tmp) / 'none'), [])

    def test_own_cards_from_scans_singleplayer_and_multiplayer_profiles_with_mtime_dedupe(self):
        from unittest import mock
        with tempfile.TemporaryDirectory() as tmp:
            sp = Path(tmp) / '123456'
            mp = Path(tmp) / '45850'
            (sp / customstarts.FOLDER).mkdir(parents=True)
            (mp / customstarts.FOLDER).mkdir(parents=True)
            sp_only = EDITOR_SAVE.replace('name="My fighter"', 'name="SP Only"').replace('money="50000"', 'money="11111"')
            mp_only = EDITOR_SAVE.replace('name="My fighter"', 'name="MP Only"').replace('money="50000"', 'money="22222"')
            shared_old = EDITOR_SAVE.replace('name="My fighter"', 'name="Shared"').replace('money="50000"', 'money="33333"')
            shared_new = EDITOR_SAVE.replace('name="My fighter"', 'name="shared"').replace('money="50000"', 'money="99999"')
            (sp / customstarts.FOLDER / 'sp_only.xml').write_text(sp_only, encoding='utf-8')
            (mp / customstarts.FOLDER / 'mp_only.xml').write_text(mp_only, encoding='utf-8')
            p_old = sp / customstarts.FOLDER / 'shared.xml'
            p_new = mp / customstarts.FOLDER / 'shared_mp.xml'
            p_old.write_text(shared_old, encoding='utf-8')
            p_new.write_text(shared_new, encoding='utf-8')
            os.utime(p_old, (1700000000, 1700000000))
            os.utime(p_new, (1700000500, 1700000500))

            rows = customstarts.own_cards_from([sp, mp])
            by_lower = {r['name'].lower(): r for r in rows}
            self.assertEqual(sorted(by_lower), ['mp only', 'shared', 'sp only'])
            self.assertEqual(customstarts.summary(by_lower['shared']['card'])['money'], 99999)
            self.assertEqual(customstarts.summary(by_lower['mp only']['card'])['money'], 22222)
            self.assertEqual(customstarts.summary(by_lower['sp only']['card'])['money'], 11111)

            # my_card() with profile=None discovers cards saved in multiplayer profile 45850 too
            with mock.patch.object(customstarts, 'own_profiles', return_value=[sp, mp]):
                picked_mp = customstarts.my_card({customstarts.SWITCH_ENV: '1', customstarts.MY_CARD_ENV: 'MP Only'})
                self.assertEqual(customstarts.summary(picked_mp)['money'], 22222)
                picked_shared = customstarts.my_card({customstarts.SWITCH_ENV: '1', customstarts.MY_CARD_ENV: 'Shared'})
                self.assertEqual(customstarts.summary(picked_shared)['money'], 99999)

    def test_lobby_picks_refuses_blank_custom_editor_templates(self):
        allowed = {'custom_creative': 'Custom Game (Creative)', 'custom_budgeted': 'Custom Game (Budgeted)',
                   'x4ep1_gamestart_discover': 'Discover'}
        rows = [{'slot': 2, 'card': customstarts.pick_card('custom_creative')},
                {'slot': 3, 'card': customstarts.pick_card('custom_budgeted')},
                {'slot': 4, 'card': customstarts.pick_card('x4ep1_gamestart_discover')}]
        taken, refused = customstarts.lobby_picks(rows, 1, allowed)
        self.assertEqual(taken, {4: 'x4ep1_gamestart_discover'})
        self.assertEqual(len(refused), 2)
        self.assertTrue(all('blank custom editor template' in note for note in refused))

    def test_the_cards_are_on_unless_the_switch_says_0(self):
        self.assertTrue(customstarts.switch_on({}))
        for off in ('0', 'off', 'false', 'no'):
            self.assertFalse(customstarts.switch_on({customstarts.SWITCH_ENV: off}))

    def test_the_host_takes_the_lobby_rows_cards_by_its_rules(self):
        good = card()
        creative = customstarts.make_card(EDITOR_SAVE.replace('custom_budgeted', 'custom_creative'), 'Creative')
        bad = dict(good, sha256='0' * 64)
        rows = [{'slot': 1, 'card': good}, {'slot': 2, 'card': good}, {'slot': 3, 'card': creative},
                {'slot': 4, 'card': bad}, {'slot': 5}]
        rules = customstarts.host_rules({customstarts.SWITCH_ENV: '1'})   # nothing chosen: creative starts too
        self.assertEqual(rules, {'cards': True, 'creative': True, 'budget': None, 'relations': True,
                                 'relation_points': None})
        taken, refused = customstarts.lobby_cards(rows, 1, rules)
        self.assertEqual(taken, {2: good, 3: creative})
        self.assertEqual(len(refused), 1)
        self.assertIn('player 4 is not a valid card', refused[0])
        for chosen in ('no', 'off', '0', 'False'):   # the host's choice 'budgeted only'
            rules = customstarts.host_rules({customstarts.SWITCH_ENV: '1', 'X4LS_CARDS_CREATIVE': chosen})
            taken, refused = customstarts.lobby_cards(rows, 1, rules)
            self.assertEqual(taken, {2: good})
            self.assertIn('player 3 is a creative start', refused[0])
        rules = customstarts.host_rules({customstarts.SWITCH_ENV: '1', 'X4LS_CARDS_CREATIVE': 'yes'})
        self.assertEqual(set(customstarts.lobby_cards(rows, 1, rules)[0]), {2, 3})
        off = customstarts.host_rules({customstarts.SWITCH_ENV: '0'})
        taken, refused = customstarts.lobby_cards(rows, 1, off)
        self.assertEqual(taken, {})
        self.assertIn('the host allows no custom starts', refused[0])
        self.assertEqual(customstarts.host_rules({'X4LS_CARDS_BUDGET': '1,000'})['budget'], 1000)

    def test_my_card_is_sent_only_with_the_switch_and_a_chosen_name(self):
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / customstarts.FOLDER
            folder.mkdir()
            (folder / 'My fighter.xml').write_text(EDITOR_SAVE, encoding='utf-8')
            on = {customstarts.SWITCH_ENV: '1', customstarts.MY_CARD_ENV: 'my FIGHTER'}
            self.assertIsNone(customstarts.my_card({customstarts.SWITCH_ENV: '0', customstarts.MY_CARD_ENV: 'My fighter'}, profile=tmp))   # switch off
            self.assertIsNone(customstarts.my_card({customstarts.SWITCH_ENV: '1'}, profile=tmp))             # none chosen
            self.assertEqual(customstarts.my_card(on, profile=tmp), card())
            path = {customstarts.SWITCH_ENV: 'on', customstarts.MY_CARD_ENV: str(folder / 'My fighter.xml')}
            self.assertEqual(customstarts.my_card(path, profile=None), card())
            with self.assertRaisesRegex(customstarts.CardError, "'Other' is not in"):
                customstarts.my_card(dict(on, **{customstarts.MY_CARD_ENV: 'Other'}), profile=tmp)

    def test_content_the_session_lacks_is_refused_by_name(self):
        c = card()
        self.assertIsNone(customstarts.content_refusal(c, 2, MACROS, WARES))
        why = customstarts.content_refusal(c, 2, MACROS - {'ship_arg_s_scout_01_a_macro'}, WARES - {'paintmod_0048'},
                                           ('ego_dlc_x', 'some_mod'))
        self.assertEqual(why, "the custom start 'My fighter' of player 2 names what this game's data does not have: macro "
                              'ship_arg_s_scout_01_a_macro, ware paintmod_0048 (the session runs: base game and DLCs, mods '
                              "ego_dlc_x, some_mod; a mod's content needs that mod in the session)")

    def test_the_hosts_rules_cards_creative_and_budget(self):
        c = card()
        price = {'ship_scout': 100000, 'software_trademk1': 5000, 'software_scannerobjectmk3': 1000, 'paintmod_0048': 10,
                 'flares': 50}
        by_macro = {'ship_arg_s_scout_01_a_macro': 'ship_scout', 'countermeasure_flares_01_macro': 'flares'}
        self.assertEqual(customstarts.card_value(c, price, by_macro), 50000 + 100000 + 5000 + 2 * 1000 + 10 + 4 * 50)
        on = {'cards': True, 'creative': False, 'budget': None}
        self.assertIsNone(customstarts.rules_refusal(c, 3, on))
        self.assertIn('allows no custom starts', customstarts.rules_refusal(c, 3, dict(on, cards=False)))
        self.assertEqual(customstarts.rules_refusal(c, 3, dict(on, budget=150000), price, by_macro),
                         "the custom start 'My fighter' of player 3 is worth 157,210 Cr: the host allows 150,000 Cr")
        creative = customstarts.make_card(EDITOR_SAVE.replace('custom_budgeted', 'custom_creative'), 'Free')
        self.assertIn('creative start', customstarts.rules_refusal(creative, 2, on))
        self.assertIsNone(customstarts.rules_refusal(creative, 2, dict(on, creative=True)))

    def test_only_the_players_own_relations_travel(self):
        rows = ('<relation faction="player" otherfaction="argon" relation="-0.32"/>'
                '<relation faction="teladi" otherfaction="player" relation="0.1"/>'
                '<relation faction="argon" otherfaction="xenon" relation="-1"/>'
                '<relation faction="player" otherfaction="argon" relation="1"/>')
        text = EDITOR_SAVE.replace('<relation faction="player" otherfaction="argon" relation="0.5"/>', rows).replace(
            '<universe>', '<universe><god enabled="false"/>')
        c = customstarts.make_card(text, 'Rows')
        self.assertEqual(customstarts.player_relations(c), {'argon': -0.32, 'teladi': 0.1})   # the first row per faction
        self.assertEqual(c['dropped'], ['gamestart/budget', 'gamestart/player/encyclopedia', 'gamestart/player/knownspace',
                                        'gamestart/player/theme', 'gamestart/universe/factions/relations/relation (a second '
                                        'or empty row)', 'gamestart/universe/factions/relations/relation between other '
                                        'factions', 'gamestart/universe/god'])
        self.assertEqual(customstarts.check_card(json.loads(json.dumps(c))), c)
        # no relations of its own: no <universe> in the card at all
        none = customstarts.make_card(text.replace(rows, '<relation faction="argon" otherfaction="xenon" relation="-1"/>'), 'N')
        self.assertNotIn('<universe', none['xml'])
        self.assertEqual(customstarts.player_relations(none), {})
        # a received card with another faction's row, or a value out of range, is refused
        for bad, words in (('otherfaction="player"', 'not one of the player'), ('relation="-0.32"', 'not a valid value')):
            forged = dict(c, xml=c['xml'].replace(bad, {'otherfaction="player"': 'otherfaction="xenon"',
                                                       'relation="-0.32"': 'relation="-3"'}[bad], 1))
            forged['sha256'] = __import__('hashlib').sha256(forged['xml'].encode('utf-8')).hexdigest()
            with self.assertRaises(customstarts.CardError) as caught:
                customstarts.check_card(forged)
            self.assertIn(words, str(caught.exception))

    def test_relations_per_company_and_the_hosts_in_a_shared_company(self):
        c = card()
        on = {'cards': True, 'creative': False, 'budget': None, 'relations': True, 'relation_points': None}
        self.assertIsNone(customstarts.relations_note(c, 2, 'factions', on))          # own companies: its own
        self.assertIsNone(customstarts.relations_note(c, 1, 'coop', on))              # the host's start decides
        self.assertEqual(customstarts.relations_note(c, 2, 'coop', on),
                         "the custom start 'My fighter' of player 2: faction relations are the host's in a shared-company game")
        self.assertIn('does not allow own faction relations', customstarts.relations_note(c, 2, 'factions', dict(on, relations=False)))
        plain = customstarts.make_card(EDITOR_SAVE.replace('relation="0.5"', 'relation="0.5" x="1"').replace(
            '<relation faction="player" otherfaction="argon" relation="0.5" x="1"/>', ''), 'Plain')
        self.assertIsNone(customstarts.relations_note(plain, 2, 'coop', on))         # nothing to say without relations

    def test_relations_cost_the_budgeted_editors_points(self):
        import xml.etree.ElementTree as ET
        stock = ET.fromstring('<gamestart id="custom_budgeted"><budget><relations><parameters><relations>'
                              '<relation relation="0.00064" factor="1"/><relation relation="0.0032" factor="5"/>'
                              '<relation relation="0.1" factor="100"/><relation relation="1.0" factor="1000"/>'
                              '</relations></parameters></relations></budget></gamestart>')
        factors = customstarts.relation_factors(stock)
        self.assertEqual(factors, [(0.00064, 1), (0.0032, 5), (0.1, 100), (1.0, 1000)])
        c = card()   # argon 0.5: the 0.1 level reached
        self.assertEqual(customstarts.relation_points(c, factors), 100)
        war = customstarts.make_card(EDITOR_SAVE.replace('relation="0.5"', 'relation="-0.32"'), 'War')
        self.assertEqual(customstarts.relation_points(war, factors), 0)   # a lowered relation costs nothing
        on = {'cards': True, 'creative': False, 'budget': None, 'relation_points': 99}
        self.assertEqual(customstarts.rules_refusal(c, 2, on, factors=factors),
                         "the custom start 'My fighter' of player 2: its faction relations cost 100 relation points "
                         "(X4's budgeted editor): the host allows 99")
        self.assertIsNone(customstarts.rules_refusal(c, 2, dict(on, relation_points=100), factors=factors))
        self.assertIsNone(customstarts.rules_refusal(c, 2, dict(on, relation_points=None), factors=factors))

    def test_prices_read_the_wares_library(self):
        import xml.etree.ElementTree as ET
        root = ET.fromstring('<wares><ware id="ship_scout"><price min="1" average="90000" max="2"/>'
                             '<component ref="ship_arg_s_scout_01_a_macro"/></ware><ware id="x"/></wares>')
        price, by_macro = customstarts.prices({w.get('id'): w for w in root})
        self.assertEqual((price, by_macro), ({'ship_scout': 90000, 'x': 0}, {'ship_arg_s_scout_01_a_macro': 'ship_scout'}))


@unittest.skipUnless(GAMEDATA, 'needs X4LAN_GAMEDATA (the unpacked game data of X4 9.00, read only)')
class StockPathTest(unittest.TestCase):
    """The card's slot is made by the stock per-player path, as custom_creative's ship-only form for slots 2..N."""

    def options(self, tmp, **kw):
        path = Path(tmp) / 'My fighter.xml'
        path.write_text(EDITOR_SAVE, encoding='utf-8')
        base = dict(base_start='custom_creative', players=3, mode='coop', out=Path(tmp) / 'out', gate_dll=Path(tmp) / 'g.dll',
                    cards={2: path})
        base.update(kw)
        return newsession.NewSessionOptions(**base)

    def assert_standings(self, cat, kit, own):
        """The company's standings are those X4 gives player 1 who starts with this card: X4's own of a new player toward every
        faction, the card's list over them. With the list alone the company kept player 1's toward all others (28 Dec)."""
        rows = {row['faction']: row['value'] for row in kit['reputation']}
        self.assertEqual({faction: rows.get(faction) for faction in own}, own)
        others = {faction: round(value * 1000000) for faction, value in cat.standings().items() if faction not in own}
        self.assertEqual(others['antigone'], 0)
        self.assertLess(others['split'], 0)   # X4's own: no friend of a new player, and the card does not name them
        self.assertEqual(rows, {**others, **own})
        self.assertTrue(kit['own_standings'])

    def test_a_joiners_card_becomes_its_slots_ship_place_and_kit(self):
        cat = gamestarts.Catalog(GAMEDATA, GAMEDATA)
        with tempfile.TemporaryDirectory() as tmp:
            o = self.options(tmp)
            starts, omit, cards = newsession.apply_cards(o, cat, log=lambda *_: None, macros=MACROS)
        sid = 'card2_' + card()['sha256'][:8]
        self.assertEqual((starts, omit), ({2: sid}, {2: 'world,reputation'}))   # coop: the host's relations
        self.assertEqual(cards['2']['name'], 'My fighter')
        starts, omit = newsession.own_starts(newsession.NewSessionOptions(**dict(vars(o), starts=starts, omit=omit)), cat,
                                             log=lambda *_: None)
        self.assertEqual(starts, {2: sid, 3: 'custom_creative'})
        spec = session_start.build_spec(cat, 'custom_creative', 3, 'coop', starts, omit)
        two, three = spec['slots']['2'], spec['slots']['3']
        self.assertEqual(two['gamestart'], sid)
        self.assertEqual((two['hull']['macro'], two['hull']['sector'], two['hull']['x'], two['hull']['z'], two['hull']['yaw']),
                         ('ship_arg_s_scout_01_a_macro', 'cluster_14_sector001_macro', 12000, -3000, 90))
        self.assertEqual([e['macro'] for e in two['hull']['equipment']],
                         ['engine_arg_s_travel_01_mk2_macro', 'weapon_gen_s_laser_01_mk1_macro', 'shield_arg_s_standard_01_mk1_macro'])
        self.assertEqual(two['kit']['money'], 50000)
        self.assertEqual(two['kit']['inventory'], [{'ware': 'software_scannerobjectmk3', 'amount': 2}])
        self.assertEqual(two['kit'].get('blueprints'), ['paintmod_0048'])
        self.assertNotEqual(three['kit']['money'], 50000)   # slot 3 keeps the session start's own kit

    def test_own_companies_take_the_cards_relations_as_their_companys(self):
        cat = gamestarts.Catalog(GAMEDATA, GAMEDATA)
        with tempfile.TemporaryDirectory() as tmp:
            o = self.options(tmp, mode='factions')
            starts, omit, cards = newsession.apply_cards(o, cat, log=lambda *_: None, macros=MACROS)
            self.assertEqual(omit, {2: 'world'})
            self.assertEqual(cards['2']['relations'], {'argon': 0.5})
            spec = session_start.build_spec(cat, 'custom_creative', 3, 'factions', starts, omit)
            self.assert_standings(cat, spec['slots']['2']['kit'], {'argon': 500000})
            # the host's rule 'own relations: not allowed': the host's apply, with the notice
            notes = []
            o = self.options(tmp, mode='factions', card_rules={'cards': True, 'creative': True, 'budget': None,
                                                                'relations': False, 'relation_points': None})
            _, omit, cards = newsession.apply_cards(o, cat, log=notes.append, macros=MACROS)
            self.assertEqual(omit, {2: 'world,reputation'})
            self.assertIn('does not allow own faction relations', cards['2']['notice'])
            self.assertIn(cards['2']['notice'], notes)
            kit = session_start.build_spec(cat, 'custom_creative', 3, 'factions', starts, omit)['slots']['2']['kit']
            self.assertFalse({'reputation', 'own_standings'} & set(kit))   # a copy of player 1's, as the rule says

    def test_real_editor_saves_make_each_players_own_ship_place_money_and_relations(self):
        cat = gamestarts.Catalog(GAMEDATA, GAMEDATA)
        fixtures = ROOT / 'tests/fixtures/customstarts'
        with tempfile.TemporaryDirectory() as tmp:
            o = self.options(tmp, mode='factions', players=2, cards={1: fixtures / 'editor_sce_host.xml',
                                                                      2: fixtures / 'editor_sce_joiner.xml'})
        o2, import_start, record = newsession.host_card(o, cat, log=lambda *_: None)
        self.assertEqual(import_start[1], (fixtures / 'editor_sce_host.xml').read_text(encoding='utf-8'))  # as saved
        starts, omit, cards = newsession.apply_cards(o2, cat, log=lambda *_: None)
        self.assertEqual(omit, {2: 'world'})
        self.assertEqual(cards['2']['relations'], {'paranid': -0.32, 'teladi': 0.32})
        for made, n in ((record, 'host'), (cards['2'], 'joiner')):   # the number before the base start's ship was filled in
            self.assertEqual(made['sent'], customstarts.load_card(fixtures / f'editor_sce_{n}.xml')['sha256'])
            self.assertNotEqual(made['sent'], made['sha256'])
        spec = session_start.build_spec(cat, o2.base_start, 2, 'factions', starts, omit)
        two = spec['slots']['2']
        self.assertEqual((two['hull']['macro'], two['hull']['sector']), ('ship_arg_s_scout_01_a_macro', 'cluster_14_sector001_macro'))
        self.assertEqual(two['kit']['money'], 234567)
        self.assert_standings(cat, two['kit'], {'paranid': -320000, 'teladi': 320000})
        # one shared company: the host's relations, the joiner's notice; its ship, place and money stay
        notes = []
        _, omit, cards = newsession.apply_cards(newsession.NewSessionOptions(**dict(vars(o2), mode='coop')), cat, log=notes.append)
        self.assertEqual(omit, {2: 'world,reputation'})
        self.assertEqual(notes[0], "the custom start 'editor_sce_joiner' of player 2: faction relations are the host's in a "
                                   'shared-company game')

    def test_the_hosts_own_card_is_x4s_own_new_game_of_it(self):
        cat = gamestarts.Catalog(GAMEDATA, GAMEDATA)
        with tempfile.TemporaryDirectory() as tmp:
            o = self.options(tmp, base_start='x4ep1_gamestart_discover', cards={1: Path(tmp) / 'My fighter.xml'})
            (Path(tmp) / 'My fighter.xml').write_bytes(EDITOR_SAVE.encode('utf-8'))
            o2, import_start, record = newsession.host_card(o, cat, log=lambda *_: None, macros=MACROS)
            self.assertEqual(o2.base_start, card()['base'])   # X4 starts its own custom start for player 1
            self.assertEqual(o2.cards, {})
            self.assertEqual(import_start, ('x4ls_card1_' + card()['sha256'][:8], EDITOR_SAVE))   # the editor file as saved
            self.assertEqual((record['name'], record['sha256']), ('My fighter', card()['sha256']))
            self.assertEqual(newsession.host_card(self.options(tmp), cat, log=lambda *_: None, macros=MACROS)[1:], (None, None))
            with self.assertRaises(SystemExit) as caught:
                newsession.host_card(o, cat, log=lambda *_: None, macros=MACROS - {'ship_arg_s_scout_01_a_macro'})
            self.assertIn('player 1', str(caught.exception))
        self.assertIn('<gamestarts>', customstarts.editor_text(Path('c.json'), card()))

    def test_the_hosts_whole_editor_save_is_x4s_new_game_with_its_building_plans(self):
        from unittest import mock
        from lockstep.launcher import netkit
        cat = gamestarts.Catalog(GAMEDATA, GAMEDATA)
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ):
            saved = Path(tmp) / 'profile' / customstarts.FOLDER / 'host.xml'
            saved.parent.mkdir(parents=True)
            saved.write_bytes(WHOLE_SAVE.encode('utf-8'))
            (Path(tmp) / 'profile' / STATION_PLANS).write_text(OWN_PLANS, encoding='utf-8')
            own, whole = customstarts.host_start({customstarts.MY_CARD_ENV: str(saved)}, Path(tmp) / 'profile')
            folder = netkit.set_player_cards({1: own}, Path(tmp) / 'cards', whole=whole)
            notes = []
            o = self.options(tmp, base_start='x4ep1_gamestart_discover', cards={1: folder / '1.xml'})
            o2, import_start, record = newsession.host_card(o, cat, log=notes.append, macros=MACROS)
            self.assertEqual((o2.base_start, o2.cards), ('custom_budgeted', {}))
            self.assertEqual(import_start[1], WHOLE_SAVE)
            self.assertEqual(sorted(customstarts.plan_contents(import_start[2])), ['player_1700000001'])
            self.assertEqual((record['name'], record['file']), ('My fighter', customstarts.start_key(own, whole)))
            self.assertTrue(any('own: 1 go with it, 0 not found' in note for note in notes), notes)
            (folder / '1.plans').unlink()   # the plan is in no profile: said in the log
            newsession.host_card(o, cat, log=notes.append, macros=MACROS)
            self.assertTrue(any('own: 0 go with it, 1 not found' in note for note in notes), notes)
            kept = [note for note in notes if any(mark in note for mark in netkit.KEPT_ROWS)]
            self.assertEqual(len(kept), 2, notes)   # the launcher's log keeps the line of both
            # the host's rules hold for its own start as before
            strict = self.options(tmp, cards={1: folder / '1.xml'}, card_rules={'cards': True, 'creative': True, 'budget': 1000})
            with self.assertRaises(SystemExit) as caught:
                newsession.host_card(strict, cat, log=notes.append, macros=MACROS)
            self.assertIn('worth', str(caught.exception))
            # the card alone (0.29.5): what is left out is said
            cut = Path(tmp) / '1.json'
            cut.write_text(json.dumps(own), encoding='utf-8')
            notes.clear()
            _, import_start, record = newsession.host_card(self.options(tmp, cards={1: cut}), cat, log=notes.append, macros=MACROS)
            self.assertNotIn('file', record)
            self.assertEqual(len(import_start), 2)
            self.assertTrue(record['dropped'] and any('without its' in note for note in notes), notes)

    def test_refusals_come_before_any_x4_starts(self):
        cat = gamestarts.Catalog(GAMEDATA, GAMEDATA)
        with tempfile.TemporaryDirectory() as tmp:
            for kw, macros, words in (({}, MACROS - {'ship_arg_s_scout_01_a_macro'}, 'macro ship_arg_s_scout_01_a_macro'),
                                      ({'card_rules': {'cards': True, 'creative': True, 'budget': 1000}}, MACROS, 'worth'),
                                      ({'starts': {2: 'custom_creative'}}, MACROS, 'both --start and --card'),
                                      ({'players': 2, 'cards': {3: Path(tmp) / 'x.xml'}}, MACROS, 'slots 2..2')):
                o = self.options(tmp, **kw)
                with self.assertRaises(SystemExit, msg=words) as caught:
                    newsession.apply_cards(o, copy.copy(cat), log=lambda *_: None, macros=macros)
                self.assertIn(words, str(caught.exception))


class LiveCardsTest(unittest.TestCase):
    """The two editor saves of the live test (tests/fixtures/customstarts): valid cards; the mod one names its ship."""

    def test_the_live_cards(self):
        folder = ROOT / 'tests/fixtures/customstarts'
        good = customstarts.load_card(folder / 'paranid_fighter.xml')
        mod = customstarts.load_card(folder / 'mod_fighter.xml')
        self.assertEqual((good['name'], good['base'], good['dropped']),
                         ('paranid_fighter', 'custom_budgeted', ['gamestart/budget', 'gamestart/player/knownspace']))
        self.assertIn('ship_par_s_fighter_01_a_macro', customstarts.card_content(good)['macro'])
        self.assertIn('macro ship_xmod_s_fighter_01_a_macro',
                      customstarts.content_refusal(mod, 2, set(customstarts.card_content(good)['macro']), WARES | {'software_targetmk1'}))


class HostSessionTest(unittest.TestCase):
    """netkit: the cards the host received make the session's command (--card K=FILE) and its own key."""

    def setUp(self):
        from unittest import mock
        from lockstep.launcher import netkit
        self.netkit = netkit
        patcher = mock.patch.dict(os.environ)
        patcher.start()
        self.addCleanup(patcher.stop)
        for name in (netkit.PLAYER_CARDS_ENV, netkit.PLAYERS_START_ENV, 'X4LS_SERVER_SLOT', netkit.SERVER_STARTS_ENV):
            os.environ.pop(name, None)

    def test_cards_make_their_own_session(self):
        from types import SimpleNamespace
        nk, kit = self.netkit, SimpleNamespace(gate_dll=None)
        before = nk.host_session_key(kit, 3, 'coop', 'custom_creative')
        with tempfile.TemporaryDirectory() as tmp:
            folder = nk.set_player_cards({3: card()}, tmp)
            self.assertEqual(sorted(p.name for p in folder.iterdir()), ['3.json'])
            key = nk.host_session_key(kit, 3, 'coop', 'custom_creative')
            self.assertRegex(key, r'^host-custom_creative-3p-c[0-9a-f]{8}-coop-nogate-n$')
            self.assertEqual(nk.host_session_key(kit, 2, 'coop', 'custom_creative'), 'host-custom_creative-2p-coop-nogate-n')
            command = nk.new_session_command(SimpleNamespace(gate_dll=Path('g.dll')), 3, 'coop', 'custom_creative', Path('o'))
            self.assertEqual(command[command.index('--card'):command.index('--card') + 2],
                             ['--card', f"3={(folder / '3.json').resolve()}"])
            self.assertEqual(customstarts.load_card(folder / '3.json'), card())
            bad = card()
            bad['sha256'] = '0' * 64
            with self.assertRaises(customstarts.CardError):
                nk.set_player_cards({2: bad}, tmp)
            self.assertIsNone(nk.set_player_cards({}, tmp))
            self.assertEqual(nk.host_session_key(kit, 3, 'coop', 'custom_creative'), before)

    def test_the_hosts_rules_go_to_new_session_with_the_cards(self):
        from types import SimpleNamespace
        nk = self.netkit
        kit = SimpleNamespace(gate_dll=Path('g.dll'))
        with tempfile.TemporaryDirectory() as tmp:
            os.environ['X4LS_CARDS_BUDGET'] = '5000'
            command = nk.new_session_command(kit, 2, 'coop', 'custom_creative', Path('o'))
            self.assertNotIn('--card-budget', command)   # no cards: no rules
            nk.set_player_cards({2: card()}, tmp)
            command = nk.new_session_command(kit, 2, 'coop', 'custom_creative', Path('o'))
            self.assertNotIn('--no-creative-cards', command)   # nothing chosen: creative starts too
            os.environ['X4LS_CARDS_CREATIVE'] = 'no'
            command = nk.new_session_command(kit, 2, 'coop', 'custom_creative', Path('o'))
            self.assertIn('--no-creative-cards', command)
            self.assertEqual(command[command.index('--card-budget') + 1], '5000')
            os.environ['X4LS_CARDS_CREATIVE'] = 'yes'
            os.environ.pop('X4LS_CARDS_BUDGET')
            command = nk.new_session_command(kit, 2, 'coop', 'custom_creative', Path('o'))
            self.assertNotIn('--no-creative-cards', command)
            self.assertNotIn('--card-budget', command)
            self.assertNotIn('--no-card-relations', command)
            os.environ['X4LS_CARDS_RELATIONS'] = 'off'
            os.environ['X4LS_CARDS_RELATION_POINTS'] = '250'
            command = nk.new_session_command(kit, 2, 'factions', 'custom_creative', Path('o'))
            self.assertIn('--no-card-relations', command)
            self.assertEqual(command[command.index('--card-relation-points') + 1], '250')
            os.environ.pop('X4LS_CARDS_RELATIONS'); os.environ.pop('X4LS_CARDS_RELATION_POINTS')

    def test_story_flag_excludes_slots_with_custom_cards_or_start_picks(self):
        from types import SimpleNamespace
        nk = self.netkit
        kit = SimpleNamespace(gate_dll=Path('g.dll'))
        with tempfile.TemporaryDirectory() as tmp:
            nk.set_player_cards({2: card()}, tmp)
            # 2-player story game where slot 2 brings a custom card -> NO --story 2
            cmd2 = nk.new_session_command(kit, 2, 'factions', 'x4ep1_gamestart_terran1', Path('o'), story=True)
            self.assertNotIn('--story', cmd2)
            # 3-player story game where slot 2 brings a custom card and slot 3 plays base -> --story 3 only
            cmd3 = nk.new_session_command(kit, 3, 'factions', 'x4ep1_gamestart_terran1', Path('o'), story=True)
            self.assertEqual(cmd3[cmd3.index('--story') + 1], '3')
            nk.set_player_cards({}, None)
            nk.set_slot_starts({2: 'x4ep1_gamestart_discover'})
            cmd_pick = nk.new_session_command(kit, 3, 'factions', 'x4ep1_gamestart_terran1', Path('o'), story=True)
            self.assertEqual(cmd_pick[cmd_pick.index('--story') + 1], '3')
            nk.set_slot_starts({})

    def test_cached_session_never_reuses_uncarded_session_when_player_card_is_set(self):
        from types import SimpleNamespace
        nk = self.netkit
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            dll = root / 'x4lan_gate_64.dll'
            dll.write_bytes(b'gate-dll')
            dll_sha = nk.sha256_file(dll)
            kit = SimpleNamespace(gate_dll=dll, sessions=root / 'sessions')
            # Populate a generic un-carded cached session AND a bogus card-keyed folder missing 'cards' in session.json
            c = card()
            for set_card in (False, True):
                if set_card:
                    nk.set_player_cards({2: c}, root / 'cards')
                else:
                    nk.set_player_cards({}, None)
                folder = kit.sessions / nk.host_session_key(kit, 2, 'coop', 'custom_creative')
                (folder / 'overlay').mkdir(parents=True, exist_ok=True)
                (folder / nk.SESSION_SAVE).write_bytes(b'save')
                (folder / nk.SESSION_JSON).write_text(json.dumps({'fixture_form': 'none', 'players': 2}), encoding='utf-8')
                (folder / 'overlay' / nk.RECIPE).write_text(json.dumps({
                    'players': 2, 'gate_dll_sha': dll_sha, 'open': [], 'snapshot_sha': nk.sha256_file(folder / nk.SESSION_SAVE),
                }), encoding='utf-8')
            # With slot 2 card active, cached_session MUST refuse a folder whose session.json lacks slot 2's card sha256
            nk.set_player_cards({2: c}, root / 'cards')
            self.assertIsNone(nk.cached_session(kit, 2, 'coop', 'custom_creative'))
            # Once session.json carries the matching slot 2 card sha256, it hits cleanly
            card_folder = kit.sessions / nk.host_session_key(kit, 2, 'coop', 'custom_creative')
            (card_folder / nk.SESSION_JSON).write_text(json.dumps({
                'fixture_form': 'none', 'players': 2, 'cards': {'2': {'sha256': c['sha256']}},
            }), encoding='utf-8')
            self.assertIsNotNone(nk.cached_session(kit, 2, 'coop', 'custom_creative'))
            nk.set_player_cards({}, None)


class PageTest(unittest.TestCase):
    """The page's "My custom starts" (state my_cards), CARD|<name>, CARDRULES|<rule>|<budget> and a lobby row's card name."""

    def test_the_requests_parse_and_go_back_to_text(self):
        from lockstep.launcher import netplay
        for text, kind, value in (('CARD|Paranid fighter', 'CARD', 'Paranid fighter'), ('CARD|', 'CARD', ''),
                                  ('CARDRULES|budget|1000000', 'CARDRULES', 'budget'), ('CARDRULES|off|', 'CARDRULES', 'off'),
                                  ('CARDRULES|creative||off', 'CARDRULES', 'creative')):
            request = netplay.parse_request(text)
            self.assertEqual((request.kind, request.text), (kind, value))
            self.assertEqual(netplay.request_text(request), text)
        self.assertIsNone(netplay.parse_request('CARDRULES|all|5'))
        self.assertEqual(netplay.parse_request('CARDRULES|budget|5|on').relations, 'on')
        self.assertIsNone(netplay.parse_request('CARDRULES|budget|5|maybe'))

    def test_a_tests_page_picks_reach_the_pages_config(self):
        from lockstep.launcher import lobby
        env = {'X4LS_TEST_PAGE_PICKS': "card=My fighter; rule=creative;relations=on;bad=1;card=x'y"}
        self.assertEqual(lobby.test_page_picks(env), ['card=My fighter', 'rule=creative', 'relations=on'])
        env = {'X4LS_TEST_PAGE_PICKS': 'addplayers=4;addstart=eod_x;addstart4=y;addstart9=y;continue=press'}
        self.assertEqual(lobby.test_page_picks(env), ['addplayers=4', 'addstart=eod_x', 'addstart4=y', 'continue=press'])
        self.assertEqual(lobby.test_page_picks({}), [])

    def test_a_tests_first_request_waits_for_the_page_picks(self):
        from types import SimpleNamespace
        from lockstep.launcher import netlobby
        now = [0.0]
        flow = SimpleNamespace()
        game = SimpleNamespace(exited=lambda: False)
        logs = []

        def sleep(seconds):   # the page's CARD| pick arrives 5 s after the start of the hold
            now[0] += seconds
            if now[0] >= 5 and getattr(flow, 'page_pick_at', None) is None:
                flow.page_pick_at = now[0]
        hold = dict(clock=lambda: now[0], sleep=sleep)
        o = SimpleNamespace(page_first=True)
        # no test picks, or not --page-first: nothing waits (a player's own lobby never holds its first request)
        self.assertIsNone(netlobby.hold_for_page_picks(o, flow, game, logs.append, picks=[], **hold))
        self.assertIsNone(netlobby.hold_for_page_picks(SimpleNamespace(), flow, game, logs.append, picks=['card=x'], **hold))
        self.assertEqual(now[0], 0.0)
        # the picks went through: the first request goes on once they are quiet
        self.assertEqual(netlobby.hold_for_page_picks(o, flow, game, logs.append, picks=['card=x'], **hold), 'taken')
        self.assertGreaterEqual(now[0], 5 + netlobby.TEST_PICKS_QUIET_S)
        self.assertLess(now[0], 5 + netlobby.TEST_PICKS_QUIET_S + 1)
        # no pick ever: the hold ends at its limit; a closed X4 ends it at once
        now[0], flow = 0.0, SimpleNamespace()
        hold['sleep'] = lambda seconds: now.__setitem__(0, now[0] + seconds)
        self.assertEqual(netlobby.hold_for_page_picks(o, flow, game, logs.append, picks=['card=x'], **hold), 'timeout')
        self.assertGreaterEqual(now[0], netlobby.TEST_PICKS_HOLD_S)
        closed = SimpleNamespace(exited=lambda: True)
        self.assertEqual(netlobby.hold_for_page_picks(o, flow, closed, logs.append, picks=['card=x'], **hold), 'closed')

    def test_the_live_checks_role_env(self):
        import netplay_live_check as live   # tools/dev: the host's and the joiners' own page picks in one lobby game
        base = {'X4LS_CUSTOM_CARDS': '1'}
        self.assertIs(live.role_env(base, []), base)
        joiner = live.role_env(base, ['X4LS_TEST_PAGE_PICKS=card=editor_sce_joiner'])
        self.assertEqual(joiner, {'X4LS_CUSTOM_CARDS': '1', 'X4LS_TEST_PAGE_PICKS': 'card=editor_sce_joiner'})
        self.assertEqual(base, {'X4LS_CUSTOM_CARDS': '1'})
        with self.assertRaises(SystemExit):
            live.role_env(base, ['no value'])

    def test_the_flow_marks_the_page_picks(self):
        import threading
        from types import SimpleNamespace
        from lockstep.launcher import netplay
        seen = []
        flow = SimpleNamespace(log=lambda text: None, lock=threading.Lock(), state=SimpleNamespace(phase='idle'),
                               retry_text=None, dispatch=seen.append)
        netplay.Flow.request(flow, 'CHATKEY|enter')
        self.assertIsNone(getattr(flow, 'page_pick_at', None))   # other requests are no pick
        netplay.Flow.request(flow, 'CARD|My fighter')
        self.assertIsNotNone(flow.page_pick_at)
        flow.page_pick_at = None
        netplay.Flow.request(flow, 'CARDRULES|creative|500000')
        self.assertIsNotNone(flow.page_pick_at)
        self.assertEqual([r.kind for r in seen], ['CHATKEY', 'CARD', 'CARDRULES'])

    def test_the_rules_and_the_page_view(self):
        env = {customstarts.SWITCH_ENV: '1'}
        customstarts.set_host_rules('creative', 5000, env)
        self.assertEqual(customstarts.host_rules(env), {'cards': True, 'creative': True, 'budget': 5000, 'relations': True,
                                                        'relation_points': None})
        customstarts.set_host_rules('off', 0, env, relations=False)
        self.assertEqual(customstarts.host_rules(env), {'cards': False, 'creative': False, 'budget': None, 'relations': False,
                                                        'relation_points': None})
        customstarts.set_host_rules('budget', 0, env)   # the rule without its relations part keeps them as they were
        self.assertFalse(customstarts.host_rules(env)['relations'])
        env['X4LS_CARDS_RELATION_POINTS'] = '1,000'
        self.assertEqual(customstarts.host_rules(env)['relation_points'], 1000)
        with tempfile.TemporaryDirectory() as tmp:
            folder = Path(tmp) / customstarts.FOLDER
            folder.mkdir()
            (folder / 'paranid.xml').write_text(EDITOR_SAVE, encoding='utf-8')
            (folder / 'broken.xml').write_text('<gamestarts>', encoding='utf-8')
            view = customstarts.page_view(customstarts.own_cards(tmp), 'paranid', {'cards': True, 'budget': 0})
        self.assertEqual(view['rules'], {'rule': 'creative', 'budget': 0, 'relations': 'on'})
        fresh = {customstarts.SWITCH_ENV: '1'}   # a launcher just started: what the page's 'Own starts' shows before any click
        self.assertEqual(customstarts.page_view([], '', customstarts.host_rules(fresh))['rules'],
                         {'rule': 'creative', 'budget': 0, 'relations': 'on'})
        for rule in ('off', 'budget', 'creative'):   # each choice comes back as it was made
            customstarts.set_host_rules(rule, 0, fresh)
            self.assertEqual(customstarts.page_view([], '', customstarts.host_rules(fresh))['rules']['rule'], rule)
        good = next(i for i in view['items'] if 'refused' not in i)
        self.assertTrue(good['chosen'])
        self.assertTrue(good['ship'].endswith('_macro'))
        self.assertGreater(good['money'], 0)
        self.assertTrue(any(i.get('refused') for i in view['items']))

    def test_a_lobby_row_shows_the_card_name(self):
        from lockstep.launcher import netplay
        rows = netplay.player_rows({'players': [{'slot': 1, 'host': True}, {'slot': 2, 'card_name': 'Paranid|fighter'}]})
        self.assertEqual(rows[1]['card_name'], 'Paranidfighter')
        self.assertNotIn('card_name', rows[0])

    def test_turning_own_starts_off_keeps_cards_enabled_when_switch_on(self):
        from types import SimpleNamespace
        from unittest import mock
        from lockstep.launcher import netplay
        stuck = {}
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.log = lambda text: None
        flow.state = SimpleNamespace(stick=lambda **kw: stuck.update(kw))
        with mock.patch.dict(os.environ, {customstarts.SWITCH_ENV: '1'}, clear=False):
            os.environ.pop('X4LS_CARDS_ALLOW', None)
            with tempfile.TemporaryDirectory() as tmp:
                flow.set_card_rules('off', 0, '')
                flow.show_my_cards(profile=Path(tmp))
                self.assertTrue(stuck['my_cards']['cards'])
                self.assertEqual(stuck['my_cards']['rules']['rule'], 'off')
                flow.set_card_rules('creative', 5000000, 'on')
                flow.show_my_cards(profile=Path(tmp))
                self.assertTrue(stuck['my_cards']['cards'])
                self.assertEqual(stuck['my_cards']['rules'], {'rule': 'creative', 'budget': 5000000, 'relations': 'on'})
        with mock.patch.dict(os.environ, {customstarts.SWITCH_ENV: '0'}, clear=False):
            flow.show_my_cards()
            self.assertFalse(stuck['my_cards']['cards'])

    def test_browse_refreshes_newly_saved_custom_starts_without_restart(self):
        from types import SimpleNamespace
        from unittest import mock
        from lockstep.launcher import netplay
        with tempfile.TemporaryDirectory() as tmp:
            mp = Path(tmp) / '45850'
            (mp / customstarts.FOLDER).mkdir(parents=True)
            flow = netplay.Flow.__new__(netplay.Flow)
            flow.log = lambda text: None
            flow.state = netplay.State()
            flow.config = SimpleNamespace(rejoin=None)
            flow.backend = SimpleNamespace(restart_for=lambda req: False, saved_games_folder=lambda: None)
            flow.restarting = False
            flow.job = None
            with mock.patch.dict(os.environ, {customstarts.SWITCH_ENV: '1'}, clear=False), \
                    mock.patch.object(customstarts, 'own_profiles', return_value=[mp]), \
                    mock.patch.object(netplay.BrowseJob, 'start', lambda self: None):
                flow.show_my_cards()
                self.assertEqual(flow.state.view()[3]['my_cards']['items'], [])
                # Player saves a new custom start inside X4's editor while X4 Online is still open
                (mp / customstarts.FOLDER / 'Boron.xml').write_text(
                    EDITOR_SAVE.replace('name="My fighter"', 'name="Boron"'), encoding='utf-8')
                flow.begin(netplay.Request('BROWSE'))
                items = flow.state.view()[3]['my_cards']['items']
                self.assertEqual([i['name'] for i in items], ['Boron'])


class CardRoundTest(unittest.TestCase):
    """nethost.card_round / netjoin.session_remade: a joiner's card arrives after the session was made; at the host's
    Start the session is made again with it and goes to the master again; the joiner fetches it again and says ready."""

    def setUp(self):
        from unittest import mock
        patcher = mock.patch.dict(os.environ, {customstarts.SWITCH_ENV: '1'})
        patcher.start()
        self.addCleanup(patcher.stop)
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)

    def host(self):
        from types import SimpleNamespace
        from lockstep.launcher import netkit, nethost
        job = nethost.HostJob.__new__(nethost.HostJob)
        self.log, self.calls = [], []
        backend = SimpleNamespace(work_folder=lambda: Path(self.tmp.name),
                                  install_session=lambda files, *a, **k: self.calls.append(('install', files)))
        job.flow = SimpleNamespace(log=self.log.append, backend=backend)
        job.cards_here = True
        job.host_slot = 1
        job.show = lambda *a, **k: None
        job.check = job.wanted = lambda: None
        job.session_progress = lambda done: None
        job.session_files = lambda legacy: (self.calls.append(('made', dict(netkit.player_cards()))), 'FILES')[1]
        job.fingerprint = lambda files: {'f': files}
        job.upload = lambda master, game, files: self.calls.append(('upload', files))
        master = SimpleNamespace(lobby=lambda *a, **k: {'stamp': 9})
        return job, {'master': master, 'game_id': 'g', 'host_ticket': 't'}

    def test_the_host_makes_the_session_again_with_the_rows_cards_once(self):
        from types import SimpleNamespace
        job, game = self.host()
        lobby_host = SimpleNamespace(prepared=None)
        answer = {'stamp': 5, 'players': [{'slot': 1, 'host': True}, {'slot': 2, 'card': card()}]}
        self.assertTrue(job.card_round(game, lobby_host, answer))
        self.assertEqual([c[0] for c in self.calls], ['made', 'install', 'upload'])
        self.assertEqual(sorted(self.calls[0][1]), [2])   # new-session gets --card 2=...
        self.assertEqual(game['files'], 'FILES')
        self.assertEqual(game['remade_stamp'], 9)
        self.assertEqual(lobby_host.prepared, {'f': 'FILES'})
        self.assertTrue(job.card_round(game, lobby_host, answer))   # the rows of before the remake: wait, no second one
        self.assertEqual(len(self.calls), 3)
        self.assertFalse(job.card_round(game, lobby_host, dict(answer, stamp=10)))   # rows after it: start

    def test_the_hosts_own_card_makes_the_first_session_as_player_1(self):
        from types import SimpleNamespace
        from lockstep.launcher import netkit
        job, game = self.host()
        job.request = SimpleNamespace(kind='HOST')
        path = Path(self.tmp.name) / 'mine.json'
        path.write_text(json.dumps(card()), encoding='utf-8')
        os.environ[customstarts.MY_CARD_ENV] = str(path)
        try:
            self.assertEqual(job.host_own_cards(False), {1: card()['sha256']})
            self.assertEqual(sorted(netkit.player_cards()), [1])
            job.initial_cards = {1: card()['sha256']}
            self.assertFalse(job.card_round(game, SimpleNamespace(prepared=None), {'stamp': 1, 'players': [{'slot': 2}]}))
            self.assertEqual(job.host_own_cards(True), {})   # a legacy game: none
        finally:
            os.environ.pop(customstarts.MY_CARD_ENV, None)
            os.environ.pop(netkit.PLAYER_CARDS_ENV, None)

    def whole_start(self, text=WHOLE_SAVE):
        """The host's own start as it lies in a profile: the editor's save, and the player's building plans beside it."""
        from unittest import mock
        path = Path(self.tmp.name) / 'profile' / 'customgamestart' / 'mine.xml'
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_bytes(text.encode('utf-8'))
        (path.parent.parent / STATION_PLANS).write_text(OWN_PLANS, encoding='utf-8')
        for patch in (mock.patch.dict(os.environ, {customstarts.MY_CARD_ENV: str(path)}),
                      mock.patch.object(customstarts, 'own_profiles', return_value=[])):
            patch.start()
            self.addCleanup(patch.stop)
        return path

    def test_the_hosts_own_editor_save_makes_the_session_whole(self):
        # 0.29.5 cut it to the card first: ship, money and relations came, stations, headquarters and known sectors did not
        from types import SimpleNamespace
        from lockstep.launcher import netkit
        job, game = self.host()
        job.request = SimpleNamespace(kind='HOST')
        path = self.whole_start()
        made = job.host_own_cards(False)
        self.assertRegex(made[1], r'^file-[0-9a-f]{64}$')
        files = netkit.player_cards()
        self.assertEqual({k: p.name for k, p in files.items()}, {1: '1.xml'})
        self.assertEqual(files[1].read_bytes(), path.read_bytes())
        self.assertEqual(sorted(customstarts.plan_contents(customstarts.plans_beside(files[1]))), ['player_1700000001'])
        self.assertEqual(customstarts.file_key(files[1]), made[1])
        command = netkit.new_session_command(SimpleNamespace(gate_dll=Path('g.dll')), 2, 'coop', 'custom_budgeted', Path('o'))
        self.assertIn(f'1={files[1].resolve()}', command)
        # the host presses Start: the session is of this file already
        job.initial_cards = made
        rows = {'stamp': 5, 'players': [{'slot': 1, 'host': True}, {'slot': 2}]}
        self.assertFalse(job.card_round(game, SimpleNamespace(prepared=None), rows))
        # a friend's start comes in: made again, the host's still whole, the friend's as its card
        with_friend = {'stamp': 6, 'players': [{'slot': 1, 'host': True}, {'slot': 2, 'card': card()}]}
        self.assertTrue(job.card_round(game, SimpleNamespace(prepared=None), with_friend))
        self.assertEqual({k: p.name for k, p in self.calls[0][1].items()}, {1: '1.xml', 2: '2.json'})
        self.assertEqual(game['cards_made'], {1: made[1], 2: card()['sha256']})

    def test_the_lan_lobby_takes_the_hosts_editor_save_whole_too(self):
        from types import SimpleNamespace
        job, _ = self.host()
        job.initial_cards = {}
        self.whole_start()
        job.offer_files = lambda files, lobby_host, token: self.calls.append(('offer', files))
        lobby_host = SimpleNamespace(prepared=None, rows=lambda with_cards=False: [], publish_files=lambda prepared=None: None)
        self.assertTrue(job.lan_card_round({'files': 'OLD'}, lobby_host, 'tok'))
        self.assertEqual({k: p.name for k, p in self.calls[0][1].items()}, {1: '1.xml'})

    def test_two_starts_that_differ_in_their_stations_alone_are_two_sessions(self):
        from types import SimpleNamespace
        from lockstep.launcher import netkit
        job, _ = self.host()
        job.request = SimpleNamespace(kind='HOST')
        kit = SimpleNamespace(gate_dll=None)

        def key():
            made = job.host_own_cards(False)[1]
            return made, netkit.host_session_key(kit, 2, 'coop', 'custom_budgeted')
        path = self.whole_start()
        first = key()
        path.write_bytes(WHOLE_SAVE.replace('x="60000" z="60000"', 'x="60000" z="70000"').encode('utf-8'))
        second = key()
        path.write_bytes(WHOLE_SAVE.encode('utf-8'))
        self.assertEqual(key(), first)
        plans = path.parent.parent / STATION_PLANS
        plans.write_text(OWN_PLANS.replace('hab_arg_s_01_macro', 'hab_arg_l_01_macro'), encoding='utf-8')
        third = key()
        self.assertEqual(len({first[0], second[0], third[0]}), 3)
        self.assertEqual(len({first[1], second[1], third[1]}), 3)
        self.assertEqual(customstarts.make_card(path.read_text(encoding='utf-8'), 'x')['sha256'],
                         customstarts.make_card(EDITOR_SAVE, 'x')['sha256'])   # by the card they were one

    def test_a_kept_session_of_the_cut_card_is_not_taken_for_the_whole_start(self):
        from types import SimpleNamespace
        from lockstep.launcher import netkit
        job, _ = self.host()
        job.request = SimpleNamespace(kind='HOST')
        self.whole_start()
        root = Path(self.tmp.name)
        dll = root / 'gate.dll'
        dll.write_bytes(b'gate')
        kit = SimpleNamespace(gate_dll=dll, sessions=root / 'sessions')
        made = job.host_own_cards(False)[1]
        folder = kit.sessions / netkit.host_session_key(kit, 2, 'coop', 'custom_budgeted')
        (folder / 'overlay').mkdir(parents=True)
        (folder / netkit.SESSION_SAVE).write_bytes(b'save')
        (folder / 'overlay' / netkit.RECIPE).write_text(json.dumps({
            'players': 2, 'gate_dll_sha': netkit.sha256_file(dll), 'open': [],
            'snapshot_sha': netkit.sha256_file(folder / netkit.SESSION_SAVE)}), encoding='utf-8')
        for record, taken in (({'sha256': card()['sha256']}, False), ({'sha256': card()['sha256'], 'file': 'file-x'}, False),
                              ({'sha256': card()['sha256'], 'file': made}, True)):
            (folder / netkit.SESSION_JSON).write_text(json.dumps({'fixture_form': 'none', 'players': 2, 'cards': {'1': record}}),
                                                      encoding='utf-8')
            self.assertEqual(netkit.cached_session(kit, 2, 'coop', 'custom_budgeted') is not None, taken, record)

    def test_the_players_own_building_plans_are_named_by_the_start(self):
        with tempfile.TemporaryDirectory() as tmp:
            profile, other = Path(tmp) / 'one', Path(tmp) / 'two'
            for folder, text in ((profile, OWN_PLANS), (other, OWN_PLANS.replace('hab_arg_s_01', 'hab_arg_l_01'))):
                folder.mkdir()
                (folder / STATION_PLANS).write_text(text, encoding='utf-8')
            self.assertEqual(customstarts.plan_names(WHOLE_SAVE), ['arg_administration', 'player_1700000001'])
            plans = customstarts.own_plans(WHOLE_SAVE, [Path(tmp) / 'none', profile, other])
            self.assertEqual(sorted(customstarts.plan_contents(plans)), ['player_1700000001'])
            self.assertIn('hab_arg_s_01_macro', plans)   # the first folder's
            self.assertEqual(customstarts.own_plans(WHOLE_SAVE, []), '')   # the plan is nowhere: X4 says what it does then
            self.assertEqual(customstarts.own_plans(EDITOR_SAVE, [profile]), '')   # no stations
            (profile / STATION_PLANS).write_text('<plans', encoding='utf-8')
            self.assertEqual(customstarts.own_plans(WHOLE_SAVE, [profile]), '')

    def test_host_changing_card_during_hosting_remakes_session_master_and_lan(self):
        from types import SimpleNamespace
        from lockstep.launcher import netkit
        # Master path: host starts without a card, picks one while hosting -> card_round remakes with slot 1
        job, game = self.host()
        job.initial_cards = {}
        path = Path(self.tmp.name) / 'host_pick.json'
        path.write_text(json.dumps(card()), encoding='utf-8')
        os.environ[customstarts.MY_CARD_ENV] = str(path)
        try:
            lobby_host = SimpleNamespace(prepared=None, rows=lambda with_cards=False: [],
                                         publish_files=lambda prepared=None: self.calls.append(('publish', prepared)))
            answer = {'stamp': 5, 'players': [{'slot': 1, 'host': True}, {'slot': 2}]}
            self.assertTrue(job.card_round(game, lobby_host, answer))
            self.assertEqual([c[0] for c in self.calls], ['made', 'install', 'upload'])
            self.assertEqual(sorted(self.calls[0][1]), [1])
            self.assertFalse(job.card_round(game, lobby_host, dict(answer, stamp=10)))
            # LAN path: lan_card_round remakes and re-offers when host picks a card during hosting
            self.calls.clear()
            lan_game = {'files': 'OLD'}
            job.offer_files = lambda files, lh, token: self.calls.append(('offer', files, token))
            self.assertTrue(job.lan_card_round(lan_game, lobby_host, 'tok'))
            self.assertEqual([c[0] for c in self.calls], ['made', 'install', 'offer', 'publish'])
            self.assertEqual(sorted(self.calls[0][1]), [1])
            self.assertEqual(lan_game['files'], 'FILES')
            # Second call with unchanged card: no remake
            self.assertFalse(job.lan_card_round(lan_game, lobby_host, 'tok'))
        finally:
            os.environ.pop(customstarts.MY_CARD_ENV, None)
            os.environ.pop(netkit.PLAYER_CARDS_ENV, None)

    def test_no_cards_switch_off_or_a_continued_game_start_as_asked(self):
        from types import SimpleNamespace
        job, game = self.host()
        self.assertFalse(job.card_round(game, SimpleNamespace(), {'stamp': 1, 'players': [{'slot': 2}]}))
        rows = {'stamp': 1, 'players': [{'slot': 2, 'card': card()}]}
        self.assertFalse(job.card_round(dict(game, continued=True), SimpleNamespace(), rows))
        os.environ[customstarts.SWITCH_ENV] = '0'
        self.assertFalse(job.card_round(game, SimpleNamespace(), rows))
        self.assertEqual(self.calls, [])

    def test_a_card_the_session_refuses_is_left_out_with_a_notice(self):
        from types import SimpleNamespace
        from lockstep.launcher import netkit
        job, game = self.host()

        def refuse(legacy):
            raise netkit.KitError('refused: the custom start of player 2: ship macro x is not in this game\'s data')
        job.session_files = refuse
        rows = {'stamp': 1, 'players': [{'slot': 2, 'card': card()}]}
        self.assertTrue(job.card_round(game, SimpleNamespace(prepared=None), rows))
        self.assertIn('player 2', game['card_fail_notes'][0])
        self.assertFalse(job.card_round(game, SimpleNamespace(prepared=None), rows))   # left out: the host's start
        self.assertTrue(any('player 2' in note for note in game['card_notes']))

    def test_an_older_masters_body_limit_gives_a_ready_without_the_card(self):
        from types import SimpleNamespace
        from unittest import mock
        from lockstep.launcher import masterclient, netjoin, netplay
        sent, logged = [], []

        def ready(game_id, ticket, pings=None, **fields):
            sent.append(sorted(fields))
            if 'card' in fields:
                raise masterclient.MasterError('too_large', 'a request has at most 64 KiB', 413)
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        job.flow = SimpleNamespace(log=logged.append)
        job.own_card = lambda: card()
        job.tell_step = lambda what: None
        game = {'master': SimpleNamespace(ready=ready), 'game_id': 'g', 'ticket': 't'}
        with mock.patch.object(netplay, 'site_pings', lambda *a: None), \
                mock.patch.object(netplay, 'master_error_types', lambda net: (masterclient.MasterError,)), \
                mock.patch.object(type(job), 'net', None, create=True):
            job.ready(game)
        self.assertEqual(sent, [['card'], []])
        self.assertTrue(any('ready without it' in line for line in logged))

    def test_the_joiner_fetches_a_session_made_again_and_says_ready(self):
        from types import SimpleNamespace
        from lockstep.launcher import netjoin, netkit
        job = netjoin.JoinJob.__new__(netjoin.JoinJob)
        calls = []
        job.flow = SimpleNamespace(log=lambda line: None)
        job.show = lambda *a, **k: None
        job.master_session = lambda master, game, listed: (calls.append('fetch'), 'NEW')[1]
        job.install = lambda files: calls.append('install')
        job.ready = lambda game: calls.append('ready')
        listed = {name: {'size': 1, 'sha256': name[0] * 64} for name in netkit.SESSION_FILES}
        game = {'master': None, 'files_now': netjoin.listed_shas(listed),
                'heartbeat': SimpleNamespace(every=lambda seconds: calls.append(seconds))}
        self.assertFalse(job.session_remade(game, {'files': listed}))
        self.assertFalse(job.session_remade(game, {}))   # an older master: no 'files'
        half = dict(listed, **{netkit.SESSION_SAVE: {'size': 1, 'sha256': 'f' * 64}})   # the recipe not up yet: wait
        self.assertFalse(job.session_remade(game, {'files': half}))
        new = dict(half, **{netkit.RECIPE: {'size': 1, 'sha256': 'e' * 64}})
        self.assertTrue(job.session_remade(game, {'files': new}))
        # the new session took the ready back at the master: from there on the beat of a joiner that is not ready
        self.assertEqual(calls, [netjoin.JOIN_BEAT_S, 'fetch', 'install', 'ready'])
        self.assertEqual(game['files'], 'NEW')
        self.assertFalse(job.session_remade(game, {'files': new}))

    def test_editor_text_for_json_card_writes_base_gamestart_id_and_name(self):
        import xml.etree.ElementTree as ET
        from lockstep.launcher import session as launcher_session
        c = card()
        json_path = Path(self.tmp.name) / '1.json'
        json_path.write_text(json.dumps(c), encoding='utf-8')
        text = customstarts.editor_text(json_path, c)
        root = ET.fromstring(text)
        self.assertEqual(root.tag, 'gamestarts')
        gs = root.find('gamestart')
        self.assertIsNotNone(gs)
        self.assertEqual(gs.get('id'), 'custom_budgeted')
        self.assertEqual(gs.get('name'), 'My fighter')
        self.assertNotEqual(gs.get('id'), 'card')
        # Creative card also restores id="custom_creative"
        c_cre = customstarts.make_card(EDITOR_SAVE.replace('custom_budgeted', 'custom_creative'), 'Creative Host')
        json_cre = Path(self.tmp.name) / '1_cre.json'
        json_cre.write_text(json.dumps(c_cre), encoding='utf-8')
        gs_cre = ET.fromstring(customstarts.editor_text(json_cre, c_cre)).find('gamestart')
        self.assertEqual(gs_cre.get('id'), 'custom_creative')
        self.assertEqual(gs_cre.get('name'), 'Creative Host')
        # autostart.lua import failure emits X4LS_AUTOSTART ERROR and capture_failed() catches it immediately
        autostart = (ROOT / 'src/lockstep/launcher/autostart.lua').read_text(encoding='utf-8')
        self.assertIn('X4LS_AUTOSTART ERROR', autostart)
        self.assertTrue(launcher_session.capture_failed('[X4LAN] X4LS_AUTOSTART ERROR: import x4ls_card1_deadbeef not found\n'))
        self.assertFalse(launcher_session.capture_failed('[X4LAN] X4LS_AUTOSTART imported x4ls_card1_deadbeef.xml\n'))

    def test_host_card_clears_inherited_story_slots(self):
        from types import SimpleNamespace
        from lockstep.launcher import netkit
        kit = SimpleNamespace(gate_dll=Path(self.tmp.name) / 'gate.dll')
        kit.gate_dll.write_bytes(b'dll')
        netkit.set_player_cards({1: card()}, Path(self.tmp.name) / 'cards')
        try:
            cmd = netkit.new_session_command(kit, 2, 'coop', 'x4ep1_gamestart_terran1',
                                             Path(self.tmp.name) / 'out', story=True)
            self.assertIn('--card', cmd)
            self.assertNotIn('--story', cmd)
        finally:
            netkit.set_player_cards({}, None)

    def test_lobby_cards_and_picks_accept_slot_1_when_host_is_slot_2(self):
        c = card()
        taken, refused = customstarts.lobby_cards(
            [{'slot': 1, 'card': c}, {'slot': 2, 'host': True, 'card': c}],
            host_slot=2,
            rules={'cards': True, 'creative': True, 'budget': None},
        )
        self.assertEqual(refused, [])
        self.assertEqual(list(taken.keys()), [1])
        self.assertEqual(taken[1]['sha256'], c['sha256'])
        picks, refused_p = customstarts.lobby_picks(
            [{'slot': 1, 'card': customstarts.pick_card('x4ep1_gamestart_fight')},
             {'slot': 2, 'host': True, 'card': customstarts.pick_card('x4ep1_gamestart_discover')}],
            host_slot=2,
            allowed={'x4ep1_gamestart_fight': 'Fight', 'x4ep1_gamestart_discover': 'Discover'},
        )
        self.assertEqual(refused_p, [])
        self.assertEqual(picks, {1: 'x4ep1_gamestart_fight'})

    def test_continued_game_remakes_with_client_custom_start_and_skips_unchanged_saved_card(self):
        from types import SimpleNamespace
        import native_gate_milestones as milestones
        c_slot1 = customstarts.make_card(EDITOR_SAVE.replace('My fighter', 'Hua').replace('50000', '77000'), 'Hua')
        c_slot2_old = customstarts.make_card(EDITOR_SAVE.replace('My fighter', 'Hugh').replace('50000', '88000'), 'Hugh')
        c_slot2_new = customstarts.make_card(EDITOR_SAVE.replace('My fighter', 'Hugh2').replace('50000', '99000'), 'Hugh2')
        save_path = Path(self.tmp.name) / 'host-left-t1681.xml.gz'
        save_path.write_bytes(b'save')
        sidecar = {
            'format': milestones.SIDECAR_FORMAT, 'name': 'host-left-t1681', 'file': save_path.name,
            'sha256': '0' * 64, 'tick': 1681,
            'session': {
                'players': 2, 'mode': 'coop', 'base_start': 'custom_creative',
                'cards': {'2': {'name': 'Hugh', 'sha256': c_slot2_old['sha256']}},
                'slots': {'2': {'gamestart': 'card2_' + c_slot2_old['sha256'][:8]}},
            },
        }
        save_path.with_name('host-left-t1681.json').write_text(json.dumps(sidecar), encoding='utf-8')
        cont_calls = []
        job, game = self.host()
        job.cancelled = __import__('threading').Event()
        job.saved = {'save': save_path, 'players': 2, 'mode': 'coop', 'start': 'custom_creative'}
        job.host_slot = 2   # ex-client re-hosts as slot 2!
        job.base_start = 'custom_creative'
        job.continue_players = 2
        job.continue_open = ()
        job.continue_starts = {}
        job.continue_new_slots = ()
        job.resync_round = lambda: False

        def fake_continue(saved, progress, cancelled, **kw):
            cont_calls.append(kw)
            return 'CONTINUED_FILES'
        job.flow.backend.continue_session = fake_continue
        lobby_host = SimpleNamespace(
            prepared=None,
            rows=lambda with_cards=False: [{'slot': 1, 'card': c_slot1}, {'slot': 2, 'host': True}],
            publish_files=lambda prepared=None: self.calls.append(('publish', prepared)),
        )
        cont_game = dict(game, continued=True)
        # Re-host on slot 2: ex-host joining slot 1 picks Hua -> Master card_round remakes with slot_cards={1: Hua}
        answer = {'stamp': 5, 'players': [{'slot': 1, 'card': c_slot1}, {'slot': 2, 'host': True}]}
        self.assertTrue(job.card_round(cont_game, lobby_host, answer))
        self.assertEqual(len(cont_calls), 1)
        self.assertEqual(sorted(cont_calls[0]['slot_cards']), [1])
        self.assertEqual(cont_calls[0]['slot_cards'][1]['sha256'], c_slot1['sha256'])
        self.assertEqual(cont_game['files'], 'CONTINUED_FILES')
        self.assertFalse(job.card_round(cont_game, lobby_host, dict(answer, stamp=10)))
        # LAN path also remakes for continued game
        cont_calls.clear()
        lan_game = {'files': 'OLD', 'continued': True}
        job.offer_files = lambda files, lh, token: self.calls.append(('offer', files, token))
        self.assertTrue(job.lan_card_round(lan_game, lobby_host, 'tok'))
        self.assertEqual(sorted(cont_calls[0]['slot_cards']), [1])
        self.assertFalse(job.lan_card_round(lan_game, lobby_host, 'tok'))
        # Host is slot 1, returning slot 2 still has SAME card Hugh from save -> skipped (keeps saved ship!)
        cont_calls.clear()
        job.host_slot = 1
        cont_game2 = dict(game, continued=True)
        same_answer = {'stamp': 12, 'players': [{'slot': 1, 'host': True}, {'slot': 2, 'card': c_slot2_old}]}
        self.assertFalse(job.card_round(cont_game2, lobby_host, same_answer))
        self.assertEqual(cont_calls, [])
        # Slot 2 selects a DIFFERENT custom start Hugh2 -> remakes with slot_cards={2: Hugh2}!
        diff_answer = {'stamp': 13, 'players': [{'slot': 1, 'host': True}, {'slot': 2, 'card': c_slot2_new}]}
        self.assertTrue(job.card_round(cont_game2, lobby_host, diff_answer))
        self.assertEqual(sorted(cont_calls[0]['slot_cards']), [2])
        self.assertEqual(cont_calls[0]['slot_cards'][2]['sha256'], c_slot2_new['sha256'])
        # Automatic resync round NEVER overrides saved ships
        cont_calls.clear()
        job.resync_round = lambda: True
        self.assertFalse(job.card_round(dict(game, continued=True), lobby_host, diff_answer))
        self.assertEqual(cont_calls, [])

    def test_a_returning_players_start_without_a_ship_of_its_own_is_not_given_a_second_time(self):
        # hs-b-cont-1, 27 Dec: the host fills the base start's ship in, the save knew the start by that card alone, the
        # friend sends the one before: at the Continue a second ship, the start's money again, the saved place left
        import xml.etree.ElementTree as ET
        from types import SimpleNamespace
        import native_gate_milestones as milestones
        from lockstep.launcher import netkit
        text = EDITOR_SAVE.replace('<ship macro="ship_arg_s_scout_01_a_macro">', '<ship>')
        sent, edited = customstarts.make_card(text, 'x'), customstarts.make_card(text.replace('50000', '60000'), 'x')
        other = customstarts.make_card(EDITOR_SAVE.replace('50000', '60000'), 'x')   # the same name, with a ship of its own
        stock = ET.fromstring('<gamestart id="custom_budgeted"><player><ship macro="ship_arg_s_scout_01_a_macro"/></player></gamestart>')
        made = customstarts.with_base_ship(sent, stock)
        self.assertNotEqual(made['sha256'], sent['sha256'])
        old = {'name': made['name'], 'base': made['base'], 'sha256': made['sha256']}   # a save of 0.29.5
        new = dict(old, sent=sent['sha256'])
        for record, brought, same in ((new, sent, True), (new, made, True), (new, edited, False), (old, sent, True),
                                      (dict(old, name='Another'), sent, False), (old, other, False), (None, sent, False)):
            self.assertIs(customstarts.started_with(record, brought), same, (record, brought['sha256']))
        self.assertEqual(customstarts.record_keys(new), {made['sha256'], sent['sha256']})
        self.assertEqual(customstarts.record_keys(dict(new, file='file-x')), {'file-x'})
        for record in (old, new):
            save = Path(self.tmp.name) / f'left-{len(record)}.xml.gz'
            save.write_bytes(b'save')
            save.with_name(f'left-{len(record)}.json').write_text(json.dumps({
                'format': milestones.SIDECAR_FORMAT, 'name': save.name[:-7], 'file': save.name, 'sha256': '0' * 64, 'tick': 9,
                'session': {'players': 2, 'mode': 'coop', 'base_start': 'custom_budgeted', 'cards': {'2': record}, 'slots': {}}}),
                encoding='utf-8')
            job, game = self.host()
            job.saved = {'save': save, 'players': 2, 'mode': 'coop', 'start': 'custom_budgeted'}
            job.resync_round = lambda: False
            rows = [{'slot': 1, 'host': True}, {'slot': 2, 'card': sent}]
            self.assertEqual(job.collect_continue_picks(game, rows), ({}, {}, {}), record)
            self.assertEqual(sorted(job.collect_continue_picks(game, [rows[0], {'slot': 2, 'card': other}])[0]), [2])
        # the kept session of the same start is found again (by the number sent; one made before 27 Dec is made anew once)
        root = Path(self.tmp.name)
        dll = root / 'gate.dll'
        dll.write_bytes(b'gate')
        kit = SimpleNamespace(gate_dll=dll, sessions=root / 'sessions')
        netkit.set_player_cards({2: sent}, root / 'cards')
        self.addCleanup(netkit.set_player_cards, {}, None)
        folder = kit.sessions / netkit.host_session_key(kit, 2, 'coop', 'custom_budgeted')
        (folder / 'overlay').mkdir(parents=True)
        (folder / netkit.SESSION_SAVE).write_bytes(b'save')
        (folder / 'overlay' / netkit.RECIPE).write_text(json.dumps({
            'players': 2, 'gate_dll_sha': netkit.sha256_file(dll), 'open': [],
            'snapshot_sha': netkit.sha256_file(folder / netkit.SESSION_SAVE)}), encoding='utf-8')
        for record, taken in ((old, False), (new, True), (dict(new, sent=edited['sha256']), False)):
            (folder / netkit.SESSION_JSON).write_text(json.dumps({'fixture_form': 'none', 'players': 2, 'cards': {'2': record}}),
                                                      encoding='utf-8')
            self.assertEqual(netkit.cached_session(kit, 2, 'coop', 'custom_budgeted') is not None, taken, record)

    def test_milestone_apply_continue_starts_slot_1_and_slot_2_generates_late_hulls_md_and_config(self):
        import xml.etree.ElementTree as ET
        from lockstep.launcher import milestone
        import native_gate_milestones as milestones
        # Build minimal synthetic catalog supporting custom_budgeted + card
        class FakeCatalog:
            libraries = Path(self.tmp.name)
            extra = ()
            starts = {'custom_budgeted': ET.fromstring(
                '<gamestart id="custom_budgeted"><location galaxy="xu_ep2_universe_macro" sector="cluster_14_sector001_macro"/>'
                '<player money="10000"><ship macro="ship_arg_s_scout_01_a_macro"/></player></gamestart>')}
            records = {'custom_budgeted': gamestarts.describe(starts['custom_budgeted'])}
            def record(self, sid):
                return self.records[sid]
            def defaults(self, sid):
                return {}
        wares_dir = Path(self.tmp.name) / 'base' / 'libraries'
        wares_dir.mkdir(parents=True, exist_ok=True)
        (wares_dir / 'wares.xml').write_text(
            '<wares>'
            '<ware id="software_trademk1"><price average="1000"/></ware>'
            '<ware id="paintmod_0006"><price average="100"/></ware>'
            '<ware id="software_scannerobjectmk3"><price average="500"/></ware>'
            '<ware id="paintmod_0048"><price average="100"/></ware>'
            '</wares>', encoding='utf-8')
        cat = FakeCatalog()
        c1 = customstarts.make_card(EDITOR_SAVE.replace('My fighter', 'Hua').replace('50000', '77000'), 'Hua')
        c2 = customstarts.make_card(EDITOR_SAVE.replace('My fighter', 'Hugh2').replace('50000', '88000'), 'Hugh2')
        sess = {
            'format': session_start.SESSION_FORMAT, 'base_start': 'custom_budgeted', 'base_class': 'b',
            'mode': 'coop', 'players': 2, 'fixture': [], 'fixture_form': 'none',
            'snapshot': {'path': 's.xml.gz', 'sha256': 'a' * 64, 'bytes': 10},
            'player_ship': '000000000006ca68', 'player_macro': 'ship_arg_s_scout_01_a_macro',
            'player_sector': 'cluster_14_sector001_macro',
            'hulls': {'2': '000000000006ca7a'},
            'slots': {'2': {'gamestart': 'custom_budgeted', 'class': 'b', 'sector': 'cluster_14_sector001_macro',
                            'ship': 'ship_arg_s_scout_01_a_macro', 'world_omitted': [], 'story': None, 'plots': [], 'kit': None}},
            'continue': {
                'format': milestones.CONTINUE_FORMAT, 'name': 'save1', 'kind': 'player', 'story': None,
                'milestone': None, 'slot': 2, 'title': None, 'tick': 500,
                'from': {'file': 'save1.xml.gz', 'sha256': 'b' * 64},
                'slots': {'2': {'inventory': [{'ware': 'software_scannerobjectmk3', 'amount': 1}]}},
            },
        }
        milestone.apply_continue_starts(sess, {1: c1, 2: c2}, {}, cat, macros=MACROS, log=lambda _: None)
        self.assertEqual(sess['player_ship'], milestone.late_hull(1))
        self.assertEqual(sess['hulls']['2'], milestone.late_hull(2))
        self.assertEqual(sess['continue']['late'], [1, 2])
        self.assertNotIn('2', sess['continue']['slots'])
        self.assertIn('late_slot1', sess)
        self.assertEqual(sess['late_slot1']['money'], 77000)
        self.assertEqual(sess['slots']['2']['kit']['money'], 88000)
        # Passes check_continue, late_config_lines, and generates X4LAN_LateHulls with Seat1 + Ship1 + Ship2!
        milestones.check_continue(sess['continue'])
        cfg = session_start.late_config_lines(sess)
        self.assertEqual(cfg, [f"X4LAN_CONFIG.native_gate_late_slots = {{[1]='{milestone.late_hull(1)}',[2]='{milestone.late_hull(2)}'}}"])
        md = session_start.late_hulls_md(sess)
        self.assertIn('X4LAN_LateHulls.Ship1', md)
        self.assertIn('X4LAN_LateHulls.Ship2', md)
        self.assertIn('teleport_player', md)
        self.assertIn('Seat1', md)
        self.assertIn('77000Cr', md)

        # Sector-only SCE card (no <position>, place['near']=True): X4 finds the free place in that sector
        sce_xml = (ROOT / 'tests/fixtures/customstarts/editor_sce_host.xml').read_text(encoding='utf-8')
        c_sce = customstarts.make_card(sce_xml, 'SceSectorOnly')
        sess2 = copy.deepcopy(sess)
        sess2.pop('late_slot1', None)
        sess2['continue']['late'] = []
        sce_macros = set(MACROS) | {'ship_arg_s_scout_01_a_macro', 'engine_arg_s_travel_01_mk2_macro',
                                    'weapon_gen_s_laser_01_mk1_macro', 'shield_arg_s_standard_01_mk1_macro',
                                    'countermeasure_flares_01_macro', 'eq_arg_satellite_01_macro',
                                    'thruster_gen_s_allround_01_mk1_macro'}
        (wares_dir / 'wares.xml').write_text(
            '<wares>'
            '<ware id="software_trademk1"><price average="1000"/></ware>'
            '<ware id="software_scannerlongrangemk2"><price average="1000"/></ware>'
            '<ware id="inv_algaescrubber"><price average="100"/></ware>'
            '<ware id="weapon_gen_s_laser_01_mk1"><price average="1000"/></ware>'
            '</wares>', encoding='utf-8')
        milestone.apply_continue_starts(sess2, {1: c_sce}, {}, cat, macros=sce_macros, log=lambda _: None)
        self.assertEqual(sess2['late_slot1']['hull']['sector'], 'cluster_29_sector001_macro')
        self.assertEqual((sess2['late_slot1']['hull']['x'], sess2['late_slot1']['hull']['y'], sess2['late_slot1']['hull']['z']),
                         (0, 0, 0))
        self.assertTrue(sess2['late_slot1']['hull']['near'])
        self.assertIn('X4LAN_LateHulls.Ship1', session_start.late_hulls_md(sess2))
        self.assertIn('<safepos value="position.[0m, 0m, 0m]"', session_start.late_hulls_md(sess2))
        from lockstep.launcher import __main__ as cli_main
        self.assertEqual(cli_main.slot_map(['1=a.json', '2=b.xml'], '--card', Path), {1: Path('a.json'), 2: Path('b.xml')})
