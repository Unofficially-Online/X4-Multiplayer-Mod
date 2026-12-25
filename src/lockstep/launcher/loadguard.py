"""A resync's round whose X4 does not load (25 Dec, a player: "resyncing is starting to cause our games to not load").
The launcher's watch over a round (session.monitor_play) had no limit for it: it went on telling the relay that this
player lives, the others waited for minutes, and the X4 stood there until its player closed it by hand.

Two cases, told apart by X4's own log, and a slow PC is neither:
  'never'  X4 has not begun its load NEVER_S after the common second and has written nothing for QUIET_S, or it has not
           begun it LATEST_S after that second, whatever it writes. The launcher starts it again into the same round by
           itself (netlobby.start_over), once a round, never twice.
  'hangs'  X4 began its load and has written nothing for HANG_S. Nothing happens by itself: the window says so and has
           one button, the same way back (progress.load_hangs, asked with progress.load_asked).
A row that comes by the clock alone says nothing of either (CLOCK_ROW): an X4 that stands in the start menu writes one
every 60.0 s, so it was never quiet for QUIET_S and nothing started it again (25 Dec, a game over 4 minutes and a half).
Everything is counted on this PC alone; the other players' X4 are not touched."""
import re
import time

NEVER_S = 60     # from the common second; measured 25 Dec over 113 resync rounds: a load begins 14 to 32 s after it
QUIET_S = 60     # and X4 wrote nothing for this long: one that still writes is slow, not stuck
LATEST_S = 180   # and no load by then is none, whatever X4 writes: more than five times the slowest of those rounds
HANG_S = 300     # inside the load X4 writes nothing for this long
TEST_HOLD_ENV = 'X4LS_TEST_LOAD_NEVER'   # a test only: '1' = the kept X4 is not told its load second (netlobby.inplace_prepare)

FIRST_PASS = re.compile(r"Loading saved game '[^']*', first pass")
SECOND_PASS = re.compile(r"Loading saved game '[^']*', second pass")
# the multiplayer's own row once a minute (extension's syncview, STATUS_S) and the lines X4 draws around every row
CLOCK_ROW = re.compile(r'\bSYNCVIEW_STATUS\b|={20,}\s*$|^\s*$')
GATE_TICK = re.compile(r'NATIVE_GATE [A-Z_]+ .*?\btick=\d')

NEVER_TEXT = 'X4 did not start loading. It is being started again.'
ASKED_TEXT = 'X4 stopped while loading. It is being started again.'


class Guard:
    """One round's watch over this PC's X4, from the common second `due` (by this PC's clock) to the game's first step.
    line(): every row of its log. poll(): 'never', 'asked' (the player pressed the button) or None."""

    def __init__(self, due, log=print, clock=time.time, hangs=None, asked=None):
        self.due, self.log, self.clock = float(due), log, clock
        self.hangs, self.asked = hangs, asked        # the window: hangs(True / False) shows it, asked() reads its button
        self.last = clock()
        self.phase = 'waits'                         # 'first' (the save's first pass), 'second', 'plays'
        self.shown = False

    def line(self, line):
        if CLOCK_ROW.search(line):
            return
        self.last = self.clock()
        if self.phase == 'plays':
            return
        if FIRST_PASS.search(line):
            self.phase = 'first'
        elif SECOND_PASS.search(line):
            self.phase = 'second'
        elif self.phase == 'second' and GATE_TICK.search(line):
            self.phase = 'plays'
        if self.shown:                               # it writes again: slow, not stuck
            self.show(False)

    def show(self, on):
        self.shown = on
        if on:
            self.log(f'load guard: X4 has written nothing for {HANG_S} s in its load: the window offers to start it again')
        else:
            self.log('load guard: X4 writes again: it still loads')
        if self.hangs is not None:
            self.hangs(on)

    def poll(self):
        if self.phase == 'plays':
            return None
        now = self.clock()
        quiet = now - self.last
        if self.phase == 'waits':
            if now - self.due >= NEVER_S and (quiet >= QUIET_S or now - self.due >= LATEST_S):
                self.log(f'load guard: X4 has not begun its load {int(now - self.due)} s after the common second and has '
                         f'written nothing for {int(quiet)} s')
                return 'never'
            return None
        if quiet >= HANG_S and not self.shown:
            self.show(True)
        if self.shown and self.asked is not None and self.asked():
            self.log('load guard: the player asks for X4 to be started again')
            return 'asked'
        return None
