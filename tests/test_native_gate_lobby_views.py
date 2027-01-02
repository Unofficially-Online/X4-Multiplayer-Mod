"""The Multiplayer page's views (tools/dev/native_gate_lobby.lua, docs/MULTIPLAYER-PAGE.md): every phase drawn as X4
draws its own menus, into X4's options frame, and every button sending the request of docs/NETPLAY.md. Under LuaJIT
(lupa) with a stand-in of X4's widget handles that refuses what X4 refuses (x4_widget_fake.py); no X4 runs here. The
rows the page draws when the views cannot be drawn are test_native_gate_lobby_page.py's."""
import json
import re
from pathlib import Path
import sys
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parent))
import x4_widget_fake as fake  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None

ROOT = Path(__file__).resolve().parents[1]
LOBBY = (ROOT / 'tools/dev/native_gate_lobby.lua').read_text(encoding='utf-8')
STATES = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
sys.path.insert(0, str(ROOT / 'src'))
from lockstep.launcher import homecode  # noqa: E402
from lockstep.launcher import lobby as launcher_lobby  # noqa: E402
from lockstep.launcher import netplay as launcher_netplay  # noqa: E402

STARTED_LINE = launcher_netplay.STARTED_LINE   # the page's lobby.STARTED_LINE says the same (lobby joins only, 0.27.0)

BASE = r"""
logs, scripts, pipes, helper_requests, dead = {}, {}, {}, {}, {}
io, os = nil, nil
function DebugError(text) logs[#logs + 1] = text end
function SetScript(name, fn) scripts[name] = fn end
clock = 100
function getElapsedTime() return clock end
helper_state = "return {stamp = 1, phase = 'idle', lines = {'Helper here.'}}"
local PREFIX = '\\\\.\\pipe\\x4mp-page-'
local buffer
do local real_loadfile = loadfile
 function loadfile(path)
  if path:sub(1, 9) == '\\\\.\\pipe\\' then
   pipes[#pipes + 1] = path
   local name = path:sub(#PREFIX + 1)
   if helper_state == nil then return nil, 'cannot open ' .. path end
   if dead[name] then return nil, 'cannot open ' .. path .. ': No such file or directory' end
   if name == 'tbegin' then buffer = ''
   elseif name:match('^t[0-9a-f]$') and buffer then buffer = buffer .. name:sub(2)
   elseif name == 'tend' and buffer then
    helper_requests[#helper_requests + 1] = buffer:gsub('..', function(h) return string.char(tonumber(h, 16)) end)
    buffer = nil
   end
   return loadstring(helper_state)
  end
  return real_loadfile(path)
 end
end
drawn = {}
config = {optionDefinitions = {main = {{id = 'continue'}, {id = 'line'}, {id = 'settings'}, {id = 'quit'}},
  multiplayer = {name = 'Multiplayer', {id = 'multiplayer_server'}, {id = 'lobby'}}}}
"""
MODULES = r"""
function GetRegisteredModules()
  return {{id = 'x4ep1_gamestart_fight', name = 'The Dedicated Warrior', description = 'A fighter pilot.', image = 'gamestart_fight'},
          {id = 'x4ep1_gamestart_trade', name = 'The Young Trader', description = 'A trader.', image = ''}}
end
"""


def state_of(row, stamp=1):
    """A preview state (tools/dev/page_preview_states.json) as the launcher writes it."""
    fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines', 'hold')}
    text = launcher_lobby.state_text(stamp, row['phase'], row.get('lines') or [], **fields)
    return '(function() ' + text + ' end)()'


def preview(name):
    return next(row for row in STATES if row['name'] == name)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class Views(unittest.TestCase):
    def start(self, lobby="{netplay = true}", extra='', guard=False):
        lua = LuaRuntime()
        lua.execute(BASE + fake.WIDGETS + fake.MENU + extra + '\nX4LAN_CONFIG = {enabled = false, lobby = ' + lobby + '}\n')
        lua.execute(LOBBY)
        if not guard:   # the double-click guard (lobbyfix-1) off: these tests press buttons at one clock, without states between
            lua.execute('X4LAN_LOBBY.SECOND_CLICK_S = 0; X4LAN_LOBBY.TAKEN_HOLD_S = 0')
        g = lua.globals()
        g.scripts.onUpdate()
        return lua, g

    SHOWS = 'page'   # the screen show() opens: the page, 'host', 'saved' (the Host menu's other tab) or 'settings'

    def show(self, lua, g, state, screen=None, more=True):
        screen = screen or self.SHOWS
        lua.execute('X4LAN_LOBBY.state = ' + state)
        if screen in ('host', 'saved'):
            lua.execute('X4LAN_LOBBY.form.host_saved = %s; X4LAN_LOBBY.form.more_open = %s'
                        % (str(screen == 'saved').lower(), str(more).lower()))
        g.menu.submenuHandler({'page': 'x4lan_lobby', 'settings': 'x4lan_lobby_settings'}.get(screen, 'x4lan_lobby_host'))
        return fake.Drawn(lua, g)

    def window(self, lua, g, state):
        """The page, and Join with code pressed on it: the small window over it."""
        self.show(lua, g, state, 'page').press('JOIN WITH CODE')
        return fake.Drawn(lua, g)

    def logs(self, g):
        return fake.lua_list(g.logs)

    def requests(self, g):
        prefix = '[X4LAN] LOBBY REQUEST '
        return [t[len(prefix):] for t in self.logs(g) if t.startswith(prefix)]

    def clean(self, g):
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        self.assertFalse([t for t in self.logs(g) if 'ERROR' in t or 'FALLBACK' in t], self.logs(g))
        self.assertEqual(fake.lua_list(g.drawn), [])   # no stock row: the views drew the page

    def test_every_phase_draws_its_view_as_x4_draws_its_menus(self):
        expected = {   # texts each view must have
            'idle': ['JOIN WITH CODE', 'HOST A GAME', 'Public games', 'Refresh'],
            # 0.27.0, lobby joins only: a running game is listed as started
            'browsing-games': ['Friday coop', '1 of 2', 'Fits', 'Other version', 'Full', '2 of 4, running', 'Started',
                               'Living room', 'your network'],
            'browsing-empty': ['No public games right now.'],
            'preparing-host': ['Getting ready', 'Make the game', 'Put it online for the others', '35 %'],
            'preparing-join-download': ['Find the game', 'Download the game', 'Prepare the game files', '40 %'],
            'hosting-direct': ['Join code', 'K7QX-3FNA', 'Players', 'Slot 1', 'Host · You', 'Ready', 'Getting ready',
                               'Connection', 'Direct connection', '38 ms'],
            'hosting-lan': ['Invite code', 'On your local network'],
            'hosting-firewall-ready': ['Through the lobby server', 'Windows Firewall blocks direct connections.'],
            'hosting-relay-only': ['Through the lobby server (relay only)', '38 ms'],
            'joining': ['Find the game'],
            'waiting': ['Slot 2', 'You'],
            'loading': ['Every player is ready', 'Load the game'],
            'error': ['The lobby server does not know this game', 'No game has this code. Check it with the host, or ask for a new one.'],
            'nohelper': ['The multiplayer helper is not running.'],
            'choosing': ['Starts', 'With the host (the session start)', 'Fight (Paranid S fighter)'],
            'restart': ['X4 restarts into the game', 'It joins the game there.'],
            'restart-host': ['X4 restarts to host the game', 'X4 will restart into the multiplayer profile to host the game '
                             '"Friday coop".', 'Restart now', 'Cancel'],
            'restart-join': ['X4 restarts to join the game', 'X4 will restart into the multiplayer profile to join the game '
                             'K7QX-3FNA.', 'Restart now', 'Cancel'],
            'restart-continue': ['X4 restarts to continue the game', 'Restart now', 'Cancel'],
            'restart-alone': ['X4 restarts to host the game', 'X4 closes first: this PC has less than 6 GB of memory free '
                              'for a second X4.', 'Restart now', 'Cancel'],
            'idle-second-x4': ['The mod is starting a second X4 in the background to prepare and save your first game '
                               '(about 2 minutes, 6-8 GB of memory).', 'You can keep playing; it closes itself.'],
            'idle-game-ready': ['The game is ready. Hosting 2 players with one shared company starts at once.'],
            'preparing-second-x4': ['The mod is starting a second X4 in the background to prepare and save a new game '
                                    'for 3 players (about 2 minutes, 6-8 GB of memory).'],
            'hosting-restarted': ['Restarted into the multiplayer profile for the game "Friday coop"'],
            'hosting-steps': ['Downloading the game 45% (12 of 25 MB)', 'Building the game files (no progress for 2 minutes)',
                              'X4 restarting', 'Join failed: Other DLCs than the host'],
        }
        for row in STATES:
            lua, g = self.start()
            with self.subTest(state=row['name']):
                drawn = self.show(lua, g, state_of(row))
                self.clean(g)
                texts = drawn.texts()
                self.assertEqual(texts[0], 'Multiplayer')   # X4's title row, then the page's
                for text in expected.get(row['name'], []):
                    self.assertTrue(text in texts + list(drawn.buttons()) or text in ' '.join(texts), (text, texts))
                # technical text is not drawn: the launcher's lines stay in the mouse-over of the status line
                for word in ('UDP', 'TCP', 'Cancel to go back.', 'master server', 'not_found', 'KeyError'):
                    self.assertFalse([t for t in texts if word in t], (word, texts))

    def test_the_page_has_two_buttons_and_the_games_and_nothing_else(self):
        """The owner, 1 Jan 2027: "all they should see is a join via code button a host game button which opens up a seperate
        menu along with a list of all the public games"."""
        for name in ('idle', 'browsing-empty', 'browsing-games', 'idle-host-starts', 'idle-saved-games'):
            with self.subTest(state=name):
                lua, g = self.start(extra=MODULES)
                drawn = self.show(lua, g, state_of(dict(preview(name), steam_play=None, update_check={
                    'current': '0.30.0', 'status': 'up_to_date'})))
                self.clean(g)
                self.assertEqual(len(drawn.tables), 3)                       # X4's title, the buttons, the games
                self.assertEqual(set(drawn.buttons(2)), {'JOIN WITH CODE', 'HOST A GAME'})
                self.assertLessEqual(set(drawn.buttons(3)), {'Refresh', 'Join'})
                self.assertEqual(drawn.of_type('dropdown') + drawn.of_type('editbox'), [])
                self.assertEqual(drawn.texts(2), [])                         # no line: nothing applies

    def test_the_page_lists_the_games_of_both_kinds_with_join_per_row(self):
        lua, g = self.start(extra=MODULES)
        drawn = self.show(lua, g, state_of(preview('browsing-games')))
        self.clean(g)
        self.assertEqual(g.frames[1].properties.width, 1220)   # X4's extra wide frame, as its list pages
        head, top, games = drawn.tables
        self.assertEqual((top.numcolumns, games.numcolumns), (4, 6))
        self.assertEqual((head.properties.nextTable, top.properties.nextTable, games.properties.prevTable),
                         (top.index, games.index, top.index))
        names = [t for t in drawn.texts(3) if t in ('Friday coop', 'Living room')]
        self.assertEqual(names, ['Living room', 'Friday coop'])             # one's own network first
        joins = [c for c in drawn.cells(3) if c.type == 'button' and c.label == 'Join']
        # 0.27.0, lobby joins only: Living room and Friday coop; not the old, the full or the running (started) one
        self.assertEqual(len(joins), 2)
        for button in joins:
            button.handlers.onClick()
        self.assertEqual(self.requests(g), ['JOINLAN|1', 'JOINGAME|g1'])
        texts = drawn.texts(3)
        for text in ('Started', 'Other version', 'Full', 'your network'):
            self.assertIn(text, texts)
        self.assertEqual(texts.count('your network'), 1)
        # what the line itself does not say: the cap, the start by X4's own name, the ping
        tips = ' | '.join(drawn.tips())
        self.assertIn('Start: The Dedicated Warrior', tips)
        self.assertNotIn('Start: fight', tips)
        self.assertIn('Ping: 41 ms', tips)
        self.assertIn('GAMES public=4 lan=1 phase=browsing stamp=1', [t.replace('[X4LAN] LOBBY ', '') for t in self.logs(g)])
        drawn.press('Refresh')
        self.assertEqual(self.requests(g)[-1], 'BROWSE')
        # drop-in joins switched on by the launcher's one default (netplay.DROP_IN_JOINS -> state field drop_in): the
        # running drop-in game is joinable again
        lua, g = self.start(extra=MODULES)
        drawn = self.show(lua, g, state_of(dict(preview('browsing-games'), drop_in=True)))
        for button in [c for c in drawn.cells(3) if c.type == 'button' and c.label == 'Join']:
            button.handlers.onClick()
        self.assertEqual(self.requests(g), ['JOINLAN|1', 'JOINGAME|g1', 'JOINGAME|g4'])   # not the old or the full one

    def test_no_games_and_a_server_nobody_reaches_are_two_things(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state_of(preview('browsing-empty')))
        self.assertIn('No public games right now.', drawn.texts(3))
        silent = dict(preview('browsing-empty'), lines=list(launcher_netplay.UNREACHABLE_LINES))
        drawn = self.show(lua, g, state_of(silent, 2))
        self.clean(g)
        self.assertNotIn('No public games right now.', drawn.texts(3))
        self.assertIn(launcher_netplay.UNREACHABLE_LINES[0], drawn.texts(3))
        self.assertTrue(any('a firewall blocks' in tip for tip in drawn.tips()))
        drawn = self.show(lua, g, "{stamp = 3, phase = 'starting', lines = {}}")
        self.assertTrue(drawn.texts(3)[-1].startswith('Connecting to the multiplayer helper.'))
        self.assertFalse(drawn.active('HOST A GAME'))

    def test_the_one_line_above_the_games(self):
        """Only while something applies, one at a time, in this order; gone again with it."""
        notice = {'report_auto': {'on': True, 'notice': True, 'text': "Silver's Multiplayer Mod sends its game logs."}}
        steam = {'steam_play': {'on': True, 'pending': True, 'steam_running': True}}
        last = {'last_game': {'name': 'Friday coop', 'code': 'K7QX-3FNA'}}
        ready = {'background': ['The game is ready.'], 'progress': {'ready': True}}
        profile = {'steam_play': {'on': True, 'mp_profile': True}}
        update = {'update_check': {'current': '0.29.9.5', 'status': 'update_available', 'latest': 'v0.30.0', 'url': 'https://x'}}
        back = {'restarted': 'Restarted into the multiplayer profile for the game "Friday coop"'}
        everything = {**back, **update, **ready, **last, **steam, **notice}
        cases = ((everything, "Silver's Multiplayer Mod sends its game logs.", {'OK': 'REPORTNOTICE', 'Turn off': 'SENDALL|0'}),
                 ({**everything, **{'report_auto': None}}, 'Steam must start again', {'Restart Steam': 'STEAMRESTART'}),
                 ({**back, **update, **ready, **last}, 'You were in "Friday coop", and it still runs.', {'Back into the game': 'JOINCODE|K7QX-3FNA'}),
                 ({**back, **update, **ready, **profile}, 'The game is ready.', {}),
                 ({**back, **update, **profile}, 'Host and join without a restart each time.', {'Restart in the multiplayer profile': 'MPPROFILE'}),
                 ({**back, **update}, 'Version 0.30.0 is out.', {'Download v0.30.0': 'OPENUPDATE'}),
                 (back, 'Restarted into the multiplayer profile for the game "Friday coop"', {}))
        for fields, text, presses in cases:
            with self.subTest(text=text):
                lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}")
                row = {'name': 'n', 'phase': 'browsing', 'lines': ['x'], 'games': [], 'lan': [], **fields}
                drawn = self.show(lua, g, state_of(row))
                self.clean(g)
                self.assertEqual(len(drawn.texts(2)), 1, drawn.texts(2))
                self.assertTrue(drawn.texts(2)[0].startswith(text), drawn.texts(2))
                self.assertEqual(set(drawn.buttons(2)) - {'JOIN WITH CODE', 'HOST A GAME'}, set(presses))
                for label, sent in presses.items():
                    drawn.press(label)
                    self.assertEqual(self.requests(g)[-1], sent)

    def test_join_with_code_opens_a_small_window_with_the_clipboards_code(self):
        lua, g = self.start()
        row = preview('browsing-empty')
        drawn = self.window(lua, g, state_of(row))
        self.clean(g)
        self.assertEqual(self.requests(g), ['CLIP'])                    # the launcher reads the clipboard
        self.assertIn('Join with code', drawn.texts())
        box = drawn.of_type('editbox')[0]
        self.assertEqual(box.boxtext, '')
        lua.execute('X4LAN_LOBBY.state = ' + state_of(dict(row, clip={'n': 1, 'kind': 'code', 'code': 'K7QX-3FNA'}), 2)
                    + ' X4LAN_LOBBY.native.take_clip() X4LAN_LOBBY.redraw_next = true')
        frames = len(g.frames)
        g.scripts.onUpdate()
        self.assertEqual(len(g.frames), frames + 1)                     # the window alone is drawn again, not the page
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        self.assertEqual(drawn.of_type('editbox')[0].boxtext, 'K7QX-3FNA')
        self.assertIn('This code was on your clipboard. Type another one if you like.', drawn.texts())
        drawn.press('JOIN')
        self.assertEqual(self.requests(g)[-1], 'JOINCODE|K7QX-3FNA')
        # the join is under way: the window goes, the progress has the page
        lua.execute('X4LAN_LOBBY.state = ' + state_of(preview('joining'), 3) + ' X4LAN_LOBBY.redraw_next = true')
        g.scripts.onUpdate()
        self.assertEqual((g.menu.contextMenuMode, g.menu.closed), (None, 1))
        self.assertIn('Find the game', fake.Drawn(lua, g).texts())

    def test_what_is_typed_is_never_taken_away_and_an_empty_field_takes_the_clipboard(self):
        lua, g = self.start()
        row = preview('browsing-empty')
        drawn = self.window(lua, g, state_of(row))
        drawn.press('JOIN')                                             # nothing typed, no word of the clipboard: as before
        self.assertEqual(self.requests(g), ['CLIP', 'JOIN'])
        box = drawn.of_type('editbox')[0]
        box.handlers.onEditBoxActivated()
        box.handlers.onTextChanged(None, ' k7qx-3fna ')
        lua.execute('X4LAN_LOBBY.state = ' + state_of(dict(row, clip={'n': 1, 'kind': 'code', 'code': 'AAAA-2222'}), 2)
                    + ' X4LAN_LOBBY.native.take_clip()')
        box.handlers.onEditBoxDeactivated(None, 'K7QX-3FNA', None, True, False)   # Enter
        box.handlers.onEditBoxDeactivated(None, 'K7QX-3FNA', None, True, True)    # a click elsewhere: nothing
        self.assertEqual(self.requests(g), ['CLIP', 'JOIN', 'JOINCODE|K7QX-3FNA'])
        # an invite code and an address are named, never shown (a stream would show them)
        for kind, words in (('invite', 'an invite code'), ('address', 'an address'), ('none', 'Type the code the host sent you')):
            lua, g = self.start()
            self.window(lua, g, state_of(row))
            lua.execute('X4LAN_LOBBY.state = ' + state_of(dict(row, clip={'n': 1, 'kind': kind}), 2)
                        + ' X4LAN_LOBBY.native.take_clip() X4LAN_LOBBY.redraw_next = true')
            g.scripts.onUpdate()
            drawn = fake.Drawn(lua, g)
            self.assertTrue(any(words in t for t in drawn.texts()), drawn.texts())
            self.assertEqual(drawn.of_type('editbox')[0].boxtext, '')

    def test_back_closes_the_window_and_the_page_under_it_is_drawn_as_it_is_now(self):
        lua, g = self.start()
        drawn = self.window(lua, g, state_of(preview('browsing-empty')))
        lua.execute('X4LAN_LOBBY.state = ' + state_of(preview('browsing-games'), 2) + ' X4LAN_LOBBY.redraw_next = true')
        g.scripts.onUpdate()                                            # a new list while it is open: the window stays
        self.assertEqual(g.menu.contextMenuMode, 'userquestion')
        g.menu.onCloseElement('back')                                   # X4's own Back, Escape or the controller's B
        self.assertEqual(g.menu.currentOption, 'x4lan_lobby')
        g.scripts.onUpdate()
        self.assertIn('Friday coop', fake.Drawn(lua, g).texts())
        frames = len(g.frames)
        for _ in range(5):
            g.scripts.onUpdate()
        self.assertEqual(len(g.frames), frames)                         # drawn once, not at every frame
        self.clean(g)
        # X4's own windows of that kind stay X4's
        lua.execute("menu.contextMenuMode, menu.contextMenuData = 'userquestion', {id = 'deletecolorprofile', width = 400} menu.createContextMenu()")
        self.assertEqual([r.id for r in fake.lua_list(g.drawn)][-1:], ['stock_question'])

    def test_a_new_ship_is_chosen_in_the_window_and_folded_away_it_does_not_count(self):
        lua, g = self.start()
        state = state_of(preview('browsing-games'))
        self.window(lua, g, state).press('Show')
        g.scripts.onUpdate()
        fake.Drawn(lua, g).press('Keep my old ship')
        g.scripts.onUpdate()
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        drawn.of_type('editbox')[0].handlers.onTextChanged(None, 'K7QX-3FNA')
        drawn.press('JOIN')
        self.assertEqual(self.requests(g)[-1], 'JOINCODE|K7QX-3FNA|fresh=1')
        drawn.press('Hide')
        drawn.press('JOIN')
        self.assertEqual(self.requests(g)[-1], 'JOINCODE|K7QX-3FNA')

    def test_the_host_menu_and_x4s_back(self):
        lua, g = self.start(extra=MODULES)
        self.show(lua, g, state_of(preview('idle-saved-games'))).press('HOST A GAME')
        self.assertEqual(g.menu.currentOption, 'x4lan_lobby_host')
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        self.assertEqual(drawn.texts()[0], 'Host a game')
        self.assertEqual(len(drawn.tables), 5)                          # title, the two kinds, two columns, the foot
        for title in ('The game', 'Who may join', 'Companies and rules', 'DLCs and mods', 'More settings'):
            self.assertIn(title, drawn.texts())
        self.assertNotIn('Direct connections', drawn.texts())           # folded
        drawn.press('Show')
        g.scripts.onUpdate()
        self.assertIn('Direct connections', fake.Drawn(lua, g).texts())
        drawn.press('Continue a saved game')
        g.scripts.onUpdate()
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        self.assertIn('Your saved games', drawn.texts())
        self.assertIn('CONTINUE', drawn.buttons())
        self.assertNotIn('OPEN THE LOBBY', drawn.buttons())
        drawn.press('Back')
        self.assertEqual(g.menu.currentOption, 'x4lan_lobby')
        self.assertIn('HOST A GAME', fake.Drawn(lua, g).buttons())
        # no saved game: that kind cannot be chosen, and says why
        drawn = self.show(lua, g, state_of(preview('idle'), 2), 'saved')
        self.assertFalse(drawn.active('Continue a saved game'))
        self.assertIn('OPEN THE LOBBY', drawn.buttons())

    def test_a_game_under_way_has_the_page_and_the_host_menu_is_no_way_back(self):
        lua, g = self.start(extra=MODULES)
        self.show(lua, g, state_of(preview('idle-host-starts'))).press('HOST A GAME')
        fake.Drawn(lua, g).press('OPEN THE LOBBY')
        lua.execute('X4LAN_LOBBY.state = ' + state_of(preview('hosting-direct'), 2) + ' X4LAN_LOBBY.redraw_next = true')
        g.scripts.onUpdate()
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        self.assertIn('K7QX-3FNA', drawn.texts())
        self.assertEqual(drawn.texts()[0], 'Multiplayer')
        self.assertEqual((g.menu.currentOption, len(g.menu.history)), ('x4lan_lobby', 0))

    def test_the_settings_stand_in_x4s_own_settings(self):
        lua, g = self.start()
        lua.execute("config.optionDefinitions.settings = {name = 'Settings', {id = 'display'}, {id = 'privacy'}, {id = 'line'}}")
        g.menu.submenuHandler('settings')
        rows = fake.lua_list(g.drawn)
        self.assertEqual([r.id for r in rows], ['display', 'x4lan_lobby_settings', 'privacy', 'line'])
        self.assertEqual((rows[1].name, rows[1].submenu), ('Multiplayer', 'x4lan_lobby_settings'))
        lua.execute('X4LAN_LOBBY.state = ' + state_of(dict(preview('browsing-empty'), player_name={'name': 'Ana', 'from': 'from Steam'},
                                                           report_auto={'on': True}, saves_folder='C:/Saves',
                                                           update_check={'current': '0.30.0', 'status': 'up_to_date'})))
        g.menu.openSubmenu('x4lan_lobby_settings', 'x4lan_lobby_settings')
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        self.assertEqual(drawn.texts()[0], 'Multiplayer settings')
        # the mod's name stands over its version: both in one cell would be cut
        for title in ('You', 'What this PC sends', 'Report a problem', g.X4LAN_MP_UI.NAME, 'Version 0.30.0', 'How X4 starts',
                      'Connection', 'Saves folder'):
            self.assertIn(title, drawn.texts())
        drawn.press('Check again')
        drawn.press('Open log folder')
        drawn.press('Change saves folder')
        self.assertEqual(self.requests(g)[-3:], ['CHECKUPDATE', 'OPENLOG', 'CHANGESAVESDIR'])
        drawn.press('Back')
        self.assertEqual(g.menu.currentOption, 'settings')
        # a running X4's settings (the game's own menu) have no such entry
        g.menu.isStartmenu = False
        g.menu.submenuHandler('settings')
        self.assertNotIn('x4lan_lobby_settings', [r.id for r in fake.lua_list(g.drawn)])

    def test_a_tests_picks_open_the_menu_that_has_them(self):
        lua, g = self.start("{netplay = true, picks = {'loading=off'}}", extra=MODULES)
        row = dict(preview('idle-host-starts'), loading={'on': True})
        g.menu.submenuHandler('x4lan_lobby')
        lua.execute('X4LAN_LOBBY.state = ' + state_of(row))
        g.scripts.onUpdate()
        self.assertEqual(g.menu.currentOption, 'x4lan_lobby_host')
        self.assertIn('LOADING|0', self.requests(g))
        self.clean(g)

    def test_your_name_from_steam_or_your_own(self):
        """names-1 (10 Dec): the page's "Your name" row: the name in use and where it comes from; Enter keeps a typed one
        (NAME|<text>, cleaned of what the pipes and X4's texts could misread), an empty one goes back to Steam's.
        Synthetic: the widget fake, a made-up name."""
        lua, g = self.start()
        state = '(function() ' + launcher_lobby.state_text(1, 'idle', ['Ready.'], player_name={
            'name': 'PlayerOne', 'source': 'steam', 'from': 'from Steam'}) + ' end)()'
        drawn = self.show(lua, g, state, 'settings')
        self.clean(g)
        self.assertIn('You', drawn.texts())
        self.assertIn('Your name', drawn.texts())
        box = drawn.of_type('editbox')[0]
        self.assertEqual(g.props_of(box.properties).maxChars, 24)
        box.handlers.onEditBoxActivated()
        box.handlers.onTextChanged(None, ' Player|{Two}\t ')
        box.handlers.onEditBoxDeactivated(None, ' Player|{Two}\t ', None, True, False)   # Enter
        self.assertEqual(self.requests(g)[-1], 'NAME|PlayerTwo')   # the tab: a space at the end, dropped
        box.handlers.onTextChanged(None, '')
        box.handlers.onEditBoxDeactivated(None, '', None, True, False)
        self.assertEqual(self.requests(g)[-1], 'NAME|')
        drawn = self.show(lua, g, state_of(preview('idle')), 'settings')   # a launcher before names-1: no row
        self.assertNotIn('Your name', drawn.texts())

    def test_the_host_form(self):
        lua, g = self.start(extra=MODULES)
        g.X4LAN_LOBBY.drop_in = True                           # drop-in joins switched on, as a re-enable would (off in 0.24.1)
        drawn = self.show(lua, g, state_of(preview('idle-host-starts')), 'host')
        self.clean(g)
        dropdowns = drawn.of_type('dropdown')
        start, visibility, players, drop_in, company, relations, seta, p2p = dropdowns
        self.assertEqual([o.text for o in fake.lua_list(seta.options)],
                         ['All players vote', 'A majority votes', 'The host decides', 'Off'])
        self.assertEqual(g.props_of(seta.properties).startOption, 'all')
        self.assertEqual([o.text for o in fake.lua_list(company.options)], ['Shared company', 'Own companies'])
        self.assertEqual(g.props_of(company.properties).startOption, 'shared')
        self.assertEqual([o.text for o in fake.lua_list(start.options)], ['Fight', 'Trade', 'Discover'])
        self.assertEqual(g.props_of(start.properties).startOption, 'x4ep1_gamestart_fight')   # the launcher's default
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|0|2|X4 game|x4ep1_gamestart_fight')
        start.handlers.onDropDownConfirmed(None, 'x4ep1_gamestart_trade')
        visibility.handlers.onDropDownConfirmed(None, 'public')
        players.handlers.onDropDownConfirmed(None, '7')
        drop_in.handlers.onDropDownConfirmed(None, '3')             # 7 + 3 > 8: the players go down (fit_counts)
        name = drawn.of_type('editbox')[0]
        name.handlers.onTextChanged(None, 'Friday|night')
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade')
        company.handlers.onDropDownConfirmed(None, 'own')           # every player its own company: factions mode
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own')
        seta.handlers.onDropDownConfirmed(None, 'majority')         # SETA by a majority's vote: the session's rule
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own|seta=majority')
        seta.handlers.onDropDownConfirmed(None, 'fast')             # not a rule: kept as it was
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own|seta=majority')
        seta.handlers.onDropDownConfirmed(None, 'all')              # the default: no field
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own')
        self.assertEqual([o.text for o in fake.lua_list(p2p.options)],
                         ['On', 'Off'])
        self.assertEqual(g.props_of(p2p.properties).startOption, 'off')   # the default (netkit.P2P_DEFAULT)
        p2p.handlers.onDropDownConfirmed(None, 'on')                # direct connections: the session's own setting
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own|p2p=on')
        p2p.handlers.onDropDownConfirmed(None, 'maybe')             # not a choice: kept as it was
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own|p2p=on')
        p2p.handlers.onDropDownConfirmed(None, 'off')               # the default: no field
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own')
        self.assertEqual([o.text for o in fake.lua_list(relations.options)],
                         ['Friendly', 'Neutral', 'Hostile'])
        self.assertEqual(g.props_of(relations.properties).startOption, 'friendly')
        relations.handlers.onDropDownConfirmed(None, 'hostile')     # own companies' relations: the host's choice
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade|company=own|relations=hostile')
        relations.handlers.onDropDownConfirmed(None, 'war')         # not a rule: kept as it was
        company.handlers.onDropDownConfirmed(None, 'shared')        # one company: no relations field
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+3|Friday night|x4ep1_gamestart_trade')
        company.handlers.onDropDownConfirmed(None, 'own')
        relations.handlers.onDropDownConfirmed(None, 'friendly')    # the default: no field
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)                   # the counts are drawn again at the next frame
        summary = [t for t in drawn.texts() if t.startswith('Up to')]
        self.assertEqual(summary, ['Up to 8 players: 5 load together, 3 more can come later. The game is then saved and loaded again for everybody.'])
        # X4's picture of the chosen start, following the dropdown without a redraw
        icons = [c for c in drawn.of_type('icon') if lua.eval('type')(c.icon) == 'function']
        self.assertEqual(icons[0].icon(), 'gamestart_default')       # The Young Trader has no image of its own
        start.handlers.onDropDownConfirmed(None, 'x4ep1_gamestart_fight')
        self.assertEqual(icons[0].icon(), 'gamestart_fight')

    def test_the_host_form_without_drop_in_joins(self):
        """0.24.1: drop-in joins off. The form shows nothing of them, the players are 2..8, and HOST carries no slots."""
        lua, g = self.start(extra=MODULES)
        drawn = self.show(lua, g, state_of(preview('idle-host-starts')), 'host')
        self.clean(g)
        start, visibility, players, company, relations, seta, p2p = drawn.of_type('dropdown')
        self.assertNotIn('Drop-in', ' '.join(drawn.texts() + drawn.tips()))
        self.assertEqual([o.id for o in fake.lua_list(players.options)], [str(k) for k in range(2, 9)])
        players.handlers.onDropDownConfirmed(None, '7')
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(self.requests(g)[-1], 'HOST|0|7|X4 game|x4ep1_gamestart_fight')

    def test_continue_a_game_lists_the_saved_games_and_hosts_one(self):
        lua, g = self.start(extra=MODULES)
        saved = [{'id': '0123456789abcdef', 'name': 'Friday coop', 'save': 'Before the gate', 'kind': 'player',
                  'start': 'x4ep1_gamestart_fight', 'mode': 'factions', 'players': 2, 'names': 'Ana, Tobi', 'date': '2026-12-01 21:40',
                  'played': '3:05', 'saves': 4, 'note': 'You were player 2 in this game.'},
                 {'id': 'bad id', 'name': 'not drawn'}]
        state = '(function() ' + launcher_lobby.state_text(1, 'idle', ['Ready.'], saved_games=saved) + ' end)()'
        drawn = self.show(lua, g, state, 'saved')
        self.clean(g)
        texts = drawn.texts()
        self.assertIn('Your saved games', texts)
        self.assertIn('Friday coop', texts)
        self.assertIn('The Dedicated Warrior · Own companies · Ana, Tobi · played 3:05 · saved 2026-12-01 21:40 (Before the gate)', texts)
        self.assertIn('You were player 2 in this game.', texts)
        self.assertNotIn('not drawn', texts)
        drawn.press('CONTINUE')
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|0123456789abcdef|Friday coop')
        drawn.of_type('dropdown')[1].handlers.onDropDownConfirmed(None, 'public')   # Players, then who may join
        drawn.of_type('editbox')[0].handlers.onTextChanged(None, 'Saturday')
        drawn.press('CONTINUE')
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|1|0123456789abcdef|Saturday')

    def test_the_autosave_of_a_new_game_and_of_a_saved_one(self):
        """The owner, 1 Jan 2027: in the host's menu before the start, every 20 minutes by default."""
        lua, g = self.start(extra=MODULES)
        saved = [{'id': '0123456789abcdef', 'game': 'g1', 'name': 'Friday coop', 'players': 2, 'autosave': 60},
                 {'id': 'dc0ef418260250da', 'game': 'g2', 'name': 'Old one', 'players': 2}]   # from before the host chose it
        fields = {'name': 'n', 'phase': 'idle', 'lines': ['Ready.'], 'saved_games': saved, 'autosave': {'minutes': 20}}

        def row(view):
            drawn = self.show(lua, g, state_of(fields), view)
            self.clean(g)
            self.assertEqual(drawn.texts().count('Autosave'), 1)
            box, = [box for box in drawn.of_type('dropdown') if any(o.id == 'm20' for o in box.options.values())]
            return drawn, box, g.props_of(box.properties).startOption
        drawn, box, shown = row('host')
        self.assertEqual(shown, 'm20')
        self.assertEqual([o.text for o in box.options.values()], ['Off'] + [f'Every {m} minutes' for m in (5, 10, 15, 20, 30, 60)])
        drawn.press('OPEN THE LOBBY')
        self.assertNotIn('autosave', self.requests(g)[-1])   # as it stood: no field
        box.handlers.onDropDownConfirmed(None, 'off')
        drawn.press('OPEN THE LOBBY')
        self.assertTrue(self.requests(g)[-1].endswith('|autosave=off'), self.requests(g)[-1])
        drawn, box, shown = row('saved')
        self.assertEqual(shown, 'm60')   # the game's own
        drawn.press('CONTINUE')
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|0123456789abcdef|Friday coop')
        box.handlers.onDropDownConfirmed(None, 'm5')
        drawn.press('CONTINUE')
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|0123456789abcdef|Friday coop|autosave=5')
        saved.reverse()
        self.assertEqual(row('saved')[2], 'm20')
        del fields['autosave']   # a native Linux X4 saves no running game: no row
        for view in ('host', 'saved'):
            self.assertNotIn('Autosave', self.show(lua, g, state_of(fields), view).texts())

    def test_continue_a_game_with_more_players(self):
        """Compact saved-games list + single selected-game panel: one Players dropdown (the save's count up to 8) stands
        open under the selected game, before anything is pressed; with more, the new players' start and the note appear;
        Continue carries |players=N[|start=ID]. More settings holds Play as."""
        lua, g = self.start(extra=MODULES)
        row = preview('idle-saved-games')
        drawn = self.show(lua, g, state_of(row), 'saved', more=False)
        self.clean(g)

        def players_dropdowns(drawn):
            return [c for c in drawn.of_type('dropdown') if fake.lua_list(c.options)
                    and str(fake.lua_list(c.options)[0].text).endswith('players (as saved)')]
        found = players_dropdowns(drawn)
        self.assertEqual(len(found), 1)
        self.assertNotIn('Play as', drawn.texts())
        first = found[0]
        self.assertEqual([o.id for o in fake.lua_list(first.options)], [str(k) for k in range(2, 9)])
        self.assertNotIn('Anyone new joins with the same code.', ' | '.join(drawn.texts()))
        first.handlers.onDropDownConfirmed(None, '4')
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)
        drawn = self.show(lua, g, state_of(row, 2), 'saved')
        self.clean(g)
        self.assertIn('New players start in their own ship at the chosen start. Anyone new joins with the same code.',
                      drawn.texts())
        [c for c in drawn.of_type('button') if str(c.label) == 'CONTINUE'][0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game|players=4')

    def test_the_page_keeps_its_place_when_it_is_drawn_again(self):
        """27 Dec: a choice that draws the page again (3 players) threw the player back to its top, the rows it had opened out
        of sight. The start view's tables keep their first shown row and their chosen row over a redraw, also over one that
        comes before X4 has shown the last; opened anew, or after another view, the page begins at its top."""
        lua, g = self.start(extra=MODULES)
        lobby, row = g.X4LAN_LOBBY, preview('idle-saved-games')

        def shown(top, chosen):
            """X4 shows the tables: each gets its number, its first shown row and its chosen row."""
            lua.execute(f"""
                X4LAN_LOBBY.body.saved_left.id, X4LAN_LOBBY.body.saved_right.id = 901, 902
                function GetTopRow(id) return ({{[901] = 3, [902] = {top}}})[id] end
                Helper.currentTableRow = {{[901] = 1, [902] = {chosen}}}""")

        def row_of(row_id):
            return next(i for i, r in enumerate(fake.lua_list(lobby.body.saved_right.rows), 1)
                        if lua.eval('function(r) return type(r.rowdata) == "table" and r.rowdata.id end')(r) == row_id)

        def places():
            return lobby.body.saved_left.top, lobby.body.saved_right.top, lobby.body.saved_right.selected
        self.show(lua, g, state_of(row), 'saved')
        self.assertEqual(places(), (None, None, None))
        players = row_of('x4lan_lobby_continue_players')
        shown(players - 4, players)
        game = lua.eval('X4LAN_LOBBY.saves.selected(X4LAN_LOBBY.saved_games())')[0]
        self.assertTrue(lobby.add.choose_players(game, '4'))
        lobby.redraw_next = True
        lobby.update()
        self.clean(g)
        self.assertIsNone(lobby.body.saved_right.id)                                   # a new table, the start rows are in it
        self.assertGreater(row_of('x4lan_lobby_continue_start'), players)
        self.assertEqual(places(), (3, players - 4, players))
        lobby.redraw_next = True                                                  # again, before X4 has shown that one
        lobby.update()
        self.assertEqual(places(), (3, players - 4, players))
        shown(2, players)                                                         # scrolled up: that place now
        lobby.redraw_next = True
        lobby.update()
        self.assertEqual(places(), (3, 2, players))
        shown(9, players)
        lua.execute("X4LAN_LOBBY.state = " + state_of(preview('error')))      # another view between
        lobby.redraw_next = True
        lobby.update()
        self.assertIsNone(lobby.body)
        self.show(lua, g, state_of(row), 'saved')
        self.assertEqual(places(), (None, None, None))
        shown(9, players)
        self.show(lua, g, state_of(row), 'saved')                                          # the page opened anew
        self.assertEqual(places(), (None, None, None))
        self.clean(g)

    def test_a_players_save_says_who_saved_it(self):
        """saves-1 (11 Dec): every player's save is in every player's list; a save a player asked for says whose it is in
        its option and its line (save.by from savedgames.save_row), the game's own saves (desync, host left) do not."""
        lua, g = self.start(extra=MODULES)
        lobby = g.X4LAN_LOBBY
        game = lua.eval("{start='x4ep1_gamestart_discover', mode='coop'}")
        mine = lua.eval("{id='0123456789abcdef', kind='player', save='Our_base', by='Tobi', players=3, names='Ana, Tobi, Cleo', "
                        "date='2026-12-11 23:34', played='3:41', when='Today 11:34 PM'}")
        auto = lua.eval("{id='fedcba9876543210', kind='player', save='desync', by='', players=3, names='Ana, Tobi, Cleo', "
                        "date='2026-12-11 23:36', played='3:42', when='Today 11:36 PM'}")
        self.assertEqual(lobby.saves.kind_name(mine), 'Saved by Tobi: Our_base')
        self.assertEqual(lobby.saves.kind_name(auto), 'Saved: desync')
        self.assertTrue(str(lobby.saved_line(game, mine)).endswith('saved today 11:34 PM (Our_base) by Tobi'))
        self.assertTrue(str(lobby.saved_line(game, auto)).endswith('saved today 11:36 PM (desync)'))
        # a name X4 has no letter of ('?' for each on the screen): its player's number behind it
        mine.names = '\u73a9\u5bb6, \u041e\u043b\u044f, \U0001f680, Zo\u00eb'
        self.assertEqual(lobby.saves.players(mine), '\u73a9\u5bb6 (player 1), \u041e\u043b\u044f, \U0001f680 (player 3), Zo\u00eb')
        mine.names = ''
        self.assertEqual(lobby.saves.players(mine), '3 players')

    def test_continue_a_game_offers_every_save_of_a_game_and_continues_the_chosen_one(self):
        """The start view's Continue a game renders a compact 1-row-per-game list plus a single selected-game panel
        below (preview idle-saved-games: tonight's "X4 game", "Friday coop", and 1 Dec "X4 game"): selecting a game
        shows its checkpoint dropdown (newest chosen) and Continue button; choices outlive switching games and new
        states, falling back to newest if the chosen save disappears; single-save games omit the Checkpoint dropdown."""
        lua, g = self.start(extra=MODULES)
        row = preview('idle-saved-games')
        drawn = self.show(lua, g, state_of(row), 'saved')
        self.clean(g)
        texts = drawn.texts()
        # 3 compact list rows + the selected game's header below the divider
        self.assertEqual([t for t in texts if t in ('X4 game', 'Friday coop')],
                         ['X4 game', 'Friday coop', 'X4 game', 'X4 game'])
        self.assertEqual([t for t in texts if t in ('Today 12:08 PM', 'Yesterday 10:40 PM', '1 Dec 7:33 PM')],
                         ['Today 12:08 PM', 'Yesterday 10:40 PM', '1 Dec 7:33 PM'])    # each game's last save beside its name

        def save_dropdowns(drawn):
            return [c for c in drawn.of_type('dropdown') if fake.lua_list(c.options)
                    and len(str(fake.lua_list(c.options)[0].id)) == 16]

        def continues(drawn):
            return [c for c in drawn.of_type('button') if str(c.label) == 'CONTINUE']

        def pick_buttons(drawn):
            return [c for c in drawn.of_type('button') if str(c.label) in ('Select', 'Selected')]

        # Only ONE Continue button and ONE Checkpoint dropdown (for the selected game)
        self.assertEqual(len(continues(drawn)), 1)
        dropdowns = save_dropdowns(drawn)
        self.assertEqual(len(dropdowns), 1)
        tonight = dropdowns[0]
        self.assertEqual([o.text for o in fake.lua_list(tonight.options)],
                         ['Saved: The_Void', 'Autosave'])
        props = g.props_of(tonight.properties)
        self.assertEqual((props.startOption, bool(props.active)), ('dc0ef418260250da', True))
        self.assertIsNotNone(tonight.text2_properties)   # the time on the right, as X4's own dropdowns with a price
        self.assertIn('played 0:18 · saved today 12:08 PM (The_Void)', ' | '.join(texts))

        continues(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game')      # the newest by default

        # Select game 2 (Friday coop) and check its checkpoints & fallback on invalid save id
        pick_buttons(drawn)[1].handlers.onClick()
        drawn = self.show(lua, g, state_of(row), 'saved')
        self.clean(g)
        friday = save_dropdowns(drawn)[0]
        self.assertEqual([(o.text, o.text2) for o in fake.lua_list(friday.options)][2:5],
                         [('Autosave', 'Yesterday 10:20 PM'), ('Saved: Before the Xenon attack', 'Yesterday 9:12 PM'),
                          ('Milestone: Fight chapter 2', '28 Nov 8:05 PM')])
        self.assertEqual((g.props_of(friday.properties).startOption, bool(g.props_of(friday.properties).active)),
                         ('0123456789abcdef', True))
        friday.handlers.onDropDownConfirmed(None, 'ffffffffffffffff')     # not one of its saves
        continues(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|0123456789abcdef|Friday coop')

        # Select game 3 (1 Dec "X4 game"), inspect options, pick an earlier autosave, and continue it
        pick_buttons(drawn)[2].handlers.onClick()
        drawn = self.show(lua, g, state_of(row), 'saved')
        self.clean(g)
        before = save_dropdowns(drawn)[0]
        options = fake.lua_list(before.options)
        self.assertEqual([o.id for o in options], ['0b64f7efb5c9bfa2', '6ad259f6f154f860', '0cc9c9d917ed141b', 'a1124097a4231776'])
        # kind and name on the left, when on the right, neither over the other (a real X4, 1 Jan 2027): players and time
        # played stand in the line under the dropdown, and the option's mouse-over has it all
        self.assertEqual([(o.text, o.text2) for o in options[:3]],
                         [('Autosave', '1 Dec 7:33 PM'), ('Autosave', '1 Dec 7:22 PM'), ('Milestone: cadet complete: the d...', '1 Dec 7:18 PM')])
        self.assertIn('cadet complete: the distress call (25,000 Cr)', options[2].mouseovertext)
        self.assertIn('Player 1, Player 2 · played 0:06 · saved 1 Dec 7:18 PM', options[2].mouseovertext)
        self.assertEqual((g.props_of(before.properties).startOption, bool(g.props_of(before.properties).active)),
                         ('0b64f7efb5c9bfa2', True))

        before.handlers.onDropDownConfirmed(None, '6ad259f6f154f860')
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)
        drawn = self.show(lua, g, state_of(row), 'saved')
        self.clean(g)
        self.assertEqual(g.props_of(save_dropdowns(drawn)[0].properties).startOption, '6ad259f6f154f860')
        self.assertIn('played 0:10 · saved 1 Dec 7:22 PM (Autosave)', ' | '.join(drawn.texts()))
        continues(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|6ad259f6f154f860|X4 game')

        # Switching to game 1 keeps game 1's own choice, and switching back to game 3 keeps its choice
        pick_buttons(drawn)[0].handlers.onClick()
        drawn = self.show(lua, g, state_of(row), 'saved')
        continues(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game')
        pick_buttons(drawn)[2].handlers.onClick()
        drawn = self.show(lua, g, state_of(row, 2), 'saved')
        continues(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|6ad259f6f154f860|X4 game')

        # Without the chosen save in the new state, it falls back to the newest save again
        gone = json.loads(json.dumps(row))
        gone['saved_games'][2]['list'] = [s for s in gone['saved_games'][2]['list'] if s['id'] != '6ad259f6f154f860']
        drawn = self.show(lua, g, state_of(gone, 3), 'saved')
        self.clean(g)
        continues(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|0b64f7efb5c9bfa2|X4 game')

        # A game with only one save omits the Checkpoint dropdown (clean, no redundant greyed-out dropdown)
        single = json.loads(json.dumps(row))
        single['saved_games'] = [dict(single['saved_games'][0], list=single['saved_games'][0]['list'][:1])]
        drawn = self.show(lua, g, state_of(single, 4), 'saved')
        self.clean(g)
        self.assertEqual(len(save_dropdowns(drawn)), 0)
        continues(drawn)[0].handlers.onClick()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game')

    def test_allow_answers_beside_the_button(self):
        lua, g = self.start('{netplay = true, single = true}')

        def show(row, stamp):   # a state as it comes in (apply_state), then the page
            lua.execute('X4LAN_LOBBY.state = ' + state_of(row, stamp) + ' X4LAN_LOBBY.firewall_hears(X4LAN_LOBBY.state)')
            g.menu.submenuHandler('x4lan_lobby' if row['phase'] == 'hosting' else 'x4lan_lobby_settings')
            return fake.Drawn(lua, g)
        self.assertRegex(LOBBY, r'local function apply_state\(state\)\n(?:  .*\n)*  lobby\.firewall_hears\(state\)\n')
        offers = {'hosting-firewall-ready': 'Windows Firewall blocks direct connections.',
                  'browsing-empty': 'Windows Firewall may hide games on your network.'}
        said = {'Windows Firewall was not changed: the game goes on through the server\'s relay.':
                'Refused by Windows: nothing was changed.',
                'Windows Firewall: once allowed, the next game you host is direct (Cancel, then Host again).':
                'Allowed, from the next game you host on.'}
        stamp = 1
        for name, offer in offers.items():
            for line, answer in said.items():
                with self.subTest(name=name, answer=answer):
                    row = dict(preview(name))
                    drawn = show(dict(row, lines=[line]), stamp)   # an older press's line is no answer
                    self.assertIn(offer, drawn.texts())
                    drawn.press('Allow')
                    drawn = show(dict(row, lines=[line]), stamp)
                    self.assertIn('Windows asks for your permission now.', drawn.texts())
                    self.assertNotIn(offer, drawn.texts())
                    drawn = show(dict(row, lines=[*row['lines'], line]), stamp + 1)
                    self.assertIn(answer, drawn.texts())
                    drawn = show(row, stamp + 2)   # the next state holds the line no more: still said
                    self.assertIn(answer, drawn.texts())
                    show(preview('idle'), stamp + 3)
                    stamp += 4
        self.clean(g)

    def test_steam_and_single_player(self):
        lua, g = self.start("{netplay = true, single = true}")
        drawn = self.show(lua, g, state_of(preview('idle')), 'settings')
        self.clean(g)
        drawn.press('On')
        drawn.press('Single-player')
        self.assertEqual(self.requests(g), ['STEAMPLAY|0', 'SINGLEPLAYER'])
        drawn = self.show(lua, g, state_of(preview('browsing-empty'), 2), 'settings')
        drawn.press('Off')
        drawn.press('Allow')
        self.assertEqual(self.requests(g)[-2:], ['STEAMPLAY|1', 'FIREWALL'])
        self.assertIn('This takes effect once Steam is closed.', drawn.texts())
        self.assertNotIn('Restart Steam', drawn.buttons())   # only in a Steam-started X4 (a pipe page)
        g.menu.submenuHandler('main')                          # and one press away in X4's own menu
        rows = fake.lua_list(g.drawn)
        self.assertEqual([r.id for r in rows][-4:], ['x4lan_lobby', 'x4lan_single', 'settings', 'quit'])
        rows[-3].callback()
        self.assertEqual(self.requests(g)[-1], 'SINGLEPLAYER')
        lua, g = self.start()                                  # any other X4: no such entry
        g.menu.submenuHandler('main')
        self.assertNotIn('x4lan_single', [r.id for r in fake.lua_list(g.drawn)])

    def test_the_slot_list_names_each_slots_last_player_and_offers_take(self):
        """9 Dec (slot select): a continued game's slots with the name of the player who last played each, who sits there
        now, a new player's slot; a joiner takes a free one (SLOT|<k>); never the host's, a drop-in or on the host's page;
        no Take without slot_choice (an older host or master). Synthetic: the widget fake."""
        lua, g = self.start()
        waiting = dict(preview('waiting'), slot=3, slot_choice=True,
                       game={'name': 'Friday coop', 'players_max': 8, 'open': [7]},
                       players=[{'slot': 1, 'ready': True, 'host': True, 'name': 'Ana'},
                                {'slot': 3, 'ready': True, 'name': 'Dan'}],
                       slot_info=[{'slot': 1, 'last': 'Ana', 'new': False}, {'slot': 2, 'last': 'Ben', 'new': False},
                                  {'slot': 3, 'last': 'Cleo', 'new': False}, {'slot': 8, 'last': '', 'new': True}])
        drawn = self.show(lua, g, state_of(waiting))
        self.clean(g)
        texts = drawn.texts()
        self.assertIn('Slot 1 · Ana', texts)
        self.assertIn('Slot 3 · Dan', texts)
        self.assertIn("This was Cleo's player.", texts)                 # Dan sits in Cleo's slot: his own row says so
        self.assertIn("Ben's player", texts)                            # a free slot: whose player it was
        self.assertIn('New player', texts)
        takes = [c for c in drawn.cells() if c.type == 'button' and str(c.label) == 'Take']
        self.assertEqual(len(takes), 5)                                 # 2, 4, 5, 6, 8: not 1 (host), 3 (own), 7 (drop-in)
        drawn.press('Take')                                             # (the fake presses the last: slot 8)
        self.assertEqual(self.requests(g)[-1], 'SLOT|8')
        native = g.X4LAN_LOBBY.native
        self.assertIsNone(native.was_line(lua.table_from({'last': 'Dan', 'new': False}), 'Dan'))   # his own: no line
        drawn = self.show(lua, g, state_of(dict(waiting, slot_choice=None)))   # an older host or master
        self.assertNotIn('Take', drawn.buttons())
        drawn = self.show(lua, g, state_of(dict(waiting, phase='hosting', host=True, slot=None)))   # the host's page
        self.assertNotIn('Take', drawn.buttons())
        self.assertIn("Ben's player", drawn.texts())

    def test_the_slot_list_says_your_player_of_last_time_and_when_each_was_played(self):
        """names-1: a joiner's own slot of last time (its own saves) and each slot's last-played time."""
        lua, g = self.start()
        waiting = dict(preview('waiting'), slot=1, slot_choice=True, game={'name': 'Friday coop', 'players_max': 3},
                       players=[{'slot': 1, 'ready': False, 'name': 'PlayerTwo'}, {'slot': 3, 'ready': True, 'host': True, 'name': 'PlayerSix'}],
                       slot_info=[{'slot': 1, 'last': 'PlayerOne', 'new': False, 'when': 'Today 9:40 PM'},
                                  {'slot': 2, 'last': 'PlayerTwo', 'new': False, 'when': 'Today 9:40 PM', 'yours': True},
                                  {'slot': 3, 'last': 'PlayerSix', 'new': False}])
        drawn = self.show(lua, g, state_of(waiting))
        self.clean(g)
        texts = drawn.texts()
        self.assertIn('Your player last time (PlayerTwo) · last played today 9:40 PM', texts)
        self.assertIn("This was PlayerOne's player.", texts)              # B sits in A's slot for now
        drawn.press('Take')
        self.assertEqual(self.requests(g)[-1], 'SLOT|2')
        native = g.X4LAN_LOBBY.native
        self.assertEqual(native.slot_owner_text(lua.table_from({'last': 'PlayerOne', 'new': False, 'when': '1 Dec 10:00 AM', 'yours': False})),
                         "PlayerOne's player · last played 1 Dec 10:00 AM")
        # 11 Dec: a returning player's drop-in place says it joins while the game runs
        self.assertEqual(native.slot_owner_text(lua.table_from({'last': 'PlayerOne', 'new': False, 'open': True})),
                         "PlayerOne's player · joins while the game runs")
        self.assertEqual(native.slot_owner_text(lua.table_from({'last': 'PlayerTwo', 'new': False, 'yours': True, 'open': True})),
                         'Your player last time (PlayerTwo) · joins while the game runs')
        facts = native.game_facts(lua.table_from({'id': 'g1', 'name': 'F', 'players': 2, 'max': 5, 'state': 'lobby'}), 'public', 1)
        self.assertEqual((facts.players, facts.tip), ('2 here · 3 left', 'Up to 5 players: 2 here, 3 slots left.'))
        running = lua.table_from({'id': 'g1', 'name': 'F', 'players': 3, 'max': 4, 'state': 'started', 'open': 0})
        # 0.27.0, lobby joins only (netplay.DROP_IN_JOINS off): a running game is listed as started, nobody joins it
        facts = native.game_facts(running, 'public', 1)
        self.assertEqual((facts.players, facts.why, facts.tip), ('3 here · running', 'Started', STARTED_LINE))
        g.X4LAN_LOBBY.drop_in = True                           # drop-in joins switched on, as a re-enable would
        facts = native.game_facts(running, 'public', 1)
        self.assertEqual((facts.players, facts.why), ('3 here · running · 0 left', 'No free slot'))
        g.X4LAN_LOBBY.drop_in = False
        # a running game and its waiting room in one line (the lobby server, 1 Jan 2027): who plays and who waits, and Join
        listed = {'game_id': 'r1', 'name': 'Our war', 'players': 3, 'players_max': 8, 'state': 'lobby', 'open_slots_free': 5,
                  'gamestart': 'x4mp_waiting_room', 'compatible': True,
                  'running': {'playing': 2, 'waiting': 1, 'gamestart': 'x4ep1_gamestart_discover'}}
        def shown(**more):
            row = launcher_netplay.game_row({**listed, **more}, 'r')
            return native.game_facts(lua.table_from({k: lua.table_from(v) if isinstance(v, dict) else v for k, v in row.items()}), 'public', 1)
        facts = shown()
        self.assertEqual((facts.players, facts.why, facts.request), ('2 playing · 1 waiting · 5 left', None, 'JOINGAME|r1'))
        self.assertEqual(facts.start, g.X4LAN_LOBBY.game_start_name('x4ep1_gamestart_discover'))
        self.assertIn('This game runs. You wait in its waiting room first', facts.tip)
        for runs, text in (((2, 1), '2 of 8, running, 1 waits'), ((2, 0), '2 of 8, running'), ((3, 2), '3 of 8, running, 2 wait')):
            row = {'state': 'lobby', 'players': 3, 'max': 8, 'runs': lua.table_from({'playing': runs[0], 'waiting': runs[1]})}
            self.assertEqual(native.players_text(lua.table_from(row)), text)
        self.assertEqual(shown(players=2, open_slots_free=6, running={'playing': 2, 'waiting': 0}).players, '2 playing · 6 left')
        self.assertEqual(shown(players=8, open_slots_free=0).why, 'Full')
        for odd in (None, 7, {}, {'playing': '2', 'waiting': 1}, {'playing': 2, 'waiting': -1}):      # as a page before this one shows it
            facts = shown(running=odd)
            self.assertEqual((facts.players, facts.start, facts.why), ('3 here · 5 left', 'Waiting room', None), odd)
        self.assertIsNone(native.was_line(lua.table_from({'last': 'PlayerOne', 'new': False, 'yours': True}), 'PlayerTwo'))

    def test_factions_another_players_company_asks_first_and_the_host_allows(self):
        """names-1: in factions mode Take on another player's company asks once more (its ships, stations and money); the
        host's page shows who sits in whose company with Allow (ALLOW|<k>)."""
        lua, g = self.start()
        waiting = dict(preview('waiting'), slot=3, slot_choice=True, game={'name': 'Rivals', 'players_max': 3, 'mode': 'factions'},
                       players=[{'slot': 1, 'ready': True, 'host': True, 'name': 'PlayerOne'}, {'slot': 3, 'ready': True, 'name': 'PlayerNew'}],
                       slot_info=[{'slot': 2, 'last': 'PlayerTwo', 'new': False}])
        drawn = self.show(lua, g, state_of(waiting))
        drawn.press('Take...')
        self.assertEqual(self.requests(g), [])
        drawn = self.show(lua, g, state_of(waiting, 2))
        self.assertTrue(any("Player 2 is PlayerTwo's company" in t for t in drawn.texts()), drawn.texts())
        drawn.press('Take')
        self.assertEqual(self.requests(g)[-1], 'SLOT|2')
        host = dict(waiting, phase='hosting', host=True, slot=None, players=[
            {'slot': 1, 'ready': True, 'host': True, 'name': 'PlayerOne'}, {'slot': 2, 'ready': True, 'name': 'PlayerNew'}],
            takeovers=[{'slot': 2, 'name': 'PlayerNew', 'last': 'PlayerTwo'}])
        drawn = self.show(lua, g, state_of(host, 3))
        self.clean(g)
        self.assertIn("PlayerNew sits in PlayerTwo's company: its ships, stations and money.", drawn.texts())
        drawn.press('Allow')
        self.assertEqual(self.requests(g)[-1], 'ALLOW|2')

    def test_the_slot_list_names_each_new_players_start_and_when_it_joins(self):
        """add-player 3 (9 Dec): a continued game's new places show their start and whether they join while the game
        runs, on a joiner's page whatever the server (its own copy of the session). Synthetic: the widget fake."""
        lua, g = self.start()
        waiting = dict(preview('waiting'), slot=2, slot_choice=True,
                       game={'name': 'Friday coop', 'players_max': 4, 'open': [4]},
                       host_starts=[{'id': 'x4ep1_gamestart_terran1', 'label': 'Terran Cadet'},
                                    {'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'default': True}],
                       players=[{'slot': 1, 'ready': True, 'host': True, 'name': 'Ana'}, {'slot': 2, 'ready': True, 'name': 'Ben'}],
                       slot_info=[{'slot': 1, 'last': 'Ana', 'new': False}, {'slot': 2, 'last': 'Ben', 'new': False},
                                  {'slot': 3, 'last': '', 'new': True, 'start': 'x4ep1_gamestart_discover'},
                                  {'slot': 4, 'last': '', 'new': True, 'start': 'x4ep1_gamestart_terran1', 'open': True}])
        drawn = self.show(lua, g, state_of(waiting))
        self.clean(g)
        texts = drawn.texts()
        self.assertIn('New player · Discover', texts)
        self.assertIn('New player · Terran Cadet', texts)   # one kind of slot (11 Dec): no 'joins later' wording
        takes = [c for c in drawn.cells() if c.type == 'button' and str(c.label) == 'Take']
        self.assertEqual(len(takes), 1)   # slot 3 (a new place of the common load); 4 joins while it runs
        drawn.press('Take')
        self.assertEqual(self.requests(g)[-1], 'SLOT|3')

    def test_the_host_moves_or_swaps_joined_players_before_the_start(self):
        """slotui-1 (11 Dec, the owner hosting a 3-player continue of a 2-player save): the host's page has a slot dropdown
        on each joined player's row (MOVE|<slot>|<to>): every slot of the common load but the host's own, a taken one
        swaps; each joined row says what its slot is in sight. No dropdown without slot_move (an older launcher), on a
        joiner's page, in a 2-player game or for a drop-in slot. Synthetic: the widget fake."""
        lua, g = self.start()
        host = dict(preview('waiting'), phase='hosting', host=True, slot=None, slot_move=True,
                    game={'name': 'Friday coop', 'players_max': 4, 'open': [4]},
                    players=[{'slot': 1, 'ready': True, 'host': True, 'name': 'PlayerOne'},
                             {'slot': 2, 'ready': True, 'name': 'PlayerNew'},
                             {'slot': 3, 'ready': False, 'name': 'PlayerTwo'}],
                    slot_info=[{'slot': 1, 'last': 'PlayerOne', 'new': False}, {'slot': 2, 'last': 'PlayerTwo', 'new': False},
                               {'slot': 3, 'last': '', 'new': True, 'start': 'x4ep1_gamestart_terran1'},
                               {'slot': 4, 'last': '', 'new': True, 'open': True}])
        drawn = self.show(lua, g, state_of(host))
        self.clean(g)
        moves = [c for c in drawn.of_type('dropdown') if fake.lua_list(c.options)
                 and str(fake.lua_list(c.options)[0].text).startswith('Slot ')]
        self.assertEqual(len(moves), 2)                                   # PlayerNew (2) and PlayerTwo (3)
        options = fake.lua_list(moves[0].options)
        self.assertEqual([str(o.id) for o in options], ['2', '3'])        # not 1 (the host), not 4 (drop-in)
        self.assertEqual([str(o.text2) for o in options], ['here', 'swap with PlayerTwo'])
        self.assertEqual(g.props_of(moves[0].properties).startOption, '2')
        moves[0].handlers.onDropDownConfirmed(None, '2')                  # its own slot: nothing
        self.assertEqual(self.requests(g), [])
        moves[0].handlers.onDropDownConfirmed(None, '3')
        self.assertEqual(self.requests(g)[-1], 'MOVE|2|3')
        texts = drawn.texts()
        self.assertTrue(any(t.startswith('Slot: New player') for t in texts), texts)   # PlayerTwo sits in the new slot
        self.assertTrue(any("PlayerTwo's player" in t for t in texts), texts)          # PlayerNew sits in PlayerTwo's
        # a free slot is offered with whose player it was
        free = dict(host, players=host['players'][:2])
        drawn = self.show(lua, g, state_of(free, 2))
        moves = [c for c in drawn.of_type('dropdown') if fake.lua_list(c.options)
                 and str(fake.lua_list(c.options)[0].text).startswith('Slot ')]
        texts2 = [str(o.text2) for o in fake.lua_list(moves[0].options)]
        self.assertEqual(texts2[0], 'here')
        self.assertTrue(texts2[1].startswith('New player'), texts2)
        self.assertIn('Free', drawn.texts())
        # none: an older launcher (no slot_move), a joiner's page, 2 players
        for state in (dict(host, slot_move=None), dict(host, host=False, slot=2, phase='waiting'),
                      dict(host, game={'name': 'Two', 'players_max': 2}, players=host['players'][:2])):
            drawn = self.show(lua, g, state_of(state, 3))
            self.assertFalse([c for c in drawn.of_type('dropdown') if fake.lua_list(c.options)
                              and str(fake.lua_list(c.options)[0].text).startswith('Slot ')], state)

    def test_the_host_removes_a_joined_player_before_the_start(self):
        """Item 17 (7 Dec): the host's Remove beside each joined player; the first press asks, the second sends KICK."""
        lua, g = self.start()
        state = state_of(preview('hosting-direct'))
        drawn = self.show(lua, g, state)
        self.clean(g)
        self.assertIn('Remove', drawn.buttons())
        g.clock = 100
        drawn.press('Remove')
        self.assertNotIn('KICK|2', self.requests(g))
        drawn = self.show(lua, g, state)
        self.clean(g)
        self.assertIn('Sure?', drawn.buttons())
        g.clock = 100.3                      # the same press clicked twice: no answer
        drawn.press('Sure?')
        self.assertNotIn('KICK|2', self.requests(g))
        g.clock = 105.5                      # nobody answered: "Remove" again, and the next press asks anew
        self.assertIn('Remove', drawn.buttons())
        drawn.press('Remove')
        self.assertNotIn('KICK|2', self.requests(g))
        g.clock = 107
        drawn.press('Sure?')
        self.assertEqual(self.requests(g)[-1], 'KICK|2')
        # a joiner's page has no Remove
        drawn = self.show(lua, g, state_of(dict(preview('hosting-direct'), host=False, slot=2)))
        self.assertNotIn('Remove', drawn.buttons())

    def alone(self, **fields):
        """The host alone in a lobby of two that may start."""
        row = dict(preview('hosting-direct'), can_start=True, late_joins=False,
                   players=[{'slot': 1, 'ready': True, 'host': True}])
        row['game'] = dict(row.get('game') or {}, players_max=2, open=[])
        return dict(row, **fields)

    def test_a_start_alone_asks_once_when_nobody_can_come_later(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state_of(self.alone()))
        self.clean(g)
        g.clock = 100
        drawn.press('Start alone')
        self.assertEqual(self.requests(g), [])
        drawn = self.show(lua, g, state_of(self.alone()))
        self.clean(g)
        self.assertIn('Your friends cannot join once the game runs. Start anyway, or wait for them?', drawn.texts())
        self.assertLessEqual({'Start anyway', 'Wait'}, drawn.buttons().keys())
        g.clock = 100.2                      # the same press clicked twice
        drawn.press('Start anyway')
        self.assertEqual(self.requests(g), [])
        drawn.press('Wait')
        drawn = self.show(lua, g, state_of(self.alone()))
        self.assertIn('Start alone', drawn.buttons())
        self.assertNotIn('Wait', drawn.buttons())
        g.clock = 110
        drawn.press('Start alone')
        drawn = self.show(lua, g, state_of(self.alone()))
        g.clock = 111
        drawn.press('Start anyway')
        self.assertEqual(self.requests(g), ['START'])
        self.clean(g)

    def test_a_friend_who_comes_answers_the_question(self):
        lua, g = self.start()
        g.clock = 100
        self.show(lua, g, state_of(self.alone())).press('Start alone')
        there = [{'slot': 1, 'ready': True, 'host': True}, {'slot': 2, 'ready': True}]
        drawn = self.show(lua, g, state_of(self.alone(players=there)))
        self.clean(g)
        self.assertNotIn('Wait', drawn.buttons())
        g.clock = 100.1
        drawn.press('Start the game')
        self.assertEqual(self.requests(g), ['START'])

    def test_a_start_alone_is_not_asked_about_when_players_can_come_later_or_nobody_knows(self):
        for late in (True, None):
            with self.subTest(late):
                lua, g = self.start()
                self.show(lua, g, state_of(self.alone(late_joins=late))).press('Start alone')
                self.assertEqual(self.requests(g), ['START'])

    def test_the_game_view(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state_of(preview('hosting-direct')))
        self.clean(g)
        code = next(c for c in drawn.cells() if c.type == 'text' and c.text == 'K7QX-3FNA')
        self.assertEqual(g.props_of(code.properties).font, 'Zekton bold fixed')
        # not every player ready: Start is pressable (startbtn-1), sends nothing and says why under it
        self.assertTrue(drawn.active('Start the game'))
        self.assertIn('', drawn.texts())
        drawn.press('Start the game')
        self.assertIn('Not yet: every player must be ready first. Waiting for players: 1 of 2 ready.', drawn.texts())
        drawn.press('Copy')
        self.assertEqual(drawn.buttons().keys() & {'Copied'}, {'Copied'})
        g.clock = 103
        self.assertIn('Copy', drawn.buttons())
        drawn.press('Close the game')
        self.assertEqual(self.requests(g), ['COPY', 'CANCEL'])
        colours = {c.text: g.props_of(c.properties).color for c in drawn.cells() if c.type == 'text'}
        self.assertEqual((colours['Ready'].name, colours['Getting ready'].name), ('text_positive', 'text_inprogress'))
        self.assertEqual(colours['Slot 1'].name, 'text_player_current')   # you
        # every player ready: Start
        state = dict(preview('hosting-firewall-ready'), game={'name': 'Friday coop', 'players_max': 4, 'open': [4],
                                                              'start': 'x4ep1_gamestart_fight', 'public': True})
        drawn = self.show(lua, g, state_of(state, 2))
        self.clean(g)
        self.assertTrue(drawn.active('Start the game'))
        self.assertNotIn('Not yet', ' '.join(drawn.texts()))   # every player ready now: the refusal is not said
        drawn.press('Start the game')
        # startbtn-1 (11 Dec): the press shows at once that it took, and a second press sends nothing more
        self.assertIn('Starting...', drawn.buttons())
        self.assertIn('Starting the game: every player loads it in a few seconds.', drawn.texts())
        drawn.press('Starting...')
        drawn.press('Allow')
        self.assertEqual(self.requests(g)[-2:], ['START', 'FIREWALL'])
        self.assertEqual(self.requests(g).count('START'), 1)
        self.assertTrue(any('START_AGAIN ignored' in t for t in self.logs(g)))
        texts = drawn.texts()
        self.assertIn('Free', texts)                    # slot 3 of the common load
        self.assertNotIn('Joins later', texts)          # slot 4: one kind of slot (owner, 11 Dec)
        self.assertIn('2 / 4', texts)
        self.assertIn('Friday coop · Public · Start: fight', texts)   # no host_starts here: the start's short id
        # X4's refresh keeps the selected row of its table by its id: the page selects it again
        g.menu.preselectOption = 'x4lan_lobby_actions'
        drawn = self.show(lua, g, state_of(state, 4))
        head = drawn.tables[0]
        self.assertEqual(fake.lua_list(head.rows)[head.selected - 1].rowdata.id, 'x4lan_lobby_actions')
        g.menu.preselectOption = None
        # a joiner: Leave, no Start
        drawn = self.show(lua, g, state_of(preview('waiting'), 3))
        self.assertNotIn('Start the game', drawn.buttons())
        drawn.press('Leave the game')
        self.assertEqual(self.requests(g)[-1], 'CANCEL')
        self.assertIn('Joined Friday coop as player 2. Waiting for the host to start.', drawn.texts())

    def test_a_start_is_named_as_this_pcs_x4_names_it(self):
        read_text = r"""
function ReadText(page, line) if page == 1021 and line == 7 then return 'Der Kampfpilot' end return 'ReadText' .. page .. '-' .. line end
"""
        lua, g = self.start(extra=MODULES + read_text)
        names = lua.eval('X4LAN_LOBBY.game_start_name')
        lua.execute("X4LAN_LOBBY.state = {stamp = 1, phase = 'idle', lines = {}, host_starts = {{id = 'x4ep1_gamestart_fight', "
                    "page = 1021, line = 7, label = 'Fight'}}}")
        self.assertEqual(names('x4ep1_gamestart_fight'), 'Der Kampfpilot')        # the launcher's list: X4's text
        self.assertEqual(names('x4ep1_gamestart_trade'), 'The Young Trader')      # not listed: X4's own start name
        self.assertEqual(names('x4ep1_gamestart_split2'), 'split2')               # neither: the id's short form
        self.assertIsNone(names('../x'))
        drawn = self.show(lua, g, state_of(dict(preview('hosting-direct'), host_starts=None)))
        self.assertIn('Friday coop · Private · Start: The Dedicated Warrior', drawn.texts())

    def test_the_steam_path_states_and_the_in_session_page_preview(self):
        steam = json.loads((ROOT / 'tools/dev/page_preview_steam.json').read_text(encoding='utf-8'))
        for row in steam:
            lua, g = self.start("{netplay = true, single = true}", extra=MODULES)
            with self.subTest(state=row['name']):
                drawn = self.show(lua, g, state_of(row))
                self.clean(g)
                if row['name'] == 'session-page':
                    for text in ('In sync', 'K7QX-3FNA', 'Players'):
                        self.assertIn(text, drawn.texts())
                    drawn.press('Copy')
                    self.assertEqual(self.requests(g), ['COPY'])
                if row['name'] == 'session-page-leave':
                    self.assertEqual({'LEAVE', 'STAY'} - set(drawn.buttons()), set())

    def test_your_colour_and_the_names_over_ships_in_the_settings(self):
        lua, g = self.start()
        fields = {'name': 'n', 'phase': 'idle', 'lines': [], 'player_name': {'name': 'Ana', 'from': 'x'}, 'look': {'color': '', 'nametags': True}}
        drawn = self.show(lua, g, state_of(fields), 'settings')
        self.clean(g)
        box, = drawn.of_type('dropdown')
        self.assertEqual(g.props_of(box.properties).startOption, 'automatic')
        core = (ROOT / 'tools/dev/native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
        palette = re.findall(r"\{name='(\w+)'", core[core.index('K.PLAYER_PALETTE={'):core.index('K.PLAYER_COLOURS=')])
        self.assertEqual([o.id for o in box.options.values()], ['automatic', *palette])
        from lockstep.launcher import chatlook
        self.assertEqual(list(chatlook.COLORS), palette)
        box.handlers.onDropDownConfirmed(None, 'teal')
        box.handlers.onDropDownConfirmed(None, 'automatic')
        drawn.press('On')
        fields['look'] = {'color': 'teal', 'nametags': False}
        drawn = self.show(lua, g, state_of(fields), 'settings')
        self.assertEqual(g.props_of(drawn.of_type('dropdown')[0].properties).startOption, 'teal')
        drawn.press('Off')
        self.assertEqual(self.requests(g), ['COLOR|teal', 'COLOR|', 'NAMETAGS|0', 'NAMETAGS|1'])

    def test_every_screen_of_the_picture_set_draws(self):
        """tools/dev/page_preview_pages.json: what x4ls lobby --page-preview takes pictures of in a real X4; each state names its screen."""
        rows = json.loads((ROOT / 'tools/dev/page_preview_pages.json').read_text(encoding='utf-8'))
        lua, g = self.start("{netplay = true, show = true}", extra=MODULES + "\nconfig.optionDefinitions.settings = {name = 'Settings', {id = 'online'}, {id = 'privacy'}}\n")
        want = {'page': 'x4lan_lobby', 'host': 'x4lan_lobby_host', 'saved': 'x4lan_lobby_host', 'settings': 'x4lan_lobby_settings',
                'join': 'x4lan_lobby', 'x4settings': 'settings', 'main': 'main'}
        for index, row in enumerate(rows, 1):
            with self.subTest(state=row['name']):
                lua.execute('X4LAN_LOBBY.state = ' + state_of(row, stamp=index))
                if index == 1:
                    g.menu.submenuHandler('x4lan_lobby')   # (X4 opens the page by itself there: lobby.show)
                for _ in range(3):
                    g.scripts.onUpdate()
                if row['screen'] in ('x4settings', 'main'):   # X4's own pages with our entry on them, before its next one
                    ids = [str(row_drawn.id) for row_drawn in fake.lua_list(g.drawn)]
                    self.assertIn('x4lan_lobby_settings privacy' if row['screen'] == 'x4settings' else 'x4lan_lobby settings', ' '.join(ids))
                    lua.execute('drawn = {}')
                self.clean(g)
                self.assertEqual(g.menu.currentOption, want[row['screen']])
                self.assertEqual(g.menu.contextMenuMode == 'userquestion', row['screen'] == 'join')

    SCREENS = ((1280, 720), (1600, 900), (1920, 1080), (2560, 1440), (3440, 1440), (3840, 2160))
    # what has to be on the screen whatever its size: who does not see it cannot host, join, go on or leave
    ALWAYS = {'OPEN THE LOBBY', 'CONTINUE', 'JOIN WITH CODE', 'HOST A GAME', 'JOIN', 'LEAVE', 'STAY', 'NO', 'YES, INSTALL AND JOIN', 'Back',
              'Advanced stats', 'Restart from the last save'}

    def hidden(self, lua, g):
        """[(button, why)] of ALWAYS that a player would not see at once: below its table's room, or below the screen; and the ones seen."""
        out, seen = [], set()
        view = g.Helper.viewHeight
        for frame, offset in ((g.menu.optionsFrame, view - g.menu.height), (g.menu.contextFrame, (g.menu.contextMenuData or {})['y'] if g.menu.contextFrame else 0)):
            if frame is None:
                continue
            tables = fake.lua_list(frame.tables)
            for t in tables:
                p, at, room = g.props_of(t.properties), 0, t.room(t)
                for row in fake.lua_list(t.rows):
                    high = t.row_height(t, row)
                    for index in range(1, t.numcolumns + 1):
                        cell = row[index]
                        label = str(fake.value(lua, cell.label)) if cell.type == 'button' and cell.label else ''
                        if label in self.ALWAYS:
                            seen.add(label)
                            if at + high > room:
                                out.append((label, f'its table scrolls: {at + high} of {room}'))
                            elif offset + (p.y or 0) + at + high > view:
                                out.append((label, 'below the screen'))
                            over = [o for o in tables if o.index != t.index and (g.props_of(o.properties).y or 0) < (p.y or 0)
                                    and (g.props_of(o.properties).y or 0) + o.getVisibleHeight(o) > (p.y or 0)
                                    and (g.props_of(o.properties).x or 0) < (p.x or 0) + (p.width or 0) and (p.x or 0) < (g.props_of(o.properties).x or 0) + (g.props_of(o.properties).width or 0)]
                            if over:
                                out.append((label, 'another table lies over it'))
                    at += high + g.Helper.borderSize
        return out, seen

    def test_no_screen_and_no_ui_scale_hides_a_button_one_needs(self):
        """2 Jan 2027, before 0.29.9.8: 'Host a game' had no button to host on every screen above 1080p. The foot had its height from a
        formula, X4 scales each of its rows; the pictures had all been taken at 1080p and below."""
        rows = json.loads((ROOT / 'tools/dev/page_preview_pages.json').read_text(encoding='utf-8'))
        found = set()
        for w, h in self.SCREENS:
            for ui in (0.7, 0.85, 1, 1.25, 1.5):
                lua, g = self.start('{netplay = true, show = true}', extra=MODULES + fake.SCREEN + f'\nscreen({w}, {h}, {ui})\n')
                for index, row in enumerate((r for r in rows if r['screen'] not in ('x4settings', 'main')), 1):
                    lua.execute('X4LAN_LOBBY.state = ' + state_of(row, stamp=index))
                    if index == 1:
                        g.menu.submenuHandler('x4lan_lobby')
                    for _ in range(3):
                        g.scripts.onUpdate()
                    out, seen = self.hidden(lua, g)
                    found |= seen
                    with self.subTest(screen=f'{w} x {h}', ui=ui, page=row['name']):
                        self.assertEqual(out, [])
        self.assertEqual(found, self.ALWAYS)

    MODS = {'rows': [{'name': 'Ship Pack', 'version': '2.10', 'have': '', 'item': '3736474056', 'state': 'get', 'source': 'workshop', 'program': True},
                     {'name': 'Better Trade', 'version': '1.4', 'have': '1.2', 'item': '', 'state': 'update', 'source': 'host', 'program': False},
                     {'name': 'Own HUD', 'version': '3', 'have': '3', 'item': '2934567890', 'state': 'on', 'source': 'workshop', 'program': False}],
            'accept': True, 'busy': False, 'key': 'a1b2c3d4e5f6', 'text': 'Steam subscribes you to 1 Workshop item.'}

    def mods_page(self, lua, g, stamp=1, phase='preparing', lines=None, **more):
        ask = {**self.MODS, **more}
        lines = lines or ['This game uses mods that are not ready on this PC.', 'Accept them and you join by yourself; Cancel leaves the game.']
        return self.show(lua, g, '(function() ' + launcher_lobby.state_text(stamp, phase, lines, mods_ask=ask, progress={'what': 'mods', 'done': 0.0})
                         + ' end)()')

    WARNING = 'Mods marked ! may contain program code. Say yes only if you trust this host.'
    KEPT = 'Steam keeps the Workshop mods afterwards.'

    def test_the_hosts_mods_yes_or_no(self):
        """The owner, 1 Jan 2027: a list, one simple warning, yes or no. YES carries the key of the list on the screen."""
        lua, g = self.start()
        drawn = self.mods_page(lua, g)
        self.clean(g)
        self.assertEqual([t for t in drawn.texts() if t.strip()], ['This game uses these mods', self.KEPT, self.WARNING,
                                                                  '!', 'Ship Pack', '2.10', 'Steam Workshop', 'Better Trade', '1.4', 'from the host',
                                                                  'Own HUD', '3', 'already on this PC'])
        buttons = lambda: sorted(b for b in drawn.buttons() if b != 'None')   # (X4's own back arrow has no words)
        self.assertEqual(buttons(), ['NO', 'Page', 'YES, INSTALL AND JOIN'])
        drawn.press('Page')
        self.assertEqual(self.requests(g)[-1], 'MODPAGE|3736474056')
        self.assertEqual(self.chosen(lua, g)[0], 'x4lan_lobby_modsfoot')   # its first button: NO
        before, yes = len(self.requests(g)), 'YES, INSTALL AND JOIN'
        self.assertFalse(drawn.active(yes))
        drawn.press(yes)   # the second of two clicks, before anybody can have read the list
        self.assertEqual(self.requests(g)[before:], [])
        g.clock = g.clock + 2
        self.assertTrue(drawn.active(yes))
        drawn.press(yes)
        drawn.press(yes)   # twice: one press
        self.assertEqual(self.requests(g)[before:], ['GETMODS|a1b2c3d4e5f6'])
        # the host changed the list: the press of before is none for this one, and the keyboard is at NO again
        lua.execute('function GetInteractiveObject() return now end; X4LAN_MP_UI.focus.frame.id, X4LAN_MP_UI.focus.tables[1][2].id = 900, 901; '
                    'now = 901; Helper.currentTableRow = {[901] = X4LAN_MP_UI.focus.tables[1][2].selected}; Helper.currentTableCol = {[901] = 4}; '
                    'X4LAN_MP_UI.note_focus()')   # it stood on YES
        drawn = self.mods_page(lua, g, 2, key='00ff00ff00ff')
        self.assertEqual(self.chosen(lua, g), ('x4lan_lobby_modsfoot', None))
        drawn.press(yes)
        self.assertEqual(len(self.requests(g)), before + 1)
        g.clock = g.clock + 2
        drawn.press(yes)
        self.assertEqual(self.requests(g)[-1], 'GETMODS|00ff00ff00ff')
        # pressed: what goes on, and only Cancel
        drawn = self.mods_page(lua, g, 3, lines=["The game's mods come...", 'Steam subscribes you to them.'], key='00ff00ff00ff', busy=True)
        self.assertIn("The game's mods come...", drawn.texts())
        self.assertFalse({self.WARNING, self.KEPT} & set(drawn.texts()))
        self.assertEqual(buttons(), ['Cancel', 'Page'])
        drawn = self.mods_page(lua, g, 4)
        drawn.press('NO')
        self.assertEqual(self.requests(g)[-1], 'CANCEL')
        # no question any more: the join's own steps
        drawn = self.show(lua, g, state_of(preview('preparing-join-download'), 5))
        self.assertNotIn('This game uses these mods', drawn.texts())
        self.clean(g)

    def test_the_warning_stands_for_a_marked_mod_alone(self):
        lua, g = self.start()
        plain = [dict(row, program=False) for row in self.MODS['rows']]
        drawn = self.mods_page(lua, g, rows=plain)
        self.assertNotIn(self.WARNING, drawn.texts())
        self.assertNotIn('!', drawn.texts())
        # a launcher that does not say it: marked, for what has to come; not for what the player has already
        unsaid = [{k: v for k, v in row.items() if k != 'program'} for row in self.MODS['rows']]
        drawn = self.mods_page(lua, g, 2, rows=unsaid, key='00ff00ff00ff')
        self.assertIn(self.WARNING, drawn.texts())
        self.assertEqual(drawn.texts().count('!'), 2)
        self.assertNotIn(self.WARNING, self.mods_page(lua, g, 3, rows=unsaid[2:], key='00ff00ff00fe').texts())
        # Steam keeps what it fetches: said only when a Workshop mod has to be fetched, not for the host's own or what is here
        for stamp, (rows, said) in enumerate(((plain, True), (plain[1:], False), (plain[2:], False), ([dict(plain[0], comes=False), *plain[1:]], False)), 4):
            self.assertEqual(self.KEPT in self.mods_page(lua, g, stamp, rows=rows, key='%012x' % stamp).texts(), said)

    def test_the_launchers_own_question_on_the_page(self):
        """Both halves together: what Flow.mods_question makes is what the page reads, and the press is the one the join waits for."""
        from unittest import mock
        from lockstep.launcher import modyes, mods, netjoin, netplay, workshop
        def mod(folder, item='', name=''):
            return {'folder': folder, 'name': name or folder, 'version': '1', 'workshop': item, 'sha256': '00' * 32}
        wanted = [mod('ws_111', '111', 'Big Ships'), mod('ws_222', '222', 'More Asteroids'), mod('radio', '', 'Radio')]
        flow = netplay.Flow.__new__(netplay.Flow)
        flow.state, flow.log, flow.mods_busy, flow.backend = netplay.State(), lambda _t: None, False, mock.Mock(spec=['workshop_sync'])
        flow.x4_install = lambda: ROOT
        def asked(problems, marked):
            with mock.patch.object(mods, 'workshop_root', lambda _i: ROOT), mock.patch.object(workshop, 'dll_path', lambda _i: ROOT):
                ask = flow.mods_question(wanted, problems, {}, marked=marked)['ask']
            return dict(ask, key=netjoin.ask_key(wanted))
        missing = [{'mod': wanted[0], 'kind': 'missing', 'line': ''}]
        lua, g = self.start()
        drawn = self.show(lua, g, '(function() ' + launcher_lobby.state_text(1, 'preparing', ['x'], mods_ask=asked(missing, {
            'ws_111': True, 'ws_222': False, 'radio': True})) + ' end)()')
        self.clean(g)
        texts = drawn.texts()
        self.assertEqual(texts.count('!'), 2)   # the one to fetch, and the one that is here and changed since the player's yes
        for text in ('Big Ships', 'Steam Workshop', 'already on this PC', self.WARNING, self.KEPT):
            self.assertIn(text, texts)
        g.clock = g.clock + 2
        drawn.press('YES, INSTALL AND JOIN')
        press = netplay.parse_request(self.requests(g)[-1])
        self.assertEqual((press.kind, press.text), ('GETMODS', netjoin.ask_key(wanted)))
        self.assertEqual(netplay.MODS_WARN_LINE, self.WARNING)   # one sentence in both halves
        # one that only the host has: no yes, and the line says what to do
        drawn = self.show(lua, g, '(function() ' + launcher_lobby.state_text(2, 'error', ['Radio 1 is missing.'], mods_ask=asked(
            [*missing, {'mod': wanted[2], 'kind': 'missing', 'line': ''}], {'ws_111': True, 'ws_222': False, 'radio': True})) + ' end)()')
        self.assertTrue([t for t in drawn.texts() if t.startswith('Cannot come this way: Radio 1. Get it from the author')])
        self.clean(g)

    def test_mods_that_cannot_come_stand_in_one_line(self):
        rows = [*self.MODS['rows'], {'name': 'Old Tool', 'version': '1', 'have': '', 'item': '', 'state': 'hand'},
                {'name': 'With\nEXE|x', 'version': '2', 'have': '', 'item': '5', 'state': 'get', 'comes': False}, {'name': 'Radio', 'version': '5', 'have': '6', 'state': 'host'}]
        said = ("Cannot come this way: Old Tool 1, With EXE x 2. Get them from the author, put them into X4's extensions folder and join again. "
                "Yours is newer than the host's: Radio 5. Ask the host to update it.")
        for phase, lines in (('preparing', None), ('error', ['This game uses mods that are not here.', 'Old Tool 1 is missing.'])):
            lua, g = self.start()
            drawn = self.mods_page(lua, g, 1, phase, lines, rows=rows, accept=False)
            self.clean(g)
            self.assertIn(said, drawn.texts())
            self.assertNotIn('YES, INSTALL AND JOIN', drawn.buttons())

    def test_the_host_reads_who_is_at_the_mods(self):
        lua, g = self.start()
        step = g.X4LAN_LOBBY.native.step_text
        for why, text in (('mods?', 'Reads the list of mods'), ('mods', 'Getting the mods'), ('', 'Joining')):
            self.assertEqual(step(lua.table(what='lookup', why=why), False)[0], text)

    def test_a_warning_for_the_host_is_drawn(self):
        """The launcher's notice (nethost.host_notice) was read by no page: no host ever saw that nobody can join later."""
        text = 'Your internet line changes its address all the time. Friends must be here before you start; nobody can join later.'
        for name in ('hosting-direct', 'hosting-lan'):
            lua, g = self.start()
            drawn = self.show(lua, g, state_of(dict(preview(name), notice={'level': 'warning', 'text': text})))
            self.clean(g)
            self.assertLess(drawn.texts().index(text), drawn.texts().index('Players'))
            self.assertNotIn(text, self.show(lua, g, state_of(preview(name), 2)).texts())

    def chosen(self, lua, g, frame=None):
        """Where the keyboard and the controller stand: (the row's id, its column) of the table X4 takes first."""
        found = [t for t in fake.lua_list((frame or g.menu.optionsFrame).tables) if t.properties.defaultInteractiveObject]
        self.assertLessEqual(len(found), 1)
        if not found:
            return None   # X4's own: the first table, the page's head with its back arrow
        row = found[0].rows[found[0].selected]
        return row.rowdata.id, found[0].selected_col

    def test_the_keyboard_begins_in_the_page_and_keeps_its_place(self):
        """A real X4, 1 Jan 2027: the back arrow was chosen on every page, so Enter and the controller's A left it again."""
        lua, g = self.start()
        lua.execute('function GetInteractiveObject() return now end')
        state = lambda n: state_of(preview('browsing-games'), n)
        self.show(lua, g, state(1), 'page')
        self.assertEqual(self.chosen(lua, g), ('x4lan_lobby_open', None))
        for screen, first in (('host', 'x4lan_lobby_tabs'), ('saved', 'x4lan_lobby_tabs')):
            self.show(lua, g, state_of(preview('idle-saved-games')), screen)
            self.assertEqual(self.chosen(lua, g)[0], first, screen)
        # a new list while the player stands on a game's Join: still there; on the back arrow: still there
        self.show(lua, g, state(1), 'page')
        tables = lua.eval('X4LAN_MP_UI.focus.tables')
        listed = tables[2][2]
        at = [i for i, r in enumerate(fake.lua_list(listed.rows), 1) if r.rowdata and r.rowdata is not True][-1]   # the last game
        wanted = listed.rows[at].rowdata.id
        lua.execute('X4LAN_MP_UI.focus.frame.id, X4LAN_MP_UI.focus.tables[1][2].id, X4LAN_MP_UI.focus.tables[2][2].id = 900, 901, 902; '
                    'now = 902; Helper.currentTableRow = {[902] = %d}; Helper.currentTableCol = {[902] = 6}; '
                    'X4LAN_LOBBY.redraw_next = true' % at)
        g.scripts.onUpdate()
        self.assertEqual(self.chosen(lua, g), (wanted, 6))
        lua.execute('X4LAN_MP_UI.focus.frame.id, now = 900, 899; X4LAN_LOBBY.redraw_next = true')
        g.scripts.onUpdate()
        self.assertIsNone(self.chosen(lua, g))
        self.clean(g)

    def test_a_lan_invite_is_not_drawn_but_copied(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state_of(dict(preview('hosting-lan'), game={'address': '192.168.1.20', 'players_max': 2})))
        self.clean(g)
        self.assertFalse([t for t in drawn.texts() if 'X4MP-' in t])
        self.assertTrue([t for t in drawn.tips() if t.startswith('X4MP-192.168.1.20')])
        self.assertIn('This code only works in your home network. A friend somewhere else cannot use it.', drawn.texts())
        self.assertFalse([t for t in drawn.texts() if 'Send it to the other players' in t])
        # no address drawn (a stream shows the page); the invite code itself is the LAN game's join code
        self.assertIn('Players on your network also find this game in their list of games on the network.', drawn.texts())
        self.assertFalse([t for t in drawn.texts() if '192.168.1.20' in t])
        drawn.press('Copy')
        self.assertEqual(self.requests(g), ['COPY'])

    def test_what_the_code_is_good_for_stands_above_it(self):
        """1 Jan 2027: without the lobby server the host's code works in the host's home alone. The launcher's lines are only the
        status line's mouse-over, so the page says it itself, above the code, and nobody is told to send it to everybody."""
        lua, g = self.start()
        def icons(name, **more):
            """The page of this state, and how many warnings and ticks it has."""
            drawn = self.show(lua, g, state_of(dict(preview(name), **more)))
            shown = [cell.icon for cell in drawn.of_type('icon')]
            return drawn, shown.count('workshop_error'), shown.count('widget_tick_01')
        silent = homecode.Fault('silent')
        _drawn, warnings, ticks = icons('hosting-lan', code_note=False)   # (without the field the page looks at the code)
        note = homecode.home_note(silent, 'home', 'over')
        drawn, *shown = icons('hosting-lan', code_note=note)
        self.assertEqual(shown, [warnings + 1, ticks])
        self.clean(g)
        texts = drawn.texts()
        self.assertLess(texts.index(note['text']), texts.index('Invite code'))
        self.assertLess(texts.index('Invite code'), texts.index(note['hint']))
        self.assertFalse([t for t in texts if 'on your clipboard' in t])
        drawn, *shown = icons('hosting-lan', code_note=homecode.home_note(silent, 'long'))
        self.assertEqual(shown, [warnings, ticks])   # it works, and the server is silent: no warning, and no tick either
        self.assertIn('The invite code is on your clipboard. Send it to the other players.', drawn.texts())
        back = homecode.BACK_LINE
        _drawn, warnings, ticks = icons('hosting-direct')
        for copied, says in ((True, 'The code is on your clipboard. Send it to the other players.'),
                             (False, 'Press Copy, then send the code to the other players.')):
            drawn, *shown = icons('hosting-direct', code_note=homecode.back_note(copied))
            texts = drawn.texts()
            self.clean(g)
            self.assertLess(texts.index(back), texts.index('K7QX-3FNA'))
            self.assertIn(says, texts)
            self.assertEqual(shown, [warnings, ticks + 1])
        self.assertNotIn(back, self.show(lua, g, state_of(preview('hosting-direct'), 9)).texts())

    def test_the_progress_view_follows_the_state(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state_of(preview('preparing-join-download')))
        self.clean(g)
        bar = drawn.of_type('statusbar')[0]
        current = g.props_of(bar.properties).current
        self.assertAlmostEqual(current(), 0.4)
        lua.execute("X4LAN_LOBBY.state.progress.done = 0.75")
        self.assertAlmostEqual(current(), 0.75)                     # the bar reads the state every frame
        lua.execute("X4LAN_LOBBY.state.progress = nil")
        self.assertTrue(0 <= current() <= 1)                         # nothing measured: smooth pulse
        g.clock = 96.6
        mid = current()
        g.clock = 97.2
        peak = current()
        g.clock = 97.8
        back = current()
        g.clock = 100
        self.assertTrue(0 < mid < peak <= 1.0 and back < peak)       # smooth ping-pong, no hard jump
        drawn = self.show(lua, g, state_of(preview('preparing-join-download'), 2))
        self.assertIn('Step 2 / 4', drawn.texts())
        ticks = [c for c in drawn.of_type('icon') if c.icon == 'widget_tick_01']
        waits = [c for c in drawn.of_type('icon') if c.icon == 'order_wait']
        self.assertEqual((len(ticks), len(waits)), (1, 1))           # Find the game done, Download active
        drawn.press('Cancel')
        drawn = self.show(lua, g, state_of(preview('loading'), 3))
        drawn.press('Leave')
        self.assertEqual(self.requests(g), ['CANCEL', 'CANCEL'])

    def test_the_load_countdown_goes_on_after_session(self):
        """4 Dec 2026 (live): the page counted "The game loads in N s" while 'loading', but on 'session' it runs the session's
        files and reads no state any more, so the line drawn last stood still until the load. The status line counts the
        last state's seconds (load_in) down by X4's clock, through 'session', to 0. 9 Dec: no
        long number: the launcher's line until the last three seconds, then 3, 2, 1. Synthetic: the widget fake."""
        files = """
        files = {}
        do local inner = loadfile
         function loadfile(path) if files[path] then return loadstring(files[path]) end return inner(path) end
        end
        """
        lua, g = self.start(extra=files)
        g.menu.submenuHandler('x4lan_lobby')
        state = './extensions/x4_lan_lab/lobby/state.lua'
        shown = ('Starting the game', 'Loading the game', '3', '2', '1')

        def status(drawn):   # the status line under the title, as X4 shows it this frame
            return next(t for t in drawn.texts() if t.startswith(shown))

        g.files[state] = launcher_lobby.state_text(
            2, 'loading', ['Starting the game: you are player 2 of 3.'], load_in=12, slot=2, network={'mode': 'relay'})
        for _ in range(25):   # a state read every 20 frames
            g.scripts.onUpdate()
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        self.assertEqual(status(drawn), 'Starting the game: you are player 2 of 3.')
        g.clock = 103.4
        self.assertEqual(status(drawn), 'Starting the game: you are player 2 of 3.')   # 8.6 s left: still no number
        self.assertFalse([t for t in drawn.texts() if 'loads in' in t])
        g.files['./extensions/x4_lan_lab/ui/config.lua'] = ('X4LAN_CONFIG = {enabled = false, slot = "p2", '
                                                            'lobby = {files = {}, session = true}}')
        frames = len(fake.lua_list(g.frames))
        g.files[state] = launcher_lobby.state_text(3, 'session', ['You are player 2 of 3.'], slot=2, arm_at=1796348767)
        for _ in range(25):   # a state read every 20 frames
            g.scripts.onUpdate()
        self.assertTrue([t for t in self.logs(g) if t.startswith('[X4LAN] LOBBY SESSION ')], self.logs(g))
        self.assertEqual(len(fake.lua_list(g.frames)), frames)             # 'session' draws nothing new...
        g.clock = 109.2
        self.assertEqual(status(drawn), '3')                               # ...and the line counts on: 2.8 s left
        g.clock = 110.2
        self.assertEqual(status(drawn), '2')
        g.clock = 111.2
        self.assertEqual(status(drawn), '1')
        g.clock = 140
        self.assertEqual(status(drawn), 'Loading the game...')
        # a start a few seconds ahead: 'session' is the first state with load_in (the 'loading' ones fell between reads)
        lua, g = self.start(extra=files)
        g.menu.submenuHandler('x4lan_lobby')
        g.files['./extensions/x4_lan_lab/ui/config.lua'] = ('X4LAN_CONFIG = {enabled = false, slot = "p2", '
                                                            'lobby = {files = {}, session = true}}')
        g.files[state] = launcher_lobby.state_text(2, 'session', ['You are player 2 of 3.'], slot=2, load_in=4.5)
        for _ in range(25):
            g.scripts.onUpdate()
        drawn = fake.Drawn(lua, g)
        self.assertEqual(g.X4LAN_LOBBY.native.load_countdown()(), 'Starting the game...')
        g.clock = g.clock + 2
        self.assertEqual(g.X4LAN_LOBBY.native.load_countdown()(), '3')
        # an older launcher's line with its number: the number goes, the count stays 3, 2, 1
        text = g.X4LAN_LOBBY.native.load_count_text
        self.assertEqual(text('The game loads in 28 s: you are player 2 of 3.', 28, 0), 'Starting the game: you are player 2 of 3.')
        self.assertEqual(text('The game loads in 28 s: you are player 2 of 3.', 28, 25.5), '3')
        self.assertEqual(text('The game loads in 28 s: you are player 2 of 3.', 28, 27.5), '1')
        # an older launcher's loading state (no load_in): its line as it came; 'session' without a loading state before
        lua, g = self.start(extra=files)
        g.menu.submenuHandler('x4lan_lobby')
        g.files[state] = launcher_lobby.state_text(2, 'loading', ['The game loads in 12 s: you are player 2 of 3.'])
        for _ in range(25):   # a state read every 20 frames
            g.scripts.onUpdate()
        drawn = fake.Drawn(lua, g)
        g.clock = 105
        self.assertIsNone(g.X4LAN_LOBBY.native.load_countdown())

    def test_errors_say_what_happened_and_go_back_or_try_again(self):
        lua, g = self.start()
        drawn = self.window(lua, g, state_of(preview('idle')))
        box = drawn.of_type('editbox')[0]
        box.handlers.onTextChanged(None, 'ZZZZ-ZZZZ')
        drawn.press('JOIN')
        g.menu.closeContextMenu()
        drawn = self.show(lua, g, state_of(preview('error'), 2))
        self.clean(g)
        title = next(c for c in drawn.cells() if c.type == 'text' and str(c.text).startswith('The lobby server'))
        self.assertEqual(g.props_of(title.properties).color.name, 'text_error')
        drawn.press('Try again')
        drawn.press('Back')
        self.assertEqual(self.requests(g), ['CLIP', 'JOINCODE|ZZZZ-ZZZZ', 'JOINCODE|ZZZZ-ZZZZ', 'CANCEL'])
        drawn = self.show(lua, g, "{stamp = 3, phase = 'error', lines = {'Something went wrong in the launcher:', "
                                  "'KeyError: 7', 'Cancel to go back.'}}")
        self.assertIn('KeyError: 7', drawn.texts())                  # an older launcher's line is shown as it came
        self.assertIn('Something went wrong in the launcher', drawn.texts())   # a title without its colon
        # nothing asked before: no Try again
        lua, g = self.start()
        drawn = self.show(lua, g, state_of(preview('error')))
        self.assertNotIn('Try again', drawn.buttons())

    def test_try_again_sends_the_launchers_own_failed_join(self):
        """Row 88 (9 Dec): the round after a Resync joins by itself (no request of the page); its failure had no Try again.
        The state's retry names it; a retry of another kind is not offered."""
        lua, g = self.start()
        state = launcher_lobby.state_text(4, 'error', ["The host's game is open, but its save did not arrive within 10 "
                                                       'minutes.', 'Cancel to go back.'], retry='JOINCODE|K7QX-3FNA')
        drawn = self.show(lua, g, state.removeprefix('return '))
        self.assertIn('Try again', drawn.buttons())
        drawn.press('Try again')
        self.assertEqual(self.requests(g), ['JOINCODE|K7QX-3FNA'])
        lua, g = self.start()
        state = launcher_lobby.state_text(4, 'error', ['Something failed.'], retry='CANCEL')
        drawn = self.show(lua, g, state.removeprefix('return '))
        self.assertNotIn('Try again', drawn.buttons())

    def test_a_mod_steam_refused_has_its_workshop_page(self):
        lua, g = self.start()
        get = {'items': [{'workshop': '5', 'name': 'A Mod', 'version': '1'}], 'text': 'Get them.'}
        drawn = self.show(lua, g, launcher_lobby.state_text(4, 'error', ['Not there.'], mods_get=get).removeprefix('return '))
        self.assertNotIn("Get this game's mods", drawn.buttons())   # one press for several mods: gone, Try again asks for each
        self.assertNotIn('Open its Workshop page', drawn.buttons())   # nothing was asked of Steam yet
        lua, g = self.start()
        get['page'] = 'A Mod'
        drawn = self.show(lua, g, launcher_lobby.state_text(5, 'error', ['Refused.'], mods_get=get).removeprefix('return '))
        drawn.press('Open its Workshop page')
        self.clean(g)
        self.assertEqual(self.requests(g), ['MODPAGE'])

    def test_no_helper_and_try_again(self):
        lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}")
        g.helper_state = None
        for _ in range(200):
            g.scripts.onUpdate()
        drawn = self.show(lua, g, 'X4LAN_LOBBY.state')
        self.clean(g)
        self.assertIn('The multiplayer helper is not running.', drawn.texts())
        g.helper_state = "return {stamp = 7, phase = 'idle', lines = {}}"
        drawn.press('Try again')
        self.assertEqual(g.X4LAN_LOBBY.state.phase, 'starting')
        for _ in range(80):
            g.scripts.onUpdate()
        self.assertEqual(g.X4LAN_LOBBY.state.phase, 'idle')

    def test_a_request_that_did_not_get_through_is_said_with_the_log(self):
        # #130: a HOST lost between the page and the helper left a Steam-started page waiting, with nothing logged
        lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}")
        g.helper_state = launcher_lobby.state_text(5, 'idle', ['Host a game.'], log=r'C:\Users\p\X4 Online\helper.log')
        for _ in range(45):
            g.scripts.onUpdate()
        lua.execute("dead.t4 = true")                                # no instance of t4 answers ('H' is 48)
        g.X4LAN_LOBBY.request('HOST|0|2|Spiel')
        g.scripts.onUpdate()
        g.menu.submenuHandler('x4lan_lobby')
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        texts = drawn.texts()
        self.assertIn("The mod's helper did not get the request (HOST)", texts)
        self.assertTrue(any(str(t).startswith('the helper stopped answering at 1 of 28: cannot open') for t in texts), texts)
        self.assertTrue(any('press Send report here' in str(t) for t in texts), texts)
        self.assertFalse(any('helper.log' in str(t) or 'send us' in str(t) for t in texts), texts)   # row 328: no log to send
        self.assertIn('Send report', drawn.buttons())
        self.assertTrue(any('REQUEST_UNSENT HOST: the helper stopped answering at 1 of 28' in t for t in self.logs(g)))
        self.assertIn('Try again', drawn.buttons())
        opens = len(g.pipes)
        drawn.press('Open log folder')                               # its own pipe name: no spelled request needed
        self.assertEqual(g.pipes[opens + 1], '\\\\.\\pipe\\x4mp-page-openlog')
        lua.execute("dead.t4 = nil")
        g.helper_state = launcher_lobby.state_text(6, 'idle', ['Host a game.'])
        for _ in range(45):                                          # the helper's next state replaces the notice
            g.scripts.onUpdate()
        self.assertEqual(g.X4LAN_LOBBY.state.phase, 'idle')

    def test_the_restart_notice_counts_down(self):
        lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}")
        g.helper_state = launcher_lobby.state_text(5, 'restart', ['X4 closes now.'], quit_after=4)
        for _ in range(45):
            g.scripts.onUpdate()
        g.menu.submenuHandler('x4lan_lobby')
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        current = g.props_of(drawn.of_type('statusbar')[0].properties).current
        self.assertAlmostEqual(current(), 1.0)
        g.clock = 102
        self.assertAlmostEqual(current(), 0.5)

    def test_the_restart_notice_counts_down_with_restart_now_and_cancel(self):
        lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}", extra='\nquits = 0\nfunction QuitGame() quits = quits + 1 end\n')
        row = dict(preview('restart-join'))
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        g.helper_state = launcher_lobby.state_text(5, 'restart', row['lines'], **fields)
        for _ in range(45):
            g.scripts.onUpdate()
        g.menu.submenuHandler('x4lan_lobby')
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        texts = drawn.texts()
        self.assertIn('X4 restarts to join the game', texts)
        self.assertIn(g.X4LAN_LOBBY.native.RESTART_PROFILE, texts)
        self.assertEqual(str(g.X4LAN_LOBBY.native.countdown_text()), 'X4 restarts in 5 s.')
        g.clock = 102.2
        self.assertEqual(str(g.X4LAN_LOBBY.native.countdown_text()), 'X4 restarts in 3 s.')
        drawn.press('Cancel')                                         # no restart: back to the page
        self.assertEqual(self.requests(g), ['CANCEL'])
        g.clock = 200
        for _ in range(10):
            g.scripts.onUpdate()
        self.assertEqual(g.quits, 0)
        self.assertIn('[X4LAN] LOBBY RESTART cancelled (the player): X4 stays', self.logs(g))
        # the next notice: Restart now quits at the next frame, before the countdown ends
        g.helper_state = launcher_lobby.state_text(7, 'restart', row['lines'], **fields)
        for _ in range(45):
            g.scripts.onUpdate()
        g.menu.submenuHandler('x4lan_lobby')
        drawn = fake.Drawn(lua, g)
        drawn.press('Restart now')
        g.scripts.onUpdate()
        self.assertEqual(g.quits, 1)
        self.assertIn('[X4LAN] LOBBY RESTART now (the player)', self.logs(g))

    def test_a_double_click_on_continue_never_cancels_it(self):
        """lobbyfix-1 (11 Dec, the owner's 'crash'): Continue clicked twice, the second click landing on the Cancel that took
        its place 0.4 s later. The press shows at once that it took (greyed out, 'Preparing...'), the same request again
        is not sent, and a Cancel within SECOND_CLICK_S of it is the same press: not sent; a later Cancel is."""
        lua, g = self.start(extra=MODULES, guard=True)
        saved = [{'id': '0123456789abcdef', 'name': 'Friday coop', 'save': 'Before the gate', 'kind': 'player',
                  'start': 'x4ep1_gamestart_fight', 'mode': 'coop', 'players': 2, 'date': '2026-12-01 21:40'}]
        idle = '(function() ' + launcher_lobby.state_text(1, 'browsing', ['Ready.'], saved_games=saved, games=[], lan=[]) + ' end)()'
        drawn = self.show(lua, g, idle, 'saved')
        self.clean(g)
        self.assertTrue(drawn.active('CONTINUE'))
        drawn.press('CONTINUE')
        drawn.press('CONTINUE')                       # the second click before the page was drawn again: not sent
        self.assertEqual(self.requests(g), ['CONTINUE|0|0123456789abcdef|Friday coop'])
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)    # drawn again at the next frame, before the launcher's state
        g.menu.submenuHandler('x4lan_lobby_host')     # that redraw, the same state: the press shows that it took
        drawn = fake.Drawn(lua, g)
        self.assertIn('Preparing...', drawn.buttons())
        self.assertNotIn('CONTINUE', drawn.buttons())
        self.assertFalse(drawn.active('Preparing...'))
        g.clock = 100.4                               # the launcher's state: the progress view, Cancel where Continue was
        drawn = self.show(lua, g, state_of(preview('preparing-host'), 2))
        drawn.press('Cancel')
        self.assertEqual(self.requests(g), ['CONTINUE|0|0123456789abcdef|Friday coop'])
        self.assertIn('[X4LAN] LOBBY SECOND_CLICK CANCEL not sent: 0.4 s after CONTINUE (the same press clicked twice)',
                      self.logs(g))
        g.clock = 102                                 # a Cancel meant as one: sent
        drawn.press('Cancel')
        self.assertEqual(self.requests(g)[-1], 'CANCEL')
        # back on the start view (the launcher's idle state): Continue is pressable again, and works
        g.clock = 104
        drawn = self.show(lua, g, idle.replace('stamp = 1', 'stamp = 3'), 'saved')
        self.assertTrue(drawn.active('CONTINUE'))
        drawn.press('CONTINUE')
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|0123456789abcdef|Friday coop')
        self.assertEqual(self.requests(g).count('CANCEL'), 1)

    def test_a_double_click_on_host_join_or_start_never_cancels_it(self):
        """lobbyfix-1: Host the game, Join and Start the game, each clicked twice: one request, and the Cancel or Leave the
        game that the next view draws in the same place is not pressed by the second click; the restart notice's Cancel
        (Steam-started X4) neither. The hold ends with the launcher's next state."""
        lua, g = self.start(extra=MODULES, guard=True)
        drawn = self.show(lua, g, state_of(preview('idle')), 'host')
        drawn.press('OPEN THE LOBBY')
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(len([r for r in self.requests(g) if r.startswith('HOST|')]), 1)
        g.clock = 100.5
        drawn = self.show(lua, g, state_of(preview('preparing-host'), 2))
        drawn.press('Cancel')
        self.assertNotIn('CANCEL', self.requests(g))
        # Join by code, clicked twice
        g.clock = 110
        drawn = self.window(lua, g, state_of(preview('idle'), 3))
        drawn.of_type('editbox')[0].handlers.onTextChanged(None, 'K7QX-3FNA')
        drawn.press('JOIN')
        drawn.press('JOIN')
        self.assertEqual(self.requests(g).count('JOINCODE|K7QX-3FNA'), 1)
        g.clock = 110.6
        g.menu.closeContextMenu()
        drawn = self.show(lua, g, state_of(preview('joining'), 4))
        drawn.press('Cancel')
        self.assertNotIn('CANCEL', self.requests(g))
        # the host's Start: the loading view's Leave sits where Start the game was
        g.clock = 120
        drawn = self.show(lua, g, state_of(preview('hosting-firewall-ready'), 5))
        drawn.press('Start the game')
        g.clock = 120.7
        drawn = self.show(lua, g, state_of(preview('loading'), 6))
        drawn.press('Leave')
        self.assertEqual(self.requests(g).count('START'), 1)
        self.assertNotIn('CANCEL', self.requests(g))
        g.clock = 123                                   # a Leave meant as one: sent
        drawn.press('Leave')
        self.assertEqual(self.requests(g)[-1], 'CANCEL')

    def test_a_double_click_never_cancels_the_restart_notice(self):
        """lobbyfix-1: the Steam-started X4's notice after a Host (Restart now, Cancel where Host was): a Cancel within
        SECOND_CLICK_S of the Host is the same press; X4 restarts as asked."""
        lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}", extra='\nquits = 0\nfunction QuitGame() quits = quits + 1 end\n',
                            guard=True)
        g.X4LAN_LOBBY.request('HOST|0|2|X4 game')
        row = dict(preview('restart-host'))
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        g.helper_state = launcher_lobby.state_text(5, 'restart', row['lines'], **fields)
        for _ in range(45):
            g.scripts.onUpdate()
        g.menu.submenuHandler('x4lan_lobby')
        drawn = fake.Drawn(lua, g)
        g.clock = 101
        drawn.press('Cancel')
        self.assertNotIn('CANCEL', self.requests(g))
        self.assertNotIn('[X4LAN] LOBBY RESTART cancelled (the player): X4 stays', self.logs(g))
        g.clock = 200
        for _ in range(10):
            g.scripts.onUpdate()
        self.assertEqual(g.quits, 1)                    # the countdown ran out: X4 restarts as the Host asked

    def test_the_rows_of_a_restart_notice_have_restart_now_and_cancel(self):
        lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}", extra='\nquits = 0\nfunction QuitGame() quits = quits + 1 end\n')
        row = dict(preview('restart-host'))
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        g.helper_state = launcher_lobby.state_text(5, 'restart', row['lines'], **fields)
        for _ in range(45):
            g.scripts.onUpdate()
        lua.execute('X4LAN_LOBBY.native_off = true')                    # the rows X4's options menu can always draw
        g.menu.submenuHandler('x4lan_lobby')
        ids = [r.id for r in fake.lua_list(g.drawn)]
        self.assertIn('x4lan_lobby_restartnow', ids)
        self.assertIn('x4lan_lobby_cancel', ids)

    def test_the_ended_page_says_back_to_the_page_restarts_x4(self):
        lua, g = self.start()
        self.assertIn('restarts X4 in its multiplayer profile', str(lua.eval('X4LAN_MP_UI').END_RESTART))

    def test_the_start_choice_of_a_drop_in_join(self):
        lua, g = self.start(extra=MODULES)
        state = dict(preview('choosing'))
        state['choices'] = [dict(c, gamestart='x4ep1_gamestart_fight') if c['index'] == 1 else c for c in state['choices']]
        drawn = self.show(lua, g, state_of(state))
        self.clean(g)
        head = drawn.tables[0]
        ids = [r.rowdata.id for r in fake.lua_list(head.rows) if r.rowdata and lua.eval('type')(r.rowdata) == 'table']
        self.assertEqual(ids[:3], ['x4lan_lobby_choice0', 'x4lan_lobby_choice1', 'x4lan_lobby_choice2'])
        starts = [c for c in drawn.cells(1) if c.type == 'button' and c.label == 'Start here']
        starts[2].handlers.onClick()
        starts[0].handlers.onClick()
        drawn.press('Cancel')
        self.assertEqual(self.requests(g), ['JOINSTART|2', 'JOINSTART|0', 'CANCEL'])
        # the selected start beside the list (X4 puts the selected row's data into menu.selectedOption)
        picture = next(c for c in drawn.cells(2) if c.type == 'icon')
        fight = next(r for r in fake.lua_list(head.rows) if r.rowdata and lua.eval('type')(r.rowdata) == 'table'
                     and r.rowdata.id == 'x4lan_lobby_choice1')
        g.menu.selectedOption = fight.rowdata
        self.assertEqual(picture.icon(), 'gamestart_fight')
        lua.execute("X4LAN_LOBBY.state.phase = 'session'")
        starts[1].handlers.onClick()                                  # not choosing any more: nothing sent
        self.assertEqual(len(self.requests(g)), 3)

    def test_a_menu_without_the_frame_gets_the_rows_and_a_failing_view_falls_back(self):
        lua, g = self.start()
        lua.execute('menu.createOptionsFrame = function() menu.optionsFrame = nil return new_frame(800) end')
        lua.execute("X4LAN_LOBBY.state = {stamp = 1, phase = 'idle', lines = {}}")
        g.menu.submenuHandler('x4lan_lobby')
        self.assertIn('x4lan_lobby_host', [r.id for r in fake.lua_list(g.drawn)])   # the rows of before
        lua, g = self.start()
        lua.execute("X4LAN_LOBBY.native.start_view = function() error('a view that fails') end")
        lua.execute("X4LAN_LOBBY.state = {stamp = 1, phase = 'idle', lines = {}}")
        g.menu.submenuHandler('x4lan_lobby')
        self.assertEqual(sum('DRAW_FALLBACK' in t for t in self.logs(g)), 1)
        g.scripts.onUpdate()                                          # the next frame: drawn again, with the rows
        self.assertIn('x4lan_lobby_host', [r.id for r in fake.lua_list(g.drawn)])

    def test_the_views_send_through_the_helpers_pipes(self):
        lua, g = self.start("{netplay = true, pipe = 'x4mp-page'}", extra=MODULES)
        g.helper_state = state_of(preview('idle-host-starts')).replace('(function() ', '').replace(' end)()', '')
        for _ in range(45):
            g.scripts.onUpdate()
        g.menu.submenuHandler('x4lan_lobby_host')
        drawn = fake.Drawn(lua, g)
        self.clean(g)
        drawn.press('OPEN THE LOBBY')
        self.assertEqual(fake.lua_list(g.helper_requests)[-1], 'HOST|0|2|X4 game|x4ep1_gamestart_fight')


PROBE = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
MP_BLOCK = PROBE[PROBE.index('-- In-session multiplayer menu'):PROBE.index("SetScript('onUpdate',function()",
                                                                          PROBE.index('-- In-session multiplayer menu'))]
SESSION = r"""
logs, stops, active, requests, files = {}, 0, 1, {}, {}
clock = 100
function getElapsedTime() return clock end
function DebugError(text) requests[#requests + 1] = text end
function log(text) logs[#logs + 1] = text end
ticklog = {save_clock = function(tick) return tick end}   -- the probe's session clock, at a fixed rate
gate = {poll = function() return {active = active, issued = 1830} end, stop = function() stops = stops + 1 active = 0 return true end}
clients = 3
function loadfile(path)
  if not files[path] then return nil, 'cannot open ' .. path end
  return loadstring(files[path])
end
drawn = {}
config = {optionDefinitions = {main = {{id = 'continue'}, {id = 'settings'}},
  multiplayer = {name = 'Multiplayer', {id = 'multiplayer_server'}, {id = 'lobby'}}}}
"""


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class SessionPage(unittest.TestCase):
    """The probe's in-session page (native_gate_probe.lua mp_menu) through the lobby's X4LAN_MP_UI."""

    def page(self, slot=1, setup='', syncview=False, **state):
        """The page of player `slot` as the probe draws it, with this lobby state; setup: Lua before the probe's block."""
        lua = LuaRuntime()
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
        lua.execute(LOBBY)   # the session's ui files: the lobby file first, which defines X4LAN_MP_UI
        if syncview:
            lua.execute((ROOT / 'tools/dev/native_gate_syncview.lua').read_text(encoding='utf-8'))
        g = lua.globals()
        g.files['./extensions/x4_lan_lab/lobby/state.lua'] = launcher_lobby.state_text(
            7, 'session', [], **{'code': 'K7QX-3FNA', 'network': {'mode': 'direct', 'ping_ms': 40}, **state})
        lua.execute("cfg = {slot = 'p%d', native_gate_tick_hz = 30, native_gate_relay_host = '203.0.113.77', host = '127.0.0.1', "
                    "port = 47000, lobby = {files = {}, session = true}}" % slot)
        lua.execute(setup)
        install, tick = lua.execute(MP_BLOCK + '\nreturn mp_menu.install,mp_menu.tick')
        install()
        g.menu.submenuHandler('x4lan_mp')
        return lua, g, self.again(lua, g), tick

    def again(self, lua, g):
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        self.assertFalse([t for t in fake.lua_list(g.logs) if 'FALLBACK' in t or 'DRAW_ERROR' in t])
        return drawn

    PLAYERS = [{'slot': 1, 'name': 'Ana', 'ready': True, 'host': True}, {'slot': 2, 'name': 'Bravo', 'ready': True},
               {'slot': 3, 'name': 'Cleo', 'ready': True}]

    def test_only_what_one_needs_while_playing_is_on_the_page(self):
        """The owner, 1 Jan 2027, 6:56 to 7:02 PM: no Open chat, no Save game, no Autosave, no SETA, no Resync in a game in
        sync, no number of the sync view, no place a player is in."""
        for slot, host in ((1, True), (3, False)):
            _lua, g, drawn, _tick = self.page(slot, "X4LAN_RESYNC_UI = {state = function() return {} end, start = function() return true end}; "
                                              "X4LAN_RESTART_UI = nil", syncview=False, players=self.PLAYERS)
            self.assertEqual(fake.lua_list(g.drawn), [])   # no stock rows: the parts drew the page
            texts, buttons = drawn.texts(), [b for b in drawn.buttons() if b != 'None']   # (X4's own back arrow)
            for text in ('In sync', 'Join code', 'K7QX-3FNA', 'Players', '3 of 3', 'Bravo'):
                self.assertIn(text, texts)
            self.assertIn('Ana   (Host, you)' if host else 'Ana   (Host)', texts)
            self.assertIn('Cleo' if host else 'Cleo   (You)', texts)
            self.assertEqual(set(buttons), {'Copy', 'LEAVE', 'Send report', 'Advanced stats'} | ({'Remove', 'Restart from the last save'} if host else set()))
            for gone in ('chat', 'Autosave', 'SETA', 'Resync', 'Step', 'digest', 'Connection', '40 ms', 'Playing for'):
                self.assertFalse([t for t in texts + buttons if gone in t], gone)
            self.assertFalse([t for t in texts + drawn.tips() if '127.0.0.1' in t or '203.0.113' in t or '47000' in t])

    def test_the_line_on_top_and_its_one_button(self):
        """Out of sync alone it has a button; a server without a player gives it to everybody (/resync there)."""
        ui = ("rstate = %s; started, cancelled, offered, typed = 0, 0, 0, 0; X4LAN_RESYNC_UI = {state = function() return rstate end, "
              "start = function() started = started + 1 return true end, cancel = function() cancelled = cancelled + 1 return true end, "
              "offer = function() offered = offered + 1 return true end}; "
              "X4LAN_CHAT = {resync = function() typed = typed + 1 end}; "
              "X4LAN_SYNCVIEW = {out_first = 1830 - 48 * 30, lines = function() return {} end, read = function() return {} end}; ")
        five = "{flagged = true, by_itself = 5}"
        lua, g, drawn, _ = self.page(1, ui % five)
        self.assertIn('Out of sync. Resyncs by itself in 4:12', drawn.texts())   # 48 s since the first unlike step
        drawn.press('Resync now')
        self.assertEqual(g.started, 1)
        _lua, _g, drawn, _ = self.page(3, ui % five)
        self.assertIn('Out of sync. Resyncs by itself in 4:12', drawn.texts())
        self.assertNotIn('Resync now', drawn.buttons())
        _lua, _g, drawn, _ = self.page(3, ui % "{flagged = true}" + "cfg.native_gate_resync_by_itself = false; ")
        self.assertIn('Out of sync. Only the host can resync.', drawn.texts())
        _lua, g, drawn, _ = self.page(3, ui % "{flagged = true, by_itself = 5, server = true}" + "cfg.native_gate_server_slot = 1; ")
        drawn.press('Resync now')
        self.assertEqual((g.started, g.typed), (0, 1))
        why = 'Workshop mod mismatch: Player 2 has 1 extra Workshop mod (ws_1) that Player 1 does not have'
        for slot in (1, 3):   # why it parted stands on the page, not on Advanced stats alone
            _lua, _g, drawn, _ = self.page(slot, ui % five, mod_mismatch=why)
            self.assertIn(why, drawn.texts())
        running = "{flagged = true, running = true, phase = 'saving', offer = {label = 'autosave', tick = 1800}}"
        _lua, g, drawn, _ = self.page(1, ui % running)
        self.assertIn("Resync: every player's PC saves the game...", drawn.texts())
        self.assertIn("Or restart from the last save ('autosave'): play since then is lost.", drawn.texts())
        drawn.press('Take that save')
        drawn.press('Cancel')
        self.assertEqual((g.started, g.cancelled, g.offered), (0, 1, 1))
        _lua, _g, drawn, _ = self.page(2, ui % running)
        self.assertFalse({'Take that save', 'Cancel', 'Resync now'} & set(drawn.buttons()))
        for long, shown in ((94, False), (96, True)):
            _lua, _g, drawn, _ = self.page(1, ui % ("{long = %d}" % long))
            self.assertEqual("A long game: 96 % of X4's object numbers are used. Resync at a quiet moment." in drawn.texts(), shown)
            self.assertEqual('Resync now' in drawn.buttons(), shown)

    def test_the_button_comes_and_goes_while_the_page_is_open(self):
        lua, g, drawn, tick = self.page(1, "rstate = {}; X4LAN_RESYNC_UI = {state = function() return rstate end, start = function() return true end}")
        self.assertNotIn('Resync now', drawn.buttons())
        lua.execute('rstate = {flagged = true}')
        for _ in range(16):
            tick()
        self.assertIn('Resync now', self.again(lua, g).buttons())
        lua.execute('rstate = {}')
        for _ in range(16):
            tick()
        drawn = self.again(lua, g)
        self.assertNotIn('Resync now', drawn.buttons())
        self.assertIn('In sync', drawn.texts())

    def test_the_keyboard_begins_at_nothing_that_changes_the_game(self):
        ui = ("X4LAN_RESYNC_UI = {state = function() return {flagged = true, by_itself = 5} end, start = function() end, cancel = function() end}; "
              "X4LAN_SYNCVIEW = {out_first = 1830, lines = function() return {} end, read = function() return {} end}; ")
        _lua, g, drawn, _ = self.page(1, ui, players=self.PLAYERS)
        self.assertIn('Resync now', drawn.buttons())
        def chosen():
            table, = [t for t in fake.lua_list(g.menu.optionsFrame.tables) if t.properties.defaultInteractiveObject]
            return table.rows[table.selected].rowdata.id
        self.assertEqual(chosen(), 'x4lan_mp_copy')
        drawn.press('Advanced stats')
        self.assertEqual(chosen(), 'x4lan_mp_back')   # (nothing else to press there in this game)

    def test_who_waits_at_the_door_stands_on_top(self):
        room = {'friends': [{'slot': 3, 'name': 'Tom', 'ready': True, 'ask': True}, {'slot': 4, 'name': 'Eva', 'ready': True}], 'left': 45}
        _lua, g, drawn, _ = self.page(1, players=self.PLAYERS[:2], room=room)
        texts = drawn.texts()
        self.assertLess(texts.index('Tom waits at the door'), texts.index('Ana   (Host, you)'))
        self.assertIn('Hotjoin: the game reloads for everybody in 45 s.', texts)
        drawn.press('LET IN')
        drawn.press('Let them in now')
        self.assertEqual([r for r in fake.lua_list(g.requests) if 'LETIN' in r], ['[X4LAN] LOBBY REQUEST LETIN|3', '[X4LAN] LOBBY REQUEST LETIN'])
        _lua, _g, drawn, _ = self.page(2, players=self.PLAYERS[:2], room=room)
        self.assertIn('Tom waits at the door', drawn.texts())
        self.assertFalse({'LET IN', 'Let them in now'} & set(drawn.buttons()))
        _lua, _g, drawn, _ = self.page(1, players=self.PLAYERS[:2], room={'friends': room['friends'], 'no': True})
        self.assertTrue([t for t in drawn.texts() if t.startswith('This game makes no saves while it runs')])
        self.assertNotIn('LET IN', drawn.buttons())

    TRANSFER = ("money = 1250000; function GetPlayerMoney() return money end; sent = {}; X4LAN_TRANSFER = {stations = true, "
                "own_companies = function() return %s end, receivers = function() return {{slot = 1, name = 'Ana'}, {slot = 3, name = 'Cleo'}} end, "
                "company_name = function(k) return ({'Ana Logistics', 'Bravo Trading', 'Cleo and Sons'})[k] end, "
                "give_money = function(k, credits) sent[#sent + 1] = k .. ':' .. string.format('%%d', credits) return true end}")

    def test_send_credits_is_one_line_and_one_press(self):
        """The owner, 6:57 PM: "just have a send credits with a dropdown to select the player"."""
        lua, g, drawn, _ = self.page(2, self.TRANSFER % 'true', players=self.PLAYERS)
        self.assertIn('Ana Logistics', drawn.texts())   # each player's company stands in their row
        self.assertIn('You have 1,250,000 Cr', drawn.texts())
        box, = drawn.of_type('dropdown')
        self.assertEqual([o.text for o in box.options.values()], ['Ana  (Ana Logistics)', 'Cleo  (Cleo and Sons)'])
        self.assertEqual(g.props_of(box.properties).startOption, '1')
        amount, = drawn.of_type('editbox')
        for typed, good in (('', False), ('0', False), ('1.5', False), ('12,34', False), ('1250001', False), ('1,250,000', True), ('50.000', True)):
            amount.handlers.onTextChanged(None, typed)
            self.assertEqual(drawn.active('SEND'), good, typed)
            if not good:
                drawn.press('SEND')
        self.assertEqual(fake.lua_list(g.sent), [])
        box.handlers.onDropDownConfirmed(None, '3')
        drawn.press('SEND')
        self.again(lua, g)
        self.assertEqual(fake.lua_list(g.sent), ['3:50000'])
        amount.handlers.onTextChanged(None, '50.000')
        drawn.press('SEND')   # the same press clicked twice
        self.assertEqual(fake.lua_list(g.sent), ['3:50000'])
        lua.execute("X4LAN_TRANSFER.said = {at = clock, good = true, text = 'Sent 50,000 Cr to Cleo'}")
        self.assertIn('Sent 50,000 Cr to Cleo', self.again(lua, g).texts())
        g.clock = g.clock + 11
        self.assertIn('You have 1,250,000 Cr', self.again(lua, g).texts())
        # one shared company: the money is everybody's already
        _lua, _g, drawn, _ = self.page(2, self.TRANSFER % 'false', players=self.PLAYERS)
        self.assertNotIn('Send credits', drawn.texts())
        self.assertNotIn('SEND', drawn.buttons())

    def test_advanced_stats_has_every_number_and_x4s_back_returns(self):
        setup = ("gate.sync_view = function() return 'age_ms=300 count=4 refused=0 view=600|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4' end; "
                 "X4LAN_SYNCVIEW.start{cfg = cfg, gate = gate, slot = 2, clients = 2, release = \"Silver's Multiplayer Mod 0.30.0\"}; "
                 "X4LAN_RESYNC_UI = {state = function() return {long = 60, long_left = '9 hours'} end}; "
                 "function CopyToClipboard(text) clip = text end")
        paths = [{'pair': '2-3', 'way': 'direct'}, {'pair': '3-4', 'way': 'via host'}, {'pair': '2-x', 'way': 'direct'}]
        lua, g, drawn, _ = self.page(2, setup, syncview=True, players=self.PLAYERS, p2p_paths=paths)
        sv = g.X4LAN_SYNCVIEW

        def box():   # the lines of the box on the screen
            return [str(row.text) for row in fake.lua_list(sv.lines(sv.read()))]
        drawn.press('Advanced stats')
        drawn = self.again(lua, g)
        texts = drawn.texts()
        for text in ('Advanced stats', '1:3fa9c1d2  2:3fa9c1d2', 'window k 2   input delay 4 steps   direct', 'Direct connection   40 ms',
                     'players 2 and 3: direct', 'players 3 and 4: via host', '1:01', '60 % used, 9 hours left at this pace'):
            self.assertIn(text, texts)
        self.assertTrue([t for t in texts if t.startswith('IN SYNC')])
        # the box on the screen, and the address: hidden until Show, never in the box nor in the text for a report
        drawn.press('Off')
        self.assertTrue(sv.on)
        everything = texts + drawn.tips() + list(drawn.buttons()) + box()
        self.assertFalse([t for t in everything if '203.0.113' in t or '47000' in t])
        drawn.press('Show')
        drawn = self.again(lua, g)
        self.assertIn('203.0.113.77:47000', drawn.texts())
        drawn.press('Copy all')
        self.assertIn('1:3fa9c1d2', g.clip)
        for private in ('203.0.113', '47000', 'K7QX', 'Ana', 'Bravo'):
            self.assertNotIn(private, g.clip)
        self.assertFalse([t for t in box() if '203.0.113' in t])
        drawn.press('Hide')
        self.assertNotIn('203.0.113.77:47000', self.again(lua, g).texts())
        self.again(lua, g).press('Back')
        self.assertIn('Players', self.again(lua, g).texts())
        self.assertEqual(g.menu.currentOption, 'x4lan_mp')

    MAP_GATE = ("calls = 0; X4LAN_UI_REPLAY_CORE = {PLAYER_PALETTE = {{r = 190, g = 245, b = 0}, {r = 165, g = 85, b = 235}}}; "
                "gate.path_parallel_status = function(what, first) if what ~= 'map' then return '' end calls = calls + 1 "
                "return first == 0 and split or 'known=' .. tostring(split):match('known=(%d+)') .. ' first=' .. first end; "
                "gate.sync_view = function() return 'age_ms=300 count=4 refused=0 view=600|0|-|0|1:aa,2:aa|1:38,2:41|2|4|1:0,2:0|30:1:c||1:36,2:40|1:11,2:19' end; "
                "function ConvertStringToLuaID(text) return tonumber(text) end; "
                "function GetComponentData(id, what) return what == 'name' and ({[1] = 'Argon Prime', [2] = 'The Void', [3] = 'Hatikvah'})[id] or nil end; "
                "places = {[11] = {0, 0}, [12] = {100, 0}, [13] = {300, 0}}; "
                "C = {GetContextByClass = function(id, class) return class == 'galaxy' and 99 or ({11, 12, 13, 13})[tonumber(id)] end, "
                "GetPositionalOffset = function(id, space) if space == 99 then return {x = places[tonumber(id)][1], z = places[tonumber(id)][2]} end "
                "return {x = tonumber(id) == 4 and 5 or -5, z = 0} end, IsKnownToPlayer = function(id) return tonumber(id) ~= 2 end}; "
                "X4LAN_SYNCVIEW.ffi = {C = C, cdef = function() end}; X4LAN_SYNCVIEW.declared = true; X4LAN_SYNCVIEW.in_game = function() return true end; "
                "X4LAN_SYNCVIEW.start{cfg = cfg, gate = gate, slot = 2, clients = 2}; ")

    def test_a_code_for_the_home_alone_says_so(self):
        """The owner, 1 Jan 2027: no answer from the lobby server, a code with the host's own network address, and a friend
        elsewhere who cannot use it. The launcher's sentence (code_note), or the address in the code where it sends none."""
        def code(address):
            return 'X4MP-%s-47000-%s' % (address, '0123456789abcdef' * 2)
        own = 'This code only works in your home network. A friend somewhere else cannot use it.'
        said = {'text': 'Only at home.', 'home': True}
        for address, home in (('192.168.1.20', True), ('10.0.0.5', True), ('172.16.3.4', True), ('172.32.3.4', False), ('203.0.113.7', False)):
            for sent, shown in (({}, own if home else None), ({'code_note': False}, None), ({'code_note': said}, 'Only at home.'),
                                ({'code_note': {'text': 'Our lobby server answers again.', 'home': False}}, None)):
                with self.subTest(address=address, sent=sent):
                    _lua, _g, drawn, _ = self.page(1, code=code(address), invite=code(address), players=self.PLAYERS[:1], **sent)
                    notes = [t for t in drawn.texts() if t in (own, 'Only at home.') or 'answers again' in t]
                    self.assertEqual(notes, [shown] if shown else [])
                    self.assertFalse([t for t in drawn.texts() if address in t])   # never on the screen
        _lua, _g, drawn, _ = self.page(1, players=self.PLAYERS[:1])   # a join code of the lobby server
        self.assertNotIn(own, drawn.texts())

    def test_who_works_out_what(self):
        """The sectors in the colour of the player whose PC works them out, and each player's bubble (gate 'map', v3-sectors)."""
        split = "split = 'known=5 first=0 1/1/0/30/9/1/1 2/0/0/900/9/3/0 3/2/1/1800/9/2/2 4/2/0/0/9/2/0 0/0/0/0/0/0/0'; "
        lua, g, drawn, tick = self.page(2, split + self.MAP_GATE, syncview=True, players=self.PLAYERS[:2])
        drawn.press('Advanced stats')
        self.assertEqual(g.calls, 0)   # nobody looks at the map: nothing is asked
        self.again(lua, g).press('Open the map')
        drawn = self.again(lua, g)
        graph, = drawn.of_type('graph')
        records = list(graph.records.values())
        points = {r.p.markercolor.r: sorted(round(float(d.x), 2) for d in r.data.values()) for r in records if r.p.markertype == 'square'}
        # player 1's lime, player 2's violet, white for every PC; the two sectors of one cluster close together; the unknown one left out
        self.assertEqual(points, {95: [0.0], 82: [273.0, 327.0], 116: [100.0]})
        tips = [str(d.tip) for r in records for d in r.data.values() if d.tip]
        self.assertIn("Argon Prime: Ana's PC works it out, for 1 minute", tips)
        self.assertIn('A sector you have not found: Every PC works it out', tips)
        self.assertIn("Hatikvah: Bravo's PC works it out, being handed over", tips)
        lines = [r for r in records if r.p.linetype]
        self.assertEqual([r.p.linecolor.r for r in lines], [190, 165])
        for line in lines:   # closed, and round every sector of the bubble
            points = [(float(d.x), float(d.y)) for d in line.data.values()]
            self.assertEqual(points[0], points[-1])
        self.assertLess(min(float(d.x) for d in lines[0].data.values()), 0)
        self.assertGreater(max(float(d.x) for d in lines[0].data.values()), 100)
        texts = drawn.texts()
        for text in ('Who works out what', 'Ana', 'Bravo', '1 sectors', '2 sectors', 'in Argon Prime', 'in Hatikvah', '11 ms', '19 ms', 'Every PC'):
            self.assertIn(text, texts)
        # the same split: not drawn again; another one: within a second or two
        def steps(n):
            for _ in range(n):
                g.clock = g.clock + 0.02
                tick()
        before, asked = g.menu.refreshes, g.calls
        steps(120)
        self.assertEqual(g.menu.refreshes, before)
        self.assertLessEqual(g.calls - asked, 3)   # once a second at the most
        lua.execute("split = split:gsub('1/1/0/30/9/1/1', '1/2/0/30/9/1/1')")
        steps(120)
        self.assertEqual(g.menu.refreshes, before + 1)
        # no sharing, and the first steps of a round: a sentence instead of the map
        for text, said in (('', 'Dynamic sectors are off in this game'), ('known=2 first=0 1/0/0/0/9/0/0 2/0/0/0/9/0/0', 'Every PC works out every sector just now')):
            lua, g, drawn, _ = self.page(2, "split = '%s'; " % text + self.MAP_GATE, syncview=True, players=self.PLAYERS[:2])
            drawn.press('Advanced stats')
            self.again(lua, g).press('Open the map')
            drawn = self.again(lua, g)
            self.assertFalse(drawn.of_type('graph'))
            self.assertTrue([t for t in drawn.texts() if t.startswith(said)], drawn.texts())

    def test_the_map_keeps_to_x4s_200_points(self):
        """X4 draws 200 points a graph and leaves out whole records beyond them (a real X4, 1 Jan 2027: two bubbles of four
        missing). Every sector, every bubble and every mark is in it, for 2 to 8 players; a larger galaxy says what is not."""
        lua, g, _drawn, _ = self.page(2)
        ui = g.X4LAN_MP_UI
        count = lua.eval('''function(n, players, width)
          local sectors = {}
          for i = 1, n do sectors[i] = {x = (i - 1) % 16, y = math.floor((i - 1) / 16), slot = i % (players + 1), near = 0, here = 0, name = 'S' .. i} end
          for slot = 1, players do
            local at = slot * 7
            sectors[at].here = sectors[at].here + 2 ^ (slot - 1)
            for _, i in ipairs({at - 1, at, at + 1, at + 16}) do sectors[i].near = sectors[i].near + 2 ^ (slot - 1) end
          end
          local graph = {records = {}}
          function graph:setXAxis() end
          function graph:setYAxis() end
          function graph:addDataRecord(p)
            local record = {p = p, data = {}}
            function record:addData(x, y) self.data[#self.data + 1] = {x = x, y = y} return self end
            self.records[#self.records + 1] = record
            return record
          end
          local row = {{createGraph = function() return graph end}}
          local _, out = X4LAN_MP_UI.map_graph(row, {clients = players}, {sectors = sectors, spacing = 1, step = 0, hz = 30}, 800, 600)
          local points, squares, lines, marks, cut = 0, 0, 0, 0, 0
          for _, r in ipairs(graph.records) do
            points = points + #r.data
            if r.p.linetype then
              lines = lines + 1
              local a = r.data[1]
              for k = 2, #r.data do   -- every sector of a bubble lies on the same side of every side of it
                local b = r.data[k]
                for _, s in ipairs(sectors) do
                  if X4LAN_MP_UI.slot_bit(s.near, lines) and (b.x - a.x) * (s.y - a.y) - (b.y - a.y) * (s.x - a.x) < 0 then cut = cut + 1 end
                end
                a = b
              end
            elseif r.p.markertype == 'diamond' then marks = marks + 1
            else squares = squares + #r.data end
          end
          return points, squares, lines, marks, out, cut
        end''')
        self.assertEqual(ui.MAP_POINTS, 200)
        for players in range(1, 9):
            points, squares, lines, marks, out, cut = count(152, players)
            with self.subTest(players=players):
                self.assertLessEqual(points, 200)
                self.assertEqual((squares, lines, out, cut), (152, players, 0, 0))
                self.assertIn(marks, (players, 2 * players))
        points, squares, lines, marks, out, cut = count(220, 8)   # a galaxy of mods
        self.assertLessEqual(points, 200)
        self.assertEqual((squares, lines, marks, out, cut), (152, 8, 8, 68, 0))

    def test_send_report_is_a_page_of_its_own(self):
        lua, g, drawn, _ = self.page(2, players=self.PLAYERS, report_all={'on': True, 'left': []})
        drawn.press('Send report')
        drawn = self.again(lua, g)
        self.assertEqual(g.menu.currentOption, 'x4lan_mp_report')
        note = next(b for b in drawn.of_type('editbox') if g.props_of(b.properties).defaultText == 'What happened? (optional)')
        note.handlers.onTextChanged(None, 'it froze')
        drawn.press('Send report')
        self.assertIn('[X4LAN] LOBBY REQUEST REPORT|0|session|it froze', fake.lua_list(g.requests))
        self.assertIn('Send logs and problem reports', drawn.texts())

    def test_the_host_removes_a_player_in_the_game(self):
        """Item 17 (7 Dec): Remove beside each other player on the host's in-game page (KICK|<slot> to the launcher)."""
        for slot, buttons in ((1, True), (2, False)):
            lua = LuaRuntime()
            lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
            lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
            lua.execute(LOBBY)
            g = lua.globals()
            g.files['./extensions/x4_lan_lab/lobby/state.lua'] = launcher_lobby.state_text(
                7, 'session', ['You are player 1 of 3.'], code='K7QX-3FNA', network={'mode': 'direct', 'ping_ms': 40},
                players=[{'slot': 1, 'ready': True, 'host': True}, {'slot': 2, 'ready': True}, {'slot': 3, 'ready': True}])
            lua.execute("cfg = {slot = 'p%d', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {files = {}, session = true}}" % slot)
            install = lua.execute(MP_BLOCK + '\nreturn mp_menu.install')
            install()
            g.menu.submenuHandler('x4lan_mp')
            drawn = fake.Drawn(lua, g)
            self.assertEqual(fake.lua_list(g.widget_errors), [])
            self.assertEqual('Remove' in drawn.buttons(), buttons)   # beside players 2 and 3 on the host's page
            if not buttons:
                continue
            drawn.press('Remove')
            drawn = fake.Drawn(lua, g)
            self.assertIn('Sure?', drawn.buttons())
            g.clock = g.clock + 1   # not the same press clicked twice
            drawn.press('Sure?')
            requests = [r for r in fake.lua_list(g.requests) if r.startswith('[X4LAN] LOBBY REQUEST')]
            self.assertEqual(requests, ['[X4LAN] LOBBY REQUEST KICK|3'])   # (the fake presses the last Remove: player 3's)

    def test_copy_leave_and_the_ended_view(self):
        lua, g, drawn, tick = self.page(2, network={'mode': 'relay', 'ping_ms': 81.6}, players=self.PLAYERS[:2])
        drawn.press('Copy')
        self.assertIn('Copied', drawn.buttons())
        drawn.press('LEAVE')                         # asks first
        drawn = fake.Drawn(lua, g)
        self.assertIn('Leave? The others play on without you; this game pauses.', drawn.texts())
        drawn.press('STAY')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(g.stops, 0)
        drawn.press('LEAVE')
        fake.Drawn(lua, g).press('LEAVE')
        self.assertEqual(g.stops, 0)   # not in the click: the probe's own next step stops the gate
        tick()
        self.assertEqual(g.stops, 1)
        requests = fake.lua_list(g.requests)
        self.assertEqual([r for r in requests if r.startswith('[X4LAN] LOBBY REQUEST')],
                         ['[X4LAN] LOBBY REQUEST COPY', '[X4LAN] LOBBY REQUEST LEAVE'])
        # the session's end: the ended view, in plain words, with the ways out
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        texts = drawn.texts()
        for text in ('You left the multiplayer session.', 'The other players play on without you.',
                     'The game is paused: this world cannot go on without the other players.'):
            self.assertIn(text, texts)
        self.assertNotIn('LEAVE', drawn.buttons())
        self.assertEqual([b for b in drawn.buttons() if b in ('Back to the Multiplayer page', 'Quit X4')],
                         ['Back to the Multiplayer page', 'Quit X4'])
        self.assertTrue([r for r in fake.lua_list(g.logs) if r.startswith('SESSION_ENDED slot=p2 cause=left reason=1 ')])
        lua.execute('quits = 0; function QuitGame() quits = quits + 1 end')
        drawn.press('Back to the Multiplayer page')
        self.assertEqual(g.quits, 1)
        self.assertIn('SESSION_LEAVE slot=p2 to=page', fake.lua_list(g.logs))

    def test_the_page_tells_the_host_that_the_game_ends_for_the_others_too(self):
        """26 Dec: the host read that the others play on without them. A game ends with its host: saved on the others' PCs."""
        on = 'The others play on without you'
        for config, hosts in (("slot = 'p1'", True), ("slot = 'p2'", False), ("slot = 'p1', native_gate_host_slot = 2", False),
                              ("slot = 'p2', native_gate_host_slot = 2", True), ("slot = 'p1', native_gate_host_left = false", False)):
            with self.subTest(config=config):
                lua = LuaRuntime()
                lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
                lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
                lua.execute(LOBBY)
                g = lua.globals()
                g.files['./extensions/x4_lan_lab/lobby/state.lua'] = launcher_lobby.state_text(
                    7, 'session', ['You are player 1 of 2.'], code='K7QX-3FNA', network={'mode': 'direct', 'ping_ms': 40},
                    players=[{'slot': 1, 'ready': True, 'host': True}, {'slot': 2, 'ready': True}])
                lua.execute("cfg = {%s, native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, "
                            "lobby = {files = {}, session = true}}" % config)
                install, tick = lua.execute(MP_BLOCK + '\nreturn mp_menu.install,mp_menu.tick')
                install()
                g.menu.submenuHandler('x4lan_mp')
                drawn = fake.Drawn(lua, g)
                self.assertEqual(any('ends for them too' in t for t in drawn.tips()), hosts)
                drawn.press('LEAVE')
                asked = fake.Drawn(lua, g)
                self.assertEqual(any(t.startswith('Leave? You host:') for t in asked.texts()), hosts)
                self.assertEqual(any(on in t for t in asked.texts()), not hosts)
                asked.press('LEAVE')
                tick()
                ended = fake.Drawn(lua, g)
                self.assertEqual(fake.lua_list(g.widget_errors), [])
                self.assertIn('You left the multiplayer session.', ended.texts())
                self.assertEqual(any('any of them can continue it' in t for t in ended.texts()), hosts)
                self.assertEqual('The other players play on without you.' in ended.texts(), not hosts)

    def test_direct_or_via_host_per_pair_from_the_relays_p2p_row(self):
        row = ('NATIVE_GATE P2P pairs=2/6 1-2=-/89.7 1-3=-/57.2 1-4=-/60.0 2-3=40.0/146.5 2-4=-/150.1 3-4=99.0/90.0 '
               'first=78/5 mismatched=0 refused=0 sent=120 hellos=6')
        paths = launcher_netplay.p2p_paths(row)
        self.assertEqual(paths, [{'pair': '2-3', 'way': 'direct'}, {'pair': '2-4', 'way': 'via host'},
                                 {'pair': '3-4', 'way': 'via host'}])   # no host pairs; a slower direct: via host
        self.assertIsNone(launcher_netplay.p2p_paths('NATIVE_GATE PLAN k=3'))
        self.assertEqual(launcher_netplay.p2p_paths('NATIVE_GATE P2P pairs=0/1 1-2=-/80.0 first=0/0'), [])
        flow = type('Flow', (), {'state': launcher_netplay.State()})()   # the host's relay_hook puts it on the page
        launcher_netplay.Flow.relay_line(flow, '12:00:01 ' + row)
        self.assertEqual(flow.state.view()[3]['p2p_paths'], paths)
        launcher_netplay.Flow.relay_line(flow, 'NATIVE_GATE P2P pairs=0/1 1-2=-/80.0 first=0/0')
        self.assertNotIn('p2p_paths', flow.state.view()[3])

    def test_the_hosts_restart_from_the_last_save_asked_once_and_on_the_ended_page(self):
        """10 Dec, the owner: "can we have a similar /restart like command for situations like last time where the game
        breaks". The host's session page has Restart from the last save (the newest save of the game, named with its time;
        asked once: progress since then is lost); a player has none; the ended page says who can restart, and the host's
        button there restarts at once."""
        def page(slot, state_lua, end=None):
            lua = LuaRuntime()
            lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
            lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
            lua.execute(LOBBY)
            g = lua.globals()
            g.files['./extensions/x4_lan_lab/lobby/state.lua'] = launcher_lobby.state_text(3, 'session', [], code='K7QX-3FNA')
            lua.execute("cfg = {slot = 'p%d', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {files = {}, session = true}}"
                        "; ticklog = {save_clock = function(tick) return tick end}; requests = {}"
                        "; function DebugError(text) requests[#requests + 1] = text end"
                        "; X4LAN_RESYNC_UI = {state = function() return {flagged = false} end, start = function(mode) requests[#requests + 1] = '[X4LAN] LOBBY REQUEST RESYNC|' .. tostring(mode or '') return true end}" % slot)
            install, mp = lua.execute(MP_BLOCK + '\nreturn mp_menu.install, mp_menu')
            mp.restart.page = lua.eval(state_lua)
            mp.restart.read_at = None
            install()
            if end:   # the session has ended (a stop): the page's ended view
                mp.ended = lua.eval("{cause = 'stop', reason = 155, title = 'The multiplayer session has ended.', text = 'x', idle = 0, frames = 0}")
            g.menu.submenuHandler('x4lan_mp')
            drawn = fake.Drawn(lua, g)
            self.assertEqual(fake.lua_list(g.widget_errors), [])
            return lua, g, drawn
        save = "{phase = 'play', save = {label = 'Autosave', tick = 18000, hhmm = '16:12', at = 0}}"
        lua, g, drawn = page(1, save)
        drawn.press('Restart from the last save')       # asked first
        self.assertFalse([r for r in fake.lua_list(g.requests) if 'RESTART' in r])
        drawn = self.again(lua, g)
        self.assertIn('Restart everyone from the save of step 18000? Progress since then is lost.', drawn.texts())
        drawn.press('Yes, restart')                     # the same press clicked twice (lobbyfix-1): not a confirmation
        self.assertFalse([r for r in fake.lua_list(g.requests) if 'RESTART' in r])
        g.clock = 102
        drawn.press('Yes, restart')
        reqs = [r for r in fake.lua_list(g.requests) if 'RESTART' in r or 'RESYNC|restart' in r]
        self.assertIn(reqs[0], ('[X4LAN] LOBBY REQUEST RESYNC|restart', '[X4LAN] LOBBY REQUEST RESTART'))
        lua, g, drawn = page(2, save)                   # a player: no button
        self.assertNotIn('Restart from the last save', drawn.buttons())
        lua, g, drawn = page(1, save, end=True)         # the ended page: one press
        self.assertIn('Nothing can be saved now. You are the host: restart everyone from the save of step 18000 with Restart '
                      'from the last save below, or type /restart in the chat.', drawn.texts())
        drawn.press('Restart from the last save')
        self.assertEqual([r for r in fake.lua_list(g.requests) if 'RESTART' in r], ['[X4LAN] LOBBY REQUEST RESTART'])
        lua, g, drawn = page(2, save, end=True)
        self.assertIn('Nothing can be saved now. Waiting for the host to restart (the host types /restart).', drawn.texts())
        self.assertNotIn('Restart from the last save', drawn.buttons())

    def test_the_ended_view_of_a_probe_error(self):
        lua = LuaRuntime()
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
        lua.execute(LOBBY)
        g = lua.globals()
        lua.execute("cfg = {slot = 'p1', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {files = {}, session = true}}")
        install, end_session = lua.execute(MP_BLOCK + '\nreturn mp_menu.install, mp_menu.end_session')
        install()
        end_session('error', 0)
        g.menu.submenuHandler('x4lan_mp')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        texts = drawn.texts()
        self.assertIn('The multiplayer session has ended.', texts)
        self.assertIn('This game ran into something the multiplayer mod cannot handle yet, so it stopped taking part.', texts)
        self.assertFalse([t for t in texts if 'native_gate' in t or '.lua' in t])   # the technical reason is in the log only
        lua.execute('quits = 0; function QuitGame() quits = quits + 1 end')
        drawn.press('Quit X4')
        self.assertEqual(g.quits, 1)
        self.assertIn('SESSION_LEAVE slot=p1 to=quit', fake.lua_list(g.logs))
        self.assertIn('[X4LAN] LOBBY REQUEST LEAVE', fake.lua_list(g.requests))   # the launcher and the server hear it


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class ReportViews(unittest.TestCase):
    """Send report (docs/NETPLAY.md, "Problem reports") on the start, error and in-session views."""
    start, show, logs, requests, clean = Views.start, Views.show, Views.logs, Views.requests, Views.clean
    SHOWS = 'settings'

    def test_one_switch_for_all_that_goes_out_by_itself(self):
        """The owner, 1 Jan 2027: "reduce all the telemetry on/off stuff to a single button"."""
        lua, g = self.start()
        old = "report_auto = {on = true}, report_name = {on = true, name = 'SteamPilot'}, report_save = {on = true}, report_host = {on = true}"
        cases = (("{on = true, left = {}}", 'On', 'SENDALL|0', 'To the developers, to find faults.'),
                 ("{on = false, left = {}}", 'Off', 'SENDALL|1', 'Nothing goes by itself.'),
                 # a part switched off in an older release stays off, and the first press turns everything off, never on
                 ("{on = true, left = {'report_name'}}", 'Partly on', 'SENDALL|0', 'As you chose before: names are left out.'),
                 ("{on = true, left = {'save', 'host'}}", 'Partly on', 'SENDALL|0',
                  'As you chose before: the save and the inputs are not sent, nothing goes to the host.'))
        for stamp, (said, value, sent, line) in enumerate(cases, 1):
            with self.subTest(value=value, line=line):
                drawn = self.show(lua, g, f"{{stamp = {stamp}, phase = 'idle', lines = {{}}, {old}, report_all = {said}}}")
                self.clean(g)
                texts = drawn.texts()
                self.assertEqual(texts.count('Send logs and problem reports'), 1)
                self.assertTrue([t for t in texts if t.startswith(line)], texts)
                for gone in ('Send logs automatically', 'Include username in reports', 'Send save & inputs for replay tests',
                             'Send problem data to the host'):
                    self.assertNotIn(gone, texts)
                self.assertFalse([b for b in drawn.buttons() if 'Chat names' in b])
                drawn.press(value)
                self.assertEqual(self.requests(g)[-1], sent)
        # every part is named in its tip
        tip = str(lua.eval('X4LAN_MP_UI.SEND_TIP'))
        for part in ("this PC's logs", 'description of the PC', "the players' names", 'the save', 'all inputs', 'chat lines', 'to the host',
                     'Discord', 'Off: nothing goes by itself'):
            self.assertIn(part, tip)

    def test_send_report_and_the_automatic_setting_on_the_start_view(self):
        lua, g = self.start()
        state = ("{stamp = 1, phase = 'idle', lines = {}, report_auto = {on = true, notice = true, "
                 "text = \"Silver's Multiplayer Mod sends its game logs to the developers after each game.\"}, report_all = {on = true, left = {}}}")
        drawn = self.show(lua, g, state)
        self.clean(g)
        page = self.show(lua, g, state, 'page')   # read once, on the page itself
        self.assertEqual(page.texts(2), ["Silver's Multiplayer Mod sends its game logs to the developers after each game."])
        page.press('OK')
        page.press('Turn off')
        drawn = self.show(lua, g, state)
        self.assertIn('Report a problem', drawn.texts())
        self.assertIn('Send logs and problem reports', drawn.texts())
        drawn.press('On')                       # the setting's button: On now, so it turns it off
        note = next(box for box in drawn.of_type('editbox')
                    if g.props_of(box.properties).defaultText == 'What happened? (optional)')
        note.handlers.onEditBoxActivated()
        note.handlers.onTextChanged(None, 'it froze | at the gate')
        note.handlers.onEditBoxDeactivated(None, 'it froze | at the gate', None, True, False)
        drawn = self.show(lua, g, state)
        drawn.press('Send report')
        self.assertEqual(self.requests(g), ['REPORTNOTICE', 'SENDALL|0', 'SENDALL|0',
                                            'REPORT|0|manual|it froze   at the gate'])

    def test_without_an_answer_the_whole_page_has_its_button_again(self):
        """The real page, its name and all: 90 s after a press nobody answered it says so and can be pressed again."""
        lua, g = self.start()
        lua.execute("X4LAN_MP_UI.now = function() return asked_at end; asked_at = 100")
        state = "{stamp = %d, phase = 'idle', lines = {}, report_auto = {on = true}}"
        self.show(lua, g, state % 1).press('Send report')
        drawn = self.show(lua, g, state % 2)
        self.assertIn('Sending...', drawn.buttons())
        lua.execute('asked_at = 191')
        drawn = self.show(lua, g, state % 3)
        self.clean(g)
        self.assertIn("Silver's Multiplayer Mod has not answered.", drawn.texts())
        drawn.press('Send report')
        self.assertEqual(len([r for r in self.requests(g) if r.startswith('REPORT|')]), 2)

    def test_what_arrived_at_the_host(self):
        lua, g = self.start()
        state = ("{stamp = 1, phase = 'idle', lines = {}, "
                 "host_reports = {count = 2, folder = 'C:/runs/game/reports', rows = {"
                 "'From Bravo2Wing: desync at step 16,200, 1.2 MB', 'From Mara: its game stopped, 0.4 MB'}}}")
        drawn = self.show(lua, g, state)
        self.clean(g)
        texts = drawn.texts()
        for text in ("Players' logs: 2 arrived",
                     'From Bravo2Wing: desync at step 16,200, 1.2 MB', 'From Mara: its game stopped, 0.4 MB'):
            self.assertIn(text, texts)
        drawn.press('Open folder')
        self.assertEqual(self.requests(g), ['OPENHOSTREPORTS'])

    def test_the_page_has_no_switch_for_frame_generation(self):
        # the owner, 1 Jan 2027; gate row 239's guard stays, X4's own display settings turn it on again (framegen.py)
        lua, g = self.start()
        drawn = self.show(lua, g, "{stamp = 2, phase = 'idle', lines = {}, framegen = {on = false}}")
        self.clean(g)
        self.assertNotIn('FSR', ' '.join(drawn.texts()))

    def test_the_report_states_and_copy(self):
        lua, g = self.start()
        drawn = self.show(lua, g, "{stamp = 1, phase = 'idle', lines = {}, report = {state = 'sending'}}")
        self.assertIn('Sending the report...', drawn.texts())
        self.assertFalse(drawn.active('Sending...'))
        drawn = self.show(lua, g, "{stamp = 2, phase = 'idle', lines = {}, report = {state = 'sent', code = 'R-7KQ2', "
                                  "what = 'the helper log, 2 game folders: 14 files, 1.3 MB', linked = true}, "
                                  "reports_others = {{slot = 1, kind = 'desync'}}}")
        self.clean(g)
        texts = drawn.texts()
        self.assertIn('Report R-7KQ2 sent.', texts)
        self.assertTrue([t for t in texts if 'Sent: the helper log, 2 game folders' in t and 'linked' in t])
        self.assertIn('Player 1 (host) sent a problem report for this game: send yours too, so we can compare.', texts)
        drawn.press('Copy')
        drawn = self.show(lua, g, "{stamp = 3, phase = 'idle', lines = {}, report = {state = 'saved', "
                                  "name = 'X4-Online-report-20261201-120000.zip'}}")
        self.assertTrue([t for t in drawn.texts() if 'on your Desktop as X4-Online-report-20261201-120000.zip' in t])
        drawn = self.show(lua, g, "{stamp = 5, phase = 'idle', lines = {}, report = {state = 'kept', "
                                  "why = 'the lobby server cannot be reached'}}")   # 18 Dec: the master did not answer
        self.assertTrue([t for t in drawn.texts() if 'your report is kept on this PC' in t])
        self.assertTrue([t for t in drawn.texts() if 'sends it by itself' in t])
        drawn = self.show(lua, g, "{stamp = 4, phase = 'idle', lines = {}, report_last = {code = 'R-9XYZ', auto = true}}")
        self.assertIn("Last game's logs: R-9XYZ", drawn.texts())
        drawn.press('Copy')
        self.assertEqual(self.requests(g), ['COPYREPORT', 'COPYREPORT'])

    def test_a_launcher_that_ended_in_the_middle_is_not_waited_for(self):
        """Nobody writes the state any more: the last word on a report would stand on the page for good."""
        lua, g = self.start()

        def picture(clock, word=None):
            g.clock = clock
            if word:
                lua.execute("X4LAN_LOBBY.state = {stamp = %d, phase = 'idle', lines = {}, report = {state = 'sending', %s}}" % (clock, word))
                lua.execute('X4LAN_LOBBY.redraw_next = true')
            g.scripts.onUpdate()
            return fake.Drawn(lua, g)
        g.clock = 100
        self.show(lua, g, "{stamp = 1, phase = 'idle', lines = {}}").press('Send report')
        for clock, sent in ((110, '1.0'), (280, '2.0'), (450, '3.0')):   # slow, but it moves
            self.assertIn('Sending...', picture(clock, "step = 'sending', sent = '%s', size = '9.0'" % sent).buttons())
        self.assertIn('Sending...', picture(629).buttons())
        drawn = picture(631)
        self.assertTrue(drawn.active('Send report'))
        self.assertIn('Nothing more was heard of your report for 3 minutes.', drawn.texts())
        self.assertTrue([t for t in drawn.texts() if 'goes by itself' in t])
        self.assertIn('Sending...', picture(700, "step = 'answer', sent = '9.0', size = '9.0'").buttons())   # it was there after all
        self.clean(g)

    def test_how_far_a_report_is(self):
        """Row 299: 'Sending the report...' stood for minutes. What is being done, the MB out, a second press, a slow line's end."""
        lua, g = self.start()
        for stamp, (fields, title, text) in enumerate((
                ("state = 'sending', step = 'making', doing = 'Taking out personal data and packing, file 12'",
                 'Making the report...', 'Taking out personal data and packing, file 12. This takes up to a minute'),
                ("state = 'sending', step = 'sending', sent = '4.2', size = '10.6'",
                 'Sending the report: 4.2 of 10.6 MB.', 'You can play on meanwhile.'),
                ("state = 'sending', step = 'sending', sent = '4.2', size = '10.6', again = true",
                 'Sending the report: 4.2 of 10.6 MB.', 'One report at a time: press again once this one is out.'),
                ("state = 'sending', step = 'answer', sent = '10.6', size = '10.6'",
                 'Sending the report: all 10.6 MB are out.', 'Waiting for its code from the server.'),
                ("state = 'kept', slow = true, why = '1.8 of 10.0 MB in 3 minutes'",
                 'Your line is too slow just now (1.8 of 10.0 MB in 3 minutes): your report is kept on this PC.',
                 'sends it by itself while no game runs'),
                ("state = 'kept', waiting = true", 'A report of yours is still kept on this PC.', 'Nothing else to do'),
                ("state = 'there'", 'Your report has arrived; its code was lost on the way.', 'Nothing else to do'),
                ("state = 'sent', code = 'R-7KQ2', later = true", 'Report R-7KQ2 sent.', '(Copy puts it on your clipboard)')), 1):
            drawn = self.show(lua, g, "{stamp = %d, phase = 'idle', lines = {}, report = {%s}}" % (stamp, fields))
            self.clean(g)
            self.assertIn(title, drawn.texts())
            self.assertTrue([t for t in drawn.texts() if text in t], (text, drawn.texts()))
            if "'sending'" in fields:
                self.assertFalse(drawn.active('Sending...'))

    def test_send_report_says_sending_at_the_press_and_is_free_again_without_an_answer(self):
        """28 Dec, a player: "the send report button takes like 5s to respond". The page says it in the next picture, before
        the launcher's state; an earlier report's code is never taken for this one's; no answer in 90 s: free again."""
        lua, g = self.start()

        def picture(clock, state=None):
            g.clock = clock
            if state:
                lua.execute('X4LAN_LOBBY.state = ' + state)
                lua.execute('X4LAN_LOBBY.redraw_next = true')
            g.scripts.onUpdate()
            return fake.Drawn(lua, g)
        old = "{stamp = 1, phase = 'idle', lines = {}, report = {state = 'sent', code = 'R-OLD1', what = 'x'}}"
        g.clock = 100
        self.show(lua, g, old).press('Send report')
        drawn = picture(100.02)                      # the launcher has said nothing yet
        self.assertIn('Sending...', drawn.buttons())
        self.assertFalse(drawn.active('Sending...'))
        self.assertNotIn('Report R-OLD1 sent.', drawn.texts())
        self.assertIn('Sending...', picture(189).buttons())
        drawn = picture(190.1)
        self.assertTrue(drawn.active('Send report'))
        self.assertIn("Silver's Multiplayer Mod has not answered.", drawn.texts())
        drawn.press('Send report')                   # once more: now it answers, slowly
        self.assertIn('Sending...', picture(191).buttons())
        self.assertIn('Sending...', picture(192, "{stamp = 2, phase = 'idle', lines = {}, report = {state = 'sending'}}").buttons())
        self.assertIn('Sending...', picture(300).buttons())   # the launcher is at it: no time limit of the page's own
        drawn = picture(301, "{stamp = 3, phase = 'idle', lines = {}, report = {state = 'sent', code = 'R-9XWZ', what = 'x'}}")
        self.assertIn('Report R-9XWZ sent.', drawn.texts())
        self.assertTrue(drawn.active('Send report'))
        drawn.press('Send report')                   # the word 'sending' missed: another code is an answer too
        self.assertIn('Report R-9XYZ sent.', picture(
            302, "{stamp = 5, phase = 'idle', lines = {}, report = {state = 'sent', code = 'R-9XYZ', what = 'x'}}").texts())
        self.clean(g)
        self.assertEqual(self.requests(g), ['REPORT|0|manual|'] * 3)

    def test_a_failed_host_or_join_offers_send_report(self):
        lua, g = self.start()
        drawn = self.show(lua, g, state_of(preview('error')), 'page')
        self.clean(g)
        drawn.press('Send report')
        self.assertEqual(self.requests(g), ['REPORT|0|error|'])

    def test_the_desync_notice_names_the_automatic_reports_code(self):
        lua = LuaRuntime()
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
        lua.execute(LOBBY)
        notices = lua.eval('X4LAN_MP_UI.report_notices')
        cases = {('sent', 'R-7KQ2'): 'Out of sync at step 5891 (a desync). A report was sent automatically: code R-7KQ2. '
                                     'Tell us this code.',
                 ('sending', None): 'Out of sync at step 5891 (a desync). A report is being sent automatically.',
                 ('later', None): 'Out of sync at step 5891 (a desync). A report was made; it is sent after the game.',
                 (None, None): 'The game went out of step at step 5891 (a desync). A report helps us fix it: press Send report.'}
        for (state, code), text in cases.items():
            trouble = lua.table_from({'kind': 'desync', 'tick': 5891, **({'report': state} if state else {}),
                                      **({'code': code} if code else {})})
            out = notices(lua.table_from({'trouble': trouble}))
            self.assertEqual(out[1][1], text)
        # (11 Dec) a split that matched again: in sync, a quiet line; a real one names its own step
        for split, text in (({'start': 577, 'steps': 1}, 'One step differed at step 577 and matched again: the game is in '
                                                         'sync. A small record went to the developers (code R-7KQ2).'),
                            ({'start': 130953, 'steps': 12}, '12 steps differed from step 130953 and matched again: the game '
                                                             'is in sync. A small record went to the developers (code R-7KQ2).')):
            trouble = lua.table_from({'kind': 'desync', 'tick': 577, 'report': 'sent', 'code': 'R-7KQ2', 'verdict': 'healed',
                                      'split': lua.table_from(split)})
            out = notices(lua.table_from({'trouble': trouble}))
            self.assertEqual((out[1][1], out[1][2]), (text, 'text_normal'))
        trouble = lua.table_from({'kind': 'desync', 'tick': 577, 'report': 'sent', 'code': 'R-7KQ2', 'verdict': 'apart',
                                  'split': lua.table_from({'start': 41400})})
        self.assertTrue(notices(lua.table_from({'trouble': trouble}))[1][1].startswith('Out of sync at step 41400 (a desync).'))

    def test_the_session_page_and_its_ended_view_send_a_report(self):
        lua = LuaRuntime()
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
        lua.execute(LOBBY)
        g = lua.globals()
        g.files['./extensions/x4_lan_lab/lobby/state.lua'] = launcher_lobby.state_text(
            7, 'session', ['You are player 2 of 2.'], players=[{'slot': 1, 'host': True}, {'slot': 2}],
            trouble={'kind': 'desync', 'tick': 229})
        lua.execute("cfg = {slot = 'p2', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {files = {}, session = true}}")
        install, end_session = lua.execute(MP_BLOCK + '\nreturn mp_menu.install, mp_menu.end_session')
        install()
        g.menu.submenuHandler('x4lan_mp')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        drawn.press('Send report')   # its own page
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        self.assertIn('The game went out of step at step 229 (a desync). A report helps us fix it: press Send report.', drawn.texts())
        drawn.press('Send report')
        g.files['./extensions/x4_lan_lab/lobby/state.lua'] = launcher_lobby.state_text(   # the launcher's word on it
            8, 'session', ['You are player 2 of 2.'], players=[{'slot': 1, 'host': True}, {'slot': 2}],
            report={'state': 'sent', 'code': 'R-AB12CD', 'what': 'the logs'})
        end_session('stop', 104)
        g.menu.currentOption = 'main'   # the page opens again: it reads the state
        g.menu.submenuHandler('x4lan_mp')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        self.assertIn('Problem report', drawn.texts())
        drawn.press('Send report')
        requests = [r for r in fake.lua_list(g.requests) if r.startswith('[X4LAN] LOBBY REQUEST REPORT')]
        self.assertEqual(requests, ['[X4LAN] LOBBY REQUEST REPORT|0|desync|', '[X4LAN] LOBBY REQUEST REPORT|0|ended|'])

    def test_the_note_is_cut_at_whole_characters(self):
        lua, g = self.start()
        text = lua.execute("return X4LAN_MP_UI.report_request(false, 'manual', string.rep('ä', 100))")
        self.assertEqual(text, 'REPORT|0|manual|' + 'ä' * 75)

if __name__ == '__main__':
    unittest.main()
