"""The players' own custom starts on the Multiplayer page (tools/dev/native_gate_lobby.lua; customstarts.py): "Your
custom start" (this profile's editor saves: CARD|<name>, none: the host's start), the Host form's "Own starts" rules
(CARDRULES|off|budget|creative|<budget>) and a lobby row's own start. Both forms of the page: the views X4 draws
(x4_widget_fake.py) and the rows of the options menu. Under LuaJIT (lupa); no X4 runs here."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_native_gate_lobby_page as page  # noqa: E402
import test_native_gate_lobby_views as views  # noqa: E402
import x4_widget_fake as fake  # noqa: E402

LuaRuntime = views.LuaRuntime
CARDS = {'items': [{'name': 'Paranid fighter', 'chosen': False, 'ship': 'ship_par_s_fighter_01_a_macro', 'money': 123456,
                    'base': 'budget'},
                   {'name': 'Broken', 'chosen': False, 'refused': 'not an editor save'},
                   {'name': 'Rich', 'chosen': True, 'ship': 'ship_arg_m_frigate_01_a_macro', 'money': 5000000,
                    'base': 'creative'}],
         'chosen': True, 'rules': {'rule': 'budget', 'budget': 0}}


def state(my_cards=CARDS, **more):
    return views.state_of(dict({'name': 'cards', 'phase': 'idle', 'lines': ['Ready.'], 'my_cards': my_cards,
                                'player_name': {'name': 'Me', 'source': 'page', 'from': ''}}, **more))


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class RowsForm(page.Page):
    """The rows of the options menu (the page's form when the views cannot be drawn)."""

    def show_rows(self, lua, g, text):
        self.state(lua, text)
        return self.open(g)

    def test_your_custom_start_lists_the_saves_and_sends_the_choice(self):
        lua, g = self.start()
        self.show_rows(lua, g, state())
        row = self.row(g, 'x4lan_lobby_mycard')
        choices, current = row.value()
        options = list(fake.lua_list(choices))
        self.assertEqual([o.text for o in options], ["None: the host's start",
                                                     'Paranid fighter (ship_par_s_fighter_01_a, 123,456 Cr)',
                                                     'Broken: cannot be brought',
                                                     'Rich (ship_arg_m_frigate_01_a, 5,000,000 Cr, creative)'])
        self.assertEqual(current, 'card3')
        self.assertEqual([o.active for o in options][2], False)
        row.callback('x4lan_lobby_mycard', 'card1')
        self.assertEqual(self.requests(g)[-1], 'CARD|Paranid fighter')
        row.callback('x4lan_lobby_mycard', 'card2')        # one that cannot be brought is never sent
        self.assertEqual(self.requests(g)[-1], 'CARD|Paranid fighter')
        row.callback('x4lan_lobby_mycard', 'none')
        self.assertEqual(self.requests(g)[-1], 'CARD|')

    def test_a_joiner_of_a_shared_company_reads_what_the_start_does_not_bring(self):
        lua, g = self.start()
        for mode, host, said in (('coop', False, True), ('factions', False, False), (None, False, False), ('coop', True, False)):
            with self.subTest(mode=mode, host=host):
                self.show_rows(lua, g, state(phase='hosting' if host else 'waiting', host=host, slot=2, game={'players_max': 8, 'mode': mode}))
                self.assertIn('x4lan_lobby_joinstart', self.ids(g))
                self.assertEqual('x4lan_lobby_joinstart_company' in self.ids(g), said)
                if said:
                    self.assertIn('research and blueprints stay', self.row(g, 'x4lan_lobby_joinstart_company').name)

    def test_the_host_forms_rules(self):
        lua, g = self.start()
        self.show_rows(lua, g, state())
        ids = self.ids(g)
        self.assertEqual(ids[ids.index('x4lan_lobby_seta') + 1:ids.index('x4lan_lobby_seta') + 5],
                         ['x4lan_lobby_cardrules', 'x4lan_lobby_hostcard', 'x4lan_lobby_cardbudget',
                          'x4lan_lobby_cardrelations'])
        self.assertEqual(self.row(g, 'x4lan_lobby_cardrules').value()[1], 'budget')
        self.row(g, 'x4lan_lobby_cardrules').callback('x4lan_lobby_cardrules', 'creative')
        self.assertEqual(self.requests(g)[-1], 'CARDRULES|creative||on')   # the relations rule as it is
        self.row(g, 'x4lan_lobby_hostcard').callback('x4lan_lobby_hostcard', 'card1')
        self.assertEqual(self.requests(g)[-1], 'CARD|Paranid fighter')
        self.row(g, 'x4lan_lobby_cardbudget').callback('x4lan_lobby_cardbudget', '1000000')
        self.assertEqual(self.requests(g)[-1], 'CARDRULES|budget|1000000')
        relations = self.row(g, 'x4lan_lobby_cardrelations')   # own companies: a player's own faction relations
        self.assertEqual(relations.value()[1], 'on')
        relations.callback('x4lan_lobby_cardrelations', 'off')
        self.assertEqual(self.requests(g)[-1], 'CARDRULES|budget||off')
        relations.callback('x4lan_lobby_cardrelations', 'maybe')   # not a choice: nothing sent
        self.assertEqual(self.requests(g)[-1], 'CARDRULES|budget||off')

    def test_without_the_field_no_rows(self):
        lua, g = self.start()
        self.show_rows(lua, g, state(my_cards=None))
        self.assertFalse(any('card' in i for i in self.ids(g)))

    def test_clutter_hidden_when_own_starts_off_and_revealed_when_enabled(self):
        lua, g = self.start()
        off_cards = {'items': [{'name': 'Paranid fighter', 'chosen': False, 'ship': 'ship_par_s_fighter_01_a_macro',
                                'money': 123456, 'base': 'budget'}],
                     'chosen': False, 'cards': True, 'rules': {'rule': 'off', 'budget': 0, 'relations': 'on'}}
        self.show_rows(lua, g, state(my_cards=off_cards))
        ids = self.ids(g)
        self.assertIn('x4lan_lobby_cardrules', ids)
        self.assertNotIn('x4lan_lobby_hostcard', ids)
        self.assertNotIn('x4lan_lobby_cardbudget', ids)
        self.assertNotIn('x4lan_lobby_cardrelations', ids)
        for rule in ('budget', 'creative'):
            on_cards = dict(off_cards, rules={'rule': rule, 'budget': 0, 'relations': 'on'})
            self.show_rows(lua, g, state(my_cards=on_cards))
            ids = self.ids(g)
            self.assertIn('x4lan_lobby_cardrules', ids)
            self.assertIn('x4lan_lobby_hostcard', ids)
            self.assertIn('x4lan_lobby_cardbudget', ids)
            self.assertIn('x4lan_lobby_cardrelations', ids)

    def test_empty_items_shows_custom_game_editor_hint(self):
        lua, g = self.start()
        empty = {'items': [], 'chosen': False, 'cards': True, 'rules': {'rule': 'budget', 'budget': 0, 'relations': 'on'}}
        self.show_rows(lua, g, state(my_cards=empty))
        self.assertFalse(g.X4LAN_LOBBY.has_saved_custom_starts())
        hint = self.row(g, 'x4lan_lobby_mycard_hint').name
        self.assertIn('Custom Game Editor', hint)
        self.assertIn('not an in-game save', hint)
        self.assertEqual(self.row(g, 'x4lan_lobby_hostcard_hint').name, hint)
        # With at least one saved item, the hint disappears
        self.show_rows(lua, g, state())
        self.assertTrue(g.X4LAN_LOBBY.has_saved_custom_starts())
        self.assertNotIn('x4lan_lobby_mycard_hint', self.ids(g))
        self.assertNotIn('x4lan_lobby_hostcard_hint', self.ids(g))

    def test_all_card_mismatch_warnings(self):
        lua, g = self.start()
        budget_card = {'name': 'Paranid fighter', 'chosen': True, 'ship': 'ship_par_s_fighter_01_a_macro',
                       'money': 2000000, 'base': 'budget'}
        creative_card = {'name': 'Rich', 'chosen': True, 'ship': 'ship_arg_m_frigate_01_a_macro',
                         'money': 5000000, 'base': 'creative'}
        custom_starts = [{'id': 'custom_creative', 'label': 'Custom Game (Creative)', 'story': False, 'default': True},
                         {'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'story': False}]
        # Case A: custom_creative selected in Start while Own starts is Off -> warning right under Start, not duplicated
        self.show_rows(lua, g, state(
            my_cards={'items': [], 'chosen': False, 'cards': True, 'rules': {'rule': 'off', 'budget': 0}},
            host_starts=custom_starts))
        self.assertIn('Starts a blank Custom Game', g.X4LAN_LOBBY.card_mismatch_warning())
        self.assertIn('x4lan_lobby_start_cardwarn', self.ids(g))
        self.assertNotIn('x4lan_lobby_cardwarn', self.ids(g))
        # Case A with Own starts enabled but no saved custom start chosen -> warning under Own starts
        self.show_rows(lua, g, state(
            my_cards={'items': [], 'chosen': False, 'cards': True, 'rules': {'rule': 'creative', 'budget': 0}},
            host_starts=custom_starts))
        self.assertIn('Starts a blank Custom Game', self.row(g, 'x4lan_lobby_cardwarn').name)
        # Case B: Creative custom start chosen while Own starts is budget or off
        for rule in ('off', 'budget'):
            self.show_rows(lua, g, state(
                my_cards={'items': [creative_card], 'chosen': True, 'cards': True,
                          'rules': {'rule': rule, 'budget': 0}}))
            warn = self.row(g, 'x4lan_lobby_cardwarn').name
            self.assertIn('Creative', warn)
            self.assertIn('budgeted and creative', warn)
        # Case C: Budgeted custom start chosen while Own starts is Off
        self.show_rows(lua, g, state(
            my_cards={'items': [budget_card], 'chosen': True, 'cards': True,
                      'rules': {'rule': 'off', 'budget': 0}}))
        warn = self.row(g, 'x4lan_lobby_cardwarn').name
        self.assertIn('Own starts is Off', warn)
        # Case D: Selected custom start exceeds budget limit
        self.show_rows(lua, g, state(
            my_cards={'items': [budget_card], 'chosen': True, 'cards': True,
                      'rules': {'rule': 'budget', 'budget': 1000000}}))
        self.assertIn('exceeds the budget limit', self.row(g, 'x4lan_lobby_cardwarn').name)
        # Valid match: budgeted card within budget -> no warning
        self.show_rows(lua, g, state(
            my_cards={'items': [budget_card], 'chosen': True, 'cards': True,
                      'rules': {'rule': 'budget', 'budget': 5000000}}))
        self.assertIsNone(g.X4LAN_LOBBY.card_mismatch_warning())
        self.assertNotIn('x4lan_lobby_cardwarn', self.ids(g))


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class NativeForm(views.Views):
    """The views X4 draws."""
    SHOWS = 'host'

    def test_the_rows_are_drawn_and_send_their_requests(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state())
        self.clean(g)
        texts = drawn.texts()
        self.assertNotIn('Your custom start', texts)        # a joiner picks it in the lobby, the host here
        self.assertIn('Own starts', texts)
        self.assertIn("Host's custom start", texts)
        self.assertIn('Own start relations', texts)
        mine = next(c for c in drawn.of_type('dropdown') if [o.id for o in fake.lua_list(c.options)][:2] == ['none', 'card1'])
        self.assertEqual(g.props_of(mine.properties).startOption, 'card3')
        drawn = self.show(lua, g, state(), more=False)      # folded: only what stands in the chosen start's way
        self.assertNotIn('Own starts', drawn.texts())
        self.assertTrue(any('Your selected custom start is Creative' in t for t in drawn.texts()), drawn.texts())

    def test_a_joiner_of_a_shared_company_reads_what_the_start_does_not_bring(self):
        lua, g = self.start()
        line = 'One shared company: its relations, research and blueprints stay as they are'
        for mode, said in (('coop', True), ('factions', False)):
            drawn = self.show(lua, g, state(phase='waiting', host=False, slot=2, game={'players_max': 8, 'mode': mode}))
            self.clean(g)
            self.assertIn('Your start', drawn.texts())
            self.assertEqual(line in drawn.texts(), said)

    def test_a_tests_page_picks_go_through_the_dropdowns_own_handlers_once(self):
        # X4LS_TEST_PAGE_PICKS (lobby.py test_page_picks): the custom start by its name and the host's rule, once each
        lua, g = self.start(lobby="{netplay = true, picks = {'card=Paranid fighter', 'rule=creative', 'card=Broken'}}")
        self.show(lua, g, state())
        requests = list(self.requests(g))
        self.assertIn('CARD|Paranid fighter', requests)
        self.assertIn('CARDRULES|creative||on', requests)
        self.assertFalse(any(r == 'CARD|Broken' for r in requests))   # one that cannot be brought is never picked
        self.show(lua, g, state())   # drawn again: nothing more
        self.assertEqual(sum(1 for r in self.requests(g) if r.startswith('CARD|')), 1)

    def test_clutter_hidden_when_off_and_host_custom_start_synced_when_enabled(self):
        lua, g = self.start()
        off_cards = {'items': [{'name': 'Paranid fighter', 'chosen': False, 'ship': 'ship_par_s_fighter_01_a_macro',
                                'money': 123456, 'base': 'budget'}],
                     'chosen': False, 'cards': True, 'rules': {'rule': 'off', 'budget': 0, 'relations': 'on'}}
        drawn = self.show(lua, g, state(my_cards=off_cards))
        self.clean(g)
        texts = drawn.texts()
        self.assertIn('Own starts', texts)
        self.assertNotIn("Host's custom start", texts)
        self.assertNotIn('Own start relations', texts)
        self.assertFalse(any(any(o.text == 'No limit' for o in fake.lua_list(c.options)) for c in drawn.of_type('dropdown')))
        # Enable Own starts -> budget, Host's custom start, and Own start relations appear; host picker sends CARD|
        on_cards = dict(off_cards, rules={'rule': 'budget', 'budget': 0, 'relations': 'on'})
        drawn = self.show(lua, g, state(my_cards=on_cards))
        self.clean(g)
        texts = drawn.texts()
        self.assertIn("Host's custom start", texts)
        self.assertIn('Own start relations', texts)
        self.assertTrue(any(any(o.text == 'No limit' for o in fake.lua_list(c.options)) for c in drawn.of_type('dropdown')))
        host_dd = next(c for c in drawn.of_type('dropdown')
                       if any(o.text == "None: use the game's Start" for o in fake.lua_list(c.options)))
        host_dd.handlers.onDropDownConfirmed(None, 'card1')
        self.assertEqual(self.requests(g)[-1], 'CARD|Paranid fighter')

    def test_empty_items_shows_inline_editor_hint_and_start_warning_on_large_page(self):
        lua, g = self.start()
        empty_off = {'items': [], 'chosen': False, 'cards': True, 'rules': {'rule': 'off', 'budget': 0}}
        custom_starts = [{'id': 'custom_creative', 'label': 'Custom Game (Creative)', 'story': False, 'default': True}]
        drawn = self.show(lua, g, state(my_cards=empty_off, host_starts=custom_starts))
        self.clean(g)
        texts = drawn.texts()
        self.assertTrue(any('Starts a blank Custom Game' in t and 'under More settings' in t for t in texts))
        drawn = self.show(lua, g, state(my_cards=dict(empty_off, rules={'rule': 'budget', 'budget': 0}), host_starts=custom_starts))
        self.clean(g)
        self.assertTrue(any('Custom Game Editor' in t and 'not an in-game save' in t for t in drawn.texts()))

    def test_hosting_waiting_room_shows_host_start_picker_and_rule_summary(self):
        lua, g = self.start()
        host_cards = {'items': [{'name': 'Paranid fighter', 'chosen': False, 'ship': 'ship_par_s_fighter_01_a_macro',
                                 'money': 123456, 'base': 'budget'},
                                {'name': 'Rich', 'chosen': True, 'ship': 'ship_arg_m_frigate_01_a_macro',
                                 'money': 5000000, 'base': 'creative'}],
                      'chosen': True, 'cards': True, 'rules': {'rule': 'creative', 'budget': 0, 'relations': 'on'}}
        base_row = {
            'name': 'hosting_own_start',
            'phase': 'hosting',
            'host': True,
            'can_start': True,
            'code': 'ABCD-EFGH',
            'lines': ['Hosting.'],
            'players': [{'slot': 1, 'name': 'Host', 'host': True, 'ready': True},
                        {'slot': 2, 'name': 'Friend', 'ready': True}],
            'game': {'name': 'Custom Room', 'public': False, 'players_max': 2, 'start': 'x4ep1_gamestart_discover'},
            'my_cards': host_cards,
            'host_starts': [{'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'story': False},
                            {'id': 'eod_lostfish', 'label': 'Lost Fish', 'story': False, 'galaxy': True, 'players': True}],
        }
        drawn = self.show(lua, g, views.state_of(base_row, stamp=2))
        self.clean(g)
        texts = drawn.texts()
        self.assertTrue(any('Own starts: Budgeted & Creative' in t for t in texts))
        self.assertIn('Your start', texts)
        dd = next(c for c in drawn.of_type('dropdown')
                  if any(o.text == "None: use the game's Start" for o in fake.lua_list(c.options)))
        opts = list(fake.lua_list(dd.options))
        # Host picker lists only saved Custom Game Editor starts (no joiner start:<id> picks)
        self.assertFalse(any('Lost Fish' in o.text for o in opts))
        dd.handlers.onDropDownConfirmed(None, 'card1')
        self.assertEqual(self.requests(g)[-1], 'CARD|Paranid fighter')
        # Mismatch warning inside hosting lobby when Creative card chosen under Budgeted rule
        budget_row = dict(base_row, my_cards=dict(host_cards, rules={'rule': 'budget', 'budget': 0, 'relations': 'on'}))
        drawn = self.show(lua, g, views.state_of(budget_row, stamp=3))
        self.clean(g)
        self.assertTrue(any('Own starts: Budgeted' in t for t in drawn.texts()))
        self.assertTrue(any('Creative' in t and 'budgeted and creative' in t for t in drawn.texts()))
        # Continued saved game: host does NOT see Your start picker
        cont_row = dict(base_row, slot_info=[{'slot': 1, 'last': 'Host', 'new': False, 'yours': True}])
        drawn = self.show(lua, g, views.state_of(cont_row, stamp=4))
        self.clean(g)
        self.assertNotIn('Your start', drawn.texts())
        # Own starts Off: host does NOT see Your start picker, sees Own starts: Off in Game summary
        off_row = dict(base_row, my_cards=dict(host_cards, rules={'rule': 'off', 'budget': 0, 'relations': 'on'}))
        drawn = self.show(lua, g, views.state_of(off_row, stamp=5))
        self.clean(g)
        self.assertTrue(any('Own starts: Off' in t for t in drawn.texts()))
        self.assertNotIn('Your start', drawn.texts())
        # Joiner sees host's Own starts rule in Game summary from manifest card_rule
        join_row = {
            'name': 'waiting_rule_summary',
            'phase': 'waiting',
            'host': False,
            'slot': 2,
            'lines': ['Waiting for the host to start.'],
            'players': [{'slot': 1, 'name': 'Host', 'host': True, 'ready': True},
                        {'slot': 2, 'name': 'Joiner', 'ready': True}],
            'game': {'name': 'Custom Room', 'public': False, 'players_max': 2,
                     'card_rule': 'budget', 'card_budget': 5000000},
            'my_cards': host_cards,
        }
        drawn = self.show(lua, g, views.state_of(join_row, stamp=6))
        self.clean(g)
        self.assertTrue(any('Own starts: Budgeted (max 5,000,000 Cr)' in t for t in drawn.texts()))
        self.assertIn('Your start', drawn.texts())

    def test_joiner_picker_excludes_blank_custom_editor_templates_and_keeps_cards_and_stock_starts(self):
        lua, g = self.start()
        starts = [
            {'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'story': False},
            {'id': 'custom_creative', 'label': 'Custom Game (Creative)', 'story': False},
            {'id': 'custom_budgeted', 'label': 'Custom Game (Budgeted)', 'story': False},
            {'id': 'eod_lostfish', 'label': 'Lost Fish', 'story': False, 'galaxy': True, 'players': True},
        ]
        join_row = {
            'name': 'joiner_no_editor_trap',
            'phase': 'waiting',
            'host': False,
            'slot': 2,
            'lines': ['Waiting for the host to start.'],
            'players': [{'slot': 1, 'name': 'Host', 'host': True, 'ready': True},
                        {'slot': 2, 'name': 'Joiner', 'ready': True}],
            'game': {'name': 'Custom Room', 'public': False, 'players_max': 2,
                     'card_rule': 'creative'},
            'my_cards': CARDS,
            'host_starts': starts,
        }
        drawn = self.show(lua, g, views.state_of(join_row, stamp=7))
        self.clean(g)
        dd = next(c for c in drawn.of_type('dropdown')
                  if any(o.text == "None: the host's start" for o in fake.lua_list(c.options)))
        cards_sent = [o.card for o in fake.lua_list(dd.options)]
        self.assertIn('Paranid fighter', cards_sent)
        self.assertIn('Rich', cards_sent)
        self.assertIn('start:x4ep1_gamestart_discover', cards_sent)
        self.assertIn('start:eod_lostfish', cards_sent)
        self.assertNotIn('start:custom_creative', cards_sent)
        self.assertNotIn('start:custom_budgeted', cards_sent)
        # a start the host's game cannot give is grey behind the others, with the reason, and is not sent
        why = 'Needs Cradle of Humanity, which this server does not run'
        gone = dict(join_row, game=dict(join_row['game'], start='x4ep1_gamestart_discover', no_starts=[{'id': 'eod_lostfish', 'why': why}]))
        drawn_gone = self.show(lua, g, views.state_of(gone, stamp=17))
        self.clean(g)
        last = fake.lua_list(next(c for c in drawn_gone.of_type('dropdown')
                                  if any(o.text == "None: the host's start" for o in fake.lua_list(c.options))).options)[-1]
        self.assertEqual((last.text, last.active, last.mouseovertext, last.card), ('Lost Fish', False, why, None))
        # Empty saved custom starts in joiner waiting room shows the Save (Export) hint
        empty_join = dict(join_row, my_cards={'items': [], 'chosen': False, 'cards': True,
                                              'rules': {'rule': 'creative', 'budget': 0}})
        drawn_empty = self.show(lua, g, views.state_of(empty_join, stamp=8))
        self.clean(g)
        self.assertTrue(any('Save (Export)' in t and 'Custom Game Editor' in t for t in drawn_empty.texts()))
        # Continued saved game: joiner STILL sees Your start picker with 'None: keep saved ship'
        cont_join = dict(join_row, slot=1,
                         players=[{'slot': 1, 'name': 'ExHost', 'ready': True},
                                  {'slot': 2, 'name': 'ReHost', 'host': True, 'ready': True}],
                         slot_info=[{'slot': 1, 'last': 'ExHost', 'new': False, 'yours': True},
                                    {'slot': 2, 'last': 'ReHost', 'new': False, 'yours': False}],
                         game={'name': 'Rehosted', 'public': False, 'players_max': 2,
                               'continued': True, 'card_rule': 'creative'})
        drawn_cont = self.show(lua, g, views.state_of(cont_join, stamp=9))
        self.clean(g)
        self.assertIn('Your start', drawn_cont.texts())
        dd_cont = next(c for c in drawn_cont.of_type('dropdown')
                       if any(o.text == 'None: keep saved ship' for o in fake.lua_list(c.options)))
        self.assertIsNotNone(dd_cont)


for _name in [n for n in dir(page.Page) if n.startswith('test_')]:
    setattr(RowsForm, _name, None)
for _name in [n for n in dir(views.Views) if n.startswith('test_')]:
    setattr(NativeForm, _name, None)


if __name__ == '__main__':
    unittest.main()
