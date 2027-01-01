"""A long session tells every player in good time that its runtime IDs run out, saves the game for everyone before the
end and says so in plain words at the end (the probe's mp_menu.ids_watch and mp_menu_end, the lobby page's Resync section;
lockstep_runtime_ids.h "The session's length"). 9 Dec, the owner: a game left running all night ran out of IDs; the gate
stopped with "one of the multiplayer checks failed" and no save. Synthetic: the probe's in-session block and the lobby
page in LuaJIT (lupa), no X4."""
import math
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import x4_widget_fake as fake  # noqa: E402
from test_native_gate_lobby_views import launcher_lobby  # noqa: E402
from test_native_gate_lobby_views import LOBBY, MP_BLOCK, PROBE, SESSION  # noqa: E402

# The test limit's arming (native_gate_runtime_ids_limit): ticklog.rid_limit_arm and its wrap of gate.runtime_ids.
_ARM_START = PROBE.index('function ticklog.rid_limit_arm(base)')
ARM_BLOCK = PROBE[_ARM_START:PROBE.index('  return armed\n end\nend\n', _ARM_START) + len('  return armed\n end\nend\n')]

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover - the suite's other Lua tests need it as well
    LuaRuntime = None

LIMIT = 29 * 2 ** 20
SETUP = r"""
notices, chat, asked, local_saves = {}, {}, {}, {}
X4LAN_NATIVE_GATE_DEFAULTS = {notice = function(text) notices[#notices + 1] = text end}
X4LAN_CHAT = {started = true, notice = function(text, color, kind, show_s)
  chat[#chat + 1] = {text = text, color = color, kind = kind, show_s = show_s} end}
gate.sync_view = function() return 'age_ms=10 count=1 refused=0 view=1300|7|120|1|1:aa,2:bb||-|-' end
ids = {head = 1500000, limit = %d, stage = 'set', mode = 'set'}
gate.runtime_ids_status = function()
  return 'mode=' .. ids.mode .. ' base=65536 installed=1 restored=0 stage=' .. ids.stage .. ' failures=0 frame=9 head_before=845 cut=723 ' ..
    'skipped=64691 next=0000000000180083 allocs=1507459 head=' .. ids.head .. ' tail=2097152 free=524158 live=1505893 ' ..
    'local=1,ui:0/0/1048575,view:42/0/1048534 limit=' .. ids.limit
end
ticklog.long_save = function(tick) asked[#asked + 1] = tick return true end
ticklog.local_save = function(tick, label, what)
  return function() local_saves[#local_saves + 1] = what return label .. '-t' .. tick end
end
cfg = {slot = 'p2', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {files = {}, session = true}}
""" % LIMIT


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class LongSession(unittest.TestCase):
    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute(SETUP)
        self.g = lua.globals()
        self.g.mp_menu = lua.execute(MP_BLOCK + '\nreturn mp_menu')   # (a local of the probe's chunk)
        self.watch = self.g.mp_menu.ids_watch

    def chat(self):
        return [self.g.chat[i + 1] for i in range(len(self.g.chat))]

    def rows(self, start):
        return [r for r in self.g.logs.values() if r.startswith(start)]

    def at(self, share, now, tick):
        self.g.ids.head = math.ceil(LIMIT * share)
        return self.watch(now, tick)

    def test_quiet_below_85_percent_and_outside_set_mode(self):
        for share, now in ((0.05, 100), (0.5, 200), (0.84, 300)):
            self.assertFalse(self.at(share, now, 10))
        self.assertEqual(self.chat(), [])
        self.g.ids.mode = 'observe'
        self.assertFalse(self.at(0.99, 400, 10))
        self.assertEqual(self.chat(), [])
        self.assertEqual(self.g.mp_menu.ids.level, 0)

    def test_every_player_is_told_at_85_and_95_percent_with_the_time_left_the_host_how_to_resync(self):
        """85 %: once, with the time left at the pace of the last half hour; 95 %: again every 5 minutes, urgent. The host is
        told how to resync, a player to ask the host; nobody restarts anything."""
        for k, is_host in ((1, True), (2, False), (3, False), (8, False)):
            with self.subTest(slot=k):
                self.setUp()
                self.lua.execute(f"cfg.slot = 'p{k}'")
                self.assertFalse(self.at(0.80, 100, 1000))
                # 1% of the limit in 10 minutes: 15 % left takes 150 minutes, about 2.5 hours (rounded to whole hours: 3)
                self.assertTrue(self.at(0.85, 100 + 3000, 90000))
                text = self.chat()[-1].text
                self.assertIn('A long game: this multiplayer session has used 85 % of the object IDs one session can hand out', text)
                self.assertIn('left at this pace', text)
                self.assertIn('A resync saves the game and continues it for everyone from a fresh load, everyone where they are', text)
                if is_host:
                    self.assertIn('You are the host: resync at a convenient moment (Escape, Multiplayer session, Resync; or type /resync in the chat).', text)
                else:
                    self.assertIn('Ask the host to resync at a convenient moment.', text)
                    self.assertNotIn('You are the host', text)
                self.assertEqual(self.chat()[-1].color, 'text_warning')
                self.assertEqual(list(self.g.notices.values())[-1], text)   # the info line as well
                self.assertFalse(self.at(0.90, 3200, 92000))                # 85..95: once only
                self.assertTrue(self.at(0.95, 3300, 94000))
                self.assertIn('THIS GAME IS NEAR ITS END', self.chat()[-1].text)
                self.assertIn('At the end the game is saved for every player and the session ends.', self.chat()[-1].text)
                self.assertEqual(self.chat()[-1].color, 'text_error')
                self.assertFalse(self.at(0.955, 3500, 95000))
                self.assertTrue(self.at(0.96, 3600, 96000))                 # again after 5 minutes
                self.assertEqual(len(self.g.asked), 0)                      # no save before 98 %
                self.assertEqual(self.g.stops, 0)

    def test_the_time_left_comes_from_the_pace(self):
        m = self.g.mp_menu
        self.at(0.50, 0, 1)
        self.at(0.50 + 0.01, 600, 2)          # 1 % in 10 minutes
        self.assertAlmostEqual(m.ids.left, 0.49 * 60000, delta=30)
        self.assertEqual(m.ids.left_text, 'about 8 hours')
        for seconds, text in ((7200, 'about 2 hours'), (3000, 'about an hour'), (1200, 'about 20 minutes'), (30, 'about a minute')):
            self.assertEqual(m.ids_left_text(seconds), text)
        self.assertIsNone(m.ids_left_text(None))

    def test_at_98_percent_the_host_saves_the_game_for_everyone_once(self):
        for k, is_host in ((1, True), (2, False), (3, False)):
            with self.subTest(slot=k):
                self.setUp()
                self.lua.execute(f"cfg.slot = 'p{k}'")
                self.assertTrue(self.at(0.981, 100, 5000))
                self.assertEqual(list(self.g.asked.values()), [5000] if is_host else [])
                text = self.chat()[-1].text
                self.assertIn('The game is saved now for every player (long-session).', text)
                self.assertIn('Resync now' if is_host else 'Ask the host to resync now', text)
                self.at(0.99, 200, 5100)
                self.at(0.995, 1000, 6000)
                self.assertEqual(len(self.g.asked), 1 if is_host else 0)    # once
                self.assertTrue(self.rows('IDS_SAVE host=' + ('true' if is_host else 'false')))
                self.assertTrue(self.rows('IDS_BUDGET pct=98.1 '))

    def test_the_end_names_the_save_instead_of_a_failed_check(self):
        """At the limit every client's gate stops with 130 (stage ids_exhausted): the ended page says why in plain words
        and names the host's long-session save."""
        self.g.ticklog.long_saved = self.lua.eval("{name = 'long-session-t5040', tick = 5040}")
        self.g.ids.stage = 'ids_exhausted'
        ended = self.g.mp_menu.end_session('stop', 130)
        self.assertEqual(ended.title, 'The session reached its length limit.')
        self.assertIn('One multiplayer session can hand out only so many object IDs', ended.text)
        self.assertIn('The game was saved as long-session-t5040: the host continues it with Continue a game on the Multiplayer page', ended.text)
        self.assertNotIn('checks failed', ended.text)
        self.assertEqual(len(self.g.local_saves), 0)

    def test_without_the_hosts_save_each_pc_saves_its_own_world_at_the_end(self):
        self.g.ids.stage = 'ids_exhausted'
        ended = self.g.mp_menu.end_session('stop', 130)
        self.assertEqual(list(self.g.local_saves.values()), ['the session reached its limit'])
        self.assertIn('The game was saved as long-session-t1830', ended.text)
        self.assertTrue(self.rows('IDS_END_SAVE slot=p2 saved=long-session-t1830 '))

    def test_another_runtime_id_stop_keeps_its_words(self):
        self.g.ids.stage = 'local_exhausted'
        ended = self.g.mp_menu.end_session('stop', 130)
        self.assertEqual(ended.text, 'This game stopped taking part: one of the multiplayer checks failed (130).')
        self.assertEqual(len(self.g.local_saves), 0)

    def test_a_failed_check_names_itself_on_the_ended_page(self):
        """11 Dec: player 2's game stopped with 161 and its page said only that a check failed; the why was in its X4 log
        alone. The page now names the check (reason, name, the module's why) so the player can read it out."""
        self.lua.execute("X4LAN_NATIVE_GATE_DEFAULTS.STOP_REASONS = {[161] = 'pilot slots'}")
        self.lua.execute("gate.pilot_why = function() return 'reason=161 pilot=live native=failed fail=owner_scope arm_why=- "
                         "foot=live foot_why=- slots=failed slots_why=owner_scope leave=- slot_switches=0/0 slot_refusals=1' end")
        ended = self.g.mp_menu.end_session('stop', 161)
        self.assertEqual(ended.text, 'This game stopped taking part: one of the multiplayer checks failed (161 pilot slots: owner_scope).')

    def test_a_check_without_its_own_why_names_the_failed_pass(self):
        self.lua.execute("gate.pilot_why = function() return 'reason=155 pilot=live native=failed fail=seat_moved arm_why=-' end")
        ended = self.g.mp_menu.end_session('stop', 155 + 2)
        self.assertEqual(ended.text, 'This game stopped taking part: one of the multiplayer checks failed (157: seat_moved).')
        self.lua.execute("gate.pilot_why = function() return 'reason=157 pilot=live native=failed fail=- arm_why=-' end")
        self.g.mp_menu.ended = None
        ended = self.g.mp_menu.end_session('stop', 157)
        self.assertEqual(ended.text, 'This game stopped taking part: one of the multiplayer checks failed (157).')

    def test_a_check_with_no_why_at_all_still_says_which_one(self):
        """24 Dec, the players' reports: seven games stopped with 102 and five with 185, and the page said only 'one of the
        multiplayer checks failed'."""
        self.lua.execute("X4LAN_NATIVE_GATE_DEFAULTS.STOP_REASONS = {[102] = 'lookahead ahead', [185] = 'on foot'}")
        ended = self.g.mp_menu.end_session('stop', 102)
        self.assertTrue(ended.text.endswith(' failed (102 lookahead ahead).'), ended.text)
        self.g.mp_menu.ended = None
        self.lua.execute("gate.pilot_why = function() return 'reason=185 pilot=foot_controller fail=- foot=failed "
                         "foot_why=foot_controller foot_state=2' end")
        ended = self.g.mp_menu.end_session('stop', 185)
        self.assertTrue(ended.text.endswith(' failed (185 on foot: foot_controller).'), ended.text)

    def test_an_end_that_is_no_failed_check_does_not_say_so(self):
        for reason, words in ((6, "X4's window was closed on this PC"), (2, 'X4 was loading when the next step'),
                              (26, 'This game did not get ready in time')):
            with self.subTest(reason=reason):
                self.g.mp_menu.ended = None
                ended = self.g.mp_menu.end_session('stop', reason)
                self.assertTrue(ended.text.startswith(words), ended.text)
                self.assertNotIn('check', ended.text)

    def test_a_host_who_left_during_the_load_comes_before_this_pcs_own_reason(self):
        """28 Dec: the friend's page said "X4's window was closed on this PC"; the host had left 82 s before."""
        self.lua.execute("issued, lobby_state = 0, {phase = 'session', host_gone = 'left'}; gate.poll = function() return {active = 0, issued = issued} end; "
                         "loadfile = function() return function() return lobby_state end end")

        def words(reason):
            self.g.mp_menu.ended = None
            return self.g.mp_menu.end_session('stop', reason).text
        for reason in (6, 7, 8, 26):
            self.assertEqual(words(reason), 'The host left the game, or ended it, while this PC was still loading.')
        self.lua.execute("lobby_state.host_gone = 'lost'")
        self.assertTrue(words(6).startswith('The host left the game, or the connection to it was lost, while'))
        self.lua.execute("lobby_state.host_gone = nil")                # the host is there: the player's own close
        self.assertTrue(words(6).startswith("X4's window was closed on this PC"))
        self.lua.execute("lobby_state.host_gone = 'left'; issued = 400")   # the game had begun here: its own reasons
        self.assertTrue(words(6).startswith("X4's window was closed on this PC"))

    def test_the_hosts_resync_ui_knows_the_long_session_and_a_press_in_sync_says_resync(self):
        ui = self.g.X4LAN_RESYNC_UI
        self.assertIsNone(ui.state().long)
        self.at(0.70, 0, 1)
        self.at(0.86, 600, 2)
        state = ui.state()
        self.assertEqual((state.long, state.flagged), (86, False))
        self.assertTrue(state.long_left.startswith('about'))
        self.lua.execute("saves = {}; ticklog.desync_save = function(step, tick, why) saves[#saves + 1] = step .. '@' .. tick .. ':' .. tostring(why) return true end")
        self.lua.execute("cfg.slot = 'p1'")
        self.assertTrue(ui.start())
        self.assertEqual(list(self.g.saves.values()), ['1830@1830:resync'])
        self.assertIn('[X4LAN] LOBBY REQUEST RESYNC', list(self.g.requests.values()))

    def test_a_test_limit_counts_from_the_seal(self):
        """native_gate_runtime_ids_limit = N puts the limit N slots past the seal's head: the share counts the budget left
        at the seal (live-8, 10 Dec: a 1.56 M load showed 84 % of a 300,000 test limit at the first read, and the 85 %
        notice came at once). The real limit still counts from 0 (the other tests)."""
        self.lua.execute("cfg.native_gate_runtime_ids_limit = 300000")
        self.g.ids.limit = 1560000 + 300000
        self.g.ids.head = 1560000
        self.assertFalse(self.watch(100, 10))
        self.assertEqual((self.g.mp_menu.ids.pct, self.g.mp_menu.ids['from']), (0, 1560000))
        self.g.ids.head = 1560000 + 150000
        self.assertFalse(self.watch(400, 20))
        self.assertEqual(self.chat(), [])
        self.g.ids.head = 1560000 + 258000
        self.assertTrue(self.watch(700, 30))
        self.assertTrue(self.rows('IDS_NOTICE pct=86.0 level=1 count=1 '), list(self.g.logs.values())[-5:])
        self.assertTrue([r for r in self.rows('IDS_BUDGET pct=86.0 ') if r.endswith(' from=1560000')])

    def test_the_session_watch_runs_it_on_every_client(self):
        self.g.ids.head = math.ceil(LIMIT * 0.9)
        self.g.mp_menu.session_watch()
        self.assertTrue(self.rows('IDS_NOTICE pct=90.0 level=1 count=1 '), list(self.g.logs.values())[-10:])


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class TestLimitArming(unittest.TestCase):
    """native_gate_runtime_ids_limit = N rides on gate.runtime_ids (the arming function is at LuaJIT's length limit): after a
    set arm, gate.runtime_ids_limit(N); refused, the arm answers 0 and the probe's assert names it."""
    def run_arm(self, config, base=65536, limit_ok=1):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(f"""logs, calls = {{}}, {{}}
          -- no global log: in the probe the helper log is a local defined further down (9 Dec: with the test limit set
          -- both clients ended with "attempt to call global 'log'"); the rows go out by DebugError
          function DebugError(text) logs[#logs + 1] = text end
          ticklog = {{}}
          cfg = {config}
          gate = {{runtime_ids = function(b) calls[#calls + 1] = 'arm ' .. b return 1 end,
                   runtime_ids_limit = function(n) calls[#calls + 1] = 'limit ' .. n return {limit_ok} end}}""")
        lua.execute(ARM_BLOCK)
        g = lua.globals()
        return g.gate.runtime_ids(base), list(g.calls.values()), list(g.logs.values())

    def test_absent_nothing_more(self):
        self.assertEqual(self.run_arm('{}'), (1, ['arm 65536'], []))

    def test_a_test_limit_follows_the_arm(self):
        self.assertEqual(self.run_arm('{native_gate_runtime_ids_limit = 200000}'),
                         (1, ['arm 65536', 'limit 200000'], ['[X4LAN] NATIVE_GATE RUNTIME_IDS_LIMIT after=200000']))

    def test_a_refused_limit_refuses_the_arm(self):
        for config, base, ok in (('{native_gate_runtime_ids_limit = 200000}', 65536, 0), ("{native_gate_runtime_ids_limit = 'x'}", 65536, 1),
                                 ('{native_gate_runtime_ids_limit = 1.5}', 65536, 1), ('{native_gate_runtime_ids_limit = 200000}', 0, 1)):
            with self.subTest(config=config, base=base):
                armed, _, logs = self.run_arm(config, base, ok)
                self.assertEqual(armed, 0)
                self.assertTrue(logs[-1].startswith('[X4LAN] NATIVE_GATE RUNTIME_IDS_LIMIT refused'), logs)


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class LongSessionPage(unittest.TestCase):
    def page(self, slot, state_lua):
        lua = LuaRuntime()
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute("X4LAN_CONFIG = {lobby = {files = {}, session = true}}")
        lua.execute(LOBBY)
        g = lua.globals()
        g.files['./extensions/x4_lan_lab/lobby/state.lua'] = launcher_lobby.state_text(3, 'session', [], code='K7QX-3FNA')
        lua.execute("cfg = {slot = 'p%d', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {files = {}, session = true}}"
                    "; ticklog = {save_clock = function(tick) return tick end}; started = 0; rstate = %s"
                    "; X4LAN_RESYNC_UI = {state = function() return rstate end, start = function() started = started + 1 return true end,"
                    " cancel = function() return true end}" % (slot, state_lua))
        install = lua.execute(MP_BLOCK + '\nreturn mp_menu.install')
        install()
        g.menu.submenuHandler('x4lan_mp')
        drawn = fake.Drawn(lua, g)
        self.assertEqual(fake.lua_list(g.widget_errors), [])
        return g, drawn

    def test_the_host_has_the_resync_button_in_a_long_session_and_the_others_are_told(self):
        g, drawn = self.page(1, "{flagged = false, long = 96, long_left = 'about 20 minutes'}")
        self.assertIn('A long game: 96 % of the object IDs one session can hand out are used, about 20 minutes left at this pace. '
                      'Press Resync at a convenient moment: the game is saved and goes on for everyone from a fresh load (about 2 minutes).',
                      drawn.texts())
        drawn.press('Resync')
        self.assertEqual(g.started, 1)
        g, drawn = self.page(2, "{flagged = false, long = 86}")
        self.assertIn('A long game: 86 % of the object IDs one session can hand out are used. '
                      'The host can resync at a convenient moment (about 2 minutes for everyone).', drawn.texts())
        self.assertNotIn('Resync', drawn.buttons())
        g, drawn = self.page(2, "{flagged = false}")   # not long, in sync: no section for a player
        self.assertNotIn('Resync', list(drawn.texts()) + list(drawn.buttons()))
        g, drawn = self.page(1, "{flagged = false}")   # the host's (10 Dec): its way out of a stuck game, asked once
        drawn.press('Resync')
        self.assertEqual(g.started, 0)
        drawn.press('Yes, restart')                    # the same press clicked twice (lobbyfix-1): not a confirmation
        self.assertEqual(g.started, 0)
        g.clock = 102
        drawn.press('Yes, restart')
        self.assertEqual(g.started, 1)


if __name__ == '__main__':
    unittest.main()
