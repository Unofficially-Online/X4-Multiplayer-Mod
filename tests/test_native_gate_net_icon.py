"""Corner network-health status icon (tools/dev/native_gate_syncview.lua):
subtle Battlefield/Overwatch-style top-right corner indicator that stays completely hidden while the connection is
healthy and appears only after sustained elevated ping, packet loss/resends, or a network wait stall."""
from pathlib import Path
import sys
import unittest

from lupa.luajit21 import LuaRuntime

ROOT = Path(__file__).resolve().parents[1]
DEV = ROOT / 'tools/dev'
sys.path.insert(0, str(Path(__file__).resolve().parent))

from test_native_gate_chat import FakeX4  # noqa: E402

SYNCVIEW = (DEV / 'native_gate_syncview.lua').read_text(encoding='utf-8')
REPLAY = (DEV / 'native_gate_ui_replay_core.lua').read_text(encoding='utf-8')


def lua_list(t):
    return [t[i] for i in range(1, len(t) + 1)] if t is not None else []


def sync_payload(age_ms=300, net2=40, rtt2=None, busy=''):
    """Build a gate.sync_view() string for slot 2 with optional field-12 network RTT and field-14 busy."""
    rtt = f'1:35,2:{rtt2 if rtt2 is not None else net2}'
    if net2 is not None:
        return f'age_ms={age_ms} count=20 refused=0 view=1200|0|-|0|1:aa,2:aa|{rtt}|2|4|1:0,2:0||-|1:35,2:{net2}|1:10,2:10|{busy}'
    return f'age_ms={age_ms} count=20 refused=0 view=1200|0|-|0|1:aa,2:aa|{rtt}|2|4'


class CornerNetIcon(unittest.TestCase):
    def setUp(self):
        lua = self.lua = LuaRuntime(unpack_returned_tuples=True)
        lua.execute(FakeX4.SETUP)
        lua.execute(REPLAY)
        lua.execute(SYNCVIEW)
        lua.execute('''
          sync_text = nil
          lookahead_text = 'lookahead=2 ready=1200 ahead_max=2 idle=0 resends=0 stale=0 duplicates=0'
          stall_ms = nil
          poll = {issued = 1200, completed = 1199}
          in_menu = false
          gate = {
            sync_view = function() return sync_text end,
            lookahead_status = function() return lookahead_text end,
            stall_view = function() if stall_ms then return stall_ms, 0, 0, 0, 0, 0, poll.issued end end,
            poll = function() return poll end,
            ui_key = function(vk) return keystate[vk] or 0 end,
          }
          X4LAN_SYNCVIEW.now = function() return clock end
          X4LAN_SYNCVIEW.in_game = function() return not in_menu end
          function GetCurTime() return 411.25 end
          X4LAN_SYNCVIEW.start{cfg = {native_gate_tick_hz = 30}, gate = gate, slot = 2, clients = 2, release = "Silver's Multiplayer Mod 0.25"}
        ''')
        self.g = lua.globals()
        self.M = self.g.X4LAN_SYNCVIEW

    def step(self, t, net_ms=40, resends=0, step_no=None, wait_ms=None, age_ms=300, busy=''):
        self.g.clock = t
        if step_no is not None:
            self.g.poll.issued = step_no
            self.g.poll.completed = step_no - 1
        self.g.sync_text = sync_payload(age_ms=age_ms, net2=net_ms, busy=busy) if net_ms is not None else None
        self.g.lookahead_text = f'lookahead=2 ready=1200 ahead_max=2 idle=0 resends={resends} stale=0 duplicates=0'
        self.g.stall_ms = wait_ms
        self.M.update()

    def test_healthy_connection_renders_nothing(self):
        for i in range(20):
            self.step(i * 0.5, net_ms=45, resends=0, step_no=1200 + i * 15)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)
        self.assertEqual(len(lua_list(self.g.frames)), 0)
        self.assertEqual(lua_list(self.g.widget_errors), [])

    def test_transient_spike_ignored_by_hysteresis(self):
        self.step(0.0, net_ms=40)
        # Severe ping spike + stall wait for 2.5 s (< NET_SHOW_S = 3.0 s)
        self.step(1.0, net_ms=360, wait_ms=2400)
        self.step(3.5, net_ms=360, wait_ms=2400)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)
        # Back to healthy before the 3.0 s threshold elapses
        self.step(3.8, net_ms=45, wait_ms=None)
        self.step(5.0, net_ms=45, wait_ms=None)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)
        self.assertEqual(len(lua_list(self.g.frames)), 0)

    def test_sustained_high_ping_warn_and_bad_and_live_update(self):
        # Sustained 210 ms -> warn after 3.0 s
        self.step(10.0, net_ms=210)
        self.assertEqual(self.M.net.state, 'ok')
        self.step(12.5, net_ms=210)
        self.assertEqual(self.M.net.state, 'ok')
        self.step(13.0, net_ms=210)
        self.assertEqual(self.M.net.state, 'warn')
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.shown_mode, 'net_icon')
        self.assertEqual(lua_list(self.g.widget_errors), [])

        # Compact top-right corner placement, non-interactive, amber icon + '210ms'
        props = self.M.frame.properties
        self.assertEqual(props.layer, 1)
        self.assertLessEqual(props.width, 100)
        self.assertLessEqual(props.height, 30)
        self.assertGreater(props.x, 1700)
        self.assertTrue(props.playerControls and props.keepHUDVisible and props.keepCrosshairVisible)
        self.assertFalse(props.enableDefaultInteractions)
        row = self.M.frame.tables[1].rows[1]
        self.assertEqual(row[1].icon, 'workshop_error')
        self.assertEqual(row[1].properties.color.name, 'icon_warning')
        self.assertIn('Ctrl+Shift+S', row[1].properties.mouseOverText)
        self.assertEqual(row[2].shown, '210ms')
        self.assertEqual(row[2].shown_color.name, 'text_warning')

        # Live metric refresh updates text in-place via frame:update() without rebuilding the frame
        frames_before = len(lua_list(self.g.frames))
        updates_before = self.M.frame.updates
        self.step(13.5, net_ms=235)
        self.assertEqual(len(lua_list(self.g.frames)), frames_before)
        self.assertEqual(self.M.frame.updates, updates_before + 1)
        self.assertEqual(row[2].shown, '235ms')

        # Escalates warn -> bad after 1.0 s sustained >= 280 ms
        self.step(14.0, net_ms=320)
        self.assertEqual(self.M.net.state, 'warn')
        self.step(15.0, net_ms=320)
        self.assertEqual(self.M.net.state, 'bad')
        self.assertEqual(self.M.frame.tables[1].rows[1][1].properties.color.name, 'icon_error')
        self.assertEqual(self.M.frame.tables[1].rows[1][2].shown, '320ms')
        self.assertEqual(self.M.frame.tables[1].rows[1][2].shown_color.name, 'text_error')

        # De-escalates bad -> warn after 2.0 s sustained 190 ms
        self.step(16.0, net_ms=190)
        self.assertEqual(self.M.net.state, 'bad')
        self.step(17.5, net_ms=190)
        self.assertEqual(self.M.net.state, 'bad')
        self.step(18.0, net_ms=190)
        self.assertEqual(self.M.net.state, 'warn')
        self.assertEqual(self.M.frame.tables[1].rows[1][2].shown, '190ms')

        # Recovery back to ok requires 3.0 s sustained healthy (no flicker at 2.5 s)
        self.step(19.0, net_ms=40)
        self.step(21.5, net_ms=40)
        self.assertEqual(self.M.net.state, 'warn')
        self.assertTrue(self.M.shown)
        self.step(22.0, net_ms=40)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)

    def test_localhost_cpu_hiccups_and_peer_busy_do_not_trigger_loss(self):
        # Same-PC / LAN (0..15 ms RTT) with 3..15 UDP retry resends stays completely hidden
        self.step(0.0, net_ms=0, resends=0, step_no=1000)
        self.step(1.0, net_ms=2, resends=5, step_no=1025)
        self.step(2.5, net_ms=8, resends=10, step_no=1060)
        self.step(4.5, net_ms=15, resends=15, step_no=1100)
        self.step(6.0, net_ms=12, resends=15, step_no=1140)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)
        self.assertEqual(len(lua_list(self.g.frames)), 0)

        # Internet RTT (50 ms) with high resends while peer slot 1 is CPU-busy (NGBUSY field 14) -> suppressed
        self.step(10.0, net_ms=50, resends=15, step_no=1200, busy='1:12')
        self.step(11.0, net_ms=50, resends=35, step_no=1230, busy='1:13')
        self.step(14.5, net_ms=50, resends=40, step_no=1280, busy='1:16')
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)

    def test_packet_loss_warn_bad_and_window_recovery(self):
        # Baseline at t=0
        self.step(0.0, net_ms=45, resends=10, step_no=1000)
        # Small resend burst (6 resends < NET_RESENDS_WARN = 10) stays hidden
        self.step(1.0, net_ms=45, resends=16, step_no=1030)
        self.step(4.5, net_ms=45, resends=16, step_no=1120)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)

        # Moderate real internet loss: 12 resends over 180 steps (6.7% >= 5% and >= 10) sustained 3.0 s -> warn 'Loss'
        self.step(12.0, net_ms=45, resends=16, step_no=1200)
        self.step(12.5, net_ms=45, resends=28, step_no=1260)
        self.step(14.0, net_ms=45, resends=28, step_no=1320)
        self.step(15.5, net_ms=45, resends=28, step_no=1380)
        self.assertEqual(self.M.net.state, 'warn')
        self.assertEqual(self.M.net.cause, 'loss')
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.frame.tables[1].rows[1][2].shown, 'Loss')

        # Heavy loss: 28 resends over 200 steps (14% >= 12% and >= 20) sustained 1.0 s -> escalates to bad 'Loss'
        self.step(16.0, net_ms=45, resends=44, step_no=1390)
        self.step(17.0, net_ms=45, resends=44, step_no=1400)
        self.assertEqual(self.M.net.state, 'bad')
        self.assertEqual(self.M.net.cause, 'loss')
        self.assertEqual(self.M.frame.tables[1].rows[1][1].properties.color.name, 'icon_error')
        self.assertEqual(self.M.frame.tables[1].rows[1][2].shown, 'Loss')

        # Resends stop; after 6 s rolling window ages out + 3 s hide hysteresis -> back to hidden
        for i in range(1, 45):
            self.step(17.0 + i * 0.25, net_ms=45, resends=44, step_no=1400 + i * 10)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)

    def test_network_wait_stall_and_stale_relay(self):
        # Sustained permit wait >= 1500 ms for 3.0 s -> bad 'Wait' with order_wait icon
        self.step(0.0, net_ms=40, wait_ms=1800)
        self.step(1.5, net_ms=40, wait_ms=2200)
        self.step(3.0, net_ms=40, wait_ms=2600)
        self.assertEqual(self.M.net.state, 'bad')
        self.assertEqual(self.M.net.cause, 'wait')
        self.assertTrue(self.M.shown)
        row = self.M.frame.tables[1].rows[1]
        self.assertEqual(row[1].icon, 'order_wait')
        self.assertEqual(row[1].properties.color.name, 'icon_error')
        self.assertEqual(row[2].shown, 'Wait')

        # Clear wait -> recovers after 3.0 s
        self.step(3.5, net_ms=40, wait_ms=None)
        self.step(6.5, net_ms=40, wait_ms=None)
        self.assertEqual(self.M.net.state, 'ok')
        self.assertFalse(self.M.shown)

        # Relay silent (age > STALE_S = 5 s) sustained for 3.0 s -> bad 'Wait'
        self.step(10.0, net_ms=40, age_ms=7000)
        self.step(13.0, net_ms=40, age_ms=10000)
        self.assertEqual(self.M.net.state, 'bad')
        self.assertEqual(self.M.net.cause, 'wait')
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.frame.tables[1].rows[1][2].shown, 'Wait')

    def test_yields_to_full_sync_box_and_hides_in_start_menu(self):
        self.step(0.0, net_ms=320)
        self.step(3.0, net_ms=320)
        self.assertEqual(self.M.shown_mode, 'net_icon')
        self.assertLessEqual(self.M.frame.properties.width, 100)

        # Ctrl+Shift+S opens the full sync box, cleanly replacing the corner icon
        self.M.toggle('key')
        self.step(3.5, net_ms=320)
        self.assertTrue(self.M.on)
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.shown_mode, 'box')
        self.assertEqual(self.M.frame.properties.width, self.M.BOX_WIDTH)

        # Closing the full sync box (its first line alone, then off) restores the corner icon while still unhealthy
        self.M.toggle('key')
        self.M.toggle('key')
        self.step(4.0, net_ms=320)
        self.assertFalse(self.M.on)
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.shown_mode, 'net_icon')

        # Start menu hides the corner icon; returning to game restores it
        self.g.in_menu = True
        self.step(4.5, net_ms=320)
        self.assertFalse(self.M.shown)
        self.g.in_menu = False
        self.step(5.0, net_ms=320)
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.shown_mode, 'net_icon')

        # HelpTextMenu taking layer 1 causes icon to yield and return once gone
        self.lua.execute("View.registerMenu('Helper1', 'helptext', nil, nil, {[1] = true}, 'HelpTextMenu', {})")
        self.step(5.5, net_ms=320)
        self.assertFalse(self.M.shown)
        self.lua.execute("View.unregisterMenu('Helper1')")
        self.step(6.0, net_ms=320)
        self.assertTrue(self.M.shown)
        self.assertEqual(self.M.shown_mode, 'net_icon')

    def test_config_opt_out_disables_icon(self):
        self.lua.execute('X4LAN_SYNCVIEW.cfg.native_gate_net_icon = false')
        self.step(0.0, net_ms=400, resends=0, step_no=1000, wait_ms=3000)
        self.step(3.0, net_ms=400, resends=20, step_no=1050, wait_ms=3000)
        self.step(6.0, net_ms=400, resends=40, step_no=1100, wait_ms=3000)
        self.assertFalse(self.M.shown)
        self.assertEqual(len(lua_list(self.g.frames)), 0)


if __name__ == '__main__':
    unittest.main()
