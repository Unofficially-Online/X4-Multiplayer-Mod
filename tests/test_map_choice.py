"""The page's switch "Map in the browser" (src/lockstep/launcher/mapchoice.py): off until the player turns it on, kept for
this install, in the environment of the games started from then on, never over a value set on this PC, and shown on both
forms of the page. No X4 runs here."""
import json
import os
import sys
import tempfile
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tests'))
from lockstep.launcher import loadingchoice, mapchoice, netplay, session  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None

SWITCH, MARK = mapchoice.SWITCH, mapchoice.MARK
WINDOW = sys.platform == 'win32'


def shown(on, fixed=''):
    return {'on': on, 'fixed': fixed, 'window': WINDOW}


class Kept(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.player = Path(folder.name) / 'local' / 'player.json'
        patch = mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(self.player)})
        patch.start()
        self.addCleanup(patch.stop)
        for name in (SWITCH, MARK, 'X4LS_CLIENT_MAPS'):
            os.environ.pop(name, None)
        self.said = []


class Choice(Kept):
    def test_who_never_touched_it_has_no_map(self):
        env = {}
        self.assertEqual(mapchoice.put_in(env), shown(False))
        self.assertEqual(env, {})
        self.assertNotIn('webmap', session.client_tail())

    def test_on_and_off_again(self):
        mapchoice.choose(True)
        env = {}
        self.assertEqual(mapchoice.put_in(env), shown(True))
        self.assertEqual(env, {SWITCH: '1', MARK: '1'})
        child = dict(env)   # a launcher started by this one: still the page's own, not set by hand
        self.assertEqual(mapchoice.page_view(child), shown(True))
        mapchoice.choose(False)
        self.assertEqual(mapchoice.put_in(child), shown(False))
        self.assertEqual(child, {})

    def test_a_value_set_on_this_pc_wins(self):
        for value, on, choice in (('1', True, False), ('0', False, True)):
            with self.subTest(value=value):
                mapchoice.choose(choice)
                env = {SWITCH: value}
                self.assertEqual(mapchoice.put_in(env), shown(on, f'{SWITCH}={value}'))
                self.assertEqual(env, {SWITCH: value})
        mapchoice.choose(False)
        env = {SWITCH: 'yes'}   # no value the launcher knows
        self.assertEqual(mapchoice.put_in(env), shown(False))

    def test_the_other_choices_and_the_name_stay(self):
        self.player.parent.mkdir(parents=True)
        self.player.write_text('{"name": "Somebody", "sector_loading": true}', encoding='utf-8')
        mapchoice.choose(True)
        loadingchoice.choose(False)
        self.assertEqual(json.loads(self.player.read_text(encoding='utf-8')),
                         {'name': 'Somebody', 'sector_loading': False, 'browser_map': True})
        for text in ('[1]', 'no json', '{"browser_map": 1}'):
            self.player.write_text(text, encoding='utf-8')
            self.assertIs(mapchoice.chosen(), False, text)


class Flow(Kept):
    def flow(self):
        config = netplay.FlowConfig(kit=None, release='0.29.7', master_url='')
        with mock.patch.object(netplay, 'installed_launcher', return_value=False):
            return netplay.Flow(config, netplay.Backend(),
                                netplay.Network(masterclient=None, nat=None, netifs=None, landisco=None), log=self.said.append)

    def test_the_request(self):
        for text, on in (('WEBMAP|0', False), ('WEBMAP|1', True)):
            self.assertEqual(netplay.parse_request(text), netplay.Request('WEBMAP', on=on))
            self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
        for text in ('WEBMAP', 'WEBMAP|', 'WEBMAP|2', 'WEBMAP|on'):
            self.assertIsNone(netplay.parse_request(text), text)

    def test_the_click_counts_for_the_next_game_and_the_next_launcher(self):
        row = 'X4LAN_CONFIG.native_gate_webmap_log = true'
        flow = self.flow()
        self.assertEqual(flow.state.view()[3]['webmap'], shown(False))
        self.assertNotIn(row, session.client_tail())
        flow.request('WEBMAP|1')
        self.assertEqual(flow.state.view()[3]['webmap'], shown(True))
        self.assertIn(row, session.client_tail())
        os.environ.pop(SWITCH)
        os.environ.pop(MARK)
        self.assertEqual(self.flow().state.view()[3]['webmap'], shown(True))   # the next evening
        self.assertIn(row, session.client_tail())
        flow.request('WEBMAP|0')
        self.assertEqual(flow.state.view()[3]['webmap'], shown(False))
        self.assertNotIn(row, session.client_tail())

    def test_while_a_game_is_played_it_is_kept_for_the_next_load(self):
        flow = self.flow()
        flow.job = types.SimpleNamespace(alive=lambda: True, replaceable=False)
        flow.request('WEBMAP|1')
        self.assertIs(mapchoice.chosen(), True)
        self.assertEqual(flow.state.view()[3]['webmap'], shown(True))

    def test_a_choice_that_cannot_be_kept_is_said_and_changes_nothing(self):
        flow = self.flow()
        with mock.patch.object(loadingchoice.os, 'replace', side_effect=PermissionError(13, 'in use')):
            flow.request('WEBMAP|1')
        self.assertIn('netplay: the choice of the map in the browser could not be kept: in use', self.said)
        self.assertEqual(flow.state.view()[3]['webmap'], shown(False))
        self.assertNotIn(SWITCH, os.environ)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class Page(unittest.TestCase):
    def view(self, webmap):
        import test_native_gate_lobby_views as views
        import x4_widget_fake as fake
        lua = LuaRuntime()
        lua.execute(views.BASE + fake.WIDGETS + fake.MENU + '\nX4LAN_CONFIG = {enabled = false, lobby = {netplay = true}}\n')
        lua.execute(views.LOBBY)
        lua.execute('X4LAN_LOBBY.SECOND_CLICK_S = 0; X4LAN_LOBBY.TAKEN_HOLD_S = 0')
        g = lua.globals()
        g.scripts.onUpdate()
        row = dict(views.preview('idle-host-starts'), player_name={'name': 'Mara', 'from': ''})
        lua.execute('X4LAN_LOBBY.state = ' + views.state_of(dict(row, webmap=webmap) if webmap else row))
        g.menu.submenuHandler('x4lan_lobby_settings')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        prefix = '[X4LAN] LOBBY REQUEST '
        return g, drawn, lambda: [t[len(prefix):] for t in fake.lua_list(g.logs) if t.startswith(prefix)]

    def button(self, g, drawn, tip='a map of it in this PC'):
        found = [b for b in drawn.of_type('button') if tip in str(g.props_of(b.properties).mouseOverText)]
        self.assertEqual(len(found), 1)
        return found[0]

    def test_the_form(self):
        for on, asked in ((False, 'WEBMAP|1'), (True, 'WEBMAP|0')):
            with self.subTest(on=on):
                g, drawn, requests = self.view({'on': on, 'fixed': '', 'window': True})
                self.assertIn('Map in the browser', drawn.texts())
                button = self.button(g, drawn)
                self.assertIn("press 'Open map' in the loading window.", g.props_of(button.properties).mouseOverText)
                button.handlers.onClick()
                self.assertEqual(requests(), [asked])

    def test_set_on_this_pc_and_no_loading_window(self):
        g, drawn, _ = self.view({'on': True, 'fixed': 'X4LS_WEBMAP=1', 'window': False})
        props = g.props_of(self.button(g, drawn).properties)
        self.assertIs(props.active, False)
        self.assertIn("its address stands in the launcher's log.", props.mouseOverText)
        self.assertTrue(props.mouseOverText.endswith('Set on this PC by X4LS_WEBMAP=1.'))

    def test_an_older_launcher_has_no_row(self):
        _, drawn, _ = self.view(None)
        self.assertNotIn('Map in the browser', drawn.texts())

    def test_the_plain_rows(self):
        import test_native_gate_lobby_page as pages
        page = pages.Page()
        lua, g = page.start()
        page.state(lua, "{stamp = 1, phase = 'idle', lines = {}, webmap = {on = false, fixed = '', window = true}}")
        page.open(g)
        row = page.row(g, 'x4lan_lobby_webmap')
        self.assertTrue(row.selectable)
        self.assertEqual(row.value, 'Off')
        row.callback()
        self.assertEqual(page.requests(g)[-1], 'WEBMAP|1')
        page.state(lua, "{stamp = 2, phase = 'idle', lines = {}, webmap = {on = true, fixed = 'X4LS_WEBMAP=1', window = true}}")
        page.open(g)
        self.assertFalse(page.row(g, 'x4lan_lobby_webmap').selectable)


if __name__ == '__main__':
    unittest.main()
