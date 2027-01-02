"""The Host form's DLC packs on the Multiplayer page (tools/dev/native_gate_lobby.lua; docs/NETPLAY.md "Same DLCs"): the
short row, the list, DLC|<id>|on or off, and a pack that must stay on with its reason. Both forms of the page, as in
test_native_gate_lobby_mods.py. Under LuaJIT (lupa); no X4 runs here."""
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import test_native_gate_lobby_page as page  # noqa: E402
import test_native_gate_lobby_views as views  # noqa: E402

LuaRuntime = views.LuaRuntime
STARTS = [{'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'story': False, 'default': True},
          {'id': 'x4ep1_gamestart_hyperion', 'label': 'Hyperion Start', 'story': False, 'dlc': 'ego_dlc_mini_01'}]


def packs(*off, why=None):
    rows = [{'id': 'ego_dlc_terran', 'label': 'Cradle of Humanity', 'on': True},
            {'id': 'ego_dlc_mini_01', 'label': 'Hyperion Pack', 'on': True},
            {'id': 'ego_dlc_mini_02', 'label': 'Envoy Pack', 'on': True}]
    for row in rows:
        row['on'] = row['id'] not in off
        if why and row['id'] == 'ego_dlc_terran':
            row['why'] = why
    return rows


def state(rows, stamp=1):
    return views.state_of({'name': 'dlcs', 'phase': 'idle', 'lines': ['Ready.'], 'host_dlcs': rows, 'host_starts': STARTS},
                          stamp=stamp)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class NativeForm(views.Views):
    SHOWS = 'host'

    def labels(self, drawn):
        return [t for t in drawn.texts() if t.startswith('DLC pack')]

    def toggles(self, drawn):
        return [c for c in drawn.of_type('button')
                if str(c.label) in ('On (click to turn off)', 'Off (click to turn on)')]

    def test_all_on_is_one_row_and_change_opens_the_list(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state(packs()))
        self.clean(g)
        self.assertEqual((self.labels(drawn), self.toggles(drawn)), (['DLC packs: all on'], []))
        drawn.press('Change ...')
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)
        drawn = self.show(lua, g, state(packs()))
        self.clean(g)
        self.assertEqual(self.labels(drawn), ['DLC pack: Cradle of Humanity', 'DLC pack: Hyperion Pack', 'DLC pack: Envoy Pack'])
        self.toggles(drawn)[2].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'DLC|ego_dlc_mini_02|off')
        drawn = self.show(lua, g, state(packs('ego_dlc_mini_02'), stamp=2))
        drawn.press('Done')
        drawn = self.show(lua, g, state(packs('ego_dlc_mini_02'), stamp=2))
        self.clean(g)
        self.assertEqual(self.labels(drawn), ['DLC pack: Envoy Pack', 'DLC packs'])     # closed: the ones that are off
        self.toggles(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'DLC|ego_dlc_mini_02|on')

    def test_a_needed_pack_has_its_reason_and_no_button(self):
        lua, g = self.start()
        lua.execute("X4LAN_LOBBY.dlcs_open(true)")
        drawn = self.show(lua, g, state(packs(why='The mod My Mod needs it.')))
        self.clean(g)
        self.assertIn('On. The mod My Mod needs it.', drawn.texts())
        self.assertEqual(len(self.toggles(drawn)), 2)

    def test_a_tests_picks_press_the_buttons(self):
        lua, g = self.start("{netplay = true, picks = {'dlcs=open', 'dlc=ego_dlc_mini_01', 'dlc=ego_dlc_mini_02'}}")
        self.show(lua, g, state(packs()))
        self.show(lua, g, state(packs()))
        self.show(lua, g, state(packs(*('ego_dlc_mini_01', 'ego_dlc_mini_02')), stamp=2))
        self.clean(g)
        self.assertEqual([r for r in self.requests(g) if r.startswith('DLC')],
                         ['DLC|ego_dlc_mini_01|off', 'DLC|ego_dlc_mini_02|off'])

    def test_a_tests_picks_continue_a_saved_game_with_a_mods_start_for_the_new_player(self):
        """The rows of a saved game on the drawn form, pressed as a person does: Players, New players start, Continue last."""
        lua, g = self.start("{netplay = true, picks = {'addplayers=4', 'addstart=eod_x', 'addstart4=x4ep1_gamestart_discover', "
                            "'continue=press'}}")
        rows = [*STARTS, {'id': 'eod_x', 'label': 'Eod', 'galaxy': True, 'mod': 'a', 'players': True, 'story': False}]
        save = {'id': '0a' * 8, 'save': 's.xml.gz', 'kind': 'named', 'players': 2, 'names': 'Ana, Ben', 'slot': 1}
        fields = {'name': 'c', 'phase': 'idle', 'lines': ['Ready.'], 'host_starts': rows,
                  'saved_games': [dict(save, name='Eve', game='1b' * 8, start='eod_x', mode='coop', saves=1, list=[save])],
                  'save_starts': {'save': save['id'], 'same': True}}
        lua.execute("X4LAN_LOBBY.open_view = nil")
        for stamp in range(1, 6):
            self.show(lua, g, views.state_of(fields, stamp=stamp), 'saved')
        self.clean(g)
        self.assertEqual([r for r in self.requests(g) if r.startswith('CONTINUE')],
                         ['CONTINUE|0|' + save['id'] + '|Eve|players=4|start=eod_x|starts=4:x4ep1_gamestart_discover'])

    def test_without_the_launchers_list_there_is_no_row(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state(None))
        self.clean(g)
        self.assertEqual(self.labels(drawn), [])


# The Views harness's own tests run in their module; this class runs only the tests above.
for _name in [n for n in dir(views.Views) if n.startswith('test_')]:
    setattr(NativeForm, _name, None)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class ExtensionsPage(views.Views):
    """One sentence above X4's own text on its Extensions page, in X4 Online's X4 alone."""

    def text(self, config=None):
        lua, g = self.start(config) if config else self.start()
        lua.execute("""
          PAGE_OF_X4 = {warningExtensions = function() return 'stock' end}
          X4LAN_LOBBY.extensions_page(PAGE_OF_X4)""")
        return str(lua.eval('PAGE_OF_X4.warningExtensions()'))

    def test_the_sentence(self):
        text = self.text()
        self.assertTrue(text.endswith('\n\nstock'))
        self.assertIn('counts for the next NEW game you host', text)
        self.assertIn('A saved game keeps the packs it was made with.', text)

    def test_not_in_a_steam_started_x4(self):
        self.assertEqual(self.text("{netplay = true, pipe = 'x4online'}"), 'stock')


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class RowsForm(page.Page):
    def test_the_rows_and_the_chosen_starts_pack(self):
        lua, g = self.start()

        def rows(text):
            self.state(lua, text)
            self.open(g)
            return [i for i in self.ids(g) if i.startswith('x4lan_lobby_dlc')]
        self.assertEqual(rows(state(packs())), ['x4lan_lobby_dlcschange'])
        self.row(g, 'x4lan_lobby_dlcschange').callback()
        shown = rows(state(packs()))
        self.assertEqual(shown, ['x4lan_lobby_dlc_ego_dlc_terran', 'x4lan_lobby_dlc_ego_dlc_mini_01',
                                 'x4lan_lobby_dlc_ego_dlc_mini_02', 'x4lan_lobby_dlcsdone'])
        self.row(g, 'x4lan_lobby_dlc_ego_dlc_mini_01').callback()
        self.assertEqual(self.requests(g)[-1], 'DLC|ego_dlc_mini_01|off')
        lua.execute('X4LAN_LOBBY.dlc_pending = {}')
        self.row(g, 'x4lan_lobby_start').callback('x4lan_lobby_start', 'x4ep1_gamestart_hyperion')
        rows(state(packs()))
        self.assertIn('On. The start Hyperion Start needs it.', self.row(g, 'x4lan_lobby_dlc_ego_dlc_mini_01').name)


if __name__ == '__main__':
    unittest.main()
