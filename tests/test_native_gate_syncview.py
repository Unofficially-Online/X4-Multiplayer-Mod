"""The sync view (native_gate_sync_view, tools/dev/native_gate_syncview.lua; docs/NETPLAY.md "Sync view"): the relay's
NGSYNC as the gate keeps it (gate.sync_view's text) read into the verdict and the lines, the Ctrl+Shift+S overlay against
a stand-in of X4's view helper and frames (tests/test_native_gate_chat.py's FakeX4 widgets), the session page's
"Sync & network" section, and the defaults and overlay files that bring it into every session.

LuaJIT under lupa with stand-ins: this proves the code paths and the data, not X4's drawing or its keyboard."""
from pathlib import Path
import re
import sys
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(DEV))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import native_gate_defaults as defaults  # noqa: E402
from test_native_gate_chat import FakeX4  # noqa: E402

SYNCVIEW = (DEV / 'native_gate_syncview.lua').read_text(encoding='utf-8')
REPLAY = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')
TOKEN_FREE = 'age_ms=400 count=12 refused=0 view='


def lua_list(t):
    return [t[i] for i in range(1, len(t) + 1)] if t is not None else []


class SyncView(unittest.TestCase):
    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(FakeX4.SETUP)
        lua.execute("for name in ('text_positive text_error optionsmenu_cell_background'):gmatch('%S+') do "
                    "rawset(Color, name, {r = 1, g = 2, b = 3, a = 100, name = name}) end")
        lua.execute(REPLAY)
        lua.execute(SYNCVIEW)
        lua.execute('''
          created_heights = {}
          local create = Helper.createFrameHandle
          Helper.createFrameHandle = function(menu, properties)
            created_heights[#created_heights + 1] = properties.height
            return create(menu, properties)
          end
          sync_text = nil
          poll = {issued = 1200, completed = 1199}
          gate = {sync_view = function() return sync_text end, poll = function() return poll end,
                  ui_key = function(vk) return keystate[vk] or 0 end}
          X4LAN_SYNCVIEW.now = function() return clock end
          X4LAN_SYNCVIEW.in_game = function() return not in_menu end
          function GetCurTime() return 411.25 end
          X4LAN_SYNCVIEW.start{cfg = cfg or {native_gate_tick_hz = 30}, gate = gate, slot = 2, clients = 2, release = "Silver's Multiplayer Mod 0.24.0"}
        ''')
        self.g = lua.globals()
        self.M = self.g.X4LAN_SYNCVIEW

    def texts(self):
        return [str(row.text) for row in lua_list(self.M.lines(self.M.read()))]

    def test_names_in_sentences_are_the_drawn_ones_and_no_letter_is_cut_in_half(self):
        far = '\u73a9\u5bb6'
        self.g.far = far
        self.lua.execute('''
          X4LAN_CHAT = {section = {name_of = function(k) return k == 1 and far or 'Ana' end,
                                   shown = function(k) return k == 1 and far .. ' (player 1)' or 'Ana' end}}''')
        self.g.sync_text = TOKEN_FREE + '1400|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4|1:0,2:900||1:23'   # player 1 is held
        self.assertIn(f'waiting for {far} (player 1): its game is busy (23 s)', self.texts())
        self.assertEqual(self.M.cut('ab\u73a9\u5bb6', 6), 'ab\u73a9')
        self.assertEqual(self.M.cut('abcdef', 4), 'abcd')
        self.assertEqual(self.M.cut('\u73a9', 2), '')

    def test_the_relays_verdict_digests_and_round_trips(self):
        self.assertIn('SYNC UNKNOWN', self.texts()[0])                      # an older relay sends no sync view
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4'
        texts = self.texts()
        self.assertTrue(texts[0].startswith('IN SYNC'), texts)
        self.assertIn('1 200   compared 1 195   game 06:51.2', texts)
        self.assertIn('1:3fa9c1d2  2:3fa9c1d2', texts)                    # every client's digest of the compared step
        self.assertIn('player 2  digest 3fa9c1d2', texts)
        self.assertIn('window k 2   input delay 4 steps   relay', texts)
        self.assertTrue(any(t.startswith('1 Player 1') and t.endswith('38 ms') for t in texts), texts)
        self.assertTrue(any(t.startswith('2 Player 2') and t.endswith('41 ms') for t in texts), texts)
        self.assertIn("Silver's Multiplayer Mod 0.24.0", texts[-1])
        self.g.sync_text = TOKEN_FREE + '1300|7|1251|1|1:3fa9c1d2,2:77aa0011||-|-'
        self.assertEqual(self.texts()[0], 'IN SYNC  (checking a difference at step 1 251)')   # (11 Dec) checked first
        self.g.sync_text = TOKEN_FREE + '1320|7|1251|1|1:3fa9c1d2,2:77aa0011||-|-'
        self.assertEqual(self.texts()[0], 'OUT OF SYNC  since step 1 251  (mismatches 7)')     # still apart 60 steps on
        self.g.sync_text = TOKEN_FREE + '1400|7|1251|0|1:3fa9c1d2,2:3fa9c1d2||-|-'
        # equal digests after a split: still out of sync (9 Dec: 'IN SYNC again' over two games that stayed apart)
        self.assertEqual(self.texts()[0], 'OUT OF SYNC  since step 1 251  (mismatches 7; digests equal at this step)')
        self.assertNotIn('IN SYNC', ' '.join(self.texts()))
        self.g.sync_text = TOKEN_FREE + '1400|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4|1:0,2:900||1:23'   # NGBUSY: held
        self.assertIn('waiting for Player 1: its game is busy (23 s)', self.texts())
        self.g.sync_text = 'age_ms=9000 count=12 refused=0 view=1400|0|-|0|||-|-'
        self.assertEqual(self.texts()[0], 'SYNC: no word from the relay for 9 s')
        self.assertIsNone(self.M.parse('nonsense'))

    def test_busy_reports_and_newest_split_do_not_share_a_field(self):
        prefix = TOKEN_FREE + '1400|1|1|0|||-|-|||'
        old = self.M.parse(prefix + '1:23')
        self.assertIsNone(old.split)
        self.assertEqual(old.busy[1], 23)
        current = self.M.parse(prefix + '1:1|1:35|1:12|2:23')
        self.assertEqual((current.split.start, current.split.last), (1, 1))
        self.assertEqual((current.net[1], current.step_ms[1], current.busy[2]), (35, 12, 23))
        self.assertIsNone(current.busy[1])

    def judge(self, views, stride=1800):
        """The verdicts of X4LAN_SPLIT_JUDGE over a list of NGSYNC views (fields after the slot)."""
        st = self.lua.table()
        return [self.g.X4LAN_SPLIT_JUDGE(st, self.M.parse(TOKEN_FREE + v), stride) for v in views], st

    def test_a_one_step_split_that_matched_again_is_in_sync(self):
        """11 Dec, the owner's games: one step differed (577; 23392 and 30561 in another game) and the next was equal again;
        the page said OUT OF SYNC for good. Each split is judged on its own: equal again for 65 compared steps = healed,
        a quiet note; a second one later is healed too; the relay's split field names it exactly."""
        kinds, st = self.judge(['570|0|-|0|1:aa,2:aa||-|-|||-||',
                                '585|1|577|0|1:aa,2:aa||-|-|||577:577||',          # one step differed, equal again
                                '641|1|577|0|1:aa,2:aa||-|-|||577:577||',          # 64 equal steps: one round of the ships' places
                                '642|1|577|0|1:aa,2:aa||-|-|||577:577||',
                                '30570|2|577|0|1:aa,2:aa||-|-|||30561:30561||',    # a second one, much later
                                '30626|2|577|0|1:aa,2:aa||-|-|||30561:30561||'])
        self.assertEqual(kinds, ['in_sync', 'checking', 'checking', 'healed', 'checking', 'healed'])
        self.assertEqual((st.healed_split.start, st.healed_split.steps), (30561, 1))
        self.g.sync_text = TOKEN_FREE + '585|1|577|0|1:aa,2:aa||-|-|||577:577||'
        self.assertEqual(self.texts()[0], 'IN SYNC  (checking a difference at step 577)')
        self.g.sync_text = TOKEN_FREE + '642|1|577|0|1:aa,2:aa||-|-|||577:577||'
        self.assertEqual(self.texts()[0], 'IN SYNC  (One step differed at step 577 and matched again)')
        self.assertEqual(self.M.verdict(self.M.view)[1], 'text_positive')

    def test_ships_that_stay_apart_are_never_told_in_sync(self):
        """25 Dec, a player's game: two ships apart from step 7127 on. A ship's place joins the digest at one step in 64, so
        the digests differed at 7127, 7191, 7255 and were equal between; the page said 'matched again: the game is in
        sync' twice. Differing again a round later is apart at once, and it began at the first of them."""
        kinds, st = self.judge(['7130|1|7127|0|1:aa,2:aa||-|-|||7127:7127||', '7190|1|7127|0|1:aa,2:aa||-|-|||7127:7127||',
                                '7195|2|7127|0|1:aa,2:aa||-|-|||7191:7191||'])
        self.assertEqual((kinds, st.apart.why, st.apart.start), (['checking', 'checking', 'apart'], 'stays', 7127))
        # the same without a look at the last step before the second one
        self.assertEqual(self.judge(['7130|1|7127|0|1:aa,2:aa||-|-|||7127:7127||',
                                     '7250|2|7127|0|1:aa,2:aa||-|-|||7191:7191||'])[0], ['checking', 'apart'])
        # nobody looked between two blips (a load): the first healed, the second is judged on its own
        kinds, st = self.judge(['585|1|577|0|1:aa,2:aa||-|-|||577:577||', '905|2|577|0|1:aa,2:aa||-|-|||900:900||',
                                '970|2|577|0|1:aa,2:aa||-|-|||900:900||'])
        self.assertEqual((kinds, st.healed_split.start, st.healed_split.steps), (['checking', 'checking', 'healed'], 900, 1))

    def test_what_stays_a_real_desync(self):
        # still differing 60 steps after its first step
        self.assertEqual(self.judge(['1300|7|1251|1|1:aa,2:bb||-|-|||1251:1300||',
                                     '1311|17|1251|1|1:aa,2:bb||-|-|||1251:1311||'])[0], ['checking', 'apart'])
        # a census step (the census joins the digest at that one step only): real at once, though equal again after
        kinds, st = self.judge(['16210|1|16200|0|1:aa,2:aa||-|-|||16200:16200||'])
        self.assertEqual((kinds, st.apart.why), (['apart'], 'census'))
        self.assertEqual(self.judge(['16210|1|16200|0|1:aa,2:aa||-|-|||16200:16200||'], stride=900)[0], ['apart'])
        self.assertEqual(self.judge(['16210|1|16200|0|1:aa,2:aa||-|-|||16200:16200||'], stride=7000)[0], ['checking'])
        # equal at single steps only (9 Dec): differing again 60 steps after its first step
        kinds, st = self.judge(['130|5|120|0|1:aa,2:aa||-|-|||120:128||', '181|30|120|0|1:aa,2:aa||-|-|||120:179||',
                                '182|31|120|0|1:aa,2:aa||-|-|||120:180||'])
        self.assertEqual((kinds, st.apart.why), (['checking', 'checking', 'apart'], 'stays'))
        # a game that keeps parting: the third healed split within 1800 steps
        views = []
        for n, start in enumerate((5000, 5600, 6200), 1):
            views += ['%d|%d|5000|0|1:aa,2:aa||-|-|||%d:%d||' % (start + 5, n, start, start),
                      '%d|%d|5000|0|1:aa,2:aa||-|-|||%d:%d||' % (start + 70, n, start, start)]
        kinds, st = self.judge(views)
        self.assertEqual((kinds, st.apart.why), (['checking', 'healed', 'checking', 'healed', 'checking', 'apart'], 'often'))
        # apart stays apart
        self.assertEqual(self.g.X4LAN_SPLIT_JUDGE(st, self.M.parse(TOKEN_FREE + '9000|3|5000|0|1:aa,2:aa||-|-|||6200:6200||')),
                         'apart')

    # the owner's round on a server, 31 Dec: apart from 3,430, once more at 3,736, alike from 3,740 on
    ROUND = ['3440|11|3430|1|1:aa,2:bb||-|-|||3430:3440||', '3491|62|3430|1|1:aa,2:bb||-|-|||3430:3491||',
             '3700|200|3430|0|1:aa,2:aa||-|-|||3690:3690||', '3740|240|3430|0|1:aa,2:aa||-|-|||3736:3736||',
             '5399|240|3430|0|1:aa,2:aa||-|-|||3736:3736||', '5400|240|3430|0|1:aa,2:aa||-|-|||3736:3736||']
    TOLD = ['checking', 'apart', 'apart', 'apart', 'apart']

    def shared(self, on=True):
        self.lua.execute('X4LAN_SYNCVIEW.cfg = X4LAN_SYNCVIEW.cfg or {}')
        self.M.cfg.native_gate_sector_owner = on or None

    def test_a_split_told_as_apart_that_is_equal_again_is_in_sync_where_sectors_have_owners(self):
        self.shared()
        kinds, st = self.judge(self.ROUND)
        self.assertEqual(kinds, [*self.TOLD, 'healed'])           # equal for long enough, and the world at 5,400 as well
        h = st.healed_split
        self.assertEqual((h.start, h.last, h.steps, h.back), (3430, 3736, 240, True))
        # a small one later is as ever, and the second that stays comes back as the first did
        later = ['9010|241|3430|0|1:aa,2:aa||-|-|||9005:9005||', '9071|241|3430|0|1:aa,2:aa||-|-|||9005:9005||',
                 '12001|242|3430|1|1:aa,2:bb||-|-|||12001:12001||', '12070|311|3430|1|1:aa,2:bb||-|-|||12001:12070||',
                 '20000|311|3430|0|1:aa,2:aa||-|-|||12001:12070||']
        kinds, st = self.judge(self.ROUND + later)
        self.assertEqual(kinds[len(self.ROUND):], ['checking', 'healed', 'checking', 'apart', 'healed'])
        self.assertEqual((st.healed_split.start, st.healed_split.last, st.healed_split.back), (12001, 12070, True))
        # without owners one that stays is a real desync for good
        self.shared(False)
        self.assertEqual(self.judge(self.ROUND)[0], [*self.TOLD, 'apart'])

    def test_equal_again_three_times_within_half_an_hour_and_the_fourth_keeps_parting(self):
        self.shared()
        for gap, last, why in ((60, 'apart', 'often'), (700, 'healed', 'stays')):
            with self.subTest(gap=gap):
                st, kinds, whys = self.lua.table(), [], []
                for n in range(4):
                    self.lua.execute(f'clock = {1000 + gap * n}')
                    at, count = 10000 * (n + 1) + 30, 70 * n
                    for view in (f'{at + 10}|{count + 11}|10030|1|1:aa,2:bb||-|-|||{at}:{at + 10}||',
                                 f'{at + 69}|{count + 70}|10030|1|1:aa,2:bb||-|-|||{at}:{at + 69}||',
                                 f'{at + 4000}|{count + 70}|10030|0|1:aa,2:aa||-|-|||{at}:{at + 69}||'):
                        kind = self.g.X4LAN_SPLIT_JUDGE(st, self.M.parse(TOKEN_FREE + view), 1800)
                        if kind == 'apart' and len(whys) == n:
                            whys.append(st.apart.why)
                    kinds.append(kind)
                self.assertEqual((kinds, whys), (['healed'] * 3 + [last], ['stays'] * 3 + [why]))

    def test_what_ends_the_way_back_of_a_split(self):
        self.shared()
        # an unlike step meanwhile, 40 before the census: the count begins anew (65 steps: one round of the ships' places and one)
        kinds, st = self.judge(self.ROUND[:4] + ['5365|241|3430|0|1:aa,2:aa||-|-|||5360:5360||',
                                                 '5424|241|3430|0|1:aa,2:aa||-|-|||5360:5360||', '5425|241|3430|0|1:aa,2:aa||-|-|||5360:5360||'])
        self.assertEqual((kinds, st.healed_split.last), ([*self.TOLD, 'apart', 'healed'], 5360))
        # a world that is really apart: unlike at 3,600, inside the split, and at every census behind it, alike between: never
        world = self.ROUND[:4] + [f'{at}|{n}|3430|0|1:aa,2:aa||-|-|||{last}:{last}||' for at, n, last in
                                  ((5390, 240, 3736), (5401, 241, 5400), (7190, 241, 5400), (7201, 242, 7200), (8990, 242, 7200), (9001, 243, 9000))]
        self.assertEqual(set(self.judge(world)[0][1:]), {'apart'})
        # a game that compares no census: the ships' round is enough; one with its census at 3,600 steps waits for 7,200
        no_census = [*self.ROUND[:4], '3800|240|3430|0|1:aa,2:aa||-|-|||3736:3736||', '3801|240|3430|0|1:aa,2:aa||-|-|||3736:3736||']
        self.assertEqual(self.judge(no_census, stride=0)[0], [*self.TOLD, 'healed'])
        late = ['7199|240|3430|0|1:aa,2:aa||-|-|||3736:3736||', '7200|240|3430|0|1:aa,2:aa||-|-|||3736:3736||']
        self.assertEqual(self.judge(self.ROUND + late, stride=3600)[0][-3:], ['apart', 'apart', 'healed'])
        # nobody looked for 160 steps, and it parts again there: nothing was told in between, so it is the same one still
        again = ['3900|300|3430|0|1:aa,2:aa||-|-|||3860:3880||', '5400|300|3430|0|1:aa,2:aa||-|-|||3860:3880||']
        self.assertEqual(self.judge(self.ROUND[:4] + again)[0][-2:], ['apart', 'healed'])
        # the world census, the splits that come again and again: not this rule's
        census = ['3610|1|3600|0|1:aa,2:aa||-|-|||3600:3600||', '9000|1|3600|0|1:aa,2:aa||-|-|||3600:3600||']
        self.assertEqual(self.judge(census)[0], ['apart', 'apart'])
        # a save, a join, a resync: one is enough, whenever it came since the split began
        for why in ('save', 'join', 'resync'):
            for at in (1, 4):
                with self.subTest(why=why, at=at):
                    st = self.lua.table()
                    kinds = []
                    for n, view in enumerate(self.ROUND + ['9000|240|3430|0|1:aa,2:aa||-|-|||3736:3736||']):
                        if n == at:
                            self.g.X4LAN_SPLIT_ENDS(why)
                        kinds.append(self.g.X4LAN_SPLIT_JUDGE(st, self.M.parse(TOKEN_FREE + view), 1800))
                    self.assertEqual(kinds, [*self.TOLD, 'apart', 'apart'])

    def test_the_row_of_a_split_that_came_back_is_no_heal(self):
        """Whoever counts partings in a log (the tests' judges, the clean hours) finds kind=apart and then kind=back."""
        self.shared()
        self.g.logged = self.lua.table()
        self.lua.execute("DebugError = function(text) logged[#logged + 1] = text end")
        for view in self.ROUND:
            self.g.sync_text = TOKEN_FREE + view
            text = self.texts()[0]
        self.assertEqual(text, 'IN SYNC  (240 steps differed from step 3 430 and matched again)')
        rows = [row.split(' digests=')[0] for row in lua_list(self.g.logged) if 'SYNCVIEW_SPLIT' in row]
        self.assertEqual([row.split('SYNCVIEW_SPLIT ')[1] for row in rows],
                         ['kind=checking start=3430 last=3440 steps=-', 'kind=apart start=3430 last=3491 steps=62 why=stays',
                          'kind=back start=3430 last=3736 steps=240'])

    def test_an_older_relay_without_the_split_field(self):
        """No field 11: the first split's step is the view's first; a later one's the compared step when the count rose."""
        kinds, st = self.judge(['585|1|577|0|1:aa,2:aa||-|-', '650|1|577|0|1:aa,2:aa||-|-',
                                '9010|2|577|0|1:aa,2:aa||-|-', '9080|2|577|0|1:aa,2:aa||-|-'])
        self.assertEqual(kinds, ['checking', 'healed', 'checking', 'healed'])
        self.assertEqual(st.healed_split.start, 9010)
        self.assertEqual(self.judge(['1810|1|1800|0|1:aa,2:aa||-|-'])[0], ['apart'])   # the first split's step is exact

    def test_each_verdict_is_logged_once_for_the_launcher(self):
        self.g.logged = self.lua.table()
        self.lua.execute("DebugError = function(text) logged[#logged + 1] = text end")
        for view in ('585|1|577|0|1:aa,2:aa||-|-|||577:577||', '590|1|577|0|1:aa,2:aa||-|-|||577:577||',
                     '645|1|577|0|1:aa,2:aa||-|-|||577:577||', '700|1|577|0|1:aa,2:aa||-|-|||577:577||',
                     '900|2|577|1|1:aa,2:bb||-|-|||890:900||', '960|60|577|1|1:aa,2:bb||-|-|||890:960||'):
            self.g.sync_text = TOKEN_FREE + view
            self.M.read()
        rows = [row for row in lua_list(self.g.logged) if 'SYNCVIEW_SPLIT' in row]
        self.assertEqual(rows, ['[X4LAN] SYNCVIEW_SPLIT kind=checking start=577 last=577 steps=-',
                                '[X4LAN] SYNCVIEW_SPLIT kind=healed start=577 last=577 steps=1',
                                '[X4LAN] SYNCVIEW_SPLIT kind=checking start=890 last=900 steps=-',
                                '[X4LAN] SYNCVIEW_SPLIT kind=apart start=890 last=960 steps=59 why=stays digests=1:aa,2:bb'])

    def test_the_apart_row_names_the_pc_that_is_apart_now(self):
        """The host's launcher brings back the PC these values name: not the one of an earlier split that healed."""
        self.g.logged = self.lua.table()
        self.lua.execute("DebugError = function(text) logged[#logged + 1] = text end")
        for view in ('577|1|577|0|1:aa,2:bb,3:aa||-|-|||577:577||', '640|1|577|0|1:aa,2:aa,3:aa||-|-|||577:577||',
                     '700|1|577|0|1:aa,2:aa,3:aa||-|-|||577:577||', '900|2|577|1|1:cc,2:cc,3:dd||-|-|||890:900||',
                     '960|60|577|1|1:cc,2:cc,3:dd||-|-|||890:960||'):
            self.g.sync_text = TOKEN_FREE + view
            self.M.read()
        rows = [row for row in lua_list(self.g.logged) if 'kind=apart' in row]
        self.assertEqual([row.rsplit('digests=', 1)[-1] for row in rows], ['1:cc,2:cc,3:dd'])

    def test_each_players_network_and_pc_and_who_slows_the_game(self):
        """11 Dec, the owner: "<player 3>'s ping is ridiculously high": that PC needs 54 ms a step. Two numbers per player:
        the network round trip alone (the relay's field 12) and the PC's step time (field 13), and plain words for a PC
        that slows the game."""
        self.lua.execute("X4LAN_SYNCVIEW.start{cfg = {native_gate_tick_hz = 20}, gate = gate, slot = 1, clients = 3}")
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:aa,2:aa,3:aa|1:20,2:190,3:913|2|4|||-|1:1,2:180,3:41|1:12,2:20,3:54'
        texts = self.texts()
        self.assertIn('1 Player 1         network 1 ms   PC 12 ms a step', texts)
        self.assertIn('2 Player 2         network 180 ms   PC 20 ms a step', texts)
        self.assertIn('3 Player 3         network 41 ms   PC 54 ms a step', texts)
        self.assertIn('  slows the game: 54 ms per step; 50 ms needed for full speed at 20 steps a second', texts)
        self.assertEqual(sum('slows the game' in t for t in texts), 1)
        self.assertFalse([t for t in texts if '913' in t], texts)
        # the automatic rate lowered for player 2's PC (rate field '25:2:a'): it sets the speed
        self.lua.execute("X4LAN_SYNCVIEW.start{cfg = {native_gate_tick_hz = 25}, gate = gate, slot = 1, clients = 2}")
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:aa,2:aa|1:20,2:90|2|4||25:2:a|-|1:5,2:60|1:12,2:38'
        self.assertIn('  sets the speed: 38 ms per step, so the game runs at 25 steps a second', self.texts())

    def test_the_first_differing_step_is_logged_once_for_the_launcher(self):
        self.g.logged = self.lua.table()
        self.lua.execute("DebugError = function(text) logged[#logged + 1] = text end")
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:3fa9c1d2,2:3fa9c1d2||-|-'
        self.M.read()
        self.g.sync_text = TOKEN_FREE + '1300|7|1251|1|2:77aa0011,1:3fa9c1d2||-|-'
        self.M.read()
        self.M.read()
        self.g.sync_text = TOKEN_FREE + '1400|7|1251|0|1:3fa9c1d2,2:3fa9c1d2||-|-'   # in sync again: the same first step
        self.M.read()
        rows = [row for row in lua_list(self.g.logged) if 'SYNCVIEW_OUT' in row]
        self.assertEqual(rows, ['[X4LAN] SYNCVIEW_OUT first=1251 compared=1300 mismatches=7 diverged=true '
                                'digests=1:3fa9c1d2,2:77aa0011'])
        # the launcher's reader of that row (netplay.SYNCVIEW_OUT)
        sys.path.insert(0, str(ROOT / 'src'))
        from lockstep.launcher import netplay
        found = netplay.SYNCVIEW_OUT.search('[=ERROR=] ' + rows[0])
        self.assertEqual(found.groups(), ('1251', '1300', '7', 'true', '1:3fa9c1d2,2:77aa0011'))

    def test_the_network_line_names_the_connection_never_an_address(self):
        """0.25.1: without the lobby's state (the session page not opened yet) the line was 'relay <the relay's IPv4>'."""
        self.lua.execute("X4LAN_SYNCVIEW.start{cfg = {native_gate_tick_hz = 30, native_gate_relay_host = '198.51.100.23', "
                         "port = 47000}, gate = gate, slot = 2, clients = 2}")
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4'
        texts = self.texts()
        self.assertIn('window k 2   input delay 4 steps   relay', texts)
        self.assertFalse([t for t in texts if '198.51' in t or '47000' in t], texts)
        self.assertEqual(self.M.address(), '198.51.100.23:47000')   # only for the session page's Show
        mode = self.M.mode_text
        self.assertEqual(mode(None), 'relay')
        self.assertEqual(mode(self.lua.eval("{mode = 'direct', mapping = 'upnp'}")), 'direct')
        self.assertEqual(mode(self.lua.eval("{mode = 'lan'}")), 'LAN')
        # the connection path (16 Dec): the host's relay over a virtual LAN
        self.assertEqual(mode(self.lua.eval("{mode = 'direct', path = 'vlan'}")), 'virtual LAN')
        self.assertEqual(mode(self.lua.eval("{mode = 'relay', region = 'eu-west'}")), 'relay (eu-west)')
        for region in ('203.0.113.5', '10.0.0.5:47000', 'host.example.org', 'x' * 40):   # anything like an address: dropped
            self.assertEqual(mode(self.lua.eval("{mode = 'relay', region = %r}" % region)), 'relay', region)
        self.lua.execute("X4LAN_SYNCVIEW.network = function() return {mode = 'direct', ping_ms = 30} end")
        self.assertIn('window k 2   input delay 4 steps   direct', self.texts())
        self.lua.execute("X4LAN_SYNCVIEW.network = function() error('the lobby state broke') end")
        self.assertIn('window k 2   input delay 4 steps   relay', self.texts())

    def test_speed_and_frames_per_second(self):
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:aa,2:aa||-|-'
        self.g.clock = 10
        self.M.read()
        self.lua.execute('poll = {issued = 1230}; clock = 11; X4LAN_SYNCVIEW.frames = X4LAN_SYNCVIEW.frames + 60')
        texts = self.texts()
        self.assertIn('steps/s 30.0 / 30   fps 60', texts)

    def press(self):
        self.lua.execute('keystate = {}')
        self.M.update()
        self.lua.execute('keystate[0x11] = -32768; keystate[0x10] = -32768; keystate[0x53] = -32768')
        self.M.update()
        self.M.update()                                                     # held: one step per press

    def cells(self):
        """The texts of the box as X4 shows them, row by row."""
        return [[str(row[c].shown) for c in range(1, 5) if row[c] is not None and row[c].shown not in (None, '')]
                for row in lua_list(self.M.frame.tables[1].rows)]

    def test_ctrl_shift_s_the_box_its_first_line_alone_and_off(self):
        self.assertFalse(self.M.on)                                         # off by default
        self.M.update()
        self.assertFalse(self.M.shown)
        self.press()
        self.assertEqual((self.M.on, self.M.size, self.M.shown), (True, 'full', True))
        props = self.M.frame.properties
        self.assertEqual(props.layer, 1)                                   # X4's help text layer (not 2: the top bar's)
        self.assertGreater(props.x, 1000)                                   # the top right of the HUD
        self.assertEqual(props.width, self.M.BOX_WIDTH)
        self.assertTrue(props.playerControls and props.keepHUDVisible)      # never takes the controls
        # made as tall as the view (X4 caps a table's visible height at its frame's), then as tall as its rows
        self.assertGreaterEqual(self.g.created_heights[1], 200)
        self.assertEqual(props.height, self.M.frame.tables[1].getVisibleHeight(self.M.frame.tables[1]))
        self.assertEqual(len(self.cells()), 2 + 2)                          # the line, the speed, two players
        self.press()
        self.assertEqual((self.M.on, self.M.size, self.M.shown), (True, 'line', True))
        self.assertEqual(len(self.cells()), 1)
        self.press()
        self.assertEqual((self.M.on, self.M.size, self.M.shown or False), (False, None, False))
        self.assertEqual([row for row in lua_list(self.g.logs) if 'SYNCVIEW_TOGGLE' in row],
                         ['[X4LAN] SYNCVIEW_TOGGLE on=%s by=key' % on for on in ('true size=full', 'true size=line', 'false size=-')])

    def box(self, text, slot=2, clients=3, state=None, left=None, at=10):
        """The box a second later, with this word of the relay."""
        self.lua.execute('X4LAN_SYNCVIEW.slot, X4LAN_SYNCVIEW.clients = %d, %d' % (slot, clients))
        self.g.clock = at
        self.g.sync_text = text
        self.M.split_state = None
        self.M.read()
        if state:
            self.lua.execute("X4LAN_SYNCVIEW.split_state = {kind = '%s', apart = {}}" % state)
        self.M.resync_left = (lambda: left) if left is not None else None
        box = self.M.box_read(self.M.view, at)
        return box, {str(p.name): (str(p.word), str(p.ping)) for p in lua_list(box.players)}

    def test_what_the_box_says(self):
        """The owner, 1 Jan 2027: plain words, and one only when it matters. Whom everybody waits for comes from the relay's
        share of waiting (<held>), never from the ms of a step."""
        word = TOKEN_FREE + '1195|0|-|0|1:aa,2:aa,3:aa|1:38,2:41,3:%s|2|4|1:0,2:0,3:%s|%s||1:36,3:%s|1:11,2:12,3:60'
        box, players = self.box(word % (52, 0, '30:1:c', 52))
        self.assertEqual((box.state, box.head, box.right, box.waited), ('good', 'In sync', '', None))
        self.assertEqual(players, {'Player 1': ('', '36 ms'), 'Player 2': ('', ''), 'Player 3': ('', '52 ms')})   # 60 ms a step, but nobody waits
        box, players = self.box(word % (52, 413, '17:3:a', 52))
        self.assertEqual((box.waited, players['Player 3']), (3, ('everybody waits', '52 ms')))
        self.assertEqual(self.box(word % (52, 20, '17:3:a', 52))[1]['Player 3'], ('slow PC', '52 ms'))
        self.assertEqual(self.box(word % (52, 20, '30:3:a', 52))[1]['Player 3'], ('', '52 ms'))   # full speed: nobody's PC is slow
        self.assertEqual(self.box(word % (240, 20, '30:1:c', 240))[1]['Player 3'], ('slow connection', '240 ms'))
        busy, players = self.box(word % (52, 0, '30:1:c', 52) + '|1:23')
        self.assertEqual((busy.waited, players['Player 1']), (1, ('everybody waits', '36 ms')))
        box, _ = self.box(word % (52, 0, '30:1:c', 52), state='apart', left=251.2)
        self.assertEqual((box.state, box.head, box.right), ('apart', 'Out of sync', 'resyncs in 4:12'))
        box, _ = self.box(word % (52, 0, '30:1:c', 52), state='apart', left=-3)
        self.assertEqual(box.right, 'resyncs now')
        box, players = self.box(None)   # no word of the relay (yet): 'In sync' would be a guess
        self.assertEqual((box.state, box.head), ('silent', 'No word from the others'))
        self.assertEqual(set(players.values()), {('', '')})

    def test_the_box_shows_nothing_private(self):
        self.lua.execute("X4LAN_SYNCVIEW.start{cfg = {native_gate_tick_hz = 30, native_gate_relay_host = '203.0.113.77', port = 47000, "
                         "native_gate_sync_view = {overlay = true}}, gate = gate, slot = 2, clients = 2, release = \"Silver's Multiplayer Mod 0.30.0\"}")
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4'
        self.M.update()
        text = str(self.cells())
        for private in ('203.0.113', '47000', '3fa9c1d2', '1195', 'relay', '0.30.0'):
            self.assertNotIn(private, text)
        self.assertIn('In sync', text)

    def test_a_showcase_session_shows_it_from_the_start_and_not_over_the_start_menu(self):
        self.lua.execute("X4LAN_SYNCVIEW.start{cfg = {native_gate_sync_view = {overlay = true}}, gate = gate, slot = 1, clients = 2}")
        self.g.in_menu = True
        self.M.update()
        self.assertTrue(self.M.on)
        self.assertFalse(self.M.shown)
        self.g.in_menu = False
        self.M.update()
        self.assertTrue(self.M.shown)

    def on(self):
        self.lua.execute("X4LAN_SYNCVIEW.on = true")
        self.M.update()

    def test_the_box_shows_beside_x4s_top_bar_and_gives_way_to_a_help_text(self):
        # X4's TopLevelMenu, the HUD's top bar, holds layer 2 in every flight (menu_toplevel.lua): 0.24.1's box (layer 2)
        # was shown once at the load and never again; on layer 1 the two stand side by side.
        self.lua.execute("View.registerMenu('Helper2', 'toplevel', nil, nil, {[2] = true}, 'TopLevelMenu', {})")
        self.on()
        self.assertTrue(self.M.shown)
        self.assertIn('Helper2/toplevel/TopLevelMenu', lua_list(self.g.registered))
        self.assertIn('Helper1/syncview/X4LanSyncView', lua_list(self.g.registered))
        # a help text takes layer 1 (X4's HelpTextMenu): the box gives way and comes back once it is gone
        self.lua.execute("View.registerMenu('Helper1', 'helptext', nil, nil, {[1] = true}, 'HelpTextMenu', {})")
        self.M.update()
        self.assertFalse(self.M.shown)
        self.M.update()
        self.assertFalse(self.M.shown)                                      # not over the help text
        self.lua.execute("View.unregisterMenu('Helper1')")
        self.M.update()
        self.assertTrue(self.M.shown)
        self.M.status()
        row = [str(r) for r in lua_list(self.g.logs) if 'SYNCVIEW_STATUS' in str(r)][-1]
        self.assertIn('layer=1:ours view=2/5', row)

    def test_a_menu_that_needs_every_frame_is_not_refused_because_of_the_box(self):
        self.on()
        self.assertTrue(self.M.shown)
        # four frames of a menu beside the top bar: the box's registration would leave one too few
        self.lua.execute("View.registerMenu('Helper2', 'toplevel', nil, nil, {[2] = true}, 'TopLevelMenu', {})")
        self.lua.execute("View.registerMenu('Helper4', 'big', nil, nil, {[3] = true, [4] = true, [5] = true, [6] = true}, 'BigMenu', {})")
        self.assertIn('Helper4/big/BigMenu', lua_list(self.g.registered))
        self.assertFalse(self.M.shown)
        self.assertTrue(any('SYNCVIEW_YIELD view=Helper4 frames=4' in str(r) for r in lua_list(self.g.logs)))
        self.M.update()
        self.assertFalse(self.M.shown)                                      # no room: not built every frame either
        self.assertFalse(any('SYNCVIEW_FRAME_ERROR' in str(r) for r in lua_list(self.g.logs)))
        self.lua.execute("View.unregisterMenu('Helper4')")
        self.M.update()
        self.assertTrue(self.M.shown)

    def test_stall_feedback_is_off_by_default_no_banners(self):
        # NO BANNERS (owner 19 Dec 2026 12:10): the wait line and the press echo are HUD notices of ours: without a
        # test's explicit true nothing is drawn, whatever the gate's stall view says.
        self.lua.execute('gate.stall_view = function() return 2400, 1, 7, 0.5, 0.5, 12, 1200 end')
        self.g.sync_text = TOKEN_FREE + '1194|0|-|0|||5|7|||a|||b,1195,2'
        self.M.update()
        self.assertFalse(self.M.shown)
        self.assertIsNone(self.M.stall)
        self.assertFalse(any('STALL_UI_SHOWN' in s for s in lua_list(self.g.logs)))

    def test_stall_feedback_draws_on_a_frozen_clock_and_clears_on_admission(self):
        self.lua.execute('''
          X4LAN_SYNCVIEW.cfg.native_gate_stall_notice = true; X4LAN_SYNCVIEW.cfg.native_gate_stall_echo = true
          X4LAN_CHAT = {section = {name_of = function(slot) return 'Pilot ' .. slot end}}
          gate.stall_view = function() if picture then return unpack(picture) end end
          picture = {2100, 0, 0, 0, 0, 0, 1200}
        ''')
        self.g.sync_text = TOKEN_FREE + '1194|0|-|0|||5|7|||a|||b,1195,1'
        self.M.update()
        self.assertFalse(self.M.on)
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.frame.tables[1].rows[1][1].shown, 'Waiting for Pilot 1 (busy)')
        self.lua.execute('picture = {2300, 1, 7, 0.5, 0.5, 12, 1200}')
        self.M.update()
        self.assertEqual(self.M.frame.tables[1].rows[2][1].shown, '[ Left click ]')
        self.assertTrue(self.M.frame.properties.playerControls)
        self.assertFalse(self.M.frame.properties.enableDefaultInteractions)
        self.assertTrue(any('target=1 press=1 serial=7 age_ms=12 rows=2' in s for s in lua_list(self.g.logs)))
        self.lua.execute('picture = {2850, 0, 0, 0, 0, 0, 1200}')
        self.M.update()
        self.assertEqual(self.M.ROWS, 1)
        self.g.picture = None
        self.M.update()
        self.assertFalse(self.M.shown)
        self.assertFalse(self.M.on)
        self.assertEqual(self.g.clock, 0)

    def test_stall_ignores_unknown_stale_or_own_slot_and_restores_an_open_box(self):
        self.on()
        self.M.cfg.native_gate_stall_notice = True   # a test's opt-in (NO BANNERS: off by default)
        self.lua.execute('gate.stall_view = function() return 2400, 0, 0, 0, 0, 0, 1200 end')
        for bad in ('', '|b,1194,2', '|b,1194,1,2', '|b,1194,3', '|b,1194,1,', '|b,1100,1', '|b,1201,1'):
            self.g.sync_text = TOKEN_FREE + '1194|0|-|0|||5|7' + bad
            self.M.update()
            self.assertEqual(self.M.row_text(1), 'Waiting for the session', bad)
        self.assertIsNone(self.M.waiting_slot('age_ms=2401 view=0|b,1194,1', 2400, 1200))
        self.assertIsNone(self.M.waiting_slot('age_ms=2900 view=0|b,1194,1', 8000, 1200))
        self.lua.execute('gate.stall_view = function() end')
        self.M.update()
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.shown_mode, 'box')
        self.assertNotIn('Waiting for', str(self.cells()))

    def test_the_waiting_row_says_that_this_pcs_own_line_is_down(self):
        """The relay's 'c' (to the host alone): the row 'Waiting' of the box and the page, no notice of its own."""
        view = lambda tail: self.lua.eval('function(t) local M = X4LAN_SYNCVIEW; return M.busy_text({slot = 1, sync = M.parse(t)}) end')(
            TOKEN_FREE + '1194|0|-|0|||5|7|||-|||' + tail)
        self.assertEqual(view('c,1195,2'), 'your internet connection is down: waiting for it')
        self.assertIsNone(view('b,1195,2'))
        self.assertIsNone(view('c,1195,'))

    def test_stall_menu_echo_is_independent_of_the_notice_and_the_sync_toggle(self):
        self.lua.execute('''
          X4LAN_SYNCVIEW.start{cfg = {native_gate_sync_view = false, native_gate_stall_notice = false, native_gate_stall_echo = true},
            gate = gate, slot = 1, clients = 2}
          gate.stall_view = function() return 2300, 4, 1, -1, -1, 9, 1200 end
        ''')
        self.M.update()
        self.assertEqual(self.M.ROWS, 1)
        self.assertEqual(self.M.row_text(1), '[ Esc ]')
        self.M.cfg.native_gate_stall_echo = False
        self.M.update()
        self.assertFalse(self.M.shown)
        self.M.cfg.native_gate_stall_notice = True
        self.g.sync_text = TOKEN_FREE + '1194|0|-|0|||5|7|||a|||b,1195,2'
        self.M.update()
        self.assertEqual(self.M.row_text(1), 'Waiting for Player 2 (busy)')
        self.assertEqual(self.M.ROWS, 1)

    def test_the_shown_box_is_updated_when_its_lines_change(self):
        # X4 reads a function cell when its frame is updated: 0.24.1's box kept its first frame's numbers (live 2 Dec)
        self.g.clock = 0
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4'
        self.on()
        frame = self.M.frame
        shown = frame.updates
        for clock in (0.1, 0.3, 0.6, 0.9):                                 # within the second: nothing is read or drawn for it
            self.g.clock = clock
            self.M.update()
        self.assertEqual(frame.updates, shown)
        self.g.sync_text = TOKEN_FREE + '1225|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:39,2:41|2|4'
        self.lua.execute('poll = {issued = poll.issued + 30}')
        self.g.clock = 1.2
        self.M.update()
        self.assertEqual(frame.updates, shown + 1)
        self.assertIs(self.M.shown, True)
        self.assertEqual(self.M.shows, 1)                                   # the same frame, its words anew
        self.assertIn(['Player 1', '39 ms'], self.cells())
        self.assertRegex(self.cells()[1][0], r'^\d+ steps a second   \|   \d+ pictures$')
        self.lua.execute("X4LAN_SYNCVIEW.split_state = {kind = 'apart', apart = {start = 1}}; X4LAN_SPLIT_JUDGE = function(s) return s.kind end")
        self.g.clock = 2.3
        self.M.update()                                                     # another shape: another frame, at once
        self.assertEqual((self.M.shown, self.M.shows), (True, 2))
        self.assertEqual(self.cells()[0][0], 'Out of sync')

    def test_the_page_advanced_stats_is_there(self):
        lobby = (DEV / 'native_gate_lobby.lua').read_text(encoding='utf-8')
        self.lua.execute('X4LAN_CONFIG = {lobby = {session = true, files = {}}}')
        self.lua.execute(lobby)
        ui = self.g.X4LAN_MP_UI
        self.assertEqual(ui.SYNC_KEY, 'Ctrl+Shift+S')
        self.assertTrue(self.lua.eval('type(X4LAN_MP_UI.stats_view)') == 'function')


class Performance(unittest.TestCase):
    """The performance part of the page Advanced stats (until 1 Jan 2027 the box's) against a stand-in gate whose counters run like a real one's (core/gate_timing.h,
    determinism/navigation/travel_determinism.h, determinism/scripts/radar/gravidar.h, presentation/render/render_frames.h)."""
    setUp = SyncView.setUp
    HELD = '1195|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4|'

    GATE = """
      calls = 0
      load = {wait = 1000, frame = 6000, outside = 24000, pace = 0, pre = 3000, join = 1200, sim = 25000, path = 7000, radar = 2000,
              slot10 = 1500, extra = 1}
      sums = {frames = 1, wait = 0, frame = 0, outside = 0, pace = 0, pre = 0, path = 0, radar = 0, rframes = 0}
      qpc = 0
      gate.qpc_us = function() return qpc end
      gate.frame_timing = function()
        calls = calls + 1
        return string.format('frames=%d wait_us=%d frame_us=%d outside_us=%d sum_wait_us=%d sum_frame_us=%d sum_outside_us=%d pre_us=%d '
          .. 'created_us=500 join_us=%d sum_pre_us=%d reads=0 pace_us=%d sum_pace_us=%d pace_slips=0 pace_slipped_us=0 pace_rebases=0 '
          .. 'sim_us=%d checks_us=600 capture_us=0 sum_checks_us=0 sum_capture_us=0 hash_calls=1 hash_kept=1 hash_hashed=1 hash_full=0',
          sums.frames, load.wait, load.frame, load.outside, sums.wait, sums.frame, sums.outside, load.pre, load.join, sums.pre,
          load.pace, sums.pace, load.sim)
      end
      gate.render_split = function() return 'slot10_us=' .. load.slot10 .. ' sim_rest_us=1 rframes=1 rframe_us=1' end
      gate.travel_determinism_status = function() return 'armed=1 tick=1 join_pre_us=1 sum_join_pre_us=' .. sums.path ..
        ' sum_join_wait_us=0 sum_join_post_us=0 sum_pass_us=9' end
      gate.gravidar_overlap_status = function() return 'armed=5 mode=shadow pending=0 kicks=1 joins=1 wait_us=9 sum_wait_us=' .. sums.radar .. ' idle=0' end
      gate.render_frames_status = function() return 'fps=240 eff_fps=60 steps=' .. sums.frames .. ' rframes=' .. sums.rframes .. ' x=1' end
      gate.memory_status = function() return 'private=10737418240 ws=1' end
      function steps(n)   -- n steps, the box's update once in each
        for _ = 1, n do
          sums.frames = sums.frames + 1
          for _, k in ipairs({'wait', 'frame', 'outside', 'pace', 'pre', 'path', 'radar'}) do sums[k] = sums[k] + load[k] end
          sums.rframes = sums.rframes + load.extra
          qpc = qpc + load.wait + load.frame + load.outside + load.pace
          clock = qpc / 1e6
          poll = {issued = sums.frames}
          X4LAN_SYNCVIEW.probe_us = 1000
          X4LAN_SYNCVIEW.update()
        end
      end
    """

    def run_steps(self, n, text='1:0,2:0', **load):
        self.lua.execute(self.GATE)
        for key, value in load.items():
            self.g.load[key] = value
        self.g.sync_text = TOKEN_FREE + self.HELD + text
        self.M.watch_until = 1e9   # the page Advanced stats is open
        self.g.steps(n)
        return self.page_rows()

    def page_rows(self):
        """The lines of the page Advanced stats (M.stats_lines), label and text."""
        self.lines = lua_list(self.M.box_lines(self.M.view))
        return ['%-8s %s' % (line.label or '', line.text or '') for line in self.lines]

    def parts(self):
        return {str(p.name): round(p.ms, 3) for p in lua_list(self.M.perf.now.parts)}

    def test_where_the_step_goes_adds_up_to_the_step(self):
        self.run_steps(200)                              # 31 ms a step, 33.3 allowed at 30 Hz: full speed
        parts = self.parts()
        self.assertEqual(parts, {'Ships, AI, scripts, physics, menus': 15.5, 'Ship pathfinding': 5.0, 'Radar': 2.0,
                                 'Preparing the picture': 1.5, 'Traffic and asteroid fields': 1.2, 'The mod itself': 2.8,
                                 'Waiting for the other players': 0.0, 'Spare time at this speed': 1.0,
                                 'Other (drawing, sound)': 2.0})
        self.assertAlmostEqual(sum(parts.values()), 31.0, places=3)
        names = [str(p.name) for p in lua_list(self.M.perf.now.parts)]
        self.assertEqual(names[:3], ['Ships, AI, scripts, physics, menus', 'Ship pathfinding', 'The mod itself'])   # biggest first
        self.assertEqual(names[-2:], ['Spare time at this speed', 'Waiting for the other players'])                    # the waiting last

    def test_the_performance_at_a_glance(self):
        rows = self.run_steps(200, '1:20,2:413', wait=15000, pace=0)     # 45 ms a step: 22 steps/s, the wait is for player 2 (us)
        rows = [r.rstrip() for r in rows]
        self.assertEqual(rows[1], 'Speed    22.2 of 30 steps/s   0.74x real time   44 fps')
        self.assertIn('this PC is the slowest: the others wait for it', rows[2])   # player 2 is this PC
        self.assertRegex(rows[3], r'^Last min \.+  worst step 45 ms, \d s ago$')
        self.assertEqual(rows[4], 'Players  1 Player 1     round trip 38 ms   waited for it 2%')    # an older relay
        self.assertEqual(rows[5], '         2 Player 2     round trip 41 ms   waited for it 41%')
        self.assertEqual(rows[6], 'Input    180 ms from key to ship (4 steps)')
        self.assertEqual(rows[7], 'This PC  45.0 ms a step   X4 uses 10.0 GB')
        # the step's slot is 33.3 ms: 3.3 of the 15 ms waited are this PC's own spare time, the rest is for the others
        self.assertEqual((self.parts()['Waiting for the other players'], self.parts()['Spare time at this speed']), (11.667, 3.333))
        self.assertLessEqual(max(map(len, rows)), 73)
        self.assertTrue(any('digest 3fa9c1d2' in r for r in rows))                   # the sync lines are still there

    def test_the_verdict_names_the_player_the_game_waits_for(self):
        for slot, held, want in ((1, '1:20,2:413', 'waiting for Player 2'), (3, '1:0,2:90,3:700', 'this PC is the slowest'),
                                 (8, '1:0,8:20,5:500', 'waiting for Player 5'), (2, '1:10,2:20', 'this PC needs 40 ms a step'),
                                 (2, '', 'this PC needs 40 ms a step')):
            self.setUp()
            self.lua.execute('X4LAN_SYNCVIEW.slot, X4LAN_SYNCVIEW.clients = %d, 8' % slot)
            rows = self.run_steps(200, held, outside=34000)
            self.assertIn(want, rows[2], (slot, held))
            self.assertEqual(len([line for line in self.lines if line.slot]), 8)
        self.setUp()
        self.assertIn('waiting for the other players or the connection', self.run_steps(200, '', wait=30000)[2])
        self.setUp()
        self.assertIn('full speed', self.run_steps(200)[2])

    def test_a_player_whose_game_is_busy_is_named_while_the_relay_holds_it(self):
        # NGBUSY (the gate's step watch): the relay holds a player inside a long step and its sync view says so, a field
        # after held and rate; the verdict and the page name that player (never this PC itself). A kicked player's last
        # field ('ee:dead') is no busy player.
        self.lua.execute('X4LAN_SYNCVIEW.slot, X4LAN_SYNCVIEW.clients = 2, 2')
        rows = self.run_steps(200, '1:0,2:900||1:23', outside=34000)
        self.assertIn('waiting for Player 1: its game is busy (23 s)', rows[2])
        for text in ('1:0,2:900||2:23', '1:0,2:900|', '1:0,2:900||ee:dead'):
            self.setUp()
            self.lua.execute('X4LAN_SYNCVIEW.slot, X4LAN_SYNCVIEW.clients = 2, 2')
            self.assertFalse(any('busy' in r for r in self.run_steps(200, text, outside=34000)), text)

    def test_the_automatic_step_rate_and_who_sets_it(self):
        for slot, rate, want in ((1, '25:2:a', "25 steps a second (automatic)   as fast as Player 2's PC can"),
                                 (2, '25:2:a', '25 steps a second (automatic)   as fast as this PC can'),
                                 (2, '32:1:b', '32 steps a second (automatic)   as fast as the connection allows'),
                                 (2, '60:1:c', '60 steps a second (automatic)   the most'), (2, '28:1:d', '28 steps a second (automatic)')):
            self.setUp()
            self.lua.execute('X4LAN_SYNCVIEW.slot = %d; X4LAN_SYNCVIEW.cfg.native_gate_tick_dynamic = "20:60"; '
                             'gate.tick_now = function() return 25, 1, 1, 1 end' % slot)
            rows = [r.rstrip() for r in self.run_steps(200, '1:0,2:0|' + rate, outside=33000)]
            self.assertEqual(rows[1], 'Speed    25.0 of 25 steps/s   1.00x real time   50 fps')
            self.assertEqual(rows[2], 'Rate     ' + want)
            self.assertIn('full speed', rows[3])
        self.setUp()
        self.assertNotIn('Rate', ''.join(self.run_steps(200, '1:0,2:0|')))

    def test_a_stutter_shows_in_the_last_minute(self):
        self.run_steps(100)
        self.lua.execute('load.outside = 400000; steps(1); load.outside = 24000; steps(100)')
        rows = self.page_rows()
        self.assertRegex(rows[3], r'^Last min \.+#\.+  worst step 407 ms, [1-4] s ago')
        self.lua.execute('steps(2300)')                                             # 70 s later it is gone
        self.assertNotIn('#', self.page_rows()[3])
        self.assertIn('worst step 31 ms', self.page_rows()[3])

    def test_closed_it_measures_nothing(self):
        self.lua.execute(self.GATE)
        self.lua.execute('steps(100)')
        self.assertEqual(self.g.calls, 0)
        self.assertIsNone(self.M.perf)
        self.M.on = True                                                            # nor with the box on
        self.lua.execute('steps(100)')
        self.assertEqual(self.g.calls, 0)
        self.M.stats_lines()                                                        # the page asks for its lines: for two seconds more
        self.lua.execute('steps(50)')
        self.assertEqual(self.g.calls, 50)                                          # once per step
        self.assertIsNotNone(self.M.perf.now)
        self.lua.execute('steps(20)')
        self.g.calls = 100
        self.lua.execute('steps(10)')
        self.assertEqual(self.g.calls, 100)
        self.assertIsNone(self.M.perf)

    def test_the_figures_are_a_seconds_means_and_hold_still_between(self):
        self.run_steps(100)
        before = self.M.perf.now
        self.lua.execute('load.outside = 90000; steps(3)')
        self.assertTrue(self.lua.eval('function(a, b) return rawequal(a, b) end')(before, self.M.perf.now))

    def test_a_game_that_stands_still_and_a_gate_without_the_counters(self):
        self.run_steps(100)
        self.lua.execute('for i = 1, 5 do qpc = qpc + 1100000; clock = qpc / 1e6; X4LAN_SYNCVIEW.update() end')
        self.assertIn('the game stands still', self.page_rows()[2])
        self.lua.execute('for i = 1, 60 do qpc = qpc + 1100000; clock = qpc / 1e6; X4LAN_SYNCVIEW.update() end; steps(100)')
        self.assertIn('full speed', self.page_rows()[2])                        # it goes on
        self.setUp()                                                                # no counters: the sync lines alone
        self.M.on, self.M.watch_until = True, 1e9
        self.lua.execute('for i = 1, 100 do clock = i / 30; X4LAN_SYNCVIEW.update() end')
        self.assertTrue(self.M.shown)
        self.assertEqual(self.page_rows(), ['%-8s %s' % (line.label or '', line.text or '') for line in lua_list(self.M.lines(self.M.view))])
        self.assertFalse([r for r in lua_list(self.g.logs) if 'FRAME_ERROR' in str(r)])
        self.setUp()                                                                # an older relay: no share of waiting
        self.lua.execute(self.GATE)
        self.g.sync_text = TOKEN_FREE + '1195|0|-|0|1:3fa9c1d2,2:3fa9c1d2|1:38,2:41|2|4'
        self.M.watch_until = 1e9
        self.lua.execute('steps(100)')
        self.assertFalse([r for r in self.page_rows() if 'game waited' in r])

    def test_the_session_page_keeps_its_lines(self):
        self.run_steps(100)
        self.assertFalse([t for t in SyncView.texts(self) if 'ms a step' in t])


class EveryFrame(unittest.TestCase):
    """The 2 Dec crash (showcase take dz_svtest4: X4 exited 0xC00000FD a minute into its start menu with the box on).
    0.24.1's overlay ran require('ffi') and ffi.cdef('bool IsStartmenu(void);') in every frame while it was on. Live on
    X4 9.00 (start menu, 120 frames a second): require('ffi') in every frame alone ends X4 with a stack overflow after
    7,100..8,300 frames, at the same count as the 0.24.1 file; the cdef alone does not crash, but every declaration made
    again takes a new entry of LuaJIT's ctype table (65,536 for the UI state) until "table overflow" refuses every new FFI
    type, X4's own menus' too. The probe's frame() did the same cdef in every frame of the start menu's wait.

    The overlay below runs in lupa's LuaJIT 2.1 with its real FFI under a counting require: X4's crash itself cannot be
    reproduced here (it is X4's require), only that nothing of it happens per frame any more."""

    FILL = "tonumber(tostring(require('ffi').typeof('struct { int x; }')):match('struct (%d+)'))"

    def test_luajit_takes_an_entry_for_every_declaration_made_again(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        before = lua.eval(self.FILL)
        lua.execute("local ffi = require('ffi') for i = 1, 1000 do pcall(ffi.cdef, 'bool IsStartmenu(void);') end")
        self.assertGreaterEqual(lua.eval(self.FILL) - before, 1000)
        # ...until the table is full: then any new type fails, X4's own menus' included
        why = lua.eval("(function() local ffi = require('ffi') for i = 1, 70000 do "
                       "local ok, why = pcall(ffi.cdef, 'bool IsStartmenu(void);') if not ok then return why end end end)()")
        self.assertEqual(why, 'table overflow')
        self.assertFalse(lua.eval("(pcall(require('ffi').new, 'int[3]'))"))

    def overlay(self):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(FakeX4.SETUP)
        lua.execute(REPLAY)
        lua.execute(SYNCVIEW)
        lua.execute('''
          gate = {sync_view = function() return nil end, poll = function() return {issued = 0} end,
                  ui_key = function(vk) return 0 end}
          declared, required, in_menu = 0, 0, true
          local real, real_require = require('ffi'), require
          -- the real FFI with X4's IsStartmenu stood in (lupa's process has no such export); require and cdef counted
          local standin = {typeof = real.typeof, C = {IsStartmenu = function() return in_menu end},
            cdef = function(...) declared = declared + 1 return real.cdef(...) end}
          require = function(name)
            if name == 'ffi' then required = required + 1 return standin end
            return real_require(name)
          end
          X4LAN_SYNCVIEW.now = function() return clock end
          X4LAN_SYNCVIEW.start{cfg = {native_gate_sync_view = {overlay = true}, native_gate_tick_hz = 30}, gate = gate,
            slot = 1, clients = 2}
        ''')
        return lua, lua.globals().X4LAN_SYNCVIEW

    def test_the_overlay_on_for_100000_frames_requires_and_declares_once(self):
        lua, M = self.overlay()
        self.assertIsNone(M.in_game)                                   # X4's own start menu check, not a stand-in
        lua.execute('X4LAN_SYNCVIEW.update()')
        start = M.ctypes()
        # 70,000 frames over the start menu (0.24.1's file: X4 gone after ~8,000), then 30,000 in the game, box shown
        lua.execute('''
          for i = 1, 100000 do
            in_menu = i <= 70000
            clock = i / 120
            X4LAN_SYNCVIEW.update()
          end
        ''')
        g = lua.globals()
        self.assertEqual(g.required, 1)                                # require('ffi') once, at the first frame
        self.assertEqual(g.declared, 2)                                # IsStartmenu and GetTextWidth, once each
        self.assertTrue(M.shown)                                       # shown once over the game, not over the menu
        rows = [str(r) for r in lua_list(g.logs) if 'SYNCVIEW_STATUS' in str(r)]
        self.assertEqual(len(rows), 14, rows)                          # at the start, then once a minute (833 s)
        self.assertIn('fps=120', rows[1])
        fills = [int(r.split('ctypes=')[1].split()[0]) for r in rows]
        self.assertLessEqual(fills[-1] - fills[0], 2 * len(rows))      # only the rows' own reads (2 entries each)
        self.assertLessEqual(M.ctypes() - start, 2 * len(rows) + 2)
        self.assertFalse(any('table overflow' in str(r) for r in lua_list(g.logs)))

    def test_the_code_of_every_frame_neither_requires_nor_declares(self):
        """The per-frame paths of the probe and the HUD boxes (static: lupa cannot run the probe)."""
        def body(text, head, closing):
            lines = text.split('\n')
            start = next(i for i, line in enumerate(lines) if line.startswith(head))
            end = next(i for i in range(start + 1, len(lines)) if lines[i] == closing)
            return '\n'.join(lines[start:end + 1])
        probe = (DEV / 'native_gate_probe.lua').read_text(encoding='utf-8')
        chat = (DEV / 'native_gate_chat.lua').read_text(encoding='utf-8')
        paths = {'probe frame()': body(probe, 'local function frame()', 'end'),
                 'probe onUpdate': body(probe, "SetScript('onUpdate',function()", 'end)'),
                 'sync view update': body(SYNCVIEW, 'function M.update()', 'end'),
                 'sync view draw': body(SYNCVIEW, 'function M.draw()', 'end'),
                 'sync view sample': body(SYNCVIEW, 'function M.perf_sample()', 'end'),
                 'sync view second': body(SYNCVIEW, 'function M.perf_second()', 'end'),
                 'sync view in_game': body(SYNCVIEW, 'local function in_game()', 'end'),
                 'sync view status': body(SYNCVIEW, 'function M.status()', 'end'),
                 'chat update': body(chat, 'function M.update()', 'end'),
                 'chat in_game': body(chat, 'local function in_game()', 'end')}
        for name, code in paths.items():
            self.assertGreater(code.count('\n'), 5, name)
            self.assertNotIn('cdef', code, name)
            self.assertIsNone(re.search(r"\brequire\s*[('\"]|pcall\(\s*require\b", code), name)   # a call, not the word
        self.assertEqual(probe.count("'int64_t GetCurrentUTCDataTime(void);'"), 1)   # at the probe's top, once
        top = probe.index("pcall(ffi.cdef,'int64_t GetCurrentUTCDataTime(void);')")
        self.assertLess(top, probe.index('local function frame()'))


class Defaults(unittest.TestCase):
    def test_every_session_has_it(self):
        self.assertIn('ui/native_gate_syncview.lua', defaults.UI_FILES)
        rows = (DEV / 'native_gate_defaults.lua').read_text(encoding='utf-8')
        self.assertIn("{'native_gate_sync_view',true,'@wire3'", rows)


class LivePresenceContext(unittest.TestCase):
    """Priority-ordered live activity & sector detection (presentation-only)."""

    def setUp(self):
        self.lua = LuaRuntime(unpack_returned_tuples=True)
        self.lua.execute(FakeX4.SETUP)
        self.lua.execute(REPLAY)
        self.lua.execute(SYNCVIEW)
        self.M = self.lua.globals().X4LAN_SYNCVIEW

    def classify(self, **kwargs):
        tbl = self.lua.table_from(kwargs)
        return str(self.M.classify_activity(tbl))

    def test_activity_priority_order(self):
        # 1. In Combat beats everything (spacesuit, trading, scanning, highway, docked, speed)
        self.assertEqual(
            self.classify(in_combat=True, spacesuit=True, trading_menu=True, mode='scan', in_highway=True, docked=True, speed=500),
            'In Combat',
        )
        self.assertEqual(self.classify(shield_pct=80, has_shield=True, trading_menu=True), 'In Combat')
        # Zero-shield ship without shields does NOT falsely report combat
        self.assertEqual(self.classify(shield_pct=0, has_shield=False, speed=0), 'Idling')
        # 2. Spacesuit EVA beats Trading/Scanning/Highway/Station
        self.assertEqual(self.classify(macro='ship_gen_xs_spacesuit_01_a_macro', trading_menu=True, speed=12), 'Spacesuit EVA')
        self.assertEqual(self.classify(spacesuit=True, mode='scan_longrange'), 'Spacesuit EVA')
        # 3. Trading beats Scanning/Highway/On Station/Cruising
        self.assertEqual(self.classify(trading_menu=True, mode='scan', docked=True), 'Trading')
        # 4. Scanning beats Highway/Travel/Station
        self.assertEqual(self.classify(mode='scan_longrange', in_highway=True, docked=True), 'Scanning')
        self.assertEqual(self.classify(mode='scan', speed=120), 'Scanning')
        # 5. Riding Highway & Travel Drive
        self.assertEqual(self.classify(in_highway=True, mode='travel', speed=4000), 'Riding Highway')
        self.assertEqual(self.classify(mode='travel', speed=2800), 'Travel Drive')
        # 6. On Station (docked or walking on foot)
        self.assertEqual(self.classify(docked=True, speed=0), 'On Station')
        self.assertEqual(self.classify(on_foot=True), 'On Station')
        # 7. Cruising vs Idling
        self.assertEqual(self.classify(speed=140), 'Cruising')
        self.assertEqual(self.classify(speed=0), 'Idling')
        self.assertEqual(self.classify(), 'Idling')

    def test_live_context_resolves_sector_via_sectorid_and_scrubs_secrets(self):
        self.lua.execute('''
          function GetPlayerOccupiedShipID() return 0 end
          function GetPlayerContainerID() return 555 end
          function GetComponentData(id, prop)
            if id == 555 and prop == 'sectorid' then return 777 end
            if id == 777 and prop == 'name' then return 'Grand Exchange I 192.168.0.1' end
          end
        ''')
        act, sec = self.M.live_context()
        self.assertEqual(act, 'On Station')
        self.assertEqual(sec, 'Grand Exchange I')


if __name__ == '__main__':
    unittest.main()
