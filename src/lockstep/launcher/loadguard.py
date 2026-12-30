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
from pathlib import Path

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
OWN_TEXT = 'X4 had another game open. It is being started again for this one.'
OWN_TWICE_TEXT = ("X4 had another game open once more, so this game could not begin. To play it, host or join it again and leave "
                  "X4's own Continue, Load and New Game alone until it has loaded.")
SAVE_QUIET_S, SAVE_LONGEST_S = 3, 90
# X4's own words for a save it does not take, one line an extension, in the load's first pass; then it goes back to its start menu
REFUSED_ROW = re.compile(r"\bSavegame requires extension '([A-Za-z0-9_.\-]{1,80})'")
MENU_ROW = re.compile(r'\bEntering startmenu\b')
REFUSED_TELL_S = 3       # the round is held this long behind that menu: the others hear why before the slot goes
REFUSED_LATEST_S = 30    # and this long at most behind the words, when no row says that the menu came
OWN_ROW = re.compile(r'\bNATIVE_GATE OWN_GAME\b')   # (native_gate_probe.lua X4LAN_OWN_GAME)


def let_save_finish(folder, log=print, clock=time.monotonic, sleep=time.sleep):
    """Before an X4 with a game of the player's own is closed: a save it is writing there gets done first. A save is at rest
    when no file of `folder` changed for SAVE_QUIET_S; SAVE_LONGEST_S at most."""
    def look():
        try:
            return {path.name: (path.stat().st_size, path.stat().st_mtime_ns) for path in Path(folder).iterdir() if path.is_file()}
        except OSError:   # none there, or one renamed in this moment: looked at again
            return None
    began = since = clock()
    before = look()
    while clock() - since < SAVE_QUIET_S:
        if clock() - began >= SAVE_LONGEST_S:
            log(f'load guard: the save folder did not come to rest in {SAVE_LONGEST_S} s: X4 is closed all the same')
            return
        sleep(0.25)
        now = look()
        if now != before:
            before, since = now, clock()
    if clock() - began > SAVE_QUIET_S + 1:
        log(f'load guard: X4 finished a save of its own first ({clock() - began:.0f} s)')


class OwnGame:
    """Every round's: the player loaded or began a game in X4's start menu while the page still made this one, and the session
    cannot begin in there. poll(): 'own_game' then, else what `guard` says (a Guard, or None).
    And a save X4 does not take, as it runs without an extension the save names (29 Dec: X4 stood in its start menu, the
    others waited for 290 s, nobody was told): refused(names) once X4 has named them all, a row each; poll() 'refused' once
    X4 is back in its menu."""
    def __init__(self, guard=None, refused=None, clock=time.monotonic):
        self.guard, self.seen = guard, False
        self.refused, self.clock = refused, clock
        self.lacks, self.since, self.menu = (), None, None   # the extensions; when X4 named the last one; when its menu came
        self.told = ()                                       # the ones refused() has heard

    def refusal(self, line):
        found = REFUSED_ROW.search(line)
        if found and found.group(1) not in self.lacks:
            self.lacks, self.since = tuple(sorted({*self.lacks, found.group(1)})), self.clock()
        elif self.lacks and SECOND_PASS.search(line):   # it loads all the same
            self.lacks, self.since, self.menu = (), None, None
        else:
            if self.lacks and self.menu is None and MENU_ROW.search(line):
                self.menu = self.clock()
                self.tell()
            return
        if not self.lacks:
            self.tell()

    def tell(self):
        if self.told != self.lacks:
            self.told = self.lacks
            if self.refused is not None:
                self.refused(self.lacks)

    def line(self, line):
        self.seen = self.seen or OWN_ROW.search(line) is not None
        self.refusal(line)
        if self.guard is not None:
            self.guard.line(line)

    def poll(self):
        if self.seen:
            return 'own_game'
        if self.lacks:
            now = self.clock()
            if now - self.since >= 1:   # no row of the menu's: they are all named by now
                self.tell()
            back = self.menu is not None and now - self.menu >= REFUSED_TELL_S
            return 'refused' if back or now - self.since >= REFUSED_LATEST_S else None
        return self.guard.poll() if self.guard is not None else None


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
