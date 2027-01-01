"""An X4 whose player has closed it ends, whatever stands still in it.

Why (31 Dec, the owner's PC, the second session of one X4): its window was closed at 11:09:14 PM in the middle of a game. The
gate's stop began (the relay lost the player 1.4 s later), and then nothing came any more: no row, no end, for 5 min 38 s,
until the owner ended it by hand. An hour later a test of ours had the same: X4's thread for the world went round in a ship's
script for ever (perf/sector_owner/stopped.rs has the cure), and its main thread waited for it. Nothing of ours limits what stands
still there: the gate's stop takes back its own limit on X4's last wait (30 s, mass_traffic/quit.h), and the watch inside X4 is
blind once the gate is not active. So it is counted from out here, by nobody X4 or the gate could halt. This is the net under
such cures, not one of them.

An X4 counts as closed by its player when
- its window is gone: a game that plays has one, minimized or hidden too; or
- the gate has said that its window was closed in the middle of a game (`EXIT_NOTE what=window_closed` in the crash note,
  the first thing its stop does then), and the window there still is takes no message (Windows' own word for it, 5 s).
A game that plays is neither, however long a load or a step holds its window; nor is an X4 that waits on its ended page, or one whose
player goes to the start menu by X4's own menu: the gate has no such word for it, for that may take long in a big world. Once the
window answers behind the gate's stop, the gate's word is forgotten: its player stayed after all, and may begin another game.

Then LIMIT_S seconds without a sign of work, or MOST_S in all, and the launcher ends it: every thread's stack goes into the crash
note first (hangstacks.take, STACKS_S at most), so that the next one names its place, then X4 ends, and a row says so (exitwhy
reads it). A sign of work is a new row in the crash note or in X4's own log, or fewer threads than before: X4 ends its threads one
after the other. Never the processor's time: the one we know stood with a full core. Ends that went well took 7.4, 15.3 and 19.1 s
(MEASURED), and nothing of this is seen then.
A SAVE IS NEVER CUT OFF. The gate's stop makes the save first that was due, and while X4 writes it, it says no row, ends no thread and
takes no message. So while X4 writes more than SAVES_B from one look to the next, both times begin anew.

`X4LS_CLOSE_LIMIT_S`: another limit than 20, for a test; 0: no X4 is ended so. Windows only: nowhere else is an X4 ended by this."""
import os
import re
import threading
import time
from pathlib import Path

from . import hangstacks

CLOSED = re.compile(r'NATIVE_GATE EXIT_NOTE what=window_closed\b')
LIMIT_S = 20.0
MOST_S = 45.0
SAVES_B = 1 << 20
STACKS_S = 15.0
STACKS_DEEP = 32   # exitwhy reads the last 256 KB of a note: all threads' stacks have to fit
ANSWERS, HUNG, GONE, NEVER = 'answers', 'hung', 'gone', 'never'


def limit(environ=None):
    """Seconds without a sign of work (X4LS_CLOSE_LIMIT_S), 0: off."""
    try:
        return max(0.0, float((environ if environ is not None else os.environ).get('X4LS_CLOSE_LIMIT_S', LIMIT_S)))
    except ValueError:
        return LIMIT_S


class Eyes:
    """What Windows says of the process `pid`: its window, how many threads it has, and how much it has written."""

    def __init__(self, pid):
        import ctypes
        from ctypes import wintypes
        self.pid, self.main = pid, None
        self.ctypes, self.types = ctypes, wintypes
        self.user = ctypes.WinDLL('user32')
        self.kernel = ctypes.WinDLL('kernel32')
        self.each = ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
        self.user.EnumWindows.argtypes = [self.each, wintypes.LPARAM]
        self.user.GetWindowThreadProcessId.argtypes = [wintypes.HWND, ctypes.POINTER(wintypes.DWORD)]
        for name in ('IsWindow', 'IsWindowVisible', 'IsHungAppWindow'):
            getattr(self.user, name).argtypes = [wintypes.HWND]
        self.kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
        self.kernel.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
        for name in ('Thread32First', 'Thread32Next'):
            getattr(self.kernel, name).argtypes = [wintypes.HANDLE, ctypes.POINTER(hangstacks.THREADENTRY32)]
        self.kernel.OpenProcess.restype = wintypes.HANDLE
        self.kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
        self.kernel.GetProcessIoCounters.argtypes = [wintypes.HANDLE, ctypes.POINTER(ctypes.c_uint64 * 6)]
        self.kernel.CloseHandle.argtypes = [wintypes.HANDLE]

    def _is_its(self, window):
        owner = self.types.DWORD()
        self.user.GetWindowThreadProcessId(window, self.ctypes.byref(owner))
        return owner.value == self.pid

    def _find(self):
        found = []

        def each(window, _):
            if self.user.IsWindowVisible(window) and self._is_its(window):
                found.append(window)
                return False
            return True

        self.user.EnumWindows(self.each(each), 0)
        return found[0] if found else None

    def window(self):
        """NEVER had one, its window ANSWERS, is HUNG (Windows may hide it then) or is GONE."""
        if not self._stands():
            self.main = self._find() or self.main
            if not self._stands():
                return GONE if self.main else NEVER
        return HUNG if self.user.IsHungAppWindow(self.main) else ANSWERS

    def _stands(self):
        """The window found before is there still. One Windows has hidden, for it takes no message, is."""
        return bool(self.main and self.user.IsWindow(self.main) and self._is_its(self.main))

    def threads(self):
        """How many threads X4 has; 0: not told."""
        entry, many = hangstacks.THREADENTRY32(), 0
        entry.dwSize = self.ctypes.sizeof(entry)
        all_threads = self.kernel.CreateToolhelp32Snapshot(hangstacks.TH32CS_SNAPTHREAD, 0)
        try:
            is_one = self.kernel.Thread32First(all_threads, self.ctypes.byref(entry))
            while is_one:
                many += entry.th32OwnerProcessID == self.pid
                is_one = self.kernel.Thread32Next(all_threads, self.ctypes.byref(entry))
        finally:
            self.kernel.CloseHandle(all_threads)
        return many

    def written(self):
        """Bytes X4 has written to files and elsewhere so far; 0: not told."""
        handle = self.kernel.OpenProcess(0x1000, False, self.pid)   # PROCESS_QUERY_LIMITED_INFORMATION
        if not handle:
            return 0
        try:
            counts = (self.ctypes.c_uint64 * 6)()   # IO_COUNTERS: how often it read, wrote and did else, then the bytes of each
            return counts[4] if self.kernel.GetProcessIoCounters(handle, self.ctypes.byref(counts)) else 0
        finally:
            self.kernel.CloseHandle(handle)


class Closing:
    """Looks at one X4 from the moment its gate is armed. `look` says how long it has stood when it is to be ended."""

    def __init__(self, pid, note, x4log, limit_s=LIMIT_S, most_s=MOST_S, eyes=None, clock=time.monotonic):
        self.note, self.x4log, self.clock = Path(note), Path(x4log), clock
        self.limit_s, self.most_s, self.eyes = limit_s, most_s, eyes or Eyes(pid)
        self.marked, self.closed, self.since, self.quiet = False, None, None, None
        self.log_size, self.threads, self.written = 0, 0, 0
        self.read_to, self.rest = self._size(self.note), b''   # a row of an earlier game says nothing of this one

    @staticmethod
    def _size(path):
        try:
            return path.stat().st_size
        except OSError:
            return 0

    def _new_rows(self):
        """The crash note grew since the last look; a window_closed row in it is kept in mind."""
        size = self._size(self.note)
        if size < self.read_to:   # begun anew
            self.read_to, self.rest = 0, b''
        if size == self.read_to:
            return False
        try:
            with self.note.open('rb') as handle:
                handle.seek(self.read_to)
                new = handle.read(1 << 22)
        except OSError:
            return False
        self.read_to += len(new)
        text = self.rest + new
        self.rest = text[-256:]   # a row may be written in two parts
        self.marked = self.marked or bool(CLOSED.search(text.decode('utf-8', 'replace')))
        return bool(new)

    def look(self, is_stopped=False):
        """Seconds since X4 was closed when it is to be ended now, else None. `is_stopped`: its log has the gate's stop, so X4
        came out of it."""
        now, grew, window = self.clock(), self._new_rows(), self.eyes.window()
        if self.marked and is_stopped and window == ANSWERS:
            self.marked, self.rest = False, b''
        if window != GONE and not (self.marked and window == HUNG):
            self.closed = None
            return None
        log_size, threads, written = self._size(self.x4log), self.eyes.threads(), self.eyes.written()
        works = grew or log_size != self.log_size or 0 < threads < self.threads
        saves = written - self.written > SAVES_B
        self.log_size, self.threads, self.written = log_size, threads, written
        if self.closed is None:
            self.closed = self.since = self.quiet = now
        elif saves:
            self.since = self.quiet = now
        elif works:
            self.quiet = now
        if now - self.quiet >= self.limit_s or now - self.since >= self.most_s:
            return now - self.closed
        return None


def watch(pid, note, x4log, environ=None):
    """The Closing of the X4 `pid`, or None: this is not Windows, it is switched off, or Windows does not say."""
    limit_s = limit(environ)
    if os.name != 'nt' or not limit_s:
        return None
    try:
        return Closing(pid, note, x4log, limit_s=limit_s, most_s=max(MOST_S, limit_s))
    except (OSError, AttributeError):
        return None


def end(k, pid, note, waited, kill, log, take=hangstacks.take):
    """Client k's X4 `pid` was closed `waited` seconds ago and stands still: its threads' stacks, its end, and both into `note`."""
    got = []

    def stacks():
        try:
            got.append(take(pid, depth=STACKS_DEEP, note='closed by its player, and it stands'))
        except Exception as error:   # noqa: BLE001 - X4 is ended with its stacks or without them
            got.append(f'HANG_STACKS none: {type(error).__name__}: {error}\n')

    taking = threading.Thread(target=stacks, name=f'closing-stacks-{k}', daemon=True)
    taking.start()
    taking.join(STACKS_S)
    text = ''.join(got) or f'HANG_STACKS none: not taken in {STACKS_S:g} s\n'
    kill(pid)
    row = f'[X4LAN] NATIVE_GATE EXIT_NOTE what=ended_by_launcher waited_s={waited:.0f} threads={text.count("THREAD n=")}'
    try:
        with Path(note).open('a', encoding='utf-8', newline='') as handle:
            handle.write((text + row + '\n').replace('\n', '\r\n'))
    except OSError as error:
        log(f'client {k}: the stacks of its threads are not in its crash note ({error})')
    log(f'client {k}: X4 was closed by its player {waited:.0f} s ago and stood still, so it was ended; where its '
        f'{text.count("THREAD n=")} threads stood is in its crash note')
