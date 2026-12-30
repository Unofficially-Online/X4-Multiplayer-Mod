"""Every player's load, shown to every player (docs/NETPLAY.md "Every player's load"; loadui-1, 11 Dec).

From the host's Start (a new game, a continue, a resync round in place or with X4 started again, a join into it) until
the game's first steps, each launcher knows where its own PC is in the load, from real events only:

    menu   X4 is at its menu and waits for the common load second (every player loads at the same second)
    read   X4 reads the saved game: its log's "Loading saved game ..., first pass" (1 of 2)
    build  X4 builds the world: "..., second pass" (2 of 2)
    prep   the mod's own load work: this X4's first game step row after the second pass
    ready  loaded: the relay has this player's first step and waits only for the others (the relay's STALL rows,
           seen on the PC that runs the relay; the others hear it from that PC)

X4 says nothing inside a pass: the per cent of a row's bar is the time gone / (that + the time still expected), and what
is expected comes from what that PC needed before (loadtime.py; 28 Dec), so each launcher tells its own share. Of a
launcher that does not (older ones) this PC's own times are taken at that player's pace. `x4` (X4 starting) is what a
player's older step says before its session.

The phases travel on channels that are alive during the load:
- a game of the lobby server: a joiner's step (POST .../step, the deployed server takes it from a joiner at any time and
  every lobby answer carries it with its age) holds the phase as {what: load|ready, done: the share of the load that is
  done, why: 'lv1 <phase> <s in it> <s since the load>'}; an older launcher's done only counts phases (phase_share), ours
  is never that very number; the step is told again every REFRESH_S, so its age says when that launcher last spoke
  (SILENT_S: "no word since"). The host's own step needs a server that takes the host's step (`load_steps` in its lobby
  answer); in a direct game the host's lobby TCP also answers (below).
- a LAN game, and a direct game of the lobby server: each joiner asks the host's lobby TCP ({'loads': key, 'slot': K,
  'step': ...}, a new connection each ASK_S) and the host answers every player's phase (export()).
The board is shown by the progress window (progress.Feed puts view() into its file) and by nothing in the game: after
the first steps it is gone (no chat lines, no banners).
"""
import re
import threading
import time

from . import loadtime

PHASES = ('x4', 'menu', 'read', 'build', 'prep', 'ready')
LOAD_PHASES = PHASES[1:]     # x4 is before the load
LABELS = {
    'x4': 'Starting X4',
    'menu': 'X4 at its menu, the load begins',
    'read': 'Loading the saved game: reading (1 of 2)',
    'build': 'Loading: building the world (2 of 2)',
    'prep': 'Preparing multiplayer',
    'ready': 'Ready',
}
WAITING = {   # "Waiting for <name>: <this>"
    'x4': 'X4 is still starting',
    'menu': 'the load has not begun on that PC yet',
    'read': 'loading the saved game (reading, 1 of 2)',
    'build': 'loading the saved game (building the world, 2 of 2)',
    'prep': 'preparing multiplayer',
}
WAITING_SEVERAL = {'menu': 'the load has not begun on these PCs yet'}   # ... for several players; the other words fit both
WAITING_OWN = {   # ... for this PC alone; the others go behind 'your PC is'
    'x4': 'X4 is still starting on your PC',
    'menu': 'the load has not begun on your PC yet',
}
CODE = re.compile(r'lv1 ([a-z0-9]{1,8}) (\d{1,6}) (-?\d{1,6})')
VERSION_WORD = 'lv1'
REFRESH_S = 5.0      # a launcher tells its phase again this often (its age then says it is alive)
SILENT_S = 20.0      # no word from a launcher for this long: "no word since"
ASK_S = 2.0          # a joiner asks the host's lobby TCP this often
ASK_TIMEOUT_S = 1.5
HOST_QUIET_ASKS = 3    # the server no longer knows the game: the host is gone once its own lobby missed so many asks too
HOST_LOST_ASKS = 10    # a game without the server: so many asks in a row without an answer, once it had answered
IN_GAME_TICK = 45    # as progress.IN_GAME_TICK: every player's inputs arrived, the game runs
LOAD_FIRST = re.compile(r"Loading saved game '[^']*', first pass")
LOAD_SECOND = re.compile(r"Loading saved game '[^']*', second pass")
GATE_TICK = re.compile(r'NATIVE_GATE [A-Z_]+ .*?\btick=(\d{1,18})\b')   # 20 digits: a gate that ends before its first step (no step)
RELAY_TICK = re.compile(r'NATIVE_GATE tick=(\d+) ')
RELAY_STALL = re.compile(r'NATIVE_GATE STALL slot=(\d+) tick=(\d+)')
RELAY_STALL_END = re.compile(r'NATIVE_GATE STALL_END slot=(\d+) tick=(\d+)')   # the relay has that slot's step now


def rank(phase):
    return PHASES.index(phase) if phase in PHASES else -1


def named(rows):
    """'B', 'you and B', 'you, B and C': the players of these rows inside a sentence, the reader first."""
    names = ['you' for r in rows if r['you']] + [r['name'] for r in rows if not r['you']]
    return ', '.join(names[:-1]) + ' and ' + names[-1] if len(names) > 1 else names[0]


def clock_text(seconds):
    """m:ss (h:mm:ss past an hour): the times a row shows."""
    seconds = max(0, int(seconds))
    if seconds >= 3600:
        return f'{seconds // 3600}:{seconds // 60 % 60:02d}:{seconds % 60:02d}'
    return f'{seconds // 60}:{seconds % 60:02d}'


def phase_share(phase):
    """What a launcher before 28 Dec says is done: the phases behind it."""
    return round(max(0, rank(phase) - 1) / float(len(LOAD_PHASES) - 1), 3)


def step_for(phase, in_s, load_s, share=None):
    """The phase as a joiner's step (the server's STEPS and limits): what, done (the share of the load behind that PC),
    why (the code)."""
    what = 'ready' if phase == 'ready' else ('x4' if phase == 'x4' else 'load')
    done = phase_share(phase)
    if share is not None and phase in loadtime.PARTS:
        told = round(max(0.001, min(0.999, share)), 3)
        done = told if told != done else round(told + 0.001, 3)
    return {'what': what, 'done': done, 'why': f'{VERSION_WORD} {phase} {max(0, int(in_s))} {int(load_s)}'}


def told_share(step, phase):
    """The share of its load a player's launcher says is done, None when it only counts phases (an older one)."""
    done = step.get('done')
    if phase not in loadtime.PARTS or not isinstance(done, (int, float)) or isinstance(done, bool) or not 0 < done < 1:
        return None
    return float(done) if abs(done - phase_share(phase)) > 0.0005 else None


def parse_step(step):
    """(phase, seconds in it, seconds since the load or None, coded) of a step; a step without the code (said before the
    load, or by an older launcher): its own kind (x4 / restart: X4 starting; ready: at the menu; load: reading), the
    seconds unknown (0), coded False (its age is not a sign of life: it is told once)."""
    if not isinstance(step, dict):
        return None
    found = CODE.fullmatch(str(step.get('why') or '').strip())
    if found and found.group(1) in PHASES:
        return found.group(1), int(found.group(2)), int(found.group(3)), True
    what = step.get('what')
    phase = {'x4': 'x4', 'restart': 'x4', 'ready': 'menu', 'load': 'read'}.get(what)
    return (phase, 0, None, False) if phase else None


class Row:
    __slots__ = ('slot', 'name', 'host', 'phase', 'began', 'heard', 'loaded_in', 'relay_ready', 'before', 'load', 'told', 'bar')

    def __init__(self, slot):
        self.slot = slot
        self.name = ''
        self.host = False
        self.phase = None        # None: nothing heard from this player's launcher (yet)
        self.began = None        # this PC's clock when that player entered its phase
        self.heard = None        # this PC's clock when that player's launcher last spoke (its step's age)
        self.loaded_in = None    # seconds from the load second to 'ready'
        self.relay_ready = False # the relay has this player's first step (STALL rows of another slot)
        self.before = None       # (phase, began, loaded_in, heard) before a STALL row of another slot said 'ready'
        self.load = None         # its load by this PC's clock (loadtime.Load)
        self.told = None         # (seconds of the load still to come, as its own launcher said, this PC's clock then)
        self.bar = loadtime.Bar()


class Board:
    """One load's rows (slot -> Row): this PC's own phase from its events, the others' from what the channels bring.
    clock: time.time (wall clock: the load second is a wall-clock second on every PC)."""

    def __init__(self, slot, clients, arm_at=None, clock=time.time, times=None):
        self.clock = clock
        self.times = times or loadtime.Memory().times(clock())   # what this PC's own load is expected to take, by part
        self.slot = int(slot or 0)
        self.clients = int(clients or 0)
        self.arm_at = float(arm_at) if isinstance(arm_at, (int, float)) and not isinstance(arm_at, bool) else None
        self.lock = threading.RLock()
        self.rows = {}
        self.done = False
        self.host_gone = None           # 'left' or 'lost' while this PC still loads (Share.look_for_host)
        self.server_host_steps = False   # the lobby server passes the host's step on (its lobby answer's load_steps)
        self.stalled = set()             # the slots the relay's STALL rows of the load name and no STALL_END row has yet
        self.own_refusal = ''            # why this PC's X4 does not take the save (loadguard), told as this player's step
        self.refused = {}                # slot -> why that player's X4 does not take it: the others play without that player
        self.second_seen = False   # rows: this PC's and every player the lobby's rows or a channel names (a parked slot
        if self.slot:              # of a continued game has no player: no row)
            self.own('menu')

    def row(self, slot):
        if not isinstance(slot, int) or isinstance(slot, bool) or not 1 <= slot <= 16:
            return None
        if slot not in self.rows:
            self.rows[slot] = Row(slot)
        return self.rows[slot]

    def load_s(self, now=None):
        now = self.clock() if now is None else now
        return int(now - self.arm_at) if self.arm_at is not None else -1

    # ---- this PC ----
    def own(self, phase):
        """This PC reached `phase` (forwards only)."""
        with self.lock:
            row = self.row(self.slot)
            if row is None or self.done or rank(phase) <= rank(row.phase):
                return False
            now = self.clock()
            self.enter(row, phase, now)
            row.heard = now
            return True

    def enter(self, row, phase, began):
        if phase == 'ready' and row.loaded_in is None and self.arm_at is not None:
            row.loaded_in = max(0, int(began - self.arm_at))
        row.phase, row.began = phase, began
        if phase in loadtime.PARTS:
            if row.load is None:
                row.load = loadtime.Load(self.times, self.arm_at if self.arm_at is not None else began)
            row.load.enter(phase, began)

    def own_step(self):
        """This PC's phase as a step (None before the board knows its own slot)."""
        with self.lock:
            row = self.rows.get(self.slot)
            if self.own_refusal:
                return {'what': 'error', 'done': None, 'why': self.own_refusal}
            if row is None or row.phase is None:
                return None
            now = self.clock()
            return step_for(row.phase, now - (row.began or now), self.load_s(now), self.share(row, now))

    # ---- how far a load is ----
    def rest(self, row, now):
        """Seconds that player's load still takes: as its own launcher says, else at its pace by this PC's times; None when
        nothing is known of it. A launcher that went silent says nothing new: its rest stays what it was then."""
        if row.phase == 'ready':
            return 0.0
        if row.load is None:
            return None
        if self.silent(row, now):
            now = row.heard + SILENT_S
        if row.told is not None:
            rest, at = row.told
            return loadtime.still(rest, now - at)
        return row.load.rest(now)

    def share(self, row, now):
        """The share of its load behind that player (0 to 1), None when nothing is known of it."""
        rest = self.rest(row, now)
        if rest is None or row.phase == 'ready':
            return None if rest is None else 1.0
        if self.silent(row, now):
            now = row.heard + SILENT_S
        gone = row.load.gone(now)
        return gone / (gone + max(1.0, rest))

    def silent(self, row, now):
        return row.slot != self.slot and row.heard is not None and now - row.heard > SILENT_S and row.phase != 'ready'

    def client_line(self, line):
        """A line of this PC's X4 log: the load's passes, the first step row, the game's first steps."""
        if 'Loading saved game' in line:
            if LOAD_FIRST.search(line):
                self.own('read')
            elif LOAD_SECOND.search(line):
                self.second_seen = True
                self.own('build')
            return
        if 'tick=' in line and 'NATIVE_GATE' in line:
            found = GATE_TICK.search(line)
            tick = int(found.group(1)) if found else -1
            if tick >= 0 and self.second_seen:
                self.own('prep')
            if tick >= IN_GAME_TICK:
                self.finish()

    def relay_line(self, line):
        """A line of this PC's relay (the host of a direct or LAN game): STALL slot=K tick=0 = the relay has every other
        player's first step and waits for K; several late players: one row each, written together; STALL_END slot=K
        tick=0 = K's first step came (it finished loading); its tick past the first steps = the game runs."""
        ended = RELAY_STALL_END.search(line)
        if ended:
            if int(ended.group(2)) == 0:
                self.stall_end(int(ended.group(1)))
            return
        stall = RELAY_STALL.search(line)
        if stall:
            if int(stall.group(2)) == 0:
                self.stall(int(stall.group(1)))
            return
        found = RELAY_TICK.match(line)
        if found and int(found.group(1)) >= IN_GAME_TICK:
            self.finish()

    def stall(self, waiting_for):
        """A STALL row of the load: every player it does not name (nor an earlier row) is loaded. The rows of several late
        players come one by one: a player the first row took for loaded goes back to what it was when the next names it
        (14 Dec, load99-1: two late players both showed 'Ready' and the head said everyone was loaded for 3 minutes)."""
        with self.lock:
            now = self.clock()
            self.stalled.add(waiting_for)
            late = self.rows.get(waiting_for)
            if late is not None and late.before is not None:
                late.phase, late.began, late.loaded_in, late.heard = late.before
                late.before, late.relay_ready = None, False
                late.bar = loadtime.Bar()   # it was full by mistake
            for slot, row in self.rows.items():
                if slot in self.stalled:
                    continue
                self.relay_loaded(slot, row, now)

    def stall_end(self, slot):
        """The relay has `slot`'s first step: that player finished loading."""
        with self.lock:
            self.stalled.discard(slot)
            row = self.row(slot)
            if row is not None:
                self.relay_loaded(slot, row, self.clock())
                row.before = None

    def relay_loaded(self, slot, row, now):
        row.relay_ready = True
        if rank(row.phase) < rank('ready'):
            row.before = (row.phase, row.began, row.loaded_in, row.heard)
            self.enter(row, 'ready', now)
            if slot == self.slot or row.heard is None:
                row.heard = now

    def finish(self):
        with self.lock:
            self.done = True

    # ---- the others ----
    def take(self, slot, step, quiet_s, now, name=None, host=None):
        """What a channel says of `slot`: its step (parse_step) and how long ago its launcher spoke (quiet_s). Phases
        only go forwards within a load; older news than the board has is not taken."""
        row = self.row(slot)
        if row is None:
            return
        if name:
            row.name = name
        if host is not None:
            row.host = bool(host)
        if slot != self.slot and isinstance(step, dict) and step.get('what') == 'error' and str(step.get('why') or '').strip():
            self.refused[slot] = str(step['why']).strip()
            return
        parsed = parse_step(step)
        if parsed is None:
            return
        self.refused.pop(slot, None)
        phase, in_s, load_s, coded = parsed
        if slot == self.slot:   # this PC's own row: only what it cannot see itself (the host's relay: loaded)
            if phase == 'ready' and rank(row.phase) < rank('ready'):
                self.enter(row, 'ready', now)
            return
        if not coded:   # a step said once (before the load): the phase only, no time, no sign of life
            if row.phase is None:
                self.enter(row, phase, now)
            return
        heard = now - max(0.0, float(quiet_s or 0))
        if row.heard is not None and heard < row.heard - 0.5:
            return
        if rank(phase) > rank(row.phase) or row.heard is None and rank(phase) == rank(row.phase):
            self.enter(row, phase, heard - in_s)
            if phase == 'ready' and load_s is not None and load_s >= 0:
                row.loaded_in = max(0, load_s - in_s)
        share = told_share(step, phase)
        if share is not None and load_s is not None and load_s >= 1 and phase == row.phase:
            row.told = (load_s * (1.0 - share) / share, heard)
        row.heard = heard if row.heard is None else max(row.heard, heard)

    def take_master(self, answer, received=None):
        """A lobby answer of the server: every player row's step with its age; its load_steps."""
        if not isinstance(answer, dict):
            return
        now = self.clock() if received is None else received
        with self.lock:
            if answer.get('load_steps') is True:
                self.server_host_steps = True
            for player in answer.get('players') or ():
                if not isinstance(player, dict) or not isinstance(player.get('slot'), int):
                    continue
                step = player.get('step')
                age = step.get('age_s') if isinstance(step, dict) else 0
                self.take(player['slot'], step, age if isinstance(age, (int, float)) else 0, now,
                          name=player.get('name') if isinstance(player.get('name'), str) else None,
                          host=player.get('host'))

    def take_rows(self, rows, received=None):
        """The host's lobby TCP answer (export() of the host's board)."""
        now = self.clock() if received is None else received
        with self.lock:
            for entry in rows or ():
                if isinstance(entry, dict) and isinstance(entry.get('slot'), int):
                    quiet = entry.get('quiet_s')
                    self.take(entry['slot'], entry.get('step'), quiet if isinstance(quiet, (int, float)) else 0, now,
                              name=entry.get('name') if isinstance(entry.get('name'), str) else None,
                              host=entry.get('host'))

    def names(self, players):
        """The lobby's player rows ({slot, name, host}): who sits where."""
        with self.lock:
            for player in players or ():
                if isinstance(player, dict) and isinstance(player.get('slot'), int):
                    row = self.row(player['slot'])
                    if row is not None:
                        if isinstance(player.get('name'), str) and player['name']:
                            row.name = player['name']
                        row.host = bool(player.get('host'))

    def export(self):
        """Every row as the host's lobby TCP answers it: [{slot, name, host, step, quiet_s}]."""
        with self.lock:
            now = self.clock()
            out = []
            for slot in sorted(self.rows):
                row = self.rows[slot]
                entry = {'slot': slot, 'host': row.host}
                if row.name:
                    entry['name'] = row.name
                if row.phase is not None:
                    load = self.load_s(now)
                    in_s = now - (row.began or now)
                    if row.phase == 'ready' and row.loaded_in is not None and load >= 0:
                        in_s = max(0, load - row.loaded_in)   # the receiver gets the same 'loaded in'
                    entry['step'] = step_for(row.phase, in_s, load, self.share(row, now))
                    entry['quiet_s'] = round(max(0.0, now - (row.heard or now)), 1)
                if slot in self.refused:
                    entry['step'] = {'what': 'error', 'why': self.refused[slot]}
                out.append(entry)
            return out

    # ---- what a player sees ----
    def who(self, row):
        you = row.slot == self.slot
        name = row.name or f'Player {row.slot}'
        return ('You' if you else name), name

    def view(self, now=None):
        """The rows for the progress window, the slowest first named; None once the game runs."""
        with self.lock:
            if self.done or len(self.rows) < 2:
                return None
            now = self.clock() if now is None else now
            rows = []
            for slot in sorted(self.rows):
                row = self.rows[slot]
                you = slot == self.slot
                shown, name = self.who(row)
                rest = self.rest(row, now)
                entry = {'slot': slot, 'name': shown if you else name, 'you': you, 'host': row.host, 'phase': row.phase or '',
                         'left': None if rest is None else round(rest, 1), 'share': None}
                if row.phase == 'ready':
                    entry['share'] = 1.0
                elif self.silent(row, now):
                    entry['share'] = round(row.bar.shown, 3)   # it stands
                elif rest is not None:
                    entry['share'] = round(row.bar.move(row.load.gone(now), rest, now), 3)
                if slot in self.refused:
                    rows.append({**entry, 'state': 'refused', 'share': None, 'left': None, 'label': 'Cannot load this game', 'time': ''})
                    continue
                quiet = now - row.heard if row.heard is not None else None
                if row.phase is None:
                    entry['state'] = 'unknown'
                    entry['label'] = ("The lobby server does not pass on the host's progress" if row.host
                                      and not self.server_host_steps else 'No progress from this player yet')
                    entry['time'] = ''
                else:
                    entry['label'] = LABELS[row.phase]
                    if row.phase == 'ready':
                        entry['state'] = 'ready'
                        entry['time'] = f'loaded in {clock_text(row.loaded_in)}' if row.loaded_in is not None else ''
                    else:
                        entry['state'] = 'loading'
                        entry['time'] = f'{clock_text(now - row.began)} in this step' if row.began else ''
                    if self.silent(row, now):
                        entry['state'] = 'silent'
                        since = time.strftime('%H:%M:%S', time.localtime(row.heard))
                        entry['time'] = f'silent since {since} ({clock_text(quiet)})'
                rows.append(entry)
            return {'rows': rows, 'head': self.head(rows, now), 'load_s': self.load_s(now), 'warn': self.host_gone is not None}

    def refusals(self):
        """One sentence for each player whose X4 does not take the save."""
        with self.lock:
            return [f"{self.who(self.rows[slot])[1]} cannot load this game: {why}." for slot, why in sorted(self.refused.items())
                    if slot in self.rows]

    def head(self, rows, now):
        """One line: whom everyone waits for (the slowest: silent first, then the earliest phase, then the longest in it)."""
        if self.host_gone == 'left':
            return 'The host left the game, or ended it. X4 finishes its load on this PC first, then it offers the way back.'
        if self.refused:
            return ' '.join(self.refusals()) + ' The game goes on without that player.'
        load = self.load_s(now)
        so_far = f', {clock_text(load)} so far' if load >= 0 else ''
        silent = [r for r in rows if r['state'] == 'silent']
        if silent:
            return f'Waiting for {named(silent)}: no word from {"their launchers" if len(silent) > 1 else "its launcher"} for a while.'
        behind = [r for r in rows if r['state'] == 'loading']
        if not behind:
            if all(r['state'] == 'ready' for r in rows):
                return 'Everyone is loaded: the game starts in a moment.'
            return 'Loading' + so_far + '.'
        least = min(rank(r['phase']) for r in behind)
        slowest = [r for r in behind if rank(r['phase']) == least]
        others = [r for r in behind if r not in slowest]
        phase = slowest[0]['phase']
        why = WAITING.get(phase, 'loading')
        if len(slowest) > 1:
            why = WAITING_SEVERAL.get(phase, why)
        elif slowest[0]['you']:
            why = WAITING_OWN.get(phase) or f'your PC is {why}'
            if not others:
                return f'Everyone else is further: {why}{so_far}.'
        return f'Waiting for {named(slowest)}: {why}{so_far}.'


# ---- the launcher's one board (play_session begins it; every hook is a no-op without it) ----
BOARD = None
_LOCK = threading.Lock()


def begin(slot, clients, arm_at=None, clock=time.time):
    global BOARD
    from . import progress
    try:
        times = progress.load_times()
    except Exception:   # noqa: BLE001 - the display never ends a session
        times = None
    with _LOCK:
        BOARD = Board(slot, clients, arm_at, clock=clock, times=times)
        return BOARD


def end():
    global BOARD
    with _LOCK:
        BOARD = None


def board():
    return BOARD


def refuse(why):
    """This PC's X4 does not take the save: why, for the others ('': it does after all)."""
    b = BOARD
    if b is not None:
        b.own_refusal = str(why or '')


def refusals():
    """The players whose X4 did not take this session's save, one sentence each (the host's page keeps them)."""
    b = BOARD
    return b.refusals() if b is not None else []


def client_line(_k, line):
    b = BOARD
    if b is not None:
        try:
            b.client_line(str(line))
        except Exception:   # noqa: BLE001 - the display never ends a session
            pass


def relay_line(line):
    b = BOARD
    if b is not None:
        try:
            b.relay_line(str(line))
        except Exception:   # noqa: BLE001
            pass


def view():
    b = BOARD
    if b is None:
        return None
    try:
        return b.view()
    except Exception:   # noqa: BLE001
        return None


class Share:
    """A job's side of the board while its session loads (netjoin / nethost in_session call tick() in their loops):
    this PC's phase out (send: a step sender's put, or None), the server's lobby answer in (watch), the host's lobby TCP
    asked in its own thread (ask: step -> rows, or None). Never blocks the caller; ends with the board.

    joiner: this PC is not the host. host_gone then says that the host went while this PC still loads: X4 hears
    nothing in its load, and its player, who closes a window that stands still, read 'X4's window was closed on this PC'
    (28 Dec). 'left': the server says the game ended, or knows it no longer and the host's own lobby is silent too (a server
    that was started again has forgotten a game that goes on). 'lost': a game without the server, whose host answered
    before and then not for HOST_LOST_ASKS asks. Taken back when either is heard of again. The page's state carries it to X4's ended page."""

    def __init__(self, send=None, watch=None, ask=None, clock=time.time, log=print, joiner=False):
        self.send = send
        self.watch = watch
        self.ask = ask
        self.clock = clock
        self.log = log
        self.sent = None
        self.sent_at = 0.0
        self.asked_at = 0.0
        self.asking = None
        self.answer_seen = None
        self.failed = 0
        self.answered = False
        self.joiner = joiner
        self.host_gone = None

    def look_for_host(self, b):
        if not self.joiner:
            return
        answers = self.answered and self.failed == 0
        if self.watch is None:
            gone = 'lost' if self.answered and self.failed >= HOST_LOST_ASKS else None
            back = answers
        else:
            ended = (self.watch.latest() or {}).get('state') == 'ended'
            unknown = self.watch.gone() and (self.ask is None or self.failed >= HOST_QUIET_ASKS)
            gone = 'left' if ended or unknown else None
            knows = not self.watch.gone() and getattr(self.watch, 'error', None) is None   # a real answer, not a failed ask
            back = not ended and (knows or answers)
        if self.host_gone is not None:
            if back and gone is None:   # the server was started again, or the line to the host was cut for a while
                self.host_gone = b.host_gone = None
                self.log('loadview: the host is there after all, while this PC still loads')
        elif gone is not None:
            self.host_gone = b.host_gone = gone
            self.log('loadview: the host ' + ('left the game, or ended it,' if gone == 'left' else 'no longer answers')
                     + ' while this PC still loads')

    def tick(self, players=None):
        b = BOARD
        if b is None or b.done:
            return
        try:
            if players:
                b.names(players)
            now = self.clock()
            step = b.own_step()
            if step is not None and self.send is not None:
                kind = (step['what'], step['why'].split(' ')[1])
                if kind != self.sent or now - self.sent_at >= REFRESH_S:
                    self.send(step)
                    self.sent, self.sent_at = kind, now
            if self.watch is not None:
                answer = self.watch.latest()
                if answer is not None and answer is not self.answer_seen:
                    self.answer_seen = answer
                    b.take_master(answer, now)
            self.look_for_host(b)
            if self.ask is not None and now - self.asked_at >= ASK_S and (self.asking is None or not self.asking.is_alive()):
                self.asked_at = now
                self.asking = threading.Thread(target=self.ask_once, args=(b, step), name='loadview-ask', daemon=True)
                self.asking.start()
        except Exception as error:   # noqa: BLE001 - the display never ends a session
            self.log(f'loadview: {type(error).__name__}: {error}')

    def ask_once(self, b, step):
        try:
            rows = self.ask(step)
        except Exception:   # noqa: BLE001 - the host's lobby may be busy: asked again in ASK_S
            rows = None
        if rows is None:
            self.failed += 1
            if self.failed == 3:
                self.log("loadview: the host's lobby does not answer about the load (the others' progress comes from "
                         'the lobby server only, if at all)')
            return
        self.failed = 0
        self.answered = True
        b.take_rows(rows, self.clock())


def ask_host(addresses, key, slot, timeout=ASK_TIMEOUT_S):
    """A joiner asks the host's lobby TCP (lobby.send / Lines): its step in, every player's rows out (None: no answer)."""
    from . import netlan
    def asked(step):
        sock, _address, _port = netlan.connect_first(addresses, timeout, log=lambda text: None)
        with sock:
            message = {'loads': key, 'slot': slot}
            if step:
                message['step'] = step
            _lines, answer = netlan.ask(sock, message, timeout + 1)
        if isinstance(answer, dict) and isinstance(answer.get('loads'), list):
            return answer['loads']
        return None
    return asked
