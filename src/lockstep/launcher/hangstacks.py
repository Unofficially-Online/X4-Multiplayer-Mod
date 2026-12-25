"""Hang stacks: every thread's stack of a test client's X4, taken from OUTSIDE the process (a test option).

Why (10 Dec, a two-client test game on kit p5t): client 2's X4 stopped at step 4915 and never came back. The process
lived (the launcher's NGALIVE went on, so the relay said BUSY and dropped it after 120 s), Windows wrote no hang or
crash record, and its X4 log ended two steps earlier. The gate's own step watch (lockstep_step_watch.h) writes its
STEP_HANG lines (the main and the UI thread's stacks) into the lane profile's x4lan-crash.txt, not into the X4 log, and
that file was gone with the next game in the same profile. It also sees only those two threads and only while the
gate's code marks the main thread as busy. So a hang leaves nothing unless someone takes it from outside, at the time.

What this takes, read-only (no memory is written; each thread is suspended only while its stack is walked, then
resumed): every thread of the process with its name (SetThreadDescription: X4 names its workers), the CPU it used in a
short window (a thread that spins uses CPU, a deadlocked one none), and its stack, innermost first, as module+offset
(X4.exe+RVA: the atlas's addresses; X4.exe's build stamp heads the file, so 9.00 and the hotfix are told apart), walked
by the system's dbghelp.dll (StackWalk64 with the modules' own unwind tables; no debugger or symbols needed). Threads
that used CPU in the window are walked a second time, so a loop shows as two samples. With dump=PATH also a minidump
(threads, stacks, module list, memory map: a few tens of MB) through dbghelp's MiniDumpWriteDump, for a debugger later.

Use:
  python hangstacks.py --profile 45856 [--out FILE] [--dump FILE]   (the X4 started with -personalfolderid 45856)
  python hangstacks.py --pid 1234 ...                               (refused unless that X4 runs a disposable profile)
  The launcher (x4ls play, session.monitor_play): X4LS_HANG_STACKS=1 (stacks) or =dump (stacks and a minidump) takes
  them when the relay says a client is BUSY (stalled 15 s while its X4 lives), into RUN/client<k>/, with a copy of that
  client's x4lan-crash.txt at that moment. Off by default. Windows only."""
import argparse
import ctypes
import ctypes.wintypes as w
import os
import sys
import time

try:
    from . import wineplat
except ImportError:   # run as a script of its own
    import wineplat

PROCESS_QUERY_INFORMATION, PROCESS_VM_READ = 0x0400, 0x0010
THREAD_SUSPEND_RESUME, THREAD_GET_CONTEXT, THREAD_QUERY_INFORMATION, THREAD_QUERY_LIMITED_INFORMATION = 0x0002, 0x0008, 0x0040, 0x0800
TH32CS_SNAPTHREAD = 0x4
CONTEXT_AMD64_FULL = 0x0010000B      # CONTEXT_AMD64 | CONTROL | INTEGER | FLOATING_POINT
CONTEXT_SIZE, CONTEXT_FLAGS_AT, CONTEXT_RSP_AT, CONTEXT_RBP_AT, CONTEXT_RIP_AT = 1232, 0x30, 0x98, 0xA0, 0xF8
IMAGE_FILE_MACHINE_AMD64, ADDR_MODE_FLAT = 0x8664, 3
SYMOPT_UNDNAME, SYMOPT_DEFERRED_LOADS, SYMOPT_FAIL_CRITICAL_ERRORS, SYMOPT_NO_PROMPTS = 0x2, 0x4, 0x200, 0x80000
MINIDUMP_FLAGS = 0x1000 | 0x0800 | 0x0020   # WithThreadInfo | WithFullMemoryInfo | WithUnloadedModules (stacks are in every dump)
DISPOSABLE_FROM = 45800                     # the launcher's disposable profiles (client_squeeze.py's rule)


class THREADENTRY32(ctypes.Structure):
    _fields_ = [('dwSize', w.DWORD), ('cntUsage', w.DWORD), ('th32ThreadID', w.DWORD), ('th32OwnerProcessID', w.DWORD),
                ('tpBasePri', w.LONG), ('tpDeltaPri', w.LONG), ('dwFlags', w.DWORD)]


class ADDRESS64(ctypes.Structure):
    _fields_ = [('Offset', ctypes.c_uint64), ('Segment', ctypes.c_uint16), ('Mode', ctypes.c_uint32)]


class STACKFRAME64(ctypes.Structure):
    _fields_ = [('AddrPC', ADDRESS64), ('AddrReturn', ADDRESS64), ('AddrFrame', ADDRESS64), ('AddrStack', ADDRESS64),
                ('AddrBStore', ADDRESS64), ('FuncTableEntry', ctypes.c_void_p), ('Params', ctypes.c_uint64 * 4),
                ('Far', w.BOOL), ('Virtual', w.BOOL), ('Reserved', ctypes.c_uint64 * 3),
                ('KdHelp', ctypes.c_uint8 * 512)]   # KDHELP64 (112 bytes today; room for later versions)


class MODULEINFO(ctypes.Structure):
    _fields_ = [('lpBaseOfDll', ctypes.c_void_p), ('SizeOfImage', w.DWORD), ('EntryPoint', ctypes.c_void_p)]


def _apis():
    k32 = ctypes.WinDLL('kernel32', use_last_error=True)
    dbg = ctypes.WinDLL(os.path.join(os.environ.get('SystemRoot', r'C:\Windows'), 'System32', 'dbghelp.dll'), use_last_error=True)
    k32.OpenProcess.restype = w.HANDLE
    k32.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
    k32.OpenThread.restype = w.HANDLE
    k32.OpenThread.argtypes = [w.DWORD, w.BOOL, w.DWORD]
    k32.CreateToolhelp32Snapshot.restype = w.HANDLE
    k32.CreateToolhelp32Snapshot.argtypes = [w.DWORD, w.DWORD]
    k32.Thread32First.argtypes = k32.Thread32Next.argtypes = [w.HANDLE, ctypes.POINTER(THREADENTRY32)]
    k32.SuspendThread.argtypes = k32.ResumeThread.argtypes = [w.HANDLE]
    k32.SuspendThread.restype = k32.ResumeThread.restype = w.DWORD
    k32.GetThreadContext.argtypes = [w.HANDLE, ctypes.c_void_p]
    k32.GetThreadTimes.argtypes = [w.HANDLE] + [ctypes.POINTER(w.FILETIME)] * 4
    k32.CloseHandle.argtypes = [w.HANDLE]
    k32.ReadProcessMemory.argtypes = [w.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t, ctypes.POINTER(ctypes.c_size_t)]
    k32.K32EnumProcessModulesEx.argtypes = [w.HANDLE, ctypes.POINTER(w.HMODULE), w.DWORD, ctypes.POINTER(w.DWORD), w.DWORD]
    k32.K32GetModuleBaseNameW.argtypes = [w.HANDLE, w.HMODULE, w.LPWSTR, w.DWORD]
    k32.K32GetModuleInformation.argtypes = [w.HANDLE, w.HMODULE, ctypes.POINTER(MODULEINFO), w.DWORD]
    k32.CreateFileW.restype = w.HANDLE
    k32.CreateFileW.argtypes = [w.LPCWSTR, w.DWORD, w.DWORD, ctypes.c_void_p, w.DWORD, w.DWORD, w.HANDLE]
    describe = getattr(k32, 'GetThreadDescription', None)
    if describe:
        describe.argtypes = [w.HANDLE, ctypes.POINTER(ctypes.c_void_p)]
        describe.restype = ctypes.c_long
    k32.LocalFree.argtypes = [ctypes.c_void_p]
    dbg.SymSetOptions.argtypes = [w.DWORD]
    dbg.SymInitializeW.argtypes = [w.HANDLE, w.LPCWSTR, w.BOOL]
    dbg.SymCleanup.argtypes = [w.HANDLE]
    dbg.SymFunctionTableAccess64.argtypes = [w.HANDLE, ctypes.c_uint64]
    dbg.SymFunctionTableAccess64.restype = ctypes.c_void_p
    dbg.SymGetModuleBase64.argtypes = [w.HANDLE, ctypes.c_uint64]
    dbg.SymGetModuleBase64.restype = ctypes.c_uint64
    dbg.StackWalk64.argtypes = [w.DWORD, w.HANDLE, w.HANDLE, ctypes.POINTER(STACKFRAME64), ctypes.c_void_p,
                                ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
    dbg.MiniDumpWriteDump.argtypes = [w.HANDLE, w.DWORD, w.HANDLE, w.DWORD, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_void_p]
    return k32, dbg


def x4_command_lines():
    """{pid: command line} of every X4.exe; {} when nobody can say."""
    known = wineplat.listed({'x4.exe'})
    if known is not None:
        return {pid: command for pid, _name, _path, command in known}
    out = wineplat.asked(['powershell', '-NoProfile', '-NonInteractive', '-Command',
                          "Get-CimInstance Win32_Process -Filter \"Name='X4.exe'\" | ForEach-Object { '' + $_.ProcessId + ' ' + $_.CommandLine }"]) or ''
    lines = {}
    for line in out.splitlines():
        pid, _, command = line.strip().partition(' ')
        if pid.isdigit():
            lines[int(pid)] = command
    return lines


def profile_of(command):
    """The -personalfolderid of an X4 command line, or None (a normal game has none)."""
    parts = command.split()
    for i, part in enumerate(parts[:-1]):
        if part.strip('"') == '-personalfolderid' and parts[i + 1].strip('"').isdigit():
            return int(parts[i + 1].strip('"'))
    return None


def find(profile, lines=None):
    for pid, command in (lines if lines is not None else x4_command_lines()).items():
        if profile_of(command) == profile:
            return pid
    return None


def _filetime(f):
    return (f.dwHighDateTime << 32) | f.dwLowDateTime


class _Process:
    def __init__(self, pid):
        self.k32, self.dbg = _apis()
        self.pid = pid
        self.handle = self.k32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
        if not self.handle:
            raise OSError(f'OpenProcess({pid}) failed: {ctypes.get_last_error()}')
        self.modules = self._modules()
        self.sym = False

    def close(self):
        if self.sym:
            self.dbg.SymCleanup(self.handle)
        self.k32.CloseHandle(self.handle)

    def read(self, address, size):
        buf = ctypes.create_string_buffer(size)
        got = ctypes.c_size_t(0)
        if not self.k32.ReadProcessMemory(self.handle, ctypes.c_void_p(address), buf, size, ctypes.byref(got)):
            return b''
        return buf.raw[:got.value]

    def _modules(self):
        handles, need = (w.HMODULE * 1024)(), w.DWORD(0)
        if not self.k32.K32EnumProcessModulesEx(self.handle, handles, ctypes.sizeof(handles), ctypes.byref(need), 0x3):
            return []
        out = []
        for h in handles[:min(1024, need.value // ctypes.sizeof(w.HMODULE))]:
            name, info = ctypes.create_unicode_buffer(260), MODULEINFO()
            if not self.k32.K32GetModuleBaseNameW(self.handle, h, name, 260) or \
                    not self.k32.K32GetModuleInformation(self.handle, h, ctypes.byref(info), ctypes.sizeof(info)):
                continue
            out.append((info.lpBaseOfDll or 0, (info.lpBaseOfDll or 0) + info.SizeOfImage, name.value))
        return sorted(out)

    def where(self, pc):
        for base, end, name in self.modules:
            if base <= pc < end:
                return f'{name}+{pc - base:x}'
        return f'@{pc:x}'

    def image_stamp(self, name='X4.exe'):
        """X4.exe's PE TimeDateStamp and SizeOfImage (9.00 and the hotfix differ)."""
        for base, end, mod in self.modules:
            if mod.lower() == name.lower():
                head = self.read(base, 0x400)
                if len(head) >= 0x40:
                    at = int.from_bytes(head[0x3c:0x40], 'little')
                    if at + 12 <= len(head) and head[at:at + 4] == b'PE\0\0':
                        return f'{name} base={base:x} size={end - base:x} stamp={int.from_bytes(head[at + 8:at + 12], "little"):08x}'
                return f'{name} base={base:x} size={end - base:x}'
        return f'{name} not loaded'

    def threads(self):
        snap = self.k32.CreateToolhelp32Snapshot(TH32CS_SNAPTHREAD, 0)
        entry, out = THREADENTRY32(), []
        entry.dwSize = ctypes.sizeof(entry)
        ok = self.k32.Thread32First(snap, ctypes.byref(entry))
        while ok:
            if entry.th32OwnerProcessID == self.pid:
                out.append(entry.th32ThreadID)
            ok = self.k32.Thread32Next(snap, ctypes.byref(entry))
        self.k32.CloseHandle(snap)
        return out

    def open_thread(self, tid):
        return self.k32.OpenThread(THREAD_SUSPEND_RESUME | THREAD_GET_CONTEXT | THREAD_QUERY_INFORMATION, False, tid) or \
            self.k32.OpenThread(THREAD_QUERY_LIMITED_INFORMATION, False, tid)

    def times(self, thread):
        """(made 100 ns, kernel+user 100 ns) or None."""
        f = [w.FILETIME() for _ in range(4)]
        if not self.k32.GetThreadTimes(thread, *[ctypes.byref(x) for x in f]):
            return None
        return _filetime(f[0]), _filetime(f[2]) + _filetime(f[3])

    def name(self, thread):
        describe = getattr(self.k32, 'GetThreadDescription', None)
        if not describe:
            return ''
        text = ctypes.c_void_p()
        if describe(thread, ctypes.byref(text)) < 0 or not text.value:
            return ''
        try:
            return ctypes.wstring_at(text.value)
        finally:
            self.k32.LocalFree(text)

    def stack(self, thread, depth):
        """The thread's frames (innermost first) or a reason in angle brackets."""
        if not self.sym:
            self.dbg.SymSetOptions(SYMOPT_UNDNAME | SYMOPT_DEFERRED_LOADS | SYMOPT_FAIL_CRITICAL_ERRORS | SYMOPT_NO_PROMPTS)
            if not self.dbg.SymInitializeW(self.handle, None, True):
                return ['<no SymInitialize: %d>' % ctypes.get_last_error()]
            self.sym = True
        raw = ctypes.create_string_buffer(CONTEXT_SIZE + 16)
        address = (ctypes.addressof(raw) + 15) & ~15
        ctypes.memmove(address + CONTEXT_FLAGS_AT, ctypes.byref(w.DWORD(CONTEXT_AMD64_FULL)), 4)
        if self.k32.SuspendThread(thread) == 0xFFFFFFFF:
            return ['<not suspended: %d>' % ctypes.get_last_error()]
        frames = []
        try:
            if not self.k32.GetThreadContext(thread, ctypes.c_void_p(address)):
                return ['<no context: %d>' % ctypes.get_last_error()]
            reg = lambda at: ctypes.c_uint64.from_address(address + at).value  # noqa: E731
            frame = STACKFRAME64()
            frame.AddrPC.Offset, frame.AddrPC.Mode = reg(CONTEXT_RIP_AT), ADDR_MODE_FLAT
            frame.AddrFrame.Offset, frame.AddrFrame.Mode = reg(CONTEXT_RBP_AT), ADDR_MODE_FLAT
            frame.AddrStack.Offset, frame.AddrStack.Mode = reg(CONTEXT_RSP_AT), ADDR_MODE_FLAT
            access = ctypes.cast(self.dbg.SymFunctionTableAccess64, ctypes.c_void_p)
            base = ctypes.cast(self.dbg.SymGetModuleBase64, ctypes.c_void_p)
            while len(frames) < depth:
                if not self.dbg.StackWalk64(IMAGE_FILE_MACHINE_AMD64, self.handle, thread, ctypes.byref(frame),
                                            ctypes.c_void_p(address), None, access, base, None):
                    break
                if not frame.AddrPC.Offset:
                    break
                frames.append(self.where(frame.AddrPC.Offset))
        finally:
            self.k32.ResumeThread(thread)
        return frames

    def dump(self, path):
        handle = self.k32.CreateFileW(str(path), 0x40000000, 0, None, 2, 0x80, None)   # GENERIC_WRITE, CREATE_ALWAYS
        if handle in (None, w.HANDLE(-1).value):
            return f'not written (CreateFile {ctypes.get_last_error()})'
        try:
            ok = self.dbg.MiniDumpWriteDump(self.handle, self.pid, handle, MINIDUMP_FLAGS, None, None, None)
            return 'written' if ok else f'not written (MiniDumpWriteDump {ctypes.get_last_error()})'
        finally:
            self.k32.CloseHandle(handle)


def take(pid, out=None, dump=None, window_s=1.0, depth=48, note=''):
    """Every thread's name, CPU in a window of window_s and stack; text (also written to out when given). Read-only."""
    p = _Process(pid)
    lines = []
    try:
        opened = {}
        for tid in p.threads():
            h = p.open_thread(tid)
            if h:
                opened[tid] = h
        before = {tid: p.times(h) for tid, h in opened.items()}
        time.sleep(window_s)
        after = {tid: p.times(h) for tid, h in opened.items()}
        stamp = time.strftime('%Y-%m-%dT%H:%M:%S%z')
        lines.append(f'HANG_STACKS pid={pid} at={stamp} threads={len(opened)} window_ms={int(window_s * 1000)} '
                     f'{p.image_stamp()} {note}'.rstrip())
        order = sorted(opened, key=lambda t: (before[t] or (0, 0))[0])   # the oldest first: X4's main thread
        busy = []
        for n, tid in enumerate(order):
            h = opened[tid]
            used = ((after[tid] or (0, 0))[1] - (before[tid] or (0, 0))[1]) // 10000 if before[tid] and after[tid] else -1
            frames = p.stack(h, depth)
            name = p.name(h)
            lines.append(f'THREAD n={n} tid={tid} name={name or "-"} cpu_ms_in_window={used} total_cpu_ms='
                         f'{(after[tid] or (0, 0))[1] // 10000} stack={">".join(frames) or "-"}')
            if used > 0:
                busy.append((tid, h, name))
        for tid, h, name in busy:   # a thread that runs: a second sample shows whether it loops
            lines.append(f'AGAIN tid={tid} name={name or "-"} stack={">".join(p.stack(h, depth)) or "-"}')
        if dump:
            lines.append(f'MINIDUMP path={dump} {p.dump(dump)}')
        for h in opened.values():
            p.k32.CloseHandle(h)
    finally:
        p.close()
    text = '\n'.join(lines) + '\n'
    if out:
        os.makedirs(os.path.dirname(os.path.abspath(out)), exist_ok=True)
        with open(out, 'a', encoding='utf-8') as f:
            f.write(text)
    return text


def option(environ=None):
    """X4LS_HANG_STACKS: '' (off), 'stacks' or 'dump'."""
    value = (environ if environ is not None else os.environ).get('X4LS_HANG_STACKS', '').strip().lower()
    return 'dump' if value == 'dump' else 'stacks' if value in ('1', 'on', 'true', 'stacks') else ''


def main(argv=None):
    a = argparse.ArgumentParser(description=__doc__.split('\n\n')[0])
    who = a.add_mutually_exclusive_group(required=True)
    who.add_argument('--profile', type=int, help='the X4 started with -personalfolderid PROFILE (45800 and up)')
    who.add_argument('--pid', type=int, help='that X4 (it must run a disposable profile)')
    a.add_argument('--out', help='append the text to FILE (else print it)')
    a.add_argument('--dump', help='also a minidump to FILE')
    a.add_argument('--window', type=float, default=1.0, help='seconds over which each thread\'s CPU is measured')
    o = a.parse_args(argv)
    lines = x4_command_lines()
    pid = o.pid if o.pid else find(o.profile, lines)
    if not pid or pid not in lines:
        sys.exit(f'no X4 of {"pid %s" % o.pid if o.pid else "profile %s" % o.profile}')
    profile = profile_of(lines[pid])
    if profile is None or profile < DISPOSABLE_FROM:
        sys.exit(f'pid {pid} runs no disposable test profile: refused (never a player\'s own game)')
    text = take(pid, out=o.out, dump=o.dump, window_s=o.window, note=f'profile={profile}')
    if not o.out:
        sys.stdout.write(text)
    else:
        print(f'{o.out}: {text.count(chr(10))} lines')


if __name__ == '__main__':
    main()
