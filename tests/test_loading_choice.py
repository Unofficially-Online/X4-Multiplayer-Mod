"""The host's page switch "Dynamic Sector Loading" (src/lockstep/launcher/loadingchoice.py): kept for this install, in
the game's environment before the joiners' list and any config.lua is made, never over a value set on this PC, and shown
on both forms of the page. No X4 runs here."""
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
from lockstep.launcher import hostswitches, loadingchoice, nethost, netjoin, netplay  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None

SWITCH = loadingchoice.SWITCH


# What everybody plays with when the page's switch is off: no sector is shared out either.
LOADING_OFF = {**{name: value for name, value in hostswitches.DEFAULTS.items() if name not in hostswitches.SHARING},
               **hostswitches.UNSHARED, SWITCH: '0'}


class Kept(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.player = Path(folder.name) / 'local' / 'player.json'
        patch = mock.patch.dict(os.environ, {'X4LS_PLAYER_FILE': str(self.player)})
        patch.start()
        self.addCleanup(patch.stop)
        for name in (SWITCH, loadingchoice.MARK):
            os.environ.pop(name, None)
        self.said = []


class Choice(Kept):
    def test_a_host_who_never_touched_it_starts_as_before(self):
        with mock.patch.object(loadingchoice, 'DEFAULT', True):
            env = {}
            self.assertTrue(loadingchoice.put_in(self.said.append, env))
            self.assertEqual(env, {})
            self.assertEqual(loadingchoice.page_view(env), {'on': True, 'fixed': ''})
        self.assertEqual(self.said, ["loading: Dynamic Sector Loading on for this game (the page's switch)"])

    def test_on_may_be_unset_because_the_library_has_it_on(self):
        text = (ROOT / 'src/native/rust/perf_engine/src/split_attention/mod.rs').read_text(encoding='utf-8')
        self.assertIn('loading.first().map_or(MODE_ACTIVE, ', text, 'the library\'s default changed: loadingchoice.put_in must '
                      'set the variable for On')
        self.assertRegex(text, r'MODE_ACTIVE: u8 = ' + loadingchoice.ACTIVE + ';')
        self.assertRegex(text, r'MODE_OFF: u8 = ' + loadingchoice.OFF + ';')

    def test_off_reaches_every_player_of_the_game(self):
        loadingchoice.choose(False)
        host = {}
        self.assertFalse(loadingchoice.put_in(self.said.append, host))
        sent = hostswitches.host_list(self.said.append, host)
        self.assertEqual(sent, LOADING_OFF)
        self.assertIn(f'{SWITCH}="0"', hostswitches.config_lines(host))
        joiner = {}
        self.addCleanup(hostswitches._own.clear)
        hostswitches.take(sent, self.said.append, joiner)
        self.assertEqual(joiner, sent)

    def test_the_default_is_one_constant_and_a_choice_outlives_it(self):
        with mock.patch.object(loadingchoice, 'DEFAULT', False):
            env = {}
            self.assertFalse(loadingchoice.put_in(environ=env))
            self.assertEqual(env[SWITCH], '0')
            loadingchoice.choose(True)
            self.assertTrue(loadingchoice.put_in(environ=env))
            self.assertEqual(env, {})
        loadingchoice.choose(False)
        with mock.patch.object(loadingchoice, 'DEFAULT', True):
            self.assertFalse(loadingchoice.chosen())

    def test_the_players_name_and_a_broken_file_are_kept_apart(self):
        self.player.parent.mkdir(parents=True)
        self.player.write_text('{"name": "Somebody", "chat_keys": "f8"}', encoding='utf-8')
        loadingchoice.choose(False)
        self.assertEqual(json.loads(self.player.read_text(encoding='utf-8')),
                         {'name': 'Somebody', 'chat_keys': 'f8', 'sector_loading': False})
        for text in ('[1]', 'no json', '{"sector_loading": "no"}'):
            self.player.write_text(text, encoding='utf-8')
            self.assertIs(loadingchoice.chosen(), loadingchoice.DEFAULT, text)

    def test_a_value_set_on_this_pc_wins(self):
        for value, on, choice in (('0', False, True), ('2', True, False), ('1', False, True)):
            with self.subTest(value=value):
                loadingchoice.choose(choice)
                env = {SWITCH: value}
                self.assertEqual(loadingchoice.page_view(env), {'on': on, 'fixed': f'{SWITCH}={value}'})
                self.assertEqual(loadingchoice.put_in(self.said.append, env), on)
                self.assertEqual(env, {SWITCH: value})
                self.assertIn(f'({SWITCH}={value} is set on this PC)', self.said[-1])
                loadingchoice.take_out(env)
                self.assertEqual(env, {SWITCH: value})

    def test_a_value_the_library_does_not_know_is_no_choice(self):
        loadingchoice.choose(False)
        env = {SWITCH: 'yes'}
        self.assertEqual(loadingchoice.page_view(env), {'on': False, 'fixed': ''})
        loadingchoice.put_in(environ=env)
        self.assertEqual(env[SWITCH], '0')
        loadingchoice.take_out(env)
        self.assertEqual(env, {SWITCH: 'yes'})

    def test_the_pages_own_value_is_never_taken_for_one_set_by_hand(self):
        loadingchoice.choose(False)
        env = {}
        loadingchoice.put_in(environ=env)
        child = dict(env)   # a launcher started by this one
        self.assertTrue(all(child.values()), 'Windows does not hand an empty variable on')
        self.assertEqual(loadingchoice.page_view(child), {'on': False, 'fixed': ''})
        loadingchoice.choose(True)
        self.assertTrue(loadingchoice.put_in(environ=child))
        self.assertEqual(child, {})

    def test_host_join_and_host_again(self):
        loadingchoice.choose(False)
        env = {}
        self.addCleanup(hostswitches._own.clear)
        loadingchoice.put_in(environ=env)
        hostswitches.release(env)          # netjoin.JoinJob.run
        loadingchoice.take_out(env)
        self.assertEqual(env, {})
        hostswitches.take({SWITCH: '2'}, self.said.append, env)
        self.assertEqual(env, {SWITCH: '2'})
        self.assertNotIn('own lose: X4MP_SPLIT_ATTENTION (here 0', self.said[-1])
        hostswitches.release(env)          # nethost.HostJob.run
        self.assertFalse(loadingchoice.put_in(environ=env))
        self.assertEqual(env[SWITCH], '0')
        self.assertFalse(loadingchoice.put_in(environ=env))   # a Resync's next round
        self.assertEqual(hostswitches.host_list(environ=env), LOADING_OFF)


START = {'load_at': 1, 'mode': 'relay', 'relay': {'host': '203.0.113.5', 'port': 47000, 'token': 'a' * 32}}


def start(mode='relay', path='', **relay):
    return netplay.checked_start(dict(START, mode=mode, path=path, relay=dict(START['relay'], **relay)))


class OldServer(Kept):
    """A lobby server whose relay takes no record as bytes cannot carry the sectors' pieces (netplay.sectors_as_the_relay_can)."""
    def setUp(self):
        super().setUp()
        self.addCleanup(hostswitches._own.clear)

    def play(self, told, host=None):
        """(the host's and the joiner's config.lua line, their environments) of a game that starts as `told`."""
        host, joiner = dict(host or {}), {}
        loadingchoice.put_in(self.said.append, host)
        sent = hostswitches.host_list(self.said.append, host)
        self.said.clear()
        network = {'mode': told['mode'], 'sectors_off': True}
        with mock.patch.dict(os.environ, host):
            netplay.sectors_as_the_relay_can(told, network, self.said.append)
            hosts, host = hostswitches.config_lines(), dict(os.environ)
            hostswitches.release()
            self.assertNotIn(SWITCH, os.environ)   # the next game made here begins with this PC's own again
        self.assertEqual('sectors_off' in network, netplay.SECTORS_OFF_ROW in self.said)
        hostswitches.take(sent, self.said.append, joiner)
        with mock.patch.dict(os.environ, joiner):
            netplay.sectors_as_the_relay_can(told, network, self.said.append)
            joiners = hostswitches.config_lines()
            values = hostswitches.values()
            hostswitches.release()
        return hosts, joiners, values

    def test_over_it_all_pcs_play_with_the_loading_off(self):
        for told in (start(), start(lane_bytes=1), start(lane_bytes='yes'), start(sector_bytes=1)):   # nothing said, and no word of ours
            hosts, joiners, values = self.play(told)
            self.assertEqual(hosts, joiners)
            self.assertEqual(values, LOADING_OFF)
            self.assertIn(f'{SWITCH}="0"', hosts)
            self.assertIn('X4MP_SECTOR_OWNER=false', hosts)
            self.assertEqual([row for row in self.said if row == netplay.SECTORS_OFF_ROW], [netplay.SECTORS_OFF_ROW]*2)

    def test_over_a_relay_that_can_the_sectors_are_shared_out(self):
        for told in (start(sector_bytes=True), start(lane_bytes=True), start('direct'), start(path='turn')):
            hosts, joiners, values = self.play(told)
            self.assertEqual(hosts, joiners)
            self.assertEqual(values, hostswitches.DEFAULTS)
            self.assertIn('X4MP_SECTOR_OWNER="near@600"', hosts)
            self.assertNotIn(netplay.SECTORS_OFF_ROW, self.said)

    def test_the_word_for_the_sectors_lets_nobody_into_a_running_game(self):
        self.assertEqual(netplay.late_over_old_server(start(sector_bytes=True), True), netplay.LATE_OLD_SERVER)
        self.assertIsNone(netplay.late_over_old_server(start(lane_bytes=True), True))

    def test_a_game_that_shares_none_is_left_as_it_is(self):
        for host in ({'X4MP_SECTOR_OWNER': '0'}, {SWITCH: '0'}):
            with mock.patch.dict(os.environ, host):
                before = hostswitches.values()
                netplay.sectors_as_the_relay_can(start(), {}, self.said.append)
                self.assertEqual(hostswitches.values(), before)
        self.assertEqual(self.said, [])

    def test_a_value_set_on_the_hosts_pc_is_back_for_the_next_game(self):
        with mock.patch.dict(os.environ, {'X4MP_SECTOR_OWNER': 'far@900'}):
            netplay.sectors_as_the_relay_can(start(), {}, self.said.append)
            self.assertNotIn('X4MP_SECTOR_OWNER', hostswitches.values())
            hostswitches.release()
            self.assertEqual(os.environ['X4MP_SECTOR_OWNER'], 'far@900')
            self.assertNotIn(SWITCH, os.environ)

    def test_both_ways_into_a_game_ask(self):
        for module, name in ((nethost, 'master_start'), (netjoin, 'wait_for_master_start')):
            text = Path(module.__file__).read_text(encoding='utf-8')
            body = text[text.index(f'def {name}('):]
            self.assertIn("netplay.sectors_as_the_relay_can(start, game['network'], self.flow.log)", body[:body.index('return netplay.SessionStart(')])


class Reached(Exception):
    pass


class Flow(Kept):
    def flow(self):
        config = netplay.FlowConfig(kit=None, release='0.30.0', master_url='')
        with mock.patch.object(netplay, 'installed_launcher', return_value=False):
            return netplay.Flow(config, netplay.Backend(),
                                netplay.Network(masterclient=None, nat=None, netifs=None, landisco=None), log=self.said.append)

    def test_a_joined_hosts_value_is_not_this_pcs(self):
        for own, view in ((None, {'on': True, 'fixed': ''}), ('0', {'on': False, 'fixed': f'{SWITCH}=0'})):
            with self.subTest(own=own):
                if own is not None:
                    os.environ[SWITCH] = own
                hostswitches.take({SWITCH: '0'} if own is None else {SWITCH: '2'}, self.said.append)
                self.addCleanup(hostswitches.release)
                flow = self.flow()   # the page after the joined game, before the next one
                flow.request('LOADING|1')
                self.assertEqual(flow.state.view()[3]['loading'], view)
                hostswitches.release()

    def test_the_request(self):
        for text, on in (('LOADING|0', False), ('LOADING|1', True)):
            self.assertEqual(netplay.parse_request(text), netplay.Request('LOADING', on=on))
            self.assertEqual(netplay.request_text(netplay.parse_request(text)), text)
        for text in ('LOADING', 'LOADING|', 'LOADING|2', 'LOADING|on'):
            self.assertIsNone(netplay.parse_request(text), text)

    def test_the_page_shows_it_and_the_next_launcher_remembers_it(self):
        flow = self.flow()
        self.assertEqual(flow.state.view()[3]['loading'], {'on': loadingchoice.DEFAULT, 'fixed': ''})
        flow.request('LOADING|0')
        self.assertIsNotNone(flow.page_pick_at)   # a test's first request waits for it (netlobby.hold_for_page_picks)
        self.assertEqual(flow.state.view()[3]['loading'], {'on': False, 'fixed': ''})
        self.assertNotIn(SWITCH, os.environ)   # only a game made here sets it
        self.assertEqual(self.flow().state.view()[3]['loading'], {'on': False, 'fixed': ''})
        flow.request('LOADING|1')
        self.assertEqual(flow.state.view()[3]['loading'], {'on': True, 'fixed': ''})

    def test_the_page_is_told_that_the_server_is_too_old(self):
        flow = self.flow()
        answers = iter(({'version': 1}, {'version': 1, 'lane_bytes': 1}, {'version': 1, 'sector_bytes': 1}, None))
        client = types.SimpleNamespace(health=lambda: next(answers))
        flow.config.master_url = 'https://203.0.113.5'
        flow.net.modules['masterclient'] = types.SimpleNamespace(MasterClient=lambda url: client, MasterError=OSError)
        for old in (True, False, False, False):
            self.assertEqual(flow.master(), (client, ''))
            view = flow.state.view()[3]['loading']
            self.assertEqual(view, {'on': loadingchoice.DEFAULT, 'fixed': '', **({'old_server': True} if old else {})})

    def test_not_while_a_game_is_made_or_played(self):
        flow = self.flow()
        flow.job = types.SimpleNamespace(alive=lambda: True, replaceable=False)
        flow.request('LOADING|0')
        self.assertEqual(loadingchoice.chosen(), loadingchoice.DEFAULT)
        self.assertIn('netplay: LOADING while a game is being hosted or joined: Cancel first', self.said)

    def test_hosting_puts_it_in_and_joining_takes_it_out_first(self):
        flow = types.SimpleNamespace(log=self.said.append, join_plan=mock.Mock(side_effect=Reached))
        config = types.SimpleNamespace(kit=None)
        loadingchoice.choose(False)
        host = types.SimpleNamespace(request=netplay.parse_request('HOST|0|2|G'), config=config, flow=flow,
                                     resync_round=mock.Mock(side_effect=Reached), on_end=mock.Mock(), tell_not_continued=mock.Mock(),
                                     in_this_way=lambda request: request)
        with mock.patch.object(nethost, 'lobby_only_check'), self.assertRaises(Reached):
            nethost.HostJob.run(host)
        self.assertEqual(hostswitches.values(), LOADING_OFF)
        join = types.SimpleNamespace(request=netplay.parse_request('JOIN'), config=config, flow=flow, check=None)
        with mock.patch.object(netjoin.netprep, 'stop'), self.assertRaises(Reached):
            netjoin.JoinJob.run(join)
        self.assertEqual(hostswitches.values(), hostswitches.DEFAULTS)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class Page(unittest.TestCase):
    def view(self, loading, lobby='{netplay = true}'):
        import test_native_gate_lobby_views as views
        import x4_widget_fake as fake
        lua = LuaRuntime()
        lua.execute(views.BASE + fake.WIDGETS + fake.MENU + '\nX4LAN_CONFIG = {enabled = false, lobby = ' + lobby + '}\n')
        lua.execute(views.LOBBY)
        lua.execute('X4LAN_LOBBY.SECOND_CLICK_S = 0; X4LAN_LOBBY.TAKEN_HOLD_S = 0')
        g = lua.globals()
        g.scripts.onUpdate()
        row = views.preview('idle-host-starts')
        lua.execute('X4LAN_LOBBY.state = ' + views.state_of(dict(row, loading=loading) if loading else row))
        lua.execute('X4LAN_LOBBY.form.more_open = true')
        g.menu.submenuHandler('x4lan_lobby_host')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        # (Direct connections is On / Off, too: told apart by its own mouse-over)
        boxes = [box for box in drawn.of_type('dropdown') if [o.text for o in fake.lua_list(box.options)] == ['On', 'Off']
                 and str(g.props_of(box.properties).mouseOverText or '') != str(g.X4LAN_LOBBY.P2P_TIP)]
        prefix = '[X4LAN] LOBBY REQUEST '
        return g, drawn, boxes, lambda: [t[len(prefix):] for t in fake.lua_list(g.logs) if t.startswith(prefix)]

    def test_the_form(self):
        g, drawn, boxes, requests = self.view({'on': True, 'fixed': ''})
        self.assertIn('Dynamic sectors', drawn.texts())
        self.assertEqual(len(boxes), 1)
        self.assertEqual(g.props_of(boxes[0].properties).startOption, 'on')
        self.assertTrue(any(t.startswith('Faster while players are in different sectors.') and 'Resync' in t for t in drawn.texts()))
        for choice in ('on', 'maybe', 'off'):   # the one shown, none of the choices, the other one
            boxes[0].handlers.onDropDownConfirmed(None, choice)
        self.assertEqual(requests(), ['LOADING|0'])
        g, drawn, boxes, requests = self.view({'on': False, 'fixed': ''})
        self.assertEqual(g.props_of(boxes[0].properties).startOption, 'off')
        self.assertTrue(any(t.startswith('Slower while players are in different sectors.') for t in drawn.texts()))
        boxes[0].handlers.onDropDownConfirmed(None, 'on')
        self.assertEqual(requests(), ['LOADING|1'])

    def test_a_second_click_before_the_launchers_answer_is_sent_too(self):
        # 26 Dec: On and Off again in one moment: Off was what the last state said, was not sent, and the game began with On
        for first, second in (('on', 'off'), ('off', 'on')):
            with self.subTest(first=first):
                _, _, boxes, requests = self.view({'on': first == 'off', 'fixed': ''})
                for choice in (first, second, first, second):
                    boxes[0].handlers.onDropDownConfirmed(None, choice)
                asked = {'on': 'LOADING|1', 'off': 'LOADING|0'}
                self.assertEqual(requests(), [asked[first], asked[second], asked[first], asked[second]])

    def test_a_value_set_on_this_pc_is_shown_and_not_changed(self):
        g, drawn, boxes, requests = self.view({'on': False, 'fixed': 'X4MP_SPLIT_ATTENTION=0'})
        self.assertIs(g.props_of(boxes[0].properties).active, False)
        self.assertTrue(any(t.endswith('Set on this PC by X4MP_SPLIT_ATTENTION=0.') for t in drawn.texts()))
        boxes[0].handlers.onDropDownConfirmed(None, 'on')
        self.assertEqual(requests(), [])

    def test_the_connection_says_it_in_the_lobby_and_in_the_game(self):
        lua = LuaRuntime()
        import test_native_gate_lobby_views as views
        import x4_widget_fake as fake
        lua.execute(views.BASE + fake.WIDGETS + fake.MENU + '\nX4LAN_CONFIG = {enabled = false, lobby = {netplay = true}}\n')
        lua.execute(views.LOBBY)
        lobby, ui = lua.globals().X4LAN_LOBBY, lua.globals().X4LAN_MP_UI
        off, on = lua.table(mode='relay', sectors_off=True), lua.table(mode='relay')
        self.assertEqual(lobby.network_line(off), "Connection: through the server's relay, dynamic sectors off")
        self.assertEqual(lobby.network_line(on), "Connection: through the server's relay")
        text, tip = ui.connection(off)[:2]
        self.assertEqual(text, 'Through the lobby server, dynamic sectors off')
        self.assertTrue(tip.endswith(' Dynamic sectors are off here: the lobby server is too old for them.'), tip)
        self.assertNotIn('ynamic', ''.join(ui.connection(on)[:2]))

    def test_a_server_too_old_is_named_where_it_is_on(self):
        g, drawn, boxes, _ = self.view({'on': True, 'fixed': '', 'old_server': True})
        self.assertIn(g.X4LAN_LOBBY.LOADING_OLD_SERVER, drawn.texts())
        self.assertEqual(g.props_of(boxes[0].properties).startOption, 'on')
        self.assertIsNot(g.props_of(boxes[0].properties).active, False)
        _, drawn, _, _ = self.view({'on': False, 'fixed': '', 'old_server': True})
        self.assertTrue(any(t.startswith('Slower while players are in different sectors.') for t in drawn.texts()))

    def test_a_test_game_picks_it_through_the_dropdown(self):
        from lockstep.launcher import lobby
        self.assertEqual(lobby.test_page_picks({'X4LS_TEST_PAGE_PICKS': 'loading=off'}), ['loading=off'])
        for pick, sent in (('off', ['LOADING|0']), ('on', [])):
            _, _, _, requests = self.view({'on': True, 'fixed': ''}, "{netplay = true, picks = {'loading=" + pick + "'}}")
            self.assertEqual(requests(), sent)

    def test_an_older_launcher_has_no_row(self):
        _, drawn, boxes, _ = self.view(None)
        self.assertEqual(boxes, [])
        self.assertNotIn('Dynamic sectors', drawn.texts())

    def test_the_plain_rows(self):
        import test_native_gate_lobby_page as pages
        page = pages.Page()
        lua, g = page.start()
        page.state(lua, "{stamp = 1, phase = 'idle', lines = {}, loading = {on = true, fixed = ''}}")
        page.open(g)
        ids = page.ids(g)
        at = ids.index('x4lan_lobby_loading')
        self.assertEqual(ids[at - 1:at + 3], ['x4lan_lobby_p2p', 'x4lan_lobby_loading', 'x4lan_lobby_loading_line', 'x4lan_lobby_name'])
        row = page.row(g, 'x4lan_lobby_loading')
        self.assertTrue(row.selectable())
        self.assertEqual(row.value()[1], 'on')
        row.callback(None, 'off')
        self.assertEqual(page.requests(g)[-1], 'LOADING|0')
        page.state(lua, "{stamp = 2, phase = 'idle', lines = {}, loading = {on = false, fixed = 'X4MP_SPLIT_ATTENTION=0'}}")
        page.open(g)
        self.assertFalse(page.row(g, 'x4lan_lobby_loading').selectable())


if __name__ == '__main__':
    unittest.main()
