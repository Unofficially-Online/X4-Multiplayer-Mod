"""How much this PC's line carries up to the game's relay, measured while X4 loads.

1 Jan 2027: a player behind a slow line worked out 50 of 152 sectors for everybody, and the others stood still for 48 of 60
seconds. Since then who carries less than ENOUGH_KBIT up works out their own surroundings and nothing else
(src/native/rust/engine/perf/sector_owner/slow_lines.rs: why, and how every PC comes to the same). That needs a number for this
PC's line before the round's first sector is dealt out, and this is where it comes from:

- relayask.Asker asks the game's own relay while X4 loads, from its own socket, and runs measure() once it has an answer. Nothing
  new at the relay: every one since 0.29.8 answers. One that does not gives no number.
- A try: three small questions for the trip at rest, then questions of QUESTION bytes as fast as STAGES says. As soon as an answer
  is LATE_S later than at rest the line is full, and no more are sent. What it carries is what was answered, over the time from
  the stage's first question to its last answer without the trip. (Not over the time between the first and the last ANSWER: a
  relay that stood still sends them all at once, and a slow line would look like a good one.)
- The best of up to TRIES counts: a relay or a PC that was busy for a moment makes a line look slower, never faster.
- Only while X4 loads: the relay's answer says whether it has X4's reports, and with the first one the test ends. Who joins a
  running game does not test, and neither does the host, wherever the relay runs: their PC counts as good. In a game whose sectors
  are not shared nobody tests, for nobody asks for the number.
- Never more than MOST_BYTES in all, tries included: docs/PRIVACY.md says about 1 MB, and the owner said yes to that. A good line
  sends 0.65 MB once, a slow one 0.1 to 0.6 in its tries. No try begins that could not run long enough to say something.

The number goes into the page's state (line_kbit), from there by
the game's script into the library, and with the players' own messages to every PC of the game (docs/PRIVACY.md)."""
import collections
import os

from . import hostswitches

QUESTION = 1024      # bytes: the longest a relay reads (native_gate_relay.STATE_MAX)
SMALL = 96
HEADERS = 28         # bytes UDP and IP put around each: they take the line as well
STAGES = ((2000, 0.3), (6500, 0.7))      # kbit/s, for so many seconds: the first finds a very slow line before it is flooded
MOST_BYTES = 1_000_000                   # all that goes up for it in a round, every try and the heads included
LEFT_S = 0.3                             # a last stage that ends for want of bytes says nothing when it ran shorter than this
LATE_S = 0.15
TICK_S = 0.004
ANSWER_S = 1.5       # a question at rest is waited for no longer
QUIET_S = 0.5        # behind the last question: what has not come after such a silence is lost
TRIES = 3
PAUSE_S = 1.0        # between two tries
APART_S = 1.0        # place n begins n-1 times this later: two players behind one line, and the relay, have one test at a time
ENOUGH_KBIT = 5000   # slow_lines.rs LEAST: a line that carries this needs no second try
VARIABLE = 'X4MP_LINE_KBIT'   # a test's, or a player's own word: then nothing is measured
MOST_KBIT = 10**9

Result = collections.namedtuple('Result', 'kbit tries sent trip_ms')   # kbit None: no number

_last = None         # this launcher's last number: a round whose test comes to nothing plays with it


class GameBegins(Exception):
    """The relay has X4's reports: from here on nothing of ours goes beside them."""


class Stage:
    """Questions at one rate, and what came back."""

    def __init__(self, wire, rate, seconds, trip, most):
        self.wire, self.rate, self.seconds, self.trip = wire, rate, seconds, trip
        self.most = most   # questions, by the bytes that are left
        self.out, self.asked, self.answered, self.late, self.ran = {}, 0, 0, False, 0.0
        self.first = self.last = wire.clock()

    def take(self, until):
        for number, when, heard in self.wire.come(until):
            if heard:
                raise GameBegins
            went = self.out.pop(number, None)
            if went is not None:
                self.answered, self.last = self.answered + 1, when
                self.late = self.late or when - went > self.trip + LATE_S

    def run(self, stop):
        each = (QUESTION + HEADERS) * 8 / 1000 / self.rate   # seconds
        while not self.late and self.wire.clock() - self.first < self.seconds and self.asked < self.most and not stop():
            while self.asked * each <= self.wire.clock() - self.first and self.asked < self.most:
                went = self.wire.clock()
                self.out[self.wire.ask(QUESTION)] = went
                self.asked += 1
            self.take(self.wire.clock() + TICK_S)
        self.ran = self.wire.clock() - self.first
        # All of it comes back before more goes out: over a long way the first late answer is here when the first stage is over,
        # and the next one on top of it would take a very slow line half a minute.
        quiet = self.wire.clock() + self.trip + QUIET_S
        while self.out and self.wire.clock() < quiet and not stop():
            before = self.answered
            self.take(quiet)
            if self.answered > before:
                quiet = self.wire.clock() + QUIET_S

    def kbit(self):
        """None: nothing came back, or too little went for the line to show its end."""
        if not self.late and self.ran < min(self.seconds, LEFT_S):
            return None
        seconds = self.last - self.first - self.trip
        return round(self.answered * (QUESTION + HEADERS) * 8 / 1000 / max(seconds, 0.05)) if self.answered else None


def at_rest(wire, stop):
    """The trip there and back in seconds, the best of three small questions; None: no answer."""
    best = None
    for _ in range(3):
        went = wire.clock()
        number, until = wire.ask(SMALL), went + ANSWER_S
        while number is not None and wire.clock() < until and not stop():
            for other, when, heard in wire.come(until):
                if heard:
                    raise GameBegins
                if other == number:
                    best, number = when - went if best is None else min(best, when - went), None
    return best


def enough_left(sent):
    """Another try could still say something: its first stage, and LEFT_S of the last one."""
    (slow, seconds), (fast, _) = STAGES
    return MOST_BYTES - sent >= (slow * seconds + fast * LEFT_S) * 1000 / 8 + 3 * (SMALL + HEADERS)


def measure(wire, stop=lambda: False, tries=TRIES):
    """The best of up to `tries`. wire: ask(bytes) sends a question and gives its number, come(until) gives [(number, when,
    whether the relay has X4's reports)], at once when something came; clock()."""
    best, trip, sent, number = None, None, 0, 0
    try:
        while number < tries and not stop() and (best or 0) < ENOUGH_KBIT and enough_left(sent):
            if number:
                until = wire.clock() + PAUSE_S
                while wire.clock() < until and not stop():
                    wire.come(until)
            number += 1
            trip, sent = at_rest(wire, stop), sent + 3 * (SMALL + HEADERS)
            if trip is None:
                break
            for rate, seconds in STAGES:
                stage = Stage(wire, rate, seconds, trip, (MOST_BYTES - sent) // (QUESTION + HEADERS))
                try:
                    stage.run(stop)
                finally:
                    sent += stage.asked * (QUESTION + HEADERS)
                if stage.late or rate == STAGES[-1][0]:
                    kbit = None if stop() else stage.kbit()
                    best = max(best or 0, kbit) if kbit else best
                    break
    except GameBegins:
        pass
    return Result(best and max(1, best), number, sent, None if trip is None else round(1000 * trip))


def row(result):
    """The log's: numbers only."""
    said = 'no number' if result.kbit is None else f'{result.kbit} kbit/s up'
    trip = 'no answer at rest' if result.trip_ms is None else f'{result.trip_ms} ms at rest'
    return (f'this line to the relay: {said} ({result.tries} tries, {round(result.sent / 1000)} KB sent, {trip})'
            + (': too little for sectors nobody is near' if result.kbit is not None and result.kbit < ENOUGH_KBIT else ''))


def own(environ=None):
    """The number somebody has set for this PC's line; None: nobody has."""
    text = ((os.environ if environ is None else environ).get(VARIABLE) or '').strip()
    return min(int(text), MOST_KBIT) if text.isascii() and text.isdigit() else None


def is_asked(environ=None):
    """The library asks for the number in the game about to start: its sectors are shared (the page's Dynamic Sector Loading, or what
    the host has), and the host has not turned the rule off."""
    plays = hostswitches.values(environ)
    return plays.get('X4MP_SECTOR_OWNER', '0') != '0' and plays.get('X4MP_SLOW_LINES') != '0'


def begins(play, stick, is_host, late=False):
    """A round begins: play.line_hook hears what its test comes to, and stick(line_kbit=...) has this PC's number for the page's
    state from now on. is_host: this PC hosts the game and counts as good, wherever its relay runs; late: this PC joins a game that
    runs, and nothing is sent beside that."""
    play.line_hook = None
    mine = own()
    if mine is not None or is_host or not is_asked():
        stick(line_kbit=mine)
        return
    stick(line_kbit=_last)
    if late:
        return

    def heard(kbit):
        global _last
        _last = kbit
        stick(line_kbit=kbit)
    play.line_hook = heard
