"""Seamless hot-join tests (Steps 1-5 on feat/seamless-hotjoin).

Synthetic unit & integration tests (no X4 process, loopback-only sockets).
"""
import argparse
import hashlib
import json
import os
import sys
import tempfile
import time
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import masterclient, netcli, nethost, netjoin, netplay  # noqa: E402
from lockstep.master import server as master_server  # noqa: E402
import master_support  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from test_launcher_netplay import FlowCase  # noqa: E402


class Step1SeamlessOpenSlotsUnit(unittest.TestCase):
    """Step 1: drop-in joins enabled by default, dormant open-slot helpers, and dedicated server 8-slot default."""

    def test_drop_in_enabled_by_default_with_clean_opt_out(self):
        self.assertTrue(netplay.DROP_IN_JOINS)
        self.assertTrue(netplay.drop_in_on({}))
        self.assertFalse(netplay.drop_in_on({netplay.DROP_IN_ENV: '0'}))
        self.assertFalse(netplay.drop_in_on({netplay.DROP_IN_ENV: 'off'}))
        with mock.patch.object(netplay, 'DROP_IN_JOINS', False):
            self.assertFalse(netplay.drop_in_on({}))
            self.assertTrue(netplay.drop_in_on({netplay.DROP_IN_ENV: '1'}))

    def test_auto_open_and_dormant_open_slots(self):
        cfg = netplay.FlowConfig(kit=Path('.'), release='0.28.13')
        self.assertTrue(netplay.auto_open_on(cfg, {}))
        self.assertFalse(netplay.auto_open_on(netplay.FlowConfig(kit=Path('.'), release='0.28.13', auto_open=False), {}))
        self.assertFalse(netplay.auto_open_on(cfg, {netplay.AUTO_OPEN_ENV: '0'}))
        self.assertFalse(netplay.auto_open_on(cfg, {netplay.DROP_IN_ENV: '0'}))
        # Host alone in an 8-player lobby -> slots 2..8 become dormant open hot-join slots
        self.assertEqual(netplay.dormant_open_slots(8, {1}), (2, 3, 4, 5, 6, 7, 8))
        # Host + 2 lobby friends in an 8-player lobby -> slots 4..8 become dormant open hot-join slots
        self.assertEqual(netplay.dormant_open_slots(8, {1, 2, 3}), (4, 5, 6, 7, 8))
        # Full lobby -> no extra dormant slots
        self.assertEqual(netplay.dormant_open_slots(4, {1, 2, 3, 4}), ())
        # Preserves explicit open slots
        self.assertEqual(netplay.dormant_open_slots(6, {1, 2}, existing_open=(5, 6)), (3, 4, 5, 6))

    def test_server_cli_defaults_to_8_slots(self):
        parser = argparse.ArgumentParser()
        sub = parser.add_subparsers(dest='command', required=True)
        netcli.add_parsers(sub)
        args = parser.parse_args(['server', '--name', 'Public Server', '--public'])
        self.assertEqual(args.slots, 8)
        env = {}
        req = netcli.server_request(args, env)
        self.assertEqual(req, 'HOST|1|1+7|Public Server')
        self.assertEqual(env['X4LS_SERVER_SLOT'], '1')


class Step1MasterStartOpenSlots(master_support.MasterCase):
    """Step 1: master POST /games/{id}/start promotes unfilled lobby slots to dormant open_slots cleanly."""

    def _upload_dummy_session(self, game_id, secret, players=8, opened=()):
        recipe = json.dumps({
            'kind': 'x4ls-play-recipe', 'version': 1, 'players': players, 'mode': 'coop',
            'window': [0, 3600], 'open': list(opened), 'set': [],
        }).encode('utf-8')
        for name, data in (
            ('session.json', b'{"players":8}'),
            ('session-save.xml.gz', b'fake-save-bytes'),
            ('play-recipe.json', recipe),
        ):
            r = self.call('PUT', f'/api/v1/games/{game_id}/files/{name}', raw=data,
                          headers={'X-X4MP-Auth': secret, 'X-X4MP-SHA256': master_support.sha256(data)})
            self.assertEqual(r.status, 200, r.body)

    def test_start_promotes_unfilled_slots_to_open_slots_and_rejects_occupied(self):
        created = self.call('POST', '/api/v1/games', {
            'name': 'Seamless Room', 'public': True, 'release': master_support.RELEASE,
            'players_max': 8, 'session_sha256': master_support.SESSION_SHA, 'open_slots': [],
            'want': 'direct', 'direct': {'udp_port': 47000, 'tcp_port': 47001},
        }, ip=master_support.HOST_IP)
        self.assertEqual(created.status, 200, created.body)
        game = created.json
        # Mark host probe passed so direct start succeeds
        self.master.probes[master_support.HOST_IP] = {(47000, 47001): (True, time.monotonic())}
        # Slot 2 joins in lobby and readies up
        p2 = self.call('POST', f"/api/v1/games/{game['game_id']}/join",
                       {'release': master_support.RELEASE}, ip=master_support.PLAYER_IP)
        self.assertEqual(p2.status, 200, p2.body)
        self.assertEqual(p2.json['slot'], 2)
        self.call('POST', f"/api/v1/games/{game['game_id']}/ready", {'ready': True},
                  ip=master_support.PLAYER_IP, headers={'X-X4MP-Auth': p2.json['ticket']})
        self._upload_dummy_session(game['game_id'], game['secret'], players=8, opened=[3, 4, 5, 6, 7, 8])

        # Attempting to mark occupied slot 2 as open must fail closed (400)
        bad = self.call('POST', f"/api/v1/games/{game['game_id']}/start",
                        {'secret': game['secret'], 'open_slots': [2, 3, 4, 5, 6, 7, 8]}, ip=master_support.HOST_IP)
        self.assertEqual(bad.status, 400, bad.body)
        self.assertIn('open_slots', bad.body.decode('utf-8'))

        # Promoting unfilled slots 3..8 succeeds and lets a 3rd player hot-join mid-game!
        started = self.call('POST', f"/api/v1/games/{game['game_id']}/start",
                            {'secret': game['secret'], 'open_slots': [3, 4, 5, 6, 7, 8]}, ip=master_support.HOST_IP)
        self.assertEqual(started.status, 200, started.body)
        self.assertEqual(started.json['mode'], 'direct')
        stored = self.master.games[game['game_id']]
        self.assertEqual(stored.open_slots, (3, 4, 5, 6, 7, 8))

        p3 = self.call('POST', f"/api/v1/games/{game['game_id']}/join",
                       {'release': master_support.RELEASE}, ip=master_support.OTHER_IP)
        self.assertEqual(p3.status, 200, p3.body)
        self.assertEqual(p3.json['slot'], 3)
        self.assertTrue(p3.json.get('late'))


class Step1LobbyFirstAutoOpenFlow(FlowCase):
    """Step 1 end-to-end flow: lobby-first host picks max players=6 (no +M), starts alone,
    unfilled slots automatically become dormant open slots."""

    def test_flow_defaults_drop_in_true_in_state(self):
        host = self.flow('host', fakes.network(None), master_url=None)
        self.assertTrue(self.fields(host).get('drop_in'))

    def test_lobby_first_host_starts_immediately_and_promotes_unfilled_slots_to_open(self):
        with tempfile.TemporaryDirectory() as tmp, mock.patch.dict(os.environ, {nethost.LOBBY_FIRST_ENV: '1'}):
            master = master_server.Master(master_server.MasterOptions(
                bind='127.0.0.1', http_port=0, echo_port=0,
                relay_ports=master_support.free_relay_ports(), data=Path(tmp) / 'data',
                limits=master_support.MasterLimits(),
            ), log=lambda line: None).start()
            try:
                url = f'http://127.0.0.1:{master.http_port}'

                def real_net():
                    net = fakes.network(nat=fakes.FakeNat(reachable=True))
                    net.modules['masterclient'] = masterclient
                    return net

                def fake_host_session(players, progress, cancelled, open_slots=(), **kw):
                    return fakes.make_session(self.root / f'sess-{players}-{len(open_slots)}', players, open_slots=open_slots)

                host = self.flow('host', real_net(), master_url=url, auto_start=False)
                host.backend.host_session = fake_host_session
                # Host requests 6 max players with NO manual drop-in syntax!
                host.request('HOST|1|6|Seamless Coop')
                self.wait_phase(host, 'hosting')
                self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start'), 10), host.state.lines)

                # Mark probe passed so direct start completes without launching a real relay subprocess
                stored = next(iter(master.games.values()))
                master.probes['127.0.0.1'] = {(stored.direct['udp_port'], stored.direct['tcp_port']): (True, time.monotonic())}

                # Host clicks Start ALONE (1/6) — slots 2..6 automatically become dormant open slots!
                host.request('START')
                start = host.take_start(timeout=20)
                self.assertIsNotNone(start, (host.state.lines, host.logs[-10:]))
                self.assertEqual(start.clients, 6)
                self.assertEqual(start.open_slots, (2, 3, 4, 5, 6))
                self.assertEqual(stored.open_slots, (2, 3, 4, 5, 6))
            finally:
                for fl in self.flows:
                    fl.cancel()
                master.close()


class Step2AdaptiveHotJoinTests(unittest.TestCase):
    """Step 2: X4MJ SEC_ADAPT + protocol-5 AdaptiveJoinBarrier (adaptive window + dynamic tick-rate hot-join)."""

    def _gate_dict(self, tick=50, slot=1, wire_version=5, lookahead=2, tick_hz=30):
        return {
            'tick': tick, 'game': 0x3ff0000000000000, 'real': 0x4000000000000000,
            'wire_version': wire_version, 'clients': 3, 'lookahead': lookahead, 'tick_hz': tick_hz,
            'slot': slot, 'md_seq': 1, 'rid_next': 100, 'created_generation': 1, 'created_live': 0,
            'identities': 0, 'ctx_count': 0, 'wake_count': 0, 'vec_index': 0, 'vec0': 0, 'vec1': 0,
            'md_count': 0, 'md_void': 0, 'md_release': 0, 'md_queued': 0, 'unsupported': 0,
            'digest': 'a' * 64, 'portable': '0' * 32, 'save_us': 100, 'capture_us': 100,
            'ambiguous': 0, 'flags': 0, 'fixture': '0' * 12, 'flight': [0] * 12, 'cid': 0, 'unpaused': 0,
        }

    def test_x4mj_sec_adapt_round_trip_and_shape_validation(self):
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        import native_gate_join as ngj
        adapt_rec = (
            12,   # entry_start
            48,   # cursor
            2,    # tick_rate_epoch
            40,   # tick_rate_start
            5,    # protocol_version
            8,    # kmax
            3,    # epoch
            2,    # k
            3,    # lag (k + 1)
            4,    # pilot_delay
            0,    # dropped_mask
            1,    # follows
            45,   # tick_hz
            ngj.ADAPT_FLAG_ADAPTIVE | ngj.ADAPT_FLAG_TRATE_ARMED,
        )
        pkg = ngj.write_package(self._gate_dict(tick=50, tick_hz=45), {ngj.SEC_ADAPT: [adapt_rec]})
        loaded = ngj.read_package(pkg)
        self.assertEqual(loaded['header']['version'], 13)
        self.assertEqual(loaded['sections']['adapt'], [adapt_rec])

        # Fail-closed shape checks
        bad_records = [
            [(0, 0, 0, 0, 3, 8, 1, 2, 3, 4, 0, 0, 30, 1)],         # bad protocol_version=3
            [(0, 0, 0, 0, 5, 8, 1, 2, 4, 4, 0, 0, 30, 1)],         # lag != k + 1
            [(0, 0, 0, 0, 5, 8, 0, 2, 3, 4, 0, 0, 30, 1)],         # epoch=0
            [(0, 0, 0, 0, 5, 8, 1, 2, 3, 0, 0, 0, 30, 1)],         # pilot_delay=0
            [(0, 0, 0, 0, 5, 8, 1, 2, 3, 4, 0, 0, 15, 1)],         # tick_hz out of 20..120
            [(0, 0, 0, 0, 5, 8, 1, 2, 3, 4, 0, 0, 30, 0x10)],      # unknown flag bit
            [adapt_rec, adapt_rec],                                # more than 1 record
        ]
        for bad in bad_records:
            bad_pkg = ngj.write_package(self._gate_dict(), {ngj.SEC_ADAPT: bad})
            with self.assertRaises(ngj.JoinError) as ctx:
                ngj.read_package(bad_pkg)
            self.assertEqual(str(ctx.exception), 'adapt_shape')

    def test_adaptive_join_barrier_protocol5_hotjoin_with_dynamic_rate_and_schedule(self):
        import struct
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        import native_gate_join as ngj

        token = 'a' * 32
        b = ngj.AdaptiveJoinBarrier(
            token, absent=(3,), clients=3, ticks=200, kmax=8, kmin=1, tick_hz=30,
            samples=2, measure_seconds=1.0, changes=True, stall_drop_ms=15000.0, hold_seconds=0.0,
            join_options={'lead': 4, 'handover_gap': 5, 'handover_lead': 4, 'savers': [1]},
        )
        b.enable_tick_dynamic(20, 60)
        p1, p2, p3 = ('127.0.0.1', 5001), ('127.0.0.1', 5002), ('127.0.0.1', 5003)
        digest = 'b' * 64
        game_t = 100.0
        real_t = 200.0
        clocks = {0: (game_t, real_t)}

        def state_pkt(slot, tick, epoch, blob=''):
            g, r = clocks[tick]
            return f'NGSTATE|5|{token}|{slot}|{tick}|{struct.pack(">d", g).hex()}|{struct.pack(">d", r).hex()}|{digest}|3|{epoch}|{blob}'.encode('ascii')

        def step_clocks(tick):
            dt = 1.0 / b.rate_at(tick)
            pg, pr = clocks[tick - 1]
            clocks[tick] = (pg + dt, pr + dt)

        now = 10.0
        # Tick 0 reports from present slots 1 and 2 + RTT measurement -> plan epoch 1
        b.receive(state_pkt(1, 0, 0), p1, now)
        b.receive(state_pkt(2, 0, 0), p2, now)
        for _ in range(3):
            now += 0.1
            for dest, pkt in b.poll(now):
                parts = pkt.decode('ascii').split('|')
                if parts[0] == 'NGPING':
                    slot, nonce = parts[3], parts[4]
                    b.receive(f'NGPONG|5|{token}|{slot}|{nonce}|0'.encode('ascii'), dest, now + 0.02)
        now += 0.2
        b.poll(now)
        self.assertEqual(len(b.schedule), 1)
        self.assertEqual(b.released, 0)

        # Advance 10 ticks, then trigger a dynamic tick-rate change to 45 Hz
        epoch_seen = {1: 1, 2: 1}
        for t in range(1, 12):
            now += 0.03
            step_clocks(t)
            for s, addr in ((1, p1), (2, p2)):
                for _, pkt in b.receive(state_pkt(s, t, epoch_seen[s]), addr, now):
                    f = pkt.decode('ascii').split('|')
                    if f[0] == 'NGGO':
                        epoch_seen[s] = max(epoch_seen[s], int(f[6]))
        b.rate.add(25, 45)  # dynamic tick-rate switch at tick 25 -> 45 Hz

        # Joiner (slot 3) asks to join via NGJOIN
        nonce = '0123456789abcdef'
        ans = b.receive(ngj.message('NGJOIN', token, 3, nonce), p3, now)
        self.assertEqual(len(ans), 1)
        self.assertIn(b'|queued|', ans[0][1])
        save_tick = b.join.save_tick
        self.assertGreater(save_tick, 12)

        # Advance session past save_tick; slot 1 sends SAVED after save_tick
        saved_sent = False
        for t in range(12, save_tick + 6):
            now += 0.03
            step_clocks(t)
            blob1 = ''
            if t == save_tick + 2 and not saved_sent:
                rec = ngj.encode_record(ngj.OP_SAVED, 3, save_tick, size=4096, package=b'\x11' * 32, portable=b'\x22' * 16)
                blob1 = ngj.record_blob(rec)
                saved_sent = True
            for s, addr, blob in ((1, p1, blob1), (2, p2, '')):
                for _, pkt in b.receive(state_pkt(s, t, epoch_seen[s], blob), addr, now):
                    f = pkt.decode('ascii').split('|')
                    if f[0] == 'NGGO':
                        epoch_seen[s] = max(epoch_seen[s], int(f[6]))
        self.assertEqual(b.join.state, 'saved', b.take_notices())

        # Joiner boots at save_tick and catches up on protocol 5 (receiving replayed permits including rate field!)
        jt = save_tick
        replayed = []
        while jt <= b.released:
            now += 0.01
            pkts = b.receive(state_pkt(3, jt, 1), p3, now)
            replayed.extend(pkt.decode('ascii') for _, pkt in pkts)
            b.poll(now)
            jt += 1
        self.assertTrue(any(p.startswith(f'NGGO|5|{token}|3|') for p in replayed))
        self.assertIn(b.join.state, ('catching_up', 'handover'))

        # Advance present slots + joiner to handover tick H and beyond
        while b.join.handover is None:
            now += 0.03
            t = b.released + 1
            step_clocks(t)
            b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
            b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
            b.receive(state_pkt(3, jt, 1), p3, now)
            jt += 1
            b.poll(now)

        H = b.join.handover
        while jt < H:
            if jt > b.released:
                now += 0.03
                t = b.released + 1
                step_clocks(t)
                b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
                b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
            b.receive(state_pkt(3, jt, 1), p3, now)
            jt += 1
        # At tick H: slot 3 hands over and becomes a full protocol-5 client!
        while b.released < H:
            now += 0.03
            t = b.released + 1
            step_clocks(t)
            b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
            b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
            if t == H:
                b.receive(state_pkt(3, H, 1), p3, now)
        self.assertEqual(b.join.state, 'joined')
        self.assertNotIn(3, b.absent)
        self.assertEqual(b.dropped, {})  # protocol-5 monotonic drop mask stayed 0!
        self.assertFalse(b.failed)

        # Next tick after handover: all 3 slots step together on protocol 5
        t = H + 1
        step_clocks(t)
        now += 0.03
        b.receive(state_pkt(1, t, epoch_seen[1]), p1, now)
        b.receive(state_pkt(2, t, epoch_seen[2]), p2, now)
        out = b.receive(state_pkt(3, t, 1), p3, now)
        self.assertEqual(b.released, t)
        self.assertTrue(any(p.startswith(f'NGGO|5|{token}|3|'.encode('ascii')) for _, p in out))
        self.assertFalse(b.failed)

    def test_adaptive_join_barrier_rejoin_drop_keeps_mask_clean(self):
        import struct
        sys.path.insert(0, str(ROOT / 'tools/dev'))
        import native_gate_join as ngj

        token = 'c' * 32
        b = ngj.AdaptiveJoinBarrier(
            token, absent=(), rejoin=(2,), clients=2, ticks=100, kmax=8, kmin=1, tick_hz=30,
            samples=2, measure_seconds=1.0, stall_drop_ms=2000.0, stall_report_ms=500.0,
        )
        p1, p2 = ('127.0.0.1', 6001), ('127.0.0.1', 6002)
        digest = 'd' * 64

        def state_pkt(slot, tick, epoch):
            v = 100.0 + tick / 30.0
            return f'NGSTATE|5|{token}|{slot}|{tick}|{struct.pack(">d", v).hex()}|{struct.pack(">d", v).hex()}|{digest}|2|{epoch}|'.encode('ascii')

        now = 10.0
        b.receive(state_pkt(1, 0, 0), p1, now)
        b.receive(state_pkt(2, 0, 0), p2, now)
        for _ in range(3):
            now += 0.1
            for dest, pkt in b.poll(now):
                f = pkt.decode('ascii').split('|')
                if f[0] == 'NGPING':
                    b.receive(f'NGPONG|5|{token}|{f[3]}|{f[4]}|0'.encode('ascii'), dest, now + 0.01)
        now += 0.2
        b.poll(now)
        self.assertEqual(b.released, 0)

        # Slot 2 stalls at tick 1 -> dropped as rejoinable stand-in (NOT in permanent protocol-5 mask!)
        now += 0.05
        b.receive(state_pkt(1, 1, 1), p1, now)
        now += 3.0
        out = b.poll(now)
        self.assertIn(2, b.absent)
        self.assertIn(2, b.rejoin_dropped)
        self.assertEqual(b.dropped, {})  # monotonic mask untouched -> slot 2 can hot-join back!
        self.assertTrue(any(p.startswith(b'NGDROP|5|') for _, p in out))
        self.assertEqual(b.released, 1)

        # Slot 2 can immediately request NGJOIN again!
        ans = b.receive(ngj.message('NGJOIN', token, 2, 'fedcba9876543210'), ('127.0.0.1', 6099), now)
        self.assertIn(b'|queued|', ans[0][1])

    def test_master_relay_command_combines_adaptive_and_join(self):
        from lockstep.master import relays
        recipe_bytes = json.dumps({
            'kind': 'x4ls-play-recipe', 'version': 1, 'players': 4, 'mode': 'coop',
            'window': [0, 3600], 'open': [3, 4], 'set': [], 'mixed_platform': False,
        }).encode('utf-8')
        settings = relays.recipe_settings(recipe_bytes, 4, (3, 4), adaptive=True)
        self.assertTrue(settings.adaptive)
        self.assertEqual(settings.open_slots, (3, 4))
        with tempfile.TemporaryDirectory() as tmp:
            cmd = relays.relay_command(settings, 47300, 'e' * 32, Path(tmp), '0.0.0.0', ['198.51.100.1'], Path(tmp) / 'allow.txt')
        text = ' '.join(cmd)
        self.assertIn('--adaptive', text)
        self.assertIn('--join --absent 3,4 --join-savers 1,2', text)
        self.assertIn('--tick-dynamic', text)


if __name__ == '__main__':
    unittest.main()
