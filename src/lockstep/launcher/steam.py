"""Steam client lookup for directly started X4 clients.

X4's steam_api64.dll finds the running client through
HKCU\\Software\\Valve\\Steam\\ActiveProcess (pid, SteamClientDll64). Current Steam
clients can leave pid at 0; then every directly started X4 stops with "Steam client
is required" and only Steam's own launch works, which allows one instance. The
launcher never writes that key itself: `x4ls steam-fix` is a separate command the
user runs, recording the old value so `x4ls steam-fix --restore` can put it back.

X4 from GOG (shop.HERE) has no steam_api64.dll and asks no Steam: status() says so at
once, and its environment names no Steam app.
"""
import json
import os
from pathlib import Path
import re
import sys

from . import shop, wineplat
from .modname import MOD_NAME

KEY = r'Software\Valve\Steam\ActiveProcess'
APP_ID = '392160'
YES, REFUSED, GONE = 'yes', 'refused', 'gone'   # reach(): what X4 will find
LAYERS = r'Software\Microsoft\Windows NT\CurrentVersion\AppCompatFlags\Layers'
NOT_HERE = (f'Steam runs, but not yet for this Windows user. Wait until it shows your library, then start {MOD_NAME} again. If '
            'another Windows user of this PC started it: close it there and start it here.')


def steam_pids():
    """The pids of steam.exe, or None when nobody can say which programs run on this PC."""
    known = wineplat.listed({'steam.exe'})
    if known is not None:
        return [row[0] for row in known]
    out = wineplat.asked(['tasklist', '/FI', 'IMAGENAME eq steam.exe', '/FO', 'CSV', '/NH'])
    return None if out is None else [int(pid) for pid in re.findall(r'(?im)^"steam\.exe","(\d+)"', out)]


def registered_pid():
    import winreg
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY) as key:
        return int(winreg.QueryValueEx(key, 'pid')[0])


def reach(pid):
    """What X4's steam_api64.dll will find at the registered pid (SteamAPI_IsSteamRunning, which X4 asks first): it opens that
    process with PROCESS_QUERY_INFORMATION, and X4 stops with "Steam client is required" when Windows refuses. Windows does
    so when Steam runs as administrator and X4 does not. None: not known here."""
    if sys.platform != 'win32':
        return None
    try:
        import ctypes
        kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        kernel.OpenProcess.restype, kernel.OpenProcess.argtypes = ctypes.c_void_p, [ctypes.c_uint, ctypes.c_int, ctypes.c_uint]
        kernel.GetExitCodeProcess.argtypes = [ctypes.c_void_p, ctypes.POINTER(ctypes.c_ulong)]
        kernel.CloseHandle.argtypes = [ctypes.c_void_p]
        handle = kernel.OpenProcess(0x0400, 0, pid)
        if not handle:
            return REFUSED if ctypes.get_last_error() == 5 else GONE   # ERROR_ACCESS_DENIED
        code = ctypes.c_ulong()
        runs = kernel.GetExitCodeProcess(handle, ctypes.byref(code)) and code.value == 259   # STILL_ACTIVE
        kernel.CloseHandle(handle)
        return YES if runs else GONE
    except Exception:   # noqa: BLE001 - what cannot be found out stops nobody
        return None


def always_admin():
    """Whether Windows starts Steam as administrator each time: the tick in a program's Properties (Compatibility), which a
    player may have set years ago. 'user': this user's tick, 'all': everybody's, '' none, None not known. Read only."""
    if sys.platform != 'win32':
        return None
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, r'Software\Valve\Steam') as key:
            exe = str(winreg.QueryValueEx(key, 'SteamExe')[0]).replace('/', '\\')
        for root, whose in ((winreg.HKEY_CURRENT_USER, 'user'), (winreg.HKEY_LOCAL_MACHINE, 'all')):
            try:
                with winreg.OpenKey(root, LAYERS, 0, winreg.KEY_READ | winreg.KEY_WOW64_64KEY) as key:
                    if 'RUNASADMIN' in str(winreg.QueryValueEx(key, exe)[0]).upper():
                        return whose
            except FileNotFoundError:   # no such list, or Steam is not in it
                continue
        return ''
    except Exception:   # noqa: BLE001 - it only makes the words better
        return None


def refused_words(pid):
    from . import steamwhy   # it reads this module
    level = (steamwhy.tried(steamwhy.token, pid) or (None,))[0]
    return steamwhy.refused(level, always_admin(), f'start {MOD_NAME} again')


def closed_to_us():
    """The player's words when an X4 started from here could not open the Steam of this Windows user, else None. No list of
    programs is asked for: X4 waits for this answer (steamplay.HelperBackend.start_refusal)."""
    if sys.platform != 'win32' or shop.HERE == shop.GOG:
        return None
    try:
        pid = registered_pid()
    except FileNotFoundError:
        return NOT_HERE
    except (OSError, TypeError, ValueError):
        return None
    return refused_words(pid) if reach(pid) == REFUSED else None


def status():
    """(ok, message): whether a directly started X4 can reach the Steam client. What cannot be found out stops nobody:
    X4 itself says when Steam is missing. Asked after the X4 folder was found (game.install_of): GOG's X4 needs none."""
    if shop.HERE == shop.GOG:
        return True, 'not needed: this X4 is from GOG.'
    running = steam_pids()
    if running is None:
        return True, 'Whether Steam runs could not be found out; X4 is started all the same.'
    if not running:
        return False, 'Steam is not running. Start Steam and log in first.'
    try:
        pid = registered_pid()
    except FileNotFoundError:   # X4 reads the same entry of the same Windows user: it would find no Steam
        return False, NOT_HERE
    except (OSError, TypeError, ValueError) as error:
        return True, f'Steam runs as pid {running[0]}; its registered pid could not be read ({error}).'
    if pid in running:
        if reach(pid) == REFUSED:
            return False, refused_words(pid)
        return True, f'Steam pid {pid} is registered.'
    return False, (f'Steam runs as pid {running[0]} but ActiveProcess pid is {pid}; directly started X4 '
                   'clients will fail with "Steam client is required". Run: x4ls steam-fix '
                   '(and x4ls steam-fix --restore when done).')


def fix(state_file: Path):
    """Register the running Steam pid; keep the previous value in state_file."""
    import winreg
    running = steam_pids()
    if running is None or len(running) != 1:
        raise SystemExit(f'expected exactly one steam.exe, found {running}')
    previous = registered_pid()
    if not state_file.exists():
        state_file.parent.mkdir(parents=True, exist_ok=True)
        state_file.write_text(json.dumps({'previous_pid': previous}) + '\n', encoding='utf-8')
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY, 0, winreg.KEY_SET_VALUE) as key:
        winreg.SetValueEx(key, 'pid', 0, winreg.REG_DWORD, running[0])
    return previous, running[0]


def restore(state_file: Path):
    import winreg
    if not state_file.exists():
        raise SystemExit('nothing to restore: no recorded steam-fix')
    previous = int(json.loads(state_file.read_text(encoding='utf-8'))['previous_pid'])
    with winreg.OpenKey(winreg.HKEY_CURRENT_USER, KEY, 0, winreg.KEY_SET_VALUE) as key:
        winreg.SetValueEx(key, 'pid', 0, winreg.REG_DWORD, previous)
    state_file.unlink()
    return previous


def client_environment():
    """The process environment plus the app id. Nothing else is copied from Steam. GOG's X4: the environment as it is."""
    if shop.HERE == shop.GOG:
        return dict(os.environ)
    return dict(os.environ, SteamAppId=APP_ID, SteamGameId=APP_ID)
