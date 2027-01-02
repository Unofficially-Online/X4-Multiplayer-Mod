"""Get a game's Steam Workshop mods for a joiner who said yes to the host's list (netjoin.mods_accepted, docs/MODS.md).

HOW X4 GETS WORKSHOP MODS (11 Dec 2026, X4 9.00 + hotfix, read from the game's code and seen on a player's PC): not
through Steam's own item install. Steam never downloads X4's items (no steamapps/workshop/content/392160, no download
job in Steam's workshop log); X4 does, ITSELF, once at each start, unless it is started with -noworkshopsync (every X4
of a session is):
- at its start, before the game's content loads, X4 shows its Workshop sync window and waits for it;
- it lists the account's subscribed X4 items (ISteamUGC user query "subscribed");
- each item not installed, or whose Steam update time differs from the lastupdate its content.xml carries, it downloads
  the old way (ISteamRemoteStorage UGCDownload of the item's one file, X4's own archive form) into
  extensions/ws_<id>/ of the folder X4 runs in, writes id="ws_<id>" and lastupdate into its content.xml, and renames the
  folder after the item's file name (extensions/after_the_fall);
- a dependency on an item that is not subscribed gets a stub extensions/ws_<id>/content.xml with error="6";
- the new items are part of that same start: no second start.
So ISteamUGC DownloadItem is not how X4 gets its items (Steam keeps no download of them), and a subscription alone
installs nothing until X4 starts from its own folder with its sync on.

THE BUTTON therefore does two things, on the player's own click each time:
1. SUBSCRIBE: a small child process (python -m lockstep.launcher.workshop) loads the steam_api64.dll of the player's own
   X4 folder (never one of ours), starts the Steam API as X4 (app 392160, the SteamAppId environment variable) and
   subscribes the player's account to each listed item (ISteamUGC::SubscribeItem; one that is subscribed already is
   only confirmed). What counts is the answer to that call (its EResult, fetched by its handle), never GetItemState:
   Steam does not mark X4's items there, not even one that X4's own sync fetched and keeps (30 Dec 2026: seven presses
   of players stood until they cancelled). Without an answer step 2 goes on all the same: X4 asks Steam itself which
   items the account has. It ends with SteamAPI_Shutdown. Nothing is ever unsubscribed.
2. X4 FETCHES THEM: X4 must start once from its own folder with its sync on. The page's X4 closes, and the launcher
   starts the player's own X4 from its folder (start_own_x4: X4.exe, the player's own profile); its Workshop sync
   installs the items while the launcher watches X4's extensions folder (wait_installed).
   - The lobby launcher (the X4 Online icon, Steam's Play): that X4 writes a log (SYNC_LOG); once it stands in its start
     menu its sync is over, it is closed, and X4 Online's X4 comes back on the Multiplayer page.
   - The X4 Online helper (the page of a Steam-started X4): that X4 stays, its page goes on.
   The page then offers Try again, or names what is still missing.

The child writes one JSON object per line: {"item", "step", "state", ...} while it works, then {"result": "ok",
"subscribed": [id, ...], "refused": {id: EResult}, "silent": [id, ...]} or {"result": "error", "why": ...}."""
import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import threading
import time

APP_ID = 392160
DLL_NAME = 'steam_api64.dll'
EXE_NAME = 'X4.exe'
UGC_ACCESSOR = 'SteamAPI_SteamUGC_v018'
UTILS_ACCESSOR = 'SteamAPI_SteamUtils_v010'
INTERFACE_VERSIONS = b'STEAMUGC_INTERFACE_VERSION018\x00\x00'
SUBSCRIBE_ANSWER = 1313      # the callback number of RemoteStorageSubscribePublishedFileResult_t (SubscribeAnswer)
POLL_S = 0.2
ANSWER_WAIT_S = 15           # Steam's answers to all subscriptions at most this long; then X4's own start tells
CHILD_WAIT_S = 90            # the child at most this long: Proton's start, Steam's, the answers
INSTALL_POLL_S = 2.0
INSTALL_WAIT_S = 20 * 60     # X4's start with its Workshop sync, at most this long
ITEM_MAX = 32
SYNC_LOG = 'x4online-mods.log'   # the log of the own X4 started for its sync, in the player's own profile; removed again
MENU_ROW = b'Entering startmenu'

# EResult (steamclientpublic.h): what a player reads for a subscription that Steam refused
SUBSCRIBED_RESULTS = (1, 29)   # OK; DuplicateRequest: it was subscribed
RESULT_WORDS = {
    3: 'Steam has no connection right now', 9: 'Steam does not have this Workshop item any more',
    10: 'Steam is busy right now', 15: 'Steam does not let this account subscribe to it',
    16: 'Steam did not answer in time', 17: 'Steam does not let this account subscribe to it',
    20: 'Steam\'s Workshop is not reachable right now', 21: 'Steam is not signed in',
    24: 'Steam does not let this account subscribe to it', 25: 'this Steam account has as many subscriptions as it may have',
    84: 'Steam was asked too often: wait a few minutes', 112: 'Steam does not let a limited account subscribe to it'}


def result_words(code):
    return RESULT_WORDS.get(code) or f'Steam\'s error {code}'


class WorkshopError(Exception):
    """items: what X4's sync did not bring (wait_installed), else empty."""

    def __init__(self, text, items=()):
        super().__init__(text)
        self.items = list(items)


class SubscribeAnswer(ctypes.Structure):
    _fields_ = [('result', ctypes.c_int32), ('item', ctypes.c_uint64)]


def dll_path(install):
    """The player's own steam_api64.dll beside X4.exe, or None (a copy without one: not a Steam copy)."""
    path = Path(install) / DLL_NAME
    return path if path.is_file() else None


class SteamUGC:
    """The few flat functions of the player's steam_api64.dll this needs. api: a stand-in with the same functions (tests)."""

    def __init__(self, dll=None, api=None):
        self.api = api
        self.ugc = self.utils = None
        if api is None:
            if dll is None:
                raise WorkshopError('no steam_api64.dll')
            self.api = ctypes.CDLL(str(dll))
            self.declare()

    def declare(self):
        api, u64, vp = self.api, ctypes.c_uint64, ctypes.c_void_p
        api.SteamInternal_SteamAPI_Init.argtypes = [ctypes.c_char_p, ctypes.c_char_p]
        api.SteamInternal_SteamAPI_Init.restype = ctypes.c_int
        getattr(api, UGC_ACCESSOR).argtypes = []
        getattr(api, UGC_ACCESSOR).restype = vp
        api.SteamAPI_ISteamUGC_SubscribeItem.argtypes = [vp, u64]
        api.SteamAPI_ISteamUGC_SubscribeItem.restype = u64
        api.SteamAPI_ISteamUGC_GetItemState.argtypes = [vp, u64]
        api.SteamAPI_ISteamUGC_GetItemState.restype = ctypes.c_uint32
        getattr(api, UTILS_ACCESSOR).argtypes = []
        getattr(api, UTILS_ACCESSOR).restype = vp
        api.SteamAPI_ISteamUtils_IsAPICallCompleted.argtypes = [vp, u64, ctypes.POINTER(ctypes.c_bool)]
        api.SteamAPI_ISteamUtils_IsAPICallCompleted.restype = ctypes.c_bool
        api.SteamAPI_ISteamUtils_GetAPICallResult.argtypes = [vp, u64, vp, ctypes.c_int, ctypes.c_int,
                                                              ctypes.POINTER(ctypes.c_bool)]
        api.SteamAPI_ISteamUtils_GetAPICallResult.restype = ctypes.c_bool
        api.SteamAPI_ISteamUtils_GetAPICallFailureReason.argtypes = [vp, u64]
        api.SteamAPI_ISteamUtils_GetAPICallFailureReason.restype = ctypes.c_int
        api.SteamAPI_RunCallbacks.argtypes = []
        api.SteamAPI_RunCallbacks.restype = None
        api.SteamAPI_Shutdown.argtypes = []
        api.SteamAPI_Shutdown.restype = None

    def start(self):
        error = ctypes.create_string_buffer(1024)
        result = self.api.SteamInternal_SteamAPI_Init(INTERFACE_VERSIONS, error)
        if result != 0:
            why = error.value.decode('utf-8', 'replace') if hasattr(error, 'value') else ''
            raise WorkshopError(f'Steam did not start for X4 (code {result}{": " + why if why else ""}): is Steam running '
                                'and signed in?')
        self.ugc = getattr(self.api, UGC_ACCESSOR)()
        self.utils = getattr(self.api, UTILS_ACCESSOR)()
        if not self.ugc or not self.utils:
            raise WorkshopError('Steam has no Workshop interface for X4 here')

    def stop(self):
        self.api.SteamAPI_Shutdown()

    def pump(self):
        self.api.SteamAPI_RunCallbacks()

    def state(self, item):
        """GetItemState: for the log only (module text)."""
        return int(self.api.SteamAPI_ISteamUGC_GetItemState(self.ugc, item))

    def subscribe(self, item):
        """The handle by which answer() knows the call."""
        return self.api.SteamAPI_ISteamUGC_SubscribeItem(self.ugc, item)

    def answer(self, call):
        """Steam's answer to a subscribe: None while there is none, (EResult, '') or (None, why the call itself failed)."""
        failed = ctypes.c_bool(False)
        if not call:
            return None, 'Steam did not take the call'
        if not self.api.SteamAPI_ISteamUtils_IsAPICallCompleted(self.utils, call, ctypes.byref(failed)):
            return None
        said = SubscribeAnswer()
        got = self.api.SteamAPI_ISteamUtils_GetAPICallResult(self.utils, call, ctypes.byref(said), ctypes.sizeof(said),
                                                             SUBSCRIBE_ANSWER, ctypes.byref(failed))
        if failed.value or not got:
            return None, f'the call failed ({self.api.SteamAPI_ISteamUtils_GetAPICallFailureReason(self.utils, call)})'
        return int(said.result), ''


def subscribe_all(steam, items, report=print, clock=time.monotonic, sleep=time.sleep, wait_s=ANSWER_WAIT_S):
    """Subscribe the player to every item (Workshop ids, ints) through `steam` (a started SteamUGC) and wait at most
    wait_s for Steam's answers. report(dict) for each step. Returns {'subscribed': [id], 'refused': {id: EResult},
    'silent': [id]} (silent: no answer; X4's own start shows whether it went through). Never unsubscribes; never asks for
    a download (X4 downloads its items itself: module text)."""
    began, calls = clock(), {}
    subscribed, refused, silent = [], {}, []
    for item in items:
        report({'item': str(item), 'step': 'subscribe', 'state': steam.state(item)})
        calls[item] = steam.subscribe(item)
    while calls:
        steam.pump()
        late = clock() - began > wait_s
        for item, call in list(calls.items()):
            said = steam.answer(call)
            if said is None and not late:
                continue
            del calls[item]
            code, why = said or (None, f'no answer within {wait_s} s')
            row = {'item': str(item), 'step': 'no answer', 'why': why, 'state': steam.state(item)}
            if code in SUBSCRIBED_RESULTS:
                subscribed.append(str(item))
                row.update(step='subscribed', why=f'EResult {code}')
            elif code is not None:
                refused[str(item)] = code
                row.update(step='refused', why=f'EResult {code}')
            else:
                silent.append(str(item))
            report(row)
        if calls:
            sleep(POLL_S)
    return {'subscribed': subscribed, 'refused': refused, 'silent': silent}


# ---- step 2: X4's own Workshop sync ----

def close_own_x4(process, wait_s=20):
    """End the own X4 that start_own_x4 started: its window is closed as by its player (X4 asks nothing then and ends in its
    own way, for it runs in the player's own profile); one that is still there after wait_s is killed."""
    from . import session
    if process.poll() is None and sys.platform == 'win32' and close_windows(process.pid):
        try:
            process.wait(wait_s)
        except subprocess.TimeoutExpired:
            pass
    if process.poll() is None:
        session.kill(process.pid)
        process.wait(30)


def close_windows(pid):
    """WM_CLOSE to this process's visible windows; how many there were."""
    from ctypes import wintypes
    user32, found = ctypes.windll.user32, []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(window, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(window):
            found.append(window)
        return True
    user32.EnumWindows(each, 0)
    for window in found:
        user32.PostMessageW(window, 0x10, 0, 0)
    return len(found)


def own_x4_command(install, log=False):
    """The player's own X4 as Steam's Play starts it without launch options: X4.exe of its folder, no switch (so its
    Workshop sync runs, in the player's own profile, where single-player X4 always runs). log: it writes SYNC_LOG."""
    return [str(Path(install) / EXE_NAME), *(['-skipintro', '-debug', 'scripts', '-logfile', SYNC_LOG] if log else [])]


def start_own_x4(install, popen=subprocess.Popen, log=False):
    """Start the player's own X4 from its folder (own_x4_command) with Steam's app id in its environment, as the
    launcher starts every X4 (steam.client_environment). Returns the process."""
    from . import linuxplat, steam
    install = Path(install)
    if not (install / EXE_NAME).is_file():
        raise WorkshopError(f'{install} has no {EXE_NAME}')
    command = own_x4_command(install, log)
    if linuxplat.proton_here():
        command = linuxplat.proton_command(linuxplat.setup(), command[0], command[1:])
    options = {'creationflags': 0x00000008 | 0x00000200} if sys.platform == 'win32' else {}   # detached, own group
    return popen(command, cwd=str(install), env=steam.client_environment(), **options)


def sync_logs(root=None):
    """The files SYNC_LOG in X4's profile folders (the own profile's folder has the player's Steam number)."""
    from . import profile
    return list((Path(root) if root else profile.documents()).glob(f'*/{SYNC_LOG}'))


def forget_sync_logs(root=None):
    for path in sync_logs(root):
        try:
            path.unlink()
        except OSError:   # an X4 still has it: the next time
            pass


def in_start_menu(since, root=None):
    """Whether the own X4 started with a SYNC_LOG at `since` (time.time) stands in its start menu: its sync is over."""
    for path in sync_logs(root):
        try:
            if path.stat().st_mtime >= since - 2 and MENU_ROW in path.read_bytes():
                return True
        except OSError:
            pass
    return False


def missing_items(install, wanted):
    """The items of wanted ([{workshop, version}]) that X4's extensions folder does not hold in that version (any
    version when the wanted one is ''), as mods.installed finds them: X4's own copies first."""
    from . import mods
    have = {entry['workshop']: entry for entry in mods.installed(install).values() if entry.get('workshop')}
    out = []
    for item in wanted:
        entry = have.get(str(item.get('workshop')))
        if entry is None or (item.get('version') and entry.get('version') != item.get('version')):
            out.append(item)
    return out


def stamps(install, wanted):
    """{item: lastupdate} of X4's installed copies of the wanted items ('' without one): X4's sync changes it only
    when it downloads the item."""
    from . import mods
    have = {entry['workshop']: entry for entry in mods.installed(install).values() if entry.get('workshop')}
    out = {}
    for item in wanted:
        entry = have.get(str(item.get('workshop')))
        out[str(item.get('workshop'))] = ((mods.content_tag(entry['path']) or {}).get('lastupdate', '')
                                          if entry is not None else '')
    return out


def wait_installed(install, wanted, process=None, on_wait=None, clock=time.monotonic, sleep=time.sleep,
                   wait_s=INSTALL_WAIT_S, over=None):
    """Wait until X4's Workshop sync has put every wanted item into X4's extensions folder: in the host's version, or
    freshly downloaded in another (Steam's item moved on since the host's copy: the joiner's compare then names the
    version). process: the X4 started for it (ending before that is a failure); on_wait(missing) each round.
    over(): X4's sync is over; with it the wait lasts until then, for X4 may still be fetching another item, and what is
    missing then stays missing. WorkshopError with the why and the items."""
    began = clock()
    before = stamps(install, wanted)
    while True:
        ended = process is not None and process.poll() is not None
        done = over is not None and (ended or over())
        now = stamps(install, wanted)
        missing = [item for item in missing_items(install, wanted)
                   if now.get(str(item.get('workshop')), '') in ('', before.get(str(item.get('workshop'))))]
        if not missing and (over is None or done):
            return
        if on_wait is not None and missing:
            on_wait(missing)
        if ended:
            raise WorkshopError('X4 closed before its Workshop sync had ' + ', '.join(names(missing)), missing)
        if done:
            raise WorkshopError('still missing after X4\'s Workshop sync: ' + ', '.join(names(missing)), missing)
        if clock() - began > wait_s:
            if not missing:
                return
            raise WorkshopError(f'X4\'s Workshop sync did not bring {", ".join(names(missing))} within '
                                f'{wait_s // 60} minutes', missing)
        sleep(INSTALL_POLL_S)


def names(items):
    return [str(item.get('name') or item.get('workshop')) for item in items]


# ---- the child process (step 1) ----

def child_main(argv):
    """python -m lockstep.launcher.workshop <X4 folder> <id> [<id> ...]: the child process (see the module text)."""
    if len(argv) < 2:
        print(json.dumps({'result': 'error', 'why': 'usage: <X4 folder> <id> ...'}), flush=True)
        return 2
    install, ids = Path(argv[0]), argv[1:]
    if len(ids) > ITEM_MAX or not all(i.isdigit() and 0 < len(i) <= 20 for i in ids):
        print(json.dumps({'result': 'error', 'why': 'bad Workshop ids'}), flush=True)
        return 2
    dll = dll_path(install)
    if dll is None:
        print(json.dumps({'result': 'error', 'why': f'{install} has no {DLL_NAME}: not a Steam copy of X4'}), flush=True)
        return 2
    os.environ['SteamAppId'] = str(APP_ID)
    os.environ['SteamGameId'] = str(APP_ID)
    try:
        steam = SteamUGC(dll)
        steam.start()
    except (OSError, AttributeError, WorkshopError) as error:
        print(json.dumps({'result': 'error', 'why': str(error)}), flush=True)
        return 1
    try:
        done = subscribe_all(steam, [int(i) for i in ids], report=lambda row: print(json.dumps(row), flush=True))
        print(json.dumps({'result': 'ok', **done}), flush=True)
        return 0
    finally:
        steam.stop()


NO_WINDOW = 0x08000000


def child_command(install, items):
    """(command, environment) of the child. Under Proton the kit's own Windows Python runs it beside X4, for only a Windows
    program can load X4's steam_api64.dll."""
    from . import linuxplat
    src = Path(__file__).resolve().parents[2]
    args = ['-m', 'lockstep.launcher.workshop', str(install), *[str(i) for i in items]]
    if linuxplat.proton_here():
        args[2] = 'Z:' + args[2].replace('/', '\\')
        command = linuxplat.proton_command(linuxplat.setup(), linuxplat.kit_folder() / 'python/python.exe', args, verb='run')
        env = linuxplat.proton_environment(linuxplat.setup())
        env.pop(linuxplat.PLATFORM_ENV, None)   # inside Wine this launcher is a Windows one
        return command, env
    return [sys.executable, *args], dict(os.environ, PYTHONPATH=str(src) + os.pathsep + os.environ.get('PYTHONPATH', ''))


def run_child(install, items, on_row=None, popen=subprocess.Popen, cancelled=None, wait_s=CHILD_WAIT_S):
    """The child for these items (Workshop ids) of this X4 folder: on_row(dict) for each of its lines. Returns its result
    (subscribe_all's; every item silent when it ended without one or took longer than wait_s). WorkshopError with the
    child's why, or 'cancelled'."""
    src = Path(__file__).resolve().parents[2]
    command, env = child_command(install, items)
    options = {'creationflags': NO_WINDOW} if sys.platform == 'win32' else {}
    proc = popen(command, cwd=str(src), stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True,
                 encoding='utf-8', errors='replace', env=env, **options)
    over = threading.Event()

    def watch():
        end = time.monotonic() + wait_s
        while not over.wait(0.2):
            if time.monotonic() > end or cancelled is not None and cancelled.is_set():
                proc.kill()
                return
    threading.Thread(target=watch, name='netplay-workshop-child', daemon=True).start()
    result = None
    try:
        for line in proc.stdout:
            try:
                row = json.loads(line)
            except ValueError:
                continue
            if not isinstance(row, dict):
                continue
            if 'result' in row:
                result = row
            elif on_row is not None:
                on_row(row)
        proc.wait()
    finally:
        over.set()
        if proc.poll() is None:
            proc.kill()
    if cancelled is not None and cancelled.is_set():
        raise WorkshopError('cancelled')
    if not result:
        return {'subscribed': [], 'refused': {}, 'silent': [str(i) for i in items]}
    if result.get('result') != 'ok':
        raise WorkshopError(str(result.get('why') or 'Steam refused'))
    return result


if __name__ == '__main__':
    sys.exit(child_main(sys.argv[1:]))
