"""A game out of sync tells every player so at once, once, with what to do (the probe's
mp_menu.oos_watch, native_gate_probe.lua; docs/NETPLAY.md "Restart after a desync"). 9 Dec: a game continued after a
desync differed again from step 120, the host's launcher did not restart it, and both players played on in games that
differed with nothing on their screens. Synthetic: the probe's in-session block in LuaJIT (lupa), no X4."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import x4_widget_fake as fake  # noqa: E402
from test_native_gate_lobby_views import MP_BLOCK, SESSION  # noqa: E402

try:
    from lupa.luajit21 import LuaRuntime
except ImportError:   # pragma: no cover - the suite's other Lua tests need it as well
    LuaRuntime = None

SYNCVIEW = (Path(__file__).resolve().parents[1] / 'tools/dev/native_gate_syncview.lua').read_text(encoding='utf-8')
SETUP = r"""
notices, chat, said = {}, {}, {}
X4LAN_NATIVE_GATE_DEFAULTS = {notice = function(text) notices[#notices + 1] = text end}
X4LAN_CHAT = {started = true, notice = function(text, color, kind, show_s)
  chat[#chat + 1] = {text = text, color = color, kind = kind, show_s = show_s} end,
  desync_said = function(step) said[#said + 1] = step end}
sync_text = 'age_ms=10 count=1 refused=0 view=1300|7|120|1|1:aa,2:bb||-|-'
gate.sync_view = function() return sync_text end
cfg = {slot = 'p2', native_gate_tick_hz = 30, host = '127.0.0.1', port = 47000, lobby = {files = {}, session = true}}
"""


@unittest.skipUnless(LuaRuntime, 'needs lupa (LuaJIT)')
class OutOfSyncNotice(unittest.TestCase):
    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(SESSION + fake.WIDGETS + fake.MENU + '\nmenu.isStartmenu = false\n')
        lua.execute(SETUP)
        lua.execute(SYNCVIEW)   # the split rule (X4LAN_SPLIT_JUDGE)
        self.g = lua.globals()
        self.g.mp_menu = lua.execute(MP_BLOCK + '\nreturn mp_menu')   # (a local of the probe's chunk)
        # these tests' default view: a split from 120 still apart at 1300: told at once (the check: its own tests)
        self.watch = self.g.mp_menu.oos_watch

    def chat(self):
        return [self.g.chat[i + 1].text for i in range(len(self.g.chat))]

    def slot(self, k, host=None):
        self.lua.execute(f"cfg.slot = 'p{k}'; cfg.native_gate_host_slot = {host or 'nil'}")

    def test_every_player_is_told_once_in_one_short_line_and_the_same_desync_stays_quiet(self):
        """9 Dec, the owner: every player is told at once (not 25 s later) that the game is out of sync and who resyncs;
        1 Jan, the owner: after five minutes it does so by itself. 12 Dec, the owner (several
        desyncs in a live game): the same long line again every 2 minutes, in the chat and on X4's info line, was too
        intrusive: now one short line, in the chat only, once; the same desync then stays quiet (the log keeps a row)."""
        for k, is_host in ((2, False), (1, True), (3, False)):
            with self.subTest(slot=k):
                self.setUp()
                self.slot(k)
                self.assertFalse(self.watch(100, 10))              # no split known: nothing
                self.lua.execute('X4LAN_SYNCVIEW = {out_first = 120}')
                self.assertTrue(self.watch(100, 121))              # at once
                self.assertEqual(len(self.chat()), 1)
                text = self.chat()[0]
                if is_host:
                    self.assertEqual(text, 'OUT OF SYNC since step 120. The game resyncs by itself in 5 minutes. You are the host: to '
                                           'do it now, Escape, Multiplayer session, Resync; or type /resync in the chat.')
                else:
                    self.assertEqual(text, 'OUT OF SYNC since step 120. The game resyncs by itself in 5 minutes, or sooner when '
                                           'the host does it.')
                self.assertEqual((self.g.chat[1].color, self.g.chat[1].kind, self.g.chat[1].show_s),
                                 ('text_error', 'resync', 45))
                self.assertEqual(len(self.g.notices), 0)           # one place in X4: not X4's info line as well
                self.assertEqual(list(self.g.said.values()), [120])   # the chat knows: its report lines stay quiet
                for now, tick in ((219, 900), (220, 1500), (339, 2000), (340, 2500), (2000, 60000)):
                    self.assertFalse(self.watch(now, tick))        # no repeat, ever, for the same desync
                self.assertEqual(len(self.chat()), 1)
                self.assertEqual(len(self.g.notices), 0)
                rows = [r for r in self.g.logs.values() if r.startswith('OOS_')]
                self.assertEqual(rows, ['OOS_NOTICE first=120 count=1 save=- at=121', 'OOS_STILL first=120 quiet=1 at=1500',
                                        'OOS_STILL first=120 quiet=2 at=2500', 'OOS_STILL first=120 quiet=3 at=60000'])
                self.assertIn('OUT OF SYNC since step 120', self.g.mp_menu.page_line(5))   # the session page still says it

    def test_a_new_desync_is_told_again(self):
        """A desync after a resync is a new one: the continued game's load starts the probe afresh and tells it once
        again; within one session another first step (a later real split) is told once as well."""
        self.slot(1)
        self.lua.execute('X4LAN_SYNCVIEW = {out_first = 120}')
        self.assertTrue(self.watch(100, 121))
        self.assertFalse(self.watch(300, 5000))
        self.setUp()                                               # the resync: the continued game's own probe state
        self.slot(1)
        self.assertFalse(self.watch(10, 50))
        self.lua.execute('X4LAN_SYNCVIEW = {out_first = 9000}')
        self.assertTrue(self.watch(20, 9001))
        self.assertEqual(self.chat(), ['OUT OF SYNC since step 9000. The game resyncs by itself in 5 minutes. You are the host: to '
                                       'do it now, Escape, Multiplayer session, Resync; or type /resync in the chat.'])
        self.assertFalse(self.watch(200, 12000))
        self.lua.execute('X4LAN_SYNCVIEW = {out_first = 15000}')   # another first step: a new desync
        self.assertTrue(self.watch(201, 15001))
        self.assertFalse(self.watch(400, 20000))
        self.assertEqual([t.split('.')[0] for t in self.chat()], ['OUT OF SYNC since step 9000', 'OUT OF SYNC since step 15000'])

    def test_without_the_chat_the_line_goes_to_x4s_info_line_once(self):
        self.lua.execute('X4LAN_CHAT.started = false; X4LAN_SYNCVIEW = {out_first = 120}')
        self.assertTrue(self.watch(100, 121))
        self.assertFalse(self.watch(220, 1500))
        self.assertEqual(list(self.g.notices.values()), ['OUT OF SYNC since step 120. The game resyncs by itself in 5 minutes, or '
                                                         'sooner when the host does it.'])
        self.assertEqual(len(self.chat()), 0)

    def test_it_says_by_itself_only_where_that_is_so(self):
        for cfg, k, chat, line in (
                ('cfg.native_gate_server_slot = 1', 2,
                 '. The game resyncs by itself in 5 minutes, or now when a player types /resync in the chat.', ': it resyncs by itself after 5 minutes'),
                ('', 1, '. The game resyncs by itself in 5 minutes. You are the host: to do it now, Escape, Multiplayer session, Resync; or type '
                 '/resync in the chat.', ': it resyncs by itself after 5 minutes; to do it now, Escape, Multiplayer session, Resync; or type /resync in the chat'),
                ('cfg.native_gate_resync_by_itself = false', 1, ': nothing restarts by itself. You are the host: to resync, Escape, Multiplayer '
                 'session, Resync; or type /resync in the chat.', ': to resync, Escape, Multiplayer session, Resync; or type /resync in the chat'),
                ("mp_menu.resync.state = {phase = 'flagged'}", 1, ': nothing restarts by itself. You are the host: to resync, Escape, Multiplayer '
                 'session, Resync; or type /resync in the chat.', ': to resync, Escape, Multiplayer session, Resync; or type /resync in the chat'),
                ("mp_menu.resync.state = {phase = 'flagged', by_itself = 5}", 1, '. The game resyncs by itself in 5 minutes. You are the host: to do '
                 'it now, Escape, Multiplayer session, Resync; or type /resync in the chat.',
                 ': it resyncs by itself after 5 minutes; to do it now, Escape, Multiplayer session, Resync; or type /resync in the chat')):
            with self.subTest(cfg):
                self.setUp()
                self.slot(k)
                self.lua.execute(cfg + ' X4LAN_SYNCVIEW = {out_first = 120}')
                self.assertTrue(self.watch(100, 121))
                self.assertEqual(self.chat(), ['OUT OF SYNC since step 120' + chat])
                self.assertEqual(self.g.mp_menu.page_line(5), 'OUT OF SYNC since step 120' + line)

    def view(self, text):
        self.lua.execute("sync_text = 'age_ms=10 count=1 refused=0 view=%s'" % text)

    def test_a_split_is_checked_quietly_and_one_that_heals_is_told_in_sync(self):
        """10 Dec, the owner's hand test: the digests differed for 12 steps and were equal again; the notice had already
        said "will not come back together". While a split is checked nothing is shown; one equal again for 65 compared
        steps is told once, quietly, as in sync; the page says so; no Resync is flagged."""
        m = self.g.mp_menu
        self.lua.execute("X4LAN_SYNCVIEW = {out_first = 130953}")
        self.view('130958|6|130953|1|1:aa,2:bb||-|-|||130953:130958||')
        self.assertFalse(self.watch(10, 130959))                   # checking: nothing on the screen
        self.assertEqual(len(self.chat()), 0)
        self.assertEqual(m.page_line(5), 'In sync with the other players (checking a difference at step 130953)')
        self.view('130970|12|130953|0|1:cc,2:cc||-|-|||130953:130964||')
        self.assertFalse(self.watch(11, 130971))
        self.view('131031|12|130953|0|1:ee,2:ee||-|-|||130953:130964||')
        self.assertTrue(self.watch(13, 131032))                    # equal for 67 compared steps: healed, told once
        self.assertEqual(self.chat()[-1], '12 steps differed from step 130953 and matched again: the game is in sync.')
        self.assertEqual(self.g.chat[1].color, 'text_normal')
        self.assertFalse(self.watch(200, 135000))                  # nothing again while it stays equal
        self.assertEqual(m.page_line(5), '12 steps differed from step 130953 and matched again: the game is in sync')
        self.assertFalse(self.g.X4LAN_RESYNC_UI.state().flagged)
        self.view('135010|13|130953|1|1:aa,2:bb||-|-|||135008:135010||')
        self.assertFalse(self.watch(201, 135011))                  # a new split: checked on its own
        self.view('135070|73|130953|1|1:aa,2:bb||-|-|||135008:135070||')
        self.assertTrue(self.watch(202, 135071))                   # still apart 60 steps on: out of sync
        self.assertIn('OUT OF SYNC since step 135008', self.chat()[-1])
        self.assertIn('OUT OF SYNC since step 135008', m.page_line(5))
        self.assertTrue(self.g.X4LAN_RESYNC_UI.state().flagged)
        rows = [r for r in self.g.logs.values() if r.startswith('OOS_')]
        self.assertEqual([r.split(' ')[0] for r in rows], ['OOS_CHECKING', 'OOS_HEALED', 'OOS_CHECKING', 'OOS_NOTICE'])

    def test_a_split_they_were_told_of_that_is_equal_again_is_told_once_in_one_line(self):
        """31 Dec, the owner's round on a server: told as out of sync at 3,430, equal again from 3,740 on, and the page said
        OUT OF SYNC for as long as they played. Where sectors have owners each player is told so, in one line, and nothing is
        flagged any longer. What the check holds back in a split stays held (no session ends for what was unlike in it)."""
        m = self.g.mp_menu
        for k in (1, 2, 8):
            with self.subTest(slot=k):
                self.setUp()
                m = self.g.mp_menu
                self.slot(k)
                self.lua.execute("""held = {}; gate.ui_replay_split = function(state) held[#held + 1] = state end
                  X4LAN_SYNCVIEW.cfg = {native_gate_sector_owner = {}}; X4LAN_SYNCVIEW.out_first = 3430""")
                self.view('3491|62|3430|1|1:aa,2:bb||-|-|||3430:3491||')
                self.assertTrue(self.watch(10, 3492))
                m.split_gate()
                self.assertIn('OUT OF SYNC since step 3430', self.chat()[-1])
                self.view('3740|240|3430|0|1:aa,2:aa||-|-|||3736:3736||')
                self.assertFalse(self.watch(18, 3741))
                self.assertTrue(self.g.X4LAN_RESYNC_UI.state().flagged)
                self.view('3801|240|3430|0|1:aa,2:aa||-|-|||3736:3736||')
                self.assertFalse(self.watch(20, 3802))             # the world itself is compared at 5,400
                self.view('5401|240|3430|0|1:aa,2:aa||-|-|||3736:3736||')
                self.assertTrue(self.watch(73, 5402))
                self.assertEqual(self.chat()[1:], ['The game is in sync again, nothing is needed.'])
                self.assertEqual(self.g.chat[2].color, 'text_normal')
                for now, tick in ((74, 5430), (400, 15000)):
                    self.assertFalse(self.watch(now, tick))        # once
                m.split_gate()
                self.assertEqual(list(self.g.held.values()), ['apart', 'apart'])
                self.assertFalse(self.g.X4LAN_RESYNC_UI.state().flagged)
                self.assertEqual(m.page_line(5), '240 steps differed from step 3430 and matched again: the game is in sync')
                # the next one that stays is told as out of sync, and as in sync again in its turn
                self.view('16070|310|3430|1|1:aa,2:bb||-|-|||16001:16070||')
                self.assertTrue(self.watch(500, 16071))
                self.assertIn('OUT OF SYNC since step 16001', self.chat()[-1])
                self.view('18000|310|3430|0|1:aa,2:aa||-|-|||16001:16070||')
                self.assertTrue(self.watch(700, 18001))
                self.assertEqual((len(self.chat()), self.chat()[-1]), (4, 'The game is in sync again, nothing is needed.'))
                self.assertFalse(self.g.X4LAN_RESYNC_UI.state().flagged)
                m.split_gate()                                     # what was unlike in a split ends no session behind it
                self.assertEqual(set(self.g.held.values()), {'apart'})
                self.assertEqual([r for r in self.g.logs.values() if r.startswith('UI_REF_SPLIT') and 'in_sync' in r], [])
                rows = [r.split(' ')[0] for r in self.g.logs.values() if r.startswith('OOS_') and 'STILL' not in r]
                self.assertEqual(rows, ['OOS_NOTICE', 'OOS_BACK', 'OOS_NOTICE', 'OOS_BACK'])

    def test_one_step_splits_that_match_again_are_in_sync_and_save_nothing(self):
        """11 Dec, the owner's games: one step differed (23392, then 30561; 577 in another game), the next was equal again;
        the second was told as out of sync for good and the host's PC saved a 54 MB desync save. Now: a quiet line for
        each, no out-of-sync notice, no Resync flagged, no desync save asked by the host."""
        self.slot(1)
        self.lua.execute("""saves = {}
          ticklog.desync_save = function(step, tick) saves[#saves + 1] = step .. '@' .. tick return true end
          X4LAN_SYNCVIEW = {out_first = 23392}""")
        m = self.g.mp_menu
        for compared, n, split in ((23400, 1, '23392:23392'), (23460, 1, '23392:23392'), (30570, 2, '30561:30561'),
                                   (30630, 2, '30561:30561'), (40000, 2, '30561:30561')):
            self.view(f'{compared}|{n}|23392|0|1:aa,2:aa||-|-|||{split}||')
            self.lua.execute(f'poll = {{issued = {compared + 8}, active = true}}')
            m.oos_watch(compared / 25, compared + 8)
            m.session_watch()
        self.assertEqual(self.chat(), ['One step differed at step 23392 and matched again: the game is in sync.',
                                       'One step differed at step 30561 and matched again: the game is in sync.'])
        self.assertEqual(len(self.g.saves), 0)
        self.assertFalse(self.g.X4LAN_RESYNC_UI.state().flagged)
        self.assertFalse(any(str(r).startswith('OOS_NOTICE') for r in self.g.logs.values()))
        # a census step differs (the census joins the digest at that one step only): a real desync at once, the save asked
        self.view('41410|3|23392|0|1:aa,2:aa||-|-|||41400:41400||')
        m.session_watch()
        self.assertEqual(list(self.g.saves.values())[:1], ['41400@1830'])
        self.assertIn('OUT OF SYNC since step 41400', self.chat()[-1])
        self.assertTrue(self.g.X4LAN_RESYNC_UI.state().flagged)

    def test_only_the_host_saves_once_and_uses_the_lasting_split_after_a_blip(self):
        self.lua.execute("""ticklog.desync_save = function(step) saves[#saves + 1] = step end
          X4LAN_SYNCVIEW = {out_first = 121}""")
        for host in (1, 2):
            for mode, expected in (('nil', [301]), ('true', [301]), ('false', [121])):
                for slot in (1, 2):
                    with self.subTest(host=host, slot=slot, mode=mode):
                        self.slot(slot, host)
                        self.lua.execute(f"""saves = {{}}
                            mp_menu.watch = {{}}
                            mp_menu.resync = {{}}
                            cfg.native_gate_desync_save_apart = {mode}""")
                        for step, count, start, last, diverged in ((130, 1, 121, 121, 0), (186, 1, 121, 121, 0),
                                                                  (360, 61, 301, 360, 1), (361, 62, 301, 361, 1),
                                                                  (420, 121, 301, 420, 1)):
                            other = 'bb' if diverged else 'aa'
                            self.view(f'{step}|{count}|121|{diverged}|1:aa,2:{other}||-|-|||{start}:{last}||')
                            self.g.mp_menu.session_watch()
                            due = slot == host and (mode == 'false' or step >= 361)
                            self.assertEqual(list(self.g.saves.values()), expected if due else [], step)

    def test_a_split_that_stays_apart_is_told_after_the_check(self):
        """The owner's second case (10 Dec, step 3528): every step apart from the split on: told when 60 steps of it are
        compared. Digests equal at single steps only (9 Dec) are no heal: told once it differs again 60 steps after its start."""
        self.lua.execute("X4LAN_SYNCVIEW = {out_first = 3528}")
        self.view('3534|7|3528|1|1:aa,2:bb||-|-|||3528:3534||')
        self.assertFalse(self.watch(10, 3535))
        self.view('3587|60|3528|1|1:aa,2:bb||-|-|||3528:3587||')
        self.assertFalse(self.watch(11, 3588))
        self.view('3588|61|3528|1|1:aa,2:bb||-|-|||3528:3588||')
        self.assertTrue(self.watch(12, 3589))
        self.assertIn('OUT OF SYNC since step 3528', self.chat()[-1])
        self.setUp()
        self.lua.execute("X4LAN_SYNCVIEW = {out_first = 120}")
        self.view('176|30|120|0|1:aa,2:aa||-|-|||120:175||')
        self.assertFalse(self.watch(11, 177))                      # equal at this step, a mismatch 1 step ago
        self.view('190|31|120|0|1:aa,2:aa||-|-|||120:179||')
        self.assertFalse(self.watch(12, 191))
        self.view('200|32|120|0|1:aa,2:aa||-|-|||120:199||')
        self.assertTrue(self.watch(13, 201))                       # 60 steps on, still flickering: out of sync
        self.assertIn('OUT OF SYNC since step 120', self.chat()[-1])

    def test_slots_1_2_3_and_8_each_told_at_once_the_host_how_to_resync(self):
        for k, host, is_host in ((1, None, True), (2, None, False), (3, None, False), (8, None, False),
                                 (3, 3, True), (1, 3, False), (8, 8, True)):   # a continued game hosted by its player 3, 8
            with self.subTest(slot=k, host=host):
                self.setUp()
                self.slot(k, host)
                self.lua.execute('X4LAN_SYNCVIEW = {out_first = 5051}')
                self.assertTrue(self.watch(50, 5052))
                text = self.chat()[-1]
                self.assertIn('OUT OF SYNC since step 5051', text)
                if is_host:   # the installed app's game: its page's button, and the chat
                    self.assertIn('You are the host: to do it now, Escape, Multiplayer session, Resync; or type /resync in the chat.', text)
                else:
                    self.assertIn('or sooner when the host does it.', text)
                    self.assertNotIn('You are the host', text)

    def test_the_hosts_press_asks_a_save_now_and_the_restart_a_players_press_is_refused(self):
        """The host's Resync (the session page's button): a desync save asked at the press, even though the split's was
        asked already (the restart continues where the players are), then RESYNC to its launcher. Anyone else: refused."""
        self.lua.execute("""saves = {}
          ticklog.desync_save = function(step, tick) saves[#saves + 1] = step .. '@' .. tick return true end
          X4LAN_SYNCVIEW = {out_first = 120}""")
        self.g.mp_menu.watch = self.lua.eval('{desync_asked = 120}')   # the split's save was asked
        for k in (2, 3, 8):
            self.slot(k)
            self.assertEqual(self.g.X4LAN_RESYNC_UI.start(), (False, 'host_only'))
        self.assertEqual(len(self.g.saves), 0)
        self.assertFalse(any('LOBBY REQUEST RESYNC' in str(r) for r in self.g.requests.values()))
        self.slot(1)
        self.assertTrue(self.g.X4LAN_RESYNC_UI.start())
        self.assertEqual(list(self.g.saves.values()), ['120@1830'])
        self.assertIn('[X4LAN] LOBBY REQUEST RESYNC', list(self.g.requests.values()))
        self.assertTrue(any(r.startswith('RESYNC_PRESSED slot=1 ') for r in self.g.logs.values()))

    def test_a_save_of_now_asked_by_the_launcher_is_made_once_by_the_host_alone(self):
        """24 Dec: a quick resync given up minutes after the press; the launcher's state names a new ask (rejoin.save_again)."""
        self.lua.execute("""saves = {}
          ticklog.desync_save = function(step, tick, why) saves[#saves + 1] = step .. '@' .. tick .. '/' .. tostring(why) return true end""")
        ask = self.g.mp_menu.save_again
        def state(text):
            self.g.mp_menu.resync.state = self.lua.eval(text)
        for text in ('nil', "{phase='saving'}", "{phase='restarting',save_again=7}"):
            state(text)
            ask(1, 1830)
        state("{phase='saving',running=true,save_again=7}")
        self.slot(2)
        ask(2, 1830)
        self.assertEqual(len(self.g.saves), 0)
        self.slot(1)
        for tick in (1830, 1831, 1900):
            ask(1, tick)
        self.assertEqual(list(self.g.saves.values()), ['1830@1830/resync'])
        self.assertIn('RESYNC_PRESSED slot=1 insync=true at=1830 again=7', list(self.g.logs.values()))
        self.assertFalse(any('LOBBY REQUEST RESYNC' in str(r) for r in self.g.requests.values()))
        state("{phase='saving',running=true,save_again=9}")                 # a later one
        self.lua.execute("ticklog.desync_save = function() return false, 'off' end")
        ask(1, 2400)
        self.assertIn('RESYNC_SAVE_AGAIN_FAILED slot=1 at=2400 again=9', list(self.g.logs.values()))

    def test_the_hosts_press_in_sync_resyncs_once_and_a_called_off_one_says_the_game_goes_on(self):
        """10 Dec, the owner (stuck by a view bug in a game in sync): "/resync should work even if the game is in sync". In
        sync the host's press asks the save (its notice says resync) and sends RESYNC; a second press before the launcher's
        word is ignored (no second save, no second request); a player's is refused. Called off in sync: the game goes on."""
        self.lua.execute("""saves = {}
          ticklog.desync_save = function(step, tick, why) saves[#saves + 1] = step .. '@' .. tick .. '/' .. tostring(why) return true end""")
        self.slot(2)
        self.assertEqual(self.g.X4LAN_RESYNC_UI.start(), (False, 'host_only'))
        self.slot(1)
        self.assertFalse(self.g.X4LAN_RESYNC_UI.state().flagged)
        self.assertTrue(self.g.X4LAN_RESYNC_UI.start())
        self.assertTrue(self.g.X4LAN_RESYNC_UI.state().running)     # the press counts as under way
        self.assertEqual(self.g.X4LAN_RESYNC_UI.start(), (False, 'running'))
        self.assertEqual(list(self.g.saves.values()), ['1830@1830/resync'])
        self.assertEqual([r for r in self.g.requests.values() if 'LOBBY REQUEST RESYNC' in str(r)], ['[X4LAN] LOBBY REQUEST RESYNC'])
        rows = list(self.g.logs.values())
        self.assertTrue(any(r.startswith('RESYNC_PRESSED slot=1 insync=true ') for r in rows), rows[-5:])
        self.assertTrue(any(r.startswith('RESYNC_IGNORED slot=1 why=running') for r in rows), rows[-5:])
        self.lua.execute("sync_text = sync_text .. '|ee:5e5c:1'")
        self.g.mp_menu.resync_watch(1, 1840)                       # the launcher's word: the others' notice as today
        self.assertIn('Resync: the game is saved and restarted for everyone.', self.chat()[-1])
        self.lua.execute("sync_text = 'age_ms=10 count=1 refused=0 view=1300|7|120|1|1:aa,2:bb||-|-'")
        self.g.mp_menu.resync_watch(1, 1900)
        self.assertEqual(self.chat()[-1], 'The restart was called off: the game goes on.')

    def test_a_split_behind_a_called_off_press_asks_its_own_save(self):
        """25 Dec (the two-player game m70q-host): the host pressed in a game in sync, the resync was called off, the game
        parted 29 steps later, and nobody asked for a save: the press had counted as the split's. Called off, it does not
        any more. A press behind a split leaves the split's save asked for, whatever becomes of the resync."""
        self.slot(1)
        for before, split, after in (('{}', 'nil', None), ('{desync_asked = 120}', '{out_first = 120}', 120)):
            with self.subTest(split=split):
                self.lua.execute("ticklog.desync_save = function() return true end")
                self.lua.execute(f'X4LAN_SYNCVIEW = {split}; plain_text = plain_text or sync_text; sync_text = plain_text')
                self.g.mp_menu.watch = self.lua.eval(before)
                self.g.mp_menu.resync = self.lua.eval('{}')
                self.assertTrue(self.g.X4LAN_RESYNC_UI.start())
                self.assertIsNotNone(self.g.mp_menu.watch.desync_asked)
                self.lua.execute("sync_text = plain_text .. '|ee:5e5c:1'")
                self.g.mp_menu.resync_watch(1, 1840)
                self.assertIsNotNone(self.g.mp_menu.watch.desync_asked)      # the restart is under way
                self.lua.execute('sync_text = plain_text')
                self.g.mp_menu.resync_watch(1, 1900)
                self.assertEqual(self.g.mp_menu.watch.desync_asked, after)

    def test_an_x4ls_play_game_names_the_chats_resync_and_waiting_for_the_host(self):
        """10 Dec, the owner after a hand-test desync (an x4ls play launch): "i don't see a resync button". That game has no
        session page with a Resync button (no installed app behind it): the notice names what exists, the chat's /resync,
        which x4ls play acts on (native_gate_play_resync); the others wait for the host. The page's text form says so too."""
        for k, is_host in ((1, True), (2, False)):
            with self.subTest(slot=k):
                self.setUp()
                self.lua.execute('cfg.lobby = nil; cfg.native_gate_play_resync = true; X4LAN_SYNCVIEW = {out_first = 8362}')
                self.slot(k)
                self.assertTrue(self.watch(50, 8384))
                text = self.chat()[-1]
                self.assertNotIn('Multiplayer session', text)
                if is_host:
                    self.assertIn('You are the host: to resync, type /resync in the chat: press / or \\, then Enter.', text)
                else:
                    self.assertIn('Waiting for the host to resync.', text)
                self.assertNotIn('X4 closes', text)                # (12 Dec) one short line: the details on the page
                line = self.g.mp_menu.page_line(5)
                self.assertEqual(line, 'OUT OF SYNC since step 8362: to resync, type /resync in the chat: press / or \\, then Enter'
                                 if is_host else 'OUT OF SYNC since step 8362: waiting for the host to resync')

    def test_resync_hint_uses_the_hosts_current_chat_keys(self):
        self.lua.execute("cfg.lobby = nil; cfg.native_gate_play_resync = true; X4LAN_SYNCVIEW = {out_first = 8362}")
        self.lua.execute("X4LAN_CHAT.keys_text = function() return 'F7' end")
        self.slot(1)
        self.assertTrue(self.watch(50, 8384))
        for line in (self.chat()[-1], self.g.mp_menu.page_line(5)):
            self.assertIn('press F7, then Enter', line)

    def test_a_game_nothing_resyncs_says_so_and_the_press_sends_nothing(self):
        """A launch whose launcher does not act on the host's request (no installed app, not x4ls play's resync): the notice
        does not offer a resync it cannot make, and the host's press asks no save and sends no request."""
        self.lua.execute('cfg.lobby = nil; X4LAN_SYNCVIEW = {out_first = 120}')
        self.slot(1)
        self.assertTrue(self.watch(50, 121))
        text = self.chat()[-1]
        self.assertIn('This game cannot be resynced from inside it: stop it and continue its desync save.', text)
        self.assertNotIn('/resync', text)
        self.lua.execute("saves = {}; ticklog.desync_save = function(step, tick) saves[#saves + 1] = step return true end")
        self.assertEqual(self.g.X4LAN_RESYNC_UI.start(), (False, 'no_resync'))
        self.assertEqual(len(self.g.saves), 0)
        self.assertFalse(any('LOBBY REQUEST RESYNC' in str(r) for r in self.g.requests.values()))
        self.lua.execute('X4LAN_CHAT.started = false; cfg.native_gate_play_resync = true')   # x4ls play without the chat: no way either
        self.assertIsNone(self.g.mp_menu.resync_how())

    def test_a_restart_under_way_says_its_own_and_a_called_off_one_tells_at_once(self):
        self.lua.execute('X4LAN_SYNCVIEW = {out_first = 120}')
        self.lua.execute("sync_text = sync_text .. '|ee:5e5c:1'")
        self.g.mp_menu.resync_watch(2, 160)                        # the host's launcher saves the game to restart it
        self.assertFalse(self.watch(100, 160))
        self.assertFalse(self.watch(400, 2000))                    # its save takes long: still no out-of-sync line
        self.assertTrue(all('OUT OF SYNC' not in t for t in self.chat()))
        self.lua.execute("sync_text = 'age_ms=10 count=1 refused=0 view=1300|7|120|1|1:aa,2:bb||-|-'")
        self.g.mp_menu.resync_watch(2, 2100)                       # called off ('1' gone): told at once
        self.assertTrue(self.watch(401, 2100))
        self.assertIn('OUT OF SYNC since step 120', self.chat()[-1])

    def test_the_session_watch_runs_it_on_every_client(self):
        self.lua.execute('X4LAN_SYNCVIEW = {out_first = 120}')
        self.lua.execute('clock = 100')
        self.g.mp_menu.session_watch()                             # the first frame that knows of the split
        self.assertTrue(any(r.startswith('OOS_NOTICE first=120 count=1 ') for r in self.g.logs.values()),
                        list(self.g.logs.values())[-10:])


if __name__ == '__main__':
    unittest.main()
