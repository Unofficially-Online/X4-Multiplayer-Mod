"""An X4 that was started and never begins (Linux only, row 234).

Three of some 1,850 starts of test games under Proton stood for good before X4 had written a row of its log (28 and 29 Dec):
82 MB, no processor time, for 15 minutes. One was caught with its stack: while its libraries load, X4 makes its first window,
and Wine then waits without a limit for an answer of its desktop, which another process holds (explorer.exe). Why that one is
silent is not known; all of them end with the start and begin anew. There is no window of the launcher on Linux whose button
could start X4 again, so the launcher does it by itself, once a start.

An X4 stands only when all of this held at every look for QUIET_S on end:
- its log has no row (menuwait asks no more once it has one);
- its own process is there: the one with our profile that came out of this launcher's start, and the same processes around it;
- it used under X4_CPU_S of processor time and moved under X4_BYTES (files, pipes); all others of the start used under
  REST_CPU_S (one helper of Wine's looks for controllers on its own, about 1.5 s in 90 s: measured beside running games);
- none of its threads was running, ready to run or waiting for a disk.
Anything else is a start that still works, however slowly, and the QUIET_S begin anew. What cannot be read is no reason to
end anything. An X4 that stands at a message of its own looks the same: it comes back once with its message.

The next X4 must not meet the silent process of the first one: Wine's own helpers and its server outlive X4 by some seconds,
and without Steam's container they are nobody's children (clear_wine). So nothing begins before they are gone. Those that are
there after LEFT_S are asked to end, and ended after ASKED_S more, only when all of this holds right before: it runs in X4's
Wine folder (its environment names it), it began after the start of that first X4, it is one of HELPERS by its full name in
Wine's own folder or Wine's server, and no program of the player's runs in that folder. If one does, nothing is ended."""
import os
import re
import signal
import time
from dataclasses import dataclass
from pathlib import Path

QUIET_S = 90
LOOK_S = 5
X4_CPU_S, X4_BYTES, REST_CPU_S = 1.0, 1 << 20, 9.0
MOVED = ('rchar', 'wchar', 'read_bytes', 'write_bytes')
LEFT_S, ASKED_S = 15, 5
HELPERS = ('explorer', 'services', 'winedevice', 'plugplay', 'svchost', 'rpcss')
OF_WINE = ('tabtip', 'steam', 'start')   # Wine's and Proton's own as well: never asked to end, but no program of the player's


@dataclass(frozen=True)
class Work:
    """What one start has used up to now."""
    x4: int                # X4's own process
    created: float         # and when it began: a pid alone proves nothing
    pids: frozenset
    x4_cpu_s: float
    rest_cpu_s: float
    moved: int
    awake: bool
    began: float = 0.0     # when the start's first process began
    wine: str | None = None   # X4's Wine folder; None: it has none, or this PC does not tell


def _cpu_s(proc, pid, tick):
    fields = (proc / str(pid) / 'stat').read_text(encoding='utf-8').rpartition(')')[2].split()
    return (int(fields[11]) + int(fields[12])) / tick


def read_work(pid, profile_id, proc=Path('/proc')):
    """The Work of the start whose first process is `pid`; None when X4's own process is not there (yet), or this PC does not
    tell. Under Proton `pid` is a script around X4: X4.exe is below it, or, without Steam's container, on its own."""
    from . import linuxplat, proctree
    try:
        tick = os.sysconf('SC_CLK_TCK')
        table = proctree.linux_snapshot(proc)
        first = table.get(pid)
        if first is None:
            return None
        ours = {pid, *proctree.descendants(table, pid)}
        found = [number for number, _path, command in linuxplat.x4_rows(proc=proc)
                 if (match := re.search(r'-personalfolderid\s+(\d+)', command)) and int(match.group(1)) == int(profile_id)
                 and number in table and (number in ours or table[number].created >= first.created)]
        if len(found) != 1:
            return None
        x4 = found[0]
        ours.add(x4)
        moved = sum(int(line.split()[1]) for line in (proc / str(x4) / 'io').read_text(encoding='utf-8').splitlines()
                    if line.split(':')[0] in MOVED)
        states = [(task / 'stat').read_text(encoding='utf-8').rpartition(')')[2].split()[0]
                  for task in (proc / str(x4) / 'task').iterdir()]
        return Work(x4, table[x4].created, frozenset(ours), _cpu_s(proc, x4, tick),
                    sum(_cpu_s(proc, number, tick) for number in ours if number != x4), moved,
                    any(state in 'RD' for state in states), first.created, _wine_folder(proc, x4))
    except (OSError, ValueError, IndexError, AttributeError):   # a process that ends while it is read: the next look
        return None


def _wine_folder(proc, pid):
    try:
        words = (proc / str(pid) / 'environ').read_bytes().split(b'\0')
    except OSError:
        return None
    return next((word[11:].decode('utf-8', 'surrogateescape').rstrip('/') or None for word in words
                 if word.startswith(b'WINEPREFIX=')), None)


@dataclass(frozen=True)
class Beside:
    """One process of Wine's in X4's folder."""
    pid: int
    created: float
    name: str
    kind: str      # 'helper' (HELPERS), 'server', 'wine' (OF_WINE) or 'other'


def beside(folder, proc=Path('/proc')):
    """Every Windows program and Wine's server in this Wine folder; None when this PC does not tell."""
    from . import linuxplat, proctree
    table = proctree.linux_snapshot(proc)
    if not table:
        return None
    out = []
    for pid, words in linuxplat._command_lines(proc):
        exe = next((word for word in words[:2] if re.search(r'\.exe$', word, re.I)), None)
        server = bool(words) and re.search(r'(^|/)wineserver(32|64)?$', words[0])
        if pid not in table or not (exe or server) or _wine_folder(proc, pid) != folder:
            continue
        own = re.fullmatch(r'[a-z]:\\windows\\(?:system32|syswow64)\\(\w+)\.exe', exe or '', re.I)
        name = own.group(1).lower() if own else ''
        kind = 'server' if server else 'helper' if name in HELPERS else 'wine' if name in OF_WINE else 'other'
        out.append(Beside(pid, table[pid].created, re.split(r'[\\/]', exe or words[0])[-1], kind))
    return out


def clear_wine(work, log=print, look=beside, send=os.kill, clock=time.monotonic, sleep=time.sleep):
    """Behind the end of an X4 that stood: returns when nothing Wine began for it is left, or what is left may not be ended
    (see the module text). Returns the pids that were asked to end."""
    if work is None or work.wine is None:
        return []

    def gone(seconds):
        """Nothing of that start is left in the folder within so many seconds."""
        until = clock() + seconds
        while any(own.created >= work.began for own in look(work.wine) or ()):
            if clock() >= until:
                return False
            sleep(0.5)
        return True

    def ends(number, asked=None):
        """Every process that may be ended gets the signal, Wine's server last."""
        there = look(work.wine) or ()
        players = [own for own in there if own.kind == 'other']
        if players:
            log('lobby: of the X4 that stood something of Wine is left, and nothing of it is ended, for this runs there too: '
                + ', '.join(f'{own.name} ({own.pid})' for own in players))
            return []
        mine = [own for own in there if own.kind in ('helper', 'server') and own.created >= work.began
                and (asked is None or own in asked)]
        mine.sort(key=lambda own: own.kind == 'server')
        for own in mine:
            log(f'lobby: {own.name} ({own.pid}), left of the X4 that stood, is {"asked to end" if asked is None else "ended"}')
            try:
                send(own.pid, number)
            except OSError as error:
                log(f'lobby: {own.name} ({own.pid}): {error}')
        return mine

    if gone(LEFT_S):
        return []
    asked = ends(signal.SIGTERM)
    if asked and not gone(ASKED_S):
        ends(signal.SIGKILL if hasattr(signal, 'SIGKILL') else 9, asked)
    return [own.pid for own in asked]


class StuckStart:
    """One wait's watch over an X4 without a log. look() is asked again and again; it answers with the words of the reason,
    once, when that X4 stands; afterwards `last` names its process."""

    def __init__(self, profile_id, log=print, read=read_work, clock=time.monotonic):
        self.profile_id, self.log, self.read, self.clock = profile_id, log, read, clock
        self.never_began = 0      # the counter: X4s of this wait that stood before their log
        self.last = None
        self.begin()

    def begin(self):
        """A new X4."""
        self.began = self.clock()
        self.base, self.since, self.next, self.told = None, None, self.began, False

    def look(self, pid):
        now = self.clock()
        if self.told or now < self.next:
            return None
        self.next = now + LOOK_S
        work = self.read(pid, self.profile_id)
        base = self.base
        if work is None:
            self.base = None
            return None
        used = None if base is None else (work.x4_cpu_s - base.x4_cpu_s, work.rest_cpu_s - base.rest_cpu_s, work.moved - base.moved)
        if (used is None or work.awake or (work.x4, work.created, work.pids) != (base.x4, base.created, base.pids)
                or used[0] >= X4_CPU_S or used[1] >= REST_CPU_S or used[2] >= X4_BYTES):
            self.base, self.since = work, now
            return None
        if now - self.since < QUIET_S:
            return None
        self.told = True
        self.never_began += 1
        self.last = work
        why = (f'it has no row in its log {now - self.began:.0f} s after its start, and in the last {now - self.since:.0f} s its '
               f'process {work.x4} used {used[0]:.2f} s of processor time and moved {used[2] // 1024} kB '
               f'(the {len(work.pids) - 1} around it {used[1]:.2f} s); never_began={self.never_began}')
        if self.never_began == 1:
            return why
        self.log(f'lobby: X4 stands before its log again, it is not started a third time: {why}')
        return None
