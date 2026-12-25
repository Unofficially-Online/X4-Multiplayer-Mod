"""The launcher's own progress window (docs/NETPLAY.md "Progress window"): what the launcher does while no X4 window
can say it. On by default (X4MP_PROGRESS=0 turns it off).

The restart after a desync (rejoin.py) closes every player's X4 for a minute or more and brings it back into the
continued game: about four minutes in which X4 says nothing. A first hosted game, a join and "Continue a game" have the
same kind of wait (a session prepared, X4 started again). This module follows those waits step by step from events the
launcher already has and writes what a player should see to a small JSON file; progresswin.py (its own process, so it
lives on while X4 and the launcher's rounds come and go) draws it: a window of its own, on top, in the middle of the
screen X4 was on, that never takes the keyboard, shrinks to a banner at the top while X4's own window is up, and closes
by itself once the game runs.

Every step comes from a real event: the restart's phases (rejoin.Watch: saving, the session ended), the launcher's next
round, the continued session's own log lines (save read, missions, players placed, ships back), X4 started and its menu
up (LobbyGame), the page's phases (preparing, joining, hosting, waiting, loading: the flow's state, with the players'
rows and the load second), the X4 log's load rows ("Loading saved game ... first pass", "second pass"), the relay's
STALL rows (who still loads) and the first game steps (a gate row at tick >= IN_GAME_TICK, or the relay's tick). The
time inside a step is filled in from measured restarts (EXPECTED_S): the bar never runs on a timer alone and never moves
back; a step that takes longer than measured says so (SLOW) instead of sitting at 99 %. The expected times grow with the
save's size and the players, and this PC's own last load of the session replaces them (Feed.learn); once this PC's load
is done the load step says whom everyone waits for, with a counter, and fills only as the others' loads finish (the
relay's STALL / STALL_END rows, every player's board): never near the end while another PC still loads (14 Dec).

Measured (0.26.4, two PCs): a live restart on 9 Dec, host, 51 MB save, direct: saved 10 s, X4 closed and the
next round 22 s, continued session 47 s, X4 up and the game open 32 s, players back 39 s, load until the game ran 108 s
(4 min 19 s from the desync); rm1 on 8 Dec, host, 42 MB, the master's relay: 8 s, 5 s, 41 s, 28 s, 27 s; its joiner:
saved 8 s, closed 3 s, the host's game open 74 s later, joined 9 s, X4 up 18 s, then the load.
"""
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import threading
import time

SWITCH = 'X4MP_PROGRESS'   # '0': no progress window
VERSION = 1
TICK_S = 1.0               # the file is written this often while a wait is shown (the bar moves inside a step)
IN_GAME_TICK = 45          # a gate row at this game step or later: every player's inputs arrived, the game runs
LATE_TICK = 300            # ... even when the load's rows were not seen (a log read from later on)
FAILED_KEEP_S = 900        # the window shows a failure this long at most (the player can close it at once)
KEEP_UNTIL_CLOSED = 0      # keep_s: X4 Online's own start (the icon) ended short of X4: shown until the player closes it

RESYNC_PAGE_LINE = re.compile(r'Resync: (.+) \(\d+ s since the Resync\)\.$')   # resyncline.line's form
TITLE_RESTART = 'The game went out of sync. It has been saved and is restarting for everyone.'
SUB_RESTART = 'X4 closes and comes back by itself, straight into the game where you were. There is nothing to click.'

# step: (label, measured seconds, the line when it takes longer than that)
STEPS = {
    # X4 Online's own start (the X4 Online icon: helper.pyw --play, then x4ls lobby): measured 9 Dec on the owner's PC,
    # the lobby's first line to X4's menu 28 s (X4 pid 2 s after the lobby's start, its menu 26 s later)
    'opening': ('Opening X4 Online', 2, 'Still opening: Windows is slow to start programs right now.'),
    'checking': ('Checking Steam, X4 and the installed files', 6, 'Still checking: Windows is slow to answer right now.'),
    'setup': ("Setting up X4's multiplayer profile", 4, 'Still setting up: the first start after an install takes longer.'),
    'menu': ("X4 opens its main menu", 24, 'X4 is still loading its menu: the first start after an update takes longer.'),
    'saving': ('Saving the game', 10, 'Still saving: X4 saves when a call or a cutscene is over.'),
    'closing': ('Closing X4', 15, 'X4 is still closing.'),
    'preparing': ('Preparing the continued game', 45, 'Still preparing: large saves take longer.'),
    'host_wait': ("Waiting for the host's continued game", 70,
                  "Still waiting for the host's game: the host's PC prepares it and starts X4 again."),
    'joining': ('Joining the game', 15, 'Still joining: the download takes longer on a slow line.'),
    'x4': ('Starting X4', 25, 'X4 is still starting.'),
    'players': ('Waiting for the other players', 35, 'Still waiting for players: the game starts without them after 90 s.'),
    'loading': ('Loading the save', 105, 'Still loading: large saves take longer.'),
    'back': ('Back in the game', 0, ''),
}

# A join into a running game (a drop-in place: a new player of a continued game, or a new game's drop-in slot): what the
# 'loading' step does then, the others playing on meanwhile.
LATE_LOADING = ('The game runs already: it is saved for you, X4 loads that save, catches up with the others and then '
                'gives you your ship. The others play on meanwhile.')

# starts: what the window says up front about X4 starting (its {n}: how often the flow's own step list starts X4, its
# 'x4' steps: when a flow needs fewer starts, its step list changes and so does the text)
KINDS = {
    'restart_host': {'title': TITLE_RESTART, 'sub': SUB_RESTART, 'restart': True,
                     'steps': ('saving', 'closing', 'preparing', 'x4', 'players', 'loading', 'back'),
                     'expected': {'x4': 30}, 'starts': 'X4 closes and opens {n}, straight into the game.'},
    'restart_join': {'title': TITLE_RESTART, 'sub': SUB_RESTART, 'restart': True,
                     'steps': ('saving', 'closing', 'host_wait', 'joining', 'x4', 'players', 'loading', 'back'),
                     'expected': {'closing': 5, 'x4': 20, 'players': 10},
                     'starts': 'X4 closes and opens {n}, straight into the game.'},
    'host': {'title': 'Starting your multiplayer game', 'restart': False,
             'sub': 'X4 Online prepares the game and starts X4 with it by itself.',
             'steps': ('preparing', 'x4', 'players', 'loading', 'back'),
             'labels': {'preparing': 'Preparing the game', 'players': 'Players join, you press Start'},
             'expected': {'preparing': 120, 'x4': 30},
             'starts': 'X4 may close and open {n} more to load the game: that is expected.'},
    'continue': {'title': 'Continuing your saved game', 'restart': False,
                 'sub': 'X4 Online prepares the saved game and starts X4 with it by itself.',
                 'steps': ('preparing', 'x4', 'players', 'loading', 'back'),
                 'labels': {'players': 'Players join, you press Start'}, 'expected': {'x4': 30},
                 'starts': 'X4 may close and open {n} more to load the saved game: that is expected.'},
    'join': {'title': 'Joining the game', 'restart': False,
             'sub': 'X4 Online gets the game from the host and starts X4 with it by itself.',
             'steps': ('joining', 'x4', 'players', 'loading', 'back'),
             'labels': {'players': 'Waiting for the host to start'}, 'expected': {'joining': 30, 'x4': 20, 'players': 30},
             'starts': 'X4 may close and open {n} more to load the game: that is expected.'},
    # the X4 Online icon (helper.pyw --play: the first stage, then x4ls lobby): until X4's menu is up
    'launch': {'title': 'Starting X4 Online', 'restart': False, 'until_menu': True,
               'sub': 'X4 Online gets X4 ready for multiplayer and opens it on the Multiplayer page.',
               'steps': ('opening', 'checking', 'setup', 'x4', 'menu', 'back'),
               'labels': {'back': 'The Multiplayer page'}, 'expected': {'x4': 6},
               'starts': 'X4 starts {n} now.',
               'later': 'When you host, continue or join a game, X4 may close and open {n} more to load it.'},
    # a game is over and its player chose the Multiplayer page again: X4 starts again on the page
    'page': {'title': 'Back to the Multiplayer page', 'restart': False, 'until_menu': True,
             'sub': 'The game is over. X4 Online opens X4 again on its Multiplayer page.',
             'steps': ('setup', 'x4', 'menu', 'back'),
             'labels': {'back': 'The Multiplayer page'}, 'expected': {'x4': 6},
             'starts': 'X4 opens {n} more.'},
}
GAME_KINDS = ('host', 'continue', 'join')   # the waits a launch's 'later' line counts

# step: (what the window waits for, what the player can do) when a step has had no event for STUCK_FACTOR times its
# measured length (at least STUCK_MIN_S): the window never waits without saying so
STUCK_FACTOR = 3.0
STUCK_MIN_S = 60
# an X4 that went silent inside a resync's load (loadguard.Guard, HANG_S): the words and the one button (progresswin)
LOAD_HANGS = {'left': 'X4 does not answer',
              'note': 'X4 has written nothing for 5 minutes while it loads the save: it probably stopped. You can wait, or '
                      'start it again: it then loads the same game. If the others play already, you come back at the '
                      "host's next Resync.",
              'ask': {'label': 'Start X4 again', 'act': 'x4_again'}}
ICON_AGAIN = 'Close this window and click the X4 Online icon again.'
STUCK = {
    'opening': ('X4 Online to start', ICON_AGAIN + ' If it happens again, restart Windows.'),
    'checking': ('the check of Steam and X4', 'Make sure Steam is running and you are signed in, then ' + ICON_AGAIN[0].lower()
                 + ICON_AGAIN[1:]),
    'setup': ("X4's multiplayer profile to be set up", ICON_AGAIN),
    'x4': ('X4 to start', 'Look for an X4 window or a Steam message on the taskbar. If there is none, make sure Steam '
                          'is running and click the X4 Online icon again.'),
    'menu': ("X4's main menu", 'X4 is open but has not reached its menu: look at its window, a message from X4 or Steam '
                               'may be waiting there. If X4 shows nothing, close it and click the X4 Online icon again.'),
    'saving': ('the save', 'Wait a little more: X4 saves when a call or a cutscene is over.'),
    'closing': ('X4 to close', 'If X4 is still open, close it: X4 Online goes on by itself then.'),
    'preparing': ('the game to be prepared', 'If nothing moves for several minutes, close X4 if it is open and start '
                                             'X4 Online again with its icon.'),
    'host_wait': ("the host's game", 'Ask the host whether their X4 came back. If not, the host continues the game '
                                     'again and you join it with its code.'),
    'joining': ('the game from the host', 'Check your internet connection. If nothing moves, close X4 and join again.'),
    'loading': ('the load of the save', 'Large saves take longer. If nothing moves for several minutes, close X4 and '
                                        'start X4 Online again with its icon.'),
}
COUNT_WORDS = {1: 'once', 2: 'twice'}


def count_text(n):
    return COUNT_WORDS.get(n, f'{n} times')


def x4_starts(kind):
    """How often a flow starts X4: its step list's 'x4' steps (the single source of the number the window says)."""
    return KINDS[kind]['steps'].count('x4')


def starts_text(kind):
    """What the window says up front about X4 starting and closing in this flow ('' when it does not start X4)."""
    spec = KINDS[kind]
    lines = []
    n = x4_starts(kind)
    if n and spec.get('starts'):
        lines.append(spec['starts'].format(n=count_text(n)))
    later = max((x4_starts(other) for other in GAME_KINDS), default=0)
    if later and spec.get('later'):
        lines.append(spec['later'].format(n=count_text(later)))
    return ' '.join(lines)

HELP = {
    'restart_host': ('Your game was saved before the restart: nothing is lost.',
                     'Open X4 Online again (Play in Steam, then Multiplayer) and choose "Continue a game": its desync '
                     'save is at the top. The others join it again with the game\'s code.'),
    'restart_join': ('The host\'s game was saved before the restart: nothing is lost.',
                     'Open X4 Online again (Play in Steam, then Multiplayer). Once the host has continued the game '
                     '("Continue a game"), join it again with the game\'s code.'),
    'host': ('Open X4 Online again (Play in Steam, then Multiplayer) and host the game again.',),
    'continue': ('Open X4 Online again (Play in Steam, then Multiplayer) and choose "Continue a game" again.',),
    'join': ('Open X4 Online again (Play in Steam, then Multiplayer) and join the game again.',),
    'launch': ('Make sure Steam is running and you are signed in, then click the X4 Online icon again (on the desktop, '
               'or "X4 Online (play)" in the Start menu).',),
    'page': ('Click the X4 Online icon again (on the desktop, or "X4 Online (play)" in the Start menu): X4 opens on the '
             'Multiplayer page.',),
}

# the continued session's own log lines (netkit.milestone_session and its parts, in this order): the step's real progress
PREPARE_ROWS = (
    (re.compile(r'^continue: '), 0.05, 'Reading the saved game'),
    (re.compile(r'^missions: '), 0.30, "Giving every player's missions back"),
    (re.compile(r'^player references: '), 0.36, 'Sorting out what belongs to which player'),
    (re.compile(r'^one player: '), 0.70, 'Placing every player where they were'),
    (re.compile(r'^slot (\d+): ship '), 0.90, "Giving every player's ship back"),
    (re.compile(r'^continued session '), 1.0, 'The continued game is ready'),
)
LOAD_FIRST = re.compile(r"Loading saved game '[^']*', first pass")
LOAD_SECOND = re.compile(r"Loading saved game '[^']*', second pass")
GATE_TICK = re.compile(r'NATIVE_GATE [A-Z_]+ .*?\btick=(\d{1,18})\b')   # 20 digits: a gate that ends before its first step (no step)
RELAY_TICK = re.compile(r'NATIVE_GATE tick=(\d+) ')
RELAY_STALL = re.compile(r'NATIVE_GATE STALL slot=(\d+) tick=(\d+)')
RELAY_LOAD = re.compile(r'NATIVE_GATE (STALL|STALL_END|DROP) slot=(\d+) tick=(\d+)')   # who the load waits for
LOOKING_FOR_HOST = re.compile(r'waiting for the host|looking up', re.I)
HOSTS_SAVE = re.compile(r"waiting for the host's save", re.I)


def enabled(environ=None):
    environ = os.environ if environ is None else environ
    return str(environ.get(SWITCH, '1')).strip() != '0'


def duration_text(seconds):
    seconds = max(0, int(round(seconds)))
    if seconds < 60:
        return f'{seconds} s'
    return f'{seconds // 60} min {seconds % 60:02d} s'


def left_text(seconds):
    """The time left as a player reads it: rough, never negative, never a promise to the second."""
    if seconds <= 10:
        return 'Almost there'
    if seconds < 90:
        return f'About {max(10, int(round(seconds / 10.0)) * 10)} seconds left'
    minutes = round(seconds / 30.0) / 2.0
    whole = int(minutes)
    text = f'{whole}' if minutes == whole else f'{whole}½'
    return f'About {text} minute{"" if minutes <= 1 else "s"} left'


COUNTDOWN_S = 3   # the last seconds before the common load are counted 3, 2, 1 (the page's too); before them no number


def countdown_detail(left):
    """The loading step's line before the common load (9 Dec: no "in 28 s"): 'Starting the game...', then 3, 2, 1."""
    seconds = math.ceil(left)
    if seconds > COUNTDOWN_S:
        return 'Starting the game: every player loads the save together.'
    return f'{max(1, seconds)}'


TIME_CAP = 0.9   # time alone fills a step this far at most (its own events fill the rest)
STEP_CAPS = {'loading': 0.42}   # the load: time fills it up to X4's first pass only (its rows fill the rest)

# The load step's own places (14 Dec, load99-1: three players, 72 MB, one PC 3 minutes late: the bar sat at 93-96 % and
# said "Almost there" while half the wait was still ahead). This PC's load (X4's passes) fills it up to OWN_LOADED;
# the rest is the other players' loads, a share per player whose load the relay or the host saw finish; time alone
# never fills it past the next real event, and nothing but every player loaded takes it past ALL_LOADED.
FIRST_PASS = (0.45, 0.62)    # (floor, cap) from X4's first pass
SECOND_PASS = (0.66, 0.76)   # ... from its second pass
OWN_LOADED = 0.80
ALL_LOADED = 0.95
SETTLE_S = 1.0               # the relay writes the STALL rows of several late players together: then they count

# Expected times grow with what is known at the start (EXPECTED_S were measured on 42-51 MB saves with two players):
# the save's size (the load and a joiner's download), every player past two (the load waits for the slowest PC), and
# this PC's own earlier loads of the same session (LEARNED_FILE: the next load of the same save takes the last one's
# measured times, scaled by the size if it changed).
MEASURED_MB = 47.0
SIZE_STEPS = ('loading', 'joining')
SIZE_RANGE = (0.5, 4.0)
PLAYER_SHARE = 0.15
LEARNED_STEPS = ('preparing', 'host_wait', 'joining', 'loading')
LEARNED_MAX_AGE_S = 12 * 3600
SAVE_MB_ROWS = (re.compile(r'^continue: .*, (\d+(?:\.\d+)?) MB$'),           # the host's continued game
                re.compile(r'unpacked to (\d+) bytes'))                         # a joiner's download of the host's save


def clock_text(seconds):
    """m:ss: the time a wait for the other players shows (a counter: a sign of life)."""
    seconds = max(0, int(seconds))
    return f'{seconds // 60}:{seconds % 60:02d}'


def save_mb(text):
    """The save's size in MB from a launcher log row (SAVE_MB_ROWS), else None."""
    for i, row in enumerate(SAVE_MB_ROWS):
        found = row.search(text)
        if found:
            value = float(found.group(1))
            return value if i == 0 else value / 1e6
    return None


def within(elapsed, expected):
    """A step's progress from its time: 80 % at its measured length, then slowly towards 100 % (the caller caps it
    below the step's next real event: TIME_CAP, or the cap of the step's sub-stage)."""
    if expected <= 0:
        return 1.0
    if elapsed <= expected:
        return 0.8 * elapsed / expected
    over = (elapsed - expected) / expected
    return 0.8 + 0.2 * (1.0 - 1.0 / (1.0 + over))


class Tracker:
    """One wait's steps (KINDS[kind]), entered only forwards, with each step's real progress (floor) and detail; the
    snapshot is what the window draws. clock: time.time (tests pass their own)."""

    def __init__(self, kind, clock=time.time, names=None, players=0, own_slot=0, started=None, learned=None, save_mb=None):
        if kind not in KINDS:
            raise ValueError(f'unknown progress kind {kind!r}')
        self.learned = dict(learned or {})   # step -> {'s', 'mb', 'players'}: this PC's last load of the session
        self.save_mb = float(save_mb) if save_mb else None
        self.player_count = int(players or 0)
        self.stalled = set()       # the load: players the relay waits for (STALL rows) or the board says still load
        self.loaded = set()        # ... players whose load finished (STALL_END rows, the board)
        self.stall_seen = False    # a STALL row of the load came: the slots it does not name are loaded
        self.own_loaded_at = None  # this PC's load finished (the relay or the host's board said so)
        self.stall_last = 0.0
        self.stall_first = None    # the load's first STALL row: this PC's own load was done (if the rows name others)
        self.kind = kind
        self.spec = KINDS[kind]
        self.clock = clock
        self.order = self.spec['steps']
        self.started = clock() if started is None else min(float(started), clock())   # a wait an earlier process began
        self.current = 0
        self.entered = {self.order[0]: self.started}
        self.last_event = self.started   # the last real progress (a step entered, a step's own event): stuck()
        self.floors = {}
        self.caps = {}        # step -> how far time may fill it now (the next real event's place)
        self.load_marks = set()   # the load's moments said in the launcher's log once each (Feed.load_mark)
        self.details = {}
        self.best = 0.0
        self.state = 'active'
        self.failure = None
        self.hangs = False    # this PC's X4 went silent inside its load (Feed.load_hangs)
        self.ended_at = None
        self.names = {int(k): str(v) for k, v in (names or {}).items() if str(k).isdigit() and v}
        self.own_slot = int(own_slot or 0)
        self.players = {}   # slot -> 'you' (this PC) | 'away' | 'back' | 'waiting' | 'loading' | 'in'
        self.host_slot = None
        for slot in range(1, int(players or 0) + 1):
            self.players[slot] = 'you' if slot == self.own_slot else 'away'   # restarting too, until the lobby's rows

    # ---- steps ----
    @property
    def step(self):
        return self.order[self.current]

    def has(self, step):
        return step in self.order

    def index(self, step):
        return self.order.index(step) if step in self.order else -1

    def expected(self, step):
        """The step's expected seconds: this PC's own last load of the session when it measured the step (scaled by
        the save's size when that changed), else the measured restarts' time grown by the save's size and the players."""
        seen = self.learned.get(step)
        if isinstance(seen, dict) and isinstance(seen.get('s'), (int, float)) and seen['s'] > 0:
            value = float(seen['s'])
            if self.save_mb and seen.get('mb'):
                value *= self.save_mb / float(seen['mb'])
            if step == 'loading' and seen.get('players') and self.players_now() > int(seen['players']):
                value *= self.player_factor() / self.player_factor(int(seen['players']))
            return max(1.0, value)
        base = self.spec.get('expected', {}).get(step, STEPS[step][1])
        if step in SIZE_STEPS and self.save_mb:
            base *= max(SIZE_RANGE[0], min(SIZE_RANGE[1], self.save_mb / MEASURED_MB))
        if step == 'loading':
            base *= self.player_factor()
        return base

    def players_now(self):
        return max(self.player_count, len(self.players), len(self.stalled | self.loaded | {self.own_slot} - {0}))

    def player_factor(self, players=None):
        players = self.players_now() if players is None else players
        return 1.0 + PLAYER_SHARE * max(0, players - 2)

    def measured(self):
        """{step: {'s', 'mb', 'players'}} of this wait's steps that ran (entered and left), for the next load."""
        out = {}
        for i, step in enumerate(self.order[:-1]):
            nxt = self.order[i + 1]
            if step in LEARNED_STEPS and step in self.entered and nxt in self.entered:
                seconds = self.entered[nxt] - self.entered[step]
                if seconds >= 1.0:
                    out[step] = {'s': round(seconds, 1), 'mb': self.save_mb, 'players': self.players_now()}
        return out

    def label(self, step):
        return self.spec.get('labels', {}).get(step, STEPS[step][0])

    def enter(self, step, detail=None):
        """The wait reached `step` (the steps before it are done; an earlier one is never entered again)."""
        i = self.index(step)
        if self.state != 'active' or i < 0:
            return False
        if i > self.current:
            now = self.clock()
            for skipped in self.order[self.current + 1:i + 1]:
                self.entered.setdefault(skipped, now)
            self.current = i
            self.last_event = now
            if step == 'back':
                self.state = 'done'
                self.ended_at = now
                for slot in self.players:
                    self.players[slot] = 'in'
        if detail:
            self.details[step] = detail
        return i == self.current

    def floor(self, step, done, detail=None, cap=None):
        """Real progress inside a step (a fraction its own events say; cap: how far time may fill it until the next
        one); the step is entered first."""
        if self.index(step) < self.current:
            return
        self.enter(step)
        if step == self.step:
            value = max(0.0, min(1.0, float(done)))
            if value > self.floors.get(step, 0.0):
                self.last_event = self.clock()
            self.floors[step] = max(self.floors.get(step, 0.0), value)
            if cap is not None:
                self.caps[step] = max(self.floors[step], min(1.0, float(cap)))
            if detail:
                self.details[step] = detail

    def detail(self, step, text):
        if self.index(step) >= self.current and text:
            self.details[step] = text

    def fail(self, lines, title=None, help=None, tone=None, choose=False, retry=True):
        """The wait ends here with why (lines) and what the player can do (help: the kind's HELP by default). tone
        'info': not a failure, a word for the player (the window draws it calmly). choose: the window offers "Choose
        the X4 folder" (X4 was not found). retry False: no "Try again" (it would only say the same)."""
        if self.state != 'active':
            return
        lines = [str(line) for line in lines if line and str(line).strip() and str(line).strip() != 'Cancel to go back.']
        self.state = 'failed'
        self.ended_at = self.clock()
        label = self.label(self.step)
        self.failure = {'title': title or f'It stopped at: {label[:1].lower() + label[1:]}.',
                        'lines': lines[:4], 'help': list(HELP.get(self.kind, ()) if help is None else help)}
        if tone:
            self.failure['tone'] = tone
        if choose:
            self.failure['choose'] = True
        if not retry:
            self.failure['retry'] = False

    def close(self):
        if self.state == 'active':
            self.state = 'closed'
            self.ended_at = self.clock()

    # ---- players ----
    def player(self, slot, state):
        if isinstance(slot, int) and 1 <= slot <= 16:
            self.players[slot] = 'you' if slot == self.own_slot and state != 'in' else state

    def rows(self, rows, players_max=0):
        """The page's player rows ({slot, ready, host}): who is here (back) and who is not yet."""
        present = {row['slot'] for row in rows or () if isinstance(row, dict) and isinstance(row.get('slot'), int)}
        for slot in range(1, max(int(players_max or 0), max(present, default=0), max(self.players, default=0)) + 1):
            if self.players.get(slot) in ('loading', 'in'):
                continue
            self.players[slot] = 'you' if slot == self.own_slot else ('back' if slot in present else 'waiting')
        for row in rows or ():
            if isinstance(row, dict) and row.get('host') and isinstance(row.get('slot'), int):
                self.host_slot = row['slot']

    # ---- the load: who has finished it ----
    def stall(self, slot):
        """The relay waits at the load's first step for `slot` (its STALL row; several late players: a row each)."""
        self.stall_seen = True
        self.stall_last = self.clock()
        self.stall_first = self.stall_first or self.stall_last
        self.stalled.add(slot)
        self.loaded.discard(slot)
        if slot != self.own_slot:
            self.players[slot] = 'loading'
        self.load_moved()

    def stall_end(self, slot):
        """The relay has `slot`'s first step (its STALL_END row): that player's load is done."""
        self.stalled.discard(slot)
        self.loaded.add(slot)
        if slot != self.own_slot:
            self.players[slot] = 'loaded'
        self.load_moved()

    def drop(self, slot):
        """The relay went on without `slot` (its DROP row at the load)."""
        self.stalled.discard(slot)
        if slot != self.own_slot:
            self.players[slot] = 'dropped'
        self.load_moved()

    def board(self, rows):
        """Every player's load as the board shows it (loadview.view rows): the others' loads once this PC's is done."""
        mine = [row for row in rows or () if isinstance(row, dict) and row.get('you')]
        if not mine or mine[0].get('state') != 'ready':
            return
        changed = self.own_slot not in self.loaded
        self.loaded.add(self.own_slot)
        for row in rows:
            slot = row.get('slot') if isinstance(row, dict) else None
            if not isinstance(slot, int) or isinstance(slot, bool) or slot == self.own_slot:
                continue
            if row.get('state') == 'ready':
                changed |= slot not in self.loaded
                self.stalled.discard(slot)
                self.loaded.add(slot)
                self.players[slot] = 'loaded'
            elif slot not in self.loaded and self.players.get(slot) != 'dropped':
                changed |= slot not in self.stalled
                self.stalled.add(slot)
                self.players[slot] = 'loading'
        if changed:
            self.load_moved()

    def own_loaded(self, now=None):
        """This PC's load is done: the host's board or the relay said so (STALL rows naming only others, once their batch
        is written: SETTLE_S; several late players get a row each, one after the other)."""
        now = self.clock() if now is None else now
        if not self.own_slot or self.own_slot in self.stalled:
            return False
        return self.own_slot in self.loaded or (self.stall_seen and now - self.stall_last >= SETTLE_S)

    def still_loading(self):
        """The other players whose load has not finished."""
        return sorted(slot for slot in self.stalled if slot != self.own_slot)

    def load_moved(self):
        self.last_event = self.clock()

    def load_place(self, now=None):
        """The load step's place from who has finished (None until this PC's load is done): OWN_LOADED, then a share per
        other player done up to ALL_LOADED; time alone adds nothing there (the next real event is another player's)."""
        now = self.clock() if now is None else now
        if self.state != 'active' or self.step != 'loading' or not self.own_loaded(now):
            return None
        if self.own_loaded_at is None:
            self.own_loaded_at = self.stall_first if self.stall_first and self.own_slot not in self.loaded else now
        others = [slot for slot in set(self.players) | self.stalled | self.loaded if slot != self.own_slot]
        share = 1.0 - len(self.still_loading()) / float(len(others)) if others else 1.0
        return OWN_LOADED + (ALL_LOADED - OWN_LOADED) * share

    def name(self, slot):
        own = slot == self.own_slot
        name = self.names.get(slot)
        host = slot == self.host_slot and not own
        text = f'Player {slot}' + (f' ({name})' if name else '')
        if own:
            text = f'You (player {slot}' + (f', {name})' if name else ')')
        return text + (', host' if host else '')

    # ---- what the window draws ----
    def fraction(self, now=None):
        now = self.clock() if now is None else now
        if self.state == 'done':
            return 1.0
        weights = [self.expected(step) for step in self.order]
        total = float(sum(weights)) or 1.0
        before = sum(weights[:self.current])
        step = self.step
        elapsed = now - self.entered.get(step, now)
        cap = self.caps.get(step, STEP_CAPS.get(step, TIME_CAP))
        inside = min(0.99, max(self.floors.get(step, 0.0), min(cap, within(elapsed, weights[self.current]))))
        place = self.load_place(now)
        if place is not None:
            inside = min(0.99, max(inside, place))
        self.best = max(self.best, min(0.995, (before + weights[self.current] * inside) / total))
        return self.best

    def left_s(self, now=None):
        now = self.clock() if now is None else now
        step = self.step
        expected = self.expected(step)
        elapsed = now - self.entered.get(step, now)
        floor = self.floors.get(step, 0.0)
        here = max(expected - elapsed, expected * (1.0 - floor) * 0.5 if floor else 0.0, 0.0)
        if elapsed > expected:
            here = max(here, min(30.0, 0.15 * expected))
        later = self.order[self.current + 1:]
        if self.until_x4():   # a first game: the time until X4 is up (then it is the player's turn)
            later = later[:later.index('players')]
        return here + sum(self.expected(s) for s in later)

    def until_x4(self):
        return not self.spec['restart'] and self.has('players') and self.index(self.step) < self.index('players')

    def slow(self, now=None):
        now = self.clock() if now is None else now
        step = self.step
        return self.state == 'active' and now - self.entered.get(step, now) > self.expected(step) * 1.25 + 5

    def stuck(self, now=None):
        """(what the window waits for, what the player can do) once the step has had no event for far longer than
        measured (STUCK_FACTOR), else None. Waiting for players is not stuck (people take their time)."""
        now = self.clock() if now is None else now
        step = self.step
        if self.state != 'active' or step not in STUCK:
            return None
        if step == 'loading' and self.still_loading() and self.own_loaded(now):
            return None   # another player's load: the relay goes on without a PC whose launcher went silent
        since = max(self.entered.get(step, now), self.last_event)
        if now - since > max(STUCK_MIN_S, STUCK_FACTOR * self.expected(step)):
            return STUCK[step]
        return None

    def visible(self):
        """Shown at all: a restart from the moment its session ended (before, X4 still runs the game); any other wait
        from its start (the window steps aside on its own while X4's window is up: hide_when_x4)."""
        if self.state in ('done', 'closed'):
            return False
        if self.spec['restart']:
            return self.current >= self.index('closing') or self.state == 'failed'
        return True

    def load_texts(self, out, now, slow):
        """The load step's words: once this PC's load is done, whom everyone waits for and for how long (a counter, the
        sign of life; 14 Dec: 'Almost there' sat over a 3-minute wait for another PC); before, X4's own load."""
        still = self.still_loading()
        if not self.own_loaded(now):
            if slow:
                names = ', '.join(self.name(slot) for slot in still)
                out['note'] = ('Still loading the save on this PC' + (f' and on {names}' if names else '')
                               + '. Large saves take longer.')
            return
        n = max(self.players_now(), len(still) + 1)
        since = clock_text(now - (self.own_loaded_at if self.own_loaded_at is not None else now))
        if not still:
            dropped = [self.name(slot) for slot, state in sorted(self.players.items()) if state == 'dropped']
            if dropped:
                out['left'] = 'The game starts in a moment'
                out['detail'] = f'The game starts without {", ".join(dropped)}: their load did not finish in time.'
            else:
                out['left'] = 'Everyone is loaded: the game starts in a moment'
                out['detail'] = 'Every player has loaded the save.'
            out['note'] = ''
            return
        names = ', '.join(self.name(slot) for slot in still)
        out['left'] = f'Waiting for {len(still)} of {n} players to finish loading ({since})'
        out['detail'] = f'Your game is loaded. Still loading: {names}.'
        out['note'] = (f'{names} {"is" if len(still) == 1 else "are"} still loading the save. The game starts for '
                       'everyone once every player has loaded it.') if slow else ''

    def snapshot(self, now=None):
        now = self.clock() if now is None else now
        steps = []
        for i, step in enumerate(self.order):
            if self.state == 'failed' and i == self.current:
                state = 'failed'
            elif i < self.current or self.state == 'done':
                state = 'done'
            elif i == self.current:
                state = 'now'
            else:
                state = 'todo'
            steps.append({'id': step, 'label': self.label(step), 'state': state})
        step = self.step
        slow = self.slow(now)
        out = {'kind': self.kind, 'state': self.state, 'title': self.spec['title'], 'sub': self.spec['sub'],
               'restart': self.spec['restart'], 'step': step, 'step_label': self.label(step),
               'detail': self.details.get(step, ''), 'fraction': round(self.fraction(now), 4), 'steps': steps,
               'elapsed': duration_text(now - self.started), 'show': self.visible(),
               'hide_when_x4': not self.spec['restart'] and not self.spec.get('until_menu'),
               'starts': starts_text(self.kind),
               'players': [{'name': self.name(slot), 'state': state, 'you': slot == self.own_slot}
                           for slot, state in sorted(self.players.items())] if len(self.players) > 1 else []}
        if self.state == 'active':
            out['left'] = 'Taking longer than usual' if slow else left_text(self.left_s(now))
            if not slow and self.until_x4() and out['left'] != 'Almost there':
                out['left'] = out['left'].replace(' left', ' until X4 is up')
            out['note'] = STEPS[step][2] if slow else ''
            if slow and step == 'players':
                waiting = [self.name(slot) for slot, state in sorted(self.players.items()) if state == 'waiting']
                if waiting:
                    out['note'] = 'Still waiting for ' + ', '.join(waiting) + ': the game starts without them after 90 s.'
            if step == 'loading':
                self.load_texts(out, now, slow)
            stuck = self.stuck(now)
            if self.hangs and step == 'loading':
                out.update(LOAD_HANGS, stuck=True)
            elif stuck:
                out['left'] = 'This is taking too long'
                out['note'] = f'This is taking too long: X4 Online is waiting for {stuck[0]}. {stuck[1]}'
                out['stuck'] = True
        if self.failure:
            out['failure'] = self.failure
            if self.failure.get('tone') != 'info':
                out['title'] = ('The restart after the desync did not finish on this PC.' if self.spec['restart']
                                else 'X4 Online could not start X4.' if self.kind in ('launch', 'page')
                                else 'This did not work.')
            out['sub'] = ''
            out['starts'] = ''
        return out


class Feed:
    """The launcher's side: one Tracker at a time, fed from every thread (a lock), written to `path` (JSON) once a
    second while a wait is shown, and the window process (progresswin.py) started for it. launch=False: no window
    (tests, the simulation). Every entry point swallows its own errors: the display is never worth a session."""

    # The two paths the window's file holds are kept as text whoever sets them (a Path set after the start made the
    # file unwritable: 9 Dec, "WindowsPath is not JSON serializable", the icon's window said it stopped).
    @property
    def again(self):
        return self._again

    @again.setter
    def again(self, value):
        self._again = str(value) if value else None

    @property
    def log_path(self):
        return self._log_path

    @log_path.setter
    def log_path(self, value):
        self._log_path = str(value) if value else None

    def __init__(self, path, log=print, launch=True, clock=time.time, lane=1, log_path=None, window=None, again=None):
        """log_path: the log a player names for support (the window's Details line). window: the pid of a window an
        earlier process (the icon's first stage) started for this file: it goes on drawing, no second one starts.
        again: the installed X4 Online icon (a .lnk) the window's Try again opens, as a click on the icon."""
        self.path = Path(path)
        self.log = log
        self.launch = launch
        self.clock = clock
        self.lane = lane
        self.log_path = str(log_path) if log_path else None
        self.adopted = int(window) if str(window or '').isdigit() else None
        self.paused = False      # another process writes the file meanwhile (the first stage while the lobby runs)
        self.wait_id = None
        self.handed = None       # the first stage's wait (go_on), taken over by the first request's begin
        self.keep_s = None       # how long a failure stays on screen (FAILED_KEEP_S; the icon's start: until closed)
        self.again = str(again) if again else None
        self.lock = threading.RLock()
        self.tracker = None
        self.info = {}
        self.x4_pid = None
        self.screen = None
        self.arm_at = None
        self.seen_phase = False
        self.proc = None
        self.dismissed = False
        self.launches = 0
        self.stamp = 0
        self.written = None
        self.thread = None
        self.stopped = threading.Event()
        self.learned = None      # step -> {'s', 'mb', 'players', 'at'}: this PC's last loads (learned_path), read once
        self.save_mb = None      # the save's size the last log row said (a later round of the session: the same save)
        self.resync_words = None  # a resync's round: the page's last 'Resync: <words> (...)' line's words (resync_line)
        # (19 Dec) the host's round after a resync waits in a new 'continue' wait (its restart_host wait ended with the
        # round): event('round') marks the next wait as the resync's own, begin() takes the mark (resync_wait)
        self.round_next = False
        self.resync_round = False

    # ---- beginning and ending ----
    def begin(self, kind, info=None):
        with self.lock:
            t = self.tracker
            restart = KINDS[kind]['restart']
            if t is not None and t.state == 'active' and not t.spec.get('until_menu'):   # X4 Online's start gives way
                if t.kind == kind or (t.spec['restart'] and not restart):
                    self.round_next = False
                    return t      # the restart's round asks CONTINUE/JOIN itself: the same wait goes on
                if not restart:
                    return t
            if t is not None and t.state == 'active' and t.kind == kind and t.spec.get('until_menu'):
                return t
            info = info or {}
            self.info = dict(info)
            self.tracker = Tracker(kind, clock=self.clock, names=info.get('names'), players=info.get('players') or 0,
                                   own_slot=info.get('slot') or 0, started=info.get('started'),
                                   learned=self.learned_steps(), save_mb=self.save_mb)
            self.wait_id = str(info.get('wait') or f'{kind}-{os.getpid()}-{int(self.tracker.started * 1000)}')
            if info.get('step'):
                self.tracker.enter(info['step'], info.get('detail'))
            self.arm_at = None
            self.seen_phase = False
            self.resync_words = None
            self.resync_round, self.round_next = self.round_next, False
            self.dismissed = False
            self.launches = 0
            self.screen = self.x4_screen() or self.screen
            self.log(f'progress: {kind} begins (window {"on" if self.launch else "off"})')
            if self.launch:
                try:
                    from . import discord_rpc
                    rpc_phase = ('resyncing' if restart else 'lobby' if kind in ('launch', 'page')
                                 else 'joining' if kind == 'join' else 'preparing')
                    rpc_role = 'join' if kind in ('join', 'restart_join') else 'host'
                    discord_rpc.notify(rpc_phase, role=rpc_role, max_players=info.get('players') or 0)
                except Exception:   # noqa: BLE001 - presence never interrupts the launcher
                    pass
            self.write_now()
            self.start_ticker()
            return self.tracker

    def active(self):
        t = self.tracker
        return t is not None and t.state == 'active'

    def showing(self):
        """The window is up for a wait (steamplay.Notice stands back then)."""
        t = self.tracker
        return bool(t is not None and t.visible() and self.proc is not None and self.proc.poll() is None)

    def end(self, result=None):
        """The launcher's run is over (run returns): an unfinished wait fails with why, or closes when it was only shown
        for a page wait."""
        with self.lock:
            t = self.tracker
            if t is None or t.state != 'active':
                return
            ended = (result or {}).get('ended') if isinstance(result, dict) else None
            error = isinstance(result, dict) and result.get('error')
            if t.spec['restart'] and t.visible():
                t.fail([f'The launcher stopped: {ended}.' if ended else 'The launcher stopped.'])
            elif t.spec.get('until_menu') or error:   # X4 never reached its menu, or the launcher failed: say why
                t.fail([plain_reason(ended) if ended else 'X4 Online stopped before X4 was ready.'])
            else:   # a first game's wait: the player closed X4 or left the page (the page said any failure)
                t.close()
            if self.launch:
                try:
                    from . import discord_rpc
                    discord_rpc.clear()
                except Exception:   # noqa: BLE001
                    pass
            self.write_now()

    # ---- events ----
    def event(self, name, **data):
        with self.lock:
            if name == 'x4_started':
                self.x4_pid = data.get('pid') or self.x4_pid
            if name == 'round':           # the next wait (a new one: the host's 'continue') is a resync's round
                self.round_next = True
            t = self.tracker
            if t is None or t.state != 'active':
                return
            if name == 'round':           # the launcher's next round after a restart
                t.enter('preparing' if t.kind == 'restart_host' else 'host_wait')
            elif name == 'setup':         # the lobby makes X4's game view and its multiplayer profile
                t.enter('setup', data.get('detail') or 'The game view, the profile and your own settings.')
            elif name == 'x4_started' and t.spec.get('until_menu'):
                t.enter('x4', 'X4 is starting: its window comes up in a moment.')
            elif name == 'x4_window' and t.spec.get('until_menu'):
                t.enter('menu', "X4's window is open: it loads its main menu now.")
            elif name == 'x4_menu' and t.spec.get('until_menu'):
                t.enter('back')
            elif name == 'x4_started':
                t.enter('x4', 'X4 is starting with the game.')
            elif name == 'x4_menu':
                if t.step == 'x4':
                    t.floor('x4', 0.7, 'X4 is up: ' + ('opening the game for the others.' if t.kind in ('restart_host', 'host', 'continue')
                                                      else 'joining the game.'))
            elif name == 'x4_closed':
                if t.step == 'closing':
                    t.floor('closing', 0.6, 'X4 closed.')
            elif name == 'in_game':
                t.enter('back')
                self.learn(t)
                if self.launch:
                    try:
                        from . import discord_rpc
                        discord_rpc.notify('playing', connected=t.players_now(), max_players=t.players_max or t.players_now(),
                                           in_sync=True, resyncing=False)
                    except Exception:   # noqa: BLE001
                        pass
            self.write_now()

    def load_hangs(self, on):
        """loadguard.Guard: this PC's X4 went silent inside its load (the window offers to start it again), or it writes
        again. An answer to an earlier offer is no answer to this one."""
        with self.lock:
            answer_file(self.path).unlink(missing_ok=True)
            if self.tracker is not None and self.tracker.state == 'active':
                self.tracker.hangs = bool(on)
                if on:   # it asks for an answer: also when the player closed the window earlier in this wait
                    closed_marker(self.path).unlink(missing_ok=True)
                    self.dismissed = False
                self.write_now()

    def load_asked(self):
        """True once, when the player pressed the window's button for this wait (progresswin.write_answer)."""
        path = answer_file(self.path)
        try:
            wait = path.read_text(encoding='utf-8').strip()
            path.unlink(missing_ok=True)
        except (OSError, ValueError):
            return False
        t = self.tracker
        return t is not None and t.hangs and wait == str(self.wait_id or '')

    def load_again(self, text):
        """X4 starts again into the same round (netlobby.start_over): the load step begins anew, with these words."""
        with self.lock:
            t = self.tracker
            if t is None or t.state != 'active':
                return
            t.hangs = False
            t.load_marks.clear()
            self.arm_at = None
            for kept in (t.floors, t.caps):
                kept.pop('loading', None)
            t.entered['loading'] = t.last_event = t.clock()
            t.detail('loading', text)
            self.write_now()

    def rejoin(self, role, value, info=None):
        """rejoin.Watch's show(): the restart's own phases on this PC."""
        phase = (value or {}).get('phase')
        with self.lock:
            if phase == 'saving':
                info = info if isinstance(info, dict) else {}
                self.begin('restart_host' if role == 'host' else 'restart_join',
                           {'names': info.get('names'), 'players': info.get('players'), 'slot': info.get('slot')})
                self.tracker.detail('saving', 'Every player\'s game is saved at the same step.')
            elif phase == 'restarting':
                if self.tracker is None or not self.tracker.spec['restart'] or self.tracker.state != 'active':
                    self.begin('restart_host' if role == 'host' else 'restart_join', info or {})
                stays = 'stays open' in str((value or {}).get('text') or '')   # a resync in place (rejoin.inplace_words)
                self.tracker.enter('closing', 'The game is saved. The continued game loads in this X4: it stays open.'
                                   if stays else 'The game is saved. X4 closes now and comes back by itself.')
            elif phase in ('failed', 'cancelled') and self.active() and self.tracker.spec['restart']:
                # no restart: the game goes on out of sync in X4, which still runs it: nothing to show over it
                self.tracker.close()
            if self.launch and phase in ('saving', 'restarting'):
                try:
                    from . import discord_rpc
                    discord_rpc.notify('resyncing', role='host' if role == 'host' else 'join',
                                       max_players=(info or {}).get('players') or 0)
                except Exception:   # noqa: BLE001
                    pass
            self.write_now()

    def phase(self, phase, lines, fields):
        """The flow's state (the page's phase, lines and fields), whenever it changed."""
        with self.lock:
            t = self.tracker
            if t is None or t.state != 'active':
                return
            fields = fields or {}
            lines = [str(line) for line in lines or ()]
            if phase == 'error':
                t.fail(lines)
            elif phase == 'idle':
                if self.seen_phase and not t.spec['restart']:
                    t.close()   # cancelled on the page, or back to it
            else:
                self.seen_phase = True
            progress = fields.get('progress') if isinstance(fields.get('progress'), dict) else {}
            what, done = progress.get('what'), progress.get('done')
            first = lines[0] if lines else ''
            if self.resync_wait(t):
                said = RESYNC_PAGE_LINE.match(first)
                if said:
                    self.resync_words = said.group(1)
                    first = lines[1] if len(lines) > 1 else ''   # the step's own words, not the line said above them
            if phase == 'preparing':
                if t.has('preparing') and t.index(t.step) <= t.index('preparing'):
                    if what == 'session' and isinstance(done, (int, float)):
                        t.floor('preparing', done)
                    else:
                        t.enter('preparing')
                    if first.startswith('Starting X4'):
                        t.detail('preparing', 'Starting X4 with the game...')
                    elif first and not t.details.get('preparing'):
                        t.detail('preparing', first)
                elif t.has('joining') and t.index(t.step) <= t.index('joining'):
                    if what in ('download', 'overlay') and isinstance(done, (int, float)):
                        t.floor('joining', (0.15 + 0.6 * done) if what == 'download' else (0.75 + 0.25 * done), first)
                    else:
                        t.enter('joining', first)
            elif phase == 'joining':
                if t.kind == 'restart_join' and HOSTS_SAVE.search(first):
                    # the host's game is open but its save is still being uploaded (netjoin.master_join): said as it is,
                    # in the step the wait is at (the join's first try may have entered 'joining' already)
                    if not t.enter('host_wait', first):
                        t.detail(t.step, first)
                elif t.kind == 'restart_join' and LOOKING_FOR_HOST.search(first):
                    t.enter('host_wait', 'The host\'s PC prepares the continued game and starts X4 again.')
                else:
                    t.enter('joining', first or None)
            elif phase in ('hosting', 'waiting'):
                t.enter('players')
                if not t.own_slot:
                    slot = fields.get('slot')
                    if isinstance(slot, int) and not isinstance(slot, bool):
                        t.own_slot = slot
                    elif phase == 'hosting':
                        hosts = [row.get('slot') for row in fields.get('players') or () if isinstance(row, dict) and row.get('host')]
                        t.own_slot = hosts[0] if hosts and isinstance(hosts[0], int) else 1
                game = fields.get('game') if isinstance(fields.get('game'), dict) else {}
                t.rows(fields.get('players') or (), game.get('players_max') or 0)
                waiting = [t.name(slot) for slot, state in sorted(t.players.items()) if state == 'waiting']
                if t.spec['restart']:
                    t.detail('players', ('Not back yet: ' + ', '.join(waiting) + '.') if waiting else 'Everyone is back.')
                elif t.kind == 'join':
                    t.detail('players', first)
                else:
                    t.detail('players', 'Press Start on X4\'s Multiplayer page when everyone is in.')
            elif phase in ('loading', 'session'):
                if phase == 'loading' or t.index(t.step) < t.index('loading'):
                    t.enter('loading')
                if fields.get('late') is True and not t.details.get('loading'):   # a drop-in join (add-player 3)
                    t.detail('loading', LATE_LOADING)
                load_in = fields.get('load_in')   # the 'session' state has it too until the load (9 Dec)
                if isinstance(load_in, (int, float)) and not isinstance(load_in, bool) and self.arm_at is None:
                    self.arm_at = self.clock() + float(load_in)
            if self.launch:
                try:
                    from . import discord_rpc
                    discord_rpc.on_progress_phase(phase, fields, kind=t.kind)
                except Exception:   # noqa: BLE001
                    pass
            self.write_now()

    def log_line(self, text):
        """The launcher's own log lines: the save's size (the load's expected time), the continued session's parts
        (PREPARE_ROWS)."""
        t = self.tracker
        if t is None or t.state != 'active':
            return
        size = save_mb(text) if ' MB' in text or 'unpacked to' in text else None
        if size:
            with self.lock:
                self.save_mb = t.save_mb = size
            return
        if t.step != 'preparing':
            return
        for row, done, detail in PREPARE_ROWS:
            if row.search(text):
                with self.lock:
                    t.floor('preparing', done, detail)
                    self.write_now()
                return

    def client_line(self, k, line):
        """Every line of this PC's X4 log while a session loads: the load's passes, then the first game steps."""
        t = self.tracker
        if t is None or t.state != 'active' or t.step != 'loading':
            return
        if 'Loading saved game' in line:
            with self.lock:
                if LOAD_FIRST.search(line):
                    self.load_mark(t, 'first', "X4's first pass of the save begins")
                    t.floor('loading', FIRST_PASS[0], 'X4 is loading the save.', cap=FIRST_PASS[1])
                elif LOAD_SECOND.search(line):
                    self.load_mark(t, 'second', "X4's second pass of the save begins")
                    t.floor('loading', SECOND_PASS[0], 'X4 is loading the save: the second pass.', cap=SECOND_PASS[1])
                self.write_now()
            return
        if 'tick=' in line and 'NATIVE_GATE' in line:
            found = GATE_TICK.search(line)
            tick = int(found.group(1)) if found else -1
            if tick >= 0 and 'second' in t.load_marks:
                self.load_mark(t, 'step', f"this X4's first game step row (step {tick}): its load is done")
            if tick >= IN_GAME_TICK and (t.floors.get('loading', 0.0) >= SECOND_PASS[0] or tick >= LATE_TICK):
                self.event('in_game')

    def load_mark(self, t, key, words):
        """One launcher log line per moment of the load (X4's passes, its first step row): the X4 log has no wall clock
        there (its game time starts again at the load), the launcher's log has (11 Dec: the host's 67 s load could not be
        split into X4's parse and the gate's load work)."""
        if key not in t.load_marks:
            t.load_marks.add(key)
            self.log(f'load: {words}')
            from . import rejoin
            rejoin.resync_step(self.log, f'load_{key}', end=key == 'step')

    def relay_line(self, line):
        """This PC's relay (the host of a direct or LAN game): who still loads, and the game's first steps."""
        t = self.tracker
        if t is None or t.state != 'active' or t.step != 'loading':
            return
        load_row = RELAY_LOAD.search(line)
        if load_row and int(load_row.group(3)) == 0:
            with self.lock:
                kind, slot = load_row.group(1), int(load_row.group(2))
                {'STALL': t.stall, 'STALL_END': t.stall_end, 'DROP': t.drop}[kind](slot)
                self.write_now()
            return
        found = RELAY_TICK.match(line)
        if found and int(found.group(1)) >= IN_GAME_TICK:
            self.event('in_game')

    # ---- the countdown to the load (9 Dec: no long number; 3, 2, 1 for the last seconds) ----
    def tick(self):
        t = self.tracker
        if t is not None and t.state == 'active' and t.spec.get('until_menu') and t.step == 'x4' and self.x4_pid \
                and self.window_of(self.x4_pid):
            self.event('x4_window')
        with self.lock:
            t = self.tracker
            if t is not None and t.state == 'active' and t.step == 'loading' and self.arm_at is not None:
                left = self.arm_at - self.clock()
                if left > 0:
                    span = max(1.0, float(t.expected('loading')))
                    t.floor('loading', min(0.25, max(0.0, 0.25 * (1.0 - left / min(span, 30.0)))),
                            countdown_detail(left), cap=0.25)
                elif t.floors.get('loading', 0.0) < 0.45:
                    t.caps['loading'] = max(t.caps.get('loading', 0.0), 0.42)
                    t.detail('loading', 'X4 is loading the save.')
            self.write_now()

    # ---- the file and the window ----
    def snapshot(self):
        t = self.tracker
        if t is None:
            return None
        loads = self.loads(t)
        if loads:
            t.board(loads.get('rows'))   # who still loads, as every player's board says (the joiners' only word of it)
        out = t.snapshot()
        resync = self.resync_line(t)
        if resync:
            out['resync'] = resync
        out.update(v=VERSION, owner=os.getpid(), lane=self.lane, x4_pid=self.x4_pid, screen=self.screen,
                   updated=round(self.clock(), 1), wait=self.wait_id)
        if loads:   # every player's load (loadview): the window stays up as the banner over X4 until the first steps
            out['loads'] = loads
            out['hide_when_x4'] = False
        if self.log_path:
            out['log'] = self.log_path
        if self.again:
            out['again'] = self.again
        if t.state == 'failed' and t.ended_at is not None:
            if self.keep_s is not None:
                out['keep_s'] = self.keep_s
            else:   # X4 Online's own start ended short of X4: nothing else says it, so it stays until read
                out['keep_s'] = KEEP_UNTIL_CLOSED if t.spec.get('until_menu') else FAILED_KEEP_S
        return out

    # ---- this PC's own loads of the session: the next one's expected times ----
    @property
    def learned_path(self):
        return self.path.with_name(self.path.stem + '-learned.json')

    def learned_steps(self):
        """The steps this PC measured on its last loads (read from learned_path once; LEARNED_MAX_AGE_S at most)."""
        if self.learned is None:
            self.learned = {}
            try:
                data = json.loads(self.learned_path.read_text(encoding='utf-8'))
            except (OSError, ValueError):
                data = {}
            if isinstance(data, dict):
                self.learned = {k: v for k, v in data.items() if k in LEARNED_STEPS and isinstance(v, dict)}
                if isinstance(data.get('mb'), (int, float)) and self.save_mb is None:
                    self.save_mb = float(data['mb'])
        now = self.clock()
        return {k: v for k, v in self.learned.items() if now - float(v.get('at') or 0) <= LEARNED_MAX_AGE_S}

    def learn(self, t):
        """A wait reached the game: its steps' measured times are the next load's expectation (in memory and on disk)."""
        measured = t.measured()
        if not measured:
            return
        if self.learned is None:
            self.learned_steps()
        now = round(self.clock(), 1)
        for step, value in measured.items():
            self.learned[step] = dict(value, at=now)
        data = dict(self.learned)
        if t.save_mb:
            data['mb'] = t.save_mb
        try:
            tmp = self.learned_path.with_name(self.learned_path.name + '.new')
            tmp.write_text(json.dumps(data, indent=1) + '\n', encoding='utf-8')
            os.replace(tmp, self.learned_path)
        except OSError:
            pass
        self.log('progress: measured ' + ', '.join(f'{step} {value["s"]:g} s' for step, value in measured.items())
                 + (f' ({t.save_mb:.1f} MB, {t.players_now()} players)' if t.save_mb else ''))

    def resync_wait(self, t):
        """A wait of a resync's round: a restart's, or the host's 'continue' after it (19 Dec: the release pictures; the
        host's restart_host wait ends with its round, the continued game then loads in a new 'continue' wait)."""
        return bool(t.spec['restart'] or (t.kind == 'continue' and self.resync_round))

    def resync_line(self, t):
        """(19 Dec, rh5: the page's resync line never reached the players: in flight they see only this window) the
        page's 'Resync: <words> (<n> s since the Resync).' in the window during a resync's restart, its seconds new at
        every write (TICK_S); its words the page's last ones, else this PC's own phase (resyncline.py). None otherwise."""
        if t.state != 'active' or not self.resync_wait(t):
            return None
        try:
            from . import resyncline
            if t.step == 'loading':
                words = resyncline.LOADING
            else:
                words = self.resync_words or (resyncline.HOST_SAVING if t.kind in ('restart_host', 'continue')
                                              else resyncline.HOST_MAKING)
            return resyncline.line(words)
        except Exception:   # noqa: BLE001 - the display never ends a session
            return None

    def loads(self, t):
        """Every player's load while this wait is at its load (loadview.view: two players or more, until the first steps)."""
        if t.state != 'active' or t.step != 'loading':
            return None
        try:
            from . import loadview
            return loadview.view()
        except Exception:   # noqa: BLE001 - the display never ends a session
            return None

    def write_now(self):
        if self.paused:
            return
        data = self.snapshot()
        if data is None:
            return
        compare = {k: v for k, v in data.items() if k not in ('updated',)}
        if compare == self.written and data['state'] == 'active' and not data['show']:
            return
        self.written = compare
        self.stamp += 1
        data['stamp'] = self.stamp
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            tmp = self.path.with_name(self.path.name + '.new')
            tmp.write_text(json.dumps(data, indent=1) + '\n', encoding='utf-8')
            os.replace(tmp, self.path)
        except OSError:
            return
        if data['show'] and self.launch:
            self.ensure_window()

    def ensure_window(self):
        if self.dismissed:
            return
        if self.closed_by_player():
            self.dismissed = True
            self.log('progress: the player closed the progress window')
            return
        if self.adopted is not None:   # the first stage's window draws this file: no second window
            if self.window_alive(self.adopted):
                return
            self.adopted = None
        if self.proc is not None:
            if self.proc.poll() is None:
                return
            t = self.tracker
            if self.proc.returncode == 0 and t is not None and t.state in ('active', 'failed'):
                self.dismissed = True   # the player closed it: not again for this wait
                self.log('progress: the player closed the progress window')
                return
        if self.launches >= 3:
            return
        self.launches += 1
        try:
            self.proc = start_window(self.path, os.getpid())
            self.log(f'progress: window pid {self.proc.pid}')
        except (OSError, ValueError) as error:
            self.log(f'progress: no window ({type(error).__name__}: {error})')
            self.dismissed = True

    def x4_screen(self):
        if not self.x4_pid or sys.platform != 'win32':
            return None
        try:
            from . import progresswin
            return progresswin.window_monitor(self.x4_pid)
        except Exception:   # noqa: BLE001 - the primary monitor then
            return None

    def closed_by_player(self):
        """The window's x was pressed for this wait (progresswin writes <file>.closed with the wait's id)."""
        try:
            return bool(self.wait_id) and closed_marker(self.path).read_text(encoding='utf-8').strip() == self.wait_id
        except OSError:
            return False

    def window_alive(self, pid):
        if sys.platform != 'win32':
            return False
        try:
            from . import progresswin
            return progresswin.process_alive(pid)
        except Exception:   # noqa: BLE001
            return False

    def window_of(self, pid):
        """X4's own window is up (visible, not minimised): the launch's 'menu' step."""
        if sys.platform != 'win32':
            return False
        try:
            from . import progresswin
            return progresswin.process_window(pid) is not None
        except Exception:   # noqa: BLE001
            return False

    def child_env(self, environ=None):
        """The environment for the launcher this process starts next (x4ls lobby): it writes the same file, adopts the
        window, and goes on with the same wait (its kind, its start time, its id). The caller pauses this feed while the
        child runs (pause/resume)."""
        env = dict(os.environ if environ is None else environ)
        t = self.tracker
        env[ENV_FILE] = str(self.path)
        if self.again:
            env[ENV_AGAIN] = self.again
        if self.proc is not None and self.proc.poll() is None:
            env[ENV_WINDOW] = str(self.proc.pid)
        elif self.adopted:
            env[ENV_WINDOW] = str(self.adopted)
        if t is not None:
            env[ENV_KIND] = t.kind
            env[ENV_T0] = f'{t.started:.3f}'
            env[ENV_WAIT] = self.wait_id or ''
            env[ENV_STEP] = t.step
        return env

    def pause(self):
        with self.lock:
            self.paused = True

    def resume(self):
        """The child is gone: this feed writes the file again (its state as the child left it is read back first, so a
        failure the child showed is kept)."""
        with self.lock:
            self.paused = False
            try:
                left = json.loads(self.path.read_text(encoding='utf-8'))
            except (OSError, ValueError):
                left = None
            return left if isinstance(left, dict) else None

    def start_ticker(self):
        if self.thread is not None and self.thread.is_alive():
            return
        self.thread = threading.Thread(target=self.run, name='progress-ticker', daemon=True)
        self.thread.start()

    def run(self):
        while not self.stopped.wait(TICK_S):
            try:
                t = self.tracker
                if t is None or t.state != 'active':
                    if t is not None and t.state in ('done', 'closed', 'failed'):
                        self.write_now()
                    return
                self.tick()
            except Exception as error:   # noqa: BLE001 - never the launcher's end
                self.log(f'progress: {type(error).__name__}: {error}')
                return


def start_window(path, owner):
    """progresswin.py in its own windowless Python (pythonw beside this one), detached from the launcher's console."""
    script = Path(__file__).with_name('progresswin.py')
    exe = Path(sys.executable)
    windowless = exe.with_name('pythonw.exe')
    python = windowless if windowless.is_file() else exe
    flags = 0x08000000 if sys.platform == 'win32' else 0   # CREATE_NO_WINDOW
    return subprocess.Popen([str(python), str(script), '--file', str(path), '--owner', str(owner)],
                            cwd=str(script.parent), creationflags=flags, stdin=subprocess.DEVNULL,
                            stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL, close_fds=True)


# ---- the module's one feed (netlobby.run_once makes it; every hook is a no-op without it) ----
FEED = None


def feed_for(path, log=print, launch=None, lane=1, log_path=None, environ=None):
    """The launcher's feed (one per process, kept across the rounds of a restart). Started by the X4 Online icon's first
    stage (ENV_FILE set): that file and that window, so one window goes on from the click."""
    global FEED
    environ = os.environ if environ is None else environ
    if environ.get(ENV_FILE):
        path = environ[ENV_FILE]
    if FEED is None or FEED.path != Path(path):
        FEED = Feed(path, log=log, launch=enabled(environ) if launch is None else launch, lane=lane, log_path=log_path,
                    window=environ.get(ENV_WINDOW), again=environ.get(ENV_AGAIN))
    else:
        FEED.log = log
        if log_path:
            FEED.log_path = str(log_path)
    return FEED


def go_on(first='', environ=None):
    """The lobby's start: the wait the first stage began goes on here (its kind, start time and id), at the lobby's
    'setup' step. A first request (host, continue, join: the Steam helper's hand-over) begins its own wait instead
    (request()), from the same start time."""
    environ = os.environ if environ is None else environ
    t = FEED.tracker if FEED is not None else None
    if t is not None and t.state == 'active' and t.spec.get('until_menu') and not first:
        _call('event', 'setup')   # a wait of this process goes on (back to the page after a game)
        return
    kind = environ.get(ENV_KIND)
    if FEED is None or kind not in KINDS:
        return
    info = {'started': _float(environ.get(ENV_T0)), 'wait': environ.get(ENV_WAIT) or None}
    step = environ.get(ENV_STEP)
    for name in (ENV_KIND, ENV_T0, ENV_WAIT, ENV_STEP):   # once: a later round of this launcher is a wait of its own
        environ.pop(name, None)
    if first:
        if step:
            info['step'] = step
        FEED.handed = info
        return
    _call('begin', kind, info)
    _call('event', 'setup')


def _float(text):
    try:
        return float(text)
    except (TypeError, ValueError):
        return None


ENV_FILE = 'X4MP_PROGRESS_FILE'       # the first stage's file (the lobby writes the same one)
ENV_WINDOW = 'X4MP_PROGRESS_WINDOW'   # the first stage's window pid (adopted: no second window)
ENV_KIND = 'X4MP_PROGRESS_KIND'
ENV_T0 = 'X4MP_PROGRESS_T0'           # when the wait began (the click)
ENV_WAIT = 'X4MP_PROGRESS_WAIT'       # the wait's id (a window the player closed stays closed for it)
ENV_STEP = 'X4MP_PROGRESS_STEP'       # the step the first stage had reached (a hand-over's wait goes on from it)
ENV_AGAIN = 'X4MP_PROGRESS_AGAIN'     # the installed X4 Online icon the window's Try again opens


def answer_file(path):
    """Where the window writes that its button was pressed (progresswin.write_answer): the wait it belongs to."""
    return Path(str(path) + '.asked')


def closed_marker(path):
    path = Path(path)
    return path.with_name(path.name + '.closed')


# the launcher's own errors as a player reads them (the first match wins; the log keeps the whole text)
PLAIN = (
    (re.compile(r'Steam is not running|Steam runs as pid \d+ but ActiveProcess|expected exactly one steam\.exe', re.I),
     'Steam is not running, or you are not signed in to Steam.'),
    (re.compile(r'X4 exited \(-?\d+\) before "Entering startmenu"', re.I), 'X4 closed before its main menu came up.'),
    (re.compile(r'no "Entering startmenu" in .* after \d+ s', re.I),
     'X4 did not reach its main menu: a Steam or X4 message may be waiting in a window of its own.'),
    (re.compile(r'lane \d+ is in use|is in use by a running X4', re.I), "An X4 window of X4 Online's is still open."),
    (re.compile(r'X4 Foundations not found in any Steam library|could not find X4: Foundations on this PC', re.I),
     'X4 Online could not find X4: Foundations on this PC. Install it through Steam, or choose the folder where X4 is '
     '(click the X4 Online icon again: its window offers "Choose the X4 folder").'),
    (re.compile(r'X4: Foundations is no longer in the folder chosen', re.I),
     'X4: Foundations is no longer in the folder chosen for X4 Online. Click the X4 Online icon again: its window '
     'offers "Choose the X4 folder".'),
    (re.compile(r'the game ended while this PC was joining it'), 'The game ended while you were joining it. If the host '
     'starts it again, wait until its lobby is open, then join again.'),
    (re.compile(r'the join was refused: [^()]*\((?:no_files|saver_gone)\)'), 'The copy of the running game that another '
     "player's PC makes for you did not come. Join again; if it says the same, the host can press Resync to bring you in."),
    (re.compile(r'the join was refused: [^()]*\((\S+)\)'), lambda m: 'The copy of the running game that was made for you '
     f'did not pass its check ({m.group(1)}). Join again; if it says the same, the host can press Resync to bring you in.'),
    (re.compile(r'is not an X4 build the gate accepts', re.I), lambda: 'This X4 is a version X4 Online does not '
     'support. ' + _supported() + ' Let Steam update X4, then try again.'),
    (re.compile(r"(Cannot access X4's multiplayer profile folder at [^\r\n]+)"), lambda m: m.group(1)),
    (re.compile(r'(?:FileNotFoundError|PermissionError|OSError): \[WinError (?:2|3|5|396|1920)\][^\r\n]*OneDrive[^\r\n]*', re.I),
     "Cannot access X4's multiplayer profile folder because Windows' Documents folder points to a OneDrive folder "
     "that no longer exists or cannot be written to. Open File Explorer, right-click Documents -> Properties -> "
     "Location -> Restore Default (or turn off Documents backup in OneDrive), then try again."),
    (re.compile(r'(?:FileNotFoundError|PermissionError|OSError): \[WinError (?:2|3|5|396|1920)\][^\r\n]*Egosoft[\\/]+X4[^\r\n]*', re.I),
     "Cannot access X4's multiplayer profile folder in Windows' Documents folder. Check that your Documents folder "
     "exists and is writable; if Windows Security Controlled folder access is enabled, allow X4 Online, then try again."),
)


def _supported():
    try:
        from .game import supported_text
        return supported_text()
    except Exception:   # noqa: BLE001 - the words without the list
        return 'X4 Online works only with the X4 versions it was made for.'


def plain_reason(text, limit=300):
    """A launcher's error in plain words: a known kind's sentence, else its last meaningful line (cut)."""
    text = str(text or '').strip()
    for pattern, plain in PLAIN:
        match = pattern.search(text)
        if match:
            if callable(plain):
                try:
                    return plain(match)
                except TypeError:
                    return plain()
            return plain
    lines = [line.strip() for line in text.splitlines() if line.strip() and not line.strip().startswith(('File "', 'Traceback'))]
    last = lines[-1] if lines else 'X4 Online stopped.'
    return last if len(last) <= limit else last[:limit - 3] + '...'


# ---- the installer's end (helper.pyw --installed): a word for the player, not a wait ----
INSTALLED_KEEP_S = 30 * 60


def installed_snapshot(version, previous=None, name='X4 Online', shortcut=None, upgrade=False, log_path=None):
    """What the window says when the installer finished: the version (updated from which), where the icon is, a button
    that starts X4 Online as the icon does (shortcut: the installed .lnk it opens; None: no button)."""
    version = str(version or '').strip()
    previous = str(previous or '').strip()
    if previous and previous != version:
        title = f'{name} is updated: {previous} to {version}'
    elif upgrade:
        title = f'{name} is updated to {version}' if version else f'{name} is updated'
    else:
        title = f'{name} {version} is installed' if version else f'{name} is installed'
    lines = [f'To play, start {name} with the "{name}" icon on your desktop, or with "{name} (play)" in the Start menu '
             f'(open Start and type {name}).',
             'You do not need to start X4 from Steam: the icon starts X4 by itself, already in its multiplayer profile.']
    if upgrade or previous:
        lines.append('An update makes the desktop icon again, so it may now be in another place on your desktop.')
    out = {'v': VERSION, 'kind': 'installed', 'state': 'info', 'show': True, 'title': title, 'restart': False,
           'sub': '', 'starts': '', 'lines': lines, 'owner': None, 'keep_s': INSTALLED_KEEP_S, 'wait': f'installed-{version}',
           'fraction': 1.0, 'steps': [], 'step': '', 'hide_when_x4': False}
    if shortcut:
        out['button'] = {'label': f'Start {name} now', 'open': str(shortcut),
                         'note': 'The same as a click on the icon. You can also close this window and start it later.'}
    if log_path:
        out['log'] = str(log_path)
    return out


def write_snapshot(path, data):
    path = Path(path)
    path.parent.mkdir(parents=True, exist_ok=True)
    tmp = path.with_name(path.name + '.new')
    tmp.write_text(json.dumps(data, indent=1) + '\n', encoding='utf-8')
    os.replace(tmp, path)


# ---- the first stage: the X4 Online icon (helper.pyw --play), second.pyw, the Steam helper's hand-over ----
STAGE = None


def stage(path, kind='launch', log=None, log_path=None, launch=None, clock=time.time, environ=None, detail=None):
    """A wait begun by a process that starts the launcher (x4ls lobby) next: its own feed (not FEED), its window started
    at once. Returns the feed (None when the window is off: X4MP_PROGRESS=0); child_env() hands it to the lobby."""
    global STAGE
    environ = os.environ if environ is None else environ
    if not enabled(environ):
        return None
    feed = Feed(path, log=log or (lambda text: None), launch=True if launch is None else launch, clock=clock,
                log_path=log_path)
    try:
        closed_marker(path).unlink(missing_ok=True)
    except OSError:
        pass
    feed.begin(kind, {})
    if detail:
        feed.tracker.detail(feed.tracker.step, detail)
        feed.write_now()
    STAGE = feed
    return feed


STAGE_FILES_KEEP_S = 24 * 3600


def icon_stage(kit, environ=None, log=None, launch=None, clock=time.time):
    """The X4 Online icon's (and second.pyw's) window, at once: helper.pyw calls this before it imports the rest of the
    launcher. Its file is <kit>/repo/.local/x4ls/progress-start-<pid>.json (older ones are removed); its Details line
    names second-<pid>.log, where the launcher's output goes (steamplay.second)."""
    kit = Path(kit)
    if STAGE is not None:
        return STAGE
    folder = kit / 'repo' / '.local' / 'x4ls'
    try:
        for old in folder.glob('progress-start-*.json*'):
            if time.time() - old.stat().st_mtime > STAGE_FILES_KEEP_S:
                old.unlink(missing_ok=True)
    except OSError:
        pass
    feed = stage(folder / f'progress-start-{os.getpid()}.json', 'launch', log=log, environ=environ, launch=launch, clock=clock,
                 log_path=kit / 'repo' / '.local' / f'second-{os.getpid()}.log', detail='X4 Online is starting.')
    return feed


def stage_step(feed, step, detail=None):
    """The first stage reached a step of its wait (no-op without a window)."""
    if feed is None:
        return
    with feed.lock:
        if feed.tracker is not None:
            feed.tracker.enter(step, detail)
        feed.write_now()


def stage_failed(feed, reason, output='', log_path=None, title=None, help=None, tone=None, keep_s=None, choose=False,
                 more=(), retry=True):
    """The first stage's wait ends here: what went wrong in plain words, the output's last line for support, the log.
    A failure the lobby already showed in the window is kept (resume reads it back). keep_s None: the default (an icon's
    start: until the player closes it). choose: "Choose the X4 folder" in the window."""
    if feed is None:
        return False
    left = feed.resume()
    if left and left.get('state') == 'failed' and left.get('wait') == feed.wait_id and tone is None:
        return True
    if log_path:
        feed.log_path = str(log_path)
    with feed.lock:
        t = feed.tracker
        if t is None:
            return False
        if t.state != 'active':   # the lobby's own wait closed: this one ends with the reason
            t.state = 'active'
        if left and isinstance(left.get('step'), str) and t.has(left['step']):
            t.enter(left['step'])   # where the lobby had got to
        lines = [reason, *more]   # more: further plain lines (the log's last line comes after them)
        last = plain_last_line(output)
        if last and last != reason:
            lines.append(f'The last line of the log: {last}')
        t.fail(lines, title=title, help=help, tone=tone, choose=choose, retry=retry)
        feed.keep_s = keep_s
        feed.write_now()
    return True


def stage_done(feed):
    """The lobby ended well (the player closed X4, or a game ended): the first stage's wait closes quietly."""
    if feed is None:
        return
    left = feed.resume()
    with feed.lock:
        t = feed.tracker
        if t is not None and t.state == 'active':
            if left and left.get('state') == 'failed' and left.get('wait') == feed.wait_id:
                return   # the lobby's failure stays on screen
            t.close()
            feed.write_now()


def plain_last_line(output, limit=200):
    lines = [line.strip() for line in str(output or '').splitlines() if line.strip()]
    if not lines:
        return ''
    last = lines[-1]
    return last if len(last) <= limit else last[:limit - 3] + '...'


def _call(method, *args, **kwargs):
    feed = FEED
    if feed is None:
        return None
    try:
        return getattr(feed, method)(*args, **kwargs)
    except Exception as error:   # noqa: BLE001 - the display never ends a session
        try:
            feed.log(f'progress: {method} failed: {type(error).__name__}: {error}')
        except Exception:   # noqa: BLE001
            pass
        return None


def event(name, **data):
    _call('event', name, **data)


def begin(kind, info=None):
    _call('begin', kind, info)


def rejoin(role, value, info=None):
    _call('rejoin', role, value, info)


def phase(phase_, lines, fields):
    _call('phase', phase_, lines, fields)


def log_line(text):
    _call('log_line', text)


def client_line(k, line):
    _call('client_line', k, line)


def relay_line(line):
    _call('relay_line', line)


def load_hangs(on):
    _call('load_hangs', on)


def load_asked():
    return bool(_call('load_asked'))


def load_again(text):
    _call('load_again', text)


def end(result=None):
    _call('end', result)


def showing():
    return bool(_call('showing'))


def request(text):
    """A request the page or the first request makes: a host, a continue or a join begins its wait."""
    if FEED is None or not text:
        return
    kind = request_kind(text)
    if kind is not None:
        handed, FEED.handed = FEED.handed, None   # the first request of a hand-over: the helper's wait goes on
        info = dict(handed or {})
        if info.get('step') and info['step'] not in KINDS[kind]['steps']:
            info.pop('step')
        _call('begin', kind, info)


def request_kind(text):
    """The wait a request begins: 'host', 'continue', 'join' or None (BROWSE and the like)."""
    from . import netplay
    try:
        req = netplay.parse_request(text)
    except Exception:   # noqa: BLE001
        return None
    if req is None:
        return None
    return {'HOST': 'host', 'CONTINUE': 'continue'}.get(req.kind) or ('join' if req.joins else None)


def logger(log):
    """The launcher's log function, its lines also to the feed (log_line)."""
    def hooked(text):
        log(text)
        log_line(str(text))
    return hooked
