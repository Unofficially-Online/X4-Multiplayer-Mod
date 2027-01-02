"""The helper behind "Play in Steam, then Multiplayer": no shortcut and no console for the player.

A kit with a server (tools/make_playtest_kit.py --server) holds a small menu extension (steam-menu/) and helper.pyw,
which runs this module without a window. The installer starts the helper and registers it to start with Windows.

- The helper copies the menu extension into X4's own extensions folder (x4mp_playtest_menu: one Lua file and its
  config; no Egosoft file is touched). An X4 that Steam starts then has Multiplayer in its main menu.
- That X4 runs the player's own profile, where a session must not run and cannot (its settings, its saves, no launch
  switches). The page there talks to this helper through named pipes, the one way out of X4's UI Lua that works with
  its protected UI mode on: the game opens \\\\.\\pipe\\x4mp-playtest-state (or -join) with loadfile, the helper answers
  every open with the state as a Lua table, and which pipe was opened is the request.
- On Join the helper answers "restart", the page quits X4, and the helper starts X4 again exactly as x4ls lobby does
  (the disposable profile, the kit's overlay and snapshot) with the join already chosen. The player sees X4 close and
  come back on the Multiplayer page, joined. When the session is over the helper waits for the next Join.

Nothing of the player's own profile, saves or settings is read or written. While the menu extension is installed X4
counts as modified, as with any extension; removing the installer removes it (helper.pyw --remove).

A release kit (release.json; tools/make_release_kit.py) has a helper of its own (NetHelper): its menu extension is
x4online_menu and its pipes x4online-*, so a playtest install and a release install live on one PC side by side. Its
page spells netplay's requests (docs/NETPLAY.md) through fixed pipes (tbegin, t0..tf, tend); listing games happens here,
in the Steam-started X4. Hosting and joining start X4 again in the disposable profile with the request already chosen
(x4ls lobby --request), where netplay's flow runs (netlobby.py), and they do it once: what that X4 needs is readied here
first, while the Steam-started X4 stays on its page with the progress (HostHandOver: the session found in the kit or
made beside that X4; JoinHandOver: the joined game's session downloaded and its overlay built). Then the page says X4
closes, X4 quits, and the lobby's X4 starts straight with the session. helper.pyw --play (Start menu "X4 Online
(play)") opens X4 in the multiplayer profile on the Multiplayer page, where hosting and joining need no restart.

Windows only. Everything the helper starts runs without a console window; problems are shown in a message box and
written to repo/.local/helper.log."""
import ctypes
from dataclasses import dataclass
import json
import os
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

from . import (console, fardrive, game, lobby, nethost, netjoin, netkit, netplay, netprep, perflog, progress, session, shop, steam,
               steamlib, steamwhy, wineplat)
from .modname import MOD_NAME, OLD_NAMES

PREFIX = '\\\\.\\pipe\\'
HIDDEN = 0x08000000   # CREATE_NO_WINDOW
WORKSHOP_QUIT_S = 6   # GETMODS: the page says why X4 closes this long before it quits


@dataclass(frozen=True)
class Identity:
    """The menu extension, pipes and names of one kind of kit: a playtest kit's or a release's. Each kind has its own,
    so that both can be installed on one PC (two menu extensions, two helpers, two Start-menu entries)."""
    menu_id: str
    pipe: str
    title: str   # what the player reads, and the name of the installed shortcuts
    lobby: str   # the page's lobby table in the menu's config.lua
    old_titles: tuple = ()   # the names older versions had: their shortcuts are still found and taken away

    def content(self):
        return ('<?xml version="1.0" encoding="utf-8"?>\n'
                f'<content id="{self.menu_id}" name="{self.title} (menu)" '
                'description="Adds Multiplayer to the main menu. The session itself runs in a separate, disposable profile." '
                f'author="{MOD_NAME}" version="100" date="2026-11-09" save="false">\n'
                '  <dependency version="900" />\n</content>\n')

    def ui(self):
        return ('<?xml version="1.0" encoding="utf-8"?>\n'
                f'<addon name="{self.menu_id}">\n  <environment type="menus">\n    <dependency name="ego_detailmonitor" />\n'
                '    <file name="ui/config.lua" />\n    <file name="ui/native_gate_lobby.lua" />\n  </environment>\n</addon>\n')

    def config(self):
        return f'X4LAN_CONFIG = {{enabled = false, lobby = {self.lobby}}}\n'


PLAYTEST = Identity('x4mp_playtest_menu', 'x4mp-playtest', 'X4 Multiplayer Playtest',
                    "{pipe = 'x4mp-playtest', server = true, title = 'Multiplayer (playtest)'}")
RELEASE = Identity('x4online_menu', 'x4online', MOD_NAME, "{pipe = 'x4online', netplay = true}", OLD_NAMES)
# The playtest kit's names, as they always were (its tests and kits use them)
PIPE = PLAYTEST.pipe
MENU_ID = PLAYTEST.menu_id
TITLE = PLAYTEST.title
MENU_CONTENT = PLAYTEST.content()
MENU_UI = PLAYTEST.ui()
MENU_CONFIG = PLAYTEST.config()


def identity_of(kit):
    """A release kit (release.json) has the release's identity; every other kit the playtest's."""
    return RELEASE if (Path(kit) / 'release.json').is_file() else PLAYTEST


def write_menu(folder, lobby_lua=lobby.LOBBY_LUA, identity=PLAYTEST, release=False, placeholders=None):
    """The menu extension's files (a kit holds them as steam-menu/). A release kit: identity=RELEASE (or release=True,
    tools/make_release_kit.py's spelling), which also adds empty <diff/> placeholders for every release patch path
    (netlobby.add_placeholders) so a Steam-started X4 knows every patch path at startup."""
    if release:
        identity = RELEASE
    if placeholders is None:
        placeholders = identity == RELEASE
    folder = Path(folder)
    (folder / 'ui').mkdir(parents=True, exist_ok=True)
    (folder / 'content.xml').write_text(identity.content(), encoding='utf-8')
    (folder / 'ui.xml').write_text(identity.ui(), encoding='utf-8')
    (folder / 'ui' / 'config.lua').write_text(identity.config(), encoding='utf-8')
    shutil.copyfile(lobby_lua, folder / 'ui' / 'native_gate_lobby.lua')
    if placeholders:
        from . import netlobby
        netlobby.add_placeholders(folder)
    return folder


def tree(folder):
    return {p.relative_to(folder).as_posix(): p.read_bytes() for p in sorted(Path(folder).rglob('*')) if p.is_file()}


def install_menu(source, install, identity=PLAYTEST):
    """Copy the menu extension into X4's extensions folder; True when something was written."""
    target = Path(install) / 'extensions' / identity.menu_id
    if target.is_dir() and tree(target) == tree(source):
        return False
    if target.exists():
        shutil.rmtree(target)
    shutil.copytree(source, target)
    return True


def remove_menu(install, identity=PLAYTEST):
    """Take this kind's menu extension out of X4 (only its own: another kind's, or a folder of that name that is not
    ours, stays)."""
    target = Path(install) / 'extensions' / identity.menu_id
    content = target / 'content.xml'
    if content.is_file() and f'id="{identity.menu_id}"' in content.read_text(encoding='utf-8', errors='replace'):
        shutil.rmtree(target)
        return True
    return False


def say(text, error=False, title=TITLE):
    ctypes.windll.user32.MessageBoxW(None, text, title, (0x10 if error else 0x40) | 0x10000)   # icon, to the foreground


class Notice:
    """A small window of Windows' own (a message box, on top, without the focus taken from anything) while no X4 is open
    and something takes a while; close() takes it away again. A player may close it earlier: it only informs."""
    TOPMOST, SETFOREGROUND, INFORMATION = 0x40000, 0x10000, 0x40
    WM_CLOSE = 0x10

    def __init__(self, title, text, user32=None):
        self.title = f'{title} ({os.getpid()})'   # a title of its own: close() finds this window by it
        self.text = text
        self.user32 = user32
        self.thread = None

    def api(self):
        return self.user32 or ctypes.windll.user32

    def show(self):
        def box():
            try:
                self.api().MessageBoxW(None, self.text, self.title, self.INFORMATION | self.TOPMOST | self.SETFOREGROUND)
            except (OSError, AttributeError):
                pass
        self.thread = threading.Thread(target=box, name='notice', daemon=True)
        self.thread.start()
        return self

    def close(self):
        if self.thread is None:
            return
        end = time.time() + 3
        while self.thread.is_alive() and time.time() < end:
            try:
                window = self.api().FindWindowW(None, self.title)
                if window:
                    self.api().PostMessageW(window, self.WM_CLOSE, 0, 0)
            except (OSError, AttributeError):
                return
            self.thread.join(0.2)


def instance_mutex_exists():
    """True while some process holds X4's instance mutex (a second X4 would be refused); False off Windows."""
    if os.name != 'nt':
        return False
    from . import instance
    kernel = ctypes.WinDLL('kernel32', use_last_error=True)
    kernel.OpenMutexW.restype = ctypes.c_void_p
    handle = kernel.OpenMutexW(0x00100000, False, instance.MUTEX_NAME)   # SYNCHRONIZE
    if not handle:
        return False
    kernel.CloseHandle(ctypes.c_void_p(handle))
    return True


OTHER_CLIENTS_S = 60   # Get-CimInstance (WMI) can hang on a PC whose WMI is broken


def release_player_mutex(log=print, clients=None, release=None):
    """The X4 the player started from Steam holds X4's instance mutex, and a second X4 (a session's capture) would be
    refused while it does: its handle is closed from outside, as the launcher does for every client it starts
    (instance.release_instance_mutex). Only X4s that are not launcher clients (no disposable profile) are asked, and
    only when the player chose Host on its Multiplayer page: nothing else of that X4 is touched. (pids found, handles
    freed)."""
    from . import instance, session
    if clients is None:
        def clients():
            return session.other_clients(timeout=OTHER_CLIENTS_S)
    try:
        listed = clients()
    except subprocess.TimeoutExpired:
        log(f'netplay: the list of running X4s did not come within {OTHER_CLIENTS_S} s (PowerShell/WMI): '
            'the instance mutex is left as it is')
        return [], 0
    found = [pid for pid, client in listed if not client]
    freed = 0
    for pid in found:
        try:
            closed = (release or instance.release_instance_mutex)(pid)
        except OSError as error:
            log(f'netplay: the instance mutex of X4 pid {pid} could not be freed: {error}')
            continue
        freed += closed
        log(f'netplay: X4 pid {pid} (started from Steam): released {closed} instance mutex handle(s) for the session '
            'capture beside it')
    return found, freed


def serving(prefix, names):
    """True when every one of the pipes <prefix>-<name> has an instance listening now: a helper that has just started
    has made them all (tests wait on this before the page's first open; the page's open of a name not made yet fails)."""
    wait = ctypes.windll.kernel32.WaitNamedPipeW
    return all(wait(PREFIX + prefix + '-' + name, 1) for name in names)


def ask(prefix, name, timeout=3):
    """What the game does: open the pipe and read the answer. None when no helper answers."""
    end = time.time() + timeout
    while True:
        try:
            with open(PREFIX + prefix + '-' + name, 'rb') as f:
                return f.read().decode('utf-8', 'replace')
        except OSError:
            if time.time() > end:
                return None
            time.sleep(0.1)


start_label = lobby.start_label


def x4_running():
    """Whether any X4 runs on this PC; False too when nobody can say."""
    known = wineplat.listed({'x4.exe'})
    if known is not None:
        return bool(known)
    return 'x4.exe' in (wineplat.asked(['tasklist', '/FI', 'IMAGENAME eq X4.exe', '/FO', 'CSV', '/NH']) or '').lower()


class Helper:
    NAMES = ('state', 'join', 'stop', 'kit', *(f'join{k}' for k in range(2, 9)))   # its pipes: <prefix>-<name>

    def __init__(self, kit, snapshot, prefix=PIPE, log=None, start=None, running=x4_running, status=None):
        self.kit, self.snapshot, self.prefix = Path(kit), snapshot, prefix
        self.recipe = json.loads((self.kit / 'overlay' / 'play-recipe.json').read_text(encoding='utf-8'))
        self.lock = threading.Lock()
        self.stamp, self.phase, self.lines = 0, 'idle', ()
        self.wanted = self.stopping = False   # wanted: True (the common load) or the open slot to join the running game in
        self.status = status or self.ask_status   # () -> the server's status, or None when it does not answer
        self.server = None                        # ... as last answered
        self.log_file = self.kit / 'repo' / '.local' / 'helper.log'
        self.log = log or self.write_log
        self.start, self.running = start or self.start_lobby, running
        self.show('idle')

    def write_log(self, text):
        try:
            self.log_file.parent.mkdir(parents=True, exist_ok=True)
            with self.log_file.open('a', encoding='utf-8', errors='backslashreplace') as f:
                f.write(f'{time.strftime("%Y-%m-%d %H:%M:%S")} {text}\n')
        except (OSError, ValueError):
            pass

    def ask_status(self):
        from . import lobby as _lobby
        server_file = self.kit / 'server.json'
        if not server_file.is_file():
            return None
        if not hasattr(self, 'kit_id'):
            self.kit_id = _lobby.kit_id(self.kit / 'overlay', self.recipe.get('snapshot_sha'))
            self.server_address = _lobby.read_server_file(server_file)
        answer = _lobby.ask_server(self.server_address, self.kit_id, 'status')
        return answer.get('status') if isinstance(answer, dict) and answer.get('ok') else None

    def idle_view(self):
        """What the page shows while nothing is asked: (lines, fields) from the session and the server's last status."""
        players = f'{self.recipe["players"]} players, {self.recipe.get("mode", "coop")}{session.length_text(self.recipe)}'
        lines, fields = lobby.picker_view(self.recipe, self.server, 'X4 closes and starts again in its multiplayer profile.')
        if not lines:   # every player is there at the start (or the server does not answer)
            return (players, 'Join closes X4 and starts it again in its multiplayer profile, already joined.'), {}
        return lines, fields

    def show(self, phase, *lines, **fields):
        if phase == 'idle' and not lines:
            lines, fields = self.idle_view()
        with self.lock:
            if (phase, lines, fields) != (self.phase, self.lines, getattr(self, 'fields', None)):
                self.stamp, self.phase, self.lines, self.fields = self.stamp + 1, phase, lines, fields

    def refresh_idle(self):
        """The idle view again (the server's status may have changed), only while the page still is idle: the check and
        the change are one step under the lock, as answer() turns idle into restart under it. (They were two steps: a
        Join answered between them was turned back to idle, and X4 never closed for it.)"""
        lines, fields = self.idle_view()
        with self.lock:
            if self.phase == 'idle' and not self.wanted and (lines, fields) != (self.lines, getattr(self, 'fields', None)):
                self.stamp, self.lines, self.fields = self.stamp + 1, lines, fields

    def answer(self, name):
        """A pipe was opened: `name` is the request. Never waits: X4's menu reads this in its frame."""
        if name == 'kit':
            return str(self.kit)
        slot = int(name[4:]) if name.startswith('join') and name[4:].isdigit() else None
        if (name == 'join' or slot) and not self.stopping:
            with self.lock:
                if self.phase == 'idle':
                    self.wanted = slot or True
                    self.stamp, self.phase, self.fields = self.stamp + 1, 'restart', {}
                    self.lines = ('X4 closes now and comes back in a moment, in its multiplayer profile.',
                                  'It loads the running game as it is now and joins it.' if slot else
                                  'It joins by itself; the game loads when every player is here.')
        elif name == 'stop':
            self.stopping = True
        with self.lock:
            return lobby.state_text(self.stamp, self.phase, self.lines, **getattr(self, 'fields', {}))

    def python(self):
        own = self.kit / 'python' / 'python.exe'
        return own if own.is_file() else Path(sys.executable).with_name('python.exe')

    def start_lobby(self, slot=None):
        """X4 in the disposable profile with the join already chosen, as PLAY.cmd would start it; its exit code. With an
        open slot: x4ls join --server-file, the hot join of the game that runs on the server."""
        base = [str(self.python()), 'repo/tools/x4ls.py']
        check = subprocess.run([*base, 'doctor'], cwd=self.kit, capture_output=True, text=True, encoding='utf-8',
                               errors='replace', creationflags=HIDDEN)
        if check.returncode:
            return check.returncode, (check.stdout + check.stderr).strip()
        out = self.log_file.with_name('helper-lobby.log')
        out.parent.mkdir(parents=True, exist_ok=True)
        command = ([*base, 'join', '--overlay', 'overlay', '--server-file', 'server.json', '--slot', str(slot), '--close-when-over']
                   if slot else
                   [*base, 'lobby', '--overlay', 'overlay', '--snapshot', self.snapshot,
                    '--server-file', 'server.json', '--auto', 'join', '--show', '--close-when-over'])
        with out.open('w', encoding='utf-8', errors='replace') as f:
            code = subprocess.run(command, cwd=self.kit, stdout=f, stderr=subprocess.STDOUT, creationflags=HIDDEN).returncode
        return code, out.read_text(encoding='utf-8', errors='replace').strip()

    def session(self, slot=None):
        self.log(('join of the running game in slot %d' % slot if slot else 'join') + ' asked for: waiting for X4 to close')
        end = time.time() + 90
        while self.running() and time.time() < end:
            time.sleep(0.5)
        if self.running():
            self.log('X4 did not close')
            self.show('idle', 'X4 did not close by itself.', 'Close it, start it again and choose Join once more.')
            return
        self.show('playing', 'A multiplayer session runs in X4\'s multiplayer profile.',
                  'Close that window first if you want to play alone.')
        code, text = self.start(slot) if slot else self.start()
        self.log(f'the session ended with code {code}')
        if code:
            self.log(text[-3000:])
            say('The multiplayer session did not start, or ended with a problem.\n\n' + text[-1200:]
                + f'\n\nMore in {self.log_file.parent}', error=True)
        self.show('idle')

    def run(self):
        # TextPipes: a listening instance of every name at all times (each makes its next one before it answers). The
        # page tries a failed open again at once, without waiting; with the old pipes (made again after the answer) an
        # open could find none and the request was lost.
        pipes = TextPipes(self.prefix, self.answer, self.NAMES, log=self.log)
        self.log(f'helper ready (pid {os.getpid()}, kit {self.kit})')
        asked = 0.0
        try:
            while not self.stopping:
                if self.wanted:
                    wanted, self.wanted = self.wanted, False
                    self.session(None if wanted is True else wanted)
                    asked = 0.0
                elif time.time() - asked > 3:   # the server's state for the page: a game running, the free starts
                    asked = time.time()
                    try:
                        self.server = self.status()
                    except Exception as error:   # the page still works without it
                        self.server = None
                        self.log(f'the server status could not be read: {error}')
                    self.refresh_idle()
                time.sleep(0.2)
        finally:
            pipes.close()
        self.log('helper stopped')


def first_instance(prefix=PIPE):
    """A pipe only one helper can own; None when another helper has it. Keep the handle."""
    import _winapi
    try:
        return _winapi.CreateNamedPipe(PREFIX + prefix + '-owner', _winapi.PIPE_ACCESS_DUPLEX | _winapi.FILE_FLAG_FIRST_PIPE_INSTANCE,
                                       0, 1, 256, 256, 0, _winapi.NULL)
    except OSError:
        return None


def stop(prefix=PIPE, wait=15):
    """Ask a running helper to end; True once none is running."""
    ask(prefix, 'stop', timeout=1)
    end = time.time() + wait
    while time.time() < end:
        handle = first_instance(prefix)
        if handle is not None:
            import _winapi
            _winapi.CloseHandle(handle)
            return True
        time.sleep(0.3)
    return False


def command_words(line, count=2):
    """The first count words of a Windows command line (a word in double quotes may hold spaces)."""
    words, rest = [], line.strip()
    while rest and len(words) < count:
        if rest.startswith('"'):
            word, _, rest = rest[1:].partition('"')
        else:
            word, _, rest = rest.partition(' ')
        words.append(word)
        rest = rest.lstrip()
    return words


def python_rows():
    """[(pid, command line)] of every python.exe and pythonw.exe on this PC; [] when nobody can say."""
    known = wineplat.listed({'python.exe', 'pythonw.exe'})
    if known is not None:
        return [(pid, command) for pid, _name, _path, command in known]
    query = ("Get-CimInstance Win32_Process -Filter \"Name='pythonw.exe' OR Name='python.exe'\" | "
             "ForEach-Object { [string]$_.ProcessId + '|' + $_.CommandLine }")
    rows = [line.partition('|')[::2] for line in (wineplat.asked(['powershell', '-NoProfile', '-Command', query]) or '').splitlines()]
    return [(int(pid), command) for pid, command in rows if pid.strip().isdigit()]


def helper_pids(kit):
    """The pythonw/python processes running this kit's helper.pyw, this process left out. Only a Python whose SCRIPT
    (the word after the program) is this kit's own helper.pyw counts: another kit's helper, any other Python, and any
    program that merely names the helper's path among its arguments (a script, a shell, a test) stay (9 Dec)."""
    script = os.path.normcase(os.path.normpath(str(Path(kit) / 'helper.pyw')))
    pids = []
    for pid, command in python_rows():
        words = command_words(command)
        if pid != os.getpid() and len(words) == 2 and os.path.normcase(os.path.normpath(words[1])) == script:
            pids.append(pid)
    return pids


def other_kit_helpers(kit, is_kit_dir=None):
    """The pythonw/python processes running helper.pyw from ANOTHER X4 Online install folder (this kit and this process
    left out): returns [(pid, kit_dir_str), ...]. Only processes whose script is <dir>/helper.pyw AND whose <dir> has
    release.json or kit-manifest.json count, so arbitrary Python scripts stay untouched (22 Dec: a v0.27.x helper
    from %LOCALAPPDATA%\\X4 Online kept holding x4online-owner after the player installed v0.28.14 to another folder)."""
    own_script = os.path.normcase(os.path.normpath(str(Path(kit) / 'helper.pyw')))
    check_dir = is_kit_dir or (lambda d: (d / 'release.json').is_file() or (d / 'kit-manifest.json').is_file())
    found = []
    for pid, command in python_rows():
        words = command_words(command)
        if pid == os.getpid() or len(words) != 2:
            continue
        script_norm = os.path.normcase(os.path.normpath(words[1]))
        if script_norm == own_script or os.path.basename(script_norm) != 'helper.pyw':
            continue
        other_dir = Path(words[1]).parent
        if check_dir(other_dir):
            found.append((pid, str(other_dir)))
    return found


def other_kit_helper_pids(kit, is_kit_dir=None):
    """Just the PIDs from other_kit_helpers(kit)."""
    return [pid for pid, _ in other_kit_helpers(kit, is_kit_dir=is_kit_dir)]


def stop_bounded(prefix, kit, wait=15, ask_stop=None, pids=None, end=None, include_other_kits=False):
    """stop() with a deadline, then the remaining helpers of this kit ended by their pid. An installer's StopHelper runs
    this: an update started from another Windows session (msiexec over ssh, a deployment tool) reached the running
    helper's pipe but never got its answer, and the install waited for ever (26 Nov, on the Linux test machine's
    Windows side: 10 minutes until the old helper was ended by hand). When stopping the shared release pipe (or when
    include_other_kits is set), stale helpers from duplicate X4 Online install folders are ended too. ask_stop, pids,
    end: a test's stand-ins."""
    result = []
    worker = threading.Thread(target=lambda: result.append((ask_stop or stop)(prefix, wait)), daemon=True)
    worker.start()
    worker.join(wait + 5)
    if result and result[0]:
        return True
    left = list((pids or helper_pids)(kit))
    if pids is None and (include_other_kits or prefix == RELEASE.pipe):
        for pid in other_kit_helper_pids(kit):
            if pid not in left:
                left.append(pid)
    for pid in left:
        try:
            (end or (lambda number: os.kill(number, 9)))(pid)
        except OSError:
            pass
    return True


def _kit_log(kit, text):
    try:
        path = Path(kit) / 'repo' / '.local' / 'helper.log'
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open('a', encoding='utf-8', errors='backslashreplace') as f:
            f.write(f'{time.strftime("%Y-%m-%d %H:%M:%S")} {text}\n')
    except (OSError, ValueError):
        pass


def replace_stale_helper(kit, identity, log=None, ask_kit=None, stop_fn=None, other_helpers=None):
    """When the shared release pipe is held by an older helper (no 'kit' pipe, e.g. v0.27.x) or a helper from a
    different X4 Online install folder, stop it so THIS kit's helper can take over instead of letting X4 talk to a stale
    release (22 Dec). Returns True when a stale helper was stopped, False when this kit already owns the pipe."""
    if identity is not RELEASE:
        return False
    running = (ask_kit or (lambda p: ask(p, 'kit', timeout=0.5)))(identity.pipe)
    want = os.path.normcase(os.path.normpath(str(kit)))
    if running and os.path.normcase(os.path.normpath(running.strip())) == want:
        return False
    emit = log or (lambda text: _kit_log(kit, text))
    if running and running.strip():
        emit(f'helper takeover: another X4 Online install ({running.strip()}) owns pipe {identity.pipe}; '
             f'stopping it to run {kit} (duplicate install detected)')
    else:
        others = (other_helpers or other_kit_helpers)(kit)
        where = ', '.join(f'pid {p} ({d})' for p, d in others) if others else 'older release without kit pipe'
        emit(f'helper takeover: stale X4 Online helper ({where}) owns pipe {identity.pipe}; '
             f'stopping it to run {kit}')
    (stop_fn or stop_bounded)(identity.pipe, kit, wait=5, include_other_kits=True)
    return True


def kit_python(kit):
    own = Path(kit) / 'python' / 'python.exe'
    return own if own.is_file() else Path(sys.executable).with_name('python.exe')


def second(kit, snapshot=None, extra=()):
    """second.pyw of a kit: one more X4 on this PC for the multiplayer session, without Steam (which starts only one).
    It opens in the disposable profile on the Multiplayer page: a kit with a server's Start and starts of the running
    game; a release kit's netplay page (snapshot None). extra: more x4ls lobby arguments (helper.pyw --steam-play's)."""
    console.guard()
    kit = Path(kit)
    perflog.set_local_dir(kit / 'repo' / '.local')
    identity = identity_of(kit)
    # the window the icon opened at the click (helper.pyw: progress.icon_stage), or one opened now (a test, an older
    # starter): it shows every step from here and says what went wrong instead of a message box
    stage = progress.STAGE or progress.icon_stage(kit)
    base = [str(kit_python(kit)), 'repo/tools/x4ls.py']
    progress.stage_step(stage, 'checking', 'Steam running and signed in, X4 found, the installed files complete.')
    t_second = time.monotonic()
    check = subprocess.run([*base, 'doctor'], cwd=kit, capture_output=True, text=True, encoding='utf-8',
                               errors='replace', creationflags=HIDDEN)
    out = kit / 'repo' / '.local' / f'second-{os.getpid()}.log'
    out.parent.mkdir(parents=True, exist_ok=True)
    if check.returncode:
        perflog.record('launch', 'second_window_launch', (time.monotonic() - t_second) * 1000.0,
                       ok=False, err='doctor_failed', path=kit / 'repo' / '.local')
        output = (check.stdout + check.stderr).strip()
        try:
            out.write_text(output + '\n', encoding='utf-8')
        except OSError:
            pass
        for line in output.splitlines():   # a report takes helper.log along, not this start's own file
            if line.startswith(('Steam:', 'no X4 started:')):
                play_log(kit)(line)
        play_log(kit)(f'this start ends here: {progress.plain_reason(output)}')
        if not progress.stage_failed(stage, progress.plain_reason(output), output, title='X4 cannot be started for '
                                     'multiplayer.', log_path=out):
            say('X4 cannot be started for multiplayer:\n\n' + output[-1200:], error=True, title=identity.title)
        return 1
    progress.stage_step(stage, 'setup', "Preparing X4's game view and its multiplayer profile.")
    if snapshot is None:
        # --player-closes: a session's end leaves X4 paused on its ended page for the player (Quit X4, or Back to the
        # Multiplayer page, which starts X4 again on the page)
        command = [*base, 'lobby', '--kit', str(kit), '--show', '--close-when-over', '--player-closes', *extra]
    else:
        command = [*base, 'lobby', '--overlay', 'overlay', '--snapshot', snapshot, '--server-file', 'server.json',
                   '--show', '--close-when-over']
    env = None
    if stage is not None:   # the lobby writes the same file and keeps the same window (progress.go_on)
        env = stage.child_env()
        stage.pause()
    perflog.record('launch', 'second_window_launch', (time.monotonic() - t_second) * 1000.0,
                   ok=True, path=kit / 'repo' / '.local')
    with out.open('w', encoding='utf-8', errors='replace') as f:
        code = subprocess.run(command, cwd=kit, stdout=f, stderr=subprocess.STDOUT, creationflags=HIDDEN,
                              env=env).returncode
    if code:
        output = out.read_text(encoding='utf-8', errors='replace').strip()
        play_log(kit)(f'the launcher ended with a problem (code {code}): {progress.plain_reason(output)}')
        if not progress.stage_failed(stage, progress.plain_reason(output), output, log_path=out):
            say('The second window did not start, or ended with a problem.\n\n' + output[-1200:], error=True,
                title=identity.title)
    else:
        progress.stage_done(stage)
        out.unlink(missing_ok=True)
    return code


DETACHED = 0x00000008 | 0x00000200   # DETACHED_PROCESS | CREATE_NEW_PROCESS_GROUP


def running_x4s(clients=None):
    """(X4s in a disposable profile: any launcher's, X4s that are not: the player's own) running on this PC."""
    from . import session
    listed = (clients or session.other_clients)()
    return [pid for pid, client in listed if client], [pid for pid, client in listed if not client]


def x4_list(timeout=OTHER_CLIENTS_S):
    """Every running X4.exe: [(pid, executable path, command line)]. subprocess.SubprocessError when neither Windows nor,
    within timeout, its WMI service can say."""
    if sys.platform != 'win32':
        return []
    known = wineplat.listed({'x4.exe'})
    if known is not None:
        return [(pid, path, command) for pid, _name, path, command in known]
    out = wineplat.asked(['powershell', '-NoProfile', '-Command',
                          "Get-CimInstance Win32_Process -Filter \"Name='X4.exe'\" | ForEach-Object "
                          "{ '{0}|{1}|{2}' -f $_.ProcessId, $_.ExecutablePath, $_.CommandLine }"], timeout, late=True)
    if out is None:
        raise subprocess.SubprocessError('neither Windows nor PowerShell listed the running programs')
    found = []
    for line in out.splitlines():
        pid, _, rest = line.partition('|')
        path, _, command = rest.partition('|')
        if pid.strip().isdigit():
            found.append((int(pid), path.strip(), command.strip()))
    return found


def kit_lobbies(kit):
    """The launcher records of this X4 Online: its lobbies' (<kit>\\repo\\.local\\x4ls\\lobby-<lane>.json) and a running
    game's or hot join's (session.json there, or in x4ls-join beside another X4): the launcher's pid, the X4 pids it
    started, the game views they run from."""
    records = []
    local = Path(kit) / 'repo' / '.local'
    for path in [*sorted((local / 'x4ls').glob('lobby-*.json')), local / 'x4ls' / 'session.json',
                 local / 'x4ls-join' / 'session.json']:
        try:
            record = json.loads(path.read_text(encoding='utf-8'))
        except (OSError, ValueError):
            continue
        if isinstance(record, dict):
            records.append(record)
    return records


def _inside(path, folder):
    base = os.path.normcase(os.path.abspath(str(folder))).rstrip('\\/') + os.sep
    return os.path.normcase(os.path.abspath(str(path))).startswith(base)


def sort_x4s(x4s, lobbies):
    """The running X4s by whose they are: (this X4 Online's own: an X4 its lobby started, from that lobby's game view;
    another launcher's: a test tool's or another folder's X4 in a disposable profile, which X4 Online starts beside; the
    player's own X4s, in their own profile). x4s: x4_list()'s rows."""
    from . import ownsettings
    ours, others, players = [], [], []
    for pid, path, command in x4s:
        if any(pid in (record.get('pids') or ()) and path and any(_inside(path, view) for view in record.get('views') or ())
               for record in lobbies):
            ours.append(pid)
            continue
        match = re.search(r'-personalfolderid\s+"?(\d+)', command or '')
        (others if match and ownsettings.ours(match.group(1)) else players).append(pid)
    return ours, others, players


def lobby_starting(lobbies, alive=None):
    """True while a lobby of this X4 Online runs (its launcher's pid alive): a click a moment ago is still starting X4."""
    return any(record.get('launcher') and launcher_alive(record, alive) for record in lobbies)


def launcher_alive(record, alive=None):
    """The launcher a lobby record names still runs: that very process (its creation time in the record's stamps;
    an older record: a Python), not a pid Windows gave to another program since (12 Dec)."""
    if alive is not None:
        return alive(record['launcher'])
    return lobby.record_alive(record, record['launcher'], images=('python',))


FINISH_WAIT_S = 60     # a click waits this long at most for the last game's launcher to end
FINISH_POLL_S = 1.0


def lobby_finishing(lobbies, x4s, alive=None):
    """True while this X4 Online's lobbies that run are all only finishing: the launcher alive, every X4 it started gone
    (after Quit X4 it still writes the game's report). A lobby that started no X4 yet is starting, not finishing.
    x4s: x4_list()'s rows (pid, path, command)."""
    running = {row[0] for row in x4s}
    live = [record for record in lobbies if record.get('launcher') and launcher_alive(record, alive)]
    return bool(live) and all(record.get('pids') and not any(pid in running for pid in record['pids'])
                              for record in live)


def play_log(kit):
    """The icon's own lines (what it found before the lobby): repo\\.local\\helper.log, as the helper's."""
    path = Path(kit) / 'repo' / '.local' / 'helper.log'

    def log(text):
        try:
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open('a', encoding='utf-8', errors='backslashreplace') as f:
                f.write(time.strftime('%Y-%m-%d %H:%M:%S ') + f'play {os.getpid()}: {text}\n')
        except (OSError, ValueError):
            pass
    return log


NOT_FOUND_HELP = ('If X4: Foundations is not installed on this PC: install it through Steam or GOG, then press Try again.',
                  'If X4 is in a folder neither Steam nor GOG lists (moved, on another drive, a copy from elsewhere): '
                  'press "Choose the X4 folder" and pick the folder that holds X4.exe.')


def game_refusal(kit, locate=None):
    """None when X4 Online has its X4 (game.locate: the folder the player chose, Steam's library, GOG's list), else the
    window's failure: (title, lines, help). A folder the player just chose in the window is checked and kept first (game.take_choice)."""
    local = Path(kit) / 'repo' / '.local'
    chosen, why = game.take_choice(local)
    if why:
        return ('That folder holds no X4 the mod can use.', [why],
                ['Press "Choose the X4 folder" and pick the folder that holds X4.exe.'])
    try:
        folder, source = (locate or (lambda: game.locate(local=local)))()
    except game.NotFound as missing:
        if missing.kind == 'gone':
            return (f'{MOD_NAME} cannot find X4: Foundations any more.',
                    [f'The mod used X4 from {missing.folder}, but there is no X4 there now (moved or removed).'],
                    list(NOT_FOUND_HELP))
        return (f'{MOD_NAME} could not find X4: Foundations on this PC.',
                ["The mod looks for X4 in the game folders this PC's Steam and GOG know, and X4 is in none of them."],
                list(NOT_FOUND_HELP))
    if chosen is None:   # a shop's X4, or a folder chosen earlier: the shop may not have updated it yet, or have since
        exe = Path(folder) / game.x4_executable_name()
        try:
            why = game.refusal(exe, game.exe_build(exe))
        except OSError as error:   # the start of X4 says it again (game.verify_exe)
            why = f'{MOD_NAME} could not read {exe} ({error.strerror or error}).' if source == 'chosen' else None
        if why:
            update = (shop.said('In GOG Galaxy: X4: Foundations, the settings button beside Play, Manage installation. Check for '
                                'updates, then Verify / Repair; beta channels off.') if shop.HERE == shop.GOG else
                      'In Steam: right-click X4: Foundations, Properties. Updates: let Steam finish them. Betas: choose none.')
            return (f'This X4 cannot play with {MOD_NAME} yet.', [why, f'The mod uses X4 from {folder}.'],
                    [update,
                     *(['Or press "Choose the X4 folder" and pick another X4.'] if source == 'chosen' else [])])
    return None


def play(kit, snapshot=None, owner=None, popen=None, start_second=None, first=False, tell=None, x4s=None, locate=None,
         fits=None, free_mutex=None, alive=None, by='the X4 Online icon'):
    """helper.pyw --play (the mod's icon on the desktop, in the Start menu and in the Steam library): X4 opens in its
    multiplayer profile on the Multiplayer page (second()), where hosting and joining need no restart at all; the helper
    is started first when none runs (it serves the Steam-started X4's page). first (--first, the installer's last step):
    nothing opens when an X4 runs already. Every way this ends short of X4 is said in the icon's window and stays there
    until the player closes it or presses Try again. Each start has its own rows in helper.log, the first one before
    anything else is done (31 Dec: a player said the mod did not start again, and no row could say what was clicked); by:
    what was clicked. owner, popen, start_second, tell, x4s, locate, fits, free_mutex, alive: a test's stand-ins."""
    kit = Path(kit)
    identity = identity_of(kit)
    stage = progress.STAGE if tell is None else None   # the icon's window (helper.pyw opened it at the click)
    if stage is not None:
        stage.again = stage.again or installed_shortcut(identity)   # Try again = a click on the icon
    log = play_log(kit)
    log(f'a start: {by}' + (' (the installer\'s last step)' if first else ''))
    try:
        return _play(kit, identity, stage, log, snapshot, owner, popen, start_second, first, tell, x4s, locate, fits,
                     free_mutex, alive)
    except Exception as error:   # noqa: BLE001 - the window says it; it never just vanishes
        log(f'stopped: {type(error).__name__}: {error}')
        if not progress.stage_failed(stage, f'{MOD_NAME} stopped with a problem it did not expect.',
                                     f'{type(error).__name__}: {error}', log_path=kit / 'repo' / '.local' / 'helper.log'):
            (tell or say)(f'{MOD_NAME} stopped with a problem:\n\n{type(error).__name__}: {error}', error=True,
                          title=identity.title)
        return 1


def _play(kit, identity, stage, log, snapshot, owner, popen, start_second, first, tell, x4s, locate, fits, free_mutex,
          alive):
    helper_log = kit / 'repo' / '.local' / 'helper.log'
    progress.stage_step(stage, 'checking', 'Looking for X4 on this PC.')
    refusal = game_refusal(kit, locate)
    if refusal is not None:
        title, lines, help_lines = refusal
        log(f'no X4: {lines[0]}')
        if first:
            progress.stage_done(stage)
            return 0
        if not progress.stage_failed(stage, lines[0], more=lines[1:], title=title, help=help_lines, choose=True,
                                     log_path=helper_log):
            (tell or say)(title + '\n\n' + '\n'.join(lines) + '\n\n' + '\n'.join(help_lines), error=True,
                          title=identity.title)
        return 1
    progress.stage_step(stage, 'checking', 'Looking for an X4 that runs already.')
    try:
        listed = (x4s or x4_list)()
    except (OSError, subprocess.SubprocessError) as error:   # WMI broken or slow: X4 Online goes on; the lobby checks too
        log(f'the running X4s could not be listed: {error}')
        listed = []
    lobbies = kit_lobbies(kit)
    if not first and lobby_finishing(lobbies, listed, alive):
        # startbtn-1 (11 Dec): a click right after Quit X4 found the last game's launcher still sending its report and
        # was told "already starting" (nothing came; the owner clicked again). That click now waits for it to end.
        log("the last game's launcher is still finishing (its X4 closed): this click waits for it")
        progress.stage_step(stage, 'checking', f'The last game is still closing: {MOD_NAME} goes on as soon as it has.')
        end = time.time() + FINISH_WAIT_S
        while time.time() < end and lobby_finishing(lobbies, listed, alive):
            time.sleep(FINISH_POLL_S)
            try:
                listed = (x4s or x4_list)()
            except (OSError, subprocess.SubprocessError):
                pass
            lobbies = kit_lobbies(kit)
        log("the last game's launcher " + ('ended' if not lobby_starting(lobbies, alive) else 'runs on'))
    ours, others, players = sort_x4s(listed, lobbies)
    log(f'X4s running: X4 Online\'s {ours}, other launchers\' {others}, the player\'s own {players}')
    if (ours or others or players) and first:
        log('this start ends here: after an install nothing opens beside an X4 that runs')
        ensure_helper(kit, identity, owner, popen)
        progress.stage_done(stage)
        return 0
    if ours:   # this X4 Online's X4 is open already: the window says where it is, and stays until read
        # An X4 that has crashed is there as long as its own crash reporter works (MEASURED 31 Dec: 8 s and more): Try again
        log(f'this start ends here: X4 Online\'s own X4 is open already (pid {", ".join(map(str, ours))})')
        progress.stage_failed(stage, 'Its X4 is open already: look for X4 on the taskbar. Close that X4 first if you '
                              'want the mod to start it again.', title=f'{MOD_NAME} is already open.', tone='info',
                              help=['If X4 has just crashed: wait some seconds, then press Try again.'], log_path=helper_log)
        return 0
    if lobby_starting(lobbies, alive):   # a click a moment ago: its X4 is on its way
        log('this start ends here: X4 Online is starting X4 already, from an earlier click')
        progress.stage_failed(stage, 'The mod is starting X4 already (from an earlier click): its window comes up '
                              'in a moment.', title=f'{MOD_NAME} is already starting.', tone='info', help=[],
                              log_path=helper_log, retry=False)
        return 0
    if players:   # the player's own X4: X4 Online's X4 runs beside it when the PC has the memory and X4 lets it
        refusal = beside_refusal(players, log, fits, free_mutex)
        if refusal:
            log(f'this start ends here: {refusal}')
            if not progress.stage_failed(stage, refusal, title='X4 is open.', tone='info', log_path=helper_log,
                                         help=[f'Close that X4, then press Try again (or click the "{MOD_NAME}" icon '
                                               'again).']):
                (tell or say)(f'X4 is open.\n\n{refusal}\n\nClose that X4, then start {MOD_NAME} again.',
                              title=identity.title)
            return 0
        progress.stage_step(stage, 'checking', f'Your own X4 stays open: {MOD_NAME} starts its X4 beside it.')
    ensure_helper(kit, identity, owner, popen)
    return (start_second or second)(kit, snapshot)


def beside_refusal(players, log, fits=None, free_mutex=None):
    """Why X4 Online's X4 cannot start beside the player's own X4s now (plain words), or None once it can: the PC has
    the memory for a second X4 (netkit.BESIDE_FREE_GIB free), and X4's instance mutex (one X4 per PC unless freed, as
    the Steam helper's Host does for the session's capture) is freed in those X4s."""
    if not (fits or netkit.beside_fits)():
        return (f"X4 is open on this PC (your own X4, not the mod's). {MOD_NAME} starts an X4 of its own beside it, and "
                f'this PC has less than {netkit.BESIDE_FREE_GIB} GB of memory free for a second X4.')
    if free_mutex is not None:
        ok = free_mutex(players)
    else:
        found, freed = release_player_mutex(log, clients=lambda: [(pid, False) for pid in players])
        ok = bool(freed) or not instance_mutex_exists()
        if not ok:   # another launcher's X4 may hold it (a test tool's): freed as the lobby does before every start
            from . import session
            session.release_beside(set(), log)
            ok = not instance_mutex_exists()
    if not ok:
        return ("X4 is open on this PC (your own X4, not the mod's), and it does not let a second X4 start beside it.")
    return None


def ensure_helper(kit, identity, owner=None, popen=None):
    """The helper started when none runs (apart from this process); True when one was started. For the shared release
    pipe, also replaces an older or duplicate-install helper that is squatting on the pipe."""
    handle = first_instance(identity.pipe) if owner is None else owner()
    if handle is None and owner is None and replace_stale_helper(kit, identity):
        handle = first_instance(identity.pipe)
    if handle is not None:   # no helper runs: one is started, apart from this process
        if owner is None:
            import _winapi
            _winapi.CloseHandle(handle)
        pythonw = kit / 'python' / 'pythonw.exe'
        if not pythonw.is_file():
            pythonw = Path(sys.executable).with_name('pythonw.exe')
        (popen or subprocess.Popen)([str(pythonw), str(kit / 'helper.pyw'), '--quiet'], cwd=kit, creationflags=DETACHED)
        return True
    return False


def steam_play(kit, command, owner=None, popen=None, start_second=None, run=None):
    """helper.pyw --steam-play %command% (X4's launch options, when the player turned on "Steam's Play starts X4
    Online"): X4 opens in its multiplayer profile on the Multiplayer page, as from the desktop; its Single-player button
    ends that X4 and X4 starts with Steam's own command line (command), in the player's own profile. This process
    stays while either runs, so Steam counts X4 as running. command: the X4.exe path and Steam's arguments."""
    kit = Path(kit)
    identity = identity_of(kit)
    ensure_helper(kit, identity, owner, popen)
    mark = kit / 'repo' / '.local' / 'single-player.mark'
    mark.parent.mkdir(parents=True, exist_ok=True)
    mark.unlink(missing_ok=True)
    code = (start_second or second)(kit, None, extra=['--single-player-mark', str(mark)])
    if not mark.is_file():
        return code
    mark.unlink(missing_ok=True)
    if not command:
        return code
    exe = Path(command[0].strip('"'))
    return (run or subprocess.run)([str(exe), *command[1:]], cwd=str(exe.parent)).returncode


STEAM_BY_HAND = (f"{MOD_NAME} could not close Steam, so X4's Play in Steam may still start the mod.\n\n"
                 'In Steam: right-click X4: Foundations, Properties, General, Launch options: clear the line '
                 f'(it starts with "{{pythonw}}"). Then remove "{MOD_NAME}" (or "{OLD_NAMES[0]}", its old name) from your Steam '
                 'library (right-click, Manage, Remove non-Steam game), if it is still there.')


def fix_steam(kit, setup=None, shutdown=None, log=None, tell=None, restart=None, tries=2):
    """X4's own Play given back and X4 Online's library entry taken out (steamlib.SteamSetup.undo), also for options
    an older or removed install left. Steam writes its files again when it exits, so it is closed first when something
    is left (and started again afterwards); when it cannot be closed, tell (a message box, None for a silent
    uninstall) says what to clear by hand. True when nothing of X4 Online is left in Steam."""
    log = log or (lambda text: None)
    setup = setup or steamlib.SteamSetup(kit, log=log)
    if setup.undo():
        return True
    closed = False
    for _ in range(tries):
        if (shutdown or shutdown_steam)(log):
            closed = True
            if setup.undo():
                break
    done = not setup.leftovers()
    if closed:
        (restart or restart_steam)(log)
    if not done:
        log('steam: X4 Online is still in Steam (Steam did not close)')
        if tell:
            tell(STEAM_BY_HAND.format(pythonw=str(Path(kit) / 'python' / 'pythonw.exe')))
    return done


def restart_steam(log=print):
    """Steam started again after X4 Online closed it, through Explorer (not as a child of the installer)."""
    try:
        subprocess.Popen(['explorer.exe', 'steam://open/main'], creationflags=HIDDEN)
        log('steam: started again')
    except OSError as error:
        log(f'steam: not started again: {error}')


DESKTOP_SHORTCUT_KEY = r'Software\X4 Online\DesktopShortcut'


def remove_desktop_shortcut(identity=RELEASE, desktop=None, log=None):
    """Remove the product's desktop shortcut (<Desktop>\\<title>.lnk, and one an older version left under its name) during a
    real non-upgrade uninstall; True when one was there. The MSI keeps PlayOnlineDesktop in a Permanent component so upgrades
    update it in place without resetting Windows Explorer's desktop icon position; real uninstalls (helper.pyw --remove
    --uninstall) clean it up here."""
    folder = desktop if desktop is not None else user_folder(0x10)
    if folder is None:
        return False
    gone = False
    for title in (identity.title, *identity.old_titles):
        shortcut = Path(folder) / (title + '.lnk')
        try:
            if not shortcut.is_file() or shortcut.is_dir():
                continue
            shortcut.unlink()
        except OSError as error:
            if log:
                log(f'uninstall: desktop shortcut {shortcut} stays: {error}')
            continue
        gone = True
        if log:
            log(f'uninstall: removed desktop shortcut {shortcut}')
    return gone


def _remove_desktop_shortcut_registry(value_name='X4Online', log=None):
    """Best-effort cleanup of the HKCU KeyPath marker written by the Permanent PlayOnlineDesktop MSI component."""
    if os.name != 'nt':
        return False
    try:
        import winreg
        with winreg.OpenKey(winreg.HKEY_CURRENT_USER, DESKTOP_SHORTCUT_KEY, 0, winreg.KEY_SET_VALUE) as key:
            winreg.DeleteValue(key, value_name)
        try:
            winreg.DeleteKey(winreg.HKEY_CURRENT_USER, DESKTOP_SHORTCUT_KEY)
        except OSError:
            pass
        if log:
            log(f'uninstall: removed registry marker HKCU\\{DESKTOP_SHORTCUT_KEY}\\{value_name}')
        return True
    except OSError:
        return False


def uninstall(kit, setup=None, lanes=None, shutdown=None, log=None, tell=None, restart=None, desktop=None,
              clear_registry=None):
    """What X4 Online made outside its folder, taken out (helper.pyw --remove --uninstall: the installer's removal):
    the desktop shortcut (kept Permanent in the MSI so upgrades preserve its desktop icon position: nobody else takes it
    away, so it goes first, before anything that waits for Steam or can be stopped halfway), the Steam library entry and
    X4's launch options (steamlib.SteamSetup.undo; Steam closes first when X4's Play is X4 Online's, so that Steam does
    not write the old options back), and the game views (the lanes folder: hard links and junctions, removed by
    game.remove_view, which unlinks links and never enters them; a view an X4 runs from stays)."""
    log = log or (lambda text: None)
    identity = identity_of(kit)
    remove_desktop_shortcut(identity, desktop=desktop, log=log)
    if identity is RELEASE:
        if clear_registry is not None:
            clear_registry(log)
        elif desktop is None:
            _remove_desktop_shortcut_registry('X4Online', log=log)
    fix_steam(kit, setup=setup, shutdown=shutdown, log=log, tell=tell, restart=restart)
    try:
        folders = [Path(lanes)] if lanes else all_lanes(Path(kit) / 'repo' / '.local')
    except (SystemExit, OSError):
        folders = []
    for folder in folders:
        remove_lanes(folder, log)
    fardrive.remove(Path(kit) / 'repo' / '.local')


def removal_log(path=None):
    """A log for the removal and --fix-steam, outside the kit folder (which an uninstall takes away):
    %TEMP%\\x4online-removal.log. Writing it never fails the removal."""
    path = Path(path) if path else Path(os.environ.get('TEMP') or os.environ.get('TMP') or '.') / 'x4online-removal.log'

    def log(text):
        try:
            with path.open('a', encoding='utf-8', errors='backslashreplace') as f:
                f.write(time.strftime('%Y-%m-%d %H:%M:%S ') + text + '\n')
        except (OSError, ValueError):
            pass
    return log


def default_lanes():
    """The lanes folder x4ls lobby uses without --lanes: <the game's drive>\\x4ls-lanes."""
    install = game.find_install()
    return game.lanes_root(install)


def all_lanes(local=None, steam=None):
    """Every lanes folder X4 Online's lobbies may have used without --lanes (the removal's): <drive>\\x4ls-lanes of
    each X4 folder it knows (game.known_folders: Steam's X4, GOG's and the folder the player chose, also one whose X4
    is gone)."""
    out = []
    for folder in game.known_folders(steam, local):
        lanes = game.lanes_root(folder)
        if lanes not in out:
            out.append(lanes)
    if local is not None and (Path(local) / fardrive.COPIES).is_dir():   # X4 on a drive without links, maybe not there now
        lanes = fardrive.lanes(local)
        if lanes not in out:
            out.append(lanes)
    return out


def remove_lanes(lanes, log=print, clients=None):
    """Every game view in lanes that no running X4 was started from (game.remove_view), then the folder when empty.
    Returns the views removed."""
    from . import session
    lanes = Path(lanes)
    if not lanes.is_dir() or game.is_link_or_reparse(lanes):
        return []
    listed = running_commands() if clients is None else clients()
    if listed is None:   # nobody can say which X4s run: a view one of them plays from must not go
        log(f'uninstall: {lanes} stays: the running programs could not be listed')
        return []
    commands = ' '.join(str(item).lower() for item in listed)
    removed = []
    for view in sorted(lanes.iterdir()):
        if not (view / game.MARKER).is_file() or str(view).lower().replace('/', '\\') in commands.replace('/', '\\'):
            continue
        try:
            game.remove_view(view)
            removed.append(view)
        except (SystemExit, OSError) as error:
            log(f'uninstall: {view} stays: {error}')
    game.empty_held(lanes)
    try:
        lanes.rmdir()
    except OSError:
        pass
    return removed


def running_commands(clients=None):
    """The command lines of the X4s running on this PC, or None when nobody can say."""
    if sys.platform != 'win32':
        return []
    known = wineplat.listed({'x4.exe'})
    if known is not None:
        return [f'{path} {command}' for _pid, _name, path, command in known]
    out = wineplat.asked(['powershell', '-NoProfile', '-Command',
                          "Get-CimInstance Win32_Process -Filter \"Name='X4.exe'\" | ForEach-Object { $_.ExecutablePath + ' ' + $_.CommandLine }"])
    return None if out is None else [line for line in out.splitlines() if line.strip()]


def shutdown_steam(log=print, wait=60, steam=None, running=None):
    """Steam closed (steam.exe -shutdown), so that its files can be written; True once it is gone."""
    root = steam or steamlib.steam_root()
    running = running or steamlib.steam_running
    if root is None or not running():
        return not running()
    subprocess.Popen([str(Path(root) / 'steam.exe'), '-shutdown'], creationflags=HIDDEN)
    end = time.time() + wait
    while running() and time.time() < end:
        time.sleep(1)
    log('steam: closed' if not running() else 'steam: did not close')
    return not running()


INSTALLED_VERSION = 'installed-version.txt'   # repo/.local (kept across updates): the version the last install showed
INSTALLED_MARK = 'shown-by-installer-end-2'   # the note's second word: written by an installer's end that showed its window
INSTALLED_NAMED = 'named-silvers'   # its third word: that version had today's name (modname.MOD_NAME), and so has its icon


def argument_after(argv, name):
    if name in argv and argv.index(name) + 1 < len(argv) and not argv[argv.index(name) + 1].startswith('--'):
        return argv[argv.index(name) + 1].strip()
    return ''


def user_folder(csidl):
    """A folder of this user's (the desktop: 0x10, the Start menu's Programs: 0x02) as Windows says it, or None."""
    if os.name != 'nt':
        return None
    try:
        buffer = ctypes.create_unicode_buffer(1024)
        if ctypes.windll.shell32.SHGetFolderPathW(None, csidl, None, 0, buffer) == 0 and buffer.value:
            return Path(buffer.value)
    except (OSError, AttributeError):
        pass
    return None


def installed_shortcut(identity, folders=None):
    """The installed shortcut the installer's window starts, the same as a click on the icon (helper.pyw --play): the
    desktop's, else the Start menu's "(play)" (the Start menu's other one was the helper alone until 0.29.9, not the icon);
    one with an older version's name only when none has today's. None when none is there. folders: a test's (desktop, Start
    menu programs)."""
    desktop, menu = folders if folders is not None else (user_folder(0x10), user_folder(0x02))
    for folder, name in [place for title in (identity.title, *identity.old_titles)
                         for place in ((desktop, title), (menu, title + ' (play)'))]:
        if folder is None:
            continue
        candidate = Path(folder) / (name + '.lnk')
        try:
            if candidate.is_file():
                return candidate
        except OSError:
            continue
    return None


NOT_FOUND_YET = (f'{MOD_NAME} has not found X4: Foundations on this PC yet. When you start the mod, its window says how '
                 'to go on: install X4 through Steam or GOG, or choose the folder where X4 is.')


def install_perf(kit, argv):
    """helper.pyw --install-perf ... (RecordInstallPerf MSI custom action): writes repo/.local/install-perf.json
    with MSI stage timings. Always exits 0 and never raises."""
    try:
        local = Path(kit) / 'repo' / '.local'
        version = argument_after(argv, '--version')
        older = argument_after(argv, '--upgrade')
        raw_files = argument_after(argv, '--files')
        file_count = int(raw_files) if raw_files.isdigit() else 0
        note = local / INSTALLED_VERSION
        try:
            words = note.read_text(encoding='utf-8').split()
        except OSError:
            words = []
        previous = words[0] if words else ''
        perflog.record_msi_install(
            local,
            version=version,
            upgrade=bool(older),
            from_version=previous,
            file_count=file_count,
            t_start=argument_after(argv, '--t-start'),
            t_stop=argument_after(argv, '--t-stop'),
            t_keep=argument_after(argv, '--t-keep'),
            t_files=argument_after(argv, '--t-files'),
        )
    except BaseException:   # noqa: BLE001 - never fail an MSI install
        pass
    return 0


def installed(kit, argv, start=None, folders=None, locate=None):
    """helper.pyw --installed <version> [--upgrade <older product>] (the installer's last step, only when someone watches
    the install: tools/make_playtest_msi.py ShowInstalled): a window of the launcher's own says the version (updated from
    which), where the X4 Online icon is, and offers "Start X4 Online now" (the installed shortcut, through Explorer, as a
    click on the icon). Nothing starts by itself. start: a test's stand-in for progress.start_window."""
    kit = Path(kit)
    identity = identity_of(kit)
    version = argument_after(argv, '--installed')
    older = argument_after(argv, '--upgrade')
    local = kit / 'repo' / '.local'
    note = local / INSTALLED_VERSION
    try:
        words = note.read_text(encoding='utf-8').split()
    except OSError:
        words = []
    # the "from" only out of a note this code wrote (INSTALLED_MARK): a 0.26.5 note went stale over the 0.27 installers,
    # which showed nothing (owner 19 Dec); an update from such a one says "is updated to <version>"
    previous = words[0] if words[1:2] == [INSTALLED_MARK] else ''
    try:
        local.mkdir(parents=True, exist_ok=True)
        if version:
            note.write_text('\n'.join((version, INSTALLED_MARK, INSTALLED_NAMED, '')), encoding='utf-8')
    except OSError:
        pass
    if not progress.enabled():
        return 0
    link = installed_shortcut(identity, folders)
    data = progress.installed_snapshot(version, previous if older or previous else None, identity.title, link,
                                       upgrade=bool(older), log_path=local / 'helper.log',
                                       icon=link is None or not Path(link).stem.endswith(' (play)'),
                                       renamed=identity is RELEASE and INSTALLED_NAMED not in words)
    try:
        (locate or (lambda: game.locate(local=local)))()
    except (SystemExit, OSError):   # no X4 found (game.NotFound): said here once, calmly; the icon's window helps on
        data['lines'].append(NOT_FOUND_YET)
    data = shop.words(data)
    path = local / 'x4ls' / 'installed.json'
    try:
        progress.write_snapshot(path, data)
        (start or progress.start_window)(path, 0)
        perflog.update_msi_post(local, 'show_installed', from_version=previous)
    except (OSError, ValueError):
        return 1
    return 0


HELPER_ONLY = 'X4 Online (helper)'   # a release's shortcut in its own folder: the helper alone (make_playtest_msi.py)


def helper_shortcut(kit, identity):
    """The installed shortcut that starts the helper and nothing else: a release's in its own folder (the Start menu's
    opens X4), a playtest kit's in the Start menu."""
    if identity is RELEASE:
        return Path(kit) / (HELPER_ONLY + '.lnk')
    return Path(os.environ.get('APPDATA', '')) / 'Microsoft/Windows/Start Menu/Programs' / (identity.title + '.lnk')


def redirection_guarded():
    """True when this process refuses folder links made by a normal user (Windows' redirection guard). What Windows
    Installer starts inherits that, and an X4 started from there cannot open its game view (Win32 error 448)."""
    try:
        kernel = ctypes.WinDLL('kernel32')
        kernel.GetCurrentProcess.restype = ctypes.c_void_p
        kernel.GetProcessMitigationPolicy.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p, ctypes.c_size_t]
        flags = ctypes.c_uint(0)
        if not kernel.GetProcessMitigationPolicy(kernel.GetCurrentProcess(), 16, ctypes.byref(flags), 4):   # ProcessRedirectionTrustPolicy
            return False
        return bool(flags.value & 1)   # EnforceRedirectionTrust
    except (OSError, AttributeError):
        return False


def main(kit, snapshot=None, argv=None):
    """helper.pyw of a kit: --quiet starts the helper, without any message; --stop ends a running helper; --remove ends
    it and takes the menu extension out of X4 again. A release kit (snapshot None, release.json) runs the netplay helper
    under the release's own names. NO ARGUMENT is a click of the player's: a release opens X4 then, as its icon does.
    Until 0.29.9 that, too, only started the helper, which runs since the log-in: a click on "X4 Online" in Windows'
    Start menu, or Enter in Windows' search, did nothing at all and left no row (31 Dec). Its entry has --play now; one
    the player has pinned keeps the old words. In a playtest kit no argument is the helper, as before."""
    console.guard()
    argv = sys.argv[1:] if argv is None else argv
    kit = Path(kit)
    identity = identity_of(kit)
    if '--install-perf' in argv:
        return install_perf(kit, argv)
    if '--installed' in argv:
        return installed(kit, argv)
    if '--steam-play' in argv:
        return steam_play(kit, argv[argv.index('--steam-play') + 1:])
    if '--play' in argv:
        return play(kit, snapshot, first='--first' in argv)
    if not argv and identity is RELEASE:
        return play(kit, snapshot, by='"X4 Online" in the Start menu, or an entry pinned from there')
    if '--stop' in argv or '--remove' in argv:
        stop_bounded(identity.pipe, kit)
        if '--remove' in argv:
            for folder in game.known_folders(local=kit / 'repo' / '.local'):   # Steam's X4, GOG's, the chosen one
                try:
                    remove_menu(folder, identity)
                except OSError:
                    pass
        if '--uninstall' in argv:   # the installer's removal (not an upgrade): X4 Online out of Steam, the game views
            # --ui N: the installer's UILevel; a silent removal (msiexec /qn: 2) shows no message box
            ui = argv[argv.index('--ui') + 1] if '--ui' in argv and argv.index('--ui') + 1 < len(argv) else '5'
            tell = (lambda text: say(text, error=True, title=identity.title)) if not ui.isdigit() or int(ui) > 2 else None
            uninstall(kit, log=removal_log(), tell=tell)
        return 0
    if '--fix-steam' in argv:   # by hand (Start menu, or a broken install): X4's own Play back, no library entry
        log = removal_log()
        done = fix_steam(kit, log=log, tell=lambda text: say(text, error=True, title=identity.title))
        if done and '--quiet' not in argv:
            say(f'X4\'s Play in Steam starts X4 again, and "{MOD_NAME}" is not in your Steam library.', title=identity.title)
        return 0 if done else 1
    shortcut = helper_shortcut(kit, identity)
    if redirection_guarded() and shortcut.is_file() and '--guarded' not in argv:
        play_log(kit)('the helper: started by the installer, so Explorer starts it once more')
        subprocess.Popen(['explorer.exe', str(shortcut)])   # Explorer starts the helper again, without the guard
        return 0
    owner = first_instance(identity.pipe)
    if owner is None and replace_stale_helper(kit, identity):
        owner = first_instance(identity.pipe)
    if owner is None:   # one is running already (this kit's own): nothing to do, and nothing to say to the player
        play_log(kit)('the helper: one runs already, this one ends')
        return 0
    boot_t0 = time.monotonic()
    local = kit / 'repo' / '.local'
    perflog.set_local_dir(local)
    if identity is RELEASE:
        helper = NetHelper(kit, prefix=identity.pipe, prepare=netprep.prepare_on())   # the last hosted game, ahead
    else:
        helper = Helper(kit, snapshot, prefix=identity.pipe)
    try:
        install = game.find_install()
        helper.install = install   # passed down: the host starts, the continue's game data, the sessions made here
        with perflog.span('launch', 'steam_menu_sync', path=local) as menu_span:
            t_menu = time.monotonic()
            try:
                changed = install_menu(kit / 'steam-menu', install, identity)
                done = 'installed' if changed else 'up to date'
            except PermissionError as error:   # a folder this Windows user may not write (Program Files): the X4 Online
                changed, done = False, f'not written ({error.strerror or error})'   # icon needs no menu there
            menu_span['changed'] = bool(changed)
        perflog.update_msi_post(local, 'steam_setup', ms=(time.monotonic() - t_menu) * 1000.0)
        helper.log(f'menu extension {done} in {install}')
        if isinstance(helper, NetHelper):   # the PC's facts for problem reports (machine.json), in the background
            from . import netlobby
            netlobby.start_machine_facts(helper.local, helper.kit, install, helper.log)
    except (SystemExit, OSError) as error:
        # quiet: this runs at every log-in and right after an install (under the installer's window). The player hears
        # it when they click the X4 Online icon: its window says what is wrong and offers "Choose the X4 folder".
        helper.log(f'menu extension not installed: {error}')
        return 1
    perflog.record('launch', 'helper_boot', (time.monotonic() - boot_t0) * 1000.0, path=local)
    perflog.update_msi_post(local, 'helper_start')
    helper.run()   # silent: the player sees Multiplayer in X4's main menu, and a message box only for a problem
    return 0


# ---- a release kit's helper: netplay ----
# A pipe server answers only the names it made, so a request with typed text (a code, a game's name) cannot have a pipe
# of its own. Every netplay request is spelled through fixed pipes (docs/NETPLAY.md "Launcher notes"): <pipe>-tbegin
# clears the helper's buffer, <pipe>-t0 .. <pipe>-tf each add one hex digit, <pipe>-tend takes the buffer as the
# lowercase hex of the request's UTF-8 bytes. Every open is answered with the state, as every pipe is. (Begin and end
# cannot be tb and te: those are the digits b and e, and pipe names do not tell case apart.)
TEXT_BEGIN = 'tbegin'
TEXT_END = 'tend'
TEXT_DIGITS = tuple(f't{digit}' for digit in '0123456789abcdef')
TEXT_NAMES = (TEXT_BEGIN, TEXT_END, *TEXT_DIGITS)
TEXT_HEX_MAX = 400   # hex digits: a request of 200 bytes (the page's longest is a 100-byte code)
# openlog: the page's "Open log folder", a fixed name of its own so that it works when a spelled request does not.
# kit: returns this helper's install folder so a newer or moved install can detect and replace a stale helper.
LEGACY_NAMES = ('state', 'stop', 'join', 'openlog', 'kit', *(f'join{slot}' for slot in range(2, 9)))
TEXT_STALE_S = 5.0   # a spelled request whose next digit or end has not come for this long was cut off (logged)
STAMP = re.compile(r'^return \{stamp = \d+')


class TextRequests:
    """The spelled requests of the page (the helper's one client): one buffer, filled by the opens in their order (an
    open is answered before the page makes the next, so the digits cannot pass each other)."""

    def __init__(self, log, clock=time.time):
        self.log = log
        self.clock = clock
        self.lock = threading.Lock()
        self.digits = None      # None: no tbegin since the last tend
        self.too_long = False
        self.last_at = 0.0      # the last open of a begin or a digit
        self.loose = 0          # digits that came without a begin (counted, logged once at the next begin)

    def open(self, name):
        """One open of a text pipe; the request's text at tend, else None."""
        cut = None
        with self.lock:
            self.last_at = self.clock()
            if name == TEXT_BEGIN:
                if self.digits:   # the page began again before the end of the one before: that one was cut off
                    cut = self.digits
                loose, self.loose = self.loose, 0
                self.digits = ''
                self.too_long = False
            elif name != TEXT_END:
                if self.digits is None:
                    self.loose += 1
                elif len(self.digits) >= TEXT_HEX_MAX:
                    self.too_long = True
                else:
                    self.digits += name[1:]
                return None
        if name == TEXT_BEGIN:
            if cut is not None:
                self.log(f'netplay: a spelled request was cut off after {len(cut)} digits ({cut_kind(cut)}): '
                         'the page began the next one')
            if loose:
                self.log(f'netplay: {loose} spelled digit(s) came without a begin (ignored)')
            return None
        with self.lock:
            digits = self.digits
            too_long = self.too_long
            self.digits = None
        if digits is None:
            self.log('netplay: a spelled request ended without its begin (ignored)')
            return None
        text = netplay.request_from_hex(digits)
        if too_long or text is None:
            self.log(f'netplay: a spelled request is {"too long" if too_long else "not hex of UTF-8 text"} '
                     f'({len(digits)} digits, {cut_kind(digits)}; ignored)')
            return None
        return text

    def stale(self, limit=TEXT_STALE_S):
        """A request begun and not ended for `limit` seconds is dropped, with a row of the log: the page stopped in
        the middle (an open it could not make, a failure in its frame). The helper's loop asks every few tenths."""
        with self.lock:
            if self.digits is None or self.clock() - self.last_at < limit:
                return None
            digits, self.digits = self.digits, None
        self.log(f'netplay: a spelled request stopped after {len(digits)} digits ({cut_kind(digits)}) and never ended: '
                 "the page could not send the rest (its X4 log has REQUEST_UNSENT); it is dropped")
        return digits


def cut_kind(digits):
    """The kind of a request's first digits (its text up to the first '|'), for the log: never the typed fields."""
    text = bytes.fromhex(digits[:len(digits) // 2 * 2][:40]).decode('utf-8', 'replace')
    kind = text.split('|', 1)[0]
    return f'begins {kind!r}' if kind.isalpha() and kind.isupper() else 'no kind'


class TextPipes:
    """The helper's named pipes, fixed names. One digit can come many times in a row (the page tries an open that finds
    no free instance again at once, up to 100 times), so a listening instance of every name is there at all times: two
    threads per name, and each makes its next instance before it answers the open it has."""
    THREADS_PER_NAME = 2

    def __init__(self, prefix, answer, names, log=None):
        self.prefix = prefix
        self.answer = answer
        self.log = log
        self.failures = 0
        self.names = tuple(names)
        self.closing = False
        self.threads = [threading.Thread(target=self.serve, args=(name,), daemon=True)
                        for name in self.names for _ in range(self.THREADS_PER_NAME)]
        for thread in self.threads:
            thread.start()

    def create(self, name):
        import _winapi
        return _winapi.CreateNamedPipe(PREFIX + self.prefix + '-' + name, _winapi.PIPE_ACCESS_DUPLEX, 0,
                                       _winapi.PIPE_UNLIMITED_INSTANCES, 65536, 65536, 0, _winapi.NULL)

    def serve(self, name):
        import _winapi
        handle = None
        while True:
            if handle is None:
                try:
                    handle = self.create(name)
                except OSError:
                    if self.closing:
                        return
                    time.sleep(0.5)
                    continue
            try:
                _winapi.ConnectNamedPipe(handle, _winapi.NULL)
            except OSError as error:
                if error.winerror != 535:   # 535: the client was there before we waited
                    _winapi.CloseHandle(handle)
                    handle = None
                    continue
            if self.closing:
                _winapi.CloseHandle(handle)
                return
            try:
                following = self.create(name)
            except OSError:
                following = None
            try:
                _winapi.WriteFile(handle, self.answered(name).encode('utf-8'))
                ctypes.windll.kernel32.FlushFileBuffers(ctypes.c_void_p(int(handle)))
            except OSError:
                pass
            finally:
                _winapi.CloseHandle(handle)
            handle = following

    def answered(self, name):
        """answer(name), whatever it raises: a failure is logged and answered with an empty chunk (the page tells it
        from a state), and the pipe stays served. (A failure used to end the thread that served the name, without a
        row anywhere: two such opens, and the page could not reach that name any more.)"""
        try:
            return self.answer(name)
        except Exception as error:   # noqa: BLE001 - one open's failure must not take the name away
            self.failures += 1
            if self.log is not None and self.failures <= 20:
                import traceback
                self.log(f'netplay: the answer to {name} failed: {type(error).__name__}: {error}\n'
                         + traceback.format_exc()[-1500:])
            return ''

    def close(self):
        """End the threads: each waits for an open, so each name is opened until no instance answers."""
        self.closing = True
        for name in self.names:
            for _ in range(2 * self.THREADS_PER_NAME):
                if ask(self.prefix, name, timeout=0) is None:
                    break
        for thread in self.threads:
            thread.join(2)


class HelperBackend(netplay.Backend):
    """netplay's backend in the helper: listing games happens here; hosting and joining start X4 again in the
    disposable profile (the player's own profile must not run a session), once: what that X4 needs is readied here
    first (HostHandOver, JoinHandOver) while the Steam-started X4 shows the progress on its page."""

    def __init__(self, helper):
        self.helper = helper

    def restart_for(self, request):
        # MPPROFILE: the page's 'Restart in the multiplayer profile' (no game; start_lobby without a request)
        return request.kind in ('HOST', 'CONTINUE', 'MPPROFILE') or request.joins

    def start_refusal(self):
        """Why an X4 of X4 Online could not start now, or None. Asked before anything is made and before the X4 Steam
        started is closed (28 Dec: a player's was closed for one that stood at 'Steam client is required')."""
        if not self.helper.install:   # a test's helper: nothing of this PC is read
            return None
        why = steam.closed_to_us()
        if why:
            self.helper.log(f'no X4 started: {steamwhy.row(steamwhy.tried(steamwhy.facts))}')
        return why

    def handover_job(self, request):
        if request.kind == 'HOST':
            return HostHandOver
        if request.kind == 'CONTINUE':
            return ContinueHandOver
        if request.joins:
            return JoinHandOver
        return None

    def idle_lines(self):
        lines = [netplay.IDLE_LINES[0], 'Hosting or joining starts X4 once more, in its multiplayer profile, straight into the game.']
        if not self.helper.flow_config.master_url:
            lines.append('No master server for this release: games on the LAN, by invite code or by address.')
        return lines

    def installed_dlcs(self):
        try:
            packs = game.installed_dlcs(self.helper.x4_folder())
        except (SystemExit, OSError, ValueError):
            return None
        return {name: version for name, version in packs.items() if name not in self.not_loaded_dlcs()}

    def x4_has(self, here, off):
        """The player's own X4 says it here. A pack switched off in his own profile is on in the multiplayer one: only a pack
        X4 does not know at all counts as missing."""
        from . import dlcs
        try:
            given = game.installed_dlcs(self.helper.x4_folder())
        except (SystemExit, OSError, ValueError):
            return ()
        self.lacks = dlcs.not_loaded(given, here)
        return self.lacks

    def not_loaded_dlcs(self):
        return tuple(getattr(self, 'lacks', ()))

    def installed_mods(self):
        """{folder: entry} of the mods this PC has for its X4 (mods.installed), None when its X4 is not found."""
        from . import mods
        try:
            return mods.installed(self.helper.x4_folder())
        except (SystemExit, OSError, ValueError):
            return None

    def x4_install(self):
        try:
            return Path(self.helper.x4_folder())
        except (SystemExit, OSError, ValueError):
            return None

    def x4_page(self):
        """The profile X4 Online's own X4 starts in: what was pressed on its Extensions page before it was closed."""
        from . import profile
        return profile.PLAYER_PROFILE

    def workshop_sync(self, install, items, say, cancelled=None):
        """GETMODS' second step (netplay.Flow.get_mods): X4's own Workshop sync fetches the subscribed items. Its notice
        looks at the page's Cancel itself."""
        self.helper.workshop_sync(install, items, say)

    def host_starts(self, mode):
        """The starts the Host form offers: this PC's game data (the X4 Steam starts), read in the flow's thread."""
        return self.helper.host_starts(mode)

    # saved games (savedgames.py): the runs folder x4ls lobby --request writes (user's chosen saves_dir or .local/runs)
    def saved_games_folder(self):
        from . import game, session
        return game.default_runs(session.ROOT)

    def set_saves_folder(self, folder):
        from . import game, session
        chosen = game.save_saves_folder(folder)
        return chosen if chosen is not None else (session.ROOT / '.local/runs')

    def chat_name(self):
        """This player's name (playername.resolve): the page's, a /name kept in the multiplayer profile (the first
        lane's, where x4ls lobby plays), its Steam name; or ''."""
        return self.player_name()[0]

    def player_name(self):
        from . import playername, profile, savedgames
        return playername.resolve('', savedgames.profile_chat_name(profile.profile_dir(profile.PROFILES[0])))

    # how this PC's Steam starts X4 (steamlib.SteamSetup)
    def steam_view(self):
        # mp_profile: this X4 runs in the player's own profile: the page offers 'Restart in the multiplayer profile'
        if shop.HERE == shop.GOG:   # that button alone: Steam's Play has nothing to do with GOG's X4
            return {'mp_profile': True}
        view = self.helper.steam.view()
        return {**view, 'mp_profile': True} if isinstance(view, dict) else view

    def steam_play(self, on):
        self.helper.steam.want_play(on)
        if self.helper.steam.apply(self.helper.icon()):
            return (f"Steam's Play starts {MOD_NAME}." if on else "Steam's Play starts X4 as before.")
        return ('It takes effect once Steam is closed (Steam keeps that setting while it runs): close Steam, or '
                'Restart Steam.')

    def restart_steam(self):
        self.helper.want_steam_restart = True
        return None

    def single_player(self):
        return 'This X4 is your single-player X4 already.'

    def work_folder(self):
        return self.helper.local

    def log_path(self):
        return self.helper.log_file

    def open_log(self):
        self.helper.open_log_folder()

    def report_sources(self):
        from . import report
        return report.Sources(local=self.helper.local, runs=self.helper.local / 'runs')

    def playing(self):
        """A game may run in the multiplayer profile: no auto report from here now. The helper answers with the state of a
        lobby it started itself. Who starts with the icon plays under a launcher of which it hears nothing (until 1 Jan
        2027 it sent each round's save, 84 MB, in the middle of the next one): while such a launcher lives, the queue is
        that one's to send, on its page and between two games; the helper goes on when it has ended."""
        if getattr(self.helper, 'mirrored', None) is not None:
            return True
        kit = getattr(self.helper, 'kit_dir', None)
        return kit is not None and lobby_starting(kit_lobbies(kit))


READY_LINES = ('X4 closes now and starts again once, in its multiplayer profile, straight into the game.',)
# The restart notice of a host, a join, a continue (netplay.RESTART_KINDS): its first line, then what happens.
RESTART_VERBS = {'host': 'host', 'join': 'join', 'continue': 'continue', 'alone': 'host'}
RESTART_AFTER = 'X4 closes and comes back by itself, straight into the game.'


def restart_lines(kind, game, *extra):
    """"X4 will restart into the multiplayer profile to host <game>." and the lines after it."""
    return (f'X4 will restart into the multiplayer profile to {RESTART_VERBS[kind]} {game}.', *extra)


def host_game_name(request):
    """How the restart notice and the restarted X4 name a hosted game: 'the game "<name>"' or 'your game'."""
    name = netplay.clean_name(request.name) if request.name else ''
    return f'the game "{name}"' if name else 'your game'


def join_game_name(plan):
    """How they name a joined game: its listed name, its join code, or 'the game'."""
    kind, value, entry = plan
    name = entry.get('name') if isinstance(entry, dict) else None
    if isinstance(name, str) and netplay.clean_name(name):
        return f'the game "{netplay.clean_name(name)}"'
    if kind == 'target' and getattr(value, 'kind', '') == 'code' and getattr(value, 'code', ''):
        return f'the game {value.code}'
    return 'the game'
# Said once per helper run, in the first restart notice (the one restart a Steam-started X4 needs).
SKIP_TIP = (f'Next time start "{MOD_NAME}" (desktop, Start menu or Steam library): hosting or joining then needs no '
            'restart.')   # (a line of the page holds netplay.LINE_MAX_CHARS)


def ready_lines(helper, lines=READY_LINES):
    """A restart notice's lines, with SKIP_TIP the first time."""
    if getattr(helper, 'told_tip', True):
        return lines
    helper.told_tip = True
    return (*lines, SKIP_TIP)
CLOSE_NOTICE_S = 8   # the page's notice before X4 closes for a session made without it (the reason and the time)


def alone_lines(what, why):
    """The lines after the first of the 'alone' restart notice (a session made with X4 closed: too little memory)."""
    return (f'X4 closes first: {why}.',
            f'Then a second X4 prepares and saves a new game for {what} ({netkit.SESSION_TIME_TEXT}); a small window says so.',
            'X4 comes back by itself, straight into the game. The game is kept: hosting it again starts at once.')


def alone_notice_text(what):
    """The small window's text while the session is made with no X4 open (make_session_alone, netlobby.say_alone)."""
    return (f'{MOD_NAME} has started a second X4 to prepare and save a new game for {what} ({netkit.SESSION_TIME_TEXT}, '
            f'{netkit.SECOND_X4_MEMORY_TEXT}). It closes itself.\n\n'
            'X4 starts again by itself when the game is ready, straight into the game.')


def counts_text(players, opened):
    """'3 players' or '1 player and 2 drop-in slots' (as the host's page names a game)."""
    from . import nethost
    return nethost.counts_text(players, opened)


class HostHandOver(netplay.Job):
    """HOST in the Steam-started X4: the session for that many players is found in the kit (a release ships some,
    others were made here before) or made now, beside that X4, which stays on the page with the progress; then X4
    closes once and x4ls lobby --request HOST|... starts it again with that session (NETPLAY.md "Launcher notes").
    When this PC has too little memory free for a second X4 (or the capture beside failed), the page says so with the
    time it takes, X4 closes after a few seconds, a small window stands in for it while the session is made, and X4
    starts again by itself."""
    stall_limit = netplay.STALL_S

    def run(self):
        helper = self.flow.backend.helper
        request = self.request
        self.step('reading the starts this PC can host')
        getattr(helper, 'read_x4_build', lambda: None)()   # this PC's X4 build, for the master's game (reports R, S)
        if callable(getattr(self.flow, 'activate_host_mods', None)):
            self.flow.activate_host_mods()
        if request.players:
            total = request.players + request.open
            opened = netplay.drop_in_slots(request.players, request.open)
        else:   # the older page's HOST: the smallest game
            total, opened = netplay.PLAYERS_MIN, ()
        what = counts_text(total, opened)
        game = host_game_name(request)
        text = netplay.request_text(request)
        start, story = self.flow.host_start(request.start)   # a start that cannot be hosted is said here, X4 stays
        if start != netkit.HOST_SESSION_START:
            what += f' at the start {self.flow.start_label(start)}'
        # (drop-in slots: on the master's relay, or without the master on this PC's own relay: 11 Dec, no refusal here)
        kit = self.config.kit
        self.show('preparing', f'Getting the session for {what} ready...', progress={'what': 'session', 'done': 0.0})
        mode = request.mode or netkit.HOST_SESSION_MODE   # the page's Company: shared (coop) or own (factions)
        if mode != netkit.HOST_SESSION_MODE:
            what += ', every player with its own company'
        netprep.before_host(self, kit, total, mode, start, opened)   # the first game being prepared: waited for or stopped
        self.step(f'looking for a ready-made session for {what} (start {start}, story {story}, mode {mode})')
        asked = time.time()
        files = netkit.cached_session(kit, total, mode, start, opened, story, install=getattr(helper, 'install', None),
                                      log=self.flow.log)
        if files is not None:
            hit_ms = (time.time() - asked) * 1000.0
            self.flow.log(f'host: kept session reused {int(hit_ms)} ms ({Path(getattr(files, "overlay", "") or ".").parent.name})')
            perflog.record('host', 'new_session_total', hit_ms, cache_hit=True, start=start, players=total, mode=mode)
            netprep.note_hosted(kit, total, mode, start, opened, story)
            self.step('the kept session: built by this release')
            netkit.current_session(kit, files, self.flow.log)
            self.flow.log(f'netplay: HOST: the session for {what} is ready ({Path(files.overlay).parent.name})')
            self.flow.hand_over_ready(self, text, ready_lines(helper, restart_lines('host', game, RESTART_AFTER)),
                                      kind='host', game=game)
            return
        if kit.gate_dll is None:
            raise netplay.JobFailed('This kit has no gate DLL (native/x4lan_gate_64.dll): it cannot make a session.')
        self.step('checking the memory for a second X4')
        why = helper.beside_refusal()
        if why is None:
            self.step('preparing a new session beside X4')
            self.flow.log(f'host: kept session missing: made now (about {int(netkit.capture_seconds(kit))} s on this PC)')
            self.show('preparing', netkit.second_x4_text(f'a new game for {what}'),
                      'It closes itself when the game is saved. X4 stays here meanwhile, then restarts once, straight '
                      'into the game.', 'Cancel stops it.', netkit.miss_text(kit), progress={'what': 'session', 'done': 0.0})
            try:
                with perflog.span('host', 'new_session_total', cache_hit=False, start=start, players=total, mode=mode):
                    helper.make_session_beside(total, opened, self.session_progress, self.cancelled, start, story, mode)
            except netkit.KitError as error:
                self.check()   # cancelled: nothing more to do
                if not netkit.retry_alone(error):   # refused before its capture X4 started: X4 closed changes nothing
                    self.flow.log(f'netplay: the session could not be made beside this X4: {error} (its capture X4 never '
                                  'started: X4 stays open)')
                    raise
                self.flow.log(f'netplay: the session could not be made beside this X4: {error}')
                why = 'preparing it beside X4 did not work'
            else:
                netprep.note_hosted(kit, total, mode, start, opened, story)
                self.flow.hand_over_ready(self, text, ready_lines(helper, (
                    netkit.GAME_READY_TEXT, *restart_lines('host', game, RESTART_AFTER))), kind='host', game=game)
                return
        self.flow.log(f'netplay: HOST: the session for {what} is made with X4 closed ({why})')
        lines = restart_lines('alone', game, *alone_lines(what, why))
        self.flow.hand_over_ready(self, text, lines, quit_after=CLOSE_NOTICE_S,
                                  before_start=lambda: helper.make_session_alone(total, opened, what, start, story, mode),
                                  kind='alone', game=game)

    def session_progress(self, done):
        self.progress('session', done)


class ContinueHandOver(netplay.Job):
    """CONTINUE in the Steam-started X4: the continued game's session is made from the save here (x4ls continue, no X4
    needed: netkit.milestone_session keeps it in the kit's sessions), then X4 closes once and x4ls lobby --request
    CONTINUE|... hosts it with that session."""
    stall_limit = netplay.STALL_S

    def run(self):
        helper = self.flow.backend.helper
        saved = self.flow.saved_game(self.request.save)
        if saved is None:
            raise netplay.JobFailed('This saved game is not on this PC any more.', 'Look at the list of saved games again.')
        installed_fn = getattr(self.flow.backend, 'installed_dlcs', None)
        nethost.check_continue_dlcs(saved.get('save'), installed_fn() if callable(installed_fn) else None, self.flow.log)
        if callable(getattr(self.flow, 'activate_saved_mods', None)):
            self.flow.activate_saved_mods(self.flow.with_added_mods(saved, self.request))
        self.show('preparing', f"Getting the saved game {saved['game_name'] or saved['label']} ready...",
                  progress={'what': 'session', 'done': 0.0})
        self.step('making the continued session from the save')
        self.request = nethost.places_again(saved, self.request)
        try:
            players = int(getattr(self.request, 'players', 0) or 0) or saved['players']   # more: new players (add-player)
            plan = nethost.continue_plan(saved, self.request, *self.can_open(saved)) if players != saved['players'] else None
            netkit.milestone_session(self.config.kit, saved['save'], players, plan['open'] if plan else (),
                                     lambda done: self.progress('session', done), self.flow.log,
                                     new_start=plan['new_start'] if plan else None, game=getattr(helper, 'install', None))
        except netkit.KitError as error:
            raise netplay.JobFailed(*netkit.failure_lines('The saved game cannot be continued:', error)) from None
        game = f'the saved game "{saved["game_name"] or saved["label"]}"'
        self.flow.hand_over_ready(self, netplay.request_text(self.request),
                                  ready_lines(helper, restart_lines('continue', game, RESTART_AFTER)), kind='continue', game=game)


    def can_open(self, saved):
        """nethost.HostJob.can_open for the session made here: the lobby's host job decides the same way, so it finds this
        session made."""
        if not getattr(self.request, 'open_slots', ()):
            return True, ''
        from . import savedgames
        slot = int(getattr(self.request, 'slot', 0) or 0) or savedgames.own_slot(saved, self.flow.chat_name())[0]
        if slot != 1:
            return False, 'host'
        master, _note = self.flow.master()
        if master is None:
            return False, 'lan'
        return (False, 'server') if nethost.server_takes_nobody_late(self.flow) else (True, '')


class JoinHandOver(netjoin.JoinJob):
    """A join in the Steam-started X4: the game is joined at the master (or admitted by the LAN host), its session
    downloaded, checked and its overlay built here, while that X4 shows the progress; then the slot is given back, X4
    closes once, and x4ls lobby --request (the resolved join) joins again and finds everything in place (no download, no
    build): its X4 starts with the session. A join that cannot work (a bad code, another release, other DLCs) is said
    on this page, and X4 does not close."""
    stall_limit = netplay.STALL_S

    def run(self):
        self.step('reading what the join names')
        getattr(self.flow.backend.helper, 'read_x4_build', lambda: None)()   # said to the master (reports R, S)
        netprep.stop(self.config.kit, 'a game is joined', log=self.flow.log, check=self.check)
        plan = self.flow.join_plan(self.request)
        kind, value, entry = plan
        if kind == 'invalid':
            raise netplay.NothingToJoin(value)
        text = netplay.plan_text(plan)
        if kind == 'game':
            self.step('joining the game at the master server')
            self.join_master(game_id=value, listed=entry)
        elif value.kind == 'code':
            self.step('joining the game of the code at the master server')
            self.join_master(code=value.code, hint=value.addresses)
        else:
            self.step('joining the game on the local network')
            self.join_lan(value)
        self.step('ready: X4 starts again in its multiplayer profile')
        game = join_game_name(plan)
        self.leave_step = {'what': 'restart'}   # the host's page: "X4 restarting" while this X4 starts again
        self.tell_step('restart')
        self.flow.hand_over_ready(self, text, ready_lines(self.flow.backend.helper, restart_lines('join', game, RESTART_AFTER)),
                                  kind='join', game=game)

    def join_master(self, code=None, game_id=None, listed=None, hint=()):
        while True:
            try:
                self.joining = None
                self.master_files(code, game_id, listed)   # the slot is left again when this job ends
                return
            except netjoin.ModsHere:
                listed = None
                self.after_mods()

    def join_lan(self, target):
        while True:
            try:
                self.lan_files(target)   # its connection closes when this job ends, which frees the slot
                return
            except netjoin.ModsHere:
                self.after_mods()


STEAM_STEP_S = 10   # how often the helper looks whether Steam is closed (its files can be written then)
X4S_EVERY_S = 30    # how often the background preparation asks which X4s run (PowerShell, WMI)


def read_build(install, verify=None):
    """game.verify_exe(install) (game.local_build then names it to the master and the host), or netplay.JobFailed with
    a line for the player: their X4 is not the build that is played (game.refusal), or its X4.exe could not be read."""
    exe = Path(install) / 'X4.exe'
    try:
        return (verify or game.verify_exe)(install)
    except OSError as error:
        raise netplay.JobFailed(f"{MOD_NAME} could not read this PC's X4 ({exe}: {error.strerror or error}). Check in Steam "
                                "that X4 is installed completely (Properties, Installed Files, Verify integrity of game "
                                "files), then try again.") from None
    except SystemExit as refused:
        raise netplay.JobFailed(progress.plain_reason(refused, limit=400)) from None


class NetHelper:
    """The helper of a release kit (see the module text): the page's state and requests through pipes; Host and the
    joins start X4 again with x4ls lobby --request <the request>, and while that runs the state is that lobby's."""

    def __init__(self, kit, prefix=RELEASE.pipe, log=None, start=None, running=x4_running, net=None, master_url=None,
                 make=None, fits=None, release_mutex=None, notice=None, steam=None, starts=None, prepare=False,
                 x4s=None, install=None):
        """make, fits, release_mutex, notice: a test's stand-ins for netkit.make_session, netkit.beside_fits,
        release_player_mutex and Notice (a test never makes a session: that starts X4). starts: a test's stand-in for
        hoststarts.load (the Host form's starts from this PC's game data). prepare: a test's or tool's wish for the old
        background preparation of the first game (netprep.Preparer); False for every player since 9 Dec: nothing is
        prepared ahead of need, a session is made when a player presses Host, Continue or joins. x4s: a test's
        running_x4s. install: this PC's X4 as the helper's start found it (main sets it after the start, too).

        Every attribute is set before netplay.Flow is made: the flow starts threads in its constructor (the Host form's
        starts read this PC's game data through the backend at once), and a thread must never find this object half
        made (10 Dec, an installed rc2: "host starts: not read (AttributeError: 'NetHelper' object has no attribute
        'install')", the page had no start list)."""
        from . import netlobby
        self.kit_dir = Path(kit)
        self.prefix = prefix
        self.local = self.kit_dir / 'repo' / '.local'
        self.log_file = self.local / 'helper.log'
        self.mirror = self.local / 'helper-state.lua'
        self.log = log or self.write_log
        self.start = start or self.start_lobby
        self.running = running
        self.make = make or netkit.make_session
        self.fits = fits or netkit.beside_fits
        self.release_mutex = release_mutex or release_player_mutex
        self.notice = notice or Notice
        self.windows = start is None   # the launcher's own window (progress.stage) for a real helper, not a test's
        self.stage = None
        self.steam = steam or steamlib.SteamSetup(self.kit_dir, log=self.log)
        self.want_steam_restart = False
        self.told_tip = False
        self.load_starts = starts
        self.stopping = False
        self.text = TextRequests(self.log)
        self.lock = threading.Lock()
        self.mirrored = None       # (the lobby's state text, the stamp it is answered with) while a session runs
        self.stamp = 0             # the helper's own count: one more for every new state it answers with
        self.flow_stamp = None     # the flow's stamp the last answer was made of
        self.kit = netkit.Kit(self.kit_dir)
        if master_url is None:
            master_url = netlobby.master_url(lobby.LobbyOptions(), self.kit)
        self.flow_config = netplay.FlowConfig(kit=self.kit, release=self.kit.release, master_url=master_url)
        self.page_seen = False
        self.page_heard = 0.0   # when the Steam-started X4's page last opened a pipe
        self.x4s = x4s or running_x4s
        self.x4s_at = 0.0
        self.own_x4s = []
        self.preparer = None
        self.prep_notice = None
        self.install = install   # this PC's X4 as the helper's start found it (main), passed down to what reads its files
        self.choice = game.chosen_folder(self.local)   # follow_choice
        self.flow = netplay.Flow(self.flow_config, HelperBackend(self), net=net, log=self.log)   # its threads start here
        self.flow.state.stick(log=str(self.log_file))   # the page names it where something failed
        if prepare:
            self.preparer = netprep.Preparer(self.kit, self.log, make=self.make, fits=self.fits, blocked=self.prepare_blocked,
                                             before=self.prepare_before, interrupt=self.prepare_interrupt,
                                             announce=self.prepare_notice)

    write_log = Helper.write_log

    def x4_folder(self):
        """This PC's X4 folder: the one the helper's start found (main: game.find_install, Steam's libraries, then the
        folder the player chose), else looked for now with that finder (a helper that did not start through main)."""
        return self.install or game.find_install()

    def read_x4_build(self):
        """This PC's X4.exe read in the helper's own process before a Host or a join from X4's Multiplayer page (18 Dec,
        reports R, S: the helper never read it, so its join told the master no X4 build and the master refused it: 'this
        PC did not say its X4 build'; its Host said none either). Read again at every Host and join (Steam may have
        updated X4 since the helper started). Only the X4 folder the helper's start found (main): a helper without one
        (a test) reads nothing here. A refusal says plainly what is wrong with this PC's X4 (netplay.JobFailed)."""
        if not self.install:
            return None
        return read_build(self.install)

    def workshop_sync(self, install, items, say, start=None, wait=None, clock=time.time, sleep=time.sleep):
        """X4 fetches the game's Workshop items itself (workshop.py's text): the page's X4 (if one runs) closes after a
        notice, the player's own X4 starts from its folder as Steam's Play starts it (its Workshop sync on, in the
        player's own profile), and this returns once every item ([{workshop, name, version}]) is in X4's extensions
        folder in the host's version and X4 stands in its start menu (its sync is over). workshop.WorkshopError when the
        player cancelled, X4 did not close, X4 ended first, an item did not come or the sync took too long. start, wait: a
        test's stand-ins for workshop.start_own_x4 and wait_installed."""
        from . import workshop
        listed = ', '.join(workshop.names(items))
        if self.running():
            self.flow.state.set('restart', (f'Steam: subscribed to {listed}.'[:netplay.LINE_MAX_CHARS],
                                            'X4 fetches Workshop mods itself when it starts: X4 closes now and starts '
                                            'again in your own profile, where its Workshop sync gets them.'),
                                quit_after=WORKSHOP_QUIT_S)
            end = clock() + 90
            while self.running() and clock() < end:
                if self.flow.state.phase != 'restart':   # the page's Cancel: X4 stays
                    raise workshop.WorkshopError('cancelled: X4 stays open')
                sleep(0.5)
            if self.running():
                raise workshop.WorkshopError('X4 did not close by itself: close it first')
        self.log(f'netplay: Workshop: the player\'s own X4 starts from {install} for its Workshop sync ({listed})')
        workshop.forget_sync_logs()
        began = time.time()
        process = (start or workshop.start_own_x4)(install, log=True)
        say('X4 starts in your own profile; its Workshop sync window shows the download...')
        shown = []

        def waiting(missing):
            text = 'Waiting for X4\'s Workshop sync: ' + ', '.join(workshop.names(missing))
            if shown != [text]:
                shown[:] = [text]
                say(text)
        (wait or workshop.wait_installed)(install, items, process=process, on_wait=waiting,
                                           over=lambda: workshop.in_start_menu(began))
        self.log(f'netplay: Workshop: X4\'s sync installed {listed}')

    def game_kw(self):
        """make_session's game for the sessions made here: the folder the start found (none: new-session looks itself,
        with the same finder)."""
        return {'game': self.install} if self.install else {}

    def open_log_folder(self):
        """Explorer at the helper's log (the page's Open log folder)."""
        self.log(f'netplay: OPENLOG: {self.log_file.parent}')   # (the row makes the file, so Explorer can select it)
        if os.name == 'nt':
            subprocess.Popen(['explorer', f'/select,{self.log_file}'], creationflags=HIDDEN)

    @property
    def phase(self):
        return self.flow.state.phase

    def state_text(self):
        """The answer to an open: the flow's state, or while a session runs, the lobby's (restamped: the page tells a
        new state by its stamp, and the two count apart)."""
        with self.lock:
            if self.mirrored is not None:
                try:
                    text = self.mirror.read_text(encoding='utf-8')
                except OSError:
                    text = self.mirrored[0]
                if text != self.mirrored[0] and STAMP.match(text):
                    self.stamp += 1
                    self.mirrored = (text, self.stamp)
                return STAMP.sub(f'return {{stamp = {self.mirrored[1]}', self.mirrored[0], count=1)
            # Every new state of the flow gets the next stamp of the helper's count. (It was the larger of the two
            # counts: after a game, whose mirrored states had counted on, the flow's next states came with the stamp
            # the page had already, and the page kept what it showed: the public list, for one, never came.)
            stamp = self.flow.state.view()[0]
            if stamp != self.flow_stamp:
                self.flow_stamp = stamp
                self.stamp += 1
            return self.flow.state.text(self.stamp)

    def answer(self, name):
        """A pipe was opened: its name is the request (a spelled one at tend). Never waits: X4's menu reads this in its
        frame."""
        if name == 'kit':
            return str(self.kit_dir)
        self.page_heard = time.time()
        if not self.page_seen:
            self.page_seen = True
            self.log(f"netplay: X4's Multiplayer page reached the helper (first open: {name})")
        if name == 'stop':
            self.stopping = True
        elif name in TEXT_NAMES:
            text = self.text.open(name)
            if text is not None:
                self.handle(text)
        elif name == 'openlog':
            self.handle('OPENLOG')
        elif name.startswith('join'):   # the older pipe names: join (the code on the clipboard), join<k>
            self.handle(name.upper())
        return self.state_text()

    def handle(self, text):
        if self.mirrored is not None:   # a game runs in the multiplayer profile; this page waits for it
            self.log(f'netplay: {text[:40]} while a game runs (ignored)')
            return
        self.flow.request(text)

    def start_lobby(self, request):
        """X4 in the disposable profile with the request already made (x4ls lobby --request); (exit code, output). The
        restarted X4's page says 'Restarted into the multiplayer profile for <game>' (--restarted, self.restarted_game)."""
        game = getattr(self, 'restarted_game', '')
        base = [str(kit_python(self.kit_dir)), 'repo/tools/x4ls.py']
        check = subprocess.run([*base, 'doctor'], cwd=self.kit_dir, capture_output=True, text=True, encoding='utf-8', errors='replace',
                               creationflags=HIDDEN)
        if check.returncode:
            return check.returncode, (check.stdout + check.stderr).strip()
        out = self.local / 'helper-lobby.log'
        out.parent.mkdir(parents=True, exist_ok=True)
        if request == 'MPPROFILE':
            # the page's 'Restart in the multiplayer profile': X4 on its Multiplayer page with no request, and it stays
            # there after a game (no --close-when-over): the next Host or Join needs no restart (host-norestart)
            command = [*base, 'lobby', '--kit', str(self.kit_dir), '--show', '--state-mirror', str(self.mirror)]
        else:
            command = [*base, 'lobby', '--kit', str(self.kit_dir), '--request', request, '--show', '--close-when-over',
                       '--player-closes', '--state-mirror', str(self.mirror)]
        if game:
            command += ['--restarted', game]
        stage = getattr(self, 'stage', None)
        env = None
        if stage is not None:   # the lobby goes on with this window and this wait (progress.go_on)
            env = stage.child_env()
            stage.pause()
        with out.open('w', encoding='utf-8', errors='replace') as f:
            code = subprocess.run(command, cwd=self.kit_dir, stdout=f, stderr=subprocess.STDOUT, creationflags=HIDDEN,
                                  env=env).returncode
        return code, out.read_text(encoding='utf-8', errors='replace').strip()

    def session(self, request, before_start=None, game=''):
        self.log(f'{request[:80]} asked for: waiting for X4 to close')
        end = time.time() + 90
        while self.running() and time.time() < end:
            if not self.flow.restart_pending():   # the page's Cancel: X4 stays, nothing starts
                self.log(f'{request.split("|", 1)[0]}: the player cancelled the restart; X4 stays')
                return
            time.sleep(0.5)
        if not self.flow.restart_pending():
            self.log(f'{request.split("|", 1)[0]}: the restart was cancelled; nothing starts')
            return
        if self.running():
            self.log('X4 did not close')
            self.flow.state.set('error', ('X4 did not close by itself.', 'Close it, start it again and choose once more.'))
            return
        self.log(f'{netkit.RESTART_MARK}: the Steam-started X4 closed for {request.split("|", 1)[0]}; '
                 'the next X4 starts in its multiplayer profile')
        self.stage = self.handover_stage(request, before_start is not None)
        if before_start is not None:
            try:
                before_start()
            except (SystemExit, Exception) as error:   # the session was not made: nothing to start X4 again for
                self.log(f'the game could not be prepared: {error}')
                if not progress.stage_failed(self.stage, 'The game could not be prepared.', str(error),
                                             log_path=self.log_file,
                                             help=['Start X4 again and choose once more.']):
                    say(f'The game could not be prepared:\n\n{error}\n\nStart X4 again and choose once more. More in '
                        f'{self.local}', error=True, title=RELEASE.title)
                self.stage = None
                self.flow.cancel()
                return
            progress.stage_step(self.stage, 'x4', 'The game is ready: X4 opens again in its multiplayer profile.')
        self.mirror.parent.mkdir(parents=True, exist_ok=True)
        waiting = netplay.State()
        waiting.set('session', ('A multiplayer game runs in X4\'s multiplayer profile.',
                                'Close that window first if you want to play alone.'))
        lobby.write_atomic(self.mirror, waiting.text())
        with self.lock:
            self.stamp += 1
            self.mirrored = (waiting.text(), self.stamp)
        try:
            self.restarted_game = game   # start_lobby's --restarted
            code, text = self.start(request)
        finally:
            with self.lock:
                self.mirrored = None
                self.flow_stamp = None   # the next answer is the flow's again: a new stamp
        self.log(f'the game ended with code {code}')
        # The game's saves are in the kit's runs folder now: the page lists them (Continue a game) once it is back. The
        # list was read when the helper started; without this the game just played was missing from it, and Continue
        # went to an older game of the same name (3 Dec: tonight's "X4 game" was not listed, the one of 1 Dec was).
        self.flow.show_saved_games()
        stage, self.stage = getattr(self, 'stage', None), None
        if code:
            self.log(text[-3000:])
            if not progress.stage_failed(stage, progress.plain_reason(text), text, log_path=self.local / 'helper-lobby.log',
                                         title='The multiplayer game did not start, or ended with a problem.'):
                say('The multiplayer game did not start, or ended with a problem.\n\n' + text[-1200:]
                    + f'\n\nMore in {self.local}', error=True, title=RELEASE.title)
        else:
            progress.stage_done(stage)
        self.flow.cancel()

    def handover_stage(self, request, preparing):
        """The window while the Steam-started X4 is closed and the next one starts (a hand-over: X4 restarts once into
        the multiplayer profile): the request's wait, at its preparation (a session made with X4 closed) or at X4's
        start. None with the window off (X4MP_PROGRESS=0) or for a test helper (self.windows False)."""
        kind = progress.request_kind(request)
        if kind is None or not getattr(self, 'windows', True):
            return None
        feed = progress.stage(self.local / 'x4ls' / 'progress-handover.json', kind, log=self.log,
                              log_path=self.local / 'helper-lobby.log')
        if feed is not None:
            if preparing and feed.tracker.has('preparing'):
                progress.stage_step(feed, 'preparing', 'A second X4 prepares and saves the new game (about 2 minutes); '
                                                       'X4 opens again by itself when it is ready.')
            else:
                progress.stage_step(feed, 'x4', 'X4 closed: it opens again in its multiplayer profile with the game.')
        return feed

    # ---- a session made here, for HOST (HostHandOver) ----
    def beside_refusal(self):
        """Why the capture of a new session cannot run beside the Steam-started X4 (a line for the page), or None."""
        if not self.fits():
            return f'this PC has less than {netkit.BESIDE_FREE_GIB} GB of memory free for a second X4'
        return None

    def host_starts(self, mode):
        """hoststarts.load of the X4 Steam starts (or the test's stand-in)."""
        from . import hoststarts
        if self.load_starts is not None:
            return self.load_starts(mode)
        return hoststarts.load(self.x4_folder(), mode=mode, log=self.log)

    def make_session_beside(self, players, opened, progress, cancelled, start=netkit.HOST_SESSION_START, story=None,
                            mode=netkit.HOST_SESSION_MODE):
        """The session made while the Steam-started X4 stays on its page: its instance mutex is freed first (X4 lets one
        process have it; the capture is a second X4 in its own profile and view), then x4ls new-session runs beside it,
        its window never taking the focus. KitError when it could not be made. start, story: the game's start and
        whether each player has its story (Flow.host_start)."""
        found, freed = self.release_mutex(self.log)
        if found and not freed and instance_mutex_exists():   # (none freed and none there: freed by an earlier Host)
            raise netkit.KitError('the X4 that Steam started holds its instance mutex, and it could not be freed')
        return self.make(self.kit, players, mode, start, progress, self.log,
                         cancelled, open_slots=opened, beside=True, story=story, **self.game_kw())

    # ---- the first game, prepared in the background (netprep.Preparer: only when prepare=True, never for a player) ----
    def prepare_blocked(self):
        """Why the helper's side lets no background preparation start now, or None: a game runs or is being made on its
        page, or X4 runs in the player's own profile without its Multiplayer page open (a single-player game, maybe)."""
        if self.mirrored is not None:
            return 'a game runs in the multiplayer profile'
        job = self.flow.job
        if (job is not None and job.alive()) or self.flow.state.phase not in netprep.IDLE_PHASES or self.flow.handover:
            return f'the page is {self.flow.state.phase}'
        if time.time() - self.page_heard < netprep.PAGE_SEEN_S or not self.running():
            return None
        if time.time() - self.x4s_at > X4S_EVERY_S:   # WMI is slow: the list is asked for twice a minute at most
            self.x4s_at = time.time()
            try:
                self.own_x4s = self.x4s()[1]
            except (OSError, subprocess.SubprocessError) as error:
                self.own_x4s = [f'the running X4s could not be listed ({error})']
        if self.own_x4s:
            return 'X4 runs in your own profile, not on its Multiplayer page'
        return None

    def prepare_interrupt(self):
        """A reason for a running background preparation to stop: a game starts from the helper's page."""
        if self.mirrored is not None:
            return 'a game runs in the multiplayer profile'
        if self.flow.state.phase in netprep.GAME_PHASES:
            return f'the page is {self.flow.state.phase}'
        return None

    def prepare_before(self):
        """Right before the background capture: an X4 the player started from Steam (on its Multiplayer page) holds X4's
        instance mutex, which the capture X4 needs at its start: it is freed, as for a Host beside it."""
        if self.running():
            self.release_mutex(self.log)

    def prepare_notice(self, starting):
        """The background preparation's second X4 starts (starting) or has ended. An X4 page shows it (netprep.page_view);
        with none open (no X4 runs, the page not heard lately) a small window of Windows' own says it meanwhile."""
        if not starting:
            notice, self.prep_notice = self.prep_notice, None
            if notice is not None:
                notice.close()
            return
        if time.time() - self.page_heard < netprep.PAGE_SEEN_S or self.running():
            return
        self.log('netplay: background preparation: no X4 page is open, a small window says it')
        self.prep_notice = self.notice(RELEASE.title, netprep.NOTICE_TEXT)
        self.prep_notice.show()

    def tidy(self):
        netprep.tidy(self.kit, self.log)

    def make_session_alone(self, players, opened, what, start=netkit.HOST_SESSION_START, story=None, mode=netkit.HOST_SESSION_MODE):
        """The session made after the Steam-started X4 closed (it had no room beside it): a small window says so
        meanwhile, as no X4 is open."""
        notice = None
        if getattr(self, 'stage', None) is None:   # the window says it with its steps (handover_stage)
            notice = self.notice(RELEASE.title, alone_notice_text(what))
            notice.show()
        try:
            return self.make(self.kit, players, mode, start, None, self.log,
                             None, open_slots=opened, story=story, **self.game_kw())
        finally:
            if notice is not None:
                notice.close()

    def steam_username(self):
        from . import playername
        return playername.steam_username(own_lobby=True)

    def icon(self):
        """The library entry's icon: X4's own (its exe in the installation; nothing of it is copied)."""
        try:
            exe = self.x4_folder() / 'X4.exe'
            return str(exe) if exe.is_file() else ''
        except (SystemExit, OSError):
            return ''

    def steam_step(self):
        """Every few seconds: while Steam is closed, its X4 Online entry and X4's Play as the player wants them
        (steamlib.SteamSetup.apply); a Restart Steam asked for: X4 closes, Steam closes, the setting is written, Steam
        starts again."""
        self.follow_choice()
        if shop.HERE == shop.GOG:   # nothing of GOG's X4 goes into Steam's files
            return
        if self.want_steam_restart:
            self.want_steam_restart = False
            self.restart_steam()
        try:
            if self.steam.apply(self.icon()):
                self.flow.refresh_steam()
        except Exception as error:   # the page goes on without it
            self.log(f'steam: not applied: {type(error).__name__}: {error}')

    def follow_choice(self):
        """The player picked the other shop's X4 on a page (X4COPY), or another folder in the launcher's window: this
        helper, which runs since the log-in, goes on with that X4, and its menu gets the Multiplayer page too."""
        if not self.install:
            return
        choice = game.chosen_folder(self.local)
        if choice == self.choice:
            return
        self.choice = choice
        try:
            self.install = game.find_install(local=self.local)
            install_menu(self.kit_dir / 'steam-menu', self.install, identity_of(self.kit_dir))
            self.log(f'X4 Online plays the X4 in {self.install} from now on ({shop.NAMES[shop.HERE]})')
        except (SystemExit, OSError) as error:
            self.log(f'the X4 the player chose: {error}')
        self.flow.refresh_steam()

    def restart_steam(self):
        self.flow.state.set('restart', ('Steam closes and starts again so that its Play starts X4 as you chose.',
                                        'X4 closes now; start it again from Steam once Steam is back.'), quit_after=4)
        end = time.time() + 90
        while self.running() and time.time() < end:
            time.sleep(0.5)
        root = steamlib.steam_root()
        if root is not None and shutdown_steam(self.log):
            self.steam.apply(self.icon())
            subprocess.Popen([str(root / 'steam.exe')], creationflags=HIDDEN)
        self.flow.cancel()

    def run(self):
        pipes = TextPipes(self.prefix, self.answer, (*LEGACY_NAMES, *TEXT_NAMES), log=self.log)
        self.log(f'helper ready (pid {os.getpid()}, kit {self.kit_dir}, release {self.kit.release})')
        try:
            from . import playername
            pname, psource = self.flow.player_name()
            sname = pname if psource == 'steam' else self.steam_username()
            self.log(playername.identity_line(name=pname, steam_name=sname, prefix='helper'))
        except Exception:   # noqa: BLE001 - identity log never disrupts helper startup
            pass
        steam_at = prepare_at = view_at = 0.0
        tidying = threading.Thread(target=self.tidy, name='netplay-tidy', daemon=True)
        tidying.start()   # the sessions an upgrade set aside put back (a rename; nothing is made or built at the start)
        try:
            while not self.stopping:
                game = self.flow.take_handover_game()
                request, before_start = self.flow.take_handover_with()
                if request:
                    self.session(request, before_start, game)
                now = time.time()
                if now - steam_at > STEAM_STEP_S:
                    steam_at = now
                    self.steam_step()
                if self.preparer is not None and now - prepare_at > netprep.STEP_S and not tidying.is_alive():
                    prepare_at = now
                    self.prepare_step()
                if self.preparer is not None and now - view_at > 1.0:
                    view_at = now
                    self.flow.background(*netprep.page_view(self.kit))
                self.text.stale()
                time.sleep(0.2)
        finally:
            if self.preparer is not None:
                self.preparer.stop()
            self.flow.cancel()
            pipes.close()
        self.log('helper stopped')

    def prepare_step(self):
        try:
            self.preparer.step()
        except Exception as error:   # noqa: BLE001 - the helper goes on without it
            self.log(f'netplay: background preparation: {type(error).__name__}: {error}')
