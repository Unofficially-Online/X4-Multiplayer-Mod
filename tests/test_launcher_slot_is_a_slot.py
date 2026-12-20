"""A slot is a slot (hotjoin-1, 11 Dec 2026): every slot 2..N of an own-relay game is a rejoin slot; the relay drops the
ones nobody plays at the start from tick 0 and any gone player, and a later join takes the slot. Synthetic: the
overlay recipe, the relay's command line and the relay's own argument checks; no X4."""
import json
import subprocess
import sys
import tempfile
import time
import types
import unittest
from pathlib import Path
from unittest import mock

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / 'src'))
sys.path.insert(0, str(ROOT / 'tools'))
sys.path.insert(0, str(Path(__file__).resolve().parent))

from lockstep.launcher import hotjoin, lobby, netkit, netlan, netlobby, netplay, session  # noqa: E402
import build_play_overlay  # noqa: E402
import netplay_fakes as fakes  # noqa: E402
from test_launcher_netplay import FlowCase  # noqa: E402

TOKEN = '0' * 32


class Overlay(unittest.TestCase):
    def test_rejoin_slots(self):
        self.assertEqual(build_play_overlay.rejoin_slots('3, 2,3', 4), [2, 3])
        self.assertEqual(build_play_overlay.rejoin_slots('', 4), [])
        for text, opened in (('1', ()), ('5', ()), ('x', ()), ('3', (3,))):
            with self.subTest(text=text), self.assertRaises(SystemExit):
                build_play_overlay.rejoin_slots(text, 4, opened)

    def test_a_joiner_rebuilds_the_rejoin_slots_from_the_recipe(self):
        recipe = {'players': 3, 'mode': 'coop', 'minutes': 60, 'lua_block': '', 'open': [], 'rejoin': [2, 3],
                  'join_mode': 'report', 'full_logs': False, 'set': []}
        cmd = build_play_overlay.joiner_command(recipe, Path('s.xml.gz'), Path('g.dll'), Path('out'), Path('p'), 'a' * 64)
        self.assertEqual(cmd[cmd.index('--rejoin') + 1], '2,3')
        del recipe['rejoin']   # an older recipe: none
        cmd = build_play_overlay.joiner_command(recipe, Path('s.xml.gz'), Path('g.dll'), Path('out'), Path('p'), 'a' * 64)
        self.assertEqual(cmd[cmd.index('--rejoin') + 1], '')

    def test_recipe_rejoin(self):
        with tempfile.TemporaryDirectory() as tmp:
            self.assertEqual(netlobby.recipe_rejoin(tmp), ())
            (Path(tmp) / 'play-recipe.json').write_text(json.dumps({'rejoin': [2, 3, 1, 'x']}), encoding='utf-8')
            self.assertEqual(netlobby.recipe_rejoin(tmp), (2, 3))
            (Path(tmp) / 'play-recipe.json').write_text(json.dumps({'open': [3]}), encoding='utf-8')
            self.assertEqual(netlobby.recipe_rejoin(tmp), ())


class RelayCommand(unittest.TestCase):
    def test_join_args(self):
        args = hotjoin.relay_join_args([], [1], rejoin=[2, 3], gone=[3])
        self.assertEqual(args[:5], ['--join', '--absent', '', '--join-savers', '1'])
        self.assertEqual(args[args.index('--rejoin') + 1], '2,3')
        self.assertEqual(args[args.index('--gone-at-start') + 1], '3')
        self.assertEqual(args[args.index('--load-drop-ms') + 1], str(hotjoin.LOAD_DROP_MS))
        self.assertNotIn('--rejoin', hotjoin.relay_join_args([3], [1, 2]))   # an open-slot game as before

    def options(self, tmp, **kw):
        overlay = Path(tmp) / 'overlay'
        (overlay / 'ui').mkdir(parents=True, exist_ok=True)
        (overlay / 'ui/config.lua.append').write_text('X4LAN_CONFIG.native_gate_tick_hz = 30\n', encoding='utf-8')
        base = dict(clients=3, overlay=overlay, snapshot=None, ticks=900, tick_hz=30, lookahead=2, play=True,
                    stall_drop_ms=15000, remote_slots=(2, 3), bind='0.0.0.0', allow_from=('127.0.0.1',))
        base.update(kw)
        return session.Options(**base)

    def test_the_host_relay_runs_every_slot_as_a_rejoin_slot(self):
        with tempfile.TemporaryDirectory() as tmp:
            o = self.options(tmp, rejoin_slots=(2, 3), gone_at_start=(3,))
            cmd = session.relay_command(o, 47000, TOKEN, Path(tmp))
            self.assertIn('--join', cmd)
            self.assertEqual(cmd[cmd.index('--rejoin') + 1], '2,3')
            self.assertEqual(cmd[cmd.index('--gone-at-start') + 1], '3')
            self.assertEqual(cmd[cmd.index('--join-savers') + 1], '1')
            self.assertIn('--stall-drop-ms', cmd)
            # an ordinary game without rejoin slots: no join path
            cmd = session.relay_command(self.options(tmp), 47000, TOKEN, Path(tmp))
            self.assertNotIn('--join', cmd)

    def test_x4ls_play_with_a_gone_slot(self):
        """x4ls play --gone 3 (the live rig E1): slot 3 starts without a client and saves nothing; slot 2 plays here."""
        with tempfile.TemporaryDirectory() as tmp:
            o = self.options(tmp, rejoin_slots=(2, 3), gone_at_start=(3,), remote_slots=(), bind='127.0.0.1')
            cmd = session.relay_command(o, 47000, TOKEN, Path(tmp))
            self.assertEqual(cmd[cmd.index('--join-savers') + 1], '1,2')
            self.assertEqual(cmd[cmd.index('--gone-at-start') + 1], '3')

    def test_the_relay_takes_the_arguments(self):
        """The relay's own checks accept the command line (it then waits for clients: stopped after its first line)."""
        with tempfile.TemporaryDirectory() as tmp:
            o = self.options(tmp, rejoin_slots=(2, 3), gone_at_start=(3,), bind='127.0.0.1', remote_slots=())
            cmd = session.relay_command(o, 0, TOKEN, Path(tmp))
            proc = subprocess.Popen(cmd, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, cwd=ROOT)
            try:
                first = proc.stdout.readline()
            finally:
                proc.kill()
                proc.communicate()
            self.assertIn('NATIVE_GATE RELAY', first)
            self.assertNotIn('error', first.lower())


class JoinGameSession(unittest.TestCase):
    """hotjoin-2 step 1: the host's session as a join game (netkit.session_with_rejoin) and the joiner's overlay."""

    def test_rejoin_slots_of(self):
        self.assertEqual(netkit.rejoin_slots_of(4), (2, 3, 4))
        self.assertEqual(netkit.rejoin_slots_of(4, (3,)), (2, 4))
        self.assertEqual(netkit.rejoin_slots_of(1), ())

    def test_the_recipe_check_and_the_joiners_overlay_arguments(self):
        recipe = fakes.recipe_for(3, 'a' * 64, 'b' * 64)
        recipe['rejoin'] = [2, 3]
        netkit.validate_recipe(recipe)
        args = netkit.overlay_arguments(recipe, Path('s'), Path('g'), Path('o'))
        self.assertEqual(args[args.index('--rejoin') + 1], '2,3')   # every client's config names the same rejoin slots
        for bad in ([1], [4], ['2'], 2):
            with self.subTest(bad=bad), self.assertRaises(netkit.KitError):
                netkit.validate_recipe(dict(recipe, rejoin=bad))
        with self.assertRaises(netkit.KitError):   # a drop-in slot is not a rejoin slot too
            netkit.validate_recipe(dict(recipe, open=[3]))
        del recipe['rejoin']   # an older recipe: none
        self.assertNotIn('--rejoin', netkit.overlay_arguments(netkit.validate_recipe(recipe), Path('s'), Path('g'), Path('o')))

    def test_the_switch_builds_the_overlay_again_both_ways(self):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        kit = netkit.Kit(fakes.release_kit(folder.path / 'kit'))
        files = fakes.make_session(folder.path / 'session', 3)
        builds = []
        joinable = netkit.session_with_rejoin(kit, files, True, log=lambda *a: None, run=fakes.fake_build(builds))
        self.assertEqual(joinable.recipe['rejoin'], [2, 3])
        self.assertEqual(builds[0][builds[0].index('--rejoin') + 1], '2,3')
        self.assertIs(netkit.session_with_rejoin(kit, joinable, True, log=lambda *a: None, run=fakes.fake_build(builds)),
                      joinable)   # already so: nothing built
        ordinary = netkit.session_with_rejoin(kit, joinable, False, log=lambda *a: None, run=fakes.fake_build(builds))
        self.assertEqual((ordinary.recipe.get('rejoin'), len(builds)), (None, 2))
        self.assertNotIn('--rejoin', builds[1])
        self.assertEqual(ordinary.overlay, files.overlay)   # in place: the same session folder and cache key


class JoinGameHost(FlowCase):
    """hotjoin-2 step 1: with X4MP_SLOTS=1 a host's own-relay game is a join game; never on the server's relay."""

    def host(self, master, nat, env='1', players=2, relay_only=False):
        files = fakes.make_session(self.root / 'host-session', players)
        host = self.flow('host', fakes.network(master, nat), master_url=None if master is None else
                         'http://master.example.org:47100', host_files=files)
        host.config.relay_only = relay_only
        patcher = mock.patch.dict('os.environ', {netplay.SLOTS_ENV: env})
        patcher.start()
        self.addCleanup(patcher.stop)
        host.request(f'HOST|1|{players}|')
        return host

    def test_direct_with_the_master_asks_for_direct_mode(self):
        master = fakes.FakeMaster()
        host = self.host(master, fakes.FakeNat(reachable=True))
        self.wait_phase(host, 'hosting')
        game = next(iter(master.games.values()))
        self.assertEqual(game['want'], 'direct')   # never the server's relay: it does not run rejoin slots
        self.assertEqual(host.backend.host_files.recipe.get('rejoin'), None)   # the backend's files as given ...
        recipe = json.loads((Path(host.backend.host_files.overlay) / 'play-recipe.json').read_text())
        self.assertEqual(recipe['rejoin'], [2])                                # ... their overlay built as a join game
        self.assertTrue(any('joinable while it runs' in line for line in host.logs), host.logs[-5:])

    def test_the_servers_relay_fallback_is_refused_with_a_plain_message(self):
        master = fakes.FakeMaster()
        host = self.host(master, fakes.FakeNat(reachable=False))
        self.wait_phase(host, 'error', 20)
        self.assertIn(netplay.SLOTS_RELAY_REFUSAL, ' '.join(host.state.lines))
        self.assertEqual(master.games, {})   # nothing registered

    def test_relay_only_hosts_an_ordinary_game(self):
        master = fakes.FakeMaster()
        host = self.host(master, fakes.FakeNat(reachable=True), relay_only=True)
        self.wait_phase(host, 'hosting')
        self.assertEqual(next(iter(master.games.values()))['want'], 'relay')
        self.assertEqual(self.builds, [])

    def test_the_lan_host_is_a_join_game(self):
        host = self.host(None, None)
        self.wait_phase(host, 'hosting')
        host.request('START')
        self.assertIsNotNone(host.take_start(timeout=15), host.logs[-8:])
        recipe = json.loads((Path(host.backend.host_files.overlay) / 'play-recipe.json').read_text())
        self.assertEqual(recipe['rejoin'], [2])

    def test_without_the_switch_as_before(self):
        master = fakes.FakeMaster()
        host = self.host(master, fakes.FakeNat(reachable=True), env='')
        self.wait_phase(host, 'hosting')
        self.assertEqual(next(iter(master.games.values()))['want'], 'auto')
        self.assertEqual(self.builds, [])


class JoinGameLobby(unittest.TestCase):
    """hotjoin-2 steps 2-3: netlan.GameHost of a join game without a flow: the Start without the absent players, late
    starts for any slot nobody plays, a dropped slot free again and its own player's first."""

    def lobby(self, clients=3):
        folder = fakes.Folder()
        self.addCleanup(folder.cleanup)
        host = netlan.GameHost(fakes.free_port_pair(), clients, 'r', 'k', netlan.AllowList(folder.path / 'allow.txt'),
                               log=lambda *a: None)
        self.addCleanup(host.close)
        host.rejoin_slots = frozenset(range(2, clients + 1))
        host.public = True
        return host

    def test_the_start_without_absent_players_and_late_slots(self):
        host = self.lobby()
        self.assertEqual(host.free_slots(), [2, 3])
        self.assertEqual(host.gone_at_start(), (2, 3))       # nobody here: the host may start alone
        host.start(1800000000, TOKEN, host.gone_at_start())
        self.assertEqual(host.free_slots(), [2, 3])          # both joinable while it runs
        host.late_given[2] = time.monotonic()
        host.relay_row(3, 'catching_up')
        self.assertEqual(host.free_slots(), [])
        self.assertEqual(host.refusal({'join': 1, 'release': 'r'}), 'every player slot is taken')
        host.relay_row(3, 'joined')
        host.relay_drop(3)                                    # the player of slot 3 dropped: free again
        self.assertEqual(host.free_slots(), [3])
        host.relay_drop(1)                                    # never slot 1 (not a rejoin slot): nothing
        self.assertEqual(host.free_slots(), [3])

    def test_an_ordinary_game_ignores_drop_rows(self):
        host = self.lobby()
        host.rejoin_slots = frozenset()
        host.start(1800000000, TOKEN)
        host.relay_drop(2)
        self.assertEqual(host.free_slots(), [])

    def test_a_returning_player_gets_its_own_slot_by_name(self):
        host = self.lobby()
        host.start(1800000000, TOKEN, (2, 3))
        host.held_by = {2: 'ana', 3: 'ben'}                  # who played each slot (admit records it)
        self.assertEqual(host.slot_for({'name_key': 'ben'}), 3)
        self.assertEqual(host.slot_for({'name_key': 'zoe'}), 2)   # a stranger: a free slot (none without a holder)
        host.held_by = {2: 'ana'}
        self.assertEqual(host.slot_for({'name_key': 'zoe'}), 3)   # one nobody held first

    def test_the_admit_answer_says_late_and_records_the_holder(self):
        host = self.lobby()
        host.start(1800000000, TOKEN, (2, 3))
        sent = []
        with mock.patch.object(host, 'answer', lambda lines, message: sent.append(message) or False):
            host.admit(types.SimpleNamespace(sock=None), '192.0.2.7', '192.0.2.1', {'join': 1, 'release': 'r',
                                                                                    'name_key': 'ana'})
        self.assertEqual((sent[0]['slot'], sent[0]['late']), (2, True))
        self.assertEqual(host.held_by, {2: 'ana'})


class JoinGameLanFlow(FlowCase):
    """hotjoin-2 steps 2-4 through the real flows (fakes; no X4, no relay): a 3-player LAN join game started by the host
    alone; a player who comes later gets a late start of an empty slot; after its drop it comes back to its own slot."""

    def test_the_host_starts_alone_and_a_later_player_joins_the_running_game(self):
        files = fakes.make_session(self.root / 'host-session', 3)
        host = self.flow('host', fakes.network(None), master_url=None, host_files=files, auto_start=False)
        patcher = mock.patch.dict('os.environ', {netplay.SLOTS_ENV: '1'})
        patcher.start()
        self.addCleanup(patcher.stop)
        host.request('HOST|0|3|')
        self.wait_phase(host, 'hosting')
        self.assertTrue(fakes.wait_for(lambda: self.fields(host).get('can_start'), 10), host.state.lines)
        host.request('START')
        start = host.take_start(timeout=30)
        self.assertIsNotNone(start, (host.state.lines, host.logs[-6:]))
        self.assertEqual((start.gone_at_start, start.open_slots), ((2, 3), ()))
        self.assertIsNotNone(start.relay)
        self.assertTrue(any('join while it runs' in line for line in host.logs), host.logs[-6:])
        joiner = self.flow('joiner', fakes.network(None), master_url=None)
        address, _port, _token = lobby.parse_invite(host.copy_text)
        joiner.backend.clipboard = host.copy_text.replace(address, '127.0.0.1')
        joiner.request('JOIN')
        late = joiner.take_start(timeout=20)
        self.assertIsNotNone(late, (joiner.state.lines, joiner.logs[-6:]))
        self.assertEqual((late.slot, late.late, late.files_port), (2, True, self.port + 1))
        self.assertEqual(joiner.backend.installed, [])       # no common load: the hot join starts X4 with the join save
        command = self.builds[-1]
        self.assertEqual(command[command.index('--rejoin') + 1], '2,3')   # the joiner's overlay: the same rejoin slots
        host.relay_line('NATIVE_GATE JOIN slot=2 joined')
        host.relay_line('NATIVE_GATE DROP slot=2 tick=4000 waited_ms=15000 remaining=1 at=x')
        self.assertTrue(fakes.wait_for(lambda: any('may be joined again' in line for line in host.logs), 10), host.logs[-4:])


class JoinerSide(unittest.TestCase):
    def test_joinable_slots_and_their_starts(self):
        recipe = {'open': [4], 'rejoin': [2, 3], 'session': {'base_start': 'gs', 'slots': {'3': {'gamestart': 'own3'}}}}
        self.assertEqual(hotjoin.joinable_slots(recipe), [2, 3, 4])
        self.assertEqual(hotjoin.joinable_slots({'open': []}), [])
        self.assertEqual([row[:2] for row in hotjoin.open_starts(recipe)], [(2, 'gs'), (3, 'own3'), (4, 'gs')])


if __name__ == '__main__':
    unittest.main()
