"""The hold check after a Resync (19 Dec; the owner: "resyncing needs to work even then"): the first HOLD_STEPS steps of a
resync's next round are watched on every player's launcher. Equal through them: one plain line, "Resync held". A real split
inside them (the split rule's 'apart'; a split it calls healed is no failure): the host's page says so at once with what
to do next, the other players' pages say the host decides. Nothing here changes the game; it only reads the rows the
launcher already reads (the X4 log's gate rows with a step, the sync view's split rows, the relay's or master's desync).

States: 'watching' -> 'checking' (a split seen, the verdict not yet) -> 'held' | 'split' | 'alone' (no other
player is in the round: nothing was compared, so nothing held). A healed split goes back to 'watching'. A split that is
still not judged CHECK_MAX_STEPS after it counts as a split (the split rule's own limit)."""
import re
import threading
import time

HOLD_STEPS = 600          # about 20 s at 30 Hz
CHECK_MAX_STEPS = 600     # rejoin.CHECK_MAX_S: about 600 steps
GATE_TICK = re.compile(r'NATIVE_GATE [A-Z_]+ .*?\btick=(\d{1,18})\b')   # 20 digits: a gate that ends before its first step (no step)
READER_EVERY_S = 1.0

TEXT = {
    'held': 'Resync held: the game is in sync again.',
    'alone': 'The game goes on: no other player is in it to compare it with.',
    'split_host': ('The Resync did not hold: out of sync again at step {tick}. Press Resync once more. If that does not '
                   'hold either: every player closes X4 Online and starts it again, then the host continues the last save.'),
    'split_other': 'Out of sync again after the Resync (step {tick}): the host decides what to do.',
}


def nobody_else(start):
    """True when this PC starts the round with no other player in it (netplay.SessionStart: every other slot is empty)."""
    empty = {int(k) for name in ('stand_in', 'open_slots', 'gone_at_start') for k in getattr(start, name, ()) or ()}
    return not set(range(1, int(start.clients) + 1)) - empty - {int(start.slot)}


class Hold:
    """One resync round's watch. say(state, text) is called once for 'held' or 'split'; log(line) for the launcher log."""

    def __init__(self, host, round_no, say, log=print, tick_reader=None, clock=time.monotonic, alone=False):
        self.host, self.round_no, self.say, self.log, self.alone = bool(host), int(round_no or 0), say, log, bool(alone)
        self.tick_reader, self.clock = tick_reader, clock
        self.state, self.step, self.split_tick = 'watching', 0, None
        self.read_at = None
        self.lock = threading.Lock()

    def done(self):
        return self.state in ('held', 'split', 'alone')

    def line(self, line):
        """A line of this PC's X4 log: a gate row's step moves the watch on."""
        if self.done() or 'tick=' not in line or 'NATIVE_GATE' not in line:
            return
        found = GATE_TICK.search(line)
        if found:
            self.at_step(int(found.group(1)))

    def poll(self):
        """The relay's step (the host's own relay), at most once a second."""
        if self.done() or not callable(self.tick_reader):
            return
        now = self.clock()
        if self.read_at is not None and now - self.read_at < READER_EVERY_S:
            return
        self.read_at = now
        try:
            tick = int(self.tick_reader())
        except (OSError, ValueError, TypeError):
            return
        if tick > 0:
            self.at_step(tick)

    def at_step(self, tick):
        with self.lock:
            if self.done() or tick <= self.step:
                return
            self.step = tick
            if self.state == 'checking' and tick - self.split_tick >= CHECK_MAX_STEPS:
                verdict = 'split'
            elif self.state == 'watching' and tick >= HOLD_STEPS:
                verdict = 'held'
            else:
                return
        self.end(verdict)

    def desync(self, tick):
        """A split seen at step tick (the sync view, this PC's relay or the master's): judged by the split rule next."""
        with self.lock:
            if self.done() or self.state == 'checking':
                return
            if tick is not None and int(tick) > HOLD_STEPS and self.step >= HOLD_STEPS:
                verdict = 'held'   # after the watched steps: held; the desync is the next one, said as any other
            else:
                self.state, self.split_tick = 'checking', int(tick or self.step or 0)
                self.log(f'resync hold: round {self.round_no}: a split at step {self.split_tick}: checking')
                return
        self.end(verdict)

    def verdict(self, kind, start=None):
        """The split rule's word (SYNCVIEW_SPLIT): 'apart' = the split; 'healed' = back to watching."""
        with self.lock:
            if self.done():
                return
            if kind == 'healed':
                if self.state == 'checking':
                    self.state = 'watching'
                    self.log(f'resync hold: round {self.round_no}: the split at step {self.split_tick} healed')
                return
            if kind != 'apart':
                if self.state == 'watching' and start is not None:
                    self.state, self.split_tick = 'checking', int(start)
                return
            if start is not None and int(start) > HOLD_STEPS and self.state == 'watching':
                verdict = 'held'
            else:
                self.split_tick = int(start) if start is not None else (self.split_tick or self.step)
                verdict = 'split'
        self.end(verdict)

    def end(self, verdict):
        if verdict == 'held' and self.alone:
            verdict = 'alone'
        with self.lock:
            if self.done():
                return
            self.state = verdict
        if verdict == 'alone':
            text = TEXT['alone']
            self.log(f'resync hold: round {self.round_no}: nothing compared, this PC plays alone ({self.step} steps)')
        elif verdict == 'held':
            text = TEXT['held']
            self.log(f'resync hold: round {self.round_no}: held ({self.step} steps equal)')
        else:
            text = TEXT['split_host' if self.host else 'split_other'].format(tick=self.split_tick)
            self.log(f'resync hold: round {self.round_no}: did not hold (split at step {self.split_tick})')
        self.say(verdict, text)

    def fields(self):
        return {'state': self.state, 'round': self.round_no, 'step': self.step,
                **({'tick': self.split_tick} if self.split_tick is not None else {})}
