"""The main-menu Multiplayer page (tools/dev/native_gate_lobby.lua) for netplay: the rows it draws for each phase of the
state table (docs/NETPLAY.md, "The page and the launcher"), the requests its buttons and edit boxes send (log rows, and
pipe names in a Steam-started X4), the public and LAN lists, and that it works with X4's stock options menu and with a
replacement of it as kuertee's UI Extensions ships, in protected UI mode, and without breaking the menu when something
fails. Under LuaJIT (lupa) with fake menus; no X4 runs here."""
from pathlib import Path
import unittest

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover
    LuaRuntime = None

ROOT = Path(__file__).resolve().parents[1]
LOBBY = (ROOT / 'tools/dev/native_gate_lobby.lua').read_text(encoding='utf-8')
PIPE_PREFIX = '\\\\.\\pipe\\x4mp-page-'   # as a Python string: \\.\pipe\x4mp-page-

# X4's UI Lua as the page sees it: no io, no os, no ffi; DebugError rows; SetScript; named pipes behind loadfile. A fake
# helper answers every open of \\.\pipe\x4mp-page-* with helper_state (tend with te_state when set), or fails as LuaJIT's
# loadfile does when no helper runs (helper_state nil) or every instance of a pipe is busy (busy[name] opens fail first).
# It collects the spelled requests: tbegin clears its buffer, t0..tf add a digit, tend decodes the buffer into helper_requests.
BASE = r"""
logs, scripts, pipes, helper_requests, busy = {}, {}, {}, {}, {}
io, os = nil, nil
do local real = require
 function require(name) if name == 'ffi' then error('the page must not need ffi') end return real(name) end
end
function DebugError(text) logs[#logs + 1] = text end
function SetScript(name, fn) scripts[name] = fn end
helper_state = "return {stamp = 1, phase = 'idle', lines = {'Helper here.'}}"
local PREFIX = '\\\\.\\pipe\\x4mp-page-'
local buffer
local function helper_saw(name)
 if name == 'tbegin' then
  buffer = ''
 elseif name:match('^t[0-9a-f]$') and buffer then
  buffer = buffer .. name:sub(2)
 elseif name == 'tend' and buffer then
  helper_requests[#helper_requests + 1] = buffer:gsub('..', function(h) return string.char(tonumber(h, 16)) end)
  buffer = nil
  if te_state then return te_state end
 end
 return helper_state
end
do local real_loadfile = loadfile
 function loadfile(path)
  if path:sub(1, 9) == '\\\\.\\pipe\\' then
   pipes[#pipes + 1] = path
   local name = path:sub(#PREFIX + 1)
   if helper_state == nil then return nil, 'cannot open ' .. path end
   if (busy[name] or 0) > 0 then
    busy[name] = busy[name] - 1
    return nil, 'cannot open ' .. path .. ': All pipe instances are busy'
   end
   return loadstring(helper_saw(name))
  end
  return real_loadfile(path)
 end
end
drawn = {}
-- Cells and tables as X4's Helper makes them, as far as the page's edit box rows use them.
local function new_cell()
 local cell = {properties = {}, handlers = {}}
 function cell:setColSpan(n) self.colspan = n return self end
 function cell:createText(text, properties) self.kind = 'text' self.text = text return self end
 function cell:createEditBox(properties) self.kind = 'editbox' self.box = properties return self end
 function cell:setText(text, properties) self.boxtext = text return self end
 return cell
end
function new_table()
 local ftable = {}
 function ftable:addRow(rowdata, properties)
  local row = {index = #drawn + 1}
  for i = 1, 5 do row[i] = new_cell() end
  drawn[#drawn + 1] = {id = rowdata.id, edit = row[3], label = row[2]}
  return row
 end
 function ftable:setSelectedRow(index) self.selected = index end
 return ftable
end
config = {optionDefinitions = {main = {{id = 'continue'}, {id = 'multiplayer'}, {id = 'line'}, {id = 'settings'}, {id = 'quit'}},
  multiplayer = {name = 'Multiplayer', {id = 'multiplayer_server'}, {id = 'lobby'}}}}
"""

# X4's stock gameoptions.lua, as far as the page uses it: the row function records the option it draws.
STOCK = BASE + r"""
menu = {name = 'OptionsMenu', isStartmenu = true, refreshes = 0}
function menu.displayOption(ftable, option, numCols) drawn[#drawn + 1] = option end
function menu.displayOptions(p)
 menu.currentOption = p
 drawn = {}
 local ftable = new_table()
 for _, o in ipairs(config.optionDefinitions[p]) do menu.displayOption(ftable, o) end
end
function menu.submenuHandler(p) if config.optionDefinitions[p] then menu.displayOptions(p) end end
function menu.refresh() menu.refreshes = menu.refreshes + 1 menu.submenuHandler(menu.currentOption) end
Menus = {{name = 'MapMenu'}, menu}
"""

# kuertee's UI Extensions replace gameoptions.lua: another menu table with the same functions, callbacks that may change
# a page's options before it is drawn, a submenu handler that asks its callbacks first, registered once its file ran.
KUERTEE = BASE + r"""
menu = {name = 'OptionsMenu', isStartmenu = true, refreshes = 0, uix_callbacks = {}}
function menu.registerCallback(name, fn)
 menu.uix_callbacks[name] = menu.uix_callbacks[name] or {}
 table.insert(menu.uix_callbacks[name], fn)
end
function menu.displayOption(ftable, option, numCols)
 if numCols == nil then numCols = 5 end
 drawn[#drawn + 1] = option
end
function menu.displayOptions(optionParameter)
 menu.currentOption = optionParameter
 drawn = {}
 local options = config.optionDefinitions[optionParameter]
 for _, callback in pairs(menu.uix_callbacks['displayOptions_modifyOptions'] or {}) do options = callback(options, config) end
 local ftable = new_table()
 for _, option in ipairs(options) do menu.displayOption(ftable, option) end
end
pre_pages = {}
function menu.submenuHandler(optionParameter)
 for _, callback in pairs(menu.uix_callbacks['submenuHandler_preDisplayOptions'] or {}) do callback(optionParameter) end
 for _, callback in pairs(menu.uix_callbacks['submenuHandler_customPage'] or {}) do
  if callback(optionParameter, config) then return end
 end
 if config.optionDefinitions[optionParameter] then menu.displayOptions(optionParameter) end
end
function menu.refresh() menu.refreshes = menu.refreshes + 1 menu.submenuHandler(menu.currentOption) end
-- another mod adds a row to the stock multiplayer page through UI Extensions
menu.registerCallback('displayOptions_modifyOptions', function(options, config)
 if options ~= config.optionDefinitions.multiplayer then return options end
 local copy = {name = options.name}
 for i, option in ipairs(options) do copy[i] = option end
 copy[#copy + 1] = {id = 'other_mod_row'}
 return copy
end)
menu.registerCallback('submenuHandler_preDisplayOptions', function(p) pre_pages[#pre_pages + 1] = p end)
late_menu = menu
Menus = {{name = 'MapMenu'}}
"""

START_ROWS = ['header', 'x4lan_lobby_public', 'x4lan_lobby_players', 'x4lan_lobby_dropin', 'x4lan_lobby_company', 'x4lan_lobby_relations', 'x4lan_lobby_seta',
              'x4lan_lobby_p2p', 'x4lan_lobby_name',
              'x4lan_lobby_host', 'header', 'x4lan_lobby_code', 'x4lan_lobby_joincode', 'x4lan_lobby_join',
              'header', 'x4lan_lobby_browse', 'x4lan_lobby_game_none', 'header', 'x4lan_lobby_lan_none']
LINES = ['header'] * 6 + ['line']
REPORT_ROWS = ['header', 'x4lan_report_note', 'x4lan_report_names', 'x4lan_report_send']   # Send report
HOSTING = ("{stamp = 5, phase = 'hosting', lines = {'Hosting'}, code = 'K7QX-3FNA', public = true, host = true, "
           "can_start = false, network = {mode = 'direct', mapping = 'upnp', public_ip_known = true, ping_ms = 38.4}, "
           "players = {{slot = 1, ready = true, host = true}, {slot = 2, ready = false}}}")


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class Page(unittest.TestCase):
    def start(self, lobby='{netplay = true}', menu=STOCK, extra='', guard=False):
        lua = LuaRuntime()
        lua.execute(menu + extra + '\nX4LAN_CONFIG = {enabled = false, lobby = ' + lobby + '}\n')
        lua.execute(LOBBY)
        if not guard:   # the double-click guard (lobbyfix-1) off: these tests press buttons at one clock, without states between
            lua.execute('X4LAN_LOBBY.SECOND_CLICK_S = 0; X4LAN_LOBBY.TAKEN_HOLD_S = 0')
        g = lua.globals()
        g.scripts.onUpdate()   # installs the entry
        return lua, g

    def frames(self, g, n):
        for _ in range(n):
            g.scripts.onUpdate()

    def state(self, lua, text):
        lua.execute('X4LAN_LOBBY.state = ' + text)

    def open(self, g):
        g.menu.submenuHandler('x4lan_lobby')
        return self.rows(g)

    def rows(self, g):
        return [g.drawn[i] for i in range(1, len(g.drawn) + 1)]

    def ids(self, g):
        return [r.id for r in self.rows(g)]

    def row(self, g, row_id):
        return next(r for r in self.rows(g) if r.id == row_id)

    def logs(self, g):
        return [g.logs[i] for i in range(1, len(g.logs) + 1)]

    def requests(self, g):
        prefix = '[X4LAN] LOBBY REQUEST '
        return [t[len(prefix):] for t in self.logs(g) if t.startswith(prefix)]

    def test_each_phase_draws_its_rows(self):
        lua, g = self.start()
        phases = {
            "{stamp = 1, phase = 'idle', lines = {'2 players'}}": LINES + START_ROWS + REPORT_ROWS,
            "{stamp = 1, phase = 'browsing', lines = {}}": LINES + START_ROWS + REPORT_ROWS,
            "{stamp = 1, phase = 'error', lines = {'The server is not reachable.'}}":
                LINES + START_ROWS + REPORT_ROWS + ['x4lan_lobby_cancel'],
            "{stamp = 1, phase = 'nohelper', lines = {}}": LINES + START_ROWS,
            "{stamp = 1, phase = 'preparing', lines = {}, progress = {what = 'session', done = 0.25}}":
                LINES + ['x4lan_lobby_progress', 'x4lan_lobby_cancel'],
            HOSTING: LINES + ['x4lan_lobby_copy', 'x4lan_lobby_network', 'header', 'x4lan_lobby_player1',
                              'x4lan_lobby_player2', 'x4lan_lobby_startgame', 'x4lan_lobby_cancel'],
            "{stamp = 1, phase = 'joining', lines = {}, progress = {what = 'download', done = '0.4'}}":
                LINES + ['x4lan_lobby_progress', 'x4lan_lobby_cancel'],
            "{stamp = 1, phase = 'waiting', lines = {}, code = 'K7QX-3FNA', players = {{slot = 1, host = true}, {slot = 2}}}":
                LINES + ['x4lan_lobby_copy', 'header', 'x4lan_lobby_player1', 'x4lan_lobby_player2', 'x4lan_lobby_cancel'],
            "{stamp = 1, phase = 'loading', lines = {'Loading at 12:00:30'}, network = {mode = 'relay', ping_ms = 80}}":
                LINES + ['x4lan_lobby_network', 'x4lan_lobby_cancel'],
            "{stamp = 1, phase = 'session', lines = {'You are player 2 of 2.'}}": LINES,
            "{stamp = 1, phase = 'restart', lines = {'X4 closes now.'}}": LINES,
        }
        for text, expected in phases.items():
            with self.subTest(state=text):
                self.state(lua, text)
                self.open(g)
                self.assertEqual(self.ids(g), expected)
        self.state(lua, HOSTING)
        rows = self.open(g)
        names = {r.id: r.name for r in rows if r.id != 'header' or isinstance(r.name, str)}
        self.assertEqual(names['x4lan_lobby_copy'], 'Join code: K7QX-3FNA')
        self.assertEqual(names['x4lan_lobby_network'], 'Connection: direct (UPnP), ping 38 ms')
        self.assertEqual((names['x4lan_lobby_player1'], names['x4lan_lobby_player2']),
                         ('Player 1 (host): ready', 'Player 2: not ready yet'))
        self.assertEqual(names['header'], 'Players')
        start = self.row(g, 'x4lan_lobby_startgame')
        self.assertFalse(start.selectable())
        start.callback()                                       # not yet: nothing is sent
        self.assertNotIn('START', self.requests(g))
        lua.execute('X4LAN_LOBBY.state.can_start = true')
        self.assertTrue(start.selectable())
        start.callback()
        self.row(g, 'x4lan_lobby_copy').callback()
        self.row(g, 'x4lan_lobby_cancel').callback()
        self.assertEqual(self.requests(g)[-3:], ['START', 'COPY', 'CANCEL'])
        self.state(lua, "{stamp = 1, phase = 'joining', lines = {}, progress = {what = 'download', done = '0.4'}}")
        self.assertEqual(self.open(g)[7].name, 'Downloading the session: 40%')
        self.state(lua, "{stamp = 1, phase = 'preparing', lines = {}, progress = {what = 'overlay'}}")
        self.assertEqual(self.open(g)[7].name, 'Preparing the game files...')
        # the first game prepared in the background (netprep): on the idle page, above Host and Join, which still work
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {'Preparing your first game in the background (about 2 minutes).'}, "
                        "progress = {what = 'prepare', done = '0.25'}}")
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_progress').name, 'Preparing your first game: 25%')
        self.assertTrue(self.row(g, 'x4lan_lobby_host').selectable())
        self.state(lua, "{stamp = 1, phase = 'loading', lines = {}, network = {mode = 'lan', mapping = 'none'}}")
        self.assertEqual(self.open(g)[7].name, 'Connection: local network')
        # a host who started a continued game alone (27 Dec): nobody can come, and the page says so
        self.state(lua, "{stamp = 1, phase = 'loading', lines = {}, network = {mode = 'lan', mapping = 'none', alone = true}}")
        self.assertEqual(self.open(g)[7].name, 'You play alone: nobody can join this round')
        self.state(lua, "{stamp = 1, phase = 'loading', lines = {}, network = {mode = 'lan', mapping = 'none', alone = true, room = true}}")
        self.assertEqual(self.open(g)[7].name, 'You play alone until a friend joins')
        # the connection path (16 Dec): the host's relay over a virtual LAN, never an address
        self.state(lua, "{stamp = 1, phase = 'loading', lines = {}, network = {mode = 'direct', path = 'vlan', mapping = 'none'}}")
        self.assertEqual(self.open(g)[7].name, 'Connection: virtual LAN')
        # before the launcher's first state, and without a helper, nothing can be chosen
        for text in ("{stamp = 0, phase = 'starting', lines = {'Starting...'}}", "{stamp = 0, phase = 'nohelper', lines = {}}"):
            self.state(lua, text)
            rows = self.open(g)
            buttons = [r for r in rows if r.valuetype in ('button', 'dropdown')]
            self.assertTrue(buttons)
            self.assertFalse(any(r.selectable() for r in buttons), text)
            self.assertFalse(any(r.edit.box.active for r in rows if r.edit), text)

    def test_the_restart_notice_stays_its_seconds_then_x4_quits_once(self):
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}",
                            extra='\nclock = 100\nfunction getElapsedTime() return clock end\nquits = 0\n'
                                  'function QuitGame() quits = quits + 1 end\n')
        self.frames(g, 40)
        g.helper_state = ("return {stamp = 2, phase = 'restart', quit_after = 8, lines = {'Preparing a new game for "
                          "4 players takes about 2 minutes, with X4 closed.'}}")
        self.frames(g, 40)
        self.assertIn('[X4LAN] LOBBY RESTART notice for 8 s, then X4 quits', self.logs(g))
        lua.execute('clock = 107.5')
        self.frames(g, 1)
        self.assertEqual(g.quits, 0)                           # the notice is read first
        lua.execute('clock = 108.1')
        self.frames(g, 1)
        lua.execute('clock = 200')
        self.frames(g, 60)
        self.assertEqual(g.quits, 1)                           # once

    def test_an_active_edit_box_holds_a_new_list_only_while_the_player_types(self):
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}",
                            extra='\nclock = 10\nfunction getElapsedTime() return clock end\n')
        self.frames(g, 40)
        self.open(g)
        code = self.row(g, 'x4lan_lobby_code')
        code.edit.handlers.onEditBoxActivated()                # the box is active (X4 may keep it so)
        refreshes = g.menu.refreshes
        g.helper_state = ("return {stamp = 2, phase = 'browsing', lines = {'1 public game(s)'}, "
                          "games = {{id = 'e03590c63e3d05c5', name = 'X4 game', players = 1, max = 2, state = 'lobby', "
                          "compatible = true}}}")
        self.frames(g, 40)
        self.assertEqual(g.menu.refreshes, refreshes)          # held while the player may be typing
        lua.execute('clock = 11.5')
        code.edit.handlers.onTextChanged(None, 'K7')            # a key: still held
        lua.execute('clock = 13')
        self.frames(g, 1)
        self.assertEqual(g.menu.refreshes, refreshes)
        lua.execute('clock = 14.1')                             # 2.6 s without a key: the list is drawn, the text kept
        self.frames(g, 1)
        self.assertEqual(g.menu.refreshes, refreshes + 1)
        self.assertIn('x4lan_lobby_game_e03590c63e3d05c5', self.ids(g))
        self.assertEqual(self.row(g, 'x4lan_lobby_code').edit.boxtext, 'K7')
        self.assertIn('[X4LAN] LOBBY GAMES public=1 lan=none phase=browsing stamp=2', self.logs(g))
        notes = [line for line in self.logs(g) if 'LOBBY GAMES' in line]
        self.open(g)                                           # the same lists drawn again: no second note
        self.assertEqual([line for line in self.logs(g) if 'LOBBY GAMES' in line], notes)

    def test_the_steam_switch_and_single_player(self):
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}")
        self.frames(g, 40)
        g.helper_state = ("return {stamp = 2, phase = 'idle', lines = {}, "
                          "steam_play = {on = false, pending = false, steam_running = true}}")
        self.frames(g, 40)
        self.open(g)
        ids = self.ids(g)
        self.assertEqual(ids[-6:-4], ['header', 'x4lan_lobby_steamplay'])   # then Send report (REPORT_ROWS)
        switch = self.row(g, 'x4lan_lobby_steamplay')
        self.assertEqual((switch.name, switch.value), ("Steam's Play starts X4 Online", 'Off'))
        switch.callback()
        self.assertEqual(self.helper_requests(g)[-1], 'STEAMPLAY|1')
        g.helper_state = ("return {stamp = 3, phase = 'idle', lines = {}, "
                          "steam_play = {on = true, pending = true, steam_running = true}}")
        self.frames(g, 40)
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_steamplay').value, 'On')
        self.assertIn('x4lan_lobby_steampending', self.ids(g))
        self.row(g, 'x4lan_lobby_steamrestart').callback()               # the Steam X4's page offers the restart
        self.assertEqual(self.helper_requests(g)[-1], 'STEAMRESTART')
        self.row(g, 'x4lan_lobby_steamplay').callback()
        self.assertEqual(self.helper_requests(g)[-1], 'STEAMPLAY|0')
        self.assertNotIn('x4lan_lobby_single', self.ids(g))               # not an X4 that Steam's Play started
        # the X4 Steam's Play started through X4 Online (x4ls lobby, no pipe): Single-player, no Restart Steam
        lua, g = self.start('{netplay = true, single = true}')
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}, steam_play = {on = true, pending = true, steam_running = true}}")
        self.open(g)
        self.assertIn('x4lan_lobby_single', self.ids(g))
        self.assertNotIn('x4lan_lobby_steamrestart', self.ids(g))
        self.row(g, 'x4lan_lobby_single').callback()
        self.assertEqual(self.requests(g)[-1], 'SINGLEPLAYER')
        self.state(lua, HOSTING)                                          # not while a game is made
        self.open(g)
        self.assertNotIn('x4lan_lobby_single', self.ids(g))
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_a_steam_started_x4_offers_the_multiplayer_profile_in_one_click(self):
        # host-norestart: the helper's steam_view says mp_profile (X4 runs in the player's own profile): one button,
        # MPPROFILE. No such button without mp_profile.
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}")
        self.frames(g, 40)
        g.helper_state = ("return {stamp = 2, phase = 'idle', lines = {}, "
                          "steam_play = {on = false, pending = false, steam_running = true}}")
        self.frames(g, 40)
        self.open(g)
        self.assertNotIn('x4lan_lobby_mpprofile', self.ids(g))
        g.helper_state = ("return {stamp = 3, phase = 'idle', lines = {}, "
                          "steam_play = {on = false, pending = false, steam_running = true, mp_profile = true}}")
        self.frames(g, 40)
        self.open(g)
        self.assertIn('x4lan_lobby_mpprofile', self.ids(g))
        self.row(g, 'x4lan_lobby_mpprofile').callback()
        self.assertEqual(self.helper_requests(g)[-1], 'MPPROFILE')

    def test_x4_from_gog(self):
        # GOG's X4 (state.shop, shop.py): the one-click button without a switch for Steam's Play; no word of Steam
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}")
        self.frames(g, 40)
        g.helper_state = "return {stamp = 2, phase = 'idle', lines = {}, shop = 'gog', steam_play = {mp_profile = true}}"
        self.frames(g, 40)
        self.open(g)
        self.assertIn('x4lan_lobby_mpprofile', self.ids(g))
        self.assertNotIn('x4lan_lobby_steamplay', self.ids(g))
        self.assertNotIn('x4lan_lobby_x4copy', self.ids(g))               # one X4 on this PC
        self.row(g, 'x4lan_lobby_mpprofile').callback()
        self.assertEqual(self.helper_requests(g)[-1], 'MPPROFILE')
        # a PC with both: which X4 plays, and the other one with a click
        g.helper_state = "return {stamp = 3, phase = 'idle', lines = {}, x4_copy = {now = 'steam', next = 'steam'}}"
        self.frames(g, 40)
        self.open(g)
        row = self.row(g, 'x4lan_lobby_x4copy')
        self.assertEqual((row.name, row.value), ('X4 Online plays your X4 from Steam', 'Use X4 from GOG'))
        row.callback()
        self.assertEqual(self.helper_requests(g)[-1], 'X4COPY|gog')
        g.helper_state = "return {stamp = 4, phase = 'idle', lines = {}, x4_copy = {now = 'steam', next = 'gog'}}"
        self.frames(g, 40)
        self.open(g)
        row = self.row(g, 'x4lan_lobby_x4copy')
        self.assertEqual((row.name, row.value), ('X4 Online plays your X4 from GOG from its next start on', 'Use X4 from Steam'))
        row.callback()
        self.assertEqual(self.helper_requests(g)[-1], 'X4COPY|steam')
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_a_blocked_firewall_offers_one_click(self):
        # the router opened the ports but a firewall on the PC blocked them (the live runs of 23 Nov): FIREWALL
        lua, g = self.start()
        self.state(lua, "{stamp = 1, phase = 'hosting', lines = {}, code = 'K7QX-3FNA', host = true, "
                        "network = {mode = 'relay', mapping = 'natpmp', firewall = 'blocked'}}")
        self.open(g)
        self.assertIn('x4lan_lobby_firewall', self.ids(g))
        self.assertEqual(self.ids(g).index('x4lan_lobby_firewall'), self.ids(g).index('x4lan_lobby_network') + 1)
        self.row(g, 'x4lan_lobby_firewall').callback()
        self.assertEqual(self.requests(g)[-1], 'FIREWALL')
        self.state(lua, "{stamp = 2, phase = 'hosting', lines = {}, code = 'K7QX-3FNA', host = true, "
                        "network = {mode = 'direct', mapping = 'natpmp'}}")
        self.open(g)
        self.assertNotIn('x4lan_lobby_firewall', self.ids(g))

    def test_an_empty_lan_list_offers_the_firewall_when_blocked(self):
        lua, g = self.start()
        self.state(lua, "{stamp = 1, phase = 'browsing', lines = {}, games = {}, lan = {}, firewall = 'blocked'}")
        self.open(g)
        self.assertIn('x4lan_lobby_lan_firewall', self.ids(g))
        self.row(g, 'x4lan_lobby_lan_firewall').callback()
        self.assertEqual(self.requests(g)[-1], 'FIREWALL')
        self.state(lua, "{stamp = 2, phase = 'browsing', lines = {}, games = {}, lan = {}}")
        self.open(g)
        self.assertNotIn('x4lan_lobby_lan_firewall', self.ids(g))

    def test_the_three_forms_of_the_page(self):
        idle = "{stamp = 1, phase = 'idle', lines = {}}"
        forms = {
            '{}': LINES + ['x4lan_lobby_host', 'x4lan_lobby_join', 'x4lan_lobby_copy', 'x4lan_lobby_cancel'],   # the LAN lobby
            '{server = true}': LINES + ['x4lan_lobby_join', 'x4lan_lobby_cancel'],                              # a kit's server
            '{netplay = true}': LINES + START_ROWS + REPORT_ROWS,
            "{pipe = 'x4online', netplay = true}": LINES + START_ROWS + REPORT_ROWS,                                         # a release
            '{netplay = true, server = true}': LINES + START_ROWS + REPORT_ROWS,
        }
        for config, expected in forms.items():
            with self.subTest(lobby=config):
                lua, g = self.start(config)
                self.state(lua, idle)
                self.open(g)
                self.assertEqual(self.ids(g), expected)
        # the LAN lobby's buttons send the old requests
        lua, g = self.start('{}')
        self.state(lua, idle)
        self.open(g)
        self.row(g, 'x4lan_lobby_host').callback()
        self.row(g, 'x4lan_lobby_join').callback()
        self.assertEqual(self.requests(g), ['HOST', 'JOIN'])
        self.frames(g, 40)
        self.assertNotIn('BROWSE', self.requests(g))           # only the netplay page asks for the lists
        g.menu.submenuHandler('main')
        self.assertEqual(self.row(g, 'x4lan_lobby').name, 'Multiplayer')

    def test_edit_boxes_send_the_code_and_the_host_choices(self):
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}")
        g.X4LAN_LOBBY.drop_in = True                           # drop-in joins switched on, as a re-enable would (off in 0.24.1)
        self.frames(g, 40)                                     # the helper's idle state
        self.open(g)
        code = self.row(g, 'x4lan_lobby_code')
        name = self.row(g, 'x4lan_lobby_name')
        self.assertEqual((code.label.text, code.edit.kind, code.edit.box.maxChars), ('Code or address', 'editbox', 100))
        self.assertEqual((name.label.text, name.edit.box.maxChars, name.edit.box.defaultText), ('Game name', 40, 'X4 game'))
        self.assertTrue(code.edit.box.active)
        # typing: a new state while the box is active does not redraw the page under the player's fingers
        code.edit.handlers.onEditBoxActivated()
        code.edit.handlers.onTextChanged(None, ' k7qx-3fna ')
        refreshes = g.menu.refreshes
        g.helper_state = "return {stamp = 2, phase = 'idle', lines = {'new'}}"
        self.frames(g, 40)
        self.assertEqual(g.menu.refreshes, refreshes)
        self.assertTrue(g.X4LAN_LOBBY.stale)
        code.edit.handlers.onEditBoxDeactivated(None, ' k7qx-3fna ', True, True)   # Enter
        self.assertEqual(self.requests(g)[-1], 'JOINCODE|k7qx-3fna')
        self.frames(g, 1)
        self.assertEqual(g.menu.refreshes, refreshes + 1)   # the held redraw, now
        self.assertEqual(self.row(g, 'x4lan_lobby_code').edit.boxtext, ' k7qx-3fna ')   # the typed text stays
        self.row(g, 'x4lan_lobby_joincode').callback()
        self.row(g, 'x4lan_lobby_join').callback()
        self.assertEqual(self.requests(g)[-2:], ['JOINCODE|k7qx-3fna', 'JOIN'])
        # leaving the box without Enter keeps the text and sends nothing: Escape, or a click elsewhere in the table
        # (X4 reports that click as confirmed, with wastableclick)
        before = len(self.requests(g))
        code = self.row(g, 'x4lan_lobby_code')
        code.edit.handlers.onEditBoxDeactivated(None, 'K7QX-0000', True, False)
        code.edit.handlers.onEditBoxDeactivated(None, 'X4MP-10.0.0.5-47000-' + 'ab' * 16, True, True, True)
        self.assertEqual(len(self.requests(g)), before)
        self.row(g, 'x4lan_lobby_joincode').callback()
        self.assertEqual(self.requests(g)[-1], 'JOINCODE|X4MP-10.0.0.5-47000-' + 'ab' * 16)
        # host: private, 2 players, the default name; then public, 5 players, a typed name
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|0|2|X4 game')
        visibility = self.row(g, 'x4lan_lobby_public')
        self.assertEqual(visibility.value(), 'Private')
        visibility.callback()
        self.assertEqual(visibility.value(), 'Public')
        players = self.row(g, 'x4lan_lobby_players')
        choices, current = players.value()
        self.assertEqual(([choices[i].id for i in range(1, len(choices) + 1)], current), (['1', '2', '3', '4', '5', '6', '7', '8'], '2'))
        players.callback('x4lan_lobby_players', '5')
        players.callback()                                     # the row selected without a choice: unchanged
        players.callback('x4lan_lobby_players', '9')           # out of range: unchanged
        self.assertEqual(players.value()[1], '5')
        # drop-in slots: players + slots stay at most 8, and 1 player needs a slot
        drop_in = self.row(g, 'x4lan_lobby_dropin')
        choices, current = drop_in.value()
        self.assertEqual(([choices[i].id for i in range(1, len(choices) + 1)], current), ([str(k) for k in range(8)], '0'))
        drop_in.callback('x4lan_lobby_dropin', '2')
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5+2|X4 game')
        drop_in.callback('x4lan_lobby_dropin', '6')             # 5 + 6 is too many: the players give way
        self.assertEqual((players.value()[1], drop_in.value()[1]), ('2', '6'))
        players.callback('x4lan_lobby_players', '4')            # 4 + 6 too: the drop-in slots give way
        self.assertEqual((players.value()[1], drop_in.value()[1]), ('4', '4'))
        drop_in.callback('x4lan_lobby_dropin', '0')
        players.callback('x4lan_lobby_players', '1')            # 1 player alone: one drop-in slot at least
        self.assertEqual((players.value()[1], drop_in.value()[1]), ('1', '1'))
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|1|1+1|X4 game')
        drop_in.callback('x4lan_lobby_dropin', '0')             # no drop-in slot: 2 players at least
        self.assertEqual((players.value()[1], drop_in.value()[1]), ('2', '0'))
        players.callback('x4lan_lobby_players', '5')
        name = self.row(g, 'x4lan_lobby_name')
        name.edit.handlers.onEditBoxDeactivated(None, ' Coop | run\n', True, True)
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5|Coop   run')   # no '|' or line break in a field
        name.edit.handlers.onTextChanged(None, 'A' * 39 + '\u00e9')         # 41 bytes: the last character does not fit
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|1|5|' + 'A' * 39)
        # nothing starts outside the start phases
        self.state(lua, HOSTING)
        before = len(self.requests(g))
        for row_id in ('x4lan_lobby_host', 'x4lan_lobby_joincode', 'x4lan_lobby_join', 'x4lan_lobby_browse'):
            next(r for r in self.rows(g) if r.id == row_id).callback()
        self.assertEqual(len(self.requests(g)), before)
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_continue_a_game_rows_choose_the_save(self):
        """The rows of a menu without X4's frame: per saved game its Continue row (name, newest save's time, the chosen
        save) and a Save dropdown row with every save; Continue sends the chosen one."""
        import json
        import sys
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import lobby as launcher_lobby
        states = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
        row = next(r for r in states if r['name'] == 'idle-saved-games')
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        lua, g = self.start()
        self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', row['lines'], **fields) + ' end)()')
        self.open(g)
        # Compact list: 1 pick row per saved game, a single Continue panel for the selected one: Players open right under
        # the chosen save, what few need (Play as) behind Save options
        self.assertIn('x4lan_lobby_continue_pick1', self.ids(g))
        self.assertIn('x4lan_lobby_continue_pick3', self.ids(g))
        self.assertEqual(self.ids(g).count('x4lan_lobby_continue_players'), 1)
        self.assertNotIn('x4lan_lobby_continue_slot', self.ids(g))
        first = self.row(g, 'x4lan_lobby_continue')
        self.assertEqual(first.name, 'X4 game (Today 12:08): Saved: The_Void, terran1 · Shared company · Player 1, Player 2 · '
                                     'played 0:18 · saved 2026-12-03 12:08 (The_Void)')   # no table of starts here: the id
        # Select game 3 from the compact list -> its checkpoints appear in the single details panel
        self.row(g, 'x4lan_lobby_continue_pick3').callback()
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)
        self.open(g)
        picker = self.row(g, 'x4lan_lobby_continue_save')
        choices, current = picker.value()
        options = [choices[i] for i in range(1, len(choices) + 1)]
        self.assertEqual(current, '0b64f7efb5c9bfa2')
        self.assertEqual(options[1].text, 'Autosave · 2 players · played 0:10 · 1 Dec 19:22')
        self.assertIsNone(options[1].text2)
        picker.callback('x4lan_lobby_continue_save', '6ad259f6f154f860')
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_continue_save').value()[1], '6ad259f6f154f860')
        self.assertIn('played 0:10 · saved 2026-12-01 19:22 (Autosave)', self.row(g, 'x4lan_lobby_continue').name)
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|6ad259f6f154f860|X4 game')
        self.row(g, 'x4lan_lobby_continue_pick1').callback()
        self.open(g)
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game')
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_the_saved_games_slots_by_player_and_your_name(self):
        """names-1 (10 Dec): the Continue rows say who sat in which slot and when it was last played (names from older saves
        too; a slot no save names: unknown), and the "Your name" row sends NAME|<text>. Made-up names."""
        import json
        import sys
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import lobby as launcher_lobby
        states = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
        row = next(r for r in states if r['name'] == 'idle-saved-games')
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        game = fields['saved_games'][0]
        for save in game['list']:
            save.update(names='PlayerOne, Player 2, Player 3', players=3, slot=1)
        game.update(names='PlayerOne, Player 2, Player 3', players=3, slot=1, slots=[
            {'slot': 1, 'name': 'PlayerOne', 'when': 'Today 21:40', 'own': True},
            {'slot': 2, 'name': 'PlayerTwo', 'when': '1 Dec 10:00', 'own': False},
            {'slot': 3, 'name': '', 'when': '', 'own': False}])
        fields['player_name'] = {'name': 'PlayerOne', 'source': 'steam', 'from': 'from Steam'}
        lua, g = self.start()
        self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', row['lines'], **fields) + ' end)()')
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_continue_who').name,
                         'Player 1: PlayerOne (you), last played today 21:40 · Player 2: PlayerTwo, last played 1 Dec 10:00 · '
                         'Player 3: unknown (an older save)')
        name = self.row(g, 'x4lan_lobby_playername')
        self.assertEqual(name.label.text, 'Your name (from Steam)')
        name.edit.handlers.onEditBoxActivated()
        name.edit.handlers.onTextChanged(None, 'Player\nOne B')
        name.edit.handlers.onEditBoxDeactivated(None, 'Player\nOne B', True, True)   # Enter
        self.assertEqual(self.requests(g)[-1], 'NAME|Player One B')
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_a_saved_game_continued_by_more_players(self):
        """add-player (9 Dec): the Continue row's Players choice runs from the save's count to 8; with more, the new
        players' start (default the game's own) and the note; CONTINUE carries |players=N[|start=ID]."""
        import json
        import sys
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import lobby as launcher_lobby
        states = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
        row = next(r for r in states if r['name'] == 'idle-saved-games')
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        fields['host_starts'] = [{'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'default': True},
                                 {'id': 'x4ep1_gamestart_fight', 'label': 'Fight'}]
        lua, g = self.start()
        self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', row['lines'], **fields) + ' end)()')
        self.open(g)
        ids = self.ids(g)                                               # open by itself, nothing pressed: right under the save
        self.assertEqual(ids[ids.index('x4lan_lobby_continue_players') - 1], 'x4lan_lobby_continue_save')
        self.assertEqual(ids[ids.index('x4lan_lobby_continue_players') + 1], 'x4lan_lobby_continue_who')
        self.assertNotIn('x4lan_lobby_continue_start', self.ids(g))   # the saved players: no start to choose
        players = self.row(g, 'x4lan_lobby_continue_players')
        choices, current = players.value()
        self.assertEqual(current, '2')
        self.assertEqual([choices[i].id for i in range(1, len(choices) + 1)], [str(k) for k in range(2, 9)])
        self.assertEqual((choices[1].text, choices[2].text, choices[7].text), ('2 players (as saved)', '3 players (1 new)', '8 players (6 new)'))
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game')   # as before
        players.callback('x4lan_lobby_continue_players', '9')        # beyond 8: not taken
        players.callback('x4lan_lobby_continue_players', '1')        # fewer than saved: not taken
        self.assertEqual(players.value()[1], '2')
        players.callback('x4lan_lobby_continue_players', '3')
        self.assertTrue(g.X4LAN_LOBBY.redraw_next)
        self.open(g)
        ids = self.ids(g)
        self.assertEqual(ids[ids.index('x4lan_lobby_continue_players') + 1], 'x4lan_lobby_continue_start')   # under it by itself
        start = self.row(g, 'x4lan_lobby_continue_start')
        starts, chosen = start.value()
        self.assertEqual(([starts[i].id for i in range(1, len(starts) + 1)], chosen),
                         (['own', 'x4ep1_gamestart_discover', 'x4ep1_gamestart_fight'], 'own'))
        self.assertIn('Anyone new joins with the same code', self.row(g, 'x4lan_lobby_continue_new').name)
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game|players=3')
        start.callback('x4lan_lobby_continue_start', 'x4ep1_gamestart_fight')
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game|players=3|start=x4ep1_gamestart_fight')
        self.row(g, 'x4lan_lobby_continue_pick3').callback()                 # another game: its own choice (the saved players)
        self.open(g)
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game'.replace('dc0ef418260250da',
                         self.requests(g)[-1].split('|')[2]))
        self.assertNotIn('players=', self.requests(g)[-1])
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_new_players_are_offered_only_starts_they_can_take(self):
        """A save begun with a start no new player can take (the launcher's new_why, milestone.py's own check): neither the
        game's own start nor that one is offered, the first offer is a start that works and Continue names it; a mod's
        galaxy: a start near the game's leads. A save whose own start works, or is not in the list, keeps it in front.
        What is not offered stands greyed behind the others with its reason, and a click on it changes nothing."""
        import json
        import sys
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import lobby as launcher_lobby
        states = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
        row = next(r for r in states if r['name'] == 'idle-saved-games')
        why = 'new players cannot start with it: it begins docked or on foot'
        starts = [{'id': 'x4ep1_gamestart_fight', 'label': 'Fight'},
                  {'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'default': True},
                  {'id': 'custom_budgeted', 'label': 'Custom', 'new_why': why},
                  {'id': 'mod_near', 'label': 'Near', 'galaxy': True, 'mod': 'a', 'near': ['x4ep1_gamestart_fight'], 'new_why': why},
                  {'id': 'mod_host', 'label': 'Host', 'galaxy': True, 'mod': 'a'},
                  {'id': 'mod_shape', 'label': 'Shape', 'galaxy': True, 'mod': 'a', 'players_why': 'a part this reader does not know'},
                  {'id': 'mod_far', 'label': 'Far', 'galaxy': True, 'mod': 'a', 'universe': 'far_macro', 'others': True},
                  {'id': 'mod_all', 'label': 'All', 'galaxy': True, 'mod': 'a', 'players': True, 'copies': 'a copy each'}]
        discover, fight = 'x4ep1_gamestart_discover', 'x4ep1_gamestart_fight'
        greyed = {'custom_budgeted': why, 'mod_near': why, 'mod_host': 'Only the host of a new game',
                  'mod_shape': 'a part this reader does not know', 'mod_far': 'Another galaxy than this game',
                  'lesson': 'Not offered for multiplayer yet: a tutorial'}
        for start, offered in (('custom_budgeted', [discover, fight, 'mod_all']), ('mod_near', [fight, discover, 'mod_all']),
                               (discover, ['own', fight, discover, 'mod_all']), ('gone_start', ['own', fight, discover, 'mod_all'])):
            with self.subTest(start=start):
                fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
                fields['host_starts'] = starts
                fields['host_starts_greyed'] = [{'id': 'lesson', 'label': 'Lesson', 'why': 'a tutorial'}]
                fields['saved_games'] = [dict(fields['saved_games'][0], start=start)]
                lua, g = self.start()
                self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', row['lines'], **fields) + ' end)()')
                self.open(g)
                if 'x4lan_lobby_continue_players' not in self.ids(g):
                    self.row(g, 'x4lan_lobby_continue_options').callback()
                    self.open(g)
                self.row(g, 'x4lan_lobby_continue_players').callback('x4lan_lobby_continue_players', '4')
                self.open(g)
                choices, chosen = self.row(g, 'x4lan_lobby_continue_start').value()
                shown = [choices[i] for i in range(1, len(choices) + 1)]
                self.assertEqual(([c.id for c in shown if c.active is not False], chosen), (offered, offered[0]))
                rest = {c.id: c.mouseovertext for c in shown if c.active is False}
                self.assertEqual([c.active for c in shown], [None] * len(offered) + [False] * len(greyed))   # behind the others
                self.assertEqual(set(rest), {'x4lan_greyed_' + one for one in greyed})
                for one, reason in greyed.items():
                    self.assertIn(reason, rest['x4lan_greyed_' + one])
                self.assertIn('stations and further ships', next(c for c in shown if c.id == 'mod_all').mouseovertext)
                mine, same = self.row(g, 'x4lan_lobby_continue_start_4').value()
                mine = [mine[i] for i in range(1, len(mine) + 1)]
                self.assertEqual(([c.id for c in mine if c.active is not False], same), (['same', *offered], 'same'))
                self.assertEqual({c.id for c in mine if c.active is False}, set(rest))
                self.row(g, 'x4lan_lobby_continue_start').callback('x4lan_lobby_continue_start', 'x4lan_greyed_mod_near')
                self.row(g, 'x4lan_lobby_continue').callback()      # the first offer untouched
                self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game|players=4'
                                 + ('' if offered[0] == 'own' else '|start=' + offered[0]))
                self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_the_starts_offered_are_those_of_the_saves_own_mods(self):
        """28 Dec: the list was the Host form's, whatever mods the save was made with. The page asks once for each save shown
        with new players; until the launcher answered it says so and shows what it has."""
        import json
        import sys
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import lobby as launcher_lobby
        states = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
        row = next(r for r in states if r['name'] == 'idle-saved-games')
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        fields['host_starts'] = [{'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'default': True},
                                 {'id': 'other_mods', 'label': 'Other', 'galaxy': True, 'mod': 'b', 'players': True}]
        fields['saved_games'] = [dict(fields['saved_games'][0], start='eod_x')]
        save = fields['saved_games'][0]['id']
        eod = {'id': 'eod_x', 'label': 'Eod', 'galaxy': True, 'mod': 'a', 'players': True, 'copies': 'a copy each'}

        def offered(given, stamp):
            self.state(lua, '(function() ' + launcher_lobby.state_text(stamp, 'idle', row['lines'], **dict(fields, **given)) + ' end)()')
            self.open(g)
            choices, _ = self.row(g, 'x4lan_lobby_continue_start').value()
            choices = [choices[i] for i in range(1, len(choices) + 1)]
            note = self.row(g, 'x4lan_lobby_continue_starts').name if 'x4lan_lobby_continue_starts' in self.ids(g) else None
            return [c.id for c in choices if c.active is not False], [c.id for c in choices if c.active is False], note
        lua, g = self.start()
        self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', row['lines'], **fields) + ' end)()')
        self.open(g)
        self.assertFalse([r for r in self.requests(g) if r.startswith('SAVESTARTS')])   # nobody new: nothing to ask
        self.row(g, 'x4lan_lobby_continue_players').callback('x4lan_lobby_continue_players', '3')
        first = offered({}, 2)
        self.assertEqual(first[0], ['own', 'x4ep1_gamestart_discover', 'other_mods'])
        self.assertIn('Reading the starts', first[2])
        mine = {'save_starts': {'save': save, 'starts': [fields['host_starts'][0], eod],
                                'greyed': [{'id': 'lesson', 'label': 'L', 'why': 'a tutorial'}]}}
        self.assertEqual(offered(mine, 3), (['own', 'x4ep1_gamestart_discover', 'eod_x'], ['x4lan_greyed_lesson'], None))
        self.assertEqual(offered({'save_starts': {'save': save, 'same': True}}, 4), (first[0], [], None))
        self.assertIn('Reading', offered({'save_starts': {'save': 'f' * 16, 'same': True}}, 5)[2])   # another save's answer
        self.assertEqual(offered({'save_starts': {'save': save, 'why': 'Gone is not on this PC.'}}, 6)[2], 'Gone is not on this PC.')
        self.assertEqual([r for r in self.requests(g) if r.startswith('SAVESTARTS')], ['SAVESTARTS|' + save])
        lua.execute('local was=X4LAN_LOBBY.now();X4LAN_LOBBY.now=function() return was+60 end')
        self.assertIn('Reading', offered({'save_starts': {'save': save, 'reading': True}}, 7)[2])   # heard: not asked again
        self.assertEqual(len([r for r in self.requests(g) if r.startswith('SAVESTARTS')]), 1)
        offered({}, 8)                                          # another round of a kept X4: its launcher knows nothing of it
        self.assertEqual(len([r for r in self.requests(g) if r.startswith('SAVESTARTS')]), 2)
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_new_players_each_with_a_start_and_when_they_join(self):
        """add-player 3 (9 Dec): under a game its players by slot with who last played each; with two new players each
        has its own start (Same as above by default) and New players join: at the start (the default), or while the game
        runs, which follows the Host form's drop-in switch (greyed while drop-in joins are off). CONTINUE carries
        |starts=K:ID and |open=K,K."""
        import json
        import sys
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import lobby as launcher_lobby
        states = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
        row = next(r for r in states if r['name'] == 'idle-saved-games')
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        fields['host_starts'] = [{'id': 'x4ep1_gamestart_discover', 'label': 'Discover', 'default': True},
                                 {'id': 'x4ep1_gamestart_fight', 'label': 'Fight'}]
        for save in fields['saved_games'][0]['list']:
            save.update(names='Ana, Ben', players=2, slot=1)
        fields['saved_games'][0].update(names='Ana, Ben', players=2, slot=1)
        lua, g = self.start()
        self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', row['lines'], **fields) + ' end)()')
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_continue_who').name, 'Player 1: Ana (you) · Player 2: Ben')
        self.row(g, 'x4lan_lobby_continue_players').callback('x4lan_lobby_continue_players', '4')
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_continue_who').name,
                         'Player 1: Ana (you) · Player 2: Ben · Player 3: new · Player 4: new')
        own = self.row(g, 'x4lan_lobby_continue_start_4')
        choices, chosen = own.value()
        self.assertEqual((choices[1].id, chosen), ('same', 'same'))
        own.callback('x4lan_lobby_continue_start_4', 'x4ep1_gamestart_fight')
        join = self.row(g, 'x4lan_lobby_continue_join')
        self.assertEqual(join.value()[1], 'start')
        g.X4LAN_LOBBY.drop_in = False                                      # drop-in joins off
        self.open(g)
        join = self.row(g, 'x4lan_lobby_continue_join')
        self.assertFalse(join.selectable())
        join.callback('x4lan_lobby_continue_join', 'running')
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|dc0ef418260250da|X4 game|players=4|starts=4:x4ep1_gamestart_fight')
        g.X4LAN_LOBBY.drop_in = True                                       # the switch on: they may join while it runs
        self.open(g)
        join = self.row(g, 'x4lan_lobby_continue_join')
        self.assertTrue(join.selectable())
        join.callback('x4lan_lobby_continue_join', 'running')
        self.open(g)
        self.assertIn('Player 4: new, joins while the game runs', self.row(g, 'x4lan_lobby_continue_who').name)
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertEqual(self.requests(g)[-1],
                         'CONTINUE|0|dc0ef418260250da|X4 game|players=4|starts=4:x4ep1_gamestart_fight|open=3,4')
        from lockstep.launcher import netplay
        parsed = netplay.parse_request(self.requests(g)[-1])
        self.assertEqual((parsed.players, parsed.starts, parsed.open_slots), (4, ((4, 'x4ep1_gamestart_fight'),), (3, 4)))
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_continue_play_as_another_player_of_the_save(self):
        """9 Dec (slot select): the host's Play as on a save of 2+ players: its own player by default (CONTINUE without
        slot=), another one sends slot=K; the choices name the save's players."""
        import json
        import sys
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import lobby as launcher_lobby
        states = json.loads((ROOT / 'tools/dev/page_preview_states.json').read_text(encoding='utf-8'))
        row = next(r for r in states if r['name'] == 'idle-saved-games')
        fields = {k: v for k, v in row.items() if k not in ('name', 'phase', 'lines')}
        saves = fields['saved_games'][0]['list']
        for save in saves:
            save.update(names='Ana, Ben, Player 3', players=3, slot=2)
        lua, g = self.start()
        self.state(lua, '(function() ' + launcher_lobby.state_text(1, 'idle', row['lines'], **fields) + ' end)()')
        self.open(g)
        self.row(g, 'x4lan_lobby_continue_options').callback()
        self.open(g)
        picker = self.row(g, 'x4lan_lobby_continue_slot')
        choices, current = picker.value()
        self.assertEqual([choices[i].text for i in range(1, len(choices) + 1)], ['Player 1 (Ana)', 'Player 2 (Ben)', 'Player 3'])
        self.assertEqual(current, '2')                              # the save's own player
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertNotIn('slot=', self.requests(g)[-1])
        picker.callback('x4lan_lobby_continue_slot', '3')
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_continue_slot').value()[1], '3')
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertTrue(self.requests(g)[-1].endswith('|slot=3'), self.requests(g)[-1])
        picker.callback('x4lan_lobby_continue_slot', '2')          # back to its own: no slot= again
        self.row(g, 'x4lan_lobby_continue').callback()
        self.assertNotIn('slot=', self.requests(g)[-1])
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_drop_in_joins_are_off_in_this_version(self):
        """0.24.1: a drop-in session made by the release diverged for the joiner from T+1 (k=6 and k=1). The Host form's
        drop-in choice stays at 0, greyed out with its note; HOST and CONTINUE never carry drop-in slots; one switch
        (X4LAN_LOBBY.drop_in) turns them on again."""
        lua, g = self.start()
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}}")
        self.open(g)
        self.assertIs(g.X4LAN_LOBBY.drop_in, False)
        players = self.row(g, 'x4lan_lobby_players')
        choices, current = players.value()
        self.assertEqual(([choices[i].id for i in range(1, len(choices) + 1)], current), ([str(k) for k in range(2, 9)], '2'))
        drop_in = self.row(g, 'x4lan_lobby_dropin')
        self.assertEqual(drop_in.value()[1], '0')
        self.assertFalse(drop_in.selectable())                     # greyed out
        self.assertEqual(drop_in.mouseOverText, 'Drop-in joins are turned off in this version while we fix them')
        drop_in.callback('x4lan_lobby_dropin', '3')                 # a choice anyway: still none
        players.callback('x4lan_lobby_players', '1')                # no game of 1 player without drop-in slots
        self.assertEqual((players.value()[1], drop_in.value()[1]), ('2', '0'))
        players.callback('x4lan_lobby_players', '5')
        g.X4LAN_LOBBY.form.open = 2                                 # a form left with slots (an earlier choice)
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|0|5|X4 game')  # no '+<slots>'
        self.assertEqual(g.X4LAN_LOBBY.form.open, 0)
        g.X4LAN_LOBBY.form.players, g.X4LAN_LOBBY.form.open = 1, 1  # 1 player + 1 slot left over: a 2-player game
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|0|2|X4 game')
        g.X4LAN_LOBBY.form.open = 3
        g.X4LAN_LOBBY.continue_game(lua.eval("{id = '0123456789abcdef', name = 'Friday coop'}"))
        self.assertEqual(self.requests(g)[-1], 'CONTINUE|0|0123456789abcdef|Friday coop')   # the save's players, no slots
        # the one-line re-enable: the choice and HOST's slots as before
        g.X4LAN_LOBBY.drop_in = True
        self.open(g)
        drop_in = self.row(g, 'x4lan_lobby_dropin')
        self.assertTrue(drop_in.selectable())
        self.assertNotEqual(drop_in.mouseOverText, 'Drop-in joins are turned off in this version while we fix them')
        self.assertEqual(len(self.row(g, 'x4lan_lobby_players').value()[0]), 8)
        drop_in.callback('x4lan_lobby_dropin', '2')
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|0|2+2|X4 game')
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    STARTS = ("host_starts = {{id = 'x4ep1_gamestart_discover', page = 1021, line = 400, label = 'The Untested Explorer', "
              "story = false, default = true}, {id = 'x4ep1_gamestart_terran1', page = 1021, line = 900, label = 'Terran Cadet', "
              "story = true}, {id = 'bad id!', label = 'not a start id'}}")
    # X4's ReadText: the player's language (a stand-in); a line X4 has no text for reads 'ReadText<page>-<line>'
    READ_TEXT = ("\nfunction ReadText(page, line) if page == 1021 and line == 900 then return 'Terranischer Kadett' end "
                 "return 'ReadText' .. page .. '-' .. line end\n")

    def test_the_start_of_a_hosted_game(self):
        lua, g = self.start(extra=self.READ_TEXT)
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}, " + self.STARTS + "}")
        self.open(g)
        ids = self.ids(g)
        self.assertEqual(ids[ids.index('x4lan_lobby_dropin') + 1:ids.index('x4lan_lobby_dropin') + 3],
                         ['x4lan_lobby_start', 'x4lan_lobby_company'])       # between the drop-in slots and the company
        start = self.row(g, 'x4lan_lobby_start')
        self.assertEqual((start.name, start.valuetype), ('Start', 'dropdown'))
        choices, current = start.value()
        rows = [choices[i] for i in range(1, len(choices) + 1)]
        # X4's own names: the game's text in the player's language, else the launcher's (English) label; no bad id
        self.assertEqual([(c.id, c.text) for c in rows], [('x4ep1_gamestart_discover', 'The Untested Explorer'),
                                                          ('x4ep1_gamestart_terran1', 'Terranischer Kadett')])
        self.assertEqual(current, 'x4ep1_gamestart_discover')               # the launcher's default
        self.assertIn('plays its story', rows[1].mouseovertext)
        self.assertNotIn('story', rows[0].mouseovertext)
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|0|2|X4 game|x4ep1_gamestart_discover')
        start.callback('x4lan_lobby_start', 'x4ep1_gamestart_terran1')
        start.callback('x4lan_lobby_start', 'x4ep1_gamestart_trade')        # not offered: unchanged
        start.callback()                                                    # the row selected without a choice
        self.assertEqual(start.value()[1], 'x4ep1_gamestart_terran1')
        self.open(g)
        self.assertIn('plays its story', self.row(g, 'x4lan_lobby_start').mouseOverText)
        self.row(g, 'x4lan_lobby_players').callback('x4lan_lobby_players', '3')
        self.row(g, 'x4lan_lobby_dropin').callback('x4lan_lobby_dropin', '1')   # drop-in joins off (0.24.1): stays 0
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|0|3|X4 game|x4ep1_gamestart_terran1')
        # the chosen start stays while the list has it; a new list without it: the list's default again
        self.state(lua, "{stamp = 2, phase = 'browsing', lines = {}, host_starts = {{id = 'x4ep1_gamestart_fight', "
                        "label = 'The Dedicated Warrior', story = false}}}")
        self.open(g)
        self.assertEqual(self.row(g, 'x4lan_lobby_start').value()[1], 'x4ep1_gamestart_fight')   # no default: the first
        # outside the start phases nothing is chosen
        self.state(lua, HOSTING)
        self.assertNotIn('x4lan_lobby_start', self.ids(g) if self.open(g) else [])
        # without the launcher's list (an older launcher, no game data): no Start row, HOST as before
        self.state(lua, "{stamp = 3, phase = 'idle', lines = {}}")
        self.open(g)
        self.assertNotIn('x4lan_lobby_start', self.ids(g))
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.requests(g)[-1], 'HOST|0|3|X4 game')
        self.assertFalse(any('ERROR' in text for text in self.logs(g)), self.logs(g))

    def test_a_listed_game_names_its_start(self):
        lua, g = self.start(extra=self.READ_TEXT)
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}, " + self.STARTS + ", games = {"
                        "{id = 'g1', name = 'Cadets', players = 1, max = 2, state = 'lobby', compatible = true, "
                        "start = 'x4ep1_gamestart_terran1'},"
                        "{id = 'g2', name = 'Patriarch', players = 1, max = 2, state = 'lobby', compatible = true, "
                        "start = 'x4ep1_gamestart_split2'},"
                        "{id = 'g3', name = 'Odd', players = 1, max = 2, state = 'lobby', compatible = true, start = '../x'}}}")
        self.open(g)
        self.assertEqual([self.row(g, 'x4lan_lobby_game_' + k).name for k in ('g1', 'g2', 'g3')],
                         ['Cadets, 1/2, open, Terranischer Kadett',   # this PC's name of the start
                          'Patriarch, 1/2, open, split2',             # a start this PC cannot host: its id's short form
                          'Odd, 1/2, open'])                          # not a start id: left out
        # no ReadText (a test X4 without it): the launcher's label
        lua, g = self.start()
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}, " + self.STARTS + "}")
        self.open(g)
        choices = self.row(g, 'x4lan_lobby_start').value()[0]
        self.assertEqual(choices[2].text, 'Terran Cadet')

    def test_the_start_goes_through_the_helpers_pipes(self):
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}", extra='\npackage = nil\n' + self.READ_TEXT)
        g.helper_state = "return {stamp = 1, phase = 'idle', lines = {'Helper here.'}, " + self.STARTS + "}"
        g.X4LAN_LOBBY.drop_in = True                           # drop-in joins switched on, as a re-enable would (off in 0.24.1)
        self.frames(g, 40)
        self.open(g)
        self.row(g, 'x4lan_lobby_start').callback('x4lan_lobby_start', 'x4ep1_gamestart_terran1')
        self.row(g, 'x4lan_lobby_name').edit.handlers.onTextChanged(None, 'N' * 40)
        self.row(g, 'x4lan_lobby_players').callback('x4lan_lobby_players', '7')
        self.row(g, 'x4lan_lobby_dropin').callback('x4lan_lobby_dropin', '1')
        self.row(g, 'x4lan_lobby_public').callback()
        self.row(g, 'x4lan_lobby_host').callback()
        text = 'HOST|1|7+1|' + 'N' * 40 + '|x4ep1_gamestart_terran1'
        self.assertEqual(self.helper_requests(g)[-1], text)   # whole, under the 200 bytes of a spelled request
        self.assertLessEqual(len(text.encode()), 200)

    def test_public_and_lan_games(self):
        lua, g = self.start()
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}, games = {"
                        "{id = 'g1', name = 'Alpha', players = 2, max = 4, state = 'lobby', compatible = true, ping_ms = 40},"
                        "{id = 'g2', name = 'Beta', players = 1, max = 2, state = 'lobby', compatible = false},"
                        "{id = 'g3', name = 'Gamma', players = 4, max = 4, state = 'running', compatible = true}},"
                        "lan = {{index = 1, name = 'Den', players = 1, max = 2, compatible = true}}}")
        self.open(g)
        ids = self.ids(g)
        games = ids[ids.index('x4lan_lobby_browse') + 1:-len(REPORT_ROWS)]
        self.assertEqual(games, ['x4lan_lobby_game_g1', 'x4lan_lobby_game_g2', 'x4lan_lobby_game_g3', 'header', 'x4lan_lobby_lan_1'])
        alpha, beta, gamma = (self.row(g, 'x4lan_lobby_game_' + k) for k in ('g1', 'g2', 'g3'))
        den = self.row(g, 'x4lan_lobby_lan_1')
        self.assertEqual([alpha.name, beta.name, gamma.name, den.name],
                         ['Alpha, 2/4, open, 40 ms', 'Beta, 1/2, open (another release)',
                          'Gamma, 4/4, running (already started)', 'Den, 1/2'])   # 0.27.0: lobby joins only
        self.assertEqual([r.selectable() for r in (alpha, beta, gamma, den)], [True, False, False, True])
        for r in (alpha, beta, gamma, den):
            r.callback()
        self.assertEqual(self.requests(g)[-2:], ['JOINGAME|g1', 'JOINLAN|1'])
        # a running game with free drop-in slots: started and not joinable in 0.27.0 (lobby joins only); joinable again
        # when the launcher's one default turns drop-in joins on (netplay.DROP_IN_JOINS -> state field drop_in)
        delta = "{id = 'g5', name = 'Delta', players = 2, max = 4, state = 'started', open = 2, compatible = true}"
        for stamp, switch, name, joinable in ((3, '', 'Delta, 2/4, running (already started)', False),
                                              (4, 'drop_in = true, ', 'Delta, 2/4, running, 2 drop-in', True)):
            self.state(lua, f"{{stamp = {stamp}, phase = 'idle', lines = {{}}, {switch}games = {{{delta}}}, lan = {{}}}}")
            self.open(g)
            row = self.row(g, 'x4lan_lobby_game_g5')
            self.assertEqual((row.name, row.selectable()), (name, joinable))
        # empty lists, and a long list that is cut
        self.state(lua, "{stamp = 5, phase = 'idle', lines = {}, games = {}, lan = {}}")
        self.open(g)
        self.assertEqual((self.row(g, 'x4lan_lobby_game_none').name, self.row(g, 'x4lan_lobby_lan_none').name),
                         ('No public games right now.', 'No games found on this network.'))
        many = ', '.join(f"{{id = 'g{k}', name = 'Game {k}', players = 1, max = 2}}" for k in range(35))
        self.state(lua, "{stamp = 6, phase = 'browsing', lines = {}, games = {" + many + "}}")
        self.open(g)
        ids = self.ids(g)
        self.assertEqual(sum(i.startswith('x4lan_lobby_game_g') for i in ids), 30)
        self.assertEqual(self.row(g, 'x4lan_lobby_game_more').name, 'and 5 more')
        self.assertEqual(self.row(g, 'x4lan_lobby_lan_none').name, 'Looking for games...')
        self.row(g, 'x4lan_lobby_browse').callback()
        self.assertEqual(self.requests(g)[-1], 'BROWSE')

    def pipes(self, g, start=0):
        return [g.pipes[i][len(PIPE_PREFIX):] for i in range(start + 1, len(g.pipes) + 1)]

    def helper_requests(self, g):
        return [g.helper_requests[i] for i in range(1, len(g.helper_requests) + 1)]

    def spell(self, text):
        return ['tbegin'] + ['t' + digit for digit in text.encode('utf-8').hex()] + ['tend']

    def test_spelled_requests_in_protected_mode(self):
        lua, g = self.start("{pipe = 'x4mp-page', netplay = true}", extra='\npackage = nil\n')
        self.frames(g, 40)
        self.assertEqual(self.pipes(g)[-1], 'state')
        self.assertEqual(self.open(g)[0].name(), 'Helper here.')
        self.frames(g, 40)
        self.assertEqual(self.helper_requests(g), ['BROWSE'])   # the lists, once, when the open page shows them
        lobby = g.X4LAN_LOBBY
        # one request: begin, one open per hex digit of its bytes, end; nothing else
        count = len(g.pipes)
        lobby.request('START')
        self.assertEqual(self.pipes(g, count), ['tbegin', 't5', 't3', 't5', 't4', 't4', 't1', 't5', 't2', 't5', 't4', 'tend'])
        # a typed name with a character outside ASCII: its UTF-8 bytes (c3 a9), digit by digit
        self.row(g, 'x4lan_lobby_name').edit.handlers.onTextChanged(None, 'Caf\u00e9')
        count = len(g.pipes)
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertEqual(self.pipes(g, count), self.spell('HOST|0|2|Caf\u00e9'))
        self.assertEqual(self.pipes(g, count)[-5:], ['tc', 't3', 'ta', 't9', 'tend'])
        self.assertEqual(self.helper_requests(g)[-1], 'HOST|0|2|Caf\u00e9')
        # Join (clipboard) and the start picker's JOIN<k> keep their pipe names; every other request is spelled
        count = len(g.pipes)
        self.row(g, 'x4lan_lobby_join').callback()
        lobby.request('JOIN3')
        self.assertEqual(self.pipes(g, count), ['join', 'join3'])
        count = len(g.pipes)
        self.row(g, 'x4lan_lobby_code').edit.handlers.onEditBoxDeactivated(None, 'K7QX-3FNA', True, True)
        digits = self.pipes(g, count)[1:-1]
        self.assertTrue('tb' in digits and 'te' in digits)    # K is 4b, N is 4e: digits, never the begin or end marks
        self.assertEqual(self.helper_requests(g)[-1], 'JOINCODE|K7QX-3FNA')
        for text in ('JOINGAME|g1', 'JOINLAN|2', 'CANCEL', 'COPY', 'LEAVE'):
            lobby.request(text)
        self.assertEqual(self.helper_requests(g)[-6:], ['JOINCODE|K7QX-3FNA', 'JOINGAME|g1', 'JOINLAN|2', 'CANCEL', 'COPY', 'LEAVE'])
        # a busy pipe is opened again; the helper still gets the request whole
        g.busy.t3 = 2
        count = len(g.pipes)
        lobby.request('START')
        self.assertEqual(self.helper_requests(g)[-1], 'START')
        self.assertEqual(self.pipes(g, count).count('t3'), 3)
        # at most 200 bytes
        count = len(g.pipes)
        lobby.request('JOINCODE|' + 'x' * 191)
        self.assertEqual((len(g.pipes) - count, self.helper_requests(g)[-1]), (402, 'JOINCODE|' + 'x' * 191))
        count = len(g.pipes)
        lobby.request('JOINCODE|' + 'x' * 192)
        self.assertEqual(len(g.pipes), count)
        self.assertTrue(any(t.startswith('[X4LAN] LOBBY REQUEST_UNSENT JOINCODE: it is longer than 200 bytes') for t in self.logs(g)))
        self.assertEqual(g.X4LAN_LOBBY.state.phase, 'error')   # the page says so (#130), and names Send report
        self.assertIn('press Send report', g.X4LAN_LOBBY.state.lines[3])
        self.frames(g, 1)
        # the end's answer is the state now: the page shows it at the next frame
        refreshes = g.menu.refreshes
        g.te_state = "return {stamp = 9, phase = 'hosting', lines = {'Hosting'}, code = 'K7QX-3FNA', host = true}"
        self.row(g, 'x4lan_lobby_host').callback()
        self.frames(g, 1)
        self.assertEqual((g.X4LAN_LOBBY.state.stamp, g.menu.refreshes), (9, refreshes + 1))
        self.assertIn('x4lan_lobby_copy', self.ids(g))
        # the helper goes away: a request stops at its begin, and the page says so
        g.helper_state = None
        count = len(g.pipes)
        lobby.request('START')
        self.assertEqual(self.pipes(g, count), ['tbegin'] * 100)
        self.assertTrue(any(t.startswith('[X4LAN] LOBBY REQUEST_UNSENT START: no helper answers: cannot open') for t in self.logs(g)))
        self.frames(g, 40 * 3)
        self.assertEqual(self.rows(g)[0].name(), 'The multiplayer helper is not running.')
        self.assertEqual(self.rows(g)[1].name(), 'Start the multiplayer helper from the Windows Start menu, then open this page again.')

    def test_server_pages_keep_their_pipe_names(self):
        lua, g = self.start("{pipe = 'x4mp-page', server = true}", extra='\npackage = nil\n')
        for text in ('JOIN', 'JOIN4', 'CANCEL'):
            g.X4LAN_LOBBY.request(text)
        self.assertEqual(self.pipes(g), ['join', 'join4', 'cancel'])
        self.assertEqual(self.helper_requests(g), [])

    def test_a_replacement_menu_as_kuertees_ui_extensions(self):
        lua, g = self.start(menu=KUERTEE)
        self.frames(g, 5)
        self.assertFalse(g.X4LAN_LOBBY.installed)                 # the replacement registers its menu later
        lua.execute('table.insert(Menus, late_menu)')
        self.frames(g, 1)
        self.assertTrue(g.X4LAN_LOBBY.installed)
        g.menu.submenuHandler('main')
        self.assertEqual(self.ids(g), ['continue', 'multiplayer', 'line', 'x4lan_lobby', 'settings', 'quit'])
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {'ready'}}")
        self.open(g)
        self.assertEqual(self.ids(g), LINES + START_ROWS + REPORT_ROWS)   # the other mod's row is not on this page
        self.row(g, 'x4lan_lobby_code').edit.handlers.onEditBoxDeactivated(None, 'K7QX3FNA', True, True)
        self.assertEqual(self.requests(g)[-1], 'JOINCODE|K7QX3FNA')
        g.menu.refresh()
        self.assertEqual(self.ids(g), LINES + START_ROWS + REPORT_ROWS)
        g.menu.submenuHandler('multiplayer')                       # the stock page and the other mod's row are left alone
        self.assertEqual(self.ids(g), ['multiplayer_server', 'lobby', 'other_mod_row'])
        self.assertIn('multiplayer', list(g.pre_pages.values()))
        self.assertFalse(any('ERROR' in t for t in self.logs(g)), self.logs(g))

    def test_a_menu_without_its_functions_is_left_as_it_is(self):
        lua, g = self.start(extra='\nmenu.displayOptions = nil\nstock_row, stock_handler = menu.displayOption, menu.submenuHandler\n')
        self.frames(g, 5)
        refusals = [t for t in self.logs(g) if 'MENU_REFUSED' in t]
        self.assertEqual(refusals, ['[X4LAN] LOBBY MENU_REFUSED why=no_menu_functions'])
        self.assertFalse(g.X4LAN_LOBBY.installed)
        self.assertTrue(lua.eval('menu.displayOption == stock_row and menu.submenuHandler == stock_handler'))

    def test_failures_while_drawing_stay_out_of_the_menu(self):
        # the menu's row function fails on dropdowns: that row is left out, the rest is drawn
        lua, g = self.start(extra="""
local row = menu.displayOption
function menu.displayOption(ftable, option, numCols)
 if option.valuetype == 'dropdown' then error('no dropdowns here') end
 return row(ftable, option, numCols)
end
""")
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}}")
        self.open(g)
        self.assertEqual(self.ids(g), LINES + [i for i in START_ROWS if i not in ('x4lan_lobby_players', 'x4lan_lobby_dropin', 'x4lan_lobby_company',
                                                                             'x4lan_lobby_relations', 'x4lan_lobby_seta', 'x4lan_lobby_p2p')]
                         + REPORT_ROWS)
        self.assertTrue(any('DRAW_ERROR x4lan_lobby_players' in t for t in self.logs(g)))
        self.assertTrue(any('DRAW_ERROR x4lan_lobby_dropin' in t for t in self.logs(g)))
        self.assertTrue(any('DRAW_ERROR x4lan_lobby_company' in t for t in self.logs(g)))
        self.assertTrue(any('DRAW_ERROR x4lan_lobby_seta' in t for t in self.logs(g)))
        self.assertTrue(any('DRAW_ERROR x4lan_lobby_p2p' in t for t in self.logs(g)))
        # a state that breaks the rows: the lines are drawn
        lua.execute("X4LAN_LOBBY.state = setmetatable({phase = 'idle'}, {__index = function(_, key) error('bad state ' .. key) end})")
        self.open(g)
        self.assertEqual(self.ids(g), ['header'] * 6)
        self.assertTrue(any(t.startswith('[X4LAN] LOBBY DRAW_ERROR rows') for t in self.logs(g)))
        # a table that cannot make edit boxes: their plain rows instead, said once
        lua, g = self.start(extra='\nfunction new_table() return {} end\n')
        self.state(lua, "{stamp = 1, phase = 'idle', lines = {}}")
        self.open(g)
        self.open(g)
        self.assertEqual(self.ids(g), LINES + START_ROWS + REPORT_ROWS)
        self.assertEqual(self.row(g, 'x4lan_lobby_code').name, 'Typing is not available here: copy the code, then use the clipboard row')
        self.assertEqual(sum('EDIT_UNAVAILABLE' in t for t in self.logs(g)), 1)
        # a button whose action fails does not raise into X4's menu
        lua.execute("X4LAN_LOBBY.form.players = nil")
        self.row(g, 'x4lan_lobby_host').callback()
        self.assertTrue(any('ACTION_ERROR x4lan_lobby_host' in t for t in self.logs(g)))


if __name__ == '__main__':
    unittest.main()
