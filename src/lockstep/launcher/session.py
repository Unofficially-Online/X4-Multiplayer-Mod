"""One lockstep session: relay + N windowed clients, monitored, collected, cleaned up.

State for crash recovery lives in <state>/session.json; `x4ls clean` uses it to stop
owned processes and remove views even after the launcher itself died.
"""
from dataclasses import dataclass, field
import json
import math
import os
from pathlib import Path
import random
import re
import secrets
import shutil
import socket
import subprocess
import sys
import time

from . import background, chatlog, closehang, dlcs, exitwhy, extension, fardrive, game, hangstacks, hostswitches, instance, modoptions, modscripts, ownsettings, perflog, priority, relayask, profile, savetext, steam, timelines, wineplat
from . import saves as periodic

ROOT = Path(__file__).resolve().parents[3]
RELAY = ROOT / 'tools/dev/native_gate_relay.py'
STOP_OK = re.compile(r'NATIVE_GATE STOP .*reason=1 restored=1')
# ERROR rows fail the session, except the defaults' loud warnings: DEGRADED (a watched status counter grew) and
# DEFAULT_SKIPPED (a default that cannot apply), which the probe writes while the session runs on.
FAIL = re.compile(r'NATIVE_GATE (?:ERROR (?!DEGRADED |DEFAULT_SKIPPED )|REFUSED)|NATIVE_GATE STOP .*reason=(?!1 )[0-9]+|'
                  r'Error while executing.*native_(?:gate|construction|management)_[a-z_]+')
# Play sessions (x4ls play): the same rows are logged to errors.log instead of ending the session; KIND names a row's kind
# (the console shows the first row of each kind per client). The relay's notices go to desyncs.log, never into the game.
KIND = re.compile(r'NATIVE_GATE (ERROR \S+|REFUSED \S+|STOP .*?reason=\d+)|(Error while executing)')
STOP_ANY = re.compile(r'NATIVE_GATE STOP .*?reason=(\d+)')
# The probe's own refusal (a Lua error in native_gate_probe.lua) before the gate armed: that client never plays (hj11, 8 Nov:
# a Linux-only key refused at boot, and the session waited out its --timeout of 25 minutes).
PROBE_REFUSED = re.compile(r'NATIVE_GATE ERROR (?:\[string "[^"]*native_gate_probe\.lua"\]|[^\s:]*native_gate_probe\.lua):\d+: (.*)')
# A play session ends one tick after its pilot window: at window end + 1 every client hands its controls back to X4
# (pilot_controls_release), and from then on each window plays on alone, so later ticks are not the same world any more.
# It used to run to end + 3: with a person holding the controls the last two ticks then differed and the summary said
# desync for a game that had been in sync for its whole played window (9 Nov: window 40..3640, equal through 3641).
PLAY_TAIL_TICKS = 1
# A session's length is its pilot window, counted in steps (minutes at 30 a second, build_play_overlay.py): at its end the
# relay stops every client. A hosted, continued or joined game has none to speak of: NO_LIMIT_MINUTES is the most the gate
# takes (PILOT_TICK_MAX 8,388,607 steps: 77 hours at 30 Hz, 38 at 60). The sessions of releases up to 0.26 say
# OLD_LIMIT_MINUTES, which only was the playtest kits' default: it counts as no limit.
NO_LIMIT_MINUTES = 4660
OLD_LIMIT_MINUTES = 40


def game_minutes(minutes):
    """The length of a game hosted or continued from a session of `minutes`: its own, the old default as no limit."""
    return NO_LIMIT_MINUTES if minutes == OLD_LIMIT_MINUTES else minutes


def length_text(recipe):
    """', 20 minutes' for a session that ends by itself, '' for one without a limit (game_minutes)."""
    minutes = recipe.get('minutes')
    if not isinstance(minutes, (int, float)) or game_minutes(minutes) >= NO_LIMIT_MINUTES:
        return ''
    return f', {minutes:g} minutes'

PLAY_NOTICE = re.compile(r'NATIVE_GATE (DESYNC|DESYNC_CAUSE|EXTENSIONS_MISMATCH|RESYNC|CLOCK_SPLIT|STALL|BUSY|DROP|HOST_LEFT|HOST_LEFT_END) ')
LOADED_EXTENSIONS_ROW = re.compile(r'NATIVE_GATE LOADED_EXTENSIONS count=(\d+) exts=([^\r\n]*)')
# Busy is not gone (stall-1, 9 Dec: the host's X4 held its main loop 22.7 s at step 2 on a cold disk, and the relay's
# stall drop ended the game). The gate answers the relay's pings on X4's main thread, so a long step is silence there;
# this launcher says every ALIVE_EVERY_S that its X4 lives (Alive: NGALIVE), and the relay then waits up to its
# --stall-busy-ms for it. An X4 that exited, whose gate stopped or whose crash note names a crash is no longer said alive.
# An X4 that exited with neither its gate's stop row nor its session's end (End task, a crash: its gate sent no NGLEAVE)
# is said gone (Alive.gone: NGALIVE with 0): the relay drops it at once, not after its stall bound (18 Dec, ch1b: 15 s).
ALIVE_EVERY_S = 2.0
BUSY_NOTICE = re.compile(r'NATIVE_GATE BUSY slot=(\d+) .*? drop_after_s=(\S+)')
BUSY_DEAF = ' why=deaf '       # its X4 waits like everybody's and hears nothing (native_gate_adaptive.DEAF_S): no hang
BUSY_SILENT = ' why=silent '   # nothing is heard of that PC: its connection or the PC itself is gone (native_gate_adaptive.SILENT_BOUNDS)
CRASH_ROW = re.compile(rb'NATIVE_GATE CRASH ')   # the crash note's last-chance line (lockstep_crash_note.h): X4 is ending
RELAY_FAILED = re.compile(r'^NATIVE_GATE tick=\d+ failure=(?!none\b)\S+')
# The probe's session end (native_gate_probe.lua, mp_menu: docs/MULTIPLAYER-PAGE.md, "When the session ends"): that X4 is
# paused on the ended page until its player chooses Quit X4 or Back to the Multiplayer page (SESSION_LEAVE to=page).
IDS_REFUSED = 'runtime ids refused'   # PROBE_REFUSED's text when X4's ID map cannot start at the session's number
SESSION_ENDED = re.compile(r'NATIVE_GATE SESSION_ENDED slot=\S+ cause=(\w+) reason=(\d+)')
SESSION_LEAVE = re.compile(r'NATIVE_GATE SESSION_LEAVE slot=\S+ to=(page|quit)')
# The relay's RELAY_TIMING rows with slow=1 (its loop or emulated link late): copied into the launcher's log.
RELAY_TIMING_SLOW = ('NATIVE_GATE RELAY_TIMING ', ' slow=1')
# The relay's end of a burst of refused sends (native_gate_relay.SendGuard): one plain line in the launcher's log.
SEND_REFUSED_END = re.compile(r'NATIVE_GATE RELAY SEND_REFUSED err=\S+ dest=(\S+) n=(\d+) .*burst=end')
PLAY_STALL_DROP_S = 15.0  # a client the others waited for this long is dropped (its gate stopped, it froze or it exited)
# A netplay game ends with its host (relay --end-with-host, protocol 5; docs/NETPLAY.md "When the host leaves"): once
# player 1 is dropped the others have this long to save the game (their probe's host-left save) and leave, then the
# relay stops whoever is still there. The host's launcher keeps its relay this long (and a little) after its own X4 closed.
HOST_LEFT_S = 120.0
RELAY_CONTROL = 'relay-control.txt'   # the host's own relay's --control-file in the run folder (the host's kick)


@dataclass
class Options:
    clients: int
    overlay: Path
    snapshot: Path | None = None
    ticks: int = 1800
    tick_hz: int | None = None  # default: the overlay's native_gate_tick_hz (60 when unset)
    tick_dynamic: str | None = None  # the relay's --tick-dynamic MIN:MAX ('': a fixed rate); default: the overlay's
    observe: bool = False
    lookahead: int = 0
    timeout: int = 900
    width: int = 960
    height: int = 540
    game: Path | None = None
    lanes: Path | None = None
    runs: Path = ROOT / '.local/runs'
    state: Path = ROOT / '.local/x4ls'
    keep_views: bool = False
    fast: bool = False  # render-only settings down, no frame cap, no sound (profile.FAST)
    borderless: bool = False  # X4's borderless window instead of a sizable one (no tiling: the windows stay where X4 puts them)
    focus: bool = True  # False: while the clients start (two minutes) a client window that takes the keyboard focus gives it back
    tile_skip: int = 0  # the first client's cell on the tiling grid (another local session's windows hold the cells before it)
    keep_saves: int = 3  # x4ls play: how many periodic saves (ticks) stay in RUN/saves while the session is in sync (saves.py)
    saved_game: dict | None = None   # the hosted or joined game's {name} for its saves' sidecars (savedgames.py lists them)
    never_focus: bool = False  # with focus False: for the whole session, not only while the clients start (scripted clients)
    background: bool = False  # the windows stay behind the person's other windows, muted, below normal priority (background.py)
    display: int | None = None  # tile the client windows on this monitor only (Windows' number, \.\DISPLAY<n>)
    startup: int = 70  # seconds budgeted per client to reach the start menu; snapshot clients then arm together
    own_window: bool = False  # a player's own X4 (his own settings: display, size, mode): the launcher never moves its window
    steam_fix: bool = False  # re-register Steam's pid before each client (see steam.py); restored at the end
    parallel_boot: bool = False  # release EGOSOFT_X4_INSTANCE early so local clients boot to the start menu in parallel
    checkpoint_at: int | None = None  # every client saves save_001 after this tick; the session ends there
    stop_after_desync: int | None = None  # observe: end the session this many ticks after the first mismatch
    relay_args: list = field(default_factory=list)
    play: bool = False  # x4ls play: silent desyncs, errors logged, a stopped or exited client dropped, no teardown on errors
    stall_drop_ms: float = 0  # relay --stall-drop-ms (protocol 4: needs a lookahead)
    adaptive: bool = False  # the adaptive window (protocol 5: relay --adaptive, clients native_gate_lookahead = 'adaptive')
    net_delay_ms: float | None = None  # test rigs: the relay's emulated round trip (net_delay_ms; None: the default)
    window: int | None = None  # a drop-in game's measured fixed window k (window_for_rtt), every client's and the relay's
    host_left_s: float = 0  # relay --end-with-host (protocol 5 with a stall drop): netplay games, HOST_LEFT_S
    control_file: Path | None = None  # relay --control-file (protocol 5): the host's kick ('kick K' lines)
    # relay --host-slot (protocol 5): the slot of the PC that hosts; a continued game hosted by its player K (savedgames.own_slot)
    host_slot: int = 1
    close_when_over: bool = False  # play: end (close the windows, collect) once every client stopped or exited
    # play with close_when_over: a client whose session ended on its page (SESSION_ENDED) closes when its player chooses
    # (Quit X4, or Back to the Multiplayer page: result 'to_page'), not at once (x4ls lobby --player-closes, the release's)
    ended_waits: bool = False
    refused_ends: bool = False   # but not a round whose runtime IDs were refused: X4 starts again for it (netlobby.start_over)
    load_guard: object = None    # a resync's round: X4 that does not load ends the round here, X4 starts again (loadguard.Guard)
    # Two or more PCs (x4ls play --remote-slots): these slots run on other PCs (x4ls join); the relay binds `bind` on
    # `port` and takes reports from `allow_from` only; the arm time leaves the joiners `join_wait` seconds more.
    remote_slots: tuple = ()
    bind: str = '127.0.0.1'
    allow_from: tuple = ()
    port: int = 0
    join_wait: int = 240
    public_host: str = ''  # the address the other PCs use (default: bind; the router's when it forwards the port)
    # Hot join (x4ls play --open K, an overlay built with build_play_overlay.py --open K): these slots start absent and a
    # player joins one while the session runs (x4ls join without --arm-at; hotjoin.py). The host's own clients save the
    # join and its file service hands the join files out on the relay's port number (TCP).
    open_slots: tuple = ()
    # A slot is a slot (hotjoin-1, 11 Dec; an overlay built with build_play_overlay.py --rejoin): these slots play from the
    # start, are dropped when gone (never waited for) and joined again while the session runs; gone_at_start: the ones
    # nobody plays at the start (the relay drops them from tick 0: --gone-at-start).
    rejoin_slots: tuple = ()
    gone_at_start: tuple = ()
    relay_hook: object = None  # monitor_play hands it every relay log line (hotjoin.HostJoins.line)
    # The restart after a desync (rejoin.Watch, netplay games): polled every round of monitor_play, which ends the session
    # once it is over (the result's 'rejoin': what the launcher's next round continues or joins)
    rejoin: object = None
    # x4ls play: the host's resync (the chat's /resync) restarts this PC's game from the save of that moment
    # (rejoin.play_watch; every player on this PC: no --remote-slots, --open or --solo); X4LS_PLAY_RESYNC=0 turns it off
    resync: bool = False
    # x4ls play, test only (inplace.py, X4LS_PLAY_INPLACE=1, an overlay with gate DLL copies): the host's resync loads the
    # continued game in the same running X4s (no restart); the relay serves it as its next session (--sessions)
    inplace: bool = False
    # x4ls play: the save this round continued (the host's /restart takes it while the run has no save of its own)
    restart_origin: object = None
    # monitor_play hands it (client k, line) for every line of its clients' X4 logs (netlobby: netplay.Flow.client_line,
    # the sync view's SYNCVIEW_OUT row starts the automatic desync report at once on every player's PC)
    client_hook: object = None
    # One X4 for one player (x4ls play --solo K): only client K starts; the relay stands in for every other slot from tick 0
    # (relay --stand-in, the protocol 4 drop mask), so their players sit idle and neutral in every world (solo_check).
    solo: int | None = None
    # A continued netplay game started without some saved players (nethost.HostJob): the host's relay stands in for these
    # slots from tick 0 as for --solo (relay --stand-in), so their players sit idle in their parked ships.
    stand_in: tuple = ()
    # (relay host, port, token, {client k: slot}): monitor_play says to the relay while each client's X4 lives (Alive)
    alive_to: tuple | None = None
    # monitor_play hands it what this PC's line carries up to the relay, in kbit/s, measured while X4 loads (linetest.py)
    line_hook: object = None


@dataclass
class JoinOptions:
    """x4ls join: one client on this PC in a session whose relay runs on another PC (x4ls play --remote-slots)."""
    relay: str          # HOST:PORT, dotted IPv4 (native_gate_relay_host)
    token: str
    slot: int
    clients: int
    arm_at: int | None  # the agreed UTC second every client loads at (printed by the host); None: a hot joiner loads at once
    overlay: Path
    snapshot: Path
    width: int = 1280
    height: int = 720
    game: Path | None = None
    lanes: Path | None = None
    runs: Path = ROOT / '.local/runs'
    state: Path = ROOT / '.local/x4ls'
    startup: int = 70
    steam_fix: bool = False
    timeout: int = 0
    close_when_over: bool = False
    player_closes: bool = False   # with close_when_over: an ended session's X4 closes by its player's choice (Options.ended_waits)
    tick_hz: int | None = None
    run_dir: Path | None = None  # default: .local/runs/<time>-join<slot> (a hot join brings its own, with the join files)
    seed: int | None = None      # the world seed when there is no snapshot yet (an early hot joiner: the session's)
    early: object = None         # an early hot joiner: early(view, profile_id, proc, log) once X4 runs, before the monitor
                                 # (hotjoin.EarlyJoin: the request, the files, the stage, the ready file); snapshot None
                                 # (hotjoin.EarlyJoin: the request, the files, the stage, the ready file); snapshot None
    same_pc: bool = False  # test: the host's X4 runs on this PC too (no "X4 is running" refusal; own state file)
    adaptive: bool = False       # the host's relay runs the adaptive window (adaptive_window of the same overlay)
    window: int | None = None    # a drop-in game's measured fixed window (the host's join line / the master's start)
    display: int | None = None   # the client window on this monitor only (as Options.display)
    own_settings: object = None  # prepare()'s own= for this X4 (profile.FIND_OWN: a player's own settings; then its window
                                 # is his, Options.own_window); None: test clients (X4LS_TEST_OWN_PROFILE)
    profile_id: int | None = None   # the launcher profile this X4 runs in; None: the slot's (PROFILES[slot - 1]). A
                                 # player's drop-in join from the page passes its lane's (netlobby.late_join): the window,
                                 # size and settings changed in multiplayer live there (ownsettings STAMP / OVERRIDES); in
                                 # the slot's profile they were missing (0.27.2 report: "ignoring window settings again")
    config_extra: str = ''       # more lines of the config (a lobby game's in-place switches, netlobby.inplace_lines: every
                                 # session of the release has them, the host's too; J2 14 Dec: a joiner without them)
    focus: bool = True           # False: the window gives the keyboard focus back while the client starts
    never_focus: bool = False    # with focus False: for the whole session (a scripted client beside a person at work)
    tile_skip: int = 0           # the window's cell on the tiling grid (other sessions' windows hold the cells before it)
    running: object = None       # the slot is played by an X4 that already runs (join_running): no X4 starts
    client_hook: object = None   # as Options.client_hook (every line of this client's X4 log)
    rejoin: object = None        # as Options.rejoin (the host's Resync takes a player who joined late along)


class NotInPlace(SystemExit):
    """join_running: the running X4 cannot take this overlay without a restart (its start-time files or seed differ);
    nothing was changed, and the caller starts an X4 of its own instead."""


OPEN_PORTS = range(20000, 45000)   # an open session's: below Windows' own picks (49152 up) and below every port the launcher names (47000 up)


def free_udp_port(tcp_bind=None):
    """A free UDP port for the relay. With tcp_bind the number is also free for TCP on that address: the join file
    service listens on the relay's number. Windows hands its UDP ports out in a row and reserves whole blocks for TCP
    (24 Dec: 400 in a row, all 64 picks in one, and the open session did not start; WinError 10013), so the numbers are
    drawn at random from OPEN_PORTS, and Windows is only asked when none of those is free."""
    def windows_pick():
        with socket.socket(socket.AF_INET, socket.SOCK_DGRAM) as s:
            s.bind(('127.0.0.1', 0))
            return s.getsockname()[1]

    def free(kind, address, port):
        try:
            with socket.socket(socket.AF_INET, kind) as s:
                if hasattr(socket, 'SO_EXCLUSIVEADDRUSE'):   # Windows: also not free when a program holds it on another address
                    s.setsockopt(socket.SOL_SOCKET, socket.SO_EXCLUSIVEADDRUSE, 1)
                s.bind((address, port))
            return True
        except OSError:
            return False
    if tcp_bind is None:
        return windows_pick()
    for port in random.sample(OPEN_PORTS, 64):
        if all(free(kind, address, port) for kind, address in (
                (socket.SOCK_DGRAM, '127.0.0.1'), (socket.SOCK_DGRAM, tcp_bind), (socket.SOCK_STREAM, tcp_bind))):
            return port
    for _ in range(64):
        port = windows_pick()
        if free(socket.SOCK_STREAM, tcp_bind, port):
            return port
    raise SystemExit('no port is free for both the relay (UDP) and the join files (TCP); name one with --port')


def x4_running():
    """Whether any X4 runs on this PC; False too when nobody can say (it stops no start)."""
    known = wineplat.listed({'x4.exe'})
    if known is not None:
        return bool(known)
    return '"X4.exe"' in (wineplat.asked(['tasklist', '/FI', 'IMAGENAME eq X4.exe', '/FO', 'CSV', '/NH']) or '')


def other_clients(timeout=None):
    """Running X4 processes as (pid, is a launcher client): one whose command line names a launcher profile, any id of
    ownsettings.ours (45800..45899), not only this checkout's ALL_PROFILES: on a test PC another checkout's slots may use
    ids added after this one (3 Dec: X4 on 45863/45864 stopped every older checkout's play with "X4 is running").
    timeout: seconds for PowerShell's answer, asked only when Windows itself gave no list (subprocess.TimeoutExpired
    after them); None: [] when it does not answer."""
    known = wineplat.listed({'x4.exe'})
    if known is not None:
        rows = [(str(pid), command) for pid, _name, _path, command in known]
    else:
        out = wineplat.asked(['powershell', '-NoProfile', '-Command',
                              "Get-CimInstance Win32_Process -Filter \"Name='X4.exe'\" | ForEach-Object { '{0}|{1}' -f $_.ProcessId, $_.CommandLine }"],
                             timeout or wineplat.ASK_S, late=timeout is not None) or ''
        rows = [line.partition('|')[::2] for line in out.splitlines()]
    found = []
    for pid, command in rows:
        if pid.strip().isdigit():
            match = re.search(r'-personalfolderid\s+(\d+)', command)
            found.append((int(pid), bool(match) and ownsettings.ours(match.group(1))))
    return found


def frees_last_client(remote, opened):
    """Whether a session frees X4's instance mutex in its last client too. Alone on the PC with the first profiles it
    keeps it (nothing else is to start). With remote players, an open slot, other profiles or beside other sessions
    (X4LS_BESIDE=1) it frees it: otherwise the next launcher on the PC has to reach into this session's client
    (release_beside), and its log then names a client that is not its own. A test script that took the first
    "pid N" of such a log for its own joiner ended other sessions' client 2 three times on 18 Nov; every victim was a
    session on the first profiles, the only ones that kept the mutex."""
    return bool(remote or opened or profile.FIRST_PROFILE or os.environ.get('X4LS_BESIDE'))


def release_beside(own, log=print):
    """Before a client start: X4's instance mutex is freed in every other session's launcher client (never in an X4
    that is not a launcher client). A client another session started a moment ago holds the mutex until its own
    launcher frees it at the start menu; a client of this session started in that time would be refused by X4 and
    the session would wait for its start menu in vain (seen twice with three sessions on one PC)."""
    for pid, client in other_clients():
        if client and pid not in own:
            try:
                freed = instance.release_instance_mutex(pid)
            except OSError:   # it ended since the listing
                continue
            if freed:
                log(f'beside X4 pid {pid}: released {freed} instance mutex handle(s)')


def client_environment_for_run(run_dir, slot):
    """Keep local map exports separate when multiple clients share the same launcher."""
    env = steam.client_environment()
    if env.get('X4LS_WEBMAP') == '1' or env.get('X4LS_CLIENT_MAPS') == 'log':
        # The launcher consumes this session's log directly when the X4 UI cannot write files.
        env.pop('X4MP_WEBMAP_FILE', None)
    elif env.get('X4LS_CLIENT_MAPS') == '1':
        path = (run_dir / f'client{slot}' / 'live-map.json').absolute()
        env['X4MP_WEBMAP_FILE'] = str(path)
    return env


def parallel_start():
    """Whether this PC's clients start together (the owner, 19 Dec: 'launch them both at the same time instead of
    waiting for each to load'). X4 holds its instance mutex EGOSOFT_X4_INSTANCE from its first seconds; the launcher
    freed it only at each client's start menu and so started the next client 36-66 s later. Together: each client's
    mutex is freed as soon as X4 made it (free_own_mutex) and the next client starts at once.
    X4LS_PARALLEL_START=0: one client after the other, as before."""
    return os.environ.get('X4LS_PARALLEL_START', '1') != '0'


def free_own_mutex(proc, interval=0.1, limit=60):
    """Close X4's instance mutex in this launcher's own client the moment X4 has made it: its handles are looked at
    every `interval` s from its start (the main 13:46: 'as soon as it exists'), for at most `limit` s. Returns
    (handles closed, seconds after the start, looks); 0 closed when X4 ended first or never made it in that time (then
    the next start's release_beside frees it)."""
    started = time.time()
    for looks in range(1, int(limit / interval) + 1):
        if proc.poll() is not None:
            return 0, time.time() - started, looks
        try:
            freed = instance.release_instance_mutex(proc.pid)
        except OSError:
            freed = 0
        if freed:
            return freed, time.time() - started, looks
        time.sleep(interval)
    return 0, time.time() - started, int(limit / interval)


def clock():
    """Wall clock with milliseconds for the start lines (the together start is measured in them)."""
    now = time.time()
    return time.strftime('%H:%M:%S', time.localtime(now)) + f'.{int(now * 1000) % 1000:03d}'


class start_lock:
    """One X4 start per PC at a time across launchers (19 Dec 13:21: two sessions started an X4 in the same second;
    each ran release_beside before the other's X4 existed, and the later X4 found the earlier one's instance mutex:
    'Game is already running!', exit 50, a message box on the player's main display). A named kernel mutex held from
    release_beside until this X4's own mutex is freed; Windows frees it if this launcher dies; elsewhere a no-op."""
    NAME = 'Local\\X4LS_X4_START'

    def __init__(self, log=print, timeout=300):
        self.log, self.timeout, self.handle = log, timeout, None

    def __enter__(self):
        if os.name != 'nt':
            return self
        import ctypes
        k = ctypes.windll.kernel32
        k.CreateMutexW.restype = ctypes.c_void_p
        handle = k.CreateMutexW(None, False, self.NAME)
        if not handle:
            return self
        waited = time.time()
        if k.WaitForSingleObject(ctypes.c_void_p(handle), int(self.timeout * 1000)) in (0, 0x80):   # owned / abandoned
            self.handle = handle
            if time.time() - waited > 1:
                self.log(f'X4 start lock: waited {time.time() - waited:.0f} s for another launcher\'s X4 start')
        else:
            k.CloseHandle(ctypes.c_void_p(handle))
            self.log(f'X4 start lock: not had in {self.timeout} s; starting anyway')
        return self

    def __exit__(self, *exc):
        if self.handle:
            import ctypes
            k = ctypes.windll.kernel32
            k.ReleaseMutex(ctypes.c_void_p(self.handle))
            k.CloseHandle(ctypes.c_void_p(self.handle))
            self.handle = None
        return False


def overlay_tick_hz(overlay):
    m = re.search(r'native_gate_tick_hz\s*=\s*(\d+)', extension.overlay_config(overlay))
    return int(m.group(1)) if m else 60


def tick_rate_tools():
    sys.path.insert(0, str(ROOT / 'tools/dev'))
    import native_gate_tick_rate
    return native_gate_tick_rate


def overlay_tick_dynamic(overlay, tick_hz):
    """The relay's --tick-dynamic for a session of this overlay: its native_gate_tick_dynamic with the session defaults,
    '' when it is off, or there is no lockstep session in it."""
    try:
        values = overlay_effective(overlay)
        return tick_rate_tools().session_range(values.get('native_gate_tick_dynamic'), tick_hz)
    except (OSError, ValueError):
        return ''


def overlay_effective(overlay, clients=2):
    """The overlay's config with the session defaults applied (tools/dev/native_gate_defaults.py): {key: Lua value text}."""
    sys.path.insert(0, str(ROOT / 'tools/dev'))
    import native_gate_defaults
    text = extension.overlay_config(overlay)
    for placeholder, value in zip(extension.PLACEHOLDERS, ('5000', '0' * 32, 'p1', str(clients))):
        text = text.replace(placeholder, value)
    values, _ = native_gate_defaults.apply(native_gate_defaults.parse(text))
    return values


def overlay_census_stride(overlay, clients=2):
    """Use the interval the probe passes to X4LAN_SPLIT_JUDGE, including session defaults."""
    if not overlay:
        return None
    try:
        value = overlay_effective(overlay, clients).get('native_gate_world_hash_stride')
    except (OSError, ValueError):
        return None
    text = str(value).strip()
    return int(text) if text.isdecimal() else None


def play_settings(overlay, clients=2):
    """(lookahead, tick rate, last pilot tick or None) of a play overlay, the session defaults included."""
    values = overlay_effective(overlay, clients)

    def number(key, default):
        text = str(values.get(key) or '').strip()
        return int(text) if text.isdigit() else default
    window = re.fullmatch(r'\{\s*\d+\s*,\s*(\d+)\s*\}', str(values.get('native_gate_pilot_window') or '').strip())
    return number('native_gate_lookahead', 0), number('native_gate_tick_hz', 60), int(window.group(1)) if window else None


# Adaptive input delay (protocol 5, tools/dev/native_gate_adaptive.py; reports/LOCKSTEP-ADAPTIVE-DELAY-20261101.txt):
# the relay measures every client's round trip while it holds tick 0 and plans the window k from the slowest one, so a
# LAN game keeps k=1 (pilot delay 3, as the fixed default) and an internet game runs at full speed instead of one tick
# per round trip (1 Dec: two players about 170 ms apart played at 0.3x with the fixed k=1). Every play session without
# drop-in slots, a solo client or a setting that needs a fixed window gets it (adaptive_window); the relay and every
# client decide it from the same overlay (the master's relay from the start it announces: relays.recipe_settings).
ADAPTIVE_KMAX = 8            # the relay's --lookahead: k=8 covers about a 250 ms round trip at 30 Hz
ADAPTIVE_KMAX_60HZ = 12      # with X4LS_RATE_60HZ=1: k up to 12 covers 150 ms RTT at 60 Hz (k=10) without deadlock
ADAPTIVE_KMAX_120HZ = 24     # with 120 Hz dynamic range: k up to 24 covers ~190 ms WAN RTT at 120 Hz without capping Hz
ADAPTIVE_SLACK = 1           # pilot delay ticks above k+2 for an internet link (plan k > 1): room to raise k mid-session
ADAPTIVE_PILOT_MAX = 10      # the own-ship prediction's horizon cap (probe: native_gate_own_predict_horizon 10)
ADAPTIVE_PILOT_MAX_60HZ = 14 # with X4LS_RATE_60HZ=1: kmax + 2 (within PILOT_DELAY_MAX = 30)
ADAPTIVE_PILOT_MAX_120HZ = 26 # with 120 Hz dynamic range: kmax + 2 (within PILOT_DELAY_MAX = 30)


def _dynamic_max_hz(tick_dynamic=None):
    """Upper Hz bound of a 'MIN:MAX' dynamic range string, or 0."""
    if not tick_dynamic:
        return 0
    _, sep, hi = str(tick_dynamic).strip().strip("'\"").partition(':')
    return int(hi) if sep and hi.isdigit() else 0


def adaptive_kmax(environ=None, tick_dynamic=None):
    """Active protocol 5 lookahead ceiling: 24 when 120 Hz range/mode is active, 12 when X4LS_RATE_60HZ=1, else ADAPTIVE_KMAX (8)."""
    env = os.environ if environ is None else environ
    if env.get('X4MP_RATE_120HZ') == '1' or _dynamic_max_hz(tick_dynamic) > 60:
        return ADAPTIVE_KMAX_120HZ
    if env.get('X4LS_RATE_60HZ') == '1':
        return ADAPTIVE_KMAX_60HZ
    return ADAPTIVE_KMAX


def adaptive_pilot_max(environ=None, tick_dynamic=None):
    """Active protocol 5 pilot delay cap: 26 when 120 Hz range/mode is active, 14 when X4LS_RATE_60HZ=1, else ADAPTIVE_PILOT_MAX (10)."""
    env = os.environ if environ is None else environ
    if env.get('X4MP_RATE_120HZ') == '1' or _dynamic_max_hz(tick_dynamic) > 60:
        return ADAPTIVE_PILOT_MAX_120HZ
    if env.get('X4LS_RATE_60HZ') == '1':
        return ADAPTIVE_PILOT_MAX_60HZ
    return ADAPTIVE_PILOT_MAX


def adaptive_start_hz(environ=None):
    """Initial tick rate under X4LS_RATE_60HZ=1: X4LS_RATE_START_HZ (20..120) if set, else 60 Hz; None when off."""
    env = os.environ if environ is None else environ
    if env.get('X4LS_RATE_60HZ') != '1':
        return None
    raw = env.get('X4LS_RATE_START_HZ', '').strip()
    if not raw:
        return 60
    try:
        hz = int(raw)
    except ValueError:
        raise SystemExit(f'X4LS_RATE_START_HZ must be a whole number 20..120, not {raw!r}') from None
    if not 20 <= hz <= 120:
        raise SystemExit(f'X4LS_RATE_START_HZ must be 20..120, not {hz}')
    return hz
# Relay forwarding (protocol 5 extension 2, docs/LOCKSTEP-NSLOT-WIRE.txt FORWARDING): every proposal goes on to the other
# players at once and the input lag covers the slowest pair of players through the relay, not each one's round trip.
# On by default (3 Dec: in sync live with 2 clients at 150 and 200 ms and with 3 players on three PCs); X4LS_ADAPTIVE_FORWARD=0
# turns it off (relay and clients). A client of an older release never says NGFWDON: the relay then plans as before.


def forward_switch(environ):
    """Relay forwarding for this launcher's sessions: on unless X4LS_ADAPTIVE_FORWARD=0."""
    return environ.get('X4LS_ADAPTIVE_FORWARD', '1') != '0'


ADAPTIVE_FORWARD = forward_switch(os.environ)

# Peer-to-peer input paths (protocol 5 extension 3, docs/LOCKSTEP-NSLOT-WIRE.txt P2P): every proposal also goes direct to
# every other player, and the relay sizes the delay from each pair's best path. Off until its live proof (X4LS_P2P=1: on,
# relay and clients; only with forwarding). Test only: X4LS_P2P_PAIR_MS (relay --p2p-pair-ms, emulated direct links on one
# PC), X4LS_P2P_CUT_AT_S (relay --p2p-cut-at-s) and X4LS_P2P_RELAY_CUT (relay --p2p-relay-cut SLOT@S).


def p2p_switch(environ):
    """Peer-to-peer paths for this launcher's sessions: on with X4LS_P2P=1 and forwarding."""
    return environ.get('X4LS_P2P', '0') == '1' and forward_switch(environ)


ADAPTIVE_P2P = p2p_switch(os.environ)


def overlay_p2p(overlay):
    """Whether a session's own settings turn the direct connections on (the host page's switch: its recipe's
    native_gate_p2p=true in the overlay's config, netkit.session_with_p2p); False for no overlay folder."""
    try:
        text = extension.overlay_config(overlay)
    except (OSError, TypeError):
        return False
    found = re.findall(r'native_gate_p2p\s*=\s*(true|false)', text)
    return bool(found) and found[-1] == 'true'


def p2p_relay_args(environ, overlay=None):
    """The relay's peer-to-peer options (none when the switch is off): this PC's X4LS_P2P=1, or the session's own
    setting (the host page's switch), always with forwarding."""
    if not forward_switch(environ) or not (p2p_switch(environ) or (overlay is not None and overlay_p2p(overlay))):
        return []
    out = ['--adaptive-p2p']
    if environ.get('X4LS_P2P_PAIR_MS'):
        out += ['--p2p-pair-ms', environ['X4LS_P2P_PAIR_MS']]
    if environ.get('X4LS_P2P_CUT_AT_S'):
        out += ['--p2p-cut-at-s', environ['X4LS_P2P_CUT_AT_S']]
    if environ.get('X4LS_P2P_RELAY_CUT'):
        out += ['--p2p-relay-cut', environ['X4LS_P2P_RELAY_CUT']]
    return out


def early_switch(environ):
    """Inputs applied in the step they arrive in (one step less input delay): on unless X4LS_PILOT_EARLY=0."""
    return environ.get('X4LS_PILOT_EARLY', '1') != '0'


PILOT_EARLY = early_switch(os.environ)
# Overlay settings that need a fixed window (the probe refuses them with native_gate_lookahead = 'adaptive', or they are
# protocol 3/4 only: wire crypto, peer links), and a mixed Windows/Linux session (no protocol 5 in the Linux gate).
# Hot join (native_gate_join) supports protocol 5 adaptive window + dynamic tick-rate via X4MJ SEC_ADAPT.
FIXED_WINDOW_KEYS = ('native_gate_lookahead', 'native_gate_lookahead_max', 'native_gate_pilot_delay',
                     'native_gate_pilot_predict', 'native_gate_player_orders', 'native_gate_wire_crypto',
                     'native_gate_peer_window')


def adaptive_window(overlay, open_slots=(), solo=None):
    """Whether a play session of this overlay runs the adaptive window (relay --adaptive, clients
    native_gate_lookahead = 'adaptive'). X4LS_FIXED_WINDOW=1 keeps the fixed window (a comparison run)."""
    if solo is not None or os.environ.get('X4LS_FIXED_WINDOW'):
        return False
    overlay = Path(overlay)
    try:
        recipe_path = overlay / 'play-recipe.json'
        recipe = json.loads(recipe_path.read_text(encoding='utf-8')) if recipe_path.is_file() else {}
        text = extension.overlay_config(overlay)
    except (OSError, ValueError):
        return False
    if not isinstance(recipe, dict) or recipe.get('mixed_platform'):
        return False
    return fixed_window_reason(text) is None


def fixed_window_reason(text, allowed=()):
    """The first setting of an overlay's config text that needs a fixed window, or None (keys in `allowed` pass)."""
    sys.path.insert(0, str(ROOT / 'tools/dev'))
    import native_gate_defaults
    for placeholder, value in zip(extension.PLACEHOLDERS, ('5000', '0' * 32, 'p1', '2')):
        text = text.replace(placeholder, value)
    raw = native_gate_defaults.parse(text)
    # an overlay built adaptive (its own native_gate_lookahead = 'adaptive' and maximum) is one: the tail repeats it
    own = ('native_gate_lookahead', 'native_gate_lookahead_max') if raw.get('native_gate_lookahead') in ("'adaptive'", '"adaptive"') else ()
    for key in FIXED_WINDOW_KEYS:
        if key in allowed:
            continue
        if key not in own and key in raw and str(raw[key]).strip() not in ('nil', 'false'):
            return key
    values, _ = native_gate_defaults.apply(native_gate_defaults.parse(text + adaptive_tail()))
    for key in FIXED_WINDOW_KEYS[3:]:
        if key not in allowed and str(values.get(key, 'nil')).strip() not in ('nil', 'false'):
            return key
    return None


# Drop-in games (hot join) stay on protocol 4, whose join path carries the window k in every join package and checks it
# against the joiner's (session/join/join.h): so their window is fixed for the game, but measured, not 1: picked at the start
# from the round trip (the master: its players' pings to the relay; a test rig: its emulated delay), with a margin for
# jitter since it cannot be raised later, and every joiner adopts it from the start it is given. A joiner whose link is
# worse than the game's slows the game, as before.
JOIN_WINDOW_MARGIN_MS = 30


def window_for_rtt(rtt_ms, tick_hz=30):
    """The fixed window k for a round trip (ms): k frames cover it plus the margin (k=1 on a LAN, 6 at 150 ms)."""
    frame = 1000.0 / (tick_hz or 30)
    return max(1, min(ADAPTIVE_KMAX, math.ceil((float(rtt_ms) + JOIN_WINDOW_MARGIN_MS) / frame - 1e-9)))


def window_tail(k):
    """The client config lines of a measured fixed window k (pilot delay k+2, the probe's least)."""
    return f'X4LAN_CONFIG.native_gate_lookahead = {int(k)}\nX4LAN_CONFIG.native_gate_pilot_delay = {int(k) + 2}\n'


def measured_window_ok(overlay):
    """A drop-in overlay whose config sets no window of its own: its game may take a measured fixed window."""
    overlay = Path(overlay)
    try:
        recipe = json.loads((overlay / 'play-recipe.json').read_text(encoding='utf-8'))
        text = extension.overlay_config(overlay)
    except (OSError, ValueError):
        return False
    if not isinstance(recipe, dict) or recipe.get('mixed_platform'):
        return False
    return fixed_window_reason(text, allowed=('native_gate_join',)) is None


def adaptive_tail(tick_dynamic=None):
    """The client config lines of an adaptive session (after the overlay's own, so they win)."""
    start_hz = adaptive_start_hz()
    return (f"X4LAN_CONFIG.native_gate_lookahead = 'adaptive'\n"
            f'X4LAN_CONFIG.native_gate_lookahead_max = {adaptive_kmax(tick_dynamic=tick_dynamic)}\n'
            + (f'X4LAN_CONFIG.native_gate_tick_hz = {start_hz}\n' if start_hz is not None else '')
            + ('X4LAN_CONFIG.native_gate_adaptive_forward = true\n' if ADAPTIVE_FORWARD else '')
            + ('X4LAN_CONFIG.native_gate_p2p = true\n' if ADAPTIVE_P2P else '')
            + ('X4LAN_CONFIG.native_gate_pilot_early = true\n' if PILOT_EARLY else ''))


# The bulk lane (tools/dev/native_gate_bulk_lane.py, core/net/bulk_lane.h): a station plan's batch crosses once beside the
# inputs and the input carries only its name. On by default; X4LS_BULK_LANE=0 leaves the relay's --bulk-lane out (the gates
# then never hear NGBLON and send batches as in-input parts, as before).
def bulk_lane_switch(environ):
    return environ.get('X4LS_BULK_LANE', '1') != '0'


def adaptive_relay_args(overlay=None, tick_dynamic=None):
    """The relay's protocol 5 options of an adaptive session: the plan at tick 0, raises during the session (pilot records
    refuse lowering), and the slack only where the link needs more than the LAN window."""
    return (['--lookahead', str(adaptive_kmax(tick_dynamic=tick_dynamic)), '--adaptive', '--adaptive-changes', '--adaptive-raise-settle', '2',
             '--adaptive-slack', str(ADAPTIVE_SLACK), '--adaptive-pilot-max', str(adaptive_pilot_max(tick_dynamic=tick_dynamic))]
            + (['--adaptive-forward'] if ADAPTIVE_FORWARD else [])
            + (['--bulk-lane'] if bulk_lane_switch(os.environ) else [])
            + p2p_relay_args(os.environ, overlay)
            + (['--adaptive-early'] if PILOT_EARLY else [])
            + (['--adaptive-delay'] if PILOT_EARLY and os.environ.get('X4LS_DELAY_FOLLOWS', '1') != '0' else [])
            # The short delay (one step less where the median path allows the rate) is the relay's default; X4LS_DELAY_SHORT=0: off.
            + (['--adaptive-delay-pace-loss', '-1'] if os.environ.get('X4LS_DELAY_SHORT', '1') == '0' else []))


# Test rigs (user, 1 Dec): every live multi-client test on one PC plays as over the internet, at a 150 ms round trip
# emulated by the relay (--latency-ms: half before a datagram is read, half before the answer leaves). x4ls play and
# x4ls session take --net-delay MS, or X4LS_NET_DELAY_MS=MS; 0 only when asked. A solo client and a session with players
# on other PCs (a real network) get none unless asked. The netplay paths (host, join, lobby, the master) never; x4ls serve
# only when X4LS_NET_DELAY_MS is set (a test of a kit's server with every client on one PC: explicit_net_delay_ms).
NET_DELAY_DEFAULT_MS = 150


def net_delay_ms(o):
    """The emulated round trip (ms) of a test session x4ls starts on this PC: --net-delay, else X4LS_NET_DELAY_MS, else
    NET_DELAY_DEFAULT_MS when every played client is on this PC."""
    if o.net_delay_ms is not None:
        value = float(o.net_delay_ms)
    else:
        text = os.environ.get('X4LS_NET_DELAY_MS', '').strip()
        if text:
            try:
                value = float(text)
            except ValueError:
                raise SystemExit(f'X4LS_NET_DELAY_MS must be a number of milliseconds, not {text!r}') from None
        elif o.remote_slots or o.solo is not None or o.bind != '127.0.0.1':
            value = 0.0
        else:
            value = float(NET_DELAY_DEFAULT_MS)
    if not 0 <= value <= 2000:
        raise SystemExit(f'the emulated round trip must be 0..2000 ms, not {value:g}')
    return value


def explicit_net_delay_ms():
    """X4LS_NET_DELAY_MS when it is set, else None: x4ls serve takes no default delay (its players are on a real network),
    only this explicit one, for a test of a kit's server with every client on one PC."""
    text = os.environ.get('X4LS_NET_DELAY_MS', '').strip()
    if not text:
        return None
    try:
        value = float(text)
    except ValueError:
        raise SystemExit(f'X4LS_NET_DELAY_MS must be a number of milliseconds, not {text!r}') from None
    if not 0 <= value <= 2000:
        raise SystemExit(f'the emulated round trip must be 0..2000 ms, not {value:g}')
    return value or None


def replay_absent(relay_args):
    """Journal replay (test only, docs/LAUNCHER.md): the slots of `--replay-absent K[,K]` among the relay arguments after `--`
    (the relay serves them from the journal) and of `--stand-in K[,K]` there (the recorded game's stand-ins: the relay stands
    in for them again, their ships stay parked); no client starts for either."""
    args = list(relay_args)
    out = set()
    for flag in ('--replay-absent', '--stand-in'):
        for i, a in enumerate(args):
            value = args[i + 1] if a == flag and i + 1 < len(args) else a.partition('=')[2] if a.startswith(flag + '=') else None
            if value is not None:
                out |= {int(v) for v in value.split(',') if v.strip()}
                break
    return out


def replay_inputs_env(relay_args):
    """A journal replay's X4 takes its own slot's proposal from the permit (lockstep_adaptive.h adapt_replay): with
    `--replay-journal` among the relay arguments X4LAN_REPLAY_INPUTS=1 goes into this launcher's environment, which every
    client inherits (steam.client_environment), so an empty or missing setting no longer stops the replay at 56."""
    if any(str(a) == '--replay-journal' or str(a).startswith('--replay-journal=') for a in relay_args):
        os.environ['X4LAN_REPLAY_INPUTS'] = '1'
        return True
    return False


def relay_command(o, port, token, run):
    cmd = [sys.executable, str(RELAY), '--port', str(port), '--token', token, '--clients', str(o.clients),
           '--ticks', str(o.ticks), '--report', str(run / 'native-barrier.json'),
           '--input-journal', str(run / 'native-inputs.jsonl')]
    if o.snapshot:
        cmd.append('--relative-real')
    replay = any(str(a).startswith('--replay-journal') for a in o.relay_args)
    start_hz = adaptive_start_hz() if o.adaptive and not replay else None
    tick_hz = start_hz or o.tick_hz or overlay_tick_hz(o.overlay)
    if tick_hz != 60:
        cmd += ['--tick-hz', str(tick_hz)]
    # The dynamic step rate (native_gate_tick_dynamic): protocols 4 and 5; not in a journal replay (its rate is the record's).
    dynamic = ''
    if (o.adaptive or o.lookahead) and not any(str(a).startswith(('--tick-dynamic', '--replay-journal')) for a in o.relay_args):
        dynamic = overlay_tick_dynamic(o.overlay, tick_hz) if o.tick_dynamic is None else o.tick_dynamic
        if dynamic:
            cmd += ['--tick-dynamic', dynamic]
            if os.environ.get('X4LS_TICK_FLOOR', '').isdigit():   # the relay's soft floor (default 25; 0: off)
                cmd += ['--tick-floor', os.environ['X4LS_TICK_FLOOR']]
    if o.observe or o.play:
        cmd += ['--observe', '--status-file', str(run / 'desync-status.json')]
    if o.play:
        cmd.append('--keep-going')  # a clock split is a notice too
    if o.adaptive:
        cmd += adaptive_relay_args(o.overlay, tick_dynamic=dynamic)
    elif o.lookahead:
        cmd += ['--lookahead', str(o.lookahead)]
    if o.adaptive or o.lookahead:
        # The sync view (docs/NETPLAY.md "Sync view"): NGSYNC once a second, presentation only. Gates of protocols 4 and 5
        # ignore a datagram they do not know, so this is safe for every release that a master relay serves.
        cmd.append('--sync-status')
    if o.stall_drop_ms:
        cmd += ['--stall-drop-ms', f'{o.stall_drop_ms:g}']
    if o.host_left_s and o.adaptive and o.stall_drop_ms:
        cmd += ['--end-with-host', f'{o.host_left_s:g}']
    if o.control_file:   # every relay (10 Dec: the drop-in relay too, for the host's resync; 'kick' needs protocol 5)
        cmd += ['--control-file', str(o.control_file)]
    if o.host_slot != 1 and o.adaptive:
        cmd += ['--host-slot', str(o.host_slot)]
    if o.net_delay_ms:
        cmd += ['--latency-ms', f'{o.net_delay_ms:g}']   # a test rig's emulated round trip (net_delay_ms)
    if o.net_delay_ms and os.environ.get('X4LS_NET_DELAY_SLOTS'):
        # Test rigs: some slots' own round trip (S=MS,...: e.g. 1=0,2=200, the relay on player 1's PC; forwarding's test).
        cmd += ['--latency-slot-ms', os.environ['X4LS_NET_DELAY_SLOTS']]
    if o.net_delay_ms and os.environ.get('X4LS_NET_LOSS_SLOTS'):
        cmd += ['--latency-loss-slot', os.environ['X4LS_NET_LOSS_SLOTS']]   # test rigs: these slots' lines lose packets (S=PCT,...)
    if o.remote_slots or (o.open_slots and o.bind != '127.0.0.1'):
        # the host's own clients send to the bound address, so it is one of the allowed sources too
        cmd += ['--bind', o.bind, '--allow-from', ','.join(dict.fromkeys((*o.allow_from, o.bind)))]
    if o.open_slots or o.rejoin_slots:
        from . import hotjoin
        savers = [k for k in range(1, o.clients + 1) if k not in o.open_slots and k not in o.remote_slots
                  and k not in o.gone_at_start]
        cmd += hotjoin.relay_join_args(sorted(o.open_slots), savers, given=o.relay_args, observe=o.play,
                                       rejoin=sorted(o.rejoin_slots), gone=sorted(o.gone_at_start))
    if o.solo is not None:
        cmd += ['--stand-in', ','.join(map(str, solo_stand_ins(o)))]
    elif o.stand_in:
        cmd += ['--stand-in', ','.join(map(str, sorted(o.stand_in)))]
    return cmd + list(o.relay_args)


def solo_stand_ins(o):
    """x4ls play --solo K: the slots the relay stands in for (every slot but K)."""
    return [k for k in range(1, o.clients + 1) if k != o.solo]


# A hot-join overlay's join keys: absent slots go neutral by the join path, which never takes slot 1 (solo_check).
JOIN_SLOTS = re.compile(r'native_gate_join\s*=\s*\{[^\n]*\b(?:absent|rejoin)\s*=')


def solo_check(o):
    """x4ls play --solo K: SystemExit unless one client can play slot K of this overlay's session alone.

    The relay stands in for every other slot from tick 0 with the protocol 4 drop mask (relay --stand-in): every client's
    gate then notes those slots dropped at proposal tick 0, before the pilot window, so their players are seated and
    neutral (no record, no view, no trigger; slot 1 is X4's own player, idle in its ship) and client K plays the session's
    own overlay unchanged: the slot is per client, nothing in the overlay knows who else plays. Not possible:
      - slot 1 as an absent (hot-join) slot: the builder, the probe and the gate's pilot_absent refuse it (an absent slot's
        player is built at its handover; slot 1's is the save's). The drop path covers slot 1; it needs protocol 4;
      - an overlay with open slots (--open): their absent mask is the join path's, the relay then is the JoinBarrier, which
        drops no slot 1 either;
      - remote slots: nobody else plays."""
    k = o.solo
    if not o.play:
        raise SystemExit('--solo is for x4ls play')
    if type(k) is not int or not 1 <= k <= o.clients:
        raise SystemExit(f'--solo K needs a slot 1..{o.clients} (--clients, the session\'s players)')
    if o.remote_slots or o.open_slots:
        raise SystemExit('--solo plays one slot alone: no --remote-slots or --open')
    if not o.lookahead:
        raise SystemExit('--solo needs a protocol 4 overlay (native_gate_lookahead a number of ticks, the default 1): the relay '
                         'stands in for the other slots with the drop mask of protocol 4 permits')
    from . import hotjoin
    recipe = hotjoin.recipe_tools().read_recipe(o.overlay)
    if recipe is not None and recipe['players'] != o.clients:
        raise SystemExit(f'the overlay was built for {recipe["players"]} players: --clients {recipe["players"]}')
    config = Path(o.overlay) / 'ui/config.lua.append'   # a missing one: extension.verify_overlay refuses the overlay later
    if (recipe is not None and recipe['open']) or JOIN_SLOTS.search(extension.overlay_config(o.overlay) if config.is_file() else ''):
        raise SystemExit('--solo needs an overlay without open (hot-join) slots: build the session without --open '
                         '(x4ls new-session, tools/build_play_overlay.py)')


IPV4 = re.compile(r'(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)(\.(25[0-5]|2[0-4]\d|1\d\d|[1-9]?\d)){3}')


PLAY_RESYNC_LINE = 'X4LAN_CONFIG.native_gate_play_resync = true\n'   # the probe: the host's /resync is acted on (rejoin.play_watch)


def play_restart_line(run_dir):
    """The probe's restart state file (rejoin.PLAY_STATE: the newest save, a restart under way), read by loadfile."""
    from . import rejoin
    path = str(Path(run_dir).resolve() / rejoin.PLAY_STATE).replace('\\', '/')
    return f'X4LAN_CONFIG.native_gate_play_restart = {rejoin.lua_text(path)}\n'


def play_resync(o, remote=(), opened=()):
    """True when this x4ls play game is resynced by its own launcher (rejoin.play_watch): every player on this PC, the
    relay's control file there (an adaptive game), a save to start from, X4LS_PLAY_RESYNC not 0."""
    from . import rejoin
    return bool(o.play and o.resync and o.control_file is not None and o.snapshot and not remote and not opened
                and not o.rejoin_slots and o.solo is None and rejoin.play_resync_on())   # (a join game: not yet)


# The first permit's wait (native_gate_first_wait_ms): the common load, where the others wait at step 0 for the slowest
# PC. The relay drops a still-loading player whose launcher lives a minute before it (native_gate_adaptive.
# LOAD_ALIVE_DROP_S); the slow PC itself is bounded by the gate's own boot limit (600 s from its gate start).
FIRST_WAIT_MS = 900000
# A host's OWN relay (direct / LAN games: every player has this release's DLL, whose first permit waits FIRST_WAIT_MS)
# waits for a live loader a minute less (relay --load-alive-drop-ms; netlobby.start_relay). The lobby server's relay runs
# games of every release and keeps native_gate_adaptive.LOAD_ALIVE_DROP_S (240 s), safe against a DLL's 300 s wait.
OWN_RELAY_LOAD_ALIVE_MS = FIRST_WAIT_MS - 60000


def client_tail(arm_at=None, checkpoint_at=None, relay_host=None, adaptive=False, window=None, tick_dynamic=None):
    """The config lines x4ls adds to every client: arm timing, a checkpoint, a relay on another PC, the adaptive window."""
    # slack for different load times, longer than a hot join's longest pause (hotjoin.JOIN_TIMING: 180 s), and well
    # above the relay's drop of a player that never reaches the first step (native_gate_adaptive.LOAD_DROP_S): with
    # both at 240 s a host waiting for a joiner that had gone gave up one second after the relay dropped the joiner
    # (live, 9 Dec). 300000 is the probe's upper bound for this option.
    tail = 'X4LAN_CONFIG.native_gate_arm_timeout_ms = 300000\n'
    if os.environ.get('X4LS_WEBMAP') == '1' or os.environ.get('X4LS_CLIENT_MAPS') == 'log':
        tail += 'X4LAN_CONFIG.native_gate_webmap_log = true\n'
    # the first permit only (the common load: the slowest PC's load; loadui-1): gate.first_wait, a DLL without it ignores
    tail += f'X4LAN_CONFIG.native_gate_first_wait_ms = {FIRST_WAIT_MS}\n'
    if arm_at:
        tail += f'X4LAN_CONFIG.native_gate_arm_at = {arm_at}\n'
    if checkpoint_at:
        tail += f'X4LAN_CONFIG.native_gate_checkpoint_at = {checkpoint_at}\n'
    if relay_host:
        if not IPV4.fullmatch(relay_host):
            raise SystemExit(f'relay host must be a dotted IPv4 address, not {relay_host!r}')
        tail += f"X4LAN_CONFIG.native_gate_relay_host = '{relay_host}'\n"
    if adaptive:
        tail += adaptive_tail(tick_dynamic=tick_dynamic)
    elif window:
        tail += window_tail(window)
    return tail + test_desync_tail() + test_sides_tail() + test_script_tail() + test_restart_tail() + parked_tail()


def log_rows_line(overlay):
    """The config line of a client in a release's hosted game: the thinner log (native_gate_log_rows, docs/OVERHEAD.md).
    '' when the session's own settings name the key (--set "native_gate_log_rows='full'": every player's log as in a test)
    or this PC's X4LS_LOG_ROWS is full. Only the log differs, so one player's may be full alone."""
    if os.environ.get('X4LS_LOG_ROWS', '').strip() == 'full':
        return ''
    try:
        own = 'native_gate_log_rows' in extension.overlay_config(overlay)
    except OSError:
        own = True
    return '' if own else "X4LAN_CONFIG.native_gate_log_rows = 'hosted'\n"


def phase_rows_line(overlay):
    """The config line of a client in a release's hosted game: the PHASES rows (native_gate_phase_summary, docs/OVERHEAD.md),
    one row a minute that says where this PC's step time went; the launcher keeps them in the report's summary. '' when the
    session's own settings name the key or this PC's X4LS_PHASE_ROWS is 0. Only the log differs."""
    if os.environ.get('X4LS_PHASE_ROWS', '').strip() == '0':
        return ''
    try:
        own = 'native_gate_phase_summary' in extension.overlay_config(overlay)
    except OSError:
        own = True
    return '' if own else 'X4LAN_CONFIG.native_gate_phase_summary = true\n'


TEST_DESYNC = re.compile(r'([1-8]):(\d{1,7})(:world|:once|:ship)?')
PARKED = re.compile(r'([1-8])(?::(\d{1,4}))?')


def parked_tail(text=None):
    """X4LS_PARKED='K' (or 'K:N'): client K is a parked host, an X4 nobody looks at (native_gate_parked,
    docs/LAUNCHER.md "A parked host"). It simulates every step and draws one step of every N (30 without N: one
    frame a second; 0: none). Every client of the session gets the same line and only client K acts on it. ''
    without it."""
    text = (os.environ.get('X4LS_PARKED', '') if text is None else text).strip()
    if not text:
        return ''
    found = PARKED.fullmatch(text)
    if not found or (found.group(2) and int(found.group(2)) > 3600):
        raise SystemExit(f"X4LS_PARKED must be 'slot' or 'slot:steps' (steps 0..3600), not {text!r}")
    every = f', every = {int(found.group(2))}' if found.group(2) else ''
    return f'X4LAN_CONFIG.native_gate_parked = {{slot = {found.group(1)}{every}}}\n'


def test_desync_tail(text=None):
    """Test only. X4LS_TEST_DESYNC='K:T' or 'K:T:world' splits client K from step T onward. 'K:T:once' differs only at T.
    'K:T:ship' only moves player 1's ship (and makes a scout) on client K at T: the check then parts by the ship itself
    (native_gate_test_desync, docs/NETPLAY.md "The desync report"); every client of the session gets the same line and
    only client K acts on it. '' without it."""
    text = (os.environ.get('X4LS_TEST_DESYNC', '') if text is None else text).strip()
    if not text:
        return ''
    found = TEST_DESYNC.fullmatch(text)
    if not found:
        raise SystemExit(f"X4LS_TEST_DESYNC must be 'slot:step', 'slot:step:once', 'slot:step:ship' or 'slot:step:world', got {text!r}")
    mode = {None: '', ':world': ', world = true', ':once': ', once = true',
            ':ship': ', ship = true'}[found.group(3)]
    return f'X4LAN_CONFIG.native_gate_test_desync = {{slot = {found.group(1)}, tick = {found.group(2)}{mode}}}\n'


def test_sides_tail():
    """Test only. X4LS_TEST_SIDES=hear on one player's launcher: that PC as if its player had turned the automatic reports off
    (report.sides_line; a test rig's launcher sends none, whatever its player's file says). '' without it."""
    return "X4LAN_CONFIG.native_gate_split_sides = 'hear'\n" if os.environ.get('X4LS_TEST_SIDES') == 'hear' else ''


def test_script_tail(text=None):
    """Test only: X4LS_TEST_SCRIPT=<file> puts that file's Lua table into every client's config as the UI replay script
    (native_gate_ui_replay_script: a rig's per-slot ops, e.g. player 2 warped far apart at step 300, in a netplay game,
    whose recipe takes no such table). '' without it."""
    path = (os.environ.get('X4LS_TEST_SCRIPT', '') if text is None else text).strip()
    if not path:
        return ''
    try:
        script = Path(path).read_text(encoding='utf-8').strip()
    except OSError as error:
        raise SystemExit(f'X4LS_TEST_SCRIPT: {error}') from None
    if not (script.startswith('{') and script.endswith('}')) or '\n' in script:
        raise SystemExit('X4LS_TEST_SCRIPT names a file with one Lua table on one line')
    return f'X4LAN_CONFIG.native_gate_ui_replay_script = {script}\n'


def test_restart_tail(text=None):
    """Test only: X4LS_TEST_RESTART_AFTER_STOP='T:S' (rejoin.test_restart_after): every client's gate stops at step T
    (native_gate_stop_test kind 'stop', every slot) and the host's restart is asked S s after the stop
    (monitor_play). '' without it."""
    from . import rejoin
    found = rejoin.test_restart_after(text)
    return f"X4LAN_CONFIG.native_gate_stop_test = {{tick = {found[0]}, kind = 'stop'}}\n" if found else ''


def remote_config(host, port, token, slot, clients, arm_at, adaptive=False, window=None):
    '''The session a client on another PC joins, for a launcher without x4ls join (the native Linux runner):
    {"config": the lines to append to the same play overlay's config, plus the same values as fields}.'''
    lines = (f'X4LAN_CONFIG.port = {port}\nX4LAN_CONFIG.token = "{token}"\nX4LAN_CONFIG.slot = "p{slot}"\n'
             f'X4LAN_CONFIG.native_gate_clients = {clients}\n' + client_tail(arm_at, relay_host=host, adaptive=adaptive, window=window) + hostswitches.config_lines()
             + modoptions.config_line() + modscripts.config_line())
    return {'relay_host': host, 'port': port, 'token': token, 'slot': f'p{slot}', 'clients': clients, 'arm_at': arm_at,
            'adaptive': adaptive, 'window': window,
            'config': lines}


def join_command(o, host, port, token, slot, arm_at):
    """The x4ls join line the host prints for a remote slot (arm_at None: an open slot's hot join)."""
    if arm_at is None:
        return (f'python tools/x4ls.py join --relay {host}:{port} --token {token} --slot {slot} '
                + (f'--window {o.window} ' if o.window else '') + '--overlay <a copy of this overlay folder>')
    return (f'python tools/x4ls.py join --relay {host}:{port} --token {token} --slot {slot} --clients {o.clients} '
            f'--arm-at {arm_at} --overlay <this overlay> --snapshot <this snapshot>')


SESSION_SEED = 276944566  # fallback when there is no snapshot (capture runs)


def snapshot_seed(path):
    """The session seed stored in a save's header (<info><game seed=...>): the world's own seed, so every
    client of every session that loads this save uses the same one."""
    import gzip
    with gzip.open(path, 'rb') as f:
        head = f.read(8192).decode('utf-8', 'replace')
    m = re.search(r'<game [^>]*\bseed="(\d+)"', head)
    if not m:
        raise SystemExit(f'{path}: no seed in the save header')
    return int(m.group(1))


def client_command(view, profile_id, k, seed=SESSION_SEED):
    # -seed: X4's session seed; JobDB seeds every job's generator at import from job ID xor this seed
    # (determinism/random/spawn_rng.h), so without one each client spawns different job ships from tick 0.
    # -nocputhrottle: background client windows keep full speed.
    from . import linuxplat
    exe_name = 'X4' if linuxplat.is_native_linux() else 'X4.exe'
    budget = gpu_memory_mb(os.environ.get('X4LS_GPU_MEMORY_MB'), k)
    return [str(view / exe_name), '-personalfolderid', str(profile_id), '-skipintro', '-noworkshopsync',
            '-nocputhrottle', f'-seed:{seed}', '-debug', 'scripts',
            *(['-gpumemorybudget', str(budget)] if budget else []),
            *(['-language', str(language)] if (language := client_language(os.environ.get('X4LS_CLIENT_LANGUAGE'), k)) else []),
            '-logfile', f'x4ls-c{k}.log']


def client_language(spec, k):
    """X4LS_CLIENT_LANGUAGE (test only): X4's -language for client k from 'K:ID,K2:ID' (44 English, 49 German, 33 French,
    ...), as a player whose Steam runs another language (the speech lengths of native_gate_speech_language). None when
    unset or not named for k."""
    for part in (spec or '').split(','):
        head, _, value = part.partition(':')
        if not part.strip():
            continue
        if not (head.strip().isdigit() and value.strip().isdigit()):
            raise SystemExit(f'X4LS_CLIENT_LANGUAGE: bad value {spec!r} (K:ID,K2:ID)')
        if int(head) == k:
            return int(value)
    return None


def gpu_memory_mb(spec, k):
    """X4LS_GPU_MEMORY_MB (test only): X4's -gpumemorybudget in MB for client k, from 'MB' (every client) or
    'K:MB,K2:MB'. X4 keeps its video memory (texture and buffer pools) within this budget; without it the budget is the
    card's local heap less a reserve (X4 9.00 0x141013f4b..0x141013f94; the option's parser 0x14122263b multiplies the
    value by 1024 twice), so every X4 on a 32 GB card holds 3.4..4.4 GB. A PC that runs many test clients at once sets it
    lower. Render only: a capped client and an uncapped one keep equal census records (docs/LAUNCHER.md, 3 Dec).
    None when unset."""
    text = (spec or '').strip()
    if not text:
        return None
    if re.fullmatch(r'\d+', text):
        return int(text) or None
    for part in text.split(','):
        head, _, value = part.partition(':')
        if not (head.strip().isdigit() and value.strip().isdigit()):
            raise SystemExit(f'X4LS_GPU_MEMORY_MB: bad value {spec!r} (MB, or K:MB,K2:MB)')
        if int(head) == k:
            return int(value) or None
    return None


def head_shake_cfg(spec, k):
    """X4LS_HEAD_SHAKE (test only): the shake.cfg text for client k, from 'K[:AMPLITUDE[:RATE[:ALTERNATE_MM]]],...'
    (seed = K, so every client shakes differently), or None when k is not named. The head-shake test DLL
    (tools/dev/headshake, loaded by X4 itself through HKCU\\Software\\FreeTrack\\FreeTrackClient\\Path) is inert in
    every X4 whose own folder holds no shake.cfg; the registry key is set and removed by tools/dev/laptop_run.py
    --head-shake on the second PC only."""
    for part in (spec or '').split(','):
        if not part.strip():
            continue
        fields = [f.strip() for f in part.split(':')]
        if not fields[0].isdigit() or len(fields) > 4 or not all(re.fullmatch(r'\d+(\.\d+)?', f) for f in fields[1:]):
            raise SystemExit(f'X4LS_HEAD_SHAKE: bad value {spec!r} (K[:AMPLITUDE[:RATE[:ALTERNATE_MM]]],...)')
        if int(fields[0]) == k:
            names = ('amplitude', 'rate', 'alternate_mm')
            return f'seed={k}\n' + ''.join(f'{n}={v}\n' for n, v in zip(names, fields[1:]))
    return None


def head_shake_view(view, k, log=None):
    """shake.cfg in client k's view folder (beside its X4.exe) exactly when X4LS_HEAD_SHAKE names k; removed otherwise,
    so a reused view never shakes by accident."""
    text = head_shake_cfg(os.environ.get('X4LS_HEAD_SHAKE'), k)
    target = Path(view) / 'shake.cfg'
    if text is None:
        target.unlink(missing_ok=True)
        return
    target.write_text(text, encoding='ascii')
    if log:
        log(f'client {k}: head shake on ({" ".join(text.split())}; X4LS_HEAD_SHAKE, test)')


def kill(pid, recorded_at=None, log=None):
    """pid ended with its own children (proctree.kill: never taskkill /T, which also took unrelated orphans whose dead
    parent had that PID). recorded_at: pid comes from a record written then; a newer process of that PID stays."""
    from . import proctree
    return proctree.kill(pid, recorded_at=recorded_at, log=log)


def display_rect(number):
    """(left, top, right, bottom) of the monitor Windows numbers `number` (its device name ends with DISPLAY<number>), or None."""
    if os.name != 'nt':
        return None
    import ctypes
    from ctypes import wintypes

    class Info(ctypes.Structure):
        _fields_ = [('size', wintypes.DWORD), ('monitor', wintypes.RECT), ('work', wintypes.RECT), ('flags', wintypes.DWORD),
                    ('device', wintypes.WCHAR * 32)]
    user32 = ctypes.windll.user32
    rects = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HANDLE, wintypes.HDC, ctypes.POINTER(wintypes.RECT), wintypes.LPARAM)
    def visit(monitor, _dc, _rect, _data):
        info = Info()
        info.size = ctypes.sizeof(Info)
        if user32.GetMonitorInfoW(wintypes.HANDLE(monitor), ctypes.byref(info)) and info.device.upper().endswith(f'DISPLAY{number}'):
            rects.append((info.monitor.left, info.monitor.top, info.monitor.right, info.monitor.bottom))
        return True

    user32.EnumDisplayMonitors(None, None, visit, 0)
    return rects[0] if rects else None


CURSOR = {'at': None}   # where the person's cursor was while no client window had the focus (yield_focus)
# The window the person works in (yield_focus): the foreground window that is no client of this launcher, once it held
# the foreground STEADY_S. A client of ANOTHER launcher on this PC (a second test pair) holds it only for the moment
# before its own launcher gives the focus back, so it is never taken for the person's window: with only "the window
# below", two launchers handed the focus to each other's X4 (13 Dec: the loading windows fought over the top).
PERSON = {'window': None, 'seen': None, 'since': 0.0}
PERSON_STEADY_S = 3.0


def no_activate_startup():
    """Startup information for a client process: its first window is shown without being activated."""
    info = subprocess.STARTUPINFO()
    info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
    info.wShowWindow = 4   # SW_SHOWNOACTIVATE
    return info


def full_speed(proc):
    """Windows 11: the client process opts out of power throttling (EcoQoS: lower clocks and efficient cores for a process
    whose window is in the background, occluded or minimized; ignored timer resolution requests then), so a host whose X4
    window is covered keeps its pace. Process-local: no system setting changes, it ends with the process. Simulated
    values are untouched (lockstep fixes every tick's result; only how fast a tick runs depends on this). True when set."""
    if os.name != 'nt' or proc is None:
        return False
    import ctypes
    from ctypes import wintypes

    class State(ctypes.Structure):
        _fields_ = [('Version', wintypes.ULONG), ('ControlMask', wintypes.ULONG), ('StateMask', wintypes.ULONG)]
    execution_speed, ignore_timer_resolution = 0x1, 0x4            # PROCESS_POWER_THROTTLING_* (1: current version)
    state = State(1, execution_speed | ignore_timer_resolution, 0)  # controlled, state off: never throttled
    try:
        kernel = ctypes.WinDLL('kernel32', use_last_error=True)
        setter = kernel.SetProcessInformation
    except (OSError, AttributeError):
        return False
    setter.argtypes = [wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    setter.restype = wintypes.BOOL
    handle = getattr(proc, '_handle', None)
    if handle is None:
        return False
    if setter(wintypes.HANDLE(int(handle)), 4, ctypes.byref(state), ctypes.sizeof(state)):   # 4: ProcessPowerThrottling
        return True
    state = State(1, execution_speed, 0)   # before Windows 11 the timer flag is unknown: the execution speed alone
    return bool(setter(wintypes.HANDLE(int(handle)), 4, ctypes.byref(state), ctypes.sizeof(state)))


LAUNCH_FLOOR_ENV = 'X4LS_LAUNCH_MIN_FREE_GB'   # a test PC's rule: this much memory free right before each X4 starts


def free_memory_gb():
    """This PC's available physical memory in GB (Windows), or None where it cannot be read."""
    try:
        import ctypes

        class Status(ctypes.Structure):
            _fields_ = [('length', ctypes.c_ulong), ('load', ctypes.c_ulong), ('total', ctypes.c_ulonglong),
                        ('avail', ctypes.c_ulonglong), ('rest', ctypes.c_ulonglong * 5)]
        status = Status()
        status.length = ctypes.sizeof(Status)
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return None
        return status.avail / 2 ** 30
    except (AttributeError, OSError):
        return None


def launch_memory_floor(k, log, wait=180, poll=5):
    """With X4LS_LAUNCH_MIN_FREE_GB set: client k starts only with that much memory free; it waits up to `wait` seconds
    for it (the clients before it settle after their start menu), else the session stops before that X4 starts."""
    text = os.environ.get(LAUNCH_FLOOR_ENV, '').strip()
    if not text:
        return
    floor, until = float(text), time.time() + wait
    while True:
        free = free_memory_gb()
        if free is None or free >= floor:
            if free is not None:
                log(f'client {k}: {free:.1f} GB free before its start (floor {floor:g} GB)')
            return
        if time.time() > until:
            raise SystemExit(f'client {k}: only {free:.1f} GB free after {wait} s, below {floor:g} GB ({LAUNCH_FLOOR_ENV}): not started')
        time.sleep(poll)


FOCUS_HOLD_ENV = 'X4LS_FOCUS_HOLD'   # a file's path: while it exists the clients keep a focus a test gave them


def focus_held():
    """A scripted test types into a client (tools/dev/release_check.py chat --keys): while the file that
    X4LS_FOCUS_HOLD names exists, yield_focus leaves the focus where the test put it."""
    hold = os.environ.get(FOCUS_HOLD_ENV)
    return bool(hold) and os.path.exists(hold)


def yield_focus(pids):
    """A client window that took the keyboard focus gives it back to the window the person was working in (PERSON: the
    last window that held the foreground steadily; before one is known, the window below that is no client's), and the cursor goes back to where it was before X4 took it (X4 centres and keeps the
    cursor of a window that has the focus). True when the focus moved. Nothing while a test holds the focus
    (focus_held)."""
    if os.name != 'nt' or focus_held():
        return False
    import ctypes
    from ctypes import wintypes
    user32, kernel32 = ctypes.windll.user32, ctypes.windll.kernel32
    front = user32.GetForegroundWindow()
    owner = wintypes.DWORD()
    thread = user32.GetWindowThreadProcessId(front, ctypes.byref(owner)) if front else 0
    if not front or owner.value not in pids:
        point = wintypes.POINT()
        if user32.GetCursorPos(ctypes.byref(point)):
            CURSOR['at'] = (point.x, point.y)
        now = time.time()
        if front != PERSON['seen']:
            PERSON['seen'], PERSON['since'] = front, now
        elif front and now - PERSON['since'] >= PERSON_STEADY_S:
            PERSON['window'] = front
        return False
    PERSON['seen'] = None
    window = PERSON['window']
    if window:
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if not (user32.IsWindow(window) and user32.IsWindowVisible(window) and not user32.IsIconic(window)) \
                or owner.value in pids:
            window = PERSON['window'] = None
    if not window:   # no steady window of the person known yet: the one below
        window = front
        while True:
            window = user32.GetWindow(window, 2)   # the next one below
            if not window:
                return False
            user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
            style = user32.GetWindowLongW(window, -20)
            if (owner.value not in pids and user32.IsWindowVisible(window) and not user32.IsIconic(window)
                    and user32.GetWindowTextLengthW(window) and not style & 0x08000080):   # no tool or no-activate window
                break
    me = kernel32.GetCurrentThreadId()
    user32.AttachThreadInput(me, thread, True)
    moved = bool(user32.SetForegroundWindow(window))
    user32.AttachThreadInput(me, thread, False)
    user32.ClipCursor(None)
    if CURSOR['at']:
        user32.SetCursorPos(*CURSOR['at'])
    return moved


def bring_to_front(pid):
    """A person's session, at its first tick: this PC's first client window gets the keyboard focus (7 Dec hand test: the
    load ended with another window in front; X4 sets up its cursor capture only for an active window, so the mouse did
    nothing until a stand-up and sit-down). Nothing while a test holds the focus (focus_held). True when it moved."""
    if os.name != 'nt' or focus_held():
        return False
    import ctypes
    from ctypes import wintypes
    user32, kernel32 = ctypes.windll.user32, ctypes.windll.kernel32
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(window, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value == pid and user32.IsWindowVisible(window) and not found:
            found.append(window)
        return True
    user32.EnumWindows(each, 0)
    if not found:
        return False
    front = user32.GetForegroundWindow()
    owner = wintypes.DWORD()
    thread = user32.GetWindowThreadProcessId(front, ctypes.byref(owner)) if front else 0
    if front and owner.value == pid:
        return False
    if user32.IsIconic(found[0]):
        user32.ShowWindow(found[0], 9)   # SW_RESTORE
    me = kernel32.GetCurrentThreadId()
    if thread:
        user32.AttachThreadInput(me, thread, True)
    moved = bool(user32.SetForegroundWindow(found[0]))
    if thread:
        user32.AttachThreadInput(me, thread, False)
    return moved


def sink_windows(pids):
    """The visible top-level windows of these processes go to the bottom of the z-order without being activated (a
    session made in the background: its capture window covers no other window). Returns how many were moved."""
    if os.name != 'nt':
        return 0
    import ctypes
    from ctypes import wintypes
    user32 = ctypes.windll.user32
    found = []

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def each(window, _):
        owner = wintypes.DWORD()
        user32.GetWindowThreadProcessId(window, ctypes.byref(owner))
        if owner.value in pids and user32.IsWindowVisible(window):
            found.append(window)
        return True
    user32.EnumWindows(each, 0)
    for window in found:   # HWND_BOTTOM; SWP_NOSIZE | SWP_NOMOVE | SWP_NOACTIVATE
        user32.SetWindowPos(window, wintypes.HWND(1), 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010)
    return len(found)


def tile(pids, width, height, columns=2, display=None, skip=0):
    """Best effort: place each client's main window on a grid; with `display`, on that monitor only (a window that
    would reach past its edge is moved back onto it, over its neighbour)."""
    if os.name != 'nt':
        return 0
    import ctypes
    from ctypes import wintypes
    user32 = ctypes.windll.user32
    found = {}
    area = display_rect(display) if display else None

    @ctypes.WINFUNCTYPE(wintypes.BOOL, wintypes.HWND, wintypes.LPARAM)
    def visit(hwnd, _):
        pid = wintypes.DWORD()
        user32.GetWindowThreadProcessId(hwnd, ctypes.byref(pid))
        if pid.value in pids and user32.IsWindowVisible(hwnd) and pid.value not in found:
            found[pid.value] = hwnd
        return True

    user32.EnumWindows(visit, 0)
    for i, pid in enumerate(pids):
        if pid in found:
            x, y = ((i + skip) % columns) * width, ((i + skip) // columns) * (height + 40)   # skip: the grid cells another session's windows hold
            if area:
                rect = wintypes.RECT()
                user32.GetWindowRect(found[pid], ctypes.byref(rect))
                x = area[0] + max(0, min(x, area[2] - area[0] - (rect.right - rect.left)))
                y = area[1] + max(0, min(y, area[3] - area[1] - (rect.bottom - rect.top)))
            user32.SetWindowPos(found[pid], 0, x, y, 0, 0, 0x0001 | 0x0004 | 0x0010)   # no size, no order, no activation
    return len(found)


def start_placer(o, clients, stop):
    """While the clients start, one after the other (a minute each): every client window goes to the chosen monitor as
    soon as it exists (X4 opens it on the primary one) and gives the keyboard focus back, twenty times a second, until
    `stop` is set (the session's own loop does the same from then on). With never_focus the focus part goes on for
    the whole session: scripted test clients beside a person at work."""
    import threading

    def loop():
        while o.never_focus or not stop.is_set():
            pids = [proc.pid for _, _, proc in list(clients)]
            try:
                if pids and o.display and not o.borderless and not stop.is_set():
                    tile(pids, o.width, o.height, 2, o.display, o.tile_skip)
                if not o.focus and not o.background:
                    yield_focus(set(pids))
            except Exception:   # a window that went away between two calls
                pass
            time.sleep(0.05)

    thread = threading.Thread(target=loop, daemon=True)
    thread.start()
    return thread


def wait_for_log(path, text, proc, timeout, watch=None):
    """Until X4's log at `path` has `text`. Each look reads only what the log gained (a start that went wrong wrote 6 MB).
    watch (menuwait.MenuWait): it hears every new piece, looks at X4's own window, and once the time is over it says whether
    the wait goes on."""
    began = grown = time.time()
    needle, place, kept = text.encode(), 0, b''
    while True:
        try:
            with open(path, 'rb') as f:
                f.seek(place)
                new = f.read()
        except OSError:
            new = b''
        if new:
            place, grown = place + len(new), time.time()
            if needle in kept + new:
                return
            kept = (kept + new)[-len(needle):]
            if watch is not None:
                watch.text(new.decode(errors='replace'))
        if watch is not None:
            watch.look(proc.pid)
        if proc.poll() is not None:
            if watch is not None:
                watch.ended()
            raise SystemExit(f'X4 exited ({proc.returncode}) before "{text}" in {path.name}' + ('' if place else
                                                                                               ': it wrote no log'))
        now = time.time()
        if now - began >= timeout and (watch is None or not watch.late(now - began, now - grown, place)):
            raise SystemExit(f'no "{text}" in {path.name} after {timeout} s (a Steam or startup dialog may be open)')
        time.sleep(0.1)


def log_tail(path, size=1 << 20):
    """The last `size` bytes of a log (the client logs grow to hundreds of MB)."""
    if not path.is_file():
        return ''
    with open(path, 'rb') as f:
        f.seek(max(0, path.stat().st_size - size))
        return f.read().decode(errors='replace')


def checkpoint_results(path, proc, timeout=300):
    """Wait until a client has answered every CHECKPOINT_REQUEST; {tick: saved|failed|refused}, None if one never came."""
    deadline = time.time() + timeout
    while True:
        text = log_tail(path, 16 << 20)
        requested = {int(t) for t in re.findall(r'CHECKPOINT_REQUEST slot=save_\d+ tick=(\d+)', text)}
        answered = {int(t): r for r, t in re.findall(r'CHECKPOINT (saved|failed|refused) slot=save_\d+ tick=(\d+)', text)}
        if requested <= answered.keys():
            return dict(sorted(answered.items()))
        if proc.poll() is not None or time.time() > deadline:
            return None
        time.sleep(2)


def save_state(o, data):
    o.state.mkdir(parents=True, exist_ok=True)
    (o.state / 'session.json').write_text(json.dumps(data, indent=2) + '\n', encoding='utf-8')


def clean(state_dir, keep_views=False):
    """Stop owned processes and remove owned views recorded by a previous session."""
    path = Path(state_dir) / 'session.json'
    if not path.exists():
        return 'no recorded session'
    data = json.loads(path.read_text(encoding='utf-8'))
    recorded_at = path.stat().st_mtime   # a process of a recorded pid created after this is not the session's
    for pid in data.get('pids', []):
        kill(pid, recorded_at)
    if data.get('relay_pid'):
        kill(data['relay_pid'], recorded_at)
    if not keep_views:
        time.sleep(2)
        for view in data.get('views', []):
            if Path(view).exists():
                game.remove_view(view)
    path.unlink()
    if (Path(state_dir) / 'steam-fix.json').exists():
        steam.restore(Path(state_dir) / 'steam-fix.json')
    return f"cleaned session {data.get('run')}"


# What a player reads when a session of theirs still runs: the app's page shows it as it is (never a tool to run).
STILL_RUNNING = game.STILL_RUNNING


def recorded_alive(data, recorded_at, table=None):
    """The pids of a record (its launcher, X4s, relay) that still run as that record's own processes (proctree.owned
    with recorded_at: a newer process of a reused pid is not), or None when the process list could not be read."""
    from . import proctree
    table = proctree.snapshot() if table is None else table
    if not table:
        return None
    pids = [data.get('launcher'), *(data.get('pids') or []), data.get('relay_pid')]
    return [pid for pid in pids if isinstance(pid, int) and not isinstance(pid, bool) and pid != os.getpid()
            and proctree.owned(table, pid, recorded_at) is None]


def clear_stale(state_dir, log=None, table=None):
    """Before a session, a join or a capture (18 Dec, reports AJ..AP: a capture killed with its app or PC on 9 Dec left
    its record behind, and every Host after it was refused for 9 days). A record none of whose processes still runs is
    an ended session's (a crash, a killed app, a PC switched off): its game views and the record go, nothing is ended,
    and the caller goes on. A record with a process that still runs (or that cannot be checked) refuses with
    STILL_RUNNING. An unreadable record (a zero-filled file after a power cut) names no process: it goes. Returns what
    was cleaned, or None when no record was there."""
    path = Path(state_dir) / 'session.json'
    if not path.exists():
        return None
    try:
        recorded_at = path.stat().st_mtime
        data = json.loads(path.read_text(encoding='utf-8', errors='replace'))
    except FileNotFoundError:
        return None
    except (OSError, ValueError):
        data = {}
    if not isinstance(data, dict):
        data = {}
    alive = recorded_alive(data, recorded_at, table)
    if alive is None or alive:
        raise SystemExit(STILL_RUNNING)
    for view in data.get('views') or []:
        try:
            if Path(view).exists():
                game.remove_view(view)
        except (OSError, SystemExit) as error:   # held, or not a view of ours: it stays; the record still goes
            if log:
                log(f'the ended session\'s view {view} stays: {error}')
    path.unlink(missing_ok=True)
    if (Path(state_dir) / 'steam-fix.json').exists():
        steam.restore(Path(state_dir) / 'steam-fix.json')
    done = f"cleaned the record of an ended session {data.get('run') or '(unreadable record)'}"
    if log:
        log(done)
    return done


def run(o: Options, log=print):
    if not 2 <= o.clients <= len(profile.PROFILES):
        raise SystemExit(f'clients must be 2..{len(profile.PROFILES)}')
    if o.solo is not None:
        solo_check(o)
    remote = sorted(set(o.remote_slots))
    if remote and (not o.port or not all(2 <= k <= o.clients for k in remote) or not o.allow_from or not o.snapshot
                   or not IPV4.fullmatch(o.bind) or o.bind == '127.0.0.1' or not all(IPV4.fullmatch(a) for a in o.allow_from)
                   or (o.public_host and not IPV4.fullmatch(o.public_host))):
        raise SystemExit("--remote-slots needs --port, slots 2..clients, --bind (this PC's address, not 127.0.0.1) and "
                         '--allow-from (and --public-host) as dotted IPv4, and --snapshot')
    opened = sorted(set(o.open_slots))
    if opened:
        from . import hotjoin
        recipe = hotjoin.recipe_tools().read_recipe(o.overlay)
        if not o.snapshot or not all(2 <= k <= o.clients for k in opened) or set(opened) & set(remote):
            raise SystemExit('--open needs --snapshot and slots 2..clients that are not --remote-slots')
        if recipe is None or recipe['open'] != opened or recipe['players'] != o.clients:
            raise SystemExit(f'--open {",".join(map(str, opened))} needs an overlay built for {o.clients} players with that '
                             f'--open (tools/build_play_overlay.py --players {o.clients} --open ...)')
        if not o.lookahead:
            raise SystemExit('--open needs a protocol 4 overlay (a lookahead): the join and the drop of a joiner use it')
        if o.bind != '127.0.0.1' and (not IPV4.fullmatch(o.bind) or not o.allow_from or not all(IPV4.fullmatch(a) for a in o.allow_from)):
            raise SystemExit('--open with --bind needs --allow-from (the joiners\' addresses) as dotted IPv4')
    clear_stale(o.state, log)   # an ended session's record goes; a running one refuses (STILL_RUNNING)
    # A second session beside a running one has its own profiles (X4LS_FIRST_PROFILE, profile.py), or is told that the
    # running clients are another session's with other profiles (X4LS_BESIDE=1): the other X4s are not its own, but they
    # must be launcher clients (never the person's own game), and the last of them still holds X4's instance mutex,
    # which is released as for every client but a session's last.
    if x4_running():
        others = other_clients()
        if not (profile.FIRST_PROFILE or os.environ.get('X4LS_BESIDE')) or not others or not all(client for _, client in others):
            raise SystemExit('X4 is running; close it first')
        for pid, _ in others:
            log(f'beside X4 pid {pid}: released {instance.freed(pid)} instance mutex handle(s)')
    install = game.install_of(o.game)   # first: X4 from GOG needs no Steam
    ok, message = steam.status()
    if not ok and not o.steam_fix:
        raise SystemExit(message)
    extension.verify_overlay(o.overlay)
    game.verify_exe(install)
    leave = game.leave_out_for(o.snapshot, install, log)   # every client runs the DLCs the session's save was made with
    lanes = Path(o.lanes) if o.lanes else game.lanes_root(install)
    if o.background and not o.lanes:
        lanes = background.lanes(lanes)   # their mute stays with their own path
    run_dir = o.runs / time.strftime('%Y%m%d-%H%M%S')
    run_dir.mkdir(parents=True)
    perflog.set_run_dir(run_dir)
    perflog.set_local_dir(Path(o.runs).parent)
    hostswitches.look(log)
    absent = replay_absent(o.relay_args) | set(o.gone_at_start)   # (a join game's slots nobody plays at the start)
    if replay_inputs_env(o.relay_args):
        log('journal replay: X4LAN_REPLAY_INPUTS=1 for every client'
            + (f'; no client for slot(s) {",".join(map(str, sorted(absent)))}' if absent else ''))
    local = [o.solo] if o.solo is not None else [k for k in range(1, o.clients + 1)
                                                if k not in remote and k not in opened and k not in absent]
    if not local:
        raise SystemExit('--replay-absent leaves no client to start')
    alone = bool(game.added_dlcs(o.snapshot))   # X4 makes what they bring at this load, unlike on two PCs
    if alone and (local != [1] or remote):
        raise SystemExit(game.ADD_ALONE)
    port, token = o.port or free_udp_port(o.bind if opened else None), secrets.token_hex(16)
    state = {'run': str(run_dir), 'views': [], 'pids': [], 'relay_pid': None, 'launcher': os.getpid()}   # live while it runs
    save_state(o, state)
    clients, relay, relay_log, files, save_dirs = [], None, None, None, {}
    config_tails = {}   # each client's ui/config.lua tail (a resync in place composes the continued game's with it)
    behind = background.Keeper(lambda: [proc.pid for _, _, proc in list(clients)], log) if o.background else None
    # Every client arms and loads at the same UTC second (native_gate_arm_at in the probe): after the load the
    # gate adopts X4's new UI thread only once the first tick is issued, which needs all clients.
    arm_at = int(time.time()) + o.startup * len(local) + 20 + (o.join_wait if remote else 0) if o.snapshot else None
    seed = snapshot_seed(o.snapshot) if o.snapshot else SESSION_SEED  # the same world seed for every client
    log(f'session seed {seed}')
    try:
        relay_log = (run_dir / 'relay.log').open('w', encoding='utf-8')
        o.net_delay_ms = net_delay_ms(o)
        if (o.play and (o.open_slots or o.rejoin_slots) and not o.adaptive and o.window is None
                and measured_window_ok(o.overlay)):
            o.window = window_for_rtt(o.net_delay_ms, o.tick_hz or overlay_tick_hz(o.overlay))
        if o.window:
            o.lookahead = o.window
            log(f'relay: drop-in game, measured fixed window k={o.window} (pilot delay {o.window + 2}) for a '
                f'{o.net_delay_ms:g} ms round trip')
        log(f'relay: emulated round trip {o.net_delay_ms:g} ms' + (' (--net-delay 0 or X4LS_NET_DELAY_MS=0: none)'
                                                                   if o.net_delay_ms else ''))
        # the host's word to its relay (a kick: 'kick K' lines); a join game's relay takes it too (6816b3ffa)
        if o.play and (o.adaptive or o.rejoin_slots) and o.control_file is None:
            o.control_file = run_dir / RELAY_CONTROL
            o.control_file.write_text('', encoding='ascii')
        if play_resync(o, remote, opened):
            from . import inplace
            n = len(inplace.copies(Path(o.overlay)))
            o.inplace = inplace.on() and n > 0
            o.inplace_left = n   # one gate DLL copy per continued game in these X4s
            if o.inplace and '--sessions' not in [str(a) for a in o.relay_args]:
                o.relay_args = [*o.relay_args, '--sessions', str(n + 1)]
            if o.inplace:
                log(f'resync in place (test): up to {n} resync(s) load the continued game in the running X4s')
        priority.raise_own(log=log)   # the launcher and its relay ahead of builds and other programs (priority.py)
        relay = subprocess.Popen(relay_command(o, port, token, run_dir), cwd=ROOT, stdout=relay_log,
                                 stderr=subprocess.STDOUT, creationflags=priority.relay_flags())
        state['relay_pid'] = relay.pid
        resync = play_resync(o, remote, opened)
        hooks = (o.client_hook, o.relay_hook)   # before the resync's: a resync in place wraps them again for its next game
        if resync:   # the host's /resync: this launcher saves, ends and continues the game (rejoin.play_watch)
            from . import rejoin
            o.rejoin = rejoin.play_watch(run_dir, o.control_file, arm_at, log, origin=o.restart_origin or o.snapshot,
                                         census_stride=overlay_census_stride(o.overlay, o.clients))
            o.rejoin.tell_clients('play')   # every client's page names the save a /restart would take
            o.rejoin.after_stop = rejoin.AfterStop.from_env(log)   # a rig's restart after a stop (tests only)
            o.rejoin.inplace = bool(o.inplace and o.inplace_left > 0)   # its words: X4 stays open
            o.client_hook = rejoin.play_hook(o.rejoin, None, o.client_hook)
            o.relay_hook = rejoin.play_relay_hook(o.rejoin, o.relay_hook)
            log('resync: the host resyncs with /resync in the chat (the game is saved, X4 closes and the continued game '
                'starts by itself); /restart brings everyone back in the newest save, also after the session stopped')
        save_state(o, state)
        if o.solo is not None:
            log(f'solo: client {o.solo} alone; the relay stands in for slot(s) {",".join(map(str, solo_stand_ins(o)))} from tick 0 '
                '(their players sit idle in their ships: no inputs, no desync check that means anything)')
        for k in remote:
            log(f'slot {k} plays on another PC; there, within {o.join_wait} s, with the same overlay and snapshot:\n  '
                + join_command(o, o.public_host or o.bind, port, token, k, arm_at))
            # The same session for a launcher without x4ls join (the native Linux runner): run/join-slotK.json.
            join_file = run_dir / f'join-slot{k}.json'
            join_file.write_text(json.dumps(remote_config(o.public_host or o.bind, port, token, k, o.clients, arm_at, o.adaptive, o.window), indent=2)
                                 + '\n', encoding='utf-8')
            log(f'  the same for another launcher: {join_file}')
        if alone:   # nobody joins it either: a joiner's X4 would go by the older save and leave the DLC out (run d7's fault)
            log(game.ADD_ALONE)
        elif opened or o.rejoin_slots:   # (a join game: any rejoin slot may be joined while it runs, once nobody plays it)
            from . import hotjoin, joinfiles
            served = sorted({*opened, *o.rejoin_slots})
            files = joinfiles.FileService(token, o.bind, port, allow=o.allow_from, slots=served).start()
            files.offer(joinfiles.SESSION_NAME, joinfiles.write_session(run_dir / 'join-session.json', o.window, o.clients,
                                                                        o.tick_hz or overlay_tick_hz(o.overlay),
                                                                        adaptive=bool(o.adaptive),   # a joiner's window/protocol
                                                                        switches=hostswitches.values()))
            save_dirs = {k: profile.profile_dir(profile.PROFILES[k - 1]) / 'save' for k in local}
            hosting = hotjoin.HostJoins(files, save_dirs, log)
            o.relay_hook = hosting.line
            for k in opened:
                log(f'slot {k} is open: a player joins it while the session runs (on any PC the relay allows), with:\n  '
                    + join_command(o, o.public_host or o.bind, port, token, k, None))
            for k in sorted(o.rejoin_slots):
                log(f'slot {k} is a rejoin slot' + (' nobody plays at the start' if k in o.gone_at_start else '')
                    + ': once the relay dropped it, a player joins it while the session runs, with:\n  '
                    + join_command(o, o.public_host or o.bind, port, token, k, None))
        import threading
        placed = threading.Event()
        if behind:
            behind.start()
        if o.display or not o.focus:
            start_placer(o, clients, placed)
        together = (parallel_start() or o.parallel_boot) and len(local) > 1   # one local client: as before
        ready = []   # together: (k, view, profile, frees) once every view and profile is made; the X4 starts follow back to back

        def launch(k, view, profile_id):
            if o.steam_fix:
                steam.fix(o.state / 'steam-fix.json')  # Steam can reset it once a client connects
            release_beside(set(state['pids']), log)
            launch_memory_floor(k, log)
            head_shake_view(view, k, log)
            proc = subprocess.Popen(client_command(view, profile_id, k, seed), cwd=view, env=client_environment_for_run(run_dir, k),
                                    startupinfo=None if o.focus else no_activate_startup())
            full_speed(proc)
            clients.append((k, profile_id, proc))
            state['pids'].append(proc.pid)
            fardrive.check(view, proc, log)
            save_state(o, state)
            log(f'client {k}: pid {proc.pid}, profile {profile_id}, view {view} (started {clock()})')
            return proc
        for k in local:
            view = lanes / f'c{k}'
            game.create_view(install, view, leave_out=leave, log=log)
            state['views'].append(str(view))
            save_state(o, state)
            profile_id = profile.PROFILES[k - 1]
            dynamic = overlay_tick_dynamic(o.overlay, o.tick_hz or overlay_tick_hz(o.overlay)) if o.tick_dynamic is None else o.tick_dynamic
            tail = client_tail(arm_at, o.checkpoint_at, o.bind if remote else None, o.adaptive, o.window, tick_dynamic=dynamic)
            tail += timelines.test_line(k, log)   # a test client's Timelines progress (X4LS_TEST_TIMELINES), else none
            if resync:
                tail += PLAY_RESYNC_LINE + play_restart_line(run_dir)
            if o.inplace:   # the pages say X4 stays open while a continued game can load in place
                tail = inplace.with_again(inplace.with_left(tail, o.inplace_left), o.inplace_left)
            config_tails[k] = tail
            target = extension.compose(o.overlay, view / 'extensions', k, port, token, o.clients, profile_id=profile_id,
                                       config_tail=tail)
            installed = run_dir / f'client{k}' / 'installed'  # the census tools read the installed config here
            installed.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(target / 'ui/config.lua', installed / 'x4_lan_lab-config.lua')
            settings = profile.client_settings(os.environ.get('X4LS_CLIENT_CONFIG'), k)
            if settings:
                log(f'client {k}: own X4 settings (X4LS_CLIENT_CONFIG, test) ' + ' '.join(f'{a}={b}' for a, b in settings))
            own = profile.test_own_profile(os.environ.get('X4LS_TEST_OWN_PROFILE'), k)
            profile.prepare(profile_id, [*game.dlc_ids(view), extension.EXTENSION_ID], o.width, o.height, o.snapshot, fast=o.fast,
                            borderless=o.borderless, settings=settings, own=own, game=view,
                            language=savetext.own_language(view, k), disabled=leave)
            if o.snapshot:
                log(f'client {k}: save texts {profile.save_text}')
            if own:
                log(f'client {k}: {profile.last_note} (X4LS_TEST_OWN_PROFILE, test)')
            frees = k != local[-1] or frees_last_client(remote, opened)  # X4 refuses to start while another process holds EGOSOFT_X4_INSTANCE
            if together:
                ready.append((k, view, profile_id, frees))
                continue
            proc = launch(k, view, profile_id)
            # Start the next client only once this one has reached the start menu.
            wait_for_log(profile.profile_dir(profile_id) / f'x4ls-c{k}.log', 'Entering startmenu', proc, 180)
            log(f'client {k}: at the start menu ({clock()})')
            if arm_at and time.time() > arm_at - 5:
                raise SystemExit(f'client {k} reached the start menu after the common arm time; raise --startup')
            if frees:
                log(f'client {k}: released {instance.freed(proc.pid)} instance mutex handle(s)')
        for k, view, profile_id, frees in ready:   # together: one X4 start after the other, each as soon as the one before made its mutex
            with start_lock(log):
                proc = launch(k, view, profile_id)
                if frees:   # freed the moment X4 made it: the next client starts now, not at this one's start menu
                    freed, after, looks = free_own_mutex(proc)
                    log(f'client {k}: released {freed} instance mutex handle(s) {after * 1000:.0f} ms after its start '
                        f'({looks} look(s), {clock()})')
        if together:   # every client loads at the same time; each one's start menu in its own time
            for k, profile_id, proc in clients:
                wait_for_log(profile.profile_dir(profile_id) / f'x4ls-c{k}.log', 'Entering startmenu', proc, 180)
                log(f'client {k}: at the start menu ({clock()})')
                if arm_at and time.time() > arm_at - 5:
                    raise SystemExit(f'client {k} reached the start menu after the common arm time; raise --startup')
            log(f'all {len(clients)} local client(s) at the start menu (started together, {clock()})')
        placed.set()
        # The arm time was budgeted before any client started (--startup a client). With every player on this PC they
        # are all at their start menus now: name an earlier common second in each profile (the probe asks
        # gate.arm_early every frame), so nobody sits out the rest of the budget. Remote players keep the budget.
        if arm_at and clients and not remote:
            early = int(time.time()) + 1
            if early < arm_at - 2:
                for _, profile_id, _ in clients:
                    (profile.profile_dir(profile_id) / 'x4lan-arm.txt').write_text(f'{early} {arm_at}\n', encoding='utf-8')
                log(f'all clients are at the start menu: they load in 1 s ({arm_at - early} s before the budgeted time)')
        if o.alive_to is None:   # this PC's clients say to the relay while their X4 lives (Alive), as their gates reach it
            o.alive_to = (o.bind if remote else '127.0.0.1', port, token, {k: k for k, _, _ in clients})
        result = (monitor_play if o.play else monitor)(o, run_dir, relay, clients, log)
        while o.play and o.inplace and isinstance(result, dict) and result.get('inplace'):
            from . import inplace, rejoin
            if getattr(o, 'inplace_left', 0) < 1:
                log('resync in place: every gate DLL copy of these X4s is used: X4 closes and starts again with the continued game')
                break
            o.inplace_left -= 1
            stop_line = test_restart_tail()   # the rig's stop is the first game's only (as its restart: AfterStop)
            if stop_line:
                config_tails = {k: t.replace(stop_line, '') for k, t in config_tails.items()}
            config_tails = {k: inplace.with_left(t, o.inplace_left) for k, t in config_tails.items()}
            from . import linuxplat
            gate_name = linuxplat.NATIVE_GATE_SO if linuxplat.is_native_linux() else 'x4lan_gate_64.dll'
            made = inplace.next_game(result, Path(o.overlay) / 'native' / gate_name, clients,
                                     {k: lanes / f'c{k}' for k, _, _ in clients}, port, token, o.clients, config_tails, log,
                                     step=getattr(o.rejoin, 'progress', None))
            if not made:   # as before: these X4s close, the launcher's next round starts the continued game in new ones
                log('resync in place: not possible this time: X4 closes and starts again with the continued game')
                break
            o.overlay, o.snapshot = str(made[0]), str(made[1])
            o.client_hook, o.relay_hook = hooks
            o.restart_origin = (result.get('rejoin') or {}).get('save') or o.restart_origin   # the save this game continued (/restart)
            moved = inplace.archive_saves(run_dir, log)   # the next game's steps count from 0: its saves alone are compared
            if o.restart_origin and Path(o.restart_origin) in moved:
                o.restart_origin = moved[Path(o.restart_origin)]
            o.rejoin = rejoin.play_watch(run_dir, o.control_file, int(time.time()), log, origin=o.restart_origin or o.snapshot,
                                         census_stride=overlay_census_stride(o.overlay, o.clients))
            o.rejoin.inplace = o.inplace_left > 0
            o.rejoin.tell_clients('play')   # the steps of the change off every page; the save a /restart would take
            o.client_hook = rejoin.play_hook(o.rejoin, None, o.client_hook)
            o.relay_hook = rejoin.play_relay_hook(o.rejoin, o.relay_hook)
            result = monitor_play(o, run_dir, relay, clients, log, from_end=True)
        if o.checkpoint_at:  # a save may still be writing when the relay ends
            result['checkpoints'] = {f'client{k}': checkpoint_results(profile.profile_dir(profile_id) / f'x4ls-c{k}.log', proc)
                                     for k, profile_id, proc in clients}
    finally:
        for _, _, proc in clients:
            if proc.poll() is None:
                kill(proc.pid)
        if relay and relay.poll() is None:
            kill(relay.pid)
        behind = behind.stop() if behind else None
        if o.rejoin is not None and o.rejoin.over():   # the continued game starts next: these X4s gone first
            for _, _, proc in clients:
                try:
                    proc.wait(60)
                except subprocess.TimeoutExpired:
                    log(f'resync: X4 {proc.pid} has not ended after 60 s')
        if relay_log:
            relay_log.close()
        if files:
            files.close()
        time.sleep(2)
        for k, profile_id, _ in clients:
            profile.collect(profile_id, f'x4ls-c{k}.log', run_dir / f'client{k}')
            (profile.profile_dir(profile_id) / 'x4lan-arm.txt').unlink(missing_ok=True)
            profile.unstage(profile_id)  # every client's: the lane tool shares these profiles (not only hot joins')
        if save_dirs:
            from . import hotjoin
            hotjoin.remove_join_files(save_dirs)
        if not o.keep_views:
            for view in state['views']:
                game.remove_view(view)
        (o.state / 'session.json').unlink(missing_ok=True)
        if o.steam_fix and (o.state / 'steam-fix.json').exists():
            steam.restore(o.state / 'steam-fix.json')
    result.update(overlay=str(o.overlay), snapshot=str(o.snapshot) if o.snapshot else None, ticks=o.ticks,
                  run_dir=str(run_dir))  # for x4ls triage
    if o.solo is not None:
        result.update(solo=o.solo, stand_in=solo_stand_ins(o))
    if behind:
        result['background'] = behind   # what background.Keeper did
    saves = result.get('checkpoints') or {}
    for client, ticks in saves.items():
        for tick, outcome in (ticks or {}).items():
            log(f'checkpoint {client} tick {tick}: {outcome}' + (f" ({run_dir / client / 'save_001.xml.gz'})" if outcome == 'saved' else ''))
    # The save pauses X4 (game speed 0) and the gate stops with reason 3: the expected end of a checkpoint session.
    if saves and all(t and set(t.values()) == {'saved'} for t in saves.values()) and result['outcome'] == 'failed' and \
            re.search(r'completed=(\d+) reason=3\b', result.get('line', '')) and \
            int(re.search(r'completed=(\d+)', result['line']).group(1)) >= o.checkpoint_at - 1:
        result['outcome'] = 'checkpointed'
    perf_rollup = perflog.summarize_report(run_dir, Path(o.runs).parent)
    if perf_rollup:
        result['perf'] = perf_rollup
    (run_dir / 'summary.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    log(f"{result['outcome']}: {run_dir}")
    return result


def join(o: JoinOptions, log=print):
    """x4ls join: start this PC's client for slot o.slot against the relay on another PC, log as x4ls play does (errors
    in errors.log, nothing ends the session early) and collect into .local/runs/<time>-join<slot>/ when X4 is closed."""
    if o.running is not None:
        return join_running(o, log)
    host, _, port = o.relay.rpartition(':')
    if not IPV4.fullmatch(host) or not port.isdigit() or not 0 < int(port) < 65536:
        raise SystemExit('--relay must be HOST:PORT with a dotted IPv4 host')
    if not re.fullmatch(r'[0-9a-f]{32}', o.token):
        raise SystemExit('--token must be the 32 hex digits the host printed')
    if not 2 <= o.slot <= o.clients <= len(profile.PROFILES):
        raise SystemExit(f'--slot must be 2..clients and clients at most {len(profile.PROFILES)}')
    clear_stale(o.state, log)   # an ended session's record goes; a running one refuses (STILL_RUNNING)
    if x4_running() and not o.same_pc:
        raise SystemExit('X4 is running; close it first')
    install = game.install_of(o.game)   # first: X4 from GOG needs no Steam
    ok, message = steam.status()
    if not ok and not o.steam_fix:
        raise SystemExit(message)
    extension.verify_overlay(o.overlay)
    game.verify_exe(install)
    if o.snapshot is None and o.early is not None:   # no join save yet: the session's DLCs from the host overlay's recipe
        dlcs = o.early.recipe.get('dlcs')
        if dlcs is None:
            log('the host overlay names no DLCs (a recipe older than its dlcs field): this X4 runs every installed DLC, '
                'and one the session lacks puts the joiner in another world from its first step')
        leave = game.leave_out_used(dlcs, install, 'the session', log)
    else:
        leave = game.leave_out_for(o.snapshot, install, log)   # the DLCs the session's save was made with, as on the host
    if o.arm_at is not None and time.time() > o.arm_at - o.startup:
        raise SystemExit(f'the arm time is {round(o.arm_at - time.time())} s away, less than --startup {o.startup} s: '
                         'the host has to start again')
    if o.arm_at is not None and not hostswitches.listed():
        log(hostswitches.BY_HAND)
    lanes = Path(o.lanes) if o.lanes else game.lanes_root(install)
    run_dir = o.run_dir or o.runs / (time.strftime('%Y%m%d-%H%M%S') + f'-join{o.slot}')
    run_dir.mkdir(parents=True, exist_ok=bool(o.run_dir))
    perflog.set_run_dir(run_dir)
    perflog.set_local_dir(Path(o.runs).parent)
    state = {'run': str(run_dir), 'views': [], 'pids': [], 'relay_pid': None, 'launcher': os.getpid()}   # live while it runs
    save_state(o, state)
    # a hot join's view is hj<slot>, never a lobby lane's c<lane>: a second player's lobby on this PC takes lane views
    # (5 Dec: lobby lane 2 and the first joiner's slot 2 shared c2); a slot that loads with the others keeps c<slot>
    view = join_view(lanes, o.slot, o.arm_at)
    profile_id, proc, result = join_profile(o), None, {'outcome': 'failed'}
    play = Options(clients=o.clients, overlay=o.overlay, snapshot=o.snapshot, tick_hz=o.tick_hz, width=o.width,
                   height=o.height, timeout=o.timeout, play=True, close_when_over=o.close_when_over,
                   ended_waits=o.player_closes,
                   display=o.display, focus=o.focus, never_focus=o.never_focus and not o.focus, tile_skip=o.tile_skip,
                   client_hook=o.client_hook, own_window=o.own_settings is not None, rejoin=o.rejoin,
                   # its saves' sidecars record this PC's player, so that a Continue of one here plays it (savedgames.own_slot;
                   # hl9c, 7 Dec: a joiner's host-left save, recorded without it, was continued as player 1, its own parked)
                   saved_game={'name': '', 'slot': o.slot})
    import threading
    placed, started = threading.Event(), []
    if play.display or not play.focus:
        start_placer(play, started, placed)   # the window goes to its monitor as soon as it exists, without the focus
    try:
        game.create_view(install, view, leave_out=leave, log=log)
        state['views'].append(str(view))
        save_state(o, state)
        # A player's own join (own settings: a drop-in or hot join from the lobby) tells its own Timelines progress; a
        # test joiner the X4LS_TEST_TIMELINES ratings of its slot, if any (timelines.py).
        progress = timelines.own_line(log) if o.own_settings is not None else timelines.test_line(o.slot, log)
        dynamic = overlay_tick_dynamic(o.overlay, overlay_tick_hz(o.overlay))
        target = extension.compose(o.overlay, view / 'extensions', o.slot, int(port), o.token, o.clients, profile_id=profile_id,
                                   config_tail=client_tail(o.arm_at, relay_host=host, adaptive=o.adaptive, window=o.window, tick_dynamic=dynamic)
                                   + progress + (getattr(o, 'config_extra', '') or ''))
        installed = run_dir / f'client{o.slot}' / 'installed'
        installed.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(target / 'ui/config.lua', installed / 'x4_lan_lab-config.lua')
        own = o.own_settings
        if own is None:
            own = profile.test_own_profile(os.environ.get('X4LS_TEST_OWN_PROFILE'), o.slot)
        profile.prepare(profile_id, [*game.dlc_ids(view), extension.EXTENSION_ID], o.width, o.height, o.snapshot, own=own, game=view, disabled=leave)
        if own:
            log(f'client {o.slot}: {profile.last_note}' + ('' if o.own_settings is not None else ' (X4LS_TEST_OWN_PROFILE, test)'))
        if o.steam_fix:
            steam.fix(o.state / 'steam-fix.json')
        if o.same_pc:
            # The host's client and other sessions' clients run on this PC: one that started a moment ago may hold X4's
            # instance mutex, as before a play client's start. Twice a joiner started beside freshly started clients
            # of other sessions stayed at 90 MB with no CPU time and no log until it was killed (17 Nov); the mutex is
            # the likely cause, not a proven one.
            release_beside(set(), log)
        seed = o.seed if o.seed is not None else snapshot_seed(o.snapshot)
        head_shake_view(view, o.slot, log)
        proc = subprocess.Popen(client_command(view, profile_id, o.slot, seed), cwd=view, env=steam.client_environment())
        full_speed(proc)
        state['pids'].append(proc.pid)
        started.append((o.slot, profile_id, proc))
        save_state(o, state)
        fardrive.check(view, proc, log)
        log(f'client {o.slot}: pid {proc.pid}, profile {profile_id}, relay {host}:{port}, '
            + (f'loads in {round(o.arm_at - time.time())} s' if o.arm_at is not None else
               'waits in its start menu for the join files' if o.early else 'loads the join save at the start menu'))
        if o.early:
            o.early(view, profile_id, proc, log)
            play.snapshot = getattr(o.early, 'map_snapshot', None) or play.snapshot
        play.alive_to = (host, int(port), o.token, {o.slot: o.slot})   # busy is not gone (Alive)
        if not play.never_focus:
            placed.set()
        result = monitor_play(play, run_dir, None, [(o.slot, profile_id, proc)], log)
    finally:
        placed.set()
        if proc and proc.poll() is None:
            kill(proc.pid)
        time.sleep(2)
        profile.collect(profile_id, f'x4ls-c{o.slot}.log', run_dir / f'client{o.slot}')
        profile.unstage(profile_id)
        for v in state['views']:
            try:
                game.remove_view(v)
            except OSError as error:
                log(f'{v}: game view kept for later cleanup ({error})')
        (o.state / 'session.json').unlink(missing_ok=True)
        if o.steam_fix and (o.state / 'steam-fix.json').exists():
            steam.restore(o.state / 'steam-fix.json')
    result.update(overlay=str(o.overlay), snapshot=str(o.snapshot) if o.snapshot else None, slot=o.slot, relay=o.relay,
                  run_dir=str(run_dir))
    perf_rollup = perflog.summarize_report(run_dir, Path(o.runs).parent)
    if perf_rollup:
        result['perf'] = perf_rollup
    (run_dir / 'summary.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    log(f"{result['outcome']}: {run_dir}")
    return result


def join_profile(o):
    """The launcher profile x4ls join's X4 runs in: JoinOptions.profile_id (a player's drop-in join: its lobby lane's
    profile, where its settings live), else slot k's PROFILES[k - 1]."""
    if o.profile_id is not None:
        if o.profile_id not in profile.PROFILES:
            raise SystemExit(f'profile {o.profile_id} is not a launcher profile')
        return o.profile_id
    return profile.PROFILES[o.slot - 1]


def join_view(lanes, slot, arm_at=None):
    """The game view of x4ls join's X4: hj<slot> for a hot join (no arm time), never a lobby lane's c<lane>, so a second
    player's lobby on this PC cannot take or remove it; c<slot> for a slot that loads with the others (--arm-at)."""
    return Path(lanes) / (f'hj{slot}' if arm_at is None else f'c{slot}')


def join_running(o: JoinOptions, log=print):
    """join's slot played by an X4 that already runs: x4ls lobby's X4 in the multiplayer profile, waiting on its
    Multiplayer page with a session of the same release (netlobby.InPlaceJoin). o.running gives:
      take(overlay, slot, port, token, clients, relay_host, seed[, snapshot=...]) -> bool: the overlay's runtime files,
        optional join snapshot, and the session's config into its extension (False: NotInPlace, nothing changed);
      started(): the page runs the config and the overlay's files (the probe, in the start menu);
      view, profile_id, proc, lane: what the early/late join and the monitor need (its log is x4ls-c<lane>.log).
    No X4 starts, no view is made and none is removed: the lobby owns them. Supports both early joins (o.early stages
    files while X4 waits in the start menu) and late hot-joins (o.snapshot staged directly into the running X4)."""
    host, _, port = o.relay.rpartition(':')
    if not IPV4.fullmatch(host) or not port.isdigit() or not 0 < int(port) < 65536:
        raise SystemExit('--relay must be HOST:PORT with a dotted IPv4 host')
    if not re.fullmatch(r'[0-9a-f]{32}', o.token):
        raise SystemExit('--token must be the 32 hex digits the host printed')
    if not 2 <= o.slot <= o.clients <= len(profile.PROFILES) or o.seed is None or (o.early is None and o.snapshot is None):
        raise NotInPlace("an X4 that runs already takes a join of slot 2..clients with the session's seed and save")
    running = o.running
    extension.verify_overlay(o.overlay)
    take_kwargs = {'window': o.window, 'adaptive': o.adaptive}
    if o.snapshot is not None:
        take_kwargs['snapshot'] = o.snapshot
    if not running.take(o.overlay, o.slot, int(port), o.token, o.clients, host, o.seed, **take_kwargs):
        raise NotInPlace('the running X4 cannot take this overlay in place')
    run_dir = o.run_dir or o.runs / (time.strftime('%Y%m%d-%H%M%S') + f'-join{o.slot}')
    run_dir.mkdir(parents=True, exist_ok=True)
    perflog.set_run_dir(run_dir)
    perflog.set_local_dir(Path(o.runs).parent)
    play = Options(clients=o.clients, overlay=o.overlay, snapshot=o.snapshot, tick_hz=o.tick_hz, width=o.width,
                   height=o.height, timeout=o.timeout, play=True, close_when_over=o.close_when_over,
                   ended_waits=o.player_closes, client_hook=o.client_hook, own_window=o.own_settings is not None,
                   rejoin=o.rejoin)
    log(f'client {o.slot}: the running X4 pid {running.proc.pid} (profile {running.profile_id}) plays it, relay '
        f'{host}:{port}; ' + ('it waits in its start menu for the join files' if o.early is not None else 'loading join save in place'))
    running.started()
    if o.early is not None:
        o.early(running.view, running.profile_id, running.proc, log)
        play.snapshot = getattr(o.early, 'map_snapshot', None) or play.snapshot
    play.alive_to = (host, int(port), o.token, {running.lane: o.slot})   # busy is not gone (Alive)
    kept = getattr(running, 'log_from', None)   # a kept X4's earlier session rows are not this join's (InPlaceJoin)
    result = monitor_play(play, run_dir, None, [(running.lane, running.profile_id, running.proc)], log,
                          **({'log_from': {running.lane: kept}} if kept is not None else {}))
    result.update(overlay=str(o.overlay), snapshot=str(o.snapshot) if o.snapshot is not None else None,
                  slot=o.slot, relay=o.relay, run_dir=str(run_dir), in_place=True)
    perf_rollup = perflog.summarize_report(run_dir, Path(o.runs).parent)
    if perf_rollup:
        result['perf'] = perf_rollup
    (run_dir / 'summary.json').write_text(json.dumps(result, indent=2) + '\n', encoding='utf-8')
    log(f"{result['outcome']}: {run_dir}")
    return result


# Rows that end a capture at once: the capture script's own errors, a hull or seat that failed, an MD error of the
# capture's fixture, hull or seat scripts (the lane tool's --fail-on of native_gate_session_start.capture_command), and an
# error X4 itself reports in the capture script (one of its event handlers: 27 Dec, a start stood its whole 15 minutes).
CAPTURE_FAIL = ('NATIVE_SNAPSHOT ERROR', 'ui/native_gate_snapshot.lua:', 'X4LS_AUTOSTART ERROR', 'SESSION_HULL_FAILED',
                'Error in MD cue md.X4LAN_SessionHulls', 'Error in MD cue md.X4LAN_SessionSeat', 'Error in MD cue md.X4LAN_NativeGate')
# MD errors of those scripts that leave the capture whole: a start ship's equipment mod X4 cannot place (more mods of a
# kind than the hull has groups: x4ep1_gamestart_dlc_mini_02's bomber lists three shield mods; live 23 Nov its player-2
# capture failed on that line although SESSION_HULLS created the hull). The hull is made, that mod is left out.
CAPTURE_NOT_FAIL = ('Evaluated EquipmentModsDefinition ware',)


def capture_failed(text):
    """True when the capture log `text` has a line that ends the capture (CAPTURE_FAIL, not CAPTURE_NOT_FAIL)."""
    return any(any(mark in line for mark in CAPTURE_FAIL) and not any(ok in line for ok in CAPTURE_NOT_FAIL)
               for line in text.splitlines())


CAPTURE_WHY = 'the first save was not made: '   # begins the one line that says why (capture_why; netkit.make_session keeps it)


def capture_why(text, code, note, seconds):
    """Why a capture X4 made no save, in one line for the launcher's log and the page: the row that ended it (`text`: its
    log), or how X4 ended (`code`, `note`: its crash note) and what it wrote last, or that it still ran (code None). Before
    28 Dec the launcher repeated only what came last, the folder that could not be cleaned up: 'Access denied', to a
    player whose capture X4 had ended for another reason that nobody can know now."""
    rows = [line.strip() for line in text.splitlines() if line.strip()]
    failed = next((row for row in rows if capture_failed(row)), None)
    if failed:
        return f'{CAPTURE_WHY}X4 wrote: {failed[:400]}'
    last = f'; its log ends with: {rows[-1][:300]}' if rows else '; it wrote no log'
    if code is None:
        return f'{CAPTURE_WHY}X4 still ran after {seconds:.0f} s{last}'
    return f'{CAPTURE_WHY}{exitwhy.reason(code, note)}, {seconds:.0f} s after its start{last}'


# X4 allowed the capture no save for 180 s of game time (native_gate_snapshot.lua's 'native saving unavailable', with the
# reason X4 gave): live 4 Dec at the Terran cadet start, in a host's capture; the next capture of the same start saved at
# second 17. Such a capture is made again with a fresh X4, up to CAPTURE_TRIES captures in all.
CAPTURE_SAVE_REFUSED = 'native saving unavailable'
CAPTURE_TRIES = 3
# The capture's rows of that wait, said in the runner's output as they come (X4's reason; and new-session's output moves
# on meanwhile, which a host's page step counts as progress).
CAPTURE_SAID = ('NATIVE_SNAPSHOT SAVE_WAIT', 'NATIVE_SNAPSHOT SAVE_REFUSED', 'NATIVE_SNAPSHOT SAVE_FAILED',
                'NATIVE_SNAPSHOT WAIT stage=save_possible', CAPTURE_SAVE_REFUSED)


def capture_snapshot(out, gamestart='custom_creative', game_dir=None, lanes=None, timeout=900,
                     runs=ROOT / '.local/runs', state_dir=ROOT / '.local/x4ls', log=print, seed=SESSION_SEED, steam_fix=False,
                     overlay=None, from_save=None, display=None, focus=True, tries=CAPTURE_TRIES, import_start=None):
    """One client starts `gamestart` with session seed `seed`, spawns the 12-ship gate fixture and saves
    save_009; copied to `out`. The save header carries the seed, so sessions from it use the same one.
    overlay: a capture overlay built elsewhere (x4ls new-session: native_gate_session_start.build_capture, with the
    per-player start hulls); its hull failures end the capture too.
    from_save (x4ls resume): the client loads this save instead of starting a new game (the overlay's capture script in its
    from-save mode: a fresh fixture and hulls in the loaded world) and the result is its save_010.
    display, focus: the capture window on that monitor, and (focus False) never with the keyboard focus or the cursor.
    A capture X4 refused to save (CAPTURE_SAVE_REFUSED) is made again, up to `tries` captures; any other outcome stands.
    import_start: (name, editor XML[, <plans> XML]) of slot 1's own custom start (customstarts.py, the host's): written into
    the capture profile's customgamestart folder (the plans, the player's own ones its stations name, as that profile's
    constructionplans.xml), and the new game is X4's own for it (autostart.lua: the editor's import of
    that file, then NewGame of `gamestart`, the card's custom_budgeted / custom_creative), as X4's editor does."""
    for attempt in range(1, tries + 1):
        outcome = capture_once(out, gamestart, game_dir, lanes, timeout, runs, state_dir, log, seed, steam_fix, overlay,
                               from_save, display, focus, import_start)
        if outcome != 'refused' or attempt == tries:
            return 'failed' if outcome == 'refused' else outcome
        log(f'X4 allowed the capture no save (capture {attempt} of {tries}): a fresh capture X4 starts')


# X4MP_HOST_SAME_X4 (host-norestart-1, 18 Dec): x4ls new-session started by a lobby whose X4 waits on the Multiplayer
# page hands its capture to that X4 instead of starting a second one: capture_once writes HANDOFF_REQUEST (the capture
# overlay, the start, the seed, the save wait) into this folder and waits for HANDOFF_DONE ({'outcome': 'saved' | 'failed'
# | 'refused' | 'declined', 'save': <the save it made>}); 'declined' (that X4 cannot take it) = the capture X4 of before.
CAPTURE_HANDOFF_ENV = 'X4LS_CAPTURE_HANDOFF'
HANDOFF_REQUEST, HANDOFF_DONE = 'capture-request.json', 'capture-done.json'


def capture_handed_off(folder, out, overlay, gamestart, seed, timeout, log, poll_s=0.5, import_start=None):
    """capture_once by the host's own X4 (CAPTURE_HANDOFF_ENV): 'saved' (the save copied to out), 'failed', 'refused',
    'timeout' or 'declined'."""
    folder.mkdir(parents=True, exist_ok=True)
    done = folder / HANDOFF_DONE
    done.unlink(missing_ok=True)
    request = {'overlay': str(overlay.resolve()), 'gamestart': gamestart, 'seed': int(seed),
               'tail': capture_save_wait_tail(), 'asked': time.time(),
               'import_start': [str(part) for part in import_start] if import_start else None}
    part = folder / (HANDOFF_REQUEST + '.part')
    part.write_text(json.dumps(request), encoding='utf-8')
    part.replace(folder / HANDOFF_REQUEST)
    log(f'capture client pid 0: the host\'s own X4 starts {gamestart}, waiting for the fixture save')
    started = time.time()
    while time.time() - started < timeout + 60:   # the X4 side has its own timeout; this one only if it went away
        if done.is_file():
            try:
                answer = json.loads(done.read_text(encoding='utf-8'))
            except (OSError, ValueError):
                time.sleep(poll_s)
                continue
            outcome = str(answer.get('outcome') or 'failed')
            if outcome == 'saved':
                out.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(answer['save'], out)
            for row in answer.get('rows') or ():
                log('capture: ' + str(row))
            log(f'{outcome}: {out if outcome == "saved" else "the host X4"}')
            return outcome
        time.sleep(poll_s)
    log('timeout: the host\'s X4 did not answer the capture')
    return 'timeout'


def capture_save_wait_tail():
    """The capture config's line of X4LS_TEST_CAPTURE_SAVE_WAIT=S (test only): X4's save refusal ends the capture after S
    game seconds instead of 180 (native_gate_snapshot_save_wait), so that a live test sees refused captures made again;
    '' without it."""
    text = os.environ.get('X4LS_TEST_CAPTURE_SAVE_WAIT', '').strip()
    if not text:
        return ''
    seconds = float(text)
    if not 0 < seconds <= 3600:
        raise SystemExit('X4LS_TEST_CAPTURE_SAVE_WAIT: game seconds, more than 0 and at most 3600')
    return f'X4LAN_CONFIG.native_gate_snapshot_save_wait = {seconds:g}\n'


def say_capture_rows(text, said, log):
    """The CAPTURE_SAID rows among the whole lines of the capture's log `text` after the first `said` lines, each logged
    as 'capture: <row>'; returns the count of whole lines now said."""
    lines = text.splitlines()
    if lines and not text.endswith('\n'):   # X4 is writing the last one
        lines.pop()
    for row in lines[said:]:
        if any(mark in row for mark in CAPTURE_SAID):
            log('capture: ' + row.split('NATIVE_SNAPSHOT ', 1)[-1].strip())
    return max(said, len(lines))


def capture_once(out, gamestart, game_dir, lanes, timeout, runs, state_dir, log, seed, steam_fix, overlay, from_save,
                 display, focus, import_start=None):
    """One capture X4 (capture_snapshot): 'saved', 'failed', 'timeout', or 'refused' (X4 allowed it no save)."""
    sys.path.insert(0, str(ROOT / 'tools/dev'))
    from native_gate_scenarios import build_capture_overlay
    out = Path(out)
    if out.exists():
        raise SystemExit(f'{out} exists')
    handoff = os.environ.get(CAPTURE_HANDOFF_ENV, '').strip()
    if handoff and overlay and not from_save:   # the host's own X4 makes it (X4MP_HOST_SAME_X4: netlobby.SameX4Capture)
        outcome = capture_handed_off(Path(handoff), out, Path(overlay), gamestart, seed, timeout, log,
                                     import_start=import_start)
        if outcome != 'declined':
            return outcome
        log('the host\'s X4 did not take the capture: a capture X4 of its own makes it')
    clear_stale(state_dir, log)   # an ended session's record goes; a running one refuses (STILL_RUNNING)
    if x4_running() and not os.environ.get('X4LS_BESIDE'):   # X4LS_BESIDE=1: another local session's clients are running (their own
        raise SystemExit('X4 is running; close it first')    # profiles, lanes, port and state directory)
    install = game.install_of(game_dir)   # first: X4 from GOG needs no Steam
    ok, message = steam.status()
    if not ok and not steam_fix:
        raise SystemExit(message)
    game.verify_exe(install)
    lanes = Path(lanes) if lanes else game.lanes_root(install)
    run_dir = Path(runs) / time.strftime('snapshot-%Y%m%d-%H%M%S')
    overlay = Path(overlay) if overlay else build_capture_overlay(gamestart, None, run_dir / 'overlay')
    run_dir.mkdir(parents=True, exist_ok=True)
    o = Options(clients=1, overlay=overlay, state=Path(state_dir))
    view, proc, log_name = lanes / 'capture', None, 'x4ls-capture.log'
    try:
        game.clear_view_path(view, log)   # an ended capture's view no record names (killed, its record deleted by hand)
    except SystemExit:
        # On Wine/CrossOver, a running lobby X4 in c1 shares hard-linked DLL inodes with a leftover
        # capture view, causing WinError 5 on unlink even though no X4 runs from capture itself; use a sibling lane.
        if (os.path.lexists(view) and not game.is_link_or_reparse(view) and view.is_dir()
                and (view / game.MARKER).is_file() and not game.view_holders(view)):
            alt = lanes / f'capture-{os.getpid()}'
            n = 1
            while os.path.lexists(alt):
                n += 1
                alt = lanes / f'capture-{os.getpid()}-{n}'
            log(f'{view}: leftover capture view is locked (likely Wine hard-link share); using {alt} instead')
            view = alt
        else:
            raise
    state = {'run': str(run_dir), 'views': [], 'pids': [], 'relay_pid': None, 'launcher': os.getpid()}   # live while it runs
    save_state(o, state)
    try:
        leave = () if from_save else dlcs.left_out(game.installed_dlcs(install))   # the packs the host turned off (dlcs.py)
        if leave:
            log(f'capture: this new game is made without {game.dlc_names(leave)}')
        game.create_view(install, view, leave_out=leave, log=log)
        state['views'].append(str(view))
        save_state(o, state)
        wait = capture_save_wait_tail()
        if from_save:
            extension.compose(overlay, view / 'extensions', 1, 0, '0' * 32, 1,
                              extra={'ui/x4ls_autoload.lua': Path(__file__).with_name('autoload.lua')},
                              config_tail='X4LAN_CONFIG.x4ls_autoload = true\n' + wait)
        else:
            extension.compose(overlay, view / 'extensions', 1, 0, '0' * 32, 1,
                              extra={'ui/x4ls_autostart.lua': Path(__file__).with_name('autostart.lua')},
                              config_tail=f'X4LAN_CONFIG.x4ls_autostart = "{gamestart}"\n' + wait
                              + (f'X4LAN_CONFIG.x4ls_autostart_import = "{import_start[0]}"\n' if import_start else ''))
        profile.prepare(profile.CAPTURE_PROFILE, [*game.dlc_ids(view), extension.EXTENSION_ID], o.width, o.height,
                        snapshot=from_save, game=view, disabled=leave)
        if import_start and not from_save:   # slot 1's own custom start: the editor's file in the capture profile
            folder = profile.profile_dir(profile.CAPTURE_PROFILE) / 'customgamestart'
            folder.mkdir(parents=True, exist_ok=True)
            (folder / f'{import_start[0]}.xml').write_text(import_start[1], encoding='utf-8')
            if len(import_start) > 2:   # X4 reads it at its start, before the import
                (folder.parent / profile.STATION_PLANS).write_text(import_start[2], encoding='utf-8')
            log(f'capture: slot 1 starts as its own custom start ({import_start[0]}.xml, imported by X4\'s editor)')
        if steam_fix:
            steam.fix(Path(state_dir) / 'steam-fix.json')
        args = client_command(view, profile.CAPTURE_PROFILE, 1, seed)[:-1] + [log_name]
        release_beside(set(), log)   # beside other sessions' clients: one of them may hold X4's instance mutex right now
        head_shake_view(view, 1, log)
        from . import steamwhy   # it reads modules that read this one
        steam_now = steamwhy.facts()
        if steam_now is not None:
            log(f'capture: before X4 starts: {steamwhy.row(steam_now)}')
        proc = subprocess.Popen(args, cwd=view, env=steam.client_environment(), startupinfo=None if focus else no_activate_startup())
        state['pids'].append(proc.pid)
        save_state(o, state)
        fardrive.check(view, proc, log)
        log(f'capture client pid {proc.pid}: ' + (f'loading {Path(from_save).name}' if from_save else f'starting {gamestart}') +
            ', waiting for the fixture save')
        started, outcome, said, stands = time.time(), 'timeout', 0, None
        background, mutex_freed = bool(os.environ.get('X4LS_BACKGROUND')), False
        while time.time() - started < timeout:
            for _ in range(20):   # 2 s; the window kept on its monitor and without the focus meanwhile
                time.sleep(0.1)
                try:
                    if display:
                        tile([proc.pid], o.width, o.height, 2, display)
                    if not focus:
                        yield_focus({proc.pid})
                    if background:   # netprep: behind every window, so that it covers nothing the player looks at
                        sink_windows({proc.pid})
                except Exception:   # the window went away between two calls
                    pass
            if background and not mutex_freed:   # the player may start an X4 meanwhile (X4 lets one hold the mutex)
                try:
                    mutex_freed = instance.release_instance_mutex(proc.pid) > 0
                except OSError:
                    pass
            path = profile.profile_dir(profile.CAPTURE_PROFILE) / log_name
            text = path.read_text(encoding='utf-8', errors='replace') if path.is_file() else ''
            said = say_capture_rows(text, said, log)
            if 'NATIVE_SNAPSHOT SAVED' in text:
                time.sleep(5)  # let X4 finish writing the file
                outcome = 'saved'
                break
            box = None if stands else steamwhy.tried(steamwhy.box, proc.pid)
            if box:   # X4 stands at its own startup box (a player's did for 107 s, 28 Dec): menuwait.MenuWait.look's words
                seen = steamwhy.facts()
                left, note, _again = steamwhy.words(box, seen)
                stands = f'{left}: {note}'
                log(f'capture: X4 stands at its own box "{steamwhy.BOX}": {steamwhy.one_line(box)} | {steamwhy.row(seen)}')
            if capture_failed(text) or proc.poll() is not None or stands and stands.startswith(steamwhy.LEFT):
                outcome = 'refused' if CAPTURE_SAVE_REFUSED in text else 'failed'
                break
        if outcome != 'saved':
            text = path.read_text(encoding='utf-8', errors='replace') if path.is_file() else ''   # with what X4 wrote at its very end
            log(CAPTURE_WHY + stands if stands else
                capture_why(text, proc.poll(), exitwhy.note_text(path.with_name('x4lan-crash.txt')), time.time() - started))
        if outcome == 'saved':
            out.parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(profile.profile_dir(profile.CAPTURE_PROFILE) / 'save' /
                            ('save_010.xml.gz' if from_save else profile.SNAPSHOT_SLOT), out)
    finally:
        if proc and proc.poll() is None:
            kill(proc.pid)
            try:
                proc.wait(timeout=60)   # gone before another capture (capture_snapshot's next) looks for a running X4
            except subprocess.TimeoutExpired:
                pass
        time.sleep(2)
        profile.collect(profile.CAPTURE_PROFILE, log_name, run_dir / 'client1')
        for v in state['views']:
            try:
                game.remove_view(v)
            except OSError as error:
                log(f'{v}: capture view kept for later cleanup ({error})')
        (Path(state_dir) / 'session.json').unlink(missing_ok=True)
        if steam_fix and (Path(state_dir) / 'steam-fix.json').exists():
            steam.restore(Path(state_dir) / 'steam-fix.json')
    log(f'{outcome}: {out if outcome == "saved" else run_dir}')
    return outcome


def progress(run_dir, tick_hz, since):
    """'tick N (game Xs, Y.YYx real time)' from the relay log, plus the first desync if any."""
    try:
        lines = (run_dir / 'relay.log').read_text(encoding='utf-8', errors='replace').splitlines()
    except OSError:
        return None
    ticks = [l for l in lines if l.startswith('NATIVE_GATE tick=')]
    if not ticks:
        return None
    tick = int(re.match(r'NATIVE_GATE tick=(-?\d+)', ticks[-1]).group(1))
    game_s, real_s = tick / tick_hz, time.time() - since
    desync = re.search(r'first_mismatch=(\d+) mismatches=(\d+)', ticks[-1])
    now = ''
    if desync:   # (11 Dec) a step that differed and matched again is no lasting desync: say whether they differ now
        try:
            status = json.loads((run_dir / 'desync-status.json').read_text(encoding='utf-8'))
            now = '; they differ now' if status.get('diverged_now') else '; equal now'
        except (OSError, ValueError, AttributeError):
            now = ''
    return (f'tick {tick} (game {game_s / 60:.1f} min, {game_s / max(real_s, 1):.2f}x real time)'
            + (f', {desync.group(2)} tick(s) differed since tick {desync.group(1)}{now}' if desync else ', in sync'))


class LogTail:
    """The complete lines a growing log gained since the last call (a play session's logs reach gigabytes)."""
    def __init__(self, path):
        self.path, self.offset, self.rest = Path(path), 0, b''

    def lines(self):
        try:
            with self.path.open('rb') as f:
                f.seek(self.offset)
                data = f.read(1 << 24)
        except OSError:
            return []
        self.offset += len(data)
        *full, self.rest = (self.rest + data).split(b'\n')
        return [line.decode('utf-8', 'replace').rstrip('\r') for line in full]


def window_move(o, age, tiled):
    """monitor_play's window placement at `age` seconds after the start: 'display' (on a chosen monitor the windows are
    moved as soon as they exist, X4 opens them on the primary one, and once more after the main windows are up), 'grid'
    (without one, once after 20 s onto the grid at the virtual screen's corner: test windows) or None. Never for a
    player's own X4 (Options.own_window): until 4 Dec its window was moved to the primary display's corner 20 s after
    its start, wherever the player's own settings had put it (another display, fullscreen, borderless)."""
    if o.display and not o.borderless and age < 45:
        return 'display'
    if not tiled and not o.borderless and not o.own_window and age > 20:
        return 'grid'
    return None


class Alive:
    """NGALIVE|5|<token>|<slot>|1 to the relay every `every` seconds for each client k (slots: {k: slot}) while live(k) and
    its crash note (notes: {k: path}) names no crash since the start: from a thread of its own and a socket of its own,
    so the word goes on while X4's main thread (which answers the relay's pings) hangs in a long step, a save or a cold
    read, and stops when X4 exits, its gate stops or it crashes. The relay (native_gate_adaptive.ALIVE_QUIET_S) then
    tells busy from gone; a relay of an older release ignores the datagram."""

    def __init__(self, host, port, token, slots, live, notes=None, every=ALIVE_EVERY_S, extensions=None):
        self.address, self.token, self.slots, self.live, self.every = (host, int(port)), token, dict(slots), live, every
        self.notes, self.read_to, self.crashed, self.sent, self.said_gone = dict(notes or {}), {}, set(), 0, set()
        self.extensions = dict(extensions or {})
        self.exts_sent = {}   # k -> (spec, send_count)
        for k, path in self.notes.items():   # a note's older lines (an earlier game of this profile) say nothing of this one
            try:
                self.read_to[k] = Path(path).stat().st_size
            except OSError:
                self.read_to[k] = 0
        import threading
        self.done = threading.Event()
        self.thread = threading.Thread(target=self.run, name='x4ls-alive', daemon=True)
        self.sock = None

    def set_extensions(self, k, spec):
        """Update the loaded extension list for client `k` (from X4's LOADED_EXTENSIONS row) and re-send to the relay."""
        spec = str(spec or '').strip()
        if spec and self.extensions.get(k) != spec:
            self.extensions[k] = spec
            self.exts_sent.pop(k, None)

    def start(self):
        self.sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
        self.thread.start()
        return self

    def stop(self):
        self.done.set()
        if self.thread.is_alive():
            self.thread.join(timeout=2 * self.every)
        if self.sock is not None:
            self.sock.close()

    def note_crash(self, k):
        """True once k's crash note has a last-chance CRASH line written after the start."""
        path = self.notes.get(k)
        if k in self.crashed or path is None:
            return k in self.crashed
        try:
            with open(path, 'rb') as f:
                f.seek(self.read_to.get(k, 0))
                text = f.read()
        except OSError:
            return False
        cut = text.rfind(b'\n') + 1   # whole lines only: the rest is read again next time
        self.read_to[k] = self.read_to.get(k, 0) + cut
        if CRASH_ROW.search(text[:cut]):
            self.crashed.add(k)
        return k in self.crashed

    def beat(self):
        for k, slot in self.slots.items():
            try:
                if not self.live(k) or self.note_crash(k):
                    continue
                self.sock.sendto(f'NGALIVE|5|{self.token}|{slot}|1'.encode('ascii'), self.address)
                self.sent += 1
                spec = self.extensions.get(k)
                if spec:
                    prev_spec, count = self.exts_sent.get(k, ('', 0))
                    if prev_spec != spec or count < 3:
                        packet = f'NGEXTS|5|{self.token}|{slot}|{spec}'.encode('ascii', 'ignore')[:1400]
                        self.sock.sendto(packet, self.address)
                        self.exts_sent[k] = (spec, (count + 1) if prev_spec == spec else 1)
            except Exception:   # noqa: BLE001 - a word not said is a beat missed, never the session's end
                pass

    def gone(self, k, times=3, pause=0.05):
        """NGALIVE|5|<token>|<slot>|0 (`times` datagrams: UDP may lose one): client k's X4 exited without its gate's stop
        row and without its session's end (End task, taskkill, a crash, a quit hung until someone ended it), so its gate
        sent no NGLEAVE; the relay drops the slot at once (the host: HOST_LEFT at once) instead of after its stall bound.
        Said once per client; False when nothing was sent (no such slot, said before, no socket)."""
        slot = self.slots.get(k)
        if slot is None or self.sock is None or k in self.said_gone:
            return False
        self.said_gone.add(k)
        for i in range(times):
            try:
                self.sock.sendto(f'NGALIVE|5|{self.token}|{slot}|0'.encode('ascii'), self.address)
            except Exception:   # noqa: BLE001 - a word not said leaves the stall bound, never the session's end
                pass
            if i+1 < times:
                self.done.wait(pause)
        return True

    def run(self):
        while not self.done.is_set():
            self.beat()
            self.done.wait(self.every)


BUSY_TICK = re.compile(r' tick=(\d+) ')


def hang_evidence(run_dir, clients, slot, tick, mode, log, take=None):
    """X4LS_HANG_STACKS (a test option; hangstacks.py): the relay says client `slot` is BUSY (stalled 15 s while its X4
    lives). From a thread of its own: its crash note as it is now (the gate's STEP_HANG lines live there, and the next game
    in that profile writes over it) to RUN/client<slot>/x4lan-crash-busy-<tick>.txt, then every thread's stack of its X4
    (and with mode 'dump' a minidump) to hang-stacks-<tick>.txt / hang-<tick>.dmp beside it. Read-only for X4; any failure
    is logged, never the session's end. Returns the thread (None: no such client)."""
    import threading
    found = [(profile_id, proc) for k, profile_id, proc in clients if k == slot]
    if not found:
        return None
    profile_id, proc = found[0]
    folder = Path(run_dir) / f'client{slot}'

    def work():
        try:
            folder.mkdir(parents=True, exist_ok=True)
            note = profile.profile_dir(profile_id) / 'x4lan-crash.txt'
            if note.is_file():
                shutil.copy2(note, folder / f'x4lan-crash-busy-{tick}.txt')
            out = folder / f'hang-stacks-{tick}.txt'
            (take or hangstacks.take)(proc.pid, out=str(out), dump=str(folder / f'hang-{tick}.dmp') if mode == 'dump' else None,
                                      note=f'slot={slot} tick={tick} profile={profile_id}')
            log(f'client {slot}: busy at tick {tick}: the stacks of its threads in {out}')
        except Exception as e:   # noqa: BLE001 - evidence not taken is a line, never the session's end
            log(f'client {slot}: busy at tick {tick}: stacks not taken ({e})')

    thread = threading.Thread(target=work, name=f'hang-stacks-{slot}', daemon=True)
    thread.start()
    return thread


def end_when_closed(closings, k, proc, note, x4log, is_stopped, log):
    """One look at client k's X4 `proc`, whose game has begun: closed by its player and standing still, it is ended with its
    threads' stacks in its crash note (closehang.py). closings: {k: its closehang.Closing}, None where there is none. x4log: the
    log X4 writes."""
    try:
        if k not in closings:
            closings[k] = closehang.watch(proc.pid, note, x4log)
        waited = closings[k].look(is_stopped) if closings[k] is not None else None
        if waited is not None:
            closings[k] = None
            closehang.end(k, proc.pid, note, waited, lambda pid: kill(pid, log=log), log)
    except Exception as error:   # noqa: BLE001 - a look that fails never ends the session, and there is no other one
        closings[k] = None
        log(f'client {k}: whether X4 ends when it is closed is no longer looked at: {type(error).__name__}: {error}')


def alive_for(o, clients, stopped, ended, exited, environ=None):
    """The Alive of monitor_play's clients for o.alive_to, started, or None (none set, or X4LS_ALIVE=0: a test rig's
    client of an older launcher)."""
    to = getattr(o, 'alive_to', None)
    if not to or (environ if environ is not None else os.environ).get('X4LS_ALIVE', '1') == '0':
        return None
    host, port, token, slots = to
    procs = {k: proc for k, _, proc in clients}
    notes = {k: profile.profile_dir(profile_id) / 'x4lan-crash.txt' for k, profile_id, _ in clients}
    initial_exts = {}
    try:
        from . import mods as modtools
        if getattr(o, 'lanes', None):
            for k, _, _ in clients:
                specs = modtools.view_extension_specs(Path(o.lanes) / f'client{k}' / 'game')
                if specs:
                    initial_exts[k] = ','.join(specs)
    except Exception:   # noqa: BLE001 - extension audit never blocks Alive
        pass
    return Alive(host, port, token, {k: s for k, s in slots.items() if k in procs},
                 lambda k: procs[k].poll() is None and k not in stopped and k not in ended and k not in exited,
                 notes, extensions=initial_exts).start()


MONITOR_POLL_S = 2.0          # low-CPU log poll interval during normal play
MONITOR_RESYNC_POLL_S = 0.1   # fast poll while a resync is saving/ending/restarting (cuts end_session_ms 2.04s -> ~0.1s)
# Between X4's STOP row and its SESSION_ENDED row the probe saves the game (a lost connection, a host who left). A look
# that fell between the two took the client for one without a page and closed its X4, once in the middle of that save (5 of
# 266 stops in our test games to 28 Dec). So long, in seconds, the page's row is waited for behind a stop.
PAGE_WAIT_S = 120.0


def monitor_poll_interval(rejoin_watch):
    """Sleep duration between monitor_play ticks: 100 ms during an active resync transition, 2 s otherwise."""
    if rejoin_watch is None:
        return MONITOR_POLL_S
    if getattr(rejoin_watch, 'phase', '') in ('saving', 'ending', 'restart'):
        return MONITOR_RESYNC_POLL_S
    if getattr(rejoin_watch, 'role', '') == 'join' and getattr(rejoin_watch, 'seen_word', None) == '1':
        return MONITOR_RESYNC_POLL_S
    return MONITOR_POLL_S


class Rows:
    """errors.log and desyncs.log of a played session. A full disk, or a drive that is gone, costs rows, never the game."""
    def __init__(self, path):
        self.file = path.open('a', encoding='utf-8')

    def __enter__(self):
        return self

    def __exit__(self, *_):
        try:
            self.file.close()
        except OSError:
            pass

    def write(self, text):
        try:
            self.file.write(text)
            self.file.flush()
        except OSError:   # what could not be written stays in the file's buffer: the next row tries it again
            pass


def local_webmap(o, clients, log):
    from contextlib import nullcontext
    if os.environ.get('X4LS_WEBMAP') == '1':
        try:
            from . import progress
            from ..webmap.playing import offer
            slots = o.alive_to[3] if o.alive_to else {k: k for k, _, _ in clients}
            return offer(o.snapshot, slots, log, progress, overlay=o.overlay)
        except (ImportError, OSError) as exc:
            log(f'Local map unavailable ({exc})')
    return nullcontext()


def monitor_play(o, run_dir, relay, clients, log, from_end=False, log_from=None):
    """x4ls play: nothing a client logs ends the session. Every row a test session fails on goes to errors.log (the
    console shows the first of each kind per client), the relay's DESYNC/RESYNC/CLOCK_SPLIT/STALL/DROP notices go to
    desyncs.log and the console only (the clients never see them). A client whose gate stops or whose X4 exits is logged;
    the relay drops it after --stall-drop-ms and the others play on. The session is over when every client stopped or
    exited; the launcher then waits until the X4 windows are closed (or Ctrl+C, or --timeout seconds when given).
    A client whose session ended (SESSION_ENDED: a probe error, any gate stop, the page's Leave) is paused on its ended
    page; with o.ended_waits --close-when-over leaves it open until its player chooses there (Quit X4, or Back to the
    Multiplayer page: the result's to_page)."""
    from .rejoin import own_row
    started, tiled, reported = time.time(), False, time.time()
    tick_hz, armed_at = o.tick_hz or overlay_tick_hz(o.overlay), None
    tails = {k: LogTail(profile.profile_dir(profile_id) / f'x4ls-c{k}.log') for k, profile_id, _ in clients}
    relay_tail = LogTail(run_dir / 'relay.log')
    if from_end:   # the next game of a resync in place (inplace.py): the earlier game's rows are read already
        for tail in [*tails.values(), relay_tail]:
            try:
                tail.offset = tail.path.stat().st_size
            except OSError:
                pass
    for k, offset in (log_from or {}).items():   # a lobby X4 kept from the last round (netlobby.hand_over): its new rows
        if k in tails:
            tails[k].offset = int(offset)
    counts, seen, stopped, exited, over, armed = {}, set(), {}, {}, False, set()
    refused_why = {}   # the probe's refusal text per client (netlobby.note_ids_refused reads it)
    exit_why = {}   # who ended each exited X4 and why (exitwhy.reason: its exit code and its crash note)
    crash_notes = {k: profile.profile_dir(profile_id) / 'x4lan-crash.txt' for k, profile_id, _ in clients}
    ended, to_page = {}, set()   # the probe's session end per client (its cause), and who asked for the Multiplayer page
    stopped_at, page_said = {}, False   # when each gate's STOP row was read (PAGE_WAIT_S), and the ended page's line is out
    # Periodic saves (the overlay's native_gate_save_every): each client's saves go from its profile to RUN/saves.
    save_folders = {k: profile.profile_dir(profile_id) / 'save' for k, profile_id, _ in clients}
    keeper = periodic.Collector(run_dir / 'saves', o.keep_saves, tick_hz or 30, log, context=periodic.overlay_context(o.overlay),
                                saved_game=getattr(o, 'saved_game', None))
    keeper.notice = getattr(o, 'save_notice', None)   # a save the disk did not take: one line in this player's chat
    chat = chatlog.ChatLog(run_dir)   # RUN/chat.log: the players' chat as the clients applied it
    # The host left a netplay game (the relay's HOST_LEFT): this PC's relay serves the others while they save, so the
    # host's launcher waits for it after its own X4 closed (o.host_left_s, and 15 s more), until the relay is done.
    host_left = {'at': None, 'over': False, 'said': False}
    load_perf = {'monitor_t0': time.monotonic(), 'read_t0': None, 'build_t0': None, 'tick0_at': None, 'tick1_done': False,
                 'hotjoin': {}}
    load_first_re = re.compile(r"Loading saved game '[^']*', first pass")
    load_second_re = re.compile(r"Loading saved game '[^']*', second pass")
    gate_tick_re = re.compile(r'NATIVE_GATE (?:WORLD_HASH|TICK|[A-Z_]+) .*?\btick=(\d+)')
    hj_catchup_re = re.compile(r'NATIVE_GATE JOIN slot=(\d+) catching_up first_report=(\d+)')
    hj_handover_re = re.compile(r'NATIVE_GATE JOIN slot=(\d+) handover tick=(\d+) .*?\bjoiner_rate=([0-9.]+) expected_pause_s=([0-9.]+)')
    hj_joined_re = re.compile(r'NATIVE_GATE JOIN slot=(\d+) joined(?: tick=(\d+) catch_up_s=([0-9.]+))?')

    def note_load_tick(tick_val):
        now_m = time.monotonic()
        if tick_val == 0 and load_perf['tick0_at'] is None:
            load_perf['tick0_at'] = now_m
            if load_perf['build_t0'] is not None:
                perflog.record('load', 'build_pass', (now_m - load_perf['build_t0']) * 1000.0)
            base_t0 = load_perf['read_t0'] if load_perf['read_t0'] is not None else load_perf['monitor_t0']
            perflog.record('load', 'load_to_tick0', (now_m - base_t0) * 1000.0)
        elif tick_val >= 1 and not load_perf['tick1_done']:
            load_perf['tick1_done'] = True
            if load_perf['tick0_at'] is not None:
                perflog.record('load', 'tick0_to_tick1', (now_m - load_perf['tick0_at']) * 1000.0)
            base_t0 = load_perf['read_t0'] if load_perf['read_t0'] is not None else load_perf['monitor_t0']
            perflog.record('load', 'total_to_playable', (now_m - base_t0) * 1000.0)

    def note_relay_perf(line):
        if 'NATIVE_GATE JOIN slot=' not in line:
            return
        now_m = time.monotonic()
        m = hj_catchup_re.search(line)
        if m:
            load_perf['hotjoin'][int(m.group(1))] = {'first_report': int(m.group(2)), 't0': now_m}
            return
        m = hj_handover_re.search(line)
        if m:
            entry = load_perf['hotjoin'].setdefault(int(m.group(1)), {})
            entry.update(handover_tick=int(m.group(2)), tps=float(m.group(3)),
                         expected_pause_ms=float(m.group(4)) * 1000.0, handover_at=now_m)
            return
        m = hj_joined_re.search(line)
        if m:
            slot_n = int(m.group(1))
            entry = load_perf['hotjoin'].pop(slot_n, {})
            h_tick = int(m.group(2)) if m.group(2) else entry.get('handover_tick')
            catch_ms = float(m.group(3)) * 1000.0 if m.group(3) else (
                (now_m - entry['t0']) * 1000.0 if 't0' in entry else 0.0)
            ticks_n = (h_tick - entry['first_report']) if (h_tick is not None and 'first_report' in entry) else None
            tps_val = entry.get('tps')
            if tps_val is None and ticks_n is not None and catch_ms > 0:
                tps_val = round(ticks_n / (catch_ms / 1000.0), 2)
            pause_ms = ((now_m - entry['handover_at']) * 1000.0 if 'handover_at' in entry
                        else entry.get('expected_pause_ms', 0.0))
            meta = {'slot': slot_n, 'pause_ms': round(max(0.0, pause_ms), 1)}
            if ticks_n is not None and ticks_n >= 0:
                meta['ticks'] = ticks_n
            if tps_val is not None:
                meta['tps'] = round(float(tps_val), 2)
            perflog.record('hotjoin', 'hotjoin_catchup', catch_ms, **meta)

    def serving_the_others():
        if not (o.host_left_s and host_left['at'] and not host_left['over'] and relay is not None and relay.poll() is None):
            return False
        if time.time() - host_left['at'] > o.host_left_s + 15:
            return False
        if not host_left['said']:
            host_left['said'] = True
            log(f"the host left: this PC's relay serves the other players while they save the game "
                f"(at most {o.host_left_s:g} s)")
        return True

    def first_desync():
        try:
            return json.loads((run_dir / 'desync-status.json').read_text(encoding='utf-8')).get('first_mismatch')
        except (OSError, ValueError):
            return None

    def count(kind):
        counts[kind] = counts.get(kind, 0) + 1

    def scan(k, line):
        """The probe's session end and its page's choice in a client's row (rejoin.own_row)."""
        end = SESSION_ENDED.search(line)
        if end and k not in ended:
            ended[k] = end.group(1)
            if k not in stopped:
                stopped[k] = int(end.group(2)) if end.group(1) == 'stop' else end.group(1)
            log(f'client {k}: the session ended for it ({end.group(1)}' + (f', reason {end.group(2)}' if end.group(1) == 'stop' else '')
                + '): its game is paused on the ended page')
        leave = SESSION_LEAVE.search(line)
        if leave:
            if leave.group(1) == 'page':
                to_page.add(k)
            log(f'client {k}: its player chose ' + ('Back to the Multiplayer page' if leave.group(1) == 'page' else 'Quit X4'))

    def result(ended_text):
        try:
            status = json.loads((run_dir / 'desync-status.json').read_text(encoding='utf-8'))
        except (OSError, ValueError):
            status = {}
        keeper.poll(status.get('first_mismatch'))
        for k, _, _ in clients:   # rows written just before an exit (the page's choice, then X4 quits)
            for line in tails[k].lines():
                scan(k, own_row(line))
                chat.line(k, line)
        keeper.poll(status.get('first_mismatch'))   # saves those rows announced
        keeper.finish()                             # raw saves still being gzipped
        return {'outcome': 'played', 'ended': ended_text, 'seconds': round(time.time() - started), 'tick': status.get('tick'),
                'session_ended': {f'client{k}': cause for k, cause in sorted(ended.items())}, 'to_page': bool(to_page),
                'saves': keeper.summary(),
                'first_desync': status.get('first_mismatch'), 'desync_ticks': status.get('mismatches'),
                'clock_splits': status.get('clock_splits'), 'errors': counts.get('error', 0), 'drops': counts.get('drop', 0),
                'stopped': {f'client{k}': reason for k, reason in sorted(stopped.items())},
                'refused_why': {f'client{k}': why for k, why in sorted(refused_why.items())},
                'exited': {f'client{k}': code for k, code in sorted(exited.items())},
                'exit_why': {f'client{k}': why for k, why in sorted(exit_why.items())},
                'errors_log': str(run_dir / 'errors.log'), 'desyncs_log': str(run_dir / 'desyncs.log'),
                'chat_lines': chat.lines, 'chat_log': str(chat.path)}

    alive = alive_for(o, clients, stopped, ended, exited)   # busy is not gone: this PC's X4 lives (the relay waits for it)
    asker = relayask.asker_for(o, lambda k: k not in stopped and k not in ended and k not in exited, log)
    hang_mode, hang_taken = hangstacks.option(), set()   # X4LS_HANG_STACKS: a BUSY client's stacks (hang_evidence)
    closings = {}   # an X4 its player has closed ends, whatever stands still in it (closehang.py)
    with (Rows(run_dir / 'errors.log') as errors, Rows(run_dir / 'desyncs.log') as desyncs,
          local_webmap(o, clients, log) as map_line):
        try:
            while True:
                time.sleep(monitor_poll_interval(o.rejoin))
                stamp = time.strftime('%H:%M:%S')
                for line in relay_tail.lines():
                    if armed_at is None and line.startswith('NATIVE_GATE tick=0 '):
                        armed_at = time.time()
                        note_load_tick(0)
                        if o.focus and not o.never_focus and clients:   # a person's session: its window in front
                            try:
                                if bring_to_front(min(clients, key=lambda c: c[0])[2].pid):
                                    log('client window brought to the front for play')
                            except Exception:   # noqa: BLE001 - a window that went away
                                pass
                    elif not load_perf['tick1_done'] and line.startswith('NATIVE_GATE tick=1 '):
                        note_load_tick(1)
                    note_relay_perf(line)
                    if o.relay_hook:
                        o.relay_hook(line)
                    if line.startswith('NATIVE_GATE HOST_LEFT ') and host_left['at'] is None:
                        host_left['at'] = time.time()
                    elif line.startswith('NATIVE_GATE HOST_LEFT_END ') or RELAY_FAILED.match(line):
                        host_left['over'] = True
                    if line.startswith(RELAY_TIMING_SLOW[0]) and line.endswith(RELAY_TIMING_SLOW[1]):
                        log(f'relay: {line}')   # the relay's own rounds or delays held steps (native_gate_relay.RelayTiming)
                    refused = SEND_REFUSED_END.match(line)
                    if refused:   # native_gate_relay.SendGuard: a burst of sends the operating system refused, over
                        log(f'the network refused {refused.group(2)} packet(s) to player {refused.group(1)}; the game continued')
                    notice = PLAY_NOTICE.match(line)
                    if notice:
                        desyncs.write(f'{stamp} {line}\n')
                        count(notice.group(1).lower())
                        log(f'relay: {line}')
                        busy = BUSY_NOTICE.search(line) if notice.group(1) == 'BUSY' else None
                        if busy:
                            log(f'waiting for player {busy.group(1)}: '
                                + ('nothing is heard of its PC (its connection is gone, or the PC); ' if BUSY_SILENT in line else
                                   'its game runs, but nothing we send reaches it (its connection works in one direction only; '
                                   'its game tries new ways by itself); ' if BUSY_DEAF in line else
                                   'its game is busy (its X4 runs, a step takes long); ')
                                + f'the game goes on when it is back, and without it only after {busy.group(2)} s')
                            stall = BUSY_TICK.search(line)
                            if hang_mode and BUSY_SILENT not in line and BUSY_DEAF not in line and (int(busy.group(1)), stall and stall.group(1)) not in hang_taken:
                                hang_taken.add((int(busy.group(1)), stall and stall.group(1)))
                                hang_evidence(run_dir, clients, int(busy.group(1)), stall.group(1) if stall else 'x', hang_mode, log)
                if armed_at and time.time() - reported >= 60:
                    reported = time.time()
                    line = progress(run_dir, tick_hz, armed_at)
                    if line:
                        log(line + (f", {counts['error']} error row(s) in errors.log" if counts.get('error') else ''))
                if not o.focus and not o.background and (o.never_focus or (armed_at is None and time.time() - started < 120)):
                    yield_focus({proc.pid for _, _, proc in clients})
                move = window_move(o, time.time() - started, tiled)
                if move == 'display':
                    tile([proc.pid for _, _, proc in clients], o.width, o.height, 2, o.display, o.tile_skip)
                elif move == 'grid':
                    tiled = tile([proc.pid for _, _, proc in clients], o.width, o.height, 2, o.display, o.tile_skip) == len(clients)
                for k, _, proc in clients:
                    for line in tails[k].lines():
                        if '[X4LAN] WEBMAP_PAYLOAD ' in line:   # for the map alone, also when there is none: never into errors.log
                            if map_line:
                                map_line(k, line)
                            continue
                        if o.load_guard is not None:
                            o.load_guard.line(line)
                        if 'Loading saved game' in line:
                            now_m = time.monotonic()
                            if load_perf['read_t0'] is None and load_first_re.search(line):
                                load_perf['read_t0'] = now_m
                            elif load_perf['build_t0'] is None and load_second_re.search(line):
                                load_perf['build_t0'] = now_m
                                if load_perf['read_t0'] is not None:
                                    perflog.record('load', 'read_pass', (now_m - load_perf['read_t0']) * 1000.0)
                        if not load_perf['tick1_done'] and 'tick=' in line and 'NATIVE_GATE' in line:
                            gt = gate_tick_re.search(line)
                            if gt:
                                note_load_tick(int(gt.group(1)))
                        if armed_at is None and 'NATIVE_GATE WORLD_HASH tick=' in line:
                            armed_at = time.time()
                        keeper.line(k, line, save_folders[k])
                        chat.line(k, line)
                        row = own_row(line)   # what ends a session, and who takes part in it, is a row of ours alone
                        if alive is not None and 'LOADED_EXTENSIONS ' in row:
                            loaded_m = LOADED_EXTENSIONS_ROW.search(row)
                            if loaded_m and loaded_m.group(2).strip():
                                alive.set_extensions(k, loaded_m.group(2).strip())
                        if o.client_hook:
                            try:
                                o.client_hook(k, line)
                            except Exception as error:   # noqa: BLE001 - a watcher's failure never ends the session
                                log(f'client {k}: the line watcher failed: {type(error).__name__}: {error}')
                        if FAIL.search(line):
                            errors.write(f'{stamp} client{k} {line}\n')
                            count('error')
                            kind = KIND.search(line)
                            kind = (kind.group(1) or kind.group(2)) if kind else 'row'
                            if (k, kind) not in seen:
                                seen.add((k, kind))
                                log(f'client {k}: {kind} (logged, the session runs on; every row in errors.log)')
                        if 'NATIVE_GATE ARMED' in row:
                            armed.add(k)
                        refused = PROBE_REFUSED.search(row)
                        # the runtime IDs are asked after the gate's ARMED row, right before the load (24 Dec): no game either
                        if refused and k not in stopped and (k not in armed or IDS_REFUSED in refused.group(1)):
                            stopped[k] = 'refused'
                            refused_why[k] = refused.group(1).strip()[:240]
                            log(f'client {k}: the probe refused the overlay before its game loaded, so it cannot play: '
                                f'{refused.group(1).strip()[:240]}')
                            if o.refused_ends and IDS_REFUSED in refused_why[k]:
                                log(f'client {k}: the other players wait for it at the load')   # (netlobby.start_over)
                            elif alive is not None and alive.gone(k):
                                # gate never armed so no NGLEAVE will be sent: tell the relay immediately so peers do not wait 200 s on load
                                log(f'client {k}: told the relay it refused before arming: the other players will not wait for the load timeout')
                        stop = STOP_ANY.search(row)
                        if stop and k not in stopped:
                            stopped[k] = int(stop.group(1))
                            stopped_at[k] = time.monotonic()
                            if stopped[k] != 1:
                                log(f'client {k}: its gate stopped (reason {stopped[k]}): the relay drops it after its stall '
                                    f'bound and the others play on')
                        relayask.tell(asker, k, row, log)
                        scan(k, row)
                        if alive is not None and k in ended and k not in armed and not isinstance(stopped.get(k), int) and alive.gone(k):
                            # probe ended the session before arming (e.g. tick-0 pin error): no NGLEAVE will arrive
                            log(f'client {k}: told the relay its session ended before arming ({ended[k]}): '
                                f'the other players will not wait for the load timeout')
                    if (k in armed or armed_at) and proc.poll() is None:
                        end_when_closed(closings, k, proc, crash_notes[k], tails[k].path, k in stopped or k in ended, log)
                    if proc.poll() is not None and k not in exited:
                        exited[k] = proc.returncode
                        exit_why[k] = exitwhy.reason(proc.returncode, exitwhy.note_text(crash_notes[k]))
                        # (tools match this errors.log row whole: the reason goes to the launcher's log)
                        errors.write(f'{stamp} client{k} X4 exited with {proc.returncode}\n')
                        log(f'client {k}: X4 exited ({proc.returncode})' + ('' if over else '; the others play on'))
                        log(f'client {k}: why: {exit_why[k]}')
                        waited_for = o.refused_ends and stopped.get(k) == 'refused'   # closed by its player: nobody comes back
                        if alive is not None and (waited_for or (k not in stopped and k not in ended)) and alive.gone(k):
                            # no stop row, no session end: its gate sent no NGLEAVE; the relay drops it at once
                            log(f'client {k}: told the relay its X4 is gone (no stop row): the others hear it at once')
                if o.load_guard is not None and not stopped and not ended and not exited:
                    why = o.load_guard.poll()
                    if why:   # (netlobby.start_over; the relay is not told: the others wait at the load)
                        done = result('X4 did not load')
                        done['load_again'] = why
                        return done
                if keeper.pending or keeper.milestone_pending or keeper.zipping() or keeper.trouble or (counts.get('desync') and keeper.frozen_before is None and keeper.kept):
                    keeper.poll(first_desync())
                after_stop = getattr(o.rejoin, 'after_stop', None) if o.rejoin is not None else None
                if after_stop is not None and after_stop.due(after_stop.session_over(ended, stopped)):
                    log(f'test: the host asks the restart {after_stop.seconds:g} s after the stop (its request row, as '
                        "the ended page's button and the chat's /restart write it)")
                    try:
                        o.client_hook(min(k for k, _, _ in clients), after_stop.LINE)
                    except Exception as error:   # noqa: BLE001 - a watcher's failure never ends the session
                        log(f'test: the restart request failed: {type(error).__name__}: {error}')
                if o.rejoin is not None:   # the restart after a desync: the session ends here once its part is done
                    try:
                        server = getattr(o.rejoin, 'server', None)
                        if server is not None:   # x4ls server: a word from outside, an X4 that is gone (serverkeep.py)
                            server.poll(o.rejoin, stopped, ended, exited, kill)
                        o.rejoin.poll(keeper)
                    except Exception as error:   # noqa: BLE001 - the session goes on as before
                        log(f'the restart after a desync failed: {type(error).__name__}: {error}')
                        o.rejoin = None
                    if o.rejoin is not None and o.rejoin.over():
                        done = result('restart after a desync')
                        done['rejoin'] = o.rejoin.result()
                        if getattr(o, 'inplace', False):   # the continued game in these X4s (session.run, inplace.py)
                            done['inplace'] = True
                        return done
                # a client paused on its ended page stays open for its player's choice (o.ended_waits), and while its launcher
                # looks for the game its host continued (rejoin.Watch.look_again)
                page_stays = o.ended_waits or getattr(o.rejoin, 'lost_at', None) is not None
                waiting = [k for k, _, _ in clients if k in ended and k not in exited] if page_stays and o.close_when_over else []
                # a gate that stopped a moment ago: its page comes behind its save (an X4 that fell there has none to come)
                saving = [k for k, at in stopped_at.items() if k not in ended and k not in exited
                          and time.monotonic() - at < PAGE_WAIT_S and not exitwhy.fell(exitwhy.note_text(crash_notes[k]))
                          ] if o.ended_waits or o.rejoin is not None else []
                # o.refused_ends: every X4 here refused its runtime IDs; no page is waited for, X4 starts again
                goes_on = o.refused_ends and all(IDS_REFUSED in refused_why.get(k, '') for k, _, _ in clients)
                if goes_on:
                    waiting = saving = []
                # a restart under way holds the session until the Watch is over (10 Dec live a2: the host's restart after a
                # stop was taken, the Watch waited RESTART_TELL_S in 'ending', and the over session returned 'session
                # over' in between: no 'rejoin' in the result, so no continued round)
                restarting = o.rejoin is not None and o.rejoin.busy()
                if len(exited) == len(clients) and not restarting:
                    if serving_the_others():
                        continue
                    return result('session over' if over and o.close_when_over else 'every X4 window closed')
                if not over and all(k in stopped or k in exited for k, _, _ in clients):
                    over = True
                    if not o.close_when_over and not goes_on:
                        log('the session is over: close the X4 windows (or Ctrl+C) to collect the logs')
                if over and waiting and not saving and not page_said:
                    page_said = True
                    log('the session is over: each X4 waits on its ended page for its player (Quit X4, or Back to the '
                        'Multiplayer page)')
                if over and (o.close_when_over or goes_on) and not waiting and not saving and not restarting and not (after_stop is not None and after_stop.held()):
                    if serving_the_others():   # (without o.ended_waits the host's ended X4 took the relay with it, 25 Dec)
                        continue
                    return result('session over')
                if o.timeout and time.time() - started > o.timeout:
                    return result(f'timeout {o.timeout} s')
        except KeyboardInterrupt:
            return result('Ctrl+C')
        finally:
            if alive is not None:
                alive.stop()
            if asker is not None:
                asker.stop()


def monitor(o, run_dir, relay, clients, log):
    started, tiled, stopped, reported = time.time(), False, set(), time.time()
    tick_hz, armed_at = o.tick_hz or overlay_tick_hz(o.overlay), None
    while True:
        time.sleep(2)
        if armed_at is None and 'NATIVE_GATE tick=0' in ((run_dir / 'relay.log').read_text(encoding='utf-8', errors='replace')
                                                         if (run_dir / 'relay.log').is_file() else ''):
            armed_at = time.time()
        if armed_at and time.time() - reported >= 60:
            reported = time.time()
            line = progress(run_dir, tick_hz, armed_at)
            if line:
                log(line)
        if not tiled and time.time() - started > 20:
            tiled = tile([proc.pid for _, _, proc in clients], o.width, o.height) == len(clients)
        for k, profile_id, proc in clients:
            path = profile.profile_dir(profile_id) / f'x4ls-c{k}.log'
            text = path.read_text(encoding='utf-8', errors='replace') if path.is_file() else ''
            failure = FAIL.search(text)
            if failure:
                return {'outcome': 'failed', 'client': k, 'line': failure.group(0), 'seconds': round(time.time() - started)}
            if STOP_OK.search(text):
                stopped.add(k)
            if proc.poll() is not None and k not in stopped:
                return {'outcome': 'failed', 'client': k, 'line': f'X4 exited with {proc.returncode}',
                        'seconds': round(time.time() - started)}
        if len(stopped) == len(clients):
            # The relay stays up after done=True; its report carries the verdict.
            report = run_dir / 'native-barrier.json'
            verdict = json.loads(report.read_text(encoding='utf-8')).get('verdict') if report.is_file() else None
            if verdict in ('pass', 'fail', 'diverged'):
                data = json.loads(report.read_text(encoding='utf-8'))
                return {'outcome': {'pass': 'passed', 'diverged': 'diverged'}.get(verdict, 'relay-failed'), 'verdict': verdict,
                        'common_ticks': data.get('common_tick_count', len(data.get('common_ticks') or [])), 'digest_mismatch_ticks': data.get('digest_mismatch_ticks'),
                        'first_digest_mismatch': data.get('first_digest_mismatch'), 'seconds': round(time.time() - started)}
        if relay.poll() is not None and len(stopped) == len(clients):
            return {'outcome': 'passed' if relay.returncode == 0 else 'relay-failed', 'relay_exit': relay.returncode,
                    'seconds': round(time.time() - started)}
        if relay.poll() is not None and relay.returncode != 0:
            return {'outcome': 'relay-failed', 'relay_exit': relay.returncode, 'seconds': round(time.time() - started)}
        if o.stop_after_desync is not None and o.observe:  # a soak need not run hours past its first mismatch
            try:
                status = json.loads((run_dir / 'desync-status.json').read_text(encoding='utf-8'))
            except (OSError, ValueError):
                status = {}
            first = status.get('first_mismatch')
            if first is not None and (status.get('tick') or 0) >= first + o.stop_after_desync:
                return {'outcome': 'diverged', 'verdict': 'diverged', 'first_digest_mismatch': first, 'stopped_at': status.get('tick'),
                        'digest_mismatch_ticks': [first], 'seconds': round(time.time() - started)}
        if time.time() - started > o.timeout:
            return {'outcome': 'timeout', 'stopped': sorted(stopped), 'seconds': o.timeout}
