"""Busy is not gone (stall-1, 9 Dec jb1): the launcher says NGALIVE to the relay while its X4 lives (session.Alive).

The gate answers the relay's pings on X4's main thread, so a long step (the host's 22.7 s cold read at step 2 in jb1) is
silence at the relay; the launcher's own thread and socket keep saying the X4 process lives, and stop when it exits, its
gate stops or its crash note names a crash. No game: a local UDP socket stands in for the relay.
"""
from pathlib import Path
import socket
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT/'src'))
sys.path.insert(0, str(ROOT/'tools/dev'))
sys.path.insert(0, str(ROOT/'tests'))
from lockstep.launcher import profile, session  # noqa: E402
import native_gate_adaptive as adaptive  # noqa: E402

TOKEN = 'ab'*16


class Relay:
    """A UDP socket on 127.0.0.1 that collects what reaches it."""

    def __enter__(self):
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.sock.bind(('127.0.0.1', 0))
        self.sock.settimeout(0.05)
        self.port = self.sock.getsockname()[1]
        return self

    def __exit__(self, *exc):
        self.sock.close()

    def take(self, wait=0.3):
        got, end = [], time.monotonic()+wait
        while time.monotonic() < end:
            try:
                got.append(self.sock.recvfrom(256)[0].decode())
            except socket.timeout:
                if got:
                    break
        return got


class AliveTests(unittest.TestCase):
    def test_the_word_names_each_slot_while_its_x4_lives(self):
        live = {1: True, 3: True}
        with Relay() as relay:
            alive = session.Alive('127.0.0.1', relay.port, TOKEN, {1: 2, 3: 3}, lambda k: live[k])
            alive.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            try:
                alive.beat()
                self.assertEqual(sorted(relay.take()), [f'NGALIVE|5|{TOKEN}|2|1', f'NGALIVE|5|{TOKEN}|3|1'])
                live[3] = False                       # X4 exited, its gate stopped or its session ended
                alive.beat()
                self.assertEqual(relay.take(), [f'NGALIVE|5|{TOKEN}|2|1'])
            finally:
                alive.sock.close()

    def test_a_crash_in_the_crash_note_ends_the_word_a_step_hang_does_not(self):
        with Relay() as relay, tempfile.TemporaryDirectory() as tmp:
            note = Path(tmp)/'x4lan-crash.txt'
            note.write_bytes(b'[X4LAN] NATIVE_GATE CRASH code=0xc0000005 (an earlier game of this profile)\r\n')
            alive = session.Alive('127.0.0.1', relay.port, TOKEN, {1: 1}, lambda k: True, notes={1: note})
            alive.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
            try:
                alive.beat()
                self.assertEqual(len(relay.take()), 1)                    # the older line says nothing of this game
                with note.open('ab') as f:                                 # the step watch: busy, not gone
                    f.write(b'[X4LAN] NATIVE_GATE STEP_HANG tick=2 ms=16235 sample=4 where=loop\r\n'
                            b'[X4LAN] NATIVE_GATE CRASH_FIRST_CHANCE code=0xc0000005\r\n[X4LAN] NATIVE_GATE CRASH co')
                alive.beat()
                self.assertEqual(len(relay.take()), 1)                    # a half-written line is read again later
                with note.open('ab') as f:
                    f.write(b'de=0xc0000005 rva=0x12ae89b\r\n')
                alive.beat()
                self.assertEqual(relay.take(wait=0.15), [])
                self.assertEqual(alive.crashed, {1})
            finally:
                alive.sock.close()

    def test_its_own_thread_keeps_the_word_while_the_caller_is_held(self):
        with Relay() as relay:
            alive = session.Alive('127.0.0.1', relay.port, TOKEN, {1: 1}, lambda k: True, every=0.05).start()
            try:
                time.sleep(0.4)                   # the caller (or X4's main thread) does nothing meanwhile
                self.assertGreaterEqual(len(relay.take(wait=0.2)), 3)
            finally:
                alive.stop()
            relay.take(wait=0.1)
            self.assertEqual(relay.take(wait=0.2), [])                    # stopped: no more
            self.assertFalse(alive.thread.is_alive())

    def test_alive_for_follows_the_play_options_and_the_switch(self):
        class Proc:
            returncode = None

            def poll(self):
                return self.returncode
        with Relay() as relay, tempfile.TemporaryDirectory() as tmp:
            keep = profile.documents
            profile.documents = lambda: Path(tmp)
            try:
                proc = Proc()
                clients = [(4, profile.PROFILES[0], proc)]
                o = session.Options(clients=2, overlay=Path(tmp), play=True)
                self.assertIsNone(session.alive_for(o, clients, {}, {}, {}, environ={}))   # nothing set
                o.alive_to = ('127.0.0.1', relay.port, TOKEN, {4: 2})
                self.assertIsNone(session.alive_for(o, clients, {}, {}, {}, environ={'X4LS_ALIVE': '0'}))
                stopped, ended, exited = {}, {}, {}
                alive = session.alive_for(o, clients, stopped, ended, exited, environ={})
                try:
                    self.assertEqual(alive.slots, {4: 2})
                    self.assertIn(f'NGALIVE|5|{TOKEN}|2|1', relay.take())
                    self.assertTrue(alive.live(4))
                    for state, value in ((stopped, 91), (ended, 'stop'), (exited, 0)):
                        state[4] = value
                        self.assertFalse(alive.live(4), state)
                        del state[4]
                    proc.returncode = -1
                    self.assertFalse(alive.live(4))
                finally:
                    alive.stop()
            finally:
                profile.documents = keep

    def test_monitor_play_says_it_while_its_client_plays_and_stops_with_it(self):
        class Proc:
            pid, returncode = 11, None

            def poll(self):
                return self.returncode
        with Relay() as relay, tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp)/'run', Path(tmp)/'docs'
            run_dir.mkdir()
            (docs/str(profile.PROFILES[0])).mkdir(parents=True)
            proc = Proc()
            log = docs/str(profile.PROFILES[0])/'x4ls-c3.log'
            log.write_text('')
            made, seen = [], []
            real = session.alive_for

            def alive_for(*a, **k):
                made.append(real(*a, **k))
                return made[-1]
            script = [
                lambda: seen.append(('playing', made[0].live(3), relay.take())),
                lambda: log.write_text('[X4LAN] NATIVE_GATE STOP tick=120 reason=91 restored=1\n'),
                lambda: seen.append(('stopped', made[0].live(3))),
                lambda: setattr(proc, 'returncode', 0),
            ]

            def sleep(_):
                self.assertTrue(script, 'monitor_play ran past the end')
                script.pop(0)()
            keep = session.time.sleep, profile.documents, session.alive_for
            session.time.sleep, profile.documents, session.alive_for = sleep, (lambda: docs), alive_for
            try:
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True,
                                    alive_to=('127.0.0.1', relay.port, TOKEN, {3: 2}))
                session.monitor_play(o, run_dir, None, [(3, profile.PROFILES[0], proc)], lambda text: None)
            finally:
                session.time.sleep, profile.documents, session.alive_for = keep
            self.assertEqual(seen[0][:2], ('playing', True))
            self.assertIn(f'NGALIVE|5|{TOKEN}|2|1', seen[0][2])
            self.assertEqual(seen[1], ('stopped', False))           # its gate stopped: no word (and its NGLEAVE drops it)
            self.assertFalse(made[0].thread.is_alive())             # over with the session

    def test_an_x4_gone_without_a_stop_row_is_said_gone_once(self):
        """18 Dec (ch1b): an X4 ended from outside (End task, taskkill, a crash) sent no NGLEAVE; monitor_play sees its
        exit with no stop row and no session end and says NGALIVE with 0 (three datagrams, once): the relay drops the slot
        at once. An X4 whose gate stopped first says nothing more (its own NGLEAVE did it)."""
        class Proc:
            pid, returncode = 11, None

            def poll(self):
                return self.returncode
        for stop_first in (False, True):
            with Relay() as relay, tempfile.TemporaryDirectory() as tmp:
                run_dir, docs = Path(tmp)/'run', Path(tmp)/'docs'
                run_dir.mkdir()
                (docs/str(profile.PROFILES[0])).mkdir(parents=True)
                proc = Proc()
                log = docs/str(profile.PROFILES[0])/'x4ls-c3.log'
                log.write_text('')
                lines = []
                script = [lambda: relay.take()]
                if stop_first:
                    script.append(lambda: log.write_text('[X4LAN] NATIVE_GATE STOP tick=120 reason=6 restored=1\n'))
                script += [lambda: setattr(proc, 'returncode', 1), lambda: None, lambda: None]

                def sleep(_):
                    self.assertTrue(script, 'monitor_play ran past the end')
                    script.pop(0)()
                keep = session.time.sleep, profile.documents
                session.time.sleep, profile.documents = sleep, (lambda: docs)
                try:
                    o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True,
                                        alive_to=('127.0.0.1', relay.port, TOKEN, {3: 2}))
                    session.monitor_play(o, run_dir, None, [(3, profile.PROFILES[0], proc)], lines.append)
                finally:
                    session.time.sleep, profile.documents = keep
                said = [x for x in relay.take() if x.endswith('|0')]
                self.assertEqual(said, [] if stop_first else [f'NGALIVE|5|{TOKEN}|2|0']*3, stop_first)
                self.assertEqual(any('told the relay its X4 is gone' in x for x in lines), not stop_first)
        alive = session.Alive('127.0.0.1', 9, TOKEN, {3: 2}, lambda k: True)
        self.assertFalse(alive.gone(3))                              # not started: no socket
        alive.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        try:
            self.assertFalse(alive.gone(4))                          # no such client
            self.assertTrue(alive.gone(3, pause=0))
            self.assertFalse(alive.gone(3, pause=0))                 # once
        finally:
            alive.sock.close()

    def test_the_relay_and_the_launcher_agree_on_the_beat(self):
        """The relay calls a slot gone ALIVE_QUIET_S after its last word: several beats, so a lost datagram or two is no
        exit, and less than the stall drop's bound, so a crashed game is dropped after that bound as before."""
        self.assertGreaterEqual(adaptive.ALIVE_QUIET_S, 4*session.ALIVE_EVERY_S)
        self.assertLess(adaptive.ALIVE_QUIET_S, session.PLAY_STALL_DROP_S)
        import test_native_gate_adaptive as sim
        self.assertEqual(sim.ALIVE_EVERY_S, session.ALIVE_EVERY_S)   # the simulated launchers beat as the real one

    def test_the_busy_notice_is_said_in_plain_words(self):
        line = ('NATIVE_GATE BUSY slot=1 tick=2 waited_ms=15002 why=busy drop_after_s=120 at=2026-12-10T02:00:27.200Z')
        self.assertTrue(session.PLAY_NOTICE.match(line))
        self.assertEqual(session.BUSY_NOTICE.search(line).groups(), ('1', '120'))
        self.assertNotIn(session.BUSY_DEAF, line)
        deaf = line.replace('why=busy', 'why=deaf')
        self.assertTrue(session.PLAY_NOTICE.match(deaf) and session.BUSY_NOTICE.search(deaf) and session.BUSY_DEAF in deaf)

    def test_pre_arm_refusal_tells_relay_gone_immediately(self):
        """22 Dec: when a peer errors before NATIVE_GATE ARMED (e.g. pins_ui_trade:288080 at tick 0),
        its gate never connected to the relay and sends no NGLEAVE; monitor_play must send NGALIVE|...|0 immediately
        so other players do not hang on the 200 s load timeout."""
        line = ('[=ERROR=] 655.24 [X4LAN] NATIVE_GATE ERROR '
                './extensions/x4_lan_lab/ui/native_gate_probe.lua:10403: ui trade refused: pins_ui_trade:288080')
        m = session.PROBE_REFUSED.search(line)
        self.assertIsNotNone(m)
        self.assertEqual(m.group(1), 'ui trade refused: pins_ui_trade:288080')
        self.refused_before_the_load(line, 'ui trade refused: pins_ui_trade:288080')

    def test_a_refusal_of_the_runtime_ids_after_the_armed_row_is_told_too(self):
        """24 Dec, game c1igate-3-01: the runtime IDs are asked right before the load, after NATIVE_GATE ARMED. The
        launcher took that X4 for an armed one: no word, nothing told, the others waited for it."""
        why = 'runtime ids refused mode=off base=0 stage=again_foreign_used head_before=1729730'
        armed = '[=ERROR=] 40.45 [X4LAN] NATIVE_GATE ARMED slot=p2 hash_scope=battle wire=3 clients=2\n'
        self.refused_before_the_load(armed + '[=ERROR=] 40.48 [X4LAN] NATIVE_GATE ERROR ./extensions/x4_lan_lab/ui/'
                                     'native_gate_probe.lua:13705: ' + why, why)

        # At a player's (ended_waits: the ended page waits for its player) such a round ends by itself only where the
        # launcher then starts X4 again into the same round (refused_ends); else, and for any other refusal, the page waits.
        both = armed + '[=ERROR=] 40.48 [X4LAN] NATIVE_GATE ERROR ./extensions/x4_lan_lab/ui/native_gate_probe.lua:13705: '
        other = 'ui trade refused: pins_ui_trade:288080'
        for text, ends, closed, waits in ((why, True, None, True), (why, False, 0, True), (other, True, 0, True),
                                          (why, True, None, False), (why, False, 0, False)):   # last two: started by the page
            with self.subTest(text=text, ends=ends, waits=waits):
                self.refused_before_the_load(both.replace(armed, armed if text == why else '') + text, text, closed=closed,
                                             close_when_over=waits, ended_waits=waits, refused_ends=ends)

        # closed by its player at that moment: nobody starts it again, so the others hear it at once
        self.refused_before_the_load(both + why, why, at_once=True, refused_ends=True, ended_waits=True, close_when_over=True)

    def refused_before_the_load(self, line, why, closed=0, at_once=False, **options):
        """monitor_play over X4's rows: the refusal and the session's end. closed: the X4's exit code when the round
        ends (None: it still runs, the round ended without its player); at_once: X4 is closed as it refuses."""
        class Proc:
            pid, returncode = 12, None

            def poll(self):
                return self.returncode

        with Relay() as relay, tempfile.TemporaryDirectory() as tmp:
            run_dir, docs = Path(tmp)/'run', Path(tmp)/'docs'
            run_dir.mkdir()
            (docs/str(profile.PROFILES[0])).mkdir(parents=True)
            proc = Proc()
            log = docs/str(profile.PROFILES[0])/'x4ls-c1.log'
            log.write_text('')
            lines, mid_gone = [], []
            script = [
                lambda: relay.take(),
                lambda: (setattr(proc, 'returncode', 0 if at_once else None),
                         log.write_text(line + '\n[=ERROR=] 655.24 [X4LAN] NATIVE_GATE SESSION_ENDED slot=p1 cause=error reason=0 tick=0 text=...\n')),
                lambda: mid_gone.extend(x for x in relay.take() if x.endswith('|0')),
                lambda: setattr(proc, 'returncode', 0),
                lambda: None,
            ]
            if closed is None:   # over at the look that read the rows
                script[2:] = []

            def sleep(_):
                self.assertTrue(script, 'monitor_play ran past the end')
                script.pop(0)()

            keep = session.time.sleep, profile.documents
            session.time.sleep, profile.documents = sleep, (lambda: docs)
            try:
                o = session.Options(clients=2, overlay=Path(tmp), tick_hz=30, play=True,
                                    alive_to=('127.0.0.1', relay.port, TOKEN, {1: 1}), **options)
                res = session.monitor_play(o, run_dir, None, [(1, profile.PROFILES[0], proc)], lines.append)
            finally:
                session.time.sleep, profile.documents = keep
            self.assertEqual((proc.returncode, res['exited']), (closed, {} if closed is None else {'client1': 0}))
            if closed is None or at_once:
                mid_gone.extend(x for x in relay.take() if x.endswith('|0'))
            self.assertEqual(res['refused_why'], {'client1': why})
            comes = bool(options.get('refused_ends')) and session.IDS_REFUSED in why   # its X4 starts again: not gone
            # Sent BEFORE X4 even exited (while proc.returncode was still None)
            self.assertEqual(mid_gone, [] if comes and not at_once else [f'NGALIVE|5|{TOKEN}|1|0'] * 3)
            self.assertEqual(any('will not wait for the load timeout' in x for x in lines), not comes)
            self.assertEqual(any('wait for it at the load' in x for x in lines), comes)


if __name__ == '__main__':
    unittest.main()
