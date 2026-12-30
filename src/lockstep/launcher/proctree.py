"""Ending a process the launcher started, with its own children, and nothing else (9 Dec).

`taskkill /PID <pid> /T` was used before. Its /T takes every process whose recorded parent PID is <pid>, and Windows
keeps a dead parent's PID in its orphans: a program started through WMI (its WmiPrvSE parent gone), or by a console
that ended, counts as a child of whatever process gets that PID later. When one of the launcher's processes (an X4, a
relay, new-session) had such a PID, its end took a whole tree of unrelated programs with it. A pid read from a record
(session.json of a crashed session) could even be another program's by now.

Here nothing is ended that is not provably ours:
- a pid given without more is ended only when it is a child of THIS process (its parent PID is ours and it was created
  after us): what the caller started itself with Popen; a made-up or reused pid (a test's 4242) is refused;
- under=<pid>: the target must be a true descendant of that process (e.g. a client X4 its launcher started);
- recorded_at=<time>: a pid read from a record is ended only while it is still the process of that record (created
  before the record was written);
- a child counts only when it was created after its parent (a real child always is; an orphan of an older process of
  that PID never is).
The processes are ended one by one, children first (TerminateProcess through os.kill); no console control event is
ever sent. Without a process list (Windows refused it) nothing is ended."""
from __future__ import annotations

import os
import sys
from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Proc:
    pid: int
    parent: int
    created: float | None   # seconds since the epoch, None when Windows did not tell (another user's process)
    name: str = ''


FILETIME_EPOCH = 116444736000000000   # 1601-01-01 to 1970-01-01 in 100 ns


def snapshot():
    """{pid: Proc} of every process on this PC (Windows: Toolhelp, the creation time from GetProcessTimes); {} elsewhere
    or when Windows refuses."""
    if sys.platform != 'win32':
        return linux_snapshot()
    import ctypes
    from ctypes import wintypes

    class Entry(ctypes.Structure):
        _fields_ = [('size', wintypes.DWORD), ('usage', wintypes.DWORD), ('pid', wintypes.DWORD),
                    ('heap', ctypes.c_size_t), ('module', wintypes.DWORD), ('threads', wintypes.DWORD),
                    ('parent', wintypes.DWORD), ('priority', ctypes.c_long), ('flags', wintypes.DWORD),
                    ('exe', wintypes.WCHAR * 260)]

    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
    kernel.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
    kernel.Process32FirstW.argtypes = kernel.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(Entry)]
    kernel.OpenProcess.restype = wintypes.HANDLE
    kernel.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
    kernel.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
    kernel.CloseHandle.argtypes = [wintypes.HANDLE]
    handle = kernel.CreateToolhelp32Snapshot(0x2, 0)   # TH32CS_SNAPPROCESS
    if not handle or handle == wintypes.HANDLE(-1).value:
        return {}
    found = {}
    try:
        entry = Entry()
        entry.size = ctypes.sizeof(Entry)
        more = kernel.Process32FirstW(handle, ctypes.byref(entry))
        while more:
            found[int(entry.pid)] = (int(entry.parent), entry.exe)
            more = kernel.Process32NextW(handle, ctypes.byref(entry))
    finally:
        kernel.CloseHandle(handle)
    table = {}
    for pid, (parent, name) in found.items():
        created = None
        process = kernel.OpenProcess(0x1000, False, pid)   # PROCESS_QUERY_LIMITED_INFORMATION
        if process:
            times = [wintypes.FILETIME() for _ in range(4)]
            try:
                if kernel.GetProcessTimes(process, *(ctypes.byref(t) for t in times)):
                    ticks = (times[0].dwHighDateTime << 32) | times[0].dwLowDateTime
                    created = (ticks - FILETIME_EPOCH) / 1e7
            finally:
                kernel.CloseHandle(process)
        table[pid] = Proc(pid, parent, created, name)
    return table


def linux_snapshot(proc=Path('/proc')):
    """{pid: Proc} from /proc (the start time from its stat and the boot time); {} without /proc."""
    try:
        boot = next(float(line.split()[1]) for line in (proc / 'stat').read_text(encoding='utf-8').splitlines() if line.startswith('btime '))
        tick = os.sysconf('SC_CLK_TCK')
    except (OSError, StopIteration, ValueError, AttributeError):
        return {}
    table = {}
    for entry in proc.iterdir():
        if not entry.name.isdigit():
            continue
        try:
            text = (entry / 'stat').read_text(encoding='utf-8')
        except OSError:
            continue
        name, _, rest = text.rpartition(')')
        fields = rest.split()
        try:
            table[int(entry.name)] = Proc(int(entry.name), int(fields[1]), boot + int(fields[19]) / tick,
                                          name.partition('(')[2])
        except (IndexError, ValueError):
            continue
    return table


def descendants(table, pid):
    """The pids of pid's children, theirs and so on, deepest first: a process counts as a child only when its parent
    PID is the parent's AND it was created after the parent (else it is an orphan of an older process of that PID).
    A process whose creation time is not known has no children here."""
    out = []
    todo = [pid]
    seen = {pid}
    while todo:
        parent = table.get(todo.pop())
        if parent is None or parent.created is None:
            continue
        for proc in table.values():
            if (proc.parent == parent.pid and proc.pid not in seen and proc.created is not None
                    and proc.created >= parent.created):
                seen.add(proc.pid)
                out.append(proc.pid)
                todo.append(proc.pid)
    return out[::-1]


def end(pid):
    try:
        os.kill(pid, 9)   # Windows: TerminateProcess of that process alone
    except OSError:
        pass


def owned(table, pid, recorded_at=None, under=None, own=None):
    """Why pid is not provably ours (a short text), or None when it is (see the module text). own: this process's pid."""
    root = table.get(pid)
    if root is None:
        return 'it is not running'
    if recorded_at is not None:
        if root.created is None or root.created > recorded_at + 2:
            return f'it is not the recorded process any more ({root.name})'
        return None
    if under is not None:
        return None if pid in descendants(table, under) else f'it was not started by process {under} ({root.name})'
    own = os.getpid() if own is None else own
    me = table.get(own)
    if (root.parent != own or me is None or me.created is None or root.created is None
            or root.created < me.created):
        return f'it is not a process this one started ({root.name})'
    return None


def kill(pid, recorded_at=None, under=None, table=None, ending=None, log=None, own=None):
    """End pid and its own children when pid is provably ours (see the module text); else nothing. recorded_at: pid
    was read from a record written then. under: pid must descend from that process. table, ending, own: a test's
    stand-ins for snapshot, end and os.getpid. Returns the pids ended."""
    ending = ending or end
    if table is None:
        table = snapshot()
    if not table:
        if log:
            log(f'process {pid}: no process list, left running')
        return []
    why = owned(table, pid, recorded_at, under, own)
    if why is not None:
        if log and why != 'it is not running':
            log(f'process {pid} is left running: {why}')
        return []
    pids = [*descendants(table, pid), pid]
    for number in pids:
        ending(number)
    return pids
