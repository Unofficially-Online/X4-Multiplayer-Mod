"""How long a load takes on this PC, and the bar that goes by it (docs/NETPLAY.md "Progress window").

A load has the parts a launcher sees begin in X4's log (loadview.PHASES): `menu` (from the common load second until X4
begins to read), `read` (its first pass), `build` (its second), `prep` (from its first game step until the game runs).
X4 says nothing inside a part, so the time left comes from what this PC needed before, for any save: each part of its
last loads against the usual seconds for that save's size (USUAL), the loads of a like save counting most. A PC's first
load takes USUAL itself. Every part that ends corrects what is still expected of the others (Load.pace).

Measured 28 Dec on 2,489 loads of 14 PCs, 25 to 53 MB: two loads of one save on one PC differ by a few seconds; the
parts grow with the save as USUAL says, `menu` not at all. The sum for 50 MB is 67 s; 205 loads of players' PCs: 70 s.
"""
import json
import math
import os
from pathlib import Path

PARTS = ('menu', 'read', 'build', 'prep')
USUAL_MB = 50.0
USUAL = {'menu': (15.0, 0.0), 'read': (6.0, 0.13), 'build': (7.5, 0.37), 'prep': (1.0, 0.10)}   # seconds + seconds per MB
LATE_MENU_S = 45.0       # a join into a running game: its save is made and fetched before X4 reads it
KEEP_S = 56 * 86400      # a load older than this says nothing any more (another disk, another X4)
KEEP_LOADS = 15
KEEP_STEPS = 5
OLDER = 0.9              # a load counts this much less than the one after it
UNLIKE = 3.0             # ... and e^-3 as much for a save e times as large
TRUST = 0.15             # this share of a load's expected time counts as run at the usual pace when its own pace is taken
TAIL, OVER = 0.20, 0.70  # a part near or past its expected end: still this share of it, and of the time it is over


def usual(part, mb=None, late=False):
    if late and part == 'menu':
        return LATE_MENU_S
    base, more = USUAL[part]
    return base + more * (mb or USUAL_MB)


def still(expected, elapsed):
    """Seconds still expected of something that takes `expected` and has run for `elapsed`: never none."""
    return max(expected - elapsed, TAIL * expected + OVER * max(0.0, elapsed - expected))


def number(value, low=0.0, high=1e7):
    return isinstance(value, (int, float)) and not isinstance(value, bool) and low <= value <= high


def middle(seen):
    """The weighted middle of (value, weight) pairs, 1 without any: one load that waited for a slow friend moves nothing."""
    half = sum(weight for _, weight in seen) / 2.0
    for value, weight in sorted(seen):
        half -= weight
        if half <= 0:
            return value
    return 1.0


class Memory:
    """What this PC needed before, kept in one small file over the weeks and over updates: its loads by part and the
    launcher's other steps ('continue.preparing') by their seconds. No names, no saves: numbers only."""

    def __init__(self, path=None):
        self.path = Path(path) if path else None
        self.loads = []
        self.steps = {}
        if self.path is None:
            return
        try:
            data = json.loads(self.path.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            return
        if not isinstance(data, dict):
            return
        for load in data.get('loads') if isinstance(data.get('loads'), list) else ():
            if (isinstance(load, dict) and number(load.get('at'), high=1e11) and isinstance(load.get('parts'), dict)
                    and all(number(load['parts'].get(part)) for part in PARTS)):
                self.loads.append(load)
        for key, rows in (data.get('steps') if isinstance(data.get('steps'), dict) else {}).items():
            rows = [row for row in rows if isinstance(row, dict) and number(row.get('at'), high=1e11) and number(row.get('s'))
                    ] if isinstance(rows, list) else []
            if rows:
                self.steps[str(key)] = rows

    def times(self, now, mb=None, late=False):
        """{part: seconds} to expect of a load of `mb` MB."""
        kept = [load for load in self.loads if 0 <= now - load['at'] <= KEEP_S and bool(load.get('late')) == bool(late)]
        out = {}
        for part in PARTS:
            seen = []   # (that load's time against the usual one, how much it counts)
            for age, load in enumerate(reversed(kept)):
                size = load.get('mb') if number(load.get('mb'), low=0.1) else None
                weight = OLDER ** age * math.exp(-UNLIKE * abs(math.log((mb or USUAL_MB) / (size or USUAL_MB))))
                seen.append((load['parts'][part] / usual(part, size, late), weight))
            out[part] = usual(part, mb, late) * middle(seen)
        return out

    def step(self, key, now):
        """The usual (middle) seconds of a launcher's step on this PC, or None when it never ran it."""
        seen = sorted(row['s'] for row in self.steps.get(key, ()) if 0 <= now - row['at'] <= KEEP_S)
        return seen[len(seen) // 2] if seen else None

    def add_load(self, now, parts, mb=None, late=False):
        entry = {'at': round(now), 'mb': round(mb, 1) if mb else None, 'parts': {part: round(parts[part], 1) for part in PARTS}}
        if late:
            entry['late'] = True
        self.loads = [*self.loads, entry][-KEEP_LOADS:]

    def add_step(self, now, key, seconds):
        self.steps[key] = [*self.steps.get(key, ()), {'at': round(now), 's': round(seconds, 1)}][-KEEP_STEPS:]

    def save(self):
        if self.path is None:
            return
        tmp = self.path.with_name(f'{self.path.name}.{os.getpid()}.new')
        try:
            self.path.parent.mkdir(parents=True, exist_ok=True)
            tmp.write_text(json.dumps({'v': 1, 'loads': self.loads, 'steps': self.steps}) + '\n', encoding='utf-8')
            os.replace(tmp, self.path)
        except OSError:
            pass


class Load:
    """One PC's load under way: what each part is expected to take, and when each began."""

    def __init__(self, times, began):
        self.times = {part: max(0.5, float(times[part])) for part in PARTS}
        self.at = {'menu': float(began)}

    @property
    def part(self):
        return max(self.at, key=PARTS.index)

    def enter(self, part, at):
        """The load reached `part` (forwards only; a part nobody saw begin has no time of its own)."""
        if part in PARTS and PARTS.index(part) > PARTS.index(self.part):
            self.at[part] = max(float(at), self.at[self.part])

    def pace(self, now=None):
        """This load's speed against what was expected, from the parts it has behind it (1: as expected). A part that is
        over its time by `now` counts, too: the load is at least that slow."""
        part = self.part
        behind = sum(self.times[p] for p in PARTS[:PARTS.index(part)])
        calm = TRUST * sum(self.times.values())
        pace = (self.at[part] - self.at['menu'] + calm) / (behind + calm)
        if now is None:
            return pace
        return max(pace, (now - self.at['menu'] + calm) / (behind + self.times[part] + calm))

    def rest(self, now):
        """Seconds until this PC has loaded, as far as anybody can tell."""
        part = self.part
        later = sum(self.times[p] for p in PARTS[PARTS.index(part) + 1:])
        here = still(self.pace() * self.times[part], max(0.0, now - self.at[part]))
        return max(0.0, self.at['menu'] - now) + here + self.pace(now) * later

    def gone(self, now):
        return max(0.0, now - self.at['menu'])

    def parts(self, end):
        """{part: seconds} of a load that is over, None unless every part was seen to begin."""
        if any(part not in self.at for part in PARTS):
            return None
        ends = [self.at[part] for part in PARTS[1:]] + [end]
        return {part: max(0.0, after - self.at[part]) for part, after in zip(PARTS, ends)}


CATCH_UP = 0.03     # a second at most, beside the pace itself, when the bar is behind
LEAP = 0.05         # ... and with it
BRAKE = 0.05        # this far ahead of the truth it only creeps
TOP = 0.97          # the bar's place while anything is still to be done


class Bar:
    """What is drawn: it follows gone / (gone + rest), never back and never by a leap. Ahead of the truth it slows down
    until the truth is there."""

    def __init__(self, shown=0.0, at=None):
        self.shown = shown
        self.at = at

    def stand(self, now):
        """Nothing is known at the moment: it stays where it is."""
        self.at = now
        return self.shown

    def move(self, gone, rest, now):
        rest = max(1.0, rest)
        true = min(TOP, max(0.0, gone) / (max(0.0, gone) + rest))
        if self.at is None:   # seen for the first time: where it is
            self.shown = max(self.shown, true)
        else:
            left = min(600.0, max(0.0, now - self.at))
            while left > 0 and gone > 0:
                dt = min(1.0, left)
                left -= dt
                pace = dt * (1.0 - self.shown) / rest
                behind = true - self.shown
                if behind >= 0:
                    self.shown = min(true, self.shown + min(LEAP * dt, pace + CATCH_UP * dt))
                else:
                    self.shown += min(LEAP * dt, pace * 0.5) * max(0.0, 1.0 + behind / BRAKE)
            self.shown = min(TOP, self.shown)
        self.at = now
        return self.shown
