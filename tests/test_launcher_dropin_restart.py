"""The host's resync and restart in a game with drop-in slots (10 Dec, the owner's two-PC game of 0.26.5: a continued
two-player game with slot 3 open went out of sync; the host typed /resync three times; the launcher said "no automatic
restart (a game with drop-in slots is not restarted yet); the host can press Resync" and nothing happened).

The four gates it had: nethost.rejoin_info put the game 'off'; saving was off in a session with open slots (no resync
save); savedgames listed no save of such a game; the master's relay did not take the word (tests/test_master_relay.py,
tests/test_native_gate_join.py). Here: the launcher's own loop (session.monitor_play, fake X4 logs and time) through
"out of sync -> the host presses Resync -> the save -> every client ends -> the next round continues the save with the
same open slot", /restart -N, a master that drops the word (said once, never "press Resync"), and the saves' rule."""
import json
from pathlib import Path
import sys
import tempfile
import types
import unittest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'tools'))
from lockstep.launcher import netplay, nethost, rejoin, savedgames  # noqa: E402
import build_play_overlay  # noqa: E402

ROWS_NEVER = {'1': {'player': '0000000000015416', 'ship': '000000000001540e', 'walking': False},
              '2': {'player': '000000000016f8f6', 'ship': '0000000000044871', 'walking': False, 'chat': 'Bea'},
              '3': {'player': None, 'ship': '000000000016f31d', 'walking': False}}


class Clock:
    def __init__(self, now=1000.0):
        self.now = now

    def __call__(self):
        return self.now


def drop_in_save(folder, name, tick, joined=False):
    """A save of a game of 3 slots with slot 3 open (the real sidecar's layout, synthetic names): slot 3 never joined
    (its row names its ship, no player), or joined."""
    folder.mkdir(parents=True, exist_ok=True)
    (folder / f'{name}.xml.gz').write_bytes(b'save ' + name.encode())
    rows = json.loads(json.dumps(ROWS_NEVER))
    if joined:
        rows['3'].update(player='00000000001604aa', chat='Cy')
    data = {'format': savedgames.SIDECAR_FORMAT, 'kind': 'player' if name.startswith('desync') else 'periodic',
            'sha256': 'ef' * 32, 'file': f'{name}.xml.gz', 'name': name, 'milestone': None, 'tick': tick,
            'collected': '2026-12-10 23:35:55', 'verified': True, 'prepared': True,
            'session': {'players': 3, 'mode': 'coop', 'base_start': 'x4ep1_gamestart_terran1'},
            'recipe': {'kind': 'x4ls-play-recipe', 'open': [3], 'players': 3, 'save_every': 10.0},
            'names': {'2': 'Bea', **({'3': 'Cy'} if joined else {})}, 'save_name': 'desync' if name.startswith('desync') else None,
            'game': {'id': 'cfefc0bc21689f00', 'name': 'Soak', 'tick_hz': 30, 'slot': 1}, 'slots': rows}
    (folder / f'{name}.json').write_text(json.dumps(data), encoding='utf-8')
    return folder / f'{name}.xml.gz'


def host_info(open_slots=(3,), players=3, relay=None, rejoin_ok=True):
    """nethost.HostJob.rejoin_info of a master game (its relay the master's) with these open slots, and the words the
    master was told."""
    told = []

    class Master:
        def resync(self, game_id, secret, word):
            told.append(word)
    job = types.SimpleNamespace(own_slot=lambda: 1, flow=types.SimpleNamespace(session_info={'game_name': 'Soak'}, log=print),
                                config=types.SimpleNamespace(port=47000), lan_candidates=lambda: ['192.168.1.5'], net={})
    start = types.SimpleNamespace(mode='relay', clients=players, token='', relay=relay)
    game = {'master': Master(), 'public': False, 'code': 'ABCD-EFGH', 'game_id': 'g' * 16, 'secret': 's' * 32,
            'names': {}, 'open': list(open_slots), 'rejoin': 1 if rejoin_ok else 0}
    return nethost.HostJob.rejoin_info(job, start, game), told


class RejoinInfoTests(unittest.TestCase):
    def test_the_slots_nobody_plays_at_the_start(self):
        # 24 Dec: the host's Resync leaves them out (rejoin.Watch.away)
        self.assertEqual(host_info()[0]['away'], [3])
        self.assertEqual(host_info(open_slots=())[0]['away'], [])
        job = types.SimpleNamespace(own_slot=lambda: 1)
        rows = {'players': [{'slot': 1, 'host': True}, {'slot': 3}]}
        for start, game, away in (({'open_slots': (3, 4)}, rows, [4]),      # 3 sat down in the lobby
                                  ({'stand_in': (2,)}, rows, [2]), ({'gone_at_start': (2, 3)}, rows, [2]),
                                  ({}, {'open': [1, 4]}, [4]),              # never the host's own
                                  ({'open_slots': (3,)}, {'watch': types.SimpleNamespace(latest=lambda: rows)}, [])):
            self.assertEqual(nethost.HostJob.away_at_start(job, types.SimpleNamespace(**start), game), away, (start, game))

    def test_a_game_with_drop_in_slots_is_restarted_through_the_master_and_keeps_its_shape(self):
        info, told = host_info()
        self.assertNotIn('off', info)                       # was 'dropin': every Resync refused
        self.assertTrue(callable(info.get('tell')))         # the master's resync, as for any master relay game
        self.assertEqual((info['open'], info['players'], info.get('echo')), ([3], 3, True))
        self.assertTrue(info['tell']('1'))
        self.assertEqual(told, ['1'])
        plain, _ = host_info(open_slots=())
        self.assertEqual((plain['open'], plain.get('echo')), ([], None))
        # the next round: the same slot count and open slots (a plain game: as before)
        text = rejoin.next_round({'rejoin': {'role': 'host', 'save_id': 'a' * 16}}, info)
        self.assertEqual(text, 'CONTINUE|0|aaaaaaaaaaaaaaaa|Soak|slot=1|players=3|open=3')
        request = netplay.parse_request(text)
        self.assertEqual((request.kind, request.players, request.open_slots), ('CONTINUE', 3, (3,)))
        self.assertEqual(rejoin.next_round({'rejoin': {'role': 'host', 'save_id': 'a' * 16}}, plain),
                         'CONTINUE|0|aaaaaaaaaaaaaaaa|Soak|slot=1')


    def test_a_host_alone_on_his_own_pc_keeps_his_empty_places_for_the_next_round(self):
        """27 Dec, txr-line-new: his start ended the server's game and its places (alone_start), his Resync asked for a game
        of one player, and no save of it could be continued."""
        job = types.SimpleNamespace(own_slot=lambda: 1, flow=types.SimpleNamespace(session_info={'game_name': 'Soak'}, log=print),
                                    config=types.SimpleNamespace(port=47000), lan_candidates=lambda: [], net={})
        start = types.SimpleNamespace(mode='lan', clients=2, token='t', relay=object(), open_slots=(2,), stand_in=())
        info = nethost.HostJob.rejoin_info(job, start, {'open': (), 'game_id': None, 'secret': 's' * 32, 'code': ''})
        self.assertEqual((info['open'], info['players'], info['away']), ([2], 2, [2]))
        self.assertEqual(rejoin.next_round({'rejoin': {'role': 'host', 'save_id': 'a' * 16}}, info),
                         'CONTINUE|0|aaaaaaaaaaaaaaaa|Soak|slot=1|players=2|open=2')


class ContinuedShapeTests(unittest.TestCase):
    """The next round's CONTINUE players=3|open=3 on the restart's save: a slot nobody joined is open again; one a player
    dropped into is a returning player (the save's own)."""

    def test_the_slot_nobody_joined_is_open_again_the_joined_one_returns(self):
        with tempfile.TemporaryDirectory() as tmp:
            never = savedgames.entry(drop_in_save(Path(tmp) / 'a', 'desync-t165010', 165010).with_suffix('').with_suffix('.json'))
            joined = savedgames.entry(drop_in_save(Path(tmp) / 'b', 'desync-t165010', 165010, joined=True)
                                      .with_suffix('').with_suffix('.json'))
        request = netplay.parse_request('CONTINUE|0|aaaaaaaaaaaaaaaa|Soak|slot=1|players=3|open=3')
        self.assertEqual((never['players'], never['left_out']), (2, [3]))
        plan = nethost.continue_plan(never, request, True)
        self.assertEqual((plan['players'], plan['open']), (3, (3,)))
        # joined before the save: three players of the save, nobody new, nothing to open (the plain continue)
        self.assertEqual((joined['players'], joined['left_out']), (3, []))
        self.assertEqual(nethost.continue_plan(joined, request, True)['open'], ())


class SavesInDropInGamesTests(unittest.TestCase):
    def test_a_session_with_open_slots_saves(self):
        """The resync's save, a person's Save game and the milestones: on in a session with open slots (they were off,
        so a resync had nothing to restart from), off with a Linux client as before."""
        self.assertEqual(build_play_overlay.milestone_saves(False, [3]), 'on')
        self.assertEqual(build_play_overlay.milestone_saves(False, []), 'on')
        self.assertEqual(build_play_overlay.milestone_saves(True, []), 'off')
        self.assertEqual(build_play_overlay.milestone_saves(True, [3]), 'off')


class HostLoopTests(unittest.TestCase):
    """session.monitor_play with the host's Watch of a drop-in game on the master's relay (fake X4 logs and time)."""

    def run_loop(self, relay_echoes, press=('resync',)):
        from lockstep.launcher import profile, session

        class Proc:
            pid, returncode = 11, None

            def poll(self):
                return self.returncode
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        run_dir, docs = Path(tmp.name) / 'run', Path(tmp.name) / 'docs'
        run_dir.mkdir()
        drop_in_save(run_dir / 'saves', 'c1-t162259', 162259)
        pid = profile.PROFILES[0]
        (docs / str(pid)).mkdir(parents=True)
        log = docs / str(pid) / 'x4ls-c1.log'
        log.write_text('', encoding='utf-8')
        info, told = host_info()
        clock, said, steps = Clock(), [], [0]

        def write(text):
            with log.open('a', encoding='utf-8') as f:
                f.write(text)

        def tell(word):   # the master's relay: the word comes back in this PC's client's NGSYNC (a new master)
            info['tell'](word)
            if relay_echoes:
                write(f'[X4LAN] RESYNC_WORD slot=1 word={word} at=165100\n')
                if word.startswith('2'):
                    write(f'[X4LAN] RESYNC_END_SEEN slot=1 where={word[2:] or "-"} at=165200\n'
                          '[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=resync reason=0 tick=165200\n')
            return True
        shown = []
        watch = rejoin.Watch('host', run_dir, 0, said.append, tell=tell, where=info['where'], show=shown.append,
                             own_relay=False, clock=clock, echo=info['echo'])

        def sleep(_):
            steps[0] += 1
            if steps[0] > 120:
                raise AssertionError(f'monitor_play never returned: {said}')
            if steps[0] == 2:
                write('[X4LAN] SYNCVIEW_OUT first=165010 compared=165018 mismatches=9 diverged=true\n')
            if steps[0] == 4:
                if press[0] == 'resync':
                    watch.request(True)
                else:
                    watch.restart(press[1])
            if steps[0] == 8 and press[0] == 'resync':   # the probe's resync save, every client at one tick
                drop_in_save(run_dir / 'saves' / 'player', 'desync-t165150', 165150)
            if steps[0] == 60:   # a session that goes on (nothing restarted): its player quits
                write('[X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=quit reason=0 tick=166000\n')
            clock.now += 1
        keep = session.time.sleep, profile.documents
        session.time.sleep, profile.documents = sleep, (lambda: docs)
        try:
            o = session.Options(clients=1, overlay=Path(tmp.name), tick_hz=30, play=True, close_when_over=True)
            o.rejoin, o.client_hook = watch, watch.client_line
            result = session.monitor_play(o, run_dir, None, [(1, pid, Proc())], said.append)
        finally:
            session.time.sleep, profile.documents = keep
        return result, told, said, shown, info

    def test_out_of_sync_the_hosts_resync_saves_ends_and_continues_with_the_slot_open(self):
        result, told, said, shown, info = self.run_loop(relay_echoes=True)
        self.assertEqual(result['ended'], 'restart after a desync', said)
        self.assertEqual(told[0], '1')
        self.assertTrue(told[1].startswith('2'), told)
        self.assertEqual(result['rejoin']['tick'], 165150)
        self.assertFalse(any('not restarted yet' in line for line in said), said)
        text = rejoin.next_round(result, info)
        save = savedgames.entry(Path(result['rejoin']['save']).with_suffix('').with_suffix('.json'))
        self.assertEqual(text, f"CONTINUE|0|{save['id']}|Soak|slot=1|players=3|open=3")
        plan = nethost.continue_plan(save, netplay.parse_request(text), True)
        self.assertEqual((plan['players'], plan['open']), (3, (3,)))   # the continued round: slot 3 open again

    def test_the_hosts_restart_minus_one_in_such_a_game(self):
        result, told, said, _, info = self.run_loop(relay_echoes=True, press=('restart', 1))
        self.assertEqual(result['ended'], 'restart after a desync', said)
        self.assertTrue(told and told[0].startswith('2'), told)       # /restart: no save step, the end word
        self.assertEqual(Path(result['rejoin']['save']).name, 'c1-t162259.xml.gz')
        self.assertTrue(rejoin.next_round(result, info).endswith('|players=3|open=3'))

    def test_a_server_that_drops_the_word_is_said_once_and_the_game_goes_on(self):
        """A master before 11 Dec: it takes the host's word and its drop-in relay never passes it on. Nobody ends;
        this PC does not end alone either. The page says once what happened and what the host CAN do."""
        result, told, said, shown, _ = self.run_loop(relay_echoes=False)
        self.assertNotEqual(result.get('ended'), 'restart after a desync', said)
        self.assertNotIn('rejoin', result)
        self.assertEqual(told[-1], '0')                               # called off for the relay
        failed = [s['text'] for s in shown if s.get('phase') == 'failed']
        self.assertTrue(failed, shown)
        self.assertIn("the server's relay cannot restart a game with drop-in slots yet", failed[-1])
        self.assertIn('Continue from', failed[-1])
        self.assertIn('desync-t165150', failed[-1])
        for s in shown:
            self.assertNotIn('Press Resync', s.get('text', ''), s)
            self.assertNotIn('not restarted yet', s.get('text', ''), s)


if __name__ == '__main__':
    unittest.main()
