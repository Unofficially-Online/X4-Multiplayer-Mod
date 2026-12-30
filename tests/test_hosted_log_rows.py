"""native_gate_log_rows: which sessions get the thinner log, and who asks for the kept rows (the probe's side:
test_native_gate_probe.StatusStrideTests). Synthetic: no X4."""
from pathlib import Path
import sys
import tempfile
import unittest
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(ROOT / 'src'), str(ROOT / 'tools/dev')]
from lupa.luajit21 import LuaRuntime                                          # noqa: E402
import check_gate_options                                                     # noqa: E402
from lockstep.launcher import lobby, netlobby, session                        # noqa: E402
LINE = "X4LAN_CONFIG.native_gate_log_rows = 'hosted'\n"
PHASES = 'X4LAN_CONFIG.native_gate_phase_summary = true\n'


class Sessions(unittest.TestCase):
    def overlay(self, text=''):
        folder = Path(self.enterContext(tempfile.TemporaryDirectory()))
        (folder / 'ui').mkdir()
        (folder / 'ui/config.lua.append').write_text('X4LAN_CONFIG.native_gate_status_stride = 60\n' + text)
        return folder

    def test_the_sessions_own_key_and_this_pcs_switch_win(self):
        with mock.patch.dict(session.os.environ, {'X4LS_LOG_ROWS': ''}):
            self.assertEqual(session.log_rows_line(self.overlay()), LINE)
            self.assertEqual(session.log_rows_line(self.overlay("X4LAN_CONFIG.native_gate_log_rows = 'full'\n")), '')
            self.assertEqual(session.log_rows_line(Path('no-such-overlay')), '')
        with mock.patch.dict(session.os.environ, {'X4LS_LOG_ROWS': 'full'}):
            self.assertEqual(session.log_rows_line(self.overlay()), '')

    def test_the_step_time_rows_have_the_same_rules(self):
        with mock.patch.dict(session.os.environ, {'X4LS_PHASE_ROWS': ''}):
            self.assertEqual(session.phase_rows_line(self.overlay()), PHASES)
            self.assertEqual(session.phase_rows_line(self.overlay('X4LAN_CONFIG.native_gate_phase_summary = 600\n')), '')
            self.assertEqual(session.phase_rows_line(Path('no-such-overlay')), '')
        with mock.patch.dict(session.os.environ, {'X4LS_PHASE_ROWS': '0'}):
            self.assertEqual(session.phase_rows_line(self.overlay()), '')

    def test_only_a_releases_hosted_game_has_it(self):
        overlay = self.overlay()
        with mock.patch.dict(session.os.environ, {'X4LS_LOG_ROWS': ''}):
            make = lambda **kw: lobby.session_config(overlay, [], 1, 5000, 'a' * 32, 2, 45850, 1, '127.0.0.1', adaptive=False, **kw)
            self.assertNotIn('native_gate_log_rows', make())
            self.assertNotIn('native_gate_phase_summary', make())
            self.assertTrue(make(hosted_rows=True).endswith(PHASES+LINE))
            self.assertTrue(make(hosted_rows=True).endswith(LINE))
        self.assertNotIn('native_gate_log_rows', session.client_tail(1))      # x4ls play, join: hand tests, action tests
        self.assertFalse(netlobby.LobbyGame.hosted_rows)

    def test_the_option_check_knows_it(self):
        rules = lambda text: [f['rule'] for f in check_gate_options.check(text)[1] if 'log_rows' in f['rule']]
        for good in ("'full'", "'hosted'", 'nil'):
            self.assertEqual(rules(f'X4LAN_CONFIG.native_gate_log_rows = {good}\n'), [])
        for bad in ('true', "'thin'", '240'):
            self.assertEqual(len(rules(f'X4LAN_CONFIG.native_gate_log_rows = {bad}\n')), 1, bad)


class Askers(unittest.TestCase):
    def lua(self, name):
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute("asked={};function X4LAN_STATUS_ROWS(why) asked[#asked+1]=why end;function DebugError() end;X4LAN_CONFIG={}")
        lua.execute((ROOT / 'tools/dev' / name).read_text(encoding='utf-8'))
        return lua

    def test_the_sync_view_asks_once_per_first_desync(self):
        lua = self.lua('native_gate_syncview.lua')
        for sync in ('{}', '{first=70,digests={}}', '{first=70,digests={}}'):
            lua.execute(f'X4LAN_SYNCVIEW.note_out({sync})')
        self.assertEqual(list(lua.globals().asked.values()), ['desync'])

    def test_the_chat_asks_at_a_drop(self):
        text = (ROOT / 'tools/dev/native_gate_chat.lua').read_text(encoding='utf-8')
        at = text.index('function M.never_came(k)')      # poll_drops asks it first
        poll = text[at:text.index('\nend\n', text.index('function M.poll_drops()')) + 5]
        lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute("asked={};function X4LAN_STATUS_ROWS(why) asked[#asked+1]=why end;mask='00'\n"
                    "M={clients=3,slot=1,dropped={},left={},not_here={},HERE_BY=60,notice=function() end,drawn=function(k) return 'P'..k end,gate={lookahead_status=function() return 'k=1 dropped='..mask end}}\n"
                    "function name_of(k) return 'P'..k end;function log(text) said=text end\n" + poll)
        for mask in ('00', '04', '04', '06'):
            lua.execute(f"mask='{mask}';M.poll_drops()")
        self.assertEqual(list(lua.globals().asked.values()), ['drop', 'drop'])
        self.assertEqual(lua.globals().said, 'PLAYER_LOST slot=2 why=dropped')   # what the host's launcher waits by


if __name__ == '__main__':
    unittest.main()
