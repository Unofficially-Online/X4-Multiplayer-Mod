"""The Windows launcher inside Wine (a Mac's CrossOver bottle): the few calls Wine has no program for.

On a Mac, X4 Online is the same Windows installer, installed into the CrossOver bottle that holds Steam and X4
(docs/MAC-CROSSOVER.md). The launcher, its embedded Python, the helper and X4 then all run under one Wine: the files,
the named pipes, the registry and the Windows API calls are Wine's. What Wine lacks are some Windows PROGRAMS the
launcher runs: PowerShell (the running X4 list, X4 command lines, the helper's pids: Get-CimInstance Win32_Process),
tasklist and netsh (there is no Windows Firewall in a bottle). install() puts versions in their place that ask the
process list through the Windows API (Toolhelp32, QueryFullProcessImageNameW, the process's command line), which Wine
implements; they give the same answers as the originals (tests/test_wineplat.py compares them on Windows).

Only under Wine (ntdll exports wine_get_version) or when X4ONLINE_PLATFORM=wine. On Windows install() changes nothing,
but the originals ask the same list first (listed()): tasklist and PowerShell's Get-CimInstance get their answers from
Windows' WMI service, and where that is switched off or damaged both fail (24 Dec: a player's join ended with tasklist's
exit status 1). They are asked (asked()) only when Windows itself gave no list.
X4ONLINE_PLATFORM=windows turns it off under Wine. A game view's removal also gets a second guard under Wine: a folder
in a view that IS one of the game's folders (the same file identity) counts as a link and is never entered, whatever
the file attributes say (game.is_link_or_reparse).

`python -c "from lockstep.launcher import wineplat; raise SystemExit(wineplat.main())" selftest` (the Mac install
script runs it in the bottle) checks what X4 Online needs from Wine: a junction and a hard link made, read through and
removed without touching the target, the process list with command lines, and prints one line per check."""
import ctypes
import os
import re
import subprocess
import sys
from pathlib import Path

from .modname import MOD_NAME

_ORIG_SUBPROCESS_RUN = subprocess.run
PLATFORM_ENV = 'X4ONLINE_PLATFORM'
TH32CS_SNAPPROCESS = 0x2
PROCESS_QUERY_INFORMATION = 0x0400
PROCESS_VM_READ = 0x0010
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
PROCESS_COMMAND_LINE_INFORMATION = 60   # NtQueryInformationProcess: Windows 8.1 and later, and Wine
INVALID_HANDLE = ctypes.c_void_p(-1).value


def wine_version(ntdll=None):
    """Wine's version text when this process runs under Wine (CrossOver too), else None."""
    if sys.platform != 'win32':
        return None
    try:
        ntdll = ntdll or ctypes.WinDLL('ntdll')
        get = ntdll.wine_get_version
    except (OSError, AttributeError):
        return None
    get.restype = ctypes.c_char_p
    get.argtypes = []
    try:
        return (get() or b'').decode('ascii', 'replace') or 'unknown'
    except OSError:
        return 'unknown'


def wanted(environ=None):
    """Whether install() should run: under Wine, or forced by X4ONLINE_PLATFORM=wine; never with =windows."""
    choice = (os.environ if environ is None else environ).get(PLATFORM_ENV, '').strip().lower()
    if choice == 'windows' or sys.platform != 'win32':
        return False
    return choice == 'wine' or wine_version() is not None


# ---- the process list through the Windows API ----

class _Entry(ctypes.Structure):   # PROCESSENTRY32W
    _fields_ = [('dwSize', ctypes.c_uint32), ('cntUsage', ctypes.c_uint32), ('th32ProcessID', ctypes.c_uint32),
                ('th32DefaultHeapID', ctypes.c_size_t), ('th32ModuleID', ctypes.c_uint32),
                ('cntThreads', ctypes.c_uint32), ('th32ParentProcessID', ctypes.c_uint32),
                ('pcPriClassBase', ctypes.c_long), ('dwFlags', ctypes.c_uint32), ('szExeFile', ctypes.c_wchar * 260)]


class _Basic(ctypes.Structure):   # PROCESS_BASIC_INFORMATION
    _fields_ = [('ExitStatus', ctypes.c_ssize_t), ('PebBaseAddress', ctypes.c_void_p), ('AffinityMask', ctypes.c_size_t),
                ('BasePriority', ctypes.c_ssize_t), ('UniqueProcessId', ctypes.c_size_t),
                ('InheritedFromUniqueProcessId', ctypes.c_size_t)]


class _Unicode(ctypes.Structure):   # UNICODE_STRING
    _fields_ = [('Length', ctypes.c_uint16), ('MaximumLength', ctypes.c_uint16), ('Buffer', ctypes.c_void_p)]


_API = None


def _api():
    global _API
    if _API is None:
        from ctypes import wintypes as w
        k32 = ctypes.WinDLL('kernel32', use_last_error=True)
        nt = ctypes.WinDLL('ntdll')
        k32.CreateToolhelp32Snapshot.restype = w.HANDLE
        k32.CreateToolhelp32Snapshot.argtypes = [w.DWORD, w.DWORD]
        k32.Process32FirstW.argtypes = k32.Process32NextW.argtypes = [w.HANDLE, ctypes.POINTER(_Entry)]
        k32.Process32FirstW.restype = k32.Process32NextW.restype = w.BOOL
        k32.OpenProcess.restype = w.HANDLE
        k32.OpenProcess.argtypes = [w.DWORD, w.BOOL, w.DWORD]
        k32.CloseHandle.argtypes = [w.HANDLE]
        k32.QueryFullProcessImageNameW.argtypes = [w.HANDLE, w.DWORD, w.LPWSTR, ctypes.POINTER(w.DWORD)]
        k32.QueryFullProcessImageNameW.restype = w.BOOL
        k32.ReadProcessMemory.argtypes = [w.HANDLE, ctypes.c_void_p, ctypes.c_void_p, ctypes.c_size_t,
                                          ctypes.POINTER(ctypes.c_size_t)]
        k32.ReadProcessMemory.restype = w.BOOL
        nt.NtQueryInformationProcess.argtypes = [w.HANDLE, ctypes.c_int, ctypes.c_void_p, w.ULONG, ctypes.POINTER(w.ULONG)]
        nt.NtQueryInformationProcess.restype = ctypes.c_long
        _API = (k32, nt)
    return _API


def _snapshot():
    """[(pid, exe name)] of every process (Toolhelp32)."""
    k32, _ = _api()
    snap = k32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if not snap or snap == INVALID_HANDLE:
        raise OSError(ctypes.get_last_error(), 'CreateToolhelp32Snapshot failed')
    out = []
    try:
        entry = _Entry()
        entry.dwSize = ctypes.sizeof(_Entry)
        more = k32.Process32FirstW(snap, ctypes.byref(entry))
        while more:
            out.append((int(entry.th32ProcessID), entry.szExeFile))
            more = k32.Process32NextW(snap, ctypes.byref(entry))
    finally:
        k32.CloseHandle(snap)
    return out


def _image(k32, handle):
    from ctypes import wintypes as w
    size = w.DWORD(32768)
    buffer = ctypes.create_unicode_buffer(size.value)
    return buffer.value if k32.QueryFullProcessImageNameW(handle, 0, buffer, ctypes.byref(size)) else ''


def _command_line_info(nt, handle):
    """The command line by ProcessCommandLineInformation (a UNICODE_STRING followed by its text), or None."""
    from ctypes import wintypes as w
    length = w.ULONG(0)
    nt.NtQueryInformationProcess(handle, PROCESS_COMMAND_LINE_INFORMATION, None, 0, ctypes.byref(length))
    if not 0 < length.value < (1 << 20):
        return None
    buffer = ctypes.create_string_buffer(length.value)
    if nt.NtQueryInformationProcess(handle, PROCESS_COMMAND_LINE_INFORMATION, buffer, length, ctypes.byref(length)):
        return None
    text = _Unicode.from_buffer(buffer)
    if not text.Buffer or text.Length == 0:
        return ''
    return ctypes.wstring_at(text.Buffer, text.Length // 2)


def _read(k32, handle, address, size):
    buffer = ctypes.create_string_buffer(size)
    done = ctypes.c_size_t(0)
    if not k32.ReadProcessMemory(handle, ctypes.c_void_p(address), buffer, size, ctypes.byref(done)) or done.value != size:
        return None
    return buffer.raw


def _command_line_peb(k32, nt, handle):
    """The command line read from the process's PEB (64-bit layout: ProcessParameters at +0x20, CommandLine at +0x70),
    or None: for a Wine that lacks ProcessCommandLineInformation."""
    basic = _Basic()
    from ctypes import wintypes as w
    if nt.NtQueryInformationProcess(handle, 0, ctypes.byref(basic), ctypes.sizeof(basic), ctypes.byref(w.ULONG(0))):
        return None
    if not basic.PebBaseAddress or ctypes.sizeof(ctypes.c_void_p) != 8:
        return None
    raw = _read(k32, handle, basic.PebBaseAddress + 0x20, 8)
    params = int.from_bytes(raw, 'little') if raw else 0
    head = _read(k32, handle, params + 0x70, 16) if params else None
    if not head:
        return None
    length, address = int.from_bytes(head[0:2], 'little'), int.from_bytes(head[8:16], 'little')
    if not address or not length:
        return ''
    text = _read(k32, handle, address, length)
    return text.decode('utf-16-le', 'replace') if text else None


def processes(names=None, snapshot=None):
    """[(pid, exe name, executable path, command line)] of the running processes, those named in `names` only (lower
    case, e.g. {'x4.exe'}) when given. A process this user cannot open has '' for path and command line (WMI shows
    those too, but they are never X4 Online's own). snapshot: a test's stand-in for the Toolhelp list."""
    k32, nt = _api()
    out = []
    for pid, name in (snapshot or _snapshot)():
        if names is not None and name.lower() not in names:
            continue
        path = command = ''
        handle = k32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid) if pid else None
        if handle:
            try:
                path = _image(k32, handle)
                command = _command_line_info(nt, handle)
            finally:
                k32.CloseHandle(handle)
        if command is None and pid:
            handle = k32.OpenProcess(PROCESS_QUERY_INFORMATION | PROCESS_VM_READ, False, pid)
            if handle:
                try:
                    command = _command_line_peb(k32, nt, handle)
                    path = path or _image(k32, handle)
                finally:
                    k32.CloseHandle(handle)
        out.append((pid, name, path, command or ''))
    return out


def as_started(path, command):
    """The path a program was started by, which is what WMI tells: a game view reached through a junction is found by
    that name. Windows itself gives the path behind the junction."""
    word = re.match(r'\s*(?:"([^"]+)"|(\S+))', command or '')
    said = (word.group(1) or word.group(2)) if word else ''
    if path and os.path.isabs(said) and os.path.normcase(os.path.realpath(said)) == os.path.normcase(path):
        return said
    return path


def listed(names):
    """processes(names) for the launcher on Windows, or None when Windows gave no list: 'not known', never an error.
    None too where a test stands in for subprocess.run: its text is the list then."""
    if sys.platform != 'win32' or subprocess.run is not _ORIG_SUBPROCESS_RUN:
        return None
    try:
        everything = _snapshot()
        if not everything:   # this process itself is always in it
            return None
        return [(pid, name, as_started(path, command), command) for pid, name, path, command in processes(names, lambda: everything)]
    except Exception:   # noqa: BLE001 - whatever fails here, the caller asks another way
        return None


ASK_S = 30   # a WMI that is broken may never answer


def asked(command, timeout=ASK_S, late=False):
    """What tasklist or PowerShell prints, or None when nobody can say: the program is missing, fails without a word or
    does not answer in `timeout` seconds. late: that last one is the caller's (subprocess.TimeoutExpired)."""
    try:
        done = subprocess.run(command, capture_output=True, text=True, errors='replace', timeout=timeout,
                              creationflags=getattr(subprocess, 'CREATE_NO_WINDOW', 0))
    except subprocess.TimeoutExpired:
        if late:
            raise
        return None
    except (OSError, subprocess.SubprocessError):
        return None
    text = done.stdout or ''
    return None if not text.strip() and getattr(done, 'returncode', 0) else text


# ---- the replacements: the same answers as the Windows versions ----

def x4_executables():
    """game.x4_executables: [(pid, executable path)] of every X4.exe."""
    return [(pid, path) for pid, _name, path, _command in processes({'x4.exe'}) if path]


def x4_command_rows():
    return [(pid, command) for pid, _name, _path, command in processes({'x4.exe'})]


def running_profiles():
    """profile.running_profiles: {profile id: pid} of the X4s started with -personalfolderid."""
    from . import profile
    found = {}
    for pid, command in x4_command_rows():
        match = profile.PROFILE_ARGUMENT.search(command)
        if match and profile.X4_COMMAND.search(command):
            found[int(match.group(1))] = int(pid)
    return found


def x4_running():
    """session.x4_running / steamplay.x4_running: whether any X4.exe runs."""
    return any(name.lower() == 'x4.exe' for _pid, name in _snapshot())


def other_clients(timeout=None):
    """session.other_clients: [(pid, is a launcher client)] of the running X4s."""
    from . import ownsettings
    out = []
    for pid, command in x4_command_rows():
        match = re.search(r'-personalfolderid\s+(\d+)', command)
        out.append((pid, bool(match) and ownsettings.ours(match.group(1))))
    return out


def steam_pids():
    """steam.steam_pids: the pids of steam.exe."""
    return [pid for pid, name in _snapshot() if name.lower() == 'steam.exe']


def steam_running(tasklist=None):
    """steamlib.steam_running: True while steam.exe runs (a given tasklist text: as the Windows version reads it)."""
    if tasklist is not None:
        return 'steam.exe' in tasklist.lower()
    try:
        return bool(steam_pids())
    except OSError:
        return True   # unknown: as if it ran (nothing is written), as the Windows version


def helper_pids(kit):
    """steamplay.helper_pids: the pythonw/python processes running this kit's helper.pyw, this process left out."""
    from . import steamplay
    script = os.path.normcase(os.path.normpath(str(Path(kit) / 'helper.pyw')))
    pids = []
    try:
        rows = processes({'pythonw.exe', 'python.exe'})
    except OSError:
        return []
    for pid, _name, _path, command in rows:
        words = steamplay.command_words(command)
        if pid != os.getpid() and len(words) == 2 and os.path.normcase(os.path.normpath(words[1])) == script:
            pids.append(pid)
    return pids


def x4_list(timeout=None):
    """steamplay.x4_list: [(pid, executable path, command line)] of every X4.exe."""
    return [(pid, path, command) for pid, _name, path, command in processes({'x4.exe'})]


def running_commands(clients=None):
    """steamplay.running_commands: 'executable command line' of every running X4."""
    return [line for line in (f'{path} {command}' for _pid, _name, path, command in processes({'x4.exe'}))
            if line.strip()]


def x4_command_lines():
    """hangstacks.x4_command_lines: {pid: command line} of every X4.exe."""
    return dict(x4_command_rows())


def firewall_rule(executable=None):
    """netplay.firewall_rule: no Windows Firewall in a bottle (macOS's own firewall asks for Wine by itself)."""
    return None


# ---- a game view's removal: one more guard under Wine ----

def _identity(path):
    info = os.stat(path)
    return (info.st_dev, info.st_ino) if info.st_ino else None


def game_identities(game):
    """The file identities of the game folder, its folders and its extensions' folders: what a view links to."""
    game = Path(game)
    out = set()
    for folder in [game, *(e for e in game.iterdir() if e.is_dir()),
                   *((e for e in (game / 'extensions').iterdir() if e.is_dir()) if (game / 'extensions').is_dir() else ())]:
        try:
            ident = _identity(folder)
        except OSError:
            continue
        if ident:
            out.add(ident)
    return out


def guarded_is_link(original, marker_name):
    """game.is_link_or_reparse, and also True for a folder of a view that is one of the game's own folders (a link
    whose attributes a Wine does not report): such a folder is unlinked, never entered."""
    cache = {}

    def is_link_or_reparse(path):
        if original(path):
            return True
        path = Path(path)
        try:
            if not path.is_dir():
                return False
            ident = _identity(path)
        except OSError:
            return False
        for parent in path.parents:
            marker = parent / marker_name
            if marker.is_file():
                game = marker.read_text(encoding='utf-8', errors='replace').strip()
                if game not in cache:
                    cache[game] = game_identities(game) if game and Path(game).is_dir() else set()
                return ident is not None and ident in cache[game]
        return False
    is_link_or_reparse.wineplat = True
    return is_link_or_reparse


# (module, function): every function install() replaces; tests/test_wineplat.py checks they exist with these parameters
REPLACED = {
    ('game', 'x4_executables'): (), ('profile', 'running_profiles'): (), ('session', 'x4_running'): (),
    ('session', 'other_clients'): ('timeout',), ('steam', 'steam_pids'): (), ('steamlib', 'steam_running'): ('tasklist',),
    ('steamplay', 'x4_running'): (), ('steamplay', 'helper_pids'): ('kit',), ('steamplay', 'x4_list'): ('timeout',),
    ('steamplay', 'running_commands'): ('clients',), ('hangstacks', 'x4_command_lines'): (),
    ('netplay', 'firewall_rule'): ('executable',), ('game', 'is_link_or_reparse'): ('path',),
}

_installed = False


def _swap_defaults(module, old, new):
    """Default arguments that hold the old function (steamplay's helpers take running=x4_running) get the new one."""
    for value in vars(module).values():
        functions = [value] if callable(value) and hasattr(value, '__defaults__') else []
        if isinstance(value, type):
            functions += [f for f in vars(value).values() if hasattr(f, '__defaults__')]
        for function in functions:
            if function.__defaults__ and any(d is old for d in function.__defaults__):
                function.__defaults__ = tuple(new if d is old else d for d in function.__defaults__)
            if function.__kwdefaults__ and any(d is old for d in function.__kwdefaults__.values()):
                function.__kwdefaults__ = {k: new if d is old else d for k, d in function.__kwdefaults__.items()}


def install():
    """Put the Wine versions in place (once per process)."""
    global _installed
    if _installed:
        return
    _installed = True
    from . import game, hangstacks, netplay, profile, session, steam, steamlib, steamplay
    modules = {'game': game, 'hangstacks': hangstacks, 'netplay': netplay, 'profile': profile, 'session': session,
               'steam': steam, 'steamlib': steamlib, 'steamplay': steamplay}
    new = {('game', 'is_link_or_reparse'): guarded_is_link(game.is_link_or_reparse, game.MARKER)}
    for key in REPLACED:
        if key not in new:
            new[key] = globals()[key[1]]
    for (module_name, name), function in new.items():
        module = modules[module_name]
        old = getattr(module, name)
        setattr(module, name, function)
        for other in modules.values():
            _swap_defaults(other, old, function)


# ---- the self test the Mac install script runs in the bottle ----

def selftest(folder=None, out=print):
    """What X4 Online needs from this Wine, one line per check ('OK name: ...' or 'FAIL name: ...'); 0 when all pass."""
    import shutil
    import tempfile
    from . import game
    failures = 0

    def report(ok, name, text):
        nonlocal failures
        failures += 0 if ok else 1
        out(f"{'OK' if ok else 'FAIL'} {name}: {text}")

    report(True, 'platform', f'wine {wine_version() or "(not Wine)"}; Python {sys.version.split()[0]}; {sys.executable}')
    base = Path(folder) if folder else Path(tempfile.gettempdir())
    root = base / f'x4online-selftest-{os.getpid()}'
    try:
        fake_game, view = root / 'game', root / 'view'
        (fake_game / 'data').mkdir(parents=True)
        (fake_game / 'extensions' / 'ego_dlc_test').mkdir(parents=True)
        (fake_game / 'extensions' / 'ego_dlc_test' / 'content.xml').write_text('<content id="ego_dlc_test"/>', encoding='utf-8')
        (fake_game / 'data' / 'kept.txt').write_text('kept', encoding='utf-8')
        (fake_game / 'X4.exe').write_bytes(b'MZ not a game')
        try:
            game.create_view(fake_game, view)
            through = (view / 'data' / 'kept.txt').read_text(encoding='utf-8')
            report(through == 'kept', 'view', f'junction + hard link made, read through: {through!r}')
        except (OSError, SystemExit) as error:
            report(False, 'view', f'a game view could not be made ({error}): Wine needs reparse points (Wine 10.19 or '
                                  'newer, CrossOver 26 or newer)')
        if view.exists():
            linked = game.is_link_or_reparse(view / 'data')
            report(linked, 'link', 'the view\'s folder is seen as a link' if linked else
                   'the view\'s folder looks like a plain folder: removal would enter it')
            try:
                game.remove_view(view)
                report(True, 'remove', 'view removed')
            except (OSError, SystemExit) as error:
                report(False, 'remove', f'the view could not be removed ({error})')
            whole = (fake_game / 'data' / 'kept.txt').is_file() and (fake_game / 'X4.exe').is_file()
            report(whole, 'target', 'the game folder is untouched' if whole else 'THE TARGET LOST FILES')
        try:
            rows = processes()
            own = next((row for row in rows if row[0] == os.getpid()), None)
            ok = own is not None and 'selftest' in own[3] and own[2].lower().endswith('.exe')
            report(ok, 'processes', f'{len(rows)} processes; own: {own!r}')
        except OSError as error:
            report(False, 'processes', f'the process list failed ({error})')
    finally:   # every link a failed check may leave in root points into root's own stand-in game: safe to delete
        shutil.rmtree(root, ignore_errors=True)
    return 1 if failures else 0


def main(argv=None):
    import argparse
    from . import console
    console.guard()
    parser = argparse.ArgumentParser(prog='wineplat', description=__doc__.splitlines()[0])
    sub = parser.add_subparsers(dest='command', required=True)
    test = sub.add_parser('selftest', help=f'check what {MOD_NAME} needs from this Wine')
    test.add_argument('--dir', help='where the test folder is made (default: the temporary folder)')
    sub.add_parser('version', help="Wine's version, or nothing outside Wine")
    args = parser.parse_args(argv)
    if args.command == 'version':
        print(wine_version() or '')
        return 0
    return selftest(args.dir)
