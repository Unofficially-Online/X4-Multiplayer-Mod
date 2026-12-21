"""Multi-region US/EU relay mesh, NAT/CGNAT traversal, failover, and impairment soak suite (Issue #18).

Offline/synthetic verification (zero external network dependencies, runs cleanly on Windows and Linux
under Python unittest with no C/Zig toolchain required):
  * NAT topology matrix across RFC 5737 subnets (192.0.2.x US, 198.51.100.x relay POPs, 203.0.113.x EU)
    and RFC 6598 CGNAT space (100.64.x.x), using the real tools/dev/nat_sim.Nat engine, real
    tools/dev/native_gate_adaptive.AdaptiveBarrier, real tools/dev/native_gate_p2p.P2pBook, and real
    src/lockstep/master/{sites,udp}.py modules;
  * Multi-region US + EU lowest-RTT home relay selection, cross-region relay backbone forwarding,
    and seamless mid-session direct P2P -> relay failover and recovery back to direct P2P;
  * Impairment soak under 120-180 ms RTT, 1-3% packet loss, 20 ms jitter, and 1-2 s freeze spikes
    verifying adaptive lookahead (k <= lookahead) stays deadlock-free with zero dropped sessions;
  * Real loopback UDP (127.0.0.1) harness exercising real EchoServer POPs + nat.public_endpoint()
    and a real tools/dev/native_gate_relay.py subprocess with loopback US <-> EU backbone forwarding
    and live p2pcut / p2prestore failover and recovery.
"""
from pathlib import Path
import sys
import unittest

ROOT = Path(__file__).resolve().parents[1]
if str(ROOT / 'tools/dev') not in sys.path:
    sys.path.insert(0, str(ROOT / 'tools/dev'))

import relay_mesh_soak as soak  # noqa: E402


class NatTopologyMatrixTests(unittest.TestCase):
    """RFC 4787 NAT + nested CGNAT + single-sided firewall matrix across US <-> EU subnets."""

    def test_full_cone_to_full_cone_punches_direct_and_lowers_lag(self):
        cfg = soak.SoakConfig(
            name='full_cone_x_full_cone',
            peers=(
                soak.PeerSpec(1, 'us', 'full_cone', access_ms=10.0),
                soak.PeerSpec(2, 'eu', 'full_cone', access_ms=12.0),
            ),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, expected_p2p=True,
        )
        res = soak.RelayMeshSoak(cfg).run()
        self.assertTrue(res.passed, res)
        self.assertEqual(res.p2p_mode, 'direct')
        self.assertGreater(res.p2p_direct_first, 500)
        self.assertEqual((res.desyncs, res.dropped_slots, res.late_inputs), (0, {}, 0))
        self.assertLessEqual(res.max_k, res.kmax)
        # Direct path (45 ms one-way) is shorter than relayed US<->EU backbone, so lag drops
        lags = res.extra['schedule_lags']
        self.assertLess(lags[-1], lags[0], lags)

    def test_port_restricted_pairs_punch_simultaneously(self):
        for a, b in (('full_cone', 'port_restricted'), ('port_restricted', 'port_restricted')):
            with self.subTest(a=a, b=b):
                cfg = soak.SoakConfig(
                    name=f'{a}_x_{b}',
                    peers=(
                        soak.PeerSpec(1, 'us', a, access_ms=10.0),
                        soak.PeerSpec(2, 'eu', b, access_ms=12.0),
                    ),
                    ticks=600, backbone_ms=55.0, direct_ms=45.0, expected_p2p=True,
                )
                res = soak.RelayMeshSoak(cfg).run()
                self.assertTrue(res.passed, res)
                self.assertTrue(res.p2p_connected)
                self.assertGreater(res.p2p_direct_first, 500)
                self.assertEqual((res.desyncs, res.dropped_slots), (0, {}))

    def test_restricted_to_symmetric_p5_strict_vs_peer_reflexive(self):
        """Characterizes Finding #1: shipped Rust directs_read.rs::named_in() requires exact (ip, port)
        from NGP2PADDR, so Restricted <-> Symmetric probes from the symmetric NAT's newly allocated port
        are refused (falling back cleanly to the US <-> EU relay backbone). Peer-reflexive learning
        (matching NGNAT/1 nat.h) connects the same NAT pair directly."""
        strict_cfg = soak.SoakConfig(
            name='restricted_x_symmetric_strict',
            peers=(
                soak.PeerSpec(1, 'us', 'restricted', access_ms=10.0),
                soak.PeerSpec(2, 'eu', 'symmetric', access_ms=12.0),
            ),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, peer_reflexive=False, expected_p2p=False,
        )
        strict_res = soak.RelayMeshSoak(strict_cfg).run()
        self.assertTrue(strict_res.passed, strict_res)
        self.assertEqual(strict_res.p2p_mode, 'relay_fallback')
        self.assertGreater(strict_res.p2p_refused, 0)
        self.assertGreater(strict_res.backbone_packets, 1000)
        self.assertEqual((strict_res.desyncs, strict_res.dropped_slots), (0, {}))

        prfx_cfg = soak.SoakConfig(
            name='restricted_x_symmetric_peer_reflexive',
            peers=(
                soak.PeerSpec(1, 'us', 'restricted', access_ms=10.0),
                soak.PeerSpec(2, 'eu', 'symmetric', access_ms=12.0),
            ),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, peer_reflexive=True, expected_p2p=True,
        )
        prfx_res = soak.RelayMeshSoak(prfx_cfg).run()
        self.assertTrue(prfx_res.passed, prfx_res)
        self.assertEqual(prfx_res.p2p_mode, 'direct')
        self.assertGreater(prfx_res.p2p_direct_first, 500)
        self.assertEqual((prfx_res.desyncs, prfx_res.dropped_slots), (0, {}))

    def test_symmetric_cgnat_to_cgnat_falls_back_to_us_eu_relay_backbone(self):
        """Nested RFC 6598 CGNAT (100.64.x.x home router behind symmetric carrier NAT) on both ends."""
        for peer_reflexive in (False, True):
            with self.subTest(peer_reflexive=peer_reflexive):
                cfg = soak.SoakConfig(
                    name='cgnat_x_cgnat',
                    peers=(
                        soak.PeerSpec(1, 'us', 'cgnat', access_ms=12.0),
                        soak.PeerSpec(2, 'eu', 'cgnat', access_ms=14.0),
                    ),
                    ticks=600, backbone_ms=60.0, direct_ms=45.0,
                    peer_reflexive=peer_reflexive, expected_p2p=False,
                )
                sim = soak.RelayMeshSoak(cfg)
                res = sim.run()
                self.assertTrue(res.passed, res)
                self.assertEqual(res.p2p_mode, 'relay_fallback')
                self.assertEqual(res.p2p_direct_first, 0)
                self.assertGreater(res.p2p_relay_first, 1000)
                self.assertGreater(res.backbone_packets, 1000)
                self.assertEqual((res.desyncs, res.dropped_slots), (0, {}))
                # Verify documentation & RFC 6598 CGNAT subnets were exercised
                self.assertIn('192.0.2.100', sim.public_nodes)
                self.assertIn('203.0.113.100', sim.public_nodes)
                self.assertTrue(any(n.ip.startswith('100.64.1.') for n in sim.nats))
                self.assertTrue(any(n.ip.startswith('100.64.2.') for n in sim.nats))

    def test_single_sided_firewall_block_falls_back_cleanly(self):
        cfg = soak.SoakConfig(
            name='single_sided_firewall_block',
            peers=(
                soak.PeerSpec(1, 'us', 'full_cone', access_ms=10.0),
                soak.PeerSpec(2, 'eu', 'firewall_block', access_ms=12.0),
            ),
            ticks=600, backbone_ms=55.0, direct_ms=45.0, expected_p2p=False,
        )
        res = soak.RelayMeshSoak(cfg).run()
        self.assertTrue(res.passed, res)
        self.assertEqual(res.p2p_mode, 'relay_fallback')
        self.assertGreater(res.firewall_blocked, 20)
        self.assertGreater(res.backbone_packets, 1000)
        self.assertEqual((res.desyncs, res.dropped_slots), (0, {}))


class MultiRegionRelayMeshTests(unittest.TestCase):
    """Lowest-RTT home relay selection, US <-> EU backbone forwarding, and mid-session P2P failover."""

    def test_lowest_rtt_home_relay_selection_by_region(self):
        us_only = soak.RelayMeshSoak(soak.SoakConfig(
            name='us_only',
            peers=(soak.PeerSpec(1, 'us', 'cgnat', 10.0), soak.PeerSpec(2, 'us', 'cgnat', 14.0)),
            ticks=300, expected_p2p=False,
        )).run()
        self.assertTrue(us_only.passed, us_only)
        self.assertEqual(us_only.home_relays, {1: 'us', 2: 'us'})
        self.assertEqual(us_only.authoritative_region, 'us')
        self.assertEqual(us_only.backbone_packets, 0)

        eu_only = soak.RelayMeshSoak(soak.SoakConfig(
            name='eu_only',
            peers=(soak.PeerSpec(1, 'eu', 'cgnat', 10.0), soak.PeerSpec(2, 'eu', 'cgnat', 14.0)),
            ticks=300, expected_p2p=False,
        )).run()
        self.assertTrue(eu_only.passed, eu_only)
        self.assertEqual(eu_only.home_relays, {1: 'eu', 2: 'eu'})
        self.assertEqual(eu_only.authoritative_region, 'eu')
        self.assertEqual(eu_only.backbone_packets, 0)

        cross = soak.RelayMeshSoak(soak.SoakConfig(
            name='us_eu_cross',
            peers=(soak.PeerSpec(1, 'us', 'cgnat', 10.0), soak.PeerSpec(2, 'eu', 'cgnat', 12.0)),
            ticks=300, backbone_ms=55.0, expected_p2p=False,
        )).run()
        self.assertTrue(cross.passed, cross)
        self.assertEqual(cross.home_relays, {1: 'us', 2: 'eu'})
        self.assertIn(cross.authoritative_region, ('us', 'eu'))
        self.assertGreater(cross.backbone_packets, 500)

    def test_mid_session_direct_p2p_failover_and_recovery_without_drops_or_desync(self):
        cfg = soak.SoakConfig(
            name='p2p_failover_recovery',
            peers=(
                soak.PeerSpec(1, 'us', 'full_cone', access_ms=10.0),
                soak.PeerSpec(2, 'eu', 'port_restricted', access_ms=12.0),
            ),
            ticks=1800, backbone_ms=70.0, direct_ms=35.0,
            p2p_outages=((18.0, 34.0),), expected_p2p=True,
        )
        res = soak.RelayMeshSoak(cfg).run()
        self.assertTrue(res.passed, res)
        self.assertTrue(res.p2p_connected)
        self.assertIsNotNone(res.failover_latency_ms)
        self.assertIsNotNone(res.recovery_latency_ms)
        self.assertTrue(res.recovered_to_direct)
        # Failover bounded by P2pBook.FRESH_S (3 s) + probe/report cadence; recovery < 4 s
        self.assertLess(res.failover_latency_ms, 5000.0)
        self.assertLess(res.recovery_latency_ms, 4000.0)
        # Lag lowered on P2P establish, raised on failover, and lowered back on recovery
        lags = res.extra['schedule_lags']
        self.assertGreaterEqual(len(lags), 4, lags)
        self.assertLess(lags[1], lags[0], lags)
        self.assertGreater(lags[2], lags[1], lags)
        self.assertLess(lags[-1], lags[2], lags)
        self.assertEqual((res.desyncs, res.dropped_slots, res.late_inputs), (0, {}, 0))

    def test_three_player_us_eu_mesh_mixes_direct_and_backbone_paths(self):
        """One US player behind CGNAT (12 ms access) + two EU players behind punchable NATs (10/11 ms):
        minimax worst-player RTT picks US POP (max 142 ms vs EU max 144 ms), EU peers route relay
        traffic over the EU <-> US backbone while punching direct to each other (12 ms)."""
        cfg = soak.SoakConfig(
            name='three_player_us_eu_mixed',
            peers=(
                soak.PeerSpec(1, 'us', 'cgnat', access_ms=12.0),
                soak.PeerSpec(2, 'eu', 'full_cone', access_ms=10.0),
                soak.PeerSpec(3, 'eu', 'port_restricted', access_ms=11.0),
            ),
            ticks=600, backbone_ms=60.0, direct_ms=45.0, same_region_direct_ms=12.0,
            expected_p2p=True,
        )
        res = soak.RelayMeshSoak(cfg).run()
        self.assertTrue(res.passed, res)
        self.assertEqual(res.home_relays, {1: 'us', 2: 'eu', 3: 'eu'})
        self.assertEqual(res.authoritative_region, 'us')
        self.assertGreater(res.backbone_packets, 1000)
        self.assertGreater(res.p2p_direct_first, 500)
        self.assertEqual((res.desyncs, res.dropped_slots), (0, {}))

    def test_nat_port_rebind_stays_on_relay_without_dropping_session(self):
        """Characterizes Finding #2: when a P2P outage exceeds NAT timeout (port rebind) while
        paths_punch.rs never re-sends NGP2PHELLO after p2p_told=1, the session stays safely on the
        US <-> EU relay backbone with zero dropped ticks and zero false desyncs."""
        cfg = soak.SoakConfig(
            name='nat_rebind_fallback',
            peers=(
                soak.PeerSpec(1, 'us', 'port_restricted', access_ms=10.0, nat_timeout_ms=6000),
                soak.PeerSpec(2, 'eu', 'port_restricted', access_ms=12.0, nat_timeout_ms=6000),
            ),
            ticks=1500, backbone_ms=65.0, direct_ms=35.0,
            p2p_outages=((14.0, 24.0),), expected_p2p=True,
        )
        res = soak.RelayMeshSoak(cfg).run()
        self.assertTrue(res.passed, res)
        self.assertIsNotNone(res.failover_latency_ms)
        self.assertEqual((res.desyncs, res.dropped_slots, res.late_inputs), (0, {}, 0))

    def test_raw_nat_proxy_backbone_exposes_p2p_candidate_ip_mismatch(self):
        """Characterizes Finding #3: a raw UDP forwarder (replacing client source IP with the home
        POP's IP) causes P2pBook to advertise the home POP's socket as the US peer's direct P2P
        candidate instead of the US peer's NAT address, preventing direct P2P establishment while
        relayed lockstep still completes cleanly."""
        cfg = soak.SoakConfig(
            name='raw_backbone_proxy_finding',
            peers=(
                soak.PeerSpec(1, 'us', 'full_cone', access_ms=10.0),
                soak.PeerSpec(2, 'eu', 'full_cone', access_ms=12.0),
            ),
            ticks=450, backbone_ms=55.0, direct_ms=40.0,
            raw_backbone_proxy=True, expected_p2p=False,
        )
        res = soak.RelayMeshSoak(cfg).run()
        self.assertTrue(res.passed, res)
        self.assertEqual(res.p2p_mode, 'relay_fallback')
        self.assertEqual(res.p2p_direct_first, 0)
        self.assertEqual((res.desyncs, res.dropped_slots), (0, {}))


class ImpairmentSoakTests(unittest.TestCase):
    """120-180 ms RTT, 1-3% loss, 20 ms jitter, and 1-2 s freeze spikes verifying k <= lookahead."""

    def test_impairment_matrix_deadlock_free_and_within_lookahead(self):
        for cfg in soak.default_impairment_matrix():
            with self.subTest(scenario=cfg.name):
                res = soak.RelayMeshSoak(cfg).run()
                self.assertTrue(res.passed, res)
                self.assertLessEqual(res.max_k, res.kmax)
                self.assertEqual(res.ticks_completed, cfg.ticks)
                self.assertEqual(res.dropped_slots, {})
                self.assertEqual(res.desyncs, 0)
                self.assertEqual(res.late_inputs, 0)
                # Freeze spikes (1.2-2.0 s) exceed stall_report_ms (1.0 s) and recover cleanly
                self.assertGreaterEqual(res.stalls_reported, 1, res)
                self.assertEqual(res.stalls_recovered, res.stalls_reported, res)

    def test_tight_lookahead_cap_clamps_k_without_deadlock(self):
        """Even with kmax=4 under 180 ms RTT + 3% packet loss + 20 ms jitter + 1.8 s freeze,
        adaptive lookahead strictly enforces k <= kmax and completes deadlock-free."""
        cfg = soak.SoakConfig(
            name='tight_kmax4_180ms_3pct_loss',
            peers=(
                soak.PeerSpec(1, 'us', 'cgnat', access_ms=15.0),
                soak.PeerSpec(2, 'eu', 'cgnat', access_ms=15.0),
            ),
            ticks=900, kmax=4, backbone_ms=65.0, jitter_ms=20.0, loss=0.03, seed=44,
            net_freezes=((2, 12.0, 13.8),), expected_p2p=False,
        )
        res = soak.RelayMeshSoak(cfg).run()
        self.assertTrue(res.passed, res)
        self.assertLessEqual(res.max_k, 4)
        self.assertEqual((res.dropped_slots, res.desyncs, res.late_inputs), ({}, 0, 0))
        self.assertEqual(res.stalls_reported, res.stalls_recovered)


class LoopbackUdpHarnessTests(unittest.TestCase):
    """Real 127.0.0.1 loopback UDP tests (zero external network, Windows + Linux)."""

    def test_loopback_us_eu_echo_selects_lowest_rtt_home_relay(self):
        out = soak.run_loopback_echo_selection()
        self.assertEqual(out['us_home'], 'us', out)
        self.assertEqual(out['eu_home'], 'eu', out)
        self.assertIn(out['session_site'], ('us', 'eu'))
        self.assertLess(out['us_pings']['us'], out['us_pings']['eu'])
        self.assertLess(out['eu_pings']['eu'], out['eu_pings']['us'])
        self.assertEqual(out['echo_answered'], {'us': 2, 'eu': 2})

    def test_loopback_relay_backbone_and_mid_session_p2p_cut_and_restore(self):
        out = soak.run_loopback_relay_p2p_failover()
        self.assertEqual(out['verdict'], 'pass', out)
        self.assertEqual(out['protocol_version'], 5)
        self.assertEqual(out['ticks_completed'], 45)
        self.assertEqual(out['mismatches'], 0)
        self.assertEqual(out['dropped'], {})
        self.assertLessEqual(out['max_k'], out['kmax'])
        self.assertGreater(out['backbone_up'], 20)
        self.assertGreater(out['backbone_down'], 20)
        self.assertGreater(out['direct_pongs'], 4)
        self.assertGreater(out['direct_copies'], 0)
        self.assertGreater(out['relay_copies'], 0)
        self.assertEqual(out['phase_reached'], 'finish', out)
        self.assertIsNotNone(out['failover_latency_ms'], out)
        self.assertIsNotNone(out['recovery_latency_ms'], out)
        self.assertLess(out['failover_latency_ms'], 8000.0)
        self.assertLess(out['recovery_latency_ms'], 6000.0)


class SoakReportTests(unittest.TestCase):
    def test_matrix_and_pass_fail_report_cover_all_required_cases(self):
        summary = soak.run_soak_matrix(include_loopback=False)
        self.assertTrue(summary['all_passed'], soak.format_report(summary))
        text = soak.format_report(summary)
        for token in (
            'full_cone <-> full_cone',
            'restricted <-> symmetric',
            'cgnat <-> cgnat',
            'full_cone <-> firewall_block',
            'mesh_p2p_failover_and_recovery_us_eu',
            'impair_120ms_1pct_loss_20ms_jitter_1p2s_frame_freeze',
            'impair_150ms_2pct_loss_20ms_jitter_1p5s_net_freeze_cgnat',
            'impair_180ms_3pct_loss_20ms_jitter_2s_freeze_and_p2p_cut',
            'Overall: PASS',
            '0 dropped sessions=True',
        ):
            self.assertIn(token, text)


if __name__ == '__main__':
    unittest.main()
