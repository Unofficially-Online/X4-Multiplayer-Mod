"""The in-session multiplayer menu (tools/dev/native_gate_probe.lua, native_gate_mp_menu): its block runs against a fake
X4 options menu that draws its pages as X4's gameoptions.lua does (X4's UI has no debug library)."""
from pathlib import Path
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
PROBE = (ROOT / 'tools/dev/native_gate_probe.lua').read_text(encoding='utf-8')
START = PROBE.index('-- In-session multiplayer menu')
END = PROBE.index("SetScript('onUpdate',function()", START)
BLOCK = PROBE[START:END]

SETUP = r"""
logs, stops, active = {}, 0, 1
gate = {poll=function() return {active=active, issued=1830} end, stop=function() stops=stops+1; active=0; return true end}
cfg = {slot='p2', native_gate_tick_hz=30, host='127.0.0.1', port=47000}
clients = 2
function log(text) logs[#logs+1]=text end
-- The lobby's side: DebugError rows are the requests; loadfile serves files[path] (the state file or a helper's pipe).
requests, files, opened, refreshes = {}, {}, {}, 0
function DebugError(text) requests[#requests+1]=text end
function loadfile(path)
  opened[#opened+1]=path
  if not files[path] then return nil, 'cannot open '..path end
  return loadstring(files[path])
end
-- As X4's gameoptions.lua: a local option table, the page function draws a page's rows through the row function, the
-- submenu handler draws any page the table holds.
local config = {optionDefinitions={main={{id='continue'},{id='multiplayer'},{id='line'},{id='settings'},{id='quit'}},
  multiplayer={name='Multiplayer', {id='multiplayer_server'}, {id='lobby'}}}}
local options = {name='OptionsMenu', isStartmenu=false}
drawn = {}
function options.displayOption(ftable, option) drawn[#drawn+1]=option end
function options.displayOptions(p)
  options.currentOption=p; drawn={}
  for _,o in ipairs(config.optionDefinitions[p]) do options.displayOption({}, o) end
end
function options.submenuHandler(p) if config.optionDefinitions[p] then options.displayOptions(p) end end
function options.refresh() refreshes=refreshes+1; options.submenuHandler(options.currentOption) end
Menus = {{name='MapMenu'}, options}
menu = options
"""
STATE_FILE = './extensions/x4_lan_lab/lobby/state.lua'
STATE = ("return {stamp = 7, phase = 'session', lines = {'You are player 2 of 2.'}, code = 'K7QX-3FNA', "
         "network = {mode = 'direct', mapping = 'upnp', public_ip_known = true, ping_ms = 38}, "
         "players = {{slot = 1, ready = true, host = true}, {slot = 2, ready = true}}}")


class MpMenu(unittest.TestCase):
    def run_block(self, setup=SETUP, cfg_extra=''):
        lua = LuaRuntime()
        # the probe's session clock in start-rate steps (ticklog.save_clock): the step at a fixed rate, unless a test moves it
        lua.execute('ticklog = {save_clock = function(tick) return clock or tick end}')
        lua.execute(setup + cfg_extra)
        install, state, line, leave, tick = lua.execute(
            BLOCK + '\nreturn mp_menu.install, mp_menu, mp_menu.line, mp_menu.leave, mp_menu.tick')
        self.tick = tick
        return lua, install, state, line, leave

    def rows(self, g):
        return [g.drawn[i] for i in range(1, len(g.drawn) + 1)]

    def test_streamline_lobby_still_keeps_x4_open(self):
        lua, _, menu, _, _ = self.run_block(cfg_extra='; cfg.lobby={}; cfg.native_gate_inplace_left=8')
        lua.execute('function log() end')
        for name in ('status_value(name,tick,value,missing', 'status(name,tick,getter,missing'):
            start = PROBE.index('function ticklog.' + name)
            lua.execute(PROBE[start:PROBE.index('\nend', start) + 4])
        words = 'X4 closes and comes back by itself'
        lua.execute("ticklog.status('RENDER_MIDSTEP',1,function() return 'armed=1 sl=0000 tokens=0' end)")
        self.assertIn('stays open', menu.inplace_words(words))
        lua.execute("ticklog.status('RENDER_MIDSTEP',3,function() return 'armed=1 sl=1000 tokens=1' end)")
        self.assertIn('stays open', menu.inplace_words(words))

    def requests(self, g):
        return [g.requests[i] for i in range(1, len(g.requests) + 1)]

    def opened(self, g):
        return [g.opened[i] for i in range(1, len(g.opened) + 1)]

    def ticks(self, n):
        for _ in range(n):
            self.tick()

    def test_lobby_state_players_code_network_refresh_and_leave(self):
        lua, install, state, line, leave = self.run_block(cfg_extra="; cfg.lobby = {files = {}, session = true}")
        g = lua.globals()
        g.files[STATE_FILE] = STATE
        install()
        g.menu.submenuHandler('x4lan_mp')
        rows = self.rows(g)
        self.assertEqual([r.id for r in rows], ['header'] * 5 + ['x4lan_mp_network', 'x4lan_mp_copy', 'header',
                                                                 'x4lan_mp_player1', 'x4lan_mp_player2', 'line', 'x4lan_mp_leave',
                                                                 'header', 'x4lan_mp_report'])
        self.assertEqual(rows[0].name(), 'You are player 2 of 2')     # the lines of before stay
        self.assertEqual([r.name for r in rows[5:10]], ['Connection: direct (UPnP), ping 38 ms', 'Join code: K7QX-3FNA',
                                                        'Players', 'Player 1 (host)', 'Player 2 (you)'])
        rows[6].callback()
        self.assertEqual(self.requests(g)[-1], '[X4LAN] LOBBY REQUEST COPY')
        # while the page is open the state is read every few seconds; the page is drawn again when it changed
        reads = self.opened(g).count(STATE_FILE)
        self.ticks(149)
        self.assertEqual(self.opened(g).count(STATE_FILE), reads)
        self.ticks(1)
        self.assertEqual((self.opened(g).count(STATE_FILE), g.refreshes), (reads + 1, 0))   # the same stamp: not drawn again
        g.files[STATE_FILE] = "return {stamp = 8, phase = 'session', code = 'K7QX-3FNA', network = {mode = 'relay', ping_ms = 81.6}, " \
                              "players = {{slot = 1, host = true}, {slot = 2}, {slot = 3}}}"
        self.ticks(150)
        self.assertEqual(g.refreshes, 1)
        rows = self.rows(g)
        self.assertEqual(rows[5].name, "Connection: through the server's relay, ping 82 ms")
        self.assertEqual([r.id for r in rows].count('x4lan_mp_player3'), 1)
        g.files[STATE_FILE] = "return {stamp = 8.5, phase = 'session', code = '', network = {mode = 'lan', alone = true}, players = {{slot = 1, host = true}}}"
        self.ticks(150)
        alone = self.rows(g)   # a host who started a continued game alone: no code to give away, and why
        self.assertEqual((g.refreshes, alone[5].name), (2, 'You play alone: nobody can join this round'))
        self.assertNotIn('x4lan_mp_copy', [r.id for r in alone])
        g.files[STATE_FILE] = "return {stamp = 8.6, phase = 'session', code = 'K7QX-3FNA', network = {mode = 'lan', alone = true, room = true}, " \
                              "players = {{slot = 1, host = true}}}"
        self.ticks(150)
        waits = self.rows(g)   # alone, and a friend may come by the waiting room: the code is there to give away
        self.assertEqual((g.refreshes, waits[5].name), (3, 'You play alone until a friend joins'))
        self.assertIn('x4lan_mp_copy', [r.id for r in waits])
        g.files[STATE_FILE] = "return {stamp = 8.75, phase = 'session', code = 'K7QX-3FNA', network = {mode = 'relay', ping_ms = 81.6}, " \
                              "players = {{slot = 1, host = true}, {slot = 2}, {slot = 3}}}"
        self.ticks(150)
        g.files[STATE_FILE] = 'return {stamp = 9, pha'             # being replaced: the last state stays
        self.ticks(150)
        self.assertEqual((g.refreshes, self.rows(g)[5].name), (4, "Connection: through the server's relay, ping 82 ms"))
        # a closed page reads nothing
        g.menu.submenuHandler('main')
        reads = self.opened(g).count(STATE_FILE)
        self.ticks(300)
        self.assertEqual(self.opened(g).count(STATE_FILE), reads)
        # Leave: the gate stops and the launcher hears LEAVE
        leave()
        self.assertEqual(g.stops, 1)
        self.assertEqual(self.requests(g)[-1], '[X4LAN] LOBBY REQUEST LEAVE')
        leave()
        self.assertEqual(self.requests(g).count('[X4LAN] LOBBY REQUEST LEAVE'), 1)

    def test_a_steam_started_session_asks_the_helpers_pipes(self):
        lua, install, state, line, leave = self.run_block(cfg_extra="; cfg.lobby = {pipe = 'x4mp-t'}")
        g = lua.globals()
        pipe = '\\\\.\\pipe\\x4mp-t-'
        for name in ['state', 'tbegin', 'tend'] + ['t' + digit for digit in '0123456789abcdef']:
            g.files[pipe + name] = STATE   # the helper answers every open with the state
        install()
        g.menu.submenuHandler('x4lan_mp')
        rows = self.rows(g)
        self.assertEqual(rows[6].name, 'Join code: K7QX-3FNA')
        rows[6].callback()
        leave()

        def spelled(text):   # begin, one open per hex digit of the request's bytes, end
            return [pipe + 'tbegin'] + [pipe + 't' + digit for digit in text.encode().hex()] + [pipe + 'tend']
        # (the ended page then reads the state once: the host's restart and the newest save, X4LAN_RESTART_UI)
        self.assertEqual(self.opened(g), [pipe + 'state'] + spelled('COPY') + spelled('LEAVE') + [pipe + 'state'])
        # no helper: a request stops at its begin (tried a few times at once)
        g.files[pipe + 'tbegin'] = None
        count = len(self.opened(g))
        rows[6].callback()
        self.assertEqual(self.opened(g)[count:], [pipe + 'tbegin'] * 100)

    def test_a_row_that_fails_is_left_out(self):
        failing = SETUP.replace('function options.displayOption(ftable, option) drawn[#drawn+1]=option end',
                                "function options.displayOption(ftable, option)\n"
                                "  if option.id == 'x4lan_mp_copy' then error('no buttons today') end\n"
                                "  drawn[#drawn+1]=option\nend")
        self.assertNotEqual(failing, SETUP)
        lua, install, *_ = self.run_block(failing, cfg_extra="; cfg.lobby = {files = {}, session = true}")
        g = lua.globals()
        g.files[STATE_FILE] = STATE
        install()
        g.menu.submenuHandler('x4lan_mp')
        self.assertNotIn('x4lan_mp_copy', [r.id for r in self.rows(g)])
        self.assertIn('x4lan_mp_leave', [r.id for r in self.rows(g)])
        logs = [g.logs[i] for i in range(1, len(g.logs) + 1)]
        self.assertTrue(any(t.startswith('MP_MENU_DRAW_ERROR x4lan_mp_copy') for t in logs), logs)

    def test_the_sound_watch_counts_each_start_of_a_listed_sound(self):
        """native_gate_sound_watch (diagnostic, read only): a SOUND_WATCH row when a listed sound starts to play, not
        again while that voice plays on; gate.sound_census every 6 frames; other sounds are not counted."""
        lua, *_ = self.run_block(cfg_extra="""
cfg.native_gate_sound_watch = {'ui_notification_player_alert_07'}
ticklog.write = function(text) logs[#logs+1] = text end
census = ''
gate.sound_census = function(max) return census end
""")
        g = lua.globals()
        alert = 'n=2 play=2 s2=1 s3=1 bad=0 cls=- v=ui_notification_player_alert_07:2:0:0:0:1:-1:1:0:1:0:-1:1'
        other = 'n=1 play=1 s2=1 s3=0 bad=0 cls=- v=engine_loop:3:1:0:5a1:1:-1:1:0:1:0:30:0.5'

        def frames(text, n):
            g.census = text
            for _ in range(n):
                g.X4LAN_SOUND_WATCH.update()
        frames(other, 12)
        frames(alert, 24)    # one start, playing on over four samples
        frames(other, 12)
        frames(alert, 6)     # a second start
        rows = [r for r in (g.logs[i] for i in range(1, len(g.logs) + 1)) if r.startswith('SOUND_WATCH ')]
        self.assertEqual([r.split(' start=')[1] for r in rows],
                         ['ui_notification_player_alert_07 emitter=0 n=1', 'ui_notification_player_alert_07 emitter=0 n=2'])
        self.assertTrue(any(r.startswith('SOUND_WATCH_STATUS tick=1830 ui_notification_player_alert_07=') for r in
                            (g.logs[i] for i in range(1, len(g.logs) + 1))))

    def test_the_onupdate_handler_runs_the_menu_tick(self):
        update = PROBE[END:PROBE.index('\nend)\n', END)]
        self.assertIn('ticklog.step()', update)
        self.assertIn('pcall(gate.step_driver,ticklog.driver_mode,ticklog.step', update)
        handler = PROBE[PROBE.index('function ticklog.step()', END):PROBE.index('\nend)\nif not x4lan_probe_loaded', END)]
        self.assertIn('pcall(mp_menu.tick)', handler)
        self.assertLess(handler.index('if not mp_menu then'), handler.index('pcall(mp_menu.tick)'))

    def test_the_whole_probe_compiles(self):
        """LuaJIT allows 200 local variables per function; the probe's main function is close to it."""
        compiles, why = LuaRuntime(unpack_returned_tuples=True).eval(
            'function(source) local chunk, why = loadstring(source, "=native_gate_probe.lua") return chunk ~= nil, why end')(PROBE)
        self.assertTrue(compiles, why)

    def test_entry_before_settings_page_rows_and_leave(self):
        lua, install, state, line, leave = self.run_block()
        install()
        g = lua.globals()
        self.assertTrue(state.installed)
        g.menu.displayOptions('main')
        ids = [g.drawn[i].id for i in range(1, len(g.drawn) + 1)]
        self.assertEqual(ids, ['continue', 'multiplayer', 'line', 'x4lan_mp', 'settings', 'quit'])
        entry = g.drawn[4]
        self.assertEqual((entry.name, entry.submenu), ('Multiplayer session', 'x4lan_mp'))
        g.menu.submenuHandler(entry.submenu)   # selecting the entry
        self.assertEqual(g.menu.currentOption, 'x4lan_mp')
        rows = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        self.assertEqual([r.id for r in rows], ['header'] * 5 + ['line', 'x4lan_mp_leave'])   # the stock rows replaced
        self.assertEqual(rows[0].name(), 'You are player 2 of 2')
        self.assertEqual(line(2), 'Step 1830 (game time 1:01)')
        lua.execute('clock = 2745')   # the step rate went down (native_gate_tick_dynamic): the same steps took longer
        self.assertEqual(line(2), 'Step 1830 (game time 1:31)')
        lua.execute('clock = nil')
        self.assertTrue(line(3).startswith('In the session'))
        self.assertEqual(line(4), 'Connection: relay')   # the connection's kind, never the relay's address
        g.menu.displayOptions(g.menu.currentOption)   # a refresh draws the page again
        self.assertEqual(len(g.drawn), 7)
        g.menu.submenuHandler('multiplayer')   # the stock page itself is unchanged
        self.assertEqual([g.drawn[i].id for i in range(1, len(g.drawn) + 1)], ['multiplayer_server', 'lobby'])
        button = rows[-1]
        self.assertEqual((button.valuetype, button.value), ('button', 'Leave'))
        self.assertTrue(button.selectable())
        button.callback()
        button.callback()   # a second click does nothing
        self.assertEqual(g.stops, 0)   # never in the click: X4's menus run on a helper beside the picture (25 Dec, 4157e7)
        state.tick()   # the probe's own step
        self.assertEqual(g.stops, 1)
        state.tick()   # once
        self.assertEqual(g.stops, 1)
        self.assertTrue(line(3).startswith('You left the session'))
        self.assertFalse(button.selectable())
        logs = [g.logs[i] for i in range(1, len(g.logs) + 1)]
        self.assertTrue(any(t.startswith('MP_MENU_INSTALLED rows=7') for t in logs), logs)
        self.assertTrue(any(t.startswith('MP_MENU_LEAVE stopped=true tick=1830') for t in logs), logs)
        install()   # once only
        g.menu.displayOptions('main')
        self.assertEqual(len(g.drawn), 6)

    def test_waits_for_the_menu_refuses_without_its_functions_and_can_be_off(self):
        lua, install, state, *_ = self.run_block(SETUP.replace("Menus = {{name='MapMenu'}, options}", 'Menus = nil'))
        install()
        self.assertFalse(state.installed)
        lua.execute("Menus = {{name='OptionsMenu'}}")
        install()
        self.assertFalse(state.installed)
        self.assertEqual(lua.globals().logs[1], 'MP_MENU_REFUSED why=no_menu_functions')
        lua, install, state, *_ = self.run_block(cfg_extra='; cfg.native_gate_mp_menu = false')
        install()
        self.assertFalse(state.installed)
        g = lua.globals()
        g.menu.displayOptions('main')
        self.assertEqual(len(g.drawn), 5)



# The session's end (docs/MULTIPLAYER-PAGE.md, "When the session ends"): X4's pause, its start menu flag, OpenMenu and the
# defaults module's info line as the block reaches them.
ENDED = r"""
paused, pauses, menus_opened, startmenu, notices, relaying = false, 0, {}, false, {}, {}
UI_LUA_RELAYING = false
function Pause() pauses = pauses + 1; relaying[#relaying+1] = UI_LUA_RELAYING; paused = true end
function OpenMenu(name, param) menus_opened[#menus_opened+1] = name..':'..tostring(param); options.shown = true; options.submenuHandler(param) end
function QuitGame() quits = (quits or 0) + 1 end
local fakeffi = {cdef = function() end, C = {IsGamePaused = function() return paused end, IsStartmenu = function() return startmenu end,
                                         GetCurrentUTCDataTime = function() return utcnow end}}
local real_require = require
require = function(name) if name == 'ffi' then return fakeffi end return real_require(name) end
X4LAN_NATIVE_GATE_DEFAULTS = {notice = function(text) notices[#notices+1] = text end}
ticklog = {save_clock = function(tick) return tick end, write = function(text) logs[#logs+1] = text end}
"""


class SessionEnd(unittest.TestCase):
    def run_block(self, extra='', setup=SETUP):
        lua = LuaRuntime()
        lua.execute(setup + ENDED + extra)
        install, state, end_tick = lua.execute(BLOCK + '\nreturn mp_menu.install, mp_menu, mp_menu.ended_tick')
        return lua, install, state, end_tick

    def logs(self, g):
        return [g.logs[i] for i in range(1, len(g.logs) + 1)]

    def test_a_ui_reload_after_the_end_brings_the_ended_page_back(self):
        # live 13 Dec (0.26.5.9): X4 reloaded its UI 0.4 s after a resync's end; the probe booted again without its ended
        # page and never read the launcher's menu word. The gate copy keeps the end (gate.ended_note).
        note = "; gate.ended_note = function(c, r) if c then noted = {c, r}; return 1 end if noted then return noted[1], noted[2], 1830 end end"
        lua, install, state, end_tick = self.run_block("; cfg.lobby = {files = {}, session = true}" + note)
        g = lua.globals()
        install()
        g.ticklog.session_ended('resync', 0)
        self.assertEqual((g.noted[1], g.noted[2]), ('resync', 0))
        # the reload: a new Lua state, the same gate copy (its note), the gate stopped, X4 still in the game
        lua2, install2, state2, end_tick2 = self.run_block(
            "; cfg.lobby = {files = {}, session = true}; active = 0; noted = {'resync', 0}" + note)
        g2 = lua2.globals()
        install2()
        state2.session_watch()
        resumed = [t for t in self.logs(g2) if t.startswith('SESSION_ENDED')]
        self.assertEqual(len(resumed), 1)
        self.assertTrue(resumed[0].startswith('SESSION_ENDED_RESUMED slot=p2 cause=resync reason=0 tick=1830 why=ui_reload'))
        self.assertEqual([g2.requests[i] for i in range(1, len(g2.requests) + 1)
                          if 'LOBBY REQUEST' in g2.requests[i]], [])   # its LEAVE was said before the reload
        self.assertEqual(state2.ended.cause, 'resync')
        end_tick2()
        self.assertEqual(g2.pauses, 1)
        state2.session_watch()   # once
        self.assertEqual(len([t for t in self.logs(g2) if t.startswith('SESSION_ENDED_RESUMED')]), 1)
        # 1 Jan 2027 (81b6df): the host left, this PC saved the game in 7 s and said so; X4 loaded its menus anew, and the page
        # that came back said 'could not be saved'. It does not know: it says where the game is if it was saved.
        for failed, said in ((False, 'If your game could be saved, it is under Continue a game on the Multiplayer page.'),
                             (True, 'Your game could not be saved before it ended.')):
            lua3, install3, state3, _ = self.run_block(
                "; cfg.lobby = {files = {}, session = true}; active = 0; noted = {'host_left', 0}" + note
                + ("; ticklog.host_left_saved = {failed = 'refused'}" if failed else ''))
            install3()
            state3.session_watch()
            self.assertEqual((state3.ended.title, state3.ended.text), ('The host left the game.', said))
        # 25 Dec (3c9618): the wait for the relay ended with reason 7 and X4 made the held reload in its next frame: no UI had
        # seen the stop, so the new one ends the session: the row the launcher reads, the save, the page, LEAVE
        lost = ("; cfg.lobby = {files = {}, session = true}; cfg.slot = 'p2'; active = 0"
                "; gate.poll = function() return {active=active, issued=18869, completed=18868, reason=REASON} end" + note)
        for reason, saved in ((7, 1), (8, 1), (193, 1), (135, 0)):
            lua4, install4, state4, _ = self.run_block(lost.replace('REASON', str(reason)) + '''
; ticklog.local_save = function(tick, label) saved = (saved or 0) + 1; return function() return label..'-t'..tick end end''')
            g4 = lua4.globals()
            install4()
            state4.session_watch()
            state4.session_watch()
            rows = [t for t in self.logs(g4) if t.startswith(('STOP ', 'SESSION_ENDED'))]
            self.assertEqual(len(rows), 2, rows)
            self.assertTrue(rows[0].startswith(f'STOP slot=p2 completed=18868 reason={reason} '), rows)
            self.assertTrue(rows[1].startswith(f'SESSION_ENDED slot=p2 cause=stop reason={reason} '), rows)
            self.assertEqual((g4.saved or 0, state4.ended.cause), (saved, 'stop'))
            self.assertEqual([g4.requests[i] for i in range(1, len(g4.requests) + 1)], ['[X4LAN] LOBBY REQUEST LEAVE'])
            self.assertTrue(g4.ticklog.ended_before)   # nothing of the session is started again (code 10)
        # 28 Dec (lost2-0296m24): the wait for the first step ended while this PC still loaded, with nothing to save
        for slot in ('p2', 'p1'):
            lua5, install5, state5, end_tick5 = self.run_block(
                "; cfg.lobby = {files = {}, session = true}; cfg.slot = '" + slot + "'; active = 0"
                "; gate.poll = function() return {active=active, issued=0, completed=0, reason=7} end" + note + '''
; ticklog.local_save = function(tick, label) saved = (saved or 0) + 1; return function() return label..'-t'..tick end end''')
            g5 = lua5.globals()
            install5()
            state5.session_watch()
            state5.session_watch()
            rows = [t for t in self.logs(g5) if t.startswith(('STOP ', 'SESSION_ENDED'))]
            self.assertEqual(len(rows), 2, rows)
            self.assertTrue(rows[1].startswith(f'SESSION_ENDED slot={slot} cause=stop reason=7 tick=0 text=The host left the game, '
                                               'or the connection to it was lost, before the game began.'), rows)
            self.assertIsNone(g5.saved)
            self.assertTrue(g5.ticklog.ended_before)
            end_tick5()
            self.assertEqual(g5.pauses, 1)
        # no note (a new copy's game) or a live gate: nothing resumed
        for extra in ("; active = 0", "; active = 1; noted = {'resync', 0}" + note):
            lua3, install3, state3, _ = self.run_block("; cfg.lobby = {files = {}, session = true}" + extra)
            install3()
            state3.session_watch()
            self.assertIsNone(state3.ended)

    def test_a_stop_pauses_opens_the_ended_page_and_keeps_both(self):
        # the HUD's top-level tab is open (as nearly always in flight): it does not hold the page back
        lua, install, state, end_tick = self.run_block("; cfg.lobby = {files = {}, session = true}; "
                                                       "Menus[#Menus+1] = {name = 'TopLevelMenu', shown = true}")
        g = lua.globals()
        install()
        g.ticklog.session_ended('stop', 193)
        g.ticklog.session_ended('error', 0)   # once: the first end stays
        ended = [t for t in self.logs(g) if t.startswith('SESSION_ENDED ')]
        self.assertEqual(ended, ['SESSION_ENDED slot=p2 cause=stop reason=193 tick=1830 text='
                                 + LET_GO])
        self.assertEqual([g.requests[i] for i in range(1, len(g.requests) + 1)], ['[X4LAN] LOBBY REQUEST LEAVE'])
        self.assertEqual(len(g.notices), 1)
        self.assertIn('The game is paused', g.notices[1])
        end_tick()
        self.assertEqual((g.pauses, g.relaying[1]), (1, True))   # past the UI write guard
        self.assertEqual(g.UI_LUA_RELAYING, False)
        self.assertEqual([g.menus_opened[i] for i in range(1, len(g.menus_opened) + 1)], ['OptionsMenu:x4lan_mp'])
        self.assertIn('SESSION_ENDED_MENUS shown=TopLevelMenu', self.logs(g))
        rows = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        self.assertEqual([r.id for r in rows], ['header', 'header', 'header', 'header', 'line', 'x4lan_mp_page', 'x4lan_mp_quit',
                                                'header', 'x4lan_mp_report'])
        self.assertEqual([rows[0].name, rows[1].name], ['The multiplayer session has ended.',
                                                        LET_GO])
        # 10 Dec: who can restart everyone (a player: wait for the host's /restart)
        self.assertEqual(rows[3].name(), 'Nothing can be saved now. Waiting for the host to restart (the host types /restart).')
        for _ in range(MP_CHECK):
            end_tick()
        self.assertIn('SESSION_PAUSED paused=true', self.logs(g))
        self.assertIn('SESSION_ENDED_PAGE shown page=x4lan_mp menu=true', self.logs(g))
        # a menu's Unpause (or no guard): paused again at the next frame
        g.paused = False
        end_tick()
        self.assertEqual((g.pauses, g.paused), (2, True))
        # the player's own menu (the map) holds the page back while it is open
        g.menu.shown = None
        lua.execute("Menus[#Menus+1] = {name = 'MapMenu', shown = true}")
        for _ in range(400):
            end_tick()
        self.assertEqual(len(g.menus_opened), 1)
        lua.execute('Menus[#Menus].shown = nil')
        # the page closed: it opens again once no menu was open for a few seconds
        for _ in range(299):
            end_tick()
        self.assertEqual(len(g.menus_opened), 1)
        end_tick()
        self.assertEqual(len(g.menus_opened), 2)
        # the ways out
        rows = {g.drawn[i].id: g.drawn[i] for i in range(1, len(g.drawn) + 1)}
        rows['x4lan_mp_report'].callback()                  # Send report on the ended page
        self.assertEqual(g.requests[len(g.requests)], '[X4LAN] LOBBY REQUEST REPORT|0|ended|')
        rows['x4lan_mp_quit'].callback()
        self.assertEqual(g.quits, 1)
        self.assertIn('SESSION_LEAVE slot=p2 to=quit', self.logs(g))
        rows['x4lan_mp_page'].callback()
        self.assertIn('SESSION_LEAVE slot=p2 to=page', self.logs(g))

    def test_after_a_stop_the_host_restarts_everyone_from_the_newest_save(self):
        """10 Dec, the owner (a double click on the pilot seat stopped the session with reason 155 on both games; nothing
        could be saved, the save said "(not local)"): "can we have a similar /restart like command for situations like last
        time where the game breaks". The ended page of an x4ls play game names the newest save the launcher has and gives the
        host Restart from the last save (one press: the session is over already); a save asked now gets plain words; the
        launcher's restart notice reaches every client once."""
        state = 'return {phase="play",text="",save={label="Autosave",tick=18000,hhmm="16:12",at=1000}}'
        lua, install, mp, end_tick = self.run_block(
            "; cfg.slot = 'p1'; cfg.native_gate_play_resync = true; cfg.native_gate_play_restart = 'C:/run/restart-state.lua'"
            "; utcnow = 1000 + 10 * 60 + 5; files['C:/run/restart-state.lua'] = " + repr(state).replace("'", "'"))
        g = lua.globals()
        install()
        g.ticklog.session_ended('stop', 155)
        self.assertIn('a check of who flies the ship failed', mp.ended.text)
        end_tick()
        rows = {g.drawn[i].id: g.drawn[i] for i in range(1, len(g.drawn) + 1)}
        lines = [g.drawn[i].name for i in range(1, len(g.drawn) + 1) if g.drawn[i].id == 'header']
        self.assertEqual(lines[3](), 'Nothing can be saved now. You are the host: restart everyone from the save of 16:12 '
                                     '(step 18000, 10 minutes ago) with Restart from the last save below, or type /restart in the chat.')
        self.assertEqual(rows['x4lan_mp_restart'].name(), 'Restart everyone from the save of 16:12 (step 18000, 10 minutes ago)')
        self.assertEqual(g.X4LAN_ENDED_SAVE(),
                         'The session has ended (This game stopped taking part: a check of who flies the ship failed (a seat '
                         'or pilot change it could not follow)). Nothing can be saved now. You are the host: restart everyone '
                         'from the save of 16:12 (step 18000, 10 minutes ago): type /restart in the chat, or Escape, Multiplayer session, '
                         'Restart from the last save.')
        rows['x4lan_mp_restart'].callback()
        rows['x4lan_mp_restart'].callback()   # a double press: ignored while the first is under way
        requests = [g.requests[i] for i in range(1, len(g.requests) + 1)]
        self.assertEqual(requests, ['[X4LAN] LOBBY REQUEST LEAVE', '[X4LAN] LOBBY REQUEST RESTART'])
        self.assertIn('RESTART_PRESSED slot=1 ended=true save=18000 back=- at=1830', self.logs(g))
        self.assertIn('RESTART_IGNORED slot=1 why=running', self.logs(g))
        # the launcher's restart: every client's notice once, and the ended page says it
        g.files['C:/run/restart-state.lua'] = ('return {phase="restarting",text="The host restarts the game from the save '
                                               'of 16:12: X4 closes and comes back by itself.",save={}}')
        lua.execute('mp_menu_restart_read_at = nil')
        mp.restart.read_at = None
        g.X4LAN_RESTART_UI.watch()
        g.X4LAN_RESTART_UI.watch()
        told = [n for n in (g.notices[i] for i in range(1, len(g.notices) + 1)) if 'The host restarts the game' in n]
        self.assertEqual(len(told), 1)
        self.assertEqual((mp.ended.title, mp.ended.text), ('Restart.', 'The host restarts the game from the save of 16:12: '
                                                           'X4 closes and comes back by itself.'))

    def test_the_page_says_the_way_back_beside_its_own_words(self):
        lua, install, mp, end_tick = self.run_block(
            "; cfg.slot = 'p2'; cfg.native_gate_play_resync = true; cfg.native_gate_play_restart = 'C:/run/restart-state.lua'"
            "; files['C:/run/restart-state.lua'] = 'return {phase=\"play\",text=\"\",wait=\"Ask the host.\"}'")
        g = lua.globals()
        install()
        g.ticklog.session_ended('stop', 193)
        own = mp.ended.text
        end_tick()
        lines = [g.drawn[i].name for i in range(1, len(g.drawn) + 1) if g.drawn[i].id == 'header']
        self.assertEqual(lines[3](), 'Ask the host.')
        g.files['C:/run/restart-state.lua'] = 'return {phase="play",text="",wait="Nobody came."}'
        mp.restart.read_at = None
        g.X4LAN_RESTART_UI.watch()
        self.assertEqual((lines[3](), mp.ended.text), ('Nobody came.', own))


    def test_restart_now_is_the_resyncs_save_and_back_n_its_own_row(self):
        """10 Dec, the owner: /restart saves now (the resync's own save ask, row RESYNC|restart), /restart -N goes back
        (row RESTART|back=N); a session whose save asks are off refuses the save so the chat takes the newest save."""
        state = 'return {phase="play",text="",save={label="Autosave",tick=18000,hhmm="16:12",at=1000},count=1}'
        block = ("; cfg.slot = 'p1'; cfg.native_gate_play_resync = true; cfg.native_gate_play_restart = 'C:/run/restart-state.lua'"
                 "; utcnow = 1000 + 10 * 60 + 5; files['C:/run/restart-state.lua'] = " + repr(state)
                 + "; asked = {}; ticklog.desync_save = function(step, tick, why) asked[#asked+1] = tostring(why) return can end")
        lua, install, mp, end_tick = self.run_block(block + '; can = true')
        g = lua.globals()
        install()
        self.assertEqual(g.X4LAN_RESTART_UI.state().count, 1)
        self.assertTrue(g.X4LAN_RESTART_UI.start(2))
        self.assertEqual([g.requests[i] for i in range(1, len(g.requests) + 1)], ['[X4LAN] LOBBY REQUEST RESTART|back=2'])
        self.assertEqual(tuple(g.X4LAN_RESTART_UI.start(0))[:2], (False, 'back'))
        lua, install, mp, end_tick = self.run_block(block + '; can = true')
        g = lua.globals()
        install()
        done, flavour, tick = g.X4LAN_RESYNC_UI.start('restart')
        self.assertEqual((done, flavour, tick, list(g.asked.values())), (True, 'restart', 1830, ['resync']))
        lua, install, mp, end_tick = self.run_block(block + '; can = false')
        g = lua.globals()
        install()
        self.assertEqual(tuple(g.X4LAN_RESYNC_UI.start('restart'))[:2], (False, 'no_save'))
        # /resync (the page's Resync too) with no save of now possible: refused at once, nothing sent to the launcher, which
        # would wait 180 s for a desync save nobody makes (soak 17 Dec); the host is told why and the way out
        self.assertEqual(tuple(g.X4LAN_RESYNC_UI.start())[:2], (False, 'no_save'))
        requests = [g.requests[i] for i in range(1, len(g.requests) + 1)]
        self.assertEqual(requests, [])
        self.assertIn('RESTART_NO_SAVE slot=1 at=1830', self.logs(g))
        self.assertIn('RESYNC_REFUSED slot=1 why=no_save insync=true at=1830', self.logs(g))
        self.assertFalse(any(t.startswith('RESYNC_PRESSED') for t in self.logs(g)))
        notices = [g.notices[i] for i in range(1, len(g.notices) + 1)]
        self.assertTrue(any('makes no saves' in t and '/restart -1' in t for t in notices), notices)
        self.assertFalse(g.X4LAN_RESYNC_UI.state().running)   # a press refused does not count as one under way

    def test_stops_held_out_of_sync_are_rows_not_a_new_line(self):
        """19 Dec, the owner (0.27.2.1): the session ended by stop 155 stock_controller_changed 28,305 steps after it went
        out of sync. The probe hands the gate its split verdict every frame; every stop the gate held (core/gate/
        split_hold.h) is one STOP_HELD row, the verdict's row carries held=; nothing new on the screen."""
        stub = ("; split = 'apart'; told = {}; held_rows = {'reason=155 why=stock_controller_changed tick=37068 count=1 held=1'}"
                "; gate.ui_replay_split = function(s) told[#told+1] = s; return 'apart=1' end"
                "; gate.stop_held = function(what) if what == 'row' then return table.remove(held_rows, 1) end"
                " return 'apart=1 held=1 reasons=1 last=155:stock_controller_changed:37068' end")
        lua, install, mp, end_tick = self.run_block(stub)
        g = lua.globals()
        mp.split_now = lua.eval("function() return split end")
        mp.split_gate()
        logs = self.logs(g)
        self.assertEqual(g.told[1], 'apart')
        self.assertIn('STOP_HELD reason=155 why=stock_controller_changed tick=37068 count=1 held=1', logs)
        self.assertTrue(any(t.startswith('UI_REF_SPLIT state=apart held=1') for t in logs), logs)
        self.assertFalse(any('STOP slot=' in t for t in logs), logs)
        drawn = len(logs)
        mp.split_gate()   # no row pending: nothing more
        self.assertEqual(len(self.logs(g)), drawn)
        # the control (native_gate_test_desync refuse=false): the gate is never told, a stop fires as on 0.27.2
        lua.execute("cfg.native_gate_test_desync = {refuse = false}; told = {}")
        mp.split_gate()
        self.assertEqual(len(g.told), 0)

    def test_a_ui_reference_stop_is_named_in_plain_words_not_as_a_crash(self):
        """19 Dec, the owner (player 2, out of sync): 'seems the mp session crashed / or rather ended / it showed an
        error'. A stop 164 for ui_ref_mismatch says what happened in plain words and that it was not a crash."""
        lua, install, mp, end_tick = self.run_block(
            "; gate.pilot_why = function() return 'PILOT_STOP_WHY replay_why=ui_ref_mismatch fail=ui_ref_mismatch' end")
        g = lua.globals()
        install()
        g.ticklog.session_ended('stop', 164)
        self.assertIn("a player's menu action named an object that is not the same on this PC", mp.ended.text)
        self.assertIn('It did not crash', mp.ended.text)
        self.assertNotIn('one of the multiplayer checks failed', mp.ended.text)

    def test_a_player_and_a_launch_that_cannot_restart(self):
        lua, install, mp, end_tick = self.run_block("; cfg.native_gate_play_resync = true; cfg.native_gate_play_restart = 'R'")
        g = lua.globals()
        install()
        self.assertEqual(tuple(g.X4LAN_RESTART_UI.start()), (False, 'host_only'))   # player 2
        lua, install, mp, end_tick = self.run_block("; cfg.slot = 'p1'")            # no launcher that continues a save
        g = lua.globals()
        install()
        self.assertEqual(tuple(g.X4LAN_RESTART_UI.start()), (False, 'no_restart'))
        g.ticklog.session_ended('stop', 155)
        end_tick()
        self.assertEqual([g.drawn[i].id for i in range(1, len(g.drawn) + 1)], ['header', 'header', 'header', 'line', 'x4lan_mp_quit'])
        self.assertEqual(g.X4LAN_ENDED_SAVE().split('). ')[1], 'Nothing can be saved now.')
        self.assertEqual(len(g.requests), 1)   # LEAVE only

    def test_the_in_place_steps_row_only_in_a_game_that_can_change_in_place(self):
        """The ended page's row for the steps of a resync in place: without native_gate_inplace_left (the installed
        app's games) the page has exactly the rows it had before the in-place pages; with a copy left, one row more."""
        before = ['header', 'header', 'header', 'line', 'x4lan_mp_quit']   # the rows of 92c62e5a7 for this end
        for extra, ids in (('', before), ("; cfg.native_gate_inplace_left = 0", before),
                           ("; cfg.native_gate_inplace_left = 1", before[:3] + ['header'] + before[3:])):
            lua, install, mp, end_tick = self.run_block("; cfg.slot = 'p1'" + extra)
            g = lua.globals()
            install()
            g.ticklog.session_ended('stop', 155)
            end_tick()
            self.assertEqual([g.drawn[i].id for i in range(1, len(g.drawn) + 1)], ids, extra)
            if extra.endswith('1'):
                self.assertEqual(g.drawn[4].name(), '')   # no step written by the launcher: an empty line

    def test_back_in_the_start_menu_after_the_game_the_entry_leads_back_to_the_page(self):
        """3 Dec 2026: a player left the game by X4's own Exit to the main menu; the UI state X4 built there runs the
        session's config (the lobby's session branch: X4LAN_LOBBY_AFTER_LOAD) and its main menu had no Multiplayer entry.
        It has one now, the page's ended view: Back to the Multiplayer page (X4 starts again on it) and Quit X4."""
        setup = SETUP.replace("isStartmenu=false", "isStartmenu=true")
        lua, install, state, end_tick = self.run_block("; cfg.lobby = {files = {}, session = true}; X4LAN_LOBBY_AFTER_LOAD = true"
                                                       "; cfg.native_gate_arm_at = 1000; utcnow = 1600", setup=setup)
        g = lua.globals()
        g.startmenu = True
        install()
        g.menu.displayOptions('main')
        entries = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        self.assertEqual([e.id for e in entries], ['continue', 'multiplayer', 'line', 'x4lan_mp', 'settings', 'quit'])
        self.assertEqual(entries[3].name, 'Multiplayer')
        self.assertIsNone(state.ended)                       # nothing is said or done before the player opens it
        g.menu.submenuHandler('x4lan_mp')
        rows = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        self.assertEqual([r.id for r in rows][:6], ['header', 'header', 'header', 'line', 'x4lan_mp_page', 'x4lan_mp_quit'])
        self.assertEqual([r.name for r in rows[:3]], ['Your multiplayer game is over in this X4.',
                                                      'A new game needs X4 started again in its multiplayer profile.',
                                                      'Back to the Multiplayer page does that now.'])
        self.assertFalse([t for t in self.logs(g) if t.startswith('SESSION_ENDED')])   # no second end, no LEAVE
        self.assertEqual(len(g.requests), 0)
        end_tick()
        self.assertEqual(g.pauses, 0)                         # no game to pause here
        rows[4].callback()
        self.assertIn('SESSION_LEAVE slot=p2 to=page', self.logs(g))
        self.assertEqual(g.quits, 1)

    def test_the_start_menu_before_the_load_and_test_clients_get_no_entry(self):
        setup = SETUP.replace("isStartmenu=false", "isStartmenu=true")
        for extra in ("; cfg.lobby = {files = {}, session = true}",   # the page's own UI state, the probe waiting to load
                      "; X4LAN_LOBBY_AFTER_LOAD = true",             # no lobby: a test client
                      # the session's config at X4's first start menu (the join was made before X4 got there, live check
                      # 3 Dec 2026): before the load second the game is still to come, no entry that says it is over
                      "; cfg.lobby = {files = {}, session = true}; X4LAN_LOBBY_AFTER_LOAD = true"
                      "; cfg.native_gate_arm_at = 1000; utcnow = 990"):
            lua, install, state, end_tick = self.run_block(extra, setup=setup)
            g = lua.globals()
            install()
            g.menu.displayOptions('main')
            self.assertEqual([g.drawn[i].id for i in range(1, len(g.drawn) + 1)],
                             ['continue', 'multiplayer', 'line', 'settings', 'quit'], extra)

    def test_not_in_the_start_menu_and_without_the_page_the_info_line_again(self):
        lua, install, state, end_tick = self.run_block()
        g = lua.globals()
        g.startmenu = True
        install()
        g.ticklog.session_ended('error', 0)
        for _ in range(10):
            end_tick()
        self.assertEqual((g.pauses, len(g.menus_opened)), (0, 0))   # the start menu: nothing to pause
        g.startmenu = False
        end_tick()
        rows = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        self.assertEqual([r.id for r in rows], ['header', 'header', 'header', 'line', 'x4lan_mp_quit'])   # no lobby: Quit only
        self.assertEqual(rows[1].name, 'This game ran into something the multiplayer mod cannot handle yet, so it stopped taking part.')
        # pin refusal: clear memory/trainer/overlay guidance naming the failing pin
        lua, install, state, end_tick = self.run_block()
        g = lua.globals()
        install()
        g.ticklog.session_ended('error', 0, './extensions/x4_lan_lab/ui/native_gate_probe.lua:10403: ui trade refused: pins_ui_trade:288080')
        end_tick()
        pin_rows = [g.drawn[i] for i in range(1, len(g.drawn) + 1)]
        self.assertIn('pins_ui_trade:288080', pin_rows[1].name)
        self.assertIn('Cheat Engine', pin_rows[1].name)
        self.assertIn('WeMod', pin_rows[1].name)
        # the options menu refused (no page): the pause, and the info line every few seconds
        lua, install, state, end_tick = self.run_block(setup=SETUP.replace("Menus = {{name='MapMenu'}, options}", 'Menus = nil'))
        g = lua.globals()
        install()
        g.ticklog.session_ended('stop', 1)
        for _ in range(601):
            end_tick()
        self.assertEqual((g.pauses, len(g.menus_opened)), (1, 0))
        self.assertEqual(len(g.notices), 3)   # at the end, and twice from the frame (frames 1 and 601)
        self.assertIn('The session was ended for every player', g.notices[2])

    def test_a_stopped_server_is_named_and_is_no_resync(self):
        # x4ls server --stop: the end word's mark (rejoin.STOPPED_MARK) among the host's addresses
        for word, cause in (('2:4142:b798:c0000201,1', 'server_stop'), ('2:-:-:1', 'server_stop'),
                            ('2:4142:b798:c0000201', 'resync'), ('2:-:-:-', 'resync'), ('2:4142:b798:c0000201,0', 'resync')):
            with self.subTest(word=word):
                lua, _install, state, end_tick = self.run_block()
                lua.execute(f"gate.sync_view = function() return 'x|ee:5e5c:{word}' end")
                self.assertTrue(state.resync_watch(2, 1830))
                self.assertEqual(state.ended.cause, cause)
                self.assertEqual(state.ended.title, 'The server was stopped.' if cause == 'server_stop' else 'Resync.')
                # a window's reload held at the stop is dropped behind either word
                lua.execute("cfg.native_gate_again = true; reload_drops = 0; "
                            "gate.ui_reload_leave = function() reload_drops = reload_drops + 1; return 'dropped=1' end")
                end_tick()
                self.assertEqual(lua.globals().reload_drops, 1)

    def test_leave_ends_the_session_on_this_client(self):
        lua, install, state, end_tick = self.run_block('; cfg.lobby = {files = {}, session = true}')
        g = lua.globals()
        install()
        state.leave()
        self.assertEqual(g.stops, 1)
        self.assertTrue(g.ticklog.left_session)
        self.assertTrue([t for t in self.logs(g) if t.startswith('SESSION_ENDED slot=p2 cause=left reason=1 ')])
        self.assertEqual([g.requests[i] for i in range(1, len(g.requests) + 1)], ['[X4LAN] LOBBY REQUEST LEAVE'])   # once
        end_tick()
        self.assertEqual(g.pauses, 1)
        self.assertEqual(g.drawn[1].name, 'You left the multiplayer session.')


LOBBY_PAGE = (ROOT / 'tools/dev/native_gate_lobby.lua').read_text(encoding='utf-8').replace('\r\n', '\n')
NAME_LINE = next(line for line in LOBBY_PAGE.split('\n') if line.startswith('UI.NAME = '))   # the page's first words: every text has it
REPORT_UI = NAME_LINE + '\n' + LOBBY_PAGE[LOBBY_PAGE.index('UI.REPORT_ANSWER_S = 90') if 'UI.REPORT_ANSWER_S = 90' in LOBBY_PAGE else
                       LOBBY_PAGE.index("-- The report's state in words"):LOBBY_PAGE.index("UI.SEND_LABEL = ")]


# X4's own save page as far as our rows need it: the frame, the list table with its column titles, ten free places, then
# the title's table; rows with row data can be selected, others cannot.
SAVE_PAGE = r"""
local cell = {__index = {setColSpan = function(self, n) self.span = n return self end,
                         createText = function(self, text, p) self.text, self.look = text, p return self end}}
local list = {__index = {addRow = function(self, data)
  local row = {data = data}
  for c = 1, self.columns do row[c] = setmetatable({}, cell) end
  self.rows[#self.rows+1] = row
  return row
end}}
local page_frame = {__index = {addTable = function(self, columns)
  local t = setmetatable({columns = columns, rows = {}}, list)
  self.tables[#self.tables+1] = t
  return t
end}}
function menu.createOptionsFrame() save_frame = setmetatable({tables = {}}, page_frame) return save_frame end
local other_pages = menu.submenuHandler
function menu.submenuHandler(p)
  if p ~= 'save' and p ~= 'load' then return other_pages(p) end
  menu.currentOption = p
  local frame = menu.createOptionsFrame(true)
  local t = frame:addTable(5)
  t:addRow({titlerow = 'reload'}, {fixed = true})
  for i = 1, 10 do t:addRow({empty = string.format('%03d', i)}, {}) end
  frame:addTable(4):addRow({titlerow = 'title'}, {fixed = true})
end
"""


class SaveRows(unittest.TestCase):
    """28 Dec, a player of 0.29.5.4: "while saving, you can not see your saves". X4's save page lists its profile's saves,
    and a multiplayer game's never stay there."""
    def run_block(self, saves=(), extra=''):
        lua = LuaRuntime()
        lua.execute(SETUP + ENDED + SAVE_PAGE + '; utcnow = 100000; '
                    'function ticklog.write(text) logs[#logs+1] = text end; ' + extra)
        kept = PROBE.find(' ticklog.session_saves=')
        lua.execute("local ffi = require('ffi')\n" + PROBE[kept:PROBE.index('\n end\n', kept) + 5] if kept >= 0
                    else 'function ticklog.save_kept() end')   # before 28 Dec
        g = lua.globals()
        for label, who, ago in saves:
            g.utcnow = 100000 - ago
            g.ticklog.save_kept(label, who)
        g.utcnow = 100000
        install = lua.execute(BLOCK + '\nreturn mp_menu.install')
        install()
        return g

    def page(self, g, name='save'):
        g.menu.submenuHandler(name)
        rows = g.save_frame.tables[1].rows
        rows = [rows[i] for i in range(1, len(rows) + 1)]
        ours = [r for r in rows if r.data is None]
        return rows, [[c.text for c in (r[2], r[4]) if c.text is not None] for r in ours]

    def test_the_games_saves_stand_on_x4s_save_page_and_no_click_reaches_them(self):
        # log() keeps a step's lines on a status step alone, so the page's row never goes there (28 Dec, bug3-0296m24-d)
        g = self.run_block([('before the raid', 'you', 7500), ('Autosave', None, 600), ('#001', 'Ana', 20)],
                           extra='function log() end')
        rows, ours = self.page(g)
        self.assertEqual(ours, [['Saves since this world was loaded'], ['#001 (Ana)', 'just now'], ['Autosave', '10 min ago'],
                                ['before the raid (you)', '2 h 5 min ago'],
                                ['Save below as always: it is kept for every player. '
                                 'All saves, older ones too: main menu, Multiplayer, Continue a game.']])
        # under X4's column titles, before its ten places, which are all there and still the only rows to select
        self.assertEqual(rows[0].data.titlerow, 'reload')
        self.assertEqual([r.data is None for r in rows], [False] + [True] * 5 + [False] * 10)
        self.assertEqual([r.data.empty for r in rows[6:]], [f'{i:03d}' for i in range(1, 11)])
        self.assertEqual(len(g.save_frame.tables[2].rows), 1)
        self.assertIn('MP_MENU_SAVES page=save rows=3', [g.logs[i] for i in range(1, len(g.logs) + 1)])
        self.assertEqual(self.page(g)[1], ours)   # drawn again: once, not twice

    def test_a_game_without_a_save_and_the_load_page_say_where_saves_are(self):
        g = self.run_block()
        # behind a Resync, Continue or late join the list is empty although there are saves: it never says there are none
        self.assertEqual(self.page(g)[1], [['No save since this world was loaded'],
                                           ['Save below as always: it is kept for every player. '
                                            'All saves, older ones too: main menu, Multiplayer, Continue a game.']])
        self.assertEqual(self.page(g, 'load')[1][-1], ['A save cannot be loaded during a multiplayer game. '
                                                       'All saves, older ones too: main menu, Multiplayer, Continue a game.'])
        g = self.run_block([(f's{i}', 'you', 60 * (20 - i)) for i in range(20)])
        self.assertEqual([r[0] for r in self.page(g)[1][1:-1]], [f's{i} (you)' for i in range(19, 11, -1)])   # the newest eight

    def test_x4s_start_menu_and_its_other_pages_stay_as_they_are(self):
        g = self.run_block([('one', 'you', 5)], extra='menu.isStartmenu = true')
        rows, ours = self.page(g)
        self.assertEqual((len(rows), ours), (11, []))


class SendReport(unittest.TestCase):
    """28 Dec, a player of 0.29.5.4: "the send report button takes like 5s to respond". The page in the game waited for the
    launcher's state, which it reads every 150 pictures."""
    def run_block(self, extra=''):
        lua = LuaRuntime()
        lua.execute(SETUP + ENDED + "; now = 100; function getElapsedTime() return now, 0 end; cfg.lobby = {files = {}, session = true}"
                    + extra)
        lua.execute('local UI = {}\nfunction UI.now() return (getElapsedTime()) end\n' + REPORT_UI + '\nX4LAN_MP_UI = UI')
        install, state, tick = lua.execute(BLOCK + '\nreturn mp_menu.install, mp_menu, mp_menu.tick')
        g = lua.globals()
        g.files[STATE_FILE] = STATE.replace('stamp = 7,', "stamp = 7, report = {state = 'sent', code = 'R-OLD1'},")
        install()
        g.menu.submenuHandler('x4lan_mp')
        return g, state, tick

    def button(self, g):
        rows = {g.drawn[i].id: g.drawn[i] for i in range(1, len(g.drawn) + 1)}
        return rows['x4lan_mp_report']

    def logs(self, g):
        return [g.logs[i] for i in range(1, len(g.logs) + 1) if g.logs[i].startswith('MP_MENU_REPORT page=')]

    def test_the_button_says_sending_in_the_picture_of_the_click(self):
        g, state, tick = self.run_block()
        self.assertEqual(self.button(g).value, 'Send')
        self.button(g).callback()
        self.assertEqual(self.button(g).value, 'Sending...')   # drawn again in the click itself
        self.assertEqual(self.logs(g), ['MP_MENU_REPORT page=sent', 'MP_MENU_REPORT page=sending after=0'])
        sent = [g.requests[i] for i in range(1, len(g.requests) + 1) if 'REPORT|' in g.requests[i]]
        self.button(g).callback()                               # pressed again: nothing more is asked
        self.assertEqual([g.requests[i] for i in range(1, len(g.requests) + 1) if 'REPORT|' in g.requests[i]], sent)
        # the launcher's word is looked for every 30 pictures while the page waits
        g.files[STATE_FILE] = STATE.replace('stamp = 7,', "stamp = 8, report = {state = 'sending'},")
        for _ in range(30):
            tick()
        self.assertEqual(self.button(g).value, 'Sending...')
        g.files[STATE_FILE] = STATE.replace('stamp = 7,', "stamp = 9, report = {state = 'sent', code = 'R-9XWZ'},")
        for _ in range(30):
            tick()
        self.assertEqual(self.button(g).value, 'Send')
        self.assertEqual(self.logs(g), ['MP_MENU_REPORT page=sent', 'MP_MENU_REPORT page=sending after=0', 'MP_MENU_REPORT page=sent after=0'])

    def test_without_an_answer_the_button_is_free_again_after_90_seconds(self):
        g, state, tick = self.run_block()
        self.button(g).callback()
        g.now = 189
        tick()
        self.assertEqual(self.button(g).value, 'Sending...')
        g.now = 190
        tick()
        self.assertEqual(self.button(g).value, 'Send')
        self.assertEqual(self.logs(g), ['MP_MENU_REPORT page=sent', 'MP_MENU_REPORT page=sending after=0', 'MP_MENU_REPORT page=silent after=90'])


# X4's options page with a table that takes rows, so that the page is drawn as in the game (UI.session_page), and its box:
# X4 runs a button's script first and leaves the box the player typed in afterwards; a page that is drawn anew in that script
# has taken the old box's scripts away, so nobody hears that it was left (widget_fullscreen.lua, onMouseClickButton and
# hideEditBox; helper.lua, clearDataForRefresh).
NATIVE_PAGE = r"""
; pages, box = 0, nil
function menu.displayOptions(p)
  menu.currentOption = p; drawn = {}; box = nil
  menu.displayOption({addRow = function() end}, {id = 'multiplayer_server'})
end
function type_in(text) box.active = true; box.typing(true); box.set_note(text); box.typing(true) end
function leave_box() local own = box; if own and own.active then own.active = false; own.typing(false) end end
function click(does) does(); leave_box() end
function close_menu() box = nil; menu.currentOption = nil end
"""
NATIVE_UI = r"""
function X4LAN_MP_UI.session_page(ftable, info)
  pages, page = pages + 1, info
  local report = X4LAN_MP_UI.report_now(info.lobby or {})
  shown = report and report.state or 'none'
  box = {typing = info.report.typing, set_note = info.report.set_note}
end
"""


class ReportWithANote(unittest.TestCase):
    """30 Dec, the owner: a player's reports "keep getting stuck on sending", while each was at the server within 42 s. Who
    typed what happened and then clicked Send report had a page that went on waiting for the end of the typing."""
    def run_block(self, extra=''):
        lua = LuaRuntime()
        lua.execute(SETUP + ENDED + '; now = 100; function getElapsedTime() return now, 0 end; '
                    'cfg.lobby = {files = {}, session = true}' + NATIVE_PAGE + extra)
        lua.execute('local UI = {}\nfunction UI.now() return (getElapsedTime()) end\n' + REPORT_UI
                    + '\nX4LAN_MP_UI = UI\n' + NATIVE_UI)
        install, tick, state = lua.execute(BLOCK + '\nreturn mp_menu.install, mp_menu.tick, mp_menu')
        g = lua.globals()
        g.ended = lambda: state.__setitem__('ended', lua.table(title='x', text='y'))
        g.files[STATE_FILE] = STATE
        install()
        g.menu.submenuHandler('x4lan_mp')
        return lua, g, tick

    def says(self, g, stamp, report):
        g.files[STATE_FILE] = STATE.replace('stamp = 7,', f'stamp = {stamp}, report = {{{report}}},')

    def pictures(self, tick, n=30):
        for _ in range(n):
            tick()

    def logs(self, g):
        return [g.logs[i] for i in range(1, len(g.logs) + 1) if g.logs[i].startswith('MP_MENU_REPORT page=')]

    def test_a_click_on_send_right_out_of_the_box_hears_that_the_report_was_sent(self):
        lua, g, tick = self.run_block()
        lua.execute("type_in('it froze'); click(function() page.report.send('REPORT|0|session|it froze') end)")
        self.assertEqual(g.shown, 'sending')
        self.says(g, 8, "state = 'sending'")
        self.pictures(tick)
        g.now = 121
        self.says(g, 9, "state = 'sent', code = 'R-9XWZ'")
        self.pictures(tick)
        self.assertEqual(g.shown, 'sent')
        self.assertEqual(self.logs(g), ['MP_MENU_REPORT page=sending after=0', 'MP_MENU_REPORT page=sent after=21'])

    def test_the_page_opened_again_after_the_menu_closed_on_the_box_hears_everything(self):
        lua, g, tick = self.run_block()
        lua.execute("type_in('half a word'); close_menu(); menu.submenuHandler('x4lan_mp')")
        self.says(g, 8, "state = 'sending'")
        self.pictures(tick, 150)
        self.assertEqual(g.shown, 'sending')
        self.says(g, 9, "state = 'sent', code = 'R-9XWZ'")
        self.pictures(tick, 150)
        self.assertEqual(g.shown, 'sent')

    def test_a_page_closed_before_the_end_shows_it_when_it_is_opened_again_and_the_log_says_when(self):
        # (log() drops the lines of most steps: a row of the page goes straight into the log)
        lua, g, tick = self.run_block('; function log() end')
        lua.execute("type_in('it froze'); click(function() page.report.send('REPORT|0|session|it froze') end); close_menu()")
        self.says(g, 9, "state = 'sent', code = 'R-9XWZ'")
        g.now = 160
        self.pictures(tick, 300)
        lua.execute("menu.submenuHandler('x4lan_mp')")
        self.assertEqual(g.shown, 'sent')
        self.assertEqual(self.logs(g), ['MP_MENU_REPORT page=sending after=0', 'MP_MENU_REPORT page=sent after=60'])

    def test_only_send_report_itself_says_sending(self):
        # 'Send logs automatically', 'Include username' and 'Send save & inputs' said 'Sending...' for 90 s as well
        lua, g, tick = self.run_block()
        for request in ('SENDALL|0', 'AUTOREPORT|0', 'REPORTNAME|1', 'SAVEREPORT|1', 'COPYREPORT'):
            lua.execute(f"page.report.send('{request}')")
        self.assertIn('[X4LAN] LOBBY REQUEST AUTOREPORT|0', [g.requests[i] for i in range(1, len(g.requests) + 1)])
        self.says(g, 8, "state = 'none'")   # the launcher's answer: read at once, not 150 pictures later
        pages = g.pages
        self.pictures(tick)
        self.assertEqual((g.pages, self.logs(g)), (pages + 1, []))
        lua.execute("page.report.send('REPORT|0|session|')")
        self.assertEqual(g.shown, 'sending')

    def test_the_page_stays_while_somebody_types_and_not_longer(self):
        lua, g, tick = self.run_block()
        lua.execute("type_in('it')")
        pages = g.pages
        self.says(g, 8, "state = 'sending'")
        g.now = 105
        self.pictures(tick, 150)
        self.assertEqual(g.pages, pages)            # five seconds after the last key: the box stays as it is
        g.now = 111
        self.pictures(tick, 150)
        self.assertEqual((g.pages, g.shown), (pages + 1, 'sending'))
        lua.execute("type_in('it froze'); leave_box()")
        self.says(g, 9, "state = 'sent', code = 'R-9XWZ'")
        self.pictures(tick)
        self.assertEqual(g.shown, 'sent')           # left with a key or a click elsewhere: at once, as before

    def test_the_ended_page_waits_as_long_as_the_report_goes_not_a_number_of_pictures(self):
        lua, g, tick = self.run_block()
        lua.execute("page.report.send('REPORT|0|ended|')")
        lua.execute('ended()')
        for second in range(1, 41):                 # 200 pictures a second, 40 s: more than the 6,000 pictures it had
            g.now = 100 + second
            self.says(g, 7 + second, f"state = 'sending', step = 'sending', sent = {second}, size = 41")
            self.pictures(tick, 200)
        self.says(g, 60, "state = 'sent', code = 'R-9XWZ'")
        self.pictures(tick)
        self.assertEqual(self.logs(g)[-1], 'MP_MENU_REPORT page=sent after=40')   # the ended page draws rows of its own


HOST_LEFT = r"""
; mask, now, asked, written = 0, 100, {}, {}
gate.poll = function() return {active=active, issued=1830, dropped=mask} end
function getElapsedTime() return now, 0 end   -- X4's returns two values (hl5, 7 Dec: tonumber(a, 0) failed)
ticklog.host_left_save = function(tick) asked[#asked+1]=tick; return true end
ticklog.local_save = function(tick, label) written[#written+1]='rows'..tick; return function() written[#written+1]='saved'; return (label or 'connection-lost')..'-t'..tick end end
"""


class HostLeft(unittest.TestCase):
    """7 Dec playtest: the host quit and player 2's game neither saved nor stopped (items 18, 20)."""
    def run_block(self, extra=''):
        lua = LuaRuntime()
        lua.execute(SETUP + ENDED + HOST_LEFT + extra)
        state, watch = lua.execute(BLOCK + '\nreturn mp_menu, mp_menu.session_watch')
        return lua, lua.globals(), state, watch

    def logs(self, g):
        return [g.logs[i] for i in range(1, len(g.logs) + 1)]

    def test_the_lowest_player_still_there_asks_for_the_save_and_each_ends_once_it_is_saved(self):
        lua, g, state, watch = self.run_block()
        watch()                                   # the host plays
        self.assertEqual(len(g.asked), 0)
        g.mask = 1                                # the relay dropped slot 1
        watch()
        self.assertEqual(list(g.asked.values()), [1830])   # player 2 is the lowest: it asks
        self.assertTrue(any(t.startswith('HOST_LEFT_SEEN slot=2 mask=1 lowest=2 ') for t in self.logs(g)))
        self.assertEqual(g.ticklog.host_left_since, 1830)
        self.assertIn('The host left the game', g.notices[1])
        watch()
        self.assertEqual((g.stops, state.ended), (0, None))   # waits for the save
        lua.execute("ticklog.host_left_saved = {name='host-left-t1900', tick=1900}")
        watch()
        self.assertEqual(g.stops, 1)
        ended = [t for t in self.logs(g) if t.startswith('SESSION_ENDED ')]
        self.assertEqual(ended, ['SESSION_ENDED slot=p2 cause=host_left reason=0 tick=1830 text=Your game was saved as '
                                 'host-left-t1900: Continue a game on the Multiplayer page has it.'])
        self.assertEqual(state.ended.title, 'The host left the game.')
        self.assertIn('[X4LAN] LOBBY REQUEST LEAVE', [g.requests[i] for i in range(1, len(g.requests) + 1)])
        watch()                                   # nothing more once ended
        self.assertEqual(g.stops, 1)

    def test_the_mask_of_the_lookahead_status_counts_as_the_chat_reads_it(self):
        lua, g, state, watch = self.run_block("; gate.poll = function() return {active=active, issued=1830} end; lstat = 'k=4'"
                                              "; gate.lookahead_status = function() return lstat end")
        watch()
        lua.execute("lstat = 'k=4 dropped=01'")
        watch()
        self.assertEqual(list(g.asked.values()), [1830])
        self.assertTrue(any(t.startswith('SESSION_WATCH slot=p2 active=1 dropped=1 poll=nil at=') for t in self.logs(g)), self.logs(g))

    def test_a_higher_slot_waits_and_the_relays_stop_reads_as_the_host_leaving(self):
        lua, g, state, watch = self.run_block("; cfg.slot = 'p3'; clients = 3")
        watch()
        g.mask = 1
        watch()
        self.assertEqual(len(g.asked), 0)          # player 2 asks
        g.ticklog.session_ended('stop', 1)         # the relay's time was over before this client's save
        self.assertEqual(state.ended.title, 'The host left the game.')
        self.assertEqual(state.ended.text, 'This game was saved on this PC (host-left-t1830): it is under Continue a game '
                                           'on the Multiplayer page.')

    def test_a_relay_that_goes_with_the_host_leaves_each_guest_its_own_save(self):
        """25 Dec (p65-apart1): the host left, the save for everyone was due 2 s later, and the relay on the host's PC ended
        before it: the guest's gate stopped with a socket error and nothing was saved. Now it saves its own world, as
        behind a broken connection; not when the save for everyone is there, and not when that watch is off."""
        for reason in (7, 8, 1):
            lua, g, state, watch = self.run_block()
            watch()
            g.mask = 1
            watch()
            g.ticklog.session_ended('stop', reason)
            self.assertEqual(list(g.written.values()), ['rows1830', 'saved'], reason)
            self.assertTrue(any(t.startswith(f'HOST_LEFT_LOCAL_SAVE slot=p2 reason={reason} saved=host-left-t1830 ')
                                for t in self.logs(g)), self.logs(g))
            self.assertEqual((state.ended.cause, state.ended.title), ('host_left', 'The host left the game.'))
            g.ticklog.session_ended('stop', reason)
            self.assertEqual(len(g.written), 2)                      # once
        lua, g, state, watch = self.run_block()
        watch()
        g.mask = 1
        watch()
        lua.execute("ticklog.host_left_saved = {name='host-left-t1900', tick=1900}")
        g.ticklog.session_ended('stop', 8)
        self.assertEqual(len(g.written), 0)
        self.assertIn('Your game was saved as host-left-t1900', state.ended.text)

    def test_without_a_save_it_ends_after_its_wait_and_a_stand_in_slot_1_is_no_host_leaving(self):
        lua, g, state, watch = self.run_block()
        watch()
        g.mask = 1
        watch()
        g.now = 100 + 99
        watch()
        self.assertEqual(g.stops, 0)
        g.now = 100 + 100
        watch()
        self.assertEqual((g.stops, state.ended.cause), (1, 'host_left'))
        self.assertEqual(list(g.written.values()), ['rows1830', 'saved'])   # nobody's save came: its own
        # slot 1 a stand-in from the start (a test's --solo): never seen playing, so never 'left'
        lua, g, state, watch = self.run_block('; mask = 1')
        for _ in range(5):
            watch()
        self.assertEqual((len(g.asked), g.stops, state.ended), (0, 0, None))
        # off
        lua, g, state, watch = self.run_block('; cfg.native_gate_host_left = false')
        watch()
        g.mask = 1
        watch()
        self.assertEqual((len(g.asked), g.stops), (0, 0))

    def test_a_game_hosted_by_its_player_2_ends_with_player_2_not_with_slot_1(self):
        """hostslot (7 Dec): a continued game hosted by its player 2 (native_gate_host_slot = 2). Slot 1 parked from the
        start or leaving later is a player gone, not the host; the host's slot in the mask is the host leaving, and then
        the lowest player still there (slot 1 here) asks for the save."""
        lua, g, state, watch = self.run_block("; cfg.slot = 'p3'; clients = 3; cfg.native_gate_host_slot = 2; mask = 1")
        for _ in range(3):
            watch()                                   # slot 1 parked from the start: nobody left
        g.mask = 1 + 4                                # slot 3 too (a player who quit): still no host leaving
        watch()
        self.assertEqual((len(g.asked), g.stops, state.ended), (0, 0, None))
        lua, g, state, watch = self.run_block("; cfg.slot = 'p1'; clients = 3; cfg.native_gate_host_slot = 2")
        watch()
        g.mask = 2                                    # the host (slot 2) left
        watch()
        self.assertEqual(list(g.asked.values()), [1830])   # player 1 is the lowest still there: it asks
        self.assertTrue(any(t.startswith('HOST_LEFT_SEEN slot=1 mask=2 lowest=1 ') for t in self.logs(g)), self.logs(g))

    def test_a_removed_player_is_told_the_host_removed_it(self):
        lua, g, state, watch = self.run_block("; gate.sync_view = function() return 'age_ms=10 count=9 refused=0 view=1|0|-|0|1:ab|1:30|2|5|ee:dead' end")
        g.ticklog.session_ended('stop', 193)
        self.assertEqual(state.ended.text, 'The host removed you from the game.')
        self.assertEqual(len(g.written), 0)
        lua, g, state, watch = self.run_block("; gate.sync_view = function() return 'age_ms=10 count=9 refused=0 view=1|0|-|0|1:ab|1:30|2|5' end")
        g.ticklog.session_ended('stop', 193)
        self.assertEqual(state.ended.text, LET_GO + ' This game was saved on this PC (connection-lost-t1830): it is under Continue a game '
                                                    'on the Multiplayer page.')

    def test_the_host_asks_for_a_save_at_the_first_desync_once(self):
        """Item 19 (7 Dec): on a desync the host makes a save, so its PC keeps its own world from right after the split."""
        extra = ("; cfg.slot = 'p1'; X4LAN_SYNCVIEW = {}; desyncs = {}; "
                 "ticklog.desync_save = function(step, tick) desyncs[#desyncs+1] = step..'@'..tick; return true end")
        lua, g, state, watch = self.run_block(extra)
        watch()
        self.assertEqual(len(g.desyncs), 0)
        lua.execute('X4LAN_SYNCVIEW.out_first = 1700')
        watch()
        watch()
        self.assertEqual(list(g.desyncs.values()), ['1700@1830'])   # once
        lua.execute('X4LAN_SYNCVIEW.out_first = 1900')
        watch()
        self.assertEqual(len(g.desyncs), 1)
        # player 2 does not ask (the host's world is the one to keep); off with native_gate_desync_save = false
        for more in ("; cfg.slot = 'p2'", '; cfg.native_gate_desync_save = false'):
            lua, g, state, watch = self.run_block(extra + more + '; X4LAN_SYNCVIEW.out_first = 1700')
            watch()
            self.assertEqual(len(g.desyncs), 0, more)

    def test_a_silent_relay_saves_this_world_and_ends_the_session(self):
        lua, g, state, watch = self.run_block("; view = 'age_ms=500 count=40 refused=0 view=x'; "
                                              "gate.sync_view = function() return view end")
        watch()
        self.assertEqual(g.stops, 0)
        g.view = 'age_ms=61000 count=40 refused=0 view=x'
        watch()
        g.now = 102.9
        watch()
        self.assertEqual(g.stops, 0)               # the silence must last 3 s of this client's frames
        g.now = 103
        watch()
        self.assertEqual(g.stops, 1)
        self.assertEqual(list(g.written.values()), ['rows1830', 'saved'])   # rows before the stop, the save after it
        self.assertTrue(any(t.startswith('RELAY_SILENT slot=2 age_ms=61000 limit_s=60 ') for t in self.logs(g)))
        self.assertEqual(state.ended.cause, 'lost')
        self.assertIn('the connection was lost. This game was saved on this PC (connection-lost-t1830)', state.ended.text)
        # with reconnect the limit waits out its 600 s; no view yet (count 0) or a client catching up: nothing
        for extra, view in (("; gate.reconnect_status = function() return 'reconnect=1 catching=0 back=0' end",
                             'age_ms=61000 count=40 refused=0 view=x'),
                            ("; gate.reconnect_status = function() return 'reconnect=1 catching=1 back=0' end",
                             'age_ms=999000 count=40 refused=0 view=x'),
                            ('', 'age_ms=99000 count=0 refused=0 view=x')):
            lua, g, state, watch = self.run_block(extra + "; gate.sync_view = function() return '" + view + "' end")
            for t in (100, 110, 200):
                g.now = t
                watch()
            self.assertEqual(g.stops, 0)

    def test_a_broken_connection_saves_this_world_too(self):
        """hl10 (7 Dec): the host's X4, launcher and relay ended at once; the joiner's gate stopped with a socket error
        (reason 8) before any silence, and its game was not saved. A connection stop saves this client's world as the
        silence does, once; other stops do not."""
        lua, g, state, watch = self.run_block()
        g.ticklog.session_ended('stop', 8)
        self.assertEqual(list(g.written.values()), ['rows1830', 'saved'])
        self.assertTrue(any(t.startswith('CONNECTION_ERROR_SAVE slot=p2 reason=8 saved=connection-lost-t1830 ') for t in self.logs(g)))
        self.assertEqual(state.ended.text, 'The connection to the other players was lost. This game was saved on this PC '
                                           '(connection-lost-t1830): it is under Continue a game on the Multiplayer page.')
        g.ticklog.session_ended('stop', 8)
        self.assertEqual(len(g.written), 2)                          # once
        lua, g, state, watch = self.run_block()   # its line was back in time for the relay's word: let go (25 Dec, 45 s dead)
        g.ticklog.session_ended('stop', 193)
        self.assertEqual(list(g.written.values()), ['rows1830', 'saved'])
        for reason, extra in ((1, ''), (8, '; cfg.native_gate_host_left = false'), (193, '; cfg.native_gate_host_left = false')):
            lua, g, state, watch = self.run_block(extra)
            g.ticklog.session_ended('stop', reason)
            self.assertEqual(len(g.written), 0, (reason, extra))     # the end for everyone, or off: no save

    def test_a_host_who_left_during_the_load_ends_the_wait_in_plain_words_without_a_save(self):
        """23 Dec: the host left while player 2 loaded; its gate waited at step 0 for a relay that was gone. The gate now
        ends that wait (relay_silent, reason 7). No save: this world is the host's save again, and its one file may
        hold the save of an earlier broken game."""
        lua, g, state, watch = self.run_block('; gate.poll = function() return {active=active, issued=0} end')
        g.ticklog.session_ended('stop', 7)
        self.assertEqual(len(g.written), 0)
        self.assertEqual(state.ended.text, 'The host left the game, or the connection to it was lost, before the game began.')


MP_CHECK = 30
LET_GO = 'The others heard nothing from this PC for too long (its connection, or one very long step) and play on without it.'


if __name__ == '__main__':
    unittest.main()
