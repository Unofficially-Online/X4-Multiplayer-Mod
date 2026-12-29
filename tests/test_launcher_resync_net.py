"""resync-net (18 Dec): the host's network set-up at a resync. The round that ends for a resync parks its port mapping,
the master's probe and the pings (netkeep); the next round takes them after one cheap check instead of mapping, probing
and pinging again (g9: 58 s of set-up after X4's start). Synthetic: a fake router (netplay_fakes.FakeNat), fake
clocks and timers; no X4, no network."""
import sys
import types
import unittest
from pathlib import Path
from unittest import mock

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import netkeep, nethost, rejoin  # noqa: E402
import netplay_fakes as fakes  # noqa: E402

PORTS = (47000, 47001)


class Timer:
    """threading.Timer's shape without a thread: fire() runs it."""
    made = []

    def __init__(self, seconds, action):
        self.seconds, self.action, self.cancelled, self.daemon = seconds, action, False, False
        Timer.made.append(self)

    def start(self):
        pass

    def cancel(self):
        self.cancelled = True

    def fire(self):
        if not self.cancelled:
            self.action()


def job(nat, rejoin=None, result=None, info=None, logs=None):
    """A HostJob with only what its network set-up uses."""
    j = nethost.HostJob.__new__(nethost.HostJob)
    logs = [] if logs is None else logs
    j.flow = types.SimpleNamespace(log=logs.append, session_info={'result': result, 'rejoin': info},
                                   config=types.SimpleNamespace(port=PORTS[0], rejoin=rejoin), net={'nat': nat})
    j.cleanups = []
    j.logs = logs
    return j


def end(j):
    for action in reversed(j.cleanups):
        action()


RESYNC_RESULT = {'rejoin': {'role': 'host', 'save_id': 'abc'}}
RESYNC_INFO = {'name': 'G', 'slot': 1}
REJOIN = {'game_id': 'a' * 16, 'secret': 's' * 32}


class CountingNat(fakes.FakeNat):
    def __init__(self, **kw):
        super().__init__(**kw)
        self.probes = 0

    def reachable(self, client, udp_port, tcp_port, timeout=4.0):
        self.probes += 1
        return super().reachable(client, udp_port, tcp_port, timeout)


class ResyncNetTest(unittest.TestCase):
    def setUp(self):
        netkeep.drop_all()
        Timer.made.clear()
        patcher = mock.patch.object(netkeep.threading, 'Timer', Timer)
        patcher.start()
        self.addCleanup(patcher.stop)
        self.addCleanup(netkeep.drop_all)

    def rows(self, j):
        return [line for line in j.logs if line.startswith(('resync net:', 'host net:'))]

    def test_first_start_maps_and_probes_with_timing_rows(self):
        nat = CountingNat()
        j = job(nat)
        mapping, reach = j.ports_and_probe(object(), *PORTS)
        self.assertIs(mapping, nat.mappings[0])
        self.assertTrue(reach['tcp'] and reach['udp'])
        self.assertEqual(nat.probes, 1)
        rows = self.rows(j)
        self.assertTrue(rows[0].startswith('host net: port mapping ') and rows[0].endswith(' ms redone'), rows)
        self.assertTrue(rows[1].startswith('host net: probe ') and rows[1].endswith(' ms redone'), rows)

    def test_a_game_that_ends_without_resync_releases_as_before(self):
        nat = CountingNat()
        j = job(nat, result={'outcome': 'played'}, info=RESYNC_INFO)
        j.ports_and_probe(object(), *PORTS)
        end(j)
        self.assertTrue(nat.mappings[0].released)
        self.assertTrue(nat.kept[0][1].is_set())   # the renewal stopped
        self.assertIsNone(netkeep.take(PORTS))

    def test_the_resync_round_reuses_the_mapping_and_the_probe(self):
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        first.net_note(echo=(True, 38), pings={'eu': 40}, firewall=True)
        end(first)
        self.assertFalse(nat.mappings[0].released)             # parked: still mapped, still renewed
        self.assertFalse(nat.kept[0][1].is_set())
        second = job(nat, rejoin=REJOIN)
        with mock.patch.object(nat.mappings[0], 'renew', wraps=nat.mappings[0].renew) as renew:
            mapping, reach = second.ports_and_probe(object(), *PORTS)
        renew.assert_called_once_with()                         # the one cheap check
        self.assertIs(mapping, nat.mappings[0])
        self.assertEqual((len(nat.mappings), nat.probes), (1, 1))   # no new mapping, no new probe
        self.assertTrue(reach['tcp'] and reach['udp'])
        self.assertIs(second.net_kept.echo, second.net_keep.echo)
        self.assertEqual(second.net_kept.pings, {'eu': 40})
        rows = self.rows(second)
        self.assertTrue(rows[0].startswith('resync net: port mapping ') and rows[0].endswith(' ms reused'), rows)
        self.assertEqual(rows[1], 'resync net: probe 0 ms reused')
        end(second)   # this round ends without a resync: released now
        self.assertTrue(nat.mappings[0].released)

    def rounds_an_hour_apart(self, nat, seconds):
        """Two rounds of one session, the second `seconds` after the first one's probe: (the second job, its reach)."""
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        now = first.net_keep.probed + seconds
        first.net_keep.clock = lambda: now
        end(first)
        second = job(nat, rejoin=REJOIN, result=RESYNC_RESULT, info=RESYNC_INFO)
        return second, second.ports_and_probe(object(), *PORTS)[1]

    def test_a_probe_the_server_will_not_believe_any_more_is_asked_again(self):
        """25 Dec: a Resync 89 minutes into a session took a direct game to the server's relay: the server believes a passed
        probe for an hour, the launcher kept the first round's for as long as the session lived."""
        nat = CountingNat()
        second, reach = self.rounds_an_hour_apart(nat, netkeep.PROBE_FRESH_S + 1)
        self.assertEqual((len(nat.mappings), nat.probes), (1, 2))   # the mapping stays, the server reaches this PC anew
        self.assertTrue(reach['tcp'] and reach['udp'])
        rows = self.rows(second)
        self.assertTrue(rows[0].endswith(' ms reused') and rows[1].startswith('resync net: probe ')
                        and rows[1].endswith(' ms redone'), rows)
        self.assertFalse(second.net_keep.probe_old())
        end(second)   # a third round soon after it takes the new answer
        third = job(nat, rejoin=REJOIN)
        third.ports_and_probe(object(), *PORTS)
        self.assertEqual(nat.probes, 2)

    def test_a_server_that_was_started_again_reaches_this_pc_anew(self):
        """26 Dec: the lobby server restarted under a running game. It had forgotten that the host's ports are open, the launcher
        had not asked again, and the Resync's next round of a direct game ran over the server's relay (a test game, 25 Dec)."""
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        self.assertFalse(first.net_keep.probe_old())
        first.server_forgot()
        end(first)
        second = job(nat, rejoin=REJOIN, result=RESYNC_RESULT, info=RESYNC_INFO)
        reach = second.ports_and_probe(object(), *PORTS)[1]
        self.assertEqual((len(nat.mappings), nat.probes), (1, 2))
        self.assertTrue(reach['tcp'] and reach['udp'])
        end(second)   # and the round behind it takes that answer
        job(nat, rejoin=REJOIN).ports_and_probe(object(), *PORTS)
        self.assertEqual(nat.probes, 2)

    def test_a_forgotten_game_of_a_pc_nobody_reaches_asks_nothing(self):
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        first.net_keep.reach = {'tcp': False, 'udp': False}
        first.server_forgot()
        self.assertFalse(first.net_keep.probe_old())
        bare = job(nat)   # and a round without a kept set-up has nothing to note
        bare.server_forgot()

    def test_a_probe_the_server_still_believes_is_kept(self):
        nat = CountingNat()
        self.rounds_an_hour_apart(nat, netkeep.PROBE_FRESH_S - 1)
        self.assertEqual(nat.probes, 1)

    def test_the_fresh_time_leaves_the_lobby_ten_minutes_of_the_servers_hour(self):
        from lockstep.master import limits
        self.assertLessEqual(netkeep.PROBE_FRESH_S + 600, limits.MasterLimits().probe_valid_s)

    def test_an_old_probe_that_fails_now_gives_the_relay(self):
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        now = first.net_keep.probed + netkeep.PROBE_FRESH_S + 1
        first.net_keep.clock = lambda: now
        end(first)
        second = job(nat, rejoin=REJOIN)
        with mock.patch.object(nat, 'reachable', return_value={'tcp': False, 'udp': False, 'ip': None}):
            reach = second.ports_and_probe(object(), *PORTS)[1]
        self.assertFalse(reach['tcp'] or reach['udp'])

    def test_a_probe_whose_request_fails_keeps_the_old_answer_and_asks_again(self):
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        now = first.net_keep.probed + netkeep.PROBE_FRESH_S + 1
        first.net_keep.clock = lambda: now
        end(first)
        second = job(nat, rejoin=REJOIN, result=RESYNC_RESULT, info=RESYNC_INFO)
        with mock.patch.object(nat, 'reachable', side_effect=ValueError('busy')):
            reach = second.ports_and_probe(object(), *PORTS)[1]
        self.assertTrue(reach['tcp'] and reach['udp'])
        self.assertTrue(second.net_keep.probe_old())
        end(second)
        job(nat, rejoin=REJOIN).ports_and_probe(object(), *PORTS)
        self.assertEqual(nat.probes, 2)

    def test_a_mapping_that_does_not_renew_is_redone(self):
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        end(first)
        nat.mappings[0].renew = lambda: False
        second = job(nat, rejoin=REJOIN)
        mapping, _ = second.ports_and_probe(object(), *PORTS)
        self.assertTrue(nat.mappings[0].released)
        self.assertIs(mapping, nat.mappings[1])
        self.assertEqual(nat.probes, 2)
        self.assertIn('resync net: the kept port mapping did not renew: mapped and probed again', second.logs)
        self.assertIsNone(second.net_kept)   # the echo and pings are measured again too

    def test_no_gateway_at_the_first_start_is_not_searched_again(self):
        nat = CountingNat(map_ok=False, reachable=False)
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        mapping, _ = first.ports_and_probe(object(), *PORTS)
        self.assertIsNone(mapping)
        end(first)
        second = job(nat, rejoin=REJOIN)
        with mock.patch.object(nat, 'map_ports') as search:
            mapping, reach = second.ports_and_probe(object(), *PORTS)
        search.assert_not_called()
        self.assertIsNone(mapping)
        self.assertFalse(reach['tcp'])   # relay mode again, as at the first start
        self.assertEqual(nat.probes, 1)
        self.assertTrue(self.rows(second)[0].endswith(' ms skipped'), self.rows(second))

    def test_a_new_game_never_takes_a_kept_set_up(self):
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        end(first)
        fresh = job(nat)   # a HOST, not a resync's round
        mapping, _ = fresh.ports_and_probe(object(), *PORTS)
        self.assertTrue(nat.mappings[0].released)
        self.assertIs(mapping, nat.mappings[1])

    def test_negative_nat_result_is_cached_across_rehosts_on_same_gateway(self):
        nethost.clear_nat_cache()
        self.addCleanup(nethost.clear_nat_cache)
        nat = CountingNat(map_ok=False, reachable=False)
        gw = ['192.168.1.1']
        nat.default_gateway = lambda: gw[0]
        nat.local_ip_towards = lambda addr: '192.168.1.50'
        first = job(nat)
        with mock.patch.object(nat, 'map_ports', wraps=nat.map_ports) as map_spy:
            m1, r1 = first.ports_and_probe(object(), *PORTS)
            self.assertIsNone(m1)
            self.assertFalse(r1['tcp'])
            self.assertEqual(map_spy.call_count, 1)
            self.assertEqual(nat.probes, 1)
            # Second Host click on the same gateway + LAN IP hits the 0 ms cache!
            second = job(nat)
            m2, r2 = second.ports_and_probe(object(), *PORTS)
            self.assertIsNone(m2)
            self.assertFalse(r2['tcp'])
            self.assertEqual(map_spy.call_count, 1)
            self.assertEqual(nat.probes, 1)
            # Switching gateway invalidates the cache immediately.
            gw[0] = '10.0.0.1'
            third = job(nat)
            third.ports_and_probe(object(), *PORTS)
            self.assertEqual(map_spy.call_count, 2)
            self.assertEqual(nat.probes, 2)

    def test_a_kept_set_up_nobody_takes_is_released_after_park_s(self):
        nat = CountingNat()
        first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
        first.ports_and_probe(object(), *PORTS)
        end(first)
        self.assertEqual(Timer.made[-1].seconds, netkeep.PARK_S)
        Timer.made[-1].fire()
        self.assertTrue(nat.mappings[0].released)
        self.assertTrue(nat.kept[0][1].is_set())
        self.assertIsNone(netkeep.take(PORTS))
        self.assertIn(f'resync net: the kept network set-up released (no resync within {netkeep.PARK_S:g} s)', first.logs)

    def test_switched_off_redoes_everything(self):
        nat = CountingNat()
        with mock.patch.dict('os.environ', {'X4MP_RESYNC_NET': '0'}):
            first = job(nat, result=RESYNC_RESULT, info=RESYNC_INFO)
            first.ports_and_probe(object(), *PORTS)
            end(first)
            self.assertTrue(nat.mappings[0].released)   # as before
            second = job(nat, rejoin=REJOIN)
            second.ports_and_probe(object(), *PORTS)
        self.assertEqual((len(nat.mappings), nat.probes), (2, 2))

    def test_take_after_park_s_drops(self):
        clock = [100.0]
        entry = netkeep.Kept(PORTS, None, None, None, clock=lambda: clock[0])
        netkeep.park(entry, log=lambda text: None, clock=lambda: clock[0])
        clock[0] += netkeep.PARK_S + 1
        self.assertIsNone(netkeep.take(PORTS, clock=lambda: clock[0]))
        self.assertTrue(entry.dropped)

    def test_a_reused_set_up_parked_again_counts_from_its_new_park(self):
        """rn2 (18 Dec): the second resync, more than PARK_S after the first start, redid the set-up."""
        clock = [100.0]
        now = lambda: clock[0]   # noqa: E731
        entry = netkeep.Kept(PORTS, None, None, None, clock=now)
        netkeep.park(entry, log=lambda text: None, clock=now)
        clock[0] += 120
        self.assertIs(netkeep.take(PORTS, clock=now), entry)   # the first resync's round takes it
        clock[0] += netkeep.PARK_S   # that round plays on: the set-up is now older than PARK_S
        netkeep.park(entry, log=lambda text: None, clock=now)   # parked again for the second resync
        clock[0] += 60
        self.assertIs(netkeep.take(PORTS, clock=now), entry)
        self.assertFalse(entry.dropped)


class MasterHealthTest(unittest.TestCase):
    def test_health_answer_kept_for_the_echo_and_the_site_pings(self):
        from lockstep.launcher import masterclient
        client = masterclient.MasterClient('https://master.example/x4mp/')
        calls = []

        def call(method, path, **kw):
            calls.append(path)
            return {'echo_port': 47101, 'relay_sites': []}
        client._call = call
        client.health()
        self.assertEqual(client.echo_address(), ('master.example', 47101))
        self.assertEqual(client.health_seen()['echo_port'], 47101)
        self.assertEqual(calls, ['/health'])   # one request, not three


class SlowBackend:
    """install_session that blocks until released (X4's start), and says on which thread it ran."""

    def __init__(self, error=None):
        import threading
        self.release = threading.Event()
        self.entered = threading.Event()
        self.error = error
        self.threads = []

    def install_session(self, files, progress, check=None):
        import threading
        self.threads.append(threading.current_thread().name)
        self.entered.set()
        assert self.release.wait(5)
        if check is not None:
            check()
        if self.error is not None:
            raise self.error


def beside_job(backend, master_url='http://127.0.0.1:1', rejoin=None):
    import threading
    j = job(fakes.FakeNat(), rejoin=rejoin)
    j.flow.config.master_url = master_url
    j.flow.backend = backend
    j.cancelled = threading.Event()
    j.shown = []
    j.show = lambda phase, *lines, **fields: j.shown.append(lines)
    return j


class X4BesideTest(unittest.TestCase):
    """resync-net cut (a): X4 starts on its own thread while the job opens the ports, registers and uploads."""

    def rows(self, j):
        return [line for line in j.logs if line.startswith(('resync net:', 'host net:'))]

    def test_x4_starts_on_its_own_thread_and_the_job_goes_on(self):
        backend = SlowBackend()
        j = beside_job(backend, rejoin=REJOIN)
        j.x4_job = j.x4_beside(object(), legacy=False, opened=())
        self.assertIsNotNone(j.x4_job)
        self.assertTrue(backend.entered.wait(5))
        self.assertFalse(j.x4_job['done'].is_set())   # the network set-up runs now, X4 still starting
        self.assertEqual(backend.threads, ['x4-beside'])
        backend.release.set()
        j.x4_ready()
        rows = self.rows(j)
        self.assertTrue(rows[0].startswith('resync net: x4 start ') and rows[0].endswith(' ms beside'), rows)
        self.assertTrue(rows[1].startswith('resync net: x4 wait ') and rows[1].endswith(' ms beside'), rows)
        self.assertIsNone(j.x4_job)
        j.x4_ready()   # once only
        self.assertEqual(len(self.rows(j)), 2)

    def test_x4_start_failure_is_raised_on_the_job(self):
        backend = SlowBackend(error=RuntimeError('X4 did not start'))
        backend.release.set()
        j = beside_job(backend)
        j.x4_job = j.x4_beside(object(), legacy=False, opened=())
        with self.assertRaises(RuntimeError):
            j.x4_ready()
        self.assertTrue(self.rows(j)[0].startswith('host net: x4 start '))

    def test_a_cancel_ends_the_wait(self):
        from lockstep.launcher import netplay
        backend = SlowBackend()
        j = beside_job(backend)
        j.x4_job = j.x4_beside(object(), legacy=False, opened=())
        j.cancelled.set()
        with self.assertRaises(netplay.Cancelled):
            j.x4_ready()
        backend.release.set()

    def test_in_line_without_the_master_or_switched_off_or_legacy(self):
        self.assertIsNone(beside_job(SlowBackend(), master_url='').x4_beside(object(), False, ()))
        self.assertIsNone(beside_job(SlowBackend()).x4_beside(object(), True, ()))   # legacy, no drop-in: no master
        with mock.patch.dict(nethost.os.environ, {'X4MP_RESYNC_NET': '0'}):
            self.assertIsNone(beside_job(SlowBackend()).x4_beside(object(), False, ()))
        j = beside_job(SlowBackend())
        j.x4_ready()   # nothing started beside: nothing waited, no row
        self.assertEqual(self.rows(j), [])


class SlowUplinkPackTest(unittest.TestCase):
    """resync-net cut (c): after a slow upload the next pack takes the slower xz preset (fewer bytes)."""

    def setUp(self):
        kept = rejoin.RESYNC_T0[0]
        rejoin.RESYNC_T0[0] = None   # no resync left running by an earlier test: report work waits while one runs
        self.addCleanup(rejoin.RESYNC_T0.__setitem__, 0, kept)
        nethost.UPLINK['bps'] = None
        self.addCleanup(nethost.UPLINK.__setitem__, 'bps', None)

    def test_no_upload_yet_keeps_the_fast_preset(self):
        from lockstep.launcher import savepack
        self.assertEqual(nethost.pack_preset(), savepack.XZ_PRESET)

    def test_a_slow_upload_takes_the_slow_preset_and_off_does_not(self):
        from lockstep.launcher import savepack
        nethost.note_uplink(16_100_000, 88.0)   # the players' resync: 1.5 Mbit/s
        self.assertEqual(nethost.pack_preset(), savepack.XZ_SLOW_PRESET)
        self.assertEqual(nethost.pack_preset(on=False), savepack.XZ_PRESET)

    def test_a_fast_or_tiny_upload(self):
        from lockstep.launcher import savepack
        nethost.note_uplink(16_100_000, 4.0)    # 32 Mbit/s
        self.assertEqual(nethost.pack_preset(), savepack.XZ_PRESET)
        nethost.UPLINK['bps'] = None
        nethost.note_uplink(1000, 1.0)          # too small to say
        self.assertIsNone(nethost.UPLINK['bps'])

    def test_the_preset_reaches_the_xz_streams_and_unpacks_the_same(self):
        import io
        import lzma
        from lockstep.launcher import savepack
        data = b'<component class="ship" id="[0x1]"/>\n' * 50000
        for preset in (savepack.XZ_PRESET, savepack.XZ_SLOW_PRESET):
            out = io.BytesIO()
            with savepack.XzSegments(out, threads=1, preset=preset) as xz:
                xz.add(data)
                xz.close()
            self.assertEqual(lzma.decompress(out.getvalue()), data)


class ResyncStartPageWaitTest(unittest.TestCase):
    """Bug C: on a resync/restart/auto_start, ask_start waits for the host's Multiplayer page before calling /start
    so the master sends page_lead_s (3 s) instead of falling back to the 20-30 s long wait."""

    def test_resync_ask_start_waits_for_page_up_before_calling_master_start(self):
        from lockstep.launcher import netplay
        j = beside_job(SlowBackend(), rejoin=REJOIN)
        waits = []

        def fake_page_up(wait_s):
            waits.append(wait_s)
            return wait_s > 0   # 0 -> False (still booting page), PAGE_UP_WAIT_S -> True (page came up)

        j.page_up = fake_page_up
        master = mock.Mock()
        game = {'game_id': 'g1', 'secret': 's1', 'network': {}, 'continued': True}
        j.ask_start(master, game)
        self.assertEqual(waits, [0, netplay.PAGE_UP_WAIT_S])
        master.start.assert_called_once_with('g1', 's1', page=True)

    def test_manual_non_continued_ask_start_does_not_wait_for_page_up(self):
        j = beside_job(SlowBackend(), rejoin=None)
        waits = []
        j.page_up = lambda wait_s: (waits.append(wait_s), False)[1]
        master = mock.Mock()
        game = {'game_id': 'g2', 'secret': 's2', 'network': {}, 'continued': False}
        j.ask_start(master, game)
        self.assertEqual(waits, [0])
        master.start.assert_called_once_with('g2', 's2')


if __name__ == '__main__':
    unittest.main()
