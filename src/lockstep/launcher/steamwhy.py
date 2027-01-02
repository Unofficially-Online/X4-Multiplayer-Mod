"""Why a directly started X4 does not reach a Steam that runs (28 Dec 2026, a player's pictures).

X4 then shows a box of its own, 'X4 - Startup error', and waits for its OK. Our window went on saying 'X4 is still loading
its menu' beside it. Now the box is seen at once (menuwait.MenuWait.look), its text is in the launcher's log and the window
says what to do. The text ends with 'Steam error message: ...': empty when X4 found no Steam at all (steam.reach: no pid in
the registry, or a process Windows does not let it open), Steam's own reason when Steam refused it later.

steam.status() asks before the start; between that and X4's own look things may change, so each start writes down how both
run, and once more when the box stands (row). Read only: nothing of Steam or of this PC is changed. X4 from GOG, and a
launcher that is no Windows program: nothing to say."""
import os
import re
import sys
import time

from . import lobby, shop, steam, wineplat
from .modname import MOD_NAME

BOX = 'X4 - Startup error'
CRASHED = 'X4 - Error'   # X4's own question whether its crash may go to Egosoft: it can come behind the OK in that box
TEXT_MAX = 700
ADMIN, USER, CLOSED = 'administrator', 'user', 'closed'   # closed: Windows lets this launcher not look at that process
DENIED = 5
FILETIME_1970 = 116444736000000000
LEFT = 'X4 does not reach Steam'
CLOSE = 'Close Steam completely (in its menu: Steam, Exit), '


def refused(level, always, then):
    """What to do when Windows does not open Steam for X4. level: Steam's, as far as it is known; always: steam.always_admin.
    Nobody reads that he started Steam as administrator: the first player of this said he never does (28 Dec)."""
    if level == USER:
        return (f'Windows does not let X4 look at Steam, though Steam has no more rights than {MOD_NAME} here: another program, a '
                f'virus scanner for example, may guard it. {CLOSE}start it again, then {then}. If it says the same again, please '
                'send us a report.')
    higher = f'Steam has more rights than {MOD_NAME} on this PC, so X4 cannot reach it. '
    if always:
        return (f"{higher}Windows starts Steam as administrator each time: right-click Steam's icon, Properties, Compatibility"
                f"{', Change settings for all users' if always == 'all' else ''}, and take out the tick at 'Run this program as "
                f"an administrator'. {CLOSE}start it again, then {then}.")
    return (f'{higher}That also happens without your doing, when an installer or another program started Steam. {CLOSE}start it '
            f'again from the Start menu, then {then}. If it says the same again, restart this PC.')


def one_line(text):
    return ' '.join(str(text or '').split())


def box(pid, title=BOX):
    """The text of X4's own startup box (or of its box called `title`) while process `pid` shows one, else None."""
    named = title
    if sys.platform != 'win32':
        return None
    import ctypes
    from ctypes import wintypes as W
    user = ctypes.WinDLL('user32', use_last_error=True)
    each_type = ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    user.EnumWindows.argtypes = [each_type, W.LPARAM]
    user.EnumChildWindows.argtypes = [W.HWND, each_type, W.LPARAM]
    user.GetWindowThreadProcessId.argtypes = [W.HWND, ctypes.POINTER(W.DWORD)]
    user.GetWindowTextW.argtypes = [W.HWND, W.LPWSTR, ctypes.c_int]
    user.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, W.WPARAM, W.LPWSTR, W.UINT, W.UINT, ctypes.POINTER(ctypes.c_size_t)]
    found, texts = [], []

    def window(handle, _):
        owner, title = W.DWORD(), ctypes.create_unicode_buffer(128)
        user.GetWindowThreadProcessId(handle, ctypes.byref(owner))
        if owner.value == pid and user.GetWindowTextW(handle, title, 128) and title.value.startswith(named):
            found.append(handle)
        return True

    def part(handle, _):
        text, done = ctypes.create_unicode_buffer(TEXT_MAX), ctypes.c_size_t()
        user.SendMessageTimeoutW(handle, 0x000D, TEXT_MAX, text, 0x0002, 300, ctypes.byref(done))   # WM_GETTEXT, ABORTIFHUNG
        texts.append(text.value)
        return True
    user.EnumWindows(each_type(window), 0)
    if not found:
        return None
    user.EnumChildWindows(found[0], each_type(part), 0)
    return max(texts, key=len, default='')   # beside it: the icon (no text) and the OK button


def token(pid):
    """(level, the user's id as bytes) of a process: ADMIN, USER, CLOSED or None. The id is compared, never shown."""
    import ctypes
    from ctypes import wintypes as W
    kernel, advapi = ctypes.WinDLL('kernel32', use_last_error=True), ctypes.WinDLL('advapi32', use_last_error=True)
    kernel.OpenProcess.restype, kernel.OpenProcess.argtypes = W.HANDLE, [W.DWORD, W.BOOL, W.DWORD]
    kernel.CloseHandle.argtypes = [W.HANDLE]
    advapi.OpenProcessToken.argtypes = [W.HANDLE, W.DWORD, ctypes.POINTER(W.HANDLE)]
    advapi.GetTokenInformation.argtypes = [W.HANDLE, ctypes.c_int, ctypes.c_void_p, W.DWORD, ctypes.POINTER(W.DWORD)]
    advapi.GetLengthSid.argtypes = [ctypes.c_void_p]

    def sid(handle, what):   # TOKEN_USER and TOKEN_MANDATORY_LABEL both begin with the pointer to their SID
        data, size = ctypes.create_string_buffer(256), W.DWORD()
        if not advapi.GetTokenInformation(handle, what, data, 256, ctypes.byref(size)):
            return b''
        at = ctypes.c_void_p.from_buffer(data).value
        return ctypes.string_at(at, advapi.GetLengthSid(at))

    def refused():
        return (CLOSED if ctypes.get_last_error() == DENIED else None), b''
    process = kernel.OpenProcess(0x1000, False, pid)   # PROCESS_QUERY_LIMITED_INFORMATION
    if not process:
        return refused()
    try:
        handle = W.HANDLE()
        if not advapi.OpenProcessToken(process, 0x0008, ctypes.byref(handle)):   # TOKEN_QUERY
            return refused()
        try:
            level = sid(handle, 25)[-4:]   # TokenIntegrityLevel: the SID's last number, 0x2000 usual, 0x3000 administrator
            return (None if not level else ADMIN if int.from_bytes(level, 'little') >= 0x3000 else USER), sid(handle, 1)
        finally:
            kernel.CloseHandle(handle)
    finally:
        kernel.CloseHandle(process)


def same_desktop(pid):
    """Whether that process belongs to this Windows sign-in (another person may be signed in beside this one)."""
    import ctypes
    ours, its = ctypes.c_ulong(), ctypes.c_ulong()
    ask = ctypes.WinDLL('kernel32').ProcessIdToSessionId
    return ours.value == its.value if ask(os.getpid(), ctypes.byref(ours)) and ask(pid, ctypes.byref(its)) else None


def tried(call, *args):
    try:
        return call(*args)
    except Exception:   # noqa: BLE001 - a fact nobody can read stops no start
        return None


def facts():
    """What decides whether X4 reaches Steam, or None where that is no question. Each fact: None when it cannot be read."""
    if sys.platform != 'win32' or shop.HERE == shop.GOG:
        return None
    listed = tried(wineplat.listed, {'steam.exe'})   # no tasklist here: where Windows' own list fails it may take 30 s
    registered = tried(steam.registered_pid)
    seen = dict(runs=None if listed is None else bool(listed), steam=None, ours=(tried(token, os.getpid()) or (None,))[0],
                user=None, desktop=None, registered=None, up=None, answers=None, always=None)
    if listed:
        pids = [row[0] for row in listed]
        pid = registered if registered in pids else pids[0]
        level, person = tried(token, pid) or (None, b'')
        _ours, me = tried(token, os.getpid()) or (None, b'')
        made = (tried(lobby.process_identity, pid) or (0,))[0]
        seen.update(steam=level, user=person == me if person and me else None, desktop=tried(same_desktop, pid),
                    registered=None if registered is None else registered in pids,
                    answers=None if registered is None else steam.reach(registered), always=tried(steam.always_admin),
                    up=max(0, int(time.time() - (made - FILETIME_1970) / 1e7)) if made else None)
    return seen


def row(seen):
    """One line of the launcher's log; no name, no id."""
    if seen is None:
        return 'no Steam to look at here'

    def say(value, yes='yes', no='no'):
        return '?' if value is None else yes if value else no
    if not seen['runs']:
        return f'Steam runs={say(seen["runs"])}; X4 Online level={seen["ours"] or "?"}'
    return (f'Steam level={seen["steam"] or "?"} user={say(seen["user"], "same", "other")} '
            f'desktop={say(seen["desktop"], "same", "other")} registered={say(seen["registered"])} '
            f'answers={seen["answers"] or "?"} always admin={say(seen["always"], seen["always"])} '
            f'up={"?" if seen["up"] is None else seen["up"]}s; '
            f'X4 Online level={seen["ours"] or "?"}')


def words(text, seen):
    """What the window says to X4's box: (its first line, what to do, whether 'Start X4 again' helps)."""
    text, seen = one_line(text), seen or {}
    low = text.lower()
    if text and 'steam' not in low:
        return 'X4 stopped with a message', f'X4 says: "{text[:180]}" Press OK there, or start X4 again.', True
    if 'not owned' in low:
        return LEFT, ('X4 says that the account signed in to Steam does not own X4. Sign in to Steam with the account that '
                      'owns it, then start X4 again.'), True
    if seen.get('runs') is False:
        return LEFT, 'Steam was closed. Start Steam and sign in, then start X4 again.', True
    level, ours = seen.get('steam'), seen.get('ours')
    other = LEFT, ('Steam was started by another Windows user of this PC. Close it there, start Steam here and sign in, then '
                   'start X4 again.'), True
    if seen.get('desktop') is False and seen.get('user') is not True:
        return other
    if ours == ADMIN and level == USER:   # a second X4 of this launcher would run at the same level
        return LEFT, (f"{MOD_NAME} runs as administrator and Steam does not: X4 cannot reach it then. Press OK in X4's message, "
                      "then start the mod with its icon, without 'Run as administrator'."), False
    if ours == USER and (level in (ADMIN, CLOSED) or seen.get('answers') == steam.REFUSED):
        return LEFT, refused(level, seen.get('always'), 'start X4 again'), True
    if seen.get('user') is False:
        return other
    if 'connecttoglobaluser' in low:   # Steam's own word; its registry's ActiveUser says 0 for people who are signed in, too
        return LEFT, 'Steam is open, but nobody is signed in to it yet. Sign in to Steam, then start X4 again.', True
    return LEFT, (f'Steam is open, but it does not answer X4. {CLOSE}start it again '
                  "and wait for your library, then start X4 again. Start neither of them with 'Run as administrator'."), True
